use super::*;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    sync::{Arc, Mutex, OnceLock},
};
use windows_sys::Win32::System::{Threading::*, IO::*};
type Job = Box<dyn FnOnce() + Send>;
#[derive(Default)]
pub struct Pool(OnceLock<mpsc::Sender<Job>>);
impl Pool {
    pub fn run(&self, enabled: bool, f: impl FnOnce() + Send + 'static) {
        if !enabled {
            thread::spawn(f);
            return;
        }
        let tx = self.0.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Job>();
            let rx = Arc::new(Mutex::new(rx));
            for _ in 0..3 {
                let shared = rx.clone();
                thread::spawn(move || loop {
                    let next = shared.lock().unwrap().recv();
                    match next {
                        Ok(job) => job(),
                        Err(_) => break,
                    }
                });
            }
            tx
        });
        let _ = tx.send(Box::new(f));
    }
}
#[derive(Default)]
pub struct Buffer {
    pub bmp: HBITMAP,
    pub size: (i32, i32),
}
impl Buffer {
    pub fn get(&mut self, out: HDC, w: i32, h: i32) -> HBITMAP {
        if self.size != (w, h) {
            self.clear();
            self.bmp = unsafe { CreateCompatibleBitmap(out, w, h) };
            self.size = (w, h)
        }
        self.bmp
    }
    pub fn clear(&mut self) {
        if !self.bmp.is_null() {
            unsafe {
                DeleteObject(self.bmp);
            }
            self.bmp = null_mut();
        }
        self.size = (0, 0)
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        self.clear()
    }
}

// A single outstanding read owns its event and stable, DWORD-aligned storage.
// Drop waits for cancellation before releasing either allocation.
pub struct Delta {
    dir: HANDLE,
    op: Box<OVERLAPPED>,
    buf: Box<[u32; 4096]>,
    pending: bool,
}
// Moving the owner never relocates the OVERLAPPED or the I/O buffer.
unsafe impl Send for Delta {}
impl Delta {
    pub fn new(path: &Path) -> Option<Self> {
        unsafe {
            let dir = CreateFileW(
                wide(path).as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | FILE_FLAG_BACKUP_SEMANTICS,
                null_mut(),
            );
            if dir == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut d = Self {
                dir,
                op: Box::default(),
                buf: Box::new([0; 4096]),
                pending: false,
            };
            d.op.hEvent = CreateEventW(null(), 1, 0, null());
            if d.op.hEvent.is_null() || !d.arm() {
                return None;
            }
            Some(d)
        }
    }
    fn arm(&mut self) -> bool {
        unsafe {
            ResetEvent(self.op.hEvent);
            self.pending = ReadDirectoryChangesW(
                self.dir,
                self.buf.as_mut_ptr().cast(),
                16384,
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_ATTRIBUTES
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
                null_mut(),
                &mut *self.op,
                None,
            ) != 0;
            self.pending
        }
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn ready(&self) -> bool {
        !self.pending || unsafe { WaitForSingleObject(self.op.hEvent, 0) == WAIT_OBJECT_0 }
    }
    pub fn changes(&mut self) -> Vec<OsString> {
        let mut bytes = 0;
        let ok =
            self.pending && unsafe { GetOverlappedResult(self.dir, &*self.op, &mut bytes, 0) != 0 };
        self.pending = false;
        let mut names = vec![];
        if ok && bytes >= 12 {
            let mut i = 0;
            while i + 12 <= bytes as usize {
                let next = self.buf[i / 4] as usize;
                let len = self.buf[i / 4 + 2] as usize;
                if len == 0 || i + 12 + len > bytes as usize || names.len() >= 128 {
                    names.clear();
                    break;
                }
                let u = unsafe {
                    std::slice::from_raw_parts(
                        self.buf.as_ptr().add(i / 4 + 3).cast::<u16>(),
                        len / 2,
                    )
                };
                let name = OsString::from_wide(u);
                if !names.contains(&name) {
                    names.push(name)
                }
                if next == 0 {
                    break;
                }
                i += next;
            }
        }
        if !self.arm() {
            names.clear()
        }
        names
    }
}
impl Drop for Delta {
    fn drop(&mut self) {
        unsafe {
            if self.pending {
                CancelIoEx(self.dir, &*self.op);
                let mut n = 0;
                GetOverlappedResult(self.dir, &*self.op, &mut n, 1);
            }
            if !self.op.hEvent.is_null() {
                CloseHandle(self.op.hEvent);
            }
            CloseHandle(self.dir);
        }
    }
}
pub fn patch(dir: &Path, names: Vec<OsString>) -> io::Result<Vec<(PathBuf, Option<Entry>)>> {
    names
        .into_iter()
        .map(|name| {
            let p = dir.join(name);
            let v = match fs::symlink_metadata(&p) {
                Ok(m) => Some(Entry::metadata(p.clone(), &m)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            Ok((p, v))
        })
        .collect()
}
#[test]
fn delta_events() {
    let dir = std::env::temp_dir().join(format!("tf-delta-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut d = Delta::new(&dir).unwrap();
    let p = dir.join("Thử.txt");
    fs::write(&p, "x").unwrap();
    assert_eq!(
        unsafe { WaitForSingleObject(d.op.hEvent, 3000) },
        WAIT_OBJECT_0
    );
    assert!(d.changes().contains(&OsString::from("Thử.txt")));
    drop(d);
    fs::remove_file(p).unwrap();
    fs::remove_dir(dir).unwrap()
}

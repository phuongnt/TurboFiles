use super::*;
use std::os::windows::{
    fs::{MetadataExt, OpenOptionsExt},
    io::AsRawHandle,
};

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub struct Identity(u32, u32, u32, u64);
pub fn identity(path: &Path) -> io::Result<Identity> {
    let f = fs::OpenOptions::new()
        .read(true)
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let born = info.ftCreationTime;
    Ok(Identity(
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        (born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64,
    ))
}
#[derive(PartialEq, Debug)]
struct Stamp {
    id: Identity,
    len: u64,
    modified: u64,
    attr: u32,
}
fn stamp(p: &Path) -> io::Result<Stamp> {
    let m = fs::symlink_metadata(p)?;
    Ok(Stamp {
        id: identity(p)?,
        len: m.len(),
        modified: m.last_write_time(),
        attr: m.file_attributes(),
    })
}
fn changed() -> io::Error {
    io::Error::other("Item changed or no longer available / Mục đã thay đổi hoặc không còn tồn tại")
}
#[derive(Debug)]
pub struct Undo {
    path: PathBuf,
    action: Reverse,
}
#[derive(Debug)]
enum Reverse {
    Move(PathBuf, Stamp),
    Created(Stamp),
    Copy(Vec<(PathBuf, Stamp)>),
    Recycle(Identity),
}
impl Undo {
    pub fn missing(&self) -> bool {
        matches!(fs::symlink_metadata(&self.path),Err(e)if e.kind()==io::ErrorKind::NotFound)
    }
    pub fn moved(from: PathBuf, to: PathBuf) -> io::Result<Self> {
        Ok(Self {
            action: Reverse::Move(from, stamp(&to)?),
            path: to,
        })
    }
    pub fn created(path: PathBuf) -> io::Result<Self> {
        Ok(Self {
            action: Reverse::Created(stamp(&path)?),
            path,
        })
    }
    pub fn deleted(path: &Path) -> io::Result<Self> {
        Ok(Self {
            action: Reverse::Recycle(identity(path)?),
            path: path.into(),
        })
    }
    fn check(&self) -> io::Result<()> {
        match &self.action {
            Reverse::Move(to, s) => {
                if fs::symlink_metadata(to).is_ok() {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                if stamp(&self.path)? != *s {
                    return Err(changed());
                }
            }
            Reverse::Created(s) => {
                if stamp(&self.path)? != *s || fs::read_dir(&self.path)?.next().is_some() {
                    return Err(changed());
                }
            }
            Reverse::Copy(entries) => {
                let known: std::collections::HashSet<_> =
                    entries.iter().map(|(p, _)| p.as_path()).collect();
                for (path, s) in entries {
                    if s.attr & FILE_ATTRIBUTE_DIRECTORY != 0 {
                        for child in fs::read_dir(path)? {
                            if !known.contains(child?.path().as_path()) {
                                return Err(changed());
                            }
                        }
                    }
                    if stamp(path)? != *s {
                        return Err(changed());
                    }
                }
            }
            Reverse::Recycle(_) => {
                if fs::symlink_metadata(&self.path).is_ok() {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
            }
        }
        Ok(())
    }
    fn reverse(&self, w: HWND) -> io::Result<()> {
        self.check()?;
        match &self.action {
            Reverse::Move(from, _) => rename(&self.path, from),
            Reverse::Created(_) => fs::remove_dir(&self.path),
            Reverse::Copy(_) => recycle(w, std::slice::from_ref(&self.path)),
            Reverse::Recycle(id) => unsafe { shell::restore(w, *id, &self.path) },
        }
    }
}
pub fn recycle(w: HWND, paths: &[PathBuf]) -> io::Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let names = selection::shell_list(paths);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: w,
        wFunc: FO_DELETE,
        pFrom: names.as_ptr(),
        fFlags: FOF_ALLOWUNDO as _,
        ..Default::default()
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        return Err(io::Error::other(format!("Shell error {rc}")));
    }
    if op.fAnyOperationsAborted != 0 {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Ok(())
}
pub struct Outcome {
    pub failed: Vec<(PathBuf, io::Error)>,
    pub undo: Vec<Undo>,
    pub total: usize,
    pub sequence: Option<u32>,
}
pub fn batch(paths: Vec<PathBuf>, dest: &Path, cut: bool, sequence: Option<u32>) -> Outcome {
    let mut out = Outcome {
        failed: vec![],
        undo: vec![],
        total: paths.len(),
        sequence,
    };
    for p in paths {
        let mut written = vec![];
        match model::transfer_record(&p, dest, cut, &mut written) {
            Err(e) => out.failed.push((p, e)),
            Ok(()) => {
                let to = dest.join(p.file_name().unwrap());
                if cut {
                    if let Ok(item) = Undo::moved(p, to) {
                        out.undo.push(item)
                    }
                } else if let Ok(entries) = written
                    .into_iter()
                    .map(|path| stamp(&path).map(|s| (path, s)))
                    .collect::<io::Result<Vec<_>>>()
                {
                    out.undo.push(Undo {
                        path: to,
                        action: Reverse::Copy(entries),
                    })
                }
            }
        }
    }
    out
}
impl App {
    pub fn remember(&mut self, items: Vec<Undo>) {
        if !items.is_empty() {
            if self.undo.len() >= 32 {
                self.undo.remove(0);
            }
            self.undo.push(items);
        }
    }
    pub fn undo_last(&mut self) {
        let Some(mut items) = self.undo.pop() else {
            return;
        };
        let copy: Vec<_> = items
            .iter()
            .filter(|x| matches!(x.action, Reverse::Copy(_)))
            .map(|x| x.path.clone())
            .collect();
        if !copy.is_empty() && !self.prompt(ui::Notice::trash(&copy)) {
            self.undo.push(items);
            return;
        }
        let (tx, hw) = (self.tx.clone(), self.w as usize);
        self.busy = true;
        thread::spawn(move || unsafe {
            use windows_sys::Win32::System::Ole::{OleInitialize, OleUninitialize};
            let hr = OleInitialize(null_mut());
            let w = hw as HWND;
            let result = (|| -> io::Result<()> {
                if hr < 0 {
                    return Err(io::Error::from_raw_os_error(hr));
                }
                for i in &items {
                    i.check()?
                }
                if !copy.is_empty() {
                    let result = recycle(w, &copy);
                    items.retain(|i| !i.missing());
                    result?;
                } else {
                    while let Some(i) = items.last() {
                        i.reverse(w).map_err(|e| {
                            io::Error::other(format!("{}\n{}", i.path.display(), e))
                        })?;
                        items.pop();
                    }
                }
                Ok(())
            })();
            if hr >= 0 {
                OleUninitialize();
            }
            let _ = tx.send(Event::Undone(items, result.err().map(|e| e.to_string())));
            PostMessageW(w, WAKE, 0, 0);
        });
        self.repaint()
    }
    pub fn begin_transfer(
        &mut self,
        paths: Vec<PathBuf>,
        dest: PathBuf,
        cut: bool,
        sequence: Option<u32>,
    ) {
        if self.busy || paths.is_empty() {
            return;
        }
        let (tx, w) = (self.tx.clone(), self.w as usize);
        if self.extra.cfg.transfers {
            self.extra.manager.queue.push_back(transfer::Job {
                paths,
                dest,
                cut,
                sequence,
            });
            self.next_job();
            return;
        }
        self.busy = true;
        thread::spawn(move || {
            let result = batch(paths, &dest, cut, sequence);
            let _ = tx.send(Event::Done(result));
            unsafe {
                PostMessageW(w as HWND, WAKE, 0, 0);
            }
        });
        self.repaint();
    }
}
#[test]
fn undo_conflicts() {
    let root = std::env::temp_dir().join(format!("tf-undo-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dest = root.join("dest");
    fs::create_dir(&dest).unwrap();
    let src = root.join("a.txt");
    fs::write(&src, "a").unwrap();
    let result = batch(vec![src.clone()], &dest, true, None);
    let op = &result.undo[0];
    fs::write(&src, "other").unwrap();
    assert!(op.check().is_err());
    fs::remove_file(&src).unwrap();
    op.reverse(null_mut()).unwrap();
    let result = batch(vec![src.clone()], &dest, false, None);
    let op = &result.undo[0];
    op.check().unwrap();
    fs::write(dest.join("a.txt"), "changed").unwrap();
    assert!(op.check().is_err());
    let new = root.join("new");
    fs::create_dir(&new).unwrap();
    let created = Undo::created(new.clone()).unwrap();
    created.reverse(null_mut()).unwrap();
    assert!(!new.exists());
    fs::remove_dir_all(root).unwrap()
}

#[test]
#[ignore = "recycles and restores a single temporary test file"]
fn recycle_roundtrip() {
    use windows_sys::Win32::System::Ole::{OleInitialize, OleUninitialize};
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("tf-restore-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("TurboFiles-test.txt");
    fs::write(&path, "test contents").unwrap();
    let item = Undo::deleted(&path).unwrap();
    unsafe {
        assert!(OleInitialize(null_mut()) >= 0);
        let names = selection::shell_list(std::slice::from_ref(&path));
        let mut op = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: names.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_SILENT | FOF_NOERRORUI | FOF_NOCONFIRMATION) as _,
            ..Default::default()
        };
        assert_eq!(SHFileOperationW(&mut op), 0);
        assert!(item.missing());
        item.reverse(null_mut()).unwrap();
        OleUninitialize();
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "test contents");
    fs::remove_file(path).unwrap();
    fs::remove_dir(root).unwrap();
}

pub fn volume(path: &Path) -> io::Result<u32> {
    Ok(identity(path)?.0)
}
pub fn copied(path: PathBuf, items: Vec<PathBuf>) -> io::Result<Undo> {
    let entries = items
        .into_iter()
        .map(|p| stamp(&p).map(|s| (p, s)))
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Undo {
        path,
        action: Reverse::Copy(entries),
    })
}

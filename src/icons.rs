use super::*;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ffi::OsString,
};

pub struct Icon(usize);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.0 as HICON);
        }
    }
}
struct Cache {
    ready: HashMap<OsString, (u64, Option<Icon>)>,
    clock: u64,
    pending: HashSet<OsString>,
}
pub struct Icons {
    cache: RefCell<Cache>,
    jobs: mpsc::Sender<(OsString, PathBuf, bool)>,
}
impl Icons {
    pub fn ready(&self) -> bool {
        self.cache.borrow().pending.is_empty()
    }
    pub fn new(w: HWND, tx: mpsc::Sender<Event>) -> Self {
        let hw = w as usize;
        let (jobs, rx) = mpsc::channel::<(OsString, PathBuf, bool)>();
        thread::spawn(move || unsafe {
            let hr = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _);
            for (key, path, dir) in rx {
                let mut info = SHFILEINFOW::default();
                let specific = path_specific(&path);
                let flags = SHGFI_ICON
                    | SHGFI_SMALLICON
                    | if specific { 0 } else { SHGFI_USEFILEATTRIBUTES };
                let attr = if dir {
                    FILE_ATTRIBUTE_DIRECTORY
                } else {
                    FILE_ATTRIBUTE_NORMAL
                };
                let path = if specific { path } else { PathBuf::from(&key) };
                SHGetFileInfoW(
                    wide(&path).as_ptr(),
                    attr,
                    &mut info,
                    std::mem::size_of_val(&info) as _,
                    flags,
                );
                let icon = (!info.hIcon.is_null()).then(|| Icon(info.hIcon as usize));
                if tx.send(Event::Icon(key, icon)).is_err() {
                    break;
                }
                PostMessageW(hw as HWND, WAKE, 0, 0);
            }
            if hr >= 0 {
                CoUninitialize()
            }
        });
        Self {
            cache: RefCell::new(Cache {
                ready: HashMap::new(),
                clock: 0,
                pending: HashSet::new(),
            }),
            jobs,
        }
    }
    pub fn loaded(&self, key: OsString, icon: Option<Icon>) {
        let mut c = self.cache.borrow_mut();
        c.pending.remove(&key);
        if c.ready.len() >= 512 {
            if let Some(old) = c
                .ready
                .iter()
                .min_by_key(|(_, v)| v.0)
                .map(|(k, _)| k.clone())
            {
                c.ready.remove(&old);
            }
        }
        c.clock += 1;
        let now = c.clock;
        c.ready.insert(key, (now, icon));
    }
    pub fn draw(&self, dc: HDC, f: &Entry, x: i32, y: i32) -> bool {
        let key = if f.dir {
            OsString::from("folder")
        } else if path_specific(&f.path) {
            f.path.as_os_str().to_owned()
        } else {
            OsString::from(format!(
                "file.{}",
                f.path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
            ))
        };
        let mut c = self.cache.borrow_mut();
        c.clock += 1;
        let now = c.clock;
        if let Some((used, icon)) = c.ready.get_mut(&key) {
            *used = now;
            return icon.as_ref().is_some_and(|i| unsafe {
                DrawIconEx(dc, x, y, i.0 as HICON, 16, 16, 0, null_mut(), DI_NORMAL) != 0
            });
        }
        if c.pending.len() < 128 && c.pending.insert(key.clone()) {
            let _ = self.jobs.send((key, f.path.clone(), f.dir));
        }
        false
    }
}
fn path_specific(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["exe", "ico", "lnk", "cur"]
            .iter()
            .any(|ext| e.eq_ignore_ascii_case(ext))
    })
}

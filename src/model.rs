use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
#[derive(Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub key: Box<str>,
    pub dir: bool,
    pub hidden: bool,
    pub size: u64,
    pub time: u64,
    pub created: u64,
}
impl Entry {
    pub fn metadata(path: PathBuf, m: &fs::Metadata) -> Self {
        Self {
            key: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .into_boxed_str(),
            path,
            dir: m.is_dir(),
            hidden: m.file_attributes() & 2 != 0,
            size: if m.is_dir() { 0 } else { m.len() },
            time: m.last_write_time(),
            created: m.creation_time(),
        }
    }
    pub fn ext(&self) -> &str {
        if self.dir {
            ""
        } else {
            self.key.rsplit_once('.').map_or("", |v| v.1)
        }
    }

    pub fn name(&self) -> std::borrow::Cow<'_, str> {
        self.path.file_name().unwrap_or_default().to_string_lossy()
    }
}
pub fn scan(dir: &Path) -> io::Result<Vec<Entry>> {
    scan_until(dir, || false)
}
pub fn scan_until(dir: &Path, stale: impl Fn() -> bool) -> io::Result<Vec<Entry>> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
    // Ask for basic metadata in large batches. Keep std's path handling for
    // long paths and volumes that do not support large fetches.
    let mask = crate::wide(dir.join("*"));
    if mask.len() < 260 {
        let mut data = WIN32_FIND_DATAW::default();
        let handle = unsafe {
            FindFirstFileExW(
                mask.as_ptr(),
                FindExInfoBasic,
                (&mut data as *mut WIN32_FIND_DATAW).cast(),
                FindExSearchNameMatch,
                std::ptr::null(),
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            struct Search(HANDLE);
            impl Drop for Search {
                fn drop(&mut self) {
                    unsafe {
                        FindClose(self.0);
                    }
                }
            }
            let _search = Search(handle);
            let mut items = Vec::with_capacity(128);
            loop {
                if items.len() & 255 == 0 && stale() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let n = data
                    .cFileName
                    .iter()
                    .position(|&u| u == 0)
                    .unwrap_or(data.cFileName.len());
                let raw = &data.cFileName[..n];
                if raw != [46] && raw != [46, 46] {
                    let (key, path) = if raw.iter().all(|&c| c < 128) {
                        let mut name =
                            String::from_utf8(raw.iter().map(|&v| v as u8).collect()).unwrap();
                        let mut path =
                            PathBuf::with_capacity(dir.as_os_str().len() + 1 + name.len());
                        path.push(dir);
                        path.push(&name);
                        name.make_ascii_lowercase();
                        (name, path)
                    } else {
                        let file = OsString::from_wide(raw);
                        let path = dir.join(&file);
                        (file.to_string_lossy().to_lowercase(), path)
                    };
                    let directory = data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0;
                    let time = data.ftLastWriteTime;
                    items.push(Entry {
                        key: key.into_boxed_str(),
                        created: (data.ftCreationTime.dwHighDateTime as u64) << 32
                            | data.ftCreationTime.dwLowDateTime as u64,
                        path,
                        dir: directory,
                        hidden: data.dwFileAttributes & FILE_ATTRIBUTE_HIDDEN != 0,
                        size: if directory {
                            0
                        } else {
                            (data.nFileSizeHigh as u64) << 32 | data.nFileSizeLow as u64
                        },
                        time: (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64,
                    });
                }
                if unsafe { FindNextFileW(handle, &mut data) } == 0 {
                    let e = io::Error::last_os_error();
                    return if e.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                        items.shrink_to_fit();
                        Ok(items)
                    } else {
                        Err(e)
                    };
                }
            }
        }
    }
    fs::read_dir(dir)?
        .map(|r| {
            if stale() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let f = r?;
            let m = f.metadata()?;
            let name = f.file_name().to_string_lossy().into_owned();
            Ok(Entry {
                key: name.to_lowercase().into_boxed_str(),
                path: f.path(),
                dir: m.is_dir(),
                hidden: m.file_attributes() & 2 != 0,
                size: if m.is_dir() { 0 } else { m.len() },
                time: m.last_write_time(),
                created: m.creation_time(),
            })
        })
        .collect()
}
#[derive(Default, Clone)]
pub struct Tab {
    pub pinned: bool,
    pub history: Vec<PathBuf>,
    pub pos: usize,
    pub query: String,
    pub col: usize,
    pub rev: bool,
    pub selected_bytes: u64,
    pub selected: std::collections::HashSet<PathBuf>,
    pub anchor: Option<usize>,
    pub lead: Option<usize>,
    pub top: usize,
}
impl Tab {
    pub fn new(path: PathBuf) -> Self {
        Self {
            history: vec![path],
            ..Self::default()
        }
    }
    pub fn dir(&self) -> &Path {
        &self.history[self.pos]
    }
    pub fn go(&mut self, path: PathBuf) {
        if self.dir() != path {
            self.history.truncate(self.pos + 1);
            self.history.push(path);
            self.pos += 1;
        }
        self.reset()
    }
    pub fn change_selection(&mut self, e: &Entry, on: bool) {
        if on {
            if self.selected.insert(e.path.clone()) {
                self.selected_bytes = self.selected_bytes.saturating_add(e.size)
            }
        } else if self.selected.remove(&e.path) {
            self.selected_bytes = self.selected_bytes.saturating_sub(e.size)
        }
    }
    pub fn clear_selection(&mut self) {
        self.selected_bytes = 0;
        self.selected.clear();
        self.lead = None;
        self.anchor = None;
    }
    pub fn reset(&mut self) {
        self.query.clear();
        self.clear_selection();
        self.top = 0;
    }
    pub fn sort(&self, items: &mut [Entry]) {
        items.sort_unstable_by(|a, b| {
            b.dir.cmp(&a.dir).then_with(|| {
                let c = match self.col {
                    1 => a.size.cmp(&b.size),
                    2 => a.time.cmp(&b.time),
                    3 | 4 => a.ext().cmp(b.ext()),
                    5 => a.created.cmp(&b.created),
                    _ => std::cmp::Ordering::Equal,
                }
                .then_with(|| a.key.cmp(&b.key))
                .then_with(|| a.path.as_os_str().cmp(b.path.as_os_str()));
                if self.rev {
                    c.reverse()
                } else {
                    c
                }
            })
        })
    }
    pub fn filter(&self, items: &[Entry], hidden: bool, advanced: bool) -> Vec<usize> {
        if advanced && !self.query.trim().is_empty() {
            let q = crate::search::Query::new(&self.query);
            return items
                .iter()
                .enumerate()
                .filter_map(|(i, e)| ((hidden || !e.hidden) && q.matches(e)).then_some(i))
                .collect();
        }
        if self.query.is_empty() {
            let mut rows = Vec::with_capacity(items.len());
            rows.extend((0..items.len()).filter(|&i| hidden || !items[i].hidden));
            return rows;
        }

        let q = self.query.to_lowercase();
        items
            .iter()
            .enumerate()
            .filter(|(_, x)| (hidden || !x.hidden) && (q.is_empty() || x.key.contains(&q)))
            .map(|(i, _)| i)
            .collect()
    }
}
pub fn size(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB", "EB"] {
        if v < 1024. {
            return format!(
                "{} {}",
                format!("{v:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.'),
                unit
            );
        }
        v /= 1024.;
    }
    unreachable!()
}
fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}
pub fn target(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let stem = name.split('.').next().unwrap().trim_end().to_uppercase();
    if name.is_empty()
        || name.ends_with([' ', '.'])
        || name.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c))
        || matches!(
            stem.as_str(),
            "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
        )
        || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4
            && "0123456789¹²³".contains(stem.chars().last().unwrap())
    {
        return Err(bad("Invalid name / Tên không hợp lệ"));
    }
    let p = dir.join(name);
    match fs::symlink_metadata(&p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(p),
        Err(e) => Err(e),
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
    }
}
#[cfg(test)]
pub fn transfer(src: &Path, parent: &Path, cut: bool) -> io::Result<()> {
    transfer_record(src, parent, cut, &mut vec![])
}
pub fn transfer_record(
    src: &Path,
    parent: &Path,
    cut: bool,
    written: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.file_attributes() & 1024 != 0 {
        return Err(bad("Links are unsupported / Không hỗ trợ liên kết"));
    }
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| bad("Invalid name"))?;
    let dst = target(parent, name)?;
    if meta.is_dir() {
        let source = src.canonicalize()?.to_string_lossy().to_lowercase();
        if Path::new(&parent.canonicalize()?.to_string_lossy().to_lowercase()).starts_with(&source)
        {
            return Err(bad("Destination inside source / Đích nằm trong nguồn"));
        }
    }
    if cut {
        return rename(src, &dst);
    }
    if meta.is_dir() {
        fs::create_dir(&dst)?;
        for child in fs::read_dir(src)? {
            transfer_record(&child?.path(), &dst, false, written)?
        }
    } else {
        use windows_sys::Win32::Storage::FileSystem::CopyFileW;
        if unsafe { CopyFileW(crate::wide(src).as_ptr(), crate::wide(&dst).as_ptr(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    written.push(dst);
    Ok(())
}
pub fn rename(a: &Path, b: &Path) -> io::Result<()> {
    if unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileW(
            crate::wide(a).as_ptr(),
            crate::wide(b).as_ptr(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions() -> io::Result<()> {
        let d = std::env::temp_dir().join(format!(
            "turbofiles-test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&d)?;
        let a = d.join("a");
        let b = d.join("b");
        fs::create_dir(&a)?;
        fs::create_dir(&b)?;
        let f = a.join("ví dụ.txt");
        fs::write(&f, "OK")?;
        transfer(&a, &b, false)?;
        assert_eq!(fs::read_to_string(b.join("a/ví dụ.txt"))?, "OK");
        assert!(transfer(&a, &b, false).is_err());
        assert!(transfer(&a, &a, false).is_err());
        transfer(&f, &b, true)?;
        assert!(!f.exists());
        assert!(target(&d, "../x").is_err());
        assert!(target(&d, "con.txt").is_err());
        let mut t = Tab::new(d.clone());
        t.go(b.clone());
        t.rev = true;
        t.col = 1;
        let mut v = scan(&b)?;
        t.sort(&mut v);
        assert!(v[0].dir);
        t.query = "VÍ".into();
        assert_eq!(t.filter(&v, false, true), vec![1]);
        assert_eq!(size(1024), "1 KB");
        rename(&b.join("ví dụ.txt"), &b.join("new.txt"))?;
        fs::remove_dir_all(d)
    }
}
#[test]
fn scan_metadata_and_unicode() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("tf-scan-{}", std::process::id()));
    fs::create_dir(&root)?;
    assert!(scan(&root)?.is_empty());
    let dir = root.join("Thư mục");
    fs::create_dir(&dir)?;
    let file = root.join("Điện ảnh 🎥.txt");
    fs::write(&file, b"TurboFiles")?;
    let entries = scan(&root)?;
    assert_eq!(entries.len(), 2);
    let item = entries.iter().find(|e| e.path == file).unwrap();
    assert_eq!(item.size, 10);
    assert_eq!(item.time, fs::metadata(&file)?.last_write_time());
    assert_eq!(item.key.as_ref(), "điện ảnh 🎥.txt");
    assert!(entries.iter().any(|e| e.dir && e.path == dir));
    fs::remove_file(file)?;
    fs::remove_dir(dir)?;
    fs::remove_dir(root)
}

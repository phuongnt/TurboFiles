use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
#[derive(Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub key: String,
    pub dir: bool,
    pub hidden: bool,
    pub size: u64,
    pub time: u64,
}
pub fn scan(dir: &Path) -> io::Result<Vec<Entry>> {
    fs::read_dir(dir)?
        .map(|r| {
            let f = r?;
            let m = f.metadata()?;
            let name = f.file_name().to_string_lossy().into_owned();
            Ok(Entry {
                key: name.to_lowercase(),
                name,
                path: f.path(),
                dir: m.is_dir(),
                hidden: m.file_attributes() & 2 != 0,
                size: if m.is_dir() { 0 } else { m.len() },
                time: m.last_write_time(),
            })
        })
        .collect()
}
#[derive(Default)]
pub struct Tab {
    pub history: Vec<PathBuf>,
    pub pos: usize,
    pub query: String,
    pub col: usize,
    pub rev: bool,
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
    pub fn clear_selection(&mut self) {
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
                    _ => std::cmp::Ordering::Equal,
                }
                .then_with(|| a.key.cmp(&b.key))
                .then_with(|| a.name.cmp(&b.name));
                if self.rev {
                    c.reverse()
                } else {
                    c
                }
            })
        })
    }
    pub fn filter(&self, items: &[Entry], hidden: bool) -> Vec<usize> {
        let q = self.query.to_lowercase();
        items
            .iter()
            .enumerate()
            .filter(|(_, x)| (hidden || !x.hidden) && x.key.contains(&q))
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
pub fn transfer(src: &Path, parent: &Path, cut: bool) -> io::Result<()> {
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
            transfer(&child?.path(), &dst, false)?
        }
    } else {
        use windows_sys::Win32::Storage::FileSystem::CopyFileW;
        if unsafe { CopyFileW(crate::wide(src).as_ptr(), crate::wide(&dst).as_ptr(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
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
        assert_eq!(t.filter(&v, false), vec![1]);
        assert_eq!(size(1024), "1 KB");
        rename(&b.join("ví dụ.txt"), &b.join("new.txt"))?;
        fs::remove_dir_all(d)
    }
}

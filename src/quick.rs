use super::*;

pub fn path() -> PathBuf {
    prefs().with_file_name("quick-access.txt")
}
pub fn same(a: &Path, b: &Path) -> bool {
    a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}
pub fn load(file: &Path) -> io::Result<Vec<PathBuf>> {
    let data = match fs::read_to_string(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    Ok(data
        .lines()
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect())
}
fn update(file: &Path, dir: &Path, pin: bool) -> io::Result<Vec<PathBuf>> {
    let mut pins = load(file)?;
    pins.retain(|p| !same(p, dir));
    if pin {
        if !dir.is_absolute() || dir.to_str().is_none_or(|s| s.contains(['\n', '\r'])) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        pins.insert(0, dir.into());
    }
    fs::create_dir_all(file.parent().unwrap())?;
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    let contents = pins
        .iter()
        .map(|p| p.to_string_lossy())
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&temp, contents)?;
    fs::rename(temp, file)?;
    Ok(pins)
}
impl App {
    pub fn pinned(&self, dir: &Path) -> bool {
        self.pins.iter().any(|p| same(p, dir))
    }
    pub fn set_pin(&mut self, dir: PathBuf, pin: bool) {
        match update(&path(), &dir, pin) {
            Ok(v) => {
                self.pins = v;
                self.offset = 0;
                self.hits.clear();
                self.hover = Act::None;
                self.tip = false;
                self.repaint();
            }
            Err(e) => self.error(&e.to_string()),
        }
    }
    pub fn pin_menu(&mut self, dir: PathBuf) {
        let pinned = self.pinned(&dir);
        let label = if pinned {
            self.l("Unpin from Quick Access", "Bỏ ghim khỏi Truy cập nhanh")
        } else {
            self.l("Pin to Quick Access", "Ghim vào Truy cập nhanh")
        };
        unsafe {
            let m = CreatePopupMenu();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            AppendMenuW(
                m,
                0,
                1,
                wide(self.l("Open in new tab", "Mở trong thẻ mới")).as_ptr(),
            );
            AppendMenuW(m, 0, 2, wide(label).as_ptr());
            let id = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.w,
                null(),
            );
            DestroyMenu(m);
            match id {
                1 => self.open(dir, true),
                2 => self.set_pin(dir, !pinned),
                _ => (),
            }
        }
    }
}
#[test]
fn pin_round_trip() {
    let file = std::env::temp_dir().join(format!(
        "turbofiles-qa-{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let p = Path::new(r"D:\Tài liệu");
    let q = Path::new(r"C:\Projects");
    update(&file, p, true).unwrap();
    update(&file, q, true).unwrap();
    update(&file, Path::new(r"c:\projects"), true).unwrap();
    assert_eq!(load(&file).unwrap().len(), 2);
    assert_eq!(update(&file, q, false).unwrap(), [p]);
    assert!(update(&file, p, false).unwrap().is_empty());
    fs::remove_file(file).unwrap();
}

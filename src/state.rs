use super::*;
use windows_sys::Win32::System::Threading::WaitForSingleObject;

pub struct Options {
    pub restore: bool,
    pub auto: bool,
    pub icons: bool,
    pub crumbs: bool,
}
impl Options {
    pub fn read(s: &str) -> Self {
        let enabled = |k: &str| !s.lines().any(|x| x == k);
        Self {
            restore: enabled("no-restore"),
            auto: enabled("no-refresh"),
            icons: enabled("no-icons"),
            crumbs: enabled("no-crumbs"),
        }
    }
    fn flags(&self) -> String {
        [
            (self.restore, "no-restore"),
            (self.auto, "no-refresh"),
            (self.icons, "no-icons"),
            (self.crumbs, "no-crumbs"),
        ]
        .iter()
        .filter_map(|(on, k)| (!on).then_some(*k))
        .collect::<Vec<_>>()
        .join("\n")
    }
}
pub fn write(file: &Path, s: &str) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, s)?;
    fs::rename(tmp, file)
}
pub fn encode(tabs: &[Tab], active: usize) -> String {
    let mut s = format!("{active}\n");
    for t in tabs {
        if let Some(p) = t.dir().to_str() {
            s.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                t.col,
                (t.rev as u8) | ((t.pinned as u8) << 1),
                t.top,
                p,
                t.query.replace(['\r', '\n'], "")
            ));
        }
    }
    s
}
pub fn decode(s: &str) -> Option<(Vec<Tab>, usize)> {
    let mut lines = s.lines();
    let active = lines.next()?.parse::<usize>().ok()?;
    let tabs: Vec<_> = lines
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\t');
            let col = parts.next()?.parse::<usize>().ok()?.min(5);
            let flags = parts.next()?.parse::<u8>().ok()?;
            let rev = flags & 1 != 0;
            let top = parts.next()?.parse().ok()?;
            let path = PathBuf::from(parts.next()?);
            if !path.is_absolute() {
                return None;
            }
            let mut t = Tab::new(path);
            t.col = col;
            t.rev = rev;
            t.pinned = flags & 2 != 0;
            t.top = top;
            t.query = parts.next()?.into();
            Some(t)
        })
        .collect();
    if tabs.is_empty() {
        return None;
    }
    let n = active.min(tabs.len() - 1);
    Some((tabs, n))
}
impl App {
    pub fn save_options(&mut self) {
        if cfg!(test) {
            return;
        }
        let s = format!(
            "{}\n{}\n{}\n{}\n",
            if self.dark { "dark" } else { "light" },
            if self.vi { "vi" } else { "en" },
            if self.hidden { "hidden" } else { "visible" },
            self.options.flags()
                + if self.dev.is_some() {
                    "\ndeveloper"
                } else {
                    ""
                }
        );
        if let Err(e) = write(&prefs(), &s) {
            self.error(&e.to_string())
        }
    }
    pub fn save_session(&mut self) {
        if cfg!(test) {
            return;
        }
        let content = if self.options.restore {
            encode(&self.tabs, self.active)
        } else {
            String::new()
        };
        if let Err(e) = write(&prefs().with_file_name("tabs.txt"), &content) {
            self.error(&e.to_string())
        }
    }
    pub fn restore_session(&mut self) {
        if self.options.restore && std::env::args_os().nth(1).is_none() && !cfg!(test) {
            if let Some((tabs, index)) = fs::read_to_string(prefs().with_file_name("tabs.txt"))
                .ok()
                .and_then(|s| decode(&s))
            {
                self.tabs = tabs;
                self.active = index;
            }
        }
    }
    pub fn reopen(&mut self) {
        if let Some((pos, t)) = self.closed.pop() {
            let at = pos.min(self.tabs.len());
            self.adjust_insert(at);
            self.tabs.insert(at, t);
            self.choose(at)
        }
    }
    pub fn toggle_settings(&mut self) {
        self.settings = !self.settings;
        self.address = false;
        self.hover = Act::None;
        self.tip = false;
        self.hits.clear();
        self.layout();
        self.repaint()
    }
    pub fn option(&mut self, i: usize) {
        match i {
            0 => {
                self.dark = !self.dark;
                self.theme()
            }
            1 => {
                self.vi = !self.vi;
                self.sync()
            }
            2 => {
                self.options.restore = !self.options.restore;
                self.save_session()
            }
            3 => {
                self.options.auto = !self.options.auto;
                self.load_other();
                self.start()
            }
            4 => self.options.icons = !self.options.icons,
            5 => self.options.crumbs = !self.options.crumbs,
            6 => {
                self.hidden = !self.hidden;
                self.load_other();
                self.filter()
            }
            7 => {
                if self.dev.as_ref().is_some_and(|d| d.working) {
                    self.error("Wait for the Developer task to finish.");
                    return;
                }
                if self.dev.is_some() {
                    if self.dev.as_ref().is_some_and(|d| !d.terms.is_empty())
                        && !self
                            .confirm("Disable Developer Mode and close the integrated terminals?")
                    {
                        return;
                    }
                    self.dev = None
                } else {
                    self.dev = Some(dev::Dev::new());
                    self.git_check(true)
                }
                self.hits.clear();
                self.layout()
            }
            _ => return,
        }
        self.save_options();
        self.repaint()
    }
    pub fn refresh_changes(&mut self) {
        if self.loading
            || self.busy
            || self.dialog.is_some()
            || self.settings
            || self.sweep.is_some()
            || self.drag
            || self.pending_drag.is_some()
            || self.refreshing
        {
            return;
        }
        if self.watch.as_ref().is_some_and(Watch::changed) {
            self.refreshing = true;
            let (dir, tx, hw, id) = (
                self.t().dir().to_owned(),
                self.tx.clone(),
                self.w as usize,
                self.generation,
            );
            let mut names = Vec::new();
            if let Some(d) = self.watch.as_mut().and_then(|w| w.1.as_mut()) {
                names = d.changes();
                if !d.pending() {
                    self.start();
                    return;
                }
            }
            if !names.is_empty() {
                self.extra.pool.run(true, move || {
                    let changes = engine::patch(&dir, names);
                    let _ = tx.send(Event::Patch(id, changes));
                    unsafe {
                        PostMessageW(hw as HWND, WAKE, 0, 0);
                    }
                });
                return;
            }
            let mut sort = Tab::new(PathBuf::new());
            sort.col = self.t().col;
            sort.rev = self.t().rev;
            self.extra.pool.run(self.extra.cfg.fast, move || {
                let mut result = scan(&dir);
                if let Ok(v) = &mut result {
                    sort.sort(v)
                }
                let _ = tx.send(Event::Updated(id, sort.col, sort.rev, result));
                unsafe {
                    PostMessageW(hw as HWND, WAKE, 0, 0);
                }
            });
        }
    }
}
// FindFirstChangeNotification waits in the kernel. The UI only polls the
// handle, never the directory. One notification coalesces a burst of writes.
pub struct Watch(usize, Option<engine::Delta>);
impl Watch {
    pub fn optimized(path: &Path, fast: bool) -> Option<Self> {
        if fast {
            if let Some(d) = engine::Delta::new(path) {
                return Some(Self(0, Some(d)));
            }
        }
        Self::new(path)
    }
    pub fn new(path: &Path) -> Option<Self> {
        unsafe {
            let h = FindFirstChangeNotificationW(
                wide(path).as_ptr(),
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_ATTRIBUTES
                    | FILE_NOTIFY_CHANGE_SIZE,
            );
            (h != INVALID_HANDLE_VALUE && !h.is_null()).then(|| Self(h as usize, None))
        }
    }
    pub fn changed(&self) -> bool {
        if let Some(d) = &self.1 {
            return d.ready();
        }
        unsafe {
            let h = self.0 as HANDLE;
            if WaitForSingleObject(h, 0) != WAIT_OBJECT_0 {
                return false;
            }
            FindNextChangeNotification(h);
            true
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            if self.0 != 0 {
                FindCloseChangeNotification(self.0 as HANDLE);
            }
        }
    }
}
#[test]
fn session_round_trip() {
    let mut t = Tab::new(PathBuf::from(r"D:\Đồ án"));
    t.query = "tài liệu".into();
    t.top = 7;
    t.col = 2;
    t.rev = true;
    t.pinned = true;
    let (v, i) = decode(&encode(&[Tab::new(home()), t], 1)).unwrap();
    assert_eq!(i, 1);
    assert_eq!(v[i].dir(), Path::new(r"D:\Đồ án"));
    assert_eq!(v[i].query, "tài liệu");
    assert_eq!(v[i].top, 7);
    assert!(v[i].rev && v[i].pinned);
    assert!(decode("").is_none());
    let mut options = Options::read("");
    options.icons = false;
    assert!(!Options::read(&options.flags()).icons);
}
#[test]
fn detects_writes() {
    let root = std::env::temp_dir().join(format!("tf-watch-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let w = Watch::new(&root).unwrap();
    fs::write(root.join("sample"), "data").unwrap();
    assert_eq!(
        unsafe { WaitForSingleObject(w.0 as HANDLE, 2000) },
        WAIT_OBJECT_0
    );
    assert!(w.changed());
    drop(w);
    fs::remove_dir_all(root).unwrap();
}

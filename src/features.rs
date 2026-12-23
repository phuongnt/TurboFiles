use super::*;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    Arc,
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub tabs: String,
    pane: Option<(usize, bool)>,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub search: bool,
    pub nav: bool,
    pub transfers: bool,
    pub profiles: bool,
    pub style: bool,
    pub fast: bool,
    pub compact: bool,
    pub font: i32,
    pub accent: usize,
    pub cols: [bool; 3],
    pub widths: [i32; 6],
    pub recent: Vec<PathBuf>,
    pub groups: Vec<(String, PathBuf)>,
    pub spaces: Vec<Profile>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            search: true,
            nav: true,
            transfers: true,
            profiles: true,
            style: true,
            fast: true,
            compact: false,
            font: 0,
            accent: 0,
            cols: [false; 3],
            widths: [0, 153, 190, 96, 92, 174],
            recent: vec![],
            groups: vec![],
            spaces: vec![],
        }
    }
}
impl Config {
    pub fn flags(&self) -> [bool; 6] {
        [
            self.search,
            self.nav,
            self.transfers,
            self.profiles,
            self.style,
            self.fast,
        ]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Features,
    Display,
    Quick,
    Recent,
    Deep,
    Spaces,
    Groups,
    Save,
    Add,
    Import,
    Export,
    Transfers,
}
use Page::*;
impl Page {
    pub fn input(self) -> bool {
        matches!(self, Quick | Deep | Save | Add | Import | Export)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Show(Page),
    Close,
    Toggle(usize),
    Pick(usize),
    Submit,
    Pause,
    Cancel,
    Decision(u8),
    Divider(usize),
    Remove(usize),
}
#[derive(Default)]
pub struct Extras {
    pub cfg: Config,
    pub pool: engine::Pool,
    pub gen: Arc<AtomicU64>,
    pub buffer: engine::Buffer,
    pub token: Arc<AtomicUsize>,
    pub manager: transfer::Manager,
    pub mode: Option<Page>,
    pub paths: Vec<PathBuf>,
    pub index: usize,
    pub pending: bool,
    pub missed: usize,
    pub dragcol: Option<(usize, i32, i32)>,
    pub message: String,
    pub reveal: Option<PathBuf>,
    pub timer: u32,
}
impl Extras {
    pub fn load() -> Self {
        let mut v = Self::default();
        if !cfg!(test) {
            if let Ok(data) = fs::read(prefs().with_file_name("features.json")) {
                v.cfg = serde_json::from_slice(&data).unwrap_or_default()
            }
        }
        v
    }
    pub fn save(&self) {
        if !cfg!(test) {
            if let Ok(s) = serde_json::to_string(&self.cfg) {
                let _ = state::write(&prefs().with_file_name("features.json"), &s);
            }
        }
    }
    pub fn len(&self) -> usize {
        match self.mode {
            Some(Spaces) => self.cfg.spaces.len(),
            Some(Groups) => self.cfg.groups.len(),
            _ => self.paths.len(),
        }
    }
}
impl App {
    pub fn track_folder(&mut self) {
        if self.extra.cfg.nav {
            let p = self.t().dir().to_owned();
            let v = &mut self.extra.cfg.recent;
            v.retain(|x| *x != p);
            v.insert(0, p);
            v.truncate(100)
        }
    }
    fn profile(&self, name: String) -> Profile {
        Profile {
            name,
            tabs: state::encode(&self.tabs, self.active),
            pane: self.space.pane.as_ref().map(|v| (v.index, v.right_active)),
        }
    }
    fn apply_space(&mut self, s: Profile) -> io::Result<()> {
        let (tabs, active) = state::decode(&s.tabs)
            .filter(|(t, _)| t.len() <= 128 && t.len() + 1 == s.tabs.lines().count())
            .ok_or(io::ErrorKind::InvalidData)?;
        self.active = active;
        self.tabs = tabs;
        self.space.tab_drag = None;
        self.space.pane = s
            .pane
            .filter(|(i, _)| *i != active && *i < self.tabs.len())
            .map(|(index, right_active)| workspace::Pane {
                index,
                right_active,
                ..Default::default()
            });
        Ok(())
    }
    pub fn restore_args(&mut self) {
        let mut args = std::env::args_os().skip(1);
        if args.next().as_deref() == Some(OsStr::new("--duplicate")) {
            if let Some(p) = args
                .next()
                .and_then(|a| serde_json::from_str(&a.to_string_lossy()).ok())
            {
                if self.apply_space(p).is_ok() {
                    self.load_other()
                }
            }
        }
    }
    pub fn feature_key(&mut self, k: usize, ctrl: bool, shift: bool) -> Option<bool> {
        if self.dialog.is_some() || self.notice.is_some() {
            return None;
        }
        if let Some(mode) = self.extra.mode {
            match k {
                27 => self.hub(Cmd::Close),
                13 => self.hub(Cmd::Submit),
                38 => self.step(-1),
                40 => self.step(1),
                65 if ctrl => unsafe {
                    SendMessageW(self.edits[2], 0xb1, 0, -1);
                },
                _ => return Some(!mode.input()),
            }
            return Some(true);
        }
        if self.overlay()
            || self.settings
            || !ctrl
            || unsafe { GetKeyState(VK_MENU as i32) < 0 }
            || self
                .dev
                .as_ref()
                .is_some_and(|d| d.focus && d.shown && unsafe { GetFocus() == self.w })
        {
            return None;
        }
        let c = &self.extra.cfg;
        match k {
            75 if c.nav => self.page(Quick),
            72 if c.nav => self.page(Recent),
            69 if c.search => self.page(Deep),
            74 if c.transfers => self.page(Transfers),
            87 if shift && !c.nav => return Some(true),
            78 | 87 if c.nav && (k == 78 || shift) => {
                let result = std::env::current_exe().and_then(|exe| {
                    let mut cmd = std::process::Command::new(exe);
                    if k == 87 {
                        cmd.arg("--duplicate")
                            .arg(serde_json::to_string(&self.profile(String::new()))?);
                    } else {
                        cmd.arg(self.t().dir());
                    }
                    cmd.spawn()
                });
                if let Err(e) = result {
                    self.error(&e.to_string())
                }
            }
            _ => return None,
        }
        Some(true)
    }
    pub fn step(&mut self, n: i32) {
        self.extra.index = self
            .extra
            .index
            .saturating_add_signed(n as isize)
            .min(self.extra.len().saturating_sub(1));
        self.repaint()
    }
    pub fn page(&mut self, p: Page) {
        if let Some(d) = self.dev.as_mut() {
            d.focus = false
        }
        self.settings = false;
        self.extra.mode = Some(p);
        self.tip = false;
        unsafe {
            KillTimer(self.w, 55);
        }
        self.extra.message.clear();
        self.hits.clear();
        set(self.edits[2], "");
        self.layout();
        self.refine();
        unsafe {
            SetFocus(if p.input() { self.edits[2] } else { self.w });
        }
    }
    fn dismiss(&mut self) {
        self.extra.mode = None;
        self.extra.paths = vec![];
        self.extra.token.fetch_add(1, Relaxed);
        self.hits.clear();
        self.layout();
        unsafe {
            SetFocus(self.w);
        }
        self.repaint()
    }
    pub fn refine(&mut self) {
        let id = self.extra.token.fetch_add(1, Relaxed) + 1;
        let s = text(self.edits[2]).to_lowercase();
        let e = &mut self.extra;
        e.index = 0;
        e.pending = false;
        e.missed = 0;
        e.paths.clear();
        match e.mode {
            Some(Recent) => e.paths.clone_from(&e.cfg.recent),
            Some(Quick) => {
                let mut seen = std::collections::HashSet::new();
                for p in self
                    .tabs
                    .iter()
                    .map(|t| &t.history[t.pos])
                    .chain(&self.pins)
                    .chain(&e.cfg.recent)
                    .chain(e.cfg.groups.iter().map(|x| &x.1))
                    .chain(self.side.iter().map(|x| &x.0))
                {
                    if seen.insert(p) && search::fuzzy(&p.to_string_lossy().to_lowercase(), &s) {
                        e.paths.push(p.clone())
                    }
                }
            }
            Some(Deep) if !s.trim().is_empty() => {
                e.pending = true;
                search::recursive(self, id, search::Query::new(&s))
            }
            _ => (),
        }
        self.repaint()
    }
    pub fn results(&mut self, b: search::Batch) {
        if b.id == self.extra.token.load(Relaxed) {
            self.extra.paths.extend(b.paths);
            self.extra.pending = !b.done;
            self.extra.missed = b.missed;
            self.repaint()
        }
    }
    pub fn feature_tick(&mut self) {
        self.next_job();
        let m = &self.extra.manager;
        let delay = if m.active.is_some() {
            200
        } else if self.extra.cfg.fast && unsafe { GetForegroundWindow() != self.w } {
            1200
        } else {
            300
        };
        if delay != self.extra.timer {
            unsafe {
                SetTimer(self.w, 58, delay, None);
            }
            self.extra.timer = delay
        }
        if let Some(p) = &m.active {
            let conflict = p.conflict.lock().unwrap().is_some();
            if conflict
                && !m.notified
                && !self.overlay()
                && !self.settings
                && self.notice.is_none()
                && self.dialog.is_none()
            {
                self.extra.manager.notified = true;
                self.page(Transfers)
            } else if !conflict {
                self.extra.manager.notified = false
            }
            if self.extra.mode == Some(Transfers) {
                self.repaint()
            }
        }
    }
    pub fn hub(&mut self, cmd: Cmd) {
        if let Err(e) = self.do_hub(cmd) {
            self.extra.message = e.to_string()
        }
        self.repaint()
    }
    fn do_hub(&mut self, cmd: Cmd) -> io::Result<()> {
        let mode = self.extra.mode;
        let c = &mut self.extra.cfg;
        match cmd {
            Cmd::Show(p) => self.page(p),
            Cmd::Close => {
                self.dismiss();
                if mode == Some(Features) {
                    self.toggle_settings()
                }
            }
            Cmd::Toggle(i) => {
                match i {
                    0 => c.search = !c.search,
                    1 => c.nav = !c.nav,
                    2 if self.extra.manager.active.is_none() => c.transfers = !c.transfers,
                    2 => return Err(io::Error::other("Finish transfers first")),
                    3 => c.profiles = !c.profiles,
                    4 => c.style = !c.style,
                    5 => {
                        c.fast = !c.fast;
                        if !c.fast {
                            self.extra.pool = Default::default();
                        }
                        self.extra.buffer.clear()
                    }
                    6 => c.compact = !c.compact,
                    7 => {
                        c.font = match c.font {
                            0 => 2,
                            2 => -1,
                            _ => 0,
                        }
                    }
                    8 => c.accent = (c.accent + 1) % 4,
                    9..=11 => c.cols[i - 9] = !c.cols[i - 9],
                    _ => (),
                }
                if matches!(i, 4 | 7) {
                    self.update_fonts()
                }
                if matches!(i, 0 | 5) {
                    self.start();
                    self.load_other()
                }
                self.extra.save();
                self.layout()
            }
            Cmd::Remove(i) => {
                if mode == Some(Spaces) {
                    c.spaces.remove(i);
                } else {
                    c.groups.remove(i);
                }
                self.extra.save();
                self.step(0);
                self.hits.clear()
            }
            Cmd::Submit if matches!(mode, Some(Save | Add | Import | Export)) => {
                let s = text(self.edits[2]);
                let s = s.trim();
                if s.is_empty() {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                match mode {
                    Some(Add) => {
                        let p = self.t().dir().to_owned();
                        let v = &mut self.extra.cfg.groups;
                        let item = (s.to_owned(), p);
                        if !v.contains(&item) {
                            v.push(item);
                            v.sort()
                        }
                        self.page(Groups)
                    }
                    Some(Save) => {
                        let profile = self.profile(s.into());
                        let v = &mut self.extra.cfg.spaces;
                        v.retain(|p| p.name != s);
                        v.push(profile);
                        self.page(Spaces)
                    }
                    Some(Export) => {
                        use std::io::Write;
                        let bytes = serde_json::to_vec_pretty(&self.profile("Imported".into()))?;
                        fs::File::create_new(s)?.write_all(&bytes)?;
                        self.page(Spaces)
                    }
                    _ => {
                        if fs::metadata(s)?.len() > 1048576 {
                            return Err(io::ErrorKind::InvalidData.into());
                        }
                        self.apply_space(serde_json::from_slice(&fs::read(s)?)?)?;
                        self.dismiss();
                        self.start();
                        self.load_other()
                    }
                }
                self.extra.save()
            }
            Cmd::Submit | Cmd::Pick(_) => {
                let i = if let Cmd::Pick(n) = cmd {
                    n
                } else {
                    self.extra.index
                };
                if mode == Some(Spaces) {
                    if let Some(p) = c.spaces.get(i).cloned() {
                        self.apply_space(p)?;
                        self.dismiss();
                        self.start();
                        self.load_other()
                    }
                } else if let Some(mut p) = if mode == Some(Groups) {
                    c.groups.get(i).map(|g| g.1.clone())
                } else {
                    self.extra.paths.get(i).cloned()
                } {
                    self.dismiss();
                    let file = if p.is_file() {
                        let f = p.clone();
                        p.pop();
                        Some(f)
                    } else {
                        None
                    };
                    self.open(p, false);
                    if let Some(f) = file {
                        self.extra.reveal = Some(f);
                    }
                }
            }
            Cmd::Divider(_) => (),
            _ => {
                if let Some(p) = &self.extra.manager.active {
                    match cmd {
                        Cmd::Pause => p.pause(),
                        Cmd::Cancel => p.cancel.store(true, Relaxed),
                        Cmd::Decision(n) => {
                            if p.conflict.lock().unwrap().is_some() {
                                p.decision.store(n, Relaxed);
                            }
                            self.hits.clear();
                            self.extra.manager.notified = false
                        }
                        _ => (),
                    }
                }
            }
        }
        Ok(())
    }
    pub fn row_height(&self) -> i32 {
        if self.extra.cfg.style && self.extra.cfg.compact {
            28
        } else {
            36
        }
    }
}

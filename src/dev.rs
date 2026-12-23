use super::*;
use commands::{Config, Custom};
use compare::View;
#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Palette,
    Base(Act),
    Status,
    Stage,
    Unstage,
    Commit,
    Pull,
    Push,
    Log,
    Remote,
    Compare,
    External(bool),
    White,
    Next(bool),
    Close,
    Shell(usize),
    Show,
    Tab(usize),
    Kill,
    Max,
    Follow,
    Grip,
    Focus,
    Copy,
    Manage,
    Add,
    Edit(usize),
    Remove(usize),
    Import,
    Export,
    Run(usize),
    Pick(usize),
    Submit,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Palette,
    Manage,
    Edit(usize),
    Message,
    Import,
    Export,
}
pub struct EntryCmd {
    pub name: String,
    pub keys: String,
    pub op: Tool,
}
pub enum ResultMsg {
    Repo(u64, PathBuf, Result<git::Repo, String>),
    Job(Result<View, String>),
    Url(Result<String, String>),
}
#[derive(Default)]
pub struct Dev {
    pub targets: Vec<Tool>,
    pub config: Config,
    pub repo: git::Repo,
    cache: std::collections::VecDeque<(PathBuf, Instant, git::Repo)>,
    pub dir: PathBuf,
    pub pending: bool,
    pub serial: u64,
    pub error: String,
    pub mode: Option<Mode>,
    pub rows: Vec<EntryCmd>,
    pub selected: usize,
    pub view: Option<View>,
    pub working: bool,
    pub terms: Vec<term::Session>,
    pub active: usize,
    pub height: i32,
    pub shown: bool,
    pub focus: bool,
    pub max: bool,
    pub resizing: bool,
    pub selecting: bool,
    pub selection: Option<(usize, usize)>,
    pub high: u16,
    pub next_check: Option<Instant>,
    pub changed: bool,
}
impl Dev {
    pub fn new() -> Box<Self> {
        Box::new(Self {
            height: 238,
            config: Config::load(),
            ..Default::default()
        })
    }
    pub fn command(&self, mode: Mode, query: &str) -> Vec<EntryCmd> {
        use Tool::*;
        let mut all = vec![];
        let mut add = |name: &str, keys: &str, op| {
            all.push(EntryCmd {
                name: name.into(),
                keys: keys.into(),
                op,
            })
        };
        if mode == Mode::Palette {
            for (name, hint, op) in [
                ("Git: Status", "", Status),
                ("Git: Stage selection", "", Stage),
                ("Git: Unstage selection", "", Unstage),
                ("Git: Commit staged changes", "", Commit),
                ("Git: Pull (fast-forward only)", "", Pull),
                ("Git: Push", "", Push),
                ("Git: History", "", Log),
                ("Git: Open on GitHub", "", Remote),
                ("Compare: Selected files", "Ctrl+Shift+F", Compare),
                ("Compare: WinMerge", "", External(false)),
                ("Compare: Beyond Compare", "", External(true)),
                ("Terminal: Toggle", "Ctrl+\x60", Show),
                ("Terminal: New PowerShell", "", Shell(0)),
                ("Terminal: New CMD", "", Shell(1)),
                ("Terminal: New Git Bash", "", Shell(2)),
                ("Terminal: Follow folders", "", Follow),
                ("Terminal: Maximize / restore", "", Max),
                ("Terminal: Close tab", "", Kill),
                ("Terminal: Copy screen", "Ctrl+Shift+C", Copy),
                ("Custom commands: Manage", "", Manage),
            ] {
                add(name, hint, op)
            }
            for (name, hint, a) in [
                ("File: New folder", "Ctrl+Shift+N", Act::New),
                ("File: Rename", "F2", Act::Rename),
                ("File: Copy path", "Ctrl+Shift+C", Act::CopyPath),
                ("File: Cut", "Ctrl+X", Act::Cut),
                ("File: Copy", "Ctrl+C", Act::Copy),
                ("File: Paste", "Ctrl+V", Act::Paste),
                ("File: Delete", "Del", Act::Trash),
                ("File: Undo", "Ctrl+Z", Act::Undo),
                ("File: Select all", "Ctrl+A", Act::ToggleAll),
                ("View: Toggle checkboxes", "", Act::Checkboxes),
                ("View: Show hidden", "", Act::Hidden),
                ("View: Dual pane", "F6", Act::Split),
                ("View: Switch pane", "Tab", Act::Switch),
                ("View: Theme", "", Act::Theme),
                ("View: Language", "", Act::Lang),
                ("View: Sort by name", "", Act::Sort(0)),
                ("View: Sort by size", "", Act::Sort(1)),
                ("View: Sort by date", "", Act::Sort(2)),
                ("View: Settings", "Ctrl+,", Act::Settings),
                ("Tab: New", "Ctrl+T", Act::Plus),
                ("Tab: Duplicate", "Ctrl+Shift+D", Act::Duplicate),
                ("Tab: Pin / unpin", "Ctrl+Alt+P", Act::PinTab),
                ("Tab: Reopen", "Ctrl+Shift+T", Act::Reopen),
                ("Tab: All tabs", "", Act::All),
                ("Tab: Close", "Ctrl+W", Act::Close(usize::MAX)),
                ("Go: Pin to Quick Access", "", Act::PinHere),
                ("Go: Back", "", Act::Back),
                ("Go: Forward", "", Act::Forward),
                ("Go: Parent", "Backspace", Act::Up),
                ("Go: Edit address", "Ctrl+L", Act::Path),
                ("Go: Filter", "Ctrl+F", Act::Search),
                ("Go: Refresh", "F5", Act::Refresh),
            ] {
                add(name, hint, Base(a))
            }
        } else if mode == Mode::Manage {
            add("New command", "", Add);
            add("Import JSON", "", Import);
            add("Export JSON", "", Export)
        } else {
            return all;
        }
        if mode == Mode::Palette {
            for (i, t) in self.terms.iter().enumerate() {
                add(
                    &format!("Terminal tab {}: {}   {}", i + 1, t.name, t.dir.display()),
                    "",
                    Tab(i),
                );
            }
        }
        for (i, c) in self.config.commands.iter().enumerate() {
            if mode == Mode::Manage {
                add(&format!("Edit   {}", c.name), &c.shortcut, Edit(i));
                add(&format!("Delete   {}", c.name), "", Remove(i))
            } else {
                add(&format!("Run: {}", c.name), &c.shortcut, Run(i))
            }
        }
        let query = query.trim().to_lowercase();
        let mut ranked: Vec<_> = all
            .into_iter()
            .filter_map(|c| {
                commands::fuzzy(&c.name, &query).map(|score| {
                    let priority = if mode == Mode::Palette {
                        self.config
                            .recent
                            .iter()
                            .position(|n| n == &c.name)
                            .unwrap_or(10)
                    } else {
                        0
                    };
                    ((score, priority), c)
                })
            })
            .collect();
        ranked.sort_by_key(|v| v.0);
        ranked.into_iter().map(|v| v.1).collect()
    }
}
impl App {
    pub fn overlay(&self) -> bool {
        self.extra.mode.is_some()
            || self
                .dev
                .as_ref()
                .is_some_and(|d| d.mode.is_some() || d.view.is_some())
    }
    pub fn panel(&self) -> i32 {
        if self.settings || self.overlay() || self.dialog.is_some() || self.notice.is_some() {
            return 0;
        }
        self.dev
            .as_ref()
            .filter(|d| d.shown && !d.terms.is_empty())
            .map_or(0, |d| {
                if d.max {
                    self.height - 108
                } else {
                    d.height.clamp(130, (self.height - 340).max(130))
                }
            })
    }
    pub fn dimensions(&self) -> (u16, u16) {
        (
            ((self.panel() - 52) / 18).max(2) as u16,
            ((self.width - 266) / 9).max(20) as u16,
        )
    }
    pub fn resize_term(&self) {
        if self.panel() > 0 {
            let d = self.dev.as_ref().unwrap();
            let (r, c) = self.dimensions();
            d.terms[d.active].resize(r, c)
        }
    }
    pub fn dev_filter(&mut self) {
        let Some(d) = &mut self.dev else { return };
        if let Some(mode) = d.mode {
            d.selected = 0;
            d.rows = d.command(mode, &text(self.edits[2]));
            self.repaint()
        }
    }
    pub fn input(&mut self, mode: Mode, s: &str) {
        let d = self.dev.as_mut().unwrap();
        d.mode = Some(mode);
        d.focus = false;
        d.view = None;
        set(self.edits[2], s);
        self.dev_filter();
        self.layout();
        unsafe {
            SetFocus(self.edits[2]);
            SendMessageW(self.edits[2], 0xb1, 0, -1);
        }
    }
    fn close_dev(&mut self) {
        let d = self.dev.as_mut().unwrap();
        d.mode = None;
        d.view = None;
        d.rows.clear();
        d.focus = false;
        self.layout();
        self.repaint();
        unsafe {
            SetFocus(self.w);
        }
    }
    pub fn confirm(&self, s: &str) -> bool {
        unsafe {
            MessageBoxW(
                self.w,
                wide(s).as_ptr(),
                wide("TurboFiles • Developer").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
        }
    }
    fn task(&self, f: impl FnOnce() -> ResultMsg + Send + 'static) {
        let (tx, w) = (self.tx.clone(), self.w as usize);
        thread::spawn(move || {
            let _ = tx.send(Event::Developer(Box::new(f())));
            unsafe {
                PostMessageW(w as HWND, WAKE, 0, 0);
            }
        });
    }
    pub fn git_check(&mut self, force: bool) {
        let Some(current) = self.dev.as_ref() else {
            return;
        };
        if !force
            && self.t().dir() == current.dir
            && !current.changed
            && current.next_check.is_some_and(|v| v > Instant::now())
        {
            return;
        }
        let dir = self.t().dir().to_owned();
        let d = self.dev.as_mut().unwrap();
        if dir != d.dir {
            if self.extra.cfg.fast
                && !d.changed
                && !d.pending
                && d.error.is_empty()
                && d.repo.marks.len() <= 1024
            {
                if let Some(deadline) = d.next_check.filter(|v| *v > Instant::now()) {
                    d.cache
                        .push_front((d.dir.clone(), deadline, std::mem::take(&mut d.repo)));
                    d.cache.truncate(6);
                }
            }
            d.dir = dir.clone();
            d.repo = Default::default();
            if !force && self.extra.cfg.fast && !d.pending && !d.working {
                if let Some(i) = d
                    .cache
                    .iter()
                    .position(|(p, t, _)| p == &dir && *t > Instant::now())
                {
                    let (_, deadline, repo) = d.cache.remove(i).unwrap();
                    d.next_check = Some(deadline);
                    d.repo = repo;
                    d.error.clear();
                    d.changed = false;
                    return;
                }
            }
            d.changed = true;
            d.error.clear()
        }
        if force {
            d.changed = true
        }
        if d.pending
            || d.working
            || (!d.changed && d.next_check.is_some_and(|v| v > Instant::now()))
        {
            return;
        }
        d.pending = true;
        d.changed = false;
        d.serial += 1;
        let n = d.serial;
        self.task(move || {
            let result = git::inspect(&dir);
            ResultMsg::Repo(n, dir, result)
        })
    }
    pub fn result(&mut self, res: ResultMsg) {
        let Some(d) = &mut self.dev else { return };
        match res {
            ResultMsg::Repo(n, dir, result) => {
                if n != d.serial {
                    return;
                }
                d.pending = false;
                if d.dir == dir {
                    match result {
                        Ok(r) => {
                            d.repo = r;
                            d.error.clear()
                        }
                        Err(e) => d.error = e,
                    }
                    d.next_check = Some(
                        Instant::now()
                            + std::time::Duration::from_secs(
                                if d.repo.root.as_os_str().is_empty() {
                                    60
                                } else {
                                    12
                                },
                            ),
                    );
                } else {
                    self.git_check(true)
                }
            }
            ResultMsg::Job(result) => {
                d.cache.clear();
                d.working = false;
                d.changed = true;
                if self.dialog.is_none() && !self.settings && d.mode.is_none() {
                    d.view = Some(result.unwrap_or_else(|e| View::log("Developer • Error", &e)));
                    d.focus = false;
                    self.layout();
                    unsafe {
                        SetFocus(self.w);
                    }
                } else {
                    d.error = "Task finished • refresh status".into()
                }
            }
            ResultMsg::Url(url) => {
                d.working = false;
                match url {
                    Ok(url) => unsafe {
                        ShellExecuteW(
                            self.w,
                            wide("open").as_ptr(),
                            wide(url).as_ptr(),
                            null(),
                            null(),
                            SW_SHOWNORMAL,
                        );
                    },
                    Err(e) => self.error(&e),
                }
            }
        }
        self.repaint()
    }
    fn job(&mut self, op: Tool, msg: String) -> Result<(), String> {
        if self.dev.as_ref().unwrap().working {
            return Err("Task in progress".into());
        }
        use Tool::*;
        if !self.dev.as_ref().unwrap().error.is_empty() && op == Status {
            return Err(self.dev.as_ref().unwrap().error.clone());
        }
        let root = self.dev.as_ref().unwrap().repo.root.clone();
        if root.as_os_str().is_empty() {
            return Err("No Git repository ready. Try F5.".into());
        }
        let mut args = match op {
            Stage => vec!["add", "--"],
            Unstage => vec!["reset", "--"],
            Commit => vec!["commit", "-m", msg.trim()],
            Pull => vec!["pull", "--ff-only"],
            Push => vec!["push"],
            Log => vec![
                "log",
                "-150",
                "--date=short",
                "--format=%h    %ad    %an    %s",
            ],
            Remote => vec!["remote", "get-url", "origin"],
            _ => vec!["status", "--short", "--branch", "--ignored=matching"],
        };
        let paths = if matches!(op, Stage | Unstage) {
            self.chosen()
        } else {
            vec![]
        };
        if matches!(op, Stage | Unstage) && paths.is_empty() {
            return Err("Select files or folders first.".into());
        }
        for p in &paths {
            args.push(
                p.strip_prefix(&root)
                    .ok()
                    .and_then(|p| p.to_str())
                    .ok_or("Outside repository")?,
            )
        }
        let title = format!("git {}", args[0]);
        if !matches!(op, Status | Log | Remote)
            && !self.confirm(&format!(
                "{}\n\n{}  ·  {}\n\n{}",
                title,
                root.display(),
                self.dev.as_ref().unwrap().repo.branch,
                args[1..].join(" ").chars().take(900).collect::<String>()
            ))
        {
            return Ok(());
        }
        let args: Vec<String> = args.into_iter().map(String::from).collect();
        self.dev.as_mut().unwrap().working = true;
        self.task(move || {
            let result = git::run(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
            if op == Remote {
                return ResultMsg::Url(
                    result
                        .and_then(|s| git::github(&s).ok_or("Origin is not a GitHub URL.".into())),
                );
            }
            ResultMsg::Job(
                result.map(|s| View::log(&title, if s.trim().is_empty() { "Done" } else { &s })),
            )
        });
        Ok(())
    }
}

impl App {
    pub fn dev_action(&mut self, op: Tool) {
        if self.dev.is_none() {
            return;
        }
        if let Err(e) = self.do_tool(op) {
            self.error(&e)
        }
        self.repaint()
    }
    fn do_tool(&mut self, op: Tool) -> Result<(), String> {
        use Tool::*;
        let d = self.dev.as_mut().unwrap();
        if !matches!(op, Copy | Focus) {
            d.selection = None;
            d.selecting = false
        }
        match op {
            Pick(i) => {
                let Some(row) = d.rows.get(i) else {
                    return Ok(());
                };
                let (name, op) = (row.name.clone(), row.op);
                if d.mode == Some(Mode::Palette) {
                    d.config.recent.retain(|v| v != &name);
                    d.config.recent.insert(0, name);
                    d.config.recent.truncate(8);
                    let _ = d.config.save();
                }
                self.close_dev();
                return self.do_tool(op);
            }
            Palette => self.input(Mode::Palette, ""),
            Manage => {
                if self.settings {
                    self.toggle_settings()
                }
                self.input(Mode::Manage, "")
            }
            Close => self.close_dev(),
            Base(a) => self.action(if a == Act::Close(usize::MAX) {
                Act::Close(self.active)
            } else {
                a
            }),
            Submit => {
                let Some(mode) = d.mode else { return Ok(()) };
                let s = text(self.edits[2]);
                let s = s.trim();
                match mode {
                    Mode::Palette | Mode::Manage => {
                        let i = d.selected;
                        return self.do_tool(Pick(i));
                    }
                    Mode::Message => {
                        if s.is_empty() {
                            return Err("Enter a commit message.".into());
                        }
                        self.close_dev();
                        return self.job(Commit, s.into());
                    }
                    Mode::Export => {
                        let mut f = fs::OpenOptions::new()
                            .create_new(true)
                            .write(true)
                            .open(s.trim_matches('"'))
                            .map_err(|e| e.to_string())?;
                        serde_json::to_writer_pretty(&mut f, &d.config.commands)
                            .map_err(|e| e.to_string())?;
                    }
                    Mode::Edit(_) | Mode::Import => {
                        let mut list = d.config.commands.clone();
                        if let Mode::Edit(i) = mode {
                            let parts: Vec<_> = s.splitn(3, '|').map(str::trim).collect();
                            if parts.len() != 3 {
                                return Err("Name | Ctrl+Alt+K | program arguments".into());
                            }
                            let command = Custom {
                                name: parts[0].into(),
                                shortcut: parts[1].into(),
                                command: parts[2].into(),
                            };
                            if i < list.len() {
                                list[i] = command
                            } else {
                                list.push(command)
                            }
                        } else {
                            let path = Path::new(s.trim_matches('"'));
                            if fs::metadata(path).map_err(|e| e.to_string())?.len() > 1024 * 1024 {
                                return Err("JSON exceeds 1 MiB".into());
                            }
                            let extra: Vec<Custom> = serde_json::from_reader(
                                fs::File::open(path).map_err(|e| e.to_string())?,
                            )
                            .map_err(|e| e.to_string())?;
                            list.extend(extra)
                        }
                        if !commands::valid(&list) {
                            return Err("Check names and shortcuts. Use unique names and Ctrl+Alt+A–Z or 0–9, except P. Leave shortcut blank for none.".into());
                        }
                        d.config.commands = list;
                        d.config.save().map_err(|e| e.to_string())?;
                    }
                }
                self.input(Mode::Manage, "")
            }
            Add => self.input(
                Mode::Edit(usize::MAX),
                "VS Code | Ctrl+Alt+K | code \"{folder}\"",
            ),
            Edit(i) => {
                let c = &d.config.commands[i];
                let s = format!("{} | {} | {}", c.name, c.shortcut, c.command);
                self.input(Mode::Edit(i), &s)
            }
            Remove(i) => {
                let s = format!("Delete command {}?", d.config.commands[i].name);
                if self.confirm(&s) {
                    let d = self.dev.as_mut().unwrap();
                    d.config.commands.remove(i);
                    d.config.save().map_err(|e| e.to_string())?
                }
                self.input(Mode::Manage, "")
            }
            Export | Import => {
                let p = home().join("TurboFiles-commands.json");
                self.input(
                    if op == Export {
                        Mode::Export
                    } else {
                        Mode::Import
                    },
                    &p.to_string_lossy(),
                )
            }
            Run(i) => {
                let c = d
                    .config
                    .commands
                    .get(i)
                    .ok_or("Command unavailable")?
                    .clone();
                let repo = d.repo.root.clone();
                let script = commands::expand(&c.command, self.t().dir(), &self.chosen(), &repo)?;
                if self.confirm(&format!(
                    "Run in PowerShell?\n{}\n\n{}",
                    self.t().dir().display(),
                    script
                )) {
                    self.open_term(0, Some(script))?
                }
            }
            Commit => self.input(Mode::Message, ""),
            Stage | Unstage | Status | Pull | Push | Log | Remote => {
                if d.working {
                    return Err("A task is already running.".into());
                }
                return self.job(op, String::new());
            }
            Next(back) => {
                if let Some(v) = &mut d.view {
                    v.step(back)
                }
            }
            White | Compare | External(_) => {
                if d.working {
                    return Err("A task is already running.".into());
                }
                let (files, white) = if op == White {
                    let v = d.view.as_ref().unwrap();
                    (v.files.clone().unwrap(), !v.white)
                } else {
                    let mut paths = self.chosen();
                    if paths.len() == 1 {
                        if let Some(other) = &self.space.pane {
                            let t = &self.tabs[other.index];
                            if t.selected.len() == 1 {
                                paths.extend(t.selected.iter().cloned())
                            }
                        }
                    }
                    if paths.len() != 2
                        || paths[0] == paths[1]
                        || !paths.iter().all(|p| p.is_file())
                    {
                        return Err("Select two different files, or one file per pane.".into());
                    }
                    ([paths.remove(0), paths.remove(0)], false)
                };
                if let External(beyond) = op {
                    let rel = if beyond {
                        vec![
                            r"Beyond Compare 5\BCompare.exe",
                            r"Beyond Compare 4\BCompare.exe",
                        ]
                    } else {
                        vec![r"WinMerge\WinMergeU.exe"]
                    };
                    for base in ["ProgramFiles", "ProgramFiles(x86)"] {
                        if let Some(base) = std::env::var_os(base) {
                            for name in &rel {
                                let exe = PathBuf::from(&base).join(name);
                                if exe.is_file() {
                                    std::process::Command::new(exe)
                                        .args(&files)
                                        .spawn()
                                        .map_err(|e| e.to_string())?;
                                    return Ok(());
                                }
                            }
                        }
                    }
                    return Err("External compare tool not found in Program Files.".into());
                }
                self.dev.as_mut().unwrap().working = true;
                self.task(move || {
                    ResultMsg::Job(View::load(files, white).map_err(|e| e.to_string()))
                })
            }
            Shell(kind) => self.open_term(kind, None)?,
            Show if d.terms.is_empty() => self.open_term(0, None)?,
            Show => {
                d.shown = !d.shown;
                d.focus = d.shown;
                self.layout()
            }
            Tab(i) => {
                if i < d.terms.len() {
                    d.active = i;
                    d.shown = true;
                    d.focus = true;
                    self.layout()
                }
            }
            Kill => {
                if !d.terms.is_empty() {
                    let i = d.active;
                    let term = d.terms.remove(i);
                    thread::spawn(move || drop(term));
                    d.active = i.min(d.terms.len().saturating_sub(1));
                    d.shown = !d.terms.is_empty();
                    d.focus = d.shown;
                    self.layout()
                }
            }
            Follow => {
                d.config.follow = !d.config.follow;
                d.config.save().map_err(|e| e.to_string())?
            }
            Max => {
                if !d.terms.is_empty() {
                    d.max = !d.max;
                    d.focus = true;
                    d.shown = true;
                    self.layout()
                }
            }
            Grip => {
                d.resizing = true;
                unsafe {
                    SetCapture(self.w);
                }
            }
            Focus => d.focus = true,
            Copy => {
                if let Some(t) = d.terms.get(d.active) {
                    let parser = t.screen.lock().unwrap();
                    let scr = parser.screen();
                    let (r, c) = scr.size();
                    let n = c as usize;
                    let s = if let Some((a, b)) = d.selection.filter(|(a, b)| a != b) {
                        let (a, b) = (a.min(b), a.max(b).min(r as usize * n - 1));
                        scr.contents_between(
                            (a / n) as u16,
                            (a % n) as u16,
                            (b / n) as u16,
                            (b % n + 1) as u16,
                        )
                    } else {
                        scr.contents()
                    };
                    drop(parser);
                    self.copy_text(&[PathBuf::from(s)])
                }
            }
        }
        Ok(())
    }
    pub fn open_term(&mut self, kind: usize, script: Option<String>) -> Result<(), String> {
        let dir = self.t().dir().to_owned();
        let d = self.dev.as_mut().unwrap();
        if d.terms.len() >= 8 {
            return Err("Close a terminal tab first (limit 8).".into());
        }
        let session = term::Session::open(self.w, dir, kind, script, 10, 96)?;
        d.terms.push(session);
        d.active = d.terms.len() - 1;
        d.shown = true;
        d.focus = true;
        unsafe {
            SetFocus(self.w);
        }
        self.layout();
        Ok(())
    }
    pub fn dev_navigation(&mut self) {
        let Some(d) = &self.dev else { return };
        let dir = self.t().dir();
        if d.dir == dir {
            return;
        }
        let follow = d.config.follow && d.shown && !d.terms.is_empty();
        self.git_check(false);
        if follow {
            let dir = self.t().dir().to_owned();
            let d = self.dev.as_mut().unwrap();
            if let Some(i) = d.terms.iter().position(|t| t.dir == dir) {
                d.active = i;
                self.resize_term()
            } else if d.terms.len() < 8 {
                let kind = d.terms[d.active].kind;
                self.dev_action(Tool::Shell(kind))
            }
        }
    }
    pub fn dev_keys(&mut self, k: usize, ctrl: bool, shift: bool) -> Option<bool> {
        use Tool::*;
        let focus = unsafe { GetFocus() };
        let alt = unsafe { GetKeyState(VK_MENU as i32) < 0 };
        let d = self.dev.as_mut()?;
        if self.dialog.is_some() || self.settings {
            return None;
        }
        let op = if let Some(mode) = d.mode {
            match k {
                27 => Close,
                13 => Submit,
                38 | 40 if matches!(mode, Mode::Palette | Mode::Manage) => {
                    d.selected = d
                        .selected
                        .saturating_add_signed(if k == 38 { -1 } else { 1 })
                        .min(d.rows.len().saturating_sub(1));
                    self.repaint();
                    return Some(true);
                }
                _ => return Some(false),
            }
        } else if let Some(v) = &mut d.view {
            match k {
                27 => Close,
                114 => Next(shift),
                37 | 39 => {
                    v.left = v.left.saturating_add_signed(if k == 37 { -8 } else { 8 });
                    self.repaint();
                    return Some(true);
                }
                38 | 40 | 33 | 34 | 35 | 36 => {
                    v.top = match k {
                        36 => 0,
                        35 => v.lines.len().saturating_sub(1),
                        _ => v
                            .top
                            .saturating_add_signed(match k {
                                38 => -1,
                                40 => 1,
                                33 => -15,
                                _ => 15,
                            })
                            .min(v.lines.len().saturating_sub(1)),
                    };
                    self.repaint();
                    return Some(true);
                }
                _ => return Some(true),
            }
        } else if ctrl && shift && k == 80 {
            Palette
        } else if ctrl && k == 192 {
            Show
        } else if ctrl && alt && k == 80 {
            Base(Act::PinTab)
        } else if ctrl && alt {
            let i = d
                .config
                .commands
                .iter()
                .position(|c| commands::key(&c.shortcut) == Some(k))?;
            Run(i)
        } else if d.focus && d.shown && focus == self.w {
            let t = &d.terms[d.active];
            if !matches!(k, 16 | 17 | 67) {
                d.selection = None
            }
            if ctrl && shift && k == 67 {
                Copy
            } else if ctrl && shift && k == 86 {
                if let Some(s) = clipboard::plain(self.w) {
                    if !s.contains(['\r', '\n', '\x1b'])
                        || unsafe {
                            MessageBoxW(
                                self.w,
                                wide("Paste multiple lines into the terminal?").as_ptr(),
                                wide("TurboFiles").as_ptr(),
                                MB_YESNO | MB_DEFBUTTON2,
                            ) == IDYES
                        }
                    {
                        t.send(s.as_bytes())
                    }
                }
                return Some(true);
            } else {
                let seq = match k {
                    27 => "\x1b",
                    8 => "\x7f",
                    9 => "\t",
                    13 => "\r",
                    37 => "\x1b[D",
                    38 => "\x1b[A",
                    39 => "\x1b[C",
                    40 => "\x1b[B",
                    36 => "\x1b[H",
                    35 => "\x1b[F",
                    46 => "\x1b[3~",
                    33 => "\x1b[5~",
                    34 => "\x1b[6~",
                    65..=90 if ctrl => {
                        t.send(&[(k - 64) as u8]);
                        return Some(true);
                    }
                    _ => return Some(false),
                };
                t.send(seq.as_bytes());
                return Some(true);
            }
        } else if ctrl && shift && k == 70 {
            Compare
        } else {
            return None;
        };
        self.dev_action(op);
        Some(true)
    }
    pub fn terminal_char(&mut self, u: u16) -> bool {
        let Some(d) = self
            .dev
            .as_mut()
            .filter(|d| d.focus && d.shown && d.mode.is_none() && d.view.is_none())
        else {
            return false;
        };
        if (0xd800..=0xdbff).contains(&u) {
            d.high = u;
            return true;
        }
        let s = if d.high != 0 {
            String::from_utf16_lossy(&[std::mem::take(&mut d.high), u])
        } else {
            String::from_utf16_lossy(&[u])
        };
        d.terms[d.active].send(s.as_bytes());
        true
    }
}

impl App {
    pub fn dev_wheel(&mut self, p: POINT, delta: i32) -> bool {
        let h = self.panel();
        let Some(d) = &mut self.dev else { return false };
        if let Some(v) = &mut d.view {
            v.top = v
                .top
                .saturating_add_signed(delta as isize)
                .min(v.lines.len().saturating_sub(1))
        } else if d.mode.is_some() {
            d.selected = d
                .selected
                .saturating_add_signed(delta as isize)
                .min(d.rows.len().saturating_sub(1))
        } else if h > 0 && p.x >= 238 && p.y >= self.height - 41 - h {
            d.selection = None;
            let mut s = d.terms[d.active].screen.lock().unwrap();
            let n = s
                .screen()
                .scrollback()
                .saturating_add_signed(-delta as isize);
            s.screen_mut().set_scrollback(n)
        } else {
            return false;
        }
        self.repaint();
        true
    }
}

impl App {
    pub fn term_mouse(&mut self, msg: u32, x: i32, y: i32) -> bool {
        let h = self.panel();
        if h == 0 {
            return false;
        }
        let top = self.height - 41 - h + 47;
        let (rows, cols) = self.dimensions();
        let d = self.dev.as_mut().unwrap();
        let at = (((y - top) / 18).clamp(0, rows as i32 - 1) * cols as i32
            + ((x - 240) / 9).clamp(0, cols as i32 - 1)) as usize;
        if d.selecting && (msg == WM_LBUTTONUP || unsafe { GetCapture() } != self.w) {
            d.selecting = false;
            unsafe {
                if GetCapture() == self.w {
                    ReleaseCapture();
                }
            }
            return true;
        }
        if d.selecting && msg == WM_MOUSEMOVE {
            if let Some((a, b)) = d.selection {
                if at != b {
                    d.selection = Some((a, at));
                    self.repaint()
                }
            }
            return true;
        }
        if msg == WM_LBUTTONDOWN && x >= 238 && y >= top && y < self.height - 41 {
            d.focus = true;
            d.selecting = true;
            d.selection = Some((at, at));
            unsafe {
                SetFocus(self.w);
                SetCapture(self.w);
            }
            self.repaint();
            return true;
        }
        false
    }
}

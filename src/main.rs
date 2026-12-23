#![windows_subsystem = "windows"]
mod clipboard;
mod commands;
mod compare;
mod dev;
mod drag;
mod git;
mod icons;
mod model;
mod quick;
mod selection;
mod shell;
mod state;
mod term;
mod typeahead;
mod ui;
mod undo;
mod workspace;
use model::*;
use std::{
    ffi::OsStr,
    fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::*,
    System::{Com::*, LibraryLoader::*, Time::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}
fn text(w: HWND) -> String {
    unsafe {
        let mut s = vec![0; GetWindowTextLengthW(w) as usize + 1];
        let len = GetWindowTextW(w, s.as_mut_ptr(), s.len() as i32);
        String::from_utf16_lossy(&s[..len as usize])
    }
}
fn set(w: HWND, s: impl AsRef<OsStr>) {
    unsafe {
        SetWindowTextW(w, wide(s).as_ptr());
    }
}
fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").unwrap().into()
}
fn prefs() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("TurboFiles/preferences.txt")
}
fn paths() -> Vec<(PathBuf, &'static str, &'static str, u32)> {
    let mut v = vec![(home(), "Home", "Trang chủ", 0xe80f)];
    for (id, en, vi, icon) in [
        (&FOLDERID_Desktop, "Desktop", "Màn hình nền", 0xe7f4),
        (&FOLDERID_Downloads, "Downloads", "Tải xuống", 0xe896),
        (&FOLDERID_Documents, "Documents", "Tài liệu", 0xe8a5),
        (&FOLDERID_Pictures, "Pictures", "Hình ảnh", 0xeb9f),
        (&FOLDERID_Music, "Music", "Âm nhạc", 0xe8d6),
        (&FOLDERID_Videos, "Videos", "Video", 0xe714),
    ] {
        unsafe {
            let mut p = null_mut();
            if SHGetKnownFolderPath(id, 0, null_mut(), &mut p) == 0 {
                let mut n = 0;
                while *p.add(n) != 0 {
                    n += 1
                }
                let dir = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                CoTaskMemFree(p.cast());
                v.push((dir.into(), en, vi, icon));
            }
        }
    }
    let drives = unsafe { GetLogicalDrives() };
    for i in 0..26 {
        if drives & (1 << i) != 0 {
            v.push((
                format!("{}:\\", (65 + i) as u8 as char).into(),
                "Drive",
                "Ổ đĩa",
                0xeda2,
            ))
        }
    }
    v
}
const WAKE: u32 = WM_APP + 1;
const EDIT: u32 = WM_APP + 2;
const RESIZE: u32 = WM_APP + 3;

// DefWindowProc runs a nested message loop while a window border is dragged.
// Lend it the UI only for the duration of DispatchMessageW. Taking the pointer
// out while painting prevents child-window callbacks reentering the same App.
thread_local! {
    static DISPATCH_UI: std::cell::Cell<*mut App> = const { std::cell::Cell::new(null_mut()) };
}
impl App {
    unsafe fn dispatch(&mut self, msg: &MSG) {
        let previous = DISPATCH_UI.replace(self);
        DispatchMessageW(msg);
        DISPATCH_UI.set(previous);
    }

    unsafe fn paint_window(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(self.w, &mut ps);
        if !dc.is_null() && IsIconic(self.w) == 0 {
            let mut client = RECT::default();
            GetClientRect(self.w, &mut client);
            if client.right != self.width || client.bottom != self.height {
                self.layout();
            }
            self.paint(dc, false);
        }
        EndPaint(self.w, &ps);
    }
}

static NIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
unsafe extern "system" fn proc(w: HWND, msg: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            (*(b as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 940, y: 540 };
            0
        }
        WM_CLOSE => {
            PostMessageW(w, WM_CLOSE, 0, 0);
            0
        }
        WM_SIZE if a == SIZE_MINIMIZED as usize => 0,
        WM_SIZE | WM_PAINT => {
            let ptr = DISPATCH_UI.replace(null_mut());
            if !ptr.is_null() && (*ptr).w == w {
                let app = &mut *ptr;
                if msg == WM_SIZE {
                    app.layout();
                    app.repaint();
                    DISPATCH_UI.set(ptr);
                    UpdateWindow(w);
                } else {
                    app.paint_window();
                    DISPATCH_UI.set(ptr);
                }
                return 0;
            }
            DISPATCH_UI.set(ptr);
            if msg == WM_SIZE {
                PostMessageW(w, RESIZE, 0, 0);
                0
            } else {
                DefWindowProcW(w, msg, a, b)
            }
        }
        WM_EXITSIZEMOVE => {
            PostMessageW(w, RESIZE, 0, 0);
            0
        }
        WM_COMMAND if a >> 16 == EN_CHANGE as usize => {
            PostMessageW(w, EDIT, a & 65535, 0);
            0
        }
        WM_CTLCOLOREDIT => {
            let dc = a as HDC;
            let dark = NIGHT.load(std::sync::atomic::Ordering::Relaxed);
            let bg = if dark { 0x271e1a } else { 0xffffff };
            SetTextColor(dc, if dark { 0xf8efea } else { 0x3d281a });
            SetBkColor(dc, bg);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as isize
        }
        WM_ERASEBKGND => 1,
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(w, msg, a, b),
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Hub(features::Cmd),
    Developer(usize),
    Split,
    Other,
    OtherRow(usize),
    Switch,
    Duplicate,
    PinTab,
    Checkboxes,
    CopyPath,
    Terminal,
    None,
    Side(usize),
    PinHere,
    Pinned(usize),
    Unpin(usize),
    Tab(usize),
    Close(usize),
    Plus,
    All,
    Theme,
    Lang,
    Back,
    Forward,
    Up,
    Refresh,
    Path,
    Search,
    New,
    Cut,
    Copy,
    Paste,
    Rename,
    Trash,
    Hidden,
    Sort(usize),
    Row(usize),
    ToggleAll,
    Settings,
    OptionAt(usize),
    Crumb(usize),
    Ancestors,
    Undo,
    Reopen,
    Ok,
    Cancel,
    Scroll,
}
mod engine;
mod features;
mod search;
mod transfer;
enum Event {
    Patch(u64, io::Result<Vec<(PathBuf, Option<Entry>)>>),
    Results(search::Batch),
    Transferred(undo::Outcome, usize),
    Developer(Box<dev::ResultMsg>),
    Other(u64, Box<workspace::Pane>),
    Disks(Vec<(PathBuf, u64, u64)>),
    Undone(Vec<undo::Undo>, Option<String>),
    Shell(u64, shell::Request, i32),
    Scan(u64, io::Result<Vec<Entry>>, Option<state::Watch>),
    Updated(u64, usize, bool, io::Result<Vec<Entry>>),
    Icon(std::ffi::OsString, Option<icons::Icon>),
    Dropped(Vec<PathBuf>, PathBuf, bool),
    Done(undo::Outcome),
}
struct App {
    extra: features::Extras,
    dev: Option<Box<dev::Dev>>,
    space: workspace::Workspace,
    w: HWND,
    edits: [HWND; 3],
    fonts: [HFONT; 6],
    width: i32,
    height: i32,
    tabs: Vec<Tab>,
    active: usize,
    side: Vec<(PathBuf, &'static str, &'static str, u32)>,
    offset: usize,
    pins: Vec<PathBuf>,
    data: Vec<Entry>,
    rows: Vec<usize>,
    hits: Vec<(RECT, Act)>,
    hover: Act,
    tip: bool,
    dark: bool,
    vi: bool,
    checkboxes: bool,
    hidden: bool,
    clip: Option<(Vec<PathBuf>, bool)>,
    sweep: Option<selection::Sweep>,
    typeahead: typeahead::TypeAhead,
    dialog: Option<Option<PathBuf>>,
    notice: Option<ui::Notice>,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    generation: u64,
    loading: bool,
    busy: bool,
    drag: bool,
    err: String,
    settings: bool,
    options: state::Options,
    closed: Vec<(usize, Tab)>,
    address: bool,
    icons: icons::Icons,
    refreshing: bool,
    watch: Option<state::Watch>,
    clip_seq: u32,
    undo: Vec<Vec<undo::Undo>>,
    pending_drag: Option<(usize, i32, i32)>,
}
impl App {
    fn t(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn tm(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    fn l<'a>(&self, en: &'a str, vi: &'a str) -> &'a str {
        if self.vi {
            vi
        } else {
            en
        }
    }
    fn title(&self, p: &Path) -> String {
        if let Some((_, a, b, _)) = self.side.iter().find(|x| x.0 == p) {
            if *a != "Drive" {
                return self.l(a, b).into();
            }
        }
        p.file_name()
            .unwrap_or(p.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
    fn repaint(&self) {
        unsafe {
            InvalidateRect(self.w, null(), 0);
        }
    }
    fn error(&mut self, msg: &str) {
        self.prompt(ui::Notice::error(msg));
    }
    fn theme(&self) {
        NIGHT.store(self.dark, std::sync::atomic::Ordering::Relaxed);
        unsafe {
            DwmSetWindowAttribute(self.w, 20, &(self.dark as i32) as *const _ as _, 4);
            for e in self.edits {
                InvalidateRect(e, null(), 1);
            }
        }
    }
    fn sync(&self) {
        set(self.edits[0], self.t().dir());
        set(self.edits[1], &self.t().query);
        set(
            self.w,
            format!("{}  —  TurboFiles", self.title(self.t().dir())),
        );
        unsafe {
            SendMessageW(
                self.edits[1],
                0x1501,
                0,
                wide(self.l("Filter by name", "Lọc theo tên")).as_ptr() as isize,
            );
        }
    }
    fn start(&mut self) {
        self.extra.reveal = None;
        self.dev_navigation();
        self.typeahead.clear();
        self.address = false;
        self.loading = true;
        self.layout();
        self.pending_drag = None;
        self.watch = None;
        self.refreshing = false;
        drag::clear();
        self.sync();
        self.stop_sweep();
        self.hits.clear();
        self.drag = false;
        self.generation += 1;
        self.data = Vec::new();
        self.rows = Vec::new();
        self.err.clear();
        let (dir, id, tx, hw) = (
            self.t().dir().to_owned(),
            self.generation,
            self.tx.clone(),
            self.w as usize,
        );
        let auto = self.options.auto;
        let mut sort = Tab::new(PathBuf::new());
        sort.col = self.t().col;
        sort.rev = self.t().rev;
        let fast = self.extra.cfg.fast;
        let gen = self.extra.gen.clone();
        gen.store(id, std::sync::atomic::Ordering::Release);
        self.extra.pool.run(fast, move || {
            if gen.load(std::sync::atomic::Ordering::Acquire) != id {
                return;
            }
            let watch = if auto {
                state::Watch::optimized(&dir, fast)
            } else {
                None
            };
            let mut result = model::scan_until(&dir, || {
                gen.load(std::sync::atomic::Ordering::Relaxed) != id
            });
            if let Ok(v) = &mut result {
                sort.sort(v);
            }
            let _ = tx.send(Event::Scan(id, result, watch));
            unsafe {
                PostMessageW(hw as HWND, WAKE, 0, 0);
            }
        });
        self.repaint();
    }
    fn filter(&mut self) {
        self.typeahead.clear();
        self.rows = self
            .t()
            .filter(&self.data, self.hidden, self.extra.cfg.search);
        self.stop_sweep();
        let t = &mut self.tabs[self.active];
        if !self.loading && !t.selected.is_empty() {
            t.selected = self
                .rows
                .iter()
                .map(|&i| &self.data[i].path)
                .filter(|p| t.selected.contains(*p))
                .cloned()
                .collect();
            t.selected_bytes = self
                .rows
                .iter()
                .map(|&i| &self.data[i])
                .filter(|f| t.selected.contains(&f.path))
                .map(|f| f.size)
                .sum();
            t.anchor = self
                .rows
                .iter()
                .position(|&i| t.selected.contains(&self.data[i].path));
            t.lead = t.anchor;
        }
        self.scroll(0);
        self.repaint()
    }
    fn complete(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Transferred(out, n) => self.finish_transfer(out, n),
                Event::Results(b) => self.results(b),
                Event::Patch(id, r) if id == self.generation => {
                    self.refreshing = false;
                    if let Ok(ch) = r {
                        let keys: std::collections::HashSet<_> =
                            ch.iter().map(|(p, _)| p).collect();
                        self.data.retain(|e| !keys.contains(&e.path));
                        self.data.extend(ch.into_iter().filter_map(|(_, e)| e));
                        self.tabs[self.active].sort(&mut self.data);
                        self.filter()
                    } else {
                        self.start()
                    }
                }
                Event::Developer(msg) => self.result(*msg),
                Event::Other(epoch, p) => self.receive_other(epoch, *p),
                Event::Disks(v) => {
                    self.space.disk_pending = false;
                    self.space.disks = v;
                    self.repaint()
                }
                Event::Scan(id, r, watch) if id == self.generation => {
                    self.watch = watch;
                    self.loading = false;
                    match r {
                        Ok(v) => {
                            self.track_folder();
                            self.data = v;
                            self.filter();
                            if let Some(path) = self.extra.reveal.take() {
                                if let Some(i) =
                                    self.rows.iter().position(|&i| self.data[i].path == path)
                                {
                                    self.pick(i, false, false, false);
                                    self.tm().top = i.saturating_sub(self.capacity() / 2);
                                    self.scroll(0)
                                }
                            }
                        }
                        Err(e) => {
                            self.err = e.to_string();
                            self.tm().clear_selection();
                            self.repaint()
                        }
                    }
                }
                Event::Shell(id, req, code) => self.shell_result(id, req, code),
                Event::Icon(key, icon) => {
                    self.icons.loaded(key, icon);
                    self.repaint()
                }
                Event::Updated(id, col, rev, result) if id == self.generation => {
                    self.refreshing = false;
                    if let Some(d) = &mut self.dev {
                        d.changed = true
                    }
                    if self.sweep.is_some() || self.pending_drag.is_some() {
                        self.start();
                        continue;
                    }
                    match result {
                        Ok(mut v) => {
                            if (col, rev) != (self.t().col, self.t().rev) {
                                self.t().sort(&mut v);
                            }
                            self.data = v;
                            self.err.clear();
                            self.filter()
                        }
                        Err(e) => {
                            self.err = e.to_string();
                            self.data.clear();
                            self.filter()
                        }
                    }
                }
                Event::Dropped(paths, dir, cut) => {
                    if !self.busy {
                        self.begin_transfer(paths, dir, cut, None)
                    }
                }
                Event::Undone(items, err) => {
                    self.busy = false;
                    self.load_other();
                    self.remember(items);
                    self.start();
                    if let Some(e) = err {
                        self.error(&e)
                    }
                }
                Event::Done(out) => {
                    self.busy = false;
                    self.load_other();
                    let total = out.total;
                    self.remember(out.undo);
                    let r = out.failed;
                    if let Some(seq) = out.sequence {
                        if clipboard::sequence() == seq {
                            if r.is_empty() {
                                clipboard::clear_cut(self.w, seq);
                                self.clip = None
                            } else {
                                let failed: Vec<_> = r.iter().map(|x| x.0.clone()).collect();
                                if clipboard::write(self.w, &failed, true, Some(seq)).is_ok() {
                                    self.clip = Some((failed, true));
                                    self.clip_seq = clipboard::sequence();
                                }
                            }
                        }
                    }
                    if !r.is_empty() {
                        let details = r
                            .iter()
                            .take(5)
                            .map(|(p, e)| format!("{} — {}", p.display(), e))
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.error(&format!(
                            "{}/{} {}\n\n{}",
                            r.len(),
                            total,
                            self.l("items failed", "mục không thành công"),
                            details
                        ));
                    }
                    self.start()
                }
                _ => (),
            }
        }
    }
    fn open(&mut self, p: PathBuf, tab: bool) {
        if tab {
            self.tabs.push(Tab::new(p));
            self.active = self.tabs.len() - 1;
        } else {
            self.tm().go(p)
        }
        self.start()
    }
    fn choose(&mut self, n: usize) {
        if n < self.tabs.len() {
            if self.space.pane.as_ref().is_some_and(|p| p.index == n) {
                self.activate_other();
                return;
            }
            self.active = n;
            self.start()
        }
    }
    fn close(&mut self, n: usize) {
        if n >= self.tabs.len() || self.tabs[n].pinned {
            return;
        }
        if self.tabs.len() == 1 {
            self.quit();
            return;
        }
        if self
            .space
            .pane
            .as_ref()
            .is_some_and(|p| p.index == n || n == self.active)
        {
            self.space.pane = None
        }
        if let Some(p) = &mut self.space.pane {
            if p.index > n {
                p.index -= 1
            }
        }
        self.hits.clear();
        drag::clear();
        let removed = self.tabs.remove(n);
        if self.closed.len() >= 20 {
            self.closed.remove(0);
        }
        self.closed.push((n, removed));
        if n < self.active {
            self.active -= 1
        } else if n == self.active {
            self.choose(n.min(self.tabs.len() - 1))
        }
    }
    fn quit(&mut self) {
        if self.extra.manager.active.is_some() {
            self.page(features::Page::Transfers);
            return;
        }
        self.extra.save();
        if self.dev.as_ref().is_some_and(|d| d.working) {
            self.error("Wait for the Developer task to finish.");
            return;
        }
        if self.dev.as_ref().is_some_and(|d| !d.terms.is_empty())
            && !self.confirm("Close all integrated terminal sessions?")
        {
            return;
        }
        if self.busy {
            self.error(self.l(
                "Wait for the operation to finish.",
                "Hãy chờ thao tác hoàn tất.",
            ))
        } else {
            unsafe {
                self.save_session();
                windows_sys::Win32::System::Ole::RevokeDragDrop(self.w);
                DestroyWindow(self.w);
            }
        }
    }
    fn scroll(&mut self, delta: i32) {
        let max = self.rows.len().saturating_sub(self.capacity());
        self.tm().top = self.t().top.saturating_add_signed(delta as isize).min(max);
    }
    fn selected(&self) -> Option<PathBuf> {
        if self.loading || self.t().selected.len() != 1 {
            None
        } else {
            self.t().selected.iter().next().cloned()
        }
    }
    fn launch(&mut self, new: bool) {
        if let Some(p) = self.selected() {
            if p.is_dir() {
                self.open(p, new)
            } else if !new {
                unsafe {
                    if ShellExecuteW(
                        self.w,
                        wide("open").as_ptr(),
                        wide(&p).as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    ) as usize
                        <= 32
                    {
                        self.error(self.l("Cannot open file", "Không mở được tệp"))
                    }
                }
            }
        }
    }
    fn menu(&mut self, tabs: bool) {
        unsafe {
            let menu = CreatePopupMenu();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            if tabs {
                for (i, t) in self.tabs.iter().enumerate() {
                    AppendMenuW(
                        menu,
                        if i == self.active { MF_CHECKED } else { 0 },
                        i + 1,
                        wide(t.dir().to_string_lossy().replace('&', "&&")).as_ptr(),
                    );
                }
            } else {
                for (i, (en, vi)) in [
                    ("Open in new tab", "Mở trong thẻ mới"),
                    ("Cut", "Cắt"),
                    ("Copy", "Sao chép"),
                    ("Rename", "Đổi tên"),
                    ("Delete", "Xóa"),
                ]
                .iter()
                .enumerate()
                {
                    if i == 3 && self.selected().is_none() {
                        continue;
                    }
                    if i != 0 || self.selected().is_some_and(|p| p.is_dir()) {
                        AppendMenuW(menu, 0, i + 1, wide(self.l(en, vi)).as_ptr());
                    }
                }
            }
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.w,
                null(),
            );
            DestroyMenu(menu);
            if id > 0 {
                if tabs {
                    self.choose(id as usize - 1)
                } else if id == 1 {
                    self.launch(true)
                } else {
                    self.action([Act::Cut, Act::Copy, Act::Rename, Act::Trash][id as usize - 2])
                }
            }
        }
    }
    fn name(&mut self, old: Option<PathBuf>) {
        set(
            self.edits[2],
            old.as_ref()
                .and_then(|p| p.file_name())
                .unwrap_or(OsStr::new(self.l("New folder", "Thư mục mới"))),
        );
        self.dialog = Some(old);
        self.layout();
        unsafe {
            SetFocus(self.edits[2]);
            SendMessageW(self.edits[2], 0xb1, 0, -1);
        }
    }
    fn finish(&mut self, ok: bool) {
        if !self.space.batch.is_empty() {
            if ok {
                self.rename_many(text(self.edits[2]))
            } else {
                self.space.batch.clear()
            }
        } else if ok {
            let result =
                target(self.t().dir(), &text(self.edits[2])).and_then(|dst| match &self.dialog {
                    Some(Some(src)) => {
                        rename(src, &dst)?;
                        Ok(undo::Undo::moved(src.clone(), dst).ok())
                    }
                    _ => {
                        fs::create_dir(&dst)?;
                        Ok(undo::Undo::created(dst).ok())
                    }
                });
            if let Err(e) = result {
                self.error(&e.to_string());
                return;
            }
            if let Ok(Some(item)) = result {
                self.remember(vec![item])
            }
            self.start()
        }
        self.dialog = None;
        self.layout();
        unsafe {
            SetFocus(self.w);
        }
    }
    fn trash(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if !self.prompt(ui::Notice::trash(&paths)) {
            return;
        }
        let mut items = paths
            .iter()
            .filter_map(|p| undo::Undo::deleted(p).ok())
            .collect::<Vec<_>>();
        let result = undo::recycle(self.w, &paths);
        items.retain(|item| item.missing());
        self.remember(items);
        if let Err(e) = result {
            if e.kind() != io::ErrorKind::Interrupted {
                self.error(&e.to_string())
            }
        }
        self.start()
    }
    fn action(&mut self, a: Act) {
        self.typeahead.clear();
        self.tip = false;
        unsafe {
            KillTimer(self.w, 55);
        }
        use Act::*;
        if let Hub(cmd) = a {
            self.hub(cmd);
            return;
        }
        if self.dialog.is_some() {
            match a {
                Ok => self.finish(true),
                Cancel => self.finish(false),
                _ => (),
            }
            self.repaint();
            return;
        }
        unsafe {
            SetFocus(self.w);
        }
        if let Developer(i) = a {
            if let Some(op) = self.dev.as_ref().and_then(|d| d.targets.get(i)).copied() {
                self.dev_action(op)
            }
            return;
        }
        if let Some(d) = &mut self.dev {
            d.focus = false;
        }
        if self.address && a != Path {
            self.address = false;
            self.layout()
        }
        if self.settings {
            match a {
                OptionAt(i) => self.option(i),
                Settings | Cancel | None => self.toggle_settings(),
                _ => (),
            }
            return;
        }
        match a {
            Split => self.toggle_split(),
            Switch => {
                self.activate_other();
            }
            PinTab => self.tm().pinned = !self.t().pinned,
            Duplicate => self.duplicate(self.active),
            Checkboxes => self.checkboxes = !self.checkboxes,
            CopyPath => {
                let mut paths = self.chosen();
                if paths.is_empty() {
                    paths.push(self.t().dir().into())
                }
                self.copy_text(&paths)
            }
            Terminal if self.dev.is_some() => self.dev_action(dev::Tool::Show),
            Terminal => {
                let dir = self.t().dir().to_owned();
                self.terminal(&dir)
            }
            Settings => self.toggle_settings(),
            Ancestors => self.ancestors_menu(),
            Crumb(i) => {
                if let Some(p) = self.t().dir().ancestors().nth(i) {
                    self.open(p.into(), false)
                }
            }
            Undo if !self.busy => self.undo_last(),
            Reopen => self.reopen(),
            PinHere => self.set_pin(self.t().dir().to_owned(), !self.pinned(self.t().dir())),
            Pinned(i) => {
                if let Some(dir) = self.pins.get(i) {
                    self.open(dir.clone(), false)
                }
            }
            Unpin(i) => {
                if let Some(dir) = self.pins.get(i) {
                    self.set_pin(dir.clone(), false)
                }
            }
            Side(i) => self.open(self.side[i].0.clone(), false),
            Tab(i) => self.choose(i),
            Close(i) => self.close(i),
            Plus => self.open(home(), true),
            All => self.menu(true),
            Theme | Lang => {
                if a == Theme {
                    self.dark = !self.dark;
                    self.theme()
                } else {
                    self.vi = !self.vi
                }
                self.save_options();
                self.sync()
            }
            Back | Forward => {
                let n = self
                    .t()
                    .pos
                    .wrapping_add(if a == Back { usize::MAX } else { 1 });
                if n < self.t().history.len() {
                    self.tm().pos = n;
                    self.tm().reset();
                    self.start()
                }
            }
            Up => {
                if let Some(p) = self.t().dir().parent() {
                    self.open(p.into(), false)
                }
            }
            Refresh => {
                self.git_check(true);
                self.start();
                self.load_other();
                self.disks()
            }
            Path | Search => unsafe {
                if a == Path {
                    self.address = true;
                    self.layout();
                }
                let e = self.edits[(a == Search) as usize];
                SetFocus(e);
                SendMessageW(e, 0xb1, 0, -1);
            },
            New if !self.busy => self.name(Option::None),
            Rename if !self.busy => {
                if !self.loading && self.t().selected.len() > 1 {
                    self.space.batch = self.chosen();
                    self.name(Option::None);
                    set(self.edits[2], "{name}-{n}");
                    unsafe {
                        SendMessageW(self.edits[2], 0xb1, 0, -1);
                    }
                } else if let Some(p) = self.selected() {
                    self.name(Some(p))
                }
            }
            Copy | Cut if !self.busy => {
                let paths = self.chosen();
                if !paths.is_empty() {
                    if let Err(e) = clipboard::write(self.w, &paths, a == Cut, Option::None) {
                        self.error(&e.to_string());
                        return;
                    }
                    self.clip_seq = clipboard::sequence();
                    self.clip = Some((paths, a == Cut))
                }
            }
            Paste if !self.busy => match clipboard::read(self.w) {
                Result::Ok((paths, cut, seq)) if !paths.is_empty() => {
                    self.begin_transfer(paths, self.t().dir().to_owned(), cut, cut.then_some(seq))
                }
                Err(e) => self.error(&e.to_string()),
                _ => (),
            },
            Trash if !self.busy => self.trash(self.chosen()),
            Hidden => {
                self.hidden = !self.hidden;
                self.save_options();
                self.load_other();
                self.filter()
            }
            Sort(c) if !self.loading => {
                let t = &mut self.tabs[self.active];
                t.rev = t.col == c && !t.rev;
                t.col = c;
                t.top = 0;
                t.sort(&mut self.data);
                self.filter()
            }
            ToggleAll => {
                if !self.loading && self.t().selected.len() == self.rows.len() {
                    self.tm().clear_selection()
                } else {
                    self.select_all()
                }
            }
            Row(i) => self.pick(i, false, false, false),
            None => self.tm().clear_selection(),
            _ => (),
        }
        self.repaint()
    }

    fn key(&mut self, k: usize) -> bool {
        let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) < 0 };
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) < 0 };
        self.shortcut(k, ctrl, shift)
    }
    fn shortcut(&mut self, k: usize, ctrl: bool, shift: bool) -> bool {
        if let Some(v) = self.feature_key(k, ctrl, shift) {
            return v;
        }
        if let Some(handled) = self.dev_keys(k, ctrl, shift) {
            return handled;
        }
        let focus = unsafe { GetFocus() };
        if ctrl || matches!(k, 33..=40) {
            self.typeahead.clear()
        }
        if self.settings {
            if k == 27 || ctrl && k == 188 {
                self.toggle_settings()
            }
            return true;
        }
        if k == 65 && ctrl {
            if self.edits.contains(&focus) {
                unsafe {
                    SendMessageW(focus, 0xb1, 0, -1);
                }
            } else if self.dialog.is_none() {
                self.select_all()
            }
            return true;
        }
        if self.dialog.is_some() {
            match k {
                13 => self.action(Act::Ok),
                27 => self.action(Act::Cancel),
                _ => return false,
            }
            return true;
        }
        let a = match k {
            117 => Act::Split,
            9 if !ctrl && self.space.pane.is_some() && focus == self.w => Act::Switch,
            68 if ctrl && shift => Act::Duplicate,
            80 if ctrl && shift => Act::PinTab,
            67 if ctrl && shift => Act::CopyPath,
            192 if ctrl => Act::Terminal,
            188 if ctrl => Act::Settings,
            84 if ctrl && shift => Act::Reopen,
            84 if ctrl => Act::Plus,
            87 if ctrl => Act::Close(self.active),
            9 if ctrl => Act::Tab(
                (self.active + if shift { self.tabs.len() - 1 } else { 1 }) % self.tabs.len(),
            ),
            76 if ctrl => Act::Path,
            70 if ctrl => Act::Search,
            116 => Act::Refresh,
            13 if focus == self.edits[0] => {
                let s = text(focus);
                let mut name = s.trim().trim_matches('"').to_owned();
                for (k, v) in std::env::vars() {
                    let token = format!("%{k}%");
                    if name.eq_ignore_ascii_case(&token) {
                        name = v;
                        break;
                    }
                    name = name.replace(&token, &v)
                }
                let p = self.t().dir().join(name);
                match std::path::absolute(&p) {
                    Ok(path) if path.is_dir() => self.open(path, false),
                    _ => self.error(self.l("Folder not found", "Không tìm thấy thư mục")),
                }
                unsafe {
                    SetFocus(self.w);
                }
                return true;
            }
            27 if focus != self.w => {
                self.address = false;
                self.layout();
                self.sync();
                unsafe {
                    SetFocus(self.w);
                }
                return true;
            }
            _ if focus != self.w => return false,
            13 => {
                self.launch(ctrl);
                return true;
            }
            27 => Act::None,
            8 => Act::Up,
            113 => Act::Rename,
            46 => Act::Trash,
            90 if ctrl => Act::Undo,
            67 if ctrl => Act::Copy,
            88 if ctrl => Act::Cut,
            86 if ctrl => Act::Paste,
            78 if ctrl && shift => Act::New,
            38 | 40 | 36 | 35 | 33 | 34 if !self.rows.is_empty() => {
                let i = self.t().lead;
                let cap = self.capacity();
                let last = self.rows.len() - 1;
                let n = match k {
                    36 => 0,
                    35 => last,
                    38 => i.unwrap_or(0).saturating_sub(1),
                    33 => i.unwrap_or(0).saturating_sub(cap),
                    34 => i.unwrap_or(0) + cap,
                    _ => i.map_or(0, |x| x + 1),
                }
                .min(last);
                self.reveal(n);
                self.pick(n, ctrl && shift, shift, false);
                return true;
            }
            _ => return false,
        };
        self.action(a);
        true
    }
    fn check_width(&self) -> i32 {
        if self.checkboxes {
            32
        } else {
            0
        }
    }
    fn mouse(&mut self, msg: u32, x: i32, y: i32) {
        if self.dev.is_some() && self.term_mouse(msg, x, y) {
            return;
        }
        if self.dev.as_ref().is_some_and(|d| d.resizing) {
            if msg == WM_LBUTTONUP || unsafe { GetCapture() } != self.w {
                self.dev.as_mut().unwrap().resizing = false;
                unsafe {
                    ReleaseCapture();
                }
            } else if msg == WM_MOUSEMOVE {
                self.dev.as_mut().unwrap().height =
                    (self.height - 41 - y).clamp(130, (self.height - 340).max(130));
                self.layout();
                self.repaint()
            }
            return;
        }

        if msg != WM_MOUSEMOVE {
            self.typeahead.clear()
        }
        let mut a = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map_or(Act::None, |h| h.1);
        if let Some((i, x0, w)) = self.extra.dragcol {
            if msg == WM_LBUTTONUP || unsafe { GetCapture() } != self.w {
                self.extra.dragcol = None;
                unsafe {
                    ReleaseCapture();
                }
                self.extra.save()
            } else if msg == WM_MOUSEMOVE {
                self.extra.cfg.widths[i] = (w + x0 - x).clamp(60, 480);
                self.repaint()
            }
            return;
        }
        if let Act::Hub(features::Cmd::Divider(i)) = a {
            if msg == WM_LBUTTONDOWN {
                unsafe {
                    SetCapture(self.w);
                }
                self.extra.dragcol = Some((i, x, self.extra.cfg.widths[i]));
                return;
            }
        }
        if self.overlay() && self.dialog.is_none() {
            if msg == WM_LBUTTONDOWN {
                if matches!(a, Act::Developer(_) | Act::Hub(_)) {
                    self.action(a)
                } else {
                    unsafe {
                        SetFocus(self.edits[2]);
                    }
                }
            }
            if msg == WM_MOUSEMOVE && a != self.hover {
                self.hover = a;
                self.repaint()
            }
            return;
        }
        if msg == WM_LBUTTONDOWN && !matches!(a, Act::Developer(_) | Act::Hub(_)) {
            if let Some(d) = &mut self.dev {
                d.focus = false
            }
        }
        if self.panel() > 0
            && x >= 238
            && y >= self.height - 41 - self.panel()
            && msg == WM_RBUTTONUP
        {
            return;
        }
        if let Some((i, start)) = self.space.tab_drag {
            if msg == WM_LBUTTONUP {
                self.space.tab_drag = None;
                unsafe {
                    ReleaseCapture();
                }
                match a {
                    Act::Tab(j) | Act::Close(j) if (x - start).abs() > 5 => self.move_tab(i, j),
                    _ => self.action(Act::Tab(i)),
                }
                return;
            }
            if msg == WM_MOUSEMOVE {
                if self.hover != a {
                    self.hover = a;
                    self.repaint();
                }
                return;
            }
        }
        if let Act::Tab(i) | Act::Close(i) = a {
            if msg == WM_RBUTTONUP {
                self.tab_menu(i);
                return;
            }
            if msg == WM_LBUTTONDOWN && a == Act::Tab(i) {
                self.space.tab_drag = Some((i, x));
                unsafe {
                    SetCapture(self.w);
                }
                return;
            }
        }
        if matches!(
            msg,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONUP | WM_MBUTTONUP
        ) && matches!(a, Act::Other | Act::OtherRow(_))
        {
            if !self.activate_other() {
                return;
            }
            if let Act::OtherRow(n) = a {
                a = Act::Row(n)
            } else {
                return;
            }
        }
        if let Some((n, sx, sy)) = self.pending_drag {
            if msg == WM_MOUSEMOVE && (x - sx).abs().max((y - sy).abs()) > 5 {
                self.pending_drag = None;
                unsafe {
                    if GetCapture() != self.w {
                        return;
                    }
                    ReleaseCapture();
                    if drag::begin(self.w, &self.chosen()).is_err() {
                        self.error(self.l(
                            "Unable to drag this selection.",
                            "Không thể kéo các mục này.",
                        ))
                    }
                }
                self.repaint();
                return;
            }
            if msg == WM_LBUTTONUP {
                self.pending_drag = None;
                self.pick(n, false, false, false);
            }
        }
        if msg == WM_MOUSEMOVE && self.sweep.is_some() {
            self.sweep_to(Some(y));
            return;
        }
        if msg == WM_LBUTTONUP {
            self.stop_sweep();
            self.drag = false;
            unsafe {
                ReleaseCapture();
            }
            return;
        }
        if self.drag || a == Act::Scroll && msg == WM_LBUTTONDOWN {
            self.drag = true;
            unsafe {
                SetCapture(self.w);
            }
            let max = self.rows.len().saturating_sub(self.capacity());
            let h = (self.height - self.panel().min(self.height - 338) - 302).max(1);
            let thumb = (h as usize * self.capacity() / self.rows.len().max(1)).max(26) as i32;
            self.tm().top = ((y - 260 - thumb / 2).max(0) as usize * max
                / (h - thumb).max(1) as usize)
                .min(max);
            self.repaint();
            return;
        }
        match msg {
            WM_MOUSEMOVE => {
                if self.hover != a {
                    let old = self.hover;
                    let partial = self.extra.cfg.fast
                        && !self.tip
                        && matches!((old, a), (Act::Row(_), Act::Row(_)));
                    self.hover = a;
                    self.tip = false;
                    unsafe {
                        KillTimer(self.w, 55);
                        if partial {
                            for (r, b) in &self.hits {
                                if *b == old || *b == a {
                                    InvalidateRect(self.w, r, 0);
                                }
                            }
                            SetTimer(self.w, 55, 600, None);
                            return;
                        }
                        if a != Act::None {
                            SetTimer(self.w, 55, 600, None);
                        }
                    }
                    self.repaint()
                }
            }
            WM_LBUTTONDOWN if matches!(a, Act::Row(_)) => {
                if let Act::Row(n) = a {
                    unsafe {
                        SetFocus(self.w);
                        if x >= self.left_edge() + self.check_width()
                            && (self.space.pane.is_some() || x < self.width - 379)
                            && GetKeyState(VK_CONTROL as i32) >= 0
                            && GetKeyState(VK_SHIFT as i32) >= 0
                            && !self.busy
                        {
                            if !self
                                .rows
                                .get(n)
                                .is_some_and(|&j| self.t().selected.contains(&self.data[j].path))
                            {
                                self.pick(n, false, false, false)
                            }
                            self.pending_drag = Some((n, x, y));
                            SetCapture(self.w);
                            return;
                        }
                        self.pick(
                            n,
                            x < self.left_edge() + self.check_width()
                                || GetKeyState(VK_CONTROL as i32) < 0,
                            GetKeyState(VK_SHIFT as i32) < 0,
                            true,
                        );
                    }
                }
            }
            WM_LBUTTONDOWN => self.action(a),
            WM_LBUTTONDBLCLK
                if x < self.left_edge() + self.check_width() && matches!(a, Act::Row(_)) =>
            {
                if let Act::Row(n) = a {
                    self.pick(n, true, false, false)
                }
            }
            WM_LBUTTONDBLCLK if matches!(a, Act::Row(_)) => {
                self.action(a);
                self.launch(false)
            }
            WM_RBUTTONUP if matches!(a, Act::Pinned(_) | Act::Side(_) | Act::Unpin(_)) => {
                let dir = match a {
                    Act::Side(i) => self.side.get(i).map(|x| &x.0),
                    Act::Pinned(i) | Act::Unpin(i) => self.pins.get(i),
                    _ => None,
                };
                if let Some(dir) = dir {
                    self.pin_menu(dir.clone());
                }
            }
            WM_RBUTTONUP if matches!(a, Act::Row(_)) => {
                if let Act::Row(n) = a {
                    if !self
                        .rows
                        .get(n)
                        .is_some_and(|&j| self.t().selected.contains(&self.data[j].path))
                    {
                        self.action(a)
                    }
                    unsafe {
                        SetFocus(self.w);
                    }
                }
                self.shell_menu(false)
            }
            WM_RBUTTONUP
                if a == Act::None
                    && !self.settings
                    && self.dialog.is_none()
                    && x >= 238
                    && x < self.width - 24
                    && y >= 260
                    && y < self.height - 41 =>
            {
                self.shell_menu(true)
            }
            WM_MBUTTONUP => match a {
                Act::Tab(i) | Act::Close(i) => self.action(Act::Close(i)),
                Act::Pinned(i) => {
                    if let Some(dir) = self.pins.get(i) {
                        self.open(dir.clone(), true)
                    }
                }
                Act::Side(i) => self.open(self.side[i].0.clone(), true),
                Act::Row(_) => {
                    self.action(a);
                    self.launch(true)
                }
                _ => (),
            },
            _ => (),
        }
    }
    unsafe fn run(&mut self) {
        self.restore_session();
        self.restore_args();
        self.layout();
        self.theme();
        if !drag::register(self.w, self.tx.clone()) {
            self.error(self.l("Could not enable drag and drop.", "Không thể bật kéo thả."))
        }
        SetTimer(self.w, 58, 300, None);
        SetTimer(self.w, 59, 60000, None);
        self.disks();
        self.start();
        ShowWindow(
            self.w,
            if cfg!(test) {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOW
            },
        );
        self.repaint();
        #[cfg(test)]
        let mut stage = 0;
        #[cfg(test)]
        SetTimer(self.w, 42, 50, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if !self.overlay()
                && m.message == WM_XBUTTONUP
                && !self.settings
                && self.dialog.is_none()
            {
                self.action(if (m.wParam >> 16) == 1 {
                    Act::Back
                } else {
                    Act::Forward
                });
                continue;
            }
            if m.message == WM_SYSKEYDOWN
                && self.extra.cfg.nav
                && !self.overlay()
                && !self.settings
                && self.dialog.is_none()
                && self.notice.is_none()
                && matches!(m.wParam, 37..=39)
            {
                self.action([Act::Back, Act::Up, Act::Forward][m.wParam - 37]);
                continue;
            }
            if (m.message == WM_KEYDOWN
                || (m.message == WM_SYSKEYDOWN
                    && self.dev.is_some()
                    && GetKeyState(VK_CONTROL as i32) < 0))
                && self.key(m.wParam)
            {
                continue;
            }
            if m.message == WM_MOUSEWHEEL && self.dialog.is_none() && !self.settings {
                let delta = -((m.wParam >> 16) as i16 as i32).signum() * 3;
                let mut p = m.pt;
                ScreenToClient(self.w, &mut p);
                if self.extra.mode.is_some() {
                    self.step(delta.signum() * 3);
                    continue;
                }
                if self.dev_wheel(p, delta) {
                    continue;
                }
                if p.x < 214 {
                    self.offset = self
                        .offset
                        .saturating_add_signed(delta as isize)
                        .min(self.sidebar_limit());
                } else if self.other_at(p.x) && p.y >= 226 {
                    let cap = self.capacity();
                    if let Some(o) = &self.space.pane {
                        let t = &mut self.tabs[o.index];
                        t.top = t
                            .top
                            .saturating_add_signed(delta as isize)
                            .min(o.rows.len().saturating_sub(cap))
                    }
                } else {
                    self.scroll(delta)
                }
                self.repaint();
                continue;
            }
            if m.hwnd == self.w {
                match m.message {
                    term::REDRAW => {
                        if self.panel() > 0 {
                            self.repaint()
                        }
                        continue;
                    }
                    WM_CHAR => {
                        if self.dialog.is_none()
                            && !self.settings
                            && GetFocus() == self.w
                            && self.terminal_char(m.wParam as u16)
                        {
                            continue;
                        }
                        if !self.overlay()
                            && GetFocus() == self.w
                            && GetKeyState(VK_CONTROL as i32) >= 0
                            && GetKeyState(VK_MENU as i32) >= 0
                        {
                            if let Some(ch) = char::from_u32(m.wParam as u32) {
                                self.jump(ch);
                            }
                        }
                        continue;
                    }
                    WM_TIMER if m.wParam == 59 => {
                        self.disks();
                        continue;
                    }
                    WM_TIMER if m.wParam == 58 => {
                        self.feature_tick();
                        if GetCapture() != self.w {
                            self.space.tab_drag = None
                        }
                        if !self.busy
                            && self.dialog.is_none()
                            && self.space.pane.as_ref().is_some_and(|p| {
                                !p.pending && p.watch.as_ref().is_some_and(state::Watch::changed)
                            })
                        {
                            self.load_other()
                        }
                        if self.pending_drag.is_some() && GetCapture() != self.w {
                            self.pending_drag = None
                        }
                        let seq = clipboard::sequence();
                        if seq != self.clip_seq {
                            self.clip_seq = seq;
                            self.clip = None;
                            self.repaint()
                        }
                        if self.address && GetFocus() != self.edits[0] {
                            self.address = false;
                            self.layout();
                            self.repaint()
                        }
                        self.refresh_changes();
                        if !self.settings && !self.loading {
                            self.git_check(false)
                        }
                        continue;
                    }
                    #[cfg(test)]
                    WM_TIMER if m.wParam == 42 => {
                        if self.loading {
                            continue;
                        }
                        assert!(self.err.is_empty(), "{}", self.err);
                        match stage {
                            0 => {
                                assert!(self.rows.len() >= 4);
                                let last = self.rows.len() - 1;
                                let ch = self.data[self.rows[last]].name().chars().next().unwrap();
                                self.jump(ch);
                                assert!(self.selected().is_some());
                                self.reveal(last);
                                assert!(
                                    self.t().top <= last && last < self.t().top + self.capacity()
                                );
                                self.reveal(0);
                                assert!(!self.checkboxes);
                                assert!(!self.hits.iter().any(|(_, a)| *a == Act::ToggleAll));
                                let (r, _) = *self
                                    .hits
                                    .iter()
                                    .find(|(_, a)| *a == Act::Checkboxes)
                                    .unwrap();
                                self.mouse(WM_LBUTTONDOWN, r.left + 5, r.top + 5);
                                self.mouse(WM_LBUTTONUP, r.left + 5, r.top + 5);
                                assert!(self.checkboxes);
                                assert!(self.selected().is_some());
                                let dc = GetDC(self.w);
                                self.paint(dc, false);
                                ReleaseDC(self.w, dc);
                                assert!(self.hits.iter().any(|(_, a)| *a == Act::ToggleAll));
                                self.action(Act::None);
                                self.mouse(WM_LBUTTONDOWN, 250, 272);
                                self.mouse(WM_MOUSEMOVE, 330, 380);
                                assert_eq!(self.chosen().len(), 4);
                                self.mouse(WM_MOUSEMOVE, 330, 312);
                                self.mouse(WM_LBUTTONUP, 330, 312);
                                assert_eq!(self.chosen().len(), 2);
                                self.mouse(WM_LBUTTONDOWN, 250, 272);
                                self.mouse(WM_LBUTTONUP, 250, 272);
                                assert_eq!(self.chosen().len(), 1);
                                self.pick(0, false, false, false);
                                self.pick(3, true, false, false);
                                assert_eq!(self.chosen().len(), 2);
                                self.pick(1, false, true, false);
                                assert_eq!(self.chosen().len(), 3);
                                self.action(Act::Copy);
                                assert_eq!(self.clip.as_ref().unwrap().0.len(), 3);
                                let snapshot = self.chosen();
                                PostMessageW(self.w, WM_KEYDOWN, 13, 0);
                                assert!(!self.prompt(ui::Notice::trash(&snapshot)));
                                PostMessageW(self.w, WM_KEYDOWN, 27, 0);
                                assert!(!self.prompt(ui::Notice::trash(&snapshot[..1])));
                                PostMessageW(self.w, WM_KEYDOWN, 9, 0);
                                PostMessageW(self.w, WM_KEYDOWN, 13, 0);
                                assert!(self.prompt(ui::Notice::tabs(20)));
                                // Click both buttons on a test-only prompt. No Shell operation is called.
                                for (dx, expected) in [(-41, false), (120, true)] {
                                    let x = self.width / 2 + dx;
                                    let y = self.height / 2 + 128 - 44;
                                    let point = ((y << 16) | x) as isize;
                                    PostMessageW(self.w, WM_PAINT, 0, 0);
                                    PostMessageW(self.w, WM_LBUTTONDOWN, 1, point);
                                    PostMessageW(self.w, WM_LBUTTONUP, 0, point);
                                    PostMessageW(self.w, WM_KEYDOWN, 27, 0);
                                    assert_eq!(
                                        self.prompt(ui::Notice::trash(&snapshot[..1])),
                                        expected
                                    );
                                    let mut esc = MSG::default();
                                    PeekMessageW(
                                        &mut esc, self.w, WM_KEYDOWN, WM_KEYDOWN, PM_REMOVE,
                                    );
                                }
                                assert_eq!(snapshot, self.chosen());
                                assert!(self.shortcut(65, true, false));
                                assert_eq!(self.chosen().len(), self.rows.len());
                                self.action(Act::ToggleAll);
                                assert!(self.chosen().is_empty());
                                self.pick(0, false, false, false);
                                self.pick(2, true, false, false);
                                assert!(self.hits.iter().any(|h| h.1 == Act::Plus));
                                let r = self.hits.iter().find(|h| h.1 == Act::Plus).unwrap().0;
                                self.mouse(WM_LBUTTONDOWN, r.left + 3, r.top + 3);
                            }
                            1 => {
                                assert_eq!(self.tabs.len(), 2);
                                self.open(std::env::current_dir().unwrap(), false);
                            }
                            2 => {
                                self.select_all();
                                set(self.edits[1], "cargo.toml");
                            }
                            3 => {
                                assert_eq!(self.rows.len(), 1);
                                assert_eq!(self.chosen().len(), 1);
                                self.action(Act::Row(0));
                                self.action(Act::Copy);
                                self.action(Act::Tab(0));
                            }
                            4 => {
                                assert_eq!(self.active, 0);
                                assert_eq!(self.chosen().len(), 2);
                                self.action(Act::Tab(1));
                            }
                            5 => {
                                assert_eq!(self.rows.len(), 1);
                                assert_eq!(
                                    self.selected().unwrap().file_name().unwrap(),
                                    "Cargo.toml"
                                );
                                self.action(Act::Rename);
                            }
                            6 => {
                                assert!(self.dialog.is_some());
                                self.key(27);
                                self.action(Act::Close(1));
                            }
                            7 => {
                                assert_eq!(self.tabs.len(), 1);
                                self.action(Act::PinTab);
                                self.close(0);
                                assert_eq!(self.tabs.len(), 1);
                                assert!(self.t().pinned);
                                self.action(Act::Duplicate);
                                assert!(!self.t().pinned);
                                assert_eq!(self.tabs[0].dir(), self.t().dir());
                            }
                            8 => {
                                self.move_tab(1, 0);
                                assert_eq!(self.active, 0);
                                assert!(self.tabs[1].pinned);
                                self.action(Act::Split);
                            }
                            9 => {
                                if self.space.pane.as_ref().unwrap().pending {
                                    continue;
                                }
                                // Simulate the nested sizing loop without pumping queued RESIZE.
                                for (width, height) in [(980, 560), (1240, 780), (1040, 640)] {
                                    assert_ne!(
                                        SetWindowPos(
                                            self.w,
                                            null_mut(),
                                            0,
                                            0,
                                            width,
                                            height,
                                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER
                                        ),
                                        0
                                    );
                                    let mut client = RECT::default();
                                    GetClientRect(self.w, &mut client);
                                    self.dispatch(&MSG {
                                        hwnd: self.w,
                                        message: WM_SIZE,
                                        ..Default::default()
                                    });
                                    assert_eq!(
                                        (self.width, self.height),
                                        (client.right, client.bottom)
                                    );
                                    assert!(self.hits.iter().any(|(r, a)| *a == Act::Settings
                                        && r.right == client.right - 24));
                                }
                                assert!(self.activate_other());
                                assert_eq!(self.active, 1);
                                assert!(self.t().pinned);
                                assert!(self.activate_other());
                                assert_eq!(self.active, 0);
                                self.action(Act::Split);
                                self.close(0);
                            }
                            _ => {
                                assert_eq!(self.tabs.len(), 1);
                                assert!(self.dev.is_none());
                                self.option(7);
                                assert!(self.dev.is_some());
                                self.shortcut(80, true, true);
                                assert!(self.overlay());
                                set(self.edits[2], "git hist");
                                self.dev_filter();
                                assert!(self.dev.as_ref().unwrap().rows[0].op == dev::Tool::Log);
                                self.shortcut(27, false, false);
                                assert!(!self.overlay());
                                self.option(7);
                                assert!(self.dev.is_none());
                                use features::{Cmd, Page};
                                self.page(Page::Features);
                                for i in 0..6 {
                                    self.hub(Cmd::Toggle(i));
                                    assert!(!self.extra.cfg.flags()[i]);
                                    self.hub(Cmd::Toggle(i));
                                }
                                self.hub(Cmd::Close);
                                self.toggle_settings();
                                self.shortcut(75, true, false);
                                assert_eq!(self.extra.mode, Some(Page::Quick));
                                self.shortcut(27, false, false);
                                self.page(Page::Save);
                                set(self.edits[2], "Demo");
                                self.hub(Cmd::Submit);
                                assert_eq!(self.extra.cfg.spaces.len(), 1);
                                self.hub(Cmd::Pick(0));
                                assert!(!self.overlay());
                                self.quit();
                            }
                        }
                        stage += 1;
                        continue;
                    }
                    WM_TIMER if m.wParam == 56 => {
                        self.sweep_to(None);
                        continue;
                    }
                    WM_TIMER if m.wParam == 55 => {
                        KillTimer(self.w, 55);
                        self.tip = !self.tip;
                        if self.tip {
                            SetTimer(self.w, 55, 2800, None);
                        }
                        self.repaint();
                        continue;
                    }
                    WM_CLOSE => {
                        self.quit();
                        continue;
                    }
                    WAKE => {
                        self.complete();
                        continue;
                    }
                    EDIT => {
                        if m.wParam == 3 && self.extra.mode.is_some() {
                            self.refine()
                        } else if m.wParam == 3 && self.overlay() {
                            self.dev_filter();
                        }
                        if m.wParam == 2 {
                            let s = text(self.edits[1]);
                            if s != self.t().query {
                                self.tm().query = s;
                                self.tm().top = 0;
                                self.filter()
                            }
                        }
                        continue;
                    }
                    RESIZE => {
                        self.layout();
                        self.repaint();
                        continue;
                    }
                    WM_PAINT => {
                        self.paint_window();
                        continue;
                    }
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK
                    | WM_MBUTTONUP | WM_RBUTTONUP => {
                        self.mouse(
                            m.message,
                            m.lParam as i16 as i32,
                            (m.lParam >> 16) as i16 as i32,
                        );
                        continue;
                    }
                    _ => (),
                }
            }
            TranslateMessage(&m);
            self.dispatch(&m);
        }
    }
}
unsafe fn main_ui() {
    let extra = features::Extras::load();
    if extra.cfg.style {
        use windows_sys::Win32::UI::HiDpi::*;
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED);
    }
    let _ = windows_sys::Win32::System::Ole::OleInitialize(null());
    let instance = GetModuleHandleW(null());
    let name = wide("TurboFilesNative");
    let wc = WNDCLASSW {
        style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
        hInstance: instance,
        lpfnWndProc: Some(proc),
        lpszClassName: name.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(instance, 1 as _),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let w = CreateWindowExW(
        0,
        name.as_ptr(),
        name.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1180,
        760,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    assert!(!w.is_null());
    let fonts = ui::fonts(extra.font());
    let edits = std::array::from_fn(|i| {
        let e = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            10,
            20,
            w,
            (i + 1) as _,
            instance,
            null(),
        );
        SendMessageW(e, WM_SETFONT, fonts[0] as usize, 0);
        e
    });
    let pref = fs::read_to_string(prefs()).unwrap_or_default();
    let (tx, rx) = mpsc::channel();
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .and_then(|p| std::path::absolute(p).ok())
        .unwrap_or_else(home);
    let mut app = App {
        extra,
        dev: (!cfg!(test) && pref.lines().any(|l| l == "developer")).then(dev::Dev::new),
        space: Default::default(),
        w,
        edits,
        fonts,
        width: 1160,
        height: 660,
        tabs: vec![Tab::new(dir)],
        active: 0,
        side: paths(),
        pins: quick::load(&quick::path()).unwrap_or_default(),
        offset: 0,
        data: vec![],
        rows: vec![],
        hits: vec![],
        hover: Act::None,
        tip: false,
        dark: pref.lines().any(|s| s == "dark"),
        vi: pref.lines().any(|s| s == "vi"),
        settings: false,
        options: state::Options::read(&pref),
        closed: vec![],
        address: false,
        icons: icons::Icons::new(w, tx.clone()),
        refreshing: false,
        watch: None,
        clip_seq: 0,
        undo: vec![],
        pending_drag: None,
        checkboxes: false,
        hidden: pref.lines().any(|s| s == "hidden"),
        clip: None,
        sweep: None,
        typeahead: Default::default(),
        dialog: None,
        notice: None,
        tx,
        rx,
        generation: 0,
        loading: false,
        busy: false,
        drag: false,
        err: String::new(),
    };
    #[cfg(test)]
    {
        app.tabs[0] = Tab::new(std::env::current_dir().unwrap());
    }
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        app.bench()
    } else {
        app.run()
    }
    for f in fonts {
        DeleteObject(f);
    }
    windows_sys::Win32::System::Ole::OleUninitialize();
}
fn import_settings(base: &Path) -> io::Result<()> {
    use std::io::Write;
    let old = base.join("RattleFiles");
    let new = base.join("TurboFiles");
    for name in ["preferences.txt", "quick-access.txt"] {
        let from = old.join(name);
        let to = new.join(name);
        if to.exists() || !from.is_file() {
            continue;
        }
        let data = fs::read(from)?;
        fs::create_dir_all(&new)?;
        match fs::File::create_new(to) {
            Ok(mut f) => f.write_all(&data)?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[test]
fn imports_without_overwriting() {
    let root = std::env::temp_dir().join(format!(
        "turbofiles-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let old = root.join("RattleFiles");
    let new = root.join("TurboFiles");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("preferences.txt"), "dark\nvi").unwrap();
    fs::write(old.join("quick-access.txt"), r"D:\Tài liệu").unwrap();
    import_settings(&root).unwrap();
    assert_eq!(
        fs::read_to_string(new.join("preferences.txt")).unwrap(),
        "dark\nvi"
    );
    assert_eq!(
        fs::read_to_string(new.join("quick-access.txt")).unwrap(),
        r"D:\Tài liệu"
    );
    fs::write(new.join("preferences.txt"), "light\nen").unwrap();
    import_settings(&root).unwrap();
    assert_eq!(
        fs::read_to_string(new.join("preferences.txt")).unwrap(),
        "light\nen"
    );
    assert!(old.join("preferences.txt").exists());
    fs::remove_dir_all(root).unwrap();
}
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|v| v == "--shell-host")
    {
        std::process::exit(shell::host())
    }
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let _ = import_settings(Path::new(&base));
    }
    unsafe { main_ui() }
}

#[test]
fn native_events() {
    unsafe { main_ui() }
}

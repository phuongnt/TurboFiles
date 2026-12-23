use super::*;
#[derive(Default)]
pub struct Pane {
    pub index: usize,
    pub right_active: bool,
    pub data: Vec<Entry>,
    pub rows: Vec<usize>,
    pub watch: Option<state::Watch>,
    pub error: String,
    pub pending: bool,
}
#[derive(Default)]
pub struct Workspace {
    pub pane: Option<Pane>,
    pub epoch: u64,
    pub tab_drag: Option<(usize, i32)>,
    pub batch: Vec<PathBuf>,
    pub disks: Vec<(PathBuf, u64, u64)>,
    pub disk_pending: bool,
}
impl App {
    pub fn midpoint(&self) -> i32 {
        (self.width + 214) / 2
    }
    pub fn left_edge(&self) -> i32 {
        if self.space.pane.as_ref().is_some_and(|p| p.right_active) {
            self.midpoint() + 6
        } else {
            238
        }
    }
    pub fn other_at(&self, x: i32) -> bool {
        self.space
            .pane
            .as_ref()
            .is_some_and(|p| x >= 238 && (x < self.midpoint()) == p.right_active)
    }
    pub fn adjust_insert(&mut self, n: usize) {
        if let Some(p) = &mut self.space.pane {
            if p.index >= n {
                p.index += 1
            }
        }
    }
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return;
        }
        let remap = |i: usize| {
            if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            }
        };
        self.active = remap(self.active);
        if let Some(p) = &mut self.space.pane {
            p.index = remap(p.index)
        }
        let t = self.tabs.remove(from);
        self.tabs.insert(to, t);
        self.hits.clear();
        drag::clear();
        self.repaint()
    }
    pub fn duplicate(&mut self, i: usize) {
        let src = &self.tabs[i];
        let t = Tab {
            history: src.history.clone(),
            pos: src.pos,
            query: src.query.clone(),
            col: src.col,
            rev: src.rev,
            top: src.top,
            ..Tab::default()
        };
        self.adjust_insert(i + 1);
        self.tabs.insert(i + 1, t);
        self.choose(i + 1)
    }
    pub fn toggle_split(&mut self) {
        if self.space.pane.take().is_none() {
            if self.tabs.len() == 1 {
                self.tabs.push(Tab::new(self.t().dir().into()))
            }
            self.space.pane = Some(Pane {
                index: (self.active + 1) % self.tabs.len(),
                ..Default::default()
            });
            self.load_other()
        }
        self.hits.clear();
        drag::clear();
        self.repaint()
    }
    pub fn load_other(&mut self) {
        let Some(p) = &mut self.space.pane else {
            return;
        };
        self.space.epoch += 1;
        p.pending = true;
        let t = &self.tabs[p.index];
        let advanced = self.extra.cfg.search;
        let (dir, epoch, tx, hw, auto, hidden) = (
            t.dir().to_owned(),
            self.space.epoch,
            self.tx.clone(),
            self.w as usize,
            self.options.auto,
            self.hidden,
        );
        let mut sort = Tab::new(dir);
        sort.query = t.query.clone();
        sort.col = t.col;
        sort.rev = t.rev;
        thread::spawn(move || {
            let mut result = Pane {
                watch: if auto {
                    state::Watch::new(sort.dir())
                } else {
                    None
                },
                ..Default::default()
            };
            match scan(sort.dir()) {
                Ok(mut data) => {
                    sort.sort(&mut data);
                    result.rows = sort.filter(&data, hidden, advanced);
                    result.data = data
                }
                Err(e) => result.error = e.to_string(),
            }
            let _ = tx.send(Event::Other(epoch, Box::new(result)));
            unsafe {
                PostMessageW(hw as HWND, WAKE, 0, 0);
            }
        });
    }
    pub fn receive_other(&mut self, epoch: u64, mut next: Pane) {
        if epoch != self.space.epoch {
            return;
        }
        let cap = self.capacity();
        if let Some(p) = &mut self.space.pane {
            next.index = p.index;
            next.right_active = p.right_active;
            let t = &mut self.tabs[p.index];
            t.top = t.top.min(next.rows.len().saturating_sub(cap));
            if !t.selected.is_empty() {
                t.selected = next
                    .rows
                    .iter()
                    .map(|&i| &next.data[i].path)
                    .filter(|x| t.selected.contains(*x))
                    .cloned()
                    .collect();
            }
            t.selected_bytes = if t.selected.is_empty() {
                0
            } else {
                next.data
                    .iter()
                    .filter(|f| t.selected.contains(&f.path))
                    .map(|f| f.size)
                    .sum()
            };
            t.lead = if t.selected.is_empty() {
                None
            } else {
                next.rows
                    .iter()
                    .position(|&i| t.selected.contains(&next.data[i].path))
            };
            t.anchor = t.lead;
            *p = next;
            self.hits.clear();
            drag::clear();
            self.repaint()
        }
    }
    pub fn activate_other(&mut self) -> bool {
        if self.loading
            || self.dialog.is_some()
            || self.sweep.is_some()
            || self.drag
            || self.pending_drag.is_some()
        {
            return false;
        }
        let Some(p) = &mut self.space.pane else {
            return false;
        };
        if p.pending {
            return false;
        }
        use std::mem::swap;
        swap(&mut self.active, &mut p.index);
        swap(&mut self.rows, &mut p.rows);
        swap(&mut self.data, &mut p.data);
        swap(&mut self.watch, &mut p.watch);
        swap(&mut self.err, &mut p.error);
        p.right_active = !p.right_active;
        self.generation += 1;
        self.refreshing = false;
        self.address = false;
        self.typeahead.clear();
        self.hover = Act::None;
        self.hits.clear();
        drag::clear();
        self.dev_navigation();
        self.sync();
        self.layout();
        unsafe {
            SetFocus(self.w);
        }
        self.repaint();
        true
    }
    pub fn disks(&mut self) {
        if self.space.disk_pending {
            return;
        }
        self.space.disk_pending = true;
        let roots: Vec<_> = self
            .side
            .iter()
            .filter(|s| s.1 == "Drive")
            .map(|s| s.0.clone())
            .collect();
        let (tx, w) = (self.tx.clone(), self.w as usize);
        thread::spawn(move || unsafe {
            let mut result = vec![];
            for root in roots {
                let name = wide(&root);
                let (mut free, mut total) = (0, 0);
                if GetDriveTypeW(name.as_ptr()) == 3
                    && GetDiskFreeSpaceExW(name.as_ptr(), &mut free, &mut total, null_mut()) != 0
                {
                    result.push((root, free, total))
                }
            }
            let _ = tx.send(Event::Disks(result));
            PostMessageW(w as HWND, WAKE, 0, 0);
        });
    }
    pub fn tab_menu(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        unsafe {
            let m = CreatePopupMenu();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let pin = self.tabs[i].pinned;
            for (n, s) in [
                if pin {
                    self.l("Unpin tab", "Bỏ ghim thẻ")
                } else {
                    self.l("Pin tab", "Ghim thẻ")
                },
                self.l("Duplicate tab", "Nhân đôi thẻ"),
                self.l("Copy path", "Sao chép đường dẫn"),
                self.l("Open in Terminal", "Mở trong Terminal"),
                self.l("Close tab", "Đóng thẻ"),
            ]
            .iter()
            .enumerate()
            {
                AppendMenuW(
                    m,
                    if pin && n == 4 { MF_GRAYED } else { 0 },
                    n + 1,
                    wide(s).as_ptr(),
                );
            }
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
            let dir = self.tabs[i].dir().to_owned();
            match id as u32 {
                1 => {
                    self.tabs[i].pinned = !pin;
                    self.repaint()
                }
                2 => self.duplicate(i),
                3 => self.copy_text(&[dir]),
                4 => self.terminal(&dir),
                5 => self.close(i),
                _ => (),
            }
        }
    }
    pub fn copy_text(&mut self, paths: &[PathBuf]) {
        if let Err(e) = clipboard::copy_paths(self.w, paths) {
            self.error(&e.to_string())
        } else {
            self.clip = None;
            self.clip_seq = clipboard::sequence()
        }
    }
    pub fn terminal(&mut self, dir: &Path) {
        use std::os::windows::process::CommandExt;
        let wt = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join(r"Microsoft\WindowsApps\wt.exe");
        let mut sys = [0u16; 260];
        let n = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                sys.as_mut_ptr(),
                260,
            )
        } as usize;
        if n == 0 || n >= 260 {
            return;
        }
        let ps = PathBuf::from(String::from_utf16_lossy(&sys[..n]))
            .join(r"WindowsPowerShell\v1.0\powershell.exe");
        if wt.is_absolute()
            && !dir.as_os_str().to_string_lossy().contains(';')
            && std::process::Command::new(wt)
                .arg("-d")
                .arg(dir)
                .current_dir(dir)
                .spawn()
                .is_ok()
        {
            return;
        }
        if let Err(e) = std::process::Command::new(ps)
            .arg("-NoProfile")
            .creation_flags(0x10)
            .current_dir(dir)
            .spawn()
        {
            self.error(&e.to_string())
        }
    }
}

fn plan(paths: &[PathBuf], pattern: &str) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    let digits = paths.len().to_string().len().max(2);
    let mut ops = vec![];
    let mut names = std::collections::HashSet::new();
    for (i, src) in paths.iter().enumerate() {
        let file = fs::metadata(src)?.is_file();
        let stem = if file {
            src.file_stem()
        } else {
            src.file_name()
        }
        .and_then(OsStr::to_str)
        .ok_or(io::ErrorKind::InvalidInput)?;
        let mut name = pattern
            .replace("{n}", &format!("{:0digits$}", i + 1))
            .replace("{name}", stem);
        if file {
            if let Some(ext) = src.extension() {
                name.push('.');
                name.push_str(ext.to_str().ok_or(io::ErrorKind::InvalidInput)?)
            }
        }
        if src.file_name() == Some(OsStr::new(&name)) {
            continue;
        }
        if !names.insert(name.to_lowercase()) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let dst = target(src.parent().ok_or(io::ErrorKind::InvalidInput)?, &name)?;
        ops.push((src.clone(), dst));
    }
    Ok(ops)
}
fn apply(paths: &[PathBuf], pattern: &str) -> (Vec<undo::Undo>, Option<String>) {
    let ops = match plan(paths, pattern) {
        Ok(x) => x,
        Err(e) => return (vec![], Some(e.to_string())),
    };
    let mut undo = vec![];
    for (src, dst) in ops {
        if let Err(e) = rename(&src, &dst) {
            return (undo, Some(format!("{}\n{e}", src.display())));
        }
        match undo::Undo::moved(src, dst) {
            Ok(record) => undo.push(record),
            Err(e) => return (undo, Some(e.to_string())),
        }
    }
    (undo, None)
}
impl App {
    pub fn rename_many(&mut self, pattern: String) {
        let paths = std::mem::take(&mut self.space.batch);
        let (tx, w) = (self.tx.clone(), self.w as usize);
        self.busy = true;
        thread::spawn(move || {
            let (records, error) = apply(&paths, &pattern);
            let _ = tx.send(Event::Undone(records, error));
            unsafe {
                PostMessageW(w as HWND, WAKE, 0, 0);
            }
        });
    }
}
#[test]
fn batch_preserves_extension_and_checks_all_targets() {
    let root = std::env::temp_dir().join(format!("tf-multi-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let files = [root.join("Tài liệu.txt"), root.join("Folder")];
    fs::write(&files[0], "test").unwrap();
    fs::create_dir(&files[1]).unwrap();
    fs::create_dir(root.join("Edit-02")).unwrap();
    assert!(apply(&files, "Edit-{n}").1.is_some());
    assert!(files[0].exists());
    let (records, err) = apply(&files, "{n}-{name}");
    assert!(err.is_none());
    assert_eq!(records.len(), 2);
    assert_eq!(
        fs::read_to_string(root.join("01-Tài liệu.txt")).unwrap(),
        "test"
    );
    assert!(root.join("02-Folder").is_dir());
    fs::remove_dir_all(root).unwrap()
}

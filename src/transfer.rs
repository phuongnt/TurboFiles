use super::*;
use std::{
    collections::VecDeque,
    os::windows::fs::MetadataExt,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::*},
        Arc, Mutex,
    },
    time::Duration,
};
pub struct Job {
    pub paths: Vec<PathBuf>,
    pub dest: PathBuf,
    pub cut: bool,
    pub sequence: Option<u32>,
}
#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub count: AtomicU64,
    pub completed: AtomicU64,
    pub paused: AtomicBool,
    pub cancel: AtomicBool,
    pub conflict: Mutex<Option<PathBuf>>,
    pub decision: AtomicU8,
    pub current: Mutex<PathBuf>,
    pub clock: Mutex<Option<(Instant, Duration)>>,
    pub ready: AtomicBool,
}
pub const REPLACE: u8 = 1;
pub const SKIP: u8 = 2;
pub const BOTH: u8 = 3;
impl Progress {
    pub fn check(&self) -> io::Result<()> {
        loop {
            if self.cancel.load(Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if !self.paused.load(Relaxed) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50))
        }
    }
    pub fn pause(&self) {
        let mut time = self.clock.lock().unwrap();
        let was = self.paused.fetch_xor(true, Relaxed);
        if let Some((since, value)) = &mut *time {
            if !was {
                *value += since.elapsed()
            }
            *since = Instant::now()
        }
    }
    pub fn elapsed(&self) -> f64 {
        self.clock.lock().unwrap().map_or(0., |(start, past)| {
            past.as_secs_f64()
                + if self.paused.load(Relaxed) {
                    0.
                } else {
                    start.elapsed().as_secs_f64()
                }
        })
    }
    fn ask(&self, dst: &Path) -> io::Result<u8> {
        *self.conflict.lock().unwrap() = Some(dst.into());
        loop {
            self.check()?;
            let answer = self.decision.swap(0, Relaxed);
            if answer != 0 {
                *self.conflict.lock().unwrap() = None;
                return Ok(answer);
            }
            thread::sleep(Duration::from_millis(50))
        }
    }
}
#[derive(Default)]
pub struct Manager {
    pub active: Option<Arc<Progress>>,
    pub queue: VecDeque<Job>,
    pub dest: PathBuf,
    pub cut: bool,
    pub report: String,
    pub notified: bool,
}
fn extended(p: &Path) -> Vec<u16> {
    let s = p.as_os_str().to_string_lossy();
    if s.starts_with(r"\\?\") || !p.is_absolute() {
        return wide(p);
    }
    let mut name = std::ffi::OsString::from(r"\\?\");
    if let Some(rest) = s.strip_prefix(r"\\") {
        name.push(r"UNC\");
        name.push(rest)
    } else {
        name.push(p.as_os_str())
    }
    wide(name)
}
fn move_one(a: &Path, b: &Path) -> io::Result<()> {
    if unsafe { MoveFileExW(extended(a).as_ptr(), extended(b).as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn vacant(path: &Path, backup: bool) -> io::Result<PathBuf> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let file = path.is_file() && !backup;
    let stem = if file {
        path.file_stem()
    } else {
        path.file_name()
    }
    .ok_or(io::ErrorKind::InvalidInput)?;
    for n in 1..100000 {
        let mut name = stem.to_owned();
        name.push(if backup {
            format!(" (previous {n})")
        } else {
            format!(" ({n})")
        });
        if file {
            if let Some(ext) = path.extension() {
                name.push(".");
                name.push(ext)
            }
        }
        let p = parent.join(name);
        if !p.try_exists()? {
            return Ok(p);
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
struct Callback<'a> {
    p: &'a Progress,
    base: u64,
}
unsafe extern "system" fn progress(
    _: i64,
    bytes: i64,
    _: i64,
    _: i64,
    _: u32,
    _: u32,
    _: HANDLE,
    _: HANDLE,
    data: *const std::ffi::c_void,
) -> u32 {
    let state = &*data.cast::<Callback>();
    state
        .p
        .done
        .store(state.base.saturating_add(bytes as u64), Relaxed);
    if state.p.check().is_ok() {
        PROGRESS_CONTINUE
    } else {
        PROGRESS_CANCEL
    }
}
fn meta(path: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other("Links and junctions are not transferred"));
    }
    Ok(m)
}
fn measure(src: &Path, p: &Progress) -> io::Result<()> {
    let mut stack = vec![src.to_owned()];
    while let Some(path) = stack.pop() {
        p.check()?;
        let m = meta(&path)?;
        if m.is_dir() {
            for child in fs::read_dir(path)? {
                stack.push(child?.path())
            }
        } else {
            p.total.fetch_add(m.len(), Relaxed);
            p.count.fetch_add(1, Relaxed);
        }
    }
    Ok(())
}
#[derive(PartialEq)]
struct Source {
    path: PathBuf,
    dir: bool,
    id: undo::Identity,
    len: u64,
    time: u64,
}
impl Source {
    fn read(path: &Path) -> io::Result<Self> {
        let m = meta(path)?;
        Ok(Self {
            path: path.into(),
            dir: m.is_dir(),
            id: undo::identity(path)?,
            len: m.len(),
            time: m.last_write_time(),
        })
    }
}
fn copy(src: &Path, dst: &Path, p: &Progress, items: &mut Vec<Source>) -> io::Result<()> {
    let mut stack = vec![(src.to_owned(), dst.to_owned())];
    while let Some((from, to)) = stack.pop() {
        p.check()?;
        let s = Source::read(&from)?;
        if s.dir {
            fs::create_dir(&to)?;
            items.push(s);
            for f in fs::read_dir(&from)? {
                let f = f?;
                stack.push((f.path(), to.join(f.file_name())))
            }
        } else {
            *p.current.lock().unwrap() = from.clone();
            let cb = Callback {
                p,
                base: p.done.load(Relaxed),
            };
            let ok = unsafe {
                CopyFileExW(
                    extended(&from).as_ptr(),
                    extended(&to).as_ptr(),
                    Some(progress),
                    (&cb as *const Callback).cast(),
                    null_mut(),
                    COPY_FILE_FAIL_IF_EXISTS,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            if !matches!(meta(&to),Ok(m) if m.len()==s.len) {
                let _ = fs::remove_file(&to);
                return Err(io::Error::other("Incomplete copy"));
            }
            p.done.store(cb.base + s.len, Relaxed);
            p.completed.fetch_add(1, Relaxed);
            items.push(s)
        }
    }
    for s in items.iter() {
        p.check()?;
        if Source::read(&s.path)? != *s {
            return Err(io::Error::other("Source changed during transfer"));
        }
    }
    Ok(())
}
fn commit(from: &Path, dst: &Path, existing: Option<Source>) -> io::Result<()> {
    if let Some(old) = existing {
        if Source::read(dst)? != old {
            return Err(io::Error::other("Destination changed"));
        }
        let saved = vacant(dst, true)?;
        move_one(dst, &saved)?;
        if let Err(e) = move_one(from, dst) {
            if move_one(&saved, dst).is_err() {
                return Err(io::Error::other(format!(
                    "{e} • Original saved at {}",
                    saved.display()
                )));
            }
            return Err(e);
        }
        Ok(())
    } else {
        move_one(from, dst)
    }
}
static SERIAL: AtomicU64 = AtomicU64::new(0);
fn transfer(
    src: &Path,
    parent: &Path,
    cut: bool,
    p: &Progress,
    undo: &mut Vec<undo::Undo>,
) -> io::Result<bool> {
    p.check()?;
    let name = src.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut dst = parent.join(name);
    let m = meta(src)?;
    let source = src.canonicalize()?;
    let target = parent.canonicalize()?;
    if m.is_dir()
        && Path::new(&target.to_string_lossy().to_lowercase())
            .starts_with(source.to_string_lossy().to_lowercase())
    {
        return Err(io::Error::other("Destination inside source"));
    }
    let mut old = None;
    if dst.try_exists()? {
        if undo::identity(src)? == undo::identity(&dst)? {
            if cut {
                return Ok(true);
            }
            dst = vacant(&dst, false)?
        } else {
            let existing = Source::read(&dst)?;
            match p.ask(&dst)? {
                SKIP => return Ok(false),
                BOTH => dst = vacant(&dst, false)?,
                REPLACE => {
                    if source.starts_with(dst.canonicalize()?) {
                        return Err(io::Error::other("Cannot replace a parent folder"));
                    }
                    old = Some(existing)
                }
                _ => return Err(io::ErrorKind::Interrupted.into()),
            }
        }
    }
    p.check()?;
    let replace = old.is_some();
    if cut && undo::volume(src)? == undo::volume(parent)? {
        commit(src, &dst, old)?;
        if !replace {
            if let Ok(item) = undo::Undo::moved(src.into(), dst) {
                undo.push(item)
            }
        }
        return Ok(true);
    }
    // Only publish complete copies. Isolate temporary paths in a new directory.
    let tmp = parent.join(format!(
        ".turbofiles-{}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Relaxed)
    ));
    fs::create_dir(&tmp)?;
    let stage = tmp.join("data");
    let mut items = vec![];
    let result = copy(src, &stage, p, &mut items)
        .and_then(|_| p.check())
        .and_then(|_| commit(&stage, &dst, old));
    if result.is_err() {
        for s in items.iter().rev() {
            let file = stage.join(s.path.strip_prefix(src).unwrap());
            if s.dir {
                let _ = fs::remove_dir(file);
            } else {
                let _ = fs::remove_file(file);
            }
        }
        let _ = fs::remove_file(&stage);
        let _ = fs::remove_dir(&stage);
    }
    let _ = fs::remove_dir(&tmp);
    result?;
    if cut {
        // Never recursively delete the source. Preserve changed and newly added files.
        for item in items.iter().rev() {
            p.check()?;
            if item.dir {
                if undo::identity(&item.path)? != item.id {
                    return Err(io::Error::other("Source changed"));
                }
                fs::remove_dir(&item.path)?
            } else {
                if Source::read(&item.path)? != *item {
                    return Err(io::Error::other("Source changed"));
                }
                fs::remove_file(&item.path)?
            }
        }
    } else if !replace {
        let paths = items
            .iter()
            .map(|s| {
                let rel = s.path.strip_prefix(src).unwrap();
                if rel.as_os_str().is_empty() {
                    dst.clone()
                } else {
                    dst.join(rel)
                }
            })
            .collect();
        if let Ok(record) = undo::copied(dst, paths) {
            undo.push(record)
        }
    }
    Ok(true)
}
fn execute(job: Job, p: &Progress) -> (undo::Outcome, usize) {
    let mut result = undo::Outcome {
        failed: vec![],
        undo: vec![],
        total: job.paths.len(),
        sequence: job.sequence,
    };
    let mut skipped = 0;
    let mut tasks = Vec::new();
    let target_volume = undo::volume(&job.dest).ok();
    for src in job.paths {
        if p.cancel.load(Relaxed) {
            result.failed.push((src, io::ErrorKind::Interrupted.into()));
            continue;
        }
        if job.cut && undo::volume(&src).ok() == target_volume {
            tasks.push(src);
            continue;
        }
        match measure(&src, p) {
            Ok(()) => tasks.push(src),
            Err(e) => result.failed.push((src, e)),
        }
    }
    *p.clock.lock().unwrap() = Some((Instant::now(), Duration::ZERO));
    p.ready.store(true, Relaxed);
    for src in tasks {
        *p.current.lock().unwrap() = src.clone();
        match transfer(&src, &job.dest, job.cut, p, &mut result.undo) {
            Ok(true) => (),
            Ok(false) => {
                skipped += 1;
                result.failed.push((src, io::Error::other("Skipped")))
            }
            Err(e) => result.failed.push((src, e)),
        }
    }
    (result, skipped)
}
impl App {
    pub fn next_job(&mut self) {
        if self.extra.manager.active.is_some() || self.busy {
            return;
        }
        let Some(job) = self.extra.manager.queue.pop_front() else {
            return;
        };
        let m = &mut self.extra.manager;
        m.dest = job.dest.clone();
        m.cut = job.cut;
        m.notified = false;
        let p = Arc::new(Progress::default());
        m.active = Some(p.clone());
        let (tx, w) = (self.tx.clone(), self.w as usize);
        thread::spawn(move || {
            let (out, n) = execute(job, &p);
            let _ = tx.send(Event::Transferred(out, n));
            unsafe {
                PostMessageW(w as HWND, WAKE, 0, 0);
            }
        });
        self.repaint()
    }
    pub fn finish_transfer(&mut self, out: undo::Outcome, skipped: usize) {
        let m = &mut self.extra.manager;
        let cancelled = m.active.take().is_some_and(|p| p.cancel.load(Relaxed));
        if let Some(seq) = out.sequence {
            if clipboard::sequence() == seq {
                if out.failed.is_empty() {
                    clipboard::clear_cut(self.w, seq);
                    self.clip = None
                } else {
                    let remaining: Vec<_> = out.failed.iter().map(|(p, _)| p.clone()).collect();
                    if clipboard::write(self.w, &remaining, true, Some(seq)).is_ok() {
                        self.clip_seq = clipboard::sequence();
                        self.clip = Some((remaining, true))
                    }
                }
            }
        }
        let details = out
            .failed
            .iter()
            .take(4)
            .map(|(p, e)| format!("{} • {}", p.display(), e))
            .collect::<Vec<_>>()
            .join("\n");
        m.report = format!(
            "{}    {} / {} completed    •    {} skipped\n{}",
            if cancelled { "Cancelled" } else { "Finished" },
            out.total - out.failed.len(),
            out.total,
            skipped,
            details
        );
        self.remember(out.undo);
        self.next_job();
        if self.dialog.is_none()
            && (!self.overlay() || self.extra.mode == Some(features::Page::Transfers))
        {
            self.start();
            self.load_other()
        }
        self.repaint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(cross: bool) -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("tf-transfer-{}-{cross}", std::process::id()));
        fs::create_dir(&root)?;
        let dest = if cross {
            std::env::current_dir()?
                .join("target")
                .join(format!("move-test-{}", std::process::id()))
        } else {
            root.join("to")
        };
        fs::create_dir(&dest)?;
        if cross {
            assert_ne!(undo::volume(&dest)?, undo::volume(&root)?)
        }
        let file = root.join("demo.txt");
        fs::write(&file, b"data")?;
        let p = Progress::default();
        let mut undo = vec![];
        assert!(transfer(&file, &root, false, &p, &mut undo)?);
        assert_eq!(fs::read(root.join("demo (1).txt"))?, b"data");
        let dst = dest.join("demo.txt");
        fs::write(&dst, b"original")?;
        p.decision.store(SKIP, Relaxed);
        assert!(!transfer(&file, &dest, true, &p, &mut undo)?);
        assert!(file.exists());
        p.decision.store(BOTH, Relaxed);
        transfer(&file, &dest, false, &p, &mut undo)?;
        assert_eq!(fs::read(dest.join("demo (1).txt"))?, b"data");
        p.decision.store(REPLACE, Relaxed);
        transfer(&file, &dest, true, &p, &mut undo)?;
        assert!(!file.exists());
        assert_eq!(fs::read(dst)?, b"data");
        assert_eq!(fs::read(dest.join("demo.txt (previous 1)"))?, b"original");
        let folder = root.join("nested");
        let deep = folder.join("a".repeat(150)).join("b".repeat(125));
        fs::create_dir_all(&deep)?;
        fs::write(deep.join("file"), b"ok")?;
        assert!(transfer(&folder, &deep, false, &p, &mut undo).is_err());
        let stop = Progress::default();
        stop.pause();
        stop.cancel.store(true, Relaxed);
        assert!(transfer(&folder, &dest, true, &stop, &mut undo).is_err());
        assert!(folder.exists());
        transfer(&folder, &dest, true, &p, &mut undo)?;
        assert_eq!(
            fs::read(dest.join(deep.strip_prefix(&root).unwrap()).join("file"))?,
            b"ok"
        );
        fs::remove_dir_all(dest)?;
        fs::remove_dir_all(root)
    }
    #[test]
    fn collisions() -> io::Result<()> {
        run(false)
    }
    #[test]
    #[ignore = "requires temporary directory on another volume"]
    fn cross_volume() -> io::Result<()> {
        run(true)
    }
}

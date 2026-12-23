use super::*;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
pub const LIMIT: usize = 5000;
pub struct Query {
    pub terms: Vec<String>,
    exclude: Vec<String>,
    ext: Vec<String>,
    folder: Option<bool>,
    size: Option<(char, u64)>,
    today: Option<(u64, u64)>,
}
fn midnight() -> (u64, u64) {
    unsafe {
        let mut local = SYSTEMTIME::default();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut local);
        local.wHour = 0;
        local.wMinute = 0;
        local.wSecond = 0;
        local.wMilliseconds = 0;
        let mut file = FILETIME::default();
        SystemTimeToFileTime(&local, &mut file);
        let a = (file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64;
        let utc = |t: u64| {
            let ft = FILETIME {
                dwLowDateTime: t as _,
                dwHighDateTime: (t >> 32) as _,
            };
            let mut v = FILETIME::default();
            LocalFileTimeToFileTime(&ft, &mut v);
            (v.dwHighDateTime as u64) << 32 | v.dwLowDateTime as u64
        };
        (utc(a), utc(a + 864000000000))
    }
}
fn bytes(s: &str) -> Option<u64> {
    let n = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let factor = match &s[n..] {
        "" | "b" => 1,
        "kb" | "kib" => 1024,
        "mb" | "mib" => 1 << 20,
        "gb" | "gib" => 1 << 30,
        _ => return None,
    };
    Some((s[..n].parse::<f64>().ok()? * factor as f64) as u64)
}
impl Query {
    pub fn new(input: &str) -> Self {
        let mut q = Self {
            terms: vec![],
            exclude: vec![],
            ext: vec![],
            folder: None,
            size: None,
            today: None,
        };
        for word in input.to_lowercase().split_whitespace() {
            if let Some(x) = word.strip_prefix('!').filter(|s| !s.is_empty()) {
                q.exclude.push(x.into())
            } else if let Some(x) = word.strip_prefix("ext:") {
                q.ext
                    .extend(x.split(',').map(|s| s.trim_start_matches('.').to_owned()))
            } else if word == "type:folder" {
                q.folder = Some(true)
            } else if word == "type:file" {
                q.folder = Some(false)
            } else if word == "modified:today" {
                q.today = Some(midnight())
            } else if let Some(x) = word.strip_prefix("size:") {
                let op = x.chars().next().unwrap_or('=');
                if let Some(n) = bytes(x.trim_start_matches(['>', '<', '='])) {
                    q.size = Some((op, n))
                } else {
                    q.terms.push(word.into())
                }
            } else {
                q.terms.push(word.into())
            }
        }
        q
    }
    pub fn excludes(&self, key: &str) -> bool {
        self.exclude.iter().any(|x| key.contains(x))
    }
    pub fn matches(&self, e: &Entry) -> bool {
        !self.excludes(&e.key)
            && self.folder.is_none_or(|d| d == e.dir)
            && (self.ext.is_empty()
                || (!e.dir
                    && e.key
                        .rsplit_once('.')
                        .is_some_and(|(_, x)| self.ext.iter().any(|s| x == s))))
            && self.size.is_none_or(|(op, n)| {
                !e.dir
                    && match op {
                        '<' => e.size < n,
                        '>' => e.size > n,
                        _ => e.size == n,
                    }
            })
            && self.today.is_none_or(|(a, b)| (a..b).contains(&e.time))
            && self.terms.iter().all(|s| fuzzy(&e.key, s))
    }
}
pub fn fuzzy(s: &str, q: &str) -> bool {
    let mut chars = s.chars();
    q.chars().all(|c| chars.any(|v| v == c))
}
pub struct Batch {
    pub id: usize,
    pub paths: Vec<PathBuf>,
    pub done: bool,
    pub missed: usize,
}
pub fn recursive(app: &App, id: usize, query: Query) {
    let (tx, w, cancel, hidden) = (
        app.tx.clone(),
        app.w as usize,
        app.extra.token.clone(),
        app.hidden,
    );
    let queue = Arc::new(Mutex::new(VecDeque::from([app.t().dir().to_owned()])));
    let outstanding = Arc::new(AtomicUsize::new(1));
    let count = Arc::new(AtomicUsize::new(0));
    let missed = Arc::new(AtomicUsize::new(0));
    let q = Arc::new(query);
    let workers = Arc::new(AtomicUsize::new(2));
    for _ in 0..2 {
        let (tx, cancel, queue, outstanding, count, missed, q, workers) = (
            tx.clone(),
            cancel.clone(),
            queue.clone(),
            outstanding.clone(),
            count.clone(),
            missed.clone(),
            q.clone(),
            workers.clone(),
        );
        app.extra.pool.run(app.extra.cfg.fast, move || {
            let mut paths = Vec::new();
            let mut tick = Instant::now();
            let live = || cancel.load(Ordering::Relaxed) == id;
            let publish = |v: &mut Vec<_>, done| {
                if live() {
                    let _ = tx.send(Event::Results(Batch {
                        id,
                        paths: std::mem::take(v),
                        done,
                        missed: missed.load(Ordering::Relaxed),
                    }));
                    unsafe {
                        PostMessageW(w as HWND, WAKE, 0, 0);
                    }
                }
            };
            while live()
                && outstanding.load(Ordering::Acquire) > 0
                && count.load(Ordering::Relaxed) < LIMIT
            {
                let dir = queue.lock().unwrap().pop_front();
                let Some(dir) = dir else {
                    thread::sleep(std::time::Duration::from_millis(6));
                    continue;
                };
                match fs::read_dir(dir) {
                    Ok(entries) => {
                        for f in entries {
                            use std::os::windows::fs::MetadataExt;
                            if !live() || count.load(Ordering::Relaxed) >= LIMIT {
                                break;
                            }
                            let Ok(f) = f else {
                                missed.fetch_add(1, Ordering::Relaxed);
                                continue;
                            };
                            let Ok(m) = f.metadata() else {
                                missed.fetch_add(1, Ordering::Relaxed);
                                continue;
                            };
                            if !hidden && m.file_attributes() & 2 != 0 {
                                continue;
                            }
                            let e = Entry::metadata(f.path(), &m);
                            if q.excludes(&e.key) {
                                continue;
                            }
                            if e.dir && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                                let mut dirs = queue.lock().unwrap();
                                if dirs.len() < 32768 {
                                    outstanding.fetch_add(1, Ordering::Release);
                                    dirs.push_back(e.path.clone())
                                } else {
                                    missed.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            if q.matches(&e) && count.fetch_add(1, Ordering::Relaxed) < LIMIT {
                                paths.push(e.path)
                            }
                            if paths.len() >= 100
                                || !paths.is_empty() && tick.elapsed().as_millis() >= 75
                            {
                                publish(&mut paths, false);
                                tick = Instant::now()
                            }
                        }
                    }
                    Err(_) => {
                        missed.fetch_add(1, Ordering::Relaxed);
                    }
                }
                outstanding.fetch_sub(1, Ordering::Release);
            }
            publish(&mut paths, false);
            if workers.fetch_sub(1, Ordering::AcqRel) == 1 {
                publish(&mut vec![], true)
            }
        });
    }
}
#[test]
fn queries() {
    let p = std::env::current_dir().unwrap().join("Cargo.toml");
    let e = Entry::metadata(p.clone(), &fs::metadata(p).unwrap());
    assert!(Query::new("crg ext:toml type:file size:<1mb !target").matches(&e));
    assert!(!Query::new("!cargo").matches(&e));
    assert!(!Query::new("type:folder").matches(&e));
    assert!(fuzzy("turbofiles", "tbf"));
    assert_eq!(bytes("1.5mb"), Some(1572864));
}

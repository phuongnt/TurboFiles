use super::*;
use similar::{DiffTag, TextDiff};
pub type Line = (String, String, bool);
#[derive(Default)]
pub struct View {
    pub title: String,
    pub lines: Vec<Line>,
    pub files: Option<[PathBuf; 2]>,
    pub white: bool,
    pub top: usize,
    pub left: usize,
    pub changes: Vec<usize>,
    pub current: Option<usize>,
}
impl View {
    pub fn log(title: &str, s: &str) -> Self {
        Self {
            title: title.into(),
            lines: s
                .lines()
                .take(5000)
                .map(|l| (l.into(), String::new(), false))
                .collect(),
            ..Default::default()
        }
    }
    pub fn step(&mut self, back: bool) {
        let n = self.changes.len();
        if n == 0 {
            return;
        }
        let i = if back {
            self.current.unwrap_or(0).checked_sub(1).unwrap_or(n - 1)
        } else {
            self.current.map_or(0, |v| (v + 1) % n)
        };
        self.current = Some(i);
        self.top = self.changes[i].saturating_sub(3)
    }
    pub fn load(files: [PathBuf; 2], white: bool) -> io::Result<Self> {
        let mut texts = vec![];
        for path in &files {
            use std::io::Read;
            let mut s = String::new();
            fs::File::open(path)?
                .take(4 * 1024 * 1024 + 1)
                .read_to_string(&mut s)?;
            if s.len() > 4 * 1024 * 1024 || s.contains('\0') || s.lines().count() > 100000 {
                return Err(io::Error::other(
                    "Compare supports UTF-8 text up to 4 MiB and 100,000 lines per file.",
                ));
            }
            texts.push(s)
        }
        Ok(diff(&texts[0], &texts[1], files, white))
    }
}
fn diff(a: &str, b: &str, files: [PathBuf; 2], white: bool) -> View {
    let mut v = View {
        title: "File Compare".into(),
        files: Some(files),
        white,
        ..Default::default()
    };
    let norm = |s: &str| {
        if white {
            s.lines()
                .map(|l| l.split_whitespace().collect::<String>() + "\n")
                .collect::<String>()
        } else {
            s.to_owned()
        }
    };
    let (aa, bb) = (norm(a), norm(b));
    let d = TextDiff::configure()
        .timeout(std::time::Duration::from_secs(2))
        .diff_lines(&aa, &bb);
    let (a, b) = (a.lines().collect::<Vec<_>>(), b.lines().collect::<Vec<_>>());
    for op in d.ops() {
        let (kind, x, y) = op.as_tag_tuple();
        let changed = kind != DiffTag::Equal;
        if changed {
            v.changes.push(v.lines.len())
        }
        for i in 0..x.len().max(y.len()) {
            let line = |s: &[&str], r: &std::ops::Range<usize>| {
                if i < r.len() {
                    format!("{:>5}    {}", r.start + i + 1, s[r.start + i])
                } else {
                    String::new()
                }
            };
            v.lines.push((line(&a, &x), line(&b, &y), changed))
        }
    }
    v
}
#[test]
fn alignment() {
    let mut v = diff("a\nb\nc", "a\nx\ny\nc", Default::default(), false);
    assert_eq!(v.lines.len(), 4);
    v.step(true);
    assert_eq!(v.current, Some(0));
    assert!(diff("a b", " ab ", Default::default(), true)
        .changes
        .is_empty());
}

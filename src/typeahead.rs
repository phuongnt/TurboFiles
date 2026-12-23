use super::*;
use std::time::Duration;

#[derive(Default)]
pub struct TypeAhead {
    prefix: String,
    last: Option<Instant>,
}
impl TypeAhead {
    pub fn clear(&mut self) {
        self.last = None;
        self.prefix.clear();
    }
    fn find(
        &mut self,
        ch: char,
        now: Instant,
        items: &[Entry],
        rows: &[usize],
        lead: Option<usize>,
    ) -> Option<usize> {
        if ch.is_control() || rows.is_empty() {
            return None;
        }
        if self
            .last
            .is_none_or(|t| now.duration_since(t) > Duration::from_millis(1000))
        {
            self.clear()
        }
        if self.prefix.is_empty() && ch.is_whitespace() {
            return None;
        }
        let letter = ch.to_lowercase().collect::<String>();
        let key = |i: usize| items[rows[i]].key.as_ref();
        let lead = lead.filter(|&i| i < rows.len());
        let lookup = |s: &str, start: usize| {
            (start..rows.len())
                .chain(0..start)
                .find(|&i| key(i).starts_with(s))
        };
        self.last = Some(now);
        // Keep the current match while refining a prefix. A repeated initial
        // instead advances through matching rows in the current sort order.
        if !self.prefix.is_empty() && self.prefix != letter {
            self.prefix.push_str(&letter);
            if let Some(i) = lookup(&self.prefix, lead.unwrap_or(0)) {
                return Some(i);
            }
        }
        self.prefix = letter;
        let start = lead
            .filter(|&i| key(i).starts_with(&self.prefix))
            .map_or(0, |i| i + 1);
        let result = lookup(&self.prefix, start);
        if result.is_none() {
            self.clear()
        }
        result
    }
}

impl App {
    pub fn reveal(&mut self, n: usize) {
        let cap = self.capacity();
        if n < self.t().top {
            self.tm().top = n
        } else if n >= self.t().top + cap {
            self.tm().top = n + 1 - cap
        }
    }
    pub fn jump(&mut self, ch: char) {
        if self.loading
            || self.sweep.is_some()
            || self.drag
            || self.dialog.is_some()
            || self.notice.is_some()
        {
            return;
        }
        let lead = self.t().lead;
        if let Some(n) = self
            .typeahead
            .find(ch, Instant::now(), &self.data, &self.rows, lead)
        {
            self.reveal(n);
            self.pick(n, false, false, false);
        }
    }
}

#[test]
fn initials_prefix_and_wrap() {
    let entries = [
        "Alpha",
        "Partner",
        "Photos",
        "Projects",
        "Đối tác",
        "Paper.txt",
    ]
    .map(|s| Entry {
        path: s.into(),

        key: s.to_lowercase().into_boxed_str(),
        dir: !s.contains('.'),
        hidden: false,
        size: 0,
        time: 0,
        created: 0,
    });
    let now = Instant::now();
    let mut t = TypeAhead::default();
    let rows = [0, 1, 2, 3, 4, 5];
    assert_eq!(t.find('P', now, &entries, &rows, None), Some(1));
    assert_eq!(t.find('p', now, &entries, &rows, Some(1)), Some(2));
    assert_eq!(t.find('R', now, &entries, &rows, Some(2)), Some(3));
    assert_eq!(t.find('o', now, &entries, &rows, Some(3)), Some(3));
    assert_eq!(
        t.find('P', now + Duration::from_secs(2), &entries, &rows, Some(5)),
        Some(1)
    );
    t.clear();
    assert_eq!(t.find('p', now, &entries, &[0, 1], None), Some(1));
    assert_eq!(t.find('p', now, &entries, &[0, 1], Some(1)), Some(1));
    t.clear();
    assert_eq!(t.find('P', now, &entries, &[3, 2], None), Some(0));
    assert_eq!(t.find('p', now, &entries, &[3, 2], Some(0)), Some(1));
    assert_eq!(t.find('p', now, &entries, &[3, 2], Some(1)), Some(0));
    assert_eq!(t.find('z', now, &entries, &rows, None), None);
    assert_eq!(t.find('đ', now, &entries, &rows, None), Some(4));
}

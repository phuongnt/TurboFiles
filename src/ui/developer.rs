use super::*;
use crate::dev::{Mode, Tool};
use std::sync::atomic::Ordering;
impl Draw {
    pub(super) fn link(&mut self, r: RECT, t: Tool, label: &str, active: bool) {
        let a = Act::Developer(self.tools.len());
        self.tools.push(t);
        self.hit(r, a);
        if active || self.hover == a {
            self.fill(r, self.pale, 8)
        }
        self.label(r, label, 1, if active { self.blue } else { self.ink }, true)
    }
    fn area(&mut self, r: RECT, t: Tool) {
        let a = Act::Developer(self.tools.len());
        self.tools.push(t);
        self.hit(r, a)
    }
}
impl App {
    pub(super) fn mark(&self, d: &Draw, f: &Entry, x: i32, y: i32) -> i32 {
        if let Some(m) = self
            .dev
            .as_ref()
            .and_then(|dev| dev.repo.marks.get(&f.path))
        {
            let ink = match *m {
                '!' | 'D' => 0xe35861,
                'U' | 'A' => 0x23ad77,
                'M' => 0xd59621,
                _ => d.muted,
            };
            d.label(
                rect(x - 29, y, 28, self.row_height()),
                &m.to_string(),
                1,
                ink,
                true,
            );
            29
        } else {
            0
        }
    }
    pub(super) fn developer_draw(&self, d: &mut Draw) {
        let Some(dev) = &self.dev else { return };
        if self.settings || self.dialog.is_some() {
            return;
        }
        let (w, h) = (self.width, self.height);
        if let Some(mode) = dev.mode {
            d.hits.clear();
            let x = (w - 740) / 2;
            let count = ((h - 238) / 38).clamp(1, 10) as usize;
            let list = matches!(mode, Mode::Palette | Mode::Manage);
            let height = if list { 150 + count as i32 * 38 } else { 190 };
            d.fill(rect(x - 5, 99, 750, height + 10), d.line, 20);
            d.fill(rect(x, 104, 740, height), d.bg, 16);
            let title = match mode {
                Mode::Palette => "Command Palette",
                Mode::Manage => "Custom Commands",
                Mode::Message => "Git   /   Commit staged changes",
                Mode::Edit(_) => "Command   /   Name  |  Shortcut  |  Program and arguments",
                Mode::Import => "Import commands   /   JSON file path",
                Mode::Export => "Export commands   /   New JSON file path",
            };
            d.label(rect(x + 24, 111, 646, 45), title, 2, d.ink, false);
            d.link(rect(x + 681, 115, 40, 32), Tool::Close, "×", false);
            d.fill(rect(x + 20, 159, 700, 37), d.pale, 8);
            if unsafe { IsWindowVisible(self.w) } == 0 {
                d.label(
                    rect(x + 32, 159, 666, 37),
                    &text(self.edits[2]),
                    0,
                    d.ink,
                    false,
                )
            }
            if list {
                let start = (dev.selected + 1).saturating_sub(count);
                for (n, c) in dev.rows.iter().enumerate().skip(start).take(count) {
                    let y = 206 + (n - start) as i32 * 38;
                    let a = Act::Developer(d.tools.len());
                    d.area(rect(x + 18, y, 704, 36), Tool::Pick(n));
                    if n == dev.selected || d.hover == a {
                        d.fill(rect(x + 18, y, 704, 36), d.pale, 8)
                    }
                    d.label(
                        rect(x + 32, y, 514, 36),
                        &c.name,
                        1,
                        if n == dev.selected { d.blue } else { d.ink },
                        false,
                    );
                    d.label(rect(x + 548, y, 157, 36), &c.keys, 5, d.muted, true)
                }
                if dev.rows.is_empty() {
                    d.label(
                        rect(x + 32, 207, 640, 35),
                        "No matching commands",
                        0,
                        d.muted,
                        false,
                    )
                }
                d.label(rect(x+30,104+height-43,660,38),&format!("↑ ↓   Navigate       Enter   Select       Esc   Close                         {} results",dev.rows.len()),5,d.muted,false)
            } else {
                d.label(
                    rect(x + 24, 202, 684, 30),
                    if matches!(mode, Mode::Edit(_)) {
                        "Ctrl+Alt+K   •   {file}   {files}   {folder}   {name}   {ext}   {repo}"
                    } else {
                        "Enter to confirm    •    Esc to cancel"
                    },
                    0,
                    d.muted,
                    false,
                );
                d.link(rect(x + 582, 240, 130, 36), Tool::Submit, "Confirm", true)
            }
            return;
        }
        if let Some(v) = &dev.view {
            d.hits.clear();
            d.fill(rect(0, 0, w, h), d.bg, 0);
            d.fill(rect(0, 0, w, 68), d.soft, 0);
            d.label(rect(26, 12, w - 560, 44), &v.title, 2, d.ink, false);
            d.link(rect(w - 94, 14, 78, 38), Tool::Close, "Close", false);
            let half = w / 2;
            if let Some(paths) = &v.files {
                d.label(
                    rect(w - 555, 14, 141, 38),
                    &format!("{} differences", v.changes.len()),
                    1,
                    d.blue,
                    true,
                );
                d.link(
                    rect(w - 414, 14, 172, 38),
                    Tool::White,
                    "Ignore whitespace",
                    v.white,
                );
                d.link(rect(w - 239, 14, 70, 38), Tool::Next(true), "Prev", false);
                d.link(rect(w - 169, 14, 70, 38), Tool::Next(false), "Next", false);
                for (i, p) in paths.iter().enumerate() {
                    d.label(
                        rect(22 + i as i32 * half, 70, half - 35, 42),
                        &p.display().to_string(),
                        1,
                        d.muted,
                        false,
                    )
                }
                d.fill(rect(half - 1, 68, 2, h - 68), d.line, 0)
            }
            for (i, (l, r, changed)) in v
                .lines
                .iter()
                .skip(v.top)
                .take(((h - 144) / 25) as usize)
                .enumerate()
            {
                let y = 110 + 25 * i as i32;
                for (j, s) in [l, r]
                    .iter()
                    .take(if v.files.is_some() { 2 } else { 1 })
                    .enumerate()
                {
                    let x = half * j as i32;
                    let width = if v.files.is_some() { half } else { w };
                    if *changed && !s.is_empty() {
                        d.fill(
                            rect(x + 1, y, width - 2, 25),
                            match (self.dark, j) {
                                (true, 0) => 0x502933,
                                (true, _) => 0x163d32,
                                (false, 0) => 0xffe2e1,
                                _ => 0xdaf6e5,
                            },
                            0,
                        )
                    }
                    let line = s
                        .chars()
                        .skip(v.left)
                        .take(520)
                        .collect::<String>()
                        .replace('\t', "    ");
                    d.label(rect(x + 18, y, width - 30, 25), &line, 0, d.ink, false)
                }
            }
            d.fill(rect(0, h - 34, w, 34), d.soft, 0);
            d.label(rect(22,h-34,w-44,34),&format!("Read only     •     {} rows     •     ↑ ↓   Scroll      ← →   Pan      F3   Next change      Esc   Close",v.lines.len()),5,d.muted,false);
            return;
        }
        let x = w - 24 - 312;
        d.link(rect(x, 120, 38, 35), Tool::Palette, ">_", false);
        let info = if dev.working {
            "Working…"
        } else if dev.pending && dev.repo.branch.is_empty() {
            "Git …"
        } else if !dev.error.is_empty() {
            "Git • error"
        } else if !dev.repo.branch.is_empty() {
            &dev.repo.branch
        } else {
            "Commands"
        };
        let end = x - 6;
        let width = (end - 350).clamp(80, 166);
        d.link(
            rect(end - width, 120, width, 35),
            if dev.repo.branch.is_empty() && dev.error.is_empty() {
                Tool::Palette
            } else {
                Tool::Status
            },
            info,
            true,
        );
        let panel = self.panel();
        if panel == 0 {
            return;
        }
        let y = h - 41 - panel;
        let t = &dev.terms[dev.active];
        d.hits.retain(|(r, _)| r.top < y || r.left < 214);
        d.fill(rect(226, y, w - 238, panel), 0x101620, 0);
        d.fill(rect(226, y, w - 238, 43), d.soft, 0);
        if !dev.max {
            d.area(rect(226, y - 4, w - 238, 11), Tool::Grip);
            d.fill(rect(w / 2 + 62, y + 2, 74, 3), d.line, 2)
        }
        let slots = ((w - 238 - 443) / 110).max(1) as usize;
        let first = (dev.active + 1).saturating_sub(slots);
        for (i, tab) in dev.terms.iter().enumerate().skip(first).take(slots) {
            d.link(
                rect(234 + (i - first) as i32 * 110, y + 7, 108, 31),
                Tool::Tab(i),
                &format!(
                    "{}  {}{}",
                    i + 1,
                    tab.name,
                    if tab.ended.load(Ordering::Relaxed) {
                        " ×"
                    } else {
                        ""
                    }
                ),
                i == dev.active,
            )
        }
        let mut start = w - 448;
        for (tool, name, width, active) in [
            (Tool::Palette, "Tabs", 55, false),
            (Tool::Shell(0), "+ PS", 55, false),
            (Tool::Shell(1), "CMD", 52, false),
            (Tool::Shell(2), "Bash", 53, false),
            (Tool::Follow, "Follow", 69, dev.config.follow),
            (
                Tool::Max,
                if dev.max { "Restore" } else { "Max" },
                72,
                false,
            ),
            (Tool::Show, "–", 34, false),
            (Tool::Kill, "×", 36, false),
        ] {
            d.link(rect(start, y + 7, width, 31), tool, name, active);
            start += width
        }
        d.area(rect(226, y + 43, w - 238, panel - 43), Tool::Focus);
        t.dirty.store(false, Ordering::Relaxed);
        let parser = t.screen.lock().unwrap();
        let screen = parser.screen();
        let (rows, cols) = screen.size();
        unsafe {
            let font = CreateFontW(
                -16,
                9,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Consolas").as_ptr(),
            );
            let prev = SelectObject(d.dc, font);
            for row in 0..rows {
                for col in 0..cols {
                    let Some(cell) = screen.cell(row, col) else {
                        continue;
                    };
                    let (x, y) = (240 + 9 * col as i32, y + 47 + 18 * row as i32);
                    let mut fg = color(cell.fgcolor(), 0xdce6f6);
                    let mut bg = color(cell.bgcolor(), 0x101620);
                    if cell.inverse() {
                        std::mem::swap(&mut fg, &mut bg)
                    }
                    let at = row as usize * cols as usize + col as usize;
                    if dev
                        .selection
                        .is_some_and(|(a, b)| a != b && (a.min(b)..=a.max(b)).contains(&at))
                    {
                        bg = 0x305a8e;
                    }
                    if bg != 0x101620 {
                        d.fill(rect(x, y, 9, 18), bg, 0)
                    }
                    if !cell.contents().is_empty() && cell.contents() != " " {
                        let buf = wide(cell.contents());
                        SetTextColor(d.dc, rgb(fg));
                        TextOutW(d.dc, x, y, buf.as_ptr(), (buf.len() - 1) as i32);
                    }
                    if dev.focus && !screen.hide_cursor() && screen.cursor_position() == (row, col)
                    {
                        d.fill(rect(x, y + 16, 9, 2), 0x76baff, 0)
                    }
                }
            }
            SelectObject(d.dc, prev);
            DeleteObject(font);
        }
    }
}
fn color(c: vt100::Color, default: u32) -> u32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
        vt100::Color::Idx(i) if i < 16 => [
            0x22252b, 0xef6363, 0x71d494, 0xeac774, 0x72aaff, 0xbb8aee, 0x60c8cc, 0xc1c6d2,
            0x8894a9, 0xff7373, 0x88efaa, 0xffdf76, 0x99caff, 0xdbafff, 0x76ecf3, 0xffffff,
        ][i as usize],
        vt100::Color::Idx(i) if i >= 232 => (8 + 10 * (i as u32 - 232)) * 0x010101,
        vt100::Color::Idx(i) => {
            let n = i - 16;
            let channel = |a: u8| if a == 0 { 0 } else { 55 + 40 * a };
            u32::from_be_bytes([0, channel(n / 36), channel(n / 6 % 6), channel(n % 6)])
        }
    }
}

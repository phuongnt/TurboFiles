use super::*;
use features::{
    Cmd::*,
    Page::{self, *},
};
use std::sync::atomic::Ordering::Relaxed;
impl App {
    pub(super) fn links(&self) -> impl Iterator<Item = (Page, u32, &'static str)> {
        let c = &self.extra.cfg;
        [
            (c.nav, Groups, 0xe734, self.l("Favorites", "Yêu thích")),
            (
                c.search,
                Deep,
                0xe721,
                self.l("Search tree", "Tìm thư mục con"),
            ),
            (
                c.profiles,
                Spaces,
                0xe8a9,
                self.l("Workspaces", "Không gian"),
            ),
            (
                c.transfers,
                Transfers,
                0xe896,
                self.l("Transfers", "Truyền tệp"),
            ),
        ]
        .into_iter()
        .filter_map(|(on, p, g, n)| on.then_some((p, g, n)))
    }
    pub(super) fn hub_draw(&self, d: &mut Draw) {
        let e = &self.extra;
        let Some(p) = e.mode else { return };
        let c = &e.cfg;
        let l = |a, b| self.l(a, b);
        let x = self.width / 2 - 350;
        let h = self.height;
        d.hits.clear();
        d.tools.clear();
        d.fill(rect(0, 0, self.width, h), d.soft, 0);
        d.fill(rect(x - 28, 42, 756, h - 64), d.bg, 18);
        let title = match p {
            Features => l("Features", "Tính năng"),
            Display => l("File list", "Danh sách tệp"),
            Deep => l("Search subfolders", "Tìm trong thư mục con"),
            Recent => l("Recent folders", "Thư mục gần đây"),
            Quick => l("Quick switch", "Chuyển nhanh"),
            Spaces => l("Workspaces", "Không gian làm việc"),
            Groups => l("Favorite groups", "Nhóm yêu thích"),
            Add => l("Add to group", "Thêm vào nhóm"),
            Save => l("Save workspace", "Lưu không gian"),
            Import => l("Open workspace JSON", "Mở JSON"),
            Export => l("Export current workspace", "Xuất không gian hiện tại"),
            Transfers => l("Transfers", "Truyền tệp"),
        };
        d.label(rect(x, 57, 525, 42), title, 3, d.ink, false);
        let btn = |d: &mut Draw, left, y, w, cmd, g, s: &str, a| {
            d.button(rect(x + left, y, w, 34), Act::Hub(cmd), g, s, true, a)
        };
        btn(
            d,
            656,
            60,
            40,
            if p == Display { Show(Features) } else { Close },
            0xe711,
            "",
            false,
        );
        if !e.message.is_empty() {
            d.label(rect(x, h - 62, 700, 34), &e.message, 0, 0xd65745, false)
        }
        if matches!(p, Features | Display) {
            let flags = c.flags();
            let step = ((h - 198) / 6).clamp(34, 63);
            if p == Features {
                btn(
                    d,
                    0,
                    106,
                    215,
                    Show(Display),
                    0xe713,
                    l("Customize file list", "Tùy chỉnh danh sách"),
                    true,
                )
            } else {
                d.label(
                    rect(x, 104, 700, 37),
                    l(
                        "Drag the column dividers to change widths.",
                        "Kéo đường phân cách để chỉnh độ rộng.",
                    ),
                    0,
                    d.muted,
                    false,
                )
            }
            let labels = if p == Features {
                [
                    l("Instant Search", "Tìm kiếm nhanh"),
                    l("Smart Navigation", "Điều hướng thông minh"),
                    l("Transfer Manager", "Quản lý truyền tệp"),
                    l("Workspace Profiles", "Không gian làm việc"),
                    l("Professional UI", "Giao diện nâng cao"),
                    l("Performance Engine", "Tối ưu hiệu năng"),
                ]
            } else {
                [
                    l("Compact rows", "Hàng thu gọn"),
                    l("Font size", "Cỡ chữ"),
                    l("Accent", "Màu nhấn"),
                    l("Type", "Loại"),
                    l("Extension", "Đuôi tệp"),
                    l("Created", "Ngày tạo"),
                ]
            };
            for (i, name) in labels.iter().enumerate() {
                let y = 148 + i as i32 * step;
                let cmd = Act::Hub(Toggle(i + if p == Features { 0 } else { 6 }));
                let on = if p == Features {
                    flags[i]
                } else {
                    [c.compact, true, true, c.cols[0], c.cols[1], c.cols[2]][i]
                };
                let r = rect(x, y, 700, step - 2);
                d.hit(r, cmd);
                if self.hover == cmd {
                    d.fill(r, d.soft, 8)
                }
                d.label(rect(x + 12, y, 340, step), name, 1, d.ink, false);
                if p == Features {
                    d.label(
                        rect(x + 345, y, 240, step),
                        [
                            "Ctrl + E",
                            "Ctrl + K    /    Ctrl + H",
                            "Ctrl + J",
                            "JSON  •  Dual pane",
                            "DPI  •  restart",
                            "Cache  •  I/O",
                        ][i],
                        0,
                        d.muted,
                        false,
                    )
                }
                let v = match (p, i) {
                    (Display, 1) => format!("{} px", 14 + e.font()),
                    (Display, 2) => ["Blue", "Teal", "Violet", "Orange"][c.accent % 4].into(),
                    _ => if on {
                        l("On", "Bật")
                    } else {
                        l("Off", "Tắt")
                    }
                    .into(),
                };
                let r = rect(x + 598, y + step / 2 - 14, 92, 28);
                d.fill(r, if on { d.pale } else { d.soft }, 14);
                d.label(r, &v, 1, if on { d.blue } else { d.muted }, true)
            }
            return;
        }
        if p == Transfers {
            let m = &e.manager;
            d.label(
                rect(x, 105, 700, 38),
                &format!(
                    "{}   •   {} {}",
                    if m.active.is_none() {
                        l("Idle", "Đang nghỉ")
                    } else if m.cut {
                        "Move"
                    } else {
                        "Copy"
                    },
                    m.queue.len(),
                    l("queued", "đang chờ")
                ),
                1,
                d.blue,
                false,
            );
            if let Some(t) = &m.active {
                let done = t.done.load(Relaxed);
                let total = t.total.load(Relaxed);
                let speed = done as f64 / t.elapsed().max(0.001);
                let ratio = (done as f64 / total.max(1) as f64).min(1.);
                d.label(
                    rect(x, 145, 700, 36),
                    &t.current.lock().unwrap().display().to_string(),
                    0,
                    d.ink,
                    false,
                );
                d.fill(rect(x, 193, 700, 8), d.line, 4);
                d.fill(rect(x, 193, (700. * ratio) as i32, 8), d.blue, 4);
                d.label(
                    rect(x, 211, 700, 34),
                    &if t.ready.load(Relaxed) {
                        format!(
                            "{:.1}%     {} / {}     {:.1} MB/s     ETA {:.0}s     {} / {} files",
                            100. * ratio,
                            size(done),
                            size(total),
                            speed / 1e6,
                            total.saturating_sub(done) as f64 / speed.max(1.),
                            t.completed.load(Relaxed),
                            t.count.load(Relaxed)
                        )
                    } else {
                        "Preparing…".into()
                    },
                    1,
                    d.ink,
                    false,
                );
                if let Some(path) = t.conflict.lock().unwrap().as_ref() {
                    d.label(
                        rect(x, 252, 700, 34),
                        &format!("Already exists  •  {}", path.display()),
                        0,
                        d.ink,
                        false,
                    );
                    for (i, s) in ["Replace + backup", "Skip", "Keep both"].iter().enumerate() {
                        btn(
                            d,
                            i as i32 * 183,
                            296,
                            178,
                            Decision(i as u8 + 1),
                            0xe73e,
                            s,
                            i == 2,
                        )
                    }
                } else {
                    btn(
                        d,
                        0,
                        296,
                        158,
                        Pause,
                        0xe769,
                        if t.paused.load(Relaxed) {
                            "Resume"
                        } else {
                            "Pause"
                        },
                        true,
                    )
                }
                btn(d, 559, 296, 140, Cancel, 0xe711, l("Cancel", "Hủy"), false)
            }
            let y = if m.active.is_some() { 348 } else { 160 };
            for (i, line) in m.report.lines().enumerate() {
                d.label(rect(x, y + i as i32 * 34, 700, 33), line, 0, d.muted, false)
            }
            return;
        }
        if p.input() {
            d.label(rect(x,107,700,35),match p{Quick=>"Ctrl + K    •    Tabs, pins, favorites and recent folders",Deep=>"ext:rs    size:>1MB    modified:today    type:folder    !node_modules    !.git",Add=>"Group name",Save=>"Workspace name   •   Existing names are updated",Export=>"New JSON file path",_=>"JSON file path"},0,d.muted,false);
            d.fill(rect(x - 1, 158, 702, 39), d.blue, 8);
            d.fill(rect(x, 159, 700, 37), d.bg, 8);
            if unsafe { IsWindowVisible(self.w) } == 0 {
                d.label(
                    rect(x + 8, 159, 680, 37),
                    &text(self.edits[2]),
                    0,
                    d.ink,
                    false,
                )
            }
            if !matches!(p, Quick | Deep) {
                btn(
                    d,
                    0,
                    216,
                    170,
                    Submit,
                    0xe73e,
                    l("Continue", "Tiếp tục"),
                    true,
                );
                return;
            }
        }
        if p == Spaces {
            for (i, (pg, s)) in [
                (Save, "Save current"),
                (Import, "Import JSON"),
                (Export, "Export JSON"),
            ]
            .into_iter()
            .enumerate()
            {
                btn(d, i as i32 * 181, 108, 172, Show(pg), 0xe8e5, s, i == 0)
            }
        }
        if p == Groups {
            btn(
                d,
                0,
                108,
                230,
                Show(Add),
                0xe710,
                l("Add current folder", "Thêm thư mục hiện tại"),
                true,
            )
        }
        let y = if p.input() { 211 } else { 155 };
        let cap = ((h - y - 66) / 44).max(1) as usize;
        for (i, n) in (0..e.len())
            .skip((e.index / cap) * cap)
            .take(cap)
            .enumerate()
        {
            let top = y + i as i32 * 44;
            let a = Act::Hub(Pick(n));
            let r = rect(x, top, 700, 41);
            d.hit(r, a);
            if n == e.index || self.hover == a {
                d.fill(r, if n == e.index { d.pale } else { d.soft }, 8)
            }
            let s = match p {
                Groups => format!("{}    •    {}", c.groups[n].0, c.groups[n].1.display()),
                Spaces => format!(
                    "{}    •    {} tabs",
                    c.spaces[n].name,
                    c.spaces[n].tabs.lines().count().saturating_sub(1)
                ),
                _ => e.paths[n].display().to_string(),
            };
            d.label(rect(x + 14, top, 632, 41), &s, 0, d.ink, false);
            if matches!(p, Groups | Spaces) {
                btn(d, 653, top + 3, 40, Remove(n), 0xe711, "", false)
            }
        }
        if e.message.is_empty() {
            d.label(
                rect(x, h - 62, 700, 34),
                &format!(
                    "{}{}    {}    ↑ ↓    Enter    Esc    {}",
                    e.len(),
                    if e.len() >= search::LIMIT { "+" } else { "" },
                    if e.pending { "Searching…" } else { "" },
                    if e.missed > 0 {
                        format!("{} skipped", e.missed)
                    } else {
                        String::new()
                    }
                ),
                0,
                d.muted,
                false,
            )
        }
    }
}

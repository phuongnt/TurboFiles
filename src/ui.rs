use super::*;
mod developer;
mod notice;
pub use notice::Notice;
mod hub;
impl features::Extras {
    pub fn font(&self) -> i32 {
        if self.cfg.style {
            self.cfg.font.clamp(-1, 2)
        } else {
            0
        }
    }
}
impl App {
    pub fn update_fonts(&mut self) {
        unsafe {
            let old = self.fonts;
            self.fonts = fonts(self.extra.font());
            for e in self.edits {
                SendMessageW(e, WM_SETFONT, self.fonts[0] as usize, 1);
            }
            for f in old {
                DeleteObject(f);
            }
        }
    }
}
pub unsafe fn fonts(font: i32) -> [HFONT; 6] {
    [
        (-14, 400),
        (-14, 600),
        (-20, 600),
        (-26, 600),
        (-16, 400),
        (-12, 600),
    ]
    .map(|(n, b)| {
        CreateFontW(
            if n == -14 { n - font } else { n },
            0,
            0,
            0,
            b,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(if n == -16 {
                "Segoe MDL2 Assets"
            } else {
                "Segoe UI"
            })
            .as_ptr(),
        )
    })
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
struct Draw {
    tools: Vec<dev::Tool>,
    dc: HDC,
    f: [HFONT; 6],
    bg: u32,
    soft: u32,
    ink: u32,
    muted: u32,
    line: u32,
    blue: u32,
    pale: u32,
    hover: Act,
    hits: Vec<(RECT, Act)>,
}
impl Draw {
    fn fill(&self, r: RECT, color: u32, radius: i32) {
        unsafe {
            SetDCBrushColor(self.dc, rgb(color));
            if radius == 0 {
                FillRect(self.dc, &r, GetStockObject(DC_BRUSH));
            } else {
                RoundRect(self.dc, r.left, r.top, r.right, r.bottom, radius, radius);
            }
        }
    }
    fn label(&self, r: RECT, s: &str, f: usize, color: u32, center: bool) {
        unsafe {
            SelectObject(self.dc, self.f[f]);
            SetTextColor(self.dc, rgb(color));
            let mut buf = wide(s);
            DrawTextW(
                self.dc,
                buf.as_mut_ptr(),
                -1,
                &mut { r },
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if center { DT_CENTER } else { 0 },
            );
        }
    }
    fn icon(&self, r: RECT, c: u32, color: u32) {
        self.label(r, &char::from_u32(c).unwrap().to_string(), 4, color, true)
    }
    fn hit(&mut self, r: RECT, a: Act) {
        self.hits.push((r, a))
    }
    fn button(&mut self, r: RECT, a: Act, c: u32, s: &str, on: bool, active: bool) {
        let primary = a == Act::New;
        let color = if !on {
            if self.bg == 0xffffff {
                0x98a6bc
            } else {
                0x647289
            }
        } else if primary {
            0xffffff
        } else if active {
            self.blue
        } else if a == Act::Trash {
            0xe25656
        } else {
            self.ink
        };
        if primary {
            self.fill(r, if self.hover == a { 0x4175f0 } else { 0x275bd9 }, 14)
        } else if active || self.hover == a && on {
            self.fill(r, self.pale, 14)
        }
        if on {
            self.hit(r, a)
        }
        if s.is_empty() {
            self.icon(r, c, color)
        } else {
            self.icon(rect(r.left, r.top, 35, r.bottom - r.top), c, color);
            self.label(
                RECT {
                    left: r.left + 35,
                    ..r
                },
                s,
                0,
                color,
                false,
            )
        }
    }
    fn folder(&self, x: i32, y: i32, w: i32) {
        self.fill(rect(x, y, w / 2, 6), 0xf5a620, 4);
        self.fill(rect(x, y + 3, w, w * 2 / 3), 0xffb322, 4);
        self.fill(rect(x, y + 5, w, w * 2 / 3 - 2), 0xffd334, 4)
    }
}
fn date(n: u64) -> String {
    unsafe {
        let ft = FILETIME {
            dwLowDateTime: n as _,
            dwHighDateTime: (n >> 32) as _,
        };
        let mut local = FILETIME::default();
        let mut s = SYSTEMTIME::default();
        FileTimeToLocalFileTime(&ft, &mut local);
        FileTimeToSystemTime(&local, &mut s);
        format!(
            "{:02}/{:02}/{:04}  {:02}:{:02}",
            s.wDay, s.wMonth, s.wYear, s.wHour, s.wMinute
        )
    }
}
impl App {
    pub fn sidebar_limit(&self) -> usize {
        let visible = ((self.height - 104) / 40).max(1) as usize;
        let fixed = self.side.iter().filter(|x| !self.pinned(&x.0)).count();
        (self.links().count() + self.pins.len() + fixed + 1 + usize::from(!self.pins.is_empty()))
            .saturating_sub(visible)
    }
    pub fn capacity(&self) -> usize {
        ((self.height - self.panel() - 302) / self.row_height()).max(1) as usize
    }
    fn fields(&self) -> [RECT; 2] {
        let right = self.width - 24;
        let search = ((right - 238) / 4).max(174);
        [
            rect(392, 64, right - search - 404, 38),
            rect(right - search, 64, search, 38),
        ]
    }
    pub fn layout(&mut self) {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(self.w, &mut r);
            self.width = r.right.max(900);
            self.height = r.bottom.max(430);
            self.resize_term();
            let overlay = self.overlay();
            let [a, b] = self.fields();
            for (i, r) in [
                a,
                b,
                if overlay {
                    rect(self.width / 2 - 350, 159, 700, 37)
                } else {
                    rect(self.width / 2 - 196, self.height / 2 - 18, 392, 34)
                },
            ]
            .iter()
            .enumerate()
            {
                let x = if i == 2 { 9 } else { 38 };
                MoveWindow(
                    self.edits[i],
                    r.left + x,
                    r.top + 9,
                    r.right - r.left - x - 6,
                    21,
                    1,
                );
                ShowWindow(
                    self.edits[i],
                    if !self.settings
                        && (i != 0 || self.address || !self.options.crumbs)
                        && self.notice.is_none()
                        && if overlay {
                            i == 2
                                && (self.extra.mode.is_some_and(features::Page::input)
                                    || self.dev.as_ref().is_some_and(|d| d.mode.is_some()))
                        } else {
                            (i == 2) == self.dialog.is_some()
                        }
                    {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
            if !self.loading {
                self.scroll(0)
            }
        }
    }
    pub unsafe fn paint(&mut self, out: HDC, save: bool) {
        let (w, h) = (self.width, self.height);
        let dc = CreateCompatibleDC(out);
        let reuse = self.extra.cfg.fast && !save && w as i64 * h as i64 <= 4200000;
        let bmp = if reuse {
            self.extra.buffer.get(out, w, h)
        } else {
            CreateCompatibleBitmap(out, w, h)
        };
        let old = SelectObject(dc, bmp);
        if reuse && IsWindowVisible(self.w) != 0 {
            let mut clip = RECT::default();
            if GetClipBox(out, &mut clip) > 1 {
                IntersectClipRect(dc, clip.left, clip.top, clip.right, clip.bottom);
            }
        }
        SelectObject(dc, GetStockObject(NULL_PEN));
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SetBkMode(dc, TRANSPARENT as _);
        let [bg, soft, ink, muted, line, blue, pale] = if self.dark {
            [
                0x1a1e27, 0x13171f, 0xeaeff8, 0xacbad0, 0x434d5e, 0x8bb5ff, 0x283d60,
            ]
        } else {
            [
                0xffffff, 0xf5f7fb, 0x1a283d, 0x586981, 0xdee5ef, 0x275bd9, 0xe3ecff,
            ]
        };
        let blue = if self.extra.cfg.style {
            match (self.extra.cfg.accent, self.dark) {
                (1, true) => 0x68dfca,
                (1, false) => 0x08796e,
                (2, true) => 0xc4adff,
                (2, false) => 0x724ac9,
                (3, true) => 0xffb19c,
                (3, false) => 0xb44822,
                _ => blue,
            }
        } else {
            blue
        };
        let mut d = Draw {
            tools: vec![],
            dc,
            f: self.fonts,
            bg,
            soft,
            ink,
            muted,
            line,
            blue,
            pale,
            hover: self.hover,
            hits: Vec::with_capacity(70),
        };
        self.draw(&mut d);
        self.developer_draw(&mut d);
        self.hub_draw(&mut d);
        if let Some(dev) = &mut self.dev {
            dev.targets = std::mem::take(&mut d.tools);
        }
        if let Some(n) = &self.notice {
            n.draw(self, &mut d)
        }
        drag::targets(self, &d.hits);
        self.hits = d.hits;
        BitBlt(out, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        if save {
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: w,
                    biHeight: h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bytes = vec![0u8; (54 + w * h * 4) as usize];
            bytes[..2].copy_from_slice(b"BM");
            for (i, n) in [
                (2, 54 + w * h * 4),
                (10, 54),
                (14, 40),
                (18, w),
                (22, h),
                (26, 1 + 32 * 65536),
            ] {
                bytes[i..i + 4].copy_from_slice(&n.to_le_bytes());
            }
            GetDIBits(
                dc,
                bmp,
                0,
                h as _,
                bytes[54..].as_mut_ptr().cast(),
                &mut bi,
                DIB_RGB_COLORS,
            );
            fs::write(if self.dark { "dark.bmp" } else { "light.bmp" }, bytes).unwrap();
        }
        if !reuse {
            DeleteObject(bmp);
        }
        DeleteDC(dc);
    }
    fn draw(&self, d: &mut Draw) {
        use Act::*;
        let (w, h) = (self.width, self.height);
        let right = w - 24;
        let l = |a, b| self.l(a, b);
        let (ink, muted, blue) = (d.ink, d.muted, d.blue);
        d.fill(rect(0, 0, w, h), d.bg, 0);
        d.fill(rect(0, 0, 214, h), d.soft, 0);
        unsafe {
            DrawIconEx(
                d.dc,
                18,
                19,
                LoadIconW(GetModuleHandleW(null()), 1 as _),
                36,
                36,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
        d.label(rect(62, 18, 150, 38), "TurboFiles", 2, ink, false);
        d.label(
            rect(22, 76, 144, 25),
            l("QUICK ACCESS", "TRUY CẬP NHANH"),
            5,
            muted,
            false,
        );
        let pinned = self.pinned(self.t().dir());
        d.button(
            rect(166, 73, 32, 30),
            PinHere,
            if pinned { 0xe73e } else { 0xe710 },
            "",
            pinned || (!self.loading && self.err.is_empty()),
            true,
        );
        let mut y = 108 - self.offset.min(self.sidebar_limit()) as i32 * 40;
        let visible = |y: i32| y >= 108 && y + 36 <= h;
        for (p, g, name) in self.links() {
            if visible(y) {
                d.button(
                    rect(12, y, 190, 36),
                    Act::Hub(features::Cmd::Show(p)),
                    g,
                    name,
                    true,
                    p == features::Page::Transfers && self.extra.manager.active.is_some(),
                )
            }
            y += 40;
        }
        for (i, p) in self.pins.iter().enumerate() {
            if visible(y) {
                let active = quick::same(self.t().dir(), p);
                let hot = matches!(self.hover,Pinned(n)|Unpin(n) if n==i);
                let r = rect(12, y, 188, 36);
                d.hit(r, Pinned(i));
                if hot || active {
                    d.fill(r, d.pale, 14)
                }
                d.folder(21, y + 10, 19);
                d.label(
                    rect(48, y, 120, 36),
                    &self.title(p),
                    0,
                    if active { blue } else { ink },
                    false,
                );
                let end = rect(168, y + 3, 30, 30);
                if hot {
                    d.hit(end, Unpin(i));
                    d.label(end, "×", 2, muted, true)
                } else {
                    d.icon(end, 0xe718, muted)
                }
            }
            y += 40;
        }
        let mut group = "";
        for (i, (p, en, vi, icon)) in self.side.iter().enumerate() {
            if self.pinned(p) {
                continue;
            }
            let drives = *en == "Drive";
            let next = if drives {
                l("DRIVES", "Ổ ĐĨA")
            } else if !self.pins.is_empty() {
                l("LOCATIONS", "VỊ TRÍ")
            } else {
                ""
            };
            if group != next {
                group = next;
                if visible(y) {
                    d.label(rect(23, y + 8, 170, 25), group, 5, muted, false)
                }
                y += 40;
            }
            if visible(y) {
                let s = if drives {
                    format!("{} {}", l(en, vi), p.display())
                        .trim_end_matches('\\')
                        .to_owned()
                } else {
                    l(en, vi).to_owned()
                };
                d.button(
                    rect(12, y, 188, 36),
                    Side(i),
                    *icon,
                    &s,
                    true,
                    self.t().dir() == p,
                );
                if drives {
                    if let Some((_, free, total)) =
                        self.space.disks.iter().find(|(path, _, _)| path == p)
                    {
                        d.label(
                            rect(100, y, 97, 32),
                            &format!("{:.1} GiB", *free as f64 / 1073741824.),
                            5,
                            muted,
                            true,
                        );
                        d.fill(rect(47, y + 30, 139, 3), d.line, 2);
                        if *total > 0 {
                            d.fill(
                                rect(
                                    47,
                                    y + 30,
                                    ((total.saturating_sub(*free) as f64 / *total as f64) * 139.)
                                        as i32,
                                    3,
                                ),
                                if free < &(total / 10) { 0xe55454 } else { blue },
                                2,
                            )
                        }
                    }
                }
            }
            y += 40;
        }
        let max = self.sidebar_limit();
        if max > 0 {
            let track = h - 118;
            let thumb = (track * track / (track + max as i32 * 40)).max(24);
            d.fill(
                rect(
                    207,
                    109 + (track - thumb) * self.offset.min(max) as i32 / max as i32,
                    4,
                    thumb,
                ),
                d.line,
                4,
            );
        }
        if self.settings {
            self.settings_panel(d);
            return;
        }
        let available = right - 238 - 238;
        let tw = (available / self.tabs.len() as i32).clamp(108, 194);
        let first = (self.active + 1).saturating_sub((available / tw) as usize);
        let mut x = 238;
        for (i, t) in self
            .tabs
            .iter()
            .enumerate()
            .skip(first)
            .take((available / tw) as usize)
        {
            let r = rect(x, 12, tw - 5, 36);
            let active = i == self.active;
            d.fill(
                r,
                if active
                    || self.hover == Tab(i)
                    || self.space.pane.as_ref().is_some_and(|p| p.index == i)
                {
                    d.pale
                } else {
                    d.soft
                },
                14,
            );
            d.hit(r, Tab(i));
            d.folder(x + 10, 23, 16);
            d.label(
                rect(x + 32, 12, tw - 67, 36),
                &self.title(t.dir()),
                0,
                if active { blue } else { ink },
                false,
            );
            let close = rect(x + tw - 34, 16, 26, 28);
            if t.pinned {
                d.icon(close, 0xe840, blue);
            } else {
                d.hit(close, Close(i));
                if self.hover == Close(i) {
                    d.fill(close, d.line, 8)
                }
                d.label(close, "×", 1, muted, true);
            }
            if self.space.tab_drag.is_some() && matches!(self.hover,Tab(j)|Close(j) if i==j) {
                d.fill(rect(x, 47, tw - 5, 3), blue, 2);
            }
            x += tw;
        }
        d.button(rect(x, 12, 36, 36), Plus, 0xe710, "", true, false);
        d.button(rect(right - 196, 12, 36, 36), All, 0xe70d, "", true, false);
        d.button(
            rect(right - 156, 12, 36, 36),
            Theme,
            if self.dark { 0xe706 } else { 0xe708 },
            "",
            true,
            false,
        );
        d.button(
            rect(right - 116, 12, 76, 36),
            Lang,
            0xe774,
            l("EN", "VI"),
            true,
            false,
        );
        d.button(
            rect(right - 36, 12, 36, 36),
            Settings,
            0xe713,
            "",
            true,
            false,
        );
        for (i, (a, c, on)) in [
            (Back, 0xe72b, self.t().pos > 0),
            (Forward, 0xe72a, self.t().pos + 1 < self.t().history.len()),
            (Up, 0xe74a, self.t().dir().parent().is_some()),
            (Refresh, 0xe72c, true),
        ]
        .into_iter()
        .enumerate()
        {
            d.button(rect(238 + i as i32 * 36, 65, 34, 36), a, c, "", on, false)
        }
        for (i, r) in self.fields().into_iter().enumerate() {
            d.hit(r, if i == 0 { Path } else { Search });
            d.fill(
                r,
                if unsafe { GetFocus() } == self.edits[i] {
                    blue
                } else {
                    d.line
                },
                14,
            );
            d.fill(rect(r.left + 1, 65, r.right - r.left - 2, 36), d.bg, 13);
            d.icon(
                rect(r.left, 64, 38, 38),
                if i == 0 { 0xe8a7 } else { 0xe721 },
                muted,
            );
            if i == 0 && self.options.crumbs && !self.address {
                self.breadcrumbs(d, r);
                continue;
            }
            if self.notice.is_some() || unsafe { IsWindowVisible(self.w) } == 0 {
                d.label(
                    rect(r.left + 38, 64, r.right - r.left - 46, 38),
                    &text(self.edits[i]),
                    0,
                    ink,
                    false,
                );
            }
        }
        d.label(
            rect(
                240,
                117,
                right - if self.dev.is_some() { 738 } else { 522 },
                42,
            ),
            &self.title(self.t().dir()),
            3,
            ink,
            false,
        );
        for (i, (a, c)) in [
            (Checkboxes, 0xe73a),
            (CopyPath, 0xe71b),
            (Terminal, 0xe756),
            (Split, 0xe89f),
        ]
        .into_iter()
        .enumerate()
        {
            d.button(
                rect(right - 268 + i as i32 * 46, 120, 38, 35),
                a,
                c,
                "",
                true,
                (a == Split && self.space.pane.is_some()) || (a == Checkboxes && self.checkboxes),
            );
        }
        d.button(
            rect(right - 84, 120, 38, 35),
            Undo,
            0xe7a7,
            "",
            !self.undo.is_empty() && !self.busy,
            false,
        );
        d.button(
            rect(right - 38, 120, 38, 35),
            Reopen,
            0xe8a7,
            "",
            !self.closed.is_empty(),
            false,
        );
        let count = if self.loading {
            0
        } else {
            self.t().selected.len()
        };
        let sel = count > 0;
        x = 238;
        for (a, c, s, width, on) in [
            (New, 0xe710, l("New folder", "Thư mục mới"), 138, true),
            (Cut, 0xe8c6, l("Cut", "Cắt"), 73, sel && !self.busy),
            (Copy, 0xe8c8, l("Copy", "Sao chép"), 104, sel && !self.busy),
            (
                Paste,
                0xe77f,
                l("Paste", "Dán"),
                76,
                (self.clip.is_some() || clipboard::available()) && !self.busy,
            ),
            (
                Rename,
                0xe8ac,
                l("Rename", "Đổi tên"),
                98,
                sel && !self.busy,
            ),
            (Trash, 0xe74d, l("Delete", "Xóa"), 88, sel && !self.busy),
        ] {
            let narrow = right - 238 < 753 && a != New;
            let ww = if narrow { 40 } else { width };
            d.button(
                rect(x, 172, ww, 36),
                a,
                c,
                if narrow { "" } else { s },
                on,
                false,
            );
            x += ww + 4;
        }
        d.button(
            rect(x, 172, 146, 36),
            Hidden,
            if self.hidden { 0xe73a } else { 0xe739 },
            l("Show hidden", "Hiện mục ẩn"),
            true,
            false,
        );
        if let Some(p) = &self.space.pane {
            self.draw_pair(d, p)
        } else {
            let cfg = &self.extra.cfg;
            let mut cols = [238; 7];
            cols[6] = right - 12;
            for i in (1..6).rev() {
                let width = if !cfg.style {
                    [0, 153, 190, 0, 0, 0][i]
                } else if i < 3 || cfg.cols[i - 3] {
                    cfg.widths[i].clamp(60, 480)
                } else {
                    0
                };
                cols[i] = (cols[i + 1] - width).max(410 + 60 * (i as i32 - 1));
            }
            d.fill(rect(238, 226, right - 238, 33), d.soft, 8);
            for (i, s) in [
                l("Name", "Tên"),
                l("Size", "Dung lượng"),
                l("Date modified", "Sửa lần cuối"),
                l("Type", "Loại"),
                l("Extension", "Đuôi"),
                l("Created", "Ngày tạo"),
            ]
            .iter()
            .enumerate()
            {
                if cols[i + 1] <= cols[i] {
                    continue;
                }
                let r = rect(cols[i], 226, cols[i + 1] - cols[i], 33);
                d.hit(r, Sort(i));
                if self.hover == Sort(i) {
                    d.fill(r, d.pale, 8)
                }
                d.label(
                    RECT {
                        left: r.left + if i == 0 && self.checkboxes { 37 } else { 9 },
                        ..r
                    },
                    &format!(
                        "{}{}",
                        s,
                        if i != self.t().col {
                            ""
                        } else if self.t().rev {
                            "   ↓"
                        } else {
                            "   ↑"
                        }
                    ),
                    1,
                    muted,
                    false,
                )
            }
            if self.checkboxes {
                let header = rect(238, 226, 32, 33);
                d.hit(header, ToggleAll);
                if count > 0 && count < self.rows.len() {
                    d.icon(header, 0xe739, blue);
                    d.fill(rect(249, 242, 10, 2), blue, 0)
                } else {
                    d.icon(
                        header,
                        if count > 0 { 0xe73a } else { 0xe739 },
                        if count > 0 || self.hover == ToggleAll {
                            blue
                        } else {
                            muted
                        },
                    );
                }
            }
            let word = if cfg.style && !self.t().query.is_empty() {
                self.t()
                    .query
                    .split_whitespace()
                    .find(|s| !s.contains(':') && !s.starts_with('!'))
                    .map(str::to_lowercase)
            } else {
                Option::None
            };
            let shift = 32 - self.check_width();
            for (n, &idx) in self
                .rows
                .iter()
                .enumerate()
                .skip(self.t().top)
                .take(self.capacity())
            {
                let f = &self.data[idx];
                let y = 260 + self.row_height() * (n - self.t().top) as i32;
                let r = rect(238, y, right - 249, self.row_height());
                d.hit(r, Row(n));
                if self.t().selected.contains(&f.path) {
                    d.fill(r, d.pale, 10)
                } else if self.hover == Row(n) {
                    d.fill(r, d.soft, 10)
                }
                if self.options.icons
                    && self
                        .icons
                        .draw(d.dc, f, 279 - shift, y + self.row_height() / 2 - 8)
                {
                } else if f.dir {
                    d.folder(276 - shift, y + self.row_height() / 2 - 9, 22)
                } else {
                    let (glyph, col) = match f.key.rsplit('.').next().unwrap_or("") {
                        "png" | "jpeg" | "jpg" | "gif" | "bmp" | "webp" => (0xeb9f, 0x32b780),
                        "mp4" | "avi" | "mov" | "mkv" => (0xe714, 0x9370db),
                        "mp3" | "wav" | "flac" => (0xe8d6, 0xed4791),
                        "pdf" => (0xe8a5, 0xd96363),
                        "zip" | "rar" | "7z" => (0xe7b8, 0xb15ad7),
                        "exe" => (0xecaa, blue),
                        "cs" | "rt" | "js" | "ps1" | "rs" => (0xe943, 0x14adac),
                        _ => (0xe8a5, blue),
                    };
                    d.icon(rect(269 - shift, y, 36, self.row_height()), glyph, col)
                }
                if self.checkboxes {
                    let checked = self.t().selected.contains(&f.path);
                    d.icon(
                        rect(238, y, 32, self.row_height()),
                        if checked { 0xe73a } else { 0xe739 },
                        if checked { blue } else { muted },
                    );
                }
                if let Some(q) = &word {
                    if let Some(pos) = f.key.find(q) {
                        let name = f.name();
                        if let (Some(before), Some(matched)) =
                            (name.get(..pos), name.get(pos..pos + q.len()))
                        {
                            let measure = |s: &str| unsafe {
                                SelectObject(d.dc, d.f[0]);
                                let w = wide(s);
                                let mut result = SIZE::default();
                                GetTextExtentPoint32W(
                                    d.dc,
                                    w.as_ptr(),
                                    (w.len() - 1) as i32,
                                    &mut result,
                                );
                                result.cx
                            };
                            let x = 305 - shift + measure(before);
                            let width = measure(matched).min(cols[1] - x - 35);
                            if width > 0 {
                                d.fill(
                                    rect(x, y + self.row_height() / 2 - 10, width, 20),
                                    if self.dark { 0x52452c } else { 0xffecaf },
                                    3,
                                )
                            }
                        }
                    }
                }
                d.label(
                    rect(
                        305 - shift,
                        y,
                        cols[1] - 313 + shift - self.mark(d, f, cols[1], y),
                        self.row_height(),
                    ),
                    &f.name(),
                    0,
                    if cfg.style && !self.t().query.is_empty() {
                        blue
                    } else {
                        ink
                    },
                    false,
                );
                for i in 1..6 {
                    if cols[i + 1] <= cols[i] {
                        continue;
                    }
                    let value = match i {
                        1 if f.dir => "—".into(),
                        1 => size(f.size),
                        2 => date(f.time),
                        3 => if f.dir {
                            l("Folder", "Thư mục")
                        } else {
                            l("File", "Tệp")
                        }
                        .into(),
                        4 => f.ext().into(),
                        _ => date(f.created),
                    };
                    d.label(
                        rect(
                            cols[i] + 7,
                            y,
                            cols[i + 1] - cols[i] - 10,
                            self.row_height(),
                        ),
                        &value,
                        0,
                        muted,
                        false,
                    )
                }
            }
            if cfg.style {
                for i in 1..6 {
                    if cols[i + 1] > cols[i] {
                        let a = Hub(features::Cmd::Divider(i));
                        d.hit(rect(cols[i] - 4, 226, 8, 33), a);
                        d.fill(
                            rect(cols[i], 234, 1, 17),
                            if self.hover == a { blue } else { d.line },
                            0,
                        )
                    }
                }
            }
            let cap = self.capacity();
            if self.rows.len() > cap {
                let len = (h - self.panel() - 302).max(36) as usize;
                let thumb = (len * cap / self.rows.len()).max(26);
                let y = 260 + (len - thumb) * self.t().top / (self.rows.len() - cap);
                d.hit(rect(right - 12, 260, 16, len as _), Scroll);
                d.fill(rect(right - 7, y as _, 6, thumb as _), d.line, 6);
            }
            if self.rows.is_empty() {
                let s = if self.loading {
                    l("Loading…", "Đang tải…")
                } else if !self.err.is_empty() {
                    &self.err
                } else if self.t().query.is_empty() {
                    l("This folder is empty", "Thư mục trống")
                } else {
                    l("No matching items", "Không tìm thấy mục phù hợp")
                };
                d.label(rect(238, (h + 200) / 2, right - 238, 36), s, 1, muted, true)
            }
        }
        d.fill(rect(238, h - 41, right - 238, 1), d.line, 0);
        let mut s = format!(
            "{} {}",
            self.rows.len(),
            l(
                if self.rows.len() == 1 {
                    "item"
                } else {
                    "items"
                },
                "mục"
            )
        );
        if self.busy {
            s += l("     •     Working…", "     •     Đang xử lý…")
        } else if let Some((p, cut)) = &self.clip {
            s += &format!(
                "     •     {}   {}",
                if self.busy {
                    l("Working…", "Đang xử lý…")
                } else if *cut {
                    l("Cut", "Cắt")
                } else {
                    l("Copy", "Sao chép")
                },
                if p.len() == 1 {
                    self.title(&p[0])
                } else {
                    format!("{} {}", p.len(), l("items", "mục"))
                }
            )
        }
        d.label(rect(244, h - 40, w - 475, 39), &s, 0, muted, false);
        if sel {
            d.label(
                rect(right - 184, h - 40, 184, 39),
                &format!(
                    "{} {}  {}",
                    count,
                    l("selected", "mục đã chọn"),
                    if self.extra.cfg.style {
                        size(self.t().selected_bytes)
                    } else {
                        String::new()
                    }
                ),
                0,
                muted,
                true,
            )
        }
        if self.tip && self.dialog.is_none() {
            let path_hint = match self.hover {
                Row(i) if self.extra.cfg.style => self
                    .rows
                    .get(i)
                    .map(|n| self.data[*n].path.display().to_string()),
                Pinned(i) => self.pins.get(i).map(|p| p.display().to_string()),
                _ => Option::None,
            };
            let hint = match self.hover {
                Developer(i)
                    if self.dev.as_ref().and_then(|v| v.targets.get(i))
                        == Some(&dev::Tool::Palette) =>
                {
                    "Command Palette (Ctrl+Shift+P)"
                }
                Terminal if self.dev.is_some() => "Integrated Terminal (Ctrl+`)",
                Side(i) if self.side.get(i).is_some_and(|s| s.1 == "Drive") => l(
                    "Available space • bar shows usage",
                    "Dung lượng trống • thanh hiển thị mức sử dụng",
                ),
                Split => l("Dual pane (F6)", "Hai ngăn (F6)"),
                Terminal => l("Open in Terminal (Ctrl+`)", "Mở trong Terminal (Ctrl+`)"),
                Checkboxes if self.checkboxes => l("Hide selection checkboxes", "Ẩn ô chọn"),
                Checkboxes => l("Show selection checkboxes", "Hiện ô chọn"),
                CopyPath => l(
                    "Copy path (Ctrl+Shift+C)",
                    "Sao chép đường dẫn (Ctrl+Shift+C)",
                ),
                Tab(_) => l(
                    "Drag to reorder • right-click for actions",
                    "Kéo để sắp xếp • nhấp phải để xem lệnh",
                ),
                PinHere if pinned => l("Unpin current folder", "Bỏ ghim thư mục hiện tại"),
                PinHere => l("Pin current folder", "Ghim thư mục hiện tại"),
                Unpin(_) => l("Unpin", "Bỏ ghim"),
                Pinned(_) => path_hint.as_deref().unwrap_or(""),
                Settings => l("Settings (Ctrl+,)", "Cài đặt (Ctrl+,)"),
                Reopen => l("Reopen tab (Ctrl+Shift+T)", "Mở lại thẻ (Ctrl+Shift+T)"),
                Undo => l("Undo (Ctrl+Z)", "Hoàn tác (Ctrl+Z)"),
                Ancestors => l("Parent folders", "Thư mục cha"),
                ToggleAll => l("Select all (Ctrl+A)", "Chọn tất cả (Ctrl+A)"),
                Plus => l("New tab (Ctrl+T)", "Thẻ mới (Ctrl+T)"),
                Close(_) => l("Close tab (Ctrl+W)", "Đóng thẻ (Ctrl+W)"),
                Theme if self.dark => l("Light mode", "Chế độ sáng"),
                Theme => l("Dark mode", "Chế độ tối"),
                Lang => l("Tiếng Việt", "English"),
                All => l("All tabs", "Tất cả các thẻ"),
                New => l("New folder (Ctrl+Shift+N)", "Thư mục mới (Ctrl+Shift+N)"),
                Copy => l("Copy (Ctrl+C)", "Sao chép (Ctrl+C)"),
                Cut => l("Cut (Ctrl+X)", "Cắt (Ctrl+X)"),
                Paste => l("Paste (Ctrl+V)", "Dán (Ctrl+V)"),
                Rename => l("Rename (F2)", "Đổi tên (F2)"),
                Trash => l("Recycle (Delete)", "Thùng rác (Delete)"),
                Back => l("Back", "Quay lại"),
                Forward => l("Forward", "Tiến tới"),
                Up => l("Up", "Thư mục cha"),
                Refresh => l("Refresh (F5)", "Làm mới (F5)"),
                _ => "",
            };
            if let Some((r, _)) = d
                .hits
                .iter()
                .find(|(_, a)| *a == self.hover && !hint.is_empty())
            {
                let width = (hint.chars().count() as i32 * 8 + 24).clamp(90, w - 30);
                let boxr = rect(
                    r.left.min(w - width - 12),
                    (r.bottom + 4).min(h - 34),
                    width,
                    30,
                );
                d.fill(boxr, d.ink, 10);
                d.label(boxr, hint, 5, d.bg, true)
            }
        }
        if let Some(old) = &self.dialog {
            let (x, y) = (w / 2, h / 2);
            d.hits.clear();
            d.fill(rect(x - 222, y - 85, 444, 175), d.line, 20);
            d.fill(rect(x - 220, y - 83, 440, 171), d.bg, 18);
            d.label(
                rect(x - 196, y - 70, 388, 40),
                if !self.space.batch.is_empty() {
                    l(
                        "Batch rename · {name} + {n}",
                        "Đổi tên hàng loạt · {name} + {n}",
                    )
                } else if old.is_some() {
                    l("Rename", "Đổi tên")
                } else {
                    l("New folder", "Thư mục mới")
                },
                2,
                ink,
                false,
            );
            d.fill(rect(x - 196, y - 18, 392, 34), d.pale, 8);
            d.button(rect(x - 14, y + 34, 80, 36), Ok, 0xe73e, "OK", true, true);
            d.button(
                rect(x + 75, y + 34, 122, 36),
                Cancel,
                0xe711,
                l("Cancel", "Hủy"),
                true,
                false,
            )
        }
    }
    pub unsafe fn bench(&mut self) {
        let dc = GetDC(self.w);
        let mut csv = String::from("entries,scan_ms,sort_filter_ms,visible_paint_ms,total_ms\n");
        self.tabs.push(Tab::new(
            std::env::var_os("TF_BENCH_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32")
                }),
        ));
        self.active = 1;
        self.sync();
        for _ in 0..11 {
            let t = Instant::now();
            self.data = scan(self.t().dir()).unwrap();
            let scan = t.elapsed();
            self.tabs[1].sort(&mut self.data);
            self.filter();
            let sort = t.elapsed();
            self.paint(dc, false);
            let end = t.elapsed();
            csv += &format!(
                "{},{:.3},{:.3},{:.3},{:.3}\n",
                self.rows.len(),
                scan.as_secs_f64() * 1000.,
                (sort - scan).as_secs_f64() * 1000.,
                (end - sort).as_secs_f64() * 1000.,
                end.as_secs_f64() * 1000.
            );
        }
        fs::write("rust.csv", csv).unwrap();
        self.disks();
        if !std::env::args_os().any(|a| a == "--large-preview") {
            self.tabs[1] = Tab::new(std::env::current_dir().unwrap());
        }
        self.data = scan(self.t().dir()).unwrap();
        self.tabs[1].sort(&mut self.data);
        self.filter();
        self.pick(1, false, false, false);
        self.pick(3, true, false, false);
        if std::env::args_os().any(|a| a == "--dual-preview") {
            self.tabs[1].pinned = true;
            self.tabs
                .push(Tab::new(std::env::current_dir().unwrap().join("Exports")));
            self.toggle_split();
            for _ in 0..100 {
                self.complete();
                if self.space.pane.as_ref().is_some_and(|p| !p.pending) {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if self.dev.is_some() {
            self.tm().clear_selection();
            let dir = self.t().dir().to_owned();
            let dev = self.dev.as_mut().unwrap();
            dev.dir = dir.clone();
            dev.repo = git::inspect(&dir).unwrap_or_default();
            let preview = |arg: &str| std::env::args_os().any(|a| a == arg);

            if preview("--compare-preview") {
                dev.view =
                    compare::View::load([dir.join("before.rs"), dir.join("after.rs")], false).ok();
            }
            if preview("--custom-preview") {
                self.input(dev::Mode::Manage, "");
            }
            if preview("--palette-preview") {
                self.input(dev::Mode::Palette, "git");
            }
            if preview("--terminal-preview") {
                self.dev_action(dev::Tool::Shell(1));
                thread::sleep(std::time::Duration::from_millis(600));
            }
        }
        for b in [false, true] {
            self.dark = b;
            self.vi = !b;
            self.sync();
            if std::env::args_os().any(|v| v == "--notice-preview") {
                self.tm().clear_selection();
                self.pick(0, false, false, false);
                if !b {
                    self.pick(2, false, true, false);
                }
                self.notice = Some(Notice::trash(&self.chosen()));
            }
            self.settings = std::env::args_os().any(|v| v == "--settings-preview");
            use features::Page;
            if std::env::args_os().any(|v| v == "--features-preview") {
                self.page(Page::Features)
            }
            if std::env::args_os().any(|v| v == "--search-preview") {
                self.page(Page::Deep);
                set(self.edits[2], "ext:rs !.git");
                self.refine();
                for _ in 0..200 {
                    self.complete();
                    if !self.extra.pending {
                        break;
                    }
                    thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            if std::env::args_os().any(|v| v == "--compact-preview") {
                self.extra.cfg.compact = true;
                self.extra.cfg.cols = [true; 3];
                self.extra.cfg.accent = 1;
            }

            self.paint(dc, false);
            for _ in 0..200 {
                if self.icons.ready() && !self.space.disk_pending {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(10));
                self.complete();
            }
            self.paint(dc, true);
        }
        ReleaseDC(self.w, dc);
    }
}

impl App {
    fn breadcrumbs(&self, d: &mut Draw, r: RECT) {
        let room = r.right - r.left - 54;
        let mut parts = Vec::new();
        let mut sum = 0;
        let dir = self.t().dir();
        let mut ancestors = dir.ancestors().enumerate().peekable();
        while let Some((n, p)) = ancestors.next() {
            let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
            let mut bounds = RECT::default();
            unsafe {
                SelectObject(d.dc, d.f[1]);
                let mut s = wide(name.as_ref());
                DrawTextW(
                    d.dc,
                    s.as_mut_ptr(),
                    -1,
                    &mut bounds,
                    DT_CALCRECT | DT_NOPREFIX | DT_SINGLELINE,
                );
            }
            let width = (bounds.right + 18).min(210);
            let reserve = if ancestors.peek().is_some() { 40 } else { 0 };
            if sum + width + reserve > room {
                if parts.is_empty() {
                    parts.push((n, name, (room - reserve).max(35)));
                } else {
                    parts.push((usize::MAX, "…".into(), 24))
                }
                if n == 0 && reserve > 0 {
                    parts.push((usize::MAX, "…".into(), 24))
                }
                break;
            }
            parts.push((n, name, width));
            sum += width + 16;
        }
        let mut x = r.left + 34;
        for (n, name, width) in parts.into_iter().rev() {
            let a = if n == usize::MAX {
                Act::Ancestors
            } else {
                Act::Crumb(n)
            };
            let b = rect(x, r.top + 4, width, 30);
            d.hit(b, a);
            if self.hover == a {
                d.fill(b, d.pale, 10)
            }
            d.label(
                b,
                &name,
                if n == 0 { 1 } else { 0 },
                if n == 0 { d.ink } else { d.muted },
                true,
            );
            x += width;
            if n != 0 {
                d.label(rect(x, r.top, 16, 38), "›", 2, d.muted, true);
                x += 16;
            }
        }
    }
    pub fn ancestors_menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            for (n, p) in self.t().dir().ancestors().enumerate().skip(1) {
                AppendMenuW(
                    m,
                    0,
                    n,
                    wide(p.to_string_lossy().replace('&', "&&")).as_ptr(),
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
            if id > 0 {
                self.action(Act::Crumb(id as usize))
            }
        }
    }
    fn settings_panel(&self, d: &mut Draw) {
        d.hits.clear();
        let x = 248;
        d.button(
            rect(x + 148, 17, 184, 36),
            Act::Hub(features::Cmd::Show(features::Page::Features)),
            0xe713,
            self.l("Features", "Tính năng"),
            true,
            true,
        );
        let w = (self.width - 286).min(850);
        let l = |en, vi| self.l(en, vi);
        d.button(
            rect(x, 17, 118, 36),
            Act::Settings,
            0xe72b,
            l("Back", "Quay lại"),
            true,
            false,
        );
        d.label(
            rect(x + 6, 62, w - 12, 40),
            l("Settings", "Cài đặt"),
            3,
            d.ink,
            false,
        );
        if self.dev.is_some() {
            d.link(
                rect(x + w - 210, 65, 210, 36),
                dev::Tool::Manage,
                l("Custom Commands", "Lệnh tùy chỉnh"),
                true,
            )
        }
        let rh = ((self.height - 124) / 8).clamp(38, 68);
        for (i, (label, icon, on)) in [
            (l("Dark mode", "Giao diện tối"), 0xe708, self.dark),
            (l("Language", "Ngôn ngữ"), 0xe774, self.vi),
            (
                l("Restore tabs on startup", "Khôi phục thẻ khi mở ứng dụng"),
                0xe8a7,
                self.options.restore,
            ),
            (
                l("Refresh when files change", "Tự làm mới khi tệp thay đổi"),
                0xe72c,
                self.options.auto,
            ),
            (
                l("Windows file icons", "Biểu tượng tệp của Windows"),
                0xe8a5,
                self.options.icons,
            ),
            (
                l("Clickable folder path", "Thanh đường dẫn có thể nhấp"),
                0xe838,
                self.options.crumbs,
            ),
            (l("Show hidden items", "Hiện mục ẩn"), 0xe7b3, self.hidden),
            (
                l("Developer Mode", "Chế độ lập trình viên"),
                0xe756,
                self.dev.is_some(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 116 + i as i32 * rh;
            let a = Act::OptionAt(i);
            let row = rect(x, y, w, rh - 5);
            d.hit(row, a);
            d.fill(row, if self.hover == a { d.pale } else { d.soft }, 14);
            d.icon(rect(x + 9, y, 42, rh - 5), icon, d.blue);
            d.label(rect(x + 57, y, w - 210, rh - 5), label, 1, d.ink, false);
            if i == 1 {
                d.label(
                    rect(x + w - 156, y, 135, rh - 5),
                    l("English    ›", "Tiếng Việt    ›"),
                    1,
                    d.blue,
                    true,
                )
            } else {
                let tx = x + w - 68;
                let ty = y + (rh - 5) / 2 - 11;
                d.fill(
                    rect(tx, ty, 44, 23),
                    if on { 0x275bd9 } else { 0x78869c },
                    23,
                );
                d.fill(
                    rect(tx + if on { 24 } else { 3 }, ty + 3, 17, 17),
                    0xffffff,
                    17,
                );
            }
        }
    }
}

impl App {
    fn draw_pair(&self, d: &mut Draw, p: &workspace::Pane) {
        let mid = self.midpoint();
        for right in [false, true] {
            let active = right == p.right_active;
            let (t, rows, data, err, pending) = if active {
                (self.t(), &self.rows, &self.data, &self.err, self.loading)
            } else {
                (&self.tabs[p.index], &p.rows, &p.data, &p.error, p.pending)
            };
            let x = if right { mid + 6 } else { 238 };
            let end = if right { self.width - 24 } else { mid - 6 };
            let w = end - x;
            let h = (self.height - self.panel() - 302).max(36);
            let head = rect(x, 226, w, 33);
            if !active {
                d.hit(rect(x, 226, w, h + 34), Act::Other)
            }
            d.fill(head, if active { d.pale } else { d.soft }, 8);
            if active {
                d.hit(head, Act::Sort(0));
            }
            if active && self.checkboxes {
                d.hit(rect(x, 226, 32, 33), Act::ToggleAll);
                d.icon(
                    rect(x, 226, 32, 33),
                    if !rows.is_empty() && t.selected.len() == rows.len() {
                        0xe73a
                    } else {
                        0xe739
                    },
                    d.blue,
                );
            } else {
                d.folder(x + 9, 236, 16)
            }
            d.label(
                rect(x + 34, 226, w - 111, 33),
                &self.title(t.dir()),
                1,
                if active { d.blue } else { d.ink },
                false,
            );
            d.label(
                rect(end - 74, 226, 71, 33),
                &rows.len().to_string(),
                5,
                d.muted,
                true,
            );
            let cap = self.capacity();
            let top = t.top.min(rows.len().saturating_sub(cap));
            for (n, &idx) in rows.iter().enumerate().skip(top).take(cap) {
                let f = &data[idx];
                let y = 260 + (n - top) as i32 * self.row_height();
                let r = rect(x, y, w - 9, self.row_height());
                let act = if active {
                    Act::Row(n)
                } else {
                    Act::OtherRow(n)
                };
                d.hit(r, act);
                let picked = t.selected.contains(&f.path);
                if picked || self.hover == act {
                    d.fill(r, if picked { d.pale } else { d.soft }, 8)
                }
                if self.checkboxes {
                    d.icon(
                        rect(x, y, 32, self.row_height()),
                        if picked { 0xe73a } else { 0xe739 },
                        if picked { d.blue } else { d.muted },
                    )
                }
                let origin = x + self.check_width();
                if !(self.options.icons
                    && self
                        .icons
                        .draw(d.dc, f, origin + 6, y + self.row_height() / 2 - 8))
                {
                    if f.dir {
                        d.folder(origin + 4, y + self.row_height() / 2 - 8, 18)
                    } else {
                        d.icon(rect(origin, y, 26, self.row_height()), 0xe8a5, d.muted)
                    }
                }
                let size_col = if !f.dir && w > 324 { 90 } else { 0 };
                let mark = self.mark(d, f, end - size_col - 9, y);
                d.label(
                    rect(
                        origin + 30,
                        y,
                        w - 44 - self.check_width() - size_col - mark,
                        self.row_height(),
                    ),
                    &f.name(),
                    0,
                    d.ink,
                    false,
                );
                if size_col > 0 {
                    d.label(
                        rect(end - 100, y, 86, self.row_height()),
                        &size(f.size),
                        5,
                        d.muted,
                        false,
                    )
                }
            }
            if rows.is_empty() {
                let msg = if pending {
                    self.l("Loading…", "Đang tải…")
                } else if !err.is_empty() {
                    err
                } else {
                    self.l("No items", "Không có mục")
                };
                d.label(rect(x, 260 + h / 2, w, 32), msg, 0, d.muted, true)
            }
            if rows.len() > cap {
                let thumb = (h as usize * cap / rows.len()).max(26) as i32;
                let y = 260 + ((h - thumb) as usize * top / (rows.len() - cap)) as i32;
                if active {
                    d.hit(rect(end - 10, 260, 12, h), Act::Scroll)
                }
                d.fill(rect(end - 6, y, 5, thumb), d.line, 5);
            }
        }
    }
}

use super::*;
mod notice;
pub use notice::Notice;
pub unsafe fn fonts() -> [HFONT; 6] {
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
            n,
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
        (self.pins.len() + fixed + 1 + usize::from(!self.pins.is_empty())).saturating_sub(visible)
    }
    pub fn capacity(&self) -> usize {
        ((self.height - 302) / 36).max(1) as usize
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
            let [a, b] = self.fields();
            for (i, r) in [
                a,
                b,
                rect(self.width / 2 - 196, self.height / 2 - 18, 392, 34),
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
                    if self.notice.is_none() && (i == 2) == self.dialog.is_some() {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
            self.scroll(0)
        }
    }
    pub unsafe fn paint(&mut self, out: HDC, save: bool) {
        let (w, h) = (self.width, self.height);
        let dc = CreateCompatibleDC(out);
        let bmp = CreateCompatibleBitmap(out, w, h);
        let old = SelectObject(dc, bmp);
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
        let mut d = Draw {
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
        if let Some(n) = &self.notice {
            n.draw(self, &mut d)
        }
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
        DeleteObject(bmp);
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
        let available = right - 238 - 198;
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
                if active || self.hover == Tab(i) {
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
            d.hit(close, Close(i));
            if self.hover == Close(i) {
                d.fill(close, d.line, 8)
            }
            d.label(close, "×", 1, muted, true);
            x += tw;
        }
        d.button(rect(x, 12, 36, 36), Plus, 0xe710, "", true, false);
        d.button(rect(right - 156, 12, 36, 36), All, 0xe70d, "", true, false);
        d.button(
            rect(right - 118, 12, 36, 36),
            Theme,
            if self.dark { 0xe706 } else { 0xe708 },
            "",
            true,
            false,
        );
        d.button(
            rect(right - 76, 12, 76, 36),
            Lang,
            0xe774,
            l("EN", "VI"),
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
            rect(240, 117, right - 240, 42),
            &self.title(self.t().dir()),
            3,
            ink,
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
                self.clip.is_some() && !self.busy,
            ),
            (Rename, 0xe8ac, l("Rename", "Đổi tên"), 98, count == 1),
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
        let cols = [238, right - 355, right - 202, right - 12];
        d.fill(rect(238, 226, right - 238, 33), d.soft, 8);
        for (i, s) in [
            l("Name", "Tên"),
            l("Size", "Dung lượng"),
            l("Date modified", "Sửa lần cuối"),
        ]
        .iter()
        .enumerate()
        {
            let r = rect(cols[i], 226, cols[i + 1] - cols[i], 33);
            d.hit(r, Sort(i));
            if self.hover == Sort(i) {
                d.fill(r, d.pale, 8)
            }
            d.label(
                RECT {
                    left: r.left + if i == 0 { 37 } else { 9 },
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
        for (n, &idx) in self
            .rows
            .iter()
            .enumerate()
            .skip(self.t().top)
            .take(self.capacity())
        {
            let f = &self.data[idx];
            let y = 260 + 36 * (n - self.t().top) as i32;
            let r = rect(238, y, right - 249, 36);
            d.hit(r, Row(n));
            if self.t().selected.contains(&f.path) {
                d.fill(r, d.pale, 10)
            } else if self.hover == Row(n) {
                d.fill(r, d.soft, 10)
            }
            if f.dir {
                d.folder(276, y + 9, 22)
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
                d.icon(rect(269, y, 36, 36), glyph, col)
            }
            let checked = self.t().selected.contains(&f.path);
            d.icon(
                rect(238, y, 32, 36),
                if checked { 0xe73a } else { 0xe739 },
                if checked { blue } else { muted },
            );
            d.label(rect(305, y, cols[1] - 313, 36), &f.name, 0, ink, false);
            d.label(
                rect(cols[1] + 9, y, 139, 36),
                &if f.dir { "—".into() } else { size(f.size) },
                0,
                muted,
                false,
            );
            d.label(
                rect(cols[2] + 9, y, 180, 36),
                &date(f.time),
                0,
                muted,
                false,
            )
        }
        let cap = self.capacity();
        if self.rows.len() > cap {
            let len = (h - 302) as usize;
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
        if let Some((p, cut)) = &self.clip {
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
                &format!("{} {}", count, l("selected", "mục đã chọn")),
                0,
                muted,
                true,
            )
        }
        if self.tip && self.dialog.is_none() {
            let path_hint = match self.hover {
                Pinned(i) => self.pins.get(i).map(|p| p.display().to_string()),
                _ => Option::None,
            };
            let hint = match self.hover {
                PinHere if pinned => l("Unpin current folder", "Bỏ ghim thư mục hiện tại"),
                PinHere => l("Pin current folder", "Ghim thư mục hiện tại"),
                Unpin(_) => l("Unpin", "Bỏ ghim"),
                Pinned(_) => path_hint.as_deref().unwrap_or(""),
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
                if old.is_some() {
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
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32"),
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
        self.tabs[1] = Tab::new(std::env::current_dir().unwrap());
        self.data = scan(self.t().dir()).unwrap();
        self.tabs[1].sort(&mut self.data);
        self.filter();
        self.pick(1, false, false, false);
        self.pick(3, true, false, false);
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
            self.paint(dc, true);
        }
        ReleaseDC(self.w, dc);
    }
}

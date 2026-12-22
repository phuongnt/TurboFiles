use super::*;

enum Kind {
    Trash(Vec<PathBuf>),
    Tabs(usize),
    Error(Vec<String>),
}

pub struct Notice {
    kind: Kind,
    accept: bool,
    offset: usize,
}
impl Notice {
    pub fn trash(paths: &[PathBuf]) -> Self {
        Self {
            kind: Kind::Trash(paths.to_vec()),
            accept: false,
            offset: 0,
        }
    }
    pub fn tabs(count: usize) -> Self {
        Self {
            kind: Kind::Tabs(count),
            accept: false,
            offset: 0,
        }
    }
    pub fn error(msg: &str) -> Self {
        let mut lines = Vec::new();
        for line in msg.lines() {
            let mut s = String::new();
            let mut width = 0;
            for c in line.chars() {
                let n = if c.is_ascii() { 1 } else { 2 };
                if width + n > 56 {
                    lines.push(std::mem::take(&mut s));
                    width = 0
                }
                s.push(c);
                width += n;
            }
            lines.push(s);
        }
        Self {
            kind: Kind::Error(lines),
            accept: true,
            offset: 0,
        }
    }
    fn max_offset(&self) -> usize {
        match &self.kind {
            Kind::Trash(v) => v.len().saturating_sub(4),
            Kind::Error(v) => v.len().saturating_sub(8),
            _ => 0,
        }
    }
    fn scroll(&mut self, step: isize) {
        self.offset = self
            .offset
            .saturating_add_signed(step)
            .min(self.max_offset())
    }
    pub(super) fn draw(&self, app: &App, d: &mut Draw) {
        let l = |a, b| app.l(a, b);
        let dark = app.dark;
        let error = matches!(self.kind, Kind::Error(_));
        let trash = matches!(self.kind, Kind::Trash(_));
        let (title, subtitle, action, body) = match &self.kind {
            Kind::Trash(v) => {
                let title = if v.len() == 1 {
                    if app
                        .data
                        .iter()
                        .find(|f| f.path == v[0])
                        .is_some_and(|f| f.dir)
                    {
                        l("Delete this folder?", "Xóa thư mục này?")
                    } else {
                        l("Delete this file?", "Xóa tệp này?")
                    }
                    .to_string()
                } else if app.vi {
                    format!("Xóa {} mục đã chọn?", v.len())
                } else {
                    format!("Delete {} selected items?", v.len())
                };
                (
                    title,
                    l(
                        "Items in the Recycle Bin can be restored.",
                        "Bạn có thể khôi phục các mục trong Thùng rác.",
                    ),
                    l("Move to Recycle Bin", "Chuyển vào Thùng rác"),
                    if v.len() == 1 {
                        72
                    } else {
                        48 + 36 * v.len().min(4) as i32
                    },
                )
            }
            Kind::Tabs(n) => (
                if app.vi {
                    format!("Mở {n} thẻ mới?")
                } else {
                    format!("Open {n} new tabs?")
                },
                l(
                    "Each folder will open in its own tab.",
                    "Mỗi thư mục sẽ mở trong một thẻ riêng.",
                ),
                l("Open tabs", "Mở các thẻ"),
                0,
            ),
            Kind::Error(lines) => (
                l(
                    "Action couldn’t be completed",
                    "Không thể hoàn tất thao tác",
                )
                .into(),
                l("TurboFiles", "TurboFiles"),
                l("Close", "Đóng"),
                24 + 22 * lines.len().min(8) as i32,
            ),
        };
        let (w, h) = (516, 184 + body);
        let (x, y) = ((app.width - w) / 2, (app.height - h) / 2);
        let card = if dark { 0x242a36 } else { 0xffffff };
        let muted = if dark { 0xb4bfd2 } else { 0x59697f };
        let warning = trash || error;
        let accent = if warning {
            if dark {
                0xff9a9e
            } else {
                0xc33340
            }
        } else {
            d.blue
        };
        let badge = if warning {
            if dark {
                0x492e39
            } else {
                0xffebee
            }
        } else {
            d.pale
        };
        d.hits.clear();
        unsafe {
            let shade = CreateCompatibleDC(d.dc);
            let bitmap = CreateCompatibleBitmap(d.dc, 1, 1);
            let old = SelectObject(shade, bitmap);
            SetPixel(shade, 0, 0, rgb(0x050b18));
            AlphaBlend(
                d.dc,
                0,
                0,
                app.width,
                app.height,
                shade,
                0,
                0,
                1,
                1,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: if dark { 152 } else { 94 },
                    AlphaFormat: 0,
                },
            );
            SelectObject(shade, old);
            DeleteObject(bitmap);
            DeleteDC(shade);
        }
        d.fill(rect(x, y, w, h), if dark { 0x454c5c } else { 0xd6dce8 }, 30);
        d.fill(rect(x + 1, y + 1, w - 2, h - 2), card, 29);
        d.fill(rect(x + 24, y + 24, 48, 48), badge, 24);
        let glyph = if trash {
            0xe74d
        } else if error {
            0xe946
        } else {
            0xe8f1
        };
        d.icon(rect(x + 24, y + 24, 48, 48), glyph, accent);
        d.label(rect(x + 87, y + 21, w - 132, 29), &title, 2, d.ink, false);
        d.label(rect(x + 87, y + 49, w - 105, 26), subtitle, 0, muted, false);
        let close = rect(x + w - 43, y + 10, 32, 32);
        if d.hover == Act::Close(0) {
            d.fill(close, d.soft, 14)
        }
        d.label(close, "×", 2, muted, true);
        d.hit(close, Act::Close(0));
        let panel = rect(x + 24, y + 94, w - 48, body);
        if body > 0 {
            d.fill(panel, if dark { 0x1a202b } else { 0xf3f6fb }, 18)
        }
        match &self.kind {
            Kind::Trash(v) => {
                let multi = v.len() > 1;
                let parent = v[0].parent().unwrap_or(Path::new("")).to_string_lossy();
                if multi {
                    d.label(rect(x + 40, y + 98, w - 84, 32), &parent, 0, muted, false);
                    d.fill(rect(x + 40, y + 131, w - 84, 1), d.line, 0);
                }
                for (i, p) in v.iter().skip(self.offset).take(4).enumerate() {
                    let top = if multi {
                        y + 134 + 36 * i as i32
                    } else {
                        y + 112
                    };
                    let folder = app
                        .data
                        .iter()
                        .find(|f| &f.path == p)
                        .is_some_and(|f| f.dir);
                    if folder {
                        d.folder(x + 41, top + 8, 23)
                    } else {
                        d.icon(rect(x + 35, top, 34, 36), 0xe8a5, d.blue)
                    }
                    let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
                    let r = rect(
                        x + 78,
                        if multi { top } else { top - 7 },
                        w - 124,
                        if multi { 36 } else { 23 },
                    );
                    d.label(r, &name, 1, d.ink, false);
                    if !multi {
                        d.label(
                            rect(x + 78, top + 16, w - 124, 23),
                            &parent,
                            0,
                            muted,
                            false,
                        );
                    }
                }
            }
            Kind::Error(lines) => {
                for (i, s) in lines.iter().skip(self.offset).take(8).enumerate() {
                    d.label(
                        rect(x + 40, y + 106 + 22 * i as i32, w - 86, 22),
                        s,
                        0,
                        d.ink,
                        false,
                    );
                }
            }
            _ => (),
        }
        let max = self.max_offset();
        if max > 0 {
            let track = body - 24;
            let thumb = (track * 4 / (max + 4) as i32).max(20);
            d.fill(
                rect(
                    panel.right - 9,
                    panel.top + 12 + (track - thumb) * self.offset as i32 / max as i32,
                    4,
                    thumb,
                ),
                muted,
                4,
            );
        }
        let bottom = y + h - 62;
        let primary_width = if trash { 194 } else { 122 };
        let primary = rect(x + w - 24 - primary_width, bottom, primary_width, 38);
        let cancel = rect(primary.left - 114, bottom, 102, 38);
        for (r, act, label, chosen) in [
            (cancel, Act::Cancel, l("Cancel", "Hủy"), false),
            (primary, Act::Ok, action, true),
        ] {
            if !chosen && error {
                continue;
            }
            if self.accept == chosen {
                d.fill(
                    rect(r.left - 3, r.top - 3, r.right - r.left + 6, 44),
                    d.blue,
                    16,
                );
                d.fill(
                    rect(r.left - 2, r.top - 2, r.right - r.left + 4, 42),
                    card,
                    15,
                );
            }
            let hot = d.hover == act;
            let bg = if !chosen {
                if hot {
                    d.pale
                } else {
                    d.soft
                }
            } else if trash {
                if hot {
                    0xb72234
                } else {
                    0xcf3245
                }
            } else if hot {
                0x184bc2
            } else {
                0x275bd9
            };
            d.fill(r, bg, 14);
            d.label(r, label, 1, if chosen { 0xffffff } else { d.ink }, true);
            d.hit(r, act)
        }
    }
}
impl App {
    // The nested loop keeps painting and defers filesystem events until the
    // decision is complete. The operation uses the original selection.
    pub fn prompt(&mut self, notice: Notice) -> bool {
        self.stop_sweep();
        self.drag = false;
        self.tip = false;
        self.hover = Act::None;
        self.notice = Some(notice);
        self.hits.clear();
        unsafe {
            KillTimer(self.w, 55);
            let focus = GetFocus();
            SetFocus(self.w);
            self.layout();
            self.repaint();
            let mut m = MSG::default();
            let mut pressed = Act::None;
            let mut wake = false;
            let mut edit = false;
            let answer = loop {
                let result = GetMessageW(&mut m, null_mut(), 0, 0);
                if result <= 0 {
                    if result == 0 {
                        PostQuitMessage(m.wParam as i32);
                    }
                    break false;
                }
                if m.hwnd == self.w {
                    match m.message {
                        WAKE => {
                            wake = true;
                            continue;
                        }
                        EDIT => {
                            edit = true;
                            continue;
                        }
                        RESIZE => {
                            self.layout();
                            self.repaint();
                            continue;
                        }
                        WM_CLOSE => break false,
                        WM_PAINT => {
                            let mut ps = PAINTSTRUCT::default();
                            let dc = BeginPaint(self.w, &mut ps);
                            self.paint(dc, false);
                            EndPaint(self.w, &ps);
                            continue;
                        }
                        WM_KEYDOWN => {
                            let n = self.notice.as_mut().unwrap();
                            match m.wParam {
                                27 => break false,
                                13 | 32 if m.lParam & (1 << 30) == 0 => break n.accept,
                                9 | 37 | 39 if !matches!(n.kind, Kind::Error(_)) => {
                                    n.accept = !n.accept
                                }
                                38 => n.scroll(-1),
                                40 => n.scroll(1),
                                33 => n.scroll(-4),
                                34 => n.scroll(4),
                                _ => (),
                            }
                            self.repaint();
                            continue;
                        }
                        WM_MOUSEWHEEL => {
                            let delta = (m.wParam >> 16) as i16;
                            self.notice
                                .as_mut()
                                .unwrap()
                                .scroll(-delta.signum() as isize);
                            self.repaint();
                            continue;
                        }
                        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                            let (x, y) = (m.lParam as i16 as i32, (m.lParam >> 16) as i16 as i32);
                            let hit = self
                                .hits
                                .iter()
                                .find(|(r, _)| {
                                    x >= r.left && x < r.right && y >= r.top && y < r.bottom
                                })
                                .map_or(Act::None, |v| v.1);
                            if m.message == WM_LBUTTONDOWN {
                                pressed = hit;
                                SetCapture(self.w);
                            }
                            if m.message == WM_LBUTTONUP {
                                let captured = GetCapture() == self.w;
                                ReleaseCapture();
                                if captured && pressed == hit && hit != Act::None {
                                    break hit == Act::Ok;
                                }
                                pressed = Act::None;
                            }
                            if hit != self.hover {
                                self.hover = hit;
                                self.repaint();
                            }
                            continue;
                        }
                        WM_TIMER | WM_RBUTTONUP | WM_MBUTTONUP | WM_LBUTTONDBLCLK => continue,
                        _ => (),
                    }
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            };
            if GetCapture() == self.w {
                ReleaseCapture();
            }
            self.notice = None;
            self.hits.clear();
            self.hover = Act::None;
            self.layout();
            if !focus.is_null() {
                SetFocus(focus);
            }
            // Restore clickable regions synchronously, even if another input
            // event arrives before the next WM_PAINT.
            if IsWindow(self.w) != 0 {
                let dc = GetDC(self.w);
                if !dc.is_null() {
                    self.paint(dc, false);
                    ReleaseDC(self.w, dc);
                }
            }
            self.repaint();
            if wake {
                PostMessageW(self.w, WAKE, 0, 0);
            }
            if edit {
                PostMessageW(self.w, EDIT, 2, 0);
            }
            answer
        }
    }
}

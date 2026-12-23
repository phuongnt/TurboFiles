//! Classic Windows Shell context menus. Extension DLLs are loaded only in a
//! separate STA process. Only the parent owns the tab state and file list.
use super::*;
use std::{
    ffi::{c_void, OsString},
    io::{Read, Write},
    os::windows::ffi::OsStringExt,
    process::{Command, Stdio},
};
use windows_sys::{
    core::GUID,
    Win32::{
        System::Ole::{OleInitialize, OleUninitialize},
        UI::Shell::Common::ITEMIDLIST,
    },
};

type Raw = *mut c_void;
const FOLDER: GUID = GUID::from_u128(0x000214e6_0000_0000_c000_000000000046);
const VIEW: GUID = GUID::from_u128(0x000214e3_0000_0000_c000_000000000046);
const CONTEXT: GUID = GUID::from_u128(0x000214e4_0000_0000_c000_000000000046);
const CONTEXT2: GUID = GUID::from_u128(0x000214f4_0000_0000_c000_000000000046);
const CONTEXT3: GUID = GUID::from_u128(0xbcfce0a0_ec17_11d0_8d10_00a0c90f2719);
const FIRST: u32 = 1;
const LAST: u32 = 0x6fff;
const CUSTOM: u32 = 0x7000;
const CANCEL: i32 = 0;
const OPEN: i32 = 1;
const TAB: i32 = 2;
const RENAME: i32 = 3;
const NEW: i32 = 4;
const REFRESH: i32 = 5;
const PASTE: i32 = 6;
const COPY: i32 = 7;
const CUT: i32 = 8;
const INVOKED: i32 = 9;
const FAILED: i32 = 10;
const TRASH: i32 = 11;
const PIN: i32 = 12;
const UNPIN: i32 = 13;

// windows-sys exposes the Shell entry points but not the COM method bodies.
// Slots and signatures follow the Windows SDK ShObjIdl_core.h C vtables.
macro_rules! call {
 ($p:expr,$slot:literal,($($ty:ty),*) -> $ret:ty $(,$arg:expr)* ) => {{
   let object:Raw=$p;
   let table=*(object as *const *const Raw);
   let f:unsafe extern "system" fn(Raw,$($ty),*)->$ret=std::mem::transmute(*table.add($slot));
   f(object,$($arg),*)
 }}
}
struct Com(Raw);
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            call!(self.0,2,()->u32);
        }
    }
}
impl Com {
    unsafe fn get(f: impl FnOnce(*mut Raw) -> i32) -> Result<Self, i32> {
        let mut p = null_mut();
        let hr = f(&mut p);
        if hr < 0 || p.is_null() {
            Err(hr)
        } else {
            Ok(Self(p))
        }
    }
    unsafe fn query(&self, id: &GUID) -> Option<Self> {
        Self::get(|out| call!(self.0,0,(*const GUID,*mut Raw)->i32,id,out)).ok()
    }
}
struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(self.0.cast()) }
    }
}
impl Pidl {
    unsafe fn new(p: &Path) -> Result<Self, i32> {
        let mut id = null_mut();
        let mut name = wide(p);
        for unit in &mut name {
            if *unit == 47 {
                *unit = 92;
            }
        }
        let hr = SHParseDisplayName(name.as_ptr(), null_mut(), &mut id, 0, null_mut());
        if hr < 0 || id.is_null() {
            Err(hr)
        } else {
            Ok(Self(id))
        }
    }
}
struct Popup(HMENU);
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}
struct Owner(HWND);
impl Drop for Owner {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Handler {
    ext: Com,
    third: bool,
}
unsafe extern "system" fn window(w: HWND, msg: u32, a: usize, b: isize) -> isize {
    if matches!(
        msg,
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR | WM_UNINITMENUPOPUP
    ) {
        let handler = GetWindowLongPtrW(w, GWLP_USERDATA) as *const Handler;
        if let Some(h) = handler.as_ref() {
            if h.third {
                let mut result = 0;
                if call!(h.ext.0,7,(u32,usize,isize,*mut isize)->i32,msg,a,b,&mut result) == 0 {
                    return result;
                }
            } else if msg != WM_MENUCHAR && call!(h.ext.0,6,(u32,usize,isize)->i32,msg,a,b) == 0 {
                return if msg == WM_INITMENUPOPUP { 0 } else { 1 };
            }
        }
    }
    DefWindowProcW(w, msg, a, b)
}
unsafe fn owner(pt: POINT) -> Result<Owner, i32> {
    let name = wide("TurboFilesShellHost");
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(window),
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let w = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        name.as_ptr(),
        wide("TurboFiles").as_ptr(),
        WS_POPUP,
        pt.x,
        pt.y,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if w.is_null() {
        Err(-1)
    } else {
        Ok(Owner(w))
    }
}
struct Context {
    menu: Com,
    _view: Option<Com>,
    _folder: Com,
    _ids: Vec<Pidl>,
}
impl Context {
    unsafe fn create(w: HWND, dir: &Path, paths: &[PathBuf]) -> Result<Self, i32> {
        let root = Pidl::new(dir)?;
        let folder = Com::get(|p| SHBindToObject(null_mut(), root.0, null_mut(), &FOLDER, p))?;
        let mut ids = Vec::with_capacity(paths.len() + 1);
        ids.push(root);
        let mut view = None;
        let menu = if paths.is_empty() {
            let v = Com::get(|p| call!(folder.0,8,(HWND,*const GUID,*mut Raw)->i32,w,&VIEW,p))?;
            let m = Com::get(
                |p| call!(v.0,15,(u32,*const GUID,*mut Raw)->i32,SVGIO_BACKGROUND as u32,&CONTEXT,p),
            )?;
            view = Some(v);
            m
        } else {
            let mut children = Vec::with_capacity(paths.len());
            for p in paths {
                if p.parent() != Some(dir) {
                    return Err(-1);
                }
                let id = Pidl::new(p)?;
                children.push(ILFindLastID(id.0));
                ids.push(id);
            }
            Com::get(
                |p| call!(folder.0,10,(HWND,u32,*const *mut ITEMIDLIST,*const GUID,*mut u32,*mut Raw)->i32,w,children.len() as u32,children.as_ptr(),&CONTEXT,null_mut(),p),
            )?
        };
        Ok(Self {
            menu,
            _view: view,
            _folder: folder,
            _ids: ids,
        })
    }
    unsafe fn populate(&self, m: HMENU, flags: u32) -> Result<(), i32> {
        let hr = call!(self.menu.0,3,(HMENU,u32,u32,u32,u32)->i32,m,0,FIRST,LAST,flags);
        if hr < 0 {
            Err(hr)
        } else {
            Ok(())
        }
    }
    unsafe fn verb(&self, id: u32) -> String {
        let mut buf = [0u16; 256];
        let hr = call!(self.menu.0,5,(usize,u32,*mut u32,*mut u8,u32)->i32,(id-FIRST)as usize,GCS_VERBW,null_mut(),buf.as_mut_ptr().cast(),256);
        if hr < 0 || buf[0] == 0 {
            let mut ansi = [0u8; 256];
            let hr = call!(self.menu.0,5,(usize,u32,*mut u32,*mut u8,u32)->i32,(id-FIRST)as usize,GCS_VERBA,null_mut(),ansi.as_mut_ptr(),256);
            if hr < 0 {
                return String::new();
            }
            return String::from_utf8_lossy(
                &ansi[..ansi.iter().position(|v| *v == 0).unwrap_or(ansi.len())],
            )
            .to_ascii_lowercase();
        }
        String::from_utf16_lossy(&buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())])
            .to_ascii_lowercase()
    }
    unsafe fn invoke(&self, w: HWND, id: u32, req: &Request) -> Result<(), i32> {
        let cwd = wide(&req.dir);
        let mut info = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: SEE_MASK_UNICODE
                | SEE_MASK_NOASYNC
                | CMIC_MASK_PTINVOKE
                | if req.shift { CMIC_MASK_SHIFT_DOWN } else { 0 },
            hwnd: w,
            lpVerb: (id - FIRST) as usize as _,
            lpVerbW: (id - FIRST) as usize as _,
            lpDirectoryW: cwd.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ptInvoke: req.pt,
            ..Default::default()
        };
        let hr = call!(self.menu.0,4,(*mut CMINVOKECOMMANDINFOEX)->i32,&mut info);
        if hr < 0 {
            Err(hr)
        } else {
            Ok(())
        }
    }
}
pub struct Request {
    dir: PathBuf,
    paths: Vec<PathBuf>,
    pt: POINT,
    vi: bool,
    shift: bool,
    developer: bool,
    paste: bool,
}
impl Request {
    fn from_app(app: &App, bg: bool, pt: POINT) -> Self {
        Self {
            dir: app.t().dir().into(),
            paths: if bg { vec![] } else { app.chosen() },
            pt,
            vi: app.vi,
            shift: unsafe { GetKeyState(VK_SHIFT as i32) < 0 },
            developer: app.dev.is_some(),
            paste: app.clip.is_some() && !app.busy,
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut buf = self.pt.x.to_le_bytes().to_vec();
        buf.extend(self.pt.y.to_le_bytes());
        buf.extend([
            self.vi as u8,
            self.shift as u8,
            self.paste as u8 | ((self.developer as u8) << 1),
        ]);
        for path in std::iter::once(&self.dir).chain(&self.paths) {
            let s = wide(path);
            buf.extend((s.len() as u32).to_le_bytes());
            for c in s {
                buf.extend(c.to_le_bytes())
            }
        }
        buf
    }
    fn decode(mut b: &[u8]) -> Option<Self> {
        let mut int = || {
            let mut n = [0; 4];
            b.read_exact(&mut n).ok()?;
            Some(i32::from_le_bytes(n))
        };
        let pt = POINT {
            x: int()?,
            y: int()?,
        };
        let mut flags = [0; 3];
        b.read_exact(&mut flags).ok()?;
        let mut paths = Vec::new();
        while !b.is_empty() {
            let mut n = [0; 4];
            b.read_exact(&mut n).ok()?;
            let n = u32::from_le_bytes(n) as usize;
            if !(2..=32768).contains(&n) || b.len() < n * 2 {
                return None;
            }
            let (bytes, rest) = b.split_at(n * 2);
            b = rest;
            let mut s = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .collect::<Vec<_>>();
            if s.pop() != Some(0) || s.contains(&0) {
                return None;
            }
            paths.push(PathBuf::from(OsString::from_wide(&s)));
        }
        if paths.is_empty() {
            return None;
        }
        let dir = paths.remove(0);
        if !dir.is_absolute() || paths.iter().any(|p| p.parent() != Some(&dir)) {
            return None;
        }
        Some(Self {
            pt,
            dir,
            paths,
            vi: flags[0] != 0,
            shift: flags[1] != 0,
            developer: flags[2] & 2 != 0,
            paste: flags[2] & 1 != 0,
        })
    }
    fn send(&self) -> io::Result<i32> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--shell-host")
            .current_dir(
                std::env::current_exe()?
                    .parent()
                    .ok_or(io::ErrorKind::NotFound)?,
            )
            .stdin(Stdio::piped())
            .spawn()?;
        unsafe {
            AllowSetForegroundWindow(child.id());
        }
        let result = child.stdin.take().unwrap().write_all(&self.encode());
        let status = child.wait()?;
        result?;
        Ok(status.code().unwrap_or(FAILED))
    }
    unsafe fn show(&self, probe: bool) -> Result<i32, i32> {
        let owner = owner(self.pt)?;
        let w = owner.0;
        let context = Context::create(w, &self.dir, &self.paths)?;
        let handler = context
            .menu
            .query(&CONTEXT3)
            .map(|ext| Handler { ext, third: true })
            .or_else(|| {
                context
                    .menu
                    .query(&CONTEXT2)
                    .map(|ext| Handler { ext, third: false })
            });
        let popup = Popup(CreatePopupMenu());
        let m = popup.0;
        if m.is_null() {
            return Err(-1);
        }
        let flags = CMF_NORMAL
            | if self.paths.len() == 1 {
                CMF_CANRENAME
            } else {
                0
            }
            | if self.shift { CMF_EXTENDEDVERBS } else { 0 };
        context.populate(m, flags)?;
        if !self.shift {
            let mut extra = Vec::new();
            if self.paths.is_empty() {
                extra.push((
                    NEW,
                    "New folder in TurboFiles",
                    "Tạo thư mục trong TurboFiles",
                ));
                if self.paste {
                    extra.push((PASTE, "Paste in TurboFiles", "Dán trong TurboFiles"))
                }
            } else if self.paths.len() == 1 && self.paths[0].is_dir() {
                extra.push((TAB, "Open in new tab", "Mở trong thẻ mới"));
            } else if self.paths.len() > 1 && self.paths.iter().any(|p| p.is_dir()) {
                extra.push((
                    TAB,
                    "Open folders in new tabs",
                    "Mở các thư mục trong thẻ mới",
                ));
            }
            if self.paths.is_empty() || self.paths.len() == 1 && self.paths[0].is_dir() {
                let target = self.paths.first().unwrap_or(&self.dir);
                if quick::load(&quick::path())
                    .unwrap_or_default()
                    .iter()
                    .any(|p| quick::same(p, target))
                {
                    extra.push((
                        UNPIN,
                        "Unpin from TurboFiles Quick Access",
                        "Bỏ ghim khỏi Truy cập nhanh của TurboFiles",
                    ));
                } else {
                    extra.push((
                        PIN,
                        "Pin to TurboFiles Quick Access",
                        "Ghim vào Truy cập nhanh của TurboFiles",
                    ));
                }
            }
            if self.developer {
                extra.push((14, "TurboFiles Developer Commands…", "Lệnh Developer…"));
                if self.paths.len() == 2 {
                    extra.push((15, "Compare files", "So sánh tệp"))
                }
            }
            if !extra.is_empty() {
                InsertMenuW(m, 0, MF_BYPOSITION | MF_SEPARATOR, 0, null());
                for (id, en, vi) in extra.into_iter().rev() {
                    InsertMenuW(
                        m,
                        0,
                        MF_BYPOSITION | MF_STRING,
                        CUSTOM as usize + id as usize,
                        wide(if self.vi { vi } else { en }).as_ptr(),
                    );
                }
            }
        }
        if let Some(h) = &handler {
            SetWindowLongPtrW(w, GWLP_USERDATA, h as *const Handler as isize);
        }
        let id = if probe {
            #[cfg(test)]
            dump_menu(m, w);
            0
        } else {
            ShowWindow(w, SW_SHOW);
            SetForegroundWindow(w);
            let id = TrackPopupMenuEx(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                self.pt.x,
                self.pt.y,
                w,
                null(),
            ) as u32;
            PostMessageW(w, WM_NULL, 0, 0);
            id
        };
        SetWindowLongPtrW(w, GWLP_USERDATA, 0);
        if id == 0 {
            return Ok(CANCEL);
        }
        if id >= CUSTOM {
            return Ok((id - CUSTOM) as i32);
        }
        if !(FIRST..=LAST).contains(&id) {
            return Err(-1);
        }
        let verb = context.verb(id);
        match verb.as_str() {
            "delete" if !self.shift && !self.paths.is_empty() => return Ok(TRASH),
            "refresh" if self.paths.is_empty() => return Ok(REFRESH),
            "rename" if self.paths.len() == 1 => return Ok(RENAME),
            "open" if !self.shift && self.paths.len() == 1 && self.paths[0].is_dir() => {
                return Ok(OPEN)
            }
            _ => (),
        }
        context.invoke(w, id, self)?;
        if verb == "copy" || verb == "cut" {
            windows_sys::Win32::System::Ole::OleFlushClipboard();
            return Ok(if verb == "copy" { COPY } else { CUT });
        }
        Ok(INVOKED)
    }
}
pub fn host() -> i32 {
    let mut data = Vec::new();
    if io::stdin()
        .take(128 * 1024 * 1024)
        .read_to_end(&mut data)
        .is_err()
    {
        return FAILED;
    }
    let Some(req) = Request::decode(&data) else {
        return FAILED;
    };
    unsafe {
        if OleInitialize(null()).is_negative() {
            return FAILED;
        }
        let result = req.show(false).unwrap_or(FAILED);
        OleUninitialize();
        result
    }
}

impl App {
    pub fn shell_menu(&mut self, bg: bool) {
        if self.dialog.is_some() || self.loading {
            return;
        }
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
            SetFocus(self.w);
        }
        if bg {
            self.tm().clear_selection();
        }
        unsafe {
            KillTimer(self.w, 55);
        }
        self.tip = false;
        self.repaint();
        let req = Request::from_app(self, bg, pt);
        if !bg && req.paths.is_empty() {
            return;
        }
        let (tx, hw, id) = (self.tx.clone(), self.w as usize, self.generation);
        thread::spawn(move || {
            let code = req.send().unwrap_or(FAILED);
            let _ = tx.send(Event::Shell(id, req, code));
            unsafe {
                PostMessageW(hw as HWND, WAKE, 0, 0);
            }
        });
    }
    pub fn shell_result(&mut self, generation: u64, req: Request, code: i32) {
        let same =
            generation == self.generation && self.t().dir() == req.dir && self.dialog.is_none();
        match code {
            14 | 15 if same && self.dev.is_some() => self.dev_action(if code == 14 {
                dev::Tool::Palette
            } else {
                dev::Tool::Compare
            }),
            CANCEL => (),
            COPY | CUT if !self.busy && !req.paths.is_empty() => {
                self.clip = Some((req.paths, code == CUT));
                self.repaint()
            }
            TAB => {
                let folders = req.paths.iter().filter(|p| p.is_dir()).collect::<Vec<_>>();
                if folders.len() > 12 && !self.prompt(ui::Notice::tabs(folders.len())) {
                    return;
                }
                if !folders.is_empty() && self.dialog.is_none() {
                    let first = self.tabs.len();
                    self.tabs
                        .extend(folders.into_iter().map(|p| Tab::new(p.clone())));
                    self.choose(first);
                }
            }
            OPEN if same && req.paths.len() == 1 => self.open(req.paths[0].clone(), false),
            RENAME if same && req.paths.len() == 1 => self.name(Some(req.paths[0].clone())),
            NEW if same => self.action(Act::New),
            PASTE if same => self.action(Act::Paste),
            REFRESH | INVOKED if same => self.start(),
            TRASH if same && !self.busy => self.trash(req.paths),
            PIN | UNPIN => self.set_pin(req.paths.first().unwrap_or(&req.dir).clone(), code == PIN),
            FAILED | 14..=i32::MAX | i32::MIN..=-1 => {
                self.error(self.l(
                    "Windows Shell could not complete the menu request.",
                    "Windows Shell không thể hoàn tất yêu cầu menu.",
                ));
                if same && !req.paths.is_empty() && self.chosen() == req.paths {
                    self.menu(false)
                }
            }
            _ => (),
        }
    }
}
#[cfg(test)]
unsafe fn dump_menu(m: HMENU, w: HWND) {
    let mut labels = Vec::new();
    for i in 0..GetMenuItemCount(m) {
        let mut buf = [0u16; 256];
        let n = GetMenuStringW(m, i as _, buf.as_mut_ptr(), 256, MF_BYPOSITION);
        if n > 0 {
            let name = String::from_utf16_lossy(&buf[..n as usize]);
            if name.to_lowercase().contains("tortoise") {
                let sub = GetSubMenu(m, i);
                if !sub.is_null() {
                    SendMessageW(w, WM_INITMENUPOPUP, sub as usize, i as isize);
                    let mut labels = vec![];
                    for j in 0..GetMenuItemCount(sub) {
                        let n = GetMenuStringW(sub, j as _, buf.as_mut_ptr(), 256, MF_BYPOSITION);
                        if n > 0 {
                            labels.push(String::from_utf16_lossy(&buf[..n as usize]));
                        }
                    }
                    println!("TortoiseGit submenu: {}", labels.join(", "));
                }
            }
            labels.push(name);
        }
    }
    println!("Shell menu: {}", labels.join(" | "));
    assert!(GetMenuItemCount(m) > 2);
}
#[cfg(test)]
#[test]
#[ignore = "Loads installed Windows Shell extensions in a test process"]
fn installed_menus() {
    let dir = std::env::var_os("TURBOFILES_SHELL_FIXTURE")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap());
    unsafe {
        assert!(OleInitialize(null()) >= 0);
        for list in [
            vec!["src"],
            vec!["Cargo.toml"],
            vec!["Cargo.toml", "build.rs"],
            vec!["src", "tests"],
            vec!["src", "Cargo.toml", "build.rs"],
            vec![],
        ] {
            if !list.iter().all(|s| dir.join(s).exists()) {
                continue;
            }
            println!("Selection: {list:?}");
            let req = Request {
                dir: dir.clone(),
                paths: list.iter().map(|s| dir.join(s)).collect(),
                shift: false,
                vi: false,
                developer: false,
                paste: true,
                pt: POINT::default(),
            };
            let req = Request::decode(&req.encode()).unwrap();
            req.show(true).unwrap();
        }
        OleUninitialize();
    }
}

#[cfg(test)]
#[test]
fn selection_transport() {
    let dir = PathBuf::from(r"D:\Tài liệu");
    let mut req = Request {
        dir: dir.clone(),
        paths: (0..3000)
            .map(|i| dir.join(format!("báo cáo {i}.txt")))
            .collect(),
        pt: POINT { x: -455, y: 385 },
        vi: true,
        shift: true,
        developer: false,
        paste: true,
    };
    let bytes = req.encode();
    let decoded = Request::decode(&bytes).unwrap();
    assert_eq!(decoded.paths, req.paths);
    assert_eq!(decoded.pt.x, -455);
    assert!(decoded.shift && decoded.vi && decoded.paste);
    assert!(Request::decode(&bytes[..bytes.len() - 1]).is_none());
    req.paths.push(PathBuf::from(r"D:\other\test.txt"));
    assert!(Request::decode(&req.encode()).is_none());
}

// Provide the same IDataObject that Explorer uses for a filesystem selection.
pub unsafe fn data_object(w: HWND, paths: &[PathBuf]) -> Result<*mut c_void, i32> {
    let dir = paths.first().and_then(|p| p.parent()).ok_or(-1)?;
    let root = Pidl::new(dir)?;
    let folder = Com::get(|out| SHBindToObject(null_mut(), root.0, null_mut(), &FOLDER, out))?;
    let ids = paths
        .iter()
        .map(|p| Pidl::new(p))
        .collect::<Result<Vec<_>, _>>()?;
    let children: Vec<_> = ids.iter().map(|id| ILFindLastID(id.0)).collect();
    let iid = GUID::from_u128(0x0000010e_0000_0000_c000_000000000046);
    let obj = Com::get(
        |out| call!(folder.0,10,(HWND,u32,*const *mut ITEMIDLIST,*const GUID,*mut u32,*mut Raw)->i32,w,children.len()as u32,children.as_ptr(),&iid,null_mut(),out),
    )?;
    let raw = obj.0;
    std::mem::forget(obj);
    Ok(raw)
}
pub unsafe fn release_data(p: Raw) {
    drop(Com(p))
}
pub unsafe fn read_drop(obj: Raw) -> Vec<PathBuf> {
    if obj.is_null() {
        return vec![];
    }
    let mut format = FORMATETC {
        cfFormat: windows_sys::Win32::System::Ole::CF_HDROP,
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as _,
        ..Default::default()
    };
    let mut medium = STGMEDIUM::default();
    if call!(obj,3,(*mut FORMATETC,*mut STGMEDIUM)->i32,&mut format,&mut medium) < 0 {
        return vec![];
    }
    let files = if medium.tymed == TYMED_HGLOBAL as u32 {
        clipboard::files(medium.u.hGlobal)
    } else {
        vec![]
    };
    windows_sys::Win32::System::Ole::ReleaseStgMedium(&mut medium);
    files
}

// Find only an item whose volume, file ID and creation time match the one
// recorded before deletion. Never restore by display name or by recency.
pub unsafe fn restore(w: HWND, id: undo::Identity, dest: &Path) -> io::Result<()> {
    let fail = |hr: i32| io::Error::other(format!("Recycle Bin: {hr:#x}"));
    let mut root = null_mut();
    let hr = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, null_mut(), &mut root);
    if hr < 0 {
        return Err(fail(hr));
    }
    let root = Pidl(root);
    let folder =
        Com::get(|p| SHBindToObject(null_mut(), root.0, null_mut(), &FOLDER, p)).map_err(fail)?;
    let flags = (SHCONTF_FOLDERS | SHCONTF_NONFOLDERS | SHCONTF_INCLUDEHIDDEN) as u32;
    let iter =
        Com::get(|out| call!(folder.0,4,(HWND,u32,*mut Raw)->i32,w,flags,out)).map_err(fail)?;
    loop {
        let mut child = null_mut();
        if call!(iter.0,3,(u32,*mut *mut ITEMIDLIST,*mut u32)->i32,1,&mut child,null_mut()) != 0
            || child.is_null()
        {
            break;
        }
        let child = Pidl(child);
        let full = Pidl(ILCombine(root.0, child.0));
        if full.0.is_null() {
            continue;
        }
        let mut name = null_mut();
        if SHGetNameFromIDList(full.0, SIGDN_DESKTOPABSOLUTEPARSING, &mut name) < 0
            || name.is_null()
        {
            continue;
        }
        let mut n = 0;
        while *name.add(n) != 0 {
            n += 1
        }
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(name, n)));
        CoTaskMemFree(name.cast());
        if undo::identity(&path).ok() != Some(id) {
            continue;
        }
        if dest.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let menu=Com::get(|out|call!(folder.0,10,(HWND,u32,*const *mut ITEMIDLIST,*const GUID,*mut u32,*mut Raw)->i32,w,1,&child.0,&CONTEXT,null_mut(),out)).map_err(fail)?;
        let popup = Popup(CreatePopupMenu());
        let hr = call!(menu.0,3,(HMENU,u32,u32,u32,u32)->i32,popup.0,0,FIRST,LAST,CMF_NORMAL);
        if hr < 0 {
            return Err(fail(hr));
        }
        let verb = wide("undelete");
        let mut cmd = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: SEE_MASK_UNICODE | SEE_MASK_NOASYNC,
            hwnd: w,
            lpVerb: c"undelete".as_ptr().cast(),
            lpVerbW: verb.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        let hr = call!(menu.0,4,(*mut CMINVOKECOMMANDINFOEX)->i32,&mut cmd);
        if hr < 0 {
            return Err(fail(hr));
        }
        if undo::identity(dest).ok() == Some(id) {
            return Ok(());
        }
        break;
    }
    Err(io::Error::other(
        "Cannot verify this item. Check the Recycle Bin. / Hãy kiểm tra Thùng rác.",
    ))
}

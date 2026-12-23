//! STA IDropTarget. Never borrow the live App from an OLE callback: a nested
//! drag loop may dispatch Windows messages while App is already borrowed.
use super::*;
use std::{
    cell::RefCell,
    ffi::c_void,
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{core::GUID, Win32::System::Ole::*};
type Raw = *mut c_void;
type Targets = Vec<(RECT, PathBuf)>;
thread_local! {
 static TARGETS:RefCell<Targets>=const{RefCell::new(Vec::new())};
 static LOCAL:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}
pub fn clear() {
    TARGETS.with(|v| v.borrow_mut().clear())
}
pub fn targets(app: &App, hits: &[(RECT, Act)]) {
    if app.overlay()
        || app.busy
        || app.dialog.is_some()
        || app.notice.is_some()
        || app.settings
        || app.loading
        || !app.err.is_empty()
    {
        clear();
        return;
    }
    let mut v = vec![(
        RECT {
            left: 238,
            top: 260,
            right: app.width - 32,
            bottom: app.height - 40 - app.panel(),
        },
        app.t().dir().to_owned(),
    )];
    for (r, action) in hits {
        let path = match *action {
            Act::Other => app.tabs[app.space.pane.as_ref().unwrap().index].dir(),
            Act::OtherRow(i) => {
                let p = app.space.pane.as_ref().unwrap();
                let f = &p.data[p.rows[i]];
                if !f.dir {
                    continue;
                }
                &f.path
            }
            Act::Row(i) => {
                let f = &app.data[app.rows[i]];
                if !f.dir {
                    continue;
                }
                &f.path
            }
            Act::Tab(i) => app.tabs[i].dir(),
            Act::Pinned(i) => &app.pins[i],
            Act::Side(i) => &app.side[i].0,
            Act::Crumb(i) => {
                let Some(p) = app.t().dir().ancestors().nth(i) else {
                    continue;
                };
                p
            }
            _ => continue,
        };
        v.push((*r, path.to_owned()))
    }
    TARGETS.with(|t| *t.borrow_mut() = v)
}
#[repr(C)]
struct Vtable {
    query: unsafe extern "system" fn(*mut Target, *const GUID, *mut Raw) -> i32,
    add: unsafe extern "system" fn(*mut Target) -> u32,
    release: unsafe extern "system" fn(*mut Target) -> u32,
    enter: unsafe extern "system" fn(*mut Target, Raw, u32, POINTL, *mut u32) -> i32,
    over: unsafe extern "system" fn(*mut Target, u32, POINTL, *mut u32) -> i32,
    leave: unsafe extern "system" fn(*mut Target) -> i32,
    drop: unsafe extern "system" fn(*mut Target, Raw, u32, POINTL, *mut u32) -> i32,
}
#[repr(C)]
struct Target {
    table: &'static Vtable,
    refs: AtomicU32,
    w: HWND,
    tx: mpsc::Sender<Event>,
    paths: Vec<PathBuf>,
}
unsafe extern "system" fn query(p: *mut Target, iid: *const GUID, out: *mut Raw) -> i32 {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    let id = iid.cast::<u128>().read_unaligned();
    let supported = [
        GUID::from_u128(0x00000000_0000_0000_c000_000000000046),
        GUID::from_u128(0x00000122_0000_0000_c000_000000000046),
    ];
    if !supported
        .iter()
        .any(|g| std::ptr::from_ref(g).cast::<u128>().read_unaligned() == id)
    {
        return E_NOINTERFACE;
    }
    add(p);
    *out = p.cast();
    S_OK
}
unsafe extern "system" fn add(p: *mut Target) -> u32 {
    (*p).refs.fetch_add(1, Ordering::Relaxed) + 1
}
unsafe extern "system" fn release(p: *mut Target) -> u32 {
    let n = (*p).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
        drop(Box::from_raw(p))
    }
    n
}
unsafe fn destination(t: &Target, pt: POINTL) -> Option<PathBuf> {
    let mut c = POINT { x: pt.x, y: pt.y };
    ScreenToClient(t.w, &mut c);
    TARGETS.with(|v| {
        v.borrow()
            .iter()
            .rev()
            .find(|(r, _)| c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom)
            .map(|(_, p)| p.clone())
    })
}
unsafe extern "system" fn enter(
    p: *mut Target,
    obj: Raw,
    keys: u32,
    pt: POINTL,
    effect: *mut u32,
) -> i32 {
    (*p).paths = shell::read_drop(obj);
    over(p, keys, pt, effect)
}
unsafe extern "system" fn over(p: *mut Target, keys: u32, pt: POINTL, effect: *mut u32) -> i32 {
    if effect.is_null() {
        return E_POINTER;
    }
    let t = &*p;
    // A foreign source must never delete originals before the async copy succeeds.
    let mode = if LOCAL.get() && keys & 4 != 0 && keys & 8 == 0 {
        DROPEFFECT_MOVE
    } else {
        DROPEFFECT_COPY
    };
    *effect = if !t.paths.is_empty() && destination(t, pt).is_some() {
        *effect & mode
    } else {
        0
    };
    S_OK
}
unsafe extern "system" fn leave(p: *mut Target) -> i32 {
    (*p).paths.clear();
    S_OK
}
unsafe extern "system" fn receive(
    p: *mut Target,
    _obj: Raw,
    keys: u32,
    pt: POINTL,
    effect: *mut u32,
) -> i32 {
    if over(p, keys, pt, effect) != S_OK {
        return E_POINTER;
    }
    let t = &mut *p;
    if *effect != 0 {
        if let Some(dir) = destination(t, pt) {
            let paths = std::mem::take(&mut t.paths);
            if t.tx
                .send(Event::Dropped(paths, dir, *effect == DROPEFFECT_MOVE))
                .is_ok()
            {
                PostMessageW(t.w, WAKE, 0, 0);
            } else {
                *effect = 0
            }
        }
    }
    leave(p)
}
static TABLE: Vtable = Vtable {
    query,
    add,
    release,
    enter,
    over,
    leave,
    drop: receive,
};
pub unsafe fn register(w: HWND, tx: mpsc::Sender<Event>) -> bool {
    let t = Box::into_raw(Box::new(Target {
        table: &TABLE,
        refs: AtomicU32::new(1),
        w,
        tx,
        paths: vec![],
    }));
    let hr = RegisterDragDrop(w, t.cast());
    release(t);
    hr >= 0
}
pub unsafe fn begin(w: HWND, paths: &[PathBuf]) -> Result<(), i32> {
    let data = shell::data_object(w, paths)?;
    let mut effect = 0;
    LOCAL.set(true);
    let hr = SHDoDragDrop(
        w,
        data,
        null_mut(),
        DROPEFFECT_COPY | DROPEFFECT_MOVE,
        &mut effect,
    );
    LOCAL.set(false);
    shell::release_data(data);
    if hr < 0 {
        Err(hr)
    } else {
        Ok(())
    }
}
#[test]
fn shell_data_roundtrip() {
    unsafe {
        let hr = OleInitialize(null());
        assert!(hr >= 0);
        let root = std::env::current_dir().unwrap();
        let paths = [root.join("src"), root.join("Cargo.toml")];
        let obj = shell::data_object(null_mut(), &paths).unwrap();
        assert_eq!(shell::read_drop(obj), paths);
        shell::release_data(obj);
        OleUninitialize();
    }
}

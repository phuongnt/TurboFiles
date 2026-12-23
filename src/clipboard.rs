use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt};
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Ole::*};

pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
pub fn available() -> bool {
    !cfg!(test) && unsafe { IsClipboardFormatAvailable(CF_HDROP as u32) != 0 }
}
fn effect() -> u32 {
    unsafe { RegisterClipboardFormatW(wide("Preferred DropEffect").as_ptr()) }
}
struct Guard;
impl Guard {
    fn open(w: HWND) -> io::Result<Self> {
        if unsafe { OpenClipboard(w) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self)
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                GlobalFree(self.0);
            }
        }
    }
}
impl Block {
    fn bytes(data: &[u8]) -> io::Result<Self> {
        unsafe {
            let b = Self(GlobalAlloc(GMEM_MOVEABLE, data.len()));
            if b.0.is_null() {
                return Err(io::Error::last_os_error());
            }
            let p = GlobalLock(b.0);
            if p.is_null() {
                return Err(io::Error::last_os_error());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
            GlobalUnlock(b.0);
            Ok(b)
        }
    }
    fn send(mut self, format: u32) -> io::Result<()> {
        unsafe {
            if SetClipboardData(format, self.0).is_null() {
                return Err(io::Error::last_os_error());
            }
            self.0 = null_mut();
            Ok(())
        }
    }
}
fn file_block(paths: &[PathBuf]) -> io::Result<Block> {
    let mut bytes = Vec::new();
    for n in [std::mem::size_of::<DROPFILES>() as u32, 0, 0, 0, 1] {
        bytes.extend(n.to_le_bytes())
    }
    for n in selection::shell_list(paths) {
        bytes.extend(n.to_le_bytes())
    }
    Block::bytes(&bytes)
}
pub fn write(w: HWND, paths: &[PathBuf], cut: bool, expected: Option<u32>) -> io::Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    let data = file_block(paths)?;
    let mode = Block::bytes(
        &(if cut {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        })
        .to_le_bytes(),
    )?;
    let fmt = effect();
    let _guard = Guard::open(w)?;
    if expected.is_some_and(|v| v == 0 || sequence() != v) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if fmt == 0 || unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    data.send(CF_HDROP as u32)?;
    mode.send(fmt)
}
pub unsafe fn files(h: HANDLE) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if h.is_null() {
        return paths;
    }
    let count = DragQueryFileW(h, u32::MAX, null_mut(), 0);
    if count > 1_000_000 {
        return paths;
    }
    let mut buf = Vec::new();
    for i in 0..count {
        let n = DragQueryFileW(h, i, null_mut(), 0);
        if n == 0 || n > 32767 {
            return Vec::new();
        }
        buf.resize(n as usize + 1, 0);
        if DragQueryFileW(h, i, buf.as_mut_ptr(), n + 1) != n {
            return Vec::new();
        }
        let path = PathBuf::from(OsString::from_wide(&buf[..n as usize]));
        if !path.is_absolute() || path.file_name().is_none() {
            return Vec::new();
        }
        paths.push(path)
    }
    paths
}
pub fn read(w: HWND) -> io::Result<(Vec<PathBuf>, bool, u32)> {
    let _guard = Guard::open(w)?;
    unsafe {
        let paths = files(GetClipboardData(CF_HDROP as u32));
        let h = GetClipboardData(effect());
        let mut cut = false;
        if !h.is_null() && GlobalSize(h) >= 4 {
            let p = GlobalLock(h);
            if !p.is_null() {
                cut = p.cast::<u32>().read_unaligned() == DROPEFFECT_MOVE;
                GlobalUnlock(h);
            }
        }
        Ok((paths, cut, sequence()))
    }
}
pub fn clear_cut(w: HWND, id: u32) {
    if let Ok(_guard) = Guard::open(w) {
        if id != 0 && sequence() == id {
            unsafe {
                EmptyClipboard();
            }
        }
    }
}
#[test]
fn unicode_hdrop() {
    let paths = [
        PathBuf::from(r"C:\Documents\Thư mục"),
        PathBuf::from(r"D:\Đồ án.txt"),
    ];
    let block = file_block(&paths).unwrap();
    assert_eq!(unsafe { files(block.0) }, paths);
}
pub fn copy_paths(w: HWND, paths: &[PathBuf]) -> io::Result<()> {
    let mut bytes = Vec::new();
    for (i, p) in paths.iter().enumerate() {
        if i > 0 {
            bytes.extend([13, 0, 10, 0])
        }
        for u in p.as_os_str().encode_wide() {
            bytes.extend(u.to_le_bytes())
        }
    }
    bytes.extend([0, 0]);
    let data = Block::bytes(&bytes)?;
    let _guard = Guard::open(w)?;
    if unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    data.send(CF_UNICODETEXT as u32)
}
pub fn plain(w: HWND) -> Option<String> {
    let _guard = Guard::open(w).ok()?;
    unsafe {
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        if h.is_null() {
            return None;
        }
        let n = (GlobalSize(h) / 2).min(1024 * 1024);
        let p = GlobalLock(h).cast::<u16>();
        if p.is_null() {
            return None;
        }
        let u = std::slice::from_raw_parts(p, n);
        let s = String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(n)]);
        GlobalUnlock(h);
        Some(s)
    }
}

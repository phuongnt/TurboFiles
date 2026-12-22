//! Launch the actual GUI-subsystem binary with piped input. Observe only its
//! own popup and cancel it, without running any Shell command.
use std::{
    io::Write,
    os::windows::ffi::OsStrExt,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
struct Probe {
    pid: u32,
    popup: bool,
    owner: HWND,
}
unsafe extern "system" fn inspect(w: HWND, ctx: LPARAM) -> i32 {
    let state = &mut *(ctx as *mut Probe);
    let mut pid = 0;
    GetWindowThreadProcessId(w, &mut pid);
    if pid == state.pid {
        let mut buf = [0u16; 64];
        let n = GetClassNameW(w, buf.as_mut_ptr(), 64);
        match String::from_utf16_lossy(&buf[..n as usize]).as_str() {
            "TurboFilesShellHost" => state.owner = w,
            "#32768" if IsWindowVisible(w) != 0 => state.popup = true,
            _ => (),
        }
    }
    1
}
#[test]
#[ignore = "opens and cancels a Windows context menu"]
fn popup() {
    for (names, shift) in [
        (vec!["src", "Cargo.toml", "build.rs"], false),
        (vec![], false),
        (vec!["src"], true),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_TurboFiles"))
            .arg("--shell-host")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut data = vec![0; 11];
        data[9] = shift as u8;
        let dir = std::env::current_dir().unwrap();
        for path in std::iter::once(dir.clone()).chain(names.iter().map(|s| dir.join(s))) {
            let value = path
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            data.extend((value.len() as u32).to_le_bytes());
            for c in value {
                data.extend(c.to_le_bytes())
            }
        }
        child.stdin.take().unwrap().write_all(&data).unwrap();
        let mut p = Probe {
            pid: child.id(),
            owner: std::ptr::null_mut(),
            popup: false,
        };
        for _ in 0..150 {
            if let Some(status) = child.try_wait().unwrap() {
                panic!("Host exited before popup {status}")
            }
            unsafe {
                EnumWindows(Some(inspect), &mut p as *mut Probe as isize);
            }
            if p.popup && !p.owner.is_null() {
                break;
            }
            thread::sleep(Duration::from_millis(50))
        }
        if !p.popup || p.owner.is_null() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("No popup")
        }
        unsafe {
            PostMessageW(p.owner, WM_CANCELMODE, 0, 0);
        }
        for _ in 0..100 {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(50))
        }
        if child.try_wait().unwrap().is_none() {
            let _ = child.kill();
        }
        assert!(child.wait().unwrap().success());
        println!("Opened and cancelled {names:?}, shift={shift}");
    }
}

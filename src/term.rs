use super::*;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::{
    io::{Read, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
pub const REDRAW: u32 = WM_APP + 8;
pub struct Session {
    pub name: String,
    pub dir: PathBuf,
    pub kind: usize,
    pub screen: Arc<Mutex<vt100::Parser>>,
    pub dirty: Arc<AtomicBool>,
    pub ended: Arc<AtomicBool>,
    input: mpsc::Sender<Vec<u8>>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}
fn sz(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}
pub fn ps() -> PathBuf {
    let mut sys = [0u16; 512];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(sys.as_mut_ptr(), 512)
    } as usize;
    PathBuf::from(String::from_utf16_lossy(&sys[..n.min(512)]))
        .join(r"WindowsPowerShell\v1.0\powershell.exe")
}
impl Session {
    pub fn open(
        hwnd: HWND,
        dir: PathBuf,
        kind: usize,
        script: Option<String>,
        rows: u16,
        cols: u16,
    ) -> Result<Self, String> {
        let (name, exe) = match kind {
            1 => ("CMD", ps().ancestors().nth(3).unwrap().join("cmd.exe")),
            2 => (
                "Git Bash",
                [
                    PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"),
                    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
                        .join(r"Programs\Git\bin\bash.exe"),
                ]
                .into_iter()
                .find(|p| p.is_file())
                .ok_or("Git Bash is not installed.")?,
            ),
            _ => ("PowerShell", ps()),
        };
        let mut cmd = CommandBuilder::new(exe);
        cmd.cwd(&dir);
        if kind == 0 {
            cmd.args(["-NoLogo", "-NoProfile"]);
            if let Some(s) = script {
                cmd.args(["-NoExit", "-Command", &s])
            }
        } else if kind == 1 {
            cmd.arg("/d")
        } else {
            cmd.args(["--login", "-i"]);
            cmd.env("CHERE_INVOKING", "1")
        }
        let pair = native_pty_system()
            .openpty(sz(rows, cols))
            .map_err(|e| e.to_string())?;
        let mut rd = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let mut wr = pair.master.take_writer().map_err(|e| e.to_string())?;
        let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        drop(pair.slave);
        let (input, rx) = mpsc::channel::<Vec<u8>>();
        let reply = input.clone();
        thread::spawn(move || {
            for bytes in rx {
                if wr.write_all(&bytes).is_err() {
                    break;
                }
                let _ = wr.flush();
            }
        });
        let screen = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 800)));
        let dirty = Arc::new(AtomicBool::new(false));
        let ended = Arc::new(AtomicBool::new(false));
        let (s, d, end, w) = (screen.clone(), dirty.clone(), ended.clone(), hwnd as usize);
        thread::spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = rd.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut parser = s.lock().unwrap();
                parser.process(&buf[..n]);
                // ConPTY requests the starting cursor position before displaying its prompt.
                if buf[..n].windows(4).any(|b| b == b"\x1b[6n") {
                    let (r, c) = parser.screen().cursor_position();
                    let _ = reply.send(format!("\x1b[{};{}R", r + 1, c + 1).into_bytes());
                }
                drop(parser);
                if !d.swap(true, Ordering::Relaxed) {
                    unsafe {
                        PostMessageW(w as HWND, REDRAW, 0, 0);
                    }
                }
            }
            end.store(true, Ordering::Relaxed);
            unsafe {
                PostMessageW(w as HWND, REDRAW, 0, 0);
            }
        });
        Ok(Self {
            name: name.into(),
            dir,
            kind,
            screen,
            dirty,
            ended,
            input,
            master: pair.master,
            child,
        })
    }
    pub fn send(&self, data: &[u8]) {
        self.screen.lock().unwrap().screen_mut().set_scrollback(0);
        let _ = self.input.send(data.to_vec());
    }
    pub fn resize(&self, r: u16, c: u16) {
        if self.screen.lock().unwrap().screen().size() != (r, c)
            && self.master.resize(sz(r, c)).is_ok()
        {
            self.screen.lock().unwrap().screen_mut().set_size(r, c)
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}
#[test]
fn conpty_round_trip() {
    let s = Session::open(
        null_mut(),
        std::env::current_dir().unwrap(),
        1,
        None,
        12,
        90,
    )
    .unwrap();
    for _ in 0..100 {
        if s.screen.lock().unwrap().screen().contents().contains('>') {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(20))
    }
    s.send(b"echo %CD% & echo hi%ComSpec%\r");
    for _ in 0..120 {
        thread::sleep(std::time::Duration::from_millis(50));
        if s.screen
            .lock()
            .unwrap()
            .screen()
            .contents()
            .to_lowercase()
            .contains("hic:")
        {
            return;
        }
    }
    panic!("CMD did not reply")
}

#[test]
#[ignore = "launches a PowerShell command in ConPTY"]
fn custom_terminal() {
    let dir = std::env::current_dir().unwrap();
    let cmd = commands::expand(
        "Write-Output \"{name}\"",
        &dir,
        &[dir.join("Demo's report.txt")],
        &dir,
    )
    .unwrap();
    let term = Session::open(null_mut(), dir, 0, Some(cmd), 16, 100).unwrap();
    term.resize(18, 105);
    for _ in 0..180 {
        thread::sleep(std::time::Duration::from_millis(50));
        if term
            .screen
            .lock()
            .unwrap()
            .screen()
            .contents()
            .contains("Demo's report.txt")
        {
            return;
        }
    }
    panic!("PowerShell did not return the expanded argument")
}

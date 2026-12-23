use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Custom {
    pub name: String,
    #[serde(default)]
    pub shortcut: String,
    pub command: String,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub commands: Vec<Custom>,
    pub recent: Vec<String>,
    pub follow: bool,
}
pub fn path() -> PathBuf {
    prefs().with_file_name("developer.json")
}
impl Config {
    pub fn load() -> Self {
        fs::read(path())
            .ok()
            .and_then(|s| serde_json::from_slice::<Self>(&s).ok())
            .filter(|c| valid(&c.commands))
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        state::write(&path(), &serde_json::to_string_pretty(self)?)
    }
}
pub fn key(s: &str) -> Option<usize> {
    let upper = s.to_ascii_uppercase();
    let bytes = upper.strip_prefix("CTRL+ALT+")?.as_bytes();
    if bytes.len() != 1 || !bytes[0].is_ascii_alphanumeric() || bytes[0] == b'P' {
        None
    } else {
        Some(bytes[0] as usize)
    }
}
pub fn valid(list: &[Custom]) -> bool {
    let mut names = std::collections::HashSet::new();
    let mut keys = std::collections::HashSet::new();
    list.len() <= 128
        && list.iter().all(|c| {
            !c.name.trim().is_empty()
                && !c.command.trim().is_empty()
                && c.name.len() <= 100
                && c.command.len() < 4096
                && !c.name.contains(['|', '\n', '\r', '\0'])
                && !c.command.contains(['\n', '\r', '\0'])
                && names.insert(c.name.to_lowercase())
                && (c.shortcut.is_empty() || key(&c.shortcut).is_some_and(|k| keys.insert(k)))
        })
}
pub fn quote(s: &str) -> String {
    // PowerShell also treats typographic apostrophes as string delimiters.
    let mut value = String::from("'");
    for ch in s.chars() {
        match ch {
            '\'' => value.push_str("''"),
            '\u{2018}'..='\u{201b}' => value.push_str(&format!("'+[char]{}+'", ch as u32)),
            _ => value.push(ch),
        }
    }
    value.push('\'');
    if value.contains("'+[char]") {
        format!("({value})")
    } else {
        value
    }
}
fn parse(s: &str) -> Vec<String> {
    unsafe {
        let mut n = 0;
        let argv = CommandLineToArgvW(wide(s.trim()).as_ptr(), &mut n);
        if argv.is_null() {
            return vec![];
        }
        let mut out = vec![];
        for ptr in std::slice::from_raw_parts(argv, n as usize) {
            let mut len = 0;
            while *ptr.add(len) != 0 {
                len += 1
            }
            out.push(String::from_utf16_lossy(std::slice::from_raw_parts(
                *ptr, len,
            )))
        }
        LocalFree(argv.cast());
        out
    }
}
pub fn expand(s: &str, dir: &Path, paths: &[PathBuf], repo: &Path) -> Result<String, String> {
    let mut args = parse(s);
    if args.is_empty() || args[0].contains('{') {
        return Err("Specify a program name first.".into());
    }
    let first = paths.first().map(PathBuf::as_path);
    let mut out = format!("& {}", quote(&args.remove(0)));
    for mut arg in args {
        if arg == "{files}" {
            if paths.is_empty() {
                return Err("Select files first.".into());
            }
            for p in paths {
                out.push(' ');
                out.push_str(&quote(&p.to_string_lossy()))
            }
            continue;
        }
        if arg.contains("{repo}") && repo.as_os_str().is_empty() {
            return Err("Open a Git repository first.".into());
        }
        if first.is_none()
            && ["{file}", "{name}", "{ext}"]
                .iter()
                .any(|k| arg.contains(k))
        {
            return Err("Select an item first.".into());
        }
        let file = first.unwrap_or(dir);
        let mut value = String::new();
        while let Some(i) = arg.find('{') {
            value.push_str(&arg[..i]);
            arg.drain(..i);
            let Some(n) = arg.find('}') else { break };
            let replacement = match &arg[..=n] {
                "{folder}" => dir.as_os_str(),
                "{repo}" => repo.as_os_str(),
                "{file}" => file.as_os_str(),
                "{name}" => file.file_name().unwrap_or_default(),
                "{ext}" => file.extension().unwrap_or_default(),
                _ => return Err("Unknown placeholder. Use {files} as a separate argument.".into()),
            };
            value.push_str(&replacement.to_string_lossy());
            arg.drain(..=n);
        }
        value.push_str(&arg);
        out.push(' ');
        out.push_str(&quote(&value));
    }
    if out.encode_utf16().count() > 28000 {
        return Err("Selection exceeds Windows command length.".into());
    }
    Ok(out)
}
pub fn fuzzy(s: &str, q: &str) -> Option<usize> {
    let name = s.to_lowercase();
    let mut iter = name.chars();
    let mut score = 0;
    for c in q.chars().filter(|c| !c.is_whitespace()) {
        score += iter.position(|x| x == c)?
    }
    Some(score)
}
#[test]
fn commands() {
    let p = PathBuf::from(r"D:\Team's $x\{name}.txt");
    let script = expand(
        "code \"{file}\" {ext}",
        Path::new("D:\\"),
        &[p],
        Path::new(""),
    )
    .unwrap();
    assert_eq!(script, r"& 'code' 'D:\Team''s $x\{name}.txt' 'txt'");
    assert!(fuzzy("Git: History", "gth").is_some());
    assert!(fuzzy("Git", "tz").is_none());
    assert_eq!(key("Ctrl+Alt+D"), Some(68));
}

use super::*;
use std::{collections::HashMap, os::windows::process::CommandExt, process::Command};
#[derive(Default)]
pub struct Repo {
    pub root: PathBuf,
    pub branch: String,
    pub marks: HashMap<PathBuf, char>,
}
pub fn root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|p| p.join(".git").exists())
        .map(PathBuf::from)
}
pub fn run(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git.exe")
        .current_dir(dir)
        .creation_flags(0x08000000)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_EDITOR", "false")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .args([
            "--no-pager",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
        ])
        .args(args)
        .output()
        .map_err(|e| format!("Git: {e}"))?;
    let msg = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        return Err(msg.trim().into());
    }
    let mut result = String::from_utf8_lossy(&output.stdout).into_owned();
    if result.is_empty() {
        result = msg.into_owned()
    }
    Ok(result)
}
pub fn inspect(dir: &Path) -> Result<Repo, String> {
    let Some(root) = root(dir) else {
        return Ok(Repo::default());
    };
    let raw = run(
        &root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--ignored=matching",
            "--untracked-files=normal",
            "--no-renames",
        ],
    )?;
    Ok(parse(root, &raw))
}
fn parse(root: PathBuf, raw: &str) -> Repo {
    let mut r = Repo {
        root,
        ..Default::default()
    };
    for item in raw.split('\0') {
        if let Some(s) = item.strip_prefix("## ") {
            r.branch = s
                .split("...")
                .next()
                .unwrap_or(s)
                .trim_start_matches("No commits yet on ")
                .into();
            continue;
        }
        let Some(name) = item.get(3..) else { continue };
        let xy = &item[..2];
        let mark = if xy.contains('U') || matches!(xy, "AA" | "DD") {
            '!'
        } else if xy == "!!" {
            '·'
        } else if xy == "??" {
            'U'
        } else if xy.contains('D') {
            'D'
        } else if xy.contains('A') {
            'A'
        } else {
            'M'
        };
        let path = r.root.join(name);
        for parent in path.ancestors().take_while(|p| *p != r.root) {
            let entry = r.marks.entry(parent.to_owned()).or_insert(mark);
            if "·UAMD!".find(mark) > "·UAMD!".find(*entry) {
                *entry = mark
            }
        }
    }
    r
}
pub fn github(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let tail = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|s| url.strip_prefix(s))?;
    if tail.split('/').count() != 2
        || !tail.split('/').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        })
    {
        return None;
    }
    Some(format!("https://github.com/{tail}"))
}
#[test]
fn marks_and_remote() {
    let r = parse(
        PathBuf::from(r"C:\test"),
        "## main...origin/main\0 M src/a.rs\0UU src/b\0?? new\0!! out/\0",
    );
    assert_eq!(r.branch, "main");
    assert_eq!(r.marks[&r.root.join("src")], '!');
    assert_eq!(
        github("git@github.com:team/app.git").unwrap(),
        "https://github.com/team/app"
    );
    assert!(github("https://other/a/b").is_none());
}

#[test]
#[ignore = "uses disposable local Git repositories"]
fn local_git_roundtrip() {
    let root = std::env::temp_dir().join(format!("tf-dev-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("work");
    fs::create_dir(&dir).unwrap();
    run(&root, &["init", "--bare", "remote.git"]).unwrap();
    run(&dir, &["init", "-b", "main"]).unwrap();
    run(&dir, &["remote", "add", "origin", "../remote.git"]).unwrap();
    let file = dir.join("sample [1].txt");
    fs::write(&file, "a").unwrap();
    assert_eq!(inspect(&dir).unwrap().marks[&file], 'U');
    run(&dir, &["add", "--", "sample [1].txt"]).unwrap();
    assert_eq!(inspect(&dir).unwrap().marks[&file], 'A');
    run(
        &dir,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "Initial",
        ],
    )
    .unwrap();
    run(&dir, &["push", "-u", "origin", "main"]).unwrap();
    run(&dir, &["pull", "--ff-only"]).unwrap();
    fs::write(&file, "updated").unwrap();
    run(&dir, &["add", "--", "sample [1].txt"]).unwrap();
    run(&dir, &["reset", "--", "sample [1].txt"]).unwrap();
    assert_eq!(inspect(&dir).unwrap().marks[&file], 'M');
    assert!(run(&dir, &["log", "-1", "--format=%s"])
        .unwrap()
        .contains("Initial"));
    fs::remove_dir_all(root).unwrap();
}

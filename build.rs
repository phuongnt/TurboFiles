use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=Files.ico");
    let base = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(base)
        .unwrap()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let input = out.join("icon.rc");
    let res = out.join("icon.res");
    fs::write(&input, "1 ICON \"Files.ico\"\n").unwrap();
    assert!(Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(input)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", res.display());
}

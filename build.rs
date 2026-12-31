use std::{env, fs, path::PathBuf, process::Command};

fn main() -> std::io::Result<()> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    println!("cargo:rerun-if-changed=assets/blendrift.rc");
    println!("cargo:rerun-if-changed=assets/blendrift.ico");
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default()).join("blendrift.res");
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("assets/blendrift.rc")
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other("Gagal memasang ikon Windows"));
    }
    println!("cargo:rustc-link-arg-bin=blendrift={}", res.display());
    Ok(())
}

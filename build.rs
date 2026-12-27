//! Gives the Windows program its icon, version and manifest. Linux needs nothing here.
use std::{env, path::PathBuf, process::Command};

fn main() {
    for f in ["build.rs", "packaging/windows"] { println!("cargo::rerun-if-changed={f}"); }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("smock-res.o");
    let tool = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let done = Command::new(tool).current_dir(format!("{root}/packaging/windows")).arg(format!("-DVER_COMMA={},0", v.replace('.', ","))).arg(format!("-DVER_TEXT=\\\"{v}\\\"")).args(["-O", "coff", "smock.rc"]).arg(&out).status();
    match done { Ok(s) if s.success() => println!("cargo::rustc-link-arg-bins={}", out.display()), e => println!("cargo::warning=no icon in the program: {tool} did not run ({e:?})") }
}

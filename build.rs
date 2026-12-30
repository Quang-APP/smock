//! Gives the Windows program its icon, version and manifest. Linux needs nothing here.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    for f in ["build.rs", "packaging/windows"] { println!("cargo::rerun-if-changed={f}"); }
    println!("cargo::rerun-if-env-changed=SMOCK_REQUIRE_WIN_RESOURCES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    // A generated header avoids differences in MSVC/windres command-line quoting.
    fs::write(dir.join("smock-version.h"),
        format!("#define VER_COMMA {},0\n#define VER_TEXT \"{}\"\n", v.replace('.', ","), v)).unwrap();
    let out = dir.join(if msvc { "smock.res" } else { "smock-res.o" });
    let tool = if msvc { "rc.exe" } else if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let mut cmd = Command::new(tool);
    cmd.current_dir(root.join("packaging/windows"));
    if msvc {
        cmd.args(["/nologo", "/I"]).arg(&dir).arg("/fo").arg(&out).arg("smock.rc");
    } else {
        cmd.arg("-I").arg(&dir).args(["-O", "coff", "smock.rc"]).arg(&out);
    }
    match cmd.status() {
        Ok(s) if s.success() => {
            println!("cargo::rustc-link-arg-bins={}", out.display());
            // The .res already contains the app's PerMonitorV2/asInvoker manifest.
            if msvc { println!("cargo::rustc-link-arg-bins=/MANIFEST:NO"); }
        }
        e if env::var_os("SMOCK_REQUIRE_WIN_RESOURCES").is_some() =>
            panic!("required Windows app resources could not be compiled with {tool}: {e:?}"),
        e => println!("cargo::warning=no icon in the program: {tool} did not run ({e:?})"),
    }
}

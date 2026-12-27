#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
fn main() {
    let arg = std::env::args_os().nth(1);
    if arg.as_deref().is_some_and(|a| a == "--version") { println!("{} {}", smock::brand::NAME, smock::brand::VERSION); return; }
    if let Err(e) = smock::shell::run(arg.map(Into::into)) { eprintln!("{}: {e}", smock::brand::NAME); std::process::exit(1); }
}

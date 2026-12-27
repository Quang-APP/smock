#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut open = args.next();
    if open.as_deref().is_some_and(|a| a == "--version") { println!("{} {}", smock::brand::NAME, smock::brand::VERSION); return; }
    // A board from the picture library goes to the window that is open already, if there is one.
    if open.as_deref().is_some_and(|a| a == "--board") {
        open = args.next().map(|p| std::path::absolute(&p).map_or(p, Into::into));
        if open.as_ref().is_some_and(|p| smock::link::knock(p.as_ref())) { return; }
    }
    if let Err(e) = smock::shell::run(open.map(Into::into)) { eprintln!("{}: {e}", smock::brand::NAME); std::process::exit(1); }
}

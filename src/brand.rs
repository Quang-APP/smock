//! The app's name, in one place. "Smock" is a working name: to change it, change NAME and ID here,
//! `name` in Cargo.toml and the files in packaging/.
pub const NAME: &str = "Smock";
pub const ID: &str = "smock";
/// Extension of the app's own files.
pub const EXT: &str = "smock";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

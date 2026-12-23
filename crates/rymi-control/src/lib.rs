//! Drives rymi from outside: the [`proto`]col (every action a [`Command`], every answer a
//! [`Reply`]), the one [`table`] of commands, the owner-only Unix-socket [`transport`], the
//! [`cli`] that `rymi <command>` runs, and [`exec`], which answers the commands about the notes
//! with `rymi-notes` (in the CLI when the app is closed, in the app when it runs), and [`mcp`],
//! the server agents work with rymi through. Headless: no
//! Rune. After `rycast-control`.

#![forbid(unsafe_code)]

pub mod cli;
pub mod exec;
pub mod mcp;
pub mod proto;
pub mod table;
pub mod transport;

pub use proto::{CONTROL_VERSION, Command, ErrorCode, Reply};

/// `rymi <args>`: `Some(exit code)` when the arguments are a CLI command, `None` when the app
/// should start (no arguments, or Rune's own flags such as `--snap`).
pub fn main(args: &[String], version: &str) -> Option<i32> {
    if !cli::is_command(args) {
        return None;
    }
    Some(cli::run(args, version, &rymi_platform::Paths::resolve()))
}

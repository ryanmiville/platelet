//! rymi's desktop app. Root files are entry and wiring only; domains live in folders:
//! - `control/`: the control socket's lifecycle and the answers to `rymi <command>`, given with
//!   the same functions keys and buttons call.
//! - `shell/`: the window (its spec, scenes, show and hide), the layout around the features, keys
//!   and theme, and the note operations every surface shares.
//! - `surfaces/`: one thin adapter per `features/*` crate: its `*Host` impl and running its
//!   effects.

#![forbid(unsafe_code)]

mod app;
mod control;
mod shell;
mod surfaces;

pub use app::App;

/// This build's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Starts rymi and runs until it quits. With no arguments it serves the command line, unless
/// another rymi already does: then that one shows its window and this one exits. Runs with
/// Rune's own flags (`--snap`, `--script`, `--video`) are headless tools: no socket.
pub fn run() {
    let tooling = std::env::args().skip(1).any(|a| a.starts_with("--"));
    shell::opens::set_headless(tooling);
    if !tooling && !control::start() {
        return;
    }
    shell::window::run();
}

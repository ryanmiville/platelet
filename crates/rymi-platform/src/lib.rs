//! The one place rymi reads the environment and the wall clock (`std::env::var` and
//! `SystemTime::now` are `disallowed-methods` everywhere else, `clippy.toml`). After
//! `rycast-platform`.

#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

use std::path::PathBuf;

/// Points every folder at one root: `RYMI_HOME=/tmp/demo rymi …` runs against a scratch copy
/// (the headless demo and agents use it).
pub const HOME_ENV: &str = "RYMI_HOME";
/// Overrides only the notes folder (a synced folder, say).
pub const NOTES_ENV: &str = "RYMI_NOTES_DIR";
/// Where a headless or recorded run writes the links it would have opened.
pub const OPENS_ENV: &str = "RYMI_OPENS";

/// Where rymi keeps things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// The notes: one `.md` file each.
    pub notes: PathBuf,
    /// App state: the control socket, settings (theme, active note).
    pub data: PathBuf,
}

impl Paths {
    pub fn resolve() -> Self {
        let notes_override = std::env::var_os(NOTES_ENV).filter(|v| !v.is_empty()).map(PathBuf::from);
        let data = if let Some(root) = std::env::var_os(HOME_ENV).filter(|v| !v.is_empty()) {
            PathBuf::from(root)
        } else {
            default_data()
        };
        let notes = notes_override.unwrap_or_else(|| data.join("notes"));
        Paths { notes, data }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

#[cfg(target_os = "macos")]
fn default_data() -> PathBuf {
    home().join("Library/Application Support/rymi")
}

#[cfg(not(target_os = "macos"))]
fn default_data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
        .join("rymi")
}

/// Milliseconds since the Unix epoch.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The file a headless run records outside opens in, if any.
pub fn opens_log() -> Option<PathBuf> {
    std::env::var_os(OPENS_ENV).filter(|v| !v.is_empty()).map(PathBuf::from)
}

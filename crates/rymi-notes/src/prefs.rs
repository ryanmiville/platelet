//! What the app and the CLI share besides the notes: the note showing and the appearance, in
//! `<data>/prefs.json`. The app writes it on change; a CLI command run with the app closed reads
//! it (so `rymi read` with no note means the one you were last looking at).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::NoteId;

/// Light, dark, or whatever the system shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn word(self) -> &'static str {
        match self {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        }
    }

    pub fn parse(w: &str) -> Option<Appearance> {
        [Appearance::System, Appearance::Light, Appearance::Dark].into_iter().find(|a| a.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The note the window shows.
    pub active: Option<NoteId>,
    pub appearance: Appearance,
    /// The global hotkey that shows and hides the window, in Rune's accelerator syntax
    /// (`cmd+alt+n`: ⌥⌘N on macOS, Super+Alt+N elsewhere). Read at launch.
    pub hotkey: String,
}

/// The hotkey a first run gets.
pub const DEFAULT_HOTKEY: &str = "cmd+alt+n";

impl Default for Prefs {
    fn default() -> Self {
        Prefs { active: None, appearance: Appearance::System, hotkey: DEFAULT_HOTKEY.to_owned() }
    }
}

impl Prefs {
    pub fn path(data: &Path) -> PathBuf {
        data.join("prefs.json")
    }

    /// The saved prefs, or the defaults when there are none (or they don't parse).
    pub fn load(data: &Path) -> Prefs {
        std::fs::read(Self::path(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, data: &Path) -> Result<(), String> {
        std::fs::create_dir_all(data).map_err(|e| format!("can't create {}: {e}", data.display()))?;
        let tmp = data.join(".prefs.json.tmp");
        let body = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, body).map_err(|e| format!("can't write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, Self::path(data)).map_err(|e| format!("can't save prefs: {e}"))
    }
}

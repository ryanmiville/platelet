//! What the app and the CLI share besides the notes: the note showing and the settings
//! (appearance, text size, hotkey, notes folder), in `<data>/prefs.json`. The app writes it on
//! change; a CLI command run with the app closed reads and writes it too (so `rymi read` with no
//! note means the one you were last looking at, and `rymi set` works whether rymi runs or not).
//! Every setting changes through [`Prefs::apply`], whoever asks: the Settings window, `rymi set`.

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

/// How large notes are drawn: the rendered Markdown and the editor scale together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextSize {
    Small,
    #[default]
    Default,
    Large,
    XLarge,
}

impl TextSize {
    pub const ALL: [TextSize; 4] = [TextSize::Small, TextSize::Default, TextSize::Large, TextSize::XLarge];

    pub fn word(self) -> &'static str {
        match self {
            TextSize::Small => "small",
            TextSize::Default => "default",
            TextSize::Large => "large",
            TextSize::XLarge => "x-large",
        }
    }

    /// Its name in the Settings window.
    pub fn label(self) -> &'static str {
        match self {
            TextSize::Small => "Small",
            TextSize::Default => "Default",
            TextSize::Large => "Large",
            TextSize::XLarge => "Extra Large",
        }
    }

    pub fn parse(w: &str) -> Option<TextSize> {
        Self::ALL.into_iter().find(|t| t.word() == w)
    }

    /// The factor on the note's type sizes (body 15 pt at the default).
    pub fn scale(self) -> f32 {
        match self {
            TextSize::Small => 13.0 / 15.0,
            TextSize::Default => 1.0,
            TextSize::Large => 17.0 / 15.0,
            TextSize::XLarge => 19.0 / 15.0,
        }
    }
}

/// One setting changed: what the Settings window and `rymi set` send.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "kebab-case")]
pub enum Setting {
    /// The global hotkey, in Rune's accelerator syntax (`cmd+alt+n`).
    Hotkey(String),
    /// The shortcut that deletes a note, in the window: same syntax.
    DeleteHotkey(String),
    Theme(Appearance),
    TextSize(TextSize),
    /// Whether the status line shows line:column and the word count.
    Counts(bool),
    /// The notes folder (absolute), or `None` for the default (`<data>/notes`).
    NotesFolder(Option<PathBuf>),
}

impl Setting {
    /// The setting's name, as `rymi set` spells it.
    pub fn key(&self) -> &'static str {
        match self {
            Setting::Hotkey(_) => "hotkey",
            Setting::DeleteHotkey(_) => "delete-hotkey",
            Setting::Theme(_) => "theme",
            Setting::TextSize(_) => "text-size",
            Setting::Counts(_) => "counts",
            Setting::NotesFolder(_) => "notes-folder",
        }
    }
}

/// Every setting's name, for `rymi set`'s help and errors.
pub const SETTING_KEYS: [&str; 6] = ["hotkey", "delete-hotkey", "theme", "text-size", "counts", "notes-folder"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The note the window shows.
    pub active: Option<NoteId>,
    pub appearance: Appearance,
    /// The global hotkey that shows and hides the window, in Rune's accelerator syntax
    /// (`cmd+alt+n`: ⌥⌘N on macOS, Super+Alt+N elsewhere). Read at launch.
    pub hotkey: String,
    /// The shortcut that deletes the open note (or the one picked in the switcher), after asking.
    pub delete_hotkey: String,
    pub text_size: TextSize,
    /// Whether the status line shows line:column and the word count beside the Vim mode.
    pub counts: bool,
    /// Where the notes are, when not the default `<data>/notes` (`RYMI_NOTES_DIR` still wins).
    pub notes_folder: Option<PathBuf>,
    /// Markdown files opened from outside the notes folder, most recent first (⌘P's Recent Files).
    pub recent_files: Vec<NoteId>,
}

/// How many outside Markdown files ⌘P remembers.
const RECENT_FILES: usize = 12;

/// The hotkey a first run gets.
pub const DEFAULT_HOTKEY: &str = "cmd+alt+n";
/// ⇧⌘⌫: ⌘⌫ alone clears typed text. Off macOS the window's ⌘ is Ctrl.
pub const DEFAULT_DELETE_HOTKEY: &str = if cfg!(target_os = "macos") { "cmd+shift+backspace" } else { "ctrl+shift+backspace" };

/// The window's built-in chords, which another shortcut can't take.
const BUILT_IN: [&str; 5] = ["n", "p", "k", "w", ","];

/// A chord as prefs keep it. Only its shape is checked: modifiers and a key.
fn chord(typed: &str) -> Result<String, String> {
    let chord = typed.trim().to_lowercase().replace(' ', "");
    let parts: Vec<&str> = chord.split('+').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!("“{chord}” isn't a hotkey: modifiers and a key, like cmd+alt+n"));
    }
    Ok(chord)
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { active: None, appearance: Appearance::System, hotkey: DEFAULT_HOTKEY.to_owned(), delete_hotkey: DEFAULT_DELETE_HOTKEY.to_owned(), text_size: TextSize::Default, counts: true, notes_folder: None, recent_files: Vec::new() }
    }
}

impl Prefs {
    /// Shows `id`; a Markdown file outside the notes folder goes to the top of the recent files.
    pub fn show(&mut self, id: &str) {
        self.active = Some(id.to_owned());
        if crate::store::is_file_id(id) {
            self.recent_files.retain(|f| f != id);
            self.recent_files.insert(0, id.to_owned());
            self.recent_files.truncate(RECENT_FILES);
        }
    }

    /// Changes one setting; the words say what it is now. Only the shape is checked here (no
    /// Rune): the app says when the OS refuses a hotkey.
    pub fn apply(&mut self, setting: Setting) -> Result<String, String> {
        match setting {
            Setting::Hotkey(typed) => {
                self.hotkey = chord(&typed)?;
                Ok(format!("hotkey: {}", self.hotkey))
            }
            Setting::DeleteHotkey(typed) => {
                let chord = chord(&typed)?;
                let main = if cfg!(target_os = "macos") { ["cmd+", "super+"] } else { ["ctrl+", "control+"] };
                if main.iter().filter_map(|m| chord.strip_prefix(m)).any(|key| BUILT_IN.contains(&key.replace("comma", ",").as_str())) {
                    return Err(format!("{chord} already does something else in rymi"));
                }
                self.delete_hotkey = chord;
                Ok(format!("delete hotkey: {}", self.delete_hotkey))
            }
            Setting::Theme(a) => {
                self.appearance = a;
                Ok(format!("theme: {}", a.word()))
            }
            Setting::TextSize(t) => {
                self.text_size = t;
                Ok(format!("text size: {}", t.word()))
            }
            Setting::Counts(shown) => {
                self.counts = shown;
                Ok(format!("counts: {}", if shown { "on" } else { "off" }))
            }
            Setting::NotesFolder(None) => {
                self.notes_folder = None;
                // The note showing was in the old folder.
                self.active = None;
                Ok("notes folder: the default".into())
            }
            Setting::NotesFolder(Some(dir)) => {
                if !dir.is_absolute() {
                    return Err(format!("{} isn't an absolute path", dir.display()));
                }
                std::fs::create_dir_all(&dir).map_err(|e| format!("can't use {}: {e}", dir.display()))?;
                let words = format!("notes folder: {}", dir.display());
                if self.notes_folder.as_deref() != Some(dir.as_path()) {
                    self.active = None;
                }
                self.notes_folder = Some(dir);
                Ok(words)
            }
        }
    }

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

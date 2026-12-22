//! The Settings window (⌘,), after Rycast's (`ryanmiville/rycast` `features/settings/`): a
//! floating sidebar of pages (General, Appearance) and pages of inset cards. General holds the
//! hotkey that shows rymi (recorded by pressing it) and the notes folder; Appearance the theme
//! and the note's text size, with a preview.
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]). Every change is a
//! [`Setting`] the app applies with the same function `rymi set` uses ([`SettingsHost::change`]),
//! so the window and the CLI can't drift apart.

#![forbid(unsafe_code)]

mod view;

use std::path::Path;

use rune::{Key, KeyEvent, PhysicalKeyCode, Shortcut, Tx};
use rymi_notes::{Prefs, Setting};
use rymi_ui::Palette;

pub use view::view;

/// The pages, in sidebar order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    General,
    Appearance,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::General, Tab::Appearance];

    pub fn title(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Appearance => "Appearance",
        }
    }

    pub fn icon(self) -> &'static rune::Icon {
        match self {
            Tab::General => rymi_ui::icons::GEAR,
            Tab::Appearance => rymi_ui::icons::APPEARANCE,
        }
    }

    pub fn tint(self, p: &Palette) -> rune::Color {
        match self {
            Tab::General => p.secondary_text.alpha(1.0),
            Tab::Appearance => p.purple,
        }
    }
}

/// Where Settings draws: its own window, or (for `--snap --scene settings`) inside the notes
/// window, since a headless run shows one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Window,
    InPanel,
}

/// The shortcuts General records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chord {
    /// Shows and hides rymi, from any app.
    Summon,
    /// Deletes a note, in the notes window.
    Delete,
}

impl Chord {
    /// The setting that changes it.
    pub fn setting(self, chord: String) -> Setting {
        match self {
            Chord::Summon => Setting::Hotkey(chord),
            Chord::Delete => Setting::DeleteHotkey(chord),
        }
    }
}

/// The shortcut fields: showing their chords, or one listening for a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Recorder {
    #[default]
    Idle,
    Recording(Chord),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Closed,
    Open { surface: Surface, tab: Tab, recorder: Recorder },
}

pub enum Event {
    /// ⌘, or `rymi settings`: opens Settings (or brings it forward) on `tab`, else where it was.
    Open { tab: Option<Tab>, surface: Surface },
    /// The window closed.
    Closed,
    Go(Tab),
    /// A shortcut field was pressed: listen for its chord.
    Record(Chord),
    /// A chord was pressed while listening.
    Pressed(String),
    /// Esc while listening, or the field pressed again.
    StopRecording,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    OpenWindow,
    FocusWindow,
    Set(Setting),
}

/// The one transition function.
pub fn step(phase: &mut Phase, ev: Event) -> Vec<Effect> {
    let (next, fx) = match (*phase, ev) {
        (Phase::Closed, Event::Open { tab, surface }) => {
            let fx = if surface == Surface::Window { vec![Effect::OpenWindow] } else { vec![] };
            (Phase::Open { surface, tab: tab.unwrap_or_default(), recorder: Recorder::Idle }, fx)
        }
        (Phase::Open { surface, tab: old, .. }, Event::Open { tab, .. }) => {
            let fx = if surface == Surface::Window { vec![Effect::FocusWindow] } else { vec![] };
            (Phase::Open { surface, tab: tab.unwrap_or(old), recorder: Recorder::Idle }, fx)
        }
        (Phase::Open { .. }, Event::Closed) => (Phase::Closed, vec![]),
        (Phase::Open { surface, .. }, Event::Go(tab)) => (Phase::Open { surface, tab, recorder: Recorder::Idle }, vec![]),
        (Phase::Open { surface, tab, recorder: Recorder::Idle }, Event::Record(which)) => (Phase::Open { surface, tab, recorder: Recorder::Recording(which) }, vec![]),
        (Phase::Open { surface, tab, recorder: Recorder::Recording(which) }, Event::Pressed(chord)) => (Phase::Open { surface, tab, recorder: Recorder::Idle }, vec![Effect::Set(which.setting(chord))]),
        (Phase::Open { surface, tab, .. }, Event::StopRecording | Event::Record(_)) => (Phase::Open { surface, tab, recorder: Recorder::Idle }, vec![]),
        (p, _) => (p, vec![]),
    };
    *phase = next;
    fx
}

/// What Settings needs from the app. The app runs [`step`]'s effects in
/// [`SettingsHost::send_settings`].
pub trait SettingsHost {
    fn settings(&self) -> &Phase;
    /// The colours to draw with, for the system's light or dark appearance.
    fn palette(&self, system_dark: bool) -> Palette;
    fn prefs(&self) -> &Prefs;
    /// The notes folder in use.
    fn notes_folder(&self) -> &Path;
    fn data_folder(&self) -> &Path;
    /// Whether `RYMI_NOTES_DIR` picks the notes folder (Settings can't change it then).
    fn notes_folder_from_env(&self) -> bool;
    /// A path as a row's subtitle shows it (`~/Notes`).
    fn display_path(&self, path: &Path) -> String;
    /// Why the OS refused the hotkey, when it did.
    fn hotkey_refused(&self) -> Option<&str>;
    fn send_settings(&mut self, ev: Event, tx: &mut Tx);
    /// Changes a setting, as `rymi set` does; an error shows on the page.
    fn change(&mut self, setting: Setting, tx: &mut Tx);
    /// The last change's error, if it failed.
    fn settings_error(&self) -> Option<&str>;
    /// Opens a folder in the file manager.
    fn show_folder(&mut self, path: &Path, tx: &mut Tx);
    /// Asks for a new notes folder (the system's folder picker), then changes it.
    fn pick_notes_folder(&mut self, tx: &mut Tx);
}

/// The Settings window's keys, before anything focused: a chord for the shortcut being recorded,
/// and ⌘W to close. `physical` is where the key sits (`Tx::physical_key`).
pub fn on_key<H: SettingsHost>(h: &mut H, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let recording = matches!(h.settings(), Phase::Open { recorder: Recorder::Recording(_), .. });
    if !recording {
        if ev.is_command('w') && !ev.mods.shift && !ev.mods.alt {
            tx.close_window();
            return true;
        }
        return false;
    }
    if ev.key == Key::Escape && !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl {
        h.send_settings(Event::StopRecording, tx);
        return true;
    }
    if let Some(chord) = chord_from(ev, tx.physical_key()) {
        h.send_settings(Event::Pressed(chord), tx);
    }
    // Every key goes to the recorder while it listens.
    true
}

/// The chord a key press spells, if it can be a global hotkey. Built from the physical key
/// (Shift changes the character: ⌘⇧1 arrives as `!`), as Rycast's recorder does
/// (`features/settings/src/lib.rs` `chord_from`). `None` for a bare modifier or a key without
/// ⌘, ⌃ or ⌥.
pub fn chord_from(ev: &KeyEvent, physical: Option<PhysicalKeyCode>) -> Option<String> {
    let shortcut = match physical {
        Some(code) => Shortcut::from_physical_key(code, ev.mods).ok()?,
        // A synthetic key (a headless script's) has no code: spell it from the logical key.
        None => chord_of(ev)?.parse::<Shortcut>().ok()?,
    };
    shortcut.require_modifier().ok()?;
    Some(shortcut.to_string().to_lowercase())
}

fn chord_of(ev: &KeyEvent) -> Option<String> {
    let key = match &ev.key {
        Key::Text(t) if t == " " => "space".to_owned(),
        Key::Text(t) => t.to_lowercase(),
        Key::Command(' ') => "space".to_owned(),
        Key::Command(c) => c.to_lowercase().to_string(),
        Key::Backspace => "backspace".to_owned(),
        Key::Delete => "delete".to_owned(),
        Key::Function(n) => format!("f{n}"),
        _ => return None,
    };
    let m = ev.mods;
    let mac = cfg!(target_os = "macos");
    let mut parts = Vec::new();
    // Off macOS `cmd` is Ctrl.
    if m.ctrl || (m.cmd && !mac && !m.logo) {
        parts.push("ctrl");
    }
    if m.alt {
        parts.push("alt");
    }
    if m.shift {
        parts.push("shift");
    }
    if m.logo || (m.cmd && mac) {
        parts.push("cmd");
    }
    parts.push(&key);
    Some(parts.join("+"))
}

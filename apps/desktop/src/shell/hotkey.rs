//! The global hotkey that shows and hides the window (`hotkey` in prefs, default ⌥⌘N),
//! registered at runtime so Settings and `rymi set hotkey` can change it while rymi runs. After
//! Rycast's `shell/hotkeys.rs` (`Registration`). An explicit state machine: a change makes it
//! [`Hotkey::Pending`], and the frame clock registers it once the window's handle exists.

use rune::{Shortcut, ShortcutId};

use crate::App;
use crate::shell::{WindowEvent, window};

#[derive(Debug)]
pub enum Hotkey {
    /// To register: at launch, or after a change (`stale` is the registration it replaces).
    Pending { stale: Option<ShortcutId> },
    Live(ShortcutId),
    /// The OS (or the accelerator's syntax) refused it, and why.
    Refused(String),
}

impl Default for Hotkey {
    fn default() -> Self {
        Hotkey::Pending { stale: None }
    }
}

/// The hotkey in prefs changed: register it again.
pub fn changed(s: &mut App) {
    let stale = match std::mem::take(&mut s.shell.hotkey) {
        Hotkey::Live(id) => Some(id),
        Hotkey::Pending { stale } => stale,
        Hotkey::Refused(_) => None,
    };
    s.shell.hotkey = Hotkey::Pending { stale };
}

/// Why the hotkey isn't working, if it isn't.
pub fn refused(s: &App) -> Option<&str> {
    match &s.shell.hotkey {
        Hotkey::Refused(why) => Some(why),
        _ => None,
    }
}

/// On the frame clock: registers a pending hotkey once the window's handle exists (never in a
/// headless run). Returns whether anything changed.
pub fn poll(s: &mut App) -> bool {
    let Some(me) = s.me.clone() else { return false };
    let Hotkey::Pending { stale } = &mut s.shell.hotkey else { return false };
    if let Some(id) = stale.take() {
        me.unregister_shortcut(id).ok();
    }
    let chord = s.core.prefs.hotkey.clone();
    let result = chord.parse::<Shortcut>().and_then(|sc| me.register_shortcut_named(sc, "rymi.toggle", "Show or hide rymi", |s: &mut App, tx| window(s, WindowEvent::Toggle, tx)));
    s.shell.hotkey = match result {
        Ok(id) => Hotkey::Live(id),
        Err(e) => {
            eprintln!("rymi: can't use {chord} as the hotkey: {e}");
            Hotkey::Refused(e.to_string())
        }
    };
    true
}

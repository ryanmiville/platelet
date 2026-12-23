//! Settings while rymi runs: every change (the Settings window, `rymi set`, `rymi theme`) goes
//! through `rymi-control`'s `exec::set` on the shared prefs, the code the CLI runs with the app
//! closed, then the window follows: the hotkey registers again, a new notes folder opens.

use rune::{Shortcut, Tx};
use rymi_control::proto::Config;
use rymi_control::{ErrorCode, Reply, exec};
use rymi_notes::{Setting, Store};

use crate::App;

/// Changes one setting and follows it.
pub fn set(s: &mut App, setting: Setting, tx: &mut Tx) -> Reply {
    // What's typed is on disk before the folder can change under it.
    crate::surfaces::editor::send(s, rymi_feature_editor::Event::Typed, Some(tx));
    // Only the app can check that a key exists (`rymi-notes` has no Rune).
    if let Setting::DeleteHotkey(chord) = &setting
        && let Err(e) = chord.parse::<Shortcut>().and_then(|c| c.require_modifier())
    {
        return Reply::error(ErrorCode::Invalid, e.to_string());
    }
    let mut prefs = s.core.prefs.clone();
    let reply = exec::set(&mut prefs, setting);
    if reply.is_error() {
        return reply;
    }
    let (hotkey, folder) = (prefs.hotkey != s.core.prefs.hotkey, prefs.notes_folder != s.core.prefs.notes_folder);
    s.core.set_prefs(prefs);
    if hotkey {
        crate::shell::hotkey::changed(s);
    }
    if folder {
        s.core.paths = s.core.paths.clone().with_notes_folder(s.core.prefs.notes_folder.as_deref());
        s.core.store = Store::open(&s.core.paths.notes);
        crate::shell::notes::refresh(s, Some(tx));
    }
    reply
}

/// Every setting's value, and whether the hotkey works.
pub fn config(s: &App) -> Config {
    exec::config(&s.core.store, &s.core.prefs, crate::shell::hotkey::refused(s).map(str::to_owned))
}

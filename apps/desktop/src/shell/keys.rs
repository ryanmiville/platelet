//! The window's keys. Chords (⌘N, ⌘P, ⌘W, ⌘,) are heard before anything focused, so the Vim
//! editor never sees them, and so is ↵ on a task or a link in Normal mode (check it, open it, as
//! a click does in Obsidian). Esc hides the window when nothing focused takes it (no note open).
//! After Tinycast's note window (⌘N, ⌘P, ⌘W) and Raycast Notes.

use rune::{Key, KeyEvent, Tx};
use rymi_feature_editor::Event;

use crate::App;
use crate::shell::{WindowEvent, notes, window};
use crate::surfaces::{editor, switcher};

/// Window-wide chords, before focus. True takes the key.
pub fn capture(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(ev.key, Key::Enter) && !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.shift && !s.switcher.is_open() && s.editor.target().is_some() {
        editor::send(s, Event::Activate, Some(tx));
        return true;
    }
    let Key::Command(c) = &ev.key else { return false };
    if !ev.mods.cmd || ev.mods.alt {
        return false;
    }
    match c.to_ascii_lowercase() {
        'n' => notes::new_note(s, tx),
        'p' if s.switcher.is_open() => switcher::send(s, rymi_feature_switcher::Event::Close, tx),
        'p' => switcher::send(s, rymi_feature_switcher::Event::Open { query: String::new() }, tx),
        // ⌘, opens an app's settings on macOS (Rycast's `surfaces/settings.rs`).
        ',' => crate::surfaces::settings::open(s, None, tx),
        // Off macOS ⌘ is Ctrl, and Ctrl-W deletes a word in Vim's Insert mode: there it's Vim's.
        'w' if cfg!(target_os = "macos") || !s.editor.field.mode().is_typing() => window(s, WindowEvent::Hide, tx),
        _ => return false,
    }
    true
}

/// Keys nothing focused took.
pub fn unhandled(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.switcher.is_open() {
        return false;
    }
    match &ev.key {
        Key::Escape => window(s, WindowEvent::Hide, tx),
        _ => return false,
    }
    true
}

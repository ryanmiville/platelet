//! Note operations every surface shares (keys, buttons, the switcher and `rymi <command>` all
//! call these): showing a note, starting one, and following what a command changed on disk.
//! The notes themselves are `rymi-notes`' (`Store`); this only keeps the window in step.

use rune::Tx;
use rymi_control::exec;
use rymi_control::{Command, Reply};
use rymi_feature_editor::Event;
use rymi_notes::Prefs;

use crate::App;
use crate::surfaces::editor;

/// What the first run shows: a tour of everything a note can hold and how to drive rymi. A new
/// kind of rendering or a new key belongs in it.
const WELCOME: &str = include_str!("welcome.md");
/// The picture [`WELCOME`] shows, saved as `attachments/welcome.svg`.
const WELCOME_PICTURE: &[u8] = include_bytes!("welcome.svg");

/// At launch: the note last shown, else the most recent. The very first run (no notes folder
/// yet) starts with a welcome note.
pub fn start(s: &mut App) {
    if !s.core.store.dir().exists() {
        // The picture first: the note is drawn as soon as it exists.
        if let Err(e) = s.core.store.attach("welcome.svg", WELCOME_PICTURE) {
            eprintln!("rymi: {e}");
        }
        match s.core.store.create(Some("Welcome to rymi"), WELCOME) {
            Ok(id) => {
                let mut p = s.core.prefs.clone();
                p.active = Some(id);
                s.core.set_prefs(p);
            }
            Err(e) => eprintln!("rymi: {e}"),
        }
    }
    refresh(s, None);
}

/// Brings the window up to the folder: the active note (or the most recent, if it's gone) and
/// its text, keeping what the editor shows when nothing changed.
pub fn refresh(s: &mut App, tx: Option<&mut Tx>) {
    let store = &s.core.store;
    let active = s.core.prefs.active.clone().filter(|id| store.exists(id)).or_else(|| store.list().ok().and_then(|l| l.into_iter().next()).map(|n| n.id));
    if active != s.core.prefs.active {
        let mut p = s.core.prefs.clone();
        p.active = active.clone();
        s.core.set_prefs(p);
    }
    let Some(id) = active else {
        if s.editor.doc().is_some() {
            editor::send(s, Event::Clear, tx);
        }
        return;
    };
    let text = match s.core.store.read(&id) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("rymi: {e}");
            return;
        }
    };
    let same = s.editor.doc().is_some_and(|d| d.id == id && d.saved == text);
    // The open note's file was renamed: keep the cursor and the undo history.
    let renamed = s.editor.doc().is_some_and(|d| d.id != id && d.saved == text && !s.core.store.exists(&d.id));
    if renamed {
        editor::send(s, Event::Renamed { id }, tx);
    } else if !same {
        editor::send(s, Event::Load { id, text }, tx);
    }
}

/// Shows the note `id`.
pub fn open(s: &mut App, id: &str, tx: &mut Tx) {
    let mut p = s.core.prefs.clone();
    p.active = Some(id.to_owned());
    s.core.set_prefs(p);
    refresh(s, Some(tx));
}

/// Runs a notes command through `rymi-control`'s `exec` (the same code the CLI runs with the app
/// closed), then follows what it changed.
pub fn exec(s: &mut App, command: &Command, tx: &mut Tx) -> Reply {
    // What's typed is on disk before anything reads it.
    editor::send(s, Event::Typed, Some(tx));
    let mut prefs: Prefs = s.core.prefs.clone();
    let reply = exec::answer(&s.core.store, &mut prefs, command).unwrap_or_else(|| Reply::error(rymi_control::ErrorCode::Invalid, "not a notes command"));
    s.core.set_prefs(prefs);
    refresh(s, Some(tx));
    reply
}

/// ⌘N: a new, empty note, in the editor in Insert mode. The switcher and
/// the palette close, so typing goes to it.
pub fn new_note(s: &mut App, tx: &mut Tx) {
    crate::surfaces::switcher::send(s, rymi_feature_switcher::Event::Close, tx);
    crate::surfaces::palette::send(s, rymi_feature_palette::Event::Close, tx);
    let reply = exec(s, &Command::New { title: None, text: String::new() }, tx);
    if reply.is_error() {
        eprintln!("rymi: {reply:?}");
        return;
    }
    editor::send(s, Event::Insert, Some(tx));
}

/// The delete shortcut, and the palette's Delete Note…: asks to delete the note picked in the
/// switcher while it's open, else the open note.
pub fn ask_delete(s: &mut App, tx: &mut Tx) {
    if s.switcher.is_open() {
        return crate::surfaces::switcher::send(s, rymi_feature_switcher::Event::Delete, tx);
    }
    crate::surfaces::palette::send(s, rymi_feature_palette::Event::Close, tx);
    let Some((id, title)) = s.editor.doc().map(|d| (d.id.clone(), d.title.clone())) else { return };
    crate::surfaces::confirm::send(s, rymi_feature_confirm::Event::Ask { id, title }, tx);
}

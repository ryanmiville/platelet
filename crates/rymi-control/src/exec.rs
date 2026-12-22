//! Answers the commands about the notes themselves, with `rymi-notes`: the CLI calls this
//! directly when the app is closed, and the running app calls it for the same commands before
//! it redraws, so a note changes the same way whoever asks. The commands about the window
//! ([`Command::needs_app`]) are the app's alone.
//!
//! `prefs.active` is the note the window shows: [`answer`] moves it as a command needs (a new
//! note shows, a renamed one keeps showing, a deleted one gives way to the next), and the app
//! follows it.

use rymi_notes::{NoteId, Prefs, Setting, Store, edit};

use crate::proto::{Command, Config, ErrorCode, Keymap, Mapping, Reply};

/// The answer to `command`, or `None` for a command only the app can answer.
pub fn answer(store: &Store, prefs: &mut Prefs, command: &Command) -> Option<Reply> {
    let active = prefs.active.clone();
    let active = active.as_deref();
    Some(match command {
        Command::List => match store.list() {
            Ok(notes) => Reply::Notes { notes },
            Err(e) => e.into(),
        },
        Command::Search { query } => match store.search(query) {
            Ok(notes) => Reply::Notes { notes },
            Err(e) => e.into(),
        },
        Command::Read { note } => with_note(store, active, note.as_deref(), |id| {
            let text = store.read(id)?;
            Ok(Reply::Note { id: id.to_owned(), title: rymi_notes::title::display(id, &text), text })
        }),
        Command::New { title, text } => match store.create(title.as_deref(), text) {
            Ok(id) => {
                let reply = Reply::ok(format!("created {id}"));
                prefs.active = Some(id);
                reply
            }
            Err(e) => e.into(),
        },
        Command::Write { note, text } => with_note(store, active, note.as_deref(), |id| {
            store.write(id, text)?;
            Ok(Reply::ok(format!("wrote {id}")))
        }),
        Command::Append { note, text } => with_note(store, active, note.as_deref(), |id| {
            let mut body = store.read(id)?;
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            body.push_str(text);
            if !body.ends_with('\n') {
                body.push('\n');
            }
            store.write(id, &body)?;
            Ok(Reply::ok(format!("appended to {id}")))
        }),
        Command::Attach { note, path } => with_note(store, active, note.as_deref(), |id| {
            let rel = store.attach_file(std::path::Path::new(path))?;
            let mut body = store.read(id)?;
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            body.push_str(&rymi_notes::attach::line(&rel));
            body.push('\n');
            store.write(id, &body)?;
            Ok(Reply::ok(format!("attached {rel} to {id}")))
        }),
        Command::Rename { note, title } => {
            let mut renamed = None;
            let reply = with_note(store, active, note.as_deref(), |id| {
                let new = store.rename(id, title)?;
                if active == Some(id) {
                    renamed = Some(new.clone());
                }
                Ok(Reply::ok(format!("renamed {id} to {new}")))
            });
            if renamed.is_some() {
                prefs.active = renamed;
            }
            reply
        }
        Command::Delete { note } => {
            let mut next: Option<Option<NoteId>> = None;
            let reply = with_note(store, active, note.as_deref(), |id| {
                store.trash(id)?;
                if active == Some(id) {
                    next = Some(store.list()?.into_iter().next().map(|n| n.id));
                }
                Ok(Reply::ok(format!("moved {id} to the trash")))
            });
            if let Some(next) = next {
                prefs.active = next;
            }
            reply
        }
        Command::Tasks { note } => with_note(store, active, note.as_deref(), |id| Ok(Reply::Tasks { id: id.to_owned(), tasks: edit::tasks(&store.read(id)?) })),
        Command::Task { note, number } => with_note(store, active, note.as_deref(), |id| {
            let mut text = store.read(id)?;
            match edit::toggle_task(&mut text, *number) {
                Some(done) => {
                    store.write(id, &text)?;
                    Ok(Reply::ok(format!("task {number} {}", if done { "checked" } else { "unchecked" })))
                }
                None => Ok(Reply::error(ErrorCode::NotFound, format!("{id} has no task {number}"))),
            }
        }),
        Command::Theme { appearance } => set(prefs, Setting::Theme(*appearance)),
        Command::Set { setting } => set(prefs, setting.clone()),
        Command::Config => Reply::Config(config(store, prefs, None)),
        Command::Keymap => Reply::Keymap(keymap()),
        _ => return None,
    })
}

/// The user's Vim mappings, read from the file rune-vim shares between apps.
fn keymap() -> Keymap {
    let shared = rune_vim::read_shared();
    // A space shows as the user writes it.
    let written = |keys: &[rune_vim::Key]| rune_vim::notation(keys).replace(' ', "<Space>");
    let mapping = |m: &rune_vim::Mapping| Mapping {
        keys: written(&m.from),
        does: if m.to.is_empty() { "<Nop>".to_owned() } else { written(&m.to) },
        modes: m.modes.to_string(),
    };
    Keymap {
        file: shared.path.map(|p| p.display().to_string()).unwrap_or_default(),
        exists: shared.exists,
        mappings: shared.keymap.mappings().iter().map(mapping).collect(),
        problems: shared.problems.iter().map(ToString::to_string).collect(),
    }
}

/// Changes one setting in `prefs` (the caller saves them, and the app follows the change).
pub fn set(prefs: &mut Prefs, setting: Setting) -> Reply {
    match prefs.apply(setting) {
        Ok(words) => Reply::ok(words),
        Err(e) => Reply::error(ErrorCode::Invalid, e),
    }
}

/// Every setting's value; `hotkey_refused` is the running app's word on the hotkey.
pub fn config(store: &Store, prefs: &Prefs, hotkey_refused: Option<String>) -> Config {
    Config {
        hotkey: prefs.hotkey.clone(),
        hotkey_refused,
        delete_hotkey: prefs.delete_hotkey.clone(),
        theme: prefs.appearance,
        text_size: prefs.text_size,
        notes_folder: store.dir().display().to_string(),
        notes_folder_default: prefs.notes_folder.is_none(),
    }
}

/// Runs `f` on the note `query` names (the active note for `None`).
fn with_note(store: &Store, active: Option<&str>, query: Option<&str>, f: impl FnOnce(&str) -> Result<Reply, rymi_notes::StoreError>) -> Reply {
    let id = match query {
        Some(q) => match store.resolve(q) {
            Ok(id) => id,
            Err(e) => return e.into(),
        },
        None => match active.filter(|id| store.exists(id)) {
            Some(id) => id.to_owned(),
            None => return Reply::error(ErrorCode::NotFound, "no note is open: name one (`rymi list` shows them)"),
        },
    };
    f(&id).unwrap_or_else(Reply::from)
}

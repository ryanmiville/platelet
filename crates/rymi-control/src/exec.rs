//! Answers the commands about the notes themselves, with `rymi-notes`: the CLI calls this
//! directly when the app is closed, and the running app calls it for the same commands before
//! it redraws, so a note changes the same way whoever asks. The commands about the window
//! ([`Command::needs_app`]) are the app's alone.
//!
//! `prefs.active` is the note the window shows: [`answer`] moves it as a command needs (a new
//! note shows, a renamed one keeps showing, a deleted one gives way to the next), and the app
//! follows it.

use rymi_notes::authors::Authors;
use rymi_notes::journal::Journal;
use rymi_notes::merge::{self, Splice};
use rymi_notes::{NoteId, Prefs, Setting, Store, edit};

use crate::proto::{Command, Config, ErrorCode, Keymap, Mapping, NoteChanges, Reply};

/// The note open in the window, as typed: the running app reads and edits it here, so a command
/// sees what the person typed even before it is saved, and an edit lands in the editor as an
/// edit (the cursor stays where it was) instead of a new text.
pub trait Live {
    /// The text of note `id`, when it is the one open.
    fn text(&self, id: &str) -> Option<String>;
    /// Makes `splices` (on [`Live::text`]) to the open note `id`, by `by`.
    fn apply(&mut self, id: &str, splices: Vec<Splice>, by: Option<&str>);
}

/// No note open: the CLI with the app closed.
pub struct Closed;

impl Live for Closed {
    fn text(&self, _: &str) -> Option<String> {
        None
    }
    fn apply(&mut self, _: &str, _: Vec<Splice>, _: Option<&str>) {}
}

/// What a command runs against: the notes, the journal beside them, the open note, and who sent it.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub journal: &'a Journal,
    pub live: &'a mut dyn Live,
    /// The agent sending the command; `None` is the person.
    pub by: Option<&'a str>,
}

impl Ctx<'_> {
    /// Note `id`'s text as it is now: as typed when it is open.
    fn text(&self, id: &str) -> Result<String, rymi_notes::StoreError> {
        match self.live.text(id) {
            Some(t) => Ok(t),
            None => self.store.read(id),
        }
    }

    /// Changes note `id` by the splices `f` makes of its text now, in the editor when it is
    /// open, else in its file (keeping its line authors). The reply names its new version.
    fn change(&mut self, id: &str, f: impl FnOnce(&str) -> Result<Vec<Splice>, Reply>, done: &str) -> Result<Reply, Reply> {
        let now = self.text(id)?;
        let splices = f(&now)?;
        let next = merge::apply(&now, &splices);
        if !splices.is_empty() {
            if self.live.text(id).is_some() {
                self.live.apply(id, splices, self.by);
            } else {
                self.store.write(id, &next)?;
                let mut authors = self.journal.authors(id, &now);
                authors.follow(&now, &next, self.by);
                self.journal.set_authors(id, &next, &authors);
            }
            if let Some(by) = self.by {
                self.journal.agent_wrote(id, by, &next, rymi_platform::wall_ms());
            }
        }
        let version = self.journal.remember(&next);
        Ok(Reply::Wrote { id: id.to_owned(), version, message: format!("{done} {id}") })
    }
}

/// `text` at the end of `now`, on a line of its own, ending with a line break.
fn appended(now: &str, text: &str) -> Vec<Splice> {
    let mut ins = String::new();
    if !now.is_empty() && !now.ends_with('\n') {
        ins.push('\n');
    }
    ins.push_str(text);
    if !ins.ends_with('\n') {
        ins.push('\n');
    }
    vec![Splice { at: now.len(), del: 0, ins }]
}

/// The answer to `command`, or `None` for a command only the app (or the CLI) can answer.
pub fn answer(cx: &mut Ctx, prefs: &mut Prefs, command: &Command) -> Option<Reply> {
    let store = cx.store;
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
            let text = cx.text(id)?;
            let version = cx.journal.remember(&text);
            Ok(Reply::Note { id: id.to_owned(), title: rymi_notes::title::display(id, &text), text, version })
        }),
        Command::Watch { note, version } => with_note(store, active, note.as_deref(), |id| {
            let text = cx.text(id)?;
            let now = merge::version(&text);
            if version.as_deref() == Some(now.as_str()) {
                return Ok(Reply::Unchanged { id: id.to_owned(), version: now });
            }
            let version = cx.journal.remember(&text);
            Ok(Reply::Note { id: id.to_owned(), title: rymi_notes::title::display(id, &text), text, version })
        }),
        Command::New { title, text, show } => match store.create(title.as_deref(), text) {
            Ok(id) => {
                if let Some(by) = cx.by {
                    cx.journal.set_authors(&id, text, &Authors::all(text, Some(by)));
                    cx.journal.agent_wrote(&id, by, text, rymi_platform::wall_ms());
                }
                let version = cx.journal.remember(text);
                let reply = Reply::Wrote { id: id.clone(), version, message: format!("created {id}") };
                if *show {
                    prefs.active = Some(id);
                }
                reply
            }
            Err(e) => e.into(),
        },
        Command::Write { note, text, base } => with_change(cx, active, note.as_deref(), "wrote", |journal, now| match base {
            None => Ok(merge::diff(now, text)),
            Some(v) => {
                let Some(base) = journal.recall(v) else {
                    return Err(Reply::error(ErrorCode::Invalid, format!("no text has version {v}: read the note again")));
                };
                merge::merge(&base, now, text).map_err(|_| Reply::error(ErrorCode::Conflict, "the note changed at the same place since you read it: read it again and redo the edit"))
            }
        }),
        Command::Edit { note, old, new } => with_change(cx, active, note.as_deref(), "edited", |_, now| {
            if old.is_empty() {
                return Err(Reply::error(ErrorCode::Invalid, "give the text to replace"));
            }
            match now.match_indices(old.as_str()).map(|(i, _)| i).collect::<Vec<_>>()[..] {
                [at] => Ok(vec![Splice { at, del: old.len(), ins: new.clone() }]),
                [] => Err(Reply::error(ErrorCode::NotFound, "the note doesn't have that text (it may have changed: read it again)")),
                ref many => Err(Reply::error(ErrorCode::Ambiguous, format!("the note has that text {} times: give more of the text around it", many.len()))),
            }
        }),
        Command::Append { note, text } => with_change(cx, active, note.as_deref(), "appended to", |_, now| Ok(appended(now, text))),
        Command::Attach { note, path } => match with_note(store, active, note.as_deref(), |id| Ok(Reply::ok(id))) {
            Reply::Ok { message: id } => match store.attach_file(&id, std::path::Path::new(path)) {
                Ok(rel) => with_change(cx, active, Some(&id), &format!("attached {rel} to"), |_, now| Ok(appended(now, &rymi_notes::attach::line(&rel)))),
                Err(e) => e.into(),
            },
            other => other,
        },
        Command::Changes { note } => changes(cx, active, note.as_deref()),
        Command::Rename { note, title } => {
            let mut renamed = None;
            let reply = with_note(store, active, note.as_deref(), |id| {
                let new = store.rename(id, title)?;
                cx.journal.renamed(id, &new);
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
        Command::Tasks { note } => with_note(store, active, note.as_deref(), |id| Ok(Reply::Tasks { id: id.to_owned(), tasks: edit::tasks(&cx.text(id)?) })),
        Command::Task { note, number } => with_change(cx, active, note.as_deref(), "changed a task in", |_, now| {
            let mut text = now.to_owned();
            match edit::toggle_task(&mut text, *number) {
                Some(_) => Ok(merge::diff(now, &text)),
                None => Err(Reply::error(ErrorCode::NotFound, format!("the note has no task {number}"))),
            }
        }),
        Command::Theme { appearance } => set(prefs, Setting::Theme(*appearance)),
        Command::Set { setting } => set(prefs, setting.clone()),
        Command::Config => Reply::Config(config(store, prefs, None)),
        Command::Keymap => Reply::Keymap(keymap()),
        Command::Agent => Reply::ok(crate::mcp::setup()),
        _ => return None,
    })
}

/// [`Ctx::change`] on the note `query` names; `f` may look texts up in the journal.
fn with_change(cx: &mut Ctx, active: Option<&str>, query: Option<&str>, done: &str, f: impl FnOnce(&Journal, &str) -> Result<Vec<Splice>, Reply>) -> Reply {
    let id = match resolve(cx.store, active, query) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let journal = cx.journal;
    cx.change(&id, |now| f(journal, now), done).unwrap_or_else(|r| r)
}

/// What was written since agents' last edits: to note `query`, or to every note one edited.
fn changes(cx: &Ctx, active: Option<&str>, query: Option<&str>) -> Reply {
    let edits = match query {
        None => cx.journal.agent_edits(),
        Some(_) => match resolve(cx.store, active, query) {
            Ok(id) => match cx.journal.agent_edit(&id) {
                Some(e) => vec![(id, e)],
                None => return Reply::error(ErrorCode::NotFound, format!("no agent has edited {id} yet")),
            },
            Err(r) => return r,
        },
    };
    let mut changes = Vec::new();
    for (id, e) in edits {
        let Ok(now) = cx.text(&id) else { continue };
        let version = merge::version(&now);
        let diff = match cx.journal.recall(&e.version) {
            Some(then) if then == now => String::new(),
            Some(then) => similar::TextDiff::from_lines(&then, &now).unified_diff().context_radius(2).header(&format!("{id} (after {})", e.agent), &format!("{id} (now)")).to_string(),
            None => "(the text the agent left is no longer kept)".to_owned(),
        };
        if query.is_none() && diff.is_empty() {
            continue;
        }
        changes.push(NoteChanges { id, agent: e.agent, at_ms: e.at_ms, version, diff });
    }
    Reply::Changes { changes }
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
        counts: prefs.counts,
        notes_folder: store.dir().display().to_string(),
        notes_folder_default: prefs.notes_folder.is_none(),
    }
}

/// The note `query` names (the active note for `None`).
fn resolve(store: &Store, active: Option<&str>, query: Option<&str>) -> Result<NoteId, Reply> {
    match query {
        Some(q) => store.resolve(q).map_err(Reply::from),
        None => match active.filter(|id| store.exists(id)) {
            Some(id) => Ok(id.to_owned()),
            None => Err(Reply::error(ErrorCode::NotFound, "no note is open: name one (`rymi list` shows them)")),
        },
    }
}

/// Runs `f` on the note `query` names (the active note for `None`).
fn with_note(store: &Store, active: Option<&str>, query: Option<&str>, f: impl FnOnce(&str) -> Result<Reply, rymi_notes::StoreError>) -> Reply {
    match resolve(store, active, query) {
        Ok(id) => f(&id).unwrap_or_else(Reply::from),
        Err(r) => r,
    }
}

//! The note in the window: rendered GitHub-flavored Markdown (Preview), or its source in a Vim
//! editor (Edit, `rune-vim`'s `VimField`), the way Raycast Notes and Tinycast's floating note
//! show one note at a time (`Tinycast/Features/Notes/UI/NoteEditorView.swift`). Tinycast renders
//! in place with the caret's line raw; rymi keeps the two apart, a preview to read and the whole
//! source to edit, which is what makes Vim's motions work on plain text.
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]): the app runs the
//! effects (saving, focus) through its [`EditorHost`].

#![forbid(unsafe_code)]

mod view;

use rune_vim::{Key, Look, Mode, VimField};
use rymi_notes::{NoteId, edit, title};
use rymi_ui::Palette;

pub use view::{body, status};

/// The note showing, as last saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub id: NoteId,
    /// What the header shows (the id, or an unnamed note's first line).
    pub title: String,
    /// The text on disk: the editor's text differing from it means a save is due.
    pub saved: String,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// No notes at all.
    Empty,
    /// The note, rendered.
    Preview(Doc),
    /// The note's source in the Vim editor.
    Edit(Doc),
}

/// Which way to show the note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Preview,
    Edit,
    Toggle,
}

pub enum Event {
    /// Show this note (keeping the current view).
    Load { id: NoteId, text: String },
    /// There is no note to show.
    Clear,
    Show(View),
    /// Vim keys from outside (`rymi keys`): typed into the editor, which opens.
    Keys(Vec<Key>),
    /// A rendered task's box was pressed: its `[` is at `offset` in the source.
    Task { offset: usize, checked: bool },
    /// Input reached the editor (the frame's poll): save what changed.
    Typed,
    /// The palette changed: the cursor and selection follow it.
    Restyle(Box<Palette>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Save { id: NoteId, text: String },
    /// Move keyboard focus to the element with this key.
    Focus(&'static str),
    /// Take focus off the editor (Preview reads keys at the window).
    Blur,
}

/// The editor's key, for focus.
pub const FIELD_KEY: &str = "editor";

pub struct Editor {
    pub phase: Phase,
    /// The buffer, its cursor, mode, registers and undo history.
    pub field: VimField,
}

impl Default for Editor {
    fn default() -> Self {
        Editor { phase: Phase::Empty, field: VimField::new("") }
    }
}

impl Editor {
    pub fn doc(&self) -> Option<&Doc> {
        match &self.phase {
            Phase::Empty => None,
            Phase::Preview(d) | Phase::Edit(d) => Some(d),
        }
    }

    pub fn editing(&self) -> bool {
        matches!(self.phase, Phase::Edit(_))
    }

    /// The text showing (what's in the buffer).
    pub fn text(&self) -> &str {
        self.field.text()
    }

    pub fn words(&self) -> usize {
        edit::word_count(self.field.text())
    }
}

/// The one transition function.
pub fn step(e: &mut Editor, ev: Event) -> Vec<Effect> {
    let phase = std::mem::replace(&mut e.phase, Phase::Empty);
    let (phase, effects) = match (phase, ev) {
        (phase, Event::Load { id, text }) => {
            let doc = Doc { title: title::display(&id, &text), id, saved: text.clone() };
            e.field.set_text(text);
            match phase {
                Phase::Edit(_) => (Phase::Edit(doc), vec![Effect::Focus(FIELD_KEY)]),
                _ => (Phase::Preview(doc), vec![Effect::Blur]),
            }
        }
        (_, Event::Clear) => {
            e.field.set_text("");
            (Phase::Empty, vec![Effect::Blur])
        }
        (Phase::Empty, Event::Show(_) | Event::Keys(_) | Event::Task { .. } | Event::Typed) => (Phase::Empty, vec![]),
        (Phase::Preview(doc), Event::Show(View::Edit | View::Toggle)) => (Phase::Edit(doc), vec![Effect::Focus(FIELD_KEY)]),
        (Phase::Edit(doc), Event::Show(View::Preview | View::Toggle)) => {
            let (doc, mut fx) = saved(e, doc);
            fx.push(Effect::Blur);
            (Phase::Preview(doc), fx)
        }
        (phase @ (Phase::Preview(_) | Phase::Edit(_)), Event::Show(_)) => (phase, vec![]),
        (Phase::Preview(doc) | Phase::Edit(doc), Event::Keys(keys)) => {
            for k in keys {
                e.field.vim_mut().feed(k);
            }
            e.field.sync();
            let (doc, mut fx) = saved(e, doc);
            fx.push(Effect::Focus(FIELD_KEY));
            (Phase::Edit(doc), fx)
        }
        (Phase::Preview(doc), Event::Task { offset, checked }) => {
            let mut text = e.field.text().to_owned();
            if edit::set_task_at(&mut text, offset, checked) {
                e.field.set_text(text);
            }
            let (doc, fx) = saved(e, doc);
            (Phase::Preview(doc), fx)
        }
        (Phase::Edit(doc), Event::Task { .. }) => (Phase::Edit(doc), vec![]),
        (Phase::Preview(doc), Event::Typed) => {
            let (doc, fx) = saved(e, doc);
            (Phase::Preview(doc), fx)
        }
        (Phase::Edit(doc), Event::Typed) => {
            let (doc, fx) = saved(e, doc);
            (Phase::Edit(doc), fx)
        }
        (phase, Event::Restyle(p)) => {
            let field = std::mem::replace(&mut e.field, VimField::new(""));
            e.field = field.with_look(look(&p));
            (phase, vec![])
        }
    };
    e.phase = phase;
    effects
}

/// `doc` brought up to the buffer: a save when they differ.
fn saved(e: &Editor, mut doc: Doc) -> (Doc, Vec<Effect>) {
    if e.field.text() == doc.saved {
        return (doc, vec![]);
    }
    doc.saved = e.field.text().to_owned();
    doc.title = title::display(&doc.id, &doc.saved);
    let fx = vec![Effect::Save { id: doc.id.clone(), text: doc.saved.clone() }];
    (doc, fx)
}

/// The Vim cursor and selection in the palette's accent (a block of one monospace character).
pub fn look(p: &Palette) -> Look {
    Look { block: p.accent.alpha(0.6), block_width: 8.4, selection: p.accent.alpha(0.3) }
}

/// The Vim mode's name, as Vim's status line writes it.
pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Normal => "NORMAL",
        Mode::Insert => "INSERT",
        Mode::Replace => "REPLACE",
        Mode::Visual => "VISUAL",
        Mode::VisualLine => "V-LINE",
    }
}

/// What the editor needs from the app: its state, the palette, and somewhere to send events
/// (the app runs the effects).
pub trait EditorHost {
    fn editor(&self) -> &Editor;
    fn editor_mut(&mut self) -> &mut Editor;
    fn palette(&self) -> Palette;
    fn send_editor(&mut self, ev: Event, tx: &mut rune::Tx);
    /// Opens a link the note's Markdown holds.
    fn open_link(&mut self, url: &str, tx: &mut rune::Tx);
}

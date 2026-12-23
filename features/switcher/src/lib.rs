//! The note switcher (⌘P): a popover over the note with a search field and the notes it finds,
//! the most recent first when nothing is typed. After Tinycast's switcher
//! (`Tinycast/Features/Notes/UI/NoteSwitcherView.swift`) drawn as Rycast's popover and rows.
//! Searching is `rymi-notes`' (the CLI's `rymi search` is the same call): the app runs it for a
//! [`Effect::Search`] and answers with [`Event::Results`].
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]).

#![forbid(unsafe_code)]

mod view;

use rune::TextEdit;
use rymi_notes::{NoteId, Summary};

pub use view::view;

#[derive(Default)]
pub enum Phase {
    #[default]
    Closed,
    Open {
        query: Box<TextEdit>,
        /// The query the results are for: the field differing means a search is due.
        searched: String,
        results: Vec<Summary>,
        picked: usize,
    },
}

pub enum Event {
    /// Open, searching `query`.
    Open { query: String },
    /// Input reached the field (the frame's poll): search if the query changed.
    Typed,
    /// What a search found.
    Results(Vec<Summary>),
    /// Up (-1) or down (+1).
    Move(i32),
    /// Open the picked note.
    Submit,
    /// Open the note in row `index` (a click).
    Pick(usize),
    /// Delete the picked note (the delete shortcut): the app asks first.
    Delete,
    /// The notes changed (one was deleted): search again.
    Refresh,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Search(String),
    Open(NoteId),
    /// Ask to delete this note.
    Delete { id: NoteId, title: String },
    Focus(&'static str),
    /// Scroll this row into view.
    Reveal(String),
    /// Give focus back to the note.
    Closed,
}

/// Row `n`'s key, for scrolling to it.
pub fn row_key(n: usize) -> String {
    format!("note-{n}")
}

/// The search field's key, for focus.
pub const QUERY_KEY: &str = "switcher-query";

#[derive(Default)]
pub struct Switcher {
    pub phase: Phase,
}

impl Switcher {
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Open { .. })
    }

    /// The query while open.
    pub fn query(&self) -> Option<&str> {
        match &self.phase {
            Phase::Open { query, .. } => Some(&query.text),
            Phase::Closed => None,
        }
    }
}

/// The one transition function.
pub fn step(sw: &mut Switcher, ev: Event) -> Vec<Effect> {
    match (&mut sw.phase, ev) {
        (Phase::Closed, Event::Open { query }) => {
            let edit = Box::new(TextEdit::new(query.clone()));
            sw.phase = Phase::Open { query: edit, searched: query.clone(), results: Vec::new(), picked: 0 };
            vec![Effect::Search(query), Effect::Focus(QUERY_KEY)]
        }
        (Phase::Open { query, searched, picked, .. }, Event::Open { query: q }) => {
            **query = TextEdit::new(q.clone());
            *picked = 0;
            *searched = q.clone();
            vec![Effect::Search(q), Effect::Focus(QUERY_KEY)]
        }
        (Phase::Open { query, searched, picked, .. }, Event::Typed) => {
            if query.text == *searched {
                return vec![];
            }
            *picked = 0;
            *searched = query.text.clone();
            vec![Effect::Search(query.text.clone()), Effect::Reveal(row_key(0))]
        }
        (Phase::Open { results, picked, .. }, Event::Results(found)) => {
            *results = found;
            // Where it was, for the same search over fewer notes (the row after a deleted one).
            *picked = (*picked).min(results.len().saturating_sub(1));
            vec![]
        }
        (Phase::Open { results, picked, .. }, Event::Move(d)) => {
            if results.is_empty() {
                return vec![];
            }
            *picked = (*picked as i32 + d).rem_euclid(results.len() as i32) as usize;
            vec![Effect::Reveal(row_key(*picked))]
        }
        (Phase::Open { results, picked, .. }, Event::Submit) => match results.get(*picked) {
            Some(n) => {
                let id = n.id.clone();
                sw.phase = Phase::Closed;
                vec![Effect::Open(id), Effect::Closed]
            }
            None => vec![],
        },
        (Phase::Open { results, .. }, Event::Pick(i)) => match results.get(i) {
            Some(n) => {
                let id = n.id.clone();
                sw.phase = Phase::Closed;
                vec![Effect::Open(id), Effect::Closed]
            }
            None => vec![],
        },
        (Phase::Open { results, picked, .. }, Event::Delete) => match results.get(*picked) {
            // A Markdown file from outside the notes folder isn't rymi's to delete.
            Some(n) if rymi_notes::store::is_file_id(&n.id) => vec![],
            Some(n) => vec![Effect::Delete { id: n.id.clone(), title: n.title.clone() }],
            None => vec![],
        },
        (Phase::Open { searched, .. }, Event::Refresh) => vec![Effect::Search(searched.clone())],
        (Phase::Open { .. }, Event::Close) => {
            sw.phase = Phase::Closed;
            vec![Effect::Closed]
        }
        (Phase::Closed, _) => vec![],
    }
}

/// What the switcher needs from the app.
pub trait SwitcherHost {
    fn switcher(&self) -> &Switcher;
    fn switcher_mut(&mut self) -> &mut Switcher;
    fn palette(&self) -> rymi_ui::Palette;
    fn send_switcher(&mut self, ev: Event, tx: &mut rune::Tx);
    /// The shortcut that deletes a note, in Rune's accelerator syntax.
    fn delete_hotkey(&self) -> &str;
    /// Now, in milliseconds since the Unix epoch (for "5m ago").
    fn now_ms(&self) -> u64;
}

/// How long ago `then` was, briefly: `now`, `5m`, `3h`, `2d`, `6w`.
pub fn ago(now_ms: u64, then_ms: u64) -> String {
    let s = now_ms.saturating_sub(then_ms) / 1000;
    match s {
        0..60 => "now".into(),
        60..3600 => format!("{}m ago", s / 60),
        3600..86400 => format!("{}h ago", s / 3600),
        86400..1_209_600 => format!("{}d ago", s / 86400),
        _ => format!("{}w ago", s / 604_800),
    }
}

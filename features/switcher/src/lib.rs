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
    /// Move the picked note to the trash (⌘⌫).
    Delete,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Search(String),
    Open(NoteId),
    Delete(NoteId),
    Focus(&'static str),
    /// Give focus back to the note.
    Closed,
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
        (Phase::Open { query, searched, .. }, Event::Open { query: q }) => {
            **query = TextEdit::new(q.clone());
            *searched = q.clone();
            vec![Effect::Search(q), Effect::Focus(QUERY_KEY)]
        }
        (Phase::Open { query, searched, .. }, Event::Typed) => {
            if query.text == *searched {
                return vec![];
            }
            *searched = query.text.clone();
            vec![Effect::Search(query.text.clone())]
        }
        (Phase::Open { results, picked, .. }, Event::Results(found)) => {
            *results = found;
            *picked = 0;
            vec![]
        }
        (Phase::Open { results, picked, .. }, Event::Move(d)) => {
            if !results.is_empty() {
                let n = results.len() as i32;
                *picked = (*picked as i32 + d).rem_euclid(n) as usize;
            }
            vec![]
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
        (Phase::Open { results, picked, query, .. }, Event::Delete) => match results.get(*picked) {
            Some(n) => vec![Effect::Delete(n.id.clone()), Effect::Search(query.text.clone())],
            None => vec![],
        },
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

//! The switcher feature's adapter: `SwitcherHost` for the app, and its effects run (searching
//! through `rymi-notes`, opening a note, asking to delete one).

use rune::Tx;
use rymi_feature_switcher::{Effect, Event, Switcher, SwitcherHost, step};
use rymi_ui::Palette;

use crate::App;
use crate::shell::notes;

impl SwitcherHost for App {
    fn switcher(&self) -> &Switcher {
        &self.switcher
    }
    fn switcher_mut(&mut self) -> &mut Switcher {
        &mut self.switcher
    }
    fn palette(&self) -> Palette {
        crate::shell::palette(self)
    }
    fn send_switcher(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, tx);
    }
    fn delete_hotkey(&self) -> &str {
        &self.core.prefs.delete_hotkey
    }
    fn now_ms(&self) -> u64 {
        rymi_platform::wall_ms()
    }
}

/// ⌘P and `rymi browse`: opens the switcher on `query`, in place of the palette.
pub fn open(s: &mut App, query: String, tx: &mut Tx) {
    super::palette::send(s, rymi_feature_palette::Event::Close, tx);
    send(s, Event::Open { query }, tx);
}

pub fn send(s: &mut App, ev: Event, tx: &mut Tx) {
    let mut queue: Vec<Effect> = step(&mut s.switcher, ev);
    while !queue.is_empty() {
        let mut next = Vec::new();
        for fx in queue {
            match fx {
                Effect::Search(q) => {
                    let found = search(s, &q);
                    next.extend(step(&mut s.switcher, Event::Results(found)));
                }
                Effect::Open(id) => notes::open(s, &id, tx),
                Effect::Delete { id, title } => super::confirm::send(s, rymi_feature_confirm::Event::Ask { id, title }, tx),
                Effect::Reveal(key) => crate::shell::pick_moved(key, tx),
                Effect::Focus(key) => tx.focus_when_shown(key, false),
                Effect::Closed => crate::shell::focus(s, tx),
            }
        }
        queue = next;
    }
}

/// Runs effects with no `tx` (a headless scene): only the search matters there.
pub fn run_headless(s: &mut App, fx: Vec<Effect>) {
    for f in fx {
        if let Effect::Search(q) = f {
            let found = search(s, &q);
            step(&mut s.switcher, Event::Results(found));
        }
    }
}

/// The notes matching `q`, then the recent Markdown files from outside the notes folder that do.
fn search(s: &App, q: &str) -> Vec<rymi_notes::Summary> {
    let mut found = s.core.store.search(q).unwrap_or_default();
    found.extend(rymi_notes::store::files(&s.core.prefs.recent_files, q));
    found
}

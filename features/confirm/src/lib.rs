//! The question before a note is deleted: a small dialog over everything, naming the note.
//! ↵ deletes, Esc (or a click outside) keeps it. While it asks it has the whole keyboard
//! ([`on_key`], before anything focused), so whatever is open behind it (the switcher, the note)
//! keeps its focus and carries on when it closes. Every delete in the window asks;
//! `rymi delete` doesn't (a script has nobody to ask).
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]).

#![forbid(unsafe_code)]

use rune::{El, Key, KeyEvent, Tx, col, el, row, spacer, text};
use rymi_notes::NoteId;
use rymi_ui::{Palette, metrics, type_, widgets};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Closed,
    /// Delete this note?
    Asking { id: NoteId, title: String },
}

impl Phase {
    pub fn is_open(&self) -> bool {
        *self != Phase::Closed
    }
}

pub enum Event {
    Ask { id: NoteId, title: String },
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Delete(NoteId),
    /// Give focus back to what had it.
    Closed,
}

/// The one transition function.
pub fn step(phase: &mut Phase, ev: Event) -> Vec<Effect> {
    let (next, fx) = match (std::mem::take(phase), ev) {
        (_, Event::Ask { id, title }) => (Phase::Asking { id, title }, vec![]),
        (Phase::Asking { id, .. }, Event::Confirm) => (Phase::Closed, vec![Effect::Delete(id), Effect::Closed]),
        (Phase::Asking { .. }, Event::Cancel) => (Phase::Closed, vec![Effect::Closed]),
        (Phase::Closed, _) => (Phase::Closed, vec![]),
    };
    *phase = next;
    fx
}

/// What the dialog needs from the app.
pub trait ConfirmHost {
    fn confirm(&self) -> &Phase;
    fn palette(&self) -> Palette;
    fn send_confirm(&mut self, ev: Event, tx: &mut Tx);
}

/// The window's keys while it asks, before anything focused. True takes the key: all of them.
pub fn on_key<S: ConfirmHost>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.confirm().is_open() {
        return false;
    }
    match ev.key {
        // Not a held ↵ (the one that picked Delete Note… in the palette): a fresh press.
        Key::Enter if !tx.key_repeat() => s.send_confirm(Event::Confirm, tx),
        Key::Escape => s.send_confirm(Event::Cancel, tx),
        _ => {}
    }
    true
}

/// The dialog in the middle of the window over a veil, or nothing while closed.
pub fn view<S: ConfirmHost + 'static>(s: &S) -> Option<El> {
    let Phase::Asking { title, .. } = s.confirm() else { return None };
    let p = s.palette();
    let buttons = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(spacer())
        .child(widgets::dialog_button("confirm-cancel", "Cancel", "Esc", p.text, p.control, &p).on_press(|s: &mut S, tx: &mut Tx| s.send_confirm(Event::Cancel, tx)))
        .child(widgets::dialog_button("confirm-delete", "Delete", "↵", p.danger, p.danger.alpha(0.16), &p).on_press(|s: &mut S, tx: &mut Tx| s.send_confirm(Event::Confirm, tx)));
    let words = col()
        .w_full()
        .gap(6.0)
        .child(text(format!("Delete “{title}”?")).font(type_::PAGE_TITLE).color(p.text).wrap().w_full())
        .child(text("It moves to the .trash folder inside your notes folder.").font(type_::BODY).color(p.secondary_text).wrap().w_full());
    let dialog = widgets::popover("confirm", metrics::DIALOG_WIDTH, &p).child(col().w_full().padding(18.0).gap(18.0).child(words).child(buttons));
    let veil = widgets::veil(&p).on_press(|s: &mut S, tx: &mut Tx| s.send_confirm(Event::Cancel, tx));
    let edge = Some(0.0);
    Some(el().key("confirm-layer").pin(edge, edge, edge, edge).child(veil).child(row().w_full().h_full().center().child(dialog)))
}

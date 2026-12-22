//! The switcher's popover: the search field, then the notes as Rycast's rows.

use rune::{El, Key, KeyEvent, Tx, col, row, spacer, text_input};
use rymi_ui::{form, icons, metrics, type_, widgets};

use crate::{Event, Phase, QUERY_KEY, SwitcherHost, ago, row_key};

/// The popover, pinned under the header over a veil, or nothing while closed.
pub fn view<S: SwitcherHost + 'static>(s: &S) -> Option<El> {
    let Phase::Open { query, results, picked, .. } = &s.switcher().phase else { return None };
    let p = s.palette();
    let field = text_input(query, type_::SEARCH)
        .key(QUERY_KEY)
        .label("Search notes")
        .on_edit_opt(|s: &mut S| match &mut s.switcher_mut().phase {
            Phase::Open { query, .. } => Some(&mut **query),
            Phase::Closed => None,
        })
        .single_line()
        .on_input_key(|s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys(s, ev, tx))
        .placeholder("Search notes…", p.tertiary_text)
        .color(p.text)
        .grow(1.0);
    let mut list = col().key("switcher-list").w_full().px(6.0).py(6.0).gap(1.0);
    if results.is_empty() {
        let q = query.text.trim();
        let (title, detail) = if q.is_empty() { ("No Notes", "⌘N starts one.".to_owned()) } else { ("No Results", format!("Nothing matches “{q}”")) };
        list = list.child(col().h(120.0).child(widgets::empty_state(icons::SEARCH, title, &detail, &p)));
    } else {
        list = list.child(widgets::heading(if query.text.trim().is_empty() { "Recent" } else { "Notes" }, &p));
        let now = s.now_ms();
        for (i, n) in results.iter().enumerate() {
            let r = widgets::result_row(row_key(i), icons::FILE_TEXT, &n.title, &ago(now, n.modified_ms), i == *picked, &p).on_press(move |s: &mut S, tx: &mut Tx| s.send_switcher(Event::Pick(i), tx));
            list = list.child(r);
        }
    }
    let mut pop = widgets::popover("switcher", metrics::SWITCHER_WIDTH, &p).child(widgets::search_bar(field, &p)).child(widgets::rule(&p)).child(widgets::popover_list(list));
    if !results.is_empty() {
        let hints = row()
            .key("switcher-foot")
            .w_full()
            .h(36.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .child(spacer())
            .child(widgets::foot_hint("switcher-open", "Open", widgets::keys("↵", &p), &p).on_press(|s: &mut S, tx: &mut Tx| s.send_switcher(Event::Submit, tx)))
            .child(widgets::foot_hint("switcher-delete", "Delete", form::accelerator_keys(s.delete_hotkey(), &p), &p).on_press(|s: &mut S, tx: &mut Tx| s.send_switcher(Event::Delete, tx)));
        pop = pop.child(widgets::rule(&p).key("switcher-foot-rule")).child(hints);
    }
    let veil = widgets::veil(&p).on_press(|s: &mut S, tx: &mut Tx| s.send_switcher(Event::Close, tx));
    Some(widgets::under_header("switcher-layer", veil, pop))
}

/// The field's keys: arrows move the pick, ↵ opens, Esc closes. The rest types: ⌘⌫ clears the
/// text. The delete shortcut is the window's (`shell::keys`).
fn keys<S: SwitcherHost + 'static>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let send = |s: &mut S, e: Event, tx: &mut Tx| {
        s.send_switcher(e, tx);
        true
    };
    match &ev.key {
        Key::Up => send(s, Event::Move(-1), tx),
        Key::Down => send(s, Event::Move(1), tx),
        Key::Enter => send(s, Event::Submit, tx),
        Key::Escape => send(s, Event::Close, tx),
        _ => false,
    }
}

//! The switcher's popover: the search field, then the notes as Rycast's rows.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text_input};
use rymi_ui::{icons, metrics, type_, widgets};

use crate::{Event, Phase, QUERY_KEY, SwitcherHost, ago};

/// The popover, pinned under the header over a veil, or nothing while closed.
pub fn view<S: SwitcherHost + 'static>(s: &S) -> Option<El> {
    let Phase::Open { query, results, picked, .. } = &s.switcher().phase else { return None };
    let p = s.palette();
    let field = text_input(query, type_::SEARCH)
        .key(QUERY_KEY)
        .on_edit_opt(|s: &mut S| match &mut s.switcher_mut().phase {
            Phase::Open { query, .. } => Some(&mut **query),
            Phase::Closed => None,
        })
        .single_line()
        .on_input_key(|s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys(s, ev, tx))
        .placeholder("Search notes…", p.tertiary_text)
        .color(p.text)
        .grow(1.0);
    let search = row().h(50.0).px(14.0).gap(10.0).center_y().child(icons::draw(icons::SEARCH, 18.0, p.secondary_text)).child(field);
    let mut list = col().key("switcher-list").w_full().px(6.0).py(6.0).gap(1.0);
    if results.is_empty() {
        let q = query.text.trim();
        let (title, detail) = if q.is_empty() { ("No Notes", "⌘N starts one.".to_owned()) } else { ("No Results", format!("Nothing matches “{q}”")) };
        list = list.child(col().h(120.0).child(widgets::empty_state(icons::SEARCH, title, &detail, &p)));
    } else {
        list = list.child(widgets::heading(if query.text.trim().is_empty() { "Recent" } else { "Notes" }, &p));
        let now = s.now_ms();
        for (i, n) in results.iter().enumerate() {
            let r = widgets::result_row(format!("note-{i}"), icons::FILE_TEXT, &n.title, &ago(now, n.modified_ms), i == *picked, &p).on_press(move |s: &mut S, tx: &mut Tx| s.send_switcher(Event::Pick(i), tx));
            list = list.child(r);
        }
    }
    let scroller = col().w_full().max_h(metrics::SWITCHER_LIST_MAX).clip_rounded(0.0).scroll(rune::ScrollSpec::default()).child(list);
    let pop = widgets::popover("switcher", metrics::SWITCHER_WIDTH, &p).child(search).child(widgets::rule(&p)).child(scroller);
    let veil = el().key("veil").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(p.dim).on_press(|s: &mut S, tx: &mut Tx| s.send_switcher(Event::Close, tx));
    Some(el().key("switcher-layer").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(veil).child(row().w_full().pt(metrics::HEADER_HEIGHT + 8.0).justify_center().items_start().child(pop)))
}

/// The field's keys: arrows move the pick, ↵ opens, Esc closes, ⌘⌫ trashes the picked note.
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
        Key::Backspace if ev.mods.cmd => send(s, Event::Delete, tx),
        _ => false,
    }
}

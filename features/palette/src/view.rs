//! The palette's popover: the search field, then the actions as the switcher's rows, each with
//! its keycaps.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text, text_input};
use rymi_ui::{Palette, form, icons, metrics, type_, widgets};

use crate::{Action, Event, Item, Keys, PaletteHost, Phase, QUERY_KEY, row_key};

/// The popover, pinned under the header over a veil, or nothing while closed.
pub fn view<S: PaletteHost + 'static>(s: &S) -> Option<El> {
    let Phase::Open { query, items, found, picked, .. } = &s.command_palette().phase else { return None };
    let p = s.palette();
    let field = text_input(query, type_::SEARCH)
        .key(QUERY_KEY)
        .label("Search commands")
        .on_edit_opt(|s: &mut S| match &mut s.command_palette_mut().phase {
            Phase::Open { query, .. } => Some(&mut **query),
            Phase::Closed => None,
        })
        .single_line()
        .on_input_key(|s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys(s, ev, tx))
        .placeholder("Search commands…", p.tertiary_text)
        .color(p.text)
        .grow(1.0);
    let mut list = col().key("palette-list").w_full().px(6.0).py(6.0).gap(1.0);
    let typed = query.text.trim();
    if found.is_empty() {
        list = list.child(col().h(120.0).child(widgets::empty_state(icons::SEARCH, "No Commands", &format!("Nothing matches “{typed}”"), &p)));
    }
    let mut section = "";
    for (n, item) in found.iter().map(|&i| &items[i]).enumerate() {
        // A search ranks across sections, so its rows have one heading.
        let heading = if typed.is_empty() { item.section } else { "Commands" };
        if heading != section {
            section = heading;
            list = list.child(widgets::heading(heading, &p));
        }
        list = list.child(command_row(n, item, n == *picked, &p).on_press(move |s: &mut S, tx: &mut Tx| s.send_palette(Event::Pick(n), tx)));
    }
    let pop = widgets::popover("palette", metrics::SWITCHER_WIDTH, &p).child(widgets::search_bar(field, &p)).child(widgets::rule(&p)).child(widgets::popover_list(list));
    let veil = widgets::veil(&p).on_press(|s: &mut S, tx: &mut Tx| s.send_palette(Event::Close, tx));
    Some(widgets::under_header("palette-layer", veil, pop))
}

fn command_row(n: usize, item: &Item, picked: bool, p: &Palette) -> El {
    let trailing = match &item.keys {
        Keys::Fixed(chord) => widgets::keys(chord, p),
        Keys::Accelerator(chord) => form::accelerator_keys(chord, p),
        Keys::None if item.current => row().child(text("Current").font(type_::ROW).color(p.secondary_text)),
        Keys::None => el(),
    };
    let tint = (item.action == Action::Delete).then_some(p.danger);
    widgets::row_with(row_key(n), item.icon, &item.title, tint, trailing, picked, p)
}

/// The field's keys: arrows move the pick, ↵ runs it, Esc closes. The rest types.
fn keys<S: PaletteHost + 'static>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let event = match &ev.key {
        Key::Up => Event::Move(-1),
        Key::Down => Event::Move(1),
        Key::Enter => Event::Submit,
        Key::Escape => Event::Close,
        _ => return false,
    };
    s.send_palette(event, tx);
    true
}

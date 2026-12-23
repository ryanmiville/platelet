//! The palette's popover: the search field, then the actions as the switcher's rows, each with
//! its keycaps.

use rune::{El, Key, KeyEvent, TextEdit, Tx, col, el, row, text, text_input};
use rymi_ui::{Palette, form, icons, metrics, type_, widgets};

use crate::{Action, Event, Item, Keys, PaletteHost, Phase, QUERY_KEY, row_key};

/// The popover, pinned under the header over a veil, or nothing while closed.
pub fn view<S: PaletteHost + 'static>(s: &S) -> Option<El> {
    let p = s.palette();
    let body = match &s.command_palette().phase {
        Phase::Closed => return None,
        Phase::Open { query, items, found, picked, .. } => commands::<S>(query, items, found, *picked, &p),
        Phase::Renaming { title, refused, .. } => rename::<S>(title, refused.as_ref(), &p),
    };
    let veil = widgets::veil(&p).on_press(|s: &mut S, tx: &mut Tx| s.send_palette(Event::Close, tx));
    Some(widgets::under_header("palette-layer", veil, body))
}

fn field<S: PaletteHost + 'static>(edit: &TextEdit, label: &str, placeholder: &str, p: &Palette) -> El {
    text_input(edit, type_::SEARCH)
        .key(QUERY_KEY)
        .label(label)
        .on_edit_opt(|s: &mut S| s.command_palette_mut().field_mut())
        .single_line()
        .on_input_key(|s: &mut S, ev: &KeyEvent, tx: &mut Tx| keys(s, ev, tx))
        .placeholder(placeholder, p.tertiary_text)
        .color(p.text)
        .grow(1.0)
}

/// Rename Note…'s field, and under it why the last name couldn't be used, or what ↵ does.
fn rename<S: PaletteHost + 'static>(title: &TextEdit, refused: Option<&(String, String)>, p: &Palette) -> El {
    let bar = widgets::field_bar(icons::PENCIL, field::<S>(title, "New name", "New name…", p), p);
    let why = refused.filter(|(tried, _)| *tried == title.text).map(|(_, why)| why.as_str());
    let (words, ink) = why.map_or(("Rename note", p.secondary_text), |why| (why, p.danger));
    let foot = widgets::popover_foot()
        .key("palette-foot")
        .child(row().grow(1.0).min_w(0.0).px(6.0).child(text(words).font(type_::BAR).color(ink).truncate()))
        .child(widgets::foot_hint("palette-cancel", "Cancel", widgets::keys("Esc", p), p).on_press(|s: &mut S, tx: &mut Tx| s.send_palette(Event::Close, tx)))
        .child(widgets::foot_hint("palette-rename", "Rename", widgets::keys("↵", p), p).on_press(|s: &mut S, tx: &mut Tx| s.send_palette(Event::Submit, tx)));
    widgets::popover("palette", metrics::SWITCHER_WIDTH, p).child(bar).child(widgets::rule(p).key("palette-rule")).child(foot)
}

fn commands<S: PaletteHost + 'static>(query: &TextEdit, items: &[Item], found: &[usize], picked: usize, p: &Palette) -> El {
    let mut list = col().key("palette-list").w_full().px(6.0).py(6.0).gap(1.0);
    let typed = query.text.trim();
    if found.is_empty() {
        list = list.child(col().h(120.0).child(widgets::empty_state(icons::SEARCH, "No Commands", &format!("Nothing matches “{typed}”"), p)));
    }
    let mut section = "";
    for (n, item) in found.iter().map(|&i| &items[i]).enumerate() {
        // A search ranks across sections, so its rows have one heading.
        let heading = if typed.is_empty() { item.section } else { "Commands" };
        if heading != section {
            section = heading;
            list = list.child(widgets::heading(heading, p));
        }
        list = list.child(command_row(n, item, n == picked, p).on_press(move |s: &mut S, tx: &mut Tx| s.send_palette(Event::Pick(n), tx)));
    }
    widgets::popover("palette", metrics::SWITCHER_WIDTH, p)
        .child(widgets::field_bar(icons::SEARCH, field::<S>(query, "Search commands", "Search commands…", p), p))
        .child(widgets::rule(p).key("palette-rule"))
        .child(widgets::popover_list(list))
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

/// The field's keys: arrows move the pick, ↵ runs it (or renames), Esc closes. The rest types.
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

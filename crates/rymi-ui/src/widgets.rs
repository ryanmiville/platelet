//! Widgets, after Rycast's (`ryanmiville/rycast` `crates/rycast-ui/src/widgets.rs`) at its
//! default style, so the notes window reads as part of the same app family.

use rune::{Anim, Color, El, col, el, row, spacer, text};

use crate::{Palette, icons, metrics, type_};

/// A row's fill under the pointer: a faint neutral wash.
pub fn hovered(p: &Palette) -> Color {
    p.control.alpha(p.control.a * 0.5)
}

/// One row of a list (Rycast's root search row): an icon, the title, a quieter detail.
pub fn result_row(key: impl Into<String>, icon: &'static rune::Icon, title: &str, detail: &str, selected: bool, p: &Palette) -> El {
    row_with(key, icon, title, None, text(detail).font(type_::ROW).color(p.secondary_text), selected, p)
}

/// [`result_row`] with anything at its right (a command's keycaps), its icon and title in `tint`
/// when it has one (a destructive command's red).
pub fn row_with(key: impl Into<String>, icon: &'static rune::Icon, title: &str, tint: Option<Color>, trailing: El, selected: bool, p: &Palette) -> El {
    let ink = tint.unwrap_or(if selected { p.selection_text } else { p.text });
    let mut r = row().key(key.into()).w_full().h(metrics::ROW_HEIGHT).px(8.0).gap(12.0).radius(metrics::ROW_RADIUS).center_y().hover_fill(hovered(p));
    if selected {
        r = r.fill(p.selection);
    }
    r.child(el().size(metrics::ICON_SIZE, metrics::ICON_SIZE).center().child(icons::draw(icon, 18.0, ink)))
        .child(text(title).font(type_::ROW).color(ink).truncate())
        .child(spacer())
        .child(trailing)
}

/// A section heading over a group of rows.
pub fn heading(label: &str, p: &Palette) -> El {
    row().h(metrics::SECTION_HEIGHT).px(8.0).pb(4.0).items_end().child(text(label).font(type_::HEADING).color(p.secondary_text))
}

/// A modifier symbol as this platform's keyboard names it: the symbol on macOS; elsewhere the
/// key's word, ⌘ (the primary modifier) being Ctrl, as Rycast writes chords there.
fn modifier_label(m: char) -> &'static str {
    match (cfg!(target_os = "macos"), m) {
        (true, '⌘') => "⌘",
        (true, '⌥') => "⌥",
        (true, '⇧') => "⇧",
        (true, '⌃') => "⌃",
        (false, '⌘' | '⌃') => "Ctrl",
        (false, '⌥') => "Alt",
        (false, '⇧') => "Shift",
        _ => "",
    }
}

/// A shortcut as Raycast's action bar shows it: one small square cap per key (`⌘` `K`).
pub fn keys(chord: &str, p: &Palette) -> El {
    let mut labels = Vec::new();
    for part in chord.split(['+', ' ']).filter(|k| !k.is_empty()) {
        let key = part.trim_start_matches(['⌘', '⌥', '⇧', '⌃']);
        for m in part[..part.len() - key.len()].chars() {
            labels.push(modifier_label(m).to_owned());
        }
        if !key.is_empty() {
            labels.push(key.to_owned());
        }
    }
    labels.iter().fold(row().gap(3.0).center_y(), |r, k| r.child(cap(k, p)))
}

pub fn cap(label: &str, p: &Palette) -> El {
    row().min_w(20.0).h(20.0).px(5.0).center().radius(4.0).fill(p.control).child(text(label).font(type_::CAP).color(p.secondary_text))
}

/// The floating bar at the window's bottom-right (Rycast's and Raycast's action bar): the primary
/// action and its keys, then the others quieter. `wrap` makes each hint clickable.
pub fn action_bar_with(hints: &[(&str, &str)], p: &Palette, wrap: impl Fn(usize, El) -> El) -> El {
    let mut bar = row()
        .key("action-bar")
        .h(metrics::BAR_HEIGHT)
        .pl(14.0)
        .pr(6.0)
        .gap(14.0)
        .center_y()
        .radius(metrics::PILL_RADIUS)
        .fill(p.raised)
        .border(1.0, p.border)
        .shadow(4.0, 16.0, p.shadow.alpha(p.shadow.a * 0.5));
    for (n, (label, chord)) in hints.iter().enumerate() {
        let ink = if n == 0 { p.text } else { p.secondary_text };
        let hint = row()
            .key(format!("hint-{n}"))
            .h(metrics::BAR_HEIGHT - 8.0)
            .px(6.0)
            .mx(-6.0)
            .radius((metrics::BAR_HEIGHT - 8.0) / 2.0)
            .hover_fill(p.control)
            .press_scale(0.96)
            .gap(8.0)
            .center_y()
            .child(text(*label).font(type_::BAR).color(ink))
            .child(keys(chord, p));
        bar = bar.child(wrap(n, hint));
    }
    bar
}

/// A pill on the action bar's band (the Vim mode, the word count), as Rycast's status pill.
pub fn status_pill(key: &str, p: &Palette) -> El {
    row().key(key).h(metrics::BAR_HEIGHT).pl(8.0).pr(14.0).gap(8.0).center_y().radius(metrics::PILL_RADIUS).fill(p.raised).border(1.0, p.border).min_w(0.0)
}

/// A small coloured badge: the Vim mode (`NORMAL` in the accent, `INSERT` in green…).
pub fn badge(label: &str, tint: Color) -> El {
    row().h(20.0).px(7.0).center().radius(10.0).fill(tint.alpha(0.18)).child(text(label).font(type_::MODE).color(tint))
}

/// A round icon button on the header's capsule (Tinycast's New, Browse; Raycast Notes' bar).
pub fn icon_button(key: &str, icon: &'static rune::Icon, help: &str, on: bool, p: &Palette) -> El {
    let ink = if on { p.accent } else { p.secondary_text };
    let mut b = row().key(key).size(28.0, 28.0).center().radius(14.0).hover_fill(p.control).press_scale(0.94).child(icons::draw(icon, 16.0, ink)).help(help).label(help).role("button");
    if on {
        b = b.fill(p.accent.alpha(0.16));
    }
    b
}

/// A capsule holding icon buttons, on the header's right.
pub fn capsule(p: &Palette) -> El {
    row().key("capsule").h(34.0).px(3.0).gap(2.0).center_y().radius(17.0).fill(p.control.alpha(p.control.a * 0.6)).border(1.0, p.separator)
}

/// The window's surface: Rycast's corners, fill and outline.
pub fn panel_surface(e: El, p: &Palette) -> El {
    e.radius(metrics::PANEL_RADIUS).clip_rounded(metrics::PANEL_RADIUS).fill(p.background).border(1.0, p.border)
}

/// A menu floating over the window (the switcher), as Rycast's popover: rounded, a hairline
/// border and a soft shadow.
pub fn popover(key: &str, width: f32, p: &Palette) -> El {
    let r = metrics::PANEL_RADIUS * 0.75;
    col().key(key).w(width).radius(r).clip_rounded(r).fill(p.raised).border(1.0, p.border).shadow(8.0, 28.0, p.shadow).preserve_focus_on_press(true)
}

/// The veil behind a popover: dims the window, and a press on it closes (the caller's handler).
pub fn veil(p: &Palette) -> El {
    let edge = Some(0.0);
    el().key("veil").pin(edge, edge, edge, edge).fill(p.dim)
}

/// A layer over the window (a popover or a dialog on its veil) that shows, changes and goes at
/// once: it answers a key, so nothing fades. Rune would fade it in and out for half a second.
pub fn layer(key: &str, veil: El, over: El) -> El {
    let edge = Some(0.0);
    el().key(key).pin(edge, edge, edge, edge).instant_changes().transition_motion(Anim::INSTANT, Anim::INSTANT).child(veil).child(over)
}

/// A popover's place: centred under the header, over its veil.
pub fn under_header(key: &str, veil: El, pop: El) -> El {
    layer(key, veil, row().w_full().pt(metrics::HEADER_HEIGHT + 8.0).justify_center().items_start().child(pop))
}

/// A popover's field with its icon.
pub fn field_bar(icon: &'static rune::Icon, field: El, p: &Palette) -> El {
    row().h(50.0).px(14.0).gap(10.0).center_y().child(icons::draw(icon, 18.0, p.secondary_text)).child(field)
}

/// A popover's scrolling rows.
pub fn popover_list(list: El) -> El {
    col().w_full().max_h(metrics::SWITCHER_LIST_MAX).clip_rounded(0.0).scroll(rune::ScrollSpec::default()).child(list)
}

/// A popover's foot, for its [`foot_hint`]s.
pub fn popover_foot() -> El {
    row().w_full().h(36.0).px(8.0).gap(6.0).center_y()
}

/// A hint at a popover's foot: what a key does there, clickable like the action bar's.
pub fn foot_hint(key: &str, label: &str, keycaps: El, p: &Palette) -> El {
    row().key(key).h(26.0).px(6.0).gap(8.0).center_y().radius(6.0).hover_fill(p.control).child(text(label).font(type_::BAR).color(p.secondary_text)).child(keycaps)
}

/// A dialog's button: its label and key, on `fill`.
pub fn dialog_button(key: &str, label: &str, chord: &str, ink: Color, fill: Color, p: &Palette) -> El {
    row().key(key).h(metrics::BAR_HEIGHT).pl(14.0).pr(7.0).gap(10.0).center_y().radius(metrics::PILL_RADIUS).fill(fill).press_scale(0.97).child(text(label).font(type_::LABEL).color(ink)).child(keys(chord, p))
}

/// What a list shows with no rows: an icon on a soft tile, a title and a quiet line.
pub fn empty_state(icon: &'static rune::Icon, title: &str, description: &str, p: &Palette) -> El {
    let tile = el().size(56.0, 56.0).radius(16.0).fill(p.control.alpha(p.control.a * 0.6)).center().child(icons::draw(icon, 26.0, p.secondary_text));
    col()
        .key("empty")
        .w_full()
        .grow(1.0)
        .center()
        .gap(6.0)
        .child(tile.mb(8.0))
        .child(text(title).font(type_::TITLE).color(p.text))
        .child(text(description).font(type_::LABEL).color(p.secondary_text).wrap().max_w(380.0).align(rune::Align::Center))
}

/// A hairline across the window.
pub fn rule(p: &Palette) -> El {
    el().h(1.0).w_full().fill(p.separator)
}

/// A note's picture, as Rycast's Markdown draws an image: at its size in points (pixels over
/// two: a Retina screenshot shows as it did on screen) up to the text's width, rounded, with a
/// little room above and below.
pub fn picture(image: &rune::Image, [w, h]: [u32; 2]) -> El {
    let ratio = w.max(1) as f32 / h.max(1) as f32;
    col().w_full().py(metrics::PICTURE_GAP).child(el().role("image").w_full().max_w((w as f32 / 2.0).max(1.0)).aspect_ratio(ratio).pixels(image.pixels()).radius(metrics::PICTURE_RADIUS))
}

/// A picture that isn't showing: still decoding, or `failed` (missing, or not an image). Its
/// label is the image's alt text, or its source.
pub fn missing_picture(label: &str, failed: bool, p: &Palette) -> El {
    let ink = if failed { p.tertiary_text } else { p.secondary_text };
    let words = if failed { format!("Can't show {label}") } else { label.to_owned() };
    row().w_full().py(metrics::PICTURE_GAP).gap(6.0).center_y().child(icons::draw(icons::IMAGE, 16.0, ink)).child(text(words).font(type_::BAR).color(ink).truncate())
}

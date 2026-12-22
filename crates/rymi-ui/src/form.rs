//! The Settings window's building blocks, after Rycast's (`ryanmiville/rycast`
//! `features/settings/src/ui.rs`, itself after macOS System Settings): a floating sidebar of
//! tabs with coloured icon tiles, a toolbar with the page's title, and pages of titled sections
//! whose inset cards hold rows (title, grey subtitle, control at the right). Rycast's default
//! style only: rymi has no theme knobs.

use rune::{Color, El, col, el, row, spacer, text};

use crate::{Palette, icons, type_};

/// The sidebar's width, and its inset from the window's edges (it floats, as in macOS 26).
pub const SIDEBAR_W: f32 = 200.0;
pub const SIDEBAR_INSET: f32 = 8.0;
/// Where macOS draws the traffic lights (the close button's top-left): inside the sidebar.
pub const TRAFFIC_LIGHTS: (f32, f32) = (22.0, 22.0);
/// The band the traffic lights sit in, level with the toolbar.
pub const TOP_H: f32 = 52.0;
/// The page's content column: as wide as the window allows, up to this.
pub const PAGE_MAX_W: f32 = 560.0;
const CARD_RADIUS: f32 = 10.0;
const ROW_RADIUS: f32 = 7.0;
const CONTROL_H: f32 = 26.0;

/// A sidebar icon: a white glyph on a tile of its colour.
pub fn tile(icon: &'static rune::Icon, fill: Color) -> El {
    row().size(22.0, 22.0).center().radius(6.0).fill(fill).child(icons::draw(icon, 14.0, Color::WHITE))
}

/// A sidebar row: its icon tile and title; the picked one filled with the accent, its text white.
pub fn side_row(key: String, icon: &'static rune::Icon, tint: Color, title: &str, picked: bool, p: &Palette) -> El {
    let (fill, ink) = if picked { (p.accent.alpha(1.0), Color::WHITE) } else { (Color::TRANSPARENT, p.text) };
    let r = row().key(key).h(32.0).px(6.0).gap(9.0).radius(ROW_RADIUS).center_y().fill(fill).child(tile(icon, tint)).child(text(title).font(type_::BODY).color(ink));
    if picked { r } else { r.hover_fill(p.control.alpha(p.control.a * 0.6)) }
}

/// The quiet heading over a group of sidebar rows.
pub fn side_heading(label: &str, p: &Palette) -> El {
    row().h(26.0).px(6.0).pt(8.0).items_end().child(text(label).font(type_::GROUP).color(p.tertiary_text))
}

/// The floating sidebar's surface: a faint wash with a hairline.
pub fn sidebar(p: &Palette) -> El {
    col().w(SIDEBAR_W).h_full().px(10.0).pb(10.0).gap(2.0).radius(CARD_RADIUS + 2.0).fill(p.control.alpha(p.control.a * 0.45)).border(1.0, p.separator)
}

/// A section: an optional title, then its rows in one inset card, divided by hairlines.
pub fn section(title: Option<&str>, rows: Vec<El>, p: &Palette) -> El {
    let mut c = col().w_full().min_w(0.0).gap(8.0);
    if let Some(t) = title {
        c = c.child(row().px(10.0).child(text(t).font(type_::SECTION).color(p.text)));
    }
    let mut card = col().w_full().min_w(0.0).radius(CARD_RADIUS).fill(p.control.alpha(p.control.a * 0.55)).border(1.0, p.separator);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(row().w_full().px(12.0).child(el().h(1.0).grow(1.0).fill(p.separator)));
        }
        card = card.child(r);
    }
    c.child(card)
}

/// A settings row: a title and an optional grey subtitle at the left, the control at the right;
/// `note` is a line under the subtitle in its own colour (why the hotkey isn't working).
pub fn setting(title: &str, subtitle: Option<&str>, note: Option<(&str, Color)>, control: El, p: &Palette) -> El {
    let mut words = col().grow(1.0).min_w(200.0).gap(2.0).child(text(title).font(type_::BODY).color(p.text).wrap().w_full());
    if let Some(s) = subtitle {
        words = words.child(text(s).font(type_::CAPTION).color(p.secondary_text).wrap().w_full());
    }
    if let Some((n, ink)) = note {
        words = words.child(text(n).font(type_::CAPTION).color(ink).wrap().w_full());
    }
    row().w_full().min_h(44.0).px(12.0).py(8.0).gap(16.0).flex_wrap().center_y().child(words).child(control)
}

/// Explanatory text between sections, lined up with the cards' titles.
pub fn caption(label: &str, p: &Palette) -> El {
    row().w_full().px(10.0).child(text(label).font(type_::CAPTION).color(p.secondary_text).wrap().w_full())
}

/// A push button, as System Settings draws one in a row.
pub fn push(key: impl Into<String>, label: &str, p: &Palette) -> El {
    row()
        .key(key.into())
        .h(CONTROL_H)
        .px(12.0)
        .radius(CONTROL_H / 2.0)
        .center_y()
        .fill(p.control)
        .hover_fill(p.control.alpha((p.control.a * 1.7).min(1.0)))
        .press_scale(0.97)
        .border(1.0, p.separator)
        .child(text(label).font(type_::LABEL).color(p.text))
}

/// The track that holds a segmented control's segments.
pub fn segments(p: &Palette) -> El {
    row().gap(2.0).padding(2.0).radius(14.0).fill(p.control).border(1.0, p.separator)
}

/// A segmented control's segment.
pub fn segment(key: String, label: &str, on: bool, p: &Palette) -> El {
    row()
        .key(key)
        .h(24.0)
        .px(12.0)
        .center_y()
        .radius(12.0)
        .fill(if on { p.raised } else { Color::TRANSPARENT })
        .hover_fill(if on { p.raised } else { p.control })
        .child(text(label).font(type_::BODY).color(if on { p.text } else { p.secondary_text }))
}

/// A shortcut field, as macOS's Keyboard Shortcuts draw one: the chord as keycaps, or a ringed
/// "Press keys…" while it listens. Pressing it records.
pub fn shortcut_field(key: impl Into<String>, accelerator: &str, recording: bool, p: &Palette) -> El {
    let f = row().key(key.into()).min_w(150.0).h(CONTROL_H).px(8.0).radius(CONTROL_H / 2.0).center();
    let f = if recording {
        f.fill(p.accent.alpha(0.14)).border(1.5, p.focus).child(text("Press keys…").font(type_::LABEL).color(p.text))
    } else {
        f.fill(p.control.alpha(p.control.a * 0.5)).border(1.0, p.border).hover_fill(p.control).press_scale(0.97).child(accelerator_keys(accelerator, p))
    };
    f.help(if recording { "Press the shortcut, or Esc to stop" } else { "Click to record a shortcut" })
}

/// A Rune accelerator (`alt+super+n`) as keycaps, in this platform's names: ⌥ ⌘ N on macOS,
/// Alt Super N elsewhere.
pub fn accelerator_keys(accelerator: &str, p: &Palette) -> El {
    let mac = cfg!(target_os = "macos");
    let mut r = row().gap(3.0).center_y();
    for part in accelerator.split('+').filter(|k| !k.is_empty()) {
        let label = match (mac, part) {
            (true, "cmd" | "super" | "meta" | "command") => "⌘".to_owned(),
            (true, "alt" | "option") => "⌥".to_owned(),
            (true, "shift") => "⇧".to_owned(),
            (true, "ctrl" | "control") => "⌃".to_owned(),
            (false, "cmd" | "super" | "meta" | "command") => "Super".to_owned(),
            (false, "alt" | "option") => "Alt".to_owned(),
            (false, "shift") => "Shift".to_owned(),
            (false, "ctrl" | "control") => "Ctrl".to_owned(),
            (true, "backspace") => "⌫".to_owned(),
            (_, "space") => "Space".to_owned(),
            (_, k) => {
                let mut c = k.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
            }
        };
        r = r.child(crate::widgets::cap(&label, p));
    }
    r
}

/// A path shown as a row's subtitle, with home written `~`.
pub fn tilde(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The toolbar: the page's title (drags the window).
pub fn toolbar(title: &str, p: &Palette) -> El {
    row().w_full().h(TOP_H).px(24.0).gap(14.0).center_y().window_drag().child(text(title).font(type_::PAGE_TITLE).color(p.text)).child(spacer())
}

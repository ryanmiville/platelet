//! The window's layout around the features: the header (the note's title), the note, the status
//! line, then the switcher or the command palette over everything while open, and the question
//! before a delete over that. At rest there is only the note, a dim title and the status line;
//! with the pointer over the window the title brightens and the header's buttons show (the
//! window dots at the left, of which only close works, and icons at the right), after Raycast Notes.

use rune::{Cx, El, Tx, col, row, text};
use rymi_ui::{Palette, icons, metrics, type_, widgets};

use crate::App;
use crate::shell::{WindowEvent, notes, window};
use crate::surfaces::{palette, settings, switcher};

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    s.shell.system_dark.set(cx.system_dark());
    rymi_ui::text_scale::set(s.core.prefs.text_size.scale());
    if settings::in_panel(s) {
        return rymi_feature_settings::view(s, cx);
    }
    let p = crate::shell::palette(s);
    let mut panel = col().key("panel").w_full().h_full().hover_group_pointer().child(header(s, &p)).child(rymi_feature_editor::body(s)).child(rymi_feature_editor::status(s));
    if let Some(layer) = rymi_feature_switcher::view(s) {
        panel = panel.child(layer);
    }
    for layer in [rymi_feature_palette::view(s), rymi_feature_confirm::view(s)].into_iter().flatten() {
        panel = panel.child(layer);
    }
    widgets::panel_surface(panel, &p)
}

fn header(s: &App, p: &Palette) -> El {
    let title = s.editor.doc().map_or("rymi", |d| d.title.as_str());
    let buttons = widgets::hover_buttons(p)
        .no_window_drag()
        .child(widgets::icon_button("commands", icons::COMMAND, "Commands (⌘K)", s.palette.is_open(), p).on_press(|s: &mut App, tx: &mut Tx| palette::open(s, String::new(), tx)))
        .child(widgets::icon_button("browse", icons::CARDS, "Notes (⌘P)", s.switcher.is_open(), p).on_press(|s: &mut App, tx: &mut Tx| switcher::open(s, String::new(), tx)))
        .child(widgets::icon_button("new", icons::PLUS, "New Note (⌘N)", false, p).on_press(|s: &mut App, tx: &mut Tx| notes::new_note(s, tx)));
    let dots = widgets::window_dots(p, |close| close.on_press(|s: &mut App, tx: &mut Tx| window(s, WindowEvent::Hide, tx))).no_window_drag();
    // As wide on both sides, so the title sits in the window's middle.
    let side = 108.0;
    row()
        .key("header")
        .w_full()
        .h(metrics::HEADER_HEIGHT)
        .px(metrics::HEADER_INSET)
        .center_y()
        .window_drag_only()
        .child(row().w(side).pl(6.0).child(dots))
        .child(row().grow(1.0).min_w(0.0).justify_center().child(text(title).key("title").font(type_::TITLE).color(p.tertiary_text).group_color(p.secondary_text).truncate()))
        .child(row().w(side).justify_end().child(buttons))
}

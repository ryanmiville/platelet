//! The window's layout around the features: the header (the note's title and the capsule of
//! New, Notes and Edit/Preview), the note, the foot (the status pill and Rycast's floating action
//! bar), and the switcher over everything while it's open.

use rune::{Cx, El, Tx, col, el, row, spacer, text};
use rymi_feature_editor::{Event, Phase, View};
use rymi_ui::{Palette, icons, metrics, type_, widgets};

use crate::App;
use crate::shell::{notes, palette};
use crate::surfaces::{editor, settings, switcher};

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    s.shell.system_dark.set(cx.system_dark());
    rymi_ui::text_scale::set(s.core.prefs.text_size.scale());
    if settings::in_panel(s) {
        return rymi_feature_settings::view(s, cx);
    }
    let p = palette(s);
    let mut panel = col().key("panel").w_full().h_full().child(header(s, &p)).child(widgets::rule(&p)).child(rymi_feature_editor::body(s)).child(foot(s, &p));
    if let Some(layer) = rymi_feature_switcher::view(s) {
        panel = panel.child(layer);
    }
    widgets::panel_surface(panel, &p)
}

fn header(s: &App, p: &Palette) -> El {
    let title = s.editor.doc().map_or("rymi", |d| d.title.as_str());
    let editing = s.editor.editing();
    let (toggle_icon, toggle_help) = if editing { (icons::EYE, "Preview (⌘E)") } else { (icons::PENCIL, "Edit (↵)") };
    let capsule = widgets::capsule(p)
        .no_window_drag()
        .child(widgets::icon_button("new", icons::PLUS, "New Note (⌘N)", false, p).on_press(|s: &mut App, tx: &mut Tx| notes::new_note(s, tx)))
        .child(widgets::icon_button("browse", icons::LIST, "Notes (⌘P)", s.switcher.is_open(), p).on_press(|s: &mut App, tx: &mut Tx| switcher::send(s, rymi_feature_switcher::Event::Open { query: String::new() }, tx)))
        .child(widgets::icon_button("toggle-view", toggle_icon, toggle_help, editing, p).on_press(|s: &mut App, tx: &mut Tx| editor::send(s, Event::Show(View::Toggle), Some(tx))));
    let side = 108.0;
    row()
        .key("header")
        .w_full()
        .h(metrics::HEADER_HEIGHT)
        .px(10.0)
        .center_y()
        .window_drag_only()
        .child(row().w(side).pl(6.0).gap(8.0).center_y().child(icons::draw(icons::NOTEBOOK, 16.0, p.secondary_text)))
        .child(row().grow(1.0).min_w(0.0).justify_center().child(text(title).key("title").font(type_::TITLE).color(p.text).truncate()))
        .child(row().w(side).justify_end().child(capsule))
}

fn foot(s: &App, p: &Palette) -> El {
    let hints: &[(&str, &str)] = match &s.editor.phase {
        Phase::Empty => &[("New Note", "⌘N")],
        Phase::Preview(_) => &[("Edit", "↵"), ("Notes", "⌘P"), ("New", "⌘N")],
        Phase::Edit(_) => &[("Preview", "⌘E"), ("Notes", "⌘P"), ("New", "⌘N")],
    };
    let bar = widgets::action_bar_with(hints, p, |n, hint| {
        hint.on_press(move |s: &mut App, tx: &mut Tx| match (n, s.editor.editing()) {
            (0, _) if s.editor.doc().is_none() => notes::new_note(s, tx),
            (0, _) => editor::send(s, Event::Show(View::Toggle), Some(tx)),
            (1, _) => switcher::send(s, rymi_feature_switcher::Event::Open { query: String::new() }, tx),
            _ => notes::new_note(s, tx),
        })
    });
    let band = row().w_full().px(metrics::BAR_INSET).pb(metrics::BAR_INSET).gap(8.0).center_y().child(rymi_feature_editor::status(s)).child(spacer()).child(bar);
    // Floats over the note's foot, as Rycast's bar floats over its rows.
    el().key("foot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(band)
}

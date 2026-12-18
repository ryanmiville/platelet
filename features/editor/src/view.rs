//! The note's body (the live-preview Vim editor) and its status pill (the Vim mode, the cursor's
//! line and column, half-typed keys, the word count).

use rune::{El, ScrollSpec, col, row, text};
use rune_kit::Markdown;
use rune_vim::{Mode, notation};
use rymi_ui::{Palette, icons, metrics, type_, widgets};

use crate::{EditorHost, FIELD_KEY, Phase, mode_name};

/// The window's body: the note in the live-preview editor, or the empty state.
pub fn body<S: EditorHost + 'static>(s: &S) -> El {
    let p = s.palette();
    let e = s.editor();
    match &e.phase {
        Phase::Empty => widgets::empty_state(icons::STICKY, "No Notes", "Press ⌘N, or run `rymi new`, to start one.", &p),
        Phase::Open(_) => {
            let field = e
                .field
                .view(rymi_ui::markdown::body(), |s: &mut S| &mut s.editor_mut().field)
                .key(FIELD_KEY)
                .label("Note")
                .w_full()
                .min_h(400.0)
                .color(p.text)
                .rich_style(rymi_ui::markdown::rich(&p))
                .code_padding(12.0, 8.0);
            page("note", tables(field, e.field.vim(), &p))
        }
    }
}

/// Each GFM table off the cursor drawn as a real table (Rycast's Markdown table: hairline frame,
/// tinted header, padded proportional cells) in a widget under the line before it, its source
/// concealed by [`rymi_notes::live`]. The text field reserves the widget's height, so carets,
/// hit-testing and the lines after it shift down with it.
fn tables(mut field: El, vim: &rune_vim::Vim, p: &Palette) -> El {
    let text = vim.text();
    let l = rymi_notes::live::live(text, vim.line_col().0);
    if l.tables.is_empty() {
        return field;
    }
    // Rycast's table, a little tighter so a table reads as part of the note's lines.
    let style = rymi_ui::markdown::style(p).table_cell_padding(12.0, 7.0);
    for (i, t) in l.tables.into_iter().enumerate() {
        let table = Markdown::new(&text[t.clone()]).render(&style).key(format!("table-{i}"));
        field = field.line_widget_auto(t.start.saturating_sub(1), table);
    }
    field
}

/// A scrolling page with the note's margins, leaving room for the action bar at its foot.
fn page(key: &str, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(col().w_full().min_w(0.0).px(metrics::PAGE_PADDING).pt(18.0).pb(metrics::FOOT_HEIGHT + 12.0).child(content))
}

fn mode_tint(m: Mode, p: &Palette) -> rune::Color {
    match m {
        Mode::Normal => p.accent,
        Mode::Insert => p.green,
        Mode::Replace => p.danger,
        Mode::Visual | Mode::VisualLine => p.purple,
    }
}

/// The pill at the foot's left: Vim's mode, pending keys, line:column and the word count.
pub fn status<S: EditorHost + 'static>(s: &S) -> El {
    let p = s.palette();
    let e = s.editor();
    let words = e.words();
    let words = format!("{words} word{}", if words == 1 { "" } else { "s" });
    match &e.phase {
        Phase::Empty => row(),
        Phase::Open(_) => {
            let vim = e.field.vim();
            let (line, column) = vim.line_col();
            let mut pill = widgets::status_pill("status", &p).child(widgets::badge(mode_name(vim.mode()), mode_tint(vim.mode(), &p)).key("vim-mode"));
            let pending = notation(vim.pending());
            if !pending.is_empty() {
                pill = pill.child(text(pending).font(type_::MONO_SMALL).color(p.text).key("vim-pending"));
            }
            pill.child(text(format!("{}:{}", line + 1, column + 1)).font(type_::MONO_SMALL).color(p.secondary_text)).child(text(words).font(type_::BAR).color(p.tertiary_text))
        }
    }
}

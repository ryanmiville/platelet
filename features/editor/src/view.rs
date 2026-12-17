//! The note's body (rendered, or the Vim editor) and its status pill (the Vim mode, the cursor's
//! line and column, half-typed keys, the word count).

use rune::{ScrollSpec, El, Tx, col, row, text};
use rune_kit::Markdown;
use rune_vim::{Mode, notation};
use rymi_ui::{Palette, icons, metrics, type_, widgets};

use crate::{EditorHost, Event, FIELD_KEY, Phase, mode_name};

/// The window's body: the note rendered, the editor, or the empty state.
pub fn body<S: EditorHost + 'static>(s: &S) -> El {
    let p = s.palette();
    let e = s.editor();
    match &e.phase {
        Phase::Empty => widgets::empty_state(icons::STICKY, "No Notes", "Press ⌘N, or run `rymi new`, to start one.", &p),
        Phase::Preview(doc) => {
            let md = if doc.saved.trim().is_empty() {
                text("Empty note. Press ↵ to write.").font(rymi_ui::markdown::body()).color(p.tertiary_text)
            } else {
                Markdown::new(e.text().to_owned())
                    .selectable(true)
                    .on_link_tx(|s: &mut S, url: &str, tx: &mut Tx| s.open_link(url, tx))
                    .on_task_tx(|s: &mut S, _block: &str, offset: usize, checked: bool, tx: &mut Tx| s.send_editor(Event::Task { offset, checked }, tx))
                    .render(&rymi_ui::markdown::style(&p))
            };
            page("preview", col().key("note").w_full().min_w(0.0).child(md))
        }
        Phase::Edit(_) => {
            let field = e
                .field
                .view(type_::editor(), |s: &mut S| &mut s.editor_mut().field)
                .key(FIELD_KEY)
                .label("Note")
                .w_full()
                .min_h(400.0)
                .color(p.text);
            page("source", field)
        }
    }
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

/// The pill at the foot's left: in the editor, Vim's mode, pending keys and line:column; in the
/// preview, the word count.
pub fn status<S: EditorHost + 'static>(s: &S) -> El {
    let p = s.palette();
    let e = s.editor();
    let words = e.words();
    let words = format!("{words} word{}", if words == 1 { "" } else { "s" });
    match &e.phase {
        Phase::Empty => row(),
        Phase::Preview(_) => widgets::status_pill("status", &p).pl(14.0).child(text(words).font(type_::BAR).color(p.secondary_text)),
        Phase::Edit(_) => {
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

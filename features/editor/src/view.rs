//! The note's body (the live-preview Vim editor) and its status line (the Vim mode, half-typed
//! keys, and the cursor's line and column and the word count, which Settings can hide).

use rune::{El, LineFill, ScrollSpec, col, row, text};
use rune_kit::Markdown;
use rune_kit::syntax::Highlighter;
use rune_vim::{Mode, notation};
use rymi_ui::{Palette, icons, metrics, type_, widgets};

use crate::{EditorHost, Event, FIELD_KEY, PAGE_KEY, Pasted, Phase, mode_name};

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
                .code_padding(12.0, 8.0)
                .on_input_paste(|s: &mut S, content, tx| match pasted(content) {
                    Some(p) => {
                        s.send_editor(Event::Paste(p), tx);
                        true
                    }
                    None => false,
                });
            let vim = e.field.vim();
            let l = rymi_notes::live::live(vim.text(), vim.line_col().0);
            let field = highlighted(field, vim.text(), &l.code, &p);
            let field = diagrams(tables(field, vim.text(), l.tables, &p), vim.text(), l.diagrams, &p);
            let field = pictures(s, field, l.images, &p);
            let field = crate::flash::paint(field, vim.text(), &e.flash, &p);
            let field = bars(field, vim.text(), &e.names, &p);
            page(PAGE_KEY, with_names(field, &e.names, &p), !e.names.is_empty())
        }
    }
}

/// Fenced code coloured by its language, the cursor in it or not: Rune's built-in lexers (80
/// languages; others get a general one), whose output is cached per block, so a keystroke lexes
/// only the block it is in.
fn highlighted(field: El, text: &str, code: &[rymi_notes::live::CodeBlock], p: &Palette) -> El {
    if code.is_empty() {
        return field;
    }
    let (lexer, theme) = (Highlighter::builtin(), rymi_ui::markdown::syntax(p));
    let spans: Vec<_> = code.iter().flat_map(|c| theme.spans(&lexer.highlight(Some(&c.lang), &text[c.source.clone()]), c.source.start)).collect();
    field.decorations(spans)
}

/// Each GFM table off the cursor drawn as a real table (Rycast's Markdown table: hairline frame,
/// tinted header, padded proportional cells) in a widget under the line before it, its source
/// concealed by [`rymi_notes::live`]. The text field reserves the widget's height, so carets,
/// hit-testing and the lines after it shift down with it.
fn tables(mut field: El, text: &str, tables: Vec<std::ops::Range<usize>>, p: &Palette) -> El {
    if tables.is_empty() {
        return field;
    }
    // Rycast's table, a little tighter so a table reads as part of the note's lines.
    let style = rymi_ui::markdown::style(p).table_cell_padding(12.0, 7.0);
    for (i, t) in tables.into_iter().enumerate() {
        let table = Markdown::new(&text[t.clone()]).render(&style).key(format!("table-{i}"));
        field = field.line_widget_auto(t.start.saturating_sub(1), table);
    }
    field
}

/// Each ```` ```mermaid ```` block off the cursor drawn as its diagram
/// ([`rymi_ui::markdown::diagram`], Rune's native renderer) under the line before it, its fences
/// and source concealed, as a table's are; a diagram Rune can't draw shows as a code block.
fn diagrams(mut field: El, text: &str, diagrams: Vec<rymi_notes::live::Diagram>, p: &Palette) -> El {
    for (i, d) in diagrams.into_iter().enumerate() {
        let src = &text[d.source.clone()];
        let el = rune_kit::mermaid::render_with_hover(src, &rymi_ui::markdown::diagram(p), rune_kit::mermaid::Hover::Off, p.accent)
            .unwrap_or_else(|| Markdown::new(&text[d.bytes.clone()]).render(&rymi_ui::markdown::style(p)))
            .key(format!("diagram-{i}"));
        field = field.line_widget_auto(d.bytes.start.saturating_sub(1), col().w_full().py(6.0).child(el));
    }
    field
}

/// The pictures on the clipboard, if it holds any: image files copied in a file manager, else
/// an image. Text with neither pastes as text.
fn pasted(content: &rune::ClipboardContent) -> Option<Pasted> {
    let files: Vec<_> = content.files().iter().filter(|f| rymi_notes::attach::image_ext(f).is_some()).cloned().collect();
    if !files.is_empty() {
        return Some(Pasted::Files(files));
    }
    content.image().map(|i| Pasted::Png(i.png().to_vec()))
}

/// Each image line's picture in a widget under its line ([`rymi_notes::live::Picture`]), its
/// source concealed off the cursor's line. Until it decodes, or when it can't, its alt text (or
/// source) stands in.
fn pictures<S: EditorHost + 'static>(s: &S, mut field: El, images: Vec<rymi_notes::live::Picture>, p: &Palette) -> El {
    for (i, pic) in images.into_iter().enumerate() {
        let image = s.picture(&pic.src);
        let shown = image.as_ref().filter(|i| i.is_ready() && i.error().is_none()).and_then(|i| Some((i.size()?, i)));
        let child = match shown {
            Some((size, image)) => widgets::picture(image, size),
            None => {
                let failed = image.as_ref().is_none_or(|i| i.error().is_some());
                widgets::missing_picture(if pic.alt.is_empty() { &pic.src } else { &pic.alt }, failed, p)
            }
        };
        field = field.line_widget_auto(pic.at, child.key(format!("picture-{i}")));
    }
    field
}

/// Extra room at the page's left while agents' names show there.
pub(crate) const GUTTER: f32 = 52.0;

/// A thin muted bar beside each run of lines an agent wrote, in the margin.
fn bars(mut field: El, text: &str, names: &[crate::Name], p: &Palette) -> El {
    for n in names {
        let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        let (Some(&a), end) = (starts.get(n.lines.start), starts.get(n.lines.end).map_or(text.len(), |&e| e.saturating_sub(1))) else { continue };
        field = field.line_fill(LineFill::new(a, end.max(a + 1).min(text.len().max(a))).left_bar(2.0, p.tertiary_text.alpha(0.45)).outset_x(12.0));
    }
    field
}

/// The field with each agent's name, muted, in the margin at the first line of the run it wrote
/// (once that line is laid out), as grim's line authors (`anomalyco/grim` `native/crates/app/src/authors.rs`).
fn with_names(field: El, names: &[crate::Name], p: &Palette) -> El {
    if names.is_empty() {
        return field;
    }
    let width = GUTTER + metrics::PAGE_PADDING - 28.0;
    let labels = names.iter().enumerate().filter_map(|(i, n)| {
        let y = n.y?;
        Some(text(n.name.clone()).key(format!("author-{i}")).font(type_::CAPTION).color(p.tertiary_text).w(width).truncate().absolute(-(GUTTER + metrics::PAGE_PADDING) + 10.0, y + 2.0))
    });
    col().w_full().child(field).children(labels)
}

/// How far the page's edges fade, which the cursor's row keeps clear of.
pub(crate) const EDGE: f32 = 24.0;

/// A scrolling page with the note's margins (wider at the left while agents' names show there),
/// fading out into the header and the status line.
fn page(key: &str, content: El, gutter: bool) -> El {
    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(EDGE)
        .scroll_margin(EDGE)
        .child(col().w_full().min_w(0.0).px(metrics::PAGE_PADDING).pl(metrics::PAGE_PADDING + if gutter { GUTTER } else { 0.0 }).pt(10.0).pb(EDGE).child(content))
}

fn mode_tint(m: Mode, p: &Palette) -> rune::Color {
    match m {
        Mode::Normal => p.accent,
        Mode::Insert => p.green,
        Mode::Replace => p.danger,
        Mode::Visual | Mode::VisualLine => p.purple,
    }
}

/// The line at the window's foot: Vim's mode and pending keys, then, dim, line:column and the
/// word count unless they're hidden.
pub fn status<S: EditorHost + 'static>(s: &S) -> El {
    let p = s.palette();
    let e = s.editor();
    let line = row().key("status").w_full().h(metrics::STATUS_HEIGHT).px(metrics::PAGE_PADDING).pb(6.0).gap(10.0).center_y();
    if matches!(e.phase, Phase::Empty) {
        return line;
    }
    let vim = e.field.vim();
    let mut line = line.child(widgets::badge(mode_name(vim.mode()), mode_tint(vim.mode(), &p)).key("vim-mode"));
    let pending = notation(vim.pending());
    if !pending.is_empty() {
        line = line.child(text(pending).font(type_::MONO_SMALL).color(p.text).key("vim-pending"));
    }
    if !s.counts() {
        return line;
    }
    let (at, column) = vim.line_col();
    let words = e.words();
    let words = format!("{words} word{}", if words == 1 { "" } else { "s" });
    line.child(text(format!("{}:{}", at + 1, column + 1)).font(type_::MONO_SMALL).color(p.tertiary_text)).child(text(words).font(type_::BAR).color(p.tertiary_text))
}

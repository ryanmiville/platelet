//! How a note's Markdown looks rendered: Rune Kit's renderer (CommonMark plus GitHub's tables,
//! task lists, strikethrough and autolinks, code fences coloured by language) styled as Rycast
//! styles its Markdown (`ryanmiville/rycast` `apps/desktop/src/launcher/markdown.rs`, after
//! Raycast's detail view): large bold headings, roomy paragraphs, accent bullets, links and task
//! boxes, and tables in a hairline frame with a tinted header row.

use rune::TextStyle;
use rune_kit::MarkdownStyle;
use rune_kit::syntax::{Syntax, SyntaxTheme};

use crate::Palette;
use crate::text_scale::scaled;

/// Body text: larger than a row's, as Raycast's note text is.
pub const BODY: TextStyle = TextStyle::new(15.0, 400.0).lh(22.0);

/// [`BODY`] at the text size Settings chose.
pub fn body() -> TextStyle {
    scaled(BODY)
}

/// The renderer's look, from the palette, at the text size Settings chose.
pub fn style(p: &Palette) -> MarkdownStyle {
    MarkdownStyle::neutral(p.dark)
        .text(p.text)
        // Rune Kit draws list markers in `muted`: Raycast's bullets are the accent.
        .muted(p.accent)
        .heading_color(p.text)
        .link(p.accent)
        .link_underline(p.accent.alpha(0.0))
        .inline_code_bg(p.control)
        .code_block(p.control, p.separator)
        .syntax_theme(syntax(p))
        .code_margin(4.0, 14.0)
        .quote_rule(p.separator)
        .rule(p.separator)
        .body_font(body())
        .heading_font(1, scaled(TextStyle::new(26.0, 700.0).lh(32.0)))
        .heading_font(2, scaled(TextStyle::new(20.0, 700.0).lh(26.0)))
        .heading_font(3, scaled(TextStyle::new(17.0, 650.0).lh(22.0)))
        .heading_font(4, scaled(TextStyle::new(15.0, 650.0).lh(21.0)))
        .heading_margin(1, 4.0, 10.0)
        .heading_margin(2, 22.0, 10.0)
        .heading_margin(3, 18.0, 8.0)
        .heading_margin(4, 14.0, 6.0)
        .paragraph_margin(0.0, 12.0)
        .list(26.0, 10.0)
        .list_margin(4.0, 12.0)
        .strong_weight(650.0)
        .task_checkbox(16.0, 5.0, 2.0, None, p.accent, p.raised.alpha(1.0), rune::Color::TRANSPARENT, p.accent)
        .table(p.border, p.control)
        .table_outline(Some(p.border))
        .table_column_rules(Some(p.border))
        .table_header_text(p.text)
        .table_header_weight(600.0)
        .table_cell_padding(10.0, 10.0)
        .table_full_width(true)
        .table_margin(8.0, 12.0)
}

/// Code's token colours, in the note's code blocks and in anything [`style`] renders: Rune Kit's
/// muted hues for the appearance.
pub fn syntax(p: &Palette) -> SyntaxTheme {
    // Rune Kit's shell-word ink reads as disabled text in light mode.
    SyntaxTheme::neutral(p.dark).with(Syntax::Variable, p.text)
}

/// The live-preview editor's rich marks and blocks (inline code, links, quotes, code blocks),
/// matching [`style`].
pub fn rich(p: &Palette) -> rune::RichStyle {
    rune::RichStyle { code_fg: None, code_bg: p.control, code_block_bg: p.control, link: p.accent, quote_bar: p.separator, marker: Some(p.accent) }
}

/// How a ```` ```mermaid ```` diagram looks (the "quiet cards" look): no frame of its own, nodes
/// as cards like a table's (a faint fill, the hairline), edges and their labels in secondary
/// grey, at the note's text size. Rune draws it natively (`rune_kit::mermaid`), so it follows the
/// palette and stays crisp.
pub fn diagram(p: &Palette) -> rune_kit::mermaid::DiagramStyle {
    use rune::Color;
    let mut s = rune_kit::mermaid::DiagramStyle::neutral(p.dark)
        .min_scale(0.7)
        .flowchart_geometry(rune_kit::mermaid::FlowchartGeometry::default().rect_min_size([96.0, 38.0]).rect_padding([16.0, 9.0]).rect_radius(9.0).node_spacing(28.0).rank_spacing(48.0));
    s.text = p.text;
    s.muted = p.secondary_text;
    s.surface = Color::TRANSPARENT;
    s.surface_border = Color::TRANSPARENT;
    s.node_fill = if p.dark { p.text.alpha(0.06) } else { p.raised };
    s.node_border = p.border;
    s.line = p.secondary_text;
    s.cluster_fill = p.text.alpha(if p.dark { 0.03 } else { 0.025 });
    s.note_fill = p.control;
    s.note_border = p.border;
    s.font = scaled(TextStyle::new(14.0, 500.0).lh(19.0));
    s.max_width = 552.0;
    s
}

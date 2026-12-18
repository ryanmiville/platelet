//! Live preview: how the editor draws a note's Markdown source as rendered Markdown while it is
//! edited, the way Obsidian's Live Preview does. The cursor's line shows its source (the syntax
//! dimmed); every other line hides its syntax (`**`, `# `, `[`…`](url)`) and draws what it
//! means (bold, a heading, a link, a bullet, a checkbox). The text itself never changes, so Vim's
//! motions work on the plain Markdown.
//!
//! Headless: [`live`] says which byte ranges are hidden, drawn as other text, or styled, and what
//! each line is; the editor maps that onto its text field. A small line-by-line scanner, not a
//! full CommonMark parser: it covers what notes use (ATX headings, lists, tasks, quotes, fenced
//! code, rules, GFM tables, emphasis, strikethrough, code spans and links) and leaves the rest as
//! typed.

use std::ops::Range;

/// What a line is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Text,
    /// `#` to `######`.
    Heading(u8),
    /// `> `.
    Quote,
    /// Inside a fenced code block, or one of its fences.
    Code,
}

/// How a range of the text is styled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Strike,
    Code,
    Link(String),
    /// Syntax on the cursor's line, and table pipes: shown, but quiet.
    Dim,
    /// A checked task's text.
    Done,
    /// A table row: monospace, so its columns line up.
    Grid,
    /// A list bullet or task box, drawn rendered.
    Marker,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    /// One per `\n`-separated line.
    pub lines: Vec<Line>,
    /// Sorted by start; ranges may nest (a link inside bold).
    pub styles: Vec<(Range<usize>, Style)>,
    /// Syntax not drawn at all.
    pub hidden: Vec<Range<usize>>,
    /// Syntax drawn as other text (`- ` as `• `, `- [ ] ` as a box).
    pub shown_as: Vec<(Range<usize>, String)>,
}

/// The bullet a list item's `- ` is drawn as.
pub const BULLET: &str = "•  ";
/// What an open task's `- [ ] ` is drawn as.
pub const OPEN_TASK: &str = "☐  ";
/// What a checked task's `- [x] ` is drawn as.
pub const DONE_TASK: &str = "☑  ";

/// The note's live preview with the cursor on line `cursor_line` (counted from 0).
pub fn live(text: &str, cursor_line: usize) -> Live {
    let mut out = Live::default();
    let mut fence: Option<&str> = None;
    let mut table: Option<Table> = None;
    let mut start = 0;
    let all: Vec<&str> = text.split('\n').collect();
    for (n, &line) in all.iter().enumerate() {
        let here = n == cursor_line;
        let range = start..start + line.len();
        start = range.end + 1;
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();

        // Fenced code: the fences hide off the cursor's line, leaving the block's padding.
        if let Some(open) = fence {
            if indent < 4 && trimmed.starts_with(open) && trimmed[open.len()..].trim().is_empty() {
                fence = None;
                hide_line(&mut out, &range, here);
            }
            out.lines.push(Line::Code);
            continue;
        }
        if indent < 4 && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            fence = Some(&trimmed[..3]);
            hide_line(&mut out, &range, here);
            out.lines.push(Line::Code);
            continue;
        }

        // GFM tables: a `|` row over a `| --- |` rule, and the `|` rows under it.
        if table.as_ref().is_some_and(|t| n >= t.end) {
            table = None;
        }
        if table.is_none() && indent < 4 && trimmed.starts_with('|') {
            table = Table::at(text, &all, n, range.start);
        }
        if let Some(t) = &table {
            t.row(text, &mut out, n, range.clone(), here);
            out.lines.push(Line::Text);
            continue;
        }

        let mut kind = Line::Text;
        let mut body = range.start;
        let mut task_done = false;
        if let Some(level) = heading(trimmed) {
            kind = Line::Heading(level);
            let marks = indent + level as usize;
            let prefix = range.start..range.start + (marks + 1).min(line.len());
            syntax(&mut out, prefix.clone(), here);
            body = prefix.end;
        } else if is_rule(trimmed) {
            // Rune's text field draws a rule only on an empty line, so `---` stays, quiet.
            out.styles.push((range.clone(), Style::Dim));
            out.lines.push(Line::Text);
            continue;
        } else if let Some(rest) = trimmed.strip_prefix('>') {
            kind = Line::Quote;
            let len = indent + 1 + usize::from(rest.starts_with(' '));
            syntax(&mut out, range.start..range.start + len, here);
            body = range.start + len;
        } else if let Some((marker, task)) = list_item(trimmed) {
            let m = range.start + indent;
            match task {
                Some(done) => {
                    let end = (m + marker + 4).min(range.end);
                    task_done = done;
                    if here {
                        out.styles.push((m + marker..end - 1, Style::Dim));
                    } else {
                        out.shown_as.push((m..end, if done { DONE_TASK } else { OPEN_TASK }.to_owned()));
                        out.styles.push((m..end, Style::Marker));
                    }
                    body = end;
                }
                None => {
                    if !here {
                        out.shown_as.push((m..m + marker, BULLET.to_owned()));
                        out.styles.push((m..m + marker, Style::Marker));
                    }
                    body = m + marker;
                }
            }
        }
        if task_done && body < range.end {
            out.styles.push((body..range.end, Style::Done));
        }
        inline(text, body.min(range.end)..range.end, here, &mut out);
        out.lines.push(kind);
    }
    out.styles.sort_by_key(|(r, _)| r.start);
    out.hidden.sort_by_key(|r| r.start);
    out.shown_as.sort_by_key(|(r, _)| r.start);
    out
}

/// Syntax: hidden off the cursor's line, dimmed on it.
fn syntax(out: &mut Live, r: Range<usize>, here: bool) {
    if r.is_empty() {
        return;
    }
    if here {
        out.styles.push((r, Style::Dim));
    } else {
        out.hidden.push(r);
    }
}

fn hide_line(out: &mut Live, r: &Range<usize>, here: bool) {
    syntax(out, r.clone(), here);
}

fn heading(t: &str) -> Option<u8> {
    let n = t.bytes().take_while(|&b| b == b'#').count();
    let after = t.as_bytes().get(n);
    ((1..=6).contains(&n) && matches!(after, None | Some(b' ' | b'\t'))).then_some(n as u8)
}

fn is_rule(t: &str) -> bool {
    let t = t.trim_end();
    let Some(c) = t.chars().next() else { return false };
    matches!(c, '-' | '*' | '_') && t.chars().filter(|&x| x == c).count() >= 3 && t.chars().all(|x| x == c || x == ' ')
}

fn is_table_rule(t: &str) -> bool {
    t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

/// A GFM table, drawn the way render-markdown.nvim draws one: every row an aligned grid, the
/// `| --- |` rule a line of `─`, and the cursor's row as typed. Monospace, so `│`s line up.
struct Table {
    /// The line of its `| --- |` rule.
    rule: usize,
    /// The line after its last row.
    end: usize,
    /// Each column's width in drawn chars, and how it aligns.
    cols: Vec<(usize, Align)>,
}

impl Table {
    /// The table whose header row is line `n` (starting at byte `start`), if `n + 1` is its rule.
    fn at(text: &str, lines: &[&str], n: usize, start: usize) -> Option<Table> {
        let rule = lines.get(n + 1)?.trim();
        if !(rule.starts_with('|') && is_table_rule(rule)) {
            return None;
        }
        let aligns: Vec<Align> = cells(rule)
            .iter()
            .map(|c| {
                let c = rule[c.clone()].trim();
                match (c.starts_with(':'), c.ends_with(':')) {
                    (true, true) => Align::Center,
                    (false, true) => Align::Right,
                    _ => Align::Left,
                }
            })
            .collect();
        let mut cols: Vec<(usize, Align)> = aligns.iter().map(|&a| (1, a)).collect();
        let (mut at, mut end) = (start, n);
        for (i, line) in lines.iter().enumerate().skip(n) {
            let t = line.trim_start();
            if !t.starts_with('|') || line.len() - t.len() >= 4 {
                break;
            }
            if i != n + 1 {
                for (c, r) in cells(line).into_iter().enumerate() {
                    let r = trim(line, r);
                    let w = drawn_width(text, r.start + at..r.end + at);
                    match cols.get_mut(c) {
                        Some(col) => col.0 = col.0.max(w),
                        None => cols.push((w.max(1), Align::Left)),
                    }
                }
            }
            at += line.len() + 1;
            end = i + 1;
        }
        Some(Table { rule: n + 1, end, cols })
    }

    /// Line `n`'s ranges: as typed (pipes quiet) on the cursor's line, else a grid row.
    fn row(&self, text: &str, out: &mut Live, n: usize, range: Range<usize>, here: bool) {
        let line = &text[range.clone()];
        let at = |i: usize| range.start + i;
        out.styles.push((range.clone(), Style::Grid));
        let pipes = pipes(line);
        if here {
            for &p in &pipes {
                out.styles.push((at(p)..at(p + 1), Style::Dim));
            }
            if n == self.rule {
                out.styles.push((range.clone(), Style::Dim));
            } else {
                inline(text, range, true, out);
            }
            return;
        }
        let last = pipes.len() - 1;
        let open = line.len() > pipes[last] + 1 && !line[pipes[last] + 1..].trim().is_empty();
        if n == self.rule {
            // `├────┼────┤`: each cell's dashes go on the pipe after it.
            out.styles.push((range.clone(), Style::Dim));
            for (i, &p) in pipes.iter().enumerate() {
                let mut s = String::new();
                if i > 0 {
                    s.push_str(&dashes(self.width(i - 1)));
                    if p > pipes[i - 1] + 1 {
                        out.hidden.push(at(pipes[i - 1] + 1)..at(p));
                    }
                }
                let closes = i == last && !open;
                s.push(match i {
                    0 => '├',
                    _ if closes && i >= self.cols.len() => '┤',
                    _ => '┼',
                });
                if closes {
                    for c in i..self.cols.len() {
                        s.push_str(&dashes(self.width(c)));
                        s.push(if c + 1 == self.cols.len() { '┤' } else { '┼' });
                    }
                }
                out.shown_as.push((at(p)..at(p + 1), s));
            }
            if line.len() > pipes[last] + 1 {
                out.hidden.push(at(pipes[last] + 1)..range.end);
            }
            return;
        }
        // `│ a   │ b │`: each pipe carries the padding on either side of it.
        let cells = cells(line);
        let pad = |c: usize| -> (usize, usize) {
            let r = trim(line, cells[c].clone());
            let room = self.width(c).saturating_sub(drawn_width(text, at(r.start)..at(r.end)));
            match self.cols.get(c).map_or(Align::Left, |c| c.1) {
                Align::Left => (0, room),
                Align::Right => (room, 0),
                Align::Center => (room / 2, room - room / 2),
            }
        };
        for (i, &p) in pipes.iter().enumerate() {
            let mut s = String::new();
            if i > 0 {
                s.push_str(&" ".repeat(pad(i - 1).1 + 1));
            }
            s.push('│');
            if i < last || open {
                s.push_str(&" ".repeat(pad(i).0 + 1));
            } else {
                s.push_str(&self.missing(i));
            }
            out.styles.push((at(p)..at(p + 1), Style::Dim));
            out.shown_as.push((at(p)..at(p + 1), s));
        }
        if !open && line.len() > pipes[last] + 1 {
            out.hidden.push(at(pipes[last] + 1)..range.end);
        }
        for (c, r) in cells.iter().enumerate() {
            let body = trim(line, r.clone());
            for gap in [r.start..body.start, body.end..r.end] {
                if !gap.is_empty() {
                    out.hidden.push(at(gap.start)..at(gap.end));
                }
            }
            if body.is_empty() {
                continue;
            }
            if n + 1 == self.rule {
                out.styles.push((at(body.start)..at(body.end), Style::Bold));
            }
            let hidden = out.hidden.len();
            inline(text, at(body.start)..at(body.end), false, out);
            // A last cell with no closing pipe: its padding and `│` after its last drawn char.
            if open && c == cells.len() - 1 {
                let shown = |i: usize| !out.hidden[hidden..].iter().any(|h| h.contains(&at(i)));
                if let Some((i, ch)) = line[body.clone()].char_indices().rev().map(|(i, ch)| (body.start + i, ch)).find(|&(i, _)| shown(i)) {
                    let tail = at(i)..at(i + ch.len_utf8());
                    out.shown_as.push((tail, format!("{ch}{} │{}", " ".repeat(pad(c).1), self.missing(c + 1))));
                }
            }
        }
    }

    /// Empty cells for the columns from `from` on, after a short row's closing `│`.
    fn missing(&self, from: usize) -> String {
        (from..self.cols.len()).map(|c| format!("{}│", " ".repeat(self.width(c) + 2))).collect()
    }

    fn width(&self, c: usize) -> usize {
        self.cols.get(c).map_or(1, |c| c.0)
    }
}

fn dashes(width: usize) -> String {
    "─".repeat(width + 2)
}

/// The byte offsets of a row's unescaped `|`s.
fn pipes(line: &str) -> Vec<usize> {
    let b = line.as_bytes();
    (0..b.len()).filter(|&i| b[i] == b'|' && (i == 0 || b[i - 1] != b'\\')).collect()
}

/// A row's cells: between its pipes, and after the last one if anything is there.
fn cells(line: &str) -> Vec<Range<usize>> {
    let p = pipes(line);
    let mut out: Vec<Range<usize>> = p.windows(2).map(|w| w[0] + 1..w[1]).collect();
    if let Some(&last) = p.last()
        && !line[last + 1..].trim().is_empty()
    {
        out.push(last + 1..line.len());
    }
    out
}

/// `r` in `line` without its surrounding whitespace.
fn trim(line: &str, r: Range<usize>) -> Range<usize> {
    let s = &line[r.clone()];
    let lead = s.len() - s.trim_start().len();
    let body = s.trim();
    r.start + lead..r.start + lead + body.len()
}

/// How many chars `r` draws as once its inline syntax hides (one per char; wide glyphs are off).
fn drawn_width(text: &str, r: Range<usize>) -> usize {
    let mut l = Live::default();
    inline(text, r.clone(), false, &mut l);
    let hidden: usize = l.hidden.iter().map(|h| text[h.clone()].chars().count()).sum();
    text[r].chars().count().saturating_sub(hidden)
}

/// A list item's marker length (`- `, `* `, `+ `) and, for a task, whether it is checked.
fn list_item(t: &str) -> Option<(usize, Option<bool>)> {
    let b = t.as_bytes();
    if !(matches!(b.first(), Some(b'-' | b'*' | b'+')) && b.get(1) == Some(&b' ')) {
        return None;
    }
    let task = match b.get(2..5) {
        Some(b"[ ]") => Some(false),
        Some(b"[x]" | b"[X]") => Some(true),
        _ => None,
    };
    let task = task.filter(|_| matches!(b.get(5), None | Some(b' ')));
    Some((2, task))
}

/// Inline syntax in `r`: code spans, links, emphasis and strikethrough.
fn inline(text: &str, r: Range<usize>, here: bool, out: &mut Live) {
    let s = &text[r.clone()];
    let b = s.as_bytes();
    let at = |i: usize| r.start + i;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if i + 1 < b.len() && b[i + 1].is_ascii_punctuation() => {
                syntax(out, at(i)..at(i + 1), here);
                i += 2;
            }
            b'`' => {
                let ticks = b[i..].iter().take_while(|&&c| c == b'`').count();
                let fence = &s[i..i + ticks];
                match s[i + ticks..].find(fence).map(|j| i + ticks + j) {
                    Some(close) if close > i + ticks => {
                        syntax(out, at(i)..at(i + ticks), here);
                        out.styles.push((at(i + ticks)..at(close), Style::Code));
                        syntax(out, at(close)..at(close + ticks), here);
                        i = close + ticks;
                    }
                    _ => i += ticks,
                }
            }
            b'[' => match link(s, i) {
                Some((text_end, url_end, url)) => {
                    syntax(out, at(i)..at(i + 1), here);
                    out.styles.push((at(i + 1)..at(text_end), Style::Link(url)));
                    inline(text, at(i + 1)..at(text_end), here, out);
                    syntax(out, at(text_end)..at(url_end), here);
                    i = url_end;
                }
                None => i += 1,
            },
            b'<' if s[i + 1..].starts_with("http") => match s[i..].find('>') {
                Some(j) if !s[i..i + j].contains(' ') => {
                    syntax(out, at(i)..at(i + 1), here);
                    out.styles.push((at(i + 1)..at(i + j), Style::Link(s[i + 1..i + j].to_owned())));
                    syntax(out, at(i + j)..at(i + j + 1), here);
                    i += j + 1;
                }
                _ => i += 1,
            },
            b'h' if (i == 0 || !b[i - 1].is_ascii_alphanumeric()) && (s[i..].starts_with("https://") || s[i..].starts_with("http://")) => {
                let len = s[i..].find(|c: char| c.is_whitespace() || c == ')').unwrap_or(s.len() - i);
                let url = s[i..i + len].trim_end_matches(['.', ',', ';', ':', '!', '?']);
                out.styles.push((at(i)..at(i + url.len()), Style::Link(url.to_owned())));
                i += len;
            }
            c @ (b'*' | b'_' | b'~') => {
                let run = b[i..].iter().take_while(|&&x| x == c).count();
                let width = match (c, run) {
                    (b'~', 2) => 2,
                    (b'~', _) => {
                        i += run;
                        continue;
                    }
                    (_, 1) => 1,
                    _ => 2,
                };
                // `_` only opens at a word's start (`snake_case` stays as typed).
                let opens = b.get(i + width).is_some_and(|n| !n.is_ascii_whitespace()) && (c != b'_' || i == 0 || !b[i - 1].is_ascii_alphanumeric());
                match opens.then(|| close(s, i + width, c, width)).flatten() {
                    Some(end) => {
                        let style = match (c, width) {
                            (b'~', _) => Style::Strike,
                            (_, 1) => Style::Italic,
                            _ => Style::Bold,
                        };
                        syntax(out, at(i)..at(i + width), here);
                        out.styles.push((at(i + width)..at(end), style));
                        inline(text, at(i + width)..at(end), here, out);
                        syntax(out, at(end)..at(end + width), here);
                        i = end + width;
                    }
                    None => i += run,
                }
            }
            _ => i += s[i..].chars().next().map_or(1, char::len_utf8),
        }
    }
}

/// Where emphasis opened at `from` with `width` `c`s closes: a run of exactly `width` after a
/// non-space, not inside a code span.
fn close(s: &str, from: usize, c: u8, width: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = from;
    while i < b.len() {
        if b[i] == b'`' {
            let ticks = b[i..].iter().take_while(|&&x| x == b'`').count();
            match s[i + ticks..].find(&s[i..i + ticks]) {
                Some(j) => i += ticks + j + ticks,
                None => i += ticks,
            }
            continue;
        }
        if b[i] == c {
            let run = b[i..].iter().take_while(|&&x| x == c).count();
            let after_ok = c != b'_' || b.get(i + run).is_none_or(|n| !n.is_ascii_alphanumeric());
            if run == width && i > from && !b[i - 1].is_ascii_whitespace() && after_ok {
                return Some(i);
            }
            // `***bold italic***`: a longer run closes the outer emphasis too.
            if run > width && i > from && !b[i - 1].is_ascii_whitespace() && width == 2 {
                return Some(i + run - width);
            }
            i += run;
            continue;
        }
        i += 1;
    }
    None
}

/// A `[text](url)` link at `i`: where its text ends, where the whole link ends, and the url.
fn link(s: &str, i: usize) -> Option<(usize, usize, String)> {
    if i > 0 && s.as_bytes()[i - 1] == b'!' {
        return None;
    }
    let text_end = i + 1 + s[i + 1..].find(']')?;
    if text_end == i + 1 || !s[text_end + 1..].starts_with('(') {
        return None;
    }
    let url_start = text_end + 2;
    let url_end = url_start + s[url_start..].find(')')?;
    let url = s[url_start..url_end].split_whitespace().next().unwrap_or("").to_owned();
    Some((text_end, url_end + 1, url))
}

/// The line (counted from 0) that byte `offset` is on.
pub fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset.min(text.len())].iter().filter(|&&b| b == b'\n').count()
}

/// The link at byte `offset`, if the cursor is on one.
pub fn link_at(text: &str, offset: usize) -> Option<String> {
    let line = line_of(text, offset);
    live(text, usize::MAX).styles.into_iter().find_map(|(r, s)| match s {
        // Anywhere from its `[` to its `)` on the cursor's line, where the syntax shows.
        Style::Link(url) if r.start <= offset + 1 && offset <= r.end + url.len() + 2 && line_of(text, r.start) == line => Some(url),
        _ => None,
    })
}

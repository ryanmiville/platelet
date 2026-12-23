//! Titles. A note's file name (without `.md`) is its title. A note the user hasn't named (still
//! `Untitled`, `Untitled 2`, … as [`crate::Store::create`] claimed it) shows its first line of
//! visible text instead, with the Markdown markers dropped. After Tinycast's `NoteTitle`
//! (`Tinycast/Features/Notes/Model/NoteTitle.swift`).

/// The name new notes get, numbered after the first.
pub const UNTITLED: &str = "Untitled";
/// The longest derived title: no row or title bar carries a paragraph.
const MAX_CHARS: usize = 120;

/// Whether `stem` is a name `create` claimed rather than one the user gave.
pub fn is_untitled(stem: &str) -> bool {
    match stem.strip_prefix(UNTITLED) {
        Some("") => true,
        Some(rest) => rest.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// What every surface shows for the note `stem` holding `text`.
pub fn display(stem: &str, text: &str) -> String {
    if crate::store::is_file_id(stem) {
        return file_title(stem);
    }
    if !is_untitled(stem) {
        return stem.to_owned();
    }
    derived(text).unwrap_or_else(|| stem.to_owned())
}

/// A Markdown file outside the notes folder, as rymi names it: its folder and file name
/// (`rycast/README.md`), since many folders hold a README.
pub fn file_title(path: &str) -> String {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(path);
    match p.parent().and_then(|d| d.file_name()).and_then(|d| d.to_str()) {
        Some(dir) => format!("{dir}/{name}"),
        None => name.to_owned(),
    }
}

/// The first line of `text` that carries visible text, without its Markdown markers. Skips
/// blank lines, rules and code fences.
pub fn derived(text: &str) -> Option<String> {
    let mut fenced = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if t.is_empty() || is_rule(t) {
            continue;
        }
        let plain = if fenced { t.to_owned() } else { strip_inline(strip_block(t)) };
        let plain = plain.trim();
        if plain.is_empty() {
            continue;
        }
        return Some(plain.chars().take(MAX_CHARS).collect());
    }
    None
}

fn is_rule(t: &str) -> bool {
    let c: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
    c.len() >= 3 && matches!(c[0], '-' | '*' | '_') && c.iter().all(|&x| x == c[0])
}

/// Drops a line's block markers: headings, quotes, list bullets and task boxes.
fn strip_block(mut t: &str) -> &str {
    loop {
        let before = t;
        t = t.trim_start();
        if let Some(rest) = t.strip_prefix('>') {
            t = rest;
        }
        let hashes = t.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            t = &t[hashes..];
        }
        for bullet in ["- ", "* ", "+ "] {
            if let Some(rest) = t.strip_prefix(bullet) {
                t = rest;
            }
        }
        let digits = t.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")) {
            t = &t[digits + 2..];
        }
        for task in ["[ ] ", "[x] ", "[X] ", "[~] "] {
            if let Some(rest) = t.trim_start().strip_prefix(task) {
                t = rest;
            }
        }
        if t == before {
            return t;
        }
    }
}

/// Drops inline markers: emphasis, code ticks, and a link's address (its label stays).
fn strip_inline(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '_' | '`' | '~' => {}
            ']' if chars.peek() == Some(&'(') => {
                for c in chars.by_ref() {
                    if c == ')' {
                        break;
                    }
                }
            }
            '[' => {}
            '!' if chars.peek() == Some(&'[') => {}
            c => out.push(c),
        }
    }
    out
}

/// A user's title as a file name: no path separators or control characters, no leading dot
/// (hidden files aren't notes), trimmed and capped. `None` if nothing is left.
pub fn sanitize(title: &str) -> Option<String> {
    let cleaned: String = title
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':') || c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim();
    let cleaned: String = cleaned.chars().take(MAX_CHARS).collect();
    let cleaned = cleaned.trim_end().to_owned();
    (!cleaned.is_empty()).then_some(cleaned)
}

//! Markdown edits the editor and the CLI share: toggling a GFM task's box (by the renderer's
//! byte offset when a checkbox is clicked, by its number from `rymi task`), listing tasks, and
//! counting words.

/// One task item: where its `[` is, whether it's checked, and its text.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub offset: usize,
    pub done: bool,
    pub text: String,
}

/// Every task item in `text`, in order (fenced code is skipped).
pub fn tasks(text: &str) -> Vec<Task> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut at = 0usize;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let indent = line.len() - t.len();
        let after_bullet = if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
            Some(r)
        } else {
            let digits = t.bytes().take_while(u8::is_ascii_digit).count();
            (digits > 0).then(|| t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") "))).flatten()
        };
        let Some(rest) = after_bullet else { continue };
        let rest = rest.trim_start();
        let done = match rest.get(..3) {
            Some("[ ]") | Some("[~]") => false,
            Some("[x]") | Some("[X]") => true,
            _ => continue,
        };
        if !rest[3..].starts_with([' ', '\t', '\n', '\r']) && rest.len() > 3 {
            continue;
        }
        let offset = start + indent + (t.len() - rest.len());
        out.push(Task { offset, done, text: rest[3..].trim().to_owned() });
    }
    out
}

/// Sets the task whose `[` is at byte `offset` to `checked`. False if no task box is there.
pub fn set_task_at(text: &mut String, offset: usize, checked: bool) -> bool {
    let Some(marker) = text.get(offset..offset + 3) else { return false };
    if !matches!(marker, "[ ]" | "[x]" | "[X]" | "[~]") {
        return false;
    }
    text.replace_range(offset + 1..offset + 2, if checked { "x" } else { " " });
    true
}

/// Toggles task number `n` (from 1, as `rymi tasks` lists them). Returns its new state.
pub fn toggle_task(text: &mut String, n: usize) -> Option<bool> {
    let task = tasks(text).into_iter().nth(n.checked_sub(1)?)?;
    let now = !task.done;
    set_task_at(text, task.offset, now).then_some(now)
}

/// Words in `text`: runs of letters or digits, so Markdown markers and punctuation don't count.
pub fn word_count(text: &str) -> usize {
    let mut n = 0;
    let mut in_word = false;
    for c in text.chars() {
        let w = c.is_alphanumeric() || c == '\'' && in_word;
        if w && !in_word {
            n += 1;
        }
        in_word = w;
    }
    n
}

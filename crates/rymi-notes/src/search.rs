//! Note search, headless and allocation-light: a fuzzy match on the title (word starts and runs
//! of letters score higher, as Tinycast's and Rycast's matchers do) and a plain, case-insensitive
//! match in the body below every title hit. Built at `opt-level = 3` even in dev.

/// How well `query` matches a note: `None` for no match, higher is better.
pub fn score(query: &str, title: &str, body: &str) -> Option<u32> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0);
    }
    if let Some(s) = fuzzy(q, title) {
        return Some(10_000 + s);
    }
    contains_ci(body, q).then_some(1)
}

/// A subsequence match of `query` in `text`, case-insensitive: each matched char scores, more
/// at a word's start and more again right after the previous match; a prefix scores most.
pub fn fuzzy(query: &str, text: &str) -> Option<u32> {
    let mut score = 0u32;
    let mut prev_match = false;
    let mut prev_char: Option<char> = None;
    let mut q = query.chars().flat_map(char::to_lowercase).filter(|c| !c.is_whitespace()).peekable();
    let mut first = true;
    for (i, c) in text.chars().enumerate() {
        let Some(&want) = q.peek() else { break };
        let lc = c.to_lowercase().next().unwrap_or(c);
        let word_start = prev_char.is_none_or(|p| !p.is_alphanumeric()) || (c.is_uppercase() && prev_char.is_some_and(char::is_lowercase));
        if lc == want {
            q.next();
            score += 1;
            if word_start {
                score += 8;
            }
            if prev_match {
                score += 5;
            }
            if first && i == 0 {
                score += 20;
            }
            first = false;
            prev_match = true;
        } else {
            prev_match = false;
        }
        prev_char = Some(c);
    }
    q.peek().is_none().then_some(score)
}

/// Whether `hay` contains `needle`, ignoring case.
pub fn contains_ci(hay: &str, needle: &str) -> bool {
    if needle.is_ascii() {
        let n = needle.as_bytes();
        return hay.as_bytes().windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    hay.to_lowercase().contains(&needle.to_lowercase())
}

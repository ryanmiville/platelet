//! Merging an edit made against an older text into the text as it is now, as grim does for its
//! agents (`anomalyco/grim` `src/shared/textdiff.ts` `rebaseSplices`, `src/server/workspace.ts`
//! `patchFile`): an agent reads a note, thinks, and writes; meanwhile the person kept typing. The
//! agent's change (what it read to what it wrote) moves onto the note as it is now, so the
//! person's edits since stay. When both changed the same place, or places that touch, the
//! merge refuses: the person's typing wins and the agent reads again.
//!
//! Texts are named by a [`version`]: a hash of the text, so the same text always has the same
//! version, whoever wrote it.

use similar::{DiffOp, TextDiff};

/// One change to a text: `del` bytes at `at` replaced by `ins`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Splice {
    pub at: usize,
    pub del: usize,
    pub ins: String,
}

impl Splice {
    fn end(&self) -> usize {
        self.at + self.del
    }

    /// The byte range it replaces.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.at..self.end()
    }
}

/// Both sides changed the same place since the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash;

/// The text's version: 12 hex digits of its FNV-1a hash (the same in every process and run).
pub fn version(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:012x}", h & 0xffff_ffff_ffff)
}

/// The changes that turn `a` into `b`, in order: a line diff, each changed run of lines
/// narrowed to the bytes that differ, so a change stays as small as what was edited.
pub fn diff(a: &str, b: &str) -> Vec<Splice> {
    if a == b {
        return Vec::new();
    }
    let (ao, bo) = (line_starts(a), line_starts(b));
    let d = TextDiff::configure().algorithm(similar::Algorithm::Myers).diff_lines(a, b);
    let mut out = Vec::new();
    for op in d.ops() {
        let (old, new) = match *op {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete { old_index, old_len, new_index } => (old_index..old_index + old_len, new_index..new_index),
            DiffOp::Insert { old_index, new_index, new_len } => (old_index..old_index, new_index..new_index + new_len),
            DiffOp::Replace { old_index, old_len, new_index, new_len } => (old_index..old_index + old_len, new_index..new_index + new_len),
        };
        let (mut s, mut e) = (ao[old.start], ao[old.end]);
        let (mut ns, mut ne) = (bo[new.start], bo[new.end]);
        // Narrow to the bytes that differ, on char boundaries.
        while s < e && ns < ne && a.as_bytes()[s] == b.as_bytes()[ns] {
            s += 1;
            ns += 1;
        }
        while !a.is_char_boundary(s) || !b.is_char_boundary(ns) {
            s -= 1;
            ns -= 1;
        }
        while e > s && ne > ns && a.as_bytes()[e - 1] == b.as_bytes()[ne - 1] {
            e -= 1;
            ne -= 1;
        }
        while !a.is_char_boundary(e) || !b.is_char_boundary(ne) {
            e += 1;
            ne += 1;
        }
        if s == e && ns == ne {
            continue;
        }
        out.push(Splice { at: s, del: e - s, ins: b[ns..ne].to_owned() });
    }
    out
}

/// Where each line starts, and the end.
fn line_starts(s: &str) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(s.match_indices('\n').map(|(i, _)| i + 1));
    if *v.last().unwrap_or(&0) != s.len() {
        v.push(s.len());
    }
    v
}

/// `text` with `splices` (in order, on `text`) applied.
pub fn apply(text: &str, splices: &[Splice]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for s in splices {
        out.push_str(&text[at..s.at]);
        out.push_str(&s.ins);
        at = s.end();
    }
    out.push_str(&text[at..]);
    out
}

/// Whether two changes to the same text touch: they overlap, or one inserts at or inside the
/// other (grim's `touches`).
fn touches(t: &Splice, s: &Splice) -> bool {
    if t.del > 0 && s.del > 0 { t.at < s.end() && s.at < t.end() } else { t.at <= s.end() && s.at <= t.end() }
}

/// `ours` (changes to a base) moved onto the text `theirs` (other changes to the same base)
/// made of it, or a [`Clash`] where one of ours touches one of theirs.
pub fn rebase(theirs: &[Splice], ours: &[Splice]) -> Result<Vec<Splice>, Clash> {
    let mut out = Vec::with_capacity(ours.len());
    for o in ours {
        if theirs.iter().any(|t| touches(t, o)) {
            return Err(Clash);
        }
        let shift: isize = theirs.iter().filter(|t| t.end() <= o.at).map(|t| t.ins.len() as isize - t.del as isize).sum();
        out.push(Splice { at: (o.at as isize + shift) as usize, del: o.del, ins: o.ins.clone() });
    }
    Ok(out)
}

/// The changes to make to `now` so it also holds the change from `base` to `next`.
pub fn merge(base: &str, now: &str, next: &str) -> Result<Vec<Splice>, Clash> {
    let ours = diff(base, next);
    if now == base {
        return Ok(ours);
    }
    rebase(&diff(base, now), &ours)
}

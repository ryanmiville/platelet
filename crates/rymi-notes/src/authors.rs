//! Who wrote each line of a note: the agents that edited it (by name), or nobody in particular
//! (the person, another editor, before rymi kept track). Lines keep their author through edits
//! by a line diff of the text before and after, as grim's line authors do (`anomalyco/grim`
//! `src/shared/lineauthors.ts` `attribute`): lines an edit left alone keep theirs, lines it
//! changed or added become the editor's.

use serde::{Deserialize, Serialize};
use similar::DiffOp;

/// The authors of a text's lines. Empty (the default) when no agent wrote any of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Authors {
    /// The agents, by the name they gave.
    pub names: Vec<String>,
    /// For each line: 0 for nobody in particular, else 1 + an index into `names`.
    pub lines: Vec<u16>,
}

/// A run of lines one agent wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub name: String,
    /// The first line and the line after the last (0-based).
    pub lines: std::ops::Range<usize>,
}

impl Authors {
    /// Every line of `text` by `by` (a new note an agent wrote), or by nobody.
    pub fn all(text: &str, by: Option<&str>) -> Authors {
        let mut a = Authors::default();
        let who = a.index(by);
        a.lines = vec![who; text.split('\n').count()];
        a.trim();
        a
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    fn index(&mut self, by: Option<&str>) -> u16 {
        let Some(by) = by else { return 0 };
        match self.names.iter().position(|n| n == by) {
            Some(i) => i as u16 + 1,
            None => {
                self.names.push(by.to_owned());
                self.names.len() as u16
            }
        }
    }

    /// The text went from `old` to `new`, edited by `by` (`None`: the person, or another program).
    pub fn follow(&mut self, old: &str, new: &str, by: Option<&str>) {
        if old == new || (self.is_empty() && by.is_none()) {
            return;
        }
        let who = self.index(by);
        let count = old.split('\n').count();
        self.lines.resize(count, 0);
        let (old, new): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
        let mut next = Vec::with_capacity(new.len());
        for op in similar::capture_diff_slices(similar::Algorithm::Myers, &old, &new) {
            match op {
                DiffOp::Equal { old_index, len, .. } => next.extend_from_slice(&self.lines[old_index..old_index + len]),
                DiffOp::Delete { .. } => {}
                DiffOp::Insert { new_len, .. } | DiffOp::Replace { new_len, .. } => next.extend(std::iter::repeat_n(who, new_len)),
            }
        }
        self.lines = next;
        self.trim();
    }

    /// Forgets names no line has any more.
    fn trim(&mut self) {
        if self.lines.iter().all(|&l| l == 0) {
            *self = Authors::default();
        }
    }

    /// The runs of lines each agent wrote, top to bottom. Blank lines don't start or end a run.
    pub fn runs(&self, text: &str) -> Vec<Run> {
        if self.is_empty() {
            return Vec::new();
        }
        let blank: Vec<bool> = text.split('\n').map(|l| l.trim().is_empty()).collect();
        let mut out: Vec<Run> = Vec::new();
        let mut open: Option<(u16, usize, usize)> = None;
        for (i, &who) in self.lines.iter().enumerate() {
            if blank.get(i).copied().unwrap_or(true) {
                continue;
            }
            match open {
                Some((w, start, _)) if w == who => open = Some((w, start, i + 1)),
                _ => {
                    if let Some((w, start, end)) = open.take()
                        && w > 0
                    {
                        out.push(Run { name: self.names[w as usize - 1].clone(), lines: start..end });
                    }
                    open = Some((who, i, i + 1));
                }
            }
        }
        if let Some((w, start, end)) = open
            && w > 0
        {
            out.push(Run { name: self.names[w as usize - 1].clone(), lines: start..end });
        }
        out
    }
}

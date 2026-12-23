//! What rymi keeps about the notes beside them, in the data folder (never in the notes folder):
//! texts by [`version`](crate::merge::version), so an agent's edit can name the text it read;
//! each note's line [`Authors`]; and each note's last agent edit, for `rymi changes`.
//!
//! - `journal/versions/<version>.md`: texts agents read or wrote (the newest few hundred).
//! - `journal/authors/<note>.json`: `{version, authors}`, used only while the note is that text.
//! - `journal/agents/<note>.json`: the last agent edit: who, when, and the version it left.
//!
//! A Markdown file outside the notes folder is filed under `file-<version of its path>`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::authors::Authors;
use crate::merge::version;

/// How many texts are kept before the oldest go.
const KEEP: usize = 400;

/// The last edit an agent made to a note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEdit {
    pub agent: String,
    /// Milliseconds since the Unix epoch.
    pub at_ms: u64,
    /// The text it left.
    pub version: String,
    /// The note, when its file name can't say it (a Markdown file outside the notes folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Authored {
    version: String,
    authors: Authors,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Journal {
    dir: PathBuf,
}

impl Journal {
    /// The journal in rymi's data folder. Nothing is touched until the first write.
    pub fn open(data: &Path) -> Journal {
        Journal { dir: data.join("journal") }
    }

    fn file(&self, kind: &str, id: &str, ext: &str) -> Option<PathBuf> {
        if crate::store::is_file_id(id) {
            return Some(self.dir.join(kind).join(format!("file-{}.{ext}", version(id))));
        }
        (!id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', '\0'])).then(|| self.dir.join(kind).join(format!("{id}.{ext}")))
    }

    fn write(path: &Path, bytes: &[u8]) {
        let ok = path.parent().is_some_and(|d| fs::create_dir_all(d).is_ok());
        let tmp = path.with_extension("tmp");
        if !ok || fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, path)).is_err() {
            eprintln!("rymi: can't write {}", path.display());
        }
    }

    /// Keeps `text`, so its version can be named later. Returns the version.
    pub fn remember(&self, text: &str) -> String {
        let v = version(text);
        let Some(path) = self.file("versions", &v, "md") else { return v };
        if !path.exists() {
            Self::write(&path, text.as_bytes());
            self.prune();
        }
        v
    }

    /// The text of version `v`, if it was kept.
    pub fn recall(&self, v: &str) -> Option<String> {
        let text = fs::read_to_string(self.file("versions", v, "md")?).ok()?;
        (version(&text) == v).then_some(text)
    }

    /// Drops the oldest kept texts past [`KEEP`].
    fn prune(&self) {
        let Ok(entries) = fs::read_dir(self.dir.join("versions")) else { return };
        let mut files: Vec<_> = entries.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        if files.len() <= KEEP + KEEP / 4 {
            return;
        }
        files.sort();
        for (_, p) in &files[..files.len() - KEEP] {
            fs::remove_file(p).ok();
        }
    }

    /// The line authors of note `id` while it is `text` (none when it has changed since).
    pub fn authors(&self, id: &str, text: &str) -> Authors {
        let Some(path) = self.file("authors", id, "json") else { return Authors::default() };
        let Ok(bytes) = fs::read(path) else { return Authors::default() };
        match serde_json::from_slice::<Authored>(&bytes) {
            Ok(a) if a.version == version(text) => a.authors,
            _ => Authors::default(),
        }
    }

    pub fn set_authors(&self, id: &str, text: &str, authors: &Authors) {
        let Some(path) = self.file("authors", id, "json") else { return };
        if authors.is_empty() {
            if path.exists() {
                fs::remove_file(path).ok();
            }
            return;
        }
        let a = Authored { version: version(text), authors: authors.clone() };
        Self::write(&path, &serde_json::to_vec(&a).unwrap_or_default());
    }

    pub fn agent_edit(&self, id: &str) -> Option<AgentEdit> {
        serde_json::from_slice(&fs::read(self.file("agents", id, "json")?).ok()?).ok()
    }

    /// Notes some agent has edited, with their last agent edit.
    pub fn agent_edits(&self) -> Vec<(String, AgentEdit)> {
        let Ok(entries) = fs::read_dir(self.dir.join("agents")) else { return Vec::new() };
        let mut out: Vec<_> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let stem = name.strip_suffix(".json")?;
                let edit: AgentEdit = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
                let id = edit.id.clone().unwrap_or_else(|| stem.to_owned());
                Some((id, edit))
            })
            .collect();
        out.sort_by(|a, b| b.1.at_ms.cmp(&a.1.at_ms));
        out
    }

    /// An agent left note `id` as `text`.
    pub fn agent_wrote(&self, id: &str, agent: &str, text: &str, at_ms: u64) {
        let version = self.remember(text);
        let Some(path) = self.file("agents", id, "json") else { return };
        let edit = AgentEdit { agent: agent.to_owned(), at_ms, version, id: crate::store::is_file_id(id).then(|| id.to_owned()) };
        Self::write(&path, &serde_json::to_vec(&edit).unwrap_or_default());
    }

    /// Note `from` is now called `to`.
    pub fn renamed(&self, from: &str, to: &str) {
        for (kind, ext) in [("authors", "json"), ("agents", "json")] {
            if let (Some(a), Some(b)) = (self.file(kind, from, ext), self.file(kind, to, ext))
                && a.exists()
            {
                fs::rename(a, b).ok();
            }
        }
    }
}

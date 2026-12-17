//! The notes folder: one regular, non-hidden `.md` file is one note, and its file name without
//! the extension is its id and title. No database and no sidecar: the files are the source, so
//! any editor (or `rymi read` / `rymi write`) sees the same text. After Tinycast's
//! `NotesRepository` (`Tinycast/Features/Notes/Service/NotesRepository.swift`). Deleting moves
//! a note to the folder's hidden `.trash/`, never removes it.

use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::title::{self, UNTITLED};

/// A note's id: its file name without `.md`.
pub type NoteId = String;

/// A note as lists show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub id: NoteId,
    /// What surfaces show: the id, or the first line of an unnamed note.
    pub title: String,
    /// Last change, in milliseconds since the Unix epoch.
    pub modified_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    NotFound(String),
    /// More than one note fits: their ids.
    Ambiguous(String, Vec<NoteId>),
    Invalid(String),
    Io(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::NotFound(q) => write!(f, "no note matches “{q}”"),
            StoreError::Ambiguous(q, ids) => write!(f, "“{q}” matches {} notes: {}", ids.len(), ids.join(", ")),
            StoreError::Invalid(why) => f.write_str(why),
            StoreError::Io(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for StoreError {}

fn io(what: &str, path: &Path, e: std::io::Error) -> StoreError {
    StoreError::Io(format!("can't {what} {}: {e}", path.display()))
}

/// How much of an unnamed note is read to find its title.
const HEAD_BYTES: u64 = 4096;
const TRASH: &str = ".trash";

/// The notes folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// The store over `dir`. Nothing is touched until the first write.
    pub fn open(dir: impl Into<PathBuf>) -> Store {
        Store { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, id: &str) -> Result<PathBuf, StoreError> {
        if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\']) || id.contains('\0') {
            return Err(StoreError::Invalid(format!("“{id}” is not a note id")));
        }
        Ok(self.dir.join(format!("{id}.md")))
    }

    /// Every note, most recently changed first.
    pub fn list(&self) -> Result<Vec<Summary>, StoreError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io("list", &self.dir, e)),
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(id) = name.strip_suffix(".md") else { continue };
            if id.is_empty() || id.starts_with('.') {
                continue;
            }
            // Symlinks and folders aren't notes.
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_file() {
                continue;
            }
            let modified_ms = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            let title = if title::is_untitled(id) { title::display(id, &head(&entry.path())) } else { id.to_owned() };
            out.push(Summary { id: id.to_owned(), title, modified_ms });
        }
        out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
        Ok(out)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.path(id).is_ok_and(|p| p.is_file())
    }

    pub fn read(&self, id: &str) -> Result<String, StoreError> {
        let path = self.path(id)?;
        fs::read_to_string(&path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { StoreError::NotFound(id.to_owned()) } else { io("read", &path, e) })
    }

    /// Replaces the note's text (creating it if needed), atomically: a crash leaves the old text
    /// or the new, never half of one.
    pub fn write(&self, id: &str, text: &str) -> Result<(), StoreError> {
        let path = self.path(id)?;
        fs::create_dir_all(&self.dir).map_err(|e| io("create", &self.dir, e))?;
        let tmp = self.dir.join(format!(".{id}.md.tmp"));
        fs::write(&tmp, text).map_err(|e| io("write", &tmp, e))?;
        fs::rename(&tmp, &path).map_err(|e| io("save", &path, e))
    }

    /// A new note holding `text`, named `title` (or `Untitled`, `Untitled 2`, … when `None`):
    /// a name another note has gets a number.
    pub fn create(&self, title: Option<&str>, text: &str) -> Result<NoteId, StoreError> {
        let base = match title {
            Some(t) => title::sanitize(t).ok_or_else(|| StoreError::Invalid(format!("“{t}” can't be a note's title")))?,
            None => UNTITLED.to_owned(),
        };
        let id = self.claim(&base, None)?;
        self.write(&id, text)?;
        Ok(id)
    }

    /// Renames the note, returning its new id (the same if nothing changed).
    pub fn rename(&self, id: &str, title: &str) -> Result<NoteId, StoreError> {
        let from = self.path(id)?;
        if !from.is_file() {
            return Err(StoreError::NotFound(id.to_owned()));
        }
        let base = title::sanitize(title).ok_or_else(|| StoreError::Invalid(format!("“{title}” can't be a note's title")))?;
        if base == id {
            return Ok(id.to_owned());
        }
        let new = self.claim(&base, Some(id))?;
        fs::rename(&from, self.path(&new)?).map_err(|e| io("rename", &from, e))?;
        Ok(new)
    }

    /// Moves the note into the folder's `.trash/`.
    pub fn trash(&self, id: &str) -> Result<(), StoreError> {
        let from = self.path(id)?;
        if !from.is_file() {
            return Err(StoreError::NotFound(id.to_owned()));
        }
        let bin = self.dir.join(TRASH);
        fs::create_dir_all(&bin).map_err(|e| io("create", &bin, e))?;
        let mut to = bin.join(format!("{id}.md"));
        let mut n = 2;
        while to.exists() {
            to = bin.join(format!("{id} {n}.md"));
            n += 1;
        }
        fs::rename(&from, &to).map_err(|e| io("trash", &from, e))
    }

    /// A free name from `base`: itself, else `base 2`, `base 3`, … A note never collides with
    /// itself (`except`), and collisions ignore case, as macOS's file system does.
    fn claim(&self, base: &str, except: Option<&str>) -> Result<NoteId, StoreError> {
        let taken: Vec<String> = self.list()?.into_iter().map(|s| s.id).filter(|id| Some(id.as_str()) != except).map(|id| id.to_lowercase()).collect();
        let free = |name: &str| !taken.contains(&name.to_lowercase());
        if free(base) {
            return Ok(base.to_owned());
        }
        (2..).map(|n| format!("{base} {n}")).find(|n| free(n)).ok_or_else(|| StoreError::Invalid("no free name".into()))
    }

    /// Notes matching `query`, best first (all of them, by recency, for an empty query).
    pub fn search(&self, query: &str) -> Result<Vec<Summary>, StoreError> {
        let notes = self.list()?;
        if query.trim().is_empty() {
            return Ok(notes);
        }
        let mut hits: Vec<(u32, Summary)> = notes
            .into_iter()
            .filter_map(|n| {
                let body = self.read(&n.id).unwrap_or_default();
                crate::search::score(query, &n.title, &body).map(|s| (s, n))
            })
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.modified_ms.cmp(&a.1.modified_ms)));
        Ok(hits.into_iter().map(|(_, n)| n).collect())
    }

    /// The note `query` names: its id, its title (ignoring case), or the only note a search
    /// finds. How the CLI takes `<note>`.
    pub fn resolve(&self, query: &str) -> Result<NoteId, StoreError> {
        let notes = self.list()?;
        let q = query.trim();
        if let Some(n) = notes.iter().find(|n| n.id == q) {
            return Ok(n.id.clone());
        }
        let lower = q.to_lowercase();
        let named: Vec<&Summary> = notes.iter().filter(|n| n.id.to_lowercase() == lower || n.title.to_lowercase() == lower).collect();
        match named.as_slice() {
            [one] => return Ok(one.id.clone()),
            [] => {}
            many => return Err(StoreError::Ambiguous(q.to_owned(), many.iter().map(|n| n.id.clone()).collect())),
        }
        let titled: Vec<&Summary> = notes.iter().filter(|n| crate::search::fuzzy(q, &n.title).is_some()).collect();
        match titled.as_slice() {
            [one] => Ok(one.id.clone()),
            [] => Err(StoreError::NotFound(q.to_owned())),
            many => Err(StoreError::Ambiguous(q.to_owned(), many.iter().map(|n| n.id.clone()).collect())),
        }
    }
}

/// The start of a file, for an unnamed note's title.
fn head(path: &Path) -> String {
    let mut buf = Vec::new();
    if let Ok(f) = fs::File::open(path) {
        f.take(HEAD_BYTES).read_to_end(&mut buf).ok();
    }
    let mut s = String::from_utf8_lossy(&buf).into_owned();
    // A cut mid-line isn't a title worth keeping whole.
    if buf.len() as u64 == HEAD_BYTES
        && let Some(i) = s.rfind('\n')
    {
        s.truncate(i);
    }
    s
}

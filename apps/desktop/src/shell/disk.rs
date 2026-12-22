//! Watching the open note's file, so a change made outside rymi (another editor, an agent's own
//! file tools, a sync) shows in the window instead of being saved over. A thread looks at the
//! file's size and time twice a second, reads it when they change and hands the text to the UI
//! thread ([`Msg::Disk`]), which merges it into the note as typed ([`super::notes::outside`]).
//! rymi's own saves come back too, and are dropped there: the text is what it saved.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use super::{Inbox, Msg};
use crate::App;

/// How often the file is looked at.
const EVERY: Duration = Duration::from_millis(500);

/// The note followed: its id and file. Shared with the watching thread.
#[derive(Clone, Default)]
pub struct Watching(Arc<Mutex<Option<(String, PathBuf)>>>);

impl Watching {
    fn get(&self) -> Option<(String, PathBuf)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, to: Option<(String, PathBuf)>) {
        let mut cur = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if *cur != to {
            *cur = to;
        }
    }
}

/// The file's size and modification time, which change when it is written.
fn stamp(path: &PathBuf) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Starts the thread (once the inbox can wake the window).
pub fn start(watching: &Watching, inbox: &Inbox) {
    let (watching, inbox) = (watching.clone(), inbox.clone());
    let spawned = std::thread::Builder::new().name("rymi-disk".into()).spawn(move || {
        let mut seen: Option<(String, Option<(u64, SystemTime)>)> = None;
        loop {
            std::thread::sleep(EVERY);
            let Some((id, path)) = watching.get() else {
                seen = None;
                continue;
            };
            let now = stamp(&path);
            match &seen {
                // A new note to follow: as it is now is as it was loaded.
                Some((was, _)) if *was != id => seen = Some((id, now)),
                None => seen = Some((id, now)),
                Some((_, before)) if *before == now => {}
                Some(_) => {
                    seen = Some((id.clone(), now));
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        inbox.send(Msg::Disk { id, text });
                    }
                }
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("rymi: can't watch the open note's file: {e}");
    }
}

/// Follows the note the editor shows.
pub fn follow(s: &App) {
    let to = s.editor.doc().map(|d| (d.id.clone(), s.core.store.dir().join(format!("{}.md", d.id))));
    s.core.watching.set(to);
}

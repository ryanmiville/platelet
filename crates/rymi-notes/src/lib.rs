//! rymi's notes engine, headless: the [`store`] (a folder of Markdown files, one note each),
//! derived [`title`]s, pictures ([`attach`]), [`search`] and the Markdown [`edit`]s the editor and the CLI share
//! (toggling a task, counting words) and the editor's [`live`] preview. No Rune, no clock, no environment: the caller passes the
//! folder in. The UI and the `rymi` command line both call these same functions.

#![forbid(unsafe_code)]

pub mod attach;
pub mod edit;
pub mod live;
pub mod prefs;
pub mod search;
pub mod store;
pub mod title;

pub use prefs::{Appearance, Prefs, Setting, TextSize};
pub use store::{NoteId, Store, StoreError, Summary};

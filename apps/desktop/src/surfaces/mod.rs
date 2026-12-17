//! One thin adapter per `features/*` crate: its `*Host` impl for [`crate::App`] and the code that
//! runs its effects.

pub mod editor;
pub mod settings;
pub mod switcher;

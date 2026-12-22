//! One thin adapter per `features/*` crate: its `*Host` impl for [`crate::App`] and the code that
//! runs its effects.

pub mod confirm;
pub mod editor;
pub mod palette;
pub mod settings;
pub mod switcher;

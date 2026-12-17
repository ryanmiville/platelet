//! The editor feature's adapter: `EditorHost` for the app, and its effects run (saving through
//! `rymi-notes`, focus).

use rune::Tx;
use rymi_feature_editor::{Editor, EditorHost, Effect, Event, step};
use rymi_ui::Palette;

use crate::App;

impl EditorHost for App {
    fn editor(&self) -> &Editor {
        &self.editor
    }
    fn editor_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }
    fn palette(&self) -> Palette {
        crate::shell::palette(self)
    }
    fn send_editor(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, Some(tx));
    }
}

/// Steps the editor and runs its effects. Without a `tx` (at launch, in a scene) focus waits.
pub fn send(s: &mut App, ev: Event, mut tx: Option<&mut Tx>) {
    for fx in step(&mut s.editor, ev) {
        match fx {
            Effect::Save { id, text } => {
                if let Err(e) = s.core.store.write(&id, &text) {
                    eprintln!("rymi: {e}");
                }
            }
            Effect::Focus(key) => {
                if let Some(tx) = tx.as_deref_mut() {
                    tx.focus_when_shown(key, false);
                }
            }
            Effect::OpenLink(url) => {
                if let Some(tx) = tx.as_deref_mut() {
                    crate::shell::opens::url(tx, &url);
                }
            }
            Effect::Blur => {
                if let Some(tx) = tx.as_deref_mut() {
                    tx.blur();
                }
            }
        }
    }
}

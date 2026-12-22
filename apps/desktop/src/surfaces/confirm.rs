//! The delete question's adapter: `ConfirmHost` for the app, and its effects run (deleting
//! through the code `rymi delete` runs).

use rune::Tx;
use rymi_control::Command;
use rymi_feature_confirm::{ConfirmHost, Effect, Event, Phase, step};
use rymi_ui::Palette;

use crate::App;
use crate::shell::notes;

impl ConfirmHost for App {
    fn confirm(&self) -> &Phase {
        &self.confirm
    }
    fn palette(&self) -> Palette {
        crate::shell::palette(self)
    }
    fn send_confirm(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, tx);
    }
}

pub fn send(s: &mut App, ev: Event, tx: &mut Tx) {
    for fx in step(&mut s.confirm, ev) {
        match fx {
            Effect::Delete(id) => {
                let reply = notes::exec(s, &Command::Delete { note: Some(id) }, None, tx);
                if reply.is_error() {
                    eprintln!("rymi: {reply:?}");
                }
                // The switcher, if it's open behind, lists what's left.
                super::switcher::send(s, rymi_feature_switcher::Event::Refresh, tx);
            }
            Effect::Closed => crate::shell::focus(s, tx),
        }
    }
}

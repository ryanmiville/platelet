//! The command palette's adapter: `PaletteHost` for the app, what it offers ([`showing`]), and
//! the picked action run with the function its key or `rymi <command>` calls.

use rune::Tx;
use rymi_feature_editor::Target;
use rymi_feature_palette::{Action, CommandPalette, Effect, Event, OnLine, PaletteHost, Showing, actions, step};
use rymi_notes::Setting;
use rymi_ui::Palette;

use crate::App;
use crate::shell::{WindowEvent, config, notes, opens, window};
use crate::surfaces::{editor, settings, switcher};

impl PaletteHost for App {
    fn command_palette(&self) -> &CommandPalette {
        &self.palette
    }
    fn command_palette_mut(&mut self) -> &mut CommandPalette {
        &mut self.palette
    }
    fn palette(&self) -> Palette {
        crate::shell::palette(self)
    }
    fn send_palette(&mut self, ev: Event, tx: &mut Tx) {
        send(self, ev, tx);
    }
}

fn showing(s: &App) -> Showing {
    let prefs = &s.core.prefs;
    Showing {
        note: s.editor.doc().map(|d| d.title.clone()),
        on_line: s.editor.target().map(|t| match t {
            Target::Task { done: false, .. } => OnLine::Check,
            Target::Task { done: true, .. } => OnLine::Uncheck,
            Target::Link(_) => OnLine::OpenLink,
        }),
        theme: prefs.appearance,
        text_size: prefs.text_size,
        delete_hotkey: prefs.delete_hotkey.clone(),
    }
}

/// ⌘K and `rymi palette`: opens the palette on `query`, in place of the switcher.
pub fn open(s: &mut App, query: String, tx: &mut Tx) {
    switcher::send(s, rymi_feature_switcher::Event::Close, tx);
    let items = actions(&showing(s));
    send(s, Event::Open { items, query }, tx);
}

/// For `--snap --scene palette`: open, with no focus to move.
pub fn preview(s: &mut App, query: &str) {
    let items = actions(&showing(s));
    step(&mut s.palette, Event::Open { items, query: query.to_owned() });
}

pub fn send(s: &mut App, ev: Event, tx: &mut Tx) {
    for fx in step(&mut s.palette, ev) {
        match fx {
            Effect::Focus(key) => tx.focus_when_shown(key, false),
            Effect::Reveal(key) => tx.scroll_into_view(key),
            Effect::Closed => crate::shell::focus(s, tx),
            Effect::Run(action) => run(s, action, tx),
        }
    }
}

fn run(s: &mut App, action: Action, tx: &mut Tx) {
    let setting = match action {
        Action::Activate => return editor::send(s, rymi_feature_editor::Event::Activate, Some(tx)),
        Action::New => return notes::new_note(s, tx),
        Action::Find => return switcher::open(s, String::new(), tx),
        Action::Delete => return notes::ask_delete(s, tx),
        Action::ShowFolder => {
            let dir = s.core.store.dir().to_path_buf();
            return opens::folder(tx, &dir);
        }
        Action::Settings => return settings::open(s, None, tx),
        Action::Hide => return window(s, WindowEvent::Hide, tx),
        Action::Theme(a) => Setting::Theme(a),
        Action::TextSize(t) => Setting::TextSize(t),
    };
    let reply = config::set(s, setting, tx);
    if reply.is_error() {
        eprintln!("rymi: {reply:?}");
    }
}

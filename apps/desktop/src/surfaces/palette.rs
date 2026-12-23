//! The command palette's adapter: `PaletteHost` for the app, what it offers ([`showing`]), and
//! the picked action run with the function its key or `rymi <command>` calls.

use rune::{FileDialogOptions, Tx};
use rymi_control::{Command, Reply};
use rymi_feature_editor::{Command as EditorCommand, Pasted, Target};
use rymi_feature_palette::{Action, CommandPalette, Effect, Event, Folder, OnLine, PaletteHost, Showing, actions, step};
use rymi_feature_settings::{Chord, SettingsHost};
use rymi_notes::{Setting, attach};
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
        file: s.editor.doc().is_some_and(|d| rymi_notes::store::is_file_id(&d.id)),
        on_line: s.editor.target().map(|t| match t {
            Target::Task { done: false, .. } => OnLine::Check,
            Target::Task { done: true, .. } => OnLine::Uncheck,
            Target::Link(_) => OnLine::OpenLink,
        }),
        folder: match (s.core.paths.notes_from_env, &prefs.notes_folder) {
            (true, _) => Folder::Fixed,
            (false, Some(_)) => Folder::Chosen,
            (false, None) => Folder::Default,
        },
        hotkey: prefs.hotkey.clone(),
        theme: prefs.appearance,
        text_size: prefs.text_size,
        counts: prefs.counts,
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
            Effect::Reveal(key) => crate::shell::pick_moved(key, tx),
            Effect::Closed => crate::shell::focus(s, tx),
            Effect::Run(action) => run(s, action, tx),
            Effect::Rename { id, title } => {
                let reply = notes::exec(s, &Command::Rename { note: Some(id), title }, None, tx);
                let next = match reply {
                    Reply::Error { message, .. } => Event::Refused(message),
                    _ => Event::Close,
                };
                send(s, next, tx);
            }
        }
    }
}

fn run(s: &mut App, action: Action, tx: &mut Tx) {
    let setting = match action {
        Action::Activate => return editor::send(s, rymi_feature_editor::Event::Activate, Some(tx)),
        Action::New => return notes::new_note(s, tx),
        Action::Find => return switcher::open(s, String::new(), tx),
        Action::Rename => {
            let Some((id, title)) = s.editor.doc().map(|d| (d.id.clone(), d.title.clone())) else { return };
            return send(s, Event::Rename { id, title }, tx);
        }
        Action::FindInNote => return command(s, EditorCommand::Find, tx),
        Action::Undo => return command(s, EditorCommand::Undo, tx),
        Action::Redo => return command(s, EditorCommand::Redo, tx),
        Action::Copy => return tx.copy(s.editor.text()),
        Action::AgentSetup => return tx.copy(rymi_control::mcp::setup()),
        Action::Attach => return pick_images(tx),
        Action::Delete => return notes::ask_delete(s, tx),
        Action::ShowFolder => {
            let dir = s.core.store.dir().to_path_buf();
            return opens::folder(tx, &dir);
        }
        Action::ChangeFolder => return s.pick_notes_folder(tx),
        Action::ChangeHotkey => return settings::record(s, Chord::Summon, tx),
        Action::ChangeDeleteHotkey => return settings::record(s, Chord::Delete, tx),
        Action::VimKeys => return vim_keys(tx),
        Action::Quit => return tx.quit(),
        Action::Settings => return settings::open(s, None, tx),
        Action::Hide => return window(s, WindowEvent::Hide, tx),
        Action::DefaultFolder => Setting::NotesFolder(None),
        Action::Theme(a) => Setting::Theme(a),
        Action::TextSize(t) => Setting::TextSize(t),
        Action::Counts(shown) => Setting::Counts(shown),
    };
    let reply = config::set(s, setting, tx);
    if reply.is_error() {
        eprintln!("rymi: {reply:?}");
    }
}

fn command(s: &mut App, c: EditorCommand, tx: &mut Tx) {
    editor::send(s, rymi_feature_editor::Event::Command(c), Some(tx));
}

/// Add Image…: the system's file picker, then what pasting those files does.
fn pick_images(tx: &mut Tx) {
    let kinds = attach::KINDS.iter().map(|k| (*k).to_owned()).collect();
    let options = FileDialogOptions { title: "Add Images".into(), filters: vec![("Images".into(), kinds)], ..Default::default() };
    tx.open_files(options, |s: &mut App, result, tx| match result {
        Ok(Some(files)) => editor::send(s, rymi_feature_editor::Event::Paste(Pasted::Files(files)), Some(tx)),
        Ok(None) => {}
        Err(e) => eprintln!("rymi: can't pick images: {e}"),
    });
}

/// What a new Vim keys file starts with.
const VIM_KEYS: &str = "# Your own Vim keys, in every app built on rune-vim. Saved changes work at once.
# https://github.com/ryanmiville/rune-vim#your-own-keys

[keys]
# gl = \"$\"
";

/// Edit Vim Keys…: opens the file `rymi keymap` names, starting it if there is none.
fn vim_keys(tx: &mut Tx) {
    let Some(path) = rune_vim::config_path() else { return };
    if !path.exists() {
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, VIM_KEYS));
        if let Err(e) = made {
            eprintln!("rymi: can't write {}: {e}", path.display());
            return;
        }
    }
    opens::file(tx, &path);
}

//! Drives the running rymi from outside (`rymi <command>`, `crates/rymi-control`): the control
//! socket's lifecycle, and the answers. A command arrives on a socket thread, crosses to the UI
//! thread through the shell's [`Inbox`] and is answered in [`answer`] with the same functions a
//! key or a button calls, so the CLI and the UI can't drift apart. After Rycast's `control/`.

use std::sync::{Arc, Mutex, PoisonError};

use rune::Tx;
use rymi_control::proto::{SettingsTab, Status};
use rymi_control::transport::{self, Bind, Listener, Serving};
use rymi_control::{Command, ErrorCode, Reply};
use rymi_feature_editor::Event;

use crate::App;
use crate::shell::{Inbox, Msg, WindowEvent, notes, window};
use crate::surfaces::{editor, palette, switcher};

/// The control server's lifecycle. Lives outside `App` because it starts before Rune does: a
/// second `rymi` must find the first before opening a window of its own.
enum Server {
    /// Not started (headless runs never start it).
    Off,
    /// The lock is held and the socket bound; waiting for the window's inbox.
    Bound(Listener),
    /// Holds the lock (and removes the socket when the app exits).
    Serving { _guard: Serving },
    /// It couldn't start; the app runs without a CLI (the reason was printed).
    Failed,
}

enum ServerEvent {
    Bound(Bind),
    WindowReady,
    Served(Result<Serving, String>),
}

enum ServerEffect {
    /// Another rymi is running: ask it to show its window, and exit.
    Forward,
    Serve(Listener),
    Warn(String),
}

/// The server's one transition function.
fn step(server: &mut Server, ev: ServerEvent) -> Vec<ServerEffect> {
    match (std::mem::replace(server, Server::Off), ev) {
        (Server::Off, ServerEvent::Bound(Bind::Bound(l))) => {
            *server = Server::Bound(l);
            vec![]
        }
        (Server::Off, ServerEvent::Bound(Bind::Running)) => vec![ServerEffect::Forward],
        (Server::Off, ServerEvent::Bound(Bind::Failed(e))) => {
            *server = Server::Failed;
            vec![ServerEffect::Warn(e)]
        }
        (Server::Bound(l), ServerEvent::WindowReady) => vec![ServerEffect::Serve(l)],
        (Server::Off, ServerEvent::Served(Ok(serving))) => {
            *server = Server::Serving { _guard: serving };
            vec![]
        }
        (Server::Off, ServerEvent::Served(Err(e))) => {
            *server = Server::Failed;
            vec![ServerEffect::Warn(e)]
        }
        (other, _) => {
            *server = other;
            vec![]
        }
    }
}

static SERVER: Mutex<Server> = Mutex::new(Server::Off);

fn feed(ev: ServerEvent, inbox: Option<&Inbox>) -> bool {
    let effects = step(&mut SERVER.lock().unwrap_or_else(PoisonError::into_inner), ev);
    let mut keep_running = true;
    for effect in effects {
        match effect {
            ServerEffect::Forward => {
                let data = rymi_platform::Paths::resolve().data;
                if let Reply::Error { message, .. } = transport::send(&transport::socket_path(&data), Command::Show) {
                    eprintln!("rymi: another rymi is running but didn't answer: {message}");
                }
                keep_running = false;
            }
            ServerEffect::Serve(l) => {
                let Some(inbox) = inbox.cloned() else { continue };
                let submit: transport::Submit = Arc::new(move |command, by, responder| inbox.send(Msg::Control(command, by, responder)));
                let served = transport::serve(l, submit);
                feed(ServerEvent::Served(served), None);
            }
            ServerEffect::Warn(e) => eprintln!("rymi: no command line this run: {e}"),
        }
    }
    keep_running
}

/// Before Rune starts: takes the single-instance lock and binds the socket. False when another
/// rymi is already running (it has been told to show its window instead).
pub fn start() -> bool {
    let data = rymi_platform::Paths::resolve().data;
    feed(ServerEvent::Bound(transport::bind(transport::socket_path(&data))), None)
}

/// Once the window's inbox can wake it: starts serving.
pub fn window_ready(inbox: &Inbox) {
    feed(ServerEvent::WindowReady, Some(inbox));
}

/// Answers one command on the UI thread, sent by the agent `by` (`None`: the person).
pub fn answer(s: &mut App, command: Command, by: Option<&str>, tx: &mut Tx) -> Reply {
    match command {
        Command::Status => Reply::Status(status(s)),
        Command::Show => {
            window(s, WindowEvent::Show, tx);
            Reply::ok("shown")
        }
        Command::Hide => {
            window(s, WindowEvent::Hide, tx);
            Reply::ok("hidden")
        }
        Command::Toggle => {
            window(s, WindowEvent::Toggle, tx);
            Reply::ok(if s.shell.window == crate::shell::Window::Shown { "shown" } else { "hidden" })
        }
        Command::Open { note } => match s.core.store.resolve(&note) {
            Ok(id) => {
                notes::open(s, &id, tx);
                window(s, WindowEvent::Show, tx);
                Reply::ok(format!("showing {id}"))
            }
            Err(e) => e.into(),
        },
        Command::Keys { keys } => {
            if s.editor.doc().is_none() {
                return Reply::error(ErrorCode::NotFound, "no note is open");
            }
            let parsed = rune_vim::Key::parse(&keys);
            if parsed.is_empty() {
                return Reply::error(ErrorCode::Invalid, format!("“{keys}” has no keys"));
            }
            editor::send(s, Event::Keys(parsed), Some(tx));
            let vim = s.editor.field.vim();
            Reply::ok(format!("{} {}:{}", rymi_feature_editor::mode_name(vim.mode()), vim.line_col().0 + 1, vim.line_col().1 + 1))
        }
        Command::Browse { query } => {
            window(s, WindowEvent::Show, tx);
            switcher::open(s, query.unwrap_or_default(), tx);
            let n = match &s.switcher.phase {
                rymi_feature_switcher::Phase::Open { results, .. } => results.len(),
                rymi_feature_switcher::Phase::Closed => 0,
            };
            Reply::ok(format!("{n} note{} found", if n == 1 { "" } else { "s" }))
        }
        Command::CloseBrowser => {
            switcher::send(s, rymi_feature_switcher::Event::Close, tx);
            Reply::ok("closed")
        }
        Command::Palette { query } => {
            window(s, WindowEvent::Show, tx);
            palette::open(s, query.unwrap_or_default(), tx);
            Reply::ok(match s.palette.titles() {
                found if found.is_empty() => "no commands found".to_owned(),
                found => found.join("\n"),
            })
        }
        Command::ClosePalette => {
            palette::send(s, rymi_feature_palette::Event::Close, tx);
            Reply::ok("closed")
        }
        Command::Quit => {
            tx.quit();
            Reply::ok("quitting")
        }
        Command::Settings { tab } => {
            let tab = tab.map(|t| match t {
                SettingsTab::General => rymi_feature_settings::Tab::General,
                SettingsTab::Appearance => rymi_feature_settings::Tab::Appearance,
            });
            crate::surfaces::settings::open(s, tab, tx);
            Reply::ok("settings open")
        }
        Command::Set { setting } => crate::shell::config::set(s, setting, tx),
        Command::Theme { appearance } => crate::shell::config::set(s, rymi_notes::Setting::Theme(appearance), tx),
        Command::Config => Reply::Config(crate::shell::config::config(s)),
        // A new note shows, as ⌘N's does (unless it's an agent's, which never changes what shows).
        ref c @ Command::New { show, .. } => {
            let reply = notes::exec(s, c, by, tx);
            if show {
                window(s, WindowEvent::Show, tx);
            }
            reply
        }
        // The notes commands: the CLI's own code, then the window follows.
        other => notes::exec(s, &other, by, tx),
    }
}

fn status(s: &App) -> Status {
    let vim = s.editor.doc().is_some().then(|| s.editor.field.vim());
    let list = s.core.store.list().unwrap_or_default();
    let id = s.editor.doc().map(|d| d.id.as_str());
    Status {
        version: crate::VERSION.to_owned(),
        visible: s.shell.window == crate::shell::Window::Shown,
        note: list.iter().find(|n| Some(n.id.as_str()) == id).cloned().or_else(|| rymi_notes::store::files(&[id?.to_owned()], "").pop()),
        vim_mode: vim.map(|v| rymi_feature_editor::mode_name(v.mode()).to_owned()),
        pending: vim.map(|v| rune_vim::notation(v.pending())).unwrap_or_default(),
        browsing: s.switcher.query().map(str::to_owned),
        palette: s.palette.query().map(str::to_owned),
        deleting: match &s.confirm {
            rymi_feature_confirm::Phase::Asking { title, .. } => Some(title.clone()),
            rymi_feature_confirm::Phase::Closed => None,
        },
        appearance: s.core.prefs.appearance,
        dark: crate::shell::dark(s),
        notes: list.len(),
        words: s.editor.words(),
        folder: s.core.paths.notes.display().to_string(),
    }
}

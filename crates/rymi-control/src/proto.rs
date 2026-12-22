//! The control protocol: one [`Request`] in, one [`Reply`] out, each a single JSON line. Every
//! action rymi can take is a [`Command`]: the CLI builds one, and either the running app answers
//! it on its UI thread or, for a command about the notes alone with the app closed,
//! [`crate::exec`] answers it in the CLI's own process with the same functions. After
//! `rycast-control`'s `proto.rs`. A command's wire name is the CLI's words (`rymi theme dark` is
//! `{"command":"theme","appearance":"dark"}`).

use std::time::Duration;

use rymi_notes::edit::Task;
use rymi_notes::{Appearance, NoteId, Setting, Summary, TextSize};
use serde::{Deserialize, Serialize};

/// Bumped on any breaking change to [`Command`] or [`Reply`]. An app and a CLI that disagree
/// answer [`ErrorCode::Outdated`] instead of guessing.
pub const CONTROL_VERSION: u32 = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,
    #[serde(flatten)]
    pub command: Command,
    /// The agent sending it (`rymi --as <name>`, or the MCP client): its edits are its own, by
    /// name, in the note's line authors and `rymi changes`. `None` is the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl Request {
    pub fn new(command: Command, by: Option<String>) -> Self {
        Self { version: CONTROL_VERSION, command, by }
    }
}

fn yes() -> bool {
    true
}

/// A page of the Settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 2] = [SettingsTab::General, SettingsTab::Appearance];

    pub fn word(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Appearance => "appearance",
        }
    }

    pub fn parse(w: &str) -> Option<SettingsTab> {
        Self::ALL.into_iter().find(|t| t.word() == w)
    }
}

/// Every action. `note: None` means the note the window shows (the last one shown, with the
/// app closed). A note is named by id, title or a search that finds only it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "kebab-case")]
pub enum Command {
    /// What the app shows: window, note, Vim mode, theme.
    Status,
    /// Shows the window (starting rymi if it isn't running).
    Show,
    Hide,
    /// Shows the window, or hides it if it shows (the global hotkey).
    Toggle,
    /// Closes the app.
    Quit,
    /// Every note, most recently changed first.
    List,
    Search { query: String },
    /// A note's Markdown, and its version (which `write --base` names).
    Read { note: Option<String> },
    /// A new note (`Untitled` unless titled), shown in the window if rymi is running, unless
    /// `show` is false (agents never change what the window shows).
    New {
        title: Option<String>,
        text: String,
        #[serde(default = "yes")]
        show: bool,
    },
    /// Replaces a note's text. With `base` (the version read), only the change from that text
    /// is made, merged into the note as it is now (edits since are kept); a change where the
    /// note changed since is refused ([`ErrorCode::Conflict`]).
    Write { note: Option<String>, text: String, base: Option<String> },
    /// Replaces `old`, which must appear exactly once in the note, with `new`.
    Edit { note: Option<String>, old: String, new: String },
    /// What was written by hand since an agent last edited the note (or every note an agent
    /// has edited), as a unified diff.
    Changes { note: Option<String> },
    /// Whether the note has changed since `version`: [`Reply::Note`] if it has (or with no
    /// version), else [`Reply::Unchanged`]. `rymi watch` and MCP's `watch_note` ask until it has.
    Watch { note: Option<String>, version: Option<String> },
    /// How to connect an agent (its MCP server's setup). Answered by the CLI.
    Agent,
    /// `rymi mcp`: the MCP server for agents, on stdin and stdout. Run by the CLI, never sent.
    Mcp,
    /// Adds a line (or lines) at the end of a note.
    Append { note: Option<String>, text: String },
    /// Copies an image file into the notes folder's `attachments/` and adds its image line at
    /// the end of a note. `path` is absolute (the CLI makes it so).
    Attach { note: Option<String>, path: String },
    /// Shows a note in the window: a note, or a Markdown file's absolute path (the CLI makes it so).
    Open { note: String },
    Rename { note: Option<String>, title: String },
    /// Moves a note to the trash (the notes folder's `.trash/`).
    Delete { note: Option<String> },
    /// A note's task list items, numbered from 1.
    Tasks { note: Option<String> },
    /// Checks or unchecks task `number`.
    Task { note: Option<String>, number: usize },
    /// Types Vim keys into the editor (`ggdd`, `ciwhello<Esc>`).
    Keys { keys: String },
    /// The user's own Vim mappings, and the file they're in.
    Keymap,
    /// Opens the note switcher (⌘P), searching `query`.
    Browse { query: Option<String> },
    /// Closes the switcher.
    CloseBrowser,
    /// Opens the command palette (⌘K), searching `query`.
    Palette { query: Option<String> },
    /// Closes the command palette.
    ClosePalette,
    Theme { appearance: Appearance },
    /// Opens the Settings window (⌘,) on a page.
    Settings { tab: Option<SettingsTab> },
    /// Every setting's value.
    Config,
    /// Changes one setting, as the Settings window does.
    Set { setting: Setting },
}

impl Command {
    /// Whether only the running app can answer (it is about the window).
    pub fn needs_app(&self) -> bool {
        matches!(self, Command::Status | Command::Show | Command::Hide | Command::Quit | Command::Toggle | Command::Open { .. } | Command::Keys { .. } | Command::Browse { .. } | Command::CloseBrowser | Command::Palette { .. } | Command::ClosePalette | Command::Settings { .. })
    }

    pub fn timeout(&self) -> Duration {
        crate::transport::REPLY_TIMEOUT
    }
}

/// What the app shows, for `rymi status`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub version: String,
    pub visible: bool,
    pub note: Option<Summary>,
    /// The Vim mode (`NORMAL`, `INSERT`, …) while a note is open.
    pub vim_mode: Option<String>,
    /// Half-typed Vim keys (`d2`).
    pub pending: String,
    /// The switcher's query while it's open.
    pub browsing: Option<String>,
    /// The command palette's query while it's open.
    pub palette: Option<String>,
    /// The note the window is asking whether to delete.
    pub deleting: Option<String>,
    /// `system`, `light` or `dark`, and which one shows.
    pub appearance: Appearance,
    pub dark: bool,
    pub notes: usize,
    pub words: usize,
    /// Where the notes are.
    pub folder: String,
}

/// Every setting, for `rymi config`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub hotkey: String,
    /// Why the OS refused the hotkey, when it did (only the running app knows).
    pub hotkey_refused: Option<String>,
    /// The shortcut that deletes a note, in the window.
    pub delete_hotkey: String,
    pub theme: Appearance,
    pub text_size: TextSize,
    /// Whether the status line shows line:column and the word count.
    pub counts: bool,
    pub notes_folder: String,
    /// Whether the notes folder is the default one.
    pub notes_folder_default: bool,
}

/// The Vim mappings every rune-vim app shares, for `rymi keymap`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keymap {
    pub file: String,
    pub exists: bool,
    pub mappings: Vec<Mapping>,
    /// The lines that can't be used, and why.
    pub problems: Vec<String>,
}

/// A note's changes by hand since an agent's last edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteChanges {
    pub id: NoteId,
    /// The agent that edited it last, and when (ms since the Unix epoch).
    pub agent: String,
    pub at_ms: u64,
    /// The note's version now.
    pub version: String,
    /// A unified diff from the agent's edit to now; empty when nothing changed since.
    pub diff: String,
}

/// One mapping, in Vim's notation (`gl` to `$`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    pub keys: String,
    pub does: String,
    pub modes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    /// rymi isn't running (for a command only the app can answer).
    NotRunning,
    NotFound,
    Ambiguous,
    Invalid,
    Failed,
    Timeout,
    Busy,
    Outdated,
    /// The note changed at the same place since the version an edit was made on: read it again.
    Conflict,
}

/// The answer to one command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "kebab-case")]
pub enum Reply {
    Ok { message: String },
    Status(Status),
    Notes { notes: Vec<Summary> },
    Note { id: NoteId, title: String, text: String, version: String },
    /// A note changed: its new version, for the next edit.
    Wrote { id: NoteId, version: String, message: String },
    /// [`Command::Watch`]: not changed since that version.
    Unchanged { id: NoteId, version: String },
    Changes { changes: Vec<NoteChanges> },
    Tasks { id: NoteId, tasks: Vec<Task> },
    Config(Config),
    Keymap(Keymap),
    Error { code: ErrorCode, message: String },
}

impl Reply {
    pub fn ok(message: impl Into<String>) -> Reply {
        Reply::Ok { message: message.into() }
    }

    pub fn error(code: ErrorCode, message: impl Into<String>) -> Reply {
        Reply::Error { code, message: message.into() }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Reply::Error { .. })
    }
}

impl From<rymi_notes::StoreError> for Reply {
    fn from(e: rymi_notes::StoreError) -> Reply {
        use rymi_notes::StoreError as E;
        let code = match &e {
            E::NotFound(_) => ErrorCode::NotFound,
            E::Ambiguous(..) => ErrorCode::Ambiguous,
            E::Invalid(_) => ErrorCode::Invalid,
            E::Io(_) => ErrorCode::Failed,
        };
        Reply::error(code, e.to_string())
    }
}

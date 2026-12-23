//! The command palette (⌘K): a popover over the note with a search field and every action rymi
//! has, each with its shortcut. Typing filters fuzzily by the action's name, then by the words it
//! also answers to ("trash" finds Delete Note). After Raycast's ⌘K actions, drawn as the switcher.
//!
//! The actions are [`actions`], for what the app is showing ([`Showing`]); the app runs the picked
//! one ([`Effect::Run`]) with the function its key or `rymi <command>` calls.
//!
//! Rename Note… keeps the popover open on a field for the new name ([`Phase::Renaming`]).
//!
//! An explicit state machine ([`Phase`], [`Event`], [`Effect`], [`step`]).

#![forbid(unsafe_code)]

mod view;

use rune::{Icon, TextEdit};
use rymi_notes::search::{contains_ci, fuzzy};
use rymi_notes::{Appearance, NoteId, TextSize};
use rymi_ui::icons;

pub use view::view;

/// Everything the palette can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// ↵ on the cursor's line: check the task, or open the link.
    Activate,
    New,
    Find,
    /// Name the open note, in the palette's own field.
    Rename,
    /// Vim's `/`: search the open note.
    FindInNote,
    /// Copy the open note's Markdown.
    Copy,
    /// Pick image files to add under the cursor, as pasting them does.
    Attach,
    Undo,
    Redo,
    /// Delete the open note (it asks first).
    Delete,
    ShowFolder,
    /// Pick another notes folder.
    ChangeFolder,
    /// Go back to the default notes folder.
    DefaultFolder,
    Theme(Appearance),
    TextSize(TextSize),
    /// Show or hide line:column and the word count.
    Counts(bool),
    Settings,
    /// Record a new hotkey for showing rymi, or for deleting a note, in Settings.
    ChangeHotkey,
    ChangeDeleteHotkey,
    /// Open the file every rune-vim app reads its keys from.
    VimKeys,
    /// Copy how to connect an agent (Claude Code, OpenCode…) to rymi's MCP server.
    AgentSetup,
    Hide,
    Quit,
}

/// What ↵ does on the cursor's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLine {
    Check,
    Uncheck,
    OpenLink,
}

/// Where the notes folder comes from: what can be done about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Default,
    Chosen,
    /// `RYMI_NOTES_DIR` picks it: it can't be changed here.
    Fixed,
}

/// What the app shows as the palette opens: it decides which actions there are.
pub struct Showing {
    /// The open note's title.
    pub note: Option<String>,
    /// The open note is a Markdown file outside the notes folder: rymi doesn't rename or delete it.
    pub file: bool,
    pub on_line: Option<OnLine>,
    pub theme: Appearance,
    pub text_size: TextSize,
    pub counts: bool,
    /// The hotkey that shows rymi, in Rune's accelerator syntax.
    pub hotkey: String,
    /// The shortcut that deletes the note, in Rune's accelerator syntax.
    pub delete_hotkey: String,
    pub folder: Folder,
}

/// The keys an action also has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keys {
    None,
    /// Built in, as `widgets::keys` spells them (`⌘N`).
    Fixed(&'static str),
    /// The user's own, in Rune's accelerator syntax.
    Accelerator(String),
}

/// One action's row.
#[derive(Clone, Debug)]
pub struct Item {
    pub action: Action,
    pub section: &'static str,
    pub title: String,
    pub icon: &'static Icon,
    pub keys: Keys,
    /// Other words that find it.
    pub words: &'static str,
    /// The setting's value now.
    pub current: bool,
}

/// Every action there is for what's showing, in the order the palette lists them.
pub fn actions(now: &Showing) -> Vec<Item> {
    let item = |section, action, title: &str, icon, keys, words| Item { action, section, title: title.to_owned(), icon, keys, words, current: false };
    let mut out = Vec::new();
    if let Some(line) = now.on_line {
        let (title, icon) = match line {
            OnLine::Check => ("Check Task", icons::CHECK),
            OnLine::Uncheck => ("Uncheck Task", icons::CHECK),
            OnLine::OpenLink => ("Open Link", icons::LINK),
        };
        out.push(item("Notes", Action::Activate, title, icon, Keys::Fixed("↵"), "todo done toggle url"));
    }
    out.push(item("Notes", Action::New, "New Note", icons::PLUS, Keys::Fixed("⌘N"), "create add"));
    out.push(item("Notes", Action::Find, "Find Note…", icons::SEARCH, Keys::Fixed("⌘P"), "search open switch browse list"));
    if now.note.is_some() {
        if !now.file {
            out.push(item("Notes", Action::Rename, "Rename Note…", icons::PENCIL, Keys::None, "title name"));
        }
        out.push(item("Notes", Action::FindInNote, "Find in Note", icons::FIND_TEXT, Keys::Fixed("/"), "search text"));
        out.push(item("Notes", Action::Copy, "Copy Note as Markdown", icons::COPY, Keys::None, "clipboard export share"));
        out.push(item("Notes", Action::Attach, "Add Image…", icons::IMAGE, Keys::None, "attach insert picture photo screenshot file"));
        out.push(item("Notes", Action::Undo, "Undo", icons::UNDO, Keys::Fixed("u"), "revert back"));
        out.push(item("Notes", Action::Redo, "Redo", icons::REDO, Keys::Fixed("⌃r"), "again"));
        if !now.file {
            out.push(item("Notes", Action::Delete, "Delete Note…", icons::TRASH, Keys::Accelerator(now.delete_hotkey.clone()), "remove trash"));
        }
    }
    out.push(item("Notes Folder", Action::ShowFolder, "Show Notes Folder", icons::FOLDER, Keys::None, "finder files reveal markdown open"));
    if now.folder != Folder::Fixed {
        out.push(item("Notes Folder", Action::ChangeFolder, "Change Notes Folder…", icons::FOLDER, Keys::None, "move location sync directory"));
    }
    if now.folder == Folder::Chosen {
        out.push(item("Notes Folder", Action::DefaultFolder, "Use Default Notes Folder", icons::FOLDER, Keys::None, "reset location directory"));
    }
    for (theme, title) in [(Appearance::System, "Theme: System"), (Appearance::Light, "Theme: Light"), (Appearance::Dark, "Theme: Dark")] {
        out.push(Item { current: now.theme == theme, ..item("Appearance", Action::Theme(theme), title, icons::APPEARANCE, Keys::None, "appearance mode colours colors") });
    }
    for size in TextSize::ALL {
        out.push(Item { current: now.text_size == size, ..item("Appearance", Action::TextSize(size), &format!("Text Size: {}", size.label()), icons::TYPE, Keys::None, "font zoom bigger smaller") });
    }
    let (title, icon) = if now.counts { ("Hide Position and Word Count", icons::EYE_OFF) } else { ("Show Position and Word Count", icons::EYE) };
    out.push(item("Appearance", Action::Counts(!now.counts), title, icon, Keys::None, "status line column row words minimal"));
    out.push(item("rymi", Action::Settings, "Settings…", icons::GEAR, Keys::Fixed("⌘,"), "preferences options"));
    out.push(item("rymi", Action::ChangeHotkey, "Change Show/Hide Hotkey…", icons::KEYBOARD, Keys::Accelerator(now.hotkey.clone()), "shortcut keybinding global toggle"));
    out.push(item("rymi", Action::ChangeDeleteHotkey, "Change Delete Shortcut…", icons::KEYBOARD, Keys::Accelerator(now.delete_hotkey.clone()), "hotkey keybinding"));
    out.push(item("rymi", Action::VimKeys, "Edit Vim Keys…", icons::KEYBOARD, Keys::None, "keymap mappings config toml shortcuts"));
    out.push(item("rymi", Action::AgentSetup, "Copy Agent Setup", icons::BOT, Keys::None, "ai mcp claude opencode connect collaborate"));
    out.push(item("rymi", Action::Hide, "Hide Window", icons::EYE_OFF, Keys::Fixed("⌘W"), "close dismiss"));
    out.push(item("rymi", Action::Quit, "Quit rymi", icons::POWER, Keys::None, "exit close"));
    out
}

/// The items `query` finds, best first (all of them, in order, for an empty query): by title
/// fuzzily, then by a word they also answer to.
fn find(items: &[Item], query: &str) -> Vec<usize> {
    let q = query.trim();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let mut hits: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| {
            let score = fuzzy(q, &it.title).map(|s| 1 + s).or_else(|| contains_ci(it.words, q).then_some(0))?;
            Some((score, i))
        })
        .collect();
    hits.sort_by_key(|&(score, i)| (std::cmp::Reverse(score), i));
    hits.into_iter().map(|(_, i)| i).collect()
}

#[derive(Default)]
pub enum Phase {
    #[default]
    Closed,
    Open {
        query: Box<TextEdit>,
        /// The query `found` is for: the field differing means a search is due.
        searched: String,
        items: Vec<Item>,
        /// The rows showing, as indices into `items`.
        found: Vec<usize>,
        picked: usize,
    },
    /// Rename Note…: a field for the note's new name.
    Renaming {
        id: NoteId,
        title: Box<TextEdit>,
        /// The name that couldn't be used, and why; shown until it's edited.
        refused: Option<(String, String)>,
    },
}

pub enum Event {
    /// Open on these actions, searching `query`.
    Open { items: Vec<Item>, query: String },
    /// Input reached the field (the frame's poll): search if the query changed.
    Typed,
    /// Up (-1) or down (+1).
    Move(i32),
    /// Ask for the note's new name, starting from `title`.
    Rename { id: NoteId, title: String },
    /// The name couldn't be used.
    Refused(String),
    /// Run the picked action, or give the note its new name.
    Submit,
    /// Run the action in row `n` (a click).
    Pick(usize),
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Focus(&'static str),
    /// Scroll this row into view.
    Reveal(String),
    /// Give focus back to the note.
    Closed,
    Run(Action),
    /// Rename the note, then send [`Event::Close`] or [`Event::Refused`].
    Rename { id: NoteId, title: String },
}

/// The search field's key, for focus.
pub const QUERY_KEY: &str = "palette-query";

/// Row `n`'s key, for scrolling to it.
pub fn row_key(n: usize) -> String {
    format!("command-{n}")
}

#[derive(Default)]
pub struct CommandPalette {
    pub phase: Phase,
}

impl CommandPalette {
    pub fn is_open(&self) -> bool {
        !matches!(self.phase, Phase::Closed)
    }

    /// What its field holds while open.
    pub fn query(&self) -> Option<&str> {
        match &self.phase {
            Phase::Open { query, .. } => Some(&query.text),
            Phase::Renaming { title, .. } => Some(&title.text),
            Phase::Closed => None,
        }
    }

    /// The field that has the keyboard while open.
    pub(crate) fn field_mut(&mut self) -> Option<&mut TextEdit> {
        match &mut self.phase {
            Phase::Open { query, .. } => Some(query),
            Phase::Renaming { title, .. } => Some(title),
            Phase::Closed => None,
        }
    }

    /// The titles showing, the picked one first in line to run.
    pub fn titles(&self) -> Vec<&str> {
        match &self.phase {
            Phase::Open { items, found, .. } => found.iter().map(|&i| items[i].title.as_str()).collect(),
            Phase::Closed | Phase::Renaming { .. } => Vec::new(),
        }
    }
}

/// The one transition function.
pub fn step(palette: &mut CommandPalette, ev: Event) -> Vec<Effect> {
    match (&mut palette.phase, ev) {
        (_, Event::Open { items, query }) => {
            let found = find(&items, &query);
            palette.phase = Phase::Open { query: Box::new(TextEdit::new(query.clone())), searched: query, items, found, picked: 0 };
            vec![Effect::Focus(QUERY_KEY)]
        }
        (Phase::Open { query, searched, items, found, picked }, Event::Typed) => {
            if query.text == *searched {
                return vec![];
            }
            *searched = query.text.clone();
            *found = find(items, searched);
            *picked = 0;
            vec![Effect::Reveal(row_key(0))]
        }
        (Phase::Open { found, picked, .. }, Event::Move(d)) => {
            if found.is_empty() {
                return vec![];
            }
            *picked = (*picked as i32 + d).rem_euclid(found.len() as i32) as usize;
            vec![Effect::Reveal(row_key(*picked))]
        }
        (Phase::Open { picked, .. }, Event::Submit) => {
            let n = *picked;
            step(palette, Event::Pick(n))
        }
        (Phase::Open { items, found, .. }, Event::Pick(n)) => match found.get(n) {
            Some(&i) => {
                let action = items[i].action;
                palette.phase = Phase::Closed;
                // Closed first: an action that moves focus (Find Note…) has the last word.
                vec![Effect::Closed, Effect::Run(action)]
            }
            None => vec![],
        },
        (_, Event::Rename { id, title }) => {
            let mut edit = TextEdit::new(title);
            // Selected, so typing replaces it and an arrow edits it.
            edit.set_selection(0, edit.text.len());
            palette.phase = Phase::Renaming { id, title: Box::new(edit), refused: None };
            vec![Effect::Focus(QUERY_KEY)]
        }
        (Phase::Renaming { id, title, .. }, Event::Submit) => vec![Effect::Rename { id: id.clone(), title: title.text.trim().to_owned() }],
        (Phase::Renaming { title, refused, .. }, Event::Refused(why)) => {
            *refused = Some((title.text.clone(), why));
            vec![]
        }
        (Phase::Open { .. } | Phase::Renaming { .. }, Event::Close) => {
            palette.phase = Phase::Closed;
            vec![Effect::Closed]
        }
        (Phase::Renaming { .. }, Event::Typed | Event::Move(_) | Event::Pick(_)) | (Phase::Open { .. }, Event::Refused(_)) | (Phase::Closed, _) => vec![],
    }
}

/// What the palette needs from the app.
pub trait PaletteHost {
    fn command_palette(&self) -> &CommandPalette;
    fn command_palette_mut(&mut self) -> &mut CommandPalette;
    /// The colours to draw with.
    fn palette(&self) -> rymi_ui::Palette;
    fn send_palette(&mut self, ev: Event, tx: &mut rune::Tx);
}

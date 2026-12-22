//! The one table of commands: each row is a [`Command`]'s wire name, its CLI spelling, what it
//! does, an example that must parse back to it (`--check`), and whether only the running app
//! can answer it. `rymi help` and `docs/cli.md` are written from it.

use crate::proto::Command;

pub struct Row {
    /// The [`Command`]'s wire name.
    pub name: &'static str,
    pub usage: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

pub const COMMANDS: &[Row] = &[
    Row { name: "status", usage: "rymi status", summary: "What the window shows: note, Vim mode, theme, counts.", example: "rymi status" },
    Row { name: "show", usage: "rymi show", summary: "Shows the notes window (starting rymi if it isn't running).", example: "rymi show" },
    Row { name: "hide", usage: "rymi hide", summary: "Hides the window.", example: "rymi hide" },
    Row { name: "toggle", usage: "rymi toggle", summary: "Shows the window, or hides it if it shows: what the global hotkey does. Starts rymi if needed.", example: "rymi toggle" },
    Row { name: "quit", usage: "rymi quit", summary: "Quits rymi (hiding it keeps the global hotkey working).", example: "rymi quit" },
    Row { name: "list", usage: "rymi list", summary: "Every note, most recently changed first.", example: "rymi list" },
    Row { name: "search", usage: "rymi search <query…>", summary: "Notes whose title fuzzily matches, then notes whose text contains the query.", example: "rymi search groceries" },
    Row { name: "read", usage: "rymi read [note…]", summary: "Prints a note's Markdown (the open note by default).", example: "rymi read Groceries" },
    Row { name: "new", usage: "rymi new [--title <title>] [text…|-]", summary: "Creates a note (Untitled, titled by its first line, unless --title) and shows it if rymi runs. `-` reads stdin.", example: "rymi new --title Ideas \"# Ideas\"" },
    Row { name: "write", usage: "rymi write [--note <note>] [text…|-]", summary: "Replaces a note's text; with no text, reads stdin.", example: "rymi write --note Ideas \"# Ideas\"" },
    Row { name: "append", usage: "rymi append [--note <note>] [text…|-]", summary: "Adds text on a new line at the end of a note.", example: "rymi append --note Groceries \"- [ ] eggs\"" },
    Row { name: "attach", usage: "rymi attach [--note <note>] <image file>", summary: "Copies an image into the notes folder's attachments/ and adds it (`![](attachments/…)`) on a new line at the end of a note: what pasting an image does.", example: "rymi attach --note Ideas sketch.png" },
    Row { name: "open", usage: "rymi open <note…>", summary: "Shows a note in the window.", example: "rymi open Groceries" },
    Row { name: "rename", usage: "rymi rename [--note <note>] <title…>", summary: "Renames a note (its file).", example: "rymi rename --note Untitled \"Weekend plans\"" },
    Row { name: "delete", usage: "rymi delete [note…]", summary: "Moves a note to the trash (the notes folder's .trash/). Doesn't ask first, as the window does.", example: "rymi delete Groceries" },
    Row { name: "tasks", usage: "rymi tasks [note…]", summary: "Lists a note's task items, numbered.", example: "rymi tasks Groceries" },
    Row { name: "task", usage: "rymi task [--note <note>] <number>", summary: "Checks or unchecks a task item.", example: "rymi task --note Groceries 2" },
    Row { name: "keys", usage: "rymi keys <vim keys…>", summary: "Types keys into the Vim editor, in Vim's notation: `ggdd`, `ciwhello<Esc>`, `<C-r>`.", example: "rymi keys \"Goremember the milk<Esc>\"" },
    Row { name: "keymap", usage: "rymi keymap", summary: "Your own Vim mappings, by mode, and the file they're in, shared by every rune-vim app, with any lines that can't be used. Edit the file to change them; no restart.", example: "rymi keymap" },
    Row { name: "browse", usage: "rymi browse [query…]", summary: "Opens the note switcher (⌘P), searching the query.", example: "rymi browse plans" },
    Row { name: "close-browser", usage: "rymi browse --close", summary: "Closes the note switcher.", example: "rymi browse --close" },
    Row { name: "palette", usage: "rymi palette [query…]", summary: "Opens the command palette (⌘K), searching the query, and prints the commands it finds.", example: "rymi palette delete" },
    Row { name: "close-palette", usage: "rymi palette --close", summary: "Closes the command palette.", example: "rymi palette --close" },
    Row { name: "theme", usage: "rymi theme system|light|dark", summary: "The appearance: follow the system, or always light or dark (same as `rymi set theme`).", example: "rymi theme dark" },
    Row { name: "settings", usage: "rymi settings [general|appearance]", summary: "Opens the Settings window (⌘,) on a page.", example: "rymi settings appearance" },
    Row { name: "config", usage: "rymi config", summary: "Every setting: hotkeys, theme, text size, notes folder.", example: "rymi config" },
    Row { name: "set", usage: "rymi set <setting> <value…>", summary: "Changes a setting, as the Settings window does: `hotkey cmd+alt+n`, `delete-hotkey cmd+shift+backspace`, `theme system|light|dark`, `text-size small|default|large|x-large`, `notes-folder <folder>|default`.", example: "rymi set text-size large" },
];

impl Command {
    /// The wire name (the `command` field).
    pub fn name(&self) -> &'static str {
        match self {
            Command::Status => "status",
            Command::Show => "show",
            Command::Hide => "hide",
            Command::Toggle => "toggle",
            Command::Quit => "quit",
            Command::List => "list",
            Command::Search { .. } => "search",
            Command::Read { .. } => "read",
            Command::New { .. } => "new",
            Command::Write { .. } => "write",
            Command::Append { .. } => "append",
            Command::Attach { .. } => "attach",
            Command::Open { .. } => "open",
            Command::Rename { .. } => "rename",
            Command::Delete { .. } => "delete",
            Command::Tasks { .. } => "tasks",
            Command::Task { .. } => "task",
            Command::Keys { .. } => "keys",
            Command::Keymap => "keymap",
            Command::Browse { .. } => "browse",
            Command::CloseBrowser => "close-browser",
            Command::Palette { .. } => "palette",
            Command::ClosePalette => "close-palette",
            Command::Theme { .. } => "theme",
            Command::Settings { .. } => "settings",
            Command::Config => "config",
            Command::Set { .. } => "set",
        }
    }
}

/// Problems with the table: an example that doesn't parse to its row's command, or a wire name
/// serde doesn't write.
pub fn check() -> Vec<String> {
    let mut problems = Vec::new();
    for row in COMMANDS {
        let words = crate::cli::split_example(row.example);
        match crate::cli::parse(&words) {
            Ok(Some(p)) if p.command.name() == row.name => {
                let wire = serde_json::to_value(&p.command).ok().and_then(|v| v.get("command").and_then(|c| c.as_str()).map(str::to_owned));
                if wire.as_deref() != Some(row.name) {
                    problems.push(format!("{}: serde writes it as {wire:?}", row.name));
                }
            }
            Ok(Some(p)) => problems.push(format!("{}: its example parses to {}", row.name, p.command.name())),
            Ok(None) => problems.push(format!("{}: its example isn't a command", row.name)),
            Err(e) => problems.push(format!("{}: its example doesn't parse: {e}", row.name)),
        }
    }
    problems
}

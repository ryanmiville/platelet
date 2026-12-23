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
    /// Whether agents get it as an MCP tool ([`crate::mcp`]): only what working on the notes
    /// together needs. Driving the window (keys, the switcher, settings) stays the CLI's.
    pub agents: Agents,
}

/// Who besides the person may run a command through MCP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agents {
    /// A tool that only reads.
    Read,
    /// A tool that changes a note.
    Act,
    /// Not a tool: the CLI only.
    No,
}

pub const COMMANDS: &[Row] = &[
    Row { name: "status", usage: "rymi status", summary: "What the window shows: note, Vim mode, theme, counts.", example: "rymi status", agents: Agents::No },
    Row { name: "show", usage: "rymi show", summary: "Shows the notes window (starting rymi if it isn't running).", example: "rymi show", agents: Agents::No },
    Row { name: "hide", usage: "rymi hide", summary: "Hides the window.", example: "rymi hide", agents: Agents::No },
    Row { name: "toggle", usage: "rymi toggle", summary: "Shows the window, or hides it if it shows: what the global hotkey does. Starts rymi if needed.", example: "rymi toggle", agents: Agents::No },
    Row { name: "quit", usage: "rymi quit", summary: "Quits rymi (hiding it keeps the global hotkey working).", example: "rymi quit", agents: Agents::No },
    Row { name: "list", usage: "rymi list", summary: "Every note, most recently changed first.", example: "rymi list", agents: Agents::Read },
    Row { name: "search", usage: "rymi search <query…>", summary: "Notes whose title fuzzily matches, then notes whose text contains the query.", example: "rymi search groceries", agents: Agents::Read },
    Row { name: "read", usage: "rymi read [note…]", summary: "Prints a note's Markdown (the open note by default), as typed when it's open. `--json` adds its version.", example: "rymi read Groceries", agents: Agents::Read },
    Row { name: "new", usage: "rymi new [--title <title>] [--hidden] [text…|-]", summary: "Creates a note (Untitled, titled by its first line, unless --title) and shows it if rymi runs, unless --hidden. `-` reads stdin.", example: "rymi new --title Ideas \"# Ideas\"", agents: Agents::Act },
    Row { name: "write", usage: "rymi write [--note <note>] [--base <version>] [text…|-]", summary: "Replaces a note's text; with no text, reads stdin. With --base (the version `rymi --json read` gave), only your change from that text is made, keeping edits made since; where the note changed at the same place, it refuses.", example: "rymi write --note Ideas \"# Ideas\"", agents: Agents::Act },
    Row { name: "edit", usage: "rymi edit [--note <note>] --replace <old> --with <new>", summary: "Replaces text that appears exactly once in a note, as typed when it's open: the smallest edit, and safe while someone types elsewhere in it.", example: "rymi edit --note Groceries --replace eggs --with \"a dozen eggs\"", agents: Agents::Act },
    Row { name: "append", usage: "rymi append [--note <note>] [text…|-]", summary: "Adds text on a new line at the end of a note.", example: "rymi append --note Groceries \"- [ ] eggs\"", agents: Agents::Act },
    Row { name: "attach", usage: "rymi attach [--note <note>] <image file>", summary: "Copies an image into the notes folder's attachments/ and adds it (`![](attachments/…)`) on a new line at the end of a note: what pasting an image does.", example: "rymi attach --note Ideas sketch.png", agents: Agents::No },
    Row { name: "changes", usage: "rymi changes [note…]", summary: "What was written by hand since an agent last edited a note (or every note one edited), as a diff.", example: "rymi changes Groceries", agents: Agents::Read },
    Row { name: "watch", usage: "rymi watch [--note <note>] [--since <version>] [--timeout <seconds>]", summary: "Waits until a note changes from a version (the one it has now by default), then prints it. Exits 1 when the time runs out (60 s by default).", example: "rymi watch --note Groceries --timeout 30", agents: Agents::Read },
    Row { name: "agent", usage: "rymi agent", summary: "How to connect an AI agent: the MCP server's setup for Claude Code, OpenCode and other MCP clients.", example: "rymi agent", agents: Agents::No },
    Row { name: "mcp", usage: "rymi mcp [--as <name>]", summary: "The MCP server for agents, on stdin and stdout: reading, searching, creating and editing notes alongside you. It never drives the window. `--as` names the agent (else the client's own name).", example: "rymi mcp", agents: Agents::No },
    Row { name: "open", usage: "rymi open <note…|file.md>", summary: "Shows a note in the window, starting rymi if it isn't running. A Markdown file anywhere (`rymi ~/code/app/README.md` for short) opens where it is: saved in place, not added to your notes, never renamed or deleted by rymi, its pictures in `attachments/` beside it. A file that doesn't exist yet is made.", example: "rymi open ~/code/app/PLAN.md", agents: Agents::No },
    Row { name: "rename", usage: "rymi rename [--note <note>] <title…>", summary: "Renames a note (its file).", example: "rymi rename --note Untitled \"Weekend plans\"", agents: Agents::No },
    Row { name: "delete", usage: "rymi delete [note…]", summary: "Moves a note to the trash (the notes folder's .trash/). Doesn't ask first, as the window does.", example: "rymi delete Groceries", agents: Agents::No },
    Row { name: "tasks", usage: "rymi tasks [note…]", summary: "Lists a note's task items, numbered.", example: "rymi tasks Groceries", agents: Agents::Read },
    Row { name: "task", usage: "rymi task [--note <note>] <number>", summary: "Checks or unchecks a task item.", example: "rymi task --note Groceries 2", agents: Agents::Act },
    Row { name: "keys", usage: "rymi keys <vim keys…>", summary: "Types keys into the Vim editor, in Vim's notation: `ggdd`, `ciwhello<Esc>`, `<C-r>`.", example: "rymi keys \"Goremember the milk<Esc>\"", agents: Agents::No },
    Row { name: "keymap", usage: "rymi keymap", summary: "Your own Vim mappings, by mode, and the file they're in, shared by every rune-vim app, with any lines that can't be used. Edit the file to change them; no restart.", example: "rymi keymap", agents: Agents::No },
    Row { name: "browse", usage: "rymi browse [query…]", summary: "Opens the note switcher (⌘P), searching the query.", example: "rymi browse plans", agents: Agents::No },
    Row { name: "close-browser", usage: "rymi browse --close", summary: "Closes the note switcher.", example: "rymi browse --close", agents: Agents::No },
    Row { name: "palette", usage: "rymi palette [query…]", summary: "Opens the command palette (⌘K), searching the query, and prints the commands it finds.", example: "rymi palette delete", agents: Agents::No },
    Row { name: "close-palette", usage: "rymi palette --close", summary: "Closes the command palette.", example: "rymi palette --close", agents: Agents::No },
    Row { name: "theme", usage: "rymi theme system|light|dark", summary: "The appearance: follow the system, or always light or dark (same as `rymi set theme`).", example: "rymi theme dark", agents: Agents::No },
    Row { name: "settings", usage: "rymi settings [general|appearance]", summary: "Opens the Settings window (⌘,) on a page.", example: "rymi settings appearance", agents: Agents::No },
    Row { name: "config", usage: "rymi config", summary: "Every setting: hotkeys, theme, text size, counts, notes folder.", example: "rymi config", agents: Agents::No },
    Row { name: "set", usage: "rymi set <setting> <value…>", summary: "Changes a setting, as the Settings window does: `hotkey cmd+alt+n`, `delete-hotkey cmd+shift+backspace`, `theme system|light|dark`, `text-size small|default|large|x-large`, `counts on|off` (the status line's line:column and word count), `notes-folder <folder>|default`.", example: "rymi set text-size large", agents: Agents::No },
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
            Command::Edit { .. } => "edit",
            Command::Changes { .. } => "changes",
            Command::Watch { .. } => "watch",
            Command::Agent => "agent",
            Command::Mcp => "mcp",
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

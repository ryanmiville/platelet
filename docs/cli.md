# The `rymi` command line

Generated from `crates/rymi-control/src/table.rs` by `cargo run -p rymi-control -- --write`. Don't edit by hand.

Every action in the app is also a command, so anything a person can do an agent can do from a shell. Commands about the window need the app running; commands about the notes run without it, on the same `rymi-notes` functions (`crates/rymi-control/src/exec.rs`). `--json` prints the reply as the protocol writes it.

Agents work with rymi through its MCP server (`rymi mcp`, set up with `rymi agent`): the commands marked for agents are its tools, and nothing that drives the window is. `--as <name>` sends a command as an agent, so its edits are marked as that agent's.

| Command | Does | Example | Needs the app | Agents (MCP) |
| --- | --- | --- | --- | --- |
| `rymi status` | What the window shows: note, Vim mode, theme, counts. | `rymi status` | yes |  |
| `rymi show` | Shows the notes window (starting rymi if it isn't running). | `rymi show` | yes |  |
| `rymi hide` | Hides the window. | `rymi hide` | yes |  |
| `rymi toggle` | Shows the window, or hides it if it shows: what the global hotkey does. Starts rymi if needed. | `rymi toggle` | yes |  |
| `rymi quit` | Quits rymi (hiding it keeps the global hotkey working). | `rymi quit` | yes |  |
| `rymi list` | Every note, most recently changed first. | `rymi list` | no | reads |
| `rymi search <query…>` | Notes whose title fuzzily matches, then notes whose text contains the query. | `rymi search groceries` | no | reads |
| `rymi read [note…]` | Prints a note's Markdown (the open note by default), as typed when it's open. `--json` adds its version. | `rymi read Groceries` | no | reads |
| `rymi new [--title <title>] [--hidden] [text…\|-]` | Creates a note (Untitled, titled by its first line, unless --title) and shows it if rymi runs, unless --hidden. `-` reads stdin. | `rymi new --title Ideas "# Ideas"` | no | edits |
| `rymi write [--note <note>] [--base <version>] [text…\|-]` | Replaces a note's text; with no text, reads stdin. With --base (the version `rymi --json read` gave), only your change from that text is made, keeping edits made since; where the note changed at the same place, it refuses. | `rymi write --note Ideas "# Ideas"` | no | edits |
| `rymi edit [--note <note>] --replace <old> --with <new>` | Replaces text that appears exactly once in a note, as typed when it's open: the smallest edit, and safe while someone types elsewhere in it. | `rymi edit --note Groceries --replace eggs --with "a dozen eggs"` | no | edits |
| `rymi append [--note <note>] [text…\|-]` | Adds text on a new line at the end of a note. | `rymi append --note Groceries "- [ ] eggs"` | no | edits |
| `rymi attach [--note <note>] <image file>` | Copies an image into the notes folder's attachments/ and adds it (`![](attachments/…)`) on a new line at the end of a note: what pasting an image does. | `rymi attach --note Ideas sketch.png` | no |  |
| `rymi changes [note…]` | What was written by hand since an agent last edited a note (or every note one edited), as a diff. | `rymi changes Groceries` | no | reads |
| `rymi watch [--note <note>] [--since <version>] [--timeout <seconds>]` | Waits until a note changes from a version (the one it has now by default), then prints it. Exits 1 when the time runs out (60 s by default). | `rymi watch --note Groceries --timeout 30` | no | reads |
| `rymi agent` | How to connect an AI agent: the MCP server's setup for Claude Code, OpenCode and other MCP clients. | `rymi agent` | no |  |
| `rymi mcp [--as <name>]` | The MCP server for agents, on stdin and stdout: reading, searching, creating and editing notes alongside you. It never drives the window. `--as` names the agent (else the client's own name). | `rymi mcp` | no |  |
| `rymi open <note…\|file.md>` | Shows a note in the window, starting rymi if it isn't running. A Markdown file anywhere (`rymi ~/code/app/README.md` for short) opens where it is: saved in place, not added to your notes, never renamed or deleted by rymi, its pictures in `attachments/` beside it. A file that doesn't exist yet is made. | `rymi open ~/code/app/PLAN.md` | yes |  |
| `rymi rename [--note <note>] <title…>` | Renames a note (its file). | `rymi rename --note Untitled "Weekend plans"` | no |  |
| `rymi delete [note…]` | Moves a note to the trash (the notes folder's .trash/). Doesn't ask first, as the window does. | `rymi delete Groceries` | no |  |
| `rymi tasks [note…]` | Lists a note's task items, numbered. | `rymi tasks Groceries` | no | reads |
| `rymi task [--note <note>] <number>` | Checks or unchecks a task item. | `rymi task --note Groceries 2` | no | edits |
| `rymi keys <vim keys…>` | Types keys into the Vim editor, in Vim's notation: `ggdd`, `ciwhello<Esc>`, `<C-r>`. | `rymi keys "Goremember the milk<Esc>"` | yes |  |
| `rymi keymap` | Your own Vim mappings, by mode, and the file they're in, shared by every rune-vim app, with any lines that can't be used. Edit the file to change them; no restart. | `rymi keymap` | no |  |
| `rymi browse [query…]` | Opens the note switcher (⌘P), searching the query. | `rymi browse plans` | yes |  |
| `rymi browse --close` | Closes the note switcher. | `rymi browse --close` | yes |  |
| `rymi palette [query…]` | Opens the command palette (⌘K), searching the query, and prints the commands it finds. | `rymi palette delete` | yes |  |
| `rymi palette --close` | Closes the command palette. | `rymi palette --close` | yes |  |
| `rymi theme system\|light\|dark` | The appearance: follow the system, or always light or dark (same as `rymi set theme`). | `rymi theme dark` | no |  |
| `rymi settings [general\|appearance]` | Opens the Settings window (⌘,) on a page. | `rymi settings appearance` | yes |  |
| `rymi config` | Every setting: hotkeys, theme, text size, counts, notes folder. | `rymi config` | no |  |
| `rymi set <setting> <value…>` | Changes a setting, as the Settings window does: `hotkey cmd+alt+n`, `delete-hotkey cmd+shift+backspace`, `theme system\|light\|dark`, `text-size small\|default\|large\|x-large`, `counts on\|off` (the status line's line:column and word count), `notes-folder <folder>\|default`. | `rymi set text-size large` | no |  |

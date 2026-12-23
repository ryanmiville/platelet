# The `rymi-blood` command line

Generated from `libs/control/table.blood` by `scripts/docs.sh`. Don't edit by hand.

Every action in the app is also a command, so anything a person can do an agent can do from a shell. Commands about the window need the app running; commands about the notes run without it, on the same `libs/notes` functions (`libs/control/exec.blood`). `--json` prints the reply as the protocol writes it.

Agents work with rymi through its MCP server (`rymi-blood mcp`, set up with `rymi-blood agent`): the commands marked for agents are its tools, and nothing that drives the window is. `--as <name>` sends a command as an agent, so its edits are marked as that agent's.

| Command | Does | Example | Needs the app | Agents (MCP) |
| --- | --- | --- | --- | --- |
| `rymi-blood status` | What the window shows: note, Vim mode, theme, counts. | `rymi-blood status` | yes |  |
| `rymi-blood show` | Shows the notes window (starting rymi if it isn't running). | `rymi-blood show` | yes |  |
| `rymi-blood hide` | Hides the window. | `rymi-blood hide` | yes |  |
| `rymi-blood toggle` | Shows the window, or hides it if it shows: what the global hotkey does. Starts rymi if needed. | `rymi-blood toggle` | yes |  |
| `rymi-blood quit` | Quits rymi (hiding it keeps the global hotkey working). | `rymi-blood quit` | yes |  |
| `rymi-blood list` | Every note, most recently changed first. | `rymi-blood list` | no | reads |
| `rymi-blood search <query…>` | Notes whose title fuzzily matches, then notes whose text contains the query. | `rymi-blood search groceries` | no | reads |
| `rymi-blood read [note…]` | Prints a note's Markdown (the open note by default), as typed when it's open. `--json` adds its version. | `rymi-blood read Groceries` | no | reads |
| `rymi-blood new [--title <title>] [--hidden] [text…\|-]` | Creates a note (Untitled, titled by its first line, unless --title) and shows it if rymi runs, unless --hidden. `-` reads stdin. | `rymi-blood new --title Ideas "# Ideas"` | no | edits |
| `rymi-blood write [--note <note>] [--base <version>] [text…\|-]` | Replaces a note's text; with no text, reads stdin. With --base (the version `rymi-blood --json read` gave), only your change from that text is made, keeping edits made since; where the note changed at the same place, it refuses. | `rymi-blood write --note Ideas "# Ideas"` | no | edits |
| `rymi-blood edit [--note <note>] --replace <old> --with <new>` | Replaces text that appears exactly once in a note, as typed when it's open: the smallest edit, and safe while someone types elsewhere in it. | `rymi-blood edit --note Groceries --replace eggs --with "a dozen eggs"` | no | edits |
| `rymi-blood append [--note <note>] [text…\|-]` | Adds text on a new line at the end of a note. | `rymi-blood append --note Groceries "- [ ] eggs"` | no | edits |
| `rymi-blood attach [--note <note>] <image file>` | Copies an image into the notes folder's attachments/ and adds it (`![](attachments/…)`) on a new line at the end of a note: what pasting an image does. | `rymi-blood attach --note Ideas sketch.png` | no |  |
| `rymi-blood changes [note…]` | What was written by hand since an agent last edited a note (or every note one edited), as a diff. | `rymi-blood changes Groceries` | no | reads |
| `rymi-blood watch [--note <note>] [--since <version>] [--timeout <seconds>]` | Waits until a note changes from a version (the one it has now by default), then prints it. Exits 1 when the time runs out (60 s by default). | `rymi-blood watch --note Groceries --timeout 30` | no | reads |
| `rymi-blood agent` | How to connect an AI agent: the MCP server's setup for Claude Code, OpenCode and other MCP clients. | `rymi-blood agent` | no |  |
| `rymi-blood mcp [--as <name>]` | The MCP server for agents, on stdin and stdout: reading, searching, creating and editing notes alongside you. It never drives the window. `--as` names the agent (else the client's own name). | `rymi-blood mcp` | no |  |
| `rymi-blood open <note…\|file.md>` | Shows a note in the window, starting rymi if it isn't running. A Markdown file anywhere (`rymi-blood ~/code/app/README.md` for short) opens where it is: saved in place, not added to your notes, never renamed or deleted by rymi, its pictures in `attachments/` beside it. A file that doesn't exist yet is made. | `rymi-blood open ~/code/app/PLAN.md` | yes |  |
| `rymi-blood rename [--note <note>] <title…>` | Renames a note (its file). | `rymi-blood rename --note Untitled "Weekend plans"` | no |  |
| `rymi-blood delete [note…]` | Moves a note to the trash (the notes folder's .trash/). Doesn't ask first, as the window does. | `rymi-blood delete Groceries` | no |  |
| `rymi-blood tasks [note…]` | Lists a note's task items, numbered. | `rymi-blood tasks Groceries` | no | reads |
| `rymi-blood task [--note <note>] <number>` | Checks or unchecks a task item. | `rymi-blood task --note Groceries 2` | no | edits |
| `rymi-blood keys <vim keys…>` | Types keys into the Vim editor, in Vim's notation: `ggdd`, `ciwhello<Esc>`, `<C-r>`. | `rymi-blood keys "Goremember the milk<Esc>"` | yes |  |
| `rymi-blood keymap` | Your own Vim mappings, by mode, and the file they're in, shared by every rune-vim app, with any lines that can't be used. Edit the file to change them; no restart. | `rymi-blood keymap` | no |  |
| `rymi-blood browse [query…]` | Opens the note switcher (⌘P), searching the query. | `rymi-blood browse plans` | yes |  |
| `rymi-blood browse --close` | Closes the note switcher. | `rymi-blood browse --close` | yes |  |
| `rymi-blood palette [query…]` | Opens the command palette (⌘K), searching the query, and prints the commands it finds. | `rymi-blood palette delete` | yes |  |
| `rymi-blood palette --close` | Closes the command palette. | `rymi-blood palette --close` | yes |  |
| `rymi-blood theme system\|light\|dark` | The appearance: follow the system, or always light or dark (same as `rymi-blood set theme`). | `rymi-blood theme dark` | no |  |
| `rymi-blood settings [general\|appearance]` | Opens the Settings window (⌘,) on a page. | `rymi-blood settings appearance` | yes |  |
| `rymi-blood config` | Every setting: hotkeys, theme, text size, counts, notes folder. | `rymi-blood config` | no |  |
| `rymi-blood set <setting> <value…>` | Changes a setting, as the Settings window does: `hotkey cmd+alt+b`, `delete-hotkey cmd+shift+backspace`, `theme system\|light\|dark`, `text-size small\|default\|large\|x-large`, `counts on\|off` (the status line's line:column and word count), `notes-folder <folder>\|default`. | `rymi-blood set text-size large` | no |  |

# The `platelet` command line

Generated from `libs/control/table.blood` by `scripts/docs.sh`. Don't edit by hand.

Every action in the app is also a command, so anything a person can do an agent can do from a shell. Commands about the window need the app running; commands about the notes run without it, on the same `libs/notes` functions (`libs/control/exec.blood`). `--json` prints the reply as the protocol writes it.

Agents can use these commands from a shell ([`skills/platelet`](../skills/platelet/SKILL.md) teaches them how) or connect to the MCP server (`platelet mcp`, set up with `platelet agent`): the commands marked for agents are its tools, and nothing that drives the window is. `--as <name>` sends a command as an agent, so its edits are marked as that agent's.

| Command | Does | Example | Needs the app | Agents (MCP) |
| --- | --- | --- | --- | --- |
| `platelet status` | Shows the open note, Vim mode, theme, counts and any save warning. | `platelet status` | yes |  |
| `platelet show` | Shows the notes window (starting Platelet if it isn't running). | `platelet show` | yes |  |
| `platelet hide` | Hides the window. | `platelet hide` | yes |  |
| `platelet toggle` | Shows the window, or hides it if it shows: what the global hotkey does. Starts Platelet if needed. | `platelet toggle` | yes |  |
| `platelet quit` | Quits Platelet (hiding it keeps the global hotkey working). | `platelet quit` | yes |  |
| `platelet list` | Every note, most recently changed first. | `platelet list` | no | reads |
| `platelet search <query…>` | Notes whose title fuzzily matches, then notes whose text contains the query. | `platelet search groceries` | no | reads |
| `platelet read [note…]` | Prints a note's Markdown (the open note by default), as typed when it's open. `--json` adds its version. | `platelet read Groceries` | no | reads |
| `platelet render [--lines <from>-<to>] [--theme light\|dark] [--out <file.png>] [note…\|-]` | Draws a note into PNG files as it reads in the window, without showing anything, and prints their paths with the lines each shows: how an agent checks that a diagram or a table came out right. Says so when a diagram can't be read or is wider than the page, or a picture can't be shown. A long note makes several files. `-` draws Markdown from stdin that is in no note yet, its images found from the working directory. Without --out they are kept for a day in the data folder's `renders/`. | `platelet render --lines 12-30 Ideas` | no | reads |
| `platelet new [--title <title>] [--hidden] [text…\|-]` | Creates a note (Untitled, titled by its first line, unless --title) and shows it if Platelet runs, unless --hidden. `-` reads stdin. | `platelet new --title Ideas "# Ideas"` | no | edits |
| `platelet write [--note <note>] [--base <version>] [text…\|-]` | Replaces a note's text; with no text, reads stdin. With --base (the version `platelet --json read` gave), only your change from that text is made, keeping edits made since; where the note changed at the same place, it refuses. | `platelet write --note Ideas "# Ideas"` | no | edits |
| `platelet edit [--note <note>] --replace <old> --with <new>` | Replaces text that appears exactly once in a note, as typed when it's open: the smallest edit, and safe while someone types elsewhere in it. | `platelet edit --note Groceries --replace eggs --with "a dozen eggs"` | no | edits |
| `platelet append [--note <note>] [text…\|-]` | Adds text on a new line at the end of a note. | `platelet append --note Groceries "- [ ] eggs"` | no | edits |
| `platelet attach [--note <note>] <image file>` | Copies an image into the notes folder's attachments/ and adds it (`![](attachments/…)`) on a new line at the end of a note: what pasting an image does. | `platelet attach --note Ideas sketch.png` | no |  |
| `platelet changes [note…]` | What was written by hand since an agent last edited a note (or every note one edited), as a diff. | `platelet changes Groceries` | no | reads |
| `platelet watch [--note <note>] [--since <version>] [--timeout <seconds>]` | Waits until a note changes from a version (the one it has now by default), then prints it. Exits 1 when the time runs out (60 s by default). | `platelet watch --note Groceries --timeout 30` | no | reads |
| `platelet comment [--note <note>] --on <text> [--image <file>]… [--to <agent>] <comment…>` | Leaves a comment for your agent on text that appears exactly once in a note: what ⌘/ does. With Platelet running it goes to the agent listening for comments, the newest of several, or to OpenCode, which Platelet runs itself, when none is; --to picks one of them (`platelet status` lists those listening). It never goes in the note, and is gone once an agent has done what it asks. With --image, the agent sees that picture too: what pasting one in the comment does. | `platelet comment --note Groceries --on eggs "make it a dozen"` | no |  |
| `platelet comments [--after <id>] [--wait <seconds>] [note…]` | The comments waiting for an agent, on a note or on all of them. With --wait, waits that long for one if there is none, and exits 1 if none comes. | `platelet comments --wait 30` | no | reads |
| `platelet resolve <id>` | Takes a comment away: dealt with, or withdrawn. An agent's edit to the words a comment is on does so by itself. | `platelet resolve 3` | no | edits |
| `platelet agent` | How to connect an AI agent: the MCP server's setup for Claude Code, OpenCode and other MCP clients. | `platelet agent` | no |  |
| `platelet mcp [--as <name>]` | The MCP server for agents, on stdin and stdout: reading, searching, creating and editing notes alongside you. It never drives the window. `--as` names the agent (else the client's own name). | `platelet mcp` | no |  |
| `platelet open <note…\|file.md>` | Shows a note in the window, starting Platelet if it isn't running. A Markdown file anywhere (`platelet ~/code/app/README.md` for short) opens where it is: saved in place, not added to your notes, never renamed or deleted by Platelet, its pictures in `attachments/` beside it. A file that doesn't exist yet is made. | `platelet open ~/code/app/PLAN.md` | yes |  |
| `platelet rename [--note <note>] <title…>` | Renames a note (its file). | `platelet rename --note Untitled "Weekend plans"` | no |  |
| `platelet delete [note…]` | Moves a note to the trash (the notes folder's .trash/). Doesn't ask first, as the window does. | `platelet delete Groceries` | no |  |
| `platelet tasks [note…]` | Lists a note's task items, numbered. | `platelet tasks Groceries` | no | reads |
| `platelet task [--note <note>] <number>` | Checks or unchecks a task item. | `platelet task --note Groceries 2` | no | edits |
| `platelet editor <action>` | Runs an action in the open editor: retry-save, save-copy, indent, outdent, move-up, move-down, previous-heading, next-heading, fold, close-fold, open-fold, toggle-tree, fold-tree, unfold-tree, fold-all, unfold-all, fold-more, fold-less, source, note-link, copy-rich. | `platelet editor next-heading` | yes |  |
| `platelet keys <vim keys…>` | Types keys into the editor, in Vim's notation: `ggdd`, `ciwhello<Esc>`, `<C-r>`, `<D-a>` (⌘A), `<S-Left>`. | `platelet keys "Goremember the milk<Esc>"` | yes |  |
| `platelet keymap` | Your own Vim mappings, by mode, and the file they're in, shared by every blood-vim app, with any lines that can't be used. Edit the file to change them; no restart. | `platelet keymap` | no |  |
| `platelet browse [query…]` | Opens the note switcher (⌘P), searching the query. | `platelet browse plans` | yes |  |
| `platelet browse --close` | Closes the note switcher. | `platelet browse --close` | yes |  |
| `platelet palette [query…]` | Opens the command palette (⌘K), searching the query, and prints the commands it finds. | `platelet palette delete` | yes |  |
| `platelet palette --close` | Closes the command palette. | `platelet palette --close` | yes |  |
| `platelet authors` | Shows who wrote the open note, in the window (Show Who Wrote This, in the palette), and prints the lines each agent wrote. | `platelet authors` | yes |  |
| `platelet authors --close` | Stops showing who wrote the note. | `platelet authors --close` | yes |  |
| `platelet theme system\|light\|dark` | The appearance: follow the system, or always light or dark (same as `platelet set theme`). | `platelet theme dark` | no |  |
| `platelet settings [general\|shortcuts\|agents\|appearance]` | Opens the Settings window (⌘,) on a page. | `platelet settings appearance` | yes |  |
| `platelet config` | Every setting: the hotkey, every action's shortcut, theme, accent, text size, counts, Vim mode, menu bar icon, launch at login, the model and thinking level OpenCode is asked with, notes folder. | `platelet config` | no |  |
| `platelet models [words]` | The models OpenCode has, for `platelet set agent-model`, or just those the words find, and the thinking levels of the one that is set. It asks OpenCode, which takes a second or so. | `platelet models claude` | no |  |
| `platelet set <setting> <value…>` | Changes a setting, as the Settings window does: `hotkey opt+.`, `shortcut <action> cmd+shift+c\|default\|none` (any action in the command palette: `platelet config` lists them), `theme system\|light\|dark`, `accent garnet\|iris`, `text-size small\|default\|large\|x-large`, `counts on\|off` (the status line's line:column and word count), `vim on\|off` (off: notes edit like any text field), `menu-bar on\|off` (Platelet's icon in a Mac's menu bar), `launch-at-login on\|off` (start Platelet.app in the background at macOS login), `agent-model <provider/model>\|default` and `agent-thinking <level>\|default` (what OpenCode answers your comments with when Platelet runs it: `platelet models` lists them, and changing the model takes the level back to the default), `notes-folder <folder>\|default`. | `platelet set text-size large` | no |  |

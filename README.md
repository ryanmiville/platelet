<picture>
  <source media="(prefers-color-scheme: dark)" srcset="packaging/Platelet.icon/Assets/PaperDark.svg">
  <img align="right" width="80" height="80" alt="" src="packaging/Platelet.icon/Assets/Paper.svg">
</picture>

# Platelet

> [!CAUTION]
> **This is experimental personal software.** I build it for myself. You are free to use it, but I
> make no guarantees or promises about anything: it may break, change or lose your notes at any time,
> and there may be no support or fixes. Back up your notes and use it at your own risk.

Quick Markdown notes in a floating window you summon with a hotkey, with Vim motions when you
write, and room for your AI agent to work in the same note as you. Written in
[Blood](https://github.com/anomalyco/blood).

- **Notes are files:** one `.md` file per note in a folder you can open in anything. A note you
  haven't named shows its first line as its title.
- **Rendered while you write**, like Obsidian's Live Preview: headings, emphasis, links, bullets,
  task boxes, quotes, tables, pictures, coloured code and Mermaid diagrams draw rendered, and only
  the line under the cursor shows its Markdown. There is no separate preview.
- **Vim motions** in the editor ([`libs/blood-vim`](libs/blood-vim/README.md)): Normal, Insert, Visual and Visual
  Line modes, operators and text objects, counts, `.`, undo and registers. What you yank flashes
  gold and goes on the clipboard.
- **Or no Vim:** turn Vim mode off in Settings, with `⌘K`, or with `platelet set vim off`, and notes
  edit like any Mac text field. `⌘A`, `⇧` with the arrows and dragging select in Insert mode too.
- **Getting around:** `<C-d>`/`<C-u>` and the other scrolling keys, `zz`, `/` search (its text shows
  in the status line), marks, and `j`/`k` through a wrapped paragraph's rows.
- **Your own Vim keys:** a line like `gl = "$"` in `~/.config/blood-vim/config.toml` works here,
  and in every app built on blood-vim, without a restart
  ([how](libs/blood-vim/README.md#your-own-keys)). `platelet keymap` lists them and
  any line that can't be used.
- **Quick:** `⌥.` (or `platelet toggle`) shows and hides the window; `⌘P` finds a note; `⌘N`
  starts one; `⌘K` finds any command.
- **Works with agents:** Claude Code, or any MCP client, reads and edits your notes while you type
  ([below](#working-with-an-agent)).
- **Scriptable:** everything is also a command. `platelet help`, or [`docs/cli.md`](docs/cli.md).

## Working with an agent

<img src="docs/agent.png" width="600" alt="A note Claude has just edited: the new section and the words it added glow gold, its named caret is at the end, and its badge is beside the title.">

Bring the agent you already use. Platelet has an MCP server, so you can ask Claude to plan the trip in
your note, tidy a list or pick up your open tasks, and carry on writing in that note while it works.

- **It edits around you.** The agent sees the note as you've typed it so far, and its changes merge
  into yours. The line you're on stays put. If you both changed the same place, its edit is refused
  and it has to read the note again, so it never writes over your words.
- **You see what it did.** New text fades in and glows gold for a few seconds. A badge beside the
  title says an agent is here, a caret with its name shows where it last wrote, and a gold rail
  marks what you haven't seen yet: it goes once you've had those lines in front of you for a few seconds.
  Notes with some you haven't seen have a gold dot in `⌘P`.
  Later, **Show Who Wrote This** in `⌘K` puts a name to every line an agent wrote, until `Esc`.
- **It checks how it looks.** An agent can have the note drawn as you see it, diagrams and all, and fix
  what came out wrong before you get to it. Nothing shows on your screen.
- **You're in charge.** Each of its edits is one step to undo with `u`. It can't move your cursor,
  switch the note you're looking at or show the window.
- **Point at what you want changed.** Select some text, press `⌘/` and say what to do with it: "make this
  shorter". The words are underlined until the agent has done it, and nothing is added to your Markdown
  ([how](#comments)).
- **It can follow you, too.** It can ask what you've written since its last edit, or wait for your next
  change.
- **Any Markdown file:** `platelet ~/code/app/PLAN.md` opens a file where it is, and you can work on it
  together in the same way.

To connect Claude Code:

```sh
claude mcp add platelet -- platelet mcp
```

For OpenCode, Claude Desktop, Cursor and others, `platelet agent` prints the setup (or pick **Copy Agent
Setup** in `⌘K`). It works with the window closed too.

### Comments

`⌘/` on a selection, or on the line you're on, asks for something there: "make this a table", "add the
weather for Saturday in Atlanta". If you have [OpenCode](https://opencode.ai), that's all there is to set
up. Platelet runs it in the background, and the answer takes the place of what you selected, or is added
to it. One `u` takes it back.

- When it makes a diagram, it sees how that looks and can fix it before it lands in your note.
- Settings (`⌘,`) → **Agents** picks the model and how hard it thinks, from what your OpenCode has. Or
  `platelet models`, then `platelet set agent-model <provider/model>` and `platelet set agent-thinking high`.
- The rest is OpenCode as you've set it up: your default model, tools, MCP servers and permissions. It gets the whole
  note, and works in the note's folder, so it can read your other notes.
- When it needs your permission for something, Platelet asks beside your words. `⌘/` then answers with
  the keyboard. Nothing is allowed for you.
- To let it search the web, pick a search provider once in OpenCode: ask it there to search for something.
- If OpenCode is installed somewhere unusual, set `PLATELET_OPENCODE` to its path.

An agent you already have open can take your comments instead. Once a session, tell it to listen:

> Subscribe to my Platelet comments and do what each one asks.

The comment box says who will get what you write, such as "to Claude Code", as long as that agent is listening. `⇥`
or a click on the name gives it to another one, or to OpenCode. The underline is dashed while the
comment waits and solid once the agent has read it, and it goes when the agent edits those words. `⌘/` on
the underlined words changes the comment, and emptying it takes it back.

Paste an image into a comment with `⌘V` and the agent sees it too: a photo of a whiteboard with "turn this into a
diagram", say. It shows as a thumbnail, a click takes it out again, and it never goes in the note. Your agent's
model has to be one that takes images.

Those comments arrive as [MCP events](https://modelcontextprotocol.io/extensions/events/overview), which few
clients have yet: OpenCode 2.4 or later, and Claude Code as an experiment, started with
`CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS=1 claude`. With any other, leave your comments and ask it to do what they
say.

### From a shell

An agent with a shell can use the `platelet` command instead, which also opens notes and changes
settings when you ask. [The Platelet skill](skills/platelet/SKILL.md) teaches it how:

```sh
npx skills add ryanmiville/platelet --skill platelet --global
```

## Keys

| Keys | Does |
| --- | --- |
| `⌥.` | Show or hide Platelet from anywhere (Settings, or `platelet set hotkey`) |
| `↵` | On a task: check or uncheck it. On a link: open it (Normal mode; `⌘↵` with Vim off, or click the box) |
| `⌘A` `⌘C` `⌘X` `⌘V` `⌘Z` `⇧⌘Z` | Select all, copy, cut, paste, undo, redo |
| `↵` while typing | Continue a list, task or quote. Press again on an empty item to finish. Vim’s `o` and `O` also carry the marker |
| `⇥` `⇧⇥` | Indent or outdent a list or selection. In a table, select the next or previous cell. Tab in the last cell adds a row |
| `⌘]` `⌘[` | Indent or outdent the current line or selection by two spaces |
| `⌥⌘↑` `⌥⌘↓` | Move lines up or down |
| `⌥⌘[` `⌥⌘]` | Go to the previous or next heading |
| `⌥⌘F` | Fold or unfold the current section. Moving into a folded section opens it. Editing the note clears folds |
| `⇧⌘M` | Toggle source for this note until you switch notes |
| `[[` | Link another note by title. Use ↑↓ to choose and Tab or Return to insert. A selection can be wrapped with **Insert Note Link** in ⌘K |
| `⌘V` on selected words | Turn them into a link when the clipboard holds a URL |
| `⌥⌘C` | Copy a selection as formatted text. macOS also gets the Markdown as plain text. Linux needs `xclip` for HTML |
| `⌘S` | Retry a failed save |
| `⌘F` `⌘G` `⇧⌘G` | Find in the note, then the next or previous match |
| `⌘K` | Command palette: every action (rename, copy, add an image, themes, settings, quit…), by fuzzy search, with its shortcut (↑↓ or `⌃P` `⌃N`, ↵). `⇥` sets the picked action's shortcut |
| `⌘P` | Find a note (↑↓ or `⌃P` `⌃N`, ↵) |
| `⌘N` | New note |
| `⌘/` | Leave a comment for your agent on the selection, or the line ([how](#comments)) |
| `⌃X` | Delete the open note, or the one picked in `⌘P` (asks first; it goes to the notes folder's `.trash/`). `⇧Ctrl⌫` off macOS. It wins over Vim's `⌃X`; `"g-" = "<C-x>"` in [your Vim keys](libs/blood-vim#your-own-keys) gives that another key |
| `⌘,` | Settings |
| `⌘W` | Hide the window |

Hover a heading to reveal its arrow in the left margin. Click the arrow to fold the section.
Click the right-pointing arrow to reopen it. Clicking the heading text still places the cursor.

With Vim enabled, these Normal mode keys work anywhere in a section.

| Keys | Action |
| --- | --- |
| `za` | Toggle the section, preserving folds inside it |
| `zc` / `zo` | Close / open one fold |
| `zA` | Toggle the section and all its subsections |
| `zC` / `zO` | Close / open the section and all its subsections |
| `zm` / `zr` | Fold / unfold one level across the note |
| `zM` / `zR` | Close / open every section |

Platelet derives folds from Markdown headings. Vim’s manual range operator `zf` doesn’t apply.

Every action in the command palette can have a shortcut, or another one than it has: press `⇥` on it in
`⌘K`, or open Settings, Shortcuts. From a script, `platelet set shortcut copy cmd+shift+c` (`default`
and `none` work too), and `platelet config` lists them all. A shortcut needs `⌘` or `⌃`.

On a Mac the drop in the menu bar has the same: show or hide Platelet, a new note, find one, Settings,
quit. Hide it in Settings, General, or with `platelet set menu-bar off`.

To start Platelet.app in the background when you log in to your Mac, turn on **Launch at login**
in Settings → General, or run `platelet set launch-at-login on`. Turn it off with `platelet set launch-at-login off`.

Off macOS `⌘` is `Ctrl`, and there is no menu bar icon or global hotkey: bind `platelet toggle` in your desktop's
settings.

## If a save fails

Platelet saves each edit by replacing the note atomically. If it can’t write, it keeps the text
open, shows a warning at the foot of the window and retries even while hidden. **Draft kept** means
a copy in `recovery.json` in the app’s data folder will be restored on the next launch. If the
draft can only be kept in memory, Platelet refuses to quit. Keep it open and use **Copy Note as
Markdown** in ⌘K to put the text somewhere safe.

Independent changes on disk merge automatically. When the same passage changed in both versions,
or the original file disappeared, Platelet leaves the file alone. Restore the file and use
**Retry Save**, or use **Save a Copy** in ⌘K to keep your draft as a separate note. Switching
notes waits until the draft is safe. An unreadable recovery file stays in place. Back it up before
repairing it or moving it aside, then retry.

## Where things are kept

Notes, settings and the socket are in `~/Library/Application Support/platelet` on macOS and
`~/.local/share/platelet` on Linux. `PLATELET_HOME` uses another folder for all of it, and
`PLATELET_NOTES_DIR` (or Settings) another folder for the notes.

## Install

On an Apple Silicon Mac with macOS 15 or newer, with [Homebrew](https://brew.sh):

```sh
brew install --cask ryanmiville/tap/platelet
open -a Platelet
```

That puts `Platelet.app` in `/Applications` and `platelet` on your `PATH`. Later,
`brew upgrade --cask platelet` updates it, and `brew uninstall --cask platelet` removes it and leaves
your notes and settings where they are.

### From source

Needs [Blood](https://github.com/anomalyco/blood) 0.0.26 and Clang 16 or newer. The toolchain runs
on macOS 15 or newer (Apple Silicon) and on x86-64 Linux.

```sh
git clone --depth 1 --branch v0.0.26 https://github.com/anomalyco/blood /tmp/blood
sh /tmp/blood/tools/install/install.sh --version 0.0.26    # into ~/.blood
export PATH="$HOME/.blood/bin:$PATH"
```

Set `BLOOD_CC` if `clang` isn't the one to use (`BLOOD_CC=clang-19`). On Linux the window also needs
[wgpu-native](https://github.com/gfx-rs/wgpu-native) v29 in `/usr/local` and the development packages of
Wayland, xkbcommon, XCB (with RandR), HarfBuzz, Fontconfig and FreeType. A part whose headers are missing
is left out without a word, so a build that draws nothing is short of one. `zenity` (the file
picker) and `xclip` (pasting pictures) are used if they are there.

On a Mac, building the bundle requires Xcode 26 or newer to compile the light and dark
app icons from [Platelet.icon](packaging/Platelet.icon). From a checkout:

```sh
scripts/build-app.sh --install     # Platelet.app in /Applications, platelet on your PATH
```

(Don't `cp` over an installed app: macOS then kills it at launch.) Releases are manual:
`scripts/release.sh`, on a Mac or as the Release workflow, publishes `platelet.zip` and the
`platelet` cask.

Releases, including `scripts/release.sh --zip`, require the original **Platelet Code Signing**
certificate so macOS can keep permissions across upgrades. On a new release Mac, import the
backed-up `platelet-signing.p12` into the login keychain with Keychain Access. GitHub Actions
uses `PLATELET_SIGN_P12` (base64) and `PLATELET_SIGN_P12_PASSWORD`. Keep a separate backup
of both. Local builds use the same identity when available and otherwise sign ad hoc.

## Run

```sh
scripts/deps.sh                                          # once, and when patches/ changes
blood run app                                            # the app
blood run app -- help                                    # the command line
PLATELET_HOME=/tmp/demo blood run app                    # against a scratch folder
blood build app --release -o out/platelet                # a build to keep, with assets/ beside it
```

## From the command line

```sh
platelet new --title Groceries "- [ ] eggs\n- [ ] milk"
platelet append --note Groceries "- [ ] bread"
platelet task --note Groceries 1
platelet open Groceries && platelet keys "Gofresh basil<Esc>"
platelet search basil
platelet --json status
```

Commands about the notes run with the app closed too, on the same code the app runs.

## Working on it

```sh
scripts/look.sh            # build, then draw every scene headless to /tmp/platelet-look/*.png
scripts/dev.sh             # the live window, built and started again as you save
blood test                 # the engines' checks
```

See [`AGENTS.md`](AGENTS.md) and [`ARCHITECTURE.md`](ARCHITECTURE.md) for how it's put together.

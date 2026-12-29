# Architecture

Platelet is laid out for **progressive disclosure**: engines at the bottom, one package per feature
above them, and a thin app on top. Every package of the workspace (`workspace.blood`) is listed once
below. Packages are folders with a `package.blood`, and a package's name is its folder's.

## 1. Layout

### `features/`: anything with UI

One package per user-facing feature: its explicit state machine (`Phase`, `Event`, `step`), what it
asks of the app (`Effect`), and its view. Features never depend on each other; the app passes
between them.

| Package | Scope | The app's side |
| --- | --- | --- |
| `editor` | The note: one live-preview editor. `libs/blood-vim` holds the text and answers keys, `notes.live` decides which syntax hides, `libs/page` lays it out (`sheet.blood`), `paint.blood` draws it. ↵ checks a task or opens a link; image lines draw as their pictures (`album.blood`), Mermaid blocks as diagrams (`plate.blood`), fenced code in its language's colours; yanked text flashes (`flash.blood`); an agent's change comes in around the line you are on (`landing.blood`, `landing_paint.blood`), and the agent shows as a guest: a badge and a caret (`guest.blood`); comments for agents are underlined (`marks.blood`); scrolling (`scroll.blood`); the status line (`status.blood`); saving what changed | `app/notes.blood`, `keys.blood` |
| `palette` | The command palette (⌘K): every `Action` with its shortcut, for what's showing (`actions.blood`), searched by name, then by the other words it answers to. Rename Note… asks for the new name in the same popover, and ⇥ records the picked action's shortcut there | `app/panels.blood` |
| `switcher` | The note switcher (⌘P): its search field, rows, and the delete shortcut on the picked note | `app/panels.blood` |
| `confirm` | The question before a note is deleted; it has the whole keyboard while it asks. `platelet delete` doesn't ask | `app/panels.blood` |
| `comment` | Leaving a comment for an agent (⌘/): the field under what is selected, which wraps and grows as it is typed in, and the pictures pasted into it | `app/comments.blood` |
| `errand` | The agent Platelet runs itself for a comment nobody is listening for: whether it is at one, the leave it asks for, and what went wrong | `app/errands.blood` |
| `settings` | The Settings window (⌘,): a floating sidebar and inset cards. General: Vim mode, the menu bar icon, the folders. Shortcuts: the hotkey and every action's keys, recorded by pressing them. Agents: the model and thinking level OpenCode is asked with, picked from a searched list (`picker.blood`) of what it has (`catalogue.blood`). Appearance: theme, accent, text size, counts, a preview. Every change is a `notes.Setting`, applied as `platelet set` applies it | `app/settings.blood` |

### `libs/`: engines, and the look

None but `look` reaches the UI toolkit.

| Package | Scope |
| --- | --- |
| `notes` | The notes folder (`store.blood`: one `.md` file per note, its name the id and title; atomic writes; trash to `.trash/`; a Markdown file elsewhere is a note whose id is its absolute path), derived titles, fuzzy search, Markdown edits (`edit.blood`), what the live preview hides and styles (`live.blood`), pictures beside notes (`attach.blood`), agents' edits (`merge.blood`: 3-way merges; `authors.blood`: who wrote each line; `journal.blood`: the versions agents read), the comments left for them (`comments.blood`, their pictures in `comment_images.blood`), and the prefs the app and the command line share (`prefs.json`), the actions a shortcut can run (`shortcuts.blood`). `paths.blood` is the one place that decides where Platelet keeps things |
| `blood-vim` | The Vim engine (namespace `vim`), to become a library of its own: it depends on nothing of Platelet's. [Its README](libs/blood-vim/README.md) has the key list |
| `page` | A note laid out: every visual row, where each piece of text sits, which bytes it shows, tables included; and the way back, from a point to a byte. Draws nothing |
| `code` | Fenced code's colours: Blood's lexers (`pkg/syntax`), and a plain one for the languages it hasn't |
| `diagram` | Mermaid diagrams as plain shapes, lines and labels. Boxes and arrows share one layout in ranks (`graph/`). Colours by name are the theme's (`look.Hues`). A diagram that doesn't read shows as code |
| `pictures` | Image files decoded, turned upright and made small enough to draw, or to send to a model (`send.blood`) |
| `acp` | One request to an agent over the [Agent Client Protocol](https://agentclientprotocol.com): the client's side as a state machine (`talk.blood`), running it (`run.blood`), and finding OpenCode (`opencode.blood`) |
| `control` | The control protocol (`Command`, `Reply`, `VERSION`), the one command table (usage, docs, MCP tools), the owner-only Unix socket (`transport.blood`, and `ear.blood` for the end an agent listens on), the command line (`cli.blood`), the answers to commands about notes (`exec.blood`), drawing a note for an agent to look at (`render.blood`: it asks a `Darkroom`, which the app is), and the MCP server (`mcp.blood`, and `events.blood` for the comments it pushes) |
| `look` | The design system on the toolkit: palettes, type, sizes, icons and widgets (keycaps, popover, rows, fields, tooltips, the caret's blink, Settings' cards). The only place colours and sizes are chosen |

### `app/`

The `platelet` binary: a command, or the app. Wiring only.

- `main.blood`: which of the two, the real layers, the windows, and the event loop (`turn`).
- `app.blood`: `App`, everything the window is made of, and `App.update`, where every message arrives.
- `commands.blood` answers the command line with the functions keys and buttons call; `keys.blood` is
  the window's keys; `panels.blood`, `comments.blood` and `settings.blood` run the features' effects; `post.blood` says who gets a
  comment; `notes.blood` holds
  what every surface does to a note.
- `disk.blood` watches the open note's file and the Vim mappings; `pictures.blood` hands images to a
  worker; `hotkey.blood` registers the hotkey; `menubar.blood` is the menu bar item, and `menubar_mac.m` how AppKit is asked for it; `frame.blood` remembers where the window was.
- `desk.blood` is what the app asks of the desktop, as a service; `ground.blood` names all it stands on.
- `darkroom.blood` draws a note into PNG files with no window (`platelet render`).
- `scenes.blood` (with `samples.blood`): ways to look at it with no screen.

`tools/docs` writes `docs/cli.md` from the command table. `packaging/` is the Homebrew cask's
template, and `assets/` the fonts and the welcome note, which ship with the app.

## 2. Where new code goes

| Adding… | Where |
| --- | --- |
| A user-facing feature | a new `features/<id>` with a state machine, its effects and a view, plus the code that runs them in `app/` |
| An engine (parsing, search, I/O) | `libs/`, off the toolkit, with checks beside it |
| An action | a `Command` (`proto.blood`), a table row and parse arm, an answer (`exec.blood` for notes, `app/commands.blood` for the window); see `AGENTS.md` |
| Colours, type, sizes, icons | `libs/look` (an icon: `assets/icons.txt`, then `scripts/icons.py`) |
| A key | `app/keys.blood` (the text chords, ↵ on a task or link), `libs/blood-vim` for Vim's; a new action also gets a row in `features/palette/actions.blood`, and one in `notes.BINDABLE` (`libs/notes/shortcuts.blood`) so that it can have a shortcut |
| Something asked of the system | a method of `Desk` (`app/desk.blood`), with its answer when there is no screen |
| A diagram kind | `libs/diagram/<kind>.blood`, and its arm in `diagram.blood` |

## 3. How it flows

- **The event loop:** one thread, one `turn`: draw what changed, then hand what happened to
  `App.update` as a `Msg`. A `step` gives back effects, which the app runs before the next turn.
- **Typing** goes through the Vim engine. The editor tracks the text used for authorship separately
  from the last confirmed disk version. `Effect.Save` asks `App.persist` to commit a `notes.Draft`.
  Its `fails { Error, notes.merge.Clash }` row distinguishes a storage error from an overlap.
  Only `Event.Saved` advances the confirmed version. Failed writes keep the editor open and attempt
  an atomic recovery copy in the app data directory. Restart and retry use the original base.
- **Markdown** key decisions live in `features/editor/writing.blood` above Vim mappings and use
  `libs/notes` for markers, tables, headings, links and clipboard HTML. Mappings take priority.
  `app/writing.blood` shares actions across the palette, shortcuts and CLI.
- **Laying out:** an ordinary function (`Editor.lay`) over the whole note, run when its text, the cursor's
  line or the width changed; so `<C-d>` or `j`, which depend on it, get their answer at once. It is
  quick because `page.Ruler` keeps the width of every word it was asked, and a diagram is laid out
  again only when its source or the page's width changes.
- **The command line with the app running:** `platelet <command>` sends one JSON line over
  `<data>/control.sock`. The loop wakes for the socket and answers between two turns
  (`Server.turn`), so a command never races a key, and there is no lock or queue. A client that sends
  half a line or stops reading is given up on in half a second.
- **With the app closed:** commands about notes run the same `control.answer` in the command's own
  process, on the same folder and `prefs.json`; commands about the window say Platelet isn't running
  (`show`, `toggle` and `open` start it).
- **One app per data folder:** whoever holds the lock on `<data>/control.lock` is Platelet; starting it
  again shows the window of the one that runs.
- **Agents:** an agent runs `platelet mcp` (stdio) with the name it gives in `initialize`. Each tool
  call is a command sent with `by: <name>`. `read` hands back a version; `write` with that `base` is
  merged onto the note as it is now. Overlapping edits or a pending draft that differs from disk
  stop the write. A command commits before recording its version or resolving a comment. In the editor it lands as `Event.Outside`: one undo step, the cursor moved with its text,
  typing not interrupted. The text changes at once; the page is drawn on its way there, half a
  second, with the cursor's line held still on the screen, and what is new is tinted for four. The
  same merge takes in what any other program writes to the open note's
  file. On a clash, the file stays untouched and Save a Copy preserves the draft separately.
- **Comments:** what ⌘/ leaves is kept in `<data>/comments.json`, never in the note, and carried on its
  words through every change to it (`Comment.follow`). It goes to one agent
  (`app/post.blood`): the newest that listens, the one picked in the field, or OpenCode. Whoever listens
  (`platelet mcp` while its client has an event stream open, `comments --wait`) holds a connection to the app
  (`control.Ear`), which closes with its process, so the app always knows who is there. The app says on it that a
  comment was left, the helper asks for it, and the agent gets an MCP event. With the app closed there is no
  connection, and the helper looks at the file four times a second, for comments left by `platelet comment`. Asking for the
  comments marks them read; an agent's edit to the words of one it has read, or `resolve`, takes it away.
  Pictures pasted into one are kept in `<data>/comments/`, and sent as the agent asks for the comments
  (`list_comments`) or with the request (ACP). Those no comment has are deleted after a day, when `⌘/` opens.
- **Errands:** a comment for OpenCode is Platelet's to see to, at once. So is one that the agent it was for hasn't
  read after a second, or whose connection closed first. A worker
  (`run_errands`) starts `opencode acp`, with the environment of the person's shell, and hands it the
  request, the words and the note. It answers with new text for those words, which lands as any agent's
  edit does (`Ctx.land`). When that text has a new diagram or image, Platelet draws it first and shows the
  agent, which may mend it (`proof`). One at a time; taking the comment back stops it. Its requests for leave are
  shown and never answered for the person: there is no command to allow one, as an agent could run it.
- **Models:** opening Settings' Agents page has another worker (`run_looks`) start `opencode acp` for a look:
  a session says which models there are and, once told a model, that one's thinking levels, and is then deleted
  (`acp.look`, which `platelet models` runs too). An errand's session is told the picked ones before the
  request; one OpenCode no longer has fails the errand, rather than another answering in its place.
- **Summoning:** the hotkey and `platelet toggle` both step `Shown`. On macOS the window starts
  hidden, elsewhere shown. Showing it looks at the folder first.
- **Settings:** the Settings window, the palette, `platelet set` and `theme` all end in
  `notes.Prefs.apply`; the app then follows the change (registers the hotkey, opens the new folder).
- **Pictures:** the editor says which it wants; a worker (`work`, a thread of its own) reads and
  decodes them, and wakes the window when one is ready to upload.

## 4. Effects

A Blood function declares in its `needs` row every service it may reach, and the compiler holds it
to that. Platelet leans on it in three ways.

**The row says what a piece can do.** `editor.step` needs `{ page.Type, vim.Clipboard }`: it measures
text and may use the clipboard, and it can't touch a file. `notes.edit` and `notes.merge` need nothing.
The libs ask for `std.sys.Fs`, `Env` or `Clock`, not for the whole host.

**What differs between runs is a layer, not a flag.** These are Platelet's own services:

| Service | Asks | Layers |
| --- | --- | --- |
| `page.Type` (default `Even`) | how wide text is, and where its baseline sits | `Even`: every character as wide, for tests and before there is a window. `Window` (`libs/look/type.blood`): the window's fonts |
| `vim.Clipboard` (default `None`) | the system's clipboard | `None`: the registers keep their own text. `Holding`: a test's own. `Window` (`app/main.blood`): the real one |
| `Desk` | raise or leave the window, drag it, open a link, pick a file, read pictures off the clipboard | `Quiet`: nothing. `Headless`: writes down what would have opened, so a picture run never opens a browser. `Window`: the real one |

`Ground` (`app/ground.blood`) bundles these with the standard library's, so the app's functions name
one thing. `main` provides the machine (`std.sys.Host`), a log that writes warnings to stderr, and the
window; `live` and `snap` then provide the layers for a window or for a picture. The app is the same
code in both and never asks which it is.

**Tests run on made-up ground.** The notes' folder is tested on `std.sys.MemFs`, layout on
`page.Type.Even`.

Failures are typed too: `fails { … }` names what can go wrong, and the app decides once, where it
runs the effect, whether to say so on the page, in the reply or on stderr.

## 5. State machines

Each is an `enum` and a `step`. States that can't be together can't be written.

| Machine | Where | States |
| --- | --- | --- |
| Saving | `app/saving.blood` | `Ready`, `Pending`, `Missing`, `Conflict`, `Blocked`, `Retiring`. Outstanding text is in memory or on disk |
| Note completion | `app/writing.blood` | `Off`, `Picking` |
| Markdown view | `features/editor/sheet.blood` | `Preview`, `Source` |
| The editor | `features/editor/editor.blood` | `Empty`, `Open` |
| What was yanked, flashing | `features/editor/flash.blood` | `Off`, or lit since a time |
| An agent's change, coming in | `Clock`, `Came` in `features/editor/landing.blood` | `Fresh` until a frame shows it, then since a time; whole `Lines` or `Words` in them |
| The agent in the note | `Guest` in `features/editor/guest.blood` | `Away`, or `Here` since a time, its caret `Up` or `Down` |
| Who wrote the note, shown | `Credits` in `features/editor/rails.blood` | `Off`, `On` |
| The person at the window | `Presence` in `app/app.blood` | `Away`, or `Here` since a time: what agents wrote is only read while they are |
| A comment on the note | `MarkState` in `features/editor/marks.blood` | `Waiting`, or `Taken` since a time |
| The switcher, the palette, the comment field, the question, Settings | each `Phase` in `features/` | `Closed`, `Open` (and `Renaming`, `Recording`, `Asking`; Settings' `Doing` for a shortcut being pressed or a list picked from) |
| The agent asked for a comment | `Phase` in `features/errand/errand.blood` | `Idle`, `Working`, `Asking` (its question `held` once it has the keyboard), `Telling` until a time |
| A request to an agent | `Stage` in `libs/acp/talk.blood` | `Greeting`, `Opening`, `Setting` the model then the thinking level, `Working` in a session, `Answered`, `Leaving` after only a look, `Over` |
| What models OpenCode has | `Catalogue` in `features/settings/catalogue.blood` | `Unasked`, `Asking`, `Known`, `Failed` with why |
| The window | `Shown` in `app/app.blood` | `Shown`, `Hidden` |
| The global hotkey | `app/hotkey.blood` | `Pending`, `Live`, `Refused` with why |
| The menu bar item | `app/menubar.blood` | `Off`, or `On` with the rows it shows |
| The open note's file | `Watch` in `app/disk.blood` | `Idle`, `Following` |
| Tooltips, the caret's blink | `libs/look/tip.blood`, `caret.blood` | waiting for a time, or showing |
| Vim | `libs/blood-vim` | the mode (`Plain` with Vim off), and the keys not yet a command |

Where time matters it is part of the state and arrives with the event: no `step` reads a clock.

## 6. Contracts and checks

A **contract** says on the function what a comment would ask for, and is checked as it runs. They
sit where a wrong number would show up far away: every position in the Vim engine is on a character's
boundary (`libs/blood-vim/text.blood`), merges give splices that are in order and fit their text
(`notes.merge.fits`), a page is laid out with a height for every block, a pixel is read inside its
picture.

A **property** (`verify.property`) draws any input from a seed, and shrinks what fails:

| | Holds for any… |
| --- | --- |
| `libs/blood-vim` | keys, text, clicks, mappings and outside edits: nothing traps, the cursor and the selection stay on characters, undo walks back to the first text and redo through the same ones, one command is one undo |
| `libs/notes` | note: the preview's ranges are in order and never cut a character; a task ticked twice is as it was; merging keeps both sides' changes when a line lies between them; a comment stays on its words through any edit beside them |
| `libs/page` | text and width: every byte is on the row that says so |
| `libs/code`, `libs/pictures` | code, however broken; bytes, however wrong |
| `libs/diagram` | diagram source: it is drawn, all of it finite and in its place, or left as code; and any graph: nodes never overlap, and every line runs from its own node to its own node |

Beside them are examples: about 700 cases recorded from Neovim (`libs/blood-vim/cases/golden.txt`), and
in `libs/notes` a few titles and merges. Why only the engines have any is in [`AGENTS.md`](AGENTS.md#checks-engines-yes-ui-no).

## 7. Patches to Blood

Platelet is pinned to Blood 0.0.26. `scripts/deps.sh` copies the packages it uses from that release into
`pkg/`, without the platforms and programs it has no use for, and applies `patches/*.patch` in order.
Each patch is one concern and starts with why; all could go upstream, and each should be dropped when a
release makes it needless.

| Patch | Why |
| --- | --- |
| `1-x11-no-frame` | X11 window managers put a title bar round a floating panel |
| `2-mac-clear-panel` | A Mac's panel had an opaque square behind its rounded corners |
| `3-mac-agent-app` | An app with no Dock icon got one as it opened its first window |
| `4-mac-panel-space` | A panel was on every Space at once, not the one it is summoned on |
| `5-resizable-panel` | A panel without a frame couldn't be sized by its edges |
| `6-drag-window` | A window that draws its own title bar couldn't be moved by it |
| `7-system-appearance` | An app couldn't ask whether the system is light or dark |
| `10-mac-font-smoothing` | Match the weight of system text on macOS |
| `11-mac-system-mono` | Use system symbols for missing glyphs |
| `13-paint-surface` | Fade the edges without making a translucent background opaque |

To change one: commit `pkg/` to a scratch repository, edit, and save the diff over the patch.
To move to another release: change `tag` in `scripts/deps.sh`, run it, and mend what doesn't apply.

## 8. Dependency layers

```mermaid
flowchart TB
  APP["app (platelet)"]
  EDITOR["features/editor"]
  OTHERS["features/ palette, switcher, comment, confirm, errand, settings"]
  ACP["libs/acp"]
  LOOK["libs/look"]
  CONTROL["libs/control"]
  CODE["libs/code"]
  DIAGRAM["libs/diagram"]
  PAGE["libs/page"]
  NOTES["libs/notes"]
  VIM["libs/blood-vim"]
  PICTURES["libs/pictures"]
  UI["pkg/ui"]
  APP --> EDITOR & OTHERS & CONTROL
  OTHERS --> ACP
  ACP & CONTROL --> PICTURES
  EDITOR --> LOOK & CODE & DIAGRAM & VIM
  OTHERS --> LOOK & NOTES
  LOOK --> UI & DIAGRAM & PAGE
  CODE --> PAGE
  DIAGRAM --> PAGE
  PAGE --> NOTES
  CONTROL --> NOTES & VIM
```

(Edges that follow from others are left out.) The compiler refuses a package that uses another it
doesn't declare, so a `package.blood` is where a layer is kept or broken: features never depend on
each other, only `look`, the features and `app` depend on `ui`, and `libs/blood-vim` depends on nothing here.

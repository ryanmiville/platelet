# Architecture

`ryanmiville/rymi-notes` (rymi) uses Rycast's **progressive disclosure** layout: engines at the
bottom, one crate per feature above them, and a thin app on top. Every workspace member is listed
once below.

## 1. Layout

### `features/`: anything with UI

One crate per user-facing feature (`rymi-feature-*`): its explicit state machine (`Phase`,
`Event`, `Effect`, `step`), its view, and an object-safe `*Host` trait the app implements. Features
never depend on each other; the app passes between them.

| Path | Crate | Scope | Engine | Adapter (`apps/desktop/src/surfaces/`) |
| --- | --- | --- | --- | --- |
| `features/editor` | `rymi-feature-editor` | The note: one live-preview editor, its Markdown source in `rune-vim`'s `VimField` drawn rendered (the cursor's line as source) through `rymi-notes` `live`; ↵ checks a task or opens a link; ⌘V with an image (or image files) saves it to `attachments/` and adds its `![](…)` line, and image lines draw as their pictures; fenced code is coloured by its language (Rune Kit's lexers); yanked text flashes (`flash.rs`); the status pill (Vim mode, pending keys, line:column, words); saving what changed | `rymi-notes` `edit`, `title`, `live` | `editor.rs` |
| `features/palette` | `rymi-feature-palette` | The command palette (⌘K): every `Action` with its shortcut, for what's showing (`actions`), fuzzily searched by name, then by the other words it answers to; ↑↓ ↵ Esc. Rename Note… asks for the new name in the same popover (`Phase::Renaming`) | `rymi-notes` `search` | `palette.rs` |
| `features/confirm` | `rymi-feature-confirm` | The question before a note is deleted, from anywhere in the window; it has the whole keyboard while it asks. `rymi delete` doesn't ask | none | `confirm.rs` |
| `features/settings` | `rymi-feature-settings` | The Settings window (⌘,), after Rycast's: a floating sidebar (General, Appearance) and inset cards. General: the hotkey and the delete shortcut (recorded by pressing them), the notes and data folders. Appearance: theme, text size, a preview. Every change is a `Setting` applied as `rymi set` applies it | `rymi-notes` `prefs` | `settings.rs` |
| `features/switcher` | `rymi-feature-switcher` | The note switcher (⌘P): the popover, its search field, rows, ↑↓ ↵ Esc, and the delete shortcut on the picked note | `rymi-notes` `search` | `switcher.rs` |

### `crates/`: engines

| Path | Crate | Scope |
| --- | --- | --- |
| `crates/rymi-notes` | `rymi-notes` | Headless: the notes folder (one `.md` file per note, its name the id and title; atomic writes; trash to `.trash/`), derived titles for unnamed notes, fuzzy search, Markdown edits (tasks, word count), pictures (`attach`: images saved to the folder's `attachments/`, their `![](…)` lines), and the prefs the app and CLI share (`prefs.json`: the note showing, appearance, hotkey, text size, notes folder; `Prefs::apply` changes one `Setting` for both). No Rune, no clock, no environment. `opt-level = 3` in dev. |
| `crates/rymi-control` | `rymi-control` | Headless: the control protocol (`Command` / `Reply`, `CONTROL_VERSION`), the one command `table` (usage, docs, `--check`), the owner-only Unix socket in the data folder (`control.sock` plus `control.lock` for single-instance), the `rymi <command>` CLI, and `exec`: the answers to the notes commands, used by the CLI when the app is closed and by the app when it runs. `rymi keymap` lists the user's Vim mappings from the headless half of `rune-vim`, which finds their file (`~/.config/rune-vim/config.toml`, shared by every rune-vim app) itself. |
| `crates/rymi-platform` | `rymi-platform` | The one place that reads the environment and the wall clock: `Paths` (`RYMI_HOME`, `RYMI_NOTES_DIR`), `wall_ms`. |
| `crates/rymi-ui` | `rymi-ui` | The design system on Rune: Rycast's default dark and light palettes, type, metrics, the Lucide icons used, widgets (Rycast's action bar and keycaps, popover, result rows, panel surface) and the Markdown style. `form` holds Settings' building blocks (sidebar rows, sections, segmented controls, the shortcut field); `text_scale` is the note's text size, set by the app before it draws. The only place colours and sizes are chosen. |

### `apps/desktop` (`rymi-desktop`)

The `rymi_desktop` library and the thin `rymi` binary (`main.rs`: a CLI command, or the app).
Root files are wiring only (`app.rs`: `struct App`, `lib.rs`, `main.rs`). Domains:

- `control/`: the control server's lifecycle (an explicit state machine) and `answer`, which runs
  each command on the UI thread with the functions keys and buttons call.
- `shell/`: `Core` (store, prefs, inbox) and `Shell` (the window's `Window` state machine), the
  frame clock (`setup`, `poll`), `window.rs` (the window spec, global hotkey, scenes), `view.rs`
  (header, body, foot, then the switcher, palette and delete question over them), `keys.rs`, `hotkey.rs` (the global hotkey's registration), `config.rs` (applying a setting), `notes.rs` (shared note operations, the welcome
  note) and `opens.rs` (links; recorded in headless runs).
- `surfaces/`: one adapter per feature: its `*Host` impl and running its effects.

## 2. Where new code goes

| Adding… | Where |
| --- | --- |
| A user-facing feature | a new `features/<id>` crate (`rymi-feature-<id>`) with a state machine and a `*Host` trait, plus `apps/desktop/src/surfaces/<id>.rs` |
| An engine (parsing, search, I/O) | `crates/`; headless unless it draws |
| An action | a `Command` (proto.rs), a table row and parse arm, an answer (`exec.rs` for notes, `control/mod.rs` for the window); see `AGENTS.md` |
| Colours, type, sizes, icons | `crates/rymi-ui` |
| A key | `apps/desktop/src/shell/keys.rs` (window chords, the delete shortcut, ↵ on a task or link); the switcher's and the palette's own keys are in their views, and a new action also gets a row in `features/palette` `actions` |

## 3. How it flows

- **Typing:** the Vim editor (`VimField`) owns the buffer. After any input Rune runs `poll`
  (`shell::poll`), which sends the editor `Event::Typed`; the editor compares its buffer with the
  saved text and returns `Effect::Save`, which the adapter writes through `rymi-notes`.
- **The CLI with the app running:** `rymi <command>` sends one JSON line over `<data>/control.sock`;
  the socket thread queues it in the shell's `Inbox` and wakes the window; `control::answer` runs
  it on the UI thread. Notes commands go through `shell::notes::exec`, which saves what's typed,
  runs `rymi_control::exec::answer` (the CLI's own code), then refreshes the window from disk.
- **The CLI with the app closed:** notes commands run `exec::answer` in the CLI's process against
  the same folder and `prefs.json`; window commands say rymi isn't running (`show` and `toggle`
  start it).
- **Summoning:** the global hotkey (`hotkey` in prefs, default `cmd+alt+n`) and `rymi toggle` both
  send `WindowEvent::Toggle` through `shell::window`. The hotkey registers on the frame clock
  (`shell::hotkey`), so Settings and `rymi set hotkey` change it live.
  On macOS the window starts hidden, elsewhere shown (`Window::default`). Showing it focuses the
  note, or the switcher if it's open, so the keyboard works at once.
- **Settings:** the Settings window, `rymi set` and `rymi theme` all go through
  `shell::config::set` (app running) or `exec::set` (app closed), which call `Prefs::apply`; the
  app then follows the change (registers the hotkey, opens the new notes folder).

## 4. Dependency layers

```mermaid
flowchart TB
  DESKTOP["apps/desktop (rymi-desktop: lib + rymi bin)"]
  EDITOR["features/editor"]
  PALETTE["features/palette"]
  CONFIRM["features/confirm"]
  SETTINGS["features/settings"]
  SWITCHER["features/switcher"]
  UI["rymi-ui"]
  CONTROL["rymi-control"]
  NOTES["rymi-notes"]
  PLATFORM["rymi-platform"]
  RUNE["anomalyco/rune (+ rune-kit)"]
  VIM["ryanmiville/rune-vim"]
  DESKTOP --> EDITOR & PALETTE & CONFIRM & SETTINGS & SWITCHER & UI & CONTROL & NOTES & PLATFORM
  EDITOR --> UI & NOTES & VIM
  SWITCHER --> UI & NOTES
  PALETTE --> UI & NOTES
  CONFIRM --> UI & NOTES
  SETTINGS --> UI & NOTES
  CONTROL --> NOTES & PLATFORM
  UI --> RUNE
  VIM --> RUNE
```

Nothing enforces these layers; keep them by hand: features never depend on each other, and
`rymi-notes`, `rymi-control` and `rymi-platform` never reach Rune. One `anomalyco/rune` rev in the
whole graph, rune-vim's included.

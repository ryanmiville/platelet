# rymi (`rymi-notes`)

`ryanmiville/rymi-notes` is **rymi**: quick Markdown notes in a floating window you toggle with a
hotkey, written in Rust on the [Rune](https://github.com/anomalyco/rune) GUI library. It is the
notes half of [Rycast](https://github.com/ryanmiville/rycast) (a Raycast alternative): a separate
app that looks and behaves like part of the same family. Notes are edited with Vim motions in a live preview (rendered
Markdown, the cursor's line as source, like Obsidian) ([`rune-vim`](https://github.com/ryanmiville/rune-vim)). The
repository's shape follows Rycast's (and through it `anomalyco/opencode-rune`).

## Layout (Progressive Disclosure)

Start at the top and go deeper only when a change needs it. [`ARCHITECTURE.md`](ARCHITECTURE.md)
has the crate inventory, the dependency graph and "Which file do I touch?".

- **`features/`**: every user-facing piece, one crate each (`rymi-feature-*`): anything with UI
  is a feature. Its state machine, its view and its logic live here; features never depend on
  each other, and reach the app through an object-safe `*Host` trait.
- **`crates/`**: the engines, headless where they can be. `rymi-notes` (the notes folder, titles,
  search, Markdown edits), `rymi-control` (the protocol, socket and the `rymi` CLI), `rymi-platform`
  (paths and the clock: the only place that reads the environment) never reach Rune. `rymi-ui` is
  the design system on Rune: Rycast's palettes, type, metrics, icons and widgets.
- **`apps/desktop`** (`rymi-desktop`): the `rymi` binary (app and CLI in one) and its thin wiring:
  `control/` answers commands, `shell/` owns the window, layout, keys and shared note operations,
  `surfaces/` holds one thin adapter per feature. Root files are wiring only.

No script plugins: Rycast's Psychoscript layer is left out on purpose.

## No tests

Application code only (Rycast's rule, from opencode-rune: "Application code is truth, tests are a
poor replica"): no unit tests, `#[test]`, `#[cfg(test)]`, `tests/` folders, mocks, golden or
snapshot files, or CI test steps. Verify a change by looking at it (`scripts/look.sh`), running it live
(`scripts/dev.sh`), or driving it with `rymi <command>`. Scenes
(`apps/desktop/src/shell/window.rs`) are for looking at the app, not assertions.

## 100% agent-drivable

Every capability is a `rymi <command>` (see [`docs/cli.md`](docs/cli.md)), over the same core the
UI calls:

- **One table:** a new action is a `Command` variant in `crates/rymi-control/src/proto.rs`, its
  `name` and a row in `table.rs` (usage, summary, an example that must parse back), a parse arm in
  `cli.rs`, and an answer. Then `cargo run -p rymi-control -- --write` regenerates `docs/cli.md`.
- **One implementation:** a command about the notes themselves is answered by
  `crates/rymi-control/src/exec.rs` on `rymi-notes`: by the CLI in-process when the app is closed,
  and by the running app (`apps/desktop/src/shell/notes.rs::exec`) before it redraws. A command
  about the window is answered in `apps/desktop/src/control/mod.rs` by calling the same function
  the key or button calls. Never a second implementation for the CLI.
- **In the palette:** an action a person would look for is also an `Action` in `features/palette`
  (its row in `actions`), run in `surfaces/palette.rs` with that same function.
- **For agents (MCP):** `rymi mcp` is how agents use rymi; the CLI is how we drive it. Each table
  row says whether agents may run it (`Agents::Read`, `Act` or `No`); MCP tools in
  `crates/rymi-control/src/mcp.rs` cover exactly the `Read` and `Act` rows (`--check` fails
  otherwise). Agents edit notes, never the window: no tool may switch the note, move the cursor
  or show anything.
- Breaking a `Command` or `Reply` bumps `CONTROL_VERSION`.
- Drive the live app: `rymi toggle`, `rymi new --title Ideas "# Ideas"`, `rymi keys "Gohello<Esc>"`,
  `rymi browse ideas`, `rymi --json status`. `RYMI_HOME=/tmp/x` runs against a scratch folder.

## Look: Rycast's

rymi must read as part of Rycast. `crates/rymi-ui/src/theme.rs` is Rycast's default dark and light
palettes exactly (`rycast-ui` `Palette::base`), the widgets are Rycast's (keycaps, the
popover, result rows) and Markdown is styled as Rycast styles it. Change a colour
there first, then here. Features draw with `rymi_ui`, never literal colours or sizes.

The notes window is minimal, after Raycast Notes: at rest only the note, a dim title and the
status line. Buttons are icons with tooltips that show while the pointer is over the window
(`widgets::hover_buttons`, and `widgets::window_dots`, where only close works); a new action goes in the palette, not on the window. See them headless
with a `--script` of `[{"t":0.1,"type":"move","x":550,"y":23}]`.

## Reference apps

- [Tinycast](https://github.com/abue-ammar/tinycast) `Tinycast/Features/Notes/` and
  `docs/features/notes.md` (Swift) for how notes behave: one `.md` file per note, derived titles,
  the switcher, ⌘N/⌘P/⌘W. Ideas only: cite the file in a comment where behaviour follows it.
- Raycast Notes for the feel. Rycast for the look and the structure.

## Explicit state machines

No implicit state machines (Rycast's rule). Anything with modes or phases is one `enum` whose
variants carry only their data, and one `step(&mut State, Event) -> Effects`; effects (saving,
focus, window moves) are run by the caller. Examples: `features/editor` (`Phase`), `features/switcher`,
the window (`shell::Window`) and the control server (`control::Server`).

## Speed

A popup is judged in milliseconds. Nothing slow on the UI thread at summon or per keystroke;
`rymi-notes` is built at `opt-level = 3` even in dev. Measure before and after a change that
touches showing the window, rendering or search (Rune prints frame timings for `--snap` runs).

## Working here

The loop is the budget: edit, see it, move on. No guardrail scripts, no clippy gate, no CI.

- **Look (agents' default):** `scripts/look.sh [scene…]` builds incrementally (about 1.3 s after an
  edit) and renders every scene headless in parallel (about 0.5 s) to `/tmp/rymi-look/<scene>.png`,
  each from a fresh scratch `RYMI_HOME`. Read the PNGs. Scenes: note, agent, agent-light, task, insert, visual,
  switcher, palette, palette-search, palette-light, rename, delete, light, dark, no-counts, settings, settings-appearance, settings-light, large-text, table, table-light, image, image-cursor, diagram, diagram-source, diagram-light, code, code-cursor, code-light. Headless runs don't focus the editor; a
  `--script` with a `tap` focuses it (and shows the cursor). Add one in `apps/desktop/src/shell/window.rs` when a state is hard to reach.
- **Drive:** `RYMI_HOME=/tmp/x rymi toggle`, then `rymi keys …`, `rymi browse …`, `rymi --json status`.
- **Live:** `scripts/dev.sh`: with `rune` and `dx` 0.7.10 installed, edits to `apps/desktop/src`
  hot-patch the running window in about 0.3 s and keep its state; anything else relaunches in
  about 3 s. `scripts/dev.sh -- --snap-on-patch out.png --scene edit` does it headless.
- **Builds:** dev has no debug info and dependencies at `opt-level = 1` (Rune, rune-text and
  `rymi-notes` at 3). Keep slow-to-compile work out of `apps/desktop` so the app crate, the one
  that hot-patches, stays small.
- **Rune** comes from `anomalyco/rune`'s `dev` branch at the same rev as Rycast. `rune-vim` must be
  pinned to a commit built on that same rev, or Cargo builds two Runes. Bump them together.
- After changing a command, `cargo run -p rymi-control -- --write` regenerates `docs/cli.md`.
- **Release:** manual only, as Rycast's: `gh workflow run release.yml` (or `scripts/release.sh` on
  an Apple Silicon Mac) publishes `rymi.zip` and updates `Casks/rymi.rb` in `ryanmiville/homebrew-tap`.
- Keep personal paths, hostnames and credentials out of code, scripts and commits.

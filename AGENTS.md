# rymi (`rymi-notes`)

`ryanmiville/rymi-notes` is **rymi**: quick Markdown notes in a floating window you toggle with a
hotkey, written in Rust on the [Rune](https://github.com/anomalyco/rune) GUI library. It is the
notes half of [Rycast](https://github.com/ryanmiville/rycast) (a Raycast alternative): a separate
app that looks and behaves like part of the same family. Notes render as GitHub-flavored Markdown
and are edited with Vim motions ([`rune-vim`](https://github.com/ryanmiville/rune-vim)). The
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
snapshot files, or CI test steps. Verify a change by running the app: live, headless with Rune's
tooling (`rymi --snap out.png --scene edit`), or by driving it with `rymi <command>`. Scenes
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
- Breaking a `Command` or `Reply` bumps `CONTROL_VERSION`.
- Drive the live app: `rymi toggle`, `rymi new --title Ideas "# Ideas"`, `rymi keys "Gohello<Esc>"`,
  `rymi browse ideas`, `rymi --json status`. `RYMI_HOME=/tmp/x` runs against a scratch folder.

## Look: Rycast's

rymi must read as part of Rycast. `crates/rymi-ui/src/theme.rs` is Rycast's default dark and light
palettes exactly (`rycast-ui` `Palette::base`), the widgets are Rycast's (the floating action bar
and keycaps, the popover, result rows) and Markdown is styled as Rycast styles it. Change a colour
there first, then here. Features draw with `rymi_ui`, never literal colours or sizes.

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

- **Before pushing:** `scripts/guardrails.sh` (Bun or Node 18+): `arch-check` (downward layers,
  zero cross-feature deps, headless engines never reach Rune, `#![forbid(unsafe_code)]`, a small
  `App`, a thin desktop root, no tests, `rymi-feature-*` naming, workspace completeness, one Rune
  rev across the lockfile), `file-size` (600 lines per `.rs`), `private-strings`, `tables-check`.
- **Slow checks:** `scripts/clippy.sh`.
- **Rune** comes from `anomalyco/rune`'s `dev` branch at the same rev as Rycast. `rune-vim` must be
  pinned to a commit built on that same rev, or Cargo builds two Runes (arch-check catches it).
  Bump them together.
- Keep personal paths, hostnames and credentials out of code, scripts and commits.

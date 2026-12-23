# Platelet, in Blood

Platelet is quick Markdown notes in a floating window you toggle with a hotkey: the notes half of
[Rycast](https://github.com/ryanmiville/rycast) (a Raycast alternative), a separate app that looks
and behaves like part of the same family. Notes are edited with Vim motions in a live preview
(rendered Markdown, the cursor's line as source, like Obsidian).

It is written in [Blood](https://github.com/anomalyco/blood). The Rust app it came from, rymi (`git show 0bb9126`),
is the reference: **a person should notice no difference**, unless something is better or faster. Read
its code when a behaviour is in doubt, and cite the file where ours follows it for a reason that isn't
plain. Both install side by side, so nothing here may touch what is the Rust app's (its name, data
folder, socket, hotkey): the names are `control.PROGRAM`, `notes.HOME_ENV` and `notes.DEFAULT_HOTKEY`.
It was called Rymi Blood at first: `libs/control/adopt.blood` takes over the data from then.

## Layout (Progressive Disclosure)

Start at the top and go deeper only when a change needs it. [`ARCHITECTURE.md`](ARCHITECTURE.md)
has the package inventory, the dependency graph and "Where new code goes".

- **`features/`**: every user-facing piece, one package each: anything with UI is a feature. Its state
  machine and its view live here; features never depend on each other, and say what they want of the
  app as `Effect`s.
- **`libs/`**: the engines, and the look. `notes`, `vim`, `page`, `diagram`, `code`, `pictures` and
  `control` never reach the UI toolkit. `look` is the design system on it.
- **`app/`**: the `platelet` binary (app and CLI in one) and its wiring only.
- **`pkg/`** is Blood's own packages, staged and patched by `scripts/deps.sh`. Gitignored: change
  [`patches/`](ARCHITECTURE.md#7-patches-to-blood), never `pkg/`.

`libs/blood-vim` is to become a library of its own (package `blood-vim`, namespace `vim`): it may depend on
nothing of Platelet's.

## Checks: engines yes, UI no

The Rust repository has no tests at all ("Application code is truth, tests are a poor replica"). Here
the engines have some, because an engine is ported from one that is right, and the truth can be
written down: what Neovim answers, what the Rust app answers, and what must hold for any input.

- In `libs/` only, next to the code (`*_tests.blood`). Prefer a `verify.property` over any input to a
  list of examples, and a contract (`requires`, `ensures`) to a comment about what a caller must do.
  Contracts are checked wherever the code runs, the shipped app too: keep them cheap.
- No tests of features or the app, no mocks, no golden pictures. Verify those by looking
  (`scripts/look.sh`), running it live (`scripts/dev.sh`) or driving it with `platelet <command>`.
  Scenes (`app/scenes.blood`) are for looking at the app, not assertions.
- `blood test` runs them all; `blood test libs/blood-vim -k undo` some.

## 100% agent-drivable

Every capability is a `platelet <command>` (see [`docs/cli.md`](docs/cli.md)), over the same core the
UI calls:

- **One table:** a new action is a `Command` variant in `libs/control/proto.blood`, a row in
  `table.blood` (usage, summary, an example that must parse back), a parse arm in `parse.blood`, and an
  answer. Then `scripts/docs.sh` regenerates `docs/cli.md`.
- **One implementation:** a command about the notes themselves is answered by
  `libs/control/exec.blood` on `libs/notes`: by the CLI in its own process when the app is closed, and
  by the running app (`App.exec` in `app/commands.blood`). A command about the window is answered in
  `App.answer` by calling the same function the key or button calls. Never a second implementation
  for the CLI.
- **In the palette:** an action a person would look for is also an `Action` in `features/palette`
  (its row in `actions.blood`), run in `app/panels.blood` with that same function.
- **For agents (MCP):** `platelet mcp` is how agents use Platelet; the CLI is how we drive it. Each table
  row says whether agents may run it (`Agents`: `Read`, `Act` or `No`); the tools in `mcp.blood` cover
  exactly the `Read` and `Act` rows (`scripts/docs.sh --check` fails otherwise). Agents edit notes,
  never the window: no tool may switch the note, move the cursor or show anything.
- The protocol and the words are the Rust app's, so scripts work with both. Breaking a `Command` or
  `Reply` bumps `control.VERSION`.
- Drive the live app: `platelet toggle`, `platelet new --title Ideas "# Ideas"`,
  `platelet keys "Gohello<Esc>"`, `platelet browse ideas`, `platelet --json status`.
  `PLATELET_HOME=/tmp/x` runs against a scratch folder.

## Look: Rycast's

Platelet must read as part of Rycast. `libs/look/palette.blood` is Rycast's default dark and light palettes
exactly (`rycast-ui` `Palette::base`) but for the accent: garnet by default, with orange for what is
dangerous, or Rycast's iris (`look.Accent`). The widgets are Rycast's (keycaps, the popover, result rows)
and Markdown is styled as Rycast styles it. Change a colour there first, then here. Features draw with
`look`, never literal colours or sizes.

The notes window is minimal, after Raycast Notes: at rest only the note, a dim title and the status
line. Buttons are icons with tooltips that show while the pointer is over the window; a new action
goes in the palette, not on the window.

Blood blends in linear light, so a translucent grey isn't the grey it is in the Rust app: mix with
`look.over`, `Palette.tint` or `Palette.solid`.

## Effects say what code may touch

A function's `needs` row is its contract with the machine. Name the narrowest: a lib says
`{ std.sys.Fs }`, never `std.sys.Host`. A new thing asked of the system is a service with a quiet
layer for runs with no screen, so no code asks whether it is one
([how](ARCHITECTURE.md#4-effects)). Only `app` provides real layers, in `main.blood`.

## Explicit state machines

No implicit state machines (Rycast's rule). Anything with modes or phases is one `enum` whose
variants carry only their data, and one `step(mut state, event)` that returns effects; effects
(saving, focus, window moves) are run by the caller. Never state in a combination of `bool`s and
`Option`s. [They are listed here](ARCHITECTURE.md#5-state-machines).

## Speed

A popup is judged in milliseconds. Nothing slow on the window's thread at summon or per keystroke:
pictures are decoded on a worker, widths of words are kept (`page.Ruler`). Measure before and after a
change that touches showing the window, laying out or search, on a `--release` build.

## Working here

The loop is the budget: edit, see it, move on. No guardrail scripts, no lint gate.

- **Set up:** Blood 0.0.19 ([`README.md`](README.md#install)), then `scripts/deps.sh`.
- **Check:** `blood check --all-errors` answers in milliseconds. `blood lint`'s warnings are worth
  fixing; its advice is advice.
- **Look (agents' default):** `scripts/look.sh [scene…]` builds, draws every scene headless in
  parallel to `/tmp/platelet-look/<scene>.png`, each from a fresh scratch folder. Read the PNGs. The
  scenes are `SCENES` in `app/scenes.blood`; add one when a state is hard to reach. Extra flags go after
  `--`: `scripts/look.sh note -- --keys "3jV" --focus` (`--focus` shows the cursor as with the keyboard
  in the window). Emoji show as boxes where no emoji font is installed.
- **Drive:** `PLATELET_HOME=/tmp/x platelet toggle`, then `platelet keys …`, `browse …`,
  `--json status`.
- **Live:** `scripts/dev.sh` builds and starts the window again as you save, on notes of its own.
- **On a Mac:** what only a Mac does is seen by the `Mac` workflow (`.github/workflows/mac.yml`): it
  bundles the app, draws the scenes and drives its window (`.github/mac/tour.sh`), and keeps the
  pictures. It publishes nothing.
- **Assets:** the icon font, the slanted and the tabular faces in `assets/fonts` are made by
  `scripts/icons.py`, `oblique.py` and `figures.py`; run them after changing what they read.
- **Release:** manual only: `gh workflow run release.yml` (or `scripts/release.sh` on an Apple Silicon
  Mac) publishes `platelet.zip` and updates `Casks/platelet.rb` in `ryanmiville/homebrew-tap`. It
  never touches the Rust app's releases or cask.
- Keep personal paths, hostnames and credentials out of code, scripts and commits.

## Blood, learned here

- Read the skill that comes with the toolchain first (`blood guide`, `~/.blood/default/share/skill`).
- `s[a..b]` borrows, and traps off a character's boundary: use `floor_char_boundary`, or a contract that
  says the place is on one.
- What is painted on a parent after one of its child boxes opened is lost: paint first, then open
  boxes.
- Sockets, locks and other things to give back are `linear struct`s: the compiler finds the path that
  forgets one.
- `let _ = try f()` says a failure is let go on purpose; say why unless it is plain.

## Reference apps

- [Tinycast](https://github.com/abue-ammar/tinycast) `Tinycast/Features/Notes/` and
  `docs/features/notes.md` (Swift) for how notes behave: one `.md` file per note, derived titles,
  the switcher, ⌘N/⌘P/⌘W. Ideas only: cite the file in a comment where behaviour follows it.
- Raycast Notes for the feel. Rycast for the look and the structure.
- [Crypt](https://github.com/anomalyco/crypt), Anomaly's mail app, for Blood at this size.

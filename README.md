# rymi

Quick Markdown notes in a floating window you summon with a hotkey, with Vim motions when you
write. Built in Rust on [Rune](https://github.com/anomalyco/rune), in the same look as
[Rycast](https://github.com/ryanmiville/rycast) (Raycast's notes, for the Rycast family).

- **Notes are files:** one `.md` file per note in a folder you can open in anything. A note you
  haven't named shows its first line as its title.
- **Rendered while you write**, like Obsidian's Live Preview: headings, emphasis, strikethrough,
  links, bullets, task boxes, quotes and code blocks draw rendered, and only the line under the
  cursor shows its Markdown. There is no separate preview.
- **Vim motions** in the editor ([`rune-vim`](https://github.com/ryanmiville/rune-vim)): Normal,
  Insert, Visual and Visual Line modes, operators and text objects, counts, `.`, undo and registers.
  What you yank flashes gold.
- **Getting around:** `<C-d>`/`<C-u>` and the other scrolling keys, `zz`, `/` search (its text shows
  in the status pill), marks, and `gj`/`gk` through a wrapped paragraph's rows.
- **Your own Vim keys:** a line like `gl = "$"` in `~/.config/rune-vim/config.toml` works in every app
  built on rune-vim, without a restart ([how](https://github.com/ryanmiville/rune-vim#your-own-keys)).
  `rymi keymap` lists them and any line that can't be used.
- **Quick:** `⌥⌘N` (or `rymi toggle`) shows and hides the window; `⌘P` finds a note; `⌘N` starts one;
  `⌘K` finds any command.
- **Agent-drivable:** everything is a command. `rymi help`, or [`docs/cli.md`](docs/cli.md).

| Keys | Does |
| --- | --- |
| `⌥⌘N` | Show or hide rymi from anywhere (`hotkey` in `prefs.json`) |
| `↵` | On a task: check or uncheck it. On a link: open it (Normal mode) |
| `⌘K` | Command palette: every action (rename, copy, add an image, themes, settings, quit…), by fuzzy search, with its shortcut |
| `⌘P` | Find a note (↑↓ ↵) |
| `⌘N` | New note |
| `⇧⌘⌫` | Delete the open note, or the one picked in `⌘P` (asks first; it goes to the notes folder's `.trash/`). Change it in Settings, or with `rymi set delete-hotkey` |
| `⌘W` | Hide the window |

Off macOS, `⌘` is `Ctrl` and the hotkey is Super+Alt+N.

## Install

```sh
brew install --cask ryanmiville/tap/rymi     # then: brew upgrade --cask rymi
```

The cask puts `rymi.app` in `/Applications` and `rymi` on your `PATH` (Apple Silicon, macOS 13+).
From a checkout, `apps/desktop/scripts/build-app.sh --install` does the same with a fresh build
(don't `cp` over an installed `rymi.app`: macOS then kills the binary at launch).
Releases are manual, as Rycast's are: run the Release workflow (`gh workflow run release.yml`), or
`scripts/release.sh` on an Apple Silicon Mac from a clean, pushed `main`. Either builds and zips the
app (`apps/desktop/scripts/build-app.sh`), checks it draws (`smoke-app.sh`), publishes it as a
release here and pushes the updated `Casks/rymi.rb` to `ryanmiville/homebrew-tap`.

## Run

```sh
cargo run -p rymi-desktop              # the app (debug)
cargo run -p rymi-desktop -- help      # the CLI
RYMI_HOME=/tmp/demo cargo run -p rymi-desktop   # against a scratch folder
```

Notes live in `~/Library/Application Support/rymi/notes` on macOS and `~/.local/share/rymi/notes`
on Linux (`RYMI_NOTES_DIR` to use another folder).

## From the command line

```sh
rymi new --title Groceries "- [ ] eggs\n- [ ] milk"
rymi append --note Groceries "- [ ] bread"
rymi task --note Groceries 1
rymi open Groceries && rymi keys "Gofresh basil<Esc>"
rymi search basil
rymi --json status
```

Commands about the notes run with the app closed too, on the same code the app runs.

## Working on it

```sh
scripts/look.sh            # build, then render every scene headless to /tmp/rymi-look/*.png (~2 s)
scripts/dev.sh             # the live window; with rune-cli + dx it hot-patches as you save
```

`demo/record.sh out.mp4` records the live tour in [`demo/tour.sh`](demo/tour.sh) (the app next to a
terminal driving it) on a virtual X11 display; it needs Xvfb, xterm, xdotool and ffmpeg.

See [`AGENTS.md`](AGENTS.md) and [`ARCHITECTURE.md`](ARCHITECTURE.md) for how it's put together.

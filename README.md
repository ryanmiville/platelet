# rymi, in Blood

Quick Markdown notes in a floating window you summon with a hotkey, with Vim motions when you
write, written in [Blood](https://github.com/anomalyco/blood), in the same look
as [Rycast](https://github.com/ryanmiville/rycast) (Raycast's notes, for the Rycast family). It
began as a Rust app, whose code ends at
[`0bb9126`](https://github.com/ryanmiville/rymi-notes/tree/0bb9126); both can be installed at once.

- **Notes are files:** one `.md` file per note in a folder you can open in anything. A note you
  haven't named shows its first line as its title.
- **Rendered while you write**, like Obsidian's Live Preview: headings, emphasis, links, bullets,
  task boxes, quotes, tables, pictures, coloured code and Mermaid diagrams draw rendered, and only
  the line under the cursor shows its Markdown. There is no separate preview.
- **Vim motions** in the editor ([`libs/vim`](libs/vim/README.md)): Normal, Insert, Visual and Visual
  Line modes, operators and text objects, counts, `.`, undo and registers. What you yank flashes
  gold and goes on the clipboard.
- **Getting around:** `<C-d>`/`<C-u>` and the other scrolling keys, `zz`, `/` search (its text shows
  in the status line), marks, and `gj`/`gk` through a wrapped paragraph's rows.
- **Your own Vim keys:** a line like `gl = "$"` in `~/.config/rune-vim/config.toml` works in both
  rymis and every app built on rune-vim, without a restart
  ([how](https://github.com/ryanmiville/rune-vim#your-own-keys)). `rymi-blood keymap` lists them and
  any line that can't be used.
- **Quick:** `⌥⌘B` (or `rymi-blood toggle`) shows and hides the window; `⌘P` finds a note; `⌘N`
  starts one; `⌘K` finds any command.
- **Agent-drivable:** everything is a command. `rymi-blood help`, or [`docs/cli.md`](docs/cli.md).

| Keys | Does |
| --- | --- |
| `⌥⌘B` | Show or hide rymi from anywhere (Settings, or `rymi-blood set hotkey`) |
| `↵` | On a task: check or uncheck it. On a link: open it (Normal mode) |
| `⌘K` | Command palette: every action (rename, copy, add an image, themes, settings, quit…), by fuzzy search, with its shortcut |
| `⌘P` | Find a note (↑↓ ↵) |
| `⌘N` | New note |
| `⇧⌘⌫` | Delete the open note, or the one picked in `⌘P` (asks first; it goes to the notes folder's `.trash/`). Change it in Settings, or with `rymi-blood set delete-hotkey` |
| `⌘,` | Settings |
| `⌘W` | Hide the window |

Off macOS `⌘` is `Ctrl`, and there is no global hotkey: bind `rymi-blood toggle` in your desktop's
settings.

## Beside the Rust app

Both install and run at once. They share no file but the Vim mappings, on purpose.

| | Rust | Blood |
| --- | --- | --- |
| Command | `rymi` | `rymi-blood` |
| macOS app | `rymi.app` | `Rymi Blood.app` (`app.rymi.Rymi-blood`) |
| Hotkey | `⌥⌘N` | `⌥⌘B` |
| Notes, settings and socket (macOS) | `~/Library/Application Support/rymi` | `~/Library/Application Support/rymi-blood` |
| The same on Linux | `~/.local/share/rymi` | `~/.local/share/rymi-blood` |
| A scratch folder, another notes folder | `RYMI_HOME`, `RYMI_NOTES_DIR` | `RYMI_BLOOD_HOME`, `RYMI_BLOOD_NOTES_DIR` |

It is meant to look, feel and answer the same: the same words on the command line and over MCP, the
same files on disk. To use one set of notes in both, choose the same notes folder in both Settings:
each merges what the other writes into the note as typed.

What differs on purpose beyond the names: off macOS the hotkey is your desktop's to bind, charts'
quiet fills are light in the light theme (their text was hard to read), and in two rare corners the
Vim keys do as Neovim does ([which](libs/vim/README.md#checks)).

## Install

Needs [Blood](https://github.com/anomalyco/blood) 0.0.19 and Clang 16 or newer. The toolchain runs
on macOS 15 or newer (Apple Silicon) and on x86-64 Linux.

```sh
git clone --depth 1 --branch v0.0.19 https://github.com/anomalyco/blood /tmp/blood
sh /tmp/blood/tools/install/install.sh --version 0.0.19    # into ~/.blood
export PATH="$HOME/.blood/bin:$PATH"
```

Set `BLOOD_CC` if `clang` isn't the one to use (`BLOOD_CC=clang-19`). On Linux the window also needs
[wgpu-native](https://github.com/gfx-rs/wgpu-native) v29 in `/usr/local` and the development packages of
Wayland, xkbcommon, XCB (with RandR), HarfBuzz, Fontconfig and FreeType. A part whose headers are missing
is left out without a word, so a build that draws nothing is short of one. `zenity` (the file
picker) and `xclip` (pasting pictures) are used if they are there.

On a Mac, from a checkout:

```sh
scripts/build-app.sh --install     # Rymi Blood.app in /Applications, rymi-blood on your PATH
```

(Don't `cp` over an installed app: macOS then kills it at launch.) The app runs on macOS 13 and
newer. Releases are manual and separate from the Rust app's: `scripts/release.sh`, on a Mac or as the
Release Blood workflow, publishes `rymi-blood.zip` and the `rymi-blood` cask. None is out yet.

## Run

```sh
scripts/deps.sh                                          # once, and when patches/ changes
blood run app                                            # the app
blood run app -- help                                    # the command line
RYMI_BLOOD_HOME=/tmp/demo blood run app                  # against a scratch folder
blood build app --release -o out/rymi-blood              # a build to keep, with assets/ beside it
```

## From the command line

```sh
rymi-blood new --title Groceries "- [ ] eggs\n- [ ] milk"
rymi-blood append --note Groceries "- [ ] bread"
rymi-blood task --note Groceries 1
rymi-blood open Groceries && rymi-blood keys "Gofresh basil<Esc>"
rymi-blood search basil
rymi-blood --json status
```

Commands about the notes run with the app closed too, on the same code the app runs.

## Working on it

```sh
scripts/look.sh            # build, then draw every scene headless to /tmp/rymi-blood-look/*.png
scripts/dev.sh             # the live window, built and started again as you save
blood test                 # the engines' checks
```

`demo/record.sh out.mp4` records the live tour in [`demo/tour.sh`](demo/tour.sh) (the app next to a
terminal driving it) on a virtual X11 display; it needs Xvfb, openbox, xterm, xdotool and ffmpeg.

See [`AGENTS.md`](AGENTS.md) and [`ARCHITECTURE.md`](ARCHITECTURE.md) for how it's put together.

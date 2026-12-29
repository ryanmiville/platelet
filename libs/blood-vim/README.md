# blood-vim

Vim's editing model over one text, in [Blood](https://github.com/anomalyco/blood): it owns the text,
the cursor, the mode, the registers and the undo history, and takes keys one at a time. It draws
nothing and reads nothing by itself, so it goes into any app that can hand it keys. It is meant to
become a library of its own: it depends on nothing of Platelet, only on Blood's `toml`. The package is
`blood-vim`; code calls it `vim`.

## Use

```blood
provide { vim.Clipboard.None } {
    let v = vim.Vim.new("hello world")
    v.feed_all(vim.parse_keys("wciwthere<Esc>"))
    assert v.engine.text == "hello there"
}
```

| | |
| --- | --- |
| `Vim.new(text)`, `v.feed(key)` | An editor over a text, and one key press. `feed` returns whether the key meant anything, so a view can pass on the ones that don't (shortcuts) |
| `v.engine.text`, `.cursor`, `.mode`, `.pending` | What to draw: a byte offset, `Normal`/`Insert`/`Replace`/`Visual`/`VisualLine` (or `Plain`), and the keys of a half-typed command for a status line |
| `v.engine.selection()`, `v.engine.yanked` | The bytes under the block cursor or selected, and those the last yank took, to flash |
| `v.set_cursor(byte)`, `v.extend(byte)` | A click, and while typing, a drag or a click with Shift, which selects |
| `v.set_plain(on)` | No Vim: every key types, as in any text field, until it is turned on again |
| `v.set_text(text)`, `v.open(text)` | Another version of the text (undoable), or another text altogether (its own history; registers, the last search and `.` stay) |
| `v.apply_outside(edits)` | Someone else's edits, as one undo step of their own. The cursor, the selection, marks and typing in progress keep their place in the text around them |
| `v.engine.options` | `tabstop`, `shiftwidth`, `expandtab`, `autoindent`, `startofline`, `ignorecase`, `smartcase`, as in Vim; `yank_to_clipboard`; and `by_row`, with which `j` and `k` go by rows on screen as `gj` and `gk` do (by lines still after an operator and in Visual Line mode) |

**The clipboard** is an effect: `service Clipboard` with `read` and `write`, behind the registers
`"+` and `"*`. With the option `yank_to_clipboard`, a yank to no register goes there too. Every
function whose keys may reach it says `needs { Clipboard }`; an app provides a layer over the
system's, and `Clipboard.None` (the default) leaves those registers to themselves.

**The view.** The engine knows lines, not where they are drawn. With
`v.engine.set_has_view(true)`, a command that depends on that (`<C-d>`, `zz`, `H`, `gj`) stops, and
`v.engine.view_request()` says what it needs. The view scrolls, finds the row and calls
`v.answer(row)`. Keys typed meanwhile wait their turn. Without a view, scrolling goes by lines and
`gj` is `j`.

## Your own keys

Mappings go in one file, `~/.config/blood-vim/config.toml`, which every app with this engine
shares. `read_shared()` reads it (it needs `std.sys.Env` and `std.sys.Fs`), and
`v.set_keymap(keymap)` puts it in front of the built-in keys.

```toml
# Motions: in Normal and Visual mode, and after an operator (dgl)
[keys]
gl = "$"
gh = "^"

# Leave Insert mode
[keys.insert]
jk = "<Esc>"

# Only in Visual mode, where it wins over [keys]
[keys.visual]
gl = "g_"
```

| Table | Where its keys work |
|---|---|
| `[keys]` | Normal, Visual and after an operator: everywhere but Insert |
| `[keys.normal]` | Normal mode |
| `[keys.visual]` | Visual and Visual Line |
| `[keys.operator]` | after an operator, where its motion goes (`d` then `gl`) |
| `[keys.insert]` | Insert and Replace |

A mode's own table wins over `[keys]`, in whatever order they're written.

- Keys are written as in Vim (`<Esc>`, `<CR>`, `<Space>`, `<C-d>`). TOML wants quotes around a key
  that has more than letters, digits, `-` and `_`. Single quotes take everything as it is, which suits
  `'"_dd'`.
- The right side always means the built-in keys, never another mapping (Vim's `noremap`), so keys
  can swap. `"<Nop>"` turns a key off.
- A line that can't be used is skipped, and `Keymap.parse` returns it with the reason for the app to
  show.
- Keys that begin a mapping act at once and are taken back if the mapping completes, so `j` has no
  lag with `jk = "<Esc>"`. How long the rest may take (Vim's `timeoutlen`) is the app's to say: it
  calls `Vim.settle` when a key comes too late.
- `$XDG_CONFIG_HOME` is respected, and `BLOOD_VIM_CONFIG` names another file (`/dev/null` for none).
- For a coding agent, [`skills/blood-vim-config`](../../skills/blood-vim-config/SKILL.md) says how to edit the
  file.

## What is supported

| Area | Keys |
|---|---|
| Modes | Normal, Insert, Replace (`R`), Visual (`v`), Visual Line (`V`) |
| Motions | `h j k l` `w b e ge W B E gE` `0 ^ $ g_ _ + - <CR>` `gg G` `f F t T ; ,` `%` `{ }` `( )` `gj gk g0 g$` (rows of a wrapped line) `<Left> <Right> <Up> <Down> <Home> <End>` |
| Search | `/ ?` `n N` `* #` `g* g#`, wrapping, as motions too (`d/foo<CR>`): plain text, no patterns. `*` in Visual searches for the selection. `ignorecase` and `smartcase` in `Options` |
| Folding | `za zc zo`, `zA zC zO`, `zm zr`, `zM zR` request folds from the host view |
| Scrolling | `<C-d> <C-u>` `<C-f> <C-b> <PageDown> <PageUp>` `<C-e> <C-y>`, `zt zz zb` and `z<CR> z. z-`, `H M L`, with counts |
| Marks | `ma`-`mz`, `'a` and `` `a ``, `''` (before the last jump), `'.` `'^` `'<` `'>`; they move with the text |
| Operators | `d c y` `> <` `g~ gu gU ~`, doubled for whole lines (`dd`, `cc`, `>>` ...) |
| Text objects | `iw aw iW aW` `ip ap` `is as`, quotes `i" a" i' a' i\` a\``, pairs `i( a( i[ a[ i{ a{ i< a<` and their aliases `b B` |
| Edits | `x X s S D C Y r J gJ p P gp gP` `~` `<C-a> <C-x>` |
| Insert | `i a I A gI gi o O`, `<BS> <Del> <C-w> <C-u> <Tab> <CR>` with autoindent |
| macOS text-field chords | In Insert: `⌥←/→` by word, `⌥↑/↓` by paragraph, `⌘←/→` line start/end, `⌘↑/↓` text start/end, `⌥⌫ ⌥⌦` delete a word, `⌘⌫` to line start (Ctrl+←/→ by word off macOS). In Normal and Visual the arrows are motions (`b e 0 $ gg G { }`). Notation `<M-Left>`, `<D-Left>`, `<M-BS>`, `<D-BS>` ... |
| Selecting while typing | In Insert: Shift with the arrows and the chords above (`<S-Left>`, `<S-M-Left>`), `<D-a>` for everything. Typing replaces it |
| Command chords | In every mode: `<D-a>` select all, `<D-z> <D-Z>` undo and redo, `<D-f> <D-g> <D-G>` search, next, previous |
| Visual | all operators, `o`, `gv`, `p P`, `r`, `J gJ`, `<C-a> <C-x>`, `iw ap i(` ... to grow the selection |
| Counts | before commands and motions, `2d3w` style |
| Repeat | `.` for Normal and Visual changes, with a new count |
| Undo | `u <C-r>`, one step per change, cursor placed as Neovim places it |
| Registers | unnamed, `"a`-`"z` (and `"A` to append), `"0` yank, `"1`-`"9` delete history, `"-` small delete, `"_` black hole, `"+`/`"*` through an optional `Clipboard` |

Left out on purpose: windows and panes, macros (`q` and `@` take their key and do nothing), `:`
commands, search patterns, the jump list (`<C-o>`), Visual Block mode (`<C-v>`).

## How it is put together

`engine.blood` holds the state and what every command shares; every edit a key makes goes through
`Engine.replace`. `parse.blood` turns keys into a `Command`, `motion`, `word`, `sentence`, `object`
and `search` say where things are, `normal`, `visual`, `insert` and `ops` do them, `typing` selects while typing and edits with no Vim, and `vim.blood`
puts the mappings in front. Positions are byte offsets on character boundaries, which contracts in
`text.blood` hold everyone to.

## Checks

`blood test libs/blood-vim` runs them all in seconds:

- `neovim_tests.blood`: about 700 cases with what Neovim answered (`cases/golden.txt`): the text, mode,
  cursor, Visual anchor and unnamed register. The answers were recorded from a
  headless Neovim. `mapping_tests.blood` does the same for mappings.
- `any_tests.blood`: `verify` properties over any keys on any text, with clicks, views and other
  programs' edits in between. Nothing traps, every position stays on a character, undo walks back to
  the first text and redo through the same texts again, and one command is one undo.
- `engine_tests.blood`: the view, the clipboard and outside edits, which Neovim can't be asked about.

Two rare corners, as Neovim has them: `<C-u>` and `<C-w>` stop where typing began, and typing
before that point (after `<Home>`, say) begins it anew. A Visual `*` over a line break leaves
the cursor on a character.

## Credit

The behaviour was checked against Zed's vim mode and Neovim. Zed's code is GPL, so none of it is
copied here; it served only as a reference for which behaviours matter.

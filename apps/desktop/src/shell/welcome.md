# Welcome to rymi ✨

Quick notes in **Markdown** that render as you write, with *Vim motions*. The line under the cursor shows its Markdown; every other line shows what it means.

## Getting around

- `⌘P` finds any note, `⌘N` starts a new one
- `↵` on a task checks it, and on a [link](https://github.com/ryanmiville/rymi-notes) opens it
- `⌘W` hides the window; the global hotkey (or `rymi toggle`) brings it back

## Today

- [x] Install rymi
- [ ] Write the first note
- [ ] Try `ciw`, `dd` and `.` on this line

## Vim

- `i` `a` `o` insert before, after, on a new line
- `w` `b` `e` move by words, `j` `k` by lines
- `dd` `yy` `p` delete, yank and put lines
- `u` and `<C-r>` undo and redo

> Everything here is also a command: `rymi help` lists them.

```sh
rymi new --title "Groceries" "- [ ] eggs"
rymi task --note Groceries 1
```

---

Made with [Rune](https://github.com/anomalyco/rune) and ~~a lot of~~ some coffee.

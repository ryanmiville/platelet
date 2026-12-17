# Welcome to rymi ✨

Quick notes in **Markdown**, rendered as you'd expect, with *Vim motions* when you write.

## Getting around

- Press `↵` to edit this note, `⌘E` to read it rendered again
- `⌘P` finds any note, `⌘N` starts a new one
- `Esc` hides the window; the global hotkey (or `rymi toggle`) brings it back

## Today

- [x] Install rymi
- [ ] Write the first note
- [ ] Try `ciw`, `dd` and `.` in the editor

## Vim in the editor

| Keys | Does |
| --- | --- |
| `i` `a` `o` | Insert before, after, on a new line |
| `w` `b` `e` | Move by words |
| `dd` `yy` `p` | Delete, yank and put lines |
| `u` `<C-r>` | Undo and redo |

> Everything here is also a command: `rymi help` lists them.

```sh
rymi new --title "Groceries" "- [ ] eggs"
rymi task --note Groceries 1
```

---

Made with [Rune](https://github.com/anomalyco/rune) and ~~a lot of~~ some coffee.

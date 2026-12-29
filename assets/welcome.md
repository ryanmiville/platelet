# Welcome to Platelet ✨

Quick notes in **Markdown** that render as you write, with *Vim motions*. The line under the cursor shows its Markdown; every other line shows what it means.

## Getting around

- `⌘P` finds any note, `⌘N` starts a new one, `⌃X` deletes one (it asks first)
- `↵` on a task checks it, and on a [link](https://github.com/ryanmiville/platelet) opens it
- Point at the window for its buttons; `⌘K` finds every command (`⇥` there gives one a shortcut), `⌘W` hides the window, the hotkey (or the drop in the menu bar) brings it back

## Tasks

- [x] Install Platelet
- [ ] Write the first note
- [ ] Try `ciw`, `dd` and `.` on this line

## Pictures

Paste a screenshot or an image file with `⌘V` and it lands under the cursor:

![A lake at dusk](attachments/welcome.svg)

## Diagrams

A `mermaid` block draws itself. Move the cursor into it to edit the source.

```mermaid
flowchart LR
  A[Press the hotkey] --> B[Write]
  B --> C{Done?}
  C -- not yet --> B
  C -- yes --> D[Hide it]
```

Sequence diagrams work too:

```mermaid
sequenceDiagram
  participant You
  participant Platelet
  participant Agent
  You->>Platelet: write a note
  Agent->>Platelet: append a line
  Platelet-->>You: shows the new line
```

## Code

Name the language after the fence and the block is coloured:

```rust
/// The first open task in a note.
fn next_task(note: &str) -> Option<&str> {
    note.lines().find_map(|l| l.strip_prefix("- [ ] "))
}
```

```ts
const notes = await readdir("notes"); // one .md file each
console.log(`${notes.length} notes`);
```

## Tables

| Vim keys | What they do | Kind |
| :--- | :--- | ---: |
| `i` `a` `o` | insert before, after, on a new line | insert |
| `w` `b` `e` | move by **words** | move |
| `j` `k` | move by the row, through wrapped lines too | move |
| `<C-d>` `<C-u>` `zz` | scroll, and centre the cursor | scroll |
| `/` `n` `N` | search this note | search |
| `v` `V` | select text, or whole lines | select |
| `dd` `yy` `p` | delete, yank and put lines | edit |
| `u` `<C-r>` | undo and redo | edit |

Add your own keys in `~/.config/blood-vim/config.toml`. Rather not use Vim? **Turn Off Vim Mode** in `⌘K`.

## Writing Markdown

Press Return to continue a list, quote or checklist. An empty item ends it. Tab and Shift-Tab change the indent or move between table cells. Move lines with `⌥⌘↑` and `⌥⌘↓`.

Type `[[` to find another note and Tab to link it. Paste a URL over selected words to make a link, or copy a selection as formatted text with `⌥⌘C`.

Jump between headings with `⌥⌘[` and `⌥⌘]`. Hover a heading and click its arrow to fold it, or use `⌥⌘F`. In Normal mode, `za` toggles one section, `zM` closes all and `zR` opens all. See the full Markdown source with `⇧⌘M`.

## With an agent

Connect Claude Code, OpenCode or any MCP client with **Copy Agent Setup** in `⌘K`. Agents read, search and edit your notes while you type: their edits merge into yours, what they change glows for a moment while the line you're on stays put, and each of their changes is one step for `u`. A badge beside the title says one is here. They never move your cursor or switch your note.

To ask for something, select it and press `⌘/`: *make this a table*, or *add the weather for Saturday*. Paste a photo of a whiteboard there and it can become a diagram. [OpenCode](https://opencode.ai), if you have it, does it right here with your own tools. An agent that's already open does it instead if you tell it to *subscribe to my Platelet comments and do what each one asks*.

## From the terminal

> Everything here is also a command: `platelet help` lists them.

```sh
platelet new --title Groceries "- [ ] eggs"
platelet task --note Groceries 1
platelet attach --note Groceries receipt.png
platelet ~/code/app/README.md   # any Markdown file, edited where it is
```

Made with [Blood](https://github.com/anomalyco/blood) and ~~a lot of~~ some coffee.

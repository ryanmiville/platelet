#!/usr/bin/env bash
# The same scenes and notes drawn headless by two builds of rymi, into $3/rust and $3/blood.
#
#   .github/mac/beside.sh <the Rust app's binary> <this app's binary> <pictures>
set -uo pipefail
rust=$1 blood=$2 out=$3
export RUNE_VIM_CONFIG=/dev/null
mkdir -p "$out/rust" "$out/blood"
for scene in note code table-off diagram switcher palette settings light insert; do
  RYMI_HOME=$(mktemp -d) "$rust" --snap "$out/rust/$scene.png" --scene "$scene" --settle 1 || echo "::warning::Rust: no $scene"
  RYMI_BLOOD_HOME=$(mktemp -d) "$blood" --snap "$out/blood/$scene.png" --scene "$scene" || echo "::warning::Blood: no $scene"
done
# What a scene doesn't show: every kind of letter, sign and emoji a note may hold.
notes=$(mktemp -d)
cat > "$notes/signs.md" <<'NOTE'

# Signs ✨ and letters 🎉

Regular, **strong**, *slanted*, `code ⌘P ⇧⌘⌫ ↵`, [a link](https://example.com) 👍🏽 and 👩‍💻.

- [x] Done ✅
- [ ] ⌘K finds ⌃⌥⇧⌘ ⌫ ⏎ ⇥ ↑ ↓ → …

| Key | What 🔑 |
| :-- | --: |
| ⌘N | 1,234 |

> Quoted é ü ñ 日本語 한국어 العربية

```sh
rymi-blood new --title Groceries "- [ ] eggs"   # ⌘ 日本 ✨
```
NOTE
RYMI_HOME=$(mktemp -d) RYMI_NOTES_DIR=$notes "$rust" --snap "$out/rust/signs.png" --scene note --settle 1
RYMI_BLOOD_HOME=$(mktemp -d) RYMI_BLOOD_NOTES_DIR=$notes "$blood" --snap "$out/blood/signs.png" --scene note
ls -la "$out"/*

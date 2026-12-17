#!/usr/bin/env bash
# A live tour of rymi for a screen recording: run it in a terminal next to the app on an X11
# display (demo/record.sh does all of that). It types each command as a person would, runs it,
# and presses keys in the window with xdotool. On Linux ⌘ is Ctrl.
set -u
RYMI=${RYMI:-rymi}
export RYMI_HOME=${RYMI_HOME:-$(mktemp -d)}

say() { printf '\n\033[38;2;94;106;210m# %s\033[0m\n' "$*"; sleep 1.2; }
run() {
  printf '\033[1m$\033[0m '
  local line="rymi $*"
  for ((i = 0; i < ${#line}; i++)); do printf '%s' "${line:i:1}"; sleep 0.025; done
  printf '\n'
  "$RYMI" "$@"
  sleep 1.4
}
win() { xdotool search --sync --name "^rymi$" | head -1; }
focus() { xdotool windowactivate "$(win)" 2>/dev/null || xdotool windowfocus "$(win)"; sleep 0.3; }
key() { printf '  \033[2mkeys: %s\033[0m\n' "$*"; xdotool key --delay 220 "$@"; sleep 0.8; }
typ() { printf '  \033[2mtype: %s\033[0m\n' "$1"; xdotool type --delay "${2:-70}" -- "$1"; sleep 0.6; }

clear
xdotool mousemove 1279 719
say "rymi: quick Markdown notes in a popup. The window toggles; everything is a command."
run toggle
sleep 2.5
say "The first note renders GitHub-flavored Markdown: headings, tasks, tables, code, quotes"
focus
sleep 2
say "Enter edits the source with Vim motions (rune-vim). Normal mode first"
key Return
key j j j w w
say "ciw changes a word; the badge shows the mode, the pill shows pending keys"
typ "ciw" 250
typ "Notes" 90
key Escape
say "Go + type: Insert at the end; Escape back to Normal"
typ "Go" 250
typ "- [ ] Record the demo" 45
key Escape
say "V selects lines (Visual), y yanks, p puts; u undoes"
typ "Vyp" 350
key u
say "Ctrl+E (Cmd+E on macOS) shows it rendered again"
key ctrl+e
sleep 1.5

say "Create a few notes from the shell, while the app runs"
run new --title Groceries '- [ ] eggs\n- [ ] milk\n- [ ] coffee'
run new --title "Weekend plans" '# Weekend plans\n\n1. Hike **Saturday**\n2. Call mom\n\n> pack snacks'
run new '# Standup\n\n- shipped the notes app\n- next: *more* features'
run list
say "Ctrl+P (Cmd+P on macOS) opens the switcher: fuzzy search over titles, then text"
focus
key ctrl+p
typ "groc" 120
key Return
sleep 1
say "Tasks tick from the CLI too (or by clicking the checkbox)"
run tasks Groceries
run task --note Groceries 1
run append --note Groceries '- [ ] bread'
say "Drive the editor: open a note, switch to edit, send Vim keys"
run open "Weekend plans"
run view edit
run keys 'ggjjjA (with Sam)<Esc>'
run view preview
run read
run search hike
run browse plans
sleep 1
run browse --close

say "Ctrl+N (Cmd+N on macOS) starts a new note in Insert mode"
focus
key ctrl+n
typ "# Ideas" 70
key Return
typ "A note from the keyboard." 45
key Escape ctrl+e
sleep 1

say "Rycast's light and dark themes (or follow the system)"
run theme light
sleep 1.5
run theme dark
run --json status

say "Esc hides the window; the global hotkey (Super+Alt+N, Opt+Cmd+N on macOS) or 'rymi toggle' brings it back"
focus
key Escape
sleep 1
key super+alt+n
sleep 1.5
run hide
run toggle
sleep 1
say "Notes are plain .md files"
ls -1 "$RYMI_HOME/notes"
sleep 4

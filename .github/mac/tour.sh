#!/usr/bin/env bash
# The installed app on a real screen: summoned by its hotkey over another app, dragged by its
# header, resized from its edges, typed into, hidden, and followed from dark to light. Leaves a
# picture of each step in $1 and what it measured in $1/tour.txt. Looks, doesn't judge: a step
# that goes wrong is a line in the log and the tour goes on.
#
#   .github/mac/tour.sh <pictures> <app>
set -uo pipefail
out=$1 app=$2
exe="$app/Contents/MacOS/platelet"
drive="$out/../drive"
mkdir -p "$out"
swiftc -O -o "$drive" "$(dirname "$0")/drive.swift" || exit 1

say() { echo "$*" | tee -a "$out/tour.txt"; }
seen() { say "$1: window $("$drive" window 'Platelet'), frontmost $("$drive" front), says $("$exe" --json status | head -c 300)"; }
shot() { screencapture -x "$out/$1.png" || say "no picture of $1"; seen "$1"; }

osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to true' || say "can't set dark mode"
seq -f 'Line %g behind the panel, to see through its edges and corners.' 60 > /tmp/behind.txt
open -a TextEdit /tmp/behind.txt; sleep 4

open "$app"; sleep 4
shot 1-launched
say "kind of app (UIElement: no Dock icon): $(lsappinfo info -only ApplicationType "Platelet")"
"$drive" key 11 cmd,alt; sleep 1.5
shot 2-hotkey
"$drive" key 5; "$drive" key 5; "$drive" key 31; sleep 0.3
for code in 4 14 37 37 31; do "$drive" key $code; done
"$drive" key 53; sleep 0.5
shot 3-typed

read -r x y w h < <("$drive" window 'Platelet')
if [ "$x" != none ]; then
  for step in 40 30 20; do "$drive" move $((x + w / 2 + step)) $((y + step)); sleep 0.2; done
  sleep 0.5
  shot 4-hover
  "$drive" drag $((x + w / 2)) $((y + 20)) $((x + w / 2 - 150)) $((y + 60)); sleep 1
  shot 5-dragged
  read -r x y w h < <("$drive" window 'Platelet')
  "$drive" drag $((x + w - 1)) $((y + h / 2)) $((x + w + 120)) $((y + h / 2)); sleep 1
  shot 6-wider
  read -r x y w h < <("$drive" window 'Platelet')
  "$drive" drag $((x + w - 2)) $((y + h - 2)) $((x + 100)) $((y + 100)); sleep 1
  shot 7-smallest
  read -r x y w h < <("$drive" window 'Platelet')
  "$drive" drag $((x + w / 2)) $((y + h - 1)) $((x + w / 2)) $((y + h + 140)); sleep 1
  shot 8-taller
fi

"$drive" click $((x + w - 30)) $((y + 23)); sleep 1; shot 8b-new-note-button
osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to false' || true
sleep 2; shot 9-light
"$drive" key 11 cmd,alt; sleep 1
shot 10-hidden
"$drive" key 11 cmd,alt; sleep 1
shot 11-again
"$drive" key 40 cmd; sleep 0.7; shot 11b-palette; "$drive" key 53
"$exe" settings; sleep 2; shot 12-settings
say "kind of app with Settings open: $(lsappinfo info -only ApplicationType "Platelet")"
"$drive" key 13 cmd; sleep 1; shot 12b-settings-closed
say "kind of app with Settings closed: $(lsappinfo info -only ApplicationType "Platelet")"
menu() { osascript -e 'tell application "System Events" to tell process "Platelet"' -e "$1" -e 'end tell'; }
say "menu bar item: $(menu 'get {description, position, size} of menu bar items of menu bar 2' 2>&1)"
(menu 'click menu bar item 1 of menu bar 2' >/dev/null 2>&1 &); sleep 2; shot 12c-menu
say "menu rows: $(menu 'get name of menu items of menu 1 of menu bar item 1 of menu bar 2' 2>&1)"
"$drive" key 125; "$drive" key 125; "$drive" key 125; "$drive" key 36; sleep 1.5; shot 12d-menu-find-note
"$drive" key 53; "$exe" set menu-bar off; sleep 1; shot 12e-no-menu-bar-item
"$exe" set menu-bar on; sleep 1; shot 12f-menu-bar-item-again
"$exe" hide; sleep 1; shot 13-hidden-after-settings
"$drive" key 11 cmd,alt; sleep 1; shot 13b-summoned-after-settings
"$drive" key 13 cmd; sleep 1; seen "after cmd-w"
"$exe" quit; sleep 1
say "after quit: $(pgrep -fl 'MacOS/platelet$' || echo gone)"
open "$app"; sleep 3; "$exe" show; sleep 1.5
shot 14-relaunched
ps -o %cpu,rss,time -p "$(pgrep -f 'MacOS/platelet$' | head -1)" | tee -a "$out/tour.txt"
sleep 10; ps -o %cpu,rss,time -p "$(pgrep -f 'MacOS/platelet$' | head -1)" | tee -a "$out/tour.txt"
"$drive" key 12 cmd; sleep 1
say "after cmd-q: $(pgrep -fl 'MacOS/platelet$' || echo gone)"
cat "$HOME/Library/Application Support/platelet/window.json" | tee -a "$out/tour.txt"
ls -la "$HOME/Library/Application Support/platelet" | tee -a "$out/tour.txt"
exit 0

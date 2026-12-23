#!/usr/bin/env bash
# Records demo/tour.sh on a virtual X11 display: the app on the left, a terminal on the right.
# Needs Xvfb, openbox, xterm, xdotool and ffmpeg. Usage: demo/record.sh [out.mp4]
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-demo.mp4}
work=$(mktemp -d)
started=()
cleanup() {
  if ((${#started[@]})); then kill "${started[@]}" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

scripts/deps.sh
mkdir "$work/bin"
blood build app --release -o "$work/bin/platelet"

# A display of its own, which Xvfb picks: the tour presses keys on it.
Xvfb -displayfd 3 -screen 0 1280x720x24 3>"$work/display" >/dev/null 2>&1 & started+=($!)
until [ -s "$work/display" ]; do sleep 0.1; kill -0 "${started[0]}"; done
export DISPLAY=:$(cat "$work/display") PLATELET_HOME="$work/home" BLOOD_VIM_CONFIG=/dev/null
# Platelet moves and sizes itself through the window manager.
openbox >/dev/null 2>&1 & started+=($!)
sleep 0.5
xsetroot -solid '#1b1b20' 2>/dev/null || true
"$work/bin/platelet" & started+=($!)
window=$(xdotool search --sync --name '^Platelet$' | head -1)
xdotool windowmove "$window" 20 20

ffmpeg -loglevel error -y -f x11grab -framerate 30 -video_size 1280x720 -i "$DISPLAY" \
  -c:v libx264 -pix_fmt yuv420p -preset veryfast -crf 23 "$out" </dev/null & recorder=$!
xterm -geometry 78x44+640+20 -fa Monospace -fs 10 -bg '#101014' -fg '#e6e6eb' \
  -e env LANG=C.UTF-8 PATH="$work/bin:$PATH" bash demo/tour.sh
kill -INT "$recorder"
wait "$recorder" || true
echo "wrote $out"

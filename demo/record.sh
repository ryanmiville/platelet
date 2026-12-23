#!/usr/bin/env bash
# Records demo/tour.sh on a virtual X11 display: the app on the left, a terminal on the right.
# Needs Xvfb, xterm, xdotool and ffmpeg. Usage: demo/record.sh [out.mp4]
set -eu
cd "$(dirname "$0")/.."
out=${1:-demo.mp4}
cargo build -p rymi-desktop
bin=$PWD/target/debug/rymi
export DISPLAY=${DISPLAY_FOR_DEMO:-:77}
Xvfb "$DISPLAY" -screen 0 1280x720x24 &
xvfb=$!
sleep 1
xsetroot -solid '#1b1b20' 2>/dev/null || true
home=$(mktemp -d)
ffmpeg -loglevel error -y -f x11grab -framerate 30 -video_size 1280x720 -i "$DISPLAY" \
  -c:v libx264 -pix_fmt yuv420p -preset veryfast -crf 23 "$out" &
rec=$!
xterm -geometry 82x40+640+20 -fa Monospace -fs 10 -bg '#101014' -fg '#e6e6eb' \
  -e env LANG=C.UTF-8 RYMI="$bin" RYMI_HOME="$home" PATH="$PATH" bash demo/tour.sh
kill -INT "$rec"; wait "$rec" || true
RYMI_HOME="$home" "$bin" hide >/dev/null 2>&1 || true
pkill -f "$bin" || true
kill "$xvfb"
echo "wrote $out"

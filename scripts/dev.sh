#!/usr/bin/env bash
# The live loop: the real window, built and started again as you save. rymi writes a note as you
# type and remembers which one showed, so it comes back where it was. A build that fails leaves the
# running one alone.
#   scripts/dev.sh                     # the window
#   scripts/dev.sh --scene insert      # extra flags for each run
# It has notes of its own (RYMI_BLOOD_HOME, default /tmp/rymi-blood-dev): never yours, and it runs
# beside an installed rymi. The hotkey is theirs both, so drive this one from a shell:
#   RYMI_BLOOD_HOME=/tmp/rymi-blood-dev /tmp/rymi-blood-dev/rymi-blood toggle
set -euo pipefail
cd "$(dirname "$0")/.."
export RYMI_BLOOD_HOME=${RYMI_BLOOD_HOME:-/tmp/rymi-blood-dev}
mkdir -p "$RYMI_BLOOD_HOME"
bin="$RYMI_BLOOD_HOME/rymi-blood"
seen="$RYMI_BLOOD_HOME/.built"
pid=
stop() { if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi; }
trap stop EXIT
trap 'exit 0' INT TERM

while :; do
  # Stamped before the build: what is saved during it counts as new.
  touch "$seen"
  if scripts/deps.sh && blood build app --dev -o "$bin.new"; then
    stop
    mv "$bin.new" "$bin"
    "$bin" "$@" &
    pid=$!
    # A Mac's window waits hidden for its first summon.
    sleep 0.5; "$bin" show >/dev/null || true
  fi
  until [ -n "$(find app features libs patches assets -newer "$seen" -type f -print -quit)" ]; do sleep 0.3; done
done

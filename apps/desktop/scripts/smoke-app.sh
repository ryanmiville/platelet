#!/usr/bin/env bash
# Checks a packaged rymi.app before it ships: the binary knows its version and draws the preview
# and the editor headless (Rune's `--snap`, which release builds keep) without a panic, against a
# throwaway RYMI_HOME. scripts/release.sh runs it before it zips and publishes. After Rycast's
# apps/desktop/scripts/smoke-app.sh.
#
#   apps/desktop/scripts/smoke-app.sh target/app/rymi.app
set -euo pipefail

[ "$#" -eq 1 ] || { echo "usage: $0 <rymi.app>" >&2; exit 2; }
exe="$1/Contents/MacOS/rymi"
[ -x "$exe" ] || { echo "smoke: no executable at $exe" >&2; exit 1; }
home=$(mktemp -d "${TMPDIR:-/tmp}/rymi-smoke.XXXXXX")
trap 'rm -rf "$home"' EXIT

fail() { echo "smoke: $1" >&2; [ -f "$home/log" ] && tail -n 40 "$home/log" >&2; exit 1; }

# Runs the app for at most 90 seconds, output in $home/log.
run() {
  RYMI_HOME="$home/home" RYMI_OPENS="$home/opens.jsonl" "$exe" "$@" >"$home/log" 2>&1 &
  local pid=$! waited=0
  while kill -0 "$pid" 2>/dev/null; do
    [ "$waited" -ge 90 ] && { kill -KILL "$pid" 2>/dev/null || true; fail "\`rymi $*\` still running after 90s"; }
    sleep 1; waited=$((waited + 1))
  done
  wait "$pid" || fail "\`rymi $*\` exited with status $?"
  ! grep -q "panicked" "$home/log" || fail "\`rymi $*\` panicked"
}

run --version
version=$(head -n 1 "$home/log")
[ -n "$version" ] || fail "\`rymi --version\` printed nothing"

for scene in preview edit; do
  run --snap "$home/$scene.png" --scene "$scene"
  size=$(wc -c <"$home/$scene.png" 2>/dev/null || echo 0)
  [ "$size" -gt 10000 ] || fail "the $scene scene drew no picture ($size bytes)"
done
echo "smoke: $version starts, and draws the preview and the editor headless"

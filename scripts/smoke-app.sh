#!/usr/bin/env bash
# Checks a packaged app before it ships: the command line answers, and scenes draw headless,
# against a throwaway data folder. scripts/release.sh runs it before it publishes.
#
#   scripts/smoke-app.sh "out/Rymi Blood.app"
set -euo pipefail
[ "$#" -eq 1 ] || { echo "usage: $0 <app>" >&2; exit 2; }
exe="$1/Contents/MacOS/rymi-blood"
[ -x "$exe" ] || { echo "smoke: no executable at $exe" >&2; exit 1; }
home=$(mktemp -d "${TMPDIR:-/tmp}/rymi-smoke.XXXXXX")
trap 'rm -rf "$home"' EXIT
export RYMI_BLOOD_HOME="$home/data" RUNE_VIM_CONFIG=/dev/null

fail() { echo "smoke: $1" >&2; exit 1; }
version=$("$exe" --version) || fail "--version failed"
"$exe" new --title Smoke "# Smoke" >/dev/null || fail "\`new\` failed"
"$exe" list | grep -q Smoke || fail "\`list\` doesn't show the new note"
for scene in note insert; do
  "$exe" --snap "$home/$scene.png" --scene "$scene" || fail "the $scene scene failed"
  [ "$(wc -c <"$home/$scene.png")" -gt 10000 ] || fail "the $scene scene drew no picture"
done
echo "smoke: $version starts, keeps notes and draws"

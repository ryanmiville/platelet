#!/usr/bin/env bash
# The verify loop: one incremental build, then every scene drawn headless at once.
#   scripts/look.sh                    # all scenes (SCENES in app/scenes.blood)
#   scripts/look.sh insert switcher    # just these
#   scripts/look.sh note -- --keys "3jV" --focus   # extra flags for each run
# PNGs land in $LOOK_DIR (default /tmp/platelet-look). Each scene starts from a fresh scratch
# folder (the welcome note), so your own notes are never touched and every look is the same.
set -euo pipefail
cd "$(dirname "$0")/.."
# The scenes type built-in Vim keys: your own mappings stay out of them.
export BLOOD_VIM_CONFIG=/dev/null
out=${LOOK_DIR:-/tmp/platelet-look}
scenes=() extra=()
while (($#)); do
  if [[ $1 == -- ]]; then shift; extra=("$@"); break; fi
  scenes+=("$1"); shift
done
if ! ((${#scenes[@]})); then
  while read -r scene; do scenes+=("$scene"); done < <(sed -n '/^priv const SCENES/,/\]$/p' app/scenes.blood | grep -o '"[a-z-]*"' | tr -d '"')
fi

mkdir -p "$out"
scripts/deps.sh
start=$SECONDS
blood build app --dev -o "$out/.platelet"
built=$SECONDS

draw() {
  local home log="$out/$1.log"
  home=$(mktemp -d)
  rm -f "$out/$1.png"
  if PLATELET_HOME="$home" "$out/.platelet" --snap "$out/$1.png" --scene "$1" ${extra[@]+"${extra[@]}"} >"$log" 2>&1; then
    echo "$out/$1.png"
  else
    echo "$1 failed:"; tail -5 "$log"
  fi
  rm -rf "$home"
}
for scene in "${scenes[@]}"; do draw "$scene" & done
wait
echo "build $((built - start)) s, ${#scenes[@]} scenes $((SECONDS - built)) s"

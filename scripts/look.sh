#!/usr/bin/env bash
# The verify loop: one incremental build, then every scene rendered headless at once.
#   scripts/look.sh                    # all scenes
#   scripts/look.sh edit switcher      # just these
#   scripts/look.sh edit -- --script s.json --settle 1   # extra Rune flags for each run
# PNGs land in $LOOK_DIR (default /tmp/rymi-look). Each scene starts from a fresh scratch
# RYMI_HOME (the welcome note), so your own notes are never touched and every look is the same.
set -euo pipefail
# The scenes type built-in Vim keys: your own mappings stay out of them.
export RUNE_VIM_CONFIG=/dev/null
cd "$(dirname "$0")/.."
out=${LOOK_DIR:-/tmp/rymi-look}
scenes=() extra=()
while (($#)); do
  if [[ $1 == -- ]]; then shift; extra=("$@"); break; fi
  scenes+=("$1"); shift
done
((${#scenes[@]})) || scenes=(note task insert visual switcher light)
start=$(date +%s%N)
cargo build -q -p rymi-desktop
built=$(date +%s%N)
mkdir -p "$out"
for s in "${scenes[@]}"; do
  (
    home="$out/.home-$s"
    rm -rf "$home"
    RYMI_HOME="$home" target/debug/rymi --snap "$out/$s.png" --scene "$s" ${extra[@]+"${extra[@]}"} 2>"$out/$s.log" \
      && printf '%-9s %s  %s\n' "$s" "$out/$s.png" "$(grep -o 'first frame [0-9.]* ms' "$out/$s.log")" \
      || { echo "$s failed:"; tail -5 "$out/$s.log"; }
  ) &
done
wait
end=$(date +%s%N)
echo "build $(((built - start) / 1000000)) ms, render $(((end - built) / 1000000)) ms"

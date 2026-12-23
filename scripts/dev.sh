#!/usr/bin/env bash
# The live loop: the real window, kept up to date as you save.
# With rune-cli (`rune`) and Dioxus `dx` 0.7.10 installed, `rune dev` hot-patches function
# bodies in apps/desktop/src in about 0.3 s without losing state, and rebuilds and relaunches
# (about 3 s) for anything else, features included. Without them it's a plain `cargo run`.
#   scripts/dev.sh                     # the window
#   scripts/dev.sh -- --snap-on-patch /tmp/live.png --scene edit   # headless: a PNG per patch
# Install once: cargo install --git https://github.com/anomalyco/rune --rev <Cargo.toml's rune rev> rune-cli
#               and dx 0.7.10 (cargo binstall dioxus-cli@0.7.10, or the GitHub release).
set -euo pipefail
cd "$(dirname "$0")/.."
if command -v rune >/dev/null && command -v dx >/dev/null; then
  exec rune dev --manifest-path apps/desktop/Cargo.toml "$@"
fi
[[ ${1:-} == -- ]] && shift
exec cargo run -p rymi-desktop -- "$@"

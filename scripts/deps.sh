#!/usr/bin/env bash
# Stages the Blood packages Platelet uses in pkg/ (gitignored) at the pinned release, with what
# patches/ changes in them; the workspace builds them as its own code. Run it after a clone and
# when the pin or a patch changes. It leaves at once when pkg/ is up to date.
#
# Each patch is one concern, starts with why, and builds on the ones numbered before it. To change
# one: commit pkg/ to a scratch repository, edit, and save the diff over the patch.
set -euo pipefail
cd "$(dirname "$0")/.."

tag=v0.0.26
packages=(abi color diff gpu image motion svg syntax toml ui verify xml)

stamp="$tag ${packages[*]} $(cat patches/*.patch scripts/deps.sh | cksum)"
[ "$(cat pkg/.stamp 2>/dev/null)" != "$stamp" ] || exit 0

# The release, kept between runs.
kept="${XDG_CACHE_HOME:-$HOME/.cache}/platelet/blood-$tag"
if [ ! -d "$kept/pkg" ]; then
  fresh=$(mktemp -d)
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" https://github.com/anomalyco/blood "$fresh/blood"
  mkdir -p "$(dirname "$kept")"
  mv "$fresh/blood" "$kept" 2>/dev/null || true
  rm -rf "$fresh"
fi

rm -rf pkg
mkdir pkg
for package in "${packages[@]}"; do cp -R "$kept/pkg/$package" "pkg/$package"; done
# What Platelet has no use for: other platforms, programs, and the packages' own tests.
rm -rf pkg/abi/export_tests pkg/ui/{android,ios,web,win,terminal,examples,inbox}
find pkg -name '*_tests.blood' -delete
find pkg -name package.blood -exec sed -i.bak '/name: "tests"/d' {} +
find pkg -name '*.bak' -delete
# By number: 10 after 9.
ls patches/*.patch | sort -t / -k 2 -n | while read -r patch; do patch --quiet --directory pkg --strip 1 < "$patch"; done
find pkg -name "*.orig" -delete
echo "$stamp" > pkg/.stamp

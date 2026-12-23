#!/usr/bin/env bash
# Publishes a rymi build and points Ryan's Homebrew tap at it
# (`brew install --cask ryanmiville/tap/rymi`). Runs on an Apple Silicon Mac: yours, or the
# manual-only Release workflow (.github/workflows/release.yml, `gh workflow run release.yml`).
# Same shape as Rycast's scripts/release.sh.
#
#   scripts/release.sh
#
# Builds rymi.app (apps/desktop/scripts/build-app.sh), checks it starts and draws
# (apps/desktop/scripts/smoke-app.sh), zips it, and publishes rymi.zip and release.json as release
# v<version>-<build> of ryanmiville/rymi-notes, then runs ryanmiville/homebrew-tap's
# Scripts/update-rymi.mjs and pushes Casks/rymi.rb. The version comes from apps/desktop/Cargo.toml;
# the build number is the commit count of HEAD, so it only grows.
#
# Needs: gh (signed in, or GH_TOKEN), node, git, ruby.
# Environment:
#   RYMI_TAP_DIR    a checkout of ryanmiville/homebrew-tap that can push (default: a fresh clone)
#   RYMI_TAP_TOKEN  a token that can push to the tap (the workflow's secret); without it or
#                   RYMI_TAP_DIR, a clone through gh's own sign-in
#   RYMI_SKIP_TAP=1 publish the release only; update the tap by hand later
set -euo pipefail

REPO=ryanmiville/rymi-notes
TAP=ryanmiville/homebrew-tap
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] ||
  { echo "release.sh: run it on an Apple Silicon Mac" >&2; exit 1; }
for tool in gh node git ruby; do
  command -v "$tool" >/dev/null || { echo "release.sh: needs $tool" >&2; exit 1; }
done
[ -z "$(git status --porcelain)" ] || { echo "release.sh: commit or stash your changes first" >&2; exit 1; }
git fetch --quiet --unshallow origin main 2>/dev/null || git fetch --quiet origin main
SOURCE=$(git rev-parse HEAD)
[ "$SOURCE" = "$(git rev-parse origin/main)" ] ||
  { echo "release.sh: HEAD isn't origin/main; pull or push first" >&2; exit 1; }

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' apps/desktop/Cargo.toml | head -n 1)
BUILD=$(git rev-list --count HEAD)
TAG="v$VERSION-$BUILD"
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

if gh release view "$TAG" -R "$REPO" >/dev/null 2>&1; then
  echo "release.sh: $TAG is already published; updating the tap only"
else
  RYMI_BUILD=$BUILD apps/desktop/scripts/build-app.sh
  apps/desktop/scripts/smoke-app.sh target/app/rymi.app
  /usr/bin/ditto -c -k --sequesterRsrc --keepParent target/app/rymi.app "$OUT/rymi.zip"
  SHA=$(shasum -a 256 "$OUT/rymi.zip" | cut -d' ' -f1)
  printf '{"version": "%s,%s", "tag": "%s", "sha256": "%s", "source": "%s"}\n' \
    "$VERSION" "$BUILD" "$TAG" "$SHA" "$SOURCE" > "$OUT/release.json"
  gh release create "$TAG" -R "$REPO" --target "$SOURCE" --title "rymi $VERSION ($BUILD)" \
    --notes "Install: \`brew install --cask ryanmiville/tap/rymi\`" "$OUT/rymi.zip" "$OUT/release.json"
fi

if [ "${RYMI_SKIP_TAP:-0}" = 1 ]; then
  echo "published $TAG; the tap was not updated (RYMI_SKIP_TAP)"
  exit 0
fi
TAP_DIR=${RYMI_TAP_DIR:-$OUT/tap}
if [ ! -d "$TAP_DIR/.git" ]; then
  if [ -n "${RYMI_TAP_TOKEN:-}" ]; then
    git clone --quiet "https://x-access-token:$RYMI_TAP_TOKEN@github.com/$TAP.git" "$TAP_DIR"
  else
    gh repo clone "$TAP" "$TAP_DIR" -- --quiet
  fi
fi
cd "$TAP_DIR"
git pull --quiet --ff-only
GH_TOKEN=${GH_TOKEN:-$(gh auth token)} node Scripts/update-rymi.mjs
ruby -c Casks/rymi.rb >/dev/null
if [ -n "$(git status --porcelain Casks/rymi.rb)" ]; then
  git add Casks/rymi.rb
  git -c user.name="${GIT_AUTHOR_NAME:-$(git config user.name || echo rymi-release)}" \
      -c user.email="${GIT_AUTHOR_EMAIL:-$(git config user.email || echo rymi-release@users.noreply.github.com)}" \
      commit --quiet -m "Update rymi to $VERSION ($BUILD)" -- Casks/rymi.rb
  git push --quiet
fi
echo "published $TAG; brew upgrade --cask rymi (or brew install --cask ryanmiville/tap/rymi)"

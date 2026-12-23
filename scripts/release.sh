#!/usr/bin/env bash
# Publishes a build of `Platelet.app` and points Ryan's Homebrew tap at it
# (`brew install --cask ryanmiville/tap/platelet`). Runs on an Apple Silicon Mac: yours, or the
# manual-only Release workflow (.github/workflows/release.yml). It leaves the Rust rymi's releases
# and cask alone: its tags start with `blood-`, and it is never the repository's latest release.
#
#   scripts/release.sh
#
# Builds the app (scripts/build-app.sh), checks it (scripts/smoke-app.sh), zips it, publishes it as
# release platelet-v<version>-<build>, then fills in packaging/platelet.rb and pushes it to the tap
# as Casks/platelet.rb. The version is VERSION in app/main.blood; the build number is the commit
# count of HEAD, so it only grows.
#
# Needs: blood, gh (signed in, or GH_TOKEN), git, ruby.
# Environment:
#   PLATELET_TAP_DIR     a checkout of ryanmiville/homebrew-tap that can push (default: a fresh clone)
#   PLATELET_TAP_TOKEN   a token that can push to the tap (the workflow's secret); without it or
#                        PLATELET_TAP_DIR, a clone through gh's own sign-in
#   PLATELET_SKIP_TAP=1  publish the release only; update the tap by hand later
#   PLATELET_DRY_RUN=1   build, check, zip and fill in the cask in out/; publish nothing
set -euo pipefail
cd "$(dirname "$0")/.."

REPO=ryanmiville/rymi-notes
BRANCH=main
TAP=ryanmiville/homebrew-tap
APP="out/Platelet.app"
DRY=${PLATELET_DRY_RUN:-0}

die() { echo "release.sh: $1" >&2; exit 1; }
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || die "run it on an Apple Silicon Mac"
for tool in blood gh git ruby; do command -v "$tool" >/dev/null || die "needs $tool"; done

SOURCE=$(git rev-parse HEAD)
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' app/main.blood)
BUILD=$(git rev-list --count HEAD)
TAG="platelet-v$VERSION-$BUILD"

if [ "$DRY" != 1 ]; then
  [ -z "$(git status --porcelain)" ] || die "commit or stash your changes first"
  git fetch --quiet origin "$BRANCH"
  [ "$SOURCE" = "$(git rev-parse FETCH_HEAD)" ] || die "HEAD isn't origin/$BRANCH; pull or push first"
  gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 && die "$TAG is already published"
fi

PLATELET_BUILD=$BUILD scripts/build-app.sh
scripts/smoke-app.sh "$APP"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" out/platelet.zip
SHA=$(shasum -a 256 out/platelet.zip | cut -d' ' -f1)
sed -e "s/@VERSION@/$VERSION,$BUILD/" -e "s/@SHA256@/$SHA/" packaging/platelet.rb > out/platelet.rb
ruby -c out/platelet.rb >/dev/null
[ "$DRY" != 1 ] || { echo "dry run: out/platelet.zip and out/platelet.rb, as $TAG would have them"; exit 0; }

gh release create "$TAG" -R "$REPO" --target "$SOURCE" --latest=false --title "Platelet $VERSION ($BUILD)" \
  --notes "Install: \`brew install --cask ryanmiville/tap/platelet\`" out/platelet.zip
if [ "${PLATELET_SKIP_TAP:-0}" = 1 ]; then
  echo "published $TAG; the tap was not updated (PLATELET_SKIP_TAP)"
  exit 0
fi

TAP_DIR=${PLATELET_TAP_DIR:-}
if [ -z "$TAP_DIR" ]; then
  TAP_DIR=$(mktemp -d)
  trap 'rm -rf "$TAP_DIR"' EXIT
  if [ -n "${PLATELET_TAP_TOKEN:-}" ]; then
    git clone --quiet "https://x-access-token:$PLATELET_TAP_TOKEN@github.com/$TAP.git" "$TAP_DIR"
  else
    gh repo clone "$TAP" "$TAP_DIR" -- --quiet
  fi
fi
cp out/platelet.rb "$TAP_DIR/Casks/platelet.rb"
cd "$TAP_DIR"
git add Casks/platelet.rb
git -c user.name="${GIT_AUTHOR_NAME:-$(git config user.name || echo platelet-release)}" \
    -c user.email="${GIT_AUTHOR_EMAIL:-$(git config user.email || echo platelet-release@users.noreply.github.com)}" \
    commit --quiet -m "Update platelet to $VERSION ($BUILD)"
git push --quiet
echo "published $TAG; brew install --cask ryanmiville/tap/platelet"

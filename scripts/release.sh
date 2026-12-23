#!/usr/bin/env bash
# Publishes a build of `Rymi Blood.app` and points Ryan's Homebrew tap at it
# (`brew install --cask ryanmiville/tap/rymi-blood`). Runs on an Apple Silicon Mac: yours, or the
# manual-only Release workflow (.github/workflows/release.yml). It leaves the Rust rymi's releases
# and cask alone: its tags start with `blood-`, and it is never the repository's latest release.
#
#   scripts/release.sh
#
# Builds the app (scripts/build-app.sh), checks it (scripts/smoke-app.sh), zips it, publishes it as
# release blood-v<version>-<build>, then fills in packaging/rymi-blood.rb and pushes it to the tap
# as Casks/rymi-blood.rb. The version is VERSION in app/main.blood; the build number is the commit
# count of HEAD, so it only grows.
#
# Needs: blood, gh (signed in, or GH_TOKEN), git, ruby.
# Environment:
#   RYMI_TAP_DIR     a checkout of ryanmiville/homebrew-tap that can push (default: a fresh clone)
#   RYMI_TAP_TOKEN   a token that can push to the tap (the workflow's secret); without it or
#                    RYMI_TAP_DIR, a clone through gh's own sign-in
#   RYMI_SKIP_TAP=1  publish the release only; update the tap by hand later
#   RYMI_DRY_RUN=1   build, check, zip and fill in the cask in out/; publish nothing
set -euo pipefail
cd "$(dirname "$0")/.."

REPO=ryanmiville/rymi-notes
BRANCH=rymi-blood
TAP=ryanmiville/homebrew-tap
APP="out/Rymi Blood.app"
DRY=${RYMI_DRY_RUN:-0}

die() { echo "release.sh: $1" >&2; exit 1; }
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || die "run it on an Apple Silicon Mac"
for tool in blood gh git ruby; do command -v "$tool" >/dev/null || die "needs $tool"; done

SOURCE=$(git rev-parse HEAD)
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' app/main.blood)
BUILD=$(git rev-list --count HEAD)
TAG="blood-v$VERSION-$BUILD"

if [ "$DRY" != 1 ]; then
  [ -z "$(git status --porcelain)" ] || die "commit or stash your changes first"
  git fetch --quiet origin "$BRANCH"
  [ "$SOURCE" = "$(git rev-parse FETCH_HEAD)" ] || die "HEAD isn't origin/$BRANCH; pull or push first"
  gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 && die "$TAG is already published"
fi

RYMI_BUILD=$BUILD scripts/build-app.sh
scripts/smoke-app.sh "$APP"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" out/rymi-blood.zip
SHA=$(shasum -a 256 out/rymi-blood.zip | cut -d' ' -f1)
sed -e "s/@VERSION@/$VERSION,$BUILD/" -e "s/@SHA256@/$SHA/" packaging/rymi-blood.rb > out/rymi-blood.rb
ruby -c out/rymi-blood.rb >/dev/null
[ "$DRY" != 1 ] || { echo "dry run: out/rymi-blood.zip and out/rymi-blood.rb, as $TAG would have them"; exit 0; }

gh release create "$TAG" -R "$REPO" --target "$SOURCE" --latest=false --title "Rymi Blood $VERSION ($BUILD)" \
  --notes "Install: \`brew install --cask ryanmiville/tap/rymi-blood\`" out/rymi-blood.zip
if [ "${RYMI_SKIP_TAP:-0}" = 1 ]; then
  echo "published $TAG; the tap was not updated (RYMI_SKIP_TAP)"
  exit 0
fi

TAP_DIR=${RYMI_TAP_DIR:-}
if [ -z "$TAP_DIR" ]; then
  TAP_DIR=$(mktemp -d)
  trap 'rm -rf "$TAP_DIR"' EXIT
  if [ -n "${RYMI_TAP_TOKEN:-}" ]; then
    git clone --quiet "https://x-access-token:$RYMI_TAP_TOKEN@github.com/$TAP.git" "$TAP_DIR"
  else
    gh repo clone "$TAP" "$TAP_DIR" -- --quiet
  fi
fi
cp out/rymi-blood.rb "$TAP_DIR/Casks/rymi-blood.rb"
cd "$TAP_DIR"
git add Casks/rymi-blood.rb
git -c user.name="${GIT_AUTHOR_NAME:-$(git config user.name || echo rymi-release)}" \
    -c user.email="${GIT_AUTHOR_EMAIL:-$(git config user.email || echo rymi-release@users.noreply.github.com)}" \
    commit --quiet -m "Update rymi-blood to $VERSION ($BUILD)"
git push --quiet
echo "published $TAG; brew install --cask ryanmiville/tap/rymi-blood"

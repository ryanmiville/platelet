#!/usr/bin/env bash
# Publishes a zip that scripts/release.sh built, and points Ryan's Homebrew tap at it
# (`brew install --cask ryanmiville/tap/platelet`). Runs anywhere, not only on a Mac: the Publish
# workflow (.github/workflows/publish.yml) runs it on Linux.
#
#   scripts/publish.sh <platelet.zip>
#
# The zip's Info.plist says what it is: version, build number and commit. They have to agree with the
# history of origin/main. Then the zip becomes release platelet-v<version>-<build>, and
# packaging/platelet.rb, filled in, the tap's Casks/platelet.rb.
#
# Needs: a full clone, git, python3, unzip, and to publish gh (signed in, or GH_TOKEN).
# Environment:
#   PLATELET_TAP_DIR     a checkout of ryanmiville/homebrew-tap that can push (default: a fresh clone)
#   PLATELET_TAP_TOKEN   a token that can push to the tap (the workflows' secret); without it or
#                        PLATELET_TAP_DIR, a clone through gh's own sign-in
#   PLATELET_SKIP_TAP=1  publish the release only; update the tap by hand later, with out/platelet.rb
#   PLATELET_DRY_RUN=1   check the zip and fill in out/platelet.rb; publish nothing
set -euo pipefail

REPO=ryanmiville/platelet
TAP=ryanmiville/homebrew-tap

die() { echo "publish.sh: $1" >&2; exit 1; }
[ "$#" -eq 1 ] && [ -f "$1" ] || die "usage: scripts/publish.sh <platelet.zip>"
ZIP="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
[ "$(basename "$ZIP")" = platelet.zip ] || die "the cask downloads platelet.zip; name it that"
cd "$(dirname "$0")/.."

plist=$(mktemp)
trap 'rm -rf "$plist" "${clone:-}"' EXIT
unzip -p "$ZIP" Platelet.app/Contents/Info.plist > "$plist" || die "no Platelet.app in $ZIP"
said() {
  python3 -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb")).get(sys.argv[2], ""))' "$plist" "$1"
}
VERSION=$(said CFBundleShortVersionString)
BUILD=$(said CFBundleVersion)
SOURCE=$(said PlateletCommit)
[[ "$VERSION" =~ ^[0-9]+(\.[0-9]+)+$ && "$BUILD" =~ ^[0-9]+$ && "$SOURCE" =~ ^[0-9a-f]{40}$ ]] ||
  die "the zip doesn't say its version, build and commit; build it with scripts/release.sh"

git fetch --quiet origin main
git merge-base --is-ancestor "$SOURCE" origin/main || die "$SOURCE isn't on origin/main"
[ "$BUILD" = "$(git rev-list --count "$SOURCE")" ] || die "build $BUILD isn't the commit count of $SOURCE"
git show "$SOURCE:app/main.blood" | grep -qxF "pub const VERSION: str = \"$VERSION\"" ||
  die "$SOURCE isn't version $VERSION"
TAG="platelet-v$VERSION-$BUILD"

SHA=$(python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$ZIP")
mkdir -p out
sed -e "s/@VERSION@/$VERSION,$BUILD/" -e "s/@SHA256@/$SHA/" packaging/platelet.rb > out/platelet.rb
echo "$TAG, from $SOURCE, sha256 $SHA"
[ "${PLATELET_DRY_RUN:-0}" != 1 ] || { echo "dry run: published nothing; the cask is in out/platelet.rb"; exit 0; }

gh release view "$TAG" -R "$REPO" >/dev/null 2>&1 && die "$TAG is already published"
gh release create "$TAG" -R "$REPO" --target "$SOURCE" --latest --title "Platelet $VERSION ($BUILD)" \
  --notes "Install: \`brew install --cask ryanmiville/tap/platelet\`" "$ZIP"
if [ "${PLATELET_SKIP_TAP:-0}" = 1 ]; then
  echo "published $TAG; the tap was not updated (PLATELET_SKIP_TAP)"
  exit 0
fi

TAP_DIR=${PLATELET_TAP_DIR:-}
if [ -z "$TAP_DIR" ]; then
  clone=$(mktemp -d)
  TAP_DIR=$clone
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

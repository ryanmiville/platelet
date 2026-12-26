#!/usr/bin/env bash
# Builds `Platelet.app` for release, checks it and publishes it. Runs on an Apple Silicon Mac: yours,
# or the manual-only Release workflow (.github/workflows/release.yml).
#
#   scripts/release.sh         build out/platelet.zip and publish it (scripts/publish.sh)
#   scripts/release.sh --zip   only build out/platelet.zip. Needs no sign-in and pushes nothing: the
#                              Publish workflow (.github/workflows/publish.yml) can take it from there
#
# Builds what is committed, on origin/main: the zip says which commit it is, and only one of main's can
# be published. The version is VERSION in app/main.blood; the build number is the commit count of
# HEAD, so it only grows.
#
# Needs: blood, git, and what scripts/publish.sh needs to publish.
# Environment: PLATELET_TAP_DIR, PLATELET_TAP_TOKEN and PLATELET_SKIP_TAP, as scripts/publish.sh reads them.
set -euo pipefail
cd "$(dirname "$0")/.."

APP="out/Platelet.app"
ZIP="out/platelet.zip"

die() { echo "release.sh: $1" >&2; exit 1; }
PUBLISH=1
case "${1:-}" in
  "") ;;
  --zip) PUBLISH=0 ;;
  *) die "usage: scripts/release.sh [--zip]" ;;
esac
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || die "run it on an Apple Silicon Mac"
for tool in blood git; do command -v "$tool" >/dev/null || die "needs $tool"; done
[ -z "$(git status --porcelain)" ] || die "commit or stash your changes first"
[ "$(git rev-parse --is-shallow-repository)" = false ] || die "the build number counts every commit; run git fetch --unshallow"
git merge-base --is-ancestor HEAD origin/main || die "HEAD isn't on origin/main; pull first"

PLATELET_RELEASE=1 scripts/build-app.sh
scripts/smoke-app.sh "$APP"
rm -f "$ZIP"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
echo "zipped $PWD/$ZIP"
[ "$PUBLISH" = 1 ] || exit 0
scripts/publish.sh "$ZIP"

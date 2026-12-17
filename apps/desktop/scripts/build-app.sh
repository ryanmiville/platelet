#!/usr/bin/env bash
# Builds rymi.app (an agent app: no Dock icon), the bundle scripts/release.sh ships to the
# Homebrew tap. After Rycast's apps/desktop/scripts/build-app.sh, minus its signing certificate:
# rymi asks macOS for no permissions (its hotkey is a plain global shortcut), so an ad-hoc
# signature that changes every build costs nothing.
#
#   apps/desktop/scripts/build-app.sh [out-dir]   build <out-dir>/rymi.app (default target/app)
#
# Environment:
#   RYMI_BUILD   the build number (default: the commit count of HEAD, as scripts/release.sh tags
#                it); baked into the binary (`rymi --version`) and CFBundleVersion
#   RYMI_SIGN    codesign identity (default "-", ad hoc)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
OUT=${1:-$ROOT/target/app}
BUNDLE_ID=app.rymi.Rymi
SIGN=${RYMI_SIGN:--}
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/apps/desktop/Cargo.toml" | head -n 1)
BUILD=${RYMI_BUILD:-$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 0)}

[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }

# apps/desktop/src/lib.rs reads RYMI_VERSION, so the binary and Info.plist agree.
RYMI_VERSION="$VERSION-$BUILD" cargo build --release --locked -p rymi-desktop --manifest-path "$ROOT/Cargo.toml"
BIN="${CARGO_TARGET_DIR:-$ROOT/target}/release/rymi"

APP="$OUT/rymi.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/rymi"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"

# LSUIElement: an agent app, as Rycast is; the window comes and goes with the hotkey.
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>rymi</string>
  <key>CFBundleDisplayName</key><string>rymi</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>rymi</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

codesign --force --sign "$SIGN" --identifier "$BUNDLE_ID" "$APP"
codesign --verify --strict "$APP"
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

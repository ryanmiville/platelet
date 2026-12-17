#!/usr/bin/env bash
# Builds rymi.app (an agent app: no Dock icon), the bundle scripts/release.sh ships to the
# Homebrew tap. After Rycast's apps/desktop/scripts/build-app.sh, minus its signing certificate:
# rymi asks macOS for no permissions (its hotkey is a plain global shortcut), so an ad-hoc
# signature that changes every build costs nothing.
#
#   apps/desktop/scripts/build-app.sh [out-dir]   build <out-dir>/rymi.app (default target/app)
#   apps/desktop/scripts/build-app.sh --install    also install it: quit the running rymi, replace
#                                                  /Applications/rymi.app, link `rymi` onto PATH,
#                                                  open it (after Rycast's build-app.sh --install)
#
# Install with --install, not `cp`: copying over an installed rymi.app rewrites its binary in
# place, macOS keeps the old code signature cached for that file, and every later run of it
# (`rymi toggle` included) is killed at launch ("zsh: killed"). A fresh copy (rm, then ditto)
# gets a new file.
#
# Environment:
#   RYMI_BUILD   the build number (default: the commit count of HEAD, as scripts/release.sh tags
#                it); baked into the binary (`rymi --version`) and CFBundleVersion
#   RYMI_SIGN    codesign identity (default "-", ad hoc)
#   RYMI_APPS_DIR  where --install puts the app (default /Applications)
#   RYMI_CLI_DIR   where --install links `rymi` (default: the first writable of /opt/homebrew/bin
#                  and /usr/local/bin on PATH, else ~/.local/bin)
set -euo pipefail

INSTALL=0
OUT=
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    -h|--help) sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) OUT=$arg ;;
  esac
done

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
OUT=${OUT:-$ROOT/target/app}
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

[ "$INSTALL" = 1 ] || exit 0

# Quit the running rymi (rymi has no quit command yet), and wait for its control socket to close
# so the new one doesn't hand its launch to the old one. `rymi status` fails once it's gone.
pkill -x rymi 2>/dev/null || true
for _ in $(seq 1 50); do
  "$BIN" status >/dev/null 2>&1 || break
  sleep 0.1
done

APPS_DIR=${RYMI_APPS_DIR:-/Applications}
DEST="$APPS_DIR/rymi.app"
mkdir -p "$APPS_DIR"
rm -rf "$DEST"
/usr/bin/ditto "$APP" "$DEST"
echo "installed $DEST"

on_path() { case ":$PATH:" in *":$1:"*) return 0 ;; *) return 1 ;; esac; }
CLI_DIR=${RYMI_CLI_DIR:-}
if [ -z "$CLI_DIR" ]; then
  for dir in /opt/homebrew/bin /usr/local/bin; do
    if [ -d "$dir" ] && [ -w "$dir" ] && on_path "$dir"; then CLI_DIR=$dir; break; fi
  done
fi
CLI_DIR=${CLI_DIR:-$HOME/.local/bin}
mkdir -p "$CLI_DIR"
ln -sf "$DEST/Contents/MacOS/rymi" "$CLI_DIR/rymi"
echo "linked $CLI_DIR/rymi -> $DEST/Contents/MacOS/rymi"
on_path "$CLI_DIR" || echo "note: $CLI_DIR isn't on your PATH; add it to use \`rymi\` from a shell" >&2

/usr/bin/open "$DEST"

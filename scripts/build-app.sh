#!/usr/bin/env bash
# Builds `Platelet.app` (an agent app: no Dock icon). Use the release certificate
# when available so macOS recognises the same app across upgrades.
#
#   scripts/build-app.sh [out-dir]   build "<out-dir>/Platelet.app" (default out)
#   scripts/build-app.sh --install   also install it: quit the running one, replace the app in
#                                    /Applications, link `platelet` onto PATH, open it
#
# Install with --install, not `cp`: copying over an installed app rewrites its binary in place,
# macOS keeps the old code signature cached for that file, and kills every later run of it. A
# fresh copy (rm, then ditto) gets a new file.
#
# Environment:
#   PLATELET_BUILD     the build number (default: the commit count of HEAD, as scripts/release.sh tags it)
#   PLATELET_SIGN      local signing identity (default: release certificate if available, else ad hoc)
#   PLATELET_APPS_DIR  where --install puts the app (default /Applications)
#   PLATELET_CLI_DIR   where --install links `platelet` (default: the first writable of
#                      /opt/homebrew/bin and /usr/local/bin on PATH, else ~/.local/bin)
set -euo pipefail
cd "$(dirname "$0")/.."

INSTALL=0
OUT=out
for arg in "$@"; do
  case "$arg" in
    --install) INSTALL=1 ;;
    -h|--help) sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) OUT=$arg ;;
  esac
done
[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }

NAME="Platelet"
ID=app.platelet.Platelet
# Pin the certificate itself: another certificate with the same name loses macOS grants.
SIGNER=0990A28F81EB3A9CA8610E03BF5B3FCBF90767A2
if [ "${PLATELET_RELEASE:-0}" = 1 ]; then
  SIGN=$SIGNER
elif [ -n "${PLATELET_SIGN:-}" ]; then
  SIGN=$PLATELET_SIGN
elif security find-identity -p codesigning | grep -F "$SIGNER" >/dev/null; then
  SIGN=$SIGNER
else
  SIGN=-
fi
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' app/main.blood)
BUILD=${PLATELET_BUILD:-$(git rev-list --count HEAD 2>/dev/null || echo 0)}
COMMIT=$(git rev-parse HEAD 2>/dev/null || true)   # scripts/publish.sh reads it back
APP="$OUT/$NAME.app"

scripts/deps.sh
mkdir -p "$OUT"
blood build app --release -o "$OUT/platelet"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$OUT/platelet" "$APP/Contents/MacOS/platelet"
cp -R assets LICENSE "$APP/Contents/Resources/"

# One Icon Composer source supplies the appearance variants and the older Mac .icns.
# Xcode 26's actool often crashes on macOS 15 (its AssetCatalogAgent goes away), and works when asked
# again, so it gets a few tries.
icons() {
  xcrun actool "packaging/$NAME.icon" --platform macosx --minimum-deployment-target 13.0 \
    --app-icon "$NAME" --standalone-icon-behavior all --compile "$APP/Contents/Resources" \
    --output-partial-info-plist "$OUT/icon.plist" --output-format human-readable-text
}
for try in 1 2 3 4 5 6 7 8; do
  if icons 2>"$OUT/actool.log"; then break; fi
  if [ "$try" = 8 ]; then cat "$OUT/actool.log" >&2; exit 1; fi
  echo "actool failed (try $try of 8); again" >&2
done

# LSUIElement: an agent app: the window comes and goes with the hotkey.
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>CFBundleIdentifier</key><string>$ID</string>
  <key>CFBundleExecutable</key><string>platelet</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>PlateletCommit</key><string>$COMMIT</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
/usr/libexec/PlistBuddy -c "Merge '$OUT/icon.plist'" "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
codesign --force --sign "$SIGN" --identifier "$ID" "$APP"
codesign --verify --strict "$APP"
if [ "${PLATELET_RELEASE:-0}" = 1 ]; then
  codesign --verify --strict -R="identifier \"app.platelet.Platelet\" and certificate leaf = H\"$SIGNER\"" "$APP"
fi
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

[ "$INSTALL" = 1 ] || exit 0

# Quit the running app (not the command lines and MCP servers of the same binary: those have
# arguments), and wait, so that the new one doesn't hand its launch to it.
"$OUT/platelet" quit >/dev/null 2>&1 || true
for _ in $(seq 1 50); do pgrep -f 'MacOS/platelet$' >/dev/null || break; sleep 0.1; done

DEST="${PLATELET_APPS_DIR:-/Applications}/$NAME.app"
mkdir -p "$(dirname "$DEST")"
rm -rf "$DEST"
/usr/bin/ditto "$APP" "$DEST"
echo "installed $DEST"

on_path() { case ":$PATH:" in *":$1:"*) return 0 ;; *) return 1 ;; esac; }
CLI_DIR=${PLATELET_CLI_DIR:-}
if [ -z "$CLI_DIR" ]; then
  for dir in /opt/homebrew/bin /usr/local/bin; do
    if [ -d "$dir" ] && [ -w "$dir" ] && on_path "$dir"; then CLI_DIR=$dir; break; fi
  done
fi
CLI_DIR=${CLI_DIR:-$HOME/.local/bin}
mkdir -p "$CLI_DIR"
ln -sf "$DEST/Contents/MacOS/platelet" "$CLI_DIR/platelet"
echo "linked $CLI_DIR/platelet"
on_path "$CLI_DIR" || echo "note: $CLI_DIR isn't on your PATH; add it to use \`platelet\` from a shell" >&2

/usr/bin/open "$DEST"

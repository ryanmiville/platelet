#!/usr/bin/env bash
# Builds `Platelet.app` (an agent app: no Dock icon). It installs beside the Rust rymi: its own
# bundle id, command (`platelet`), hotkey and data folder. Ad-hoc signed: it asks macOS for no
# permissions, so a signature that changes every build costs nothing.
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
#   PLATELET_SIGN      codesign identity (default "-", ad hoc)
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
    -h|--help) sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) OUT=$arg ;;
  esac
done
[ "$(uname -s)" = Darwin ] || { echo "build-app.sh: builds a macOS app; run it on a Mac" >&2; exit 1; }

NAME="Platelet"
ID=app.platelet.Platelet
SIGN=${PLATELET_SIGN:--}
VERSION=$(sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p' app/main.blood)
BUILD=${PLATELET_BUILD:-$(git rev-list --count HEAD 2>/dev/null || echo 0)}
APP="$OUT/$NAME.app"

scripts/deps.sh
mkdir -p "$OUT"
blood build app --release -o "$OUT/platelet"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$OUT/platelet" "$APP/Contents/MacOS/platelet"
cp -R assets LICENSE "$APP/Contents/Resources/"

# LSUIElement: an agent app, as Rycast is; the window comes and goes with the hotkey.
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
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null
codesign --force --sign "$SIGN" --identifier "$ID" "$APP"
codesign --verify --strict "$APP"
echo "built $APP ($(du -sh "$APP" | cut -f1), signed ${SIGN/#-/ad hoc})"

[ "$INSTALL" = 1 ] || exit 0

# Quit the running app (not the command lines and MCP servers of the same binary: those have
# arguments), and wait, so that the new one doesn't hand its launch to it.
"$OUT/platelet" quit >/dev/null 2>&1 || true
for _ in $(seq 1 50); do pgrep -f 'MacOS/(platelet|rymi-blood)$' >/dev/null || break; sleep 0.1; done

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
# From when it was called Rymi Blood: scripts and agents that say `rymi-blood` get this app.
if [ -L "$CLI_DIR/rymi-blood" ]; then
  ln -sf "$DEST/Contents/MacOS/platelet" "$CLI_DIR/rymi-blood"
  echo "linked $CLI_DIR/rymi-blood, its old name, too"
fi
OLD="$(dirname "$DEST")/Rymi Blood.app"
[ ! -d "$OLD" ] || echo "note: $OLD is this app under its old name; Platelet has its notes, so it can go to the Trash" >&2
on_path "$CLI_DIR" || echo "note: $CLI_DIR isn't on your PATH; add it to use \`platelet\` from a shell" >&2

/usr/bin/open "$DEST"

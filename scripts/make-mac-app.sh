#!/bin/bash
# Builds "Lamma Faraway.app" (with its icon) and a .dmg to install it from.
#
#   scripts/make-mac-app.sh           for sharing: libmpv is packed inside the app
#   scripts/make-mac-app.sh --local   for this Mac only: uses Homebrew's mpv, quicker
#
# Needs: brew install mpv rust   (and, for sharing: brew install dylibbundler)
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
APP="dist/Lamma Faraway.app"
cargo build --release

rm -rf dist
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/lamma "$APP/Contents/MacOS/lamma"
cp design/assets/icon/lamma.icns "$APP/Contents/Resources/lamma.icns"
cp LICENSE THIRD-PARTY.md "$APP/Contents/Resources/"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Lamma Faraway</string>
  <key>CFBundleDisplayName</key><string>Lamma Faraway</string>
  <key>CFBundleIdentifier</key><string>com.lamma.faraway</string>
  <key>CFBundleExecutable</key><string>lamma</string>
  <key>CFBundleIconFile</key><string>lamma</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET:-12.0}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>NSLocalNetworkUsageDescription</key><string>Lamma connects you to the friends in your room.</string>
</dict>
</plist>
PLIST

if [ "${1:-}" != "--local" ]; then
  if ! command -v dylibbundler >/dev/null; then
    echo "For an app you can share, first run: brew install dylibbundler"
    echo "(or run this script with --local for an app that works on this Mac only)"
    exit 1
  fi
  # Copy libmpv and everything it needs into the app, so friends need nothing installed.
  dylibbundler -od -b -x "$APP/Contents/MacOS/lamma" -d "$APP/Contents/Frameworks/" -p @executable_path/../Frameworks/ >/dev/null
  # dylibbundler writes its folder once for every one a library already had, and since macOS 15 an
  # app with the same folder twice does not open at all. Leave it once in each file.
  for file in "$APP/Contents/MacOS/lamma" "$APP"/Contents/Frameworks/*.dylib; do
    otool -l "$file" | awk '$1=="path" && p=="LC_RPATH"{print $2} $1=="cmd"{p=$2}' | sort | uniq -d | while IFS= read -r path; do
      while [ "$(otool -l "$file" | grep -cF "path $path (offset")" -gt 1 ]; do
        install_name_tool -delete_rpath "$path" "$file" 2>/dev/null
      done
      otool -l "$file" | grep -qF "path $path (offset" || install_name_tool -add_rpath "$path" "$file" 2>/dev/null
    done
  done
fi
# Signed "ad hoc": not an Apple developer signature, but macOS needs one to run it at all.
codesign --force --deep --sign - "$APP"

# The window it opens is laid out by dmgbuild, without Finder, so this works on GitHub's Mac too.
TOOLS=target/dmgbuild
[ -x "$TOOLS/bin/dmgbuild" ] || { python3 -m venv "$TOOLS" && "$TOOLS/bin/pip" install --quiet "dmgbuild==1.6.7"; }
"$TOOLS/bin/dmgbuild" -s packaging/installer/dmg-settings.py -D app="$APP" "Lamma Faraway" "dist/Lamma-Faraway-$VERSION-mac-$(uname -m).dmg" >/dev/null
echo "Made: $APP"
ls dist/*.dmg

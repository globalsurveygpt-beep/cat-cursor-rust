#!/bin/bash
# Builds one "Cat Cursor.app" for Apple Silicon and Intel, and zips it into dist/.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="dist/Cat Cursor.app"
rm -rf dist; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

for arch in aarch64 x86_64; do cargo build --release --locked -p cat-cursor --target $arch-apple-darwin; done
lipo -create target/{aarch64,x86_64}-apple-darwin/release/cat-cursor -output "$APP/Contents/MacOS/CatCursor"

# Every size of the icon that macOS asks for, out of the large one.
ICONS=$(mktemp -d)/Cat.iconset; mkdir "$ICONS"
for s in 16 32 128 256 512; do
  sips -z $s $s packaging/icon.png --out "$ICONS/icon_${s}x$s.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) packaging/icon.png --out "$ICONS/icon_${s}x$s@2x.png" >/dev/null
done
iconutil -c icns -o "$APP/Contents/Resources/Cat.icns" "$ICONS"
LANGUAGES=$(for f in Languages/*.json; do echo -n "<string>$(basename "$f" .json)</string>"; done)

# The identifier is the old app's, so its settings can be found again.
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Cat Cursor</string>
    <key>CFBundleDisplayName</key><string>Cat Cursor</string>
    <key>CFBundleIdentifier</key><string>local.catcursor</string>
    <key>CFBundleExecutable</key><string>CatCursor</string>
    <key>CFBundleIconFile</key><string>Cat</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleLocalizations</key><array>$LANGUAGES</array>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist"
codesign --force --sign - -r='designated => identifier "local.catcursor"' "$APP"
codesign --verify --strict "$APP"
lipo "$APP/Contents/MacOS/CatCursor" -verify_arch arm64 x86_64
ditto -c -k --keepParent "$APP" dist/Cat-Cursor.zip

#!/bin/sh
# Builds the Rust core, regenerates the Swift bindings, assembles Xat.app and installs it in ~/Applications.
#   ./macos/build.sh --no-install    # only build macos/build/Xat.app
set -e
cd "$(dirname "$0")/.."
# Cargo.toml has the only version number of the project; the Windows app reads it too.
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --lib
cargo run -q --release --bin uniffi-bindgen -- generate --library target/release/libxat_core.a --language swift --out-dir target/uniffi
mkdir -p macos/Sources/Xat/Generated macos/Sources/xat_coreFFI
cp target/uniffi/xat_core.swift macos/Sources/Xat/Generated/
cp target/uniffi/xat_coreFFI.h macos/Sources/xat_coreFFI/
cp target/uniffi/xat_coreFFI.modulemap macos/Sources/xat_coreFFI/module.modulemap

# target/release also has libxat_core.dylib (the crate is a cdylib for Windows), and the linker prefers it.
# With only the .a in this folder, the core goes inside the app.
mkdir -p target/macos
cp target/release/libxat_core.a target/macos/

cd macos
# SwiftPM does not see changes in the .a, so remove the old binary to link again.
rm -f "$(swift build -c release --show-bin-path)/Xat"
swift build -c release
APP=build/Xat.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$(swift build -c release --show-bin-path)/Xat" "$APP/Contents/MacOS/Xat"
# ditto keeps the symlinks of the framework, which its signature needs.
ditto "$(swift build -c release --show-bin-path)/Sparkle.framework" "$APP/Contents/Frameworks/Sparkle.framework"
# The selected chat uses the app accent color (NSAccentColorName below), not SwiftUI's .tint.
# actool can lose the current directory, so it needs absolute paths. It prints its errors to stdout.
if ! ACTOOL_LOG=$(xcrun actool "$PWD/Assets.xcassets" "$PWD/AppIcon.icon" --app-icon AppIcon --compile "$PWD/$APP/Contents/Resources" --platform macosx \
  --minimum-deployment-target 26.0 --accent-color AccentColor \
  --output-partial-info-plist "$PWD/.build/assets-info.plist" 2>&1); then
  echo "$ACTOOL_LOG" >&2
  exit 1
fi
# Updates need the public half of the signing key. Without it, the app is built without them.
UPDATE_KEYS=""
if [ -s sparkle-public-key.txt ]; then
  UPDATE_KEYS="  <key>SUPublicEDKey</key><string>$(cat sparkle-public-key.txt)</string>
  <key>SUFeedURL</key><string>https://github.com/markdomkan/xat/releases/latest/download/appcast.xml</string>
  <key>SUEnableAutomaticChecks</key><true/>"
fi
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Xat</string>
  <key>CFBundleDisplayName</key><string>Xat</string>
  <key>CFBundleIdentifier</key><string>local.xat.mac</string>
  <key>CFBundleExecutable</key><string>Xat</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
$UPDATE_KEYS
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAccentColorName</key><string>AccentColor</string>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSMicrophoneUsageDescription</key><string>Xat needs the microphone to record voice notes.</string>
</dict></plist>
PLIST
# A stable signing identity keeps macOS permissions (microphone, folders) across rebuilds;
# ad-hoc signatures change with every build, so macOS treats each build as a new app.
IDENTITY="Xat Local Signing"
if ! security find-identity -v -p codesigning | grep -q "$IDENTITY"; then
  IDENTITY=-
fi
# From the inside out: each signature covers the ones inside it.
SPARKLE="$APP/Contents/Frameworks/Sparkle.framework"
for ITEM in "$SPARKLE/Versions/B/XPCServices/Installer.xpc" "$SPARKLE/Versions/B/XPCServices/Downloader.xpc" \
  "$SPARKLE/Versions/B/Autoupdate" "$SPARKLE/Versions/B/Updater.app" "$SPARKLE" "$APP"; do
  codesign --force --sign "$IDENTITY" "$ITEM"
done
echo "Built macos/$APP"

[ "$1" = "--no-install" ] && exit 0

# Run it from ~/Applications: an app living inside ~/Documents makes macOS ask for
# Documents access every time it reads its own bundle.
INSTALL="$HOME/Applications/Xat.app"
mkdir -p "$HOME/Applications"
rm -rf "$INSTALL"
ditto "$APP" "$INSTALL"
echo "Installed $INSTALL"

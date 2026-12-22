#!/bin/sh
# Builds the Rust core, regenerates the Swift bindings and assembles Xat.app.
set -e
cd "$(dirname "$0")/.."
# The C code inside the core must target the same macOS as the app, not the one of this Mac.
export MACOSX_DEPLOYMENT_TARGET=26.0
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
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$(swift build -c release --show-bin-path)/Xat" "$APP/Contents/MacOS/Xat"
# The selected chat uses the app accent color (NSAccentColorName below), not SwiftUI's .tint.
# actool can lose the current directory, so it needs absolute paths. It prints its errors to stdout.
if ! ACTOOL_LOG=$(xcrun actool "$PWD/Assets.xcassets" "$PWD/AppIcon.icon" --app-icon AppIcon --compile "$PWD/$APP/Contents/Resources" --platform macosx \
  --minimum-deployment-target 26.0 --accent-color AccentColor \
  --output-partial-info-plist "$PWD/.build/assets-info.plist" 2>&1); then
  echo "$ACTOOL_LOG" >&2
  exit 1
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
  <key>CFBundleShortVersionString</key><string>0.3.0</string>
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
if security find-identity -v -p codesigning | grep -q "$IDENTITY"; then
  codesign --force --sign "$IDENTITY" "$APP"
else
  codesign --force --sign - "$APP" 2>/dev/null || true
fi
echo "Built macos/$APP"

# Run it from ~/Applications: an app living inside ~/Documents makes macOS ask for
# Documents access every time it reads its own bundle.
INSTALL="$HOME/Applications/Xat.app"
mkdir -p "$HOME/Applications"
rm -rf "$INSTALL"
ditto "$APP" "$INSTALL"
echo "Installed $INSTALL"

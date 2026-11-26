#!/bin/sh
# Builds the Rust core, regenerates the Swift bindings and assembles WaChat.app.
set -e
cd "$(dirname "$0")/.."
cargo build --release --lib
cargo run -q --release --bin uniffi-bindgen -- generate --library target/release/libwachat_core.a --language swift --out-dir target/uniffi
mkdir -p macos/Sources/WaChat/Generated macos/Sources/wachat_coreFFI
cp target/uniffi/wachat_core.swift macos/Sources/WaChat/Generated/
cp target/uniffi/wachat_coreFFI.h macos/Sources/wachat_coreFFI/
cp target/uniffi/wachat_coreFFI.modulemap macos/Sources/wachat_coreFFI/module.modulemap

cd macos
swift build -c release
APP=build/WaChat.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "$(swift build -c release --show-bin-path)/WaChat" "$APP/Contents/MacOS/WaChat"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>WaChat</string>
  <key>CFBundleDisplayName</key><string>WaChat</string>
  <key>CFBundleIdentifier</key><string>local.wachat.mac</string>
  <key>CFBundleExecutable</key><string>WaChat</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.3.0</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSMicrophoneUsageDescription</key><string>WaChat needs the microphone to record voice notes.</string>
</dict></plist>
PLIST
# A stable signing identity keeps macOS permissions (microphone, folders) across rebuilds;
# ad-hoc signatures change with every build, so macOS treats each build as a new app.
IDENTITY="WaChat Local Signing"
if security find-identity -v -p codesigning | grep -q "$IDENTITY"; then
  codesign --force --sign "$IDENTITY" "$APP"
else
  codesign --force --sign - "$APP" 2>/dev/null || true
fi
echo "Built macos/$APP"

# Run it from ~/Applications: an app living inside ~/Documents makes macOS ask for
# Documents access every time it reads its own bundle.
INSTALL="$HOME/Applications/WaChat.app"
mkdir -p "$HOME/Applications"
rm -rf "$INSTALL"
ditto "$APP" "$INSTALL"
echo "Installed $INSTALL"

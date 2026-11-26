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
codesign --force --sign - "$APP" 2>/dev/null || true
echo "Built macos/$APP"

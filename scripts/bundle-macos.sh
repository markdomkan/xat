#!/bin/sh
# Builds WaChat.app so macOS shows a proper microphone permission prompt for voice notes.
set -e
cd "$(dirname "$0")/.."
cargo build --release
APP=target/WaChat.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp target/release/wachat "$APP/Contents/MacOS/WaChat"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>WaChat</string>
  <key>CFBundleDisplayName</key><string>WaChat</string>
  <key>CFBundleIdentifier</key><string>local.wachat</string>
  <key>CFBundleExecutable</key><string>WaChat</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.2.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>WaChat needs the microphone to record voice notes.</string>
</dict></plist>
PLIST
codesign --force --sign - "$APP" 2>/dev/null || true
echo "Built $APP"

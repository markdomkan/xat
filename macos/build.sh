#!/bin/sh
# Builds the Rust core, regenerates the Swift bindings, assembles Xat.app and installs it.
# With --no-install it only leaves the app in macos/build.
set -e
cd "$(dirname "$0")/.."
# Cargo.toml has the only version number of the project; the Windows app reads it too.
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
./macos/build-core.sh

cd macos
# SwiftPM does not see changes in the .a, so remove the old binary to link again.
rm -f "$(swift build -c release --show-bin-path)/Xat"
swift build -c release
APP=build/Xat.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$(swift build -c release --show-bin-path)/Xat" "$APP/Contents/MacOS/Xat"
# The debug symbols hold the full path of every object file on this machine.
strip -S "$APP/Contents/MacOS/Xat"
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
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>es</string><string>ca</string></array>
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
# The permission that macOS asks for is the only text that does not come from src/texts.rs.
microphone() {
  mkdir -p "$APP/Contents/Resources/$1.lproj"
  printf '"NSMicrophoneUsageDescription" = "%s";\n' "$2" >"$APP/Contents/Resources/$1.lproj/InfoPlist.strings"
}
microphone en "Xat needs the microphone to record voice notes."
microphone es "Xat necesita el micrófono para grabar notas de voz."
microphone ca "Xat necessita el micròfon per gravar notes de veu."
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
# The app goes to other people: it must not say who built it, or where.
if LC_ALL=C grep -raqF -e "$HOME/" -e "$(dirname "$PWD")/" "$APP"; then
  echo "error: $APP contains paths of this machine:" >&2
  LC_ALL=C grep -raohE "($HOME|$(dirname "$PWD"))/[[:alnum:]_./+-]*" "$APP" | sort -u | head -20 >&2
  exit 1
fi
echo "Built macos/$APP"

[ "$1" = "--no-install" ] && exit 0

# Run it from ~/Applications: an app living inside ~/Documents makes macOS ask for
# Documents access every time it reads its own bundle.
INSTALL="$HOME/Applications/Xat.app"
mkdir -p "$HOME/Applications"
rm -rf "$INSTALL"
ditto "$APP" "$INSTALL"
echo "Installed $INSTALL"

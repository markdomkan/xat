#!/bin/sh
# Makes the zip and the appcast that Sparkle reads, from macos/build/Xat.app, in dist/macos.
# SPARKLE_PRIVATE_KEY holds the private key, as exported by Sparkle's generate_keys -x.
# With --no-appcast it only makes the zip, and needs no key.
set -e
cd "$(dirname "$0")/.."
[ "$1" = "--no-appcast" ] || : "${SPARKLE_PRIVATE_KEY:?is not set}"
VERSION=$(/usr/libexec/PlistBuddy -c "Print CFBundleVersion" macos/build/Xat.app/Contents/Info.plist)
OUT=dist/macos
rm -rf "$OUT"
mkdir -p "$OUT"
ditto -c -k --sequesterRsrc --keepParent macos/build/Xat.app "$OUT/Xat-macOS.zip"
[ "$1" = "--no-appcast" ] && exit 0
printf '%s' "$SPARKLE_PRIVATE_KEY" | macos/.build/artifacts/sparkle/Sparkle/bin/generate_appcast --ed-key-file - \
  --download-url-prefix "https://github.com/markdomkan/xat/releases/download/v$VERSION/" "$OUT"
# generate_appcast only warns when it cannot sign.
grep -q 'sparkle:edSignature' "$OUT/appcast.xml"

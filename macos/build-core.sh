#!/bin/sh
# Builds the Rust core and regenerates the Swift bindings: what `swift build` and `swift test` need.
# With --debug it compiles much faster, but the core is slow: only for the tests.
set -e
PROFILE=release
DIR=release
if [ "$1" = "--debug" ]; then
  PROFILE=dev
  DIR=debug
fi
cd "$(dirname "$0")/.."
# The C code inside the core must target the same macOS as the app, not the one of this Mac.
export MACOSX_DEPLOYMENT_TARGET=26.0
# Rust keeps the path of each source file for its error messages. Without this, the app would show the
# user name of whoever builds it. 037 is the separator that cargo expects, so paths can have spaces.
CARGO_ENCODED_RUSTFLAGS=$(printf -- '--remap-path-prefix=%s=/home\037--remap-path-prefix=%s=/xat' "$HOME" "$PWD")
export CARGO_ENCODED_RUSTFLAGS
cargo build --profile "$PROFILE" --lib
cargo run -q --profile "$PROFILE" --bin uniffi-bindgen -- generate --library "target/$DIR/libxat_core.a" --language swift --out-dir target/uniffi
mkdir -p macos/Sources/XatCore macos/Sources/xat_coreFFI
cp target/uniffi/xat_core.swift macos/Sources/XatCore/
cp target/uniffi/xat_coreFFI.h macos/Sources/xat_coreFFI/
cp target/uniffi/xat_coreFFI.modulemap macos/Sources/xat_coreFFI/module.modulemap

# target also has libxat_core.dylib (the crate is a cdylib for Windows), and the linker prefers it.
# With only the .a in this folder, the core goes inside the app.
mkdir -p target/macos
cp "target/$DIR/libxat_core.a" target/macos/

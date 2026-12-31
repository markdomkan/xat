#!/usr/bin/env bash
# Runs the format, lint and tests that a change needs, and no others, and then builds the complete apps it
# reaches. The GitHub checks use it too, to know which tests they run.
#   scripts/check.sh               what changed since this branch left main, committed or not
#   scripts/check.sh --all         everything
#   scripts/check.sh --list        only say what would run
#   scripts/check.sh --base <ref>  compare with another commit
# Swift needs a Mac. C# runs here with .NET and PowerShell, or else in the Windows VM, which also builds the
# app for Windows.
set -euo pipefail
cd "$(dirname "$0")/.."

base=origin/main all=false list=false
while [ $# -gt 0 ]; do
  case $1 in
    --all) all=true ;;
    --list) list=true ;;
    --base) base=$2; shift ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

# rust: the whole core. conventions: only the ones that read the code of every language (docs/code-style.md).
# swift and csharp: each app. server: the server of our own chat.
rust=false conventions=false swift=false csharp=false server=false
everything() { rust=true conventions=true swift=true csharp=true server=true; }

# Did what the apps can see of this file change?
interface_changed() {
  local before after
  before=$(git show "$from:$1" 2>/dev/null | awk -f scripts/interface.awk)
  after=$([ ! -f "$1" ] || awk -f scripts/interface.awk "$1")
  [ "$before" != "$after" ]
}

if $all || ! from=$(git merge-base "$base" HEAD 2>/dev/null); then
  everything
else
  while IFS= read -r file; do
    case $file in
      # The apps test against a fake core: they only depend on what the core shows them.
      src/ffi.rs | src/ffi/*.rs | src/texts.rs)
        rust=true conventions=true
        if interface_changed "$file"; then everything; fi
        ;;
      # A new dependency or build setting can break the build of either app.
      Cargo.toml | Cargo.lock | clippy.toml | .cargo/* | src/lib.rs | uniffi.toml | uniffi-bindgen.rs) everything ;;
      scripts/check.sh | scripts/interface.awk | scripts/complexity* | .github/workflows/checks.yml) everything ;;
      src/* | tests/*)
        rust=true conventions=true
        # Code only for Windows, which the Mac does not compile.
        if grep -qs 'cfg.*windows' "$file"; then csharp=true; fi
        ;;
      macos/* | .swift-format) swift=true conventions=true ;;
      windows/* | .editorconfig) csharp=true conventions=true ;;
      server/*) server=true conventions=true ;;
    esac
  done < <(git diff --name-only --no-renames "$from" && git ls-files --others --exclude-standard)
fi

if $list; then
  printf 'rust=%s\nconventions=%s\nswift=%s\ncsharp=%s\nserver=%s\n' \
    $rust $conventions $swift $csharp $server
  exit
fi

run() {
  echo "== $*"
  "$@"
}
skipped=()
vm_is_on() { ssh -o BatchMode=yes -o ConnectTimeout=5 "${XAT_VM:-xat-vm}" exit 2>/dev/null; }

if $conventions; then
  run ./scripts/complexity.sh
fi

if $rust; then
  run cargo fmt --check
  run cargo clippy --locked --all-targets -- -D warnings
  run cargo test --locked
elif $conventions; then
  run cargo test --locked --test conventions
fi

if $swift; then
  if [ "$(uname)" = Darwin ]; then
    run swift format lint --strict --recursive macos/Sources/Xat macos/Tests macos/Package.swift
    run ./macos/build-core.sh --debug
    (cd macos && run swift test)
  else
    skipped+=("Swift (run it on a Mac)")
  fi
fi

if $csharp; then
  if command -v dotnet >/dev/null && command -v pwsh >/dev/null; then
    run dotnet format whitespace windows --folder --verify-no-changes
    run cargo build --locked --lib
    library=target/debug/libxat_core.so
    [ "$(uname)" != Darwin ] || library=target/debug/libxat_core.dylib
    run pwsh ./windows/bindings.ps1 -Library "$library"
    run dotnet test windows/Xat.Tests
  elif vm_is_on; then
    run ./scripts/vm-test.sh
  else
    skipped+=("C# (needs .NET and PowerShell, or the Windows VM)")
  fi
fi

if $server; then
  if command -v bun >/dev/null; then
    (cd server && run bun install --frozen-lockfile && run bun run check)
  else
    skipped+=("The server (needs Bun)")
  fi
fi

# The complete apps: the tests link the core in another way, and do not compile the Windows window. A change
# inside the core is only built for macOS, which is faster: the Windows app does not see it.
if $rust || $swift; then
  if [ "$(uname)" = Darwin ]; then
    run ./macos/build.sh --no-install
  else
    skipped+=("The app for macOS (build it on a Mac)")
  fi
fi

if $csharp; then
  if vm_is_on; then
    run ./scripts/vm-build.sh -Arch x64 -Jobs 0
  else
    skipped+=("The app for Windows (needs the Windows VM)")
  fi
fi

if [ ${#skipped[@]} -gt 0 ]; then
  printf 'NOT RUN: %s\n' "${skipped[@]}" >&2
  exit 1
fi
if ! $rust && ! $conventions && ! $swift && ! $csharp && ! $server; then
  echo "Nothing to check for this change."
fi

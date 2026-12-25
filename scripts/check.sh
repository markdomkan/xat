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

# rust: the whole core. texts: only the test that reads the views. swift and csharp: each app.
rust=false texts=false swift=false csharp=false
everything() { rust=true swift=true csharp=true; }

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
      src/ffi.rs | src/texts.rs)
        rust=true
        if interface_changed "$file"; then everything; fi
        ;;
      # A new dependency or build setting can break the build of either app.
      Cargo.toml | Cargo.lock | .cargo/* | src/lib.rs | uniffi.toml | uniffi-bindgen.rs) everything ;;
      scripts/check.sh | scripts/interface.awk | .github/workflows/checks.yml) everything ;;
      src/* | tests/*)
        rust=true
        # Code only for Windows, which the Mac does not compile.
        if grep -qs 'cfg.*windows' "$file"; then csharp=true; fi
        ;;
      macos/Sources/Xat/*) swift=true texts=true ;;
      macos/* | .swift-format) swift=true ;;
      windows/Xat/*) csharp=true texts=true ;;
      windows/* | .editorconfig) csharp=true ;;
    esac
  done < <(git diff --name-only --no-renames "$from" && git ls-files --others --exclude-standard)
fi

if $list; then
  printf 'rust=%s\ntexts=%s\nswift=%s\ncsharp=%s\n' $rust $texts $swift $csharp
  exit
fi

run() {
  echo "== $*"
  "$@"
}
skipped=()
vm_is_on() { ssh -o BatchMode=yes -o ConnectTimeout=5 "${XAT_VM:-xat-vm}" exit 2>/dev/null; }

if $rust; then
  run cargo fmt --check
  run cargo clippy --locked --all-targets -- -D warnings
  run cargo test --locked
elif $texts; then
  run cargo test --locked --test ui_texts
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
if ! $rust && ! $texts && ! $swift && ! $csharp; then
  echo "Nothing to check for this change."
fi

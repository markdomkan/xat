#!/usr/bin/env bash
# Sync the repo to the Windows VM and run the C# format check and tests there.
set -euo pipefail
"$(dirname "$0")/sync-vm.sh"
# One cargo job and no debug symbols: the VM has little memory and disk.
ssh "${XAT_VM:-xat-vm}" '$env:Path = [Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [Environment]::GetEnvironmentVariable("Path","User")
$env:CARGO_PROFILE_DEV_DEBUG = "0"
Set-Location C:\src\xat
function Check { if ($LASTEXITCODE) { exit $LASTEXITCODE } }
dotnet format whitespace windows --folder --verify-no-changes; Check
cargo build --locked --lib --no-default-features -j 2; Check
powershell -NoProfile -ExecutionPolicy Bypass -File windows\bindings.ps1 -Library target\debug\xat_core.dll; Check
dotnet test windows\Xat.Tests; Check'

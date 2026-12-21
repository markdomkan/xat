#!/usr/bin/env bash
# Sync the repo to the Windows VM and build there. Extra args go to windows/build.ps1 (e.g. -Arch x64 -Installer).
set -euo pipefail
"$(dirname "$0")/sync-vm.sh"
ssh "${XAT_VM:-xat-vm}" "\$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User'); Stop-Process -Name Xat -Force -ErrorAction SilentlyContinue; Set-Location C:\\src\\xat; powershell -NoProfile -ExecutionPolicy Bypass -File windows\\build.ps1 $* 2>&1 | ForEach-Object { \"\$_\" }; exit \$LASTEXITCODE"

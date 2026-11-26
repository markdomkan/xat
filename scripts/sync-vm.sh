#!/usr/bin/env bash
# Copy the working tree (tracked + new, non-ignored files) to the Windows VM at C:\src\wachat.
set -euo pipefail
cd "$(dirname "$0")/.."
TAR=$(mktemp -t wachat-sync).tar
git ls-files -co --exclude-standard -z | COPYFILE_DISABLE=1 tar --null -T - -cf "$TAR"
scp -q "$TAR" wachat-vm:wachat-sync.tar
ssh wachat-vm 'New-Item -ItemType Directory -Force C:\src\wachat | Out-Null; tar -xf $HOME\wachat-sync.tar -C C:\src\wachat; Remove-Item $HOME\wachat-sync.tar'
rm -f "$TAR"
echo "synced to wachat-vm:C:\\src\\wachat"

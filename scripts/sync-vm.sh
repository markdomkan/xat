#!/usr/bin/env bash
# Copy the working tree (tracked + new, non-ignored files) to the Windows VM at C:\src\xat.
# The VM is reached over ssh as "xat-vm"; set XAT_VM to use another ssh host.
set -euo pipefail
cd "$(dirname "$0")/.."
VM=${XAT_VM:-xat-vm}
TAR=$(mktemp -t xat-sync).tar
git ls-files -co --exclude-standard -z | COPYFILE_DISABLE=1 tar --null -T - -cf "$TAR"
scp -q "$TAR" "$VM":xat-sync.tar
# The build would still find the files that this copy no longer has, so the ones of the last sync go.
ssh "$VM" 'New-Item -ItemType Directory -Force C:\src\xat\target | Out-Null
Set-Location C:\src\xat
$files = tar -tf $HOME\xat-sync.tar
if (Test-Path target\synced.txt) { Get-Content target\synced.txt | Where-Object { $_ -notin $files } | Remove-Item -ErrorAction SilentlyContinue }
tar -xf $HOME\xat-sync.tar
$files | Set-Content target\synced.txt
Remove-Item $HOME\xat-sync.tar'
rm -f "$TAR"
echo "synced to $VM:C:\\src\\xat"

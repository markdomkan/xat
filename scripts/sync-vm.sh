#!/usr/bin/env bash
# Copy the working tree (tracked + new, non-ignored files) to the Windows VM at C:\src\xat.
# The VM is reached over ssh as "xat-vm"; set XAT_VM to use another ssh host.
set -euo pipefail
cd "$(dirname "$0")/.."
VM=${XAT_VM:-xat-vm}
TAR=$(mktemp -t xat-sync).tar
git ls-files -co --exclude-standard -z | COPYFILE_DISABLE=1 tar --null -T - -cf "$TAR"
scp -q "$TAR" "$VM":xat-sync.tar
ssh "$VM" 'New-Item -ItemType Directory -Force C:\src\xat | Out-Null; tar -xf $HOME\xat-sync.tar -C C:\src\xat; Remove-Item $HOME\xat-sync.tar'
rm -f "$TAR"
echo "synced to $VM:C:\\src\\xat"

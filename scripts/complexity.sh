#!/usr/bin/env bash
# Runs scripts/complexity.py and its tests, with the version of lizard that they need.
set -euo pipefail
cd "$(dirname "$0")/.."
version=1.26.2
venv=target/lizard-$version
if ! "$venv/bin/python" -c 'import lizard' 2>/dev/null; then
  python3 -m venv --clear "$venv"
  "$venv/bin/pip" install --quiet --disable-pip-version-check "lizard==$version"
fi
"$venv/bin/python" -B scripts/complexity_test.py --quiet
"$venv/bin/python" -B scripts/complexity.py "$@"

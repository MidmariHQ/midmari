#!/bin/sh
# Prints what a version brings, from docs/whats-new.md: scripts/whats-new.sh 0.1.0
# Without a version, it prints the newest one.
set -eu
cd "$(dirname "$0")/.."
text=$(awk -v version="${1:-}" '
    /^## / { if (found) exit; found = version == "" || $2 == version; next }
    found
' docs/whats-new.md)
if [ -z "$text" ]; then
    echo "docs/whats-new.md says nothing about ${1:-a version}" >&2
    exit 1
fi
echo "$text"

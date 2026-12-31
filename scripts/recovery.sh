#!/bin/sh
# Kills the app in the middle of a session, starts it again, and checks that the session comes back paused.
# Build first: cargo build --example probe
# Usage: scripts/recovery.sh [program]
cd "$(dirname "$0")/.." || exit 1
app=${1:-target/debug/examples/probe}
data=$(mktemp -d)
"$app" --data "$data" --at 2,100 >/dev/null & pid=$!
sleep 5
kill -9 $pid
wait $pid 2>/dev/null
found=$("$app" --data "$data" --after 2000 --picture /dev/null)
rm -r "$data"
echo "$found"
case $found in
"Paused, step 2, "*) ;;
*) echo "The session did not come back." >&2; exit 1 ;;
esac

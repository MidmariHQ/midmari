#!/bin/sh
# Builds and starts the alert test for macOS. It has no window, and it writes its results to a file.
# Usage: scripts/alerts.sh [seconds,seconds,...] [file]
set -e
cd "$(dirname "$0")/.."
times=${1:-20,60,180}
out=${2:-$PWD/target/alerts.txt}
(cd crates/app && cargo bundle --release --example alerts --format osx)
app="target/release/examples/bundle/osx/Midmari alert test.app"
[ -d "$app" ] || app="target/release/bundle/osx/Midmari alert test.app"
codesign --force --sign - "$app"
# -g keeps it in the background, because macOS shows no banner for the app in front.
open -g -n "$app" --args "$out" "$times"
echo "The results are in $out"

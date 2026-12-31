#!/bin/sh
# For Linux: starts the app a few times and saves a picture of each window. It fails when a window does not open.
# Usage: scripts/pictures.sh folder
set -e
out=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "$0")/.."
cargo build --locked --example probe
picture() {
    name=$1; shift
    timeout 60 target/debug/examples/probe "$@" --after 4000 --picture "$out/$name.ppm"
    # A picture with one color means that nothing was drawn.
    colors=$(tail -c +16 "$out/$name.ppm" | od -An -v -tx1 -w3 | sort -u | wc -l)
    echo "$name: $colors colors"
    [ "$colors" -gt 100 ]
    gzip -f "$out/$name.ppm"
}
picture timer --routine Pomodoro --at 0,900 --scene-name routine
picture walk --routine "Work and walk" --at 1,300 --walked 200,100 --scene-name routine --size 1080,680 --theme light
picture settings --screen settings

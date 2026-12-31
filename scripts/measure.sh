#!/bin/sh
# Measures the CPU time and the memory of the windows, a few cases at a time.
# Build first: cargo build --release --example probe
# Usage: scripts/measure.sh [seconds] [program]
cd "$(dirname "$0")/.." || exit 1
secs=${1:-15}
app=${2:-target/release/examples/probe}
cpu() { ps -o time= -p "$1" | awk -F: '{ t = 0; for (i = 1; i <= NF; i++) t = t * 60 + $i; print t }'; }
measure() {
    name=$1; shift
    "$app" "$@" & pid=$!
    sleep 4
    from=$(cpu $pid); sleep "$secs"; to=$(cpu $pid)
    mb=$(ps -o rss= -p $pid | awk '{ print int($1 / 1024) }')
    kill $pid; wait $pid 2>/dev/null
    awk -v n="$name" -v a="$from" -v b="$to" -v s="$secs" -v m="$mb" \
        'BEGIN { printf "%-34s %6.2f%% of one core %5d MB\n", n, (b - a) / s * 100, m }'
}
measure "training, narrow" --at 2,100 --place 0,40 &
measure "training, reduced motion" --at 2,100 --motion less --place 430,40 &
measure "training, hidden" --at 2,100 --hidden yes --place 1290,40 &
wait
measure "pomodoro, wide" --routine Pomodoro --at 0,1000 --size 1080,680 --place 0,40 &
measure "training, mini window" --at 2,100 --size 300,104 --place 1090,40 &
measure "paused" --at 2,100 --state paused --place 1290,160 &
wait
measure "rainy room, narrow" --routine "Work and walk" --at 0,900 --scene-name rain --place 0,40 &
measure "walk with the lap track, narrow" --routine "Interval walk" --at 0,110 --place 430,40 &
wait
measure "snowy blossoms, narrow" --routine "Work and walk" --at 0,900 --scene-name snow --place 0,40 &
measure "snowy blossoms, wide" --routine "Work and walk" --at 0,900 --scene-name snow --size 1080,680 --place 430,40 &
wait
measure "autumn forest, narrow" --routine "Work and walk" --at 0,900 --scene-name autumn --place 0,40 &
measure "autumn forest, wide" --routine "Work and walk" --at 0,900 --scene-name autumn --size 1080,680 --place 430,40 &
wait
measure "lantern night, narrow" --routine "Work and walk" --at 0,900 --scene-name lanterns --place 0,40 &
measure "lantern night, wide" --routine "Work and walk" --at 0,900 --scene-name lanterns --size 1080,680 --place 430,40 &
wait
measure "desert stars, narrow" --routine "Work and walk" --at 0,900 --scene-name desert --place 0,40 &
measure "desert stars, wide" --routine "Work and walk" --at 0,900 --scene-name desert --size 1080,680 --place 430,40 &
wait
measure "night train, narrow" --routine "Work and walk" --at 0,900 --scene-name train --place 0,40 &
measure "night train, wide" --routine "Work and walk" --at 0,900 --scene-name train --size 1080,680 --place 430,40 &
wait
measure "under the sea, narrow" --routine "Work and walk" --at 0,900 --scene-name sea --place 0,40 &
measure "under the sea, wide" --routine "Work and walk" --at 0,900 --scene-name sea --size 1080,680 --place 430,40 &
wait
measure "northern lights, narrow" --routine "Work and walk" --at 0,900 --scene-name north --place 0,40 &
measure "northern lights, wide" --routine "Work and walk" --at 0,900 --scene-name north --size 1080,680 --place 430,40 &
wait
measure "night train with snow, wide" --routine "Work and walk" --at 0,900 --scene-name train --change 5 --moves 3 --size 1080,680 --place 0,40 &
measure "northern lights with rain, wide" --routine "Work and walk" --at 0,900 --scene-name north --change 7 --moves 1 --size 1080,680 --place 430,40 &
wait
measure "ramadan night, narrow" --routine "Work and walk" --at 0,900 --scene-name ramadan --place 0,40 &
measure "ramadan night, wide" --routine "Work and walk" --at 0,900 --scene-name ramadan --size 1080,680 --place 430,40 &
wait
measure "page of a scene" --screen settings --book 5 --change 5 --moves 3 --state ready --place 0,40 &
wait
measure "rainy room, wide" --routine "Work and walk" --at 0,900 --scene-name rain --size 1080,680 --place 0,40 &
measure "rainy room, hidden" --routine "Work and walk" --at 0,900 --scene-name rain --hidden yes --place 1290,40 &
measure "settings" --screen settings --state ready --place 1290,160 &
wait

#!/bin/sh
# Obstacle sale check: each map's first active removeable (or the one at clone point x,y: game y
# negated) tapped at frame 60, Confirm pressed at 120 (RRBTD6_OBSTACLE_TEST), shots at +0.5 s,
# +2 s, +3.2 s and +4 s after the sale (the autotest's map clock is a fixed 1/60 s a frame; no
# towers placed), tiled one row per map, cropped around the tapped point.
#
#     sh tools/obstacle_shots.sh <out.png> <map key>[@x,y]...
#
# Recording comparison (the obstacle_buy_<map> recordings: tap 120, confirm 180):
#     OB_TAP=120 OB_PRESS=180 OB_SHOTS=150,190,240,300,360,380,400,440 OB_REF=1 \
#         sh tools/obstacle_shots.sh <out.png> cornfield@-64.7,12.3 ...
# OB_REF=1 adds a row under each map from research/dumps/recordings/obstacle_buy_<map>_<frame>.png
# with the same crop.
set -e
cd "$(dirname "$0")/.."
out=$1; shift
tap=${OB_TAP:-60}; press=${OB_PRESS:-120}; shots=${OB_SHOTS:-100,150,240,312,360}
last=$(echo "$shots" | tr ',' '\n' | sort -n | tail -1)
dir=$(mktemp -d)
maps=""
for arg in "$@"; do
    m=${arg%%@*}
    at=first,0
    case $arg in *@*) at=${arg#*@} ;; esac
    maps="$maps $m"
    RRBTD6_AUTOTEST="$dir/$m.png" RRBTD6_MAP="$m" RRBTD6_CASH=100000 RRBTD6_SPEED=1 RRBTD6_NOSTART=1 RRBTD6_FRAMES=$((last + 2)) RRBTD6_PLACE_AT=99999,99999 \
    RRBTD6_OBSTACLE_TEST="$at,$tap,$press,confirm" RRBTD6_PRESENT_SHOTS=$shots \
        ./BTD6.exe > "$dir/$m.log" 2>&1 || echo "$m: exit $?"
    grep -m1 "obstacle tap" "$dir/$m.log" | sed "s/^/$m: /" || echo "$m: no tap"
    grep -m1 "obstacle screen" "$dir/$m.log" | awk '{print $4, $5}' > "$dir/$m.at" || true
    if [ -n "${OB_REF:-}" ]; then
        for f in $(echo "$shots" | tr ',' ' '); do
            ref=research/dumps/recordings/obstacle_buy_${m}_$f.png
            if [ -f "$ref" ]; then cp "$ref" "$dir/$m.real.png.$f.png"; fi
        done
        cp "$dir/$m.at" "$dir/$m.real.at"
        maps="$maps $m.real"
    fi
done
OB_BASE=$press python -I tools/tile_shots.py "$out" "$dir" "$shots" $maps
rm -rf "$dir"

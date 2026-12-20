#!/usr/bin/env python3
"""Add CollectCashZoneModel.animateTower / rotate (`animate`, `rotate` on every collect zone) to built
game data without rebuilding it: tools/assets/build_game_data.py exports them from now on.

    python -I tools/rec/patch_collect_anim.py <game.json> [<more .json> ...]

The decoded models (decoded/named/objects.jsonl, 58.2) have both true on every Banana Farmer /
Banana Farmer Pro zone (power_towers) and both false on the Banana Farm x-x-5 ones (tower_tiers).
Files are rewritten in place.
"""
import json
import sys


def zones(tier):
    z = tier.get("collect_zone")
    return ([z] if isinstance(z, dict) else []) + [x for x in tier.get("collect_zone_more") or [] if isinstance(x, dict)]


def walk_tiers(tt, flag):
    n = 0
    for tier in ((tt or {}).get("tiers") or {}).values():
        for z in zones(tier):
            z["animate"] = z["rotate"] = flag
            n += 1
    return n


for path in sys.argv[1:]:
    data = json.load(open(path, encoding="utf-8"))
    n = sum(walk_tiers(t, False) for t in (data.get("tower_tiers") or {}).values())
    n += sum(walk_tiers(p.get("tiers"), True) for p in (data.get("power_towers") or {}).values())
    json.dump(data, open(path, "w", encoding="utf-8"), indent=1, allow_nan=False)
    print(path, n, "collect zones")

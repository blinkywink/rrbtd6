#!/usr/bin/env python3
"""Copy a game.json with every projectile `pierce_cost` set to 1.0 (58.0 CollideExtraPierceReduction:
an untagged model no longer reduces pierce, see research/sim/58-leads.md "Dartling x5x").

  python tools/rec/patch_pierce_cost.py <in game.json> <out game.json>

Use with tools/rec/tree58.py to replay recordings against the patched data without touching
local_extracted: `tree58.py sync <tree> <out>` then `tree58.py run <tree> --set dartling`.
"""
import json
import sys


def walk(n):
    cnt = 0
    if isinstance(n, dict):
        if n.get("pierce_cost") not in (None, 1.0):
            n["pierce_cost"] = 1.0
            cnt += 1
        for v in n.values():
            cnt += walk(v)
    elif isinstance(n, list):
        for v in n:
            cnt += walk(v)
    return cnt


def main():
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    print("patched", walk(d))
    with open(sys.argv[2], "w", encoding="utf-8") as f:
        json.dump(d, f)


main()

"""List emission blocks in game.json whose `count` is 0 (per kind), to check that a zero count
really means "no shots" before the sim stops forcing at least one shot.
Usage: python tools/assets/emission_zero_count.py [game.json]"""
import json
import sys
from collections import Counter

KINDS = ("Single", "Arc", "Parallel", "Random", "RandomArc", "AtTarget", "Line", "InstantDamage")
path = sys.argv[1] if len(sys.argv) > 1 else "local_extracted/game/game.json"
data = json.load(open(path, encoding="utf-8"))
total, zero = Counter(), Counter()


def walk(o):
    if isinstance(o, dict):
        if "count" in o and o.get("kind") in KINDS:
            total[o["kind"]] += 1
            if o["count"] == 0:
                zero[o["kind"]] += 1
        for v in o.values():
            walk(v)
    elif isinstance(o, list):
        for v in o:
            walk(v)


walk(data)
for k in sorted(total):
    print(k, "total", total[k], "count==0", zero[k])

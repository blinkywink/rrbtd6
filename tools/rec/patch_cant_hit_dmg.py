#!/usr/bin/env python3
"""Copy "cant_hit_immune" (P-CANTHITDMG: FilterBloonIfDamageType uses its model's own damageModel
immunities when it has one; tools/assets/build_game_data.py exports it from game_data 32 on) from a
freshly built game.json into other built data (the MK subsets, older game*.json) without rebuilding them.

    python -I tools/rec/patch_cant_hit_dmg.py <new game.json> <target .json> [...]

Only the Bloonscrapper's values change what the filter does on the 58.x data (Metal Muncher, x2x+:
shredHit immune 0; the other carriers' masks are inside their immunities), so only its tiers are
copied, by path. Targets are rewritten (json, indent 1).
"""

import json
import sys


def copy(ref, o):
    n = 0
    if isinstance(o, dict) and isinstance(ref, dict):
        if o.get("cant_hit") and "cant_hit_immune" in ref:
            o["cant_hit_immune"] = ref["cant_hit_immune"]
            n += 1
        for k, v in o.items():
            if k in ref:
                n += copy(ref[k], v)
    elif isinstance(o, list) and isinstance(ref, list):
        for r, v in zip(ref, o):
            n += copy(r, v)
    return n


ref = json.load(open(sys.argv[1], encoding="utf-8"))["tower_tiers"]["Bloonscrapper"]
for path in sys.argv[2:]:
    g = json.load(open(path, encoding="utf-8"))
    t = (g.get("tower_tiers") or {}).get("Bloonscrapper")
    n = copy(ref, t) if t else 0
    if n:
        with open(path, "w", encoding="utf-8") as f:
            json.dump(g, f, indent=1)
    print(path, n)

#!/usr/bin/env python3
"""Add projectiles' `cleanse_more` (their later RemoveBloonModifiersModels, P-CLEANSEMORE, game_data
step 46) to older built game data, without rebuilding it.

    python -I tools/rec/patch_cleanse_more.py <game.json> [<more .json> ...]

58.x data has one such case: Ezili levels 16-20, whose BaseProjectile and Splat carry a second
RemoveBloonModifiersModel (RemoveDdtCamo / SplatRemoveDdtCamo: cleanseCamo, cleanseOnlyIfDamaged,
explicit list ["Ddt"]) after the first (cleanseCamo, exclude ["Moabs"]). Every Ezili level >= 16
projectile with decamo and cleanse_exclude ["Moabs"] gets it. Files are rewritten in place.
"""
import json
import sys

MORE = [{"decamo": True, "needs_damage": True, "regrow": False, "fortified": False, "lead": False,
         "exclude": [], "require": ["Ddt"]}]


def patch(node, stats):
    if isinstance(node, dict):
        if node.get("decamo") and node.get("cleanse_exclude") == ["Moabs"] and "cleanse_more" not in node:
            node["cleanse_more"] = MORE
            stats[0] += 1
        for v in node.values():
            patch(v, stats)
    elif isinstance(node, list):
        for v in node:
            patch(v, stats)


def main():
    for p in sys.argv[1:]:
        g = json.load(open(p, encoding="utf-8"))
        stats = [0]
        tiers = ((g.get("tower_tiers") or {}).get("Ezili") or {}).get("tiers") or {}
        for k, t in tiers.items():
            if k.isdigit() and int(k) >= 1600:
                patch(t, stats)
        json.dump(g, open(p, "w", encoding="utf-8"), indent=1, allow_nan=False)
        print(p, "projectiles patched:", stats[0])


if __name__ == "__main__":
    main()

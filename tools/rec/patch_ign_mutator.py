#!/usr/bin/env python3
"""Add the mark effects' `ign` (IgnoreDmgImmunityModel.removeBloonProperties on a bloon mutator,
P-IGNMUTATOR, game_data step 45) to older built game data, without rebuilding it.

    python -I tools/rec/patch_ign_mutator.py <game.json> [<more .json> ...]

58.x data has one such mutator: Ezili's AddBehaviorToBloonModel_HeartstopperBreakPurple
(IgnoreDmgImmunityModel removeBloonProperties 72, chance 1). Every "mark" effect with that id gets
"ign": 72. Files are rewritten in place.
"""
import json
import sys

IGN = {"HeartstopperBreakPurple": 72}


def patch(node, stats):
    if isinstance(node, dict):
        if node.get("kind") == "mark" and node.get("id") in IGN:
            node["ign"] = IGN[node["id"]]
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
        patch(g, stats)
        json.dump(g, open(p, "w", encoding="utf-8"), indent=1, allow_nan=False)
        print(p, "marks patched:", stats[0])


if __name__ == "__main__":
    main()

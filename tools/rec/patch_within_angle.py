#!/usr/bin/env python3
"""Add each attack's `within_angle` (FilterBloonsToWithinAngleModel, P-WITHINANGLE) to built game data
without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_within_angle.py <game.json> [<more .json> ...]

Keyed by the attack's model_name; the table is the 58.2 model's (the Buccaneer Paragon's turrets, the
only attacks with the filter). Files are rewritten in place.
"""
import collections
import json
import os
import sys

# AttackModel name -> [originDegrees, angleDegrees, useTowerOrigin] (decoded 58.2 model).
TABLE = {
    "AttackModel_TurretRight1_": [135.0, 180.0, 1.0],
    "AttackModel_TurretRight2_": [90.0, 180.0, 1.0],
    "AttackModel_TurretRight3_": [45.0, 180.0, 1.0],
    "AttackModel_TurretLeft1_": [225.0, 180.0, 1.0],
    "AttackModel_TurretLeft2_": [270.0, 180.0, 1.0],
    "AttackModel_TurretLeft3_": [315.0, 180.0, 1.0],
}


def patch(node, stats):
    if isinstance(node, dict):
        if "model_name" in node and "range" in node and "offset_z" in node:
            w = TABLE.get(node["model_name"])
            node["within_angle"] = w
            stats[str(w is not None)] += 1
        for x in node.values():
            patch(x, stats)
    elif isinstance(node, list):
        for x in node:
            patch(x, stats)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    for path in sys.argv[1:]:
        d = json.load(open(path, encoding="utf-8"))
        stats = collections.Counter()
        patch(d, stats)
        # (Atomic: other runs may be reading the file.)
        with open(path + ".tmp", "w", encoding="utf-8") as f:
            json.dump(d, f, indent=1)
        os.replace(path + ".tmp", path)
        print(path, dict(stats))


main()

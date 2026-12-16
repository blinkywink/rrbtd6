#!/usr/bin/env python3
"""Copy the Wall of Trees projectiles' `wall_cash` (WallOfTreesModel projectile / emission /
rbeCashMultiplier, P-WALLCASH) from a game.json built by tools/assets/build_game_data.py (game_data
step 42) into older built game data, without rebuilding it.

    python -I tools/rec/patch_wall_cash.py <built game.json> <game.json> [<more .json> ...]

Every projectile with a `wall_cap` takes the `wall_cash` at the same JSON path in the built file,
else the first one found there (every Wall of Trees level has the same payout). Files are
rewritten in place.
"""
import json
import sys


def collect(node, path, out):
    if isinstance(node, dict):
        if node.get("wall_cash") is not None:
            out[path] = node["wall_cash"]
        for k, v in node.items():
            collect(v, path + "/" + k, out)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            collect(v, path + "/" + str(i), out)


def patch(node, path, src, first, stats):
    if isinstance(node, dict):
        if node.get("wall_cap") is not None:
            node["wall_cash"] = src.get(path, first)
            stats[0] += 1
        for k, v in node.items():
            if k != "wall_cash":
                patch(v, path + "/" + k, src, first, stats)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            patch(v, path + "/" + str(i), src, first, stats)


def main():
    src = {}
    collect(json.load(open(sys.argv[1], encoding="utf-8")), "", src)
    if not src:
        sys.exit("no wall_cash in " + sys.argv[1])
    first = next(iter(src.values()))
    for p in sys.argv[2:]:
        g = json.load(open(p, encoding="utf-8"))
        stats = [0]
        patch(g, "", src, first, stats)
        json.dump(g, open(p, "w", encoding="utf-8"), indent=1, allow_nan=False)
        print(p, "walls patched:", stats[0])


if __name__ == "__main__":
    main()

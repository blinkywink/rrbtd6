#!/usr/bin/env python3
"""Copy each ability's `darkshift` (DarkshiftModel: createProjectileOnFinish as "finish",
P-DARKSHIFTFINISH; the delaySpawnUntilEffectIsFinished pause as "hide", P-DARKSHIFTHIDE) from a
game.json built by tools/assets/build_game_data.py (which exports them from now on) into older built
game data, without rebuilding it.

    python -I tools/rec/patch_darkshift_finish.py <built game.json> <game.json> [<more .json> ...]

Matched by the ability's "model" (AbilityModel _name) and its place in the file (the JSON path),
so each tier keeps its own. Files are rewritten in place.
"""
import json
import sys


def darkshifts(o, path, out):
    if isinstance(o, dict):
        ds = o.get("darkshift")
        if isinstance(ds, dict):
            out[(path, o.get("model"))] = ds
        for k, v in o.items():
            darkshifts(v, path + "/" + k, out)
    elif isinstance(o, list):
        for i, v in enumerate(o):
            darkshifts(v, path + "/" + str(i), out)


def apply(o, path, src, n):
    if isinstance(o, dict):
        key = (path, o.get("model"))
        if isinstance(o.get("darkshift"), dict) and key in src:
            o["darkshift"] = src[key]
            n[0] += 1
        for k, v in o.items():
            apply(v, path + "/" + k, src, n)
    elif isinstance(o, list):
        for i, v in enumerate(o):
            apply(v, path + "/" + str(i), src, n)


def main():
    src = {}
    darkshifts(json.load(open(sys.argv[1], encoding="utf-8")), "", src)
    for p in sys.argv[2:]:
        data = json.load(open(p, encoding="utf-8"))
        n = [0]
        apply(data, "", src, n)
        json.dump(data, open(p, "w", encoding="utf-8"), indent=1, allow_nan=False)
        print(p, "darkshift set on", n[0], "of", len(src))


if __name__ == "__main__":
    main()

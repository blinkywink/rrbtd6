#!/usr/bin/env python3
"""Copy the SaudaAfflictionDamageModifierModel tag modifiers with their lv7 / lv11 bonuses
(tag_mods entries with `sauda`, P-SAUDALV7) from a game.json built by tools/assets/build_game_data.py
(game_data step 44) into older built game data, without rebuilding it.

    python -I tools/rec/patch_sauda_affl.py <built game.json> <game.json> [<more .json> ...]

Every `tag_mods` list in the built file holding such an entry replaces the list at the same JSON
path in each target (skipped when the target has no such path). Files are rewritten in place.
"""
import json
import sys


def collect(node, path, out):
    if isinstance(node, dict):
        tm = node.get("tag_mods")
        if isinstance(tm, list) and any(isinstance(m, dict) and "sauda" in m for m in tm):
            out[path] = tm
        for k, v in node.items():
            collect(v, path + "/" + k, out)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            collect(v, path + "/" + str(i), out)


def patch(node, path, src, stats):
    if isinstance(node, dict):
        if path in src and "tag_mods" in node:
            node["tag_mods"] = src[path]
            stats[0] += 1
        for k, v in node.items():
            patch(v, path + "/" + k, src, stats)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            patch(v, path + "/" + str(i), src, stats)


def main():
    src = {}
    collect(json.load(open(sys.argv[1], encoding="utf-8")), "", src)
    for p in sys.argv[2:]:
        g = json.load(open(p, encoding="utf-8"))
        stats = [0]
        patch(g, "", src, stats)
        json.dump(g, open(p, "w", encoding="utf-8"), indent=1, allow_nan=False)
        print(p, "tag_mods patched:", stats[0], "of", len(src))


if __name__ == "__main__":
    main()

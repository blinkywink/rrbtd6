#!/usr/bin/env python3
"""Add each on_exhaust entry's `pass_on_collided` (CreateProjectileOnExhaustFractionModel.passOnCollidedWith,
P-EXHAUSTPASS) to built game data without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_exhaust_pass.py <local_extracted> <game.json> [<more .json> ...]

Keyed by the made projectile's id and the fraction (the key is unambiguous on the 58.x data; the script stops
if that ever stops holding). Files are rewritten in place.
"""
import collections
import json
import os
import sys


def read_text(path):
    if os.path.exists(path):
        return open(path, encoding="utf-8").read()
    import zstandard
    with open(path + ".zst", "rb") as f:
        return zstandard.ZstdDecompressor().stream_reader(f).read().decode("utf-8")


def table(root):
    objs = {}
    for line in read_text(os.path.join(root, "decoded", "named", "objects.jsonl")).splitlines():
        r = json.loads(line)
        objs[r["i"]] = r
    out = collections.defaultdict(set)
    for o in objs.values():
        if o["type"] != "CreateProjectileOnExhaustFractionModel":
            continue
        p = objs.get((o["f"].get("projectile") or {}).get("$ref"))
        if p:
            out[(p["f"].get("id"), o["f"].get("fraction"))].add(bool(o["f"].get("passOnCollidedWith")))
    bad = [k for k, v in out.items() if len(v) > 1 and True in v]
    if bad:
        sys.exit(f"ambiguous keys: {bad[:5]}")
    return {k for k, v in out.items() if v == {True}}


def patch(node, tab, stats):
    if isinstance(node, dict):
        for e in node.get("on_exhaust") or []:
            if isinstance(e, dict) and "collide_sub" in e:
                v = (e["projectile"].get("pid"), e.get("fraction")) in tab
                e["pass_on_collided"] = v
                stats[str(v)] += 1
        for x in node.values():
            patch(x, tab, stats)
    elif isinstance(node, list):
        for x in node:
            patch(x, tab, stats)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    tab = table(sys.argv[1])
    print("keys", sorted(tab))
    for path in sys.argv[2:]:
        d = json.load(open(path, encoding="utf-8"))
        stats = collections.Counter()
        patch(d, tab, stats)
        with open(path, "w", encoding="utf-8") as f:
            json.dump(d, f, indent=1)
        print(path, dict(stats))


main()

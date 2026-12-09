#!/usr/bin/env python3
"""Set each freeze effect's `freeze_cascade` to its FreezeModel's cascadeMutators (P-FREEZEDUP) in built
game data without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_freeze_refresh.py <local_extracted> <game.json> [<more .json> ...]

The value comes from the decoded FreezeModels (<local_extracted>/decoded), keyed by the fields
build_game_data.py exports for a freeze (mutation id, speed, lifespan, layers, canFreezeMoabs,
bossImmunity, applyAfterDamage, the damage model's immune properties). The key is unambiguous on
the 58.x data (48 keys); the script stops if that ever stops holding. Files are rewritten in place;
a freeze whose key isn't found gets no field (the old behaviour) and is counted.
"""
import collections
import json
import os
import sys


def read_text(path):
    """A decoded file, or its zstd-packed form (tools/assets/pack_storage.py)."""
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
    values = {int(k): v for k, v in json.loads(read_text(os.path.join(root, "decoded", "values.json"))).items()}

    def deref(v):
        if isinstance(v, dict) and "$ref" in v:
            return objs.get(v["$ref"], values.get(v["$ref"]))
        return v

    out = collections.defaultdict(set)
    for o in objs.values():
        if o["type"] != "FreezeModel":
            continue
        f = o["f"]
        dm = ((deref(f.get("damageModel")) or {}).get("f") or {})
        k = (f.get("mutationId") or "", f.get("speed", 0.0), f.get("lifespan", 0.0), f.get("layers", 1),
             bool(f.get("canFreezeMoabs", False)), bool(f.get("bossImmunity", False)),
             bool(f.get("applyAfterDamage", False)), dm.get("immuneBloonProperties", 0))
        out[k].add(bool(f.get("cascadeMutators", False)))
    bad = [k for k, v in out.items() if len(v) > 1]
    if bad:
        sys.exit(f"ambiguous keys: {bad[:5]}")
    return {k: next(iter(v)) for k, v in out.items()}


def patch(node, tab, stats):
    if isinstance(node, dict):
        if node.get("kind") == "freeze" and "after_damage" in node:
            k = (node.get("id", ""), node.get("mult", 0.0), node.get("lifespan", 0.0), node.get("layers", 1),
                 bool(node.get("moabs", False)), bool(node.get("boss_immunity", False)),
                 bool(node.get("after_damage", False)), node.get("immune", 0))
            v = tab.get(k)
            if v is None:
                stats["unknown"] += 1
            else:
                stats["true" if v else "false"] += 1
                node["freeze_cascade"] = v
        for x in node.values():
            patch(x, tab, stats)
    elif isinstance(node, list):
        for x in node:
            patch(x, tab, stats)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    tab = table(sys.argv[1])
    for path in sys.argv[2:]:
        d = json.load(open(path, encoding="utf-8"))
        stats = collections.Counter()
        patch(d, tab, stats)
        with open(path, "w", encoding="utf-8") as f:
            json.dump(d, f, indent=1)
        print(path, dict(stats))


main()

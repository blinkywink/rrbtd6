#!/usr/bin/env python3
"""Add each ability's `share_cd` (AbilityShareCooldownWithAbilityModel.abilityIds, P-SHARECD) to
built game data without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_share_cooldown.py <local_extracted> <game.json> [<more .json> ...]

Keyed by the AbilityModel _name (the ability's "model" in game.json); the script stops if one
_name ever carries two different lists. Files are rewritten in place.
"""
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

    def items(v):
        c = deref(v)
        if isinstance(c, list):
            return c
        if isinstance(c, dict) and "items" in c:
            return [objs.get(i) if i in objs else values.get(i) for i in c["items"] if i]
        return []

    out = {}
    for o in objs.values():
        if o["type"] != "AbilityModel":
            continue
        ids = []
        for b in items(o["f"].get("behaviors")):
            if b and b["type"] == "AbilityShareCooldownWithAbilityModel":
                v = deref(b["f"].get("abilityIds"))
                if isinstance(v, str):
                    ids += [x.strip() for x in v.split(",") if x.strip()]
        name = o["f"].get("_name", "")
        if name in out and out[name] != ids:
            sys.exit(f"ambiguous: {name} {out[name]} {ids}")
        out[name] = ids
    return out


def patch(node, tab, stats):
    if isinstance(node, dict):
        if "cooldown" in node and "model" in node and "name" in node and isinstance(node.get("model"), str):
            ids = tab.get(node["model"])
            if ids:
                node["share_cd"] = ids
                stats[0] += 1
        for v in node.values():
            patch(v, tab, stats)
    elif isinstance(node, list):
        for v in node:
            patch(v, tab, stats)


def main():
    root, files = sys.argv[1], sys.argv[2:]
    tab = table(root)
    for path in files:
        with open(path, encoding="utf-8") as f:
            g = json.load(f)
        stats = [0]
        patch(g, tab, stats)
        with open(path, "w", encoding="utf-8") as f:
            json.dump(g, f, indent=1)
        print(path, stats[0])


if __name__ == "__main__":
    main()

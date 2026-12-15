#!/usr/bin/env python3
"""Add each ability's `gz_buff` (GroundZeroBombBuffModel present: Ground Zero / Tsar Bomba,
P-GZPMSWITCH) to built game data without rebuilding it: tools/assets/build_game_data.py exports it
from now on.

    python -I tools/rec/patch_gz_buff.py <local_extracted> <game.json> [<more .json> ...]

Keyed by the TowerModel name and the ability's displayName (power_towers' Skeletor has a Tsar Bomba
without it). Files are rewritten in place.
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

    out = set()
    for o in objs.values():
        if o["type"] != "TowerModel":
            continue
        for ab in items(o["f"].get("behaviors")):
            if ab and ab["type"] == "AbilityModel" and any(
                    b and b["type"] == "GroundZeroBombBuffModel" for b in items(ab["f"].get("behaviors"))):
                out.add((o["f"].get("_name", ""), ab["f"].get("displayName", "")))
    return out


def patch(node, path, tab, stats):
    """`path`: the JSON keys down to `node`; a tier's abilities sit under
    tower_tiers/<base>/tiers/<tier> (TowerModel <base>-<tier>) or power_towers/<name>."""
    if isinstance(node, dict):
        if "cooldown" in node and "model" in node and "name" in node and isinstance(node.get("model"), str):
            tower = f"{path[1]}-{path[3]}" if path[:1] == ["tower_tiers"] and len(path) > 3 else (path[1] if len(path) > 1 else "")
            if (tower, node["name"]) in tab:
                node["gz_buff"] = True
                stats[0] += 1
        for k, v in node.items():
            patch(v, path + [k], tab, stats)
    elif isinstance(node, list):
        for i, v in enumerate(node):
            patch(v, path + [str(i)], tab, stats)


def main():
    root, files = sys.argv[1], sys.argv[2:]
    tab = table(root)
    for path in files:
        with open(path, encoding="utf-8") as f:
            g = json.load(f)
        stats = [0]
        patch(g, [], tab, stats)
        with open(path, "w", encoding="utf-8") as f:
            json.dump(g, f, indent=1)
        print(path, stats[0])


if __name__ == "__main__":
    main()

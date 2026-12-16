#!/usr/bin/env python3
"""Set the MultiInstantEmissionModel weapons' emission ({"kind": "MultiInstant", "count": amount};
Druid's Vine Crush, P-MULTIINSTANT) in built game data without rebuilding it:
tools/assets/build_game_data.py exports it from now on (game_data step 41).

    python -I tools/rec/patch_multi_instant.py <local_extracted> <game.json> [<more .json> ...]

Keyed by the TowerModel name and the ability's displayName; every weapon of that ability's
activate attacks takes it (Vine Crush has one). Files are rewritten in place.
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

    def walk(v, depth=0):
        c = deref(v)
        if depth > 40 or c is None:
            return
        if isinstance(c, dict) and "type" in c and "f" in c:
            if c["type"] == "WeaponModel":
                e = deref(c["f"].get("emission"))
                if isinstance(e, dict) and e.get("type") == "MultiInstantEmissionModel":
                    yield max(0, e["f"].get("amount", 0))
                return
            for x in c["f"].values():
                yield from walk(x, depth + 1)
        elif isinstance(c, dict) and "items" in c:
            for x in items(c):
                yield from walk(x, depth + 1)
        elif isinstance(c, list):
            for x in c:
                yield from walk(x, depth + 1)

    for o in objs.values():
        if o["type"] != "TowerModel":
            continue
        for ab in items(o["f"].get("behaviors")):
            if ab and ab["type"] == "AbilityModel":
                n = next(walk(ab["f"].get("behaviors")), None)
                if n is not None:
                    out[(o["f"].get("_name", ""), ab["f"].get("displayName", ""))] = n
    return out


def patch(node, path, tab, stats):
    """`path`: the JSON keys down to `node`; a tier's abilities sit under
    tower_tiers/<base>/tiers/<tier> (TowerModel <base>-<tier>) or power_towers/<name>."""
    if isinstance(node, dict):
        if "cooldown" in node and "model" in node and "name" in node and isinstance(node.get("model"), str):
            tower = f"{path[1]}-{path[3]}" if path[:1] == ["tower_tiers"] and len(path) > 3 else (path[1] if len(path) > 1 else "")
            if (tower, node["name"]) in tab:
                for x in node.get("activate", []):
                    for at in x.get("attacks", []):
                        for w in at.get("weapons", []):
                            w["emission"]["kind"] = "MultiInstant"
                            w["emission"]["count"] = tab[(tower, node["name"])]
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

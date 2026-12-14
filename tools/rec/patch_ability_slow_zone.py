#!/usr/bin/env python3
"""Add each ability's `slow_zones` (ActivateSlowZoneOnAbilityModel, P-ABILITYSLOWZONE) to built game data
without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_ability_slow_zone.py <local_extracted | table.json> <game.json> [<more .json> ...]
    python -I tools/rec/patch_ability_slow_zone.py <local_extracted> --dump <table.json>

(The table file lets a machine without decoded/ patch its data.)

Keyed by the AbilityModel name (`model`); the script stops if two abilities of one name carry different zones.
Files are rewritten in place.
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

    def zone_of(zf):
        # (As build_game_data.py's zone_of.)
        filters = items(zf.get("filters"))
        return {"radius": zf["zoneRadius"], "bind": zf.get("bindRadiusToTowerRange", False),
                "offset": zf.get("radiusOffset", 0.0), "scale": zf.get("speedScale", 1.0),
                "id": zf.get("mutationId") or "", "tag": zf.get("bloonTag") or "",
                "tags": [t for t in items(zf.get("bloonTags")) if isinstance(t, str)],
                "inclusive": zf.get("inclusive", False),
                "exclude_tags": [x["f"]["tag"] for x in filters if x and x["type"] == "FilterOutTagModel"]
                + ["Moabs" for x in filters if x and x["type"] == "FilterMoabModel" and x["f"].get("flip")]
                + [t for x in filters if x and x["type"] == "FilterWithTagsModel" and x["f"].get("inclusive")
                   for t in (deref(x["f"].get("tags")) or []) if isinstance(t, str)],
                "camo": not any(x and x["type"] == "FilterInvisibleModel" and x["f"].get("isActive", True) for x in filters),
                "lifetime": zf.get("lifetime", 0.0)}

    out = collections.defaultdict(set)
    for o in objs.values():
        if o["type"] != "AbilityModel":
            continue
        z = [zone_of(x["f"]) for x in items(o["f"].get("behaviors")) if x and x["type"] == "ActivateSlowZoneOnAbilityModel"]
        out[o["f"].get("_name")].add(json.dumps(z, sort_keys=True))
    bad = [k for k, v in out.items() if len(v) > 1 and any(x != "[]" for x in v)]
    if bad:
        sys.exit(f"ambiguous abilities: {bad[:5]}")
    return {k: json.loads(next(iter(v))) for k, v in out.items() if v != {"[]"}}


def patch(node, tab, stats):
    if isinstance(node, dict):
        for a in node.get("abilities") or []:
            if isinstance(a, dict) and "model" in a and "supports" in a:
                a["slow_zones"] = tab.get(a["model"], [])
                stats[str(bool(a["slow_zones"]))] += 1
        for x in node.values():
            patch(x, tab, stats)
    elif isinstance(node, list):
        for x in node:
            patch(x, tab, stats)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    tab = json.load(open(sys.argv[1], encoding="utf-8")) if os.path.isfile(sys.argv[1]) else table(sys.argv[1])
    print("abilities", sorted(tab))
    if sys.argv[2] == "--dump":
        json.dump(tab, open(sys.argv[3], "w", encoding="utf-8"), indent=1)
        return
    for path in sys.argv[2:]:
        d = json.load(open(path, encoding="utf-8"))
        stats = collections.Counter()
        patch(d, tab, stats)
        # (Atomic: other runs may be reading the file.)
        with open(path + ".tmp", "w", encoding="utf-8") as f:
            json.dump(d, f, indent=1)
        os.replace(path + ".tmp", path)
        print(path, dict(stats))


main()

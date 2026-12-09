#!/usr/bin/env python3
"""Add each attack's `cant_moab` (Attack.CalcCantTargetMoab, P-ATTACKCANTMOAB) to built game data
without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_attack_cant_moab.py <local_extracted> <game.json> [<more .json> ...]

The value comes from the decoded AttackModels (<local_extracted>/decoded), keyed by the attack's
model name and the exclude / require tag lists build_game_data.py derives from its AttackFilter
(the key is unambiguous on the 58.x data: every AttackModel with one key has one value; the script
stops if that ever stops holding). Files are rewritten in place; an attack whose key isn't found
gets the old rule (an excluded "Moabs" tag) and is counted.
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

    def items(v):
        c = deref(v)
        if isinstance(c, list):
            return c
        if isinstance(c, dict) and "items" in c:
            return [objs.get(i) if i in objs else values.get(i) for i in c["items"] if i]
        return []

    out = collections.defaultdict(set)
    for o in objs.values():
        if o["type"] != "AttackModel":
            continue
        cant = only = False
        ex, rq = [], []
        for b in items(o["f"].get("behaviors")):
            if not b:
                continue
            if b["type"] == "AttackFilterModel":
                for flt in items(b["f"].get("filters")):
                    if not flt:
                        continue
                    t, f = flt["type"], flt["f"]
                    # (build_game_data.py's exclude / require lists.)
                    if t == "FilterWithTagModel" and (f.get("moabTag") or f.get("tag")):
                        (ex if f.get("inclusive") else rq).append("Moabs" if f.get("moabTag") else f["tag"])
                    if t == "FilterOutTagModel":
                        ex.append(f["tag"])
                    if t == "FilterWithTagsModel":
                        (ex if f.get("inclusive") else rq).extend(g for g in (deref(f.get("tags")) or []) if isinstance(g, str))
                    if t == "FilterMoabModel":
                        (ex if f.get("flip") else rq).append("Moabs")
                    # (build_game_data.py's att_cant_moab / att_only_moab.)
                    if t == "FilterOutTagModel" and f.get("tag") == "Moabs":
                        cant = True
                    if t == "FilterWithTagModel" and f.get("hasMoabTag"):
                        if f.get("inclusive"):
                            cant = True
                        else:
                            only = True
                    if t == "FilterWithTagsModel":
                        tg = [g for g in (deref(f.get("tags")) or []) if isinstance(g, str)]
                        named = any(g in ("Moabs", "Purple") for g in tg)
                        typed = any(g in ("Moab", "Bfb", "Zomg", "Ddt", "Bad") for g in tg)
                        cant |= named if f.get("inclusive") else not (named or typed)
                    if t == "FilterMoabModel":
                        if f.get("flip"):
                            cant = True
                        else:
                            only = True
            if b["type"] == "RandomTargetModel" and not b["f"].get("canTargetMoab"):
                cant = True
            if b["type"] == "TargetMoabModel":
                only = True
        out[(o["f"].get("_name"), tuple(ex), tuple(rq))].add(cant and not only)
    bad = [k for k, v in out.items() if len(v) > 1]
    if bad:
        sys.exit(f"ambiguous keys: {bad[:5]}")
    return {k: next(iter(v)) for k, v in out.items()}


def patch(node, tab, stats):
    if isinstance(node, dict):
        name = node.get("model_name")
        if isinstance(name, str) and name.startswith("AttackModel") and "weapons" in node:
            key = (name, tuple(node.get("exclude_tags", [])), tuple(node.get("require_tags", [])))
            v = tab.get(key)
            if v is None:
                stats["unknown"] += 1
                v = "Moabs" in node.get("exclude_tags", [])
            stats["true" if v else "false"] += 1
            node["cant_moab"] = v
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

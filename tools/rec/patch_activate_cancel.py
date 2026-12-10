#!/usr/bin/env python3
"""Add each ability's ActivateAttackModel `cancel_no_targets` and its attacks' `point_default`
(P-CANCELNOTARGET) to built game data
without rebuilding it: tools/assets/build_game_data.py exports it from now on.

    python -I tools/rec/patch_activate_cancel.py <local_extracted> <game.json> [<more .json> ...]

The value comes from the decoded AbilityModels (<local_extracted>/decoded), keyed by the ability's
displayName and the activate entry's lifespan / isOneShot / processOnActivate / turnOffExisting (the
key is unambiguous on the 58.x data; the script stops if that ever stops holding). Files are
rewritten in place; an entry whose key isn't found gets no field (false, the old behaviour).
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
        if o["type"] != "AbilityModel":
            continue
        for b in items(o["f"].get("behaviors")):
            if b and b["type"] == "ActivateAttackModel":
                f = b["f"]
                k = (o["f"].get("displayName"), f.get("lifespan", 0.0), bool(f.get("isOneShot")),
                     bool(f.get("processOnActivate")), bool(f.get("turnOffExisting")))
                # Per attack: a TargetSelectedPointOrDefaultModel supplier (its default GetTarget).
                pd = tuple(any(y and y["type"] == "TargetSelectedPointOrDefaultModel" for y in items(a["f"].get("behaviors")))
                           for a in items(f.get("attacks")) if a)
                out[k].add((bool(f.get("cancelIfNoTargets")), pd))
    # (A one-shot's attacks go after their first volley, so its flag changes nothing: Tsar Bomba
    # has both values.)
    bad = [k for k, v in out.items() if len(v) > 1 and not k[2]]
    if bad:
        sys.exit(f"ambiguous keys: {bad[:5]}")
    return {k: (next(iter(v)) if len(v) == 1 else (False, ())) for k, v in out.items()}


def patch(node, tab, stats):
    if isinstance(node, dict):
        if isinstance(node.get("activate"), list) and "cooldown" in node and "name" in node:
            for x in node["activate"]:
                if not isinstance(x, dict) or "turn_off_existing" not in x:
                    continue
                k = (node["name"], x.get("lifespan", 0.0), bool(x.get("one_shot")),
                     bool(x.get("process_on_activate")), bool(x.get("turn_off_existing")))
                v = tab.get(k)
                if v is None:
                    stats["unknown"] += 1
                else:
                    stats["true" if v[0] else "false"] += 1
                    x["cancel_no_targets"] = v[0]
                    if len(v[1]) == len(x.get("attacks", [])):
                        for a, pd in zip(x["attacks"], v[1]):
                            a["point_default"] = pd
                            stats["point_default"] += pd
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

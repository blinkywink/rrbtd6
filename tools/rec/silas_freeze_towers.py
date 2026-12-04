"""Which towers does Silas L5's FreezeDurationSupport (filter: tower model has a GetDescendants<
EntityBehaviorModel> whose name contains "FreezeModel" or "ChilledModel") apply to?

    python -I tools/rec/silas_freeze_towers.py [--tiers]

Walks every TowerModel's childDependants list (the flat descendant list the filter's
GetDescendants walks) in local_extracted/decoded and prints base tower -> tiers that match.
The FreezeModel's duration (+0x74) is what the mutator scales: lists those durations too.
"""
import json
import sys
from collections import defaultdict

objs = {}
for line in open("local_extracted/decoded/named/objects.jsonl", encoding="utf-8"):
    r = json.loads(line)
    objs[r["i"]] = r
values = {int(k): v for k, v in json.load(open("local_extracted/decoded/values.json")).items()}


def items(v):
    if isinstance(v, dict) and "$ref" in v:
        v = values.get(v["$ref"], v)
    if isinstance(v, dict) and isinstance(v.get("items"), list):
        return [x["$ref"] if isinstance(x, dict) else x for x in v["items"]]
    if isinstance(v, list):
        return [x["$ref"] if isinstance(x, dict) else x for x in v]
    return []


NEEDLES = ("FreezeModel", "ChilledModel")
by_base = defaultdict(list)
for o in objs.values():
    if o["type"] != "TowerModel" or o["f"].get("isSubTower"):
        continue
    hits = {}
    seen, stack = set(), list(items(o["f"].get("childDependants")))
    while stack:
        c = stack.pop()
        if c in seen:
            continue
        seen.add(c)
        d = objs.get(c)
        if d is None:
            continue
        stack.extend(items(d["f"].get("childDependants")))
        n = d["f"].get("_name") or ""
        if any(k in n for k in NEEDLES):
            hits[d["type"]] = hits.get(d["type"], 0) + 1
            if d["type"] == "FreezeModel":
                hits.setdefault("durs", set()).add(d["f"].get("lifespan", d["f"].get("duration")))
    if hits:
        by_base[o["f"].get("baseId")].append((o["f"]["_name"], hits))
for base in sorted(by_base):
    tiers = by_base[base]
    print(base, len(tiers), "tiers")
    if "--tiers" in sys.argv:
        for n, h in sorted(tiers):
            print("   ", n, {k: (sorted(v, key=str) if isinstance(v, set) else v) for k, v in h.items()})

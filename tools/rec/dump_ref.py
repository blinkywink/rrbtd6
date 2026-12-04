"""Resolve decoded-model objects by index / type, to read $ref targets in notes.

    python -I tools/rec/dump_ref.py ref <i> [depth]        # print object i expanded
    python -I tools/rec/dump_ref.py type <TypeName> [n]    # list n objects of a type (default 5)
    python -I tools/rec/dump_ref.py owners <i>             # objects whose fields reference i
"""
import json
import sys

P = "local_extracted/decoded/named/objects.jsonl"
objs = {}
for line in open(P, encoding="utf-8"):
    r = json.loads(line)
    objs[r["i"]] = r


values = {int(k): v for k, v in json.load(open("local_extracted/decoded/values.json")).items()}


def short(v, depth):
    if isinstance(v, dict) and "$ref" in v:
        if v["$ref"] in values:
            return short(values[v["$ref"]], depth)
        return expand(v["$ref"], depth - 1)
    if isinstance(v, dict) and isinstance(v.get("items"), list):
        return [short(x if isinstance(x, dict) else {"$ref": x}, depth) for x in v["items"]]
    return v


def expand(i, depth):
    if i in values:
        return short(values[i], depth)
    o = objs.get(i)
    if o is None:
        return "<missing %s>" % i
    if depth <= 0:
        return "%s#%d" % (o["type"], i)
    f = {k: short(v, depth) for k, v in o["f"].items()
         if k not in ("runtimeTypeIndex", "childDependants", "isTower")}
    return {"#": i, "type": o["type"], **f}


def main():
    cmd = sys.argv[1]
    if cmd == "ref":
        d = int(sys.argv[3]) if len(sys.argv) > 3 else 3
        print(json.dumps(expand(int(sys.argv[2]), d), indent=1))
    elif cmd == "type":
        n = int(sys.argv[3]) if len(sys.argv) > 3 else 5
        k = 0
        for i, o in objs.items():
            if o["type"] == sys.argv[2]:
                print(i, json.dumps(o["f"])[:300])
                k += 1
                if k >= n:
                    break
    elif cmd == "owners":
        t = int(sys.argv[2])
        s = json.dumps({"$ref": t})
        for i, o in objs.items():
            for k, v in o["f"].items():
                if json.dumps(v) == s or (isinstance(v, dict) and t in (v.get("items") or [])):
                    print(i, o["type"], o["f"].get("_name"), k)


main()

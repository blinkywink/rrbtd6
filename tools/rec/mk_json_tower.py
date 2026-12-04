"""Diff, or dump, one tower's data in game/mk/<masks>.json files.

    python -I tools/rec/mk_json_tower.py <tower name> <masksA> <masksB> [limit]   leaf values that differ
    python -I tools/rec/mk_json_tower.py <tower name> <masks> --dump [key]        the tower (or one key's value) as JSON

Finds the first dict with "name" == <tower name> in each file. Local game data: keep it local.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(os.path.dirname(os.path.dirname(HERE)), "local_extracted", "game", "mk")


def find(o, name):
    if isinstance(o, dict):
        if o.get("name") == name and ("tier" in o or "attacks" in o or "weapons" in o):
            return o
        for v in o.values():
            r = find(v, name)
            if r is not None:
                return r
    elif isinstance(o, list):
        for v in o:
            r = find(v, name)
            if r is not None:
                return r
    return None


def diff(a, b, path, out):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            diff(a.get(k), b.get(k), path + "." + k, out)
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for i, (x, y) in enumerate(zip(a, b)):
            diff(x, y, f"{path}[{i}]", out)
    elif a != b:
        out.append((path, a, b))


def load(m, name):
    with open(os.path.join(ROOT, m.replace(",", "_") + ".json"), encoding="utf-8") as f:
        t = find(json.load(f), name)
    if t is None:
        sys.exit("tower not found in " + m)
    return t


def main():
    name, ma, mb = sys.argv[1:4]
    if mb == "--dump":
        t = load(ma, name)
        if len(sys.argv) > 4:
            t = t[sys.argv[4]]
        print(json.dumps(t, indent=1))
        return
    limit = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    out = []
    diff(load(ma, name), load(mb, name), "", out)
    print(len(out), "differences")
    for p, x, y in out[:limit]:
        print(p, x, "|", y)


if __name__ == "__main__":
    main()

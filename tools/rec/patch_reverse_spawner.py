#!/usr/bin/env python3
"""Add map.json's `reverse_spawner` (PathSpawner.reverseSplitter, P-REVSPLITTER, map_mechanics step 22)
to already extracted maps from their mechanics.json, without re-exporting them.

    python -I tools/rec/patch_reverse_spawner.py <maps dir>

The exporter (tools/assets/export_map_mechanics.py write_spawner) takes the first enabled PathSpawner
under the Map object, depth first. Here: the enabled PathSpawners on active objects; with more than one,
the one whose forward splitter is the map's exported "spawner" (a plain forward splitter is exported as
null). Maps where that stays ambiguous are left alone and listed. Files are rewritten in place.
"""
import json
import os
import sys


def short(c):
    return c["type"].rsplit(".", 1)[-1]


def comp_id(field):
    return (field or {}).get("comp")


def ids(field):
    return [r["comp"] for r in field or [] if r and "comp" in r]


def splitter_def(by, first):
    f = first["fields"]
    paths = [r["comp"] for r in f["paths"] if r and "comp" in r]
    return {"kind": short(first), "paths": paths,
            "rounds_per_path": f.get("roundsPerPath", 0), "round_offset": f.get("currentRoundOffset", 0),
            "does_not_loop": bool(f.get("doesNotLoop", 0)), "moab_only": list(f.get("moabOnlyPath") or []),
            "tags": list(f.get("tagOnlyPath") or []), "groups": list(f.get("groupPaths") or []),
            "path_tags": [next((q.get("tag") or "" for q in f.get("pathTagPairs") or []
                                if comp_id(q.get("path")) == r["comp"]), "") for r in f["paths"] if r and "comp" in r],
            "rules": [short(by[i]) if i in by else "" for i in ids(f.get("pathsRules"))]}


def active(nodes, go):
    while str(go) in nodes:
        n = nodes[str(go)]
        if not n.get("active", True):
            return False
        go = n.get("parent")
    return True


def main(root):
    done, skipped = 0, []
    for key in sorted(os.listdir(root)):
        mp, mech = os.path.join(root, key, "map.json"), os.path.join(root, key, "mechanics.json")
        if not (os.path.exists(mp) and os.path.exists(mech)):
            continue
        m = json.load(open(mech, encoding="utf-8"))
        comps = m["components"] if isinstance(m, dict) else m
        nodes = m.get("nodes", {}) if isinstance(m, dict) else {}
        by = {c["id"]: c for c in comps}
        data = json.load(open(mp, encoding="utf-8"))
        cands = [c for c in comps if c["type"].endswith(".PathSpawner") and c.get("enabled", True) and active(nodes, c["go"])]
        if len(cands) > 1:
            def fwd(c):
                first = by.get(comp_id(c["fields"].get("forwardSplitter")))
                return splitter_def(by, first) if first and short(first) != "Splitter" else None
            cands = [c for c in cands if fwd(c) == data.get("spawner")]
        if len(cands) != 1:
            if cands or any(c["type"].endswith(".PathSpawner") for c in comps):
                skipped.append(key)
            continue
        back = by.get(comp_id(cands[0]["fields"].get("reverseSplitter")))
        rev = splitter_def(by, back) if back else None
        if data.get("reverse_spawner") != rev:
            data["reverse_spawner"] = rev
            tmp = mp + ".tmp"
            with open(tmp, "w", encoding="utf-8") as stream:
                json.dump(data, stream)
            os.replace(tmp, mp)
            done += 1
    print("patched", done, "maps; ambiguous:", " ".join(skipped) or "none")


if __name__ == "__main__":
    main(sys.argv[1])

"""List what check() refuses in every mod package of a folder, grouped by reason.

    python tools/assets/mod_refusals.py research/realmods [--ops]

--ops also prints the selector of each operation that has no guid.
"""
import collections
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import official_mods as om  # noqa: E402


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    root = args[0] if args else "research/realmods"
    reasons = collections.defaultdict(list)
    ok = bad = 0
    for name in sorted(os.listdir(root)):
        path = os.path.join(root, name)
        if not os.path.isfile(path):
            continue
        try:
            with open(path, "rb") as f:
                pkg = om.read_package(f.read())
        except om.NotAPackage:
            print(f"{name}: not a mod (challenge/odyssey)")
            continue
        except Exception as e:  # noqa: BLE001
            reasons[f"unreadable: {e}"].append(name)
            bad += 1
            continue
        try:
            why = om.check(pkg)
        except Exception as e:  # noqa: BLE001
            why = [f"check() crashed: {type(e).__name__}: {e}"]
        n = sum(1 for _ in om.operations(pkg))
        print(f"{name}: {pkg['manifest'].get('id') or '?'} ops={n} refusals={len(why)}")
        if why:
            bad += 1
        else:
            ok += 1
        for w in why:
            reasons[re.sub(r"operation [0-9a-f]{32}", "operation <id>", w)].append(name)
        if "--ops" in sys.argv:
            for b, ps, op in om.operations(pkg):
                if isinstance(op, dict) and not (ps.get("selector") or {}).get("guid"):
                    print("   no guid:", json.dumps(ps.get("selector"))[:160], "type", ps.get("type"),
                          "root", b.get("rootType"), str(op.get("path"))[:80])
    print(f"\n{ok} importable by check(), {bad} refused")
    for w, names in sorted(reasons.items(), key=lambda kv: -len(kv[1])):
        print(f"{len(names):3d}  {w}  [{', '.join(n[:-5] for n in sorted(set(names))[:6])}]")


if __name__ == "__main__":
    main()

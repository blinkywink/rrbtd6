"""Update day, first check: one short recording per tower and hero (the canary set).

    python tools/update/canary.py            -> tools/update/canary.txt (scenario names)

Picks, per tower, a matching single-tower recording from research/dumps/recordings/pending (not
the archived *_old sets) with a pinned seed, preferring the most upgraded tier (more behaviours
run) and the shortest run; per hero, its highest-level single-hero recording. Re-record the list
on the new version (sh tools/mod/record.sh $(cat tools/update/canary.txt)) and compare it on the
current clone: what still matches is very likely untouched by the update, what doesn't is where
to start (with update_report.py's list of changed tiers beside it).
"""
import glob
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
RECS = os.path.join(ROOT, "research/dumps/recordings/pending")


def main():
    best = {}
    for rec in glob.glob(os.path.join(RECS, "*/*.rec")):
        st = os.path.basename(os.path.dirname(rec))
        if st.endswith("_old") or st.startswith("_"):
            continue
        n = os.path.basename(rec)[:-4]
        p = os.path.join(SCEN, n + ".json")
        if not os.path.exists(p):
            continue
        sc = json.load(open(p, encoding="utf-8"))
        ts = sc.get("towers", [])
        if len(ts) != 1 or sc.get("seed") is None or sc.get("mk") or sc.get("geraldo"):
            continue
        base, _, tier = ts[0].get("id", "").partition("-")
        if tier:
            weight = sum(int(c) for c in tier if c.isdigit())
        else:
            weight = ts[0].get("level", 1)
        key = (-weight, sc.get("frames", 10 ** 6), n)
        if base and (base not in best or key < best[base][0]):
            best[base] = (key, n)
    names = [best[b][1] for b in sorted(best)]
    out = os.path.join(ROOT, "tools/update/canary.txt")
    open(out, "w").write("\n".join(names) + "\n")
    print(f"{len(names)} canaries -> {out}")
    for b in sorted(best):
        print(f"  {b}: {best[b][1]}")


if __name__ == "__main__":
    main()

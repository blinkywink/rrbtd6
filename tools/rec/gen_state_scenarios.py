"""Missing upgrade-state scenarios per docs/dev/research/recording-rules.md.

    python tools/rec/gen_state_scenarios.py            # dry run: counts per tower
    python tools/rec/gen_state_scenarios.py --write    # writes tools/mod/scenarios/<prefix>_<abc>.json
                                                       # and tools/update/missing_states.txt (names)

Every legal state of a tower (64; 65 with a paragon, which needs a *_paragon scenario by hand: not
generated here) that has no single-tower scenario yet gets one, copied from the tower's existing
scenarios: map, round 40, 3600 frames, seed and ability frame (when the tower has an ability tier).
Reads game.json for the tower ids; local data only.
"""
import glob
import itertools
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
GAME = os.environ.get("RRBTD6_GAME_JSON") or os.path.join(ROOT, "local_extracted/game/game.json")


def legal(t):
    a, b, c = t
    if sum(1 for x in t if x > 0) > 2:
        return False
    return sum(1 for x in t if x > 2) <= 1


def states():
    return ["%d%d%d" % t for t in itertools.product(range(6), repeat=3) if legal(t)]


def main():
    g = json.load(open(GAME, encoding="utf-8"))
    tiers = g["tower_tiers"]
    towers = [k for k, v in tiers.items() if not v.get("hero") and "tiers" in v]
    have = {}
    proto = {}
    for p in glob.glob(os.path.join(SCEN, "*.json")):
        try:
            sc = json.load(open(p, encoding="utf-8"))
        except Exception:
            continue
        ts = sc.get("towers", [])
        if len(ts) != 1:
            continue
        base, _, st = ts[0].get("id", "").partition("-")
        if base not in tiers:
            continue
        have.setdefault(base, {})[st or "000"] = os.path.basename(p)[:-5]
        proto.setdefault(base, []).append(sc)
    write = "--write" in sys.argv
    total = 0
    names = []
    for t in sorted(towers):
        sts = states()
        miss = [s for s in sts if s not in have.get(t, {})]
        total += len(miss)
        print(f"{t}: {len(sts) - len(miss)}/{len(sts)} states have a scenario, {len(miss)} missing")
        if not write or not miss:
            continue
        ex = proto.get(t, [])
        seed = next((x["seed"] for x in ex if x.get("seed") is not None), None)
        ability = next((x["ability"] for x in ex if x.get("ability")), None)
        # prefix of the tower's existing names (dart_200 -> dart)
        pre = next((n.rsplit("_", 1)[0] for n in have.get(t, {}).values() if n.rsplit("_", 1)[-1].isdigit()), t.lower())
        tx = ex[0] if ex else {}
        for s in miss:
            name = f"{pre}_{s}"
            sc = {
                "name": name, "map": tx.get("map", "Tutorial"), "difficulty": "Hard", "mode": "Clicks",
                "round": 40, "frames": 3600, "quit": True, "cash": 10000000,
                "towers": [{"id": f"{t}-{s}", "x": -112.815414, "y": -30.9}],
            }
            if t in ("Alchemist", "MonkeyVillage"):
                # Support towers only show their effect on a neighbour: a Dart 2-0-5 beside them.
                sc["towers"].append({"id": "DartMonkey-205", "x": -96.815414, "y": -30.9})
            if seed is not None:
                sc["seed"] = seed
            if ability and (g_has_ability(tiers[t], s)):
                sc["ability"] = ability
            path = os.path.join(SCEN, name + ".json")
            if not os.path.exists(path):
                json.dump(sc, open(path, "w", encoding="utf-8"))
                names.append(name)
    print(f"missing in total: {total}")
    if write:
        # The extra families (hard, edge, interaction scenarios) are recorded in the same batch.
        import subprocess
        subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools/rec/gen_extra_scenarios.py"), "--write"], check=False)
        subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools/rec/gen_paragon_scenarios.py"), "--write"], check=False)
        subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools/rec/gen_big_scenarios.py"), "--write"], check=False)
        for extra in ("extra_scenarios.txt", "paragon_scenarios.txt", "big_scenarios.txt"):
            xp = os.path.join(ROOT, "tools/update", extra)
            if os.path.exists(xp):
                names += [n for n in open(xp).read().split() if n]
        out = os.path.join(ROOT, "tools/update/missing_states.txt")
        open(out, "w").write("\n".join(names) + "\n")
        print(f"wrote {len(names)} scenarios (states + extras); names in {out}")


def g_has_ability(tower, state):
    """The state has an ability when any of its path tiers (a00 / 0b0 / 00c) does."""
    d = tower["tiers"]
    for i, ch in enumerate(state):
        if ch != "0":
            key = ("%d" % int(ch)) + "00" if i == 0 else ("0%d0" % int(ch) if i == 1 else "00%d" % int(ch))
            if (d.get(key) or {}).get("abilities"):
                return True
    return False


if __name__ == "__main__":
    main()

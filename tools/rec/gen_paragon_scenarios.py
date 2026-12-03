"""Paragon scenario variants (docs/dev/research/recording-rules.md: a paragon needs more than one).

    python tools/rec/gen_paragon_scenarios.py            # dry run
    python tools/rec/gen_paragon_scenarios.py --write    # tools/mod/scenarios/<tower>_paragon_*.json
                                                         # and tools/update/paragon_scenarios.txt

Per paragon tower, copied from its existing <tower>_paragon_r40.json (500 + 050 + 005 sacrificed at
frame 60 into the paragon):
  _inv1.._inv6   paragon_investment (SimRecorder sets totalInvestment at frame 90 and runs
                 UpdateDegree) from a low to a very high degree; the recording's
                 "paragon investment X degree D" log line says which degree it reached
  _auto          every ability fired automatically (ability_auto) at the default investment
  _auto_hi       the same at the highest investment (degree-scaled ability)
  _totem0..2     Geraldo's Paragon Totems (0 / 1 / 2) beside it, as dart_paragon_totem*_r40 (Dart's own exist)
Never reaches a game's last round.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
PREFIXES = ["ace", "bomb", "boomerang", "bucc", "dart", "druid", "engineer", "ice", "ninja", "sniper", "spike", "sub", "tack", "wizard"]
INV = [11100, 16000, 30000, 60000, 120000, 300000]


def main():
    write = "--write" in sys.argv
    out = []
    dart_t = {n: json.load(open(os.path.join(SCEN, f"dart_paragon_totem{n}_r40.json"), encoding="utf-8")) for n in range(3)}
    for pre in PREFIXES:
        p = os.path.join(SCEN, f"{pre}_paragon_r40.json")
        if not os.path.exists(p):
            print("missing base scenario:", p)
            continue
        base = json.load(open(p, encoding="utf-8"))
        tid = next(t["id"].split("-")[0] for t in base["towers"])
        variants = []
        for i, inv in enumerate(INV, 1):
            variants.append((f"{pre}_paragon_inv{i}_r40", dict(base, paragon_investment=inv, paragon_investment_frame=90)))
        variants.append((f"{pre}_paragon_auto_r40", dict(base, ability_auto=True)))
        variants.append((f"{pre}_paragon_auto_hi_r40", dict(base, ability_auto=True, paragon_investment=INV[-1], paragon_investment_frame=90)))
        if pre != "dart":
            for n in range(3):
                s = json.loads(json.dumps(dart_t[n]).replace("DartMonkey", tid))
                variants.append((f"{pre}_paragon_totem{n}_r40", s))
        for name, sc in variants:
            sc = dict(sc, name=name)
            if sc.get("seed") is None:
                sc["seed"] = int.from_bytes(name.encode()[:6].ljust(6), "big") % 2000000000
            out.append((name, sc))
    print(f"{len(out)} paragon variants for {len(PREFIXES)} towers")
    if write:
        names = []
        for name, sc in out:
            p = os.path.join(SCEN, name + ".json")
            if not os.path.exists(p):
                json.dump(sc, open(p, "w", encoding="utf-8"))
                names.append(name)
        open(os.path.join(ROOT, "tools/update/paragon_scenarios.txt"), "w").write("\n".join(names) + "\n")
        print(f"wrote {len(names)}")


if __name__ == "__main__":
    main()

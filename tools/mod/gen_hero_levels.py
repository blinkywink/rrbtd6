"""Hero level coverage scenarios: every hero at every level not yet covered, from the hero's own
existing scenario (its spot, map, seed and keys), so each level's upgrade is recorded once.

    python -I tools/mod/gen_hero_levels.py [--heroes adora,psi] [--dry]

Writes tools/mod/scenarios/<hero>_lNN_rRR.json (rounds by level: 1-4 r20, 5-9 r40, 11-15 r60,
16-19 r80; the ability at frame 400 from level 3, when the first one unlocks) and prints the names.
Skips a level that already has a <hero>_lNN_*.json scenario.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCN = os.path.join(HERE, "scenarios")


def round_for(level):
    return 20 if level <= 4 else 40 if level <= 9 else 60 if level <= 15 else 80


def main():
    only = None
    if "--heroes" in sys.argv:
        only = set(sys.argv[sys.argv.index("--heroes") + 1].split(","))
    dry = "--dry" in sys.argv
    files = os.listdir(SCN)
    # A hero's base scenario: its l10_r40 if there is one, else any of its plain level scenarios.
    heroes = {}
    for f in sorted(files):
        if "_l" not in f or not f.endswith(".json") or f.endswith("_mk.json"):
            continue
        name = f[:-5]
        prefix, rest = name.split("_l", 1)
        if not rest[:2].isdigit() or "_r" not in rest or rest.count("_") != 1:
            continue
        if "_" in prefix or (prefix in heroes and not name.endswith("l10_r40")):
            continue
        try:
            sc = json.load(open(os.path.join(SCN, f)))
        except (OSError, ValueError):
            continue
        # (A hero scenario: one tower with a hero level.)
        if len(sc.get("towers", [])) != 1 or "level" not in sc["towers"][0]:
            continue
        heroes[prefix] = f
    made = []
    for prefix, base in sorted(heroes.items()):
        if prefix == "quincy" or (only and prefix not in only):
            continue
        sc = json.load(open(os.path.join(SCN, base)))
        have = {int(f[len(prefix) + 2:len(prefix) + 4]) for f in files if f.startswith(prefix + "_l") and f[len(prefix) + 2:len(prefix) + 4].isdigit()}
        for level in range(1, 21):
            if level in have:
                continue
            s = dict(sc)
            r = round_for(level)
            s["name"] = f"{prefix}_l{level:02d}_r{r}"
            s["round"] = r
            s["towers"] = [dict(t, level=level) if "level" in t else t for t in sc["towers"]]
            s.pop("ability", None)
            if level >= 3:
                s["ability"] = 400
            made.append(s["name"])
            if not dry:
                with open(os.path.join(SCN, s["name"] + ".json"), "w", encoding="utf-8", newline="\n") as fh:
                    json.dump(s, fh)
    print("\n".join(made))


if __name__ == "__main__":
    main()

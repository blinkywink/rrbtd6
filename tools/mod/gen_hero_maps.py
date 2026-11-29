"""Hero map coverage scenarios: each land hero at level 10 (round 40, ability at frame 400) on maps
it hasn't been recorded on, at the spot the map's Dart Monkey scenario uses (a land spot 16-22 from
the track, gen_map_scenarios.py).

    python -I tools/mod/gen_hero_maps.py [--per N] [--heroes adora,psi] [--dry]

Writes tools/mod/scenarios/map_<key>_<hero>_l10_r40.json, N maps per hero (default 4), the maps
dealt round-robin so every map gets used, skipping a map the hero already has a scenario on.
Brickell is left out (water only). Prints the names.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCN = os.path.join(HERE, "scenarios")
HEROES = ["adora", "benjamin", "churchill", "corvus", "dand", "etienne", "ezili", "geraldo", "gwen",
          "jones", "obyn", "pat", "psi", "quincy", "rosalia", "sauda", "silas"]


def base_for(hero, files):
    for name in (f"{hero}_l10_r40.json", f"{hero}_l10_r60.json"):
        if name in files:
            return name
    cands = sorted(f for f in files if f.startswith(hero + "_l10_") and f.endswith(".json") and not f.endswith("_mk.json"))
    return cands[0] if cands else None


def main():
    per = int(sys.argv[sys.argv.index("--per") + 1]) if "--per" in sys.argv else 4
    only = set(sys.argv[sys.argv.index("--heroes") + 1].split(",")) if "--heroes" in sys.argv else None
    dry = "--dry" in sys.argv
    files = set(os.listdir(SCN))
    maps = sorted(f[len("map_"):-len("_dart_205_r40.json")] for f in files if f.startswith("map_") and f.endswith("_dart_205_r40.json"))
    made = []
    k = 0
    for hero in HEROES:
        if only and hero not in only:
            continue
        base = base_for(hero, files)
        if not base:
            continue
        hsc = json.load(open(os.path.join(SCN, base)))
        hero_id = hsc["towers"][0]["id"]
        got = 0
        tries = 0
        while got < per and tries < len(maps):
            key = maps[k % len(maps)]
            k += 1
            tries += 1
            if any(f.startswith(f"map_{key}_{hero}_") for f in files):
                continue
            msc = json.load(open(os.path.join(SCN, f"map_{key}_dart_205_r40.json")))
            t = msc["towers"][0]
            name = f"map_{key}_{hero}_l10_r40"
            s = {"name": name, "map": msc["map"], "difficulty": msc.get("difficulty", "Hard"), "mode": msc.get("mode", "Clicks"),
                 "round": 40, "frames": 3600, "seed": msc.get("seed", 777123),
                 "towers": [{"id": hero_id, "x": t["x"], "y": t["y"], "level": 10}],
                 "quit": True, "cash": 10000000, "ability": 400}
            if not dry:
                with open(os.path.join(SCN, name + ".json"), "w", encoding="utf-8", newline="\n") as f:
                    json.dump(s, f)
            made.append(name)
            got += 1
    print("\n".join(made))


if __name__ == "__main__":
    main()

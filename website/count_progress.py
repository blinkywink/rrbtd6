"""Fill website/progress.json's sections from the recordings and the last regression run.

    python website/count_progress.py [regression.txt]

regression.txt (default website/regression_last.txt) is tools/rec/compare.sh's summary lines
("== <set>: <matching>/<total> match"). Each set's recordings are counted in
research/dumps/recordings (pending/<set>/*.rec; dart_* and boomerang_* at the top level), skipping
effect captures as compare.sh does. Recordings in the *_open, hero_new and hero_open folders are
recorded but not matching yet. Only names and counts end up on the site, never recording data.
Then run python website/build_progress.py.
"""
import datetime
import glob
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REC = os.path.join(HERE, "..", "research", "dumps", "recordings")
SKIP = re.compile(r"_fx|fxp|rot3d|hand_lvl|menu_")

TOWERS = [("Dart Monkey", ["dart"]), ("Boomerang Monkey", ["boomerang"]), ("Bomb Shooter", ["bomb"]),
          ("Tack Shooter", ["tack"]), ("Ice Monkey", ["ice"]), ("Glue Gunner", ["glue", "glue_open"]),
          ("Desperado", ["desperado"]), ("Sniper Monkey", ["sniper"]), ("Monkey Sub", ["sub"]),
          ("Monkey Buccaneer", ["bucc"]), ("Monkey Ace", ["ace"]), ("Heli Pilot", ["heli"]),
          ("Mortar Monkey", ["mortar"]), ("Dartling Gunner", ["dartling"]), ("Wizard Monkey", ["wizard"]),
          ("Super Monkey", ["super"]), ("Ninja Monkey", ["ninja"]), ("Alchemist", ["alch"]), ("Druid", ["druid"]),
          ("Mermonkey", ["mermonkey"]), ("Banana Farm", ["farm", "farm_std"]), ("Spike Factory", ["spike"]),
          ("Monkey Village", ["village", "village_std"]), ("Engineer Monkey", ["engineer", "engineer_open"]),
          ("Beast Handler", ["beast", "merge"]), ("Skywarden", ["sky", "sky_open"])]
HEROES = [("Quincy", "quincy"), ("Gwendolin", "gwen"), ("Striker Jones", "jones"), ("Obyn Greenfoot", "obyn"),
          ("Rosalia", "rosalia"), ("Captain Churchill", "churchill"), ("Benjamin", "benjamin"), ("Pat Fusty", "pat"),
          ("Ezili", "ezili"), ("Adora", "adora"), ("Etienne", "etienne"), ("Sauda", "sauda"),
          ("Admiral Brickell", "brickell"), ("Psi", "psi"), ("Geraldo", "geraldo"), ("Corvus", "corvus"),
          ("Silas", "silas"), ("DanDMonke", "dand")]
OTHER = [("Maps", [("Map spot checks", ["maps"]), ("Towers on many maps", ["maptowers"]), ("Heroes on other maps", ["hero_maps"]), ("Tier 5 towers on other maps", ["t5_maps"]), ("Logs (water map)", ["logs"])]),
         ("Monkey Knowledge", [("All knowledge on", ["mk"]), ("Upgraded towers", ["mk_up"]), ("Tier 4 towers", ["mk_t4"]), ("Tier 5 towers", ["mk_t5"]), ("Abilities", ["mk_ab"]), ("Combos", ["mk_combo"]), ("Heroes", ["mk_hero"]), ("Every map", ["mk_maps"]), ("Towers on maps", ["mk_maptowers"]), ("Some knowledge on", ["mk_sub"])]),
         ("Paragons & combos", [("Paragons", ["paragon"]), ("Tower combos", ["combo", "combo_open"]), ("MOAB-class bloons", ["moab"])]),
         ("Powers", [("Powers", ["powers"])]),
         ("Bloon types & BADs", [("Every tier 5, paragon and hero vs a BAD", ["bad"])] + [(f"Every tier vs {t} (round {r})", [f"types_t{r}"]) for r, t in
          [(17, "regrow"), (20, "black"), (22, "white"), (28, "lead"), (33, "camo"), (42, "rainbow"), (44, "zebra"),
           (46, "fortified ceramic"), (60, "BFB"), (62, "purple"), (93, "DDT")]] + [("Every map, rounds 1 to 140", ["full140"])])]


# The recordings live on the Mac only (since 2026-12-09): with none here, the names come from
# website/recordings_list.txt (paths under the recordings folder, one per line; publish.sh refreshes
# it over ssh). Only names are read.
LIST = os.path.join(HERE, "recordings_list.txt")
_listed = None

NICE = {"lives": "Lives and leaks", "hero_levels": "Heroes at every level", "update58": "58.0 changes", "modes": "Game modes",
        "mapdump": "Map data", "hero_maps2": "Heroes on other maps (2)", "scrapper": "Bloonscrapper", "paragon_probe": "Paragon degrees"}


def files(set_name):
    global _listed
    if glob.glob(os.path.join(REC, "pending", "*", "*.rec")):
        if set_name in ("dart", "boomerang"):
            fs = glob.glob(os.path.join(REC, f"{set_name}_*.rec"))
        else:
            fs = glob.glob(os.path.join(REC, "pending", set_name, "*.rec"))
    else:
        if _listed is None:
            _listed = [l.strip() for l in open(LIST, encoding="utf-8")] if os.path.exists(LIST) else []
        if set_name in ("dart", "boomerang"):
            fs = [l for l in _listed if "/" not in l and l.startswith(set_name + "_") and l.endswith(".rec")]
        else:
            fs = [l for l in _listed if l.startswith(f"pending/{set_name}/") and l.endswith(".rec")]
    return [f for f in fs if not SKIP.search(os.path.basename(f))]


def main():
    reg_path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "regression_last.txt")
    reg = {}
    for line in open(reg_path, encoding="utf-8"):
        m = re.match(r"== (\S+): (\d+)/(\d+) match", line.strip())
        if m:
            reg[m.group(1)] = int(m.group(2))

    def count(sets):
        done = total = 0
        for s in sets:
            n = len(files(s))
            total += n
            if not s.endswith("_open"):
                done += min(reg.get(s, 0), n)
        return done, total

    open_files = [os.path.basename(f) for d in ("hero_new", "hero_open") for f in files(d)]
    sections = [["Towers", [[name, *count(sets)] for name, sets in TOWERS]]]
    heroes = []
    for name, key in HEROES:
        d, t = count([key])
        extra = sum(1 for f in open_files if f.startswith(key + "_"))
        heroes.append([name, d, t + extra])
    sections.append(["Heroes", heroes])
    for title, rows in OTHER:
        sections.append([title, [[name, *count(sets)] for name, sets in rows]])
    # Every other set the regression ran (not the 58.0 leftovers *_old, scratch _* sets or the
    # per-round type sets listed above), so the site's totals are the regression's.
    listed = {k for _, rows in OTHER for _, ks in rows for k in ks} | {k for _, ks in TOWERS for k in ks} | {k for _, k in HEROES}
    rest = sorted(k for k in reg if k not in listed and not k.endswith("_old") and not k.startswith("_") and "_old_" not in k)
    extra_rows = [[NICE.get(k, k.replace("_", " ")), *count([k])] for k in rest]
    extra_rows = [r for r in extra_rows if r[2]]
    if extra_rows:
        sections.append(["Other checks", extra_rows])
    path = os.path.join(HERE, "progress.json")
    data = json.load(open(path, encoding="utf-8"))
    data["sections"] = sections
    data.pop("towers", None)
    data["updated"] = datetime.date.today().isoformat()
    data["_how"] = ("python website/count_progress.py (recording counts + website/regression_last.txt), then "
                    "python website/build_progress.py. Sections: recorded scenarios that match the real game frame by "
                    "frame / all recorded. Areas: rough estimates out of 10.")
    json.dump(data, open(path, "w", encoding="utf-8"), indent=2)
    for title, rows in sections:
        print(title, sum(r[1] for r in rows), "/", sum(r[2] for r in rows))


if __name__ == "__main__":
    main()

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
          ("Beast Handler", ["beast", "merge"]), ("Skywarden", ["sky", "sky_open"]), ("Bloonscrapper", ["scrapper"])]
# Name tokens that mean a tower is in a recording (besides its set names): the site counts every
# recording, in any set, whose name has one of them as a "_"-separated token.
ALIAS = {"Banana Farm": ["bananafarm"], "Monkey Village": ["monkeyvillage"], "Alchemist": ["alchemist"],
         "Boomerang Monkey": ["boomer"], "Super Monkey": ["supermonkey"], "Dart Monkey": ["dartmonkey"],
         "Tack Shooter": ["tackshooter"], "Bomb Shooter": ["bombshooter"], "Sniper Monkey": ["snipermonkey"],
         "Wizard Monkey": ["wizardmonkey"], "Ninja Monkey": ["ninjamonkey"]}
HEROES = [("Quincy", "quincy"), ("Gwendolin", "gwen"), ("Striker Jones", "jones"), ("Obyn Greenfoot", "obyn"),
          ("Rosalia", "rosalia"), ("Captain Churchill", "churchill"), ("Benjamin", "benjamin"), ("Pat Fusty", "pat"),
          ("Ezili", "ezili"), ("Adora", "adora"), ("Etienne", "etienne"), ("Sauda", "sauda"),
          ("Admiral Brickell", "brickell"), ("Psi", "psi"), ("Geraldo", "geraldo"), ("Corvus", "corvus"),
          ("Silas", "silas"), ("DanDMonke", "dand")]

# The recordings live on the Mac only (since 2026-12-09): with none here, the names come from
# website/recordings_list.txt (paths under the recordings folder, one per line; publish.sh refreshes
# it over ssh). Only names are read.
LIST = os.path.join(HERE, "recordings_list.txt")
_listed = None

# Names for the site, by set. Sets that share a name share a row, and a set with no name here is added to its
# section's "Other checks" row, so a raw set name never reaches the page. The families are described in
# tools/rec/gen_big_scenarios.py (mp, rt, lg, md, hr) and gen_extra_scenarios.py (x).
NICE = {"lives": "Lives and leaks", "hero_levels": "Heroes at every level", "update58": "58.0 changes", "modes": "Game modes",
        "mode": "Game modes", "mapdump": "Map data", "scrapper": "Bloonscrapper", "paragon_probe": "Paragon degrees",
        "bad": "BADs", "moab": "Single towers vs MOAB-class bloons", "boss": "Boss events",
        "rt": "Random teams of 8 to 14 towers", "lg": "Long runs with 10 mixed towers", "long": "Long mixed games",
        "md": "Other modes with a mixed team", "mp": "Every map with a Dart, Mortar or Sub",
        "hr": "Heroes with a supporting team", "x": "Stacks, buffs, sells and placement edge cases",
        "maps": "Every map with a Dart Monkey", "maptowers": "Towers on other maps", "t5_maps": "Tier 5 towers on other maps",
        "pathdump": "Map paths", "custommap": "Custom maps", "paragon": "Paragons", "coop": "Co-op",
        "power": "Powers", "powers": "Powers", "hero_new": "Newer hero recordings", "silasfreeze": "Silas freezes",
        "mk": "Every base tower with all knowledge", "mk_hero": "Knowledge with heroes", "mk_maps": "Knowledge on other maps",
        "mk_maptowers": "Knowledge on other maps", "mk_sub": "Knowledge subsets", "mk_t4": "Knowledge with tier 4 towers",
        "mk_t5": "Knowledge with tier 5 towers", "mk_combo": "Knowledge with tower combos"}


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
        fs = [l for l in _listed if l.startswith(f"pending/{set_name}/") and l.endswith(".rec")]
        if not fs or set_name in ("dart", "boomerang"):
            # A top-level set (compare.sh --root <prefix>: dart, boomerang, x_boss, rt, lg, long, ...).
            fs = [l for l in _listed if "/" not in l and l.startswith(set_name + "_") and l.endswith(".rec")]
    return [f for f in fs if not SKIP.search(os.path.basename(f))]


# Site sections for every regression set, in page order: (title, regex on the set name).
GROUPS = [
    ("Bloon types & BADs", r"^(types_|bad$|moab$)"),
    ("Abilities & timing", r"^(gaps_abil|gaps_midact|ability|mk_ab$|rt$|end$)"),
    ("Targeting & buffs", r"^(gaps_target|gaps_stack|tower$|x$)"),
    ("Bosses", r"^(boss$|x_boss|gaps_boss)"),
    ("Maps", r"^(maps|maptowers|map|mp$|mapdump|pathdump|hero_maps|t5_maps|gaps_los|logs$|custommap|mapmech)"),
    ("Full games", r"^(fullgame_|full140|long$|lg$)"),
    ("Game modes & economy", r"^(mode|more_modes|md$|lives$|gaps_play|farm_std|village_std|update58)"),
    ("Monkey Knowledge", r"^(mk|more_mk)"),
    ("Paragons & combos", r"^(paragon|combo|more_combo|mix$|hr$|merge$)"),
    ("Heroes in depth", r"^(hero_levels|hero_rerec|hero_new|hero_open|silasfreeze|rerec$)"),
    ("Powers & co-op", r"^(power|coop)"),
]
ALIAS_SETS = ["alchemist", "dartlinggunner", "dartmonkey", "gluegunner", "icemonkey", "monkeybuccaneer", "monkeysub",
              "monkeyvillage", "snipermonkey", "supermonkey"]
TYPE_NAMES = {17: "regrow", 20: "black", 22: "white", 28: "lead", 33: "camo", 42: "rainbow", 44: "zebra",
              46: "fortified ceramic", 60: "BFB", 62: "purple", 93: "DDT"}
GAP_NAMES = {"gaps_abil": "Ability timing (early, mid-MOAB, round start, twin, sold while active)",
             "gaps_midact": "Mid-round sells, upgrades and support removal", "gaps_stack": "Buff stacking",
             "gaps_target": "Targeting modes (Last, Close, Strong)", "gaps_boss": "Every boss vs every tier 5 and hero",
             "gaps_los": "Line of sight on every map", "gaps_play": "Real-cash games", "more_mk": "Knowledge combinations",
             "more_modes": "Every tier 5 in five modes", "x_boss": "Long boss fights", "full140": "Every map, rounds 1 to 140"}


def nice(k):
    """The site's name for a regression set, or None (the set then counts under "Other checks")."""
    m = re.match(r"^types_(xpath_|buff_)?t(\d+)$", k)
    if m:
        what = TYPE_NAMES.get(int(m.group(2)), f"round {m.group(2)}")
        kind = {"xpath_": "Tier 5 crosspaths", "buff_": "Buffed towers", None: "Every tier"}[m.group(1)]
        return f"{kind} vs {what} (round {m.group(2)})"
    m = re.match(r"^fullgame_(\w+)$", k)
    if m:
        return f"Full game on every map: {m.group(1)}"
    m = re.match(r"^more_combo(\d+)$", k)
    if m:
        return f"Random towers & heroes, batch {int(m.group(1)) + 1}"
    m = re.match(r"^mkt_(\w+)$", k)
    if m:
        return f"Knowledge on vs off: {m.group(1)}"
    if re.match(r"^hero_maps", k):
        return "Heroes on other maps"
    if re.match(r"^map_features", k):
        return "Map features"
    if re.match(r"^map_\w", k):
        return "Single-map checks"
    if re.match(r"^combo(\d+|_open)?$", k):
        return "Tower combos"
    return GAP_NAMES.get(k) or NICE.get(k)


OTHER = "Other checks"


def add_row(rows, k, done, total):
    """Adds set k's counts to its row in a section (rows: [name, done, total]); "Other checks" stays last."""
    name = nice(k) or OTHER
    for r in rows:
        if r[0] == name:
            r[1] += done
            r[2] += total
            return
    rows.append([name, done, total])
    rows.sort(key=lambda r: r[0] == OTHER)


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

    # Every recording of a tower / hero in any set (by name token), matched per
    # website/regression_matched.txt ("<set> <name>" lines from compare.sh).
    mpath = os.path.join(HERE, "regression_matched.txt")
    matched = set(tuple(l.split()[:2]) for l in open(mpath, encoding="utf-8") if len(l.split()) >= 2) if os.path.exists(mpath) else set()
    allrec = []
    for d in sorted(reg) + ["hero_new", "hero_open"]:
        for f in files(d):
            nm = os.path.basename(f)[:-4]
            allrec.append((d, nm, set(nm.lower().split("_"))))
    allrec = list({(d, nm): (d, nm, tk) for d, nm, tk in allrec}.values())

    # A recording counts for a tower / hero only when no other tower or hero is in its name: a
    # combo (cmb0174_dart_boomerang_super_mermonkey) that differs says nothing about which of them
    # is wrong, and the combo sets have their own rows.
    entity_keys = [set([k for k in sets if not k.endswith("_open")] + ALIAS.get(name, [])) for name, sets in TOWERS]
    entity_keys += [{key} for _, key in HEROES]

    def by_token(keys):
        keys = set(keys)
        others = set().union(*(e for e in entity_keys if not (e & keys))) - keys
        hit = [(d, nm) for d, nm, tk in allrec if tk & keys and not tk & others]
        return sum(1 for d, nm in hit if (d, nm) in matched and not d.endswith("_open") and d != "hero_new"), len(hit)

    sections = [["Towers", [[name, *by_token([k for k in sets if not k.endswith("_open")] + ALIAS.get(name, []))] for name, sets in TOWERS]]]
    sections.append(["Heroes", [[name, *by_token([key])] for name, key in HEROES]])
    # Every other set the regression ran, grouped by what it tests (GROUPS: first matching rule wins).
    tower_sets = {k for _, ks in TOWERS for k in ks} | {k for _, k in HEROES} | set(ALIAS_SETS)
    groups = {}
    for k in sorted(reg):
        if k in tower_sets or k.startswith("_") or k.endswith("_old") or "_old_" in k or "probe" in k:
            continue
        n_done, n_tot = count([k])
        if not n_tot:
            continue
        title = next((t for t, rx in GROUPS if re.search(rx, k)), "Other checks")
        add_row(groups.setdefault(title, []), k, n_done, n_tot)
    for title, _ in GROUPS + [("Other checks", "")]:
        if title in groups:
            sections.append([title, groups[title]])
    # Totals over unique recordings (the Towers / Heroes rows overlap the other sections).
    seen = {}
    for k in reg:
        if k.startswith("_") or k.endswith("_old") or "_old_" in k or "probe" in k:
            continue
        for f in files(k):
            nm = os.path.basename(f)[:-4]
            seen[(k, nm)] = (k, nm) in matched and not k.endswith("_open")
    data_totals = [sum(seen.values()), len(seen)]
    path = os.path.join(HERE, "progress.json")
    data = json.load(open(path, encoding="utf-8"))
    data["sections"] = sections
    data["totals"] = data_totals
    data.pop("towers", None)
    data["updated"] = datetime.date.today().isoformat()
    data["_how"] = ("python website/count_progress.py (recording counts + website/regression_last.txt), then "
                    "python website/build_progress.py. Sections: recorded scenarios that match the real game frame by "
                    "frame / all recorded. Areas: rough estimates out of 10.")
    if len(seen) < len(reg):
        sys.exit("count_progress: only %d recordings for %d regression sets (the recordings live on the Mac): "
                 "run it there; progress.json left unchanged" % (len(seen), len(reg)))
    json.dump(data, open(path, "w", encoding="utf-8"), indent=2)
    for title, rows in sections:
        print(title, sum(r[1] for r in rows), "/", sum(r[2] for r in rows))


if __name__ == "__main__":
    main()

"""Single-player gap hunt: recordings aimed at what the tier, type and map sets don't reach.
Writes tools/mod/scenarios/gaps/<family>/*.json (record with TYPES_DIR=gaps tools/mod/record_types.sh;
the Mac sets are pending/gaps_<family>).

  abil    every ability tier (4xx/5xx of each path, read from game.json) and every hero at level 20:
          forced at frame 1 (round 40's MOAB still at the entrance: nothing in range), forced mid-MOAB
          (frame 900), forced at round 41's start (the round-start path), two copies cast on the
          same frame (shared or separate effects), and cast then the tower sold 60 frames later
          (what an active ability does once its tower is gone).
  target  each tower's 3xx / 03x / 003 with Last, Close and Strong targeting on Muddy Puddles
          (four tracks crossing) in round 49's mixed wave.
  los     five towers whose shots meet the map differently (Tack radial, Bomb projectile,
          Boomerang curve, Wizard guided magic, Ninja seeking) on every map, round 40.
  midact  mid-round actions on towers that leave things behind: sold at frame 600, two upgrades
          on consecutive frames, and a support sold while its buffed neighbour fights.
  stack   eight primaries beside buff combinations (Jungle Drums, Primary Training, two villages,
          Berserker Brew, Stronger Stimulant, Drums + Brew, Homeland Defense cast, Monkey Town)
          against round 63.
  play    a scripted real-cash game on 20 maps (Medium, normal start cash): towers bought and
          upgraded at round starts from round 1 to 60, cash and income checked every frame.
"""
import json, os, glob, re
HERE = os.path.dirname(os.path.abspath(__file__))
D = os.path.join(HERE, "scenarios")
OUT = os.path.join(D, "gaps")
REPO = os.path.dirname(os.path.dirname(HERE))
G = json.load(open(os.path.join(REPO, "local_extracted", "game", "game.json"), encoding="utf-8"))
SPOT = (-112.815414, -30.9)
BESIDE = (-96.815414, -30.9)
BESIDE2 = (-112.815414, -14.9)
SEED = 777125
n = 0


def put(fam, s):
    global n
    s.setdefault("seed", SEED)
    s.setdefault("quit", True)
    s.setdefault("difficulty", "Hard")
    s.setdefault("mode", "Clicks")
    s.setdefault("cash", 10000000)
    s.setdefault("spec_index", True)
    d = os.path.join(OUT, fam); os.makedirs(d, exist_ok=True)
    json.dump(s, open(os.path.join(d, s["name"] + ".json"), "w")); n += 1


# Where each tower stands in its own tier scenarios (water towers on their water map).
spots = {}
for f in sorted(glob.glob(os.path.join(D, "*_[0-5][0-5][0-5].json"))):
    if not re.match(r"^[a-z]+_[0-5]{3}[.]json$", os.path.basename(f)):
        continue
    s = json.load(open(f))
    if not s.get("towers"):
        continue
    t = s["towers"][0]
    base = t["id"].split("-")[0]
    pre = os.path.basename(f).rsplit("_", 1)[0]
    if base not in spots or (s["map"] == "Tutorial" and spots[base][0] != "Tutorial"):
        spots[base] = (s["map"], t["x"], t["y"], pre)
land = {b for b, v in spots.items() if v[0] == "Tutorial" and abs(v[1] - SPOT[0]) < 0.01 and abs(v[2] - SPOT[1]) < 0.01}

# ---- abil
for tw, v in G["tower_tiers"].items():
    if v.get("hero") or tw not in spots:
        continue
    mp, x, y, pre = spots[tw]
    for tk, t in sorted(v["tiers"].items()):
        if not t.get("abilities") or tk.count("0") != 2 or max(tk) < "4":
            continue
        tid = f"{tw}-{tk}"
        for ai, a in enumerate(t["abilities"][:2]):
            # (By index, in the tower's ability order: the display name often isn't part of the model name.)
            tag = f"{pre}_{tk}_a{ai}"
            base = dict(map=mp, round=40, frames=1500, ability_auto=False)
            tower = lambda ab, **k: dict(id=tid, x=x, y=y, abilities=ab, **k)
            put("abil", dict(base, name=f"{tag}_early", towers=[tower([dict(frame=1, index=ai, force=True)])]))
            put("abil", dict(base, name=f"{tag}_moab", towers=[tower([dict(frame=900, index=ai, force=True)])]))
            put("abil", dict(base, name=f"{tag}_rstart", round=40, frames=3600, until_round=41,
                             towers=[tower([dict(round=41, index=ai, force=True)])]))
            put("abil", dict(base, name=f"{tag}_sold", towers=[tower([dict(frame=900, index=ai, force=True)], sell_frame=960)]))
            if tw in land:
                put("abil", dict(base, name=f"{tag}_twin", towers=[tower([dict(frame=900, index=ai, force=True)]),
                                                                    dict(id=tid, x=BESIDE[0], y=BESIDE[1], abilities=[dict(frame=900, index=ai, force=True)])]))
for f in sorted(glob.glob(os.path.join(D, "types", "t42", "*_l20_t42.json"))):
    s = json.load(open(f))
    h = s["towers"][0]
    pre = os.path.basename(f).split("_l20")[0]
    for ai in range(2):
        tag = f"{pre}_l20_a{ai}"
        base = {k: v for k, v in s.items() if k not in ("name", "towers", "round", "frames", "ability_auto")}
        base.update(round=40, frames=1500, ability_auto=False)
        hero = lambda ab, **k: dict(h, abilities=ab, **k)
        put("abil", dict(base, name=f"{tag}_early", towers=[hero([dict(frame=1, index=ai, force=True)])]))
        put("abil", dict(base, name=f"{tag}_moab", towers=[hero([dict(frame=900, index=ai, force=True)])]))
        put("abil", dict(base, name=f"{tag}_rstart", frames=3600, until_round=41, towers=[hero([dict(round=41, index=ai, force=True)])]))
        put("abil", dict(base, name=f"{tag}_sold", towers=[hero([dict(frame=900, index=ai, force=True)], sell_frame=960)]))

# ---- target (Muddy Puddles, land towers that aim)
mud = json.load(open(os.path.join(D, "full140", "full_muddypuddles.json")))["towers"][0]
# Tiers without that targeting mode (the game refuses it: the recorder fails at frame 0 and quits
# to the menu before the game loads, which left an intro popup blocking the next scenario).
NO_MODE = {'ice_030_last', 'ice_030_strong', 'ice_300_last', 'ice_300_strong', 'spike_003_close', 'spike_003_last', 'spike_003_strong', 'spike_030_close', 'spike_030_last', 'spike_030_strong', 'spike_300_close', 'spike_300_last', 'spike_300_strong', 'tack_003_last', 'tack_003_strong', 'tack_030_last', 'tack_030_strong', 'tack_300_last', 'tack_300_strong'}
AIMLESS = {"BananaFarm", "MonkeyVillage", "HeliPilot", "MonkeyAce", "MortarMonkey", "DartlingGunner", "Skywarden"}
for tw in sorted(land - AIMLESS):
    if tw not in G["tower_tiers"]:
        continue
    pre = spots[tw][3]
    for tk in ("300", "030", "003"):
        for mode in ("Last", "Close", "Strong"):
            if f"{pre}_{tk}_{mode.lower()}" in NO_MODE:
                continue
            put("target", dict(name=f"{pre}_{tk}_{mode.lower()}", map="MuddyPuddles", round=49, frames=3600, ability_auto=True,
                               towers=[dict(id=f"{tw}-{tk}", x=mud["x"], y=mud["y"], target=mode)]))

# ---- los (every map, the all-rounds run's spot)
for f in sorted(glob.glob(os.path.join(D, "full140", "*.json"))):
    s = json.load(open(f)); t = s["towers"][0]; m = s["map"]
    for tid, short in (("TackShooter-200", "tack"), ("BombShooter-200", "bomb"), ("BoomerangMonkey-200", "boomer"),
                       ("WizardMonkey-200", "wizard"), ("NinjaMonkey-200", "ninja")):
        put("los", dict(name=f"{m.lower()}_{short}", map=m, round=40, frames=3600, ability_auto=True,
                        towers=[dict(id=tid, x=t["x"], y=t["y"])]))

# ---- midact
LEAVES = ["SpikeFactory-300", "SpikeFactory-003", "EngineerMonkey-200", "EngineerMonkey-030", "HeliPilot-200", "MonkeyAce-200",
          "MortarMonkey-300", "BananaFarm-200", "GlueGunner-300", "IceMonkey-030", "WizardMonkey-030", "Druid-030",
          "DartlingGunner-030", "NinjaMonkey-003", "BombShooter-003", "TackShooter-030", "SniperMonkey-030",
          "BeastHandler-300", "Desperado-030", "Bloonscrapper-030", "Skywarden-030", "BoomerangMonkey-003"]
for tid in LEAVES:
    tw, tk = tid.split("-")
    if tw not in spots:
        continue
    mp, x, y, pre = spots[tw]
    put("midact", dict(name=f"{pre}_{tk}_sold", map=mp, round=40, frames=1800, ability_auto=True,
                       towers=[dict(id=tid, x=x, y=y, sell_frame=600)]))
    path = [i for i, c in enumerate(tk) if c != "0"][0]
    put("midact", dict(name=f"{pre}_{tk}_up2", map=mp, round=40, frames=1800, ability_auto=True,
                       towers=[dict(id=tid, x=x, y=y, upgrades=[dict(frame=600, path=path), dict(frame=601, path=path)])]))
    other = (path + 1) % 3
    put("midact", dict(name=f"{pre}_{tk}_cross", map=mp, round=40, frames=1800, ability_auto=True,
                       towers=[dict(id=tid, x=x, y=y, upgrades=[dict(frame=600, path=other), dict(frame=601, path=other)])]))
SUPPORTS = [("MonkeyVillage-020", 33, "radar"), ("MonkeyVillage-030", 28, "mib"), ("Alchemist-200", 28, "acid"),
            ("MonkeyVillage-200", 40, "drums"), ("Alchemist-300", 40, "brew")]
for sid, rnd, short in SUPPORTS:
    for tid in ("DartMonkey-200", "TackShooter-200", "BoomerangMonkey-200", "SuperMonkey-200"):
        put("midact", dict(name=f"{short}_sold_{tid.split('-')[0].lower()}", map="Tutorial", round=rnd, frames=1800,
                           towers=[dict(id=sid, x=BESIDE[0], y=BESIDE[1], sell_frame=600), dict(id=tid, x=SPOT[0], y=SPOT[1])]))

# ---- stack
PRIM = ["DartMonkey-302", "BombShooter-302", "TackShooter-302", "BoomerangMonkey-302", "SniperMonkey-302",
        "WizardMonkey-302", "NinjaMonkey-302", "SuperMonkey-302"]
COMBOS = {
    "drums": [("MonkeyVillage-200", BESIDE)],
    "training": [("MonkeyVillage-300", BESIDE)],
    "twovillage": [("MonkeyVillage-200", BESIDE), ("MonkeyVillage-200", BESIDE2)],
    "brew": [("Alchemist-300", BESIDE)],
    "stimulant": [("Alchemist-400", BESIDE)],
    "drumsbrew": [("MonkeyVillage-200", BESIDE), ("Alchemist-300", BESIDE2)],
    "homeland": [("MonkeyVillage-050", BESIDE)],
    "town": [("MonkeyVillage-004", BESIDE)],
}
for tid in PRIM:
    for cn, sup in COMBOS.items():
        towers = [dict(id=s, x=p[0], y=p[1]) for s, p in sup]
        if cn == "homeland":
            towers[0]["abilities"] = [dict(frame=600, index=0, force=True)]
        towers.append(dict(id=tid, x=SPOT[0], y=SPOT[1]))
        put("stack", dict(name=f"{tid.split('-')[0].lower()}_{cn}", map="Tutorial", round=63, frames=3600,
                          ability_auto=(cn != "homeland"), towers=towers))

# ---- play: real cash, Medium, rounds 1-60, buys at round starts (all at the map's one spot).
PLAN = [  # (round, action, tower index or id, path)
    (1, "place", "DartMonkey"), (3, "up", 0, 1), (5, "up", 0, 1), (7, "place", "BananaFarm"),
    (9, "up", 1, 0), (11, "up", 1, 0), (13, "place", "BombShooter"), (15, "up", 2, 1), (17, "up", 0, 2),
    (19, "up", 2, 1), (21, "up", 1, 2), (23, "place", "NinjaMonkey"), (25, "up", 3, 0), (27, "up", 3, 0),
    (29, "up", 1, 2), (31, "up", 2, 1), (33, "up", 3, 0), (35, "place", "MonkeyVillage"), (36, "up", 4, 1),
    (37, "up", 4, 1), (39, "up", 0, 1), (41, "up", 2, 1), (43, "place", "SuperMonkey"), (45, "up", 5, 0),
    (47, "up", 5, 0), (49, "up", 5, 0), (52, "up", 1, 0), (55, "up", 5, 2), (58, "up", 5, 2),
]
PLAY_MAPS = ["Tutorial", "Logs", "MuddyPuddles", "Cubism", "Bloonarius", "Quad", "DarkCastle", "Sanctuary",
             "Ravine", "FloodedValley", "Infernal", "BloodyPuddles", "Workshop", "Spillway", "CargoDistrict",
             "MiddleOfTheRoad", "Geared", "Erosion", "TrickyTracks", "LuminousCove"]
fullspot = {json.load(open(f))["map"]: json.load(open(f))["towers"][0] for f in glob.glob(os.path.join(D, "full140", "*.json"))}
for m in PLAY_MAPS:
    if m not in fullspot:
        continue
    p = fullspot[m]
    towers = []
    for step in PLAN:
        if step[1] == "place":
            towers.append(dict(id=step[2], x=p["x"], y=p["y"], place_round=step[0], upgrades=[], **{"checked": True}))
    for step in PLAN:
        if step[1] == "up":
            towers[step[2]]["upgrades"].append(dict(frame=0, round=step[0], path=step[3]))
    towers[0]["place_round"] = 0
    put("play", dict(name=f"play_{m.lower()}", map=m, difficulty="Medium", mode="Standard", round=1, until_round=60,
                     frames=400000, cash=-1, ability_auto=True, towers=towers))
# ---- boss: every boss's first tier against each tier 5 (each path) and each level-20 hero, from
# round 40 (the boss's own abilities: stuns, buff drains, shields, armour, heat, skull phases).
BOSSES = ["Bloonarius", "Lych", "Vortex", "Dreadbloon", "Phayze", "Blastapopoulos"]
for boss in BOSSES:
    for tw, v in G["tower_tiers"].items():
        if v.get("hero") or tw not in spots:
            continue
        mp, x, y, pre = spots[tw]
        for tk in ("500", "050", "005"):
            if tk not in v["tiers"]:
                continue
            put("boss", dict(name=f"{boss.lower()}_{pre}_{tk}", map=mp, difficulty="Medium", mode="Standard", round=40,
                             frames=3600, ability_auto=True, boss=boss, towers=[dict(id=f"{tw}-{tk}", x=x, y=y)]))
    for f in sorted(glob.glob(os.path.join(D, "types", "t42", "*_l20_t42.json"))):
        hs = json.load(open(f))
        pre = os.path.basename(f).split("_l20")[0]
        base = {k: v for k, v in hs.items() if k not in ("name", "round", "frames", "difficulty", "mode")}
        put("boss", dict(base, name=f"{boss.lower()}_{pre}_l20", map=hs["map"], difficulty="Medium", mode="Standard",
                         round=40, frames=3600, ability_auto=True, boss=boss))
print(n)

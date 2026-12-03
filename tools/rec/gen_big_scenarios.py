"""Large scenario families for broad coverage (docs/dev/research/recording-rules.md).

    python tools/rec/gen_big_scenarios.py            # dry run: counts per family
    python tools/rec/gen_big_scenarios.py --write    # tools/mod/scenarios/{mp,rt,lg,md,hr}_*.json
                                                     # and tools/update/big_scenarios.txt (names)

  mp_<map>_{dart,mortar,sub}  every map, one fixed scenario per kind of tower (ground line tower,
                              area tower, water tower where the map has water): the map changes the
                              sim only through track, areas and start, so these compare maps
  rt_NNNN   random complex teams: 8-14 towers in legal upgrade states (supports and water towers
            only where they fit), 0-2 heroes at random levels, a random map, round 40-90,
            3500-5000 frames (CHIMPS-style Clicks mode; never past round 100)
  lg_NN     long runs: 10 mixed towers, 9000 frames from round 1 / 20 / 50 / 70
  md_*      other game modes (Reverse, DoubleMoabHealth, Apopalypse, Deflation, HalfCash,
            Impoppable) with a fixed mixed team
  hr_*      hero extras beyond hero_levels: levels 5 / 10 / 15 / 20 with a supporting team, and
            three maps of different shapes; double for the complex heroes (Corvus, Geraldo)
Everything is seeded by name, so reruns write the same files. Needs the map dumps SimRecorder wrote
to the game's UserData/SimRecorder (<Map>.map). Untested until recorded: expect some placements,
mode names or boss/ability timings to need a second pass.
"""
import json
import math
import os
import random
import sys
import hashlib

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "tools", "mod"))
import gen_map_scenarios as gm  # noqa: E402
sys.path.insert(0, os.path.join(ROOT, "tools", "rec"))
import gen_state_scenarios as gs  # noqa: E402

SCEN = os.path.join(ROOT, "tools/mod/scenarios")
GAME = os.environ.get("RRBTD6_GAME_JSON") or os.path.join(ROOT, "local_extracted/game/game.json")
DUMPS = os.environ.get("RRBTD6_MAPDUMPS") or "C:/Program Files (x86)/Steam/steamapps/common/BloonsTD6/UserData/SimRecorder"
WATER = {"MonkeySub", "MonkeyBuccaneer", "Mermonkey"}
SUPPORT = ["MonkeyVillage", "Alchemist", "BananaFarm"]
COMPLEX = {"Corvus", "Geraldo"}


def seed_of(name):
    return int(hashlib.sha1(name.encode()).hexdigest()[:7], 16)


def spots(mapname, water):
    """Candidate positions (greedy, >= 14 apart) near the map's track: land, or water (area type 1)."""
    areas, paths = gm.load(os.path.join(DUMPS, mapname + ".map"))
    gm.apply_logic(areas, mapname.lower(), 40)
    pts = [q for p in paths for q in p][::3]
    if not pts:
        return []
    out = []
    cand = []
    for gx in range(-140, 141, 4):
        for gy in range(-106, 107, 4):
            p = (float(gx), float(gy))
            d = min(math.hypot(q[0] - p[0], q[1] - p[1]) for q in pts)
            if 10 <= d <= 45:
                cand.append((d, p))
    cand.sort()
    for d, p in cand:
        if water:
            a = gm.area_at(p, areas)
            ok = a is not None and a["type"] == 1 and abs(p[0]) < 144 and abs(p[1]) < 110
        else:
            ok = gm.placeable(p, areas)
        if ok and all(math.hypot(p[0] - q[0], p[1] - q[1]) >= 14 for q in out):
            out.append(p)
    return out


def sc(name, mapname, towers, rnd, frames, mode="Clicks", **kw):
    d = {"name": name, "map": mapname, "difficulty": "Hard", "mode": mode, "round": rnd, "frames": frames,
         "quit": True, "cash": 10000000, "seed": seed_of(name), "towers": towers}
    d.update(kw)
    return d


def tower(tid, p, **kw):
    d = {"id": tid, "x": round(p[0], 3), "y": round(p[1], 3)}
    d.update(kw)
    return d


def main():
    g = json.load(open(GAME, encoding="utf-8"))
    towers = sorted(k for k, v in g["tower_tiers"].items() if not v.get("hero") and "tiers" in v)
    heroes = [h["id"] for h in g["heroes"]]
    maps = [m["id"] for m in json.load(open(os.path.join(os.path.dirname(GAME), "..", "data", "mapset.json")))]
    maps = [m for m in maps if os.path.exists(os.path.join(DUMPS, m + ".map"))]
    sp = {m: spots(m, False) for m in maps}
    wsp = {m: spots(m, True) for m in maps}
    states = gs.states()
    out = []
    # mp_: one fixed scenario per kind of tower on every map
    for m in maps:
        s, w = sp[m], wsp[m]
        if s:
            out.append(sc(f"mp_{m.lower()}_dart", m, [tower("DartMonkey-205", s[0])], 40, 3600))
            out.append(sc(f"mp_{m.lower()}_mortar", m, [tower("MortarMonkey-420", s[0])], 40, 3600))
        if w:
            out.append(sc(f"mp_{m.lower()}_sub", m, [tower("MonkeySub-520", w[0])], 40, 3600))
    # rt_: random complex teams
    for i in range(700):
        name = f"rt_{i:04d}"
        r = random.Random(seed_of(name))
        m = r.choice(maps)
        s, w = list(sp[m]), list(wsp[m])
        if len(s) < 6:
            continue
        r.shuffle(s)
        r.shuffle(w)
        n = r.randint(8, 14)
        team = []
        pool = [t for t in towers if t not in WATER and t not in SUPPORT]
        for _ in range(n):
            if w and r.random() < 0.12:
                t = r.choice(sorted(WATER))
                p = w.pop()
            else:
                t = r.choice(pool + SUPPORT[:2])
                if not s:
                    break
                p = s.pop()
            st = r.choice(states)
            team.append(tower(f"{t}-{st}", p))
        for h in r.sample(heroes, r.choice([0, 1, 1, 2])):
            if s:
                team.append(tower(h, s.pop(), level=r.randint(3, 20)))
        out.append(sc(name, m, team, r.randint(40, 90), r.choice([3500, 4000, 4500, 5000]), ability_auto=True))
    # lg_: long runs from several start rounds
    for i in range(100):
        name = f"lg_{i:02d}"
        r = random.Random(seed_of(name))
        m = r.choice(maps)
        s = list(sp[m])
        if len(s) < 10:
            continue
        r.shuffle(s)
        team = [tower(f"{r.choice([t for t in towers if t not in WATER])}-{r.choice(states)}", s.pop()) for _ in range(10)]
        out.append(sc(name, m, team, [1, 20, 50, 70][i % 4], 9000, ability_auto=True))
    # md_: other game modes
    base_team = ["DartMonkey-205", "SuperMonkey-500", "BombShooter-420", "MonkeyAce-502", "WizardMonkey-025",
                 "Druid-052", "MonkeyVillage-320", "SniperMonkey-024"]
    for mode in ("Reverse", "DoubleMoabHealth", "Apopalypse", "Deflation", "HalfCash", "Impoppable"):
        for m in ("Tutorial", "Cargo", "Ravine", "Quad"):
            if m not in sp or len(sp[m]) < 8:
                continue
            out.append(sc(f"md_{mode.lower()}_{m.lower()}", m, [tower(t, sp[m][i]) for i, t in enumerate(base_team)],
                          30, 3600, mode=mode))
    # hr_: hero extras
    support = ["SuperMonkey-500", "BombShooter-420", "MonkeyVillage-320"]
    for h in heroes:
        reps = 2 if h in COMPLEX else 1
        for rep in range(reps):
            for lvl in (5, 10, 15, 20):
                name = f"hr_{h.lower()}_l{lvl}_team" + (f"{rep + 1}" if reps > 1 else "")
                s = sp["Tutorial"] if "Tutorial" in sp else []
                if len(s) < 4:
                    continue
                out.append(sc(name, "Tutorial", [tower(h, s[rep], level=lvl)] + [tower(t, s[i + 2]) for i, t in enumerate(support)],
                              60, 4200, ability_auto=True))
        for m in ("Cargo", "Ravine", "Quad"):
            if m in sp and sp[m]:
                out.append(sc(f"hr_{h.lower()}_{m.lower()}_l15", m, [tower(h, sp[m][0], level=15)], 50, 3600, ability_auto=True))
    fam = {}
    for d in out:
        k = d["name"].split("_")[0]
        fam[k] = fam.get(k, 0) + 1
    print("big scenarios by family:", dict(sorted(fam.items())), "total", len(out))
    if "--write" in sys.argv:
        names = []
        for d in out:
            p = os.path.join(SCEN, d["name"] + ".json")
            if not os.path.exists(p):
                json.dump(d, open(p, "w", encoding="utf-8"))
                names.append(d["name"])
        open(os.path.join(ROOT, "tools/update/big_scenarios.txt"), "w").write("\n".join(names) + "\n")
        print(f"wrote {len(names)} scenarios; names in tools/update/big_scenarios.txt")


if __name__ == "__main__":
    main()

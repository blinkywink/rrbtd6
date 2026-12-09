"""Extra scenarios beyond the upgrade states: hard ones, edge cases, interaction stacks.

    python tools/rec/gen_extra_scenarios.py            # dry run: counts per family
    python tools/rec/gen_extra_scenarios.py --write    # writes tools/mod/scenarios/x_*.json and
                                                       # tools/update/extra_scenarios.txt (names)

Families (all on Tutorial, Hard, Clicks, 10M cash, pinned seeds, never near a game's last round):
  x_stack_*   4 identical top-tier towers of one kind, abilities auto-fired, round 70
  x_buff_*    one top tower + Village 3-2-0 + Alchemist 4-2-0 beside it, round 60 (buff stacking)
  x_boss_*    a boss event (each boss, normal and elite) against 8 mixed top-tier towers
  x_hero_*    each hero at level 20 with three top towers, round 60
  x_chain_*   a tower placed at base, then upgraded mid-round through two paths (upgrade timing)
  x_sell_*    a tower sold while its projectiles are in flight (sell / refund / lingering shots)
  x_edge_*    placement edge cases (off track, on track, on top of each other, forced)
Reads game.json for tower and hero ids; local data only.
"""
import hashlib
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
GAME = os.environ.get("RRBTD6_GAME_JSON") or os.path.join(ROOT, "local_extracted/game/game.json")
X0, Y0 = -112.815414, -30.9
BOSSES = ["Bloonarius", "Lych", "Vortex", "Dreadbloon", "Phayze", "Blastapopoulos"]
# Towers that need a partner or an ability to show anything are still placed alone here; the
# interaction scenarios (x_buff_*) cover the partners.
SKIP_SELL = {"BananaFarm", "MonkeyVillage", "Alchemist"}


def pos(i):
    return X0 + 16 * (i % 4), Y0 - 16 * (i // 4)


def seed_of(name):
    return int(hashlib.sha1(name.encode()).hexdigest()[:7], 16)


def base(name, rnd, frames, towers, **kw):
    sc = {"name": name, "map": "Tutorial", "difficulty": "Hard", "mode": "Clicks", "round": rnd,
          "frames": frames, "quit": True, "cash": 10000000, "seed": seed_of(name), "towers": towers}
    sc.update(kw)
    return sc


def tw(i, tid, **kw):
    x, y = pos(i)
    d = {"id": tid, "x": round(x, 6), "y": round(y, 6)}
    d.update(kw)
    return d


def build(towers, heroes):
    out = []
    tops = {t: t + "-500" for t in towers}
    for t in towers:
        s = t.lower()
        out.append(base(f"x_stack_{s}", 70, 4000, [tw(i, tops[t]) for i in range(4)], ability_auto=True))
        out.append(base(f"x_buff_{s}", 60, 4200,
                        [tw(0, tops[t]), tw(1, "MonkeyVillage-320"), tw(4, "Alchemist-420")], ability_auto=True))
        # two upgrade paths mid-round: path 0 five times, path 1 twice (frames 60, 120, ...)
        ups = [{"frame": 60 + 60 * k, "path": 0} for k in range(5)] + [{"frame": 420 + 60 * k, "path": 1} for k in range(2)]
        out.append(base(f"x_chain_{s}", 40, 3000, [tw(0, t + "-000", upgrades=ups)]))
        if t not in SKIP_SELL:
            out.append(base(f"x_sell_{s}", 40, 1800, [tw(0, t + "-500", sell_frame=200)]))
    mix = [tops[t] for t in ("DartMonkey", "SuperMonkey", "MonkeyAce", "SniperMonkey", "WizardMonkey",
                             "BombShooter", "MonkeySub", "IceMonkey") if t in tops]
    for b in BOSSES:
        for elite in (False, True):
            # Round 40: BossGameData.DefaultSpawnRounds 39, 59, ... (indices); at 38 no boss came in 3600 frames.
            out.append(base(f"x_boss_{b.lower()}{'_elite' if elite else ''}", 40, 3600,
                            [tw(i, tid) for i, tid in enumerate(mix)], boss=b, boss_elite=elite))
    top3 = [tops[t] for t in ("DartMonkey", "SuperMonkey", "BombShooter") if t in tops]
    for h in heroes:
        out.append(base(f"x_hero_{h.lower()}", 60, 4200,
                        [dict(tw(0, h), level=20)] + [tw(i + 1, tid) for i, tid in enumerate(top3)], ability_auto=True))
    d = tops.get("DartMonkey", "DartMonkey-500")
    out.append(base("x_edge_ontrack", 20, 1800, [{"id": d, "x": -40.0, "y": 14.0}]))
    out.append(base("x_edge_offmap", 20, 1800, [{"id": d, "x": 900.0, "y": 900.0}]))
    out.append(base("x_edge_stacked", 20, 1800, [{"id": d, "x": X0, "y": Y0} for _ in range(4)]))
    out.append(base("x_edge_corner", 20, 1800, [{"id": d, "x": -300.0, "y": -150.0}, {"id": d, "x": 300.0, "y": 150.0}]))
    out.append(base("x_edge_camo", 40, 1800, [tw(0, d, camo=True), tw(1, d, flip=True)]))
    out.append(base("x_edge_lateplace", 40, 1800, [tw(0, d, place_frame=600), tw(1, d, place_frame=1200)]))
    return out


def main():
    g = json.load(open(GAME, encoding="utf-8"))
    towers = sorted(k for k, v in g["tower_tiers"].items() if not v.get("hero") and "tiers" in v)
    heroes = [h["id"] for h in g["heroes"]]
    scs = build(towers, heroes)
    fam = {}
    for sc in scs:
        k = sc["name"].split("_")[1]
        fam[k] = fam.get(k, 0) + 1
    print("scenarios by family:", dict(sorted(fam.items())), "total", len(scs))
    if "--write" in sys.argv:
        names = []
        for sc in scs:
            p = os.path.join(SCEN, sc["name"] + ".json")
            if not os.path.exists(p):
                json.dump(sc, open(p, "w", encoding="utf-8"))
                names.append(sc["name"])
        open(os.path.join(ROOT, "tools/update/extra_scenarios.txt"), "w").write("\n".join(names) + "\n")
        print(f"wrote {len(names)} scenarios; names in tools/update/extra_scenarios.txt")


if __name__ == "__main__":
    main()

"""Performance comparison suite, real-game side (docs/dev/research/recording-rules.md
"Performance comparison suite" / "Perf file format"):

    python tools/rec/gen_perf_scenarios.py      # writes tools/mod/scenarios/perf_*.json (below)

  perf_normal_r1_40   long_mixed_r1's team, a normal Hard game from round 1 to round 41
  perf_fp_r150        perf_r200's paragon team, rounds 150-153 (freeplay past the blocked victory)
  perf_fp_r300        the same, rounds 300-301
  perf_t5_paragons    4 paragons + 16 tier 5s, rounds 95-99 (Medium; freeplay past round 60)
  perf_ceramic3000    a weak team and 3000 Ceramics sent at once (big bloon count)

Positions are ones earlier Tutorial scenarios placed (known legal). Perf runs: normal speed (no
speed.txt), one per launch; each ends by round, frames or all popped.
"""
import json
import math
import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")


def load(name):
    with open(os.path.join(SCEN, name + ".json")) as f:
        return json.load(f)


def write(d):
    with open(os.path.join(SCEN, d["name"] + ".json"), "w") as f:
        json.dump(d, f)
    print(d["name"], len(d["towers"]), "towers")


PERF = {"perf": True, "perf_after": 150, "quit": True, "fast": True, "lives": 1000000000.0, "frames": 1000000}

# A normal game, rounds 1-40.
d = dict(load("long_mixed_r1"))
d.update(PERF, name="perf_normal_r1_40", perf_until_round=41, perf_frames=1000000)
write(d)

# Late freeplay with the paragon team.
para = load("perf_r200")
for name, rnd, until in (("perf_fp_r150", 150, 154), ("perf_fp_r300", 300, 302)):
    d = {k: v for k, v in para.items() if not k.startswith("perf_spawn")}
    d.update(PERF, name=name, round=rnd, freeplay=True, perf_until_round=until, perf_frames=1000000)
    write(d)

# Many tier 5s + the 4 paragons.
SPOTS = [(-112.8, -30.9), (-96.8, -30.9), (-96.8, -46.9), (-2.0, 0.2), (-112.8, -46.9), (-80.8, -30.9),
         (-134.8, -46.9), (18.0, 12.2), (-26.0, 0.2), (6.0, -23.8), (-80.8, -62.9), (-128.8, -30.9),
         (-112.8, -62.9), (-12.8, -30.9), (-61.4, -28.1), (-70.0, -47.8), (-112.0, 13.9), (23.6, -41.5),
         (-90.0, 0.2), (-42.0, 24.2), (-26.5, -39.8), (-62.8, 4.5), (-76.0, 34.7), (18.0, 28.2), (94.0, -19.8),
         (-74.0, 56.2), (-34.0, -11.8), (-62.0, -11.8), (-98.0, 20.2), (-42.0, -23.8), (-62.0, 76.2),
         (-112.0, 55.4), (61.4, 2.5), (26.2, -12.1), (-62.0, -83.8), (-22.0, -19.8), (10.0, -71.8),
         (-54.0, 16.2), (-42.0, -83.8), (-42.0, 84.2), (-22.0, -95.8), (-42.0, 40.2), (-74.0, 20.2),
         (46.0, 72.2), (106.0, -59.8), (58.0, -83.8), (94.0, 20.2), (14.0, 96.2)]
T5 = ["TackShooter-520", "BombShooter-250", "IceMonkey-502", "GlueGunner-250", "SniperMonkey-520",
      "MortarMonkey-502", "DartlingGunner-250", "SuperMonkey-502", "Alchemist-502", "Druid-250",
      "SpikeFactory-025", "MonkeyVillage-250", "EngineerMonkey-502", "BananaFarm-052", "Desperado-520",
      "IceMonkey-205"]
towers = [dict(t) for t in para["towers"]]
used = [(t["x"], t["y"]) for t in towers]
free = [p for p in SPOTS if all(math.dist(p, q) >= 13 for q in used)]
assert len(free) >= len(T5), len(free)
for tid, (x, y) in zip(T5, free):
    towers.append({"id": tid, "x": x, "y": y})
d = {k: v for k, v in para.items() if not k.startswith("perf_spawn")}
d.update(PERF, name="perf_t5_paragons", round=95, freeplay=True, towers=towers, perf_until_round=100,
         perf_frames=1000000)
write(d)

# Big bloon count: a weak team, 3000 Ceramics at once.
weak = [("TackShooter-204", -2.0, 0.2), ("TackShooter-204", 18.0, 12.2), ("BombShooter-203", -26.0, 0.2),
        ("IceMonkey-203", 6.0, -23.8), ("DartMonkey-023", -12.8, -30.9)]
d = {"map": "Tutorial", "difficulty": "Medium", "mode": "Standard", "cash": 10000000000.0, "round": 1,
     "towers": [{"id": i, "x": x, "y": y} for i, x, y in weak]}
d.update(PERF, name="perf_ceramic3000", perf_spawn="Ceramic", perf_spawn_count=3000, perf_spawn_frame=60,
         perf_frames=60000)
write(d)

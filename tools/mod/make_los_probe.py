#!/usr/bin/env python3
"""Scenarios that separate candidate line-of-sight rules for Attack.GetPathSegmentsInRange
(tools/mod/scenarios/los_probe/), and a short Spillway run for SimRecorder's `node` lines.

    python -I tools/mod/make_los_probe.py <local_extracted>

For each gaps_los case the game and the clone disagree on (Covered Garden Boomerang, Encrypted
Ninja), towers are tried on a grid around the recorded spot. At each spot, every candidate rule
gives the set of path segments the tower sees:
  - the clone's rule (offset turned by the angle to the segment point);
  - the seven other sign / mirror variants of that turn;
  - the tower centre;
  - the offset without its eject height.
The spots where the clone's set differs from the most other rules are kept (placeable land only,
one tower per scenario), with the recorded spot itself. On Encrypted all the rules agree, so its
Ninja goes on a grid over its island instead. Round 40 at the gaps_los seed: the AT
lines then show which segments the game's tower takes.
"""
import itertools
import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "scenarios", "los_probe")

# (map key, scenario map, tower, range, radius, eject (x, y, z), recorded scenario spot)
CASES = [
    ("coveredgarden", "CoveredGarden", "BoomerangMonkey-200", 43.0, 7.0, (-3.47, 8.52, 7.0), (-18.0, 48.0)),
    ("encrypted", "Encrypted", "NinjaMonkey-200", 40.0, 6.0, (-2.7, 12.1, 4.56), (0.0, -24.0)),
]
SEED = 777125


def inside(p, poly):
    x, y = p
    c = False
    for i in range(len(poly)):
        (x1, y1), (x2, y2) = poly[i][:2], poly[i - 1][:2]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def cross(p1, p2, p3, p4):
    d = (p2[0] - p1[0]) * (p4[1] - p3[1]) - (p2[1] - p1[1]) * (p4[0] - p3[0])
    if d == 0:
        return False
    t = ((p3[0] - p1[0]) * (p4[1] - p3[1]) - (p3[1] - p1[1]) * (p4[0] - p3[0])) / d
    u = ((p3[0] - p1[0]) * (p2[1] - p1[1]) - (p3[1] - p1[1]) * (p2[0] - p1[0])) / d
    return 0 <= t <= 1 and 0 <= u <= 1


def main():
    root = sys.argv[1]
    os.makedirs(OUT, exist_ok=True)
    made = []
    for key, mapname, tower, rng, rad, ej, spot in CASES:
        m = json.load(open(os.path.join(root, "maps", key, "map.json"), encoding="utf-8"))
        areas = [a for a in m["areas"] if not a.get("isDisabled")]

        def stand_z(p):
            hs = [a["height"] for a in areas if a["type"] == 2 and inside(p, a["points"])
                  and not any(inside(p, h) for h in a.get("holes", []))]
            return max(hs, default=0.0)

        def clear(a, b, z):
            for ar in areas:
                if not ar.get("isBlocker") or ar["height"] <= z:
                    continue
                for poly in [ar["points"]] + ar.get("holes", []):
                    for j in range(len(poly)):
                        if cross(a, b, poly[j], poly[j - 1]):
                            return False
            return True

        def placeable(p):
            # Land is anything outside track (0), water (1) and unplaceable (3) areas; the tower's
            # footprint (8 points at its radius) is checked too.
            ring = [p] + [(p[0] + rad * math.cos(i * math.pi / 4), p[1] + rad * math.sin(i * math.pi / 4)) for i in range(8)]
            return not any(a["type"] in (0, 1, 3) and inside(q, a["points"]) and not any(inside(q, h) for h in a.get("holes", []))
                           for q in ring for a in areas)

        # Segment points: every 7 along each path (PathSegment, MaxSegmentSize 7).
        segs = []
        for pi, path in enumerate(m["paths"]):
            pts = path["points"]
            d, k = 0.0, 0
            for i in range(1, len(pts)):
                a, b = pts[i - 1], pts[i]
                ln = math.hypot(b[0] - a[0], b[1] - a[1])
                while ln > 0 and k * 7.0 <= d + ln:
                    t = (k * 7.0 - d) / ln
                    segs.append((pi, k, (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)))
                    k += 1
                d += ln

        def rules(pos):
            z = stand_z(pos)
            out = {}
            near = [(pi, k, q) for pi, k, q in segs if math.hypot(q[0] - pos[0], q[1] - pos[1]) <= rng + 2.0]
            for sx, sy, sr in itertools.product((1, -1), (1, -1), (1, -1)):
                vis = set()
                for pi, k, q in near:
                    a = (math.atan2(q[1] - pos[1], q[0] - pos[0]) - math.pi / 2) * sr
                    e = (sx * -ej[0], sy * ej[1])
                    r = (math.cos(a) * e[0] - math.sin(a) * e[1], math.sin(a) * e[0] + math.cos(a) * e[1])
                    if clear(pos, q, z + ej[2]) and clear((pos[0] + r[0], pos[1] + r[1]), q, z + ej[2]):
                        vis.add((pi, k))
                out[f"turn{sx:+d}{sy:+d}{sr:+d}"] = frozenset(vis)
            out["centre"] = frozenset((pi, k) for pi, k, q in near if clear(pos, q, z + ej[2]))
            out["noejectz"] = frozenset((pi, k) for pi, k, q in near if clear(pos, q, z) and clear(
                (pos[0] + math.cos(math.atan2(q[1] - pos[1], q[0] - pos[0]) - math.pi / 2) * ej[0] - math.sin(math.atan2(q[1] - pos[1], q[0] - pos[0]) - math.pi / 2) * ej[1],
                 pos[1] + math.sin(math.atan2(q[1] - pos[1], q[0] - pos[0]) - math.pi / 2) * ej[0] + math.cos(math.atan2(q[1] - pos[1], q[0] - pos[0]) - math.pi / 2) * ej[1]), q, z))
            return out

        base = (spot[0], -spot[1])  # clone frame
        scored = []
        for dx, dy in itertools.product(range(-12, 13), range(-12, 13)):
            p = (base[0] + dx, base[1] + dy)
            if not placeable(p):
                continue
            r = rules(p)
            clone = r["turn+1+1+1"]
            n = sum(1 for k, v in r.items() if v != clone)
            scored.append((n, len(set(r.values())), p))
        scored.sort(key=lambda s: (-s[0], -s[1]))
        picks, seen = [base], set()
        for n, d, p in scored:
            if len(picks) >= 6 or n == 0:
                break
            if all(math.hypot(p[0] - q[0], p[1] - q[1]) >= 4 for q in picks):
                picks.append(p)
        if key == "encrypted":
            # Every candidate rule above sees the same segments anywhere on this island (the wall is
            # far from the eject offsets), so the miss is not the offset rule: the Ninja goes on a
            # grid over the whole island instead, to show where the game's targets part from ours.
            picks = [base] + [(base[0] + dx, base[1] + dy) for dx in (-7, 7) for dy in (-9, 9)]
        for i, p in enumerate(picks):
            name = f"{key}_{tower.split('-')[0].replace('Monkey', '').lower()}_{i}"
            sc = {"name": name, "map": mapname, "round": 40, "frames": 3600, "ability_auto": True,
                  "towers": [{"id": tower, "x": float(p[0]), "y": float(-p[1])}], "seed": SEED, "quit": True,
                  "difficulty": "Hard", "mode": "Clicks", "cash": 10000000, "spec_index": True}
            json.dump(sc, open(os.path.join(OUT, name + ".json"), "w"))
            made.append((name, p))
    # Spillway: SimRecorder's map dump with the path nodes' Transform.position (`node` lines).
    sc = {"name": "spillway_nodes", "map": "Spillway", "round": 1, "frames": 120, "ability_auto": True,
          "towers": [], "seed": SEED, "quit": True, "difficulty": "Hard", "mode": "Clicks", "cash": 10000000}
    json.dump(sc, open(os.path.join(OUT, "spillway_nodes.json"), "w"))
    made.append(("spillway_nodes", None))
    for n, p in made:
        print(n, p)


main()

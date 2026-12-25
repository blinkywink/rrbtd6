"""The island of Monkey Squad (stdlib only, the same every time). mod.py runs this as it builds.

    python3 tools/mod_examples/monkey-squad/map/make_map.py [--rust]

writes assets/island/ (not in the repository):
  verts.bin, idx.bin, colors.bin, meta.json   the ground, the sea and everything that stands on them,
                                              one model with a colour per corner and no textures
  preview.png                                 the map's picture: the middle of the island from above
and assets/crate/, assets/cart/, assets/puff/: the crate a MOAB leaves, what boats ride on, and a hop's dust,
baked by tools/mod_model.py. With --rust also src/island.rs, what the sim module has to know: the coast and what can't be
walked through. (That one is in the repository: run it again after changing the layout here.)

Nothing here comes from the game. Sizes are map units: the game's screen is 300 x 232 of them. x goes
right, y up the screen, h off the ground. Light comes from the upper left, baked into the colours.
"""
import json
import math
import random
import struct
import subprocess
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "assets" / "island"
A, B = 760.0, 560.0       # the island's half width and height
ANGLES = 384              # corners along the coast
TABLE = 128               # of them in the sim's table

# The five countries: middle, how strongly it pulls, two ground colours.
MEADOW, MAPLE, SNOW, DESERT, BLOSSOM = range(5)
LANDS = [
    ((0, 0), 1.0, (118, 196, 74), (98, 178, 62)),
    ((455, 285), 1.05, (214, 170, 78), (196, 146, 62)),
    ((-455, 285), 1.05, (232, 243, 250), (206, 226, 240)),
    ((-455, -285), 1.05, (240, 212, 146), (226, 192, 122)),
    ((455, -285), 1.05, (150, 214, 118), (128, 198, 104)),
]


def coast(t):
    """How far the coast is from the middle at angle t."""
    c, s = abs(math.cos(t) / A), abs(math.sin(t) / B)
    r = 1.0 / (c ** 4 + s ** 4) ** 0.25
    return r * (1 + 0.045 * math.sin(3 * t + 1) + 0.03 * math.sin(5 * t + 2) + 0.016 * math.sin(11 * t))


def inland(x, y):
    """0 in the middle, 1 at the coast."""
    return math.hypot(x, y) / coast(math.atan2(y, x)) if x or y else 0.0


def noise(x, y, size, seed=0):
    """Smooth, 0 to 1."""
    def at(i, j):
        h = (i * 374761393 + j * 668265263 + seed * 2246822519) & 0xFFFFFFFF
        h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
        return ((h ^ (h >> 16)) & 0xFFFF) / 65535.0
    x, y = x / size, y / size
    i, j = math.floor(x), math.floor(y)
    u, v = x - i, y - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    return (at(i, j) * (1 - u) + at(i + 1, j) * u) * (1 - v) + (at(i, j + 1) * (1 - u) + at(i + 1, j + 1) * u) * v


def mix(a, b, t):
    t = min(max(t, 0.0), 1.0)
    return tuple(p + (q - p) * t for p, q in zip(a, b))


def lit(c, k):
    return tuple(min(255.0, v * k) for v in c)


def lands(x, y):
    """How much of each country there is here; they add up to 1."""
    x += 90 * (noise(x, y, 130, 1) - 0.5)
    y += 90 * (noise(x, y, 130, 2) - 0.5)
    w = [math.exp(-math.hypot(x - c[0], (y - c[1]) * 1.25) / (58 * k)) for c, k, _, _ in LANDS]
    s = sum(w)
    return [v / s for v in w]


def land(x, y):
    w = lands(x, y)
    return max(range(5), key=lambda i: w[i])


def ground(x, y):
    n = 0.65 * noise(x, y, 46, 3) + 0.35 * noise(x, y, 17, 4)
    c = [0.0, 0.0, 0.0]
    for w, (_, _, light, dark) in zip(lands(x, y), LANDS):
        m = mix(light, dark, n)
        c = [c[k] + m[k] * w for k in range(3)]
    return tuple(c)


# ---- the model ----

class Mesh:
    def __init__(self):
        self.verts, self.colors, self.idx = bytearray(), bytearray(), []
        self.n = 0

    def v(self, x, y, h, c):
        self.verts += struct.pack("<5f", x, h, y, 0.0, 0.0)
        self.colors += bytes(int(min(max(k, 0), 255) + 0.5) for k in c) + b"\xff"
        self.n += 1
        return self.n - 1

    def tri(self, a, b, c):
        self.idx += (a, b, c)

    def fan(self, x, y, h, points, c, edge=None):
        m = self.v(x, y, h, c)
        ring = [self.v(px, py, h, edge or c) for px, py in points]
        for i in range(len(ring)):
            self.tri(m, ring[i], ring[(i + 1) % len(ring)])

    def blob(self, x, y, h, rx, ry, rh, c, rnd, sides=8, rings=4, rough=0.12, top=None):
        """A lumpy ball around (x, y, h), smooth, lit from the upper left and above."""
        rows = []
        for i in range(rings + 1):
            a = math.pi * (i / rings - 0.5)
            row = []
            for k in range(sides if 0 < i < rings else 1):
                b = 2 * math.pi * (k + 0.5 * (i % 2)) / sides
                nx, ny, nh = math.cos(a) * math.cos(b), math.cos(a) * math.sin(b), math.sin(a)
                j = 1 + rnd.uniform(-rough, rough)
                shade = 0.70 + 0.34 * max(0.0, 0.62 * nh - 0.42 * nx + 0.18 * ny + 0.32)
                col = lit(mix(c, top, (nh + 0.2) * 0.9) if top else c, shade)
                row.append(self.v(x + rx * nx * j, y + ry * ny * j, max(0.0, h + rh * nh * j), col))
            rows.append(row)
        for lo, hi in zip(rows, rows[1:]):
            for k in range(sides):
                a, b = lo[k % len(lo)], lo[(k + 1) % len(lo)]
                d, e = hi[k % len(hi)], hi[(k + 1) % len(hi)]
                if a != b: self.tri(a, b, d)
                if d != e: self.tri(b, e, d)

    def cone(self, x, y, h0, h1, r0, r1, c, sides=7, top=None):
        """A trunk, a pillar, a fir's skirt: a ring at h0, a ring (or a point) at h1."""
        lo, hi = [], []
        for k in range(sides):
            b = 2 * math.pi * k / sides
            nx, ny = math.cos(b), math.sin(b)
            shade = 0.86 - 0.24 * nx + 0.06 * ny
            lo.append(self.v(x + r0 * nx, y + r0 * ny, h0, lit(c, shade * 0.9)))
            hi.append(self.v(x + r1 * nx, y + r1 * ny, h1, lit(top or c, shade * 1.08)))
        m = self.v(x, y, h1, lit(top or c, 1.1))
        for k in range(sides):
            n = (k + 1) % sides
            self.tri(lo[k], lo[n], hi[k])
            self.tri(lo[n], hi[n], hi[k])
            self.tri(hi[k], hi[n], m)

    def shadow(self, x, y, r, k=0.74):
        pts = [(x + 1.2 + r * 1.15 * math.cos(a), y - 0.8 + r * 0.9 * math.sin(a)) for a in (2 * math.pi * i / 10 for i in range(10))]
        self.fan(x + 1.2, y - 0.8, 0.48, pts, lit(ground(x, y), k), lit(ground(x, y), k + 0.08))


# Everything that stands about. `solid`: (x, y, how close anything may come).

def oak(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 8.5 * s)
    m.cone(x, y, 0, 9 * s, 2.0 * s, 1.5 * s, (122, 84, 52))
    for dx, dy, h, r in ((0, 0, 14, 7.6), (-4.2, 1.2, 11.5, 5.2), (4.2, -0.6, 11.0, 5.0), (0.6, -2.4, 10.4, 4.6)):
        m.blob(x + dx * s, y + dy * s, h * s, r * s, r * s, r * 0.86 * s, c, rnd, top=top)


def fir(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 7 * s)
    m.cone(x, y, 0, 5 * s, 1.6 * s, 1.4 * s, (108, 76, 52), 6)
    for h0, h1, r in ((3.5, 11.5, 7.2), (8.0, 16.5, 5.8), (12.5, 22.0, 4.2)):
        m.cone(x, y, h0 * s, h1 * s, r * s, 0.4 * s, c, 8, top)


def palm(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 6 * s)
    lean = rnd.uniform(-3, 3) * s
    for i in range(4):
        m.cone(x + lean * (i / 4) ** 2, y, 4 * i * s, (4 * i + 4.4) * s, (1.5 - 0.12 * i) * s, (1.35 - 0.12 * i) * s, (176, 132, 84), 6)
    tx, h = x + lean, 16.5 * s
    for k in range(7):
        a = 2 * math.pi * k / 7 + rnd.uniform(-0.2, 0.2)
        dx, dy = math.cos(a), math.sin(a)
        px, py, r = -dy, dx, 9.5 * s
        k0 = 0.86 - 0.2 * dx
        a0 = m.v(tx, y, h, lit(c, k0 * 0.9))
        a1 = m.v(tx + dx * r * 0.5 + px * 1.9 * s, y + dy * r * 0.5 + py * 1.9 * s, h + 1.4 * s, lit(top, k0))
        a2 = m.v(tx + dx * r * 0.5 - px * 1.9 * s, y + dy * r * 0.5 - py * 1.9 * s, h + 1.0 * s, lit(c, k0))
        a3 = m.v(tx + dx * r, y + dy * r, h - 3.4 * s, lit(top, k0 * 0.95))
        m.tri(a0, a1, a2)
        m.tri(a1, a3, a2)
    m.blob(tx, y - 0.8 * s, h - 1.2 * s, 1.5 * s, 1.5 * s, 1.4 * s, (128, 86, 50), rnd, 6, 3)


def cactus(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 5 * s)
    m.cone(x, y, 0, 13 * s, 2.4 * s, 2.2 * s, c, 8, top)
    m.blob(x, y, 13 * s, 2.2 * s, 2.2 * s, 2.0 * s, c, rnd, 8, 3, 0, top)
    for side, h in ((-1, 5.5), (1, 7.5)):
        ax = x + side * 4.4 * s
        m.blob(x + side * 2.8 * s, y, h * s, 2.4 * s, 1.3 * s, 1.3 * s, c, rnd, 6, 3, 0)
        m.cone(ax, y, h * s, (h + 4.5) * s, 1.3 * s, 1.2 * s, c, 6, top)
        m.blob(ax, y, (h + 4.5) * s, 1.2 * s, 1.2 * s, 1.1 * s, c, rnd, 6, 3, 0, top)
    m.blob(x + 0.4 * s, y - 0.6 * s, 15 * s, 1.1 * s, 1.1 * s, 0.7 * s, (240, 110, 150), rnd, 6, 3)


def rock(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 5.6 * s)
    m.blob(x, y, 1.6 * s, 5.2 * s, 4.4 * s, 4.2 * s, c, rnd, 7, 4, 0.2, top)
    m.blob(x + 4.0 * s, y - 2.0 * s, 0.8 * s, 2.6 * s, 2.2 * s, 2.2 * s, c, rnd, 6, 3, 0.2, top)


def bush(m, rnd, x, y, s, c, top, berries=None):
    m.shadow(x, y, 4.6 * s)
    for dx, dy, r in ((0, 0.6, 3.6), (-2.8, -0.3, 2.7), (2.8, -0.4, 2.8)):
        m.blob(x + dx * s, y + dy * s, r * 0.62 * s, r * s, r * 0.9 * s, r * 0.85 * s, c, rnd, 7, 4, 0.1, top)
    for _ in range(4 if berries else 0):
        a = rnd.uniform(3.3, 6.1)
        m.blob(x + 3.2 * s * math.cos(a), y + 2.4 * s * math.sin(a), rnd.uniform(1.5, 3.6) * s, 0.7 * s, 0.7 * s, 0.7 * s, berries, rnd, 5, 2, 0)


def stump(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 4 * s)
    m.cone(x, y, 0, 3.4 * s, 3.3 * s, 2.7 * s, c, 9, top)


def pillar(m, rnd, x, y, s, c, top):
    m.shadow(x, y, 5 * s)
    m.cone(x, y, 0, 1.6 * s, 4.2 * s, 4.0 * s, c, 8, top)
    m.cone(x, y, 1.6 * s, rnd.uniform(6, 15) * s, 3.0 * s, 2.8 * s, c, 8, top)


def tuft(m, rnd, x, y, s, c):
    for _ in range(3):
        a, lean, h = rnd.uniform(-1.2, 1.2), rnd.uniform(-1.3, 1.3), rnd.uniform(1.9, 3.5) * s
        ox = x + a
        p = [m.v(ox - 0.5 * s, y, 0.1, lit(c, 0.84)), m.v(ox + 0.5 * s, y, 0.1, lit(c, 0.84)), m.v(ox + lean, y, h, lit(c, 1.14))]
        m.tri(*p)


def flower(m, rnd, x, y, s, c):
    h = rnd.uniform(0.8, 2.2)
    pts = [(x + s * (1.25 if i % 2 else 0.6) * math.cos(a), y + s * (1.25 if i % 2 else 0.6) * math.sin(a)) for i, a in ((i, math.pi * i / 5) for i in range(10))]
    m.fan(x, y, h, pts, c, lit(c, 1.05))
    m.fan(x, y, h + 0.15, [(x + 0.4 * s * math.cos(a), y + 0.4 * s * math.sin(a)) for a in (2 * math.pi * i / 5 for i in range(5))], (255, 222, 90))


def patch(m, rnd, x, y, r, c, h):
    """A flat, uneven spot of colour."""
    n = 9
    m.fan(x, y, h, [(x + r * rnd.uniform(0.7, 1.15) * math.cos(a), y + 0.72 * r * rnd.uniform(0.7, 1.15) * math.sin(a)) for a in (2 * math.pi * i / n for i in range(n))], c)


PATHS = [(0, 455, 285), (1, -455, 285), (2, -455, -285), (3, 455, -285)]


def road(k, t):
    """A point of the road from the middle into country k's, t from 0 to 1."""
    _, x, y = PATHS[k]
    bend = math.sin(t * math.pi * 2 + k) * 46 * math.sin(math.pi * t)
    n = math.hypot(x, y)
    return x * t - y / n * bend, y * t + x / n * bend


ROAD_POINTS = [road(k, i / 60) for k in range(4) for i in range(61)]


def clear_of_road(x, y, room):
    return all((x - a) ** 2 + (y - b) ** 2 > room * room for a, b in ROAD_POINTS) and math.hypot(x, y) > 62


def build():
    m, solid = Mesh(), []
    rnd = random.Random(1212)
    # The ground and the sea: rings around the middle.
    sand, wet, foam = (246, 224, 160), (222, 190, 126), (250, 253, 255)
    shore = [(0.90, None), (0.945, sand), (0.985, sand), (0.985, wet), (1.004, wet), (1.004, foam), (1.013, foam), (1.013, (118, 214, 226)),
             (1.05, (78, 190, 220)), (1.12, (52, 160, 208)), (1.3, (36, 128, 188)), (1.9, (26, 98, 160)), (2.6, (22, 84, 142))]
    rings = [(i / 40, None) for i in range(1, 36)] + shore
    middle = m.v(0, 0, 0, ground(0, 0))
    before = None
    for t, c in rings:
        row = []
        for k in range(ANGLES):
            a = 2 * math.pi * k / ANGLES
            r = coast(a) * t * (1 + (0.006 * math.sin(a * 46) if t > 1 else 0))
            x, y = r * math.cos(a), r * math.sin(a)
            row.append(m.v(x, y, 0, c or ground(x, y)))
        for k in range(ANGLES):
            n = (k + 1) % ANGLES
            if before is None:
                m.tri(middle, row[k], row[n])
            else:
                m.tri(before[k], row[k], before[n])
                m.tri(before[n], row[k], row[n])
        before = row
    # Lines of foam further out.
    for t, span in ((1.045, 0.05), (1.085, 0.035)):
        a = 0.0
        while a < 2 * math.pi:
            size = rnd.uniform(span, 2 * span)
            steps = 7
            low, high = [], []
            for i in range(steps + 1):
                b = a + size * i / steps
                w = 0.0028 * math.sin(math.pi * i / steps)
                for row, side in ((low, -1), (high, 1)):
                    r = coast(b) * (t + side * w)
                    row.append(m.v(r * math.cos(b), r * math.sin(b), 0.15, (190, 236, 244)))
            for i in range(steps):
                m.tri(low[i], high[i], low[i + 1])
                m.tri(low[i + 1], high[i], high[i + 1])
            a += size + rnd.uniform(0.03, 0.16)

    def anywhere(limit=0.93):
        while True:
            x, y = rnd.uniform(-A, A), rnd.uniform(-B, B)
            if inland(x, y) < limit: return x, y

    # Lighter and darker spots, then the roads and the square in the middle. (Flat things lie at least 0.12 apart
    # and spots not on each other: nearer than that they flicker.)
    spots = []
    for _ in range(2200):
        (x, y), r = anywhere(0.9), rnd.uniform(5, 17)
        if any((x - p) ** 2 + (y - q) ** 2 < (1.15 * (r + s)) ** 2 for p, q, s in spots): continue
        spots.append((x, y, r))
        patch(m, rnd, x, y, r, lit(ground(x, y), rnd.choice((0.95, 0.965, 1.035, 1.05))), 0.12)
    for k in range(4):
        for width, h, tone in ((9.6, 0.24, 0.80), (7.6, 0.36, 1.0)):
            last = None
            for i in range(61):
                (x, y), (p, q) = road(k, i / 60), road(k, min(i + 1, 60) / 60)
                if i == 60: p, q = 2 * x - road(k, 59 / 60)[0], 2 * y - road(k, 59 / 60)[1]
                n = math.hypot(p - x, q - y)
                w = width * (0.82 + 0.36 * noise(i * 9, k * 77, 15, 5)) * min(1, (61 - i) / 8)
                c = lit(mix((222, 184, 122), ground(x, y), 0.22), tone)
                now = [m.v(x - (q - y) / n * w * s, y + (p - x) / n * w * s, h, c) for s in (-1, 1)]
                if last:
                    m.tri(last[0], last[1], now[0])
                    m.tri(last[1], now[1], now[0])
                last = now
    for r, h, c in ((41, 0.48, (142, 134, 124)), (39, 0.60, (206, 198, 184)), (27, 0.72, (142, 134, 124)), (26, 0.84, (216, 208, 194))):
        m.fan(0, 0, h, [(r * math.cos(a), r * math.sin(a)) for a in (2 * math.pi * i / 40 for i in range(40))], c)
    for ring, count, size in ((33, 18, 0.13), (20, 11, 0.21), (10, 6, 0.36)):
        for i in range(count):
            a0, a1 = 2 * math.pi * i / count, 2 * math.pi * (i + 1) / count - 0.035 * 33 / ring
            c = lit((206, 198, 184), rnd.uniform(0.9, 1.07))
            p = [m.v(r * math.cos(a), r * math.sin(a), 0.96, c) for r, a in ((ring - 4.4, a0), (ring + 4.4, a0), (ring + 4.4, a1), (ring - 4.4, a1), (ring + 4.6, (a0 + a1) / 2), (ring - 4.2, (a0 + a1) / 2))]
            m.tri(p[0], p[1], p[4]); m.tri(p[0], p[4], p[5]); m.tri(p[5], p[4], p[2]); m.tri(p[5], p[2], p[3])

    # The big things, not on the roads and not on each other.
    greens = ((74, 158, 60), (132, 206, 84))
    kinds = {
        MEADOW: [(oak, 0.44, *greens, 5.0), (bush, 0.34, (80, 166, 66), (138, 212, 92), 4.2), (rock, 0.12, (150, 152, 160), (196, 200, 206), 5.6), (stump, 0.10, (134, 92, 58), (214, 170, 112), 3.8)],
        MAPLE: [(oak, 0.30, (222, 104, 44), (250, 164, 62), 5.0), (oak, 0.22, (206, 64, 48), (240, 116, 62), 5.0), (bush, 0.20, (214, 142, 50), (246, 196, 86), 4.2), (stump, 0.16, (126, 84, 54), (220, 172, 112), 3.8), (rock, 0.12, (146, 134, 126), (190, 178, 166), 5.6)],
        SNOW: [(fir, 0.58, (52, 122, 104), (236, 246, 252), 4.4), (rock, 0.24, (150, 166, 186), (240, 247, 252), 5.6), (bush, 0.18, (172, 206, 222), (246, 251, 255), 4.2)],
        DESERT: [(cactus, 0.36, (84, 156, 82), (138, 198, 98), 3.6), (palm, 0.22, (70, 152, 62), (142, 206, 82), 3.0), (rock, 0.24, (198, 146, 100), (236, 194, 142), 5.6), (pillar, 0.18, (206, 178, 132), (244, 224, 180), 4.8)],
        BLOSSOM: [(oak, 0.54, (240, 142, 180), (255, 200, 220), 5.0), (bush, 0.32, (94, 176, 88), (150, 218, 112), 4.2), (rock, 0.14, (156, 158, 168), (206, 210, 216), 5.6)],
    }
    placed = []
    for _ in range(6000):
        if len(placed) >= 430: break
        x, y = anywhere(0.955)
        if not clear_of_road(x, y, 21) or any((x - a) ** 2 + (y - b) ** 2 < 27 * 27 for a, b in placed): continue
        kind = land(x, y)
        beach = inland(x, y) > 0.915
        if beach:
            if kind == SNOW: continue
            row = (palm, 1, (70, 152, 62), (142, 206, 82), 3.0) if rnd.random() < 0.7 else (rock, 1, (190, 172, 146), (232, 216, 186), 5.6)
        else:
            pick = rnd.random()
            for row in kinds[kind]:
                pick -= row[1]
                if pick <= 0: break
        make, _, c, top, size = row
        s = rnd.uniform(0.9, 1.35)
        more = {"berries": rnd.choice(((230, 70, 80), (90, 110, 230), None))} if make is bush and kind != SNOW else {}
        make(m, rnd, x, y, s, lit(c, rnd.uniform(0.94, 1.06)), top, **more)
        placed.append((x, y))
        solid.append((round(x), round(y), round(size * s * 0.8)))
    # A ring of old pillars around the middle.
    for i in range(8):
        a = 2 * math.pi * (i + 0.5) / 8
        x, y = 56 * math.cos(a), 56 * math.sin(a)
        if all((x - p) ** 2 + (y - q) ** 2 > 14 * 14 for p, q in ROAD_POINTS):
            pillar(m, rnd, x, y, 1.0, (188, 182, 172), (232, 228, 218))
            solid.append((round(x), round(y), 4))
    # The small things.
    blades = {MEADOW: (94, 178, 60), MAPLE: (204, 150, 58), SNOW: (178, 208, 226), DESERT: (196, 174, 92), BLOSSOM: (112, 192, 88)}
    petals = {MEADOW: [(255, 255, 255), (255, 214, 90), (246, 120, 130)], MAPLE: [(255, 236, 190)], BLOSSOM: [(255, 176, 206), (255, 255, 255), (206, 156, 240)]}
    for _ in range(4200):
        x, y = anywhere(0.9)
        kind = land(x, y)
        if math.hypot(x, y) < 44 or not clear_of_road(x, y, 9) and math.hypot(x, y) > 62 or kind in (SNOW, DESERT) and rnd.random() < 0.65: continue
        if kind in petals and rnd.random() < (0.45 if kind == BLOSSOM else 0.16):
            c = rnd.choice(petals[kind])
            for _ in range(rnd.randint(2, 5)): flower(m, rnd, x + rnd.uniform(-5, 5), y + rnd.uniform(-4, 4), rnd.uniform(0.8, 1.25), c)
        else:
            tuft(m, rnd, x, y, rnd.uniform(0.9, 1.3), lit(blades[kind], rnd.uniform(0.92, 1.08)))
    for _ in range(420):
        x, y = anywhere(0.985)
        g = ground(x, y) if inland(x, y) < 0.92 else sand
        m.blob(x, y, 0.3, *(rnd.uniform(0.7, 1.7) for _ in range(3)), lit(mix(g, (150, 150, 156), 0.55), 1.08), rnd, 5, 2, 0.2)
    return m, solid


# ---- the picture ----

def png(width, height, rows):
    def chunk(tag, body):
        return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF)
    raw = b"".join(b"\0" + bytes(r) for r in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def picture(m, w=600, h=464, scale=2.0):
    """The model's triangles over the middle of the island, as the game's camera sees them (60 degrees down)."""
    pix, depth = bytearray(w * h * 3), [-1e9] * (w * h)
    points = []
    for i in range(m.n):
        x, up, y = struct.unpack_from("<3f", m.verts, i * 20)
        points.append((w / 2 + x * scale, h / 2 - (y + up * 0.577) * scale, up - y * 0.001))
    ix = m.idx
    for t in range(0, len(ix), 3):
        a, b, c = points[ix[t]], points[ix[t + 1]], points[ix[t + 2]]
        x0, x1 = max(0, math.floor(min(a[0], b[0], c[0]))), min(w - 1, math.ceil(max(a[0], b[0], c[0])))
        y0, y1 = max(0, math.floor(min(a[1], b[1], c[1]))), min(h - 1, math.ceil(max(a[1], b[1], c[1])))
        if x0 > x1 or y0 > y1: continue
        area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if abs(area) < 1e-9: continue
        cols = [m.colors[4 * ix[t + k]:4 * ix[t + k] + 3] for k in range(3)]
        for py in range(y0, y1 + 1):
            for px in range(x0, x1 + 1):
                u = ((b[0] - px) * (c[1] - py) - (c[0] - px) * (b[1] - py)) / area
                v = ((c[0] - px) * (a[1] - py) - (a[0] - px) * (c[1] - py)) / area
                q = 1 - u - v
                if u < 0 or v < 0 or q < 0: continue
                z, o = u * a[2] + v * b[2] + q * c[2], py * w + px
                if z >= depth[o]:
                    depth[o] = z
                    for k in range(3): pix[3 * o + k] = int(u * cols[0][k] + v * cols[1][k] + q * cols[2][k])
    return png(w, h, [pix[3 * w * j:3 * w * (j + 1)] for j in range(h)])


# ---- the things that move ----

def box(m, x0, x1, y0, y1, h0, h1, c):
    """A box, its top lighter than its front, its front lighter than its right."""
    corners = lambda pts, k: [m.v(x, y, h, lit(c, k)) for x, y, h in pts]
    faces = [([(x0, y0, h1), (x1, y0, h1), (x1, y1, h1), (x0, y1, h1)], 1.12), ([(x0, y0, h0), (x1, y0, h0), (x1, y0, h1), (x0, y0, h1)], 0.92),
             ([(x1, y0, h0), (x1, y1, h0), (x1, y1, h1), (x1, y0, h1)], 0.74), ([(x1, y1, h0), (x0, y1, h0), (x0, y1, h1), (x1, y1, h1)], 0.8),
             ([(x0, y1, h0), (x0, y0, h0), (x0, y0, h1), (x0, y1, h1)], 1.0)]
    for pts, k in faces:
        a, b, d, e = corners(pts, k)
        m.tri(a, b, d)
        m.tri(a, d, e)


def crate(m, rnd):
    wood, dark, gold = (196, 136, 76), (140, 90, 50), (255, 206, 72)
    box(m, -5.4, 5.4, -4.4, 4.4, 0.6, 7.6, wood)
    for x in (-5.8, 4.4): box(m, x, x + 1.4, -4.8, 4.8, 0, 8.4, dark)
    for h in (0, 7.2): box(m, -5.8, 5.8, -4.9, 4.9, h, h + 1.2, dark)
    box(m, -1.7, 1.7, -5.3, -4.6, 2.6, 6.2, gold)
    points = [(3.4 if i % 2 else 1.5) for i in range(10)]
    m.fan(0, 0, 8.7, [(r * math.sin(math.pi * i / 5), r * math.cos(math.pi * i / 5)) for i, r in enumerate(points)], gold, lit(gold, 0.93))


def cart(m, rnd):
    wood, dark = (188, 130, 74), (124, 80, 46)
    for i in range(6): box(m, -13 + i * 4.4, -13 + i * 4.4 + 4.1, -8, 8, 3.2, 4.4, lit(wood, 0.92 + 0.05 * (i % 3)))
    for y in (-8.6, 7.4): box(m, -13.6, 13.6, y, y + 1.2, 3.0, 6.0, dark)
    for x in (-9, 9):
        for y in (-9.4, 9.0):
            rim = [(x + 3.3 * math.cos(math.pi * k / 6), 3.3 + 3.3 * math.sin(math.pi * k / 6)) for k in range(12)]
            for side, k in ((y, 1.0), (y + 0.8, 0.8)):
                hub = m.v(x, side, 3.3, (232, 190, 96))
                ring = [m.v(p, side, h, lit(dark, k)) for p, h in rim]
                for i in range(12): m.tri(hub, ring[i], ring[(i + 1) % 12])


def puff(m, rnd):
    for x, y, r in ((-4.6, -1.4, 2.4), (4.4, -1.8, 2.2), (-1.6, -3.4, 1.9), (2.2, 1.8, 1.7), (-3.2, 2.0, 1.5)):
        m.blob(x, y, r * 0.55, r, r * 0.9, r * 0.8, (238, 224, 196), rnd, 6, 3, 0.05)


def write_obj(m, folder):
    """The model as an OBJ with a palette for a texture: a colour per triangle."""
    folder.mkdir(parents=True, exist_ok=True)
    colors, lines, faces = {}, ["mtllib none"], []
    for i in range(m.n):
        x, h, y = struct.unpack_from("<3f", m.verts, i * 20)
        lines.append(f"v {x:.4f} {h:.4f} {-y:.4f}")
    for t in range(0, len(m.idx), 3):
        tri = m.idx[t:t + 3]
        c = tuple(sum(m.colors[4 * i + k] for i in tri) // 3 & 0xF8 for k in range(3))
        # (Counter-clockwise from outside: the way each triangle is built here isn't always.)
        faces.append((tri, colors.setdefault(c, len(colors))))
    side = 16
    lines += [f"vt {(k % side + 0.5) / side:.5f} {1 - (k // side + 0.5) / side:.5f}" for k in range(len(colors))]
    lines += ["f " + " ".join(f"{i + 1}/{k + 1}" for i in tri) for tri, k in faces]
    lines += ["f " + " ".join(f"{i + 1}/{k + 1}" for i in reversed(tri)) for tri, k in faces]
    (folder / "model.obj").write_text("\n".join(l for l in lines if l != "mtllib none") + "\n", encoding="utf-8", newline="\n")
    px = 4
    table = list(colors) + [(255, 255, 255)] * (side * side - len(colors))
    rows = [[v for k in range(side) for v in table[(j // px) * side + k] * px] for j in range(side * px)]
    (folder / "palette.png").write_bytes(png(side * px, side * px, rows))


def props():
    root = HERE.parents[3]
    for make in (crate, cart, puff):
        m = Mesh()
        make(m, random.Random(5))
        work = HERE.parent / "target" / "props" / make.__name__
        write_obj(m, work)
        subprocess.run([sys.executable, "-I", str(root / "tools/mod_model.py"), "import", str(work / "model.obj"), "--texture", str(work / "palette.png"),
                        "--out", str(HERE.parent / "assets" / make.__name__)], check=True, stdout=subprocess.DEVNULL)


# ---- the game's side ----

def track():
    """Back and forth over the whole screen, 12 apart, in from far outside: how towers find bloons that have left it."""
    path = [[-460, -114]]
    for r in range(20):
        z = -114 + 12 * r
        path += [[-150, z], [150, z]] if r % 2 == 0 else [[150, z], [-150, z]]
    return path


def map_data():
    return {"path": track(), "paths": [{"id": 1, "active": True, "points": track()}],
            "areas": [{"type": 2, "points": [[-150, -116], [150, -116], [150, 116], [-150, 116]]}],
            "terrain": {"min": [-150, -116], "max": [150, 116]}}


def rust(solid):
    radii = [round(coast(2 * math.pi * k / TABLE)) for k in range(TABLE)]
    solid = sorted(solid)
    line = lambda items, n: "".join("    " + " ".join(f"{v}," for v in items[i:i + n]) + "\n" for i in range(0, len(items), n))
    return ("//! Written by map/make_map.py --rust: the island as the sim has to know it.\n\n"
            f"/// How far the coast is from the middle, all the way round from the right, up first.\npub const COAST: [i16; {TABLE}] = [\n{line(radii, 16)}];\n"
            f"/// What can't be walked through: x, y and how close anything may come, by x.\npub const SOLID: [[i16; 3]; {len(solid)}] = [\n"
            f"{line([str(list(s)) for s in solid], 8)}];\n")


def main():
    m, solid = build()
    OUT.mkdir(parents=True, exist_ok=True)
    meta = {"parts": [{"name": "Island", "material": "", "tint": [[1, 1, 1, 1]], "cull": 0, "vcount": m.n, "icount": len(m.idx), "voff": 0, "ioff": 0, "coff": 0}]}
    # (The engine reads corners by 16 bits: a part has at most 65,000 of them.)
    parts, start = [], 0
    remap, verts, colors, idx = {}, bytearray(), bytearray(), []
    voff = 0
    for t in range(0, len(m.idx) + 1, 3):
        tri = m.idx[t:t + 3]
        if not tri or len(remap) > 64990:
            parts.append(dict(meta["parts"][0], name=f"Island{len(parts)}", vcount=len(remap), icount=len(idx) - start, voff=voff, ioff=start, coff=voff))
            voff, start, remap = voff + len(remap), len(idx), {}
            if not tri: break
        for i in tri:
            if i not in remap:
                remap[i] = len(remap)
                verts += m.verts[20 * i:20 * i + 20]
                colors += m.colors[4 * i:4 * i + 4]
            idx.append(remap[i])
    (OUT / "verts.bin").write_bytes(verts)
    (OUT / "colors.bin").write_bytes(colors)
    (OUT / "idx.bin").write_bytes(struct.pack(f"<{len(idx)}I", *idx))
    (OUT / "meta.json").write_text(json.dumps({"parts": parts}, indent=1) + "\n", encoding="utf-8", newline="\n")
    (OUT / "preview.png").write_bytes(picture(m))
    props()
    if "--rust" in sys.argv:
        (HERE.parent / "src/island.rs").write_text(rust(solid), encoding="utf-8", newline="\n")
    print(f"island: {m.n} corners, {len(m.idx) // 3} triangles, {len(parts)} parts, {len(solid)} solid")


if __name__ == "__main__":
    main()

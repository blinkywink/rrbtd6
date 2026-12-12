"""Twin Lanes: an original two-lane arena for the Versus Lanes example (stdlib only, deterministic).

    python3 tools/mod_examples/versus-lanes/map/make_map.py

writes, next to this folder:
  map/twin-lanes.json              the map's `data` (what mod.py puts in the `map` content op)
  assets/twin-lanes/meta.json      the baked model: one ground quad over the terrain rectangle
  assets/twin-lanes/verts.bin      (x, y, z, u, v) floats, y = 0, file z = sim y (as the engine's
  assets/twin-lanes/idx.bin         own custom-map bake writes it), double sided
  assets/twin-lanes/preview.png    the ground picture: the quad's texture and the 2D view's terrain

Nothing here comes from the game: the ground is drawn from the geometry below. The picture is
mirror-symmetric in y (as the map is), so it doesn't depend on which way the engine flips it.

Layout (sim units; the arena is the game's 300 x 232 world):
  track 0  the top lane:    y = LANE_Y + LANE_AMP * sin(2 pi (x + 150) / WAVE), x from -158 to 158
  track 1  the bottom lane: the same mirrored (y -> -y); both run left to right, 10 wide
  middle   an unplaceable strip |y| <= 7 (a stone causeway); beyond it each side belongs to its lane
           (every point is nearer its own lane's track than the other's, so "nearest track" says
           whose side it is, which is what the example's before_place uses)
"""
import json
import math
import struct
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
MOD = HERE.parent
HALF_X, HALF_Y = 150.0, 116.0   # the terrain rectangle (the game's arena)
LANE_Y, LANE_AMP, WAVE = 64.0, 12.0, 150.0
TRACK_HALF = 5.0                # half the track's width
STRIP_HALF = 7.0                # half the neutral middle strip
STEP = 2.0
X0, X1 = -158.0, 158.0          # a lane starts and ends just off the arena
PX = 3                          # picture pixels per unit


def lane_y(x):
    return LANE_Y + LANE_AMP * math.sin(2 * math.pi * (x + HALF_X) / WAVE)


def lane_slope(x):
    return LANE_AMP * 2 * math.pi / WAVE * math.cos(2 * math.pi * (x + HALF_X) / WAVE)


def r2(v):
    return round(v, 2) + 0.0


def centreline(sign):
    n = int(round((X1 - X0) / STEP))
    return [[r2(X0 + i * STEP), r2(sign * lane_y(X0 + i * STEP))] for i in range(n + 1)]


def outline(points, half):
    """The track's polygon: the polyline offset by `half` on both sides."""
    left, right = [], []
    for i, (x, y) in enumerate(points):
        a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
        tx, ty = b[0] - a[0], b[1] - a[1]
        n = math.hypot(tx, ty)
        nx, ny = -ty / n, tx / n
        left.append([r2(x + nx * half), r2(y + ny * half)])
        right.append([r2(x - nx * half), r2(y - ny * half)])
    return left + right[::-1]


def map_data():
    top, bottom = centreline(1), centreline(-1)
    rect = lambda hx, hy: [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
    # (No land area: the game puts its own base land under every map, and the first area over a point
    # decides, so a land polygon listed here would win over the strip below it.)
    return {
        "path": top,
        "paths": [{"id": 1, "active": True, "points": top}, {"id": 2, "active": True, "points": bottom}],
        "areas": [
            {"type": 0, "points": outline(top, TRACK_HALF)},             # track 0
            {"type": 0, "points": outline(bottom, TRACK_HALF)},          # track 1
            {"type": 3, "points": rect(HALF_X, STRIP_HALF)},             # the neutral middle strip
        ],
        "terrain": {"min": [-HALF_X, -HALF_Y], "max": [HALF_X, HALF_Y]},
    }


# ---- the picture ----

def smooth(a, b, v):
    t = min(max((v - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def cell_noise(ix, iy):
    h = (ix * 374761393 + iy * 668265263 + 1442695041) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 255) / 255.0


GRASS, GRASS_DARK = (96, 156, 78), (84, 142, 68)
SAND, SAND_DARK = (222, 196, 140), (206, 178, 124)
EDGE = (92, 70, 48)
STONE, STONE_LINE = (150, 154, 160), (110, 114, 122)


CHEVRON = (188, 158, 104)
GATE_IN, GATE_OUT = (92, 170, 96), (196, 84, 72)
BUSH, BUSH_DARK, BLOOM = (58, 112, 54), (44, 90, 44), (236, 222, 150)


def pixel(x, y):
    """The colour at sim point (x, y) (mirror-symmetric in y)."""
    ay = abs(y)
    # Grass: mown bands along the lanes, fine speckle, darker toward the causeway and the map's edge.
    band = 0.5 + 0.5 * math.sin((x + ay * 0.6) * math.pi / 18)
    g = mix(GRASS, GRASS_DARK, 0.25 + 0.5 * smooth(0.35, 0.65, band))
    g = mix(g, GRASS_DARK, (cell_noise(int(x * 1.5), int(ay * 1.5)) - 0.5) * 0.35)
    g = mix(g, (70, 120, 60), smooth(STRIP_HALF + 9, STRIP_HALF, ay) * 0.35)
    # Distance to the lane's curve, along the normal.
    d = abs(ay - lane_y(x)) / math.sqrt(1 + lane_slope(x) ** 2)
    # Bushes and small blooms on a jittered grid, kept clear of the lane and the causeway.
    cx, cy = int(x // 22), int(ay // 22)
    if cell_noise(cx, cy + 31) < 0.42:
        bx = cx * 22 + 5 + cell_noise(cx + 11, cy) * 12
        by = cy * 22 + 5 + cell_noise(cx, cy + 17) * 12
        clear = abs(by - lane_y(bx)) > TRACK_HALF + 7 and by > STRIP_HALF + 7 and by < HALF_Y - 4 and abs(bx) < HALF_X - 4
        if clear:
            r = math.hypot(x - bx, ay - by)
            if cell_noise(cx + 5, cy + 3) < 0.6:
                size = 2.2 + cell_noise(cx, cy) * 1.6
                g = mix(g, (60, 104, 54), smooth(size + 1.6, size, math.hypot(x - bx - 0.8, ay - by + 0.8)) * 0.45)   # its shadow
                g = mix(g, mix(BUSH_DARK, BUSH, smooth(size, 0.0, r)), smooth(size, size - 0.7, r))
            else:
                g = mix(g, BLOOM, smooth(1.1, 0.5, r))
    sand = mix(SAND, SAND_DARK, cell_noise(int(x // 3), int(ay // 3)) * 0.7)
    sand = mix(sand, SAND_DARK, smooth(TRACK_HALF - 2.6, TRACK_HALF - 0.8, d) * 0.5)   # worn toward its edges
    # Chevrons along the lane, pointing the way the bloons travel (left to right).
    along = (x + abs(ay - lane_y(x)) * 0.9) % 20
    sand = mix(sand, CHEVRON, (1.0 if along < 1.3 else 0.0) * smooth(TRACK_HALF - 1.4, TRACK_HALF - 2.4, d) * 0.8)
    # A green gate where the lane enters and a red one where it leaves.
    sand = mix(sand, GATE_IN, smooth(-HALF_X + 5, -HALF_X + 2, x) * 0.75)
    sand = mix(sand, GATE_OUT, smooth(HALF_X - 5, HALF_X - 2, x) * 0.75)
    c = mix(g, EDGE, smooth(TRACK_HALF + 1.4, TRACK_HALF + 0.4, d))        # the lane's border
    c = mix(c, sand, smooth(TRACK_HALF - 0.6, TRACK_HALF - 1.6, d))        # the lane itself
    # The causeway: stone slabs with a dark joint every 12 units, a centre line and a lit upper edge.
    s = mix(STONE, STONE_LINE, 1.0 if (x + HALF_X) % 12 < 0.6 else cell_noise(int(x // 12), 7) * 0.25)
    s = mix(s, STONE_LINE, (cell_noise(int(x * 2), int(ay * 2) + 90) - 0.5) * 0.18)
    s = mix(s, STONE_LINE, smooth(0.5, 0.15, ay) * 0.7)
    s = mix(s, STONE_LINE, smooth(STRIP_HALF - 1.2, STRIP_HALF - 0.2, ay))
    c = mix(c, s, smooth(STRIP_HALF + 0.3, STRIP_HALF - 0.3, ay))
    # A soft dark rim round the arena.
    rim = max(smooth(HALF_X - 10, HALF_X, abs(x)), smooth(HALF_Y - 10, HALF_Y, ay))
    return tuple(min(max(v, 0.0), 255.0) for v in mix(c, (40, 60, 40), rim * 0.3))


def png(width, height, rows):
    def chunk(tag, body):
        return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body) & 0xFFFFFFFF)
    raw = b"".join(b"\0" + bytes(r) for r in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def picture():
    w, h = int(2 * HALF_X * PX), int(2 * HALF_Y * PX)
    rows = []
    for j in range(h):
        y = HALF_Y - (j + 0.5) / PX          # the top row is sim +y (the 2D view's top)
        row = bytearray()
        for i in range(w):
            c = pixel(-HALF_X + (i + 0.5) / PX, y)
            row += bytes(int(v + 0.5) for v in c)
        rows.append(row)
    return png(w, h, rows)


def model_files():
    corners = [(-HALF_X, HALF_Y, 0, 0), (-HALF_X, -HALF_Y, 0, 1), (HALF_X, HALF_Y, 1, 0), (HALF_X, -HALF_Y, 1, 1)]
    verts = b"".join(struct.pack("<5f", x, 0.0, z, u, v) for x, z, u, v in corners)
    idx = struct.pack("<12I", 0, 1, 2, 2, 1, 3, 0, 2, 1, 2, 3, 1)
    meta = {"parts": [{"name": "TwinLanesGround", "material": "", "texture": "preview.png", "tint": [[1, 1, 1, 1]],
                       "cull": 0, "vcount": 4, "icount": 12, "voff": 0, "ioff": 0}]}
    return verts, idx, json.dumps(meta, indent=2) + "\n"


def main():
    out = MOD / "assets" / "twin-lanes"
    out.mkdir(parents=True, exist_ok=True)
    verts, idx, meta = model_files()
    (out / "verts.bin").write_bytes(verts)
    (out / "idx.bin").write_bytes(idx)
    (out / "meta.json").write_text(meta, encoding="utf-8")
    (out / "preview.png").write_bytes(picture())
    (HERE / "twin-lanes.json").write_text(json.dumps(map_data(), separators=(",", ":")) + "\n", encoding="utf-8")
    print("wrote", out, "and", HERE / "twin-lanes.json")


if __name__ == "__main__":
    sys.exit(main())

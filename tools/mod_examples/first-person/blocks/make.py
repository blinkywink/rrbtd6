"""Makes the block models' sources: cube.obj (8 units, feet at the origin; top faces use the left
half of the texture, the rest the right half) and a 32 x 16 pixel-art PNG per block type, then
bakes each with tools/mod_model.py into assets/block_<name>/, plus two crack overlays
(assets/crack_1, crack_2: light and heavy) drawn over a block road spikes have worn. (Overlays,
not cracked copies of each block: a co-op room carries at most 128 art files.)"""
import json, random, subprocess, sys
from pathlib import Path
from PIL import Image

here = Path(__file__).parent
mod = here.parent
S = 4.0  # half side
v = [(-S, 0, -S), (S, 0, -S), (S, 0, S), (-S, 0, S), (-S, 8, -S), (S, 8, -S), (S, 8, S), (-S, 8, S)]
# Faces (counter-clockwise from outside), and whether they're the top.
faces = [((4, 7, 6, 5), "top"), ((0, 1, 2, 3), "side"), ((0, 4, 5, 1), "side"), ((1, 5, 6, 2), "side"),
         ((2, 6, 7, 3), "side"), ((3, 7, 4, 0), "side")]
lines = [f"v {x} {y} {z}" for x, y, z in v]
# uv: top in u 0-0.5, sides in 0.5-1 (v up).
lines += ["vt 0 0", "vt 0.5 0", "vt 0.5 1", "vt 0 1", "vt 0.5 0", "vt 1 0", "vt 1 1", "vt 0.5 1"]
for (a, b, c, d), kind in faces:
    o = 1 if kind == "top" else 5
    if kind == "top":
        uv = (o, o + 1, o + 2, o + 3)
    else:  # bottom edge first (a, then the far bottom), so v runs up the side
        uv = (o, o + 3, o + 2, o + 1)
    q = list(zip((a, b, c, d), uv))
    lines.append("f " + " ".join(f"{i + 1}/{t}" for i, t in (q[0], q[1], q[2])))
    lines.append("f " + " ".join(f"{i + 1}/{t}" for i, t in (q[0], q[2], q[3])))
(here / "cube.obj").write_text("\n".join(lines) + "\n")

def tex(name, top, side):
    img = Image.new("RGBA", (32, 16))
    rnd = random.Random(name)
    for y in range(16):
        for x in range(32):
            f = top if x < 16 else side
            c = f(x % 16, y, rnd)
            n = 0.85 + 0.15 * rnd.random()
            if name == "gold": n = 0.97 + 0.03 * rnd.random()   # polished: barely any grain
            # Glass panes carry alpha 128: the mark assets/shaders/glass.glsl dithers (models are
            # drawn opaque, so it skips every other pixel instead); the frame stays solid.
            alpha = 128 if name == "glass" and 0 < x % 16 < 15 and 0 < y < 15 else 255
            if name == "gold": alpha = 200   # the mark for glass.glsl's shine
            img.putpixel((x, y), tuple(int(max(0, min(255, k * n))) for k in c) + (alpha,))
    return img

grass, dirt, stone = (92, 158, 56), (132, 92, 56), (128, 128, 132)
planks, bark, ring, brick, mortar = (178, 138, 80), (102, 76, 46), (174, 138, 82), (158, 64, 51), (190, 184, 174)
def gold(x, y):
    """Polished gold: a smooth diagonal sheen, a light bevel top-left and a dark one bottom-right."""
    base = 0.92 + 0.08 * (1 - (x + y) / 30)
    if x == 0 or y == 0: base = 1.08
    elif x == 15 or y == 15: base = 0.78
    return tuple(min(255, k * base) for k in (246, 204, 52))
blocks = {
    "grass": (lambda x, y, r: grass, lambda x, y, r: grass if y < 4 - (x * 7 % 3 == 0) else dirt),
    "dirt": (lambda x, y, r: dirt, lambda x, y, r: dirt),
    "stone": (lambda x, y, r: stone, lambda x, y, r: stone),
    "planks": (lambda x, y, r: planks if y % 4 else tuple(k * 0.8 for k in planks), lambda x, y, r: planks if y % 4 else tuple(k * 0.8 for k in planks)),
    "log": (lambda x, y, r: ring if int(((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5) % 3 else tuple(k * 0.8 for k in ring),
            lambda x, y, r: bark if x % 4 else tuple(k * 0.75 for k in bark)),
    "brick": (lambda x, y, r: mortar if y % 4 == 0 or (x + (4 if (y // 4) % 2 else 0)) % 8 == 0 else brick,
              lambda x, y, r: mortar if y % 4 == 0 or (x + (4 if (y // 4) % 2 else 0)) % 8 == 0 else brick),
    "glass": (lambda x, y, r: (215, 240, 255) if x in (0, 15) or y in (0, 15) else (150, 200, 225),
              lambda x, y, r: (215, 240, 255) if x in (0, 15) or y in (0, 15) else (150, 200, 225)),
    "gold": (lambda x, y, r: gold(x, y), lambda x, y, r: gold(x, y)),
}
def walk(points):
    """The pixels of a crack: straight steps between (x, y) points on a 16 x 16 face."""
    out = []
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        n = max(abs(x1 - x0), abs(y1 - y0))
        out += [(round(x0 + (x1 - x0) * k / n), round(y0 + (y1 - y0) * k / n)) for k in range(n + 1)]
    return out
# Road spikes wear a ground block: stage 1 (light) and stage 2 (heavy) cracks, each face alike.
CRACKS = {
    1: walk([(3, 2), (5, 5), (4, 8), (7, 10)]) + walk([(12, 12), (10, 13), (11, 15)]),
}
CRACKS[2] = CRACKS[1] + walk([(7, 10), (10, 9), (13, 11), (15, 10)]) + walk([(4, 8), (1, 11), (2, 14)]) \
    + walk([(9, 0), (10, 3), (8, 5), (11, 6)]) + walk([(7, 10), (6, 13), (8, 15)])
def bake(png_name, img, out_name, outline=True):
    png = here / png_name
    # 16x with nearest: the game filters model textures smoothly (trilinear, no setting), so
    # big texels keep the pixel art crisp up close.
    img.resize((img.width * 16, img.height * 16), Image.NEAREST).save(png)
    out = mod / "assets" / out_name
    subprocess.run([sys.executable, str(mod.parents[1] / "mod_model.py"), "import", str(here / "cube.obj"),
                    "--texture", str(png), "--out", str(out)], check=True)
    if not outline:
        # No outline: it's a black shell around the block, which would show through.
        meta = json.loads((out / "meta.json").read_text())
        for part in meta["parts"]: part["outline"] = 0
        (out / "meta.json").write_text(json.dumps(meta, indent=2))
variants = 0
for name, (top, side) in blocks.items():
    bake(f"{name}.png", tex(name, top, side), f"block_{name}", outline=name != "glass")
    variants += 1
# Crack overlays (one per stage, for every block type): a cube drawn over a worn block, clear
# except for its cracks. Clear texels carry alpha 26, which assets/shaders/glass.glsl discards.
for stage in (1, 2):
    img = Image.new("RGBA", (32, 16), (0, 0, 0, 26))
    for half in (0, 16):
        for x, y in CRACKS[stage]:
            if 0 <= x < 16 and 0 <= y < 16: img.putpixel((half + x, y), (40, 32, 28, 255))
    bake(f"crack_{stage}.png", img, f"crack_{stage}", outline=False)
    variants += 1
# The selection outline (assets/select): a cube drawn over a block, clear but for a white frame on
# every edge of every face. The presentation module marks the block in sight with it (a presentation
# prop: this machine only). Clear texels carry alpha 26, which assets/shaders/glass.glsl discards.
img = Image.new("RGBA", (32, 16), (0, 0, 0, 26))
for half in (0, 16):
    for x in range(16):
        for y in range(16):
            if x in (0, 15) or y in (0, 15): img.putpixel((half + x, y), (255, 255, 255, 255))
bake("select.png", img, "select", outline=False)
variants += 1
print("baked", variants)

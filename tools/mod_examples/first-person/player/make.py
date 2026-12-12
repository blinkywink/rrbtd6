"""Makes the player model: a blocky monkey (feet at the origin, facing +z), 14.2 units tall with
the head around the eye (13 up, so the camera's near plane hides a player's own head), and a
32 x 16 texture per co-op player (shirt colours), baked with tools/mod_model.py into
assets/player_<n>/ (outlines off: from inside the head one would cover the view; the texture
named player_<n>.png, not texture.png, which the game would share between same-size files)."""
import json, subprocess, sys
from pathlib import Path
from PIL import Image

here = Path(__file__).parent
mod = here.parent
# Texture regions (8 x 8 cells, in a 32 x 16 image): (column, row).
FACE, FUR, SHIRT, PANTS, SKIN = (0, 0), (1, 0), (2, 0), (3, 0), (0, 1)
# Boxes: (x0, x1, y0, y1, z0, z1, front cell, other cell).
boxes = [
    (-1.6, -0.1, 0.0, 6.0, -0.8, 0.8, PANTS, PANTS),     # legs
    (0.1, 1.6, 0.0, 6.0, -0.8, 0.8, PANTS, PANTS),
    (-1.6, 1.6, 6.0, 11.6, -0.8, 0.8, SHIRT, SHIRT),     # body
    (-2.8, -1.6, 6.4, 11.6, -0.6, 0.6, FUR, FUR),        # arms
    (1.6, 2.8, 6.4, 11.6, -0.6, 0.6, FUR, FUR),
    (-1.2, 1.2, 11.8, 14.2, -1.2, 1.2, FACE, FUR),       # head
    (-1.7, -1.2, 12.6, 13.6, -0.3, 0.3, SKIN, SKIN),     # ears
    (1.2, 1.7, 12.6, 13.6, -0.3, 0.3, SKIN, SKIN),
]
lines, uvs, faces = [], [], []
def uv(cell):
    c, r = cell
    u0, u1 = c * 8 / 32 + 0.004, (c + 1) * 8 / 32 - 0.004
    v1, v0 = 1 - r * 8 / 16 - 0.008, 1 - (r + 1) * 8 / 16 + 0.008   # v up; row 0 at the top
    return [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
for x0, x1, y0, y1, z0, z1, front, other in boxes:
    quads = [  # counter-clockwise from outside, bottom-left first as seen from outside
        ([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], front),   # +z (front)
        ([(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)], other),   # -z
        ([(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)], other),   # +x
        ([(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)], other),   # -x
        ([(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)], other),   # top
        ([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], other),   # bottom
    ]
    for q, cell in quads:
        base_v, base_t = len(lines), len(uvs)
        lines += q
        uvs += uv(cell)
        a, b, c, d = [(base_v + i + 1, base_t + i + 1) for i in range(4)]
        faces += [(a, b, c), (a, c, d)]
obj = [f"v {x} {y} {z}" for x, y, z in lines] + [f"vt {u:.4f} {v:.4f}" for u, v in uvs]
obj += ["f " + " ".join(f"{i}/{t}" for i, t in f) for f in faces]
(here / "player.obj").write_text("\n".join(obj) + "\n")

fur, skin, eye, pants = (110, 72, 40), (222, 180, 130), (30, 22, 18), (60, 70, 96)
shirts = [(200, 50, 50), (50, 110, 210), (60, 170, 70), (230, 180, 40)]
def cellfill(img, cell, f):
    for y in range(8):
        for x in range(8):
            img.putpixel((cell[0] * 8 + x, cell[1] * 8 + y), f(x, y))
for n, shirt in enumerate(shirts):
    img = Image.new("RGB", (32, 16), fur)
    def face(x, y):
        if y < 2: return fur                                   # brow fur
        if y == 3 and x in (2, 5): return eye                  # eyes
        if y == 6 and 2 <= x <= 5: return tuple(k * 0.7 for k in skin)  # mouth
        return skin if 1 <= x <= 6 else fur
    cellfill(img, FACE, lambda x, y: tuple(int(k) for k in face(x, y)))
    cellfill(img, FUR, lambda x, y: tuple(int(k * (0.9 + 0.1 * ((x * 3 + y * 5) % 4 == 0))) for k in fur))
    cellfill(img, SHIRT, lambda x, y: tuple(int(k * (0.85 if y == 7 else 1)) for k in shirt))
    cellfill(img, PANTS, lambda x, y: pants)
    cellfill(img, SKIN, lambda x, y: skin)
    png = here / f"player_{n}.png"
    img.resize((img.width * 16, img.height * 16), Image.NEAREST).save(png)   # crisp (see blocks/make.py)
    out = mod / "assets" / f"player_{n}"
    subprocess.run([sys.executable, str(mod.parents[1] / "mod_model.py"), "import", str(here / "player.obj"),
                    "--texture", str(png), "--out", str(out)], check=True)
    meta = json.loads((out / "meta.json").read_text())
    # Its own texture name: the game caches model textures by file name and size, and the
    # players' textures can be the same size.
    (out / "texture.png").rename(out / f"player_{n}.png")
    for part in meta["parts"]: part["outline"] = 0; part["texture"] = f"player_{n}.png"
    (out / "meta.json").write_text(json.dumps(meta, indent=2))
print("baked", len(shirts))

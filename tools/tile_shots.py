"""Tile autotest shots <dir>/<map>.png.<frame>.png: one row per map, one column per frame, labelled;
cropped to a square (half the shot's height) around <dir>/<map>.at ("fx fy", screen fractions) if
there is one.

    python -I tools/tile_shots.py <out.png> <dir> <frame,frame,...> <map>...
"""
import os
import sys

from PIL import Image, ImageDraw

out, d, frames, maps = sys.argv[1], sys.argv[2], sys.argv[3].split(","), sys.argv[4:]
W = 360
BASE = int(os.environ.get("OB_BASE", "120"))
cells = {}
for m in maps:
    for f in frames:
        p = os.path.join(d, f"{m}.png.{f}.png")
        if os.path.exists(p):
            im = Image.open(p).convert("RGB")
            at = os.path.join(d, f"{m}.at")
            if os.path.exists(at) and open(at).read().split():
                fx, fy = map(float, open(at).read().split())
                h = im.height // 2
                x0 = min(max(round(fx * im.width) - h // 2, 0), im.width - h)
                y0 = min(max(round(fy * im.height) - h // 2, 0), im.height - h)
                im = im.crop((x0, y0, x0 + h, y0 + h))
            cells[(m, f)] = im.resize((W, round(im.height * W / im.width)))
H = max([c.height for c in cells.values()] or [270])
sheet = Image.new("RGB", (W * len(frames), H * len(maps)), (40, 40, 40))
draw = ImageDraw.Draw(sheet)
for r, m in enumerate(maps):
    for c, f in enumerate(frames):
        if (m, f) in cells:
            sheet.paste(cells[(m, f)], (c * W, r * H))
        draw.rectangle([c * W, r * H, c * W + 230, r * H + 16], fill=(0, 0, 0))
        draw.text((c * W + 3, r * H + 2), f"{m} {f} +{(int(f) - BASE) / 60:.2f}s", fill=(255, 255, 0))
sheet.save(out)
print("wrote", out, sheet.size)

"""Bakes assets/brand/custom-avatar-slot.png (360 x 360) and custom-banner-slot.png (1536 x 192): the empty
Custom slot of the profile pickers, a "create your own" tile: a dashed rounded outline in thin light lines
on a transparent fill, with a "+" in the middle. Run: py tools/assets/make_custom_slot.py"""
import math
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "assets/brand"
SS = 4  # supersampling
COLOR = (240, 246, 255, 235)

def rounded_path(w, h, r, inset):
    """Points along a rounded rectangle's outline, evenly spaced (pixels, supersampled)."""
    x0, y0, x1, y1 = inset, inset, w - inset, h - inset
    pts, step = [], 1.0
    def line(a, b):
        n = max(1, int(math.dist(a, b) / step))
        pts.extend((a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n) for i in range(n))
    def arc(cx, cy, a0):
        n = max(1, int(r * math.pi / 2 / step))
        pts.extend((cx + r * math.cos(a0 + math.pi / 2 * i / n), cy + r * math.sin(a0 + math.pi / 2 * i / n)) for i in range(n))
    line((x0 + r, y0), (x1 - r, y0)); arc(x1 - r, y0 + r, -math.pi / 2)
    line((x1, y0 + r), (x1, y1 - r)); arc(x1 - r, y1 - r, 0)
    line((x1 - r, y1), (x0 + r, y1)); arc(x0 + r, y1 - r, math.pi / 2)
    line((x0, y1 - r), (x0, y0 + r)); arc(x0 + r, y0 + r, math.pi)
    return pts

def tile(w, h, radius, line, dash, gap, plus, name):
    W, H = w * SS, h * SS
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    pts = rounded_path(W, H, radius * SS, (line * 2) * SS)
    on, off, acc, drawing = dash * SS, gap * SS, 0.0, True
    seg = []
    for p in pts + pts[:1]:
        seg.append(p)
        acc += 1.0
        if acc >= (on if drawing else off):
            if drawing and len(seg) > 1:
                d.line(seg, fill=COLOR, width=line * SS, joint="curve")
            seg, acc, drawing = [p], 0.0, not drawing
    if drawing and len(seg) > 1:
        d.line(seg, fill=COLOR, width=line * SS, joint="curve")
    cx, cy, arm, t = W // 2, H // 2, plus * SS // 2, line * SS * 1.5
    d.rounded_rectangle([cx - arm, cy - t / 2, cx + arm, cy + t / 2], radius=t / 2, fill=COLOR)
    d.rounded_rectangle([cx - t / 2, cy - arm, cx + t / 2, cy + arm], radius=t / 2, fill=COLOR)
    img.resize((w, h), Image.LANCZOS).save(OUT / name, optimize=True)

tile(360, 360, 44, 5, 26, 16, 110, "custom-avatar-slot.png")
tile(1536, 192, 28, 5, 30, 18, 80, "custom-banner-slot.png")

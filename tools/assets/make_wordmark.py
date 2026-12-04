"""Builds the RustTD6 wordmark PNGs/launcher bitmap from a white-on-black source image.
    python tools/assets/make_wordmark.py <source image>
The source's black outline is indistinguishable from its black background, so the lettering is cut out
(luminance matte) and a black outline is redrawn around it."""
import sys
import numpy as np
from PIL import Image, ImageFilter

src = Image.open(sys.argv[1]).convert("RGB")
v = np.asarray(src).astype(np.float32)
lum = v.max(axis=2)
a = np.clip((lum - 40) / 140, 0, 1)                       # letter coverage
rgb = np.clip(v / np.maximum(a, 1e-3)[..., None], 0, 255)  # un-premultiplied letter colour
OUT = 15                                                   # outline radius at 2000 px wide
mask = Image.fromarray((a * 255).astype(np.uint8))
ring = np.asarray(mask.filter(ImageFilter.MaxFilter(2 * OUT + 1))).astype(np.float32) / 255
ring = np.asarray(Image.fromarray((ring * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))).astype(np.float32) / 255
alpha = np.maximum(ring, a)
col = rgb * a[..., None]                                   # black where only the outline is
out = np.dstack([col, alpha * 255]).astype(np.uint8)
im = Image.fromarray(out, "RGBA")
im = im.crop(im.getbbox())
full = im.resize((1005, round(1005 * im.height / im.width)), Image.LANCZOS)
full.save("assets/brand/rusttd6-wordmark.png", optimize=True)
w640 = im.resize((640, round(640 * im.height / im.width)), Image.LANCZOS)
w640.save("assets/brand/rusttd6-wordmark-640.png", optimize=True)
w640.save("website/public/wordmark.png", optimize=True)
print("full", full.size, "640", w640.size)

"""Bakes assets/brand/advanced-icon.png: the logo's white part (website/public/logo-white.png) in the
look of the Settings screen's own button icons (AccessibilityIcon, HotkeysIcon, ExitIcon, all 226 x 226):
a solid white glyph about 188 px across (bbox 19..207) inside a 16 px halo of black at alpha 33
(bbox 3..223). The balloon cut-out stays transparent. Run: py tools/assets/make_advanced_icon.py"""
from pathlib import Path
from PIL import Image, ImageChops, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SIZE, GLYPH, HALO, SS = 226, 188, 16, 4  # SS: supersampling
logo = Image.open(ROOT / "website/public/logo-white.png").convert("RGBA")
logo = logo.crop(logo.split()[3].getbbox())
k = GLYPH * SS / max(logo.size)
logo = logo.resize((round(logo.width * k), round(logo.height * k)), Image.LANCZOS)
big = Image.new("L", (SIZE * SS, SIZE * SS))
big.paste(logo.split()[3], ((SIZE * SS - logo.width) // 2, (SIZE * SS - logo.height) // 2))
# Round halo: disc-shaped dilation of the glyph.
r = HALO * SS
disc = Image.new("L", (2 * r + 1, 2 * r + 1))
from PIL import ImageDraw
ImageDraw.Draw(disc).ellipse((0, 0, 2 * r, 2 * r), fill=255)
halo = Image.new("L", big.size)
# Separable-free approach: blur then threshold approximates the dilation cheaply.
halo = big.filter(ImageFilter.MaxFilter(1)).point(lambda v: 255 if v > 0 else 0)
halo = halo.filter(ImageFilter.GaussianBlur(r / 1.6)).point(lambda v: 255 if v > 255 * 0.08 else 0)
a_white = big.resize((SIZE, SIZE), Image.LANCZOS)
a_halo = halo.resize((SIZE, SIZE), Image.LANCZOS).point(lambda v: v * 33 // 255)
out = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
out.paste(Image.merge("RGBA", (Image.new("L", (SIZE, SIZE), 0),) * 3 + (a_halo,)))
white = Image.merge("RGBA", (Image.new("L", (SIZE, SIZE), 255),) * 3 + (a_white,))
out.alpha_composite(white)
out.save(ROOT / "assets/brand/advanced-icon.png", optimize=True)
print("bbox glyph", a_white.getbbox(), "halo", a_halo.getbbox())

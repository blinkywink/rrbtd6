"""RustTD6's icon: a white gear with a balloon cut out of it, on a rounded blue square.

    python tools/assets/make_icon.py                 # every icon from the master
    python tools/assets/make_icon.py --from <art>    # first remake the master from the artwork

The master is assets/icon/rusttd6.png (1024 px, transparent rounded corners). --from takes the
original square artwork (opaque black corners), brightens it a little (a gamma lift: the dark
blue background rises most, black outlines stay black and highlights don't clip), cuts its
corners along the rounded square and writes the master.

From the master it writes:
- renderer/assets/icon/: icon.ico (16-256 px, the EXEs' icon), icon.png (256 px), icon.res (the
  .ico compiled by the Windows SDK's rc.exe; renderer/build.rs links it into the game EXE,
  launcher/build.rs into the launcher), icon{16,32,64}.rgba (the game window's icon, main.rs).
- website/public/: logo.png (256 px; site header, favicon, apple-touch-icon, README) and
  favicon.ico (16/32/48).
The macOS .icns (tools/build_macos.sh, the release workflow) and the iOS icons
(tools/build_ios.sh) are made from the master when those are packaged.
"""
import glob
import os
import subprocess
import sys

from PIL import Image, ImageDraw, ImageEnhance

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
MASTER = os.path.join(ROOT, "assets", "icon", "rusttd6.png")
OUT = os.path.join(ROOT, "renderer", "assets", "icon")
SITE = os.path.join(ROOT, "website", "public")
SIZES = [16, 24, 32, 48, 64, 128, 256]
# The artwork's rounded square fills the whole image; its corner radius, as a share of the side
# (measured on the 1254 px original: radius ~250 px).
RADIUS = 250 / 1254
GAMMA = 0.85
SATURATION = 1.04


def make_master(src):
    img = Image.open(src).convert("RGB")
    lut = [round(255 * (i / 255) ** GAMMA) for i in range(256)]
    img = ImageEnhance.Color(img.point(lut * 3)).enhance(SATURATION)
    # The corners: a rounded square drawn at 4x for a smooth edge.
    n = img.width * 4
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, n - 1, n - 1], radius=round(n * RADIUS), fill=255)
    mask = mask.resize(img.size, Image.LANCZOS)
    img = img.convert("RGBA")
    img.putalpha(mask)
    os.makedirs(os.path.dirname(MASTER), exist_ok=True)
    img.resize((1024, 1024), Image.LANCZOS).save(MASTER, optimize=True)
    print("wrote", MASTER)


def white_glyph(master):
    """The gear-and-balloon alone, white on transparent (cropped square): where the blue square would sit on blue
    (the website header, the window's title bar)."""
    import numpy as np
    a = np.asarray(master.convert("RGBA")).astype(np.float32)
    al = np.clip((a[..., 0] - 100) / 150, 0, 1) * (a[..., 3] / 255)
    out = Image.fromarray(np.dstack([np.full_like(al, 255)] * 3 + [al * 255]).astype(np.uint8), "RGBA")
    out = out.crop(out.getchannel("A").point(lambda x: 255 if x > 40 else 0).getbbox())
    side = max(out.size)
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(out, ((side - out.width) // 2, (side - out.height) // 2))
    return sq


def main():
    if "--from" in sys.argv:
        make_master(sys.argv[sys.argv.index("--from") + 1])
    master = Image.open(MASTER).convert("RGBA")
    imgs = {n: master.resize((n, n), Image.LANCZOS) for n in SIZES}
    os.makedirs(OUT, exist_ok=True)
    imgs[256].save(os.path.join(OUT, "icon.png"), optimize=True)
    imgs[256].save(os.path.join(OUT, "icon.ico"), sizes=[(n, n) for n in SIZES], append_images=[imgs[n] for n in SIZES[:-1]])
    glyph = white_glyph(master)
    # The window's small icon is the title bar's: the white glyph alone, so it blends into the blue bar
    # (renderer/src/platform.rs tints it). The medium and big ones (taskbar, Alt-Tab) keep the blue square.
    window = {16: glyph.resize((16, 16), Image.LANCZOS), 32: imgs[32], 64: imgs[64]}
    for n in (16, 32, 64):
        with open(os.path.join(OUT, f"icon{n}.rgba"), "wb") as fh:
            fh.write(window[n].tobytes())
    with open(os.path.join(OUT, "glyph32.rgba"), "wb") as fh:       # the title bar icon (platform.rs sets it by hand)
        fh.write(glyph.resize((32, 32), Image.LANCZOS).tobytes())
    glyph.resize((256, 256), Image.LANCZOS).save(os.path.join(SITE, "logo-white.png"), optimize=True)
    imgs[256].save(os.path.join(SITE, "logo.png"), optimize=True)
    imgs[48].save(os.path.join(SITE, "favicon.ico"), sizes=[(16, 16), (32, 32), (48, 48)], append_images=[imgs[16], imgs[32]])
    rc = os.path.join(OUT, "icon.rc")
    with open(rc, "w") as fh:
        fh.write('1 ICON "icon.ico"\n')
    exe = sorted(glob.glob(r"C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe"))
    if exe:
        subprocess.run([exe[-1], "/nologo", "/fo", "icon.res", "icon.rc"], cwd=OUT, check=True)
    else:
        print("rc.exe not found: icon.res not rebuilt")
    os.remove(rc)
    print("wrote", OUT, "and", SITE)


if __name__ == "__main__":
    main()

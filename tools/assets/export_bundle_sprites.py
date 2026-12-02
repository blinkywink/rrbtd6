"""Export named Sprites that live outside the sprite atlases (embedded in other bundles).

Usage:
    tools/.venv/Scripts/python.exe tools/assets/export_bundle_sprites.py <game install> <out_dir> <bundle glob> <SpriteName>...

Writes <out_dir>/<SpriteName>.png and merges [left, bottom, right, top, pixelsPerUnit] into
<out_dir>/_borders.json (same layout as export_sprites.py). Proprietary art: local use only.
"""
import json
import os
import sys

import UnityPy
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bundle_index  # noqa: E402
from export_sprites import full_rect

# (<bundle glob>: a glob, or @assets for every bundle holding art, bundle_index.py.)
GAME, OUT, PATTERN, *NAMES = sys.argv[1:]
want = set(NAMES)
os.makedirs(OUT, exist_ok=True)
bpath = os.path.join(OUT, "_borders.json")
borders = json.load(open(bpath)) if os.path.exists(bpath) else {}
# Then the bundles the container index lists an image of that name in (58.0 moved GlowyStar from
# ui_assets_all, MonkeyMoneyShop from asset_references, to asset_library).
images = [p for p in bundle_index.index() if os.path.splitext(os.path.basename(p))[0] in want
          and p.lower().endswith((".png", ".jpg", ".tga", ".psd"))]
bundles = bundle_index.expand(GAME, [PATTERN])
bundles += [b for b in bundle_index.expand(GAME, bundle_index.bundles_for(images)) if b not in bundles]
for bundle in bundles:
    if not want:
        break
    env = UnityPy.load(bundle)
    for o in env.objects:
        if o.type.name != "Sprite":
            continue
        s = o.read()
        if s.m_Name not in want:
            continue
        full_rect(s).save(os.path.join(OUT, s.m_Name + ".png"))
        b = s.m_Border
        borders[s.m_Name] = [b.x, b.y, b.z, b.w, s.m_PixelsToUnits]
        want.discard(s.m_Name)
        print(os.path.basename(bundle), s.m_Name, s.image.size)
json.dump(borders, open(bpath, "w"), indent=0)
if want:
    print("not found:", " ".join(sorted(want)))

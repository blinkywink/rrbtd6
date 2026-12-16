"""The arrows the game runs along the track between rounds (Simulation TrackArrowManager).

  python tools/assets/export_track_arrows.py <game> <local_extracted>

Writes game/track_arrows.json (GameData.trackArrowData as TrackArrowData.Def / the TrackArrowModel
ctor turn it into frames, the prefab sprite's world size, and each map's overrides from its
mechanics.json) and game/track_arrow.png (the TrackArrow prefab's sprite)."""
import glob
import json
import os
import sys

import UnityPy
from PIL import Image

sys.path.insert(0, os.path.dirname(__file__))
import bundle_index  # noqa: E402
from sprite_resolver import SpriteImages  # noqa: E402

GAME, OUT = sys.argv[1], sys.argv[2]
PREFAB = "Assets/TrackArrows/TrackArrow.prefab"
FULL = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")


def load_bundle(name):
    """UnityPy.load; asset_references is too big to decompress here, so then from its decompressed
    files in local_extracted/_bundle_cache (as export_model.load_bundle)."""
    try:
        return UnityPy.load(os.path.join(FULL, name))
    except MemoryError:
        for d in sorted(glob.glob(os.path.join(OUT, "_bundle_cache", glob.escape(name) + "-*"))):
            if os.path.isdir(d) and os.path.exists(os.path.join(d, ".complete")):
                return UnityPy.load(*[os.path.join(d, f) for f in sorted(os.listdir(d)) if f.startswith("CAB-")])
        raise


def data():
    env = UnityPy.load(bundle_index.game_data(GAME), *glob.glob(os.path.join(FULL, "*_monoscripts_*.bundle")))
    gd = env.container["Assets/Data/GameData.asset"]
    gd = gd.deref() if hasattr(gd, "deref") else gd
    d = gd.assets_file.objects[gd.read_typetree()["trackArrowData"]["m_PathID"]].read_typetree()
    rgba = lambda c: [c["r"], c["g"], c["b"], c["a"]]
    # TrackArrowModel..ctor (@0x1814975c0): speed / 60 and rate, subRate x 60, truncated to whole
    # frames; distanceToTravel 120.
    return {"speed": int(d["speed"] * (1.0 / 60.0)), "rate": int(d["rate"] * 60.0),
            "sub_rate": int(d["subRate"] * 60.0), "count": d["numOfArrows"], "distance": 120.0,
            "buffer": d["enterAndExitBuffer"],
            "first": [rgba(d["firstColorStart"]), rgba(d["firstColorEnd"])],
            "second": [rgba(d["secondColorStart"]), rgba(d["secondColorEnd"])]}


def sprite():
    """The prefab's SpriteRenderer: saved as track_arrow.png over its whole m_Rect; its size in world
    units. The prefab root's scale (0.6) is not used: Scene.PresentModels sets every display node's
    localScale to the entity's own (UnityDisplayNode.set_Scale), 1 for an arrow."""
    name = json.load(open(os.path.join(OUT, "all_container_paths.json")))[PREFAB]
    env = load_bundle(name)
    root = env.container[PREFAB]
    root = (root.deref() if hasattr(root, "deref") else root).read()
    parts = [getattr(c, "component", c).read() for c in root.m_Component]
    s = next(c for c in parts if type(c).__name__ == "SpriteRenderer").m_Sprite.read()
    images = SpriteImages(FULL)
    src = s if s.m_RD.texture.m_PathID else images.source(s)
    img = images.image(s).convert("RGBA")
    w, h = round(src.m_Rect.width), round(src.m_Rect.height)
    if img.size != (w, h):  # (atlas packing trims the transparent margins)
        off = src.m_RD.textureRectOffset
        full = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        full.paste(img, (round(off.x), round(h - off.y - img.size[1])))
        img = full
    img.save(os.path.join(OUT, "game", "track_arrow.png"))
    return [s.m_Rect.width / s.m_PixelsToUnits, s.m_Rect.height / s.m_PixelsToUnits]


def overrides():
    """Per map: Map.overrideTrackArrowDistance / Amount, and the ids of the paths with
    hideTrackArrows. (MapEvent.trackArrowsOnTrigger runs them again on a map event: not read.)"""
    maps = {}
    for path in sorted(glob.glob(os.path.join(OUT, "maps", "*", "mechanics.json"))):
        entry = {}

        def walk(o):
            if isinstance(o, dict):
                f, kind = o.get("fields"), o.get("type")
                if isinstance(f, dict) and isinstance(kind, str):
                    if f.get("overrideTrackArrowDistance"):
                        entry["distance"] = f["overrideTrackArrowDistance"]
                    if f.get("overrideTrackArrowAmount"):
                        entry["count"] = f["overrideTrackArrowAmount"]
                    if f.get("hideTrackArrows") and kind.endswith(".Path"):
                        entry.setdefault("hidden", []).append(o["id"])
                for v in o.values():
                    walk(v)
            elif isinstance(o, list):
                for v in o:
                    walk(v)

        walk(json.load(open(path, encoding="utf-8")))
        if entry:
            maps[os.path.basename(os.path.dirname(path))] = entry
    return maps


out = data()
out["size"] = sprite()
out["maps"] = overrides()
with open(os.path.join(OUT, "game", "track_arrows.json"), "w", encoding="utf-8") as f:
    json.dump(out, f)
print("track arrows:", out["size"], "maps with overrides:", sorted(out["maps"]))

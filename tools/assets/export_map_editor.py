"""Export the Map Editor's item tables (GameData.mapEditorData, a MapEditorData MonoBehaviour) for
community custom maps: props (prefab, baked areas), stamps, area / terrain / track textures.

Usage: python -I tools/assets/export_map_editor.py <game install> <out dir>
Writes <out dir>/map_editor.json and the textures the items name (<out dir>/textures/<name>.png).
VERIFIED-DECOMP (58.2): MapEditorPropData.Def @0x1814a85c0 reads GameData.mapEditorData (+0x110),
MapEditorData.TryGetMapEditorProp / ...StampData / ...BaseMapTextureData by item id; the props'
areas are MapEditorProp.bakedAreas (BakedPropArea.ToModel @0x181626700). See
docs/dev/research/custom-maps.md. Proprietary data: local use only.
"""
import glob
import json
import os
import re
import struct
import sys

import UnityPy

GAME, OUT = sys.argv[1:3]
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
idx = json.load(open("local_extracted/all_container_paths.json"))  # run from the repository root
PATH = "Assets/Data/GameData.asset"
env = UnityPy.load(os.path.join(AA, idx[PATH]), *glob.glob(os.path.join(AA, "*_monoscripts_*.bundle")))
obj = env.container[PATH]
obj = obj.deref() if hasattr(obj, "deref") else obj
af = obj.assets_file
med = af.objects[obj.read_typetree()["mapEditorData"]["m_PathID"]].read_typetree()

catalog = open(os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "catalog.bin"), "rb").read()


def u(o):
    return struct.unpack_from("<I", catalog, o)[0] if 0 <= o <= len(catalog) - 4 else 0


def guid_name(guid):
    """Addressables file name of a GUID key (as export_trophy_changes.asset_names: the key's
    location flag sits 4..80 bytes before it; the location's first u32 points at the name)."""
    if not guid:
        return None
    at = catalog.find(b"\x20\x00\x00\x00" + guid.encode())
    for k in range(4, 80, 4) if at >= 0 else ():
        v = u(at - k)
        if v & 0xC0000000 == 0x40000000:
            start = u(v & 0x3FFFFFFF)
            n = u(start - 4) if 4 <= start < len(catalog) else 0
            name = catalog[start:start + n] if 0 < n < 300 else b""
            if re.fullmatch(rb"[\x20-\x7e]+\.[A-Za-z0-9]+", name):
                return name.decode()
    return None


# File name -> container path, Map Editor folders first (names repeat across the game).
by_name = {}
for p in sorted(idx, key=lambda p: "/MapEditor/" not in p):
    by_name.setdefault(os.path.basename(p), p)


def asset(ref):
    name = guid_name((ref or {}).get("guidRef"))
    return by_name.get(name, name) if name else None


def rd(ref):
    return af.objects[ref["m_PathID"]].read_typetree()


def area(a):
    xy = lambda p: [p["x"], p["y"]]
    return {"name": a["name"], "polygon": [xy(p) for p in a["polygon"]],
            "holes": [[xy(p) for p in h.get("points", h) if isinstance(p, dict)] for h in a.get("holes") or []],
            "height": a["height"], "type": a["type"], "renderHeightOffset": a["renderHeightOffset"],
            "isBlocker": bool(a["isBlocker"]), "isDisabled": bool(a["isDisabled"]),
            "isInputBlocking": bool(a["isInputBlocking"]), "pivot": xy(a["pivotPoint"]),
            "blockerCircles": [[c["position"]["x"], c["position"]["y"], c["radius"]] for c in a.get("blockerCircles") or []],
            "filterInTowerSizes": a.get("filterInTowerSizes") or [], "filterInTowerSets": a.get("filterInTowerSets") or [],
            "filterOutSpecificTowers": a.get("filterOutSpecificTowers") or [],
            "doesNotHighlight": bool(a.get("doesNotHighlight")), "dontRemoveExistingTowers": bool(a.get("dontRemoveExistingTowers"))}


def item(t):
    return {"id": t["id"], "name": t["m_Name"], "group": t.get("groupId") or "", "tags": t.get("tags", 0)}


props = []
for r in med["mapEditorProps"]:
    t = rd(r)
    props.append({**item(t), "prefab": asset(t.get("asset")), "icon": asset(t.get("sprite")),
                  "propSetType": t.get("propSetType", 0), "bakeVersion": t.get("bakeVersion", 0),
                  "hasAnimator": bool(t.get("bakedHasValidAnimationController")),
                  "areas": [area(a) for a in t.get("bakedAreas") or []]})
stamps = [{**item(t), "texture": asset(t.get("texture"))} for t in map(rd, med["stampTextureData"])]
areas = [{**item(t), "shape": asset(t.get("spriteShape")), "areaType": t["areaType"],
          "blockingOnly": bool(t["isTowerPlacementBlockingOnly"]), "removable": bool(t["isRemoveableArea"])}
         for t in map(rd, med["areaTextureData"])]
terrains = [{**item(t), "material": asset(t.get("material")), "baseAreaType": t["baseAreaType"]}
            for t in map(rd, med["mapTextureData"])]
tracks = [{**item(t), "shape": asset(t.get("spriteShape"))} for t in map(rd, med["trackTextureData"])]

os.makedirs(os.path.join(OUT, "textures"), exist_ok=True)
sprite_info = {}


def load_bundles(paths):
    files = sorted({os.path.join(AA, idx[p]) for p in paths if p in idx})
    return UnityPy.load(*files, *glob.glob(os.path.join(AA, "*_monoscripts_*.bundle"))) if files else None


def save_tex(o):
    """Write a Texture2D or Sprite as textures/<name>.png once (a Sprite as its rect cut from its
    atlas, pivot / pixels-per-unit in sprites.json); returns the file name."""
    t = o.read()
    # Names repeat ("Sprite Shape Fill" in several tracks): the object's path id keeps them apart.
    name = f"{t.m_Name}_{o.path_id & 0xFFFFFFFF:08x}.png"
    if o.type.name == "Sprite":
        sprite_info[name] = {"rect": [t.m_Rect.x, t.m_Rect.y, t.m_Rect.width, t.m_Rect.height],
                             "pivot": [t.m_Pivot.x, t.m_Pivot.y], "ppu": t.m_PixelsToUnits,
                             "border": [t.m_Border.x, t.m_Border.y, t.m_Border.z, t.m_Border.w]}
    dest = os.path.join(OUT, "textures", name)
    if not os.path.exists(dest):
        t.image.save(dest)
    return name


def follow(o, ref):
    """The object a PPtr in `o`'s file points at (None for an empty or external reference)."""
    if not ref or not ref.get("m_PathID"):
        return None
    f = o.assets_file
    if ref.get("m_FileID"):
        ext = f.externals[ref["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
        f = next((x for x in f.parent.files.values() if getattr(x, "name", "").lower() == ext), None) if f.parent else None
        if f is None:
            for e in tex_env.files.values():
                for x in getattr(e, "files", {}).values():
                    if getattr(x, "name", "").lower() == ext:
                        f = x
        if f is None:
            return None
    return f.objects.get(ref["m_PathID"])


# Textures: a stamp's Texture2D, an area's / track's SpriteShape fill texture (and its edge sprites'
# textures), a terrain material's textures.
wanted = [x["texture"] for x in stamps] + [x["shape"] for x in areas + tracks] + [x["material"] for x in terrains]
tex_env = load_bundles([w for w in wanted if w])
cont = {k: v for k, v in tex_env.container.items()} if tex_env else {}
for x in stamps + areas + tracks + terrains:
    path = x.get("texture") or x.get("shape") or x.get("material")
    o = cont.get(path)
    o = o.deref() if hasattr(o, "deref") else o
    if o is None:
        continue
    if o.type.name in ("Texture2D", "Sprite"):
        x["png"] = save_tex(o)
    elif o.type.name == "Material":
        envs = o.read_typetree()["m_SavedProperties"]["m_TexEnvs"]
        x["textures"] = {}
        for k, v in envs:
            to = follow(o, v["m_Texture"])
            if to is not None and to.type.name == "Texture2D":
                x["textures"][k] = {"png": save_tex(to), "scale": [v["m_Scale"]["x"], v["m_Scale"]["y"]],
                                    "offset": [v["m_Offset"]["x"], v["m_Offset"]["y"]]}
    else:  # MonoBehaviour SpriteShape (Unity.2D.SpriteShape)
        tt = o.read_typetree()
        fo = follow(o, tt.get("m_FillTexture"))
        if fo is not None and fo.type.name == "Texture2D":
            x["fill_png"] = save_tex(fo)
        x["fill_offset"] = tt.get("m_FillOffset", 0.0)
        x["use_sprite_borders"] = bool(tt.get("m_UseSpriteBorders"))

        def sprites(refs):
            out = []
            for r in refs:
                so = follow(o, r)
                out.append(save_tex(so) if so is not None and so.type.name == "Sprite" else None)
            return out
        x["angles"] = [{"start": a["m_Start"], "end": a["m_End"], "order": a["m_Order"], "sprites": sprites(a["m_Sprites"])}
                       for a in tt.get("m_Angles") or []]
        x["corners"] = [{"type": c["m_CornerType"], "sprites": sprites(c["m_Sprites"])} for c in tt.get("m_CornerSprites") or []]

with open(os.path.join(OUT, "textures", "sprites.json"), "w") as f:
    json.dump(sprite_info, f, indent=0)
doc ={"props": props, "stamps": stamps, "areas": areas, "terrains": terrains, "tracks": tracks}
with open(os.path.join(OUT, "map_editor.json"), "w") as f:
    json.dump(doc, f, indent=0)
missing = [(k, x["name"]) for k, v in doc.items() for x in v
           if not (x.get("prefab") or x.get("texture") or x.get("shape") or x.get("material"))]
print(f"map editor: {len(props)} props ({sum(bool(p['areas']) for p in props)} with areas), {len(stamps)} stamps, "
      f"{len(areas)} area textures, {len(terrains)} terrains, {len(tracks)} tracks; unresolved: {missing[:8]}")

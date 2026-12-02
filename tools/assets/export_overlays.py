"""GameData.bloonOverlayData (BloonOverlayData.overlayTypes): each mutator overlayType's
BloonOverlayScriptable, its displayLayer and its prefab per BloonOverlayClass. Written into
game.json's "overlays" ({type: {"layer": n, "assets": {class: prefab stem}}}); build_game_data.py
keeps it. The names don't always follow "<class><type>" (AlchemistGold -> RedRubberToGold).
Setup's game_data step runs it after build_game_data.py (a fresh install had no table, and planned
122 of the 279 overlay prefabs).

    tools/.venv/Scripts/python.exe -I tools/assets/export_overlays.py [<game install>]

Proprietary data: local use only.
"""
import json
import os
import sys
from pathlib import Path

import UnityPy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bundle_index  # noqa: E402

GAME = sys.argv[1] if len(sys.argv) > 1 else r"C:\Program Files (x86)\Steam\steamapps\common\BloonsTD6"
L = Path("local_extracted")
# Il2Cpp.BloonOverlayClass in order (Invalid is -1); same list as build_game_data.py.
CLASSES = ['Red', 'Blue', 'Green', 'Yellow', 'Pink', 'White', 'RedRegrow', 'BlueRegrow', 'GreenRegrow', 'YellowRegrow',
           'PinkRegrow', 'WhiteRegrow', 'Moab', 'Bfb', 'Zomg', 'Ddt', 'Bad', 'Bloonarius', 'Lych', 'MiniLych', 'Vortex',
           'Dreadbloon', 'Blastapopoulos', 'Wild']


def main():
    bundle = bundle_index.game_data(GAME, L)
    prefabs = json.loads((L / "catalog_prefabs.json").read_text(encoding="utf-8"))
    env = UnityPy.load(bundle)
    by_id, table = {}, None
    for o in env.objects:
        if o.type.name != "MonoBehaviour":
            continue
        try:
            t = o.read_typetree()
        except Exception:
            continue
        if "overlayTypes" in t:
            table = t["overlayTypes"]
        elif "assets" in t and "displayLayer" in t:
            by_id[o.path_id] = t
    out = {}
    for key, ref in zip(table["keys"], table["values"]):
        s = by_id.get(ref["m_PathID"])
        if s is None:
            continue
        assets = {}
        for c, v in zip(s["assets"]["keys"], s["assets"]["values"]):
            p = prefabs.get(v.get("guidRef") or "")
            if 0 <= c < len(CLASSES) and p:
                assets[CLASSES[c]] = p.rsplit("/", 1)[-1].removesuffix(".prefab")
        out[key] = {"layer": s["displayLayer"], "assets": assets}
    gp = L / "game/game.json"
    game = json.loads(gp.read_text(encoding="utf-8"))
    game["overlays"] = out
    gp.write_text(json.dumps(game, indent=1), encoding="utf-8")
    print(len(out), "overlay types;", sum(len(v["assets"]) for v in out.values()), "prefabs")


if __name__ == "__main__":
    main()

"""The sim's animation curves (the AnimCurves ScriptableObject in game_data_assets_all), into
local_extracted/game/anim_curves.json.

    python -I export_anim_curves.py <game install>

MoveWithAnimator (Initialise / Process, 58.2 @0x1813599b0 / @0x181359cc0) looks a spawn's curve up by
id (AnimCurve.GetAnimCurveData: the boss spawns' BloonariusAttackSpew, BleedRight..., BlastFireball)
and evaluates curvePosX / Y / Z / Scale. Each curve is written as its keys [time, value, inSlope,
outSlope] and the wrap modes (m_PreInfinity / m_PostInfinity: 2 = clamp); weighted keys aren't
supported by the runtime, so the export refuses them. Proprietary data: local use only.
"""
import glob
import json
import os
import sys
from pathlib import Path

import UnityPy

OUT = Path("local_extracted/game/anim_curves.json")
AXES = {"curvePosX": "x", "curvePosY": "y", "curvePosZ": "z", "curveScale": "scale"}


def curve(c, cid):
    for k in c["m_Curve"]:
        if k.get("weightedMode", 0):
            raise SystemExit(f"{cid}: weighted key, not supported by boss_logic::AnimCurve")
    return {"keys": [[k["time"], k["value"], k["inSlope"], k["outSlope"]] for k in c["m_Curve"]],
            "pre": c["m_PreInfinity"], "post": c["m_PostInfinity"]}


def main():
    game = sys.argv[1]
    full = os.path.join(game, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
    path = glob.glob(os.path.join(full, "game_data_assets_all_*.bundle"))[0]
    env = UnityPy.load(path)
    curves = None
    for o in env.objects:
        if o.type.name != "MonoBehaviour":
            continue
        try:
            t = o.read_typetree()
        except Exception:
            continue
        items = (t.get("list") or {}).get("items") if isinstance(t.get("list"), dict) else None
        if t.get("m_Name") == "AnimCurves" and items and "curvePosX" in items[0]:
            curves = {it["id"]: {AXES[a]: curve(it[a], it["id"]) for a in AXES} for it in items}
            break
    if curves is None:
        raise SystemExit("AnimCurves not found in " + path)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(curves, separators=(",", ":")), encoding="utf-8")
    print(len(curves), "anim curves", flush=True)


if __name__ == "__main__":
    main()

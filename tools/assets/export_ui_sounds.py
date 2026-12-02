"""The UI's sound clips, by the game's own references: local_extracted/ui/runtime/ui_sounds.json.

BTD6's menus don't give Buttons a click sound of their own: the Buttons' persistent onClick calls to
PlayClickSound / PlayClick2Sound / PlayReturnSound... have no target (dead), so a click is silent
unless the handler plays a clip. The handlers play AudioClip fields of their components
(MenuManager.OpenMenu: buttonClick2Sound; MenuManager.Back: return2Sound; Popup.PlayClickSound:
clickSound; InGame.PlayFastForwardClicked: clickSound; RightMenu.TogglePowersMenu: clickSound;
TSMButton.OnButtonPressed: one of its sounds...). This writes those fields' clip names:

    {"fields": {"<Class>.<field>": "<clip>"}          (the first scene's value; "" for none)
     "variants": {"<Class>.<field>": {"<clip>": n}}   (every value seen, when they differ)
     "tsm_buttons": {"<theme>": {"<buttonId>": ["<clip>", ...]}}   (TSMButton.sounds of the
                                                       Tower Selection Menu and its themes)
     "drag": [{"scene", "path", "clip", "volumeControlType"}]  (PlaySoundOnDrag sliders)}

Clips in the shared asset bundles are named through audio/clip_index.json (export_audio.py),
so the big asset bundles needn't load here; clips inside the UI scenes' own files are read directly.

Usage: python -I tools/assets/export_ui_sounds.py <game install> [out json [bundle or CAB file...]]
"""
import json
import os
import sys
from collections import Counter, defaultdict
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bundle_index  # noqa: E402

import UnityPy

UnityPy.config.FALLBACK_UNITY_VERSION = "2022.3.0f1"
GAME = sys.argv[1]
OUT = sys.argv[2] if len(sys.argv) > 2 else "local_extracted/ui/runtime/ui_sounds.json"
# (Further bundle / serialized files to read, e.g. a cached CAB of the asset bundle.)
EXTRA = sys.argv[3:]
INDEX = os.path.join(bundle_index.extracted_root(), "audio", "clip_index.json")


def main():
    index = {}
    try:
        with open(INDEX, encoding="utf-8") as f:
            index = {cab.lower(): ids for cab, ids in json.load(f).items()}
    except (OSError, ValueError):
        print("no audio/clip_index.json (export_audio.py): shared clips stay unnamed", flush=True)
    themes = bundle_index.bundles_under("Assets/UI - New/InGameUi/Prefabs")
    bundles = bundle_index.expand(GAME, ["*_monoscripts_*.bundle", "ui_scenes_all_*.bundle",
                                         "initial_loading_ui_scenes_all_*.bundle", *themes]) + EXTRA
    env = UnityPy.load(*bundles)
    files = {}
    for f in env.files.values():
        for sf in [f, *getattr(f, "files", {}).values()]:
            if getattr(sf, "objects", None) and getattr(sf, "name", None):
                files[sf.name.lower()] = sf

    def resolve(owner, p):
        fid, pid = p["m_FileID"], p["m_PathID"]
        if pid == 0:
            return None
        if fid == 0:
            return owner.assets_file.objects.get(pid)
        sf = files.get(owner.assets_file.externals[fid - 1].path.lower().rsplit("/", 1)[-1])
        return sf.objects.get(pid) if sf else None

    def clip(owner, p):
        """An AudioClip reference's clip name; None when it isn't one (or is empty)."""
        if not isinstance(p, dict) or set(p) != {"m_FileID", "m_PathID"} or not p["m_PathID"]:
            return None
        o = resolve(owner, p)
        if o is not None:
            return o.read_typetree()["m_Name"] if o.type.name == "AudioClip" else None
        if p["m_FileID"] == 0:
            return None
        cab = owner.assets_file.externals[p["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
        return index.get(cab, {}).get(str(p["m_PathID"]))

    scripts = {}

    def script(o, t):
        p = t.get("m_Script") or {}
        key = (o.assets_file.name, p.get("m_FileID"), p.get("m_PathID"))
        if key not in scripts:
            s = resolve(o, p) if p else None
            scripts[key] = s.read_typetree().get("m_ClassName", "?") if s is not None else "?"
        return scripts[key]

    def go_path(o, t):
        names, go = [], resolve(o, t["m_GameObject"])
        while go is not None and len(names) < 32:
            g = go.read_typetree()
            names.append(g["m_Name"])
            tr = next((c for c in (resolve(go, x["component"]) for x in g["m_Component"])
                       if c is not None and c.type.name in ("Transform", "RectTransform")), None)
            father = tr.read_typetree()["m_Father"] if tr is not None else {"m_PathID": 0}
            ft = resolve(tr, father) if father["m_PathID"] else None
            go = resolve(ft, ft.read_typetree()["m_GameObject"]) if ft is not None else None
        return "/".join(reversed(names))

    fields, variants, tsm, drag = {}, defaultdict(Counter), {}, []
    # Scenes first in name order, then the theme prefabs; the default theme's buttons win.
    order = sorted(files.items(), key=lambda kv: kv[0])
    for name, sf in order:
        if "monoscripts" in name:
            continue
        for _, o in sorted(sf.objects.items()):
            if o.type.name != "MonoBehaviour":
                continue
            try:
                t = o.read_typetree()
            except Exception:  # noqa: BLE001 (scripts without a type tree)
                continue
            cls = script(o, t)
            for k, v in t.items():
                if "ound" not in k:
                    continue
                if cls == "TSMButton" and k == "sounds" and isinstance(v, list):
                    # (A skinnable button plays its soundsRef instead: skin-dependent references.)
                    clips = [c for c in (clip(o, x) for x in v) if c]
                    if clips and not t.get("isSkinnable"):
                        theme = go_path(o, t).split("/", 1)[0]
                        tsm.setdefault(theme, {})[t.get("buttonId") or ""] = clips
                    continue
                c = clip(o, v)
                if c is None and not (isinstance(v, dict) and set(v) == {"m_FileID", "m_PathID"}):
                    continue
                key = f"{cls}.{k}"
                fields.setdefault(key, c or "")
                variants[key][c or ""] += 1
                if cls == "PlaySoundOnDrag" and c:
                    drag.append({"scene": sf.name, "path": go_path(o, t), "clip": c,
                                 "volumeControlType": t.get("volumeControlType", 0)})
    out = {"fields": dict(sorted(fields.items())),
           "variants": {k: dict(v) for k, v in sorted(variants.items()) if len(v) > 1},
           "tsm_buttons": dict(sorted(tsm.items())), "drag": drag}
    os.makedirs(os.path.dirname(os.path.abspath(OUT)), exist_ok=True)
    pending = OUT + ".pending"
    with open(pending, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
    os.replace(pending, OUT)
    named = sum(1 for c in fields.values() if c)
    print("ui sounds:", named, "of", len(fields), "fields named,", len(tsm), "TSM buttons", flush=True)


try:
    main()
except Exception as e:  # noqa: BLE001 (the client has the game's clips as fallbacks: never stop setup)
    print("export_ui_sounds failed; the client uses its fallback clips:", type(e).__name__, e, flush=True)

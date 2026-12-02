"""Export original UI controller references and decoded Animator curves and endpoints.

Usage: python export_ui_runtime.py GAME OUT SceneName ...
Output is extracted proprietary data and must remain under local_extracted/.
Values and polynomial coefficients come from Unity streamed/dense/constant curves.
"""
import json
import math
import struct
import sys
import zlib
from pathlib import Path

GAME, OUT, *SCENES = sys.argv[1:]
import glob
import os
import UnityPy
base = Path(GAME)/"BloonsTD6_Data/StreamingAssets/aa/StandaloneWindows64/Full"
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bundle_index
# ("@assets": every bundle holding art, bundle_index.py.) Plus the bundles the container index
# names for the prefab: sources, wherever an update put them.
patterns = os.environ.get('RRBTD6_UI_BUNDLES', '*_monoscripts_*.bundle;ui_scenes_all_*.bundle;@assets').split(';')
bundles = bundle_index.expand(GAME, patterns)
bundles += [p for p in bundle_index.expand(GAME, bundle_index.bundles_for(
    [s[7:].partition("=")[0] for s in SCENES if s.startswith("prefab:")])) if p not in bundles]
env = UnityPy.load(*bundles)
files = {sf.name.lower():sf for f in env.files.values() for sf in [f,*getattr(f,"files",{}).values()] if hasattr(sf,"objects") and getattr(sf,"name",None)}

def resolve(owner, pointer):
    pid, fid = pointer["m_PathID"], pointer["m_FileID"]
    if not pid: return None
    if not fid: return owner.assets_file.objects.get(pid)
    file = files.get(owner.assets_file.externals[fid-1].path.rsplit("/",1)[-1].lower())
    return file.objects.get(pid) if file else None

def script_name(owner, pointer):
    obj = resolve(owner,pointer)
    return obj.read().m_ClassName if obj else None


def values(clip, time):
    data = clip["m_MuscleClip"]["m_Clip"]["data"]
    streamed = data["m_StreamedClip"]
    out = [0.0] * streamed["curveCount"]
    raw = struct.pack("<%dI" % len(streamed["data"]), *streamed["data"])
    pos = 0
    while pos < len(raw):
        t, count = struct.unpack_from("<fI", raw, pos)
        pos += 8
        for _ in range(count):
            index, a, b, c, d = struct.unpack_from("<I4f", raw, pos)
            pos += 20
            if t <= time and index < len(out):
                dt = time - t
                out[index] = ((a * dt + b) * dt + c) * dt + d
    dense = data["m_DenseClip"]
    count = dense["m_CurveCount"]
    if count:
        f = max(0.0, min(dense["m_FrameCount"] - 1, (time - dense["m_BeginTime"]) * dense["m_SampleRate"]))
        i = int(f)
        j = min(i + 1, dense["m_FrameCount"] - 1)
        samples = dense["m_SampleArray"]
        out += [samples[i * count + k] * (1 - (f-i)) + samples[j * count + k] * (f-i) for k in range(count)]
    return out + data["m_ConstantClip"]["data"]


def curves(clip):
    """Keep original cubic coefficients; no resampling or guessed easing."""
    data = clip["m_MuscleClip"]["m_Clip"]["data"]
    streamed = data["m_StreamedClip"]
    out = [[] for _ in range(streamed["curveCount"])]
    raw = struct.pack("<%dI" % len(streamed["data"]), *streamed["data"])
    pos = 0
    while pos < len(raw):
        t, count = struct.unpack_from("<fI", raw, pos)
        pos += 8
        for _ in range(count):
            index, a, b, c, d = struct.unpack_from("<I4f", raw, pos)
            pos += 20
            if index < len(out) and math.isfinite(t):
                out[index].append([t, a, b, c, d])
    dense = data["m_DenseClip"]
    count, frames = dense["m_CurveCount"], dense["m_FrameCount"]
    for channel in range(count):
        keys = []
        for frame in range(frames):
            value = dense["m_SampleArray"][frame * count + channel]
            slope = ((dense["m_SampleArray"][(frame+1)*count+channel]-value) * dense["m_SampleRate"]) if frame+1 < frames else 0.0
            keys.append([dense["m_BeginTime"] + frame / dense["m_SampleRate"], 0.0, 0.0, slope, value])
        out.append(keys)
    for value in data["m_ConstantClip"]["data"]:
        out.append([[0.0, 0.0, 0.0, 0.0, value]])
    return out


def walk(go, path=""):
    t = go.read_typetree()
    path = path + "/" + t["m_Name"] if path else t["m_Name"]
    yield go, path
    for c in t["m_Component"]:
        component = resolve(go, c["component"])
        if component and component.type.name in ("Transform", "RectTransform"):
            for child in component.read_typetree()["m_Children"]:
                tr = resolve(component, child)
                if tr:
                    obj = resolve(tr, tr.read_typetree()["m_GameObject"])
                    if obj:
                        yield from walk(obj, path)


def target(owner, pointer, paths):
    obj = resolve(owner, pointer)
    if obj is None:
        return None
    data = obj.read_typetree()
    if obj.type.name == "GameObject":
        return paths.get(obj.path_id, data.get("m_Name"))
    if "m_GameObject" in data:
        return paths.get(data["m_GameObject"]["m_PathID"])
    return data.get("m_Name")


CONDITION_MODES = {1: "If", 2: "IfNot", 3: "Greater", 4: "Less", 6: "Equals", 7: "NotEqual"}


def state_machine(ctrl, clip_names):
    """The controller's first layer: its default state, each state's clips (by the controller's
    m_AnimationClips index, override names applied) and the transitions with their conditions
    (parameter, mode, threshold), hasExitTime and exitTime; "any" for the Any State's."""
    tos = {int(k): v for k, v in ctrl.get("m_TOS", [])}
    machines = ctrl.get("m_Controller", {}).get("m_StateMachineArray", [])
    if not machines:
        return None
    d = machines[0]["data"]
    states = d["m_StateConstantArray"]
    names = [tos.get(st["data"]["m_NameID"], str(st["data"]["m_NameID"])) for st in states]

    def transition(tr):
        x = tr["data"]
        dst = x["m_DestinationState"]
        return {"to": names[dst] if dst < len(names) else None,
                "conds": [[tos.get(c["data"]["m_EventID"], str(c["data"]["m_EventID"])),
                           CONDITION_MODES.get(c["data"]["m_ConditionMode"], c["data"]["m_ConditionMode"]),
                           c["data"]["m_EventThreshold"]] for c in x["m_ConditionConstantArray"]],
                "exit": bool(x.get("m_HasExitTime")), "at": x.get("m_ExitTime", 0.0)}

    out = []
    for st, name in zip(states, names):
        clips = [clip_names[n["data"]["m_ClipID"]] for bt in st["data"].get("m_BlendTreeConstantArray", [])
                 for n in bt["data"]["m_NodeArray"]
                 if n["data"].get("m_ClipID") is not None and n["data"]["m_ClipID"] < len(clip_names)]
        out.append({"name": name, "clips": clips, "speed": st["data"].get("m_Speed", 1.0),
                    "transitions": [transition(tr) for tr in st["data"]["m_TransitionConstantArray"]]})
    default = d.get("m_DefaultState", 0)
    return {"default": names[default] if default < len(names) else None, "states": out,
            "any": [transition(tr) for tr in d.get("m_AnyStateTransitionConstantArray", [])]}


PROPERTY_NAMES = ["m_AnchoredPosition.x", "m_AnchoredPosition.y", "m_SizeDelta.x", "m_SizeDelta.y",
                  "m_Pivot.x", "m_Pivot.y", "m_AnchorMin.x", "m_AnchorMin.y", "m_AnchorMax.x", "m_AnchorMax.y",
                  "m_fontColor.r", "m_fontColor.g", "m_fontColor.b", "m_fontColor.a", "m_Alpha", "m_IsActive", "m_Enabled", "m_Color.r", "m_Color.g", "m_Color.b", "m_Color.a"]
PROPERTIES = {zlib.crc32(p.encode()): p for p in PROPERTY_NAMES}
Path(OUT).mkdir(parents=True, exist_ok=True)
for scene in SCENES:
    if scene.startswith("prefab:"):
        source=scene[7:]
        source,_,alias=source.partition("=")
        root=env.container[source]
        root=root.deref() if hasattr(root,"deref") else root
        roots=[root]
        scene=alias or Path(source).stem
    else:
        roots=None
    scene_path = "Assets/UI - New/Scenes/" + scene + ".unity"
    cab = next((v for o in env.objects if o.type.name == "AssetBundle"
                for k,v in o.read_typetree().get("m_SceneHashes", []) if k == scene_path), None)
    if cab is None and roots is None:
        matches = [v for o in env.objects if o.type.name == "AssetBundle"
                   for k,v in o.read_typetree().get("m_SceneHashes", [])
                   if k.rsplit("/",1)[-1].lower() == (scene+".unity").lower()]
        if len(matches) != 1:
            raise ValueError(f"Scene {scene}: expected one scene match, got {len(matches)}")
        cab = matches[0]
    if roots is None:
        sf = files[cab.lower()]
        roots = []
        for o in sf.objects.values():
            if o.type.name in ("Transform", "RectTransform"):
                t = o.read_typetree()
                if not t["m_Father"]["m_PathID"]:
                    roots.append(resolve(o, t["m_GameObject"]))
    nodes = [item for root in roots for item in walk(root)]
    paths = {o.path_id:p for o,p in nodes}
    result = {"scene": scene, "scripts": [], "animators": []}
    for go,path in nodes:
        for ref in go.read_typetree()["m_Component"]:
            co = resolve(go, ref["component"])
            if not co:
                continue
            t = co.read_typetree()
            if co.type.name == "MonoBehaviour":
                name = script_name(co,t["m_Script"])
                if name in ("HeroUpgradeDetails", "HeroButton", "HeroUpgradeButton", "MonkeySelectMenu", "MonkeyButton", "UpgradeScreen"):
                    refs = {k:target(co,v,paths) for k,v in t.items()
                            if isinstance(v,dict) and "m_FileID" in v and "m_PathID" in v}
                    arrays = {k:[target(co,p,paths) for p in v] for k,v in t.items()
                              if isinstance(v,list) and v and isinstance(v[0],dict) and "m_PathID" in v[0]}
                    # Plain Color fields (e.g. UpgradeScreen.backgroundColour for CommonBackgroundScreen).
                    colors = {k:[v["r"],v["g"],v["b"],v["a"]] for k,v in t.items()
                              if isinstance(v,dict) and set(v) == {"r","g","b","a"}}
                    result["scripts"].append({"path":path,"type":name,"refs":refs,"arrays":arrays,"colors":colors})
            if co.type.name != "Animator":
                continue
            controller = resolve(co,t["m_Controller"])
            if not controller:
                continue
            ctrl = controller.read_typetree()
            # An AnimatorOverrideController: its base controller's clips (the states), each replaced
            # by its override where it has one.
            override, owner, overrides = None, controller, {}
            if "m_AnimationClips" not in ctrl and "m_Controller" in ctrl:
                base = resolve(controller, ctrl["m_Controller"])
                if base:
                    override, owner = ctrl.get("m_Name"), base
                    overrides = {pair["m_OriginalClip"]["m_PathID"]: pair["m_OverrideClip"] for pair in ctrl.get("m_Clips", [])
                                 if pair.get("m_OverrideClip", {}).get("m_PathID")}
                    ctrl = base.read_typetree()
            prefix = path + "/"
            hashes = {0:path, **{zlib.crc32(p[len(prefix):].encode()):p for _,p in nodes if p.startswith(prefix)}}
            clips = []
            for pointer in ctrl.get("m_AnimationClips",[]):
                original = resolve(owner,pointer)
                replacement = overrides.get(pointer["m_PathID"])
                obj = resolve(controller, replacement) if replacement else original
                if not obj:
                    continue
                clip = obj.read_typetree()
                if "m_MuscleClip" not in clip:
                    continue
                muscle = clip["m_MuscleClip"]
                samples = [values(clip,muscle[k]) for k in ("m_StartTime","m_StopTime")]
                channels = curves(clip)
                bindings, index = [], 0
                for b in clip["m_ClipBindingConstant"]["genericBindings"]:
                    n = {1:3,2:4,3:3,4:3}.get(b["attribute"],1) if b["typeID"] == 4 else 1
                    bindings.append({"path":hashes.get(b["path"]), "path_hash":b["path"],
                                     "type":b["typeID"],"attribute":b["attribute"],
                                     "property":PROPERTIES.get(b["attribute"]),
                                     "start":samples[0][index:index+n],"end":samples[1][index:index+n],
                                     "curves":channels[index:index+n]})
                    index += n
                entry = {"name":clip["m_Name"], "start":muscle["m_StartTime"],"stop":muscle["m_StopTime"],"loop":bool(muscle["m_LoopTime"]),
                         "bindings":bindings}
                if replacement and original:
                    entry["replaces"] = original.read_typetree().get("m_Name")
                clips.append(entry)
            # (An override keeps its own name, as before; its base controller's name beside it.)
            animator = {"path":path,"controller":override or ctrl.get("m_Name"),"clips":clips}
            if override:
                animator["base"] = ctrl.get("m_Name")
            # The state machine (which clip plays when): clip names by m_AnimationClips index.
            clip_names = []
            for pointer in ctrl.get("m_AnimationClips",[]):
                replacement = overrides.get(pointer["m_PathID"])
                obj = resolve(controller, replacement) if replacement else resolve(owner, pointer)
                clip_names.append(obj.read_typetree().get("m_Name") if obj else None)
            machine = state_machine(ctrl, clip_names)
            if machine:
                animator["states"] = machine
            result["animators"].append(animator)
    destination = Path(OUT)/(scene+".json")
    destination.write_text(json.dumps(result,indent=1,allow_nan=False),encoding="utf8")
    print(scene,len(result["scripts"]),"controllers;",len(result["animators"]),"animators")

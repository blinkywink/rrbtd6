"""The Trophy Store pets' Animator controllers (the display prefab's first Animator) as
models/pets/<display>/animator.json, for renderer/src/pets.rs's state machine:

  params      {name: [type, default]}  (Unity AnimatorControllerParameterType: 1 Float, 3 Int, 4 Bool)
  entry       the layer's default state
  states      [{name, ids (its own m_FullPathID, then each enclosing state machine's), clip, speed,
               tr: [{to, if: [[param, mode, threshold]], exit (normalized exit time or null), dur (seconds when
               fixed, else of the source state's length), fixed, offset (normalized, into the destination),
               interrupt (TransitionInterruptionSource)}]}]
  selectors   [{id, entry, tr: [{to, if}]}]   (a transition's `to` >= 30000 is selector to - 30000)
  behaviours  [{ids, kind: "random_idle", count, weights} | {ids, kind: "repeat", count, param}]

The simulation side (Wander, docs/dev/PETS.md) only sets the "State" int (DisplayNode.AnimationState:
0 idle, 1 moving) and the "PetIdle" bool (UnityDisplayNode.SetPetIdle); the clips come from these
graphs: AnimatorRandomIdleSelector (@0x1804dcff0) picks the "Idle" int on entering its states,
AnimatorRepeat (@0x1804dd250) counts repeats in a bool. Condition modes: 1 If, 2 IfNot, 3 Greater,
4 Less, 6 Equals, 7 NotEqual.

    python tools/assets/export_pet_animators.py <game install> <local_extracted>
"""
import json
import os
import sys
import zlib
from pathlib import Path

GAME, ROOT = sys.argv[1], Path(sys.argv[2])
sys.path.insert(0, os.path.dirname(__file__))
sys.argv = [sys.argv[0], GAME, str(ROOT / "models" / "pets"), "prefab", "asset_references_assets_all"]
import export_model as em  # noqa: E402
from export_cache import PrefabIndex  # noqa: E402


def animator_of(root):
    af = root.assets_file
    stack = [root.read_typetree()]
    while stack:
        go = stack.pop()
        for c in go["m_Component"]:
            o = af.objects.get(c["component"]["m_PathID"])
            if o is None:
                continue
            if o.type.name == "Animator":
                return o
            if o.type.name == "Transform":
                for ch in reversed(o.read_typetree()["m_Children"]):
                    t = af.objects[ch["m_PathID"]].read_typetree()
                    stack.append(af.objects[t["m_GameObject"]["m_PathID"]].read_typetree())
    return None


def export(an, out):
    af = an.assets_file
    ctl = em.resolve(af, an.read_typetree()["m_Controller"])
    if ctl is None:
        return False
    ct = ctl.read_typetree()
    over = {}
    if "m_AnimationClips" not in ct:  # AnimatorOverrideController
        over = {c["m_OriginalClip"]["m_PathID"]: c["m_OverrideClip"] for c in ct["m_Clips"] if c["m_OverrideClip"]["m_PathID"]}
        ctl = em.resolve(ctl.assets_file, ct["m_Controller"])
        ct = ctl.read_typetree()
    tos = {int(k): v for k, v in ct["m_TOS"]}
    clips = []
    for c in ct["m_AnimationClips"]:
        o = em.resolve(ctl.assets_file, over.get(c["m_PathID"], c))
        clips.append(o.read_typetree()["m_Name"] if o is not None else None)
    C = ct["m_Controller"]
    values = C["m_Values"]["data"]["m_ValueArray"]
    dv = C["m_DefaultValues"]["data"]
    typed = {1: dv.get("m_FloatValues", []), 3: dv.get("m_IntValues", []), 4: dv.get("m_BoolValues", []), 9: dv.get("m_BoolValues", [])}
    params = {}
    for v in values:
        arr = typed.get(v["m_Type"], [])
        params[tos.get(v["m_ID"], str(v["m_ID"]))] = [v["m_Type"], arr[v["m_Index"]] if v["m_Index"] < len(arr) else 0]

    def conds(cs):
        return [[tos.get(x["data"]["m_EventID"], str(x["data"]["m_EventID"])), x["data"]["m_ConditionMode"], x["data"]["m_EventThreshold"]] for x in cs]
    sm = C["m_StateMachineArray"][0]["data"]
    states = []
    for sc in sm["m_StateConstantArray"]:
        st = sc["data"]
        path = tos.get(st["m_FullPathID"], "")
        parts = path.split(".")
        # The enclosing state machines' ids: StringToHash (crc32) of each path prefix.
        ids = [st["m_FullPathID"]] + [zlib.crc32(".".join(parts[:k]).encode()) for k in range(len(parts) - 1, 0, -1)]
        bt = st.get("m_BlendTreeConstantArray") or []
        ci = bt[0]["data"]["m_NodeArray"][0]["data"]["m_ClipID"] if bt and bt[0]["data"]["m_NodeArray"] else None
        tr = [{"to": t["data"]["m_DestinationState"], "if": conds(t["data"]["m_ConditionConstantArray"]),
               "exit": t["data"]["m_ExitTime"] if t["data"]["m_HasExitTime"] else None,
               "dur": t["data"]["m_TransitionDuration"], "fixed": bool(t["data"].get("m_HasFixedDuration", True)),
               "offset": t["data"].get("m_TransitionOffset", 0.0),
               "interrupt": t["data"].get("m_InterruptionSource", 0)}
              for t in st["m_TransitionConstantArray"]]
        states.append({"name": path, "ids": ids, "clip": clips[ci] if ci is not None and ci < len(clips) else None,
                       "speed": st["m_Speed"], "tr": tr})
    selectors = [{"id": s["data"]["m_FullPathID"], "entry": bool(s["data"]["m_IsEntry"]),
                  "tr": [{"to": t["data"]["m_Destination"], "if": conds(t["data"]["m_ConditionConstantArray"])}
                         for t in s["data"]["m_TransitionConstantArray"]]}
                 for s in sm.get("m_SelectorStateConstantArray", [])]
    smbs = []
    for b in ct.get("m_StateMachineBehaviours") or []:
        o = em.resolve(ctl.assets_file, b)
        t = o.read_typetree() if o is not None else {}
        sc = em.resolve(o.assets_file, t["m_Script"]) if o is not None else None
        smbs.append((sc.read().m_ClassName if sc else None, t))
    behaviours = []
    desc = ct.get("m_StateMachineBehaviourVectorDescription") or {}
    idx = desc.get("m_StateMachineBehaviourIndices", [])
    for key, rng in desc.get("m_StateMachineBehaviourRanges", []):
        if key["m_LayerIndex"] != 0:
            continue
        for i in idx[rng["m_StartIndex"]:rng["m_StartIndex"] + rng["m_Count"]]:
            kind, t = smbs[i]
            if kind == "AnimatorRandomIdleSelector":
                behaviours.append({"ids": [key["m_StateID"]], "kind": "random_idle", "count": t["idleCount"],
                                   "weights": list(t["weightOverrides"]), "lock": bool(t.get("lockToDefault"))})
            elif kind == "AnimatorRepeat":
                behaviours.append({"ids": [key["m_StateID"]], "kind": "repeat", "count": t["repeatCount"],
                                   "param": t["booleanVariableName"]})
            else:
                print("  unknown state machine behaviour", kind, flush=True)
    data = {"params": params, "entry": sm.get("m_DefaultState", 0), "states": states, "selectors": selectors,
            "behaviours": behaviours}
    (out / "animator.json").write_text(json.dumps(data, separators=(",", ":")), encoding="utf-8")
    return True


def main():
    paths = json.loads((ROOT / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for p in paths:
        if p.endswith(".prefab"):
            by_name.setdefault(Path(p).stem, []).append(p)
    pets = sorted(d for d in os.listdir(ROOT / "models" / "pets") if (ROOT / "models" / "pets" / d / "meta.json").is_file())
    index = PrefabIndex()
    envs = {}
    n = 0
    for name in pets:
        found = sorted(by_name.get(name, []))
        if not found:
            continue
        bundle = paths[found[0]]
        if bundle not in envs:
            envs[bundle] = em.load_bundle(em.bundle_file(bundle))
            em._envs[bundle] = envs[bundle]
        an = animator_of(index.root(envs[bundle], found[0]))
        if an is not None and export(an, ROOT / "models" / "pets" / name):
            n += 1
        else:
            print(name, "-> no Animator controller", flush=True)
    print(n, "pet animators", flush=True)


main()

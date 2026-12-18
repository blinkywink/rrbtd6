"""Map props' idle animation: what each scene Animator plays from the start, for the renderer
(renderer/src/map_motion.rs) to move the map's own model parts.

    tools/.venv/Scripts/python.exe -I tools/assets/export_map_motion.py <game install> [map key ...]

Writes local_extracted/models/map_<key>/motion.json (none when nothing moves):
    [{rig: {nodes, parent, start, stop, looped, speed}, parts, random_start, speed_range}]
the same format as the home world's vegetation.json (export_home_vegetation.py, home_world.rs):
nodes are the animated GameObject's whole subtree (path, parent index, local TRS, rest world matrix,
channels: the clip's own cubic curves per transform attribute, 1 position 2 rotation 3 scale 4
euler); parts are the skinned meshes whose bones are all in it (rest vertices, weights, bone
indices, bind poses, slot: its first model part among those at its path), checked against the
exported map model's rest pose. A rigid part moves with its own node.

Which clip: a PlayableAnimatorSimple (dontPlayOnInit 0) plays its animationClip at playbackSpeed
(randomStartTime, randomizeSpeed); otherwise an enabled Animator plays its controller's layer 0
default state (an AnimatorOverrideController's override of it) at the state's speed. Besides the
transform curves (attributes 1-4), a node's channels carry the clip's GameObject m_IsActive (5),
Renderer m_Enabled (6: MeshRenderer, SkinnedMeshRenderer, SpriteRenderer) and material property
curves (7, with "prop" the property name and "comp" 0-3 a colour component, -1 a float; Unity binds
them by crc32(name) & 0x0FFFFFFF with the component in the top 4 bits, 4-7 r g b a, 8 a float; a
SpriteRenderer's m_Color is "prop" "m_Color"). PPtr curves (material / sprite swaps) are left. Covered Garden's
pond fish and lily pads, every map's swaying trees and bushes. An Animator whose controller has more
than one state also gets "controller" (controller() below: states, transitions, params and each
clip's channels per node), its rig exported even when the default state stands still, for the
triggered clips (map_motion.rs Driver). Proprietary data: local use only.
"""
import glob
import json
import os
import sys
import zlib

import numpy as np
import UnityPy
from UnityPy.helpers.MeshHelper import MeshHandler

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mecanim_clip import Clip

GAME = sys.argv[1]
KEYS = sys.argv[2:]
L = "local_extracted"
sys.argv = [sys.argv[0], GAME, os.path.join(L, "models", "_motion_unused"), "scene", "map_"]
import export_model as em  # noqa: E402  (reads sys.argv at import)


M_ISACTIVE = 2086281974  # crc32("m_IsActive"): a GameObject binding's attribute
M_ENABLED = zlib.crc32(b"m_Enabled")
RENDERERS = (23, 137, 212)  # MeshRenderer, SkinnedMeshRenderer, SpriteRenderer
M_COLOR = {2526845255: 0, 4215373228: 1, 2334886179: 2, 304273561: 3}  # SpriteRenderer m_Color.r g b a
PROPS = {}  # crc32(material property name) & 0x0FFFFFFF -> name, for the bundle being exported


def channels_of(clip_tree):
    """{(path hash, key): channel {attribute, curves[, prop, comp]}}, the clip's own curves
    (curve keys [t, a, b, c, d] per component: streamed Hermite segments, dense samples as linear
    segments, constants): transforms (key = attribute 1-4) and the generic ones (module doc)."""
    c = Clip(clip_tree)
    curves = [list(map(list, k)) for k in c.keys[:c.n_streamed]]
    if c.n_dense:
        rate, begin = c.dense_rate, c.dense_begin
        for ch in range(c.n_dense):
            col = c.dense[:, ch]
            keys = []
            for f in range(len(col)):
                slope = float((col[f + 1] - col[f]) * rate) if f + 1 < len(col) else 0.0
                keys.append([begin + f / rate, 0.0, 0.0, slope, float(col[f])])
            curves.append(keys)
    curves += [[[0.0, 0.0, 0.0, 0.0, float(v)]] for v in c.const]
    out = {}
    for path, attr, ci, n in c.pose_layout:
        out[(path, attr)] = {"attribute": attr, "curves": curves[ci:ci + n]}
    for path, attr, tid, pptr, ci, n in c.generic_layout:
        if pptr or ci >= len(curves):
            continue
        if tid == 1 and attr == M_ISACTIVE:
            out[(path, 5)] = {"attribute": 5, "curves": [curves[ci]]}
        elif tid in RENDERERS and attr == M_ENABLED:
            out[(path, 6)] = {"attribute": 6, "curves": [curves[ci]]}
        elif tid == 212 and attr in M_COLOR:
            out[(path, ("m_Color", M_COLOR[attr]))] = {"attribute": 7, "prop": "m_Color", "comp": M_COLOR[attr], "curves": [curves[ci]]}
        elif tid in RENDERERS and (attr >> 28) in (4, 5, 6, 7, 8) and (attr & 0x0FFFFFFF) in PROPS:
            prop, comp = PROPS[attr & 0x0FFFFFFF], (attr >> 28) - 4 if (attr >> 28) < 8 else -1
            out[(path, (prop, comp))] = {"attribute": 7, "prop": prop, "comp": comp, "curves": [curves[ci]]}
    return c, out


def shows(ch):
    """A generic channel the renderer must apply: a toggle that ever turns off, any material curve."""
    if ch["attribute"] in (5, 6):
        return any(k[4] < 0.5 or abs(k[3]) > 1e-9 for cv in ch["curves"] for k in cv)
    return ch["attribute"] == 7


def controller(ct, sm, clip_objs):
    """An AnimatorController's layer-0 state machine (the same fields as export_map_clips.py's
    controllers, plus the flags the driver needs): params [name, type, default]; states [name,
    clip (index into clip_objs, None without one), speed, write defaults, transitions]; transitions
    {to, exit (normalized exit time, None without one), duration, fixed (duration in seconds, else
    normalized), offset, self (an any-state one may restart its own state), conditions [param,
    mode, threshold]}."""
    names = {h: n for h, n in ct["m_TOS"]}
    values = ct["m_Controller"]["m_DefaultValues"]["data"] if "m_DefaultValues" in ct["m_Controller"] else {}

    def default(v):
        t, i = v["m_Type"], v["m_Index"]
        arr = {1: "m_FloatValues", 3: "m_IntValues", 4: "m_BoolValues", 9: "m_BoolValues"}.get(t)
        try:
            return float(values[arr][i])
        except (KeyError, IndexError, TypeError):
            return 0.0

    def transition(t):
        return {"to": t["m_DestinationState"], "exit": t["m_ExitTime"] if t["m_HasExitTime"] else None,
                "duration": t["m_TransitionDuration"], "fixed": bool(t.get("m_HasFixedDuration", True)),
                "offset": t.get("m_TransitionOffset", 0.0), "self": bool(t.get("m_CanTransitionToSelf", True)),
                "conditions": [[names.get(c["data"]["m_EventID"], str(c["data"]["m_EventID"])), c["data"]["m_ConditionMode"],
                                c["data"]["m_EventThreshold"]] for c in t["m_ConditionConstantArray"]]}
    out = {"default": sm.get("m_DefaultState", 0),
           "params": [[names.get(v["m_ID"], str(v["m_ID"])), v["m_Type"], default(v)]
                      for v in ct["m_Controller"]["m_Values"]["data"]["m_ValueArray"]],
           "states": [], "any": [transition(t["data"]) for t in sm.get("m_AnyStateTransitionConstantArray", [])],
           "clip_objs": []}
    for s, clip in zip(sm["m_StateConstantArray"], clip_objs):
        st = s["data"]
        index = None
        if clip is not None:
            keys = [(c.assets_file.name, c.path_id) for c in out["clip_objs"]]
            k = (clip.assets_file.name, clip.path_id)
            if k not in keys:
                out["clip_objs"].append(clip)
                keys.append(k)
            index = keys.index(k)
        out["states"].append({"name": names.get(st["m_NameID"], str(st["m_NameID"])), "clip": index, "speed": st.get("m_Speed", 1.0),
                              "wd": bool(st.get("m_WriteDefaultValues", True)),
                              "transitions": [transition(t["data"]) for t in st["m_TransitionConstantArray"]]})
    return out


def moves(chs):
    return any(len(k) > 1 or (k and any(abs(x) > 1e-9 for x in k[0][1:4])) for k in chs)


def differs(node, attr, chs):
    """A constant channel that still poses the node away from its scene rest value."""
    v = [k[0][4] for k in chs if k]
    if len(v) != len(chs):
        return False
    if attr == 1:
        return any(abs(a - b) > 1e-4 for a, b in zip(v, node["position"]))
    if attr == 3:
        return any(abs(a - b) > 1e-4 for a, b in zip(v, node["scale"]))
    if attr == 2:
        return abs(sum(a * b for a, b in zip(v, node["rotation"]))) < 0.99999
    return False


def main():
    keys = KEYS or sorted(d[4:] for d in os.listdir(os.path.join(L, "models")) if d.startswith("map_"))
    for key in keys:
        out_dir = os.path.join(L, "models", f"map_{key}")
        bundles = glob.glob(os.path.join(em.AA, f"map_{key}_scenes_all_*.bundle"))
        if not bundles or not os.path.exists(os.path.join(out_dir, "meta.json")):
            continue
        env = UnityPy.load(bundles[0])
        em._envs.clear()
        em._envs[os.path.basename(bundles[0])] = env
        try:
            export(key, env, out_dir)
        except Exception as e:
            print(key, "failed:", type(e).__name__, e, flush=True)
        em._envs.clear()
        del env


def export(key, env, out_dir):
    objs = [o for o in env.objects if not o.assets_file.name.endswith(".sharedAssets")]
    if not objs:
        return
    PROPS.clear()
    for o in env.objects:
        if o.type.name == "Material":
            try:
                sp = o.read_typetree()["m_SavedProperties"]
            except Exception:
                continue
            for sec in ("m_Colors", "m_Floats"):
                for n, _ in sp.get(sec, []):
                    PROPS[zlib.crc32(n.encode()) & 0x0FFFFFFF] = n
    tree = {}

    def tt(o):
        if o.path_id not in tree:
            tree[o.path_id] = o.read_typetree()
        return tree[o.path_id]

    af = objs[0].assets_file
    transforms = {o.path_id: o for o in objs if o.type.name in ("Transform", "RectTransform")}
    go_tr = {}
    for pid, o in transforms.items():
        go_tr[tt(o)["m_GameObject"]["m_PathID"]] = pid
    gos = {o.path_id: o for o in objs if o.type.name == "GameObject"}

    def name(tid):
        return tt(gos[tt(transforms[tid])["m_GameObject"]["m_PathID"]])["m_Name"]

    sold = em.sold_roots(env)
    # HolidaySkin objects (export_model.EVENTS): shown by a Map Decorations setting, so exported
    # when any setting shows them (their model parts carry "events").
    em.EVENTS.clear()
    em.EVENTS.update(em.event_rules(env))

    def event_active(tid, active):
        ev = em.event_visibility(af, tid) if em.EVENTS else None
        return active if ev is None else bool(ev)

    def sold_root(tid):
        """The sold-animation root (export_model.SOLD_ROOTS: a removeable's inactive
        PlayAnimationOnRemoveableSold.animationPrefab) at or above transform `tid`, when every
        object above it is active: (its transform id, its path); else None."""
        while tid:
            t = tt(transforms[tid])
            g = t["m_GameObject"]["m_PathID"]
            if (af.name, g) in sold:
                path, active = info(t["m_Father"]["m_PathID"]) if t["m_Father"]["m_PathID"] else ("", True)
                return (tid, info(tid)[0]) if active else None
            tid = t["m_Father"]["m_PathID"]
        return None

    def info(tid):
        names, active = [], True
        while tid:
            t = tt(transforms[tid])
            g = tt(gos[t["m_GameObject"]["m_PathID"]])
            names.append(g["m_Name"])
            active &= bool(g["m_IsActive"])
            tid = t["m_Father"]["m_PathID"]
        return "/".join(reversed(names)), active

    # What plays: (GameObject, clip object, speed, random start, speed range).
    plays = {}
    controllers = {}
    for o in objs:
        if o.type.name != "MonoBehaviour":
            continue
        try:
            s = tt(o)
        except Exception:
            continue
        if "dontPlayOnInit" not in s or "animationClip" not in s or s["dontPlayOnInit"] or not s.get("m_Enabled", 1):
            continue
        clip = em.resolve(o.assets_file, s["animationClip"])
        if clip is None:
            continue
        rng = [s["randomSpeedRange"][k] for k in ("min", "max")] if s.get("randomizeSpeed") else None
        plays[s["m_GameObject"]["m_PathID"]] = (clip, s.get("playbackSpeed", 1.0), bool(s.get("randomStartTime")), rng)
    for o in objs:
        if o.type.name != "Animator":
            continue
        a = tt(o)
        g = a["m_GameObject"]["m_PathID"]
        if g in plays or not a.get("m_Enabled", 1):
            continue
        ctl = em.resolve(o.assets_file, a["m_Controller"])
        if ctl is None:
            continue
        over = {}
        ct = ctl.read_typetree()
        if ctl.type.name == "AnimatorOverrideController":
            over = {(x["m_OriginalClip"]["m_FileID"], x["m_OriginalClip"]["m_PathID"]): x["m_OverrideClip"] for x in ct["m_Clips"] if x["m_OverrideClip"]["m_PathID"]}
            owner = ctl
            ctl = em.resolve(ctl.assets_file, ct["m_Controller"])
            if ctl is None:
                continue
            ct = ctl.read_typetree()
        else:
            owner = None
        sms = ct["m_Controller"]["m_StateMachineArray"]
        if not sms:
            continue
        sm = sms[0]["data"]
        states = sm["m_StateConstantArray"]
        d = sm.get("m_DefaultState", 0)
        if d >= len(states):
            continue

        def state_clip(st):
            """The state's one clip object (an override's), or None (no motion, or a blend tree)."""
            bt = st.get("m_BlendTreeConstantArray") or []
            nodes = bt[0]["data"]["m_NodeArray"] if bt else []
            if len(nodes) != 1:
                return None
            ci = nodes[0]["data"]["m_ClipID"]
            if ci >= len(ct["m_AnimationClips"]):
                return None
            pp = ct["m_AnimationClips"][ci]
            clip = None
            if owner is not None:
                # The override's original clip PPtr is relative to the override controller's file.
                for (fid, pid), ov in over.items():
                    orig = em.resolve(owner.assets_file, {"m_FileID": fid, "m_PathID": pid})
                    base = em.resolve(ctl.assets_file, pp)
                    if orig is not None and base is not None and orig.path_id == base.path_id:
                        clip = em.resolve(owner.assets_file, ov)
            return clip or em.resolve(ctl.assets_file, pp)
        st = states[d]["data"]
        clip = state_clip(st)
        # The controller's state machine (layer 0), for triggered clips (map_motion.rs Driver:
        # PlayAnimationAction / PlayAnimationOnClick call Animator.SetTrigger).
        if len(states) > 1 or sm.get("m_AnyStateTransitionConstantArray"):
            controllers[g] = controller(ct, sm, [state_clip(s["data"]) for s in states])
        if clip is not None or g in controllers:
            plays[g] = (clip, st.get("m_Speed", 1.0), False, None)

    smrs = [o for o in objs if o.type.name == "SkinnedMeshRenderer"]
    meta = json.load(open(os.path.join(out_dir, "meta.json")))
    static = np.fromfile(os.path.join(out_dir, "verts.bin"), dtype="<f4").reshape(-1, 5)
    # Model parts (render3d: a meta part split in 4998-index chunks) at each scene path, in order:
    # a skinned part names its first chunk's position among them ("slot"), as several renderers
    # can share one path (Cargo's two MerchantYellowFlag, X Factor's BunchTree 1s) and play in
    # different clips.
    by_path, slots = {}, {}
    for i, p in enumerate(meta["parts"]):
        mine = by_path.setdefault(p.get("path"), [])
        base = sum((q["icount"] + 4997) // 4998 for q in mine)
        mine.append(p)
        slots[i] = base
        p["index"] = i
    taken = set()
    # The rigs: each playing GameObject's subtree with the clip's channels.
    rigs = []
    for g, (clip_obj, speed, rand, rng) in plays.items():
        tid = go_tr.get(g)
        if tid is None:
            continue
        path, active = info(tid)
        active = event_active(tid, active)
        # (Inactive in the scene but shown by a removeable's sale: exported "inactive".)
        under_sold = sold_root(tid) if not active else None
        if not active and under_sold is None:
            continue
        clip, chans = channels_of(clip_obj.read_typetree()) if clip_obj is not None else (None, {})
        nodes, ids, hashes = [], {}, {}
        stack = [(tid, None)]
        while stack:
            t_id, parent = stack.pop()
            t = tt(transforms[t_id])
            p, _ = info(t_id)
            index = len(nodes)
            ids[t_id] = index
            hashes[zlib.crc32(p[len(path):].lstrip("/").encode())] = index
            nodes.append({"path": p, "parent": parent, "position": [t["m_LocalPosition"][a] for a in "xyz"],
                          "rotation": [t["m_LocalRotation"][a] for a in "xyzw"], "scale": [t["m_LocalScale"][a] for a in "xyz"],
                          "rest": em.world_matrix(af, t_id).T.flatten().tolist(), "channels": [], "tid": t_id})
            stack.extend((c["m_PathID"], index) for c in reversed(t["m_Children"]) if c["m_PathID"] in transforms)
        animated = False
        # Every transform channel the clip binds in the subtree (Unity writes constant ones too).
        for (h, _), ch in chans.items():
            if h in hashes:
                node = nodes[hashes[h]]
                node["channels"].append(dict(ch))
                attr, cs = ch["attribute"], ch["curves"]
                animated |= shows(ch) if attr > 4 else (moves(cs) or differs(node, attr, cs))
        # The controller's other clips: per clip, the channels it binds per transform id.
        ctrl, extra = controllers.get(g), []
        if ctrl is not None:
            for obj in ctrl["clip_objs"]:
                c2, ch2 = channels_of(obj.read_typetree())
                bound = {}
                for (h, _), ch in ch2.items():
                    if h in hashes:
                        node = nodes[hashes[h]]
                        bound.setdefault(node["tid"], []).append(dict(ch))
                        attr, cs = ch["attribute"], ch["curves"]
                        animated |= shows(ch) if attr > 4 else (moves(cs) or differs(node, attr, cs))
                extra.append((c2, bound))
        if animated:
            rigs.append({"tid": tid, "path": path, "nodes": nodes, "ids": ids, "clip": clip, "speed": speed, "rand": rand, "rng": rng,
                         "ctrl": ctrl, "extra": extra, "sold": under_sold})
    # Nested rigs (Trickytracks' grass: an AnimLayer Animator above each Grass@Wave one; Tinkerton's
    # orange tree inside its clickable group): each transform belongs to its innermost rig, which
    # poses it on the world of its enclosing rig's node ("within": [rig, node]). The enclosing
    # clip's channels on the inner subtree move to the inner rig where it doesn't bind them.
    rigs.sort(key=lambda r: r["path"].count("/"))  # enclosing rigs first
    depth = [r["path"].count("/") for r in rigs]

    def owner(t_id):
        return max((i for i, r in enumerate(rigs) if t_id in r["ids"]), key=lambda i: depth[i])

    for i, r in enumerate(rigs):
        for n in r["nodes"]:
            o = owner(n["tid"])
            if o == i or not n["channels"]:
                continue
            inner = rigs[o]["nodes"][rigs[o]["ids"][n["tid"]]]
            bound = {(c["attribute"], c.get("prop"), c.get("comp")) for c in inner["channels"]}
            for c in n["channels"]:
                if (c["attribute"], c.get("prop"), c.get("comp")) in bound:
                    continue  # both bind it: the inner Animator's value
                if moves(c["curves"]):
                    print("  warning:", n["path"], "animated by", r["path"], "on", rigs[o]["path"], "'s clock", flush=True)
                inner["channels"].append(c)
    owners = [[owner(n["tid"]) for n in r["nodes"]] for r in rigs]
    for i, r in enumerate(rigs):
        father = tt(transforms[r["tid"]])["m_Father"]["m_PathID"]
        o = owner(father) if father and any(father in q["ids"] for q in rigs) else None
        r["within"] = (o, father) if o is not None else None
    for i, r in enumerate(rigs):
        keep = [k for k, n in enumerate(r["nodes"]) if owners[i][k] == i]
        index = {k: j for j, k in enumerate(keep)}
        nodes = [r["nodes"][k] for k in keep]
        for n in nodes:
            n["parent"] = index[n["parent"]] if n["parent"] is not None else None
        r["nodes"] = nodes
        r["ids"] = {n["tid"]: j for j, n in enumerate(nodes)}
    for r in rigs:
        if r["within"] is not None:
            o, father = r["within"]
            r["within"] = [o, rigs[o]["ids"][father]]
    out, skipped, worst = [], 0, 0.0
    for r in rigs:
        nodes, ids = r["nodes"], r["ids"]
        parts = []
        for r_obj in smrs:
            rr = tt(r_obj)
            bones = [b["m_PathID"] for b in rr["m_Bones"]]
            if not bones or not all(b in ids for b in bones) or not rr.get("m_Enabled", 1):
                continue
            rtid = go_tr.get(rr["m_GameObject"]["m_PathID"])
            rpath, ractive = info(rtid) if rtid else (None, False)
            ractive = event_active(rtid, ractive) if rtid else ractive
            if not ractive and (r["sold"] is None or sold_root(rtid) != r["sold"]):
                continue
            mesh_obj = em.resolve(r_obj.assets_file, rr["m_Mesh"])
            if mesh_obj is None:
                continue
            mesh = mesh_obj.read()
            h = MeshHandler(mesh)
            h.process()
            vertices = np.asarray(h.m_Vertices, dtype=float).reshape(-1, 3)
            if h.m_BoneWeights:
                weights = np.asarray(h.m_BoneWeights, dtype=float).reshape(len(vertices), -1)
                indices = np.asarray(h.m_BoneIndices, dtype=int).reshape(len(vertices), -1)
            else:
                # One bone per vertex: Unity leaves out the BlendWeight channel (each vertex follows
                # its BlendIndices bone fully). Monkey Meadow's BunchTrees and firecrackers, and
                # most maps' broadleaf trees, are skinned like this; they stood still before.
                bi = em.single_bone_indices(mesh_obj, len(vertices))
                if bi is None:
                    continue
                weights = np.ones((len(vertices), 1))
                indices = bi.reshape(-1, 1)
            binds = [em.mat4(b).T.flatten().tolist() for b in mesh.m_BindPose]
            bone_ix = [ids[b] for b in bones]
            mine = by_path.get(rpath, [])
            for sub, mref in zip(h.get_triangles(), rr["m_Materials"]):
                mat = em.resolve(r_obj.assets_file, mref)
                if mat is None or mat.type.name != "Material":
                    continue
                ind = np.asarray(sub, dtype=np.uint32).reshape(-1)
                if len(ind) == 0:
                    continue
                used = np.unique(ind)
                part = {"path": rpath, "vertices": vertices[used].tolist(), "weights": weights[used].tolist(),
                        "indices": indices[used].tolist(), "bones": bone_ix, "binds": binds}
                chunks = (len(ind) + 4997) // 4998
                pos = np.c_[vertices[used], np.ones(len(used))]
                actual = np.zeros((len(used), 4))
                for k in range(weights.shape[1]):
                    w = weights[used, k]
                    bi = indices[used, k]
                    for b in np.unique(bi):
                        sel = bi == b
                        rest = np.asarray(nodes[bone_ix[b]]["rest"]).reshape(4, 4).T
                        bind = np.asarray(binds[b]).reshape(4, 4).T
                        actual[sel] += w[sel, None] * (pos[sel] @ (rest @ bind).T)
                # The same part in meta.json: the exported rest pose of this path's parts with
                # this many vertices that matches (not yet claimed by another renderer).
                err, native = float("inf"), None
                for q in mine:
                    if q["index"] in taken or q["vcount"] != len(used) or (q["icount"] + 4997) // 4998 != chunks:
                        continue
                    e = float(np.max(np.abs(static[q["voff"]:q["voff"] + q["vcount"], :3] - actual[:, :3]))) if len(used) else 0.0
                    if e < err:
                        err, native = e, q
                if native is None or err > 0.01:
                    if os.environ.get("RRBTD6_MOTION_DEBUG"):
                        print("  skip", rpath, "rest error", err, [q["vcount"] for q in mine], len(used))
                    skipped += 1
                    continue
                taken.add(native["index"])
                worst = max(worst, err)
                parts.extend(dict(part, slot=slots[native["index"]] + k) for k in range(chunks))
        t = tt(transforms[r["tid"]])
        clip = r["clip"]
        for n in nodes:
            del n["tid"]
        entry = {"rig": {"nodes": nodes, "parent": em.world_matrix(af, t["m_Father"]["m_PathID"]).T.flatten().tolist(),
                         "start": clip.start if clip else 0.0, "stop": clip.stop if clip else 0.0,
                         "looped": clip.loop if clip else False, "speed": r["speed"]},
                 "parts": parts, "random_start": r["rand"], "speed_range": r["rng"], "within": r["within"]}
        if r["sold"] is not None:
            # "sold": hidden and still until a sale shows its root (map.json removeables'
            # sold_anims path) at an authored world pose; "below" is the rig's parent in that root's
            # space, so the parent becomes placement x below.
            root_tid, root_path = r["sold"]
            below = np.linalg.inv(em.world_matrix(af, root_tid)) @ em.world_matrix(af, t["m_Father"]["m_PathID"])
            entry["sold"] = {"path": root_path, "below": below.T.flatten().tolist()}
        if r["ctrl"] is not None:
            # "controller": the state machine with its clips' channels per node of this rig (only
            # the nodes it owns), for map_motion.rs's Driver.
            ctrl = {k: v for k, v in r["ctrl"].items() if k != "clip_objs"}
            ctrl["clips"] = [{"start": c.start, "stop": c.stop, "looped": c.loop,
                              "nodes": [[i, chs] for tid, chs in bound.items() if (i := r["ids"].get(tid)) is not None]}
                             for c, bound in r["extra"]]
            entry["controller"] = ctrl
        out.append(entry)
    # A skinned mesh with bones in more than one rig (none owns them all) stays static.
    for r_obj in smrs:
        rr = tt(r_obj)
        bones = [b["m_PathID"] for b in rr["m_Bones"]]
        if any(b in q["ids"] for q in rigs for b in bones) and not any(all(b in q["ids"] for b in bones) for q in rigs):
            rtid = go_tr.get(rr["m_GameObject"]["m_PathID"])
            if rtid and info(rtid)[1] and rr.get("m_Enabled", 1):
                print("  warning: bones in more than one rig:", info(rtid)[0], flush=True)
                skipped += 1
    target = os.path.join(out_dir, "motion.json")
    # motion_paths.json: every scene path whose parts can move, for Model::load to keep them out
    # of the static map batches.
    listing = os.path.join(out_dir, "motion_paths.json")
    if out:
        json.dump(out, open(target, "w"), allow_nan=False, separators=(",", ":"))
        json.dump(sorted({n["path"] for o in out for n in o["rig"]["nodes"]} | {p["path"] for o in out for p in o["parts"]}),
                  open(listing, "w"), separators=(",", ":"))
    else:
        for f in (target, listing):
            if os.path.exists(f):
                os.remove(f)
    print(key, len(out), "animated objects,", sum(len(o["parts"]) for o in out), "skinned parts,",
          skipped, "skipped; rest error", round(worst, 6), flush=True)


if __name__ == "__main__":
    main()

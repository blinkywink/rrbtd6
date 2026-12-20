"""Export an animated prefab: mesh + every Animator clip baked to vertex frames.

Decodes Mecanim generic clips (streamed Hermite curves, dense samples,
constants) bound by CRC32 of the transform path relative to the Animator,
poses the whole hierarchy per frame (bones, plus meshes parented to bones),
skins (linear blend), and writes per-frame positions and normals.

Usage:
  tools/.venv/Scripts/python.exe tools/assets/export_animated.py <game install> <out_dir> <bundle-glob> <prefab container path> [fps]

Output (<out_dir>/): meta.json {parts, anims: [{name, frames, fps, loop, events, offset}], quant},
verts.bin (rest pose: f32 x y z u v), idx.bin (u32), tex/*.png, skin.bin (skin_anims.py: each
vertex's slot weights and every frame's slot matrices; the runtime rebuilds the vertex frames).
RRBTD6_VERTEX_ANIMS=1 writes the older anim.bin instead (per anim, per frame, per vertex: f32 px
py pz nx ny nz). Unity prefab space.
"""
import glob
import json
import os
import sys
import zlib
from pathlib import Path

import numpy as np
import UnityPy
from UnityPy.helpers.MeshHelper import MeshHandler

GAME, OUT, BUNDLE, PREFAB = sys.argv[1:5]
FPS = float(sys.argv[5]) if len(sys.argv) > 5 else 60.0
BAKED_OUTLINE = 0.97
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")

sys.path.insert(0, os.path.dirname(__file__))
sys.argv = [sys.argv[0], GAME, OUT, "prefab", BUNDLE]  # reuse helpers from export_model
import export_model as em  # noqa: E402
from export_cache import PrefabIndex, ClipCopies

_prefabs = PrefabIndex()
_clips = ClipCopies()

# Effect materials drawn with the game's own shader translated to GLSL (fx.rs), as maps do:
# export_model.TRANSLATED plus the tower ones (Apex Plasma Master's APMLightning: a 2x2 atlas
# flipbook). Their GLSL goes to local_extracted/shaders.
ANIM_TRANSLATED = em.TRANSLATED | {"Lightning"}
_le = os.path.abspath(OUT)
while os.path.basename(_le) != "local_extracted" and os.path.dirname(_le) != _le:
    _le = os.path.dirname(_le)
if os.path.basename(_le) == "local_extracted":
    em.SHADER_DIR = os.path.join(_le, "shaders")


def translated(mat_obj, mt):
    """{shader, shader_file, props, queue} for a material whose shader is translated, else {}."""
    sh = em.shader_name(mat_obj, mt)
    if sh not in ANIM_TRANSLATED or not em.export_shader(mat_obj, mt, sh):
        return {}
    sp = mt["m_SavedProperties"]
    texs = {}
    for k, e in sp.get("m_TexEnvs", []):
        if e["m_Texture"]["m_PathID"]:
            x = em.export_tex_prop(mat_obj, e)
            if x:
                texs[k] = x
    return {"shader": sh, "shader_file": em.shader_file(sh), "queue": mt.get("m_CustomRenderQueue", -1),
            "props": {"floats": dict(sp.get("m_Floats", [])),
                      "colors": {k: [c["r"], c["g"], c["b"], c["a"]] for k, c in sp.get("m_Colors", [])},
                      "textures": texs}}


def unorm_colors(mesh, col):
    """Vertex colours in 0..1, as the shader reads them. MeshHandler leaves an 8 / 16-bit UNorm
    colour channel (VertexFormat 2 / 4: the Trophy Store pets' meshes) as raw integers."""
    vd = getattr(mesh, "m_VertexData", None)
    ch = getattr(vd, "m_Channels", None) or []
    if len(ch) > 3 and ch[3].dimension and getattr(vd, "m_VertexCount", 0):
        return col / {2: 255.0, 4: 65535.0}.get(ch[3].format, 1.0)
    return col


def quat_mat(q):
    x, y, z, w = q
    n = x * x + y * y + z * z + w * w
    if n > 0:
        s = 2.0 / n
    else:
        s = 0.0
    return np.array([[1 - s * (y * y + z * z), s * (x * y - z * w), s * (x * z + y * w)],
                     [s * (x * y + z * w), 1 - s * (x * x + z * z), s * (y * z - x * w)],
                     [s * (x * z - y * w), s * (y * z + x * w), 1 - s * (x * x + y * y)]])


def euler_quat(e):
    # Unity euler (degrees), applied Z, X, Y.
    x, y, z = [np.radians(v) / 2 for v in e]
    cx, sx, cy, sy, cz, sz = np.cos(x), np.sin(x), np.cos(y), np.sin(y), np.cos(z), np.sin(z)
    return (sx * cy * cz + cx * sy * sz, cx * sy * cz - sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz)


def trs_mat(p, q, s):
    m = np.eye(4)
    m[:3, :3] = quat_mat(q) * np.asarray(s)  # R @ diag(s): each column scaled
    m[:3, 3] = p
    return m


from mecanim_clip import Clip  # noqa: E402


def single_bone_indices(mesh_obj, n):
    """BlendIndices (channel 13) of a mesh with one bone per vertex and no BlendWeight
    channel, from the raw VertexData (streams packed in channel order, each 16-byte aligned)."""
    vd = mesh_obj.read_typetree()["m_VertexData"]
    ch = vd["m_Channels"]
    if len(ch) <= 13 or ch[13]["dimension"] != 1 or (len(ch) > 12 and ch[12]["dimension"]):
        return None
    sizes = {0: 4, 1: 2, 2: 1, 3: 1, 4: 2, 5: 2, 6: 1, 7: 1, 8: 2, 9: 2, 10: 4, 11: 4}
    stride = {}
    for c in ch:
        if c["dimension"]:
            stride[c["stream"]] = max(stride.get(c["stream"], 0), c["offset"] + sizes[c["format"]] * c["dimension"])
    start, off = {}, 0
    for s in sorted(stride):
        start[s] = off
        off = (off + stride[s] * n + 15) // 16 * 16
    c = ch[13]
    dt = {6: np.uint8, 7: np.int8, 8: np.uint16, 9: np.int16, 10: np.uint32, 11: np.int32}.get(c["format"])
    if dt is None:
        return None
    raw = np.frombuffer(bytes(vd["m_DataSize"]), dtype=np.uint8)
    s = c["stream"]
    rows = raw[start[s]:start[s] + stride[s] * n].reshape(n, stride[s])
    size = sizes[c["format"]]
    return rows[:, c["offset"]:c["offset"] + size].copy().view(dt).reshape(n).astype(np.int64)


class StaticClip:
    """One-frame bind pose for prefabs without an animation controller."""

    def __init__(self, name):
        self.name, self.start, self.stop, self.loop, self.events, self.bindings = name, 0.0, 0.0, True, [], []

    def pose(self, t):
        return {}


_containers = {}


def container_clip(bundle_name, path):
    """The AnimationClip an FBX asset holds (Assets/...fbx: one clip each), from its bundle's
    container entry and preload range."""
    env = em.env_for_bundle(bundle_name)
    if bundle_name not in _containers:
        bundle_obj = next(o for o in env.objects if o.type.name == "AssetBundle")
        ab = bundle_obj.read_typetree()
        _containers[bundle_name] = (bundle_obj.assets_file, ab["m_PreloadTable"],
                                    {p: info for p, info in ab["m_Container"]})
    af, preload, container = _containers[bundle_name]
    info = container.get(path)
    if info is None:
        return None
    i, n = info["preloadIndex"], info["preloadSize"]
    for ptr in [info["asset"]] + preload[i:i + n]:
        o = em.resolve(af, ptr)
        if o is not None and o.type.name == "AnimationClip":
            return o
    return None


def main():
    bundle = glob.glob(os.path.join(AA, BUNDLE + "*.bundle"))[0]
    # Batch runs (export_animated_batch.py) load each bundle once.
    env = em._envs.get(os.path.basename(bundle)) or em.load_bundle(bundle)
    em._envs[os.path.basename(bundle)] = env
    os.makedirs(OUT, exist_ok=True)
    parent_world = np.eye(4)
    if PREFAB.startswith("scene:"):
        cab, wanted = PREFAB[6:].split("|", 1)
        af = next(o.assets_file for o in env.objects if o.assets_file.name.lower() == cab.lower())
        def scene_path(tid):
            names = []
            while tid:
                t = af.objects[tid].read_typetree()
                names.append(af.objects[t["m_GameObject"]["m_PathID"]].read_typetree()["m_Name"])
                tid = t["m_Father"]["m_PathID"]
            return "/".join(reversed(names))
        tr = next(o for o in af.objects.values() if o.type.name == "Transform" and scene_path(o.path_id) == wanted)
        tt = tr.read_typetree()
        root = af.objects[tt["m_GameObject"]["m_PathID"]]
        parent_world = em.world_matrix(af, tt["m_Father"]["m_PathID"])
        if os.environ.get("RRBTD6_ANIM_LOCAL"):
            # Scene actor driven by an external Animator (e.g. the title plane).
            parent_world = np.eye(4)
    else:
        root = _prefabs.root(env, PREFAB)
    af = root.assets_file

    def comp(go, name):
        for c in go["m_Component"]:
            o = af.objects.get(c["component"]["m_PathID"])
            if o is not None and o.type.name == name:
                return o
        return None

    # Transform tree.
    T = {}
    order = []
    animator = None
    # MonkeyAnimationController's state lists, which name clips the Animator's own list may
    # lack: placementConfigs (played when placed: Fall, the drop in), attackIdleConfigs,
    # IdleVariants (Look, Scratch... played now and then, by variantWeight) and the
    # animationStates flagged isUpgradeAnimation. [(clip object, role, weight)]
    role_clips = []
    # A plain Animator's entry: the clip of its controller's default state when that state leaves on
    # exit time, unconditionally, for another (the Paragon Power Totem's IdolEnter ->
    # ParagonTotemPlacement, then Idle). Unity plays it as the display is made: the placement
    # role, where no MonkeyAnimationController gives one.
    entry_clip = None
    stack = [(comp(root.read_typetree(), "Transform").path_id, None)]
    while stack:
        tid, parent = stack.pop()
        t = af.objects[tid].read_typetree()
        go = af.objects[t["m_GameObject"]["m_PathID"]].read_typetree()
        lp, lq, ls = t["m_LocalPosition"], t["m_LocalRotation"], t["m_LocalScale"]
        T[tid] = {"name": go["m_Name"], "parent": parent, "go": go, "active": go.get("m_IsActive", 1),
                  "p": (lp["x"], lp["y"], lp["z"]), "q": (lq["x"], lq["y"], lq["z"], lq["w"]),
                  "s": (ls["x"], ls["y"], ls["z"])}
        order.append(tid)
        an = comp(go, "Animator")
        if an is not None and animator is None:
            a = an.read_typetree()
            # Some prefabs carry a controller-less Animator (e.g. Blade Maelstrom); use the next one.
            # Without a controller, the clips can come from the animation-states MonoBehaviour next
            # to it (animationStates, attackIdleConfigs, IdleVariants; Sniper Monkey 000).
            ctrl_obj = em.resolve(af, a["m_Controller"])
            if ctrl_obj is not None:
                ctrl = ctrl_obj.read_typetree()
                if "m_AnimationClips" in ctrl:
                    clips_of = [em.resolve(ctrl_obj.assets_file, c) for c in ctrl["m_AnimationClips"]]
                    try:
                        sm = ctrl["m_Controller"]["m_StateMachineArray"][0]["data"]
                        st = sm["m_StateConstantArray"][sm["m_DefaultState"]]["data"]
                        if any(tr["data"].get("m_HasExitTime") and not tr["data"].get("m_ConditionConstantArray")
                               and tr["data"]["m_DestinationState"] != sm["m_DefaultState"]
                               and tr["data"]["m_DestinationState"] < len(sm["m_StateConstantArray"])
                               for tr in st["m_TransitionConstantArray"]):
                            ids = [n["data"].get("m_ClipID") for b in st.get("m_BlendTreeConstantArray", [])
                                   for n in b["data"].get("m_NodeArray", [])]
                            if len(ids) == 1 and isinstance(ids[0], int) and 0 <= ids[0] < len(clips_of):
                                entry_clip = clips_of[ids[0]]
                    except (KeyError, IndexError, TypeError):
                        entry_clip = None
                else:
                    # AnimatorOverrideController (Mermonkey tentacles): the base controller's
                    # clips, each replaced by its override where one is set.
                    base = em.resolve(ctrl_obj.assets_file, ctrl["m_Controller"])
                    bt = base.read_typetree() if base is not None else {}
                    over = {}
                    for pair in ctrl.get("m_Clips", []):
                        o = em.resolve(ctrl_obj.assets_file, pair["m_OverrideClip"])
                        orig = em.resolve(ctrl_obj.assets_file, pair["m_OriginalClip"])
                        if o is not None and orig is not None:
                            over[orig.path_id] = o
                    clips_of = []
                    for c in bt.get("m_AnimationClips", []):
                        orig = em.resolve(base.assets_file, c)
                        clips_of.append(over.get(orig.path_id, orig) if orig is not None else None)
                animator = (tid, [c for c in clips_of if c is not None])
            else:
                for c in go["m_Component"]:
                    mb = af.objects.get(c["component"]["m_PathID"])
                    if mb is None or mb.type.name != "MonoBehaviour":
                        continue
                    t_mb = mb.read_typetree()
                    states = [s for k in ("animationStates", "attackIdleConfigs", "IdleVariants") for s in t_mb.get(k, [])]
                    # A plain clip player next to the Animator (animationClip, playbackSpeed: the
                    # Wizard's Phoenix flapping its wings): its one looping clip.
                    if not states and isinstance(t_mb.get("animationClip"), dict) and "playbackSpeed" in t_mb:
                        states = [{"animationClip": t_mb["animationClip"]}]
                    objs = [em.resolve(af, s["animationClip"]) for s in states]
                    if any(objs):
                        animator = (tid, [o for o in objs if o is not None])
                        break
        if not role_clips:
            for c in go["m_Component"]:
                mb = af.objects.get(c["component"]["m_PathID"])
                if mb is None or mb.type.name != "MonoBehaviour":
                    continue
                t_mb = mb.read_typetree()
                if "placementConfigs" not in t_mb:
                    continue
                lists = [("place", t_mb.get("placementConfigs", [])), ("attack_idle", t_mb.get("attackIdleConfigs", [])),
                         ("idle_variant", t_mb.get("IdleVariants", [])),
                         ("upgrade", [x for x in t_mb.get("animationStates", []) if x.get("isUpgradeAnimation")]),
                         # Every animation state's clip: Weapon.SetAnimation's state n plays
                         # animationStates[n] (export_anim_states.py), which the Animator's own clip
                         # list can lack (Tack 204's OverDriveAttack, Druid's DruidSpearAttack).
                         ("state", [x for x in t_mb.get("animationStates", []) if not x.get("isUpgradeAnimation")])]
                for role, states in lists:
                    for st in states:
                        o = em.resolve(af, st["animationClip"])
                        if o is not None:
                            role_clips.append((o, role, st.get("variantWeight")))
                break
        if os.environ.get("RRBTD6_ANIM_INTERACT") and tid==order[0]:
            for c in go["m_Component"]:
                source=af.objects.get(c["component"]["m_PathID"])
                if source is not None and source.type.name=="MonoBehaviour":
                    fields=source.read_typetree()
                    if "triggerAnimationLength" in fields and fields.get("animationClip",{}).get("m_PathID"):
                        clip=em.resolve(af,fields["animationClip"])
                        if clip is not None:animator=(tid,[clip])
        for ch in reversed(t["m_Children"]):
            stack.append((ch["m_PathID"], tid))

    # Path hashes relative to the Animator's transform.
    a_tid = animator[0] if animator else order[0]

    def rel_path(tid, base):
        names = []
        while tid is not None and tid != base:
            names.append(T[tid]["name"])
            tid = T[tid]["parent"]
        return "/".join(reversed(names)) if tid == base else None

    def hashes_from(base):
        out = {}
        for tid in order:
            p = rel_path(tid, base)
            if p is not None:
                out[zlib.crc32(p.encode("utf-8"))] = tid
        return out

    by_hash = hashes_from(a_tid)

    if not role_clips and entry_clip is not None:
        role_clips.append((entry_clip, "place", None))
    if animator:
        clips = [_clips.get(o, Clip) for o in animator[1]]
        by_id = {a.path_id: c for c, a in zip(clips, animator[1])}
        for o, role, weight in role_clips:
            c = by_id.get(o.path_id)
            if c is None:
                c = by_id[o.path_id] = _clips.get(o, Clip)
                clips.append(c)
            if getattr(c, "role", None) is None:
                c.role, c.weight = role, weight
    else:
        clips = [StaticClip(T[order[0]]["name"] + "Idle")]
    # RRBTD6_ANIM_SWAPS (Trophy Store animationSwaps, export_trophy_changes.py): JSON
    # [[bundle, original clip's FBX, replacement clip's FBX], ...]. Each replacement is baked too and
    # takes the role (place, upgrade) of the clip it replaces, which loses it: the swapped model plays
    # it where the game's AnimatorOverrideController would.
    for bundle_name, original, replacement in json.loads(os.environ.get("RRBTD6_ANIM_SWAPS") or "[]"):
        if not animator:
            break
        o, r = container_clip(bundle_name, original), container_clip(bundle_name, replacement)
        if o is None or r is None:
            print("animation swap clip not found:", original if o is None else replacement, flush=True)
            continue
        old = by_id.get(o.path_id)
        if old is None or r.path_id == o.path_id:
            continue
        new = by_id.get(r.path_id)
        if new is None:
            new = by_id[r.path_id] = _clips.get(r, Clip)
            clips.append(new)
        new.role, new.weight = getattr(old, "role", None), getattr(old, "weight", None)
        old.role = None
    if os.environ.get("RRBTD6_ANIM_CLIP"):
        wanted = os.environ["RRBTD6_ANIM_CLIP"]
        if animator and not any(c.name == wanted for c in clips):
            # A clip player on the root beside a controller's Animator (PlayableAnimatorSimple:
            # animationClip, playbackSpeed; the Christmas Ace's SantaPopUpAnimation loop,
            # export_home_interactions.py's idles): its clip, on the same rig.
            for c in T[order[0]]["go"]["m_Component"]:
                mb = af.objects.get(c["component"]["m_PathID"])
                if mb is None or mb.type.name != "MonoBehaviour":
                    continue
                t_mb = mb.read_typetree()
                if isinstance(t_mb.get("animationClip"), dict) and "playbackSpeed" in t_mb:
                    o = em.resolve(af, t_mb["animationClip"])
                    if o is not None and o.read_typetree()["m_Name"] == wanted:
                        clips.append(_clips.get(o, Clip))
        clips = [c for c in clips if c.name == wanted]
        if not clips:
            raise ValueError("Requested source animation clip not found")
    keyed = [b["path"] for c in clips for b in c.bindings if b["typeID"] == 4]
    bound = sum(1 for h in keyed if h in by_hash)
    total = len(keyed)
    # Paragon prefabs keep their Animator on LOD_1 while the clips are relative to the model below
    # it (ParagonGlaiveDominus): by that Animator nothing binds and the model stays in its bind
    # pose. The transform most of the clips' paths hang from is the clips' root.
    if bound * 2 < total:
        # Each candidate root's hashes once (computing them per binding made big rigs take minutes).
        def matches(tid):
            if not T[tid]["name"]:
                return 0
            hashes = hashes_from(tid)
            return sum(1 for h in keyed if h in hashes)
        best = max(order, key=matches)
        candidate = hashes_from(best)
        matched = sum(1 for h in keyed if h in candidate)
        if matched > bound:
            print(f"clips are relative to {T[best]['name']}: {matched} bindings instead of {bound}")
            by_hash, bound = candidate, matched
    print(f"{len(T)} transforms, {len(clips)} clips, {bound}/{total} transform bindings resolved")
    # RRBTD6_ANIM_DEBUG: which transforms each clip animates (and which bindings miss).
    if os.environ.get("RRBTD6_ANIM_DEBUG"):
        for c in clips:
            names = sorted({T[by_hash[b["path"]]]["name"] if b["path"] in by_hash else f"?{b['path']}"
                            for b in c.bindings if b["typeID"] == 4})
            print(f"  {c.name}: {names}")
            # How far each transform's keyed values travel over the clip.
            span = {}
            for k in range(21):
                for h, attrs in c.pose(c.start + (c.stop - c.start) * k / 20).items():
                    for at, v in attrs.items():
                        lo, hi = span.get((h, at), (v, v))
                        span[(h, at)] = (tuple(map(min, lo, v)), tuple(map(max, hi, v)))
            for (h, at), (lo, hi) in sorted(span.items(), key=lambda x: str(x[0])):
                d = max(b - a for a, b in zip(lo, hi))
                nm = T[by_hash[h]]["name"] if h in by_hash else f"?{h}"
                if d > 1e-3 and ("Temple" in nm or "?" in nm or "Scale" in nm):
                    print(f"    {nm} attr{at} moves {d:.3f}  {[round(x, 2) for x in lo]} .. {[round(x, 2) for x in hi]}")

    # RRBTD6_ANIM_TIMELINE (projectile displays, export_projectiles.py): the prefab as
    # export_model.py's prefab mode places it (the root's own position and rotation dropped, its
    # scale kept: the game puts the display on its entity), and meta "timeline": what its Animator
    # plays on its own from when the display is made (export_model.state_chain, the states
    # settled_pose follows). The states before the last, with their exit-time transitions'
    # crossfades, are baked as one clip "_Timeline"; the last state's own clip carries on from there.
    # No such Animator: nothing is written but a "none" marker.
    timeline = None
    if os.environ.get("RRBTD6_ANIM_TIMELINE"):
        root_tid = order[0]
        T[root_tid]["p"], T[root_tid]["q"] = (0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0)
        chain = em.state_chain(af, T[a_tid]["go"]) if animator else None
        if not chain:
            Path(OUT, "none").write_text("no Animator state chain\n", encoding="utf-8")
            Path(OUT, "meta.json").unlink(missing_ok=True)
            print("no Animator state chain: nothing to bake")
            return
        by_obj = {}
        for c, o in zip(clips, animator[1]) if animator else ():
            by_obj.setdefault(o.path_id, c)
        segs = []
        for st in chain:
            c = by_obj.get(st["clip"].path_id)
            if c is None:
                c = by_obj[st["clip"].path_id] = _clips.get(st["clip"], Clip)
                clips.append(c)
            segs.append({"clip": c, "speed": float(st["speed"] or 1.0), "entry": 0.0, "offset": 0.0, "blend": 0.0})
        for i, st in enumerate(chain[:-1]):
            s, nxt, leave = segs[i], segs[i + 1], st["leave"]
            length = s["clip"].stop - s["clip"].start
            # Normalized state time (offset + elapsed x speed) / length reaches the exit time.
            exit_at = s["entry"] + (leave["m_ExitTime"] * length - s["offset"]) / s["speed"]
            dur = leave["m_TransitionDuration"]
            if not leave.get("m_HasFixedDuration", 1):
                dur *= length / s["speed"]  # normalized: a fraction of the source state
            nxt["entry"] = exit_at
            nxt["offset"] = leave.get("m_TransitionOffset", 0.0) * (nxt["clip"].stop - nxt["clip"].start)
            nxt["blend"] = dur
        rest_pqs = {h: (T[tid]["p"], T[tid]["q"], T[tid]["s"]) for h, tid in by_hash.items()}

        def seg_pose(s, t):
            c = s["clip"]
            length = c.stop - c.start
            lt = s["offset"] + (t - s["entry"]) * s["speed"]
            lt = (lt % length if length > 0 else 0.0) if c.loop else min(max(lt, 0.0), length)
            return c.pose(c.start + lt)

        def pqs(h, attrs):
            p, q, s = rest_pqs.get(h, ((0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0)))
            q = euler_quat(attrs[4]) if 4 in attrs else attrs.get(2, q)
            return np.asarray(attrs.get(1, p), float), np.asarray(q, float), np.asarray(attrs.get(3, s), float)

        class TimelineClip:
            """The states before the last one, played in order with their crossfades: during a
            transition both states advance and each transform's position and scale are lerped and
            its rotation nlerped (the shorter way) by the transition's progress; a transform only
            one of them binds blends with its default (saved) value, as Write Defaults does."""

            def __init__(self):
                last = segs[-1]
                self.name, self.start, self.stop = "_Timeline", 0.0, last["entry"] + last["blend"]
                self.loop, self.events, self.bindings = False, [], []

            def pose(self, t):
                i = max(k for k, s in enumerate(segs) if s["entry"] <= t or k == 0)
                s = segs[i]
                if i == 0 or s["blend"] <= 0 or t >= s["entry"] + s["blend"]:
                    return seg_pose(s, t)
                w = (t - s["entry"]) / s["blend"]
                a, b = seg_pose(segs[i - 1], t), seg_pose(s, t)
                out = {}
                for h in set(a) | set(b):
                    (pa, qa, sa), (pb, qb, sb) = pqs(h, a.get(h, {})), pqs(h, b.get(h, {}))
                    if np.dot(qa, qb) < 0:
                        qb = -qb
                    q = qa * (1 - w) + qb * w
                    out[h] = {1: tuple(pa * (1 - w) + pb * w), 2: tuple(q / np.linalg.norm(q)), 3: tuple(sa * (1 - w) + sb * w)}
                return out

        last = segs[-1]
        timeline = {"final": last["clip"].name, "entry": last["entry"], "offset": last["offset"], "speed": last["speed"],
                    "loop": bool(last["clip"].loop)}
        simple = chain[-1].get("simple")
        if simple:
            # PlayableAnimatorSimple: randomStartTime starts its clip at a random point.
            timeline["random_start"] = bool(simple.get("randomStartTime"))
            if simple.get("randomizeSpeed"):
                rng = simple.get("randomSpeedRange") or {}
                timeline["random_speed"] = [rng.get("min", 1.0), rng.get("max", 1.0)]
        if len(segs) > 1:
            clips.append(TimelineClip())
            timeline["intro"] = "_Timeline"
        # Only the clips the timeline plays.
        keep = {last["clip"].name, "_Timeline"}
        clips = [c for c in clips if c.name in keep]
        Path(OUT, "none").unlink(missing_ok=True)

    def world_mats(pose):
        W = {}
        for tid in order:  # parents precede children
            n = T[tid]
            p, q, s = n["p"], n["q"], n["s"]
            if pose is not None:
                h = pose.get(next((k for k, v in by_hash.items() if v == tid), None), {})
                p = h.get(1, p)
                q = h.get(2, q)
                if 4 in h:
                    q = euler_quat(h[4])
                s = h.get(3, s)
            m = trs_mat(p, q, s)
            W[tid] = parent_world @ m if n["parent"] is None else W[n["parent"]] @ m
        return W

    hash_of = {v: k for k, v in by_hash.items()}

    spins = {}
    if os.environ.get("RRBTD6_ANIM_LOCAL"):
        for tid in order:
            for ref in T[tid]["go"]["m_Component"]:
                obj = af.objects.get(ref["component"]["m_PathID"])
                if obj is None or obj.type.name != "MonoBehaviour":
                    continue
                fields = obj.read_typetree()
                if "rotationAxis" not in fields or not fields.get("isEnabled", 1) or not fields.get("m_Enabled", 1):
                    continue
                assert fields["useLocalCoordinates"] and fields["minStartingOffset"] == fields["maxStartingOffset"] == 0
                target = em.resolve(af, fields["target"])
                if target is not None and target.type.name == "GameObject":
                    target = comp(target.read_typetree(), "Transform")
                if target is not None and target.path_id in T:
                    axis = np.array([fields["rotationAxis"][a] for a in "xyz"], dtype=np.float64)
                    axis /= np.linalg.norm(axis)
                    spins[target.path_id] = (axis, fields["speed"])

    rest_mats = {tid: trs_mat(n["p"], n["q"], n["s"]) for tid, n in T.items()}

    def world_mats_fast(pose, time=0.0):
        W = {}
        for tid in order:
            n = T[tid]
            h = pose.get(hash_of[tid], {}) if pose is not None and tid in hash_of else {}
            if timeline is not None and tid == order[0]:
                h = {k: v for k, v in h.items() if k == 3}  # (the root's place is the entity's)
            if not h and tid not in spins:
                m = rest_mats[tid]
            else:
                p, q, s = n["p"], n["q"], n["s"]
                p = h.get(1, p)
                q = h.get(2, q)
                if 4 in h:
                    q = euler_quat(h[4])
                s = h.get(3, s)
                if tid in spins:
                    axis, speed = spins[tid]
                    angle = time * speed * np.pi
                    q = [*(axis * np.sin(angle)), np.cos(angle)]
                m = trs_mat(p, q, s)
            W[tid] = parent_world @ m if n["parent"] is None else W[n["parent"]] @ m
        return W

    # Renderers (active subtree), mesh data, parts.
    renderers = []
    for tid in order:
        n = T[tid]
        t = tid
        active = True
        while t is not None:
            if not T[t]["active"]:
                active = False
                break
            t = T[t]["parent"]
        # RRBTD6_ANIM_ONLY=<name>: just that renderer, active or not (the Sun Temple head the
        # TrueSunGodBase prefab keeps switched off but still animates).
        only = os.environ.get("RRBTD6_ANIM_ONLY")
        if only:
            active = n["name"] == only
        if not active:
            continue
        for kind in ("SkinnedMeshRenderer", "MeshRenderer"):
            r_obj = comp(n["go"], kind)
            if r_obj is None:
                continue
            r = r_obj.read_typetree()
            if not r.get("m_Enabled", 1):
                continue
            if kind == "SkinnedMeshRenderer":
                mesh_obj = em.resolve(af, r["m_Mesh"])
            else:
                mf = comp(n["go"], "MeshFilter")
                mesh_obj = em.resolve(af, mf.read_typetree()["m_Mesh"]) if mf else None
            if mesh_obj is None:
                continue
            mesh = mesh_obj.read()
            h = MeshHandler(mesh)
            h.process()
            v = np.array(h.m_Vertices, dtype=np.float64).reshape(-1, 3)
            # Some meshes store 4-component normals (BadFortifiedDamageState3D1).
            nrm = np.array(h.m_Normals, dtype=np.float64).reshape(len(v), -1)[:, :3] if h.m_Normals else np.zeros_like(v)
            uv = np.array(h.m_UV0, dtype=np.float64).reshape(-1, 2) if h.m_UV0 else np.zeros((len(v), 2))
            col = unorm_colors(mesh, np.array(h.m_Colors, dtype=np.float64).reshape(len(v), 4)) if h.m_Colors else None
            skin = None
            bones = r.get("m_Bones") or []
            if kind == "SkinnedMeshRenderer" and bones and len(bones) < len(mesh.m_BindPose):
                # Fewer bones than bind poses (MasquedMacaqueBerserkLVL20's LVL3_Cape: 12 of 15, its
                # vertices name bones 12-14): Unity logs "Bones do not match bindpose" and doesn't
                # draw the renderer. INFERRED from Unity's skinning check, not seen in game.
                continue
            if kind == "SkinnedMeshRenderer" and bones and h.m_BoneWeights:
                bind = [em.mat4(b) for b in mesh.m_BindPose]
                w = np.array(h.m_BoneWeights, dtype=np.float64).reshape(len(v), -1)
                bi = np.array(h.m_BoneIndices, dtype=np.int64).reshape(len(v), -1)
                skin = ([b["m_PathID"] for b in bones], bind, w, bi)
            elif kind == "SkinnedMeshRenderer" and bones:
                # One bone per vertex and no weights channel (Sun Temple base: its top and door
                # joints): each vertex follows its BlendIndices bone fully. UnityPy misreads this
                # 1-wide stream, so it's read from the raw vertex data.
                bi = single_bone_indices(mesh_obj, len(v))
                if bi is not None:
                    skin = ([b["m_PathID"] for b in bones], [em.mat4(b) for b in mesh.m_BindPose],
                            np.ones((len(v), 1)), bi.reshape(-1, 1))
            subs = []
            tris = h.get_triangles()
            # Materials past the submesh count draw the last submesh again (Unity): the MOAB-class
            # bloons' <name>_stencil and <name>_outline passes.
            extra = r["m_Materials"][len(tris):]
            for si, (sub, mref) in enumerate(zip(tris, r["m_Materials"])):
                mat_obj = em.resolve(af, mref)
                if mat_obj is None or mat_obj.type.name != "Material":
                    continue
                mt = mat_obj.read_typetree()
                props = mt["m_SavedProperties"]
                floats = dict(props.get("m_Floats", []))
                cols = dict(props.get("m_Colors", []))
                oc = cols.get("_OutlineColor", {"r": 0, "g": 0, "b": 0, "a": 0})
                # Baked "Flat_" meshes (BAKED_MESHES keyword, no _Outline property) carry the outline
                # per vertex: rgb = the source material's _OutlineColor, a = 1 if it had an outline.
                keywords = set(mt.get("m_ValidKeywords") or []) | set((mt.get("m_ShaderKeywords") or "").split())
                baked = "_Outline" not in floats and col is not None
                shader = em.shader_name(mat_obj, mt)
                if shader is not None:
                    # Outlines are the URP "Tower Outlines" RenderObjects feature (globalgamemanagers:
                    # every layer, LightMode "Outline", no override material), and only
                    # NinjaKiwi/SimpleUnlitOutline has such a pass: LitMonkey, 3DMoab, the Shader
                    # Graphs (the "...NoOutline" materials among them) draw none, whatever _Outline
                    # they carry. Its keyword-free variant (DXBC) pushes out by 0.7 x vertex colour
                    # alpha x _OutlineColor.a and fills with _OutlineColor.rgb (a mesh without
                    # colours reads white: alpha 1); the BAKED_MESHES one by the same alpha with the
                    # vertex rgb. _Outline isn't a property of the shader (no pass reads it).
                    if shader == "BTD6/ChameleonShader":
                        # The Chameleon pet's own outline: its ExtraPrePass (DXBC; ZWrite Off, Cull Back,
                        # drawn before the body) pushes each vertex out along its object-space normal
                        # by _OutlineColor.a x 0.0016 and fills it with _OutlineColor.rgb.
                        baked = "hull"
                    elif shader != "NinjaKiwi/SimpleUnlitOutline":
                        baked = "none"
                    elif "BAKED_MESHES" in keywords:
                        baked = True
                    else:
                        baked = "vertex"
                for xref in extra if si == len(tris) - 1 else []:
                    xo = em.resolve(af, xref)
                    if xo is None or xo.type.name != "Material":
                        continue
                    xt = xo.read_typetree()
                    if em.shader_name(xo, xt) == "NinjaKiwi/BTD6/3DMoabOutline":
                        # NinjaKiwi/BTD6/3DMoabOutline (DXBC; queue Geometry+1, stencil NotEqual against
                        # the _stencil pass, so only the silhouette shows): each vertex out in the view
                        # plane by _OutlineThickness (no 0.7 factor), filled with _OutlineColor.rgb.
                        xp = xt["m_SavedProperties"]
                        oc = dict(xp.get("m_Colors", [])).get("_OutlineColor", oc)
                        floats = {**floats, "_Outline": dict(xp.get("m_Floats", [])).get("_OutlineThickness", 0.0) / 0.7}
                        baked = False
                subs.append((np.array(sub, dtype=np.uint32).reshape(-1), em.export_texture(mat_obj), mt["m_Name"],
                             floats.get("_Outline", 0.0), [oc["r"], oc["g"], oc["b"], oc["a"]], baked, {**translated(mat_obj, mt), **em.shader_cull(mat_obj, mt)}))
            # The renderer's object space (unity_ObjectToWorld): a skinned mesh's root bone, else its own.
            root_bone = (r.get("m_RootBone") or {}).get("m_PathID", 0) if kind == "SkinnedMeshRenderer" else 0
            renderers.append({"tid": tid, "name": n["name"], "v": v, "n": nrm, "uv": uv, "skin": skin, "subs": subs,
                              "col": col, "object": root_bone if root_bone in T else tid})

    for r in renderers:
        r["vh"] = np.c_[r["v"], np.ones(len(r["v"]))]
        r["nh"] = np.c_[r["n"], np.zeros(len(r["n"]))]

    def pose_vertices(W, r):
        vh, nh = r["vh"], r["nh"]
        if r["skin"] is not None:
            bones, bind, w, bi = r["skin"]
            mats = np.stack([(W[b] if b in W else np.eye(4)) @ (bind[i] if i < len(bind) else np.eye(4))
                             for i, b in enumerate(bones)])
            pos = np.zeros((len(vh), 4))
            nor = np.zeros((len(vh), 4))
            for k in range(w.shape[1]):
                ms = mats[bi[:, k]]
                pos += w[:, k:k + 1] * np.einsum("nij,nj->ni", ms, vh)
                nor += w[:, k:k + 1] * np.einsum("nij,nj->ni", ms, nh)
        else:
            m = W[r["tid"]]
            pos, nor = vh @ m.T, nh @ m.T
        nn = nor[:, :3]
        nn = nn / np.maximum(np.linalg.norm(nn, axis=1, keepdims=True), 1e-9)
        return pos[:, :3], nn

    # Parts: one per (renderer, submesh), vertices remapped to the used set.
    parts, verts, idxs, remaps, vout = [], [], [], [], []
    W0 = world_mats_fast(None)
    voff = ioff = 0
    for r in renderers:
        pos, _ = pose_vertices(W0, r)
        for ind, tex, mname, outline, ocol, baked, fx in r["subs"]:
            used = np.unique(ind)
            rm = np.zeros(len(r["v"]), dtype=np.uint32)
            rm[used] = np.arange(len(used), dtype=np.uint32)
            verts.append(np.c_[pos[used], r["uv"][used]].astype(np.float32))
            # Per-vertex outline [r, g, b, width]. INFERRED: a baked a = 1 means the width of the
            # monkey body materials it replaced (MonkeyDiffuse _Outline 0.97).
            if baked == "hull":
                # Its world length (the object space's scale) in outline.bin's units (anim.rs: x 0.7
                # world units), on the view plane like the other outlines. INFERRED: the hull's
                # depth (ZWrite Off, drawn first) behaves like the stencil-masked outline.
                m = W0[r["object"]][:3, :3]
                width = 0.0016 * ocol[3] * float(np.mean(np.linalg.norm(m, axis=0))) / 0.7
                vout.append(np.tile(np.array([ocol[0], ocol[1], ocol[2], width], dtype=np.float32), (len(used), 1)))
                outline = width
            elif baked == "none":
                vout.append(np.zeros((len(used), 4), dtype=np.float32))
                outline = 0.0
            elif baked == "vertex":
                a = r["col"][used, 3] if r["col"] is not None else np.ones(len(used))
                vout.append(np.c_[np.tile(ocol[:3], (len(used), 1)), a * ocol[3]].astype(np.float32))
                # The part's width: the widest vertex's (anim.rs reads a 0 as a baked part's).
                outline = float(vout[-1][:, 3].max(initial=0.0))
            elif baked:
                c = r["col"][used] if r["col"] is not None else np.ones((len(used), 4))
                vout.append(np.c_[c[:, :3], c[:, 3] * BAKED_OUTLINE].astype(np.float32))
            else:
                vout.append(np.tile(np.array([ocol[0], ocol[1], ocol[2], outline], dtype=np.float32), (len(used), 1)))
            idxs.append(rm[ind])
            remaps.append((r, used))
            parts.append({"name": r["name"], "material": mname, "texture": tex, "tint": [[1, 1, 1, 1]],
                          "outline": outline, "outline_color": ocol, **fx,
                          "vcount": int(len(used)), "icount": int(len(ind)), "voff": voff, "ioff": ioff,
                          "skinned": r["skin"] is not None})
            voff += len(used)
            ioff += len(ind)

    # The ground shadow: a SpriteRenderer named *RadialShadow* lying flat (MonkeyRadialShadow).
    shadow = None
    for tid in order:
        if "Shadow" not in T[tid]["name"] or not T[tid]["active"]:
            continue
        sr = comp(T[tid]["go"], "SpriteRenderer")
        if sr is None:
            continue
        srt = sr.read_typetree()
        sp_obj = em.resolve(af, srt["m_Sprite"])
        if sp_obj is None or not srt.get("m_Enabled", 1):
            continue
        sp = sp_obj.read()
        sp.image.save(os.path.join(OUT, "shadow.png"))
        m = W0[tid]
        scale = float(np.linalg.norm(m[:3, 0]))
        c = srt.get("m_Color", {"a": 1.0})
        shadow = {"size": sp.m_Rect.width / sp.m_PixelsToUnits * scale, "pos": [float(m[0, 3]), float(m[2, 3])],
                  "alpha": c.get("a", 1.0)}
        break

    # Transforms carrying a ParticleSystem (Apex Plasma Master's SunBeamCore on its weapon joint):
    # their world matrix (prefab-root space, Unity axes) every frame in attach.bin, beside
    # anim.bin's vertex frames, so tier effects follow the joints they hang from.
    def path_of(tid):
        names = []
        while tid is not None:
            names.append(T[tid]["name"])
            tid = T[tid]["parent"]
        return "/".join(reversed(names))
    attach = [tid for tid in order if comp(T[tid]["go"], "ParticleSystem") is not None]
    af_attach = open(os.path.join(OUT, "attach.bin"), "wb") if attach else None

    anims = []
    # Skinning slots: each skinned renderer's bones, one transform per rigid renderer.
    # A prefab without meshes keeps the empty anim.bin the runtime already reads.
    vertex_frames = os.environ.get("RRBTD6_VERTEX_ANIMS") == "1" or not remaps
    slot_base, nslot = {}, 0
    for r, used in remaps:
        if id(r) not in slot_base:
            slot_base[id(r)] = nslot
            nslot += len(r["skin"][0]) if r["skin"] is not None else 1
    frame_mats = []
    import contextlib
    with (open(os.path.join(OUT, "anim.bin"), "wb") if vertex_frames else contextlib.nullcontext()) as f:
        off = 0
        for c in clips:
            dur = max(c.stop - c.start, 1.0 / FPS)
            if spins and c.stop == c.start:
                # Smallest common loop of the native scripted rotations.
                from fractions import Fraction
                from math import gcd, lcm
                from functools import reduce
                rates = [Fraction(speed).limit_denominator(1000) for _, speed in spins.values() if speed]
                if rates:
                    denominator = lcm(*(r.denominator for r in rates))
                    dur = denominator / reduce(gcd, (abs(int(r * denominator)) for r in rates))
            nframes = max(1, int(round(dur * FPS)) + (0 if c.loop else 1))
            for k in range(nframes):
                t = c.start + k / FPS
                W = world_mats_fast(c.pose(t), t)
                if af_attach:
                    for tid in attach:
                        af_attach.write(np.asarray(W[tid], dtype=np.float32)[:3, :4].tobytes())
                if not vertex_frames:
                    mats = np.zeros((nslot, 3, 4), dtype=np.float64)
                    for r, used in remaps:
                        b0 = slot_base[id(r)]
                        if r["skin"] is None:
                            mats[b0] = W[r["tid"]][:3, :4]
                        else:
                            bones, bind = r["skin"][0], r["skin"][1]
                            for i, bone in enumerate(bones):
                                mats[b0 + i] = ((W[bone] if bone in W else np.eye(4)) @ (bind[i] if i < len(bind) else np.eye(4)))[:3, :4]
                    frame_mats.append(mats)
                    continue
                cache = {}
                for r, used in remaps:
                    key = id(r)
                    if key not in cache:
                        cache[key] = pose_vertices(W, r)
                    pos, nor = cache[key]
                    f.write(np.c_[pos[used], nor[used]].astype(np.float32).tobytes())
            anims.append({"name": c.name, "frames": nframes, "fps": FPS, "loop": c.loop,
                          "duration": dur, "events": c.events, "offset": off})
            if getattr(c, "role", None):
                anims[-1]["role"] = c.role
                if getattr(c, "weight", None) is not None:
                    anims[-1]["weight"] = c.weight
            off += nframes
            print(f"  clip {c.name}: {nframes} frames, loop={c.loop}, events={c.events}")

    if af_attach:
        af_attach.close()
    quant = None
    if not vertex_frames:
        import skin_anims
        K = max([r["skin"][2].shape[1] for r, _ in remaps if r["skin"] is not None] or [1])
        rows = []
        for r, used in remaps:
            b0 = slot_base[id(r)]
            idx = np.zeros((len(used), K), dtype=np.uint16)
            wts = np.zeros((len(used), K), dtype=np.float32)
            if r["skin"] is None:
                idx[:, 0], wts[:, 0] = b0, 1
            else:
                w, bi = r["skin"][2], r["skin"][3]
                idx[:, :w.shape[1]], wts[:, :w.shape[1]] = bi[used] + b0, w[used]
            rows.append((r["v"][used], r["n"][used], idx, wts))
        v = np.concatenate([x[0] for x in rows]).astype(np.float32).reshape(-1, 3)
        nrm = np.concatenate([x[1] for x in rows]).astype(np.float32).reshape(-1, 3)
        idx = np.concatenate([x[2] for x in rows]).reshape(-1, K)
        wts = np.concatenate([x[3] for x in rows]).reshape(-1, K)
        exact = np.stack(frame_mats) if frame_mats else np.zeros((0, nslot, 3, 4))
        mats = exact.astype(np.float32)
        # Large matrices can lose more than rounding to the frames' 16-bit grid in f32; such a
        # model keeps baked vertex frames (anim.bin, compacted afterwards) instead.
        lo, hi, worst = skin_anims.check(v, nrm, idx, wts, mats, exact)
        if worst > 1.5:
            print(f"  skinning in f32 is {worst:.1f} grid steps off; storing vertex frames", flush=True)
            with open(os.path.join(OUT, "anim.bin"), "wb") as f:
                for _, p, q in skin_anims.poses(v, nrm, idx, wts, exact, dtype=np.float64):
                    f.write(np.c_[p, q].astype(np.float32).tobytes())
            Path(OUT, "skin.bin").unlink(missing_ok=True)
        else:
            skin_anims.write(OUT, v, nrm, idx, wts, mats)
            quant = {"min": lo.tolist(), "max": hi.tolist()}
        for stale in ("anim.bin.z", "anim.bin.dz", "anim_q.bin", "anim_q.bin.z", "anim_q.bin.dz", "anim_q.bin.wz") + (("anim.bin",) if quant else ()):
            Path(OUT, stale).unlink(missing_ok=True)
    with open(os.path.join(OUT, "verts.bin"), "wb") as f:
        for x in verts:
            f.write(x.tobytes())
    with open(os.path.join(OUT, "idx.bin"), "wb") as f:
        for x in idxs:
            f.write(x.astype(np.uint32).tobytes())
    with open(os.path.join(OUT, "outline.bin"), "wb") as f:
        for x in vout:
            f.write(x.tobytes())
    meta = {"parts": parts, "anims": anims, "vertex_count": voff, "shadow": shadow,
            # outline.bin follows the outline pass (only SimpleUnlitOutline's; its vertex colour
            # rule), not _Outline (export_trophy_changes.export_pets re-exports pets made before).
            "vertex_outline": True,
            # attach.bin: per frame (the clips' frame order), per path, a 3 x 4 row-major f32 matrix.
            "attach": [path_of(tid) for tid in attach]}
    if quant is not None:
        meta["quant"] = quant
    if timeline is not None:
        meta["timeline"] = timeline
    json.dump(meta,open(os.path.join(OUT, "meta.json"), "w"), indent=1)
    print(f"{len(parts)} parts, {voff} verts; {sum(a['frames'] for a in anims)} frames")


if __name__ == "__main__":
    main()

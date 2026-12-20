"""Export 3D renderers (static + skinned, posed by their bones) to a compact format.

Two modes:
  prefab <bundle-glob> <container path>   e.g. asset_references_assets_all "Assets/Monkeys/DartMonkey/Graphics/DartMonkey.prefab"
  scene  <bundle-glob>                    every active renderer in a scene bundle (e.g. map_tutorial)

Usage:
  tools/.venv/Scripts/python.exe tools/assets/export_model.py <game install> <out_dir> prefab|scene <bundle-glob> [container path]

Output (<out_dir>/): meta.json {parts: [{texture, vcount, icount, voff, ioff, name}]},
verts.bin (f32 x y z u v per vertex, Unity world/prefab space), idx.bin (u32), tex/*.png.
Proprietary art: local use only.
"""
import glob
import json
import os
import tempfile
import sys

# The launcher uses isolated Python; resolve this script's shader helpers explicitly.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from export_cache import TextureCopies

_png_copies = TextureCopies()

import numpy as np
import UnityPy
from UnityPy.helpers.MeshHelper import MeshHandler


GAME, OUT, MODE, BUNDLE = sys.argv[1:5]
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
_shader_names = {}
def shader_name(mat_obj, mt):
    """Follow external shader refs through the CAB index, including main-menu materials."""
    sh = mt["m_Shader"]
    key = (mat_obj.assets_file.name, sh["m_FileID"], sh["m_PathID"])
    if key not in _shader_names:
        try:
            obj = resolve(mat_obj.assets_file, sh)
            _shader_names[key] = obj.read().m_ParsedForm.m_Name if obj else None
        except Exception:
            _shader_names[key] = None
    return _shader_names[key]


_shader_culls = {}
def shader_cull(mat_obj, mt):
    """{"cull": ShaderLab Cull of the shader's first SubShader (0 Off, 1 Front, 2 Back), its
    passes' in order when they differ; a `Cull [_Prop]` takes the material's float} or {}."""
    sh = mt["m_Shader"]
    key = (mat_obj.assets_file.name, sh["m_FileID"], sh["m_PathID"])
    if key not in _shader_culls:
        try:
            obj = resolve(mat_obj.assets_file, sh)
            subs = obj.read_typetree()["m_ParsedForm"]["m_SubShaders"] if obj else []
            _shader_culls[key] = [p["m_State"]["culling"] for p in subs[0]["m_Passes"]] if subs else None
        except Exception:
            _shader_culls[key] = None
    states = _shader_culls[key]
    if not states:
        return {}
    floats = dict(mt["m_SavedProperties"].get("m_Floats", []))
    culls = [int(floats.get(c["name"], c["val"]) if c.get("name") else c["val"]) for c in states]
    return {"cull": culls[0] if len(set(culls)) == 1 else culls}


def _find_cab_index(start):
    d = os.path.abspath(start)
    while True:
        cand = os.path.join(d, "cab_index.json")
        if os.path.exists(cand):
            return cand
        parent = os.path.dirname(d)
        if parent == d:
            raise FileNotFoundError("cab_index.json not found above " + start)
        d = parent


CAB_INDEX = json.load(open(_find_cab_index(OUT)))
_envs = {}


def bundle_file(name):
    """Bundle `name` as installed: Full, else Half (asset_library_assets_all ships only there)."""
    f = os.path.join(AA, name)
    half = os.path.join(os.path.dirname(AA), "Half", name)
    return f if os.path.exists(f) or not os.path.exists(half) else half


def load_bundle(path):
    """UnityPy.load(path); a bundle too big to decompress in memory (asset_references_assets_all,
    MemoryError) loads from its decompressed files in local_extracted/_bundle_cache/<name>-*/."""
    try:
        return UnityPy.load(path)
    except MemoryError:
        base = os.path.basename(path)
        cache = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
                             "local_extracted", "_bundle_cache")
        for d in sorted(glob.glob(os.path.join(cache, glob.escape(base) + "-*"))):
            if os.path.isdir(d) and os.path.exists(os.path.join(d, ".complete")):
                files = [os.path.join(d, f) for f in sorted(os.listdir(d)) if f.startswith("CAB-")]
                print("(loading", base, "from the bundle cache)", flush=True)
                return UnityPy.load(*files)
        raise


def env_for_bundle(name):
    if name not in _envs:
        _envs[name] = load_bundle(bundle_file(name))
    return _envs[name]


def resolve(af, pptr):
    """Object reader for a PPtr inside assets file `af` (follows external refs)."""
    fid, pid = pptr["m_FileID"], pptr["m_PathID"]
    if pid == 0:
        return None
    if fid == 0:
        return af.objects.get(pid)
    ext = af.externals[fid - 1].path.split("/")[-1]
    # Scene .sharedAssets are in the bundle already being exported. Prefer it
    # over the global index: game updates can leave an older bundle with the
    # same CAB name but different object IDs on disk.
    for loaded in list(_envs.values()):
        siblings = [sub for f in loaded.files.values() for sub in getattr(f, "files", {}).values()]
        # (A bundle loaded from its decompressed files (load_bundle's _bundle_cache, after a
        # MemoryError) holds them at the top level: without them every PPtr into the scene's own
        # .sharedAssets read None, and the home pop-ups lost those materials' renderers.)
        siblings += [f for f in loaded.files.values() if hasattr(f, "objects")]
        if not any(sub is af for sub in siblings):
            continue
        for sub in siblings:
            if getattr(sub, "name", "") == ext and hasattr(sub, "objects"):
                return sub.objects.get(pid)
    bundle = CAB_INDEX.get(ext.lower())  # cab_index.py keys are lower case
    if bundle is None:
        return None
    env = env_for_bundle(bundle)
    for f in env.files.values():
        for sub in [f, *getattr(f, "files", {}).values()]:
            if getattr(sub, "name", "") == ext and hasattr(sub, "objects"):
                return sub.objects.get(pid)
    return None


def trs(tr):
    p, q, s = tr["m_LocalPosition"], tr["m_LocalRotation"], tr["m_LocalScale"]
    x, y, z, w = q["x"], q["y"], q["z"], q["w"]
    r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = r @ np.diag([s["x"], s["y"], s["z"]])
    m[:3, 3] = [p["x"], p["y"], p["z"]]
    return m


# Prefab exports: the root's own position and rotation are dropped (its scale kept). The game
# places an instantiated display on its entity: UnpoppedArmyMoab's root is saved at x 64.9 and
# turned 90 degrees about x (which drew the Prince's undead MOAB off its projectile, nose down);
# Moab3D's root is plain.
PREFAB_ROOT_AT_ORIGIN = False
# Skin one-bone-per-vertex meshes (no BlendWeight channel) by their bones, as Unity draws every
# SkinnedMeshRenderer: map scenes, the home world and projectile prefabs alike (docs/dev/VISUALS.md).
# Only a comparison of the old pose sets it False.
SKIN_ONE_BONE = True
# Prefab exports: what an Animator drives is posed as its clips leave it (settled_pose), which is
# what the game shows, not as the prefab saved it. Only a comparison of the old pose sets it False.
SETTLE_ANIMATORS = True


# Prefab exports: each transform an Animator drives, posed where its clips leave it (settled_pose):
# {Transform path id: local matrix}.
POSED = {}


def world_matrix(af, tr_pid, stop=None):
    m = np.eye(4)
    while tr_pid and tr_pid != stop:
        t = af.objects[tr_pid].read_typetree()
        tm = POSED[tr_pid] if tr_pid in POSED else trs(t)
        if PREFAB_ROOT_AT_ORIGIN and not t["m_Father"]["m_PathID"]:
            sc = t["m_LocalScale"]
            tm = np.diag([sc["x"], sc["y"], sc["z"], 1.0])
        m = tm @ m
        tr_pid = t["m_Father"]["m_PathID"]
    return m


def euler_quat(e):
    """Unity's euler angles (degrees): z, then x, then y about the parent axes (qy qx qz)."""
    x, y, z = [np.radians(v) / 2 for v in e]
    cx, sx, cy, sy, cz, sz = np.cos(x), np.sin(x), np.cos(y), np.sin(y), np.cos(z), np.sin(z)
    return (sx * cy * cz + cx * sy * sz, cx * sy * cz - sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz)


def settled_clip(af, go):
    """The clip an Animator on `go` leaves its transforms in, and whether at its first frame, as a
    still model shows it: from the controller's default state along the transitions taken at their
    exit time with no condition, to a looping state (its first frame) or one nothing leaves on its
    own (its clip's last frame, held). Blade Trap V2: Placement -> Idle; the Coffin Drop:
    CrateDrop -> CrateLandedIdle; the Sniper Paragon crates: CrateDropIdle -> CrateDropAttack. A
    PlayableAnimatorSimple beside it plays its one clip instead (Blade Trap Activate's attack)."""
    chain = state_chain(af, go)
    return chain[-1]["clip"] if chain else None


def state_chain(af, go):
    """The states an Animator on `go` plays on its own, as settled_clip follows them: from the
    controller's default state along the first transition taken at its exit time with no condition,
    out of each state that doesn't loop, to the one it stays in (a looping state, or one nothing
    leaves on its own, held at its clip's end). Each: {"clip": clip object, "speed": the state's
    speed, "leave": the transition's data taken out of it (None for the last)}. A
    PlayableAnimatorSimple beside the Animator plays its one clip (playbackSpeed). None: no
    Animator, no controller, a state without one clip, or a cycle."""
    an = mb = None
    for c in go["m_Component"]:
        o = af.objects.get(c["component"]["m_PathID"])
        if o is None:
            continue
        if o.type.name == "Animator":
            an = o.read_typetree()
        elif o.type.name == "MonoBehaviour":
            try:
                t = o.read_typetree()
            except Exception:
                continue
            if isinstance(t.get("animationClip"), dict) and "playbackSpeed" in t and not t.get("dontPlayOnInit"):
                mb = t
    if an is None or not an.get("m_Enabled", 1):
        return None
    if mb is not None and mb["animationClip"]["m_PathID"]:
        clip = resolve(af, mb["animationClip"])
        return [{"clip": clip, "speed": mb.get("playbackSpeed", 1.0), "leave": None, "simple": mb}] if clip is not None else None
    ctl = resolve(af, an["m_Controller"])
    if ctl is None:
        return None
    ct = ctl.read_typetree()
    over = {}
    if ctl.type.name == "AnimatorOverrideController":
        for pair in ct.get("m_Clips", []):
            o, orig = resolve(ctl.assets_file, pair["m_OverrideClip"]), resolve(ctl.assets_file, pair["m_OriginalClip"])
            if o is not None and orig is not None:
                over[orig.path_id] = o
        ctl = resolve(ctl.assets_file, ct["m_Controller"])
        if ctl is None:
            return None
        ct = ctl.read_typetree()
    machines = ct["m_Controller"]["m_StateMachineArray"]
    if not machines:
        return None
    sm = machines[0]["data"]
    states = sm["m_StateConstantArray"]
    index, seen, chain = sm.get("m_DefaultState", 0), set(), []
    while 0 <= index < len(states) and index not in seen:
        seen.add(index)
        st = states[index]["data"]
        trees = st.get("m_BlendTreeConstantArray") or []
        nodes = trees[0]["data"]["m_NodeArray"] if trees else []
        if len(nodes) != 1 or nodes[0]["data"]["m_ClipID"] >= len(ct["m_AnimationClips"]):
            return None  # no motion, or a blend tree
        clip = resolve(ctl.assets_file, ct["m_AnimationClips"][nodes[0]["data"]["m_ClipID"]])
        if clip is None:
            return None
        clip = over.get(clip.path_id, clip)
        leave = [t["data"] for t in st["m_TransitionConstantArray"]
                 if t["data"]["m_HasExitTime"] and not t["data"]["m_ConditionConstantArray"]]
        chain.append({"clip": clip, "speed": st.get("m_Speed", 1.0), "leave": None, "state": st})
        if leave and not st.get("m_Loop", False):
            chain[-1]["leave"] = leave[0]
            index = leave[0]["m_DestinationState"]
            continue
        return chain
    return None


def settled_pose(af, root_tr):
    """POSED for a prefab: every Animator's transforms at settled_clip's pose. Bindings are CRC32s
    of paths relative to the Animator; when under half bind there, relative to the transform most
    of them hang from (the Sniper Paragon crates keep the Animator on LOD_1 and the clips' paths
    start below it; export_animated.py does the same)."""
    from mecanim_clip import Clip
    import zlib
    order, parent, names, gos = [], {}, {}, {}
    stack = [(root_tr, None)]
    while stack:
        tid, par = stack.pop()
        t = af.objects[tid].read_typetree()
        gos[tid] = af.objects[t["m_GameObject"]["m_PathID"]].read_typetree()
        order.append(tid)
        parent[tid], names[tid] = par, gos[tid]["m_Name"]
        stack.extend((ch["m_PathID"], tid) for ch in reversed(t["m_Children"]))

    def hashes_from(base):
        out = {}
        for tid in order:
            path, t = [], tid
            while t is not None and t != base:
                path.append(names[t])
                t = parent[t]
            if t == base:
                out[zlib.crc32("/".join(reversed(path)).encode("utf-8"))] = tid
        return out

    posed = {}
    for tid in order:
        clip_obj = settled_clip(af, gos[tid])
        if clip_obj is None:
            continue
        clip = Clip(clip_obj.read_typetree())
        pose = clip.pose(clip.start if clip.loop else clip.stop)
        by_hash = hashes_from(tid)
        bound = sum(h in by_hash for h in pose)
        if bound * 2 < len(pose):
            best = max(order, key=lambda b: sum(h in hashes_from(b) for h in pose) if names[b] else 0)
            if sum(h in hashes_from(best) for h in pose) > bound:
                by_hash = hashes_from(best)
        for h, attrs in pose.items():
            if h not in by_hash:
                continue
            t = af.objects[by_hash[h]].read_typetree()
            lp, lq, ls = t["m_LocalPosition"], t["m_LocalRotation"], t["m_LocalScale"]
            p = attrs.get(1, (lp["x"], lp["y"], lp["z"]))
            q = attrs.get(2, (lq["x"], lq["y"], lq["z"], lq["w"]))
            if 4 in attrs:
                q = euler_quat(attrs[4])
            sc = attrs.get(3, (ls["x"], ls["y"], ls["z"]))
            posed[by_hash[h]] = trs({"m_LocalPosition": dict(zip("xyz", p)), "m_LocalRotation": dict(zip("xyzw", q)),
                                     "m_LocalScale": dict(zip("xyz", sc))})
    return posed


def mat4(m):
    return np.array([[getattr(m, f"e{r}{c}") for c in range(4)] for r in range(4)])


def single_bone_indices(mesh_obj, n):
    """BlendIndices (channel 13) of a mesh with one bone per vertex and no BlendWeight channel,
    from the raw VertexData (streams packed in channel order, each 16-byte aligned); UnityPy
    misreads this 1-wide stream. Same as export_animated.py's."""
    vd = mesh_obj.read_typetree()["m_VertexData"]
    ch = vd["m_Channels"]
    if len(ch) <= 13 or ch[13]["dimension"] != 1 or ch[12]["dimension"]:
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
    if len(raw) < start[s] + stride[s] * n:
        return None  # streamed or compressed vertex data
    rows = raw[start[s]:start[s] + stride[s] * n].reshape(n, stride[s])
    size = sizes[c["format"]]
    return rows[:, c["offset"]:c["offset"] + size].copy().view(dt).reshape(n).astype(np.int64)


tex_cache = {}


def finite(o):
    """JSON-safe copy: infinities become +-3e38 and NaN 0 (strict JSON readers reject them)."""
    if isinstance(o, float):
        return 0.0 if o != o else (3e38 if o == float("inf") else (-3e38 if o == float("-inf") else o))
    if isinstance(o, dict):
        return {k: finite(v) for k, v in o.items()}
    if isinstance(o, (list, tuple)):
        return [finite(v) for v in o]
    return o

# Shaders drawn by translating the game's own bytecode (dxbc_glsl.py): their look comes from the
# shader (animated water, waterfalls, god rays), not from a texture. The GLSL goes to
# local_extracted/shaders/<name>.json, the material's properties into the part.
TRANSLATED = {
    "Shader Graphs/WaterRipples", "Shader Graphs/WaterPanning", "Shader Graphs/Waterfall",
    "Shader Graphs/WaterfallSulfur", "Shader Graphs/WaterSplash", "NinjaKiwi/BTD6/Pool",
    "NinjaKiwi/BTD6/UnlitWithDiffuseTransparent", "NinjaKiwi/BTD6/UnlitWithDiffuseScrolling",
    "Shader Graphs/ScrollingTransparentCutOut", "NinjaKiwi/BTD6/GodRay", "Shader Graphs/Cloud1",
    "Shader Graphs/ParticleGlow", "Shader Graphs/ShoreFoam",
    # Midnight Mansion's portals.
    "Shader Graphs/Swirl",
    # Covered Garden's pond fish wiggle (vertex animation).
    "unlit/Flag",
    # Projectile meshes with no texture: the Wizard Lord Phoenix's lava ball, the Plasma Accelerator beam.
    "Shader Graphs/FireballCore", "Shader Graphs/BeamLightMesh",
}
# local_extracted/shaders, wherever under local_extracted the model goes (maps: models/map_*;
# projectiles: models/projectiles/*).
_le = os.path.abspath(OUT)
while os.path.basename(_le) != "local_extracted" and os.path.dirname(_le) != _le:
    _le = os.path.dirname(_le)
SHADER_DIR = os.path.join(_le, "shaders") if os.path.basename(_le) == "local_extracted" else os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(OUT)), "..", "shaders"))
shader_done = {}


def shader_file(name):
    return name.replace("/", "_").replace(" ", "_") + ".json"


def export_shader(mat_obj, mt, name):
    """Translate the material's shader once per name; False if it can't be."""
    if name not in shader_done:
        ok = False
        try:
            import dxbc_glsl
            so = resolve(mat_obj.assets_file, mt["m_Shader"])
            if so is None and mt["m_Shader"]["m_FileID"] == 0:
                so = mat_obj.assets_file.objects.get(mt["m_Shader"]["m_PathID"])
            if so is not None:
                r = dxbc_glsl.translate(so)
                os.makedirs(SHADER_DIR, exist_ok=True)
                # Multiple map/model workers may translate the same shared shader.
                # Publish complete JSON atomically, never a partially written file.
                fd, pending = tempfile.mkstemp(prefix="shader-", suffix=".pending", dir=SHADER_DIR)
                try:
                    with os.fdopen(fd, "w", encoding="utf-8") as stream:
                        json.dump(finite(r), stream, indent=1)
                    os.replace(pending, os.path.join(SHADER_DIR, shader_file(name)))
                finally:
                    if os.path.exists(pending):
                        os.unlink(pending)
                ok = True
        except Exception as e:
            print("shader translation failed", name, type(e).__name__, e)
        shader_done[name] = ok
    return shader_done[name]


def export_tex_prop(mat_obj, env_entry):
    """One texture property's image (tex/<name>.png) and its wrap mode (0 repeat, 1 clamp)."""
    t = resolve(mat_obj.assets_file, env_entry["m_Texture"])
    if t is None:
        return None
    k = (t.assets_file.name, t.path_id)
    if k not in tex_cache:
        texture = _png_copies.source(t)
        try:
            tex_cache[k] = _png_copies.write(t, OUT, texture)
        except Exception as e:
            print("texture fail", t.path_id, e)
            tex_cache[k] = None
    if tex_cache[k] is None:
        return None
    ts = t.read_typetree().get("m_TextureSettings", {})
    return {"file": tex_cache[k], "wrap": [ts.get("m_WrapU", 0), ts.get("m_WrapV", 0)],
            "scale": [env_entry["m_Scale"]["x"], env_entry["m_Scale"]["y"]],
            "offset": [env_entry["m_Offset"]["x"], env_entry["m_Offset"]["y"]]}


def export_texture(mat_obj):
    mat = mat_obj.read_typetree()
    envs = dict((e[0], e[1]) for e in mat["m_SavedProperties"]["m_TexEnvs"])
    # (Else a custom shader's own colour texture: Midnight Mansion's portals' _Swirl_Texture; not
    # lightmaps, normal / emission / noise maps.)
    skip = ("unity_", "_BumpMap", "_Normal", "_Emission", "_Noise", "_Mask", "_Detail", "_Occlusion", "_Metallic", "_Parallax")
    extra = [k for k, e in envs.items() if e["m_Texture"]["m_PathID"] and not k.startswith(skip)]
    for key in ("_MainTex", "_BaseMap", "_MainTexture", "_Albedo", "_Diffuse", *extra):
        if key in envs and envs[key]["m_Texture"]["m_PathID"]:
            t = resolve(mat_obj.assets_file, envs[key]["m_Texture"])
            if t is None:
                return None
            k = (t.assets_file.name, t.path_id)
            if k not in tex_cache:
                texture = _png_copies.source(t)
                try:
                    tex_cache[k] = _png_copies.write(t, OUT, texture)
                except Exception as e:
                    print("texture fail", t.path_id, e)
                    tex_cache[k] = None
            return tex_cache[k]
    return None


parts, verts, idxs = [], [], []
# Normals (f32 x y z, Unity world space) of translated-shader parts, in normals.bin; a part's
# "noff" is its first vertex there (view-dependent shaders: fresnel).
vnormals = []
# Vertex colours (RGBA bytes) of translated-shader parts, in colors.bin; a part's "coff" is its
# first vertex there.
vcolors = []


# (The home island's Seasonal group is exported by its HolidaySkin scripts like a map's: EVENTS.)
SKIP = ()

# HolidaySkin scripts (Assets.Scripts.Models.ServerEvents.EnableEventObjects / DisableEventObjects,
# fields eventNames: EventName ids, gameobjects). MapLoader.CheckAndLoadHolidaySkins @0x18180dc90
# calls OnSkin(SkuSettings.GetActiveSkins(..)) on every one in the map (GetComponentsInChildren, inactive
# too). EnableEventObjects.OnSkin @0x1813fae00: when none of its eventNames is active it destroys
# its own GameObject, else SetActive(true) on its gameobjects; DisableEventObjects.OnSkin
# @0x1813fa8b0: SetActive(false) on its gameobjects when one is active (HolidaySkin.OnSkin
# @0x1813fd220: eventNames.Any(skins.Contains)). SwapEventObject.OnSkin @0x181405d60: when one is
# active, display.SetActive(true) and Destroy its own GameObject. SwapEventTexture.OnSkin
# @0x181406090: when one is active, its GameObject's MeshRenderer (else SkinnedMeshRenderer) gets
# its materials (the home island's night sky and backdrop for Fireworks, Halloween / Christmas
# island textures). SwapEventSprite only swaps the removed quest / chest platforms' sprites.
# The settings' events (EventName enum order: None 0, Halloween 1, Christmas 2, Race 3, Easter 4,
# Fireworks 5, FourthOfJuly 6, BastilleDay 7, ...); None is no active skin.
EVENT_SETTINGS = (0, 1, 2, 4, 5, 6, 7)
# (af name, GameObject path id) -> [("host", eventNames)] / [("on" | "off", eventNames)].
EVENTS = {}
# (af name, renderer GameObject path id) -> [(eventNames, materials PPtrs)] (SwapEventTexture).
TEX_SWAPS = {}
# SwapEventObjects on home island objects this game removed (DEVIATIONS.md: daily chest, quest
# and event monkeys, gift box): their event displays stay hidden too.
SWAP_REMOVED = ("MainMenuWorld/Interactive/DailyChest", "MainMenuWorld/Interactive/QuestMonkey",
                "MainMenuWorld/Interactive/PatchQuestMonkeyGroup", "MainMenuWorld/Interactive/GiftBox")
_monoscripts = {}


def monoscript_names():
    if not _monoscripts:
        for f in glob.glob(os.path.join(AA, "*monoscripts*.bundle")):
            for o in UnityPy.load(f).objects:
                if o.type.name == "MonoScript":
                    s = o.read()
                    _monoscripts[o.path_id] = s.m_ClassName
    return _monoscripts


def _go_path(af, go_pid):
    go = af.objects[go_pid].read_typetree()
    t = next(c["component"]["m_PathID"] for c in go["m_Component"]
             if af.objects[c["component"]["m_PathID"]].type.name in ("Transform", "RectTransform"))
    names = []
    while t:
        tt = af.objects[t].read_typetree()
        names.append(af.objects[tt["m_GameObject"]["m_PathID"]].read_typetree()["m_Name"])
        t = tt["m_Father"]["m_PathID"]
    return "/".join(reversed(names))


def event_rules(env):
    """EVENTS' rules (and TEX_SWAPS, filled as it goes) of every HolidaySkin script in `env`."""
    rules = {}
    TEX_SWAPS.clear()
    names = None
    for o in env.objects:
        if o.type.name != "MonoBehaviour" or o.assets_file.name.endswith(".sharedAssets"):
            continue
        try:
            s = o.read_typetree()
        except Exception:
            continue
        if "eventNames" not in s:
            continue
        names = names or monoscript_names()
        cls = names.get(s["m_Script"]["m_PathID"])
        af, ev = o.assets_file.name, frozenset(s["eventNames"])
        host = s["m_GameObject"]["m_PathID"]
        if cls == "SwapEventTexture":
            TEX_SWAPS.setdefault((af, host), []).append((ev, s["materials"]))
            continue
        if cls == "SwapEventObject":
            rules.setdefault((af, host), []).append(("off", ev))
            d = s["display"]
            if not d["m_FileID"] and d["m_PathID"] and not _go_path(o.assets_file, host).startswith(SWAP_REMOVED):
                rules.setdefault((af, d["m_PathID"]), []).append(("on", ev))
            continue
        if cls not in ("EnableEventObjects", "DisableEventObjects") or "gameobjects" not in s:
            continue
        if cls == "EnableEventObjects":
            rules.setdefault((af, s["m_GameObject"]["m_PathID"]), []).append(("host", ev))
        for g in s["gameobjects"]:
            if not g["m_FileID"] and g["m_PathID"]:
                rules.setdefault((af, g["m_PathID"]), []).append(("on" if cls == "EnableEventObjects" else "off", ev))
    return rules


def event_visibility(af, tr_pid, root_tr=None):
    """None when no HolidaySkin touches the transform's chain; else the EVENT_SETTINGS under which
    every GameObject from it up is active after the scripts ran."""
    chain, t = [], tr_pid
    while t and t != root_tr:
        tt = af.objects[t].read_typetree()
        g = tt["m_GameObject"]["m_PathID"]
        chain.append((g, bool(af.objects[g].read_typetree().get("m_IsActive", 1)), EVENTS.get((af.name, g), [])))
        t = tt["m_Father"]["m_PathID"]
    if not any(r for _, _, r in chain):
        return None
    shown = []
    for e in EVENT_SETTINGS:
        ok = True
        for _, active, rules in chain:
            for kind, ev in rules:
                hit = e in ev and e != 0
                if kind == "host" and not hit:
                    active = False
                    break
                if kind != "host" and hit:
                    active = kind == "on"
            if not active:
                ok = False
                break
        if ok:
            shown.append(e)
    return shown

# Scene mode: inactive GameObjects a removeable's PlayAnimationOnRemoveableSold shows when it is
# sold (its animationPrefab: Cracked's RemovablePickAxe worker) or its CreateObjectOnRemoveableSold
# shows after a delay, by (scene file, path id). Their renderers are exported with "inactive":
# hidden until that sale (map_motion.rs, main.rs `show_pending`).
SOLD_ROOTS = set()


def sold_roots(env):
    """PlayAnimationOnRemoveableSold.animationPrefab of every such script in the scene (found by its
    fields: animationPrefab, clipLength, useGameObjectPosition) that is inactive in the scene (an
    active one is instantiated: PerformAction @0x181829630, not handled)."""
    roots = set()
    for o in env.objects:
        if o.type.name != "MonoBehaviour" or o.assets_file.name.endswith(".sharedAssets"):
            continue
        try:
            s = o.read_typetree()
        except Exception:
            continue
        if not all(k in s for k in ("animationPrefab", "clipLength", "useGameObjectPosition")):
            continue
        pid = s["animationPrefab"]["m_PathID"]
        if s["animationPrefab"]["m_FileID"] or pid not in o.assets_file.objects:
            continue
        if not o.assets_file.objects[pid].read_typetree().get("m_IsActive", 1):
            roots.add((o.assets_file.name, pid))
    return roots


def created_roots(env):
    """CreateObjectOnRemoveableSold.obj of every such script in the scene that is inactive there
    (High Finance's BuildingDone<n>: shown `delay` s after the sale, recording
    obstacle_buy_highfinance). Same fields as HideObjectOnRemoveableSold, so told apart by the
    script's class name."""
    roots = set()
    for o in env.objects:
        if o.type.name != "MonoBehaviour" or o.assets_file.name.endswith(".sharedAssets"):
            continue
        try:
            s = o.read_typetree()
        except Exception:
            continue
        if not all(k in s for k in ("obj", "delay", "resetToOriginalState")) or s["obj"]["m_FileID"]:
            continue
        try:
            cls = resolve(o.assets_file, s["m_Script"]).read_typetree()["m_ClassName"]
        except Exception:
            continue
        pid = s["obj"]["m_PathID"]
        if cls == "CreateObjectOnRemoveableSold" and pid in o.assets_file.objects \
                and not o.assets_file.objects[pid].read_typetree().get("m_IsActive", 1):
            roots.add((o.assets_file.name, pid))
    return roots


def add_renderer(r_obj, root_tr=None):
    af = r_obj.assets_file
    r = r_obj.read_typetree()
    if not r.get("m_Enabled", 1):
        return
    go = af.objects[r["m_GameObject"]["m_PathID"]].read_typetree()
    # Text and UI meshes placed in a scene have a RectTransform.
    tr_pid = next(c["component"]["m_PathID"] for c in go["m_Component"]
                  if af.objects[c["component"]["m_PathID"]].type.name in ("Transform", "RectTransform"))
    hierarchy = []
    ancestor = tr_pid
    while ancestor:
        transform = af.objects[ancestor].read_typetree()
        hierarchy.append(af.objects[transform["m_GameObject"]["m_PathID"]].read_typetree()["m_Name"])
        ancestor = transform["m_Father"]["m_PathID"]
    hierarchy = "/".join(reversed(hierarchy))
    if SKIP and hierarchy.startswith(SKIP):
        return
    events = event_visibility(af, tr_pid, root_tr) if EVENTS else None
    if events is not None and not events:
        return
    # (Under a HolidaySkin: exported with "events", the settings that show it, unless all do.)
    touched = events is not None
    if touched:
        events = None if len(events) == len(EVENT_SETTINGS) else events
    # Inactive ancestors (e.g. seasonal decoration groups) hide the whole subtree, except at or
    # below a sold-animation root (SOLD_ROOTS): exported "inactive".
    inactive_below, t = False, (None if touched else tr_pid)
    while t and t != root_tr:
        tt = af.objects[t].read_typetree()
        g_pid = tt["m_GameObject"]["m_PathID"]
        if not af.objects[g_pid].read_typetree().get("m_IsActive", 1):
            inactive_below = True
        if (af.name, g_pid) in SOLD_ROOTS:
            # (Its own ancestors must still be active.)
            sold, inactive_below = inactive_below, False
            t = tt["m_Father"]["m_PathID"]
            while t and t != root_tr:
                tt = af.objects[t].read_typetree()
                if not af.objects[tt["m_GameObject"]["m_PathID"]].read_typetree().get("m_IsActive", 1):
                    return
                t = tt["m_Father"]["m_PathID"]
            inactive_below = sold
            break
        if inactive_below and not SOLD_ROOTS:
            return
        t = tt["m_Father"]["m_PathID"]
    else:
        if inactive_below:
            return
    # SwapEventTexture on this renderer: one copy of the part per material set, each with the
    # settings that show it.
    # OnSkin also gives every MeshRenderer under the script's GameObject its materials
    # (GetComponentsInChildren<MeshRenderer>: the Fireworks night SkyTerrain's clouds). The
    # renderer's own swap comes first, then the nearest ancestor's.
    variants = [(r["m_Materials"], events)]
    swaps = list(TEX_SWAPS.get((af.name, r["m_GameObject"]["m_PathID"]), []))
    if r_obj.type.name == "MeshRenderer" and TEX_SWAPS:
        t = af.objects[tr_pid].read_typetree()["m_Father"]["m_PathID"]
        while t and t != root_tr:
            tt = af.objects[t].read_typetree()
            swaps += TEX_SWAPS.get((af.name, tt["m_GameObject"]["m_PathID"]), [])
            t = tt["m_Father"]["m_PathID"]
    if swaps:
        groups = {}
        for e in (events if events is not None else EVENT_SETTINGS):
            k = next((i for i, (ev, _) in enumerate(swaps) if e != 0 and e in ev), -1)
            groups.setdefault(k, []).append(e)
        variants = [(r["m_Materials"] if k < 0 else swaps[k][1], None if len(es) == len(EVENT_SETTINGS) else es)
                    for k, es in groups.items()]
    skinned = r_obj.type.name == "SkinnedMeshRenderer"
    if skinned:
        mesh_obj = resolve(af, r["m_Mesh"])
    else:
        mf = next((af.objects[c["component"]["m_PathID"]] for c in go["m_Component"]
                   if af.objects[c["component"]["m_PathID"]].type.name == "MeshFilter"), None)
        mesh_obj = resolve(af, mf.read_typetree()["m_Mesh"]) if mf else None
    if mesh_obj is None:
        return
    mesh = mesh_obj.read()
    h = MeshHandler(mesh)
    h.process()
    v = np.array(h.m_Vertices, dtype=np.float64).reshape(-1, 3)
    if len(v) == 0:
        return
    uv = np.array(h.m_UV0 if h.m_UV0 else [(0, 0)] * len(v), dtype=np.float64).reshape(-1, 2)
    vh = np.c_[v, np.ones(len(v))]
    bones = r.get("m_Bones") or []
    w = bi = None
    if skinned and bones and h.m_BoneWeights:
        w = np.array(h.m_BoneWeights, dtype=np.float64).reshape(len(v), -1)
        bi = np.array(h.m_BoneIndices, dtype=np.int64).reshape(len(v), -1)
    elif skinned and bones and SKIN_ONE_BONE:
        # One bone per vertex (no BlendWeight channel): Unity still skins it, each vertex fully
        # following its BlendIndices bone. Drawing it by the renderer's own transform instead put
        # Candy Falls' candy floss trunks 200 units from their tops, Firing Range's flags and
        # Tinkerton's orange trees and robots off their rigs (export_map_motion.py's rest check).
        one = single_bone_indices(mesh_obj, len(v))
        if one is not None:
            w, bi = np.ones((len(v), 1)), one.reshape(-1, 1)
    if w is not None:
        bind = [mat4(b) for b in mesh.m_BindPose]
        bone_m = []
        for b in bones:
            if b["m_PathID"] and b["m_PathID"] in af.objects:
                bone_m.append(world_matrix(af, b["m_PathID"], root_tr))
            else:
                bone_m.append(np.eye(4))
        skin = [bone_m[i] @ bind[i] if i < len(bind) else bone_m[i] for i in range(len(bone_m))]
        out = np.zeros((len(v), 4))
        for k in range(w.shape[1]):
            ms = np.stack([skin[j] if j < len(skin) else np.eye(4) for j in bi[:, k]])
            out += w[:, k:k + 1] * np.einsum("nij,nj->ni", ms, vh)
        world = out[:, :3]
    else:
        m = world_matrix(af, tr_pid, root_tr)
        world = (vh @ m.T)[:, :3]
    tris = h.get_triangles()
    # Static batching (a "Combined Mesh (root: scene)"): the shared mesh's vertices are already in
    # world space and this renderer draws its m_StaticBatchInfo submeshes [firstSubMesh,
    # firstSubMesh + subMeshCount), one per material (Town Centre's and Another Brick's ground:
    # pairing submeshes from 0 and transforming again lost them).
    sbi = r.get("m_StaticBatchInfo") or {}
    if not skinned and sbi.get("subMeshCount", 0) > 0:
        first, count = sbi.get("firstSubMesh", 0), sbi["subMeshCount"]
        tris = tris[first:first + count]
        world = v
    for sub, mref, events in ((sub, mref, ev) for mats, ev in variants for sub, mref in zip(tris, mats)):
        mat_obj = resolve(af, mref)
        if mat_obj is None or mat_obj.type.name != "Material":
            continue
        tex = export_texture(mat_obj)
        ind = np.array(sub, dtype=np.uint32).reshape(-1)
        if len(ind) == 0:
            continue
        used = np.unique(ind)
        remap = np.zeros(len(v), dtype=np.uint32)
        remap[used] = np.arange(len(used), dtype=np.uint32)
        voff = sum(len(x) for x in verts)
        ioff = sum(len(x) for x in idxs)
        verts.append(np.c_[world[used], uv[used]].astype(np.float32))
        idxs.append(remap[ind])
        mt = mat_obj.read_typetree()
        cols = dict(mt["m_SavedProperties"].get("m_Colors", []))
        grad = [cols[k] for k in ("_ColorBot", "_ColorMid", "_ColorTop") if k in cols]
        base = cols.get("_Color") or cols.get("_BaseColor") or {"r": 1, "g": 1, "b": 1, "a": 1}
        tint = [[c["r"], c["g"], c["b"], c["a"]] for c in grad] if len(grad) == 3 else [[base["r"], base["g"], base["b"], base["a"]]]
        extra = {}
        if len(grad) == 3:
            # Gradient_3Color ramps along UV v with the kink at _Middle (see render3d::Grad).
            extra["middle"] = dict(mt["m_SavedProperties"].get("m_Floats", [])).get("_Middle", 0.5)
            extra["shader"] = shader_name(mat_obj, mt)
        sh = shader_name(mat_obj, mt)
        if sh is None:
            so = resolve(mat_obj.assets_file, mt["m_Shader"])
            try:
                sh = so.read().m_ParsedForm.m_Name if so else None
            except Exception:
                sh = None
        if sh is not None:
            extra["shader"] = sh
        extra.update(shader_cull(mat_obj, mt))
        if sh in TRANSLATED and export_shader(mat_obj, mt, sh):
            sp = mt["m_SavedProperties"]
            texs = {}
            for k, e in sp.get("m_TexEnvs", []):
                if e["m_Texture"]["m_PathID"]:
                    x = export_tex_prop(mat_obj, e)
                    if x:
                        texs[k] = x
            extra["shader"] = sh
            extra["shader_file"] = shader_file(sh)
            extra["props"] = {"floats": dict(sp.get("m_Floats", [])),
                              "colors": {k: [c["r"], c["g"], c["b"], c["a"]] for k, c in sp.get("m_Colors", [])},
                              "textures": texs}
            extra["queue"] = mt.get("m_CustomRenderQueue", -1)
            if h.m_Colors:
                cols_v = np.clip(np.array(h.m_Colors, dtype=np.float64).reshape(-1, 4)[used] * 255.0 + 0.5, 0, 255)
                extra["coff"] = sum(len(x) for x in vcolors)
                vcolors.append(cols_v.astype(np.uint8))
            if h.m_Normals:
                # Some meshes store 4-component normals (Quarry's waterfall), as export_animated.py.
                nrm = np.array(h.m_Normals, dtype=np.float64)
                nrm = nrm.reshape(len(v), -1)[:, :3] if nrm.size % len(v) == 0 else nrm.reshape(-1, 3)[: len(v)]
                if not skinned:
                    nrm = nrm @ world_matrix(af, tr_pid, root_tr)[:3, :3].T
                nrm /= np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)
                extra["noff"] = sum(len(x) for x in vnormals)
                vnormals.append(nrm[used].astype(np.float32))
        parts.append({"name": go["m_Name"], "path": hierarchy, "material": mt["m_Name"], "texture": tex, "tint": tint, **extra,
                      "vcount": int(len(used)), "icount": int(len(ind)), "voff": voff, "ioff": ioff,
                      "skinned": skinned, **({"inactive": True} if inactive_below else {}),
                      **({"events": events} if events else {})})


def _prefab_index(env):
    """The env's first AssetBundle's container ({path: path id}, the first entry of a path) and
    its objects by path id (the first of an id in env.objects' order): what each main() call
    looked up by scanning env.objects and reading the whole AssetBundle again (most of a static
    projectile mesh's export from asset_references). Kept on the env (freed with it), rebuilt
    when files were loaded since."""
    signature = (len(env.cabs), len(env.files))
    cached = getattr(env, "_rr_prefab_index", None)
    if cached is None or cached[0] != signature:
        ab = next(o for o in env.objects if o.type.name == "AssetBundle").read_typetree()
        containers = {}
        for k, v in ab["m_Container"]:
            containers.setdefault(k, v["asset"]["m_PathID"])
        # (The objects only from a second export on: a single one scans as far as its object.)
        cached = env._rr_prefab_index = [signature, containers, {}]
    elif not cached[2]:
        by_id = cached[2]
        for o in env.objects:
            by_id.setdefault(o.path_id, o)
    return cached[1], cached[2]


def main(env=None):
    name = BUNDLE
    if MODE == "prefab" and env is None:
        # The bundle the container index names for the prefab, whatever the caller said: BTD6
        # updates move prefabs between bundles (58.0: DartMonkey.prefab to asset_library).
        import bundle_index
        name = bundle_index.bundle_stem(sys.argv[5], BUNDLE)
    bundle = (glob.glob(os.path.join(AA, name + "*.bundle")) or glob.glob(os.path.join(os.path.dirname(AA), "Half", name + "*.bundle")))[0]
    if env is None:
        env = UnityPy.load(bundle)
    _envs[os.path.basename(bundle)] = env
    os.makedirs(OUT, exist_ok=True)
    global PREFAB_ROOT_AT_ORIGIN
    PREFAB_ROOT_AT_ORIGIN = MODE == "prefab"
    POSED.clear()
    if MODE == "prefab":
        path = sys.argv[5]
        containers, objects = _prefab_index(env)
        pid = containers.get(path)
        if pid is not None:
            root = objects.get(pid)
            if root is None:
                root = next(o for o in env.objects if o.path_id == pid)
        else:
            # No container entry (asset_library_assets_all has none): the root GameObject named
            # like the prefab.
            stem = os.path.splitext(os.path.basename(path))[0]
            def is_root(o):
                if o.type.name != "GameObject":
                    return False
                g = o.read_typetree()
                if g["m_Name"] != stem:
                    return False
                tr = next(o.assets_file.objects[c["component"]["m_PathID"]] for c in g["m_Component"]
                          if o.assets_file.objects[c["component"]["m_PathID"]].type.name == "Transform")
                return not tr.read_typetree()["m_Father"]["m_PathID"]
            root = next(o for o in env.objects if is_root(o))
        af = root.assets_file
        g = root.read_typetree()
        root_tr = next(c["component"]["m_PathID"] for c in g["m_Component"]
                       if af.objects[c["component"]["m_PathID"]].type.name == "Transform")
        if SETTLE_ANIMATORS:
            POSED.update(settled_pose(af, root_tr))
        stack = [root_tr]
        while stack:
            t = af.objects[stack.pop()].read_typetree()
            go = af.objects[t["m_GameObject"]["m_PathID"]].read_typetree()
            for c in go["m_Component"]:
                o = af.objects.get(c["component"]["m_PathID"])
                if o is not None and o.type.name in ("MeshRenderer", "SkinnedMeshRenderer"):
                    add_renderer(o, None)
            stack.extend(ch["m_PathID"] for ch in t["m_Children"])
    else:
        # Optional 5th argument "cab:<CAB-name>": only that scene file of a multi-scene bundle.
        only = sys.argv[5][4:].lower() if len(sys.argv) > 5 and sys.argv[5].startswith("cab:") else None
        SOLD_ROOTS.clear()
        SOLD_ROOTS.update(sold_roots(env) | created_roots(env))
        EVENTS.clear()
        EVENTS.update(event_rules(env))
        for o in env.objects:
            if only and o.assets_file.name.lower() != only:
                continue
            if o.type.name in ("MeshRenderer", "SkinnedMeshRenderer"):
                # A scene's .sharedAssets holds NestedPrefab sources (helicopter rotors), not placed
                # anywhere: they would all sit at the world origin.
                if o.assets_file.name.endswith(".sharedAssets"):
                    continue
                try:
                    add_renderer(o)
                except Exception as e:
                    print("skip renderer", o.path_id, type(e).__name__, e)
    with open(os.path.join(OUT, "verts.bin"), "wb") as f:
        for x in verts:
            f.write(x.tobytes())
    with open(os.path.join(OUT, "idx.bin"), "wb") as f:
        for x in idxs:
            f.write(x.astype(np.uint32).tobytes())
    if vcolors:
        with open(os.path.join(OUT, "colors.bin"), "wb") as f:
            for x in vcolors:
                f.write(x.tobytes())
    elif os.path.exists(os.path.join(OUT, "colors.bin")):
        os.remove(os.path.join(OUT, "colors.bin"))
    if vnormals:
        with open(os.path.join(OUT, "normals.bin"), "wb") as f:
            for x in vnormals:
                f.write(x.tobytes())
    elif os.path.exists(os.path.join(OUT, "normals.bin")):
        os.remove(os.path.join(OUT, "normals.bin"))
    allv = np.concatenate(verts) if verts else np.zeros((0, 5))
    bbox = (allv[:, :3].min(0).tolist(), allv[:, :3].max(0).tolist()) if len(allv) else None
    json.dump(finite({"parts": parts, "bbox": bbox}), open(os.path.join(OUT, "meta.json"), "w"), indent=1)
    print(f"{len(parts)} parts, {len(allv)} verts, {sum(len(x) for x in idxs) // 3} tris, bbox {bbox}")
    for p in parts[:40]:
        print("  ", p["name"], p["material"], p["texture"], p["vcount"], "skinned" if p["skinned"] else "")


if __name__ == "__main__":
    main()

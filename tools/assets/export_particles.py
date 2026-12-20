"""Export Unity particle-system prefabs (Shuriken) for the renderer's particle player.

Usage: tools/.venv/Scripts/python.exe tools/assets/export_particles.py <game install> <out dir> <prefab path>...
       ... <out dir> scene:<map key>    every ambient particle effect placed in that map's scene:
       one effect per top-level particle object (map_<key>_<n>), and <out dir>/map_<key>.json
       listing them with their world positions.

Writes <out dir>/<prefab name>/effect.json and the particle textures (tex/<name>.png). Each
GameObject with a ParticleSystem becomes one "system": its transform relative to the prefab
root, and the modules the renderer simulates (src/particles.rs), in compact form:

  curve    {"m": minMaxState, "s": scalar, "lo": minScalar, "c": maxCurve keys, "c0": minCurve keys}
           keys = [[time, value, inSlope, outSlope], ...]; states: 0 const, 1 curve,
           2 random between two curves, 3 random between two constants.
  gradient {"m": minMaxState, "c": maxColor, "c0": minColor, "g": maxGradient, "g0": minGradient}
           gradients = {"c": [[t, r, g, b], ...], "a": [[t, a], ...], "fixed": bool}

Modules not simulated (noise, trails, collision, sub-emitters, lights...) are listed under
"unsupported" so stand-ins are visible. Proprietary data: local use only.
"""
import functools
import gc
import glob
import json
import math
import os
import re
import sys

import UnityPy

GAME, OUT, *PREFABS = sys.argv[1:]
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
# Some bundles ship only in the Half folder (asset_library_assets_all: map editor props, Adora's
# YellowSolarSpark); the game loads those from there.
AA_HALF = os.path.join(os.path.dirname(AA), "Half")


def bpath(b):
    """The installed file of bundle `b`: Full, else Half."""
    f = os.path.join(AA, b)
    return f if os.path.exists(f) or not os.path.exists(os.path.join(AA_HALF, b)) else os.path.join(AA_HALF, b)
ROOT = os.path.dirname(os.path.abspath(__file__))
INDEX = json.load(open(os.path.join(ROOT, "..", "..", "local_extracted", "all_container_paths.json")))
_CAB_PATH = os.path.join(ROOT, "..", "..", "local_extracted", "cab_index.json")
CABS = json.load(open(_CAB_PATH)) if os.path.exists(_CAB_PATH) else {}

SIMULATED = {"InitialModule", "CustomDataModule", "EmissionModule", "ShapeModule", "SizeModule", "ColorModule", "RotationModule",
             "VelocityModule", "ForceModule", "ClampVelocityModule", "UVModule", "SubModule", "NoiseModule",
             "SizeBySpeedModule", "RotationBySpeedModule", "ColorBySpeedModule", "TrailModule",
             # (ExternalForcesModule: moved only by ParticleSystemForceFields / WindZones, and the
             # scenes that use it place none: the same as ignoring it.)
             "ExternalForcesModule"}


def keys(c):
    return [[k["time"], k["value"], k["inSlope"], k["outSlope"]] for k in c.get("m_Curve", [])]


def curve(v):
    return {"m": v["minMaxState"], "s": v["scalar"], "lo": v.get("minScalar", 0.0), "c": keys(v["maxCurve"]),
            "c0": keys(v["minCurve"])}


def grad(g):
    nc, na = g.get("m_NumColorKeys", 2), g.get("m_NumAlphaKeys", 2)
    cols = [[g[f"ctime{i}"] / 65535, g[f"key{i}"]["r"], g[f"key{i}"]["g"], g[f"key{i}"]["b"]] for i in range(nc)]
    alph = [[g[f"atime{i}"] / 65535, g[f"key{i}"]["a"]] for i in range(na)]
    return {"c": cols, "a": alph, "fixed": g.get("m_Mode", 0) == 1}


def color(v):
    rgba = lambda c: [c["r"], c["g"], c["b"], c["a"]]
    return {"m": v["minMaxState"], "c": rgba(v["maxColor"]), "c0": rgba(v["minColor"]),
            "g": grad(v["maxGradient"]), "g0": grad(v["minGradient"])}


def vec(v):
    return [v["x"], v["y"], v["z"]]


def finite(o):
    """JSON-safe copy: infinities become +-3e38 and NaN 0 (strict JSON readers reject them)."""
    if isinstance(o, float):
        return 0.0 if o != o else (3e38 if o == float("inf") else (-3e38 if o == float("-inf") else o))
    if isinstance(o, dict):
        return {k: finite(v) for k, v in o.items()}
    if isinstance(o, (list, tuple)):
        return [finite(v) for v in o]
    return o


def write_effect_json(value, path):
    """effect.json without indentation: the effects folder is compacted (compact_json.py, whitespace
    only) before setup ends, so the result is the same, and only an unindented dump uses json's C
    encoder (the sampled curves made the indented one most of a tower's export). finite() only
    when a value needs it."""
    try:
        text = _dumps_with_shared_samples(value)
    except ValueError:
        text = json.dumps(finite(value))
    with open(path, "w") as f:
        f.write(text)


_SAMPLES_JSON = {}  # id(sample list) -> (that list, its JSON): kept alive, so ids aren't reused
_SAMPLE_MARK = re.compile(r'"\\u0000rrbtd6-samples-(\d+)\\u0000"')


def _dumps_with_shared_samples(value):
    """json.dumps(value, allow_nan=False), each Animator track's samples (lists _clip_samples shares
    across effects) encoded once per process and spliced in: the same text, as a list's JSON is the
    same on its own as inside a larger dump (no indentation)."""
    texts = []

    def shared(tracks):
        out = []
        for t in tracks:
            lst = t.get("samples") if isinstance(t, dict) else None
            if not isinstance(lst, list):
                out.append(t)
                continue
            memo = _SAMPLES_JSON.get(id(lst))
            if memo is None or memo[0] is not lst:
                memo = _SAMPLES_JSON[id(lst)] = (lst, json.dumps(lst, allow_nan=False))
            texts.append(memo[1])
            out.append(dict(t, samples=f"\x00rrbtd6-samples-{len(texts) - 1}\x00"))
        return out

    nodes = value.get("nodes") if isinstance(value, dict) else None
    if not isinstance(nodes, list) or not any(isinstance(n, dict) and isinstance(n.get("clip"), dict) for n in nodes):
        return json.dumps(value, allow_nan=False)
    copy = []
    for n in nodes:
        clip = n.get("clip") if isinstance(n, dict) else None
        if isinstance(clip, dict):
            clip = dict(clip)
            if isinstance(clip.get("tracks"), list):
                clip["tracks"] = shared(clip["tracks"])
            if isinstance(clip.get("states"), list):
                clip["states"] = [dict(s, tracks=shared(s["tracks"])) if isinstance(s, dict) and isinstance(s.get("tracks"), list) else s
                                  for s in clip["states"]]
            n = dict(n, clip=clip)
        copy.append(n)
    text = json.dumps(dict(value, nodes=copy), allow_nan=False)
    return _SAMPLE_MARK.sub(lambda m: texts[int(m.group(1))], text)


def quat(q):
    return [q["x"], q["y"], q["z"], q["w"]]


def system(ps, out_tex, env):
    t = ps.read_typetree()
    s = {"duration": t["lengthInSec"], "looping": bool(t["looping"]), "prewarm": bool(t["prewarm"]),
         "delay": curve(t["startDelay"]), "speed": t.get("simulationSpeed", 1.0),
         "space": t.get("moveWithTransform", 0), "scaling": t.get("scalingMode", 1)}
    im = t["InitialModule"]
    s["init"] = {"lifetime": curve(im["startLifetime"]), "speed": curve(im["startSpeed"]),
                 "color": color(im["startColor"]), "size": curve(im["startSize"]),
                 "size3d": bool(im.get("size3D")), "size_y": curve(im["startSizeY"]), "size_z": curve(im["startSizeZ"]),
                 "rotation": curve(im["startRotation"]), "rotation3d": bool(im.get("rotation3D")),
                 "rotation_x": curve(im["startRotationX"]), "rotation_y": curve(im["startRotationY"]),
                 "flip": im.get("randomizeRotationDirection", 0.0),
                 "gravity": curve(im["gravityModifier"]) if isinstance(im.get("gravityModifier"), dict) else
                 {"m": 0, "s": im.get("gravityModifier", 0.0), "lo": 0, "c": [], "c0": []},
                 "max": im.get("maxNumParticles", 1000)}
    em = t["EmissionModule"]
    if em["enabled"]:
        s["emission"] = {"rate": curve(em["rateOverTime"]), "rate_dist": curve(em["rateOverDistance"]),
                         "bursts": [{"time": b["time"], "count": curve(b["countCurve"]) if "countCurve" in b else
                                     {"m": 3, "s": b["maxCount"], "lo": b["minCount"], "c": [], "c0": []},
                                     "cycles": b.get("cycleCount", 1), "interval": b.get("repeatInterval", 0.01),
                                     "probability": b.get("probability", 1.0)} for b in em.get("m_Bursts", [])]}
    sh = t["ShapeModule"]
    if sh["enabled"]:
        s["shape"] = {"type": sh["type"], "angle": sh.get("angle", 0.0), "length": sh.get("length", 5.0),
                      "radius": sh["radius"]["value"] if isinstance(sh.get("radius"), dict) else sh.get("radius", 1.0),
                      "thickness": sh.get("radiusThickness", 1.0),
                      "arc": sh["arc"]["value"] if isinstance(sh.get("arc"), dict) else 360.0,
                      "box": vec(sh.get("m_Scale", {"x": 1, "y": 1, "z": 1})),
                      "pos": vec(sh.get("m_Position", {"x": 0, "y": 0, "z": 0})),
                      "rot": vec(sh.get("m_Rotation", {"x": 0, "y": 0, "z": 0})),
                      "random_dir": sh.get("randomDirectionAmount", 0.0),
                      "spherize": sh.get("sphericalDirectionAmount", 0.0)}
        if sh["type"] == 17:
            s["shape"]["donut"] = sh["donutRadius"]
    for name, key in (("SizeModule", "size"), ("RotationModule", "rotation")):
        m = t[name]
        if m["enabled"]:
            s[key] = {"x": curve(m.get("x", m.get("curve"))), "y": curve(m["y"]) if "y" in m else None,
                      "z": curve(m["z"] if "z" in m else m["curve"]), "separate": bool(m.get("separateAxes"))}
    if t["ColorModule"]["enabled"]:
        s["color"] = color(t["ColorModule"]["gradient"])
    for name, key in (("VelocityModule", "velocity"), ("ForceModule", "force")):
        m = t[name]
        if m["enabled"]:
            s[key] = {"x": curve(m["x"]), "y": curve(m["y"]), "z": curve(m["z"]), "world": bool(m.get("inWorldSpace")),
                      "orbital": [curve(m[k]) for k in ("orbitalX", "orbitalY", "orbitalZ")] if "orbitalX" in m else None,
                      "radial": curve(m["radial"]) if "radial" in m else None,
                      "speed_mod": curve(m["speedModifier"]) if "speedModifier" in m else None,
                      "offset": [curve(m[k]) for k in ("orbitalOffsetX", "orbitalOffsetY", "orbitalOffsetZ")] if "orbitalOffsetX" in m else None}
    cv = t["ClampVelocityModule"]
    if cv["enabled"]:
        s["limit"] = {"speed": curve(cv["magnitude"]), "dampen": cv.get("dampen", 1.0), "drag": curve(cv["drag"]) if "drag" in cv else None}
    # TrailModule (particle mode): a ribbon behind each particle (ratio of them), its points
    # lasting lifetime x the particle's lifetime, minVertexDistance apart, widthOverTrail /
    # colorOverTrail along it, colorOverLifetime over the particle's life; the renderer's second
    # material draws it (renderer `trail`).
    tm = t.get("TrailModule", {})
    if tm.get("enabled"):
        s["trail"] = {"mode": tm.get("mode", 0), "ratio": tm.get("ratio", 1.0), "lifetime": curve(tm["lifetime"]) if "lifetime" in tm else None,
                      "min_dist": tm.get("minVertexDistance", 0.2), "world": bool(tm.get("worldSpace")),
                      "size_width": bool(tm.get("sizeAffectsWidth", True)), "size_life": bool(tm.get("sizeAffectsLifetime")),
                      "inherit_color": bool(tm.get("inheritParticleColor", True)),
                      "color_life": color(tm["colorOverLifetime"]) if "colorOverLifetime" in tm else None,
                      "width": curve(tm["widthOverTrail"]) if "widthOverTrail" in tm else None,
                      "color_trail": color(tm["colorOverTrail"]) if "colorOverTrail" in tm else None,
                      "texture_mode": tm.get("textureMode", 0)}
    # Size / Rotation / Color by Speed: the curve (gradient) at the particle's speed placed in
    # `range` (min, max), clamped.
    for name, key in (("SizeBySpeedModule", "size_speed"), ("RotationBySpeedModule", "rot_speed")):
        m = t.get(name, {})
        if m.get("enabled"):
            rg = m.get("range", {"x": 0.0, "y": 1.0})
            s[key] = {"x": curve(m.get("x", m.get("curve"))), "y": curve(m["y"]) if "y" in m else None,
                      "z": curve(m["z"] if "z" in m else m.get("curve", m.get("x"))), "separate": bool(m.get("separateAxes")),
                      "range": [rg.get("x", 0.0), rg.get("y", 1.0)]}
    cs = t.get("ColorBySpeedModule", {})
    if cs.get("enabled"):
        rg = cs.get("range", {"x": 0.0, "y": 1.0})
        s["color_speed"] = {"color": color(cs["gradient"]), "range": [rg.get("x", 0.0), rg.get("y", 1.0)]}
    # NoiseModule: turbulence on the particles' positions (strength per axis, frequency, damping
    # (strength / frequency), octaves, scrollSpeed, positionAmount). particles.rs samples smoothed
    # value noise for it (STAND-IN for Unity's curl noise of the same parameters).
    nm = t.get("NoiseModule", {})
    if nm.get("enabled"):
        st = nm.get("strength", nm.get("strengthX"))
        s["noise"] = {"strength": [curve(st), curve(nm.get("strengthY", st)), curve(nm.get("strengthZ", st))],
                      "separate": bool(nm.get("separateAxes")), "frequency": nm.get("frequency", 0.5),
                      "damping": bool(nm.get("damping", True)), "octaves": int(nm.get("octaves", 1) or 1),
                      "oct_mult": nm.get("octaveMultiplier", 0.5), "oct_scale": nm.get("octaveScale", 2.0),
                      "scroll": curve(nm["scrollSpeed"]) if "scrollSpeed" in nm else None,
                      "amount": curve(nm["positionAmount"]) if "positionAmount" in nm else None}
    uv = t["UVModule"]
    if uv["enabled"]:
        s["sheet"] = {"x": uv["tilesX"], "y": uv["tilesY"], "frame": curve(uv["frameOverTime"]),
                      "start": curve(uv["startFrame"]), "cycles": uv.get("cycles", 1.0), "row_mode": uv.get("rowMode", 0),
                      "anim": uv.get("animationType", 0), "row": uv.get("rowIndex", 0)}
    # CustomDataModule: per-particle data for the shader (Custom1 / Custom2 vertex streams), as
    # [mode (0 off, 1 vector, 2 colour), [x, y, z, w] curves over the particle's life].
    cd = t.get("CustomDataModule", {})
    if cd.get("enabled"):
        s["custom"] = [[cd.get(f"mode{i}", 0), [curve(cd[f"vector{i}_{k}"]) for k in range(4)]] for i in (0, 1)]
    # SubModule: sub-emitters (the ParticleSystem's path id, resolved to a node by export_root),
    # type 0 Birth / 1 Collision / 2 Death / 3 Trigger / 4 Manual, the inherited properties
    # (1 colour, 2 size, 4 rotation, 8 lifetime, 16 duration) and the emit probability.
    sm = t.get("SubModule", {})
    if sm.get("enabled"):
        s["sub"] = [{"emitter": e["emitter"]["m_PathID"], "type": e.get("type", 0), "props": e.get("properties", 0),
                     "prob": e.get("emitProbability", 1.0)} for e in sm.get("subEmitters", []) if e.get("emitter", {}).get("m_PathID")]
    s["unsupported"] = sorted(k for k, v in t.items() if k.endswith("Module") and isinstance(v, dict)
                              and v.get("enabled") and k not in SIMULATED)
    return s


# Particle materials drawn with the game's own shader translated to GLSL (dxbc_glsl.py, fx.rs):
# shader-graph effects with no plain texture to stand in for them (the Wizard's fire: Fireball,
# Wall of Fire, Dragon's Breath, the Phoenix's fireballs).
TRANSLATED = {"Shader Graphs/Molotov"}
SHADERS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "local_extracted", "shaders")


# A caller's lookup of a PPtr into a bundle not loaded here (export_home_event_fx.py: the home
# scene's FireworksFX bursts take their GlowerStar material from another bundle), or None.
EXTERNAL_RESOLVE = None


def _pptr(af, pp):
    """The object a PPtr names, in `af` or in a loaded external file."""
    if not pp or not pp.get("m_PathID"):
        return None
    if pp["m_FileID"] == 0:
        return af.objects.get(pp["m_PathID"])
    ext = af.externals[pp["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
    for sf in _files_named(af.environment, ext, loose=True):
        o = sf.objects.get(pp["m_PathID"])
        if o is not None:
            return o
    return None


_named_files = {}


def _files_named(env, name, loose=False):
    """The environment's serialized files called `name` (lowercase), in its own order (loose: also
    files loaded on their own, by base name, as the material lookup reads them; every lookup of an
    external file is loose: a big bundle loads from its cached CAB files, which are such files, and
    since 58.0 a material in asset_references takes its texture from asset_library's). Scanning every
    loaded file per lookup took 2/3 of a map's effects job (scene:encrypted: 89M lower() calls);
    the index is rebuilt only when more files have been loaded. A serialized file loaded on its
    own lists its objects as its files (UnityPy's SerializedFile.files), and an ObjectReader
    answers hasattr(..., "objects"): they'd be indexed under their path ids, the numbers no file
    name is; they're left out (733k of them in an effects job's asset_references, scanned at
    every rebuild), and a name made of digits is looked up the full way."""
    from UnityPy.files import ObjectReader
    signature = tuple((id(f), len(getattr(f, "files", None) or ())) for f in env.files.values())
    cached = _named_files.get((id(env), loose))
    if cached is None or cached[0] is not env or cached[1] != signature:
        index = {}
        for key, f in env.files.items():
            if loose and hasattr(f, "objects"):
                subs = {os.path.basename(str(key)): f}
            elif loose:
                subs = getattr(f, "files", None) or {}
            else:
                subs = getattr(f, "files", {})
            if subs and isinstance(next(iter(subs.values())), ObjectReader) and all(isinstance(sf, ObjectReader) for sf in subs.values()):
                continue  # (a SerializedFile's objects, keyed by path id)
            for k, sf in subs.items():
                if hasattr(sf, "objects"):
                    index.setdefault(str(k).lower(), []).append(sf)
        cached = _named_files[(id(env), loose)] = (env, signature, index)
    if name.lstrip("-").isdigit():
        found = []
        for key, f in env.files.items():
            subs = {os.path.basename(str(key)): f} if loose and hasattr(f, "objects") else (getattr(f, "files", None) or {})
            found += [sf for k, sf in subs.items() if hasattr(sf, "objects") and str(k).lower() == name]
        return found
    return cached[2].get(name, ())


def uvzw_variant(file):
    """<shader>_uvzw.json: the vertex shader with TEXCOORD0.zw taken from normal.xy (where
    particles.rs puts the custom vertex streams) and its own normal input zeroed."""
    var = file[:-len(".json")] + "_uvzw.json"
    src, dst = os.path.join(SHADERS, file), os.path.join(SHADERS, var)
    if os.path.exists(src) and not os.path.exists(dst):
        r = json.load(open(src))
        vs = r["vs"]
        vs = vs.replace("vec4(texcoord.x, 1.0 - texcoord.y, 0.0, 0.0)", "vec4(texcoord.x, 1.0 - texcoord.y, normal.x, normal.y)")
        vs = vs.replace("vec4(normal.x, normal.y, -normal.z, 0.0)", "vec4(0.0, 0.0, 1.0, 0.0)")
        r["vs"] = vs
        json.dump(r, open(dst, "w"), indent=1)
    return var


def translated(mo, m, name, out_tex):
    """{shader_file, props} for a material whose shader is in TRANSLATED (its GLSL written to
    local_extracted/shaders, its textures to out_tex), else {}."""
    if name not in TRANSLATED:
        return {}
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import dxbc_glsl
    file = name.replace("/", "_").replace(" ", "_") + ".json"
    path = os.path.join(SHADERS, file)
    if not os.path.exists(path):
        so = _pptr(mo.assets_file, m["m_Shader"])
        if so is None:
            return {}
        try:
            r = dxbc_glsl.translate(so)
        except Exception as e:
            print("shader translation failed", name, type(e).__name__, e, flush=True)
            return {}
        os.makedirs(SHADERS, exist_ok=True)
        json.dump(r, open(path, "w"), indent=1)
    props = m["m_SavedProperties"]
    texs = {}
    for k, v in props.get("m_TexEnvs", []):
        to = _pptr(mo.assets_file, v["m_Texture"])
        if to is None:
            continue
        tx = to.read()
        fn = f"{tx.m_Name}.png"
        fp = os.path.join(out_tex, fn)
        if not os.path.exists(fp):
            os.makedirs(out_tex, exist_ok=True)
            tx.image.save(fp)
        ts = to.read_typetree().get("m_TextureSettings", {})
        texs[k] = {"file": "tex/" + fn, "wrap": [ts.get("m_WrapU", 0), ts.get("m_WrapV", 0)],
                   "scale": [v["m_Scale"]["x"], v["m_Scale"]["y"]], "offset": [v["m_Offset"]["x"], v["m_Offset"]["y"]]}
    return {"shader_file": file, "shader_file_uvzw": uvzw_variant(file), "queue": m.get("m_CustomRenderQueue", -1),
            "props": {"floats": dict(props.get("m_Floats", [])),
                      "colors": {k: [c["r"], c["g"], c["b"], c["a"]] for k, c in props.get("m_Colors", [])},
                      "textures": texs}}


# ParticleSystemVertexStream values that land in TEXCOORD0.zw after UV, by component.
STREAM_COMPONENTS = {21: ["age"], 31: ["c1x"], 32: ["c1x", "c1y"], 33: ["c1x", "c1y", "c1z"], 34: ["c1x", "c1y", "c1z", "c1w"],
                     35: ["c2x"], 36: ["c2x", "c2y"], 37: ["c2x", "c2y", "c2z"], 38: ["c2x", "c2y", "c2z", "c2w"]}
# Streams that go to their own semantic (Position, Normal, Tangent, Color), not TEXCOORD.
OWN_SEMANTIC = {0, 1, 2, 3}


def uv_extra(streams):
    """The two components after UV in TEXCOORD0 ("c1x", "age"...; "0" for an unsupported one)."""
    if 4 not in streams:
        return []
    out = []
    for st in streams[streams.index(4) + 1:]:
        if st in OWN_SEMANTIC:
            continue
        out += STREAM_COMPONENTS.get(st, ["0"])
        if len(out) >= 2:
            break
    return out[:2]


def _flat(a, n):
    if not a:
        return []
    if isinstance(a[0], (list, tuple)):
        return [list(x)[:n] for x in a]
    return [list(x) for x in zip(*[iter(a)] * n)]



def renderer(r, out_tex):
    t = r.read_typetree()
    out = {"mode": t.get("m_RenderMode", 0), "length": t.get("m_LengthScale", 2.0), "vel_scale": t.get("m_VelocityScale", 0.0),
           "max_size": t.get("m_MaxParticleSize", 0.5), "min_size": t.get("m_MinParticleSize", 0.0),
           "pivot": vec(t.get("m_Pivot", {"x": 0, "y": 0, "z": 0})), "fudge": t.get("m_SortingFudge", 0.0),
           "align": t.get("m_RenderAlignment", 0), "enabled": bool(t.get("m_Enabled", 1)),
           # Renderer.sortingOrder: transparent renderers draw in this order (then by distance).
           "order": t.get("m_SortingOrder", 0)}
    # Custom vertex streams (ParticleSystemVertexStream): what follows UV in TEXCOORD0.zw.
    if t.get("m_UseCustomVertexStreams"):
        out["uv_extra"] = uv_extra(t.get("m_VertexStreams", []))
    # Mesh particles (mode 4): the mesh's name (the effects here use Unity's Quad).
    meshes = [m for m in t.get("m_Meshes", [t.get("m_Mesh")]) if m and m.get("m_PathID")]
    if meshes:
        try:
            mo = r.assets_file.objects.get(meshes[0]["m_PathID"]) if meshes[0]["m_FileID"] == 0 else None
            if mo is None:
                # In another bundle (load_bundle loads it): look it up as materials are below.
                ext = r.assets_file.externals[meshes[0]["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
                for sf in _files_named(r.assets_file.environment, ext, loose=True):
                    mo = sf.objects.get(meshes[0]["m_PathID"]) or mo
            if mo is not None:
                mesh = mo.read()
                out["mesh"] = mesh.m_Name
                # Its geometry (pmesh_<name>.json beside effect.json: x y z u v, indices): each
                # particle draws this mesh, not a quad (Wall of Fire's flames: a curved sheet).
                if out["mode"] == 4:
                    from UnityPy.helpers.MeshHelper import MeshHandler
                    h = MeshHandler(mesh)
                    h.process()
                    v = _flat(h.m_Vertices, 3)
                    uv = _flat(h.m_UV0, 2) or [[0.0, 0.0]] * len(v)
                    subs = h.get_triangles()
                    tris = []
                    for tri in (subs[0] if subs else []):
                        tris.extend(tri if isinstance(tri, (list, tuple)) else [tri])
                    fn = f"pmesh_{mesh.m_Name}.json"
                    out_dir = os.path.dirname(out_tex)
                    os.makedirs(out_dir, exist_ok=True)
                    json.dump({"v": [a + b for a, b in zip(v, uv)], "i": [int(i) for i in tris]}, open(os.path.join(out_dir, fn), "w"))
                    out["mesh_file"] = fn
            else:
                # Unity's built-in meshes ("unity default resources", not in any bundle).
                ext = r.assets_file.externals[meshes[0]["m_FileID"] - 1].path.replace("\\", "/").rsplit("/", 1)[-1].lower()
                builtin = {10202: "Cube", 10206: "Cylinder", 10207: "Sphere", 10208: "Capsule", 10209: "Plane", 10210: "Quad"}
                out["mesh"] = builtin.get(meshes[0]["m_PathID"], "external") if ext == "unity default resources" else "external"
        except Exception as e:
            print("  particle mesh not exported:", type(e).__name__, e, flush=True)
            out["mesh"] = "?"
    # The trail material (m_Materials[1], TrailModule's ribbons): its texture, blend and tint.
    allm = t.get("m_Materials", [])
    if len(allm) > 1 and allm[1].get("m_PathID"):
        try:
            tr = trail_material(r, allm[1], out_tex)
            if tr:
                out["trail"] = tr
        except Exception as e:
            print("  trail material not exported:", type(e).__name__, e, flush=True)
    mats = [m for m in t.get("m_Materials", []) if m["m_PathID"]]
    if not mats:
        return out
    mo = r.assets_file.objects.get(mats[0]["m_PathID"]) if mats[0]["m_FileID"] == 0 else None
    if mo is None:
        ext = r.assets_file.externals[mats[0]["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
        # (A bundle's serialized files, or a loose one: unity default resources.) The last match.
        for sf in _files_named(r.assets_file.environment, ext, loose=True):
            mo = sf.objects.get(mats[0]["m_PathID"])
    if mo is None and EXTERNAL_RESOLVE is not None:
        mo = EXTERNAL_RESOLVE(r.assets_file, mats[0])
    if mo is None:
        return out
    m = mo.read_typetree()
    props = m["m_SavedProperties"]
    floats = dict(props.get("m_Floats", []))
    cols = dict(props.get("m_Colors", []))
    out["material"] = m["m_Name"]
    so = None
    try:
        sh = m["m_Shader"]
        so = mo.assets_file.objects.get(sh["m_PathID"]) if sh["m_FileID"] == 0 else None
        if so is None:
            so = _pptr(mo.assets_file, sh)
        out["shader"] = so.read().m_ParsedForm.m_Name if so else None
    except Exception:
        out["shader"] = None
    out.update(translated(mo, m, out.get("shader"), out_tex))
    # Blend: the material's _SrcBlend/_DstBlend (UnityEngine.Rendering.BlendMode: 1 One, 5 SrcAlpha,
    # 10 OneMinusSrcAlpha), else the legacy shader name.
    src, dst = floats.get("_SrcBlend"), floats.get("_DstBlend")
    sg = (out.get("shader") or "").startswith("Shader Graphs/") and so is not None and shader_blend(so)
    if sg:
        out["blend"] = sg
    elif src is not None and dst is not None:
        out["blend"] = "add" if dst == 1 else ("premul" if src == 1 and dst == 10 else "alpha")
    else:
        n = (out.get("shader") or "").lower()
        # The shader's own pass blend (Shader Graphs: ParticleGlow is One One), else the legacy
        # name ("Particles/Alpha Blended Premultiply": Blend One OneMinusSrcAlpha).
        out["blend"] = (shader_blend(so) if so is not None else None) or ("add" if "add" in n else ("premul" if "premultipl" in n else "alpha"))
    # URP Particles/Unlit: _BaseColor (materials keep a stale legacy _TintColor). Legacy particle
    # shaders: 2 x _TintColor.
    urp = (out.get("shader") or "").startswith("Universal Render Pipeline") or "_BaseColor" in cols
    tint = cols.get("_BaseColor") if urp else (cols.get("_TintColor") or cols.get("_Color"))
    out["tint_x2"] = not urp and "_TintColor" in cols
    # URP Particles/Unlit colour mode (0 multiply, 1 additive, ...) with the particle colour.
    if urp:
        out["color_mode"] = int(floats.get("_ColorMode", 0))
    if tint:
        out["tint"] = [tint["r"], tint["g"], tint["b"], tint["a"]]
    for k, v in props.get("m_TexEnvs", []):
        if k in ("_MainTex", "_BaseMap", "_Texture") and v["m_Texture"]["m_PathID"]:
            tex_pp = v["m_Texture"]
            to = mo.assets_file.objects.get(tex_pp["m_PathID"]) if tex_pp["m_FileID"] == 0 else None
            if to is None:
                ext = mo.assets_file.externals[tex_pp["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
                for sf in _files_named(mo.assets_file.environment, ext, loose=True):
                    to = sf.objects.get(tex_pp["m_PathID"])
            if to is not None:
                tx = to.read()
                name = f"{tx.m_Name}.png"
                p = os.path.join(out_tex, name)
                if not os.path.exists(p):
                    os.makedirs(out_tex, exist_ok=True)
                    tx.image.save(p)
                out["texture"] = "tex/" + name
                out["uv_scale"] = [v["m_Scale"]["x"], v["m_Scale"]["y"]]
                out["uv_offset"] = [v["m_Offset"]["x"], v["m_Offset"]["y"]]
            break
    return out


def shader_blend(so):
    """A shader's first pass's blend (its parsed form's rtBlend0 src / dst: 1 One, 5 SrcAlpha,
    10 OneMinusSrcAlpha) as "add" / "premul" / "alpha", or None when it can't be read. Shader
    Graphs keep it there with no _SrcBlend / _DstBlend on the material (ParticleGlow: One One)."""
    try:
        pf = so.read().m_ParsedForm
        for ss in pf.m_SubShaders:
            for ps in ss.m_Passes:
                st = ps.m_State
                rb = st.rtBlend[0] if isinstance(getattr(st, "rtBlend", None), list) else getattr(st, "rtBlend0", None)
                if rb is None:
                    continue
                val = lambda x: getattr(x, "val", x)
                src, dst = val(rb.srcBlend), val(rb.destBlend)
                return "add" if dst == 1 else ("premul" if src == 1 and dst == 10 else "alpha")
    except Exception:
        return None
    return None


def trail_material(r, pp, out_tex):
    """A renderer's material `pp` (the trail's): {texture, blend, tint} (as `renderer` reads the main one)."""
    mo = r.assets_file.objects.get(pp["m_PathID"]) if pp["m_FileID"] == 0 else None
    if mo is None:
        ext = r.assets_file.externals[pp["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
        for sf in _files_named(r.assets_file.environment, ext, loose=True):
            mo = sf.objects.get(pp["m_PathID"]) or mo
    if mo is None:
        return None
    m = mo.read_typetree()
    props = m["m_SavedProperties"]
    floats = dict(props.get("m_Floats", []))
    cols = dict(props.get("m_Colors", []))
    out = {"material": m["m_Name"]}
    shader = None
    so = None
    try:
        sh = m["m_Shader"]
        so = mo.assets_file.objects.get(sh["m_PathID"]) if sh["m_FileID"] == 0 else None
        if so is None:
            so = _pptr(mo.assets_file, sh)
        shader = so.read().m_ParsedForm.m_Name if so else None
    except Exception:
        shader = None
    out["shader"] = shader
    src, dst = floats.get("_SrcBlend"), floats.get("_DstBlend")
    # (A Shader Graph ignores the material's stale _SrcBlend / _DstBlend: its own pass blend.)
    sg = (shader or "").startswith("Shader Graphs/") and so is not None and shader_blend(so)
    if sg:
        out["blend"] = sg
    elif src is not None and dst is not None:
        out["blend"] = "add" if dst == 1 else ("premul" if src == 1 and dst == 10 else "alpha")
    else:
        # (As the main material: the shader's own pass blend, else the legacy shader's name.)
        n = (shader or "").lower()
        out["blend"] = (shader_blend(so) if so is not None else None) or ("add" if "add" in n else ("premul" if "premultipl" in n else "alpha"))
    urp = "_BaseColor" in cols
    tint = cols.get("_BaseColor") if urp else (cols.get("_TintColor") or cols.get("_Color"))
    if tint:
        k = 1.0 if urp or "_TintColor" not in cols else 2.0
        out["tint"] = [tint["r"] * k, tint["g"] * k, tint["b"] * k, tint["a"] * k]
    for key, v in props.get("m_TexEnvs", []):
        if key in ("_MainTex", "_BaseMap", "_Texture") and v["m_Texture"]["m_PathID"]:
            tex_pp = v["m_Texture"]
            to = mo.assets_file.objects.get(tex_pp["m_PathID"]) if tex_pp["m_FileID"] == 0 else None
            if to is None:
                ext = mo.assets_file.externals[tex_pp["m_FileID"] - 1].path.lower().rsplit("/", 1)[-1]
                for sf in _files_named(mo.assets_file.environment, ext, loose=True):
                    to = sf.objects.get(tex_pp["m_PathID"])
            if to is not None:
                tx = to.read()
                name = f"{tx.m_Name}.png"
                p = os.path.join(out_tex, name)
                if not os.path.exists(p):
                    os.makedirs(out_tex, exist_ok=True)
                    tx.image.save(p)
                out["texture"] = "tex/" + name
            break
    return out


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]


def qrot(q, v):
    x, y, z, w = q
    tx, ty, tz = 2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])
    return [v[0] + w * tx + (y * tz - z * ty), v[1] + w * ty + (z * tx - x * tz), v[2] + w * tz + (x * ty - y * tx)]


# Unity's built-in meshes (Cube, Plane, Quad... in "unity default resources"): the install's own,
# else RRBTD6_DEFAULT_RESOURCES, else a Steam install's (this Epic install ships none; its
# bundles are Unity 6000.3.23, the Steam file 6000.3.19: the same built-in meshes).
DEFAULT_RESOURCES = next((f for f in (os.path.join(GAME, "BloonsTD6_Data", "Resources", "unity default resources"),
                                      os.environ.get("RRBTD6_DEFAULT_RESOURCES", ""),
                                      os.path.join(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)"), "Steam", "steamapps",
                                                   "common", "BloonsTD6", "BloonsTD6_Data", "Resources", "unity default resources"))
                          if f and os.path.exists(f)), None)


_DEFAULT_ENV = {}


def builtin_object(path_id):
    """An object of "unity default resources" (a built-in mesh), from its own env: loaded into a
    bundle's env it replaces that env's container table."""
    if not DEFAULT_RESOURCES:
        return None
    if "f" not in _DEFAULT_ENV:
        _DEFAULT_ENV["f"] = next(iter(UnityPy.load(DEFAULT_RESOURCES).files.values()))
    o = _DEFAULT_ENV["f"].objects.get(path_id)
    return o.read() if o is not None else None


def load_bundle(path):
    """UnityPy env of bundle `path` with the monoscripts and the bundles its externals live in
    (materials, textures and shaders shared across bundles: unitybuiltinassets, ...), else their
    PPtrs read as missing (an effect with no material, texture or shader). cab_index.py maps the
    CAB names to bundle files."""
    # Loaded once, its dependencies added to the same env: a separate probe load kept a second
    # copy of the bundle alive (asset_references_assets_all, ~900 MB, then ran out of memory).
    name = os.path.basename(path)
    mono = glob.glob(os.path.join(AA, "*_monoscripts_*.bundle"))
    # Too big to decompress here (asset_references_assets_all): its decompressed files in
    # local_extracted/_bundle_cache/<name>-*/ when there (as export_model.load_bundle). UnityPy
    # reports a failed decompression as a parse error and loads nothing, so the cache comes first.
    cache = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "local_extracted", "_bundle_cache")
    dirs = [d for d in sorted(glob.glob(os.path.join(cache, glob.escape(name) + "-*"))) if os.path.exists(os.path.join(d, ".complete"))]
    if dirs:
        env = UnityPy.load(*[os.path.join(dirs[0], f) for f in sorted(os.listdir(dirs[0])) if f.startswith("CAB-")], *mono)
    else:
        env = UnityPy.load(path, *mono)
    # The dependencies' own dependencies too: 58.0 split the shared assets, so a generated tower
    # prefab's clip in asset_library can point into asset_references (Geraldo's, Gwendolin's LOD_1).
    loaded, scanned = {name}, set()
    while True:
        deps = set()
        for f in list(env.files.values()):
            for af in [f, *getattr(f, "files", {}).values()]:
                if id(af) in scanned:
                    continue
                scanned.add(id(af))
                for ext in getattr(af, "externals", []) or []:
                    cab = os.path.basename(ext.path).lower()
                    if cab in CABS and CABS[cab] not in loaded and bpath(CABS[cab]) not in mono:
                        deps.add(CABS[cab])
        if not deps:
            return env
        for d in sorted(deps):
            loaded.add(d)
            # (A dependency too big to decompress loads from its cache, as above.)
            dd = [x for x in sorted(glob.glob(os.path.join(cache, glob.escape(d) + "-*"))) if os.path.exists(os.path.join(x, ".complete"))]
            if dd:
                for f in sorted(os.listdir(dd[0])):
                    if f.startswith("CAB-"):
                        env.load_file(os.path.join(dd[0], f))
            else:
                env.load_file(bpath(d))


def container(env):
    """env.container, built once per set of loaded files (UnityPy rebuilds the whole index on
    every access), with its keys lowercased in order. Without env.container's preload-table pass
    (Environment._build_container_index): that only records each preloaded object's container
    path (ObjectReader.container, which nothing here reads), dereferencing every entry of
    asset_references' table (about 3.5 s of every load)."""
    cached = getattr(env, "_rr_container", None)
    if cached is None or cached[0] != len(env.cabs):
        from UnityPy.files import SerializedFile
        from UnityPy.helpers.ContainerHelper import ContainerHelper
        entries = []
        for f in env.cabs.values():
            if isinstance(f, SerializedFile) and not f.is_dependency:
                entries.extend(f.container.container)
        table = ContainerHelper(entries)
        cached = (len(env.cabs), table, [(k.lower(), v) for k, v in table.items()])
        env._rr_container = cached
    return cached[1], cached[2]


def find_prefab(env, prefab):
    """The container entry `prefab`, else the one with its file name (a game update moved the
    prefab within its bundle, as Adora's YellowSolarSpark), else None."""
    table, lowered = container(env)
    if prefab in table:
        return table[prefab]
    base = "/" + os.path.basename(prefab).lower()
    hit = next((v for k, v in lowered if k.endswith(base)), None)
    if hit is not None:
        return hit
    # Bundles without a container table (asset_library_assets_all): a root GameObject of that name.
    stem = os.path.splitext(os.path.basename(prefab))[0]
    for o in env.objects:
        if o.type.name == "GameObject" and o.assets_file is not None:
            go = o.read()
            if go.m_Name == stem:
                tr = next((c.read() for c in (x if hasattr(x, "read") else x.component for x in go.m_Components)
                           if c.type.name in ("Transform", "RectTransform")), None)
                if tr is not None and not (tr.m_Father and tr.m_Father.path_id):
                    return o
    return None


@functools.lru_cache(maxsize=None)
def tag_id(name):
    """A custom tag's GameObject.m_Tag (20000 + its index in globalgamemanagers' TagManager)."""
    gg = UnityPy.load(os.path.join(GAME, "BloonsTD6_Data", "globalgamemanagers"))
    for o in gg.objects:
        if o.type.name == "TagManager":
            tags = o.read_typetree().get("tags", [])
            return 20000 + tags.index(name) if name in tags else None
    return None


def export_scene(key):
    """Ambient effects of map <key>: each particle object without a particle-system ancestor."""
    bundle = glob.glob(os.path.join(AA, f"map_{key}_scenes_all_*.bundle"))[0]
    env = load_bundle(bundle)
    # Only the scene's own objects: the dependency bundles load_bundle adds hold other prefabs
    # (tower effects, ...) that aren't placed in the map.
    probe = UnityPy.load(bundle)
    own = {n.lower() for f in probe.files.values() for n in (getattr(f, "files", {}) or {})}
    del probe
    gos = [o for o in env.objects if o.type.name == "GameObject" and o.assets_file.name.lower() in own]
    placed = []

    def comps(go):
        return [(c.read() if hasattr(c, "read") else c.component.read()) for c in go.m_Components]

    def transform(go):
        return next(c for c in comps(go) if c.object_reader.type.name in ("Transform", "RectTransform"))

    def world(tr):
        """World position / rotation / scale and whether every ancestor is active."""
        p, r, s, active = [0, 0, 0], [0, 0, 0, 1], [1, 1, 1], True
        chain = []
        t = tr
        while t is not None:
            chain.append(t)
            f = t.m_Father
            t = f.read() if f and f.path_id else None
        for t in reversed(chain):
            lp = [t.m_LocalPosition.x, t.m_LocalPosition.y, t.m_LocalPosition.z]
            lr = [t.m_LocalRotation.x, t.m_LocalRotation.y, t.m_LocalRotation.z, t.m_LocalRotation.w]
            ls = [t.m_LocalScale.x, t.m_LocalScale.y, t.m_LocalScale.z]
            sp = qrot(r, [lp[i] * s[i] for i in range(3)])
            p = [p[i] + sp[i] for i in range(3)]
            r = qmul(r, lr)
            s = [s[i] * ls[i] for i in range(3)]
            active = active and bool(t.m_GameObject.read().m_IsActive)
        return p, r, s, active

    def has_ps(go):
        return any(c.object_reader.type.name == "ParticleSystem" for c in comps(go))

    toggle_tag = tag_id("AmbientMapFxToggle")

    def toggled(tr):
        """MapLoader.ToggleAllAmbientFx (@0x181811c70, 58.2) turns off, with Ambient Map Effects
        off, every GameObject tagged AmbientMapFxToggle: this one or an ancestor has the tag."""
        t = tr
        while t is not None:
            if toggle_tag is not None and t.m_GameObject.read().m_Tag == toggle_tag:
                return True
            f = t.m_Father
            t = f.read() if f and f.path_id else None
        return False

    n = 0
    for o in gos:
        go = o.read()
        try:
            if not has_ps(go):
                continue
            tr = transform(go)
            f = tr.m_Father
            anc, top = f.read() if f and f.path_id else None, True
            while anc is not None:
                if has_ps(anc.m_GameObject.read()):
                    top = False
                    break
                f = anc.m_Father
                anc = f.read() if f and f.path_id else None
            if not top:
                continue
            p, r, s, active = world(tr)
            if not active:
                continue
        except Exception as e:
            print("skip", getattr(go, "m_Name", "?"), type(e).__name__, e)
            continue
        name = f"map_{key}_{n}"
        n += 1
        export_root(env, go, name, {"pos": [0, 0, 0], "rot": r, "scale": s}, parts=False)
        placed.append({"effect": name, "object": go.m_Name, "pos": p, "toggle": toggled(tr)})
    json.dump(placed, open(os.path.join(OUT, f"map_{key}.json"), "w"), indent=1)
    print(key, "->", len(placed), "ambient effects")
    # A removeable's PlayEffectOnRemoveableSold.effectPrefab (Cracked's RemoveableRockExplosion), as
    # map_<key>_fx<script path id>: export_map_mechanics.py's map.json sold_fx names it with its
    # position and delay. Placed with the script's authored Euler rotation.
    n = 0
    for o in env.objects:
        if o.type.name != "MonoBehaviour" or o.assets_file.name.lower() not in own or o.assets_file.name.endswith(".sharedAssets"):
            continue
        try:
            t = o.read_typetree()
            if not all(k in t for k in ("effectPrefab", "useGameObjectPosition", "delay")) or not t["effectPrefab"]["m_PathID"]:
                continue
            fx = _pptr(o.assets_file, t["effectPrefab"])
            if fx is None or fx.type.name != "GameObject":
                continue
            go = fx.read()
            tr = transform(go)
            e = t.get("rotation") or {"x": 0, "y": 0, "z": 0}
            rot = qmul(qmul(axis_quat(1, e["y"]), axis_quat(0, e["x"])), axis_quat(2, e["z"]))
            export_root(env, go, f"map_{key}_fx{o.path_id}", {"pos": [0, 0, 0], "rot": rot,
                        "scale": [tr.m_LocalScale.x, tr.m_LocalScale.y, tr.m_LocalScale.z]})
            n += 1
        except Exception as ex:
            print("skip sold effect", o.path_id, type(ex).__name__, ex)
    if n:
        print(key, "->", n, "removeable sale effects")


def axis_quat(i, deg):
    """A rotation of `deg` degrees about axis `i` (0 x, 1 y, 2 z), [x, y, z, w]."""
    q = [0.0, 0.0, 0.0, math.cos(math.radians(deg) / 2)]
    q[i] = math.sin(math.radians(deg) / 2)
    return q



ENVS = {}


def tier_jobs(tower):
    """export_tiers' (bundle, stem, prefab entry) for one tower, in its order."""
    plan = json.load(open(os.path.join(ROOT, "..", "..", "local_extracted", "display_plans", f"{tower}.json")))
    out, seen, jobs = {}, set(), []
    for t in plan["towers"].values():
        for p in [t] + t.get("attack_displays", []):
            stem = os.path.splitext(os.path.basename(p["prefab"]))[0].strip().replace(" ", "_")
            if stem in seen or p["prefab"] not in INDEX:
                continue
            seen.add(stem)
            jobs.append((INDEX[p["prefab"]], stem, p))
    # The Paragon's displays (game.json tower_tiers.<Tower>.paragon: base, tops by degree, bases),
    # found by prefab name (Apex Plasma Master's SunBeamCore orbs on its weapon joint).
    gp = os.path.join(ROOT, "..", "..", "local_extracted", "game", "game.json")
    par = (json.load(open(gp, encoding="utf-8")).get("tower_tiers", {}).get(tower) or {}).get("paragon") if os.path.exists(gp) else None
    for name in ([par.get("display"), par.get("top")] + list(par.get("tops") or []) + list(par.get("bases") or [])) if par else []:
        hits = [k for k in INDEX if name and k.endswith("/" + name + ".prefab")]
        # (58.0 ships the degree-1 Paragon prefabs twice: the source in asset_library and the
        # generated one the game loads, as 57.4's only copy. Generated first, as the tiers' are.)
        generated = [k for k in hits if k.startswith("Assets/Generated/")]
        if len(hits) > 1 and len(generated) == 1:
            hits = generated
        stem = (name or "").replace(" ", "_")
        if len(hits) == 1 and stem not in seen:
            seen.add(stem)
            jobs.append((INDEX[hits[0]], stem, {"prefab": hits[0]}))
    return jobs


def export_tiers(towers):
    """Particle systems inside the towers' tier prefabs (Ring of Fire's flames...): one effect per
    prefab with any, tier_<Tower>_<stem>, and <OUT>/tier_<Tower>.json {model dir: effect}. The
    towers' prefabs together, bundle by bundle (one load of each for all of them, not per tower);
    each tower's in its own order."""
    outs, jobs, failed = {tower: {} for tower in towers}, [], set()
    for tower in towers:
        try:
            jobs += [(b, stem, p, tower) for b, stem, p in tier_jobs(tower)]
        except Exception as e:  # one broken tower must not stop the rest (as one per call did)
            print(f"tiers:{tower}", "-> FAIL", type(e).__name__, e, flush=True)
            failed.add(tower)
    # Bundle by bundle, one loaded at a time: each env carries its dependency bundles, and
    # keeping several (each with its own copy of the ~900 MB asset_references) ran out of memory.
    for b, stem, p, tower in sorted(jobs, key=lambda j: j[0]):
        if tower in failed:
            continue
        try:
            export_tier_prefab(b, stem, p, tower, outs[tower])
        except Exception as e:  # one broken tower must not stop the rest (as one per call did)
            print(f"tiers:{tower}", "-> FAIL", type(e).__name__, e, flush=True)
            failed.add(tower)
    for tower, out in outs.items():
        if tower in failed:
            continue
        json.dump(out, open(os.path.join(OUT, f"tier_{tower}.json"), "w"), indent=1)
        print(tower, "->", len(out), "tier prefabs with particle effects")


def export_tier_prefab(b, stem, p, tower, out):
    if b not in ENVS:
        # Every reference to the previous env goes first (this function holds none between
        # calls), or both are alive while this loads.
        ENVS.clear()
        gc.collect()
        ENVS[b] = load_bundle(bpath(b))
    env = ENVS[b]
    root = container(env)[0][p["prefab"]].read()
    name = f"tier_{tower}_{stem}"
    n = export_root(env, root, name, None, p["prefab"], parts=False)
    if n:
        out[stem] = name
    else:
        import shutil
        shutil.rmtree(os.path.join(OUT, name), ignore_errors=True)


def export_projectiles(after=None):
    """Particle systems inside projectile prefabs (Wizard bolts, fireballs, trails): one effect
    per prefab with any, proj_<name>, and <OUT>/proj_index.json {projectile name: effect}.
    Bundle by bundle so only one big bundle is loaded at a time. `after` (projectiles>PREFAB):
    resume past that prefab in a fresh process (a long run can run out of memory late), keeping
    the earlier index entries."""
    plan = {}
    for f in sorted(glob.glob(os.path.join(ROOT, "..", "..", "local_extracted", "display_plans", "*.json"))):
        for g, p in json.load(open(f))["projectiles"].items():
            if p.get("prefab") and p.get("name"):
                plan[p["name"]] = p["prefab"]
    out = {}
    order = sorted(plan.items(), key=lambda kv: INDEX.get(kv[1], ""))
    if after:
        k = [p for _, p in order].index(after) + 1
        # The earlier ones as the interrupted run left them on disk.
        out = {n: f"proj_{n}" for n, _ in order[:k] if os.path.exists(os.path.join(OUT, f"proj_{n}", "effect.json"))}
        order = order[k:]
    for name, prefab in order:
        if prefab not in INDEX:
            continue
        b = INDEX[prefab]
        if b not in ENVS:
            # Drop every reference to the previous env first, or both are alive while this loads.
            env = root = obj = None
            ENVS.clear()
            gc.collect()
            ENVS[b] = load_bundle(bpath(b))
        env = ENVS[b]
        obj = find_prefab(env, prefab)
        if obj is None:
            print(prefab, "-> not in", b, flush=True)
            continue
        root = obj.read()
        eff = f"proj_{name}"
        if export_root(env, root, eff, None, prefab, parts=False):
            out[name] = eff
        else:
            import shutil
            shutil.rmtree(os.path.join(OUT, eff), ignore_errors=True)
            # (The projectile's own prefab has none: the game's particles for it can live in the
            # same-named prefab of the tower's Effects folder, the Druid's BallLightning.)
            alt = [q for q in INDEX if q.endswith(f"/Effects/{name}.prefab") and INDEX[q] == b and not q.startswith("Assets/Generated/")]
            ao = find_prefab(env, alt[0]) if alt else None
            if ao is not None and export_root(env, ao.read(), eff, None, alt[0], parts=False):
                out[name] = eff
            else:
                shutil.rmtree(os.path.join(OUT, eff), ignore_errors=True)
    # Different prefabs under one name (the Village's Shuriken has a trail, the Ninja's none; Dart,
    # Arrow): the others' effects as proj_<name>_<guid>, indexed by the display GUID.
    others = {}
    for f in sorted(glob.glob(os.path.join(ROOT, "..", "..", "local_extracted", "display_plans", "*.json"))):
        for g, p in json.load(open(f))["projectiles"].items():
            if p.get("prefab") in INDEX and p.get("name") and p["prefab"] != plan[p["name"]]:
                others[g] = (p["name"], p["prefab"])
    for guid, (name, prefab) in sorted(others.items(), key=lambda kv: INDEX[kv[1][1]]):
        b = INDEX[prefab]
        if b not in ENVS:
            env = root = obj = None
            ENVS.clear()
            gc.collect()
            ENVS[b] = load_bundle(bpath(b))
        obj = find_prefab(ENVS[b], prefab)
        eff = f"proj_{name}_{guid[:8]}"
        if obj is not None and export_root(ENVS[b], obj.read(), eff, None, prefab, parts=False):
            out[guid] = eff
        else:
            import shutil
            shutil.rmtree(os.path.join(OUT, eff), ignore_errors=True)
    json.dump(out, open(os.path.join(OUT, "proj_index.json"), "w"), indent=1)
    print(len(out), "projectiles with particle effects")


def export_one_projectile(prefab):
    """`proj:<prefab>`: one projectile prefab's particles as proj_<name>, merged into
    proj_index.json (newly planned displays, without re-running every projectile)."""
    name = os.path.splitext(os.path.basename(prefab))[0]
    b = INDEX[prefab]
    env = load_bundle(bpath(b))
    obj = find_prefab(env, prefab)
    if obj is None:
        print(prefab, "-> not in", b, flush=True)
        return
    eff = f"proj_{name}"
    idx_path = os.path.join(OUT, "proj_index.json")
    idx = json.load(open(idx_path)) if os.path.exists(idx_path) else {}
    if export_root(env, obj.read(), eff, None, prefab, parts=False):
        idx[name] = eff
    else:
        import shutil
        shutil.rmtree(os.path.join(OUT, eff), ignore_errors=True)
        idx.pop(name, None)
    json.dump(idx, open(idx_path, "w"), indent=1)


def export_pet(prefab):
    """`pet:<prefab>`: the particle systems inside a Trophy Store pet's display (the Fox's burning
    tail, the Rubber Duck's wake...) as pet_<name>; the pet's own meshes are models/pets/<name>
    (export_trophy_changes.export_pets), so they're left out here."""
    name = os.path.splitext(os.path.basename(prefab))[0]
    b = INDEX[prefab]
    if b not in _ENVS:
        _ENVS.clear()
        _ENVS[b] = load_bundle(bpath(b))
    obj = find_prefab(_ENVS[b], prefab)
    if obj is None:
        print(prefab, "-> not in", b, flush=True)
        return
    if not export_root(_ENVS[b], obj.read(), f"pet_{name}", None, prefab, parts=False):
        import shutil
        shutil.rmtree(os.path.join(OUT, f"pet_{name}"), ignore_errors=True)


def export_air(prefab):
    """`air:<prefab>`: the particle systems inside an air unit's display (the Bloonscrapper x-x-3+
    Hoverscrapper's wind circle and jet flames) as air_<name>; its meshes are models/air/<name>
    (export_tower_assets.py), so they're left out here."""
    name = os.path.splitext(os.path.basename(prefab))[0]
    b = INDEX[prefab]
    if b not in _ENVS:
        _ENVS.clear()
        _ENVS[b] = load_bundle(bpath(b))
    obj = find_prefab(_ENVS[b], prefab)
    if obj is None:
        print(prefab, "-> not in", b, flush=True)
        return
    if not export_root(_ENVS[b], obj.read(), f"air_{name}", None, prefab, parts=False):
        import shutil
        shutil.rmtree(os.path.join(OUT, f"air_{name}"), ignore_errors=True)


def export_sub(prefab):
    """`sub:<prefab>`: the particle systems inside a sub-tower's display (the Sentry Paragon turret's
    lightning) as sub_<name>; its meshes are models/subtowers/<name>, so they're left out here."""
    name = os.path.splitext(os.path.basename(prefab))[0]
    b = INDEX[prefab]
    if b not in _ENVS:
        _ENVS.clear()
        _ENVS[b] = load_bundle(bpath(b))
    obj = find_prefab(_ENVS[b], prefab)
    if obj is None:
        print(prefab, "-> not in", b, flush=True)
        return
    if not export_root(_ENVS[b], obj.read(), f"sub_{name}", None, prefab, parts=False):
        import shutil
        shutil.rmtree(os.path.join(OUT, f"sub_{name}"), ignore_errors=True)


def export(prefab):
    if prefab.startswith("sub:"):
        export_sub(prefab[4:])
        return
    if prefab.startswith("proj:"):
        export_one_projectile(prefab[5:])
        return
    if prefab.startswith("air:"):
        export_air(prefab[4:])
        return
    if prefab.startswith("pet:"):
        export_pet(prefab[4:])
        return
    if prefab == "projectiles" or prefab.startswith("projectiles>"):
        export_projectiles(prefab.partition(">")[2] or None)
        return
    if prefab.startswith("scene:"):
        export_scene(prefab[6:])
        # (Several maps share a process: each map's bundles go before the next loads, with the
        # file-name index that holds them.)
        _named_files.clear()
        gc.collect()
        return
    if prefab.startswith("tiers:"):
        export_tiers([prefab[6:]])
        return
    bundle = INDEX[prefab]
    # One bundle loaded at a time, kept for the next prefab from it (the prefabs are sorted by
    # bundle below; asset_references_assets_all is ~900 MB and takes seconds to load).
    if bundle not in _ENVS:
        _ENVS.clear()
        _ENVS[bundle] = load_bundle(bpath(bundle))
    env = _ENVS[bundle]
    obj = find_prefab(env, prefab)
    if obj is None:
        print(prefab, "-> not in", bundle, flush=True)
        return
    root = obj.read()
    name = os.path.splitext(os.path.basename(prefab))[0]
    export_root(env, root, name, None, prefab)


# NinjaKiwi's CustomAnimationComponent subclasses (decompiled: Update @0x521830 advances elapsed
# by deltaTime / duration x speedMultiplier and evaluates the curve at fmodf(elapsed, 1) when
# looping, else at elapsed until it passes 1, then at 1): CustomColorAnimator (@0x521a60: the
# target's SpriteRenderer colour = lerp(color1, color2, clamp01(curve))), CustomScaleAnimator
# (@0x522a60: localScale = RootScale (Vector3.one, .ctor @0x522b40) x curve),
# CustomRotationAnimator (@0x522600: localRotation = AngleAxis(curve x rotationsPerDuration x 360
# + angleOffset, right / up / forward for axis 0 / 1 / 2)).
CUSTOM_ANIMS = {"CustomColorAnimator": "color", "CustomScaleAnimator": "scale", "CustomRotationAnimator": "rotation"}


def anim_curve(c):
    return [[k["time"], k["value"], k["inSlope"], k["outSlope"]] for k in c.get("m_Curve", [])]


_ATLAS = {}


def atlas_sprite_image(sp, st):
    """A late-bound sprite (its texture in a SpriteAtlas, m_RD.texture empty): the atlas bundle's
    own Sprite with the same m_RenderDataKey (sprite_atlases_assets_all; its rect can be at
    another resolution than this copy's), padded back to its full m_Rect as export_sprites.py
    does. The world size stays this sprite's (rect / pixelsToUnits)."""
    from PIL import Image
    if not _ATLAS:
        senv = UnityPy.load(glob.glob(os.path.join(AA, "sprite_atlases_assets_all_*.bundle"))[0])
        _ATLAS["env"] = senv
        for o in senv.objects:
            if o.type.name == "Sprite":
                a = o.read()
                _ATLAS[(str(a.m_RenderDataKey[0]), a.m_RenderDataKey[1])] = a
    a = _ATLAS[(str(sp.m_RenderDataKey[0]), sp.m_RenderDataKey[1])]
    img = a.image
    w, h = round(a.m_Rect.width), round(a.m_Rect.height)
    if img.size == (w, h):
        return img
    off = a.m_RD.textureRectOffset
    full = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    full.paste(img, (round(off.x), round(h - off.y - img.size[1])))
    return full


def sprite_node(sr, out_tex):
    """A SpriteRenderer: its sprite's image, world size (rect / pixelsToUnits for a simple sprite,
    m_Size for sliced / tiled), pivot, colour, sorting order and material blend."""
    t = sr.object_reader.read_typetree()
    if not sr.m_Sprite or not sr.m_Sprite.path_id:
        return None
    try:
        sp = sr.m_Sprite.read()
    except Exception:
        return None
    st = sp.object_reader.read_typetree()
    fn = f"sprite_{sp.m_Name}.png"
    fp = os.path.join(out_tex, fn)
    if not os.path.exists(fp):
        os.makedirs(out_tex, exist_ok=True)
        try:
            img = sp.image
        except ValueError:
            img = atlas_sprite_image(sp, st)
        img.save(fp)
    r, ppu = st["m_Rect"], st["m_PixelsToUnits"] or 100.0
    if t.get("m_DrawMode", 0) == 0:
        size = [r["width"] / ppu, r["height"] / ppu]
    else:
        size = [t["m_Size"]["x"], t["m_Size"]["y"]]
    mat = renderer(sr.object_reader, out_tex)
    c = t.get("m_Color", {"r": 1, "g": 1, "b": 1, "a": 1})
    return {"texture": "tex/" + fn, "size": size, "pivot": [st["m_Pivot"]["x"], st["m_Pivot"]["y"]],
            "color": [c["r"], c["g"], c["b"], c["a"]], "flip": [bool(t.get("m_FlipX")), bool(t.get("m_FlipY"))],
            "order": t.get("m_SortingOrder", 0), "enabled": bool(t.get("m_Enabled", 1)),
            "material": mat.get("material"), "shader": mat.get("shader"), "blend": mat.get("blend", "alpha")}



def mesh_node(mf, mr, out_dir):
    """A MeshFilter + MeshRenderer: the mesh (local vertices x y z u v, triangle indices) in
    mesh_<name>.json beside effect.json, and its first material (texture, blend, tint, shader)."""
    from UnityPy.helpers.MeshHelper import MeshHandler
    if not mf.m_Mesh or not mf.m_Mesh.path_id:
        return None
    try:
        mesh = mf.m_Mesh.read()
    except FileNotFoundError:
        mesh = builtin_object(mf.m_Mesh.path_id)
        if mesh is None:
            raise
    h = MeshHandler(mesh)
    h.process()
    v = _flat(h.m_Vertices, 3)
    uv = _flat(h.m_UV0, 2) or [[0.0, 0.0]] * len(v)
    subs = h.get_triangles()
    tris = []
    for tri in (subs[0] if subs else []):
        tris.extend(tri if isinstance(tri, (list, tuple)) else [tri])
    fn = f"mesh_{mesh.m_Name}.json"
    json.dump({"v": [a + b for a, b in zip(v, uv)], "i": [int(i) for i in tris]}, open(os.path.join(out_dir, fn), "w"))
    mat = renderer(mr.object_reader, os.path.join(out_dir, "tex"))
    t = mr.object_reader.read_typetree()
    return {"file": fn, "enabled": bool(t.get("m_Enabled", 1)), "order": t.get("m_SortingOrder", 0),
            "material": mat.get("material"), "shader": mat.get("shader"),
            "texture": mat.get("texture"), "tint": mat.get("tint"), "blend": mat.get("blend", "alpha")}


def text_node(t, tr):
    """A world-space TextMeshPro: its text (a placeholder the game may replace), font size (world
    units: fontSize / 10), face colour, four-corner vertex gradient (top left, top right, bottom
    left, bottom right) when enabled, alignment (TMP flags) and rect size."""
    col = lambda c: [c["r"], c["g"], c["b"], c["a"]]
    g = t.get("m_fontColorGradient") or {}
    rt = tr.object_reader.read_typetree() if tr.object_reader.type.name == "RectTransform" else {}
    size = rt.get("m_SizeDelta", {"x": 0.0, "y": 0.0})
    return {"text": t.get("m_text", ""), "size": t.get("m_fontSize", 36.0), "color": col(t["m_fontColor"]),
            "gradient": [col(g[k]) for k in ("topLeft", "topRight", "bottomLeft", "bottomRight")] if t.get("m_enableVertexGradient") and g else None,
            "h_align": t.get("m_HorizontalAlignment", 1), "v_align": t.get("m_VerticalAlignment", 256),
            "rect": [size["x"], size["y"]], "pivot": [rt.get("m_Pivot", {}).get("x", 0.5), rt.get("m_Pivot", {}).get("y", 0.5)],
            "font": "Btd6FontTitleSDF"}


def anim_node(t):
    """A CustomAnimationComponent's serialized fields (target: a GameObject path id, resolved to
    a node index by export_root)."""
    out = {"target": (t.get("target") or {}).get("m_PathID", 0), "duration": t.get("duration", 1.0),
           "curve": anim_curve(t.get("curve", {})), "playing": bool(t.get("isPlaying", 1)), "loop": bool(t.get("loop")),
           "disable_on_end": bool(t.get("disableOnEnd")), "stop_on_end": bool(t.get("stopPlayingOnEnd")),
           "speed": t.get("speedMultiplier", 1.0), "enabled": bool(t.get("m_Enabled", 1))}
    if "color1" in t:
        out["c1"] = [t["color1"][k] for k in "rgba"]
        out["c2"] = [t["color2"][k] for k in "rgba"]
    if "rotationsPerDuration" in t:
        rng = t.get("randomSpeedMultiplierRange") or {}
        out.update({"rotations": t["rotationsPerDuration"], "axis": t.get("axis", 0), "local": bool(t.get("useLocalCoordinateSustem", 1)),
                    "random_angle": bool(t.get("randomizeAngle")), "random_speed": bool(t.get("randomizeSpeed")),
                    "speed_range": [rng.get("min", 1.0), rng.get("max", 1.0)]})
    return out


M_ISACTIVE = 2086281974  # crc32("m_IsActive"): a GameObject binding's attribute
# crc32("m_Color.r" / ".g" / ".b" / ".a"): a SpriteRenderer colour channel's attribute.
M_COLOR = {2526845255: 0, 4215373228: 1, 2334886179: 2, 304273561: 3}


def _sprite_frame(sp_obj, out_tex):
    """A Sprite object as an image under out_tex: {texture, size, pivot} (as sprite_node)."""
    sp = sp_obj.read()
    st = sp.object_reader.read_typetree()
    fn = f"sprite_{sp.m_Name}.png"
    fp = os.path.join(out_tex, fn)
    if not os.path.exists(fp):
        os.makedirs(out_tex, exist_ok=True)
        try:
            img = sp.image
        except ValueError:
            img = atlas_sprite_image(sp, st)
        img.save(fp)
    r, ppu = st["m_Rect"], st["m_PixelsToUnits"] or 100.0
    return {"texture": "tex/" + fn, "size": [r["width"] / ppu, r["height"] / ppu], "pivot": [st["m_Pivot"]["x"], st["m_Pivot"]["y"]]}


def _sample_clip(clip, clip_obj, out_tex):
    """`clip` (mecanim_clip.Clip) sampled every 1/60 s: {len, loop, tracks [{path hash, attr, samples}]}.
    attr 1 position, 2 rotation, 3 scale, 4 euler (transforms), 5 GameObject m_IsActive ([0 / 1]),
    6 SpriteRenderer m_Sprite ([frame index], `frames` the track's sprites, null for none),
    7 SpriteRenderer m_Color (the channels `ch` (0 r, 1 g, 2 b, 3 a) the clip animates, in order;
    the others keep the renderer's colour)."""
    n = max(1, int(round((clip.stop - clip.start) * 60)))
    tracks = {}
    frames = {}
    color = {}
    for path, attr, tid, pptr, ci, w in clip.generic_layout:
        if tid == 1 and attr == M_ISACTIVE:
            tracks[(path, 5)] = []
        elif tid == 212 and not pptr and attr in M_COLOR:
            tracks.setdefault((path, 7), [])
            color.setdefault(path, []).append((M_COLOR[attr], ci))
        elif tid == 212 and pptr and attr == 0:
            tracks[(path, 6)] = []
            if path not in frames:
                fl = []
                for pp in clip.pptr_mapping:
                    pid = pp.get("m_PathID", 0)
                    try:
                        objs = clip_obj.assets_file.objects
                        fl.append(_sprite_frame(objs[pid], out_tex) if pid and pid in objs else None)
                    except Exception:
                        fl.append(None)
                frames[path] = fl
    generic = any(k[1] in (5, 6, 7) for k in tracks)
    # Clip.pose's {path: {attr: values}} layout once (a path's attrs in first-seen order, the last
    # entry's channels winning), its track lists made in that order; then each frame's values are
    # computed once and copied straight in (as pose() + values() did, without the dicts).
    layout = {}
    for path, attribute, ci, w in clip.pose_layout:
        layout.setdefault(path, {})[attribute] = (ci, w)
    order = [(tracks.setdefault((ph, a), []), ci, w) for ph, attrs in layout.items() for a, (ci, w) in attrs.items()]
    for f in range(n + 1):
        t = clip.start + f / 60
        vals = clip.values(t)
        # (Every value made a float once, then sliced: the same floats as converting each track's
        # slice, without a Python loop per track and frame.)
        floats = list(map(float, vals))
        for lst, ci, w in order:
            lst.append(floats[ci:ci + w])
        if generic:
            for path, attr, tid, pptr, ci, w in clip.generic_layout:
                if tid == 1 and attr == M_ISACTIVE:
                    tracks[(path, 5)].append([1.0 if vals[ci] > 0.5 else 0.0])
                elif tid == 212 and pptr and attr == 0:
                    tracks[(path, 6)].append([float(int(round(vals[ci])))])
            for path, chans in color.items():
                tracks[(path, 7)].append([float(vals[ci]) for _, ci in chans])
    out = []
    for (ph, a), smp in tracks.items():
        tr = {"path": ph, "attr": a, "samples": smp}
        if a == 6:
            tr["frames"] = frames.get(ph, [])
        if a == 7:
            tr["ch"] = [c for c, _ in color[ph]]
        out.append(tr)
    return {"len": clip.stop - clip.start, "loop": clip.loop, "tracks": out}


_SAMPLED = {}
_SAMPLED_SIZE = [0]


def _clip_samples(cobj, out_tex, Clip):
    """_sample_clip of AnimationClip `cobj`, sampled once per process: effects and tier prefabs
    share clips (a Monkey Sub tiers job sampled 512 clips, 84 of them different). Each call gets
    its own top-level dict (callers set speed and exit, export_root replaces tracks); the track
    and sample lists are shared and never changed in place. A clip with sprite frames is kept per
    out_tex (its frames' images are written there). Bounded: cleared past ~2M sampled values."""
    reader = cobj.object_reader
    key = (reader.assets_file.name, reader.path_id)
    hit = _SAMPLED.get(key) or _SAMPLED.get(key + (out_tex,))
    if hit is None:
        hit = _sample_clip(Clip(reader.read_typetree()), cobj, out_tex)
        size = sum(len(s) for t in hit["tracks"] for s in t["samples"])
        if _SAMPLED_SIZE[0] + size > 2_000_000:
            _SAMPLED.clear()
            _SAMPLES_JSON.clear()
            _SAMPLED_SIZE[0] = 0
        _SAMPLED_SIZE[0] += size
        _SAMPLED[key + (out_tex,) if any(t["attr"] == 6 for t in hit["tracks"]) else key] = hit
    return dict(hit)


def animator_clip(an, out_tex=None):
    """The Animator's entry state's clip sampled every 1/60 s: {len, loop, speed, tracks [{path
    hash, attr (1 position, 2 rotation, 3 scale, 4 euler, 5 active, 6 sprite), samples}]}, and,
    with more than one state or an exit, its state machine: `states` [{len, loop, speed, tracks,
    exit [normalized exit time, next state]}], `entry` (the Entry transition's state) and `param`
    {value: state} (AnyState transitions on the int parameter Equals value: what
    UnityDisplayNode.set_AnimationState drives). An exit transition to Exit (30000 / 30001)
    returns to `entry`. export_root resolves the paths to nodes."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from mecanim_clip import Clip
    if not an.m_Controller or not an.m_Controller.path_id:
        return None
    ctl = an.m_Controller.read()
    # An AnimatorOverrideController (Mermonkey's tentacles) has no states of its own: its base
    # controller's, with clips swapped.
    overrides = {}
    if ctl.object_reader.type.name == "AnimatorOverrideController":
        overrides = {o.m_OriginalClip.path_id: o.m_OverrideClip for o in ctl.m_Clips if o.m_OverrideClip.path_id}
        ctl = ctl.m_Controller.read()
    ct = ctl.object_reader.read_typetree()
    machines = ct["m_Controller"]["m_StateMachineArray"]
    # A controller with no states plays nothing (Aurora).
    if not machines or not machines[0]["data"]["m_StateConstantArray"]:
        return None
    sm = machines[0]["data"]
    clips = ctl.m_AnimationClips
    entry = sm.get("m_DefaultState", 0)
    for sel in sm.get("m_SelectorStateConstantArray", []):
        sd = sel["data"]
        if sd.get("m_IsEntry") and sd["m_TransitionConstantArray"]:
            d = sd["m_TransitionConstantArray"][0]["data"]["m_Destination"]
            if d < len(sm["m_StateConstantArray"]):
                entry = d
    states = []
    for sc in sm["m_StateConstantArray"]:
        st = sc["data"]
        ci = 0
        if st.get("m_BlendTreeConstantArray"):
            ci = st["m_BlendTreeConstantArray"][0]["data"]["m_NodeArray"][0]["data"]["m_ClipID"]
        if ci >= len(clips):
            states.append(None)
            continue
        cobj = overrides.get(clips[ci].path_id, clips[ci]).read()
        smp = _clip_samples(cobj, out_tex or os.path.join(OUT, "_tex"), Clip)
        smp["speed"] = st.get("m_Speed", 1.0)
        ex = next((t["data"] for t in st["m_TransitionConstantArray"]
                   if t["data"].get("m_HasExitTime") and not t["data"]["m_ConditionConstantArray"]), None)
        if ex is not None:
            d = ex["m_DestinationState"]
            smp["exit"] = [ex.get("m_ExitTime", 1.0), entry if d >= 30000 else d]
        states.append(smp)
    if entry >= len(states) or states[entry] is None:
        return None
    param = {}
    for t in sm.get("m_AnyStateTransitionConstantArray", []):
        td = t["data"]
        conds = td["m_ConditionConstantArray"]
        # ConditionMode 6: Equals.
        if len(conds) == 1 and conds[0]["data"]["m_ConditionMode"] == 6 and td["m_DestinationState"] < len(states):
            param[str(int(conds[0]["data"]["m_EventThreshold"]))] = td["m_DestinationState"]
    first = states[entry]
    out = {"len": first["len"], "loop": first["loop"], "speed": first["speed"], "tracks": first["tracks"]}
    if len(states) > 1 or "exit" in first:
        out["states"] = [x or {"len": 0.0, "loop": False, "speed": 1.0, "tracks": []} for x in states]
        out["entry"] = entry
        out["param"] = param
    return out


def export_root(env, root, name, root_tr=None, prefab=None, parts=True):
    """Writes <OUT>/<name>/effect.json for the particle systems under GameObject `root`;
    `root_tr` overrides the root node's transform (scene objects: their world rotation / scale).
    `parts`: also its sprites and meshes, for a standalone effect prefab; a projectile's, tower
    tier's or map's own models are drawn by their renderers (here they would draw twice), so
    those keep only their particle systems and animators."""
    out_dir = os.path.join(OUT, name)
    systems = []

    def comps(go):
        return [(c.read() if hasattr(c, "read") else c.component.read()) for c in go.m_Components]

    def walk(go, parent_path):
        cs = comps(go)
        tr = next(c for c in cs if c.object_reader.type.name in ("Transform", "RectTransform"))
        node = {"name": go.m_Name, "active": bool(go.m_IsActive), "pos": vec(tr.m_LocalPosition.__dict__) if hasattr(tr.m_LocalPosition, "__dict__") else
                [tr.m_LocalPosition.x, tr.m_LocalPosition.y, tr.m_LocalPosition.z],
                "rot": [tr.m_LocalRotation.x, tr.m_LocalRotation.y, tr.m_LocalRotation.z, tr.m_LocalRotation.w],
                "scale": [tr.m_LocalScale.x, tr.m_LocalScale.y, tr.m_LocalScale.z], "parent": parent_path}
        if tr.object_reader.type.name == "RectTransform" and tr.m_Father and tr.m_Father.path_id:
            # Under a plain Transform (no parent rect) with point anchors, Unity places a
            # RectTransform at its anchoredPosition (the serialized localPosition can be stale).
            rt = tr.object_reader.read_typetree()
            if tr.m_Father.read().object_reader.type.name == "Transform" and rt["m_AnchorMin"] == rt["m_AnchorMax"]:
                node["pos"][0], node["pos"][1] = rt["m_AnchoredPosition"]["x"], rt["m_AnchoredPosition"]["y"]
        ps = next((c for c in cs if c.object_reader.type.name == "ParticleSystem"), None)
        pr = next((c for c in cs if c.object_reader.type.name == "ParticleSystemRenderer"), None)
        if parent_path is None and root_tr is not None:
            node.update(root_tr)
        idx = len(systems)
        systems.append(node)
        by_go[go.object_reader.path_id] = idx
        by_tr[tr.object_reader.path_id] = idx
        if ps is not None:
            by_ps[ps.object_reader.path_id] = idx
            node["system"] = system(ps.object_reader, os.path.join(out_dir, "tex"), env)
            node["renderer"] = renderer(pr.object_reader, os.path.join(out_dir, "tex")) if pr else None
        # Sprites, meshes and their animation (NK animators, an Animator's clip): drawn by
        # particles.rs beside the particle systems.
        sr = next((c for c in cs if c.object_reader.type.name == "SpriteRenderer"), None)
        mf = next((c for c in cs if c.object_reader.type.name == "MeshFilter"), None)
        mr = next((c for c in cs if c.object_reader.type.name == "MeshRenderer"), None)
        try:
            if sr is not None and parts:
                sn = sprite_node(sr, os.path.join(out_dir, "tex"))
                if sn:
                    node["sprite"] = sn
            if mf is not None and mr is not None and parts:
                os.makedirs(out_dir, exist_ok=True)
                mn = mesh_node(mf, mr, out_dir)
                if mn:
                    node["mesh_part"] = mn
            for c in cs:
                tn = c.object_reader.type.name
                if tn == "MonoBehaviour":
                    sc = c.m_Script.read().m_ClassName if c.m_Script and c.m_Script.path_id else ""
                    if parts and sc in ("TextMeshPro", "NK_TextMeshPro"):
                        node["text"] = text_node(c.object_reader.read_typetree(), tr)
                    if sc == "OffsetTowardsCamera":
                        node["toward_camera"] = c.object_reader.read_typetree().get("offset", 0.0)
                    if sc == "FullScreenEffectLayout":
                        t = c.object_reader.read_typetree()
                        cfg = t.get("config") or {}
                        y = 0.0
                        if cfg.get("m_PathID"):
                            y = c.config.read().object_reader.read_typetree().get("yOffsetDist", 0.0)
                        # Transform path ids (resolved to node indices below).
                        node["fs_layout"] = {"y": y, "targets": [x.get("m_PathID", 0) for k in ("leftAlignTargets", "rightAlignTargets") for x in t.get(k) or []]}
                    if sc in CUSTOM_ANIMS:
                        a = anim_node(c.object_reader.read_typetree())
                        a["kind"] = CUSTOM_ANIMS[sc]
                        node.setdefault("anims", []).append(a)
                elif tn == "Animator":
                    # A clip that can't be read mustn't lose the node's meshes and sprites.
                    try:
                        cl = animator_clip(c, os.path.join(out_dir, "tex"))
                    except Exception as e:
                        print("  node", go.m_Name, "clip not exported:", type(e).__name__, e, flush=True)
                        cl = None
                    if cl:
                        node["clip"] = cl
        except Exception as e:
            import traceback
            at = traceback.extract_tb(e.__traceback__)
            where = next((f"{f.name}:{f.lineno}" for f in reversed(at) if f.filename.endswith("export_particles.py")), "?")
            print("  node", go.m_Name, "parts not exported:", type(e).__name__, e, "at", where, flush=True)
        for ch in tr.m_Children:
            walk(ch.read().m_GameObject.read(), idx)

    by_go = {}
    by_ps = {}
    by_tr = {}
    walk(root, None)
    # FullScreenEffectLayout targets: Transform path ids -> node indices (outside: dropped).
    for n in systems:
        if "fs_layout" in n:
            n["fs_layout"]["targets"] = [by_tr[x] for x in n["fs_layout"]["targets"] if x in by_tr]
    # Sub-emitters: ParticleSystem path ids -> node indices (outside this prefab: dropped).
    for n in systems:
        sy = n.get("system")
        if sy and sy.get("sub"):
            sy["sub"] = [dict(e, emitter=by_ps[e["emitter"]]) for e in sy["sub"] if e["emitter"] in by_ps]
    # NK animator targets: GameObject path ids -> node indices (the component's own node if unset).
    for i, n in enumerate(systems):
        for a in n.get("anims", []):
            a["target"] = by_go.get(a["target"], i)
    # Animator tracks: path hashes (CRC32 of the path below the Animator's node) -> node indices.
    import zlib
    for i, n in enumerate(systems):
        if "clip" not in n:
            continue
        paths = {zlib.crc32(b""): i}

        def below(j, path):
            for k, m in enumerate(systems):
                if m["parent"] == j:
                    pth = (path + "/" if path else "") + m["name"]
                    paths[zlib.crc32(pth.encode())] = k
                    below(k, pth)

        below(i, "")
        n["clip"]["tracks"] = [dict(t, node=paths[t["path"]]) for t in n["clip"]["tracks"] if t["path"] in paths]
        for st in n["clip"].get("states", []):
            st["tracks"] = [dict(t, node=paths[t["path"]]) for t in st["tracks"] if t["path"] in paths]
    os.makedirs(out_dir, exist_ok=True)
    # UnityDisplayNode.Initialize (Steam build @0x181514830): a display is a sprite (faces the
    # camera: RotationCache's Euler(60, 0, -angle) for its rotation) when its root has an enabled
    # SpriteRenderer (or a certain tag, not exported), else 3D (AngleAxis(angle, up)).
    rsr = next((c for c in [(x.read() if hasattr(x, "read") else x.component.read()) for x in root.m_Components]
                if c.object_reader.type.name == "SpriteRenderer"), None)
    sprite_root = bool(rsr is not None and rsr.object_reader.read_typetree().get("m_Enabled", 1))
    write_effect_json({"prefab": prefab or name, "sprite_display": sprite_root, "nodes": systems}, os.path.join(out_dir, "effect.json"))
    unsup = sorted({u for n in systems for u in n.get("system", {}).get("unsupported", [])})
    print(prefab or name, "->", len([n for n in systems if "system" in n]), "systems", "unsupported:", unsup)
    return len([n for n in systems if "system" in n])


_ENVS = {}
# "@file": one prefab path per line.
PREFABS = [l.strip() for p in PREFABS for l in (open(p[1:]) if p.startswith("@") else [p]) if l.strip()]
TIERS = [p[6:] for p in sorted(PREFABS, key=lambda p: (INDEX.get(p, ""), p)) if p.startswith("tiers:")]
for p in sorted(PREFABS, key=lambda p: (INDEX.get(p.removeprefix("pet:"), ""), p)):
    if p.startswith("tiers:"):
        # All the towers at once, where the first was (each still its own json and failure).
        if TIERS:
            export_tiers(TIERS)
            TIERS = []
        continue
    try:
        export(p)
    except Exception as e:  # one broken prefab must not stop the rest
        print(p, "-> FAIL", type(e).__name__, e, flush=True)

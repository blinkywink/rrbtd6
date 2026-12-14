"""Export one map (track, placement areas, terrain image) from its scene bundle.

Usage:
    tools/.venv/Scripts/python.exe tools/assets/export_map.py <game install> <bundle key, e.g. tutorial> <out_dir>

Writes <out_dir>/<key>/map.json and terrain.png. Coordinates are Unity world
(x, z) on the ground plane. Proprietary data: keep in local_extracted/.

APPROXIMATION (H-PATH-2): `Curve` nodes are sampled here as Bezier curves
through their child control points; the game's own path sampling has not
been recovered yet.
"""
import glob
import json
import math
import os
import sys

import UnityPy



def qrot(q, v):
    x, y, z, w = q["x"], q["y"], q["z"], q["w"]
    vx, vy, vz = v
    # t = 2 * cross(q.xyz, v); v' = v + w*t + cross(q.xyz, t)
    tx, ty, tz = 2 * (y * vz - z * vy), 2 * (z * vx - x * vz), 2 * (x * vy - y * vx)
    return (vx + w * tx + (y * tz - z * ty), vy + w * ty + (z * tx - x * tz), vz + w * tz + (x * ty - y * tx))


def qrot_f32(q, v):
    """VERIFIED-DUMP P-QUATMULVEC: the native Transform's rotation of a point (Unity's SIMD
    quatMulVec) in f32: u + u.x m0 + u.y m1 + u.z m2, summed in that order, m0 / m1 / m2 the
    columns of (R - I), each entry two products of (+-2 q.a) x q.b. SimRecorder's `node` lines
    (Transform.position bits of every path node, 58.2) for Spillway's 15 rotated "Curve" nodes x 5
    paths: 0 of 270 components off with it per level (p x scale, rotated, + localPosition); C#'s
    Quaternion * Vector3 matrix left 15 off, the double rotation more."""
    import numpy as np
    f = np.float32
    x, y, z, w = f(q["x"]), f(q["y"]), f(q["z"]), f(q["w"])
    t = f(2)
    m0 = [(-t * y) * y + (-t * z) * z, (t * y) * x + (t * z) * w, (-t * y) * w + (t * z) * x]
    m1 = [(t * x) * y + (-t * z) * w, (-t * x) * x + (-t * z) * z, (t * x) * w + (t * z) * y]
    m2 = [(t * x) * z + (t * y) * w, (-t * x) * w + (t * y) * z, (-t * x) * x + (-t * y) * y]
    u = [f(c) for c in v]
    return [f(f(f(u[i] + u[0] * m0[i]) + u[1] * m1[i]) + u[2] * m2[i]) for i in range(3)]


def bezier_world(ctrl, n=60):
    """BezierLineNodes.GetPoints in Unity world space, f32 (see game_bezier)."""
    import numpy as np
    f = np.float32
    w = [np.array(p, dtype=f) for p in ctrl]
    out = []
    if not w:
        return out
    d = w[0]
    den = f(n - 1)
    for k in range(1, len(w) - 2, 3):
        t1, t2, e = w[k], w[k + 1], w[k + 2]
        for i in range(n):
            t = f(f(i) / den)
            u = f(f(1) - t)
            tt, uu = f(t * t), f(u * u)
            uuu, ttt = f(uu * u), f(tt * t)
            out.append(((d * uuu + ((t1 * uu) * t) * f(3)) + ((t2 * u) * tt) * f(3)) + e * ttt)
        d = e
    return out


def spline_fit_eval(x, y, times):
    """SMath.CubicSpline.FitAndEval with NaN end slopes (natural ends), f32, in the game's
    operation order (VERIFIED-DECOMP 58.0: Fit @0x181255a30, TriDiagonalMatrixF.Solve @0x18127d500,
    EvalSpline @0x1812552e0, GetNextXIndex @0x181256100)."""
    import numpy as np
    f = np.float32
    n = len(x)
    A = [f(0)] * n
    B = [f(0)] * n
    C = [f(0)] * n
    r = [f(0)] * n
    dx1 = f(x[1] - x[0])
    C[0] = f(f(1) / dx1)
    B[0] = f(C[0] + C[0])
    r[0] = f(f(f(y[1] - y[0]) * f(3)) / f(dx1 * dx1))
    for i in range(1, n - 1):
        dx2 = f(x[i + 1] - x[i])
        dx1 = f(x[i] - x[i - 1])
        A[i] = f(f(1) / dx1)
        C[i] = f(f(1) / dx2)
        sm = f(C[i] + A[i])
        B[i] = f(sm + sm)
        r[i] = f(f(f(f(y[i] - y[i - 1]) / f(dx1 * dx1)) + f(f(y[i + 1] - y[i]) / f(dx2 * dx2))) * f(3))
    dx1 = f(x[n - 1] - x[n - 2])
    A[n - 1] = f(f(1) / dx1)
    B[n - 1] = f(A[n - 1] + A[n - 1])
    r[n - 1] = f(f(f(y[n - 1] - y[n - 2]) / f(dx1 * dx1)) * f(3))
    cp = [f(0)] * n
    dp = [f(0)] * n
    cp[0] = f(C[0] / B[0])
    for i in range(1, n):
        cp[i] = f(C[i] / f(B[i] - f(cp[i - 1] * A[i])))
    dp[0] = f(r[0] / B[0])
    for i in range(1, n):
        dp[i] = f(f(r[i] - f(dp[i - 1] * A[i])) / f(B[i] - f(cp[i - 1] * A[i])))
    k = [f(0)] * n
    k[n - 1] = dp[n - 1]
    for i in range(n - 2, -1, -1):
        k[i] = f(dp[i] - f(cp[i] * k[i + 1]))
    a = []
    b = []
    for i in range(1, n):
        dx = f(x[i] - x[i - 1])
        dy = f(y[i] - y[i - 1])
        a.append(f(f(dx * k[i - 1]) - dy))
        b.append(f(f(f(-k[i]) * dx) + dy))
    out = []
    last = 0
    for tv in times:
        while last < n - 2 and not (tv <= x[last + 1]):
            last += 1
        j = last
        t = f(f(tv - x[j]) / f(x[j + 1] - x[j]))
        u = f(f(1) - t)
        if os.environ.get("RRBTD6_NO_SPLINEEVAL"):
            v = f(f(f(f(f(t * b[j]) + f(u * a[j])) * u) * t) + f(u * y[j]))
            out.append(f(v + f(y[j + 1] * t)))
        else:
            # VERIFIED-DECOMP P-SPLINEEVAL: CubicSpline.EvalSpline 58.1 @0x1812611f0, from the
            # machine code (Ghidra's C re-associates it): (t b + u a) x (u t) + (u y0 + y1 t).
            # Ascent Path1: 327 of 780 points 1 ulp off the recorder dump with the old order, 0 now.
            # RRBTD6_NO_SPLINEEVAL: the old order.
            out.append(f(f(f(f(t * b[j]) + f(u * a[j])) * f(u * t)) + f(f(u * y[j]) + f(y[j + 1] * t))))
    return out


DEFAULT_SETTINGS = (1.0, 1.0, False, False, 1.0, False)


def lerp_f(a, b, t, b_first=False):
    import numpy as np
    f = np.float32
    if b_first:
        return f(f(f(f(1) - t) * f(a)) + f(f(b) * t))
    return f(f(f(f(1) - t) * f(a)) + f(t * f(b)))


def curved_world(pts, samples):
    """CurvedLineNodes.GetPointInfo (VERIFIED-DECOMP 58.0 @0x181804550) over its PolyLineNodes
    points (Unity world, f32): n = (int)(arc length (x, z) / 100 x samplesPer100Units) points of
    CubicSpline.FitParametric (@0x1812556e0) on x and z; y interpolated along the arc between the
    original points."""
    import numpy as np
    f = np.float32
    if len(pts) <= 1:
        return list(pts)
    sets = [q[1] for q in pts]
    pts = [q[0] for q in pts]
    cum = [f(0)]
    tot = f(0)
    for i in range(1, len(pts)):
        dx = f(pts[i][0] - pts[i - 1][0])
        dz = f(pts[i][2] - pts[i - 1][2])
        tot = f(tot + f(np.sqrt(f(f(dx * dx) + f(dz * dz)))))
        cum.append(tot)
    n = int(f(f(tot / f(100)) * f(samples)))
    if n <= 0:
        return []
    xs_in = [f(q[0]) for q in pts]
    zs_in = [f(q[2]) for q in pts]
    # FitParametric: its own cumulative distances (the same sums), times 0, dt, 2 dt...
    dists = [f(0)]
    t2 = f(0)
    for i in range(1, len(pts)):
        ddx = f(xs_in[i] - xs_in[i - 1])
        ddz = f(zs_in[i] - zs_in[i - 1])
        t2 = f(t2 + f(np.sqrt(f(f(ddx * ddx) + f(ddz * ddz)))))
        dists.append(t2)
    dt = f(t2 / f(n - 1)) if n > 1 else f(0)
    times = [f(0)]
    for i in range(1, n):
        times.append(f(dt + times[i - 1]))
    xs = spline_fit_eval(dists, xs_in, times)
    zs = spline_fit_eval(dists, zs_in, times)
    out = []
    ia, ib = 0, 1
    step = f(tot / f(n - 1)) if n > 1 else f(0)
    for i in range(n):
        d = f(f(i) * step)
        while cum[ib] < d and ib != len(cum) - 1:
            ib += 1
            ia += 1
        t = f(f(d - cum[ia]) / f(cum[ib] - cum[ia]))
        yv = f(f(f(f(1) - t) * f(pts[ia][1])) + f(f(pts[ib][1]) * t))
        a, b = sets[ia], sets[ib]
        # (Floats lerped as (1 - t) a + b t; a flag only when both ends have it.)
        st = (float(lerp_f(a[0], b[0], t, True)), float(lerp_f(a[1], b[1], t, True)), bool(a[2] and b[2]),
              bool(a[3] and b[3]), float(lerp_f(a[4], b[4], t, True)), bool(a[5] and b[5]))
        out.append((np.array([xs[i], yv, zs[i]], dtype=f), st))
    return out


def game_bezier(ctrl, n=60):
    """BezierLineNodes.GetPoints: control points start, (t1, t2, end)*, each triple
    Math.MakeBezierPoints(prevEnd, end, t1, t2, n) with t = i / (n - 1), both ends included (a
    shared end twice), in f32 with the game's operation order, then Vector3.ToSimulationSpace
    (tilt 60) in our Unity-ground (x, z') frame: z' = z + y / tan 60. n = 60: equal to the points
    the recorder dumps from the game (Tutorial, to 6.5e-6)."""
    import numpy as np
    f = np.float32
    tan60 = f(np.tan(f(f(0.017453292) * f(60.0))))
    w = [np.array(p, dtype=f) for p in ctrl]
    out = []
    if not w:
        return out
    d = w[0]
    den = f(n - 1)
    for k in range(1, len(w) - 2, 3):
        t1, t2, e = w[k], w[k + 1], w[k + 2]
        for i in range(n):
            t = f(f(i) / den)
            u = f(f(1) - t)
            tt, uu = f(t * t), f(u * u)
            uuu, ttt = f(uu * u), f(tt * t)
            q = ((d * uuu + ((t1 * uu) * t) * f(3)) + ((t2 * u) * tt) * f(3)) + e * ttt
            out.append((float(q[0]), float(f(q[2] + f(q[1] / tan60)))))
        d = e
    return out


def bezier(pts, n):
    out = []
    for k in range(n + 1):
        t = k / n
        p = list(pts)
        while len(p) > 1:
            p = [((1 - t) * a[0] + t * b[0], (1 - t) * a[1] + t * b[1]) for a, b in zip(p, p[1:])]
        out.append(p[0])
    return out


def main():
    game, key, out = sys.argv[1:4]
    aa = os.path.join(game, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
    env = UnityPy.load(glob.glob(os.path.join(aa, f"map_{key}_*.bundle"))[0])
    # A map bundle is the scene plus its .sharedAssets, whose path ids overlap the scene's; a
    # reference with file id 0 always means the scene.
    objs = {o.path_id: o for o in env.objects if not o.assets_file.name.endswith(".sharedAssets")}
    cache = {}

    def tt(pid):
        if pid not in cache:
            cache[pid] = objs[pid].read_typetree()
        return cache[pid]

    def comp(go, typename):
        for c in go["m_Component"]:
            o = objs.get(c["component"]["m_PathID"])
            if o is not None and o.type.name == typename:
                return c["component"]["m_PathID"]
        return None

    def world(tr_id, local=(0.0, 0.0, 0.0)):
        """World position of `local` expressed in transform tr_id's space."""
        p = local
        while tr_id:
            tr = tt(tr_id)
            s = tr["m_LocalScale"]
            p = (p[0] * s["x"], p[1] * s["y"], p[2] * s["z"])
            p = qrot(tr["m_LocalRotation"], p)
            lp = tr["m_LocalPosition"]
            p = (p[0] + lp["x"], p[1] + lp["y"], p[2] + lp["z"])
            tr_id = tr["m_Father"]["m_PathID"]
        return p

    def world_f32(tr_id, local=(0.0, 0.0, 0.0)):
        """Transform.TransformPoint(local) (local (0,0,0): Transform.position) in f32, per level
        from the point up: p x scale, rotated, + localPosition (exact for identity rotations /
        unit scales; a rotated level: qrot_f32, P-QUATMULVEC). See
        area_point_f32 (P-AREAF32) and node_world (P-PATHF32)."""
        import numpy as np
        f = np.float32
        p = [f(local[0]), f(local[1]), f(local[2])]
        while tr_id:
            tr = tt(tr_id)
            s, q, lp = tr["m_LocalScale"], tr["m_LocalRotation"], tr["m_LocalPosition"]
            p = [p[0] * f(s["x"]), p[1] * f(s["y"]), p[2] * f(s["z"])]
            if not (q["x"] == 0 and q["y"] == 0 and q["z"] == 0 and abs(q["w"]) == 1):
                if os.environ.get("RRBTD6_NO_QUATMULVEC"):
                    p = [f(c) for c in qrot(q, tuple(float(c) for c in p))]
                else:
                    p = qrot_f32(q, p)
            p = [p[0] + f(lp["x"]), p[1] + f(lp["y"]), p[2] + f(lp["z"])]
            tr_id = tr["m_Father"]["m_PathID"]
        return p

    def area_point_f32(tr_id, local):
        """VERIFIED-DECOMP PolygonArea.<BuildPolygons>b__0 @0x18183c9d0 (58.1): an area point is
        Vector3.ToSimulationSpace(Transform.TransformPoint(p), tilt) in f32 (@0x180f670b0:
        sim.y = (-z) - y / tan, tan = (float)Math.Tan(Deg2Rad x 60) = 1.7320509f), returned
        here as (x, -sim.y). Transform.TransformPoint, per level from the point up: p x scale,
        rotated, + localPosition, in f32 (exact for the identity rotations / unit scales of the
        maps' areas; a rotated level keeps the double rotation, rounded to f32). Recording
        pending/engineer/engineer_400 (58.1): a Sentry Expert spiky ball off TreeSectionTopLeft
        at rt 191 bounced 1 ulp off with the old double sums (the header's
        TreeSectionBottomLeft 89.76498 is the f32 value; double gave 89.76497).
        RRBTD6_NO_AREAF32 restores the double computation."""
        import numpy as np
        f = np.float32
        p = world_f32(tr_id, local)
        tan = f(math.tan(float(f(0.017453292519943295) * f(60.0))))
        sim_y = f(-p[2]) - p[1] / tan
        return (float(p[0]), float(-sim_y))

    # The node-list MonoBehaviours, by their MonoScript's path id (the same in every map bundle).
    BEZIER, POLY, CURVED = 3379854572401624756, -7984048801271634057, 4273315148634419817

    def node_kind(go):
        for c in go["m_Component"]:
            co = objs.get(c["component"]["m_PathID"])
            if co is not None and co.type.name == "MonoBehaviour":
                mt = tt(co.path_id)
                sid = mt["m_Script"]["m_PathID"]
                if sid in (BEZIER, POLY, CURVED):
                    return sid, mt
        return None, None

    POINT_SOURCE = -716718477306726954
    LEAK_POINT = 8289038685839505319  # Assets.Scripts.Unity.Map.LeakPoint's MonoScript

    def point_settings(go):
        """PointSource.CreatePointInfo (VERIFIED-DECOMP 58.0 @0x181811170): the GameObject's
        PointSource values, else bloonScale 1, moabScale 1, not invulnerable, speed 1."""
        for c in go["m_Component"]:
            co = objs.get(c["component"]["m_PathID"])
            if co is not None and co.type.name == "MonoBehaviour":
                mt = tt(co.path_id)
                if mt["m_Script"]["m_PathID"] == POINT_SOURCE:
                    return (float(mt.get("bloonScale", 1.0)), float(mt.get("moabScale", 1.0)), bool(mt.get("bloonsInvulnerable", 0)),
                            bool(mt.get("moabsInvulnerable", 0)), float(mt.get("bloonSpeedMultiplier", 1.0)),
                            bool(mt.get("disablePathTargeting", 0)))
        return DEFAULT_SETTINGS

    def sim_point(tr_id):
        import numpy as np
        f = np.float32
        tan60 = f(np.tan(f(f(0.017453292) * f(60.0))))
        p = world(tr_id)
        return (float(f(p[0])), float(f(f(p[2]) + f(f(p[1]) / tan60))))

    def node_world(go):
        """IPointSource.GetPointInfo of a GameObject, Unity world (f32): BezierLineNodes over its
        children's positions (VERIFIED-DECOMP 58.0 @0x181803cc0, 60 steps); PolyLineNodes
        (@0x181811470): each child's own point source, else its position; CurvedLineNodes: the
        PolyLineNodes points through the cubic spline (curved_world)."""
        import numpy as np
        f = np.float32
        tr = tt(comp(go, "Transform"))
        kind, mt = node_kind(go)
        kids = [k["m_PathID"] for k in tr["m_Children"]]
        out = []
        for k in kids:
            g = tt(tt(k)["m_GameObject"]["m_PathID"])
            if node_kind(g)[0] is not None:
                out.extend(node_world(g))
            else:
                # P-PATHF32: a node's Transform.position in f32, level by level, as for the map
                # areas (P-AREAF32); the double sum rounded once was 1 ulp off on 327 of Ascent
                # Path1's 780 points (research/dumps/recordings/Ascent.map recorder dump).
                # RRBTD6_NO_PATHF32: the old double sum.
                wp = world(k) if os.environ.get("RRBTD6_NO_PATHF32") else world_f32(k)
                out.append((np.array(wp, dtype=f), point_settings(g)))
        if kind == BEZIER:
            # (BezierLineNodes.GetPointInfo: its PolyLineNodes points as start, (t1, t2, end)*; a
            # curve's floats lerped from its start's to its end's by k / (n - 1); its flags: the ends'
            # own, between them both ends' (recording dump DarkCastle PathBoss).)
            res = []
            for c in range(0, len(out) - 3, 3):
                s0, s1 = out[c][1], out[c + 3][1]
                seg = bezier_world([out[c][0], out[c + 1][0], out[c + 2][0], out[c + 3][0]])
                n = len(seg)
                for i, q in enumerate(seg):
                    fr = f(f(i) / f(n - 1))
                    fl = (float(lerp_f(s0[0], s1[0], fr)), float(lerp_f(s0[1], s1[1], fr)), float(lerp_f(s0[4], s1[4], fr)))
                    if i == 0:
                        st = (fl[0], fl[1], s0[2], s0[3], fl[2], s0[5])
                    elif i == n - 1:
                        st = (fl[0], fl[1], s1[2], s1[3], fl[2], s1[5])
                    else:
                        st = (fl[0], fl[1], bool(s0[2] and s1[2]), bool(s0[3] and s1[3]), fl[2], bool(s0[5] and s1[5]))
                    res.append((q, st))
            return res
        if kind == CURVED:
            return curved_world(out, int(mt.get("samplesPer100Units", 0)))
        return out

    def node_points(go):
        """Path.get_Def: Vector3.ToSimulationSpace(p, true, 60) of each point, in our (x, z') frame."""
        import numpy as np
        f = np.float32
        tan60 = f(np.tan(f(f(0.017453292) * f(60.0))))
        return [(float(f(q[0])), float(f(f(q[2]) + f(f(q[1]) / tan60))), float(f(q[1])), st) for q, st in node_world(go)]

    path_pts, areas, terrain = [], [], None
    raw_path = []  # ordered child entries, for the engine's exact PathModel build
    # One entry per entrySplitter (a map's separate tracks), with its GameObject's active flag.
    paths = []
    for o in env.objects:
        if o.type.name != "MonoBehaviour":
            continue
        t = tt(o.path_id)
        if "entrySplitter" in t:
            go = tt(t["m_GameObject"]["m_PathID"])
            # VERIFIED-DECOMP MapLoader.GatherMapPaths @0x18180ff20: the map's Path components
            # come from GetComponentsInChildren<Path>() (includeInactive false), so a path under
            # an inactive parent is never a sim path (Castle Revenge's old "Paths" group, its
            # PathSpawner too: recordings rt_0143 / rt_0342 / rt_0675 count the new paths' track
            # only). RRBTD6_NO_PATHHIERARCHY keeps them (P-PATHHIERARCHY).
            if not os.environ.get("RRBTD6_NO_PATHHIERARCHY"):
                fa, inactive = tt(comp(go, "Transform"))["m_Father"]["m_PathID"], False
                while fa:
                    ftr = tt(fa)
                    if not tt(ftr["m_GameObject"]["m_PathID"]).get("m_IsActive", 1):
                        inactive = True
                        break
                    fa = ftr["m_Father"]["m_PathID"]
                if inactive:
                    continue
            root = tt(comp(go, "Transform"))
            path_pts = []
            exact = None if os.environ.get("RRBTD6_OLD_PATHS") else node_points(go)
            for ch in root["m_Children"]:
                cid = ch["m_PathID"]
                c = tt(cid)
                g = tt(c["m_GameObject"]["m_PathID"])
                mbs = []
                for comp_ref in g["m_Component"]:
                    co = objs.get(comp_ref["component"]["m_PathID"])
                    if co is not None and co.type.name == "MonoBehaviour":
                        mt = tt(co.path_id)
                        script = co.assets_file.objects.get(mt["m_Script"]["m_PathID"]) if mt["m_Script"]["m_FileID"] == 0 else None
                        mbs.append({k: v for k, v in mt.items() if not k.startswith("m_")})
                raw_path.append({
                    "name": g["m_Name"], "active": bool(g.get("m_IsActive", 1)),
                    "kind": "Curve" if c["m_Children"] else "LineNode",
                    "world": [list(world(k["m_PathID"])) for k in c["m_Children"]] if c["m_Children"] else [list(world(cid))],
                    "child_names": [tt(tt(k["m_PathID"])["m_GameObject"]["m_PathID"])["m_Name"] for k in c["m_Children"]],
                    "monobehaviours": mbs,
                })
                if c["m_Children"]:
                    ctrl = [world(k["m_PathID"]) for k in c["m_Children"]]
                    # (Every point, a shared end twice, as PolyLineNodes.GetPointInfo lists them;
                    # RRBTD6_OLD_PATHS: the old 16-step sampling.)
                    if os.environ.get("RRBTD6_OLD_PATHS"):
                        seg = bezier([(p[0], p[2]) for p in ctrl], 16)
                        path_pts.extend(seg if not path_pts else seg[1:] if path_pts[-1] == seg[0] else seg)
                    else:
                        path_pts.extend(game_bezier(ctrl))
                else:
                    p = world(cid)
                    if os.environ.get("RRBTD6_OLD_PATHS"):
                        path_pts.append((p[0], p[2]))
                    else:
                        import numpy as np
                        f = np.float32
                        tan60 = f(np.tan(f(f(0.017453292) * f(60.0))))
                        path_pts.append((float(f(p[0])), float(f(f(p[2]) + f(f(p[1]) / tan60)))))
                    g  # node name unused
            # Path component: its splitters (Splitter.paths lists, resolved below). The exit
            # splitter's paths are where bloons go on (Splitter.Rout, round-robin); a path with no
            # entry splitter is a spawn path.
            heights, psets = [], []
            if exact is not None:
                path_pts = [(q[0], q[1]) for q in exact]
                heights = [q[2] for q in exact]
                psets = [q[3] for q in exact]
            # VERIFIED-DECOMP Path.get_Def (58.1 @0x18181fd50): PathModel.leakPoint is the first
            # LeakPoint component in the path's children (GetComponentInChildren, depth first) at
            # Vector3.ToSimulationSpace(its position); Path.CalcPointInfo (@0x1812b2060) sets
            # leakDist to the running path length at the (last) point equal to it, so
            # InitEntryExits' on-map scan is skipped (Dark Dungeons' doors: recorder dump leak
            # 374.61084, not a multiple of 0.01). Written as the point's index ("leak_at");
            # RRBTD6_NO_LEAKPOINT leaves it out.
            leak_at = None
            if exact is not None and not os.environ.get("RRBTD6_NO_LEAKPOINT"):
                def find_leak(tr_id):
                    trd = tt(tr_id)
                    g = tt(trd["m_GameObject"]["m_PathID"])
                    for c in g["m_Component"]:
                        co = objs.get(c["component"]["m_PathID"])
                        if co is not None and co.type.name == "MonoBehaviour" and tt(co.path_id)["m_Script"]["m_PathID"] == LEAK_POINT:
                            return tr_id
                    for k in trd["m_Children"]:
                        r = find_leak(k["m_PathID"])
                        if r is not None:
                            return r
                    return None
                lt = find_leak(comp(go, "Transform"))
                if lt is not None:
                    import numpy as np
                    f = np.float32
                    tan60 = f(np.tan(f(f(0.017453292) * f(60.0))))
                    w = world_f32(lt)
                    lp = (float(f(w[0])), float(f(f(w[2]) + f(f(w[1]) / tan60))), float(f(w[1])))
                    for i, q in enumerate(exact):
                        if (q[0] - lp[0]) ** 2 + (q[1] - lp[1]) ** 2 + (q[2] - lp[2]) ** 2 < 1e-6:
                            leak_at = i
            paths.append({**({"leak_at": leak_at} if leak_at is not None else {}),"name": go["m_Name"], "active": bool(go.get("m_IsActive", 1)) and bool(t.get("isActive", 1)),
                          "points": path_pts, "points_z": heights if any(h != 0.0 for h in heights) else [],
                          "hidden": bool(t.get("isHidden", 0)),
                          # Per point (PointInfo): bloonSpeedMultiplier, bloons- / moabsInvulnerable, disablePathTargeting,
                          # only when some point differs from the defaults.
                          **({"speeds": [q[4] for q in psets], "invuln": [q[2] for q in psets], "moab_invuln": [q[3] for q in psets],
                              "no_target": [q[5] for q in psets]}
                             if any(q != DEFAULT_SETTINGS for q in psets) else {}), "id": o.path_id,
                          "entry_splitter": t["entrySplitter"]["m_PathID"], "exit_splitter": t["exitSplitter"]["m_PathID"]})
        elif "polygons" in t:
            go_tr = comp(tt(t["m_GameObject"]["m_PathID"]), "Transform")
            # One area per Area component: AreaModel.IsPointInside is "inside polygons[0] and in
            # none of the others" (holes; Area.ToModel copies polygons[1..] into the holes array).
            rings = []
            for poly in t["polygons"]:
                if os.environ.get("RRBTD6_NO_AREAF32"):
                    pts = [world(go_tr, (q["x"], q["y"], q["z"])) for q in poly["points"]]
                    # Vector3.ToSimulationSpace(tilt 60): sim.y = -z - y/tan(60). In our Unity-ground
                    # (x, z) frame that is z' = z + y/tan(60), so raised areas (tree blockers sit at
                    # y=100) land where the game puts them.
                    tilt = 1.0 / math.tan(math.radians(60.0))
                    # Area.ToModel: height = transform.position.y. Blocker circles are authored in
                    # sim space (x, sim.y) and used untransformed (GatherMapAreasAndBlockers), so
                    # here z' = -sim.y.
                    rings.append([(p[0], p[2] + p[1] * tilt) for p in pts])
                else:
                    rings.append([area_point_f32(go_tr, (q["x"], q["y"], q["z"])) for q in poly["points"]])
            if rings:
                # Map.areas order (the simulation's list, what ProjectileBlockerCollisionRebound walks):
                # the scene hierarchy's in reverse, depth first by sibling index (recording
                # moab_dart_502_r60's "# area" header lines: TreeSectionBottomLeft, BottomRight,
                # TopRight, Entrance, TopLeft, then PathEdge (4), (3), (2), (5), (1): the exact reverse of
                # the hierarchy), not the asset file's object order.
                def hier_key(tr_id):
                    key = []
                    while tr_id:
                        tr = tt(tr_id)
                        fa = tr["m_Father"]["m_PathID"]
                        if fa:
                            sib = [k["m_PathID"] for k in tt(fa)["m_Children"]]
                            key.append(sib.index(tr_id) if tr_id in sib else 0)
                        else:
                            key.append(tr.get("m_RootOrder", 0))
                        tr_id = fa
                    return list(reversed(key))
                # "id": the Area component's path id, as paths carry theirs: export_map_mechanics.py
                # gives areas their ids from it (names repeat and the scene order differs), and
                # without ids it writes no "logic" (Workshop's / Cargo's MOAB path never opened:
                # 58.1 lives/map_workshop_dart_205_r40 rt 30, MOAB on PathStart instead of MoabRamp).
                areas.append({"type": t["type"], "isBlocker": bool(t["isBlocker"]), "_order": hier_key(go_tr), "id": o.path_id,
                              "name": tt(t["m_GameObject"]["m_PathID"])["m_Name"],
                              "height": world(go_tr)[1],
                              "renderHeightOffset": t.get("renderHeightOffset", 0.0),
                              "isInputBlocking": bool(t.get("isInputBlocking", 0)),
                              "isDisabled": bool(t.get("isDisabled", 0)),
                              "blockers": [(c["position"]["x"], -c["position"]["y"], c["radius"])
                                           for c in (t.get("blockerCircles") or [])] if t["isBlocker"] else [],
                              "points": rings[0], "holes": rings[1:]})

    areas.sort(key=lambda a: a["_order"], reverse=True)
    for a in areas:
        a.pop("_order", None)

    # Terrain: the largest GameObject whose renderer uses the *TerrainTexture material (props
    # such as Workshop's chutes share it).
    # Its mesh usually lives in another bundle (resolved through the CAB index).
    # Some maps (Sanctuary, Infernal, ...) have no "*Terrain*" texture in their bundle: then
    # there's no 2D terrain image (the renderer uses the 3D scene and the game's world bounds).
    tex_obj = next((o for o in env.objects if o.type.name == "Texture2D" and "Terrain" in o.read().m_Name), None)
    tex_name = tex_obj.read().m_Name if tex_obj else None
    cab_index = json.load(open(os.path.normpath(os.path.join(out, "..", "cab_index.json"))))
    candidates = []
    for o in env.objects if tex_obj else []:
        if o.type.name != "MeshRenderer":
            continue
        af = o.assets_file
        r = o.read_typetree()
        mats = []
        for mref in r["m_Materials"]:
            if mref["m_FileID"] == 0:
                mo = af.objects.get(mref["m_PathID"])
            else:
                mo = None
                ext = af.externals[mref["m_FileID"] - 1].path.split("/")[-1]
                for f2 in env.files.values():
                    for sub in getattr(f2, "files", {}).values():
                        if getattr(sub, "name", "") == ext:
                            mo = sub.objects.get(mref["m_PathID"])
            if mo is not None and mo.type.name == "Material":
                mats.append(mo.read_typetree()["m_Name"])
        if tex_name not in mats:
            continue
        go = af.objects[r["m_GameObject"]["m_PathID"]].read_typetree()
        mf = next(af.objects[c["component"]["m_PathID"]] for c in go["m_Component"]
                  if af.objects[c["component"]["m_PathID"]].type.name == "MeshFilter")
        ref = mf.read_typetree()["m_Mesh"]
        # cab_index.json's keys are lower case.
        cab = af.externals[ref["m_FileID"] - 1].path.split("/")[-1].lower() if ref["m_FileID"] else None
        if cab is not None and cab not in cab_index:
            # A built-in mesh (Castle Revenge's scrolling terrain plane): no fixed terrain
            # rectangle; the renderer uses the 3D scene and the world bounds.
            break
        else:
            env2 = UnityPy.load(os.path.join(aa, cab_index[cab])) if cab else env
            # The mesh in that CAB file (path ids repeat across a bundle's files).
            files2 = [sub for f2 in env2.files.values() for nm, sub in getattr(f2, "files", {}).items()
                      if hasattr(sub, "objects") and (cab is None or nm == cab)]
            if cab is None:
                mesh_obj = af.objects[ref["m_PathID"]]
            else:
                mesh_obj = next((sub.objects[ref["m_PathID"]] for sub in files2 if ref["m_PathID"] in sub.objects),
                                None) or next(o2 for o2 in env2.objects if o2.path_id == ref["m_PathID"])
            mesh = mesh_obj.read_typetree()
            from UnityPy.helpers.MeshHelper import MeshHandler
            mh = MeshHandler(mesh_obj.read())
            mh.process()
            us = [u[0] for u in mh.m_UV0]
            vs = [u[1] for u in mh.m_UV0]
            uv_rect = (min(us), min(vs), max(us), max(vs))
            c, e = mesh["m_LocalAABB"]["m_Center"], mesh["m_LocalAABB"]["m_Extent"]
        tr = comp(go, "Transform")
        a = world(tr, (c["x"] - e["x"], c["y"], c["z"] - e["z"]))
        b = world(tr, (c["x"] + e["x"], c["y"], c["z"] + e["z"]))
        candidates.append({"min": (min(a[0], b[0]), min(a[2], b[2])), "max": (max(a[0], b[0]), max(a[2], b[2])),
                           "mesh": mesh["m_Name"], "object": go["m_Name"], "uv_rect": uv_rect})
    area = lambda t: (t["max"][0] - t["min"][0]) * (t["max"][1] - t["min"][1])
    terrain = max(candidates, key=area) if candidates else None
    # Smaller than the play area (300 x 232): a prop that shares the texture, not the ground.
    if terrain and area(terrain) < 300 * 232:
        print("terrain candidate too small, none used:", terrain["object"])
        terrain = None
    d = os.path.join(out, key)
    os.makedirs(d, exist_ok=True)
    tex = tex_obj.read() if tex_obj else None
    if tex is not None:
        img = tex.image
        if terrain and "uv_rect" in terrain:
            # Crop to the part of the texture the terrain mesh shows (v is bottom-up).
            u0, v0, u1, v1 = terrain["uv_rect"]
            W, H = img.size
            img = img.crop((round(u0 * W), round((1 - v1) * H), round(u1 * W), round((1 - v0) * H)))
        img.convert("RGB").save(os.path.join(d, "terrain.png"))
    # Order the paths as GetComponentsInChildren would: depth-first over the transform
    # hierarchy (children in m_Children order), roots in object order.
    order, stack = {}, []
    for o in env.objects:
        if o.type.name == "Transform":
            tr = tt(o.path_id)
            if not tr.get("m_Father", {}).get("m_PathID"):
                stack.append(o.path_id)
    roots = list(stack)
    def visit(tid):
        order[tid] = len(order)
        for ch in tt(tid).get("m_Children", []):
            if ch["m_PathID"] in objs:
                visit(ch["m_PathID"])
    for r in roots:
        visit(r)
    for q in paths:
        go = tt(tt(q["id"])["m_GameObject"]["m_PathID"])
        q["_order"] = order.get(comp(go, "Transform"), 1 << 30)
    paths.sort(key=lambda q: q.pop("_order"))

    def splitter_paths(sid):
        if not sid or sid not in objs:
            return []
        return [r["m_PathID"] for r in tt(sid).get("paths", []) if r.get("m_PathID")]
    for q in paths:
        q["entry"] = splitter_paths(q["entry_splitter"])
        q["exit"] = splitter_paths(q["exit_splitter"])
    # "path" stays the first active track (single-track readers); "paths" has them all.
    path_pts = next((q["points"] for q in paths if q["active"]), paths[0]["points"] if paths else [])
    length = sum(math.dist(a, b) for a, b in zip(path_pts, path_pts[1:]))
    # MapLoader.GatherMapBaseArea (VERIFIED-DECOMP 58.2 @0x18180ee00): the world-sized BaseArea is the
    # scene's BaseArea component's type, else land (2). Water on Erosion, Cargo, Peninsula...: a tower
    # left on it when Map.DestroyArea removes its platform is sold (recordings mortar_0xx, 58.2).
    BASE_AREA = -2594866490774849352  # Assets.Scripts.Unity.Map.BaseArea's MonoScript
    base_type = 2
    for o in objs.values():
        if o.type.name == "MonoBehaviour":
            mt = tt(o.path_id)
            if mt["m_Script"]["m_PathID"] == BASE_AREA:
                base_type = int(mt["type"])
                break
    json.dump({"key": key, "raw_path": raw_path, "path": path_pts, "paths": paths, "path_length": length, "areas": areas, "terrain": terrain,
               "terrain_size": [tex.m_Width, tex.m_Height] if tex else [0, 0], "base_type": base_type}, open(os.path.join(d, "map.json"), "w"), indent=0)
    print(f"{key}: {len(paths)} paths ({sum(q['active'] for q in paths)} active), first {len(path_pts)} pts, length {length:.1f}; {len(areas)} areas; terrain {terrain}")

    return env


if __name__ == "__main__":
    main()

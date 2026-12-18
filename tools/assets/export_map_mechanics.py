"""Everything a map scene does beyond its geometry, into local_extracted/maps/<key>/mechanics.json:
removeables (obstacles bought off the map), MapEvents with their triggers and actions, clickable
items, splitter rules, area buffs, and the scripts that animate props.

    python -I export_map_mechanics.py <game dir> <out dir (maps)> <map key> [...]

Generic on purpose: every game script on the map, with its serialized fields as the game has them,
so wiring a mechanic up needs no new export. A reference becomes
    {"go": id}             a GameObject in "nodes",
    {"comp": id}           a script in "components",
    {"type": "AnimationClip", "name": ...}   any other asset of the scene, by name, or
    {"file": cab, "id": path id, "name": ...}   an asset of another bundle (name when loaded).
Positions are Unity world space, as export_map.py's. Proprietary data: local use only.
"""
import glob
import json
import math
import os
import sys

import UnityPy

GAME, OUT, *KEYS = sys.argv[1:]
# GameObject id -> its Transform's world (pos, rot, scale) as computed, unrounded (node() fills it).
RAW_WORLD = {}
AA = os.path.join(GAME, "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64", "Full")
# Serialized by Unity for every MonoBehaviour; nothing of the game's.
BOILERPLATE = {"m_ObjectHideFlags", "m_CorrespondingSourceObject", "m_PrefabInstance", "m_PrefabAsset",
               "m_EditorHideFlags", "m_GeneratorAsset", "m_Script", "m_EditorClassIdentifier", "m_Name",
               "m_GameObject", "m_Enabled"}
# Unity's own UI and text, and per-point data map.json already has.
SKIP_PREFIX = ("UnityEngine.", "TMPro.")
SKIP = {"Assets.Scripts.Unity.Map.PathPointInfo", "Assets.Scripts.Unity.Map.CurvedLineNodes",
        "Assets.Scripts.Unity.Map.PolyLineNodes", "Assets.Scripts.Unity.Map.BezierLineNodes"}
# Named assets worth a name in the file (a part's texture or mesh is the model export's).
NAMED = {"AnimationClip", "AudioClip", "Sprite", "Texture2D", "Material", "Mesh", "AnimatorController",
         "AnimatorOverrideController"}


def monoscripts():
    names = {}
    for f in glob.glob(os.path.join(AA, "*monoscripts*.bundle")):
        for o in UnityPy.load(f).objects:
            if o.type.name == "MonoScript":
                s = o.read()
                names[o.path_id] = (s.m_Namespace + "." if s.m_Namespace else "") + s.m_ClassName
    return names


def is_pptr(v):
    return isinstance(v, dict) and set(v) == {"m_FileID", "m_PathID"}


def qmul(a, b):
    return (a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2])


def qrot(q, v):
    u = q[:3]
    t = (2 * (u[1] * v[2] - u[2] * v[1]), 2 * (u[2] * v[0] - u[0] * v[2]), 2 * (u[0] * v[1] - u[1] * v[0]))
    return (v[0] + q[3] * t[0] + u[1] * t[2] - u[2] * t[1],
            v[1] + q[3] * t[1] + u[2] * t[0] - u[0] * t[2],
            v[2] + q[3] * t[2] + u[0] * t[1] - u[1] * t[0])


def short(c):
    return c["type"].rsplit(".", 1)[-1]


def ids(field):
    return [r["comp"] for r in field or [] if r and "comp" in r]


def comp_id(field):
    return (field or {}).get("comp")


def under(go, root, nodes):
    while go in nodes:
        if go == root:
            return True
        go = nodes[go]["parent"]
    return False


def scene_path(go, nodes):
    """A GameObject's scene path ("Map/Environment/..."), as export_map_motion.py's rigs name theirs."""
    names = []
    while go in nodes:
        names.append(nodes[go]["name"])
        go = nodes[go]["parent"]
    return "/".join(reversed(names))


def active_in_hierarchy(go, nodes):
    while go in nodes:
        if not nodes[go].get("active", True):
            return False
        go = nodes[go]["parent"]
    return True


def world_pos(nodes, go):
    """A scene object's world position: its local position through its parents' scale and rotation
    (quaternion x, y, z, w)."""
    def rot(q, v):
        x, y, z, w = q
        tx, ty, tz = 2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])
        return [v[0] + w * tx + y * tz - z * ty, v[1] + w * ty + z * tx - x * tz, v[2] + w * tz + x * ty - y * tx]
    get = lambda g: nodes.get(g, nodes.get(str(g)))
    n = get(go)
    if n is None:
        return [0.0, 0.0, 0.0]
    p = list(n["pos"])
    k = n.get("parent")
    while k is not None and get(k) is not None:
        par = get(k)
        p = [p[i] * par["scale"][i] for i in range(3)]
        p = rot(par["rot"], p)
        p = [p[i] + par["pos"][i] for i in range(3)]
        k = par.get("parent")
    return p


def euler_quat(e):
    """Quaternion.Euler (degrees; Unity's Z, then X, then Y): [x, y, z, w]."""
    import math
    def axis(i, deg):
        q = [0.0, 0.0, 0.0, math.cos(math.radians(deg) / 2)]
        q[i] = math.sin(math.radians(deg) / 2)
        return q
    def mul(a, b):
        ax, ay, az, aw = a
        bx, by_, bz, bw = b
        return [aw * bx + ax * bw + ay * bz - az * by_, aw * by_ - ax * bz + ay * bw + az * bx,
                aw * bz + ax * by_ - ay * bx + az * bw, aw * bw - ax * bx - ay * by_ - az * bz]
    return mul(mul(axis(1, e["y"]), axis(0, e["x"])), axis(2, e["z"]))


def world_pose(go, nodes):
    """The GameObject's world position and rotation ([x, y, z, w]) from mechanics.json's local
    pos / rot / scale chain."""
    def qmul(a, b):
        ax, ay, az, aw = a
        bx, by_, bz, bw = b
        return [aw * bx + ax * bw + ay * bz - az * by_, aw * by_ - ax * bz + ay * bw + az * bx,
                aw * bz + ax * by_ - ay * bx + az * bw, aw * bw - ax * bx - ay * by_ - az * bz]
    def rotate(q, v):
        r = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]])
        return r[:3]
    pos, rot = [0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]
    while go in nodes:
        n = nodes[go]
        sc = n.get("scale", [1.0, 1.0, 1.0])
        pos = [a + b for a, b in zip(rotate(n.get("rot", [0, 0, 0, 1]), [pos[i] * sc[i] for i in range(3)]), n.get("pos", [0, 0, 0]))]
        rot = qmul(n.get("rot", [0, 0, 0, 1]), rot)
        go = n.get("parent")
    return pos, rot


def sold_scripts(c, display, components, by, nodes):
    """Removeable `c`'s OnRemoveableSold scripts: those on its removeableObject or below it, then the
    unity actions of MapEvents with a RemoveableSoldTrigger naming it. (Peninsula's surfer and splash
    sit on children of the removeableObject; how the game reaches them is not decompiled, but recording
    obstacle_buy_peninsula shows both.)"""
    out = [s for s in components if display is not None and under(s["go"], display, nodes) and short(s).endswith("OnRemoveableSold")]
    for e in components:
        if short(e) != "MapEvent":
            continue
        if not any(t in by and short(by[t]) == "RemoveableSoldTrigger" and comp_id(by[t]["fields"].get("removeable")) == c["id"]
                   for t in ids(e["fields"].get("triggers"))):
            continue
        out += [by[a] for a in ids(e["fields"].get("unityActions")) if a in by and short(by[a]).endswith("OnRemoveableSold") and by[a] not in out]
    return out


def sold_display(c, scripts, components, nodes, key):
    """The removeable's display-side sale scripts on its removeableObject (OnRemoveableSold, Unity
    map scripts; the sim has already destroyed it): "sold_anims" (PlayAnimationOnRemoveableSold:
    PerformAction @0x181829630 activates its animationPrefab in place, sets the world position and
    Euler rotation, plays its PlayableAnimatorSimple from 0; Update @0x181829ad0 deactivates it once
    clipLength has passed) and "sold_fx" (PlayEffectOnRemoveableSold: its effectPrefab, exported by
    export_particles.py's scene job as map_<key>_fx<component id>, after its delay). `scripts`: the
    removeable's OnRemoveableSold scripts (on its removeableObject, or unity actions of a MapEvent
    with its RemoveableSoldTrigger: MapEvent.Trigger @0x1812c68e0 performs them). Placement: the
    authored position / rotation, or with useGameObjectPosition the script's own GameObject's world
    position and rotation (PlayAnimationOnRemoveableSold.PerformAction @0x181829630,
    PlayEffectOnRemoveableSold.PerformAction @0x181829e60). Only an animationPrefab inactive in the
    scene (used in place, not instantiated) is exported."""
    def path(go):
        names = []
        while go is not None and go in nodes:
            names.append(nodes[go]["name"])
            go = nodes[go].get("parent")
        return "/".join(reversed(names))
    anims, fx = [], []
    for s in scripts:
        f, k = s["fields"], short(s)
        if f.get("useGameObjectPosition"):
            pos, rot = world_pose(s["go"], nodes)
        else:
            pos = [f["position"][a] for a in "xyz"] if f.get("position") else None
            rot = euler_quat(f["rotation"]) if f.get("rotation") else None
        if k == "PlayAnimationOnRemoveableSold":
            go = (f.get("animationPrefab") or {}).get("go")
            if go in nodes and not nodes[go].get("active", True):
                anims.append({"path": path(go), "pos": pos, "rot": rot, "length": f.get("clipLength", 0.0)})
        elif k == "PlayEffectOnRemoveableSold" and f.get("effectPrefab"):
            fx.append({"effect": f"map_{key}_fx{s['id']}", "pos": pos, "rot": rot, "delay": f.get("delay", 0.0)})
    # PlaySoundOnRemoveableSold -> its PlayInteractableAudio: audioClips[i] plays audioDelays[i] s
    # after the sale (clips as {"file", "id"}; export_audio.py names them into audio/map_sounds.json).
    by_id = {x["id"]: x for x in components}
    sounds = []
    for s in scripts:
        if short(s) != "PlaySoundOnRemoveableSold":
            continue
        a = by_id.get(((s["fields"].get("playInteractableAudio") or {}).get("comp")))
        if a is None:
            continue
        clips, delays = a["fields"].get("audioClips") or [], a["fields"].get("audioDelays") or []
        for i, clip in enumerate(clips):
            if clip and "file" in clip:
                sounds.append({"file": clip["file"], "id": clip["id"], "delay": delays[i] if i < len(delays) else 0.0})
    return {**({"sold_anims": anims} if anims else {}), **({"sold_fx": fx} if fx else {}),
            **({"sold_sounds": sounds} if sounds else {})}


def created(scripts, parts, nodes):
    """CreateObjectOnRemoveableSold: "show" (the map model's parts below its obj) and "show_delay"."""
    makers = [s for s in scripts if short(s) == "CreateObjectOnRemoveableSold" and (s["fields"].get("obj") or {}).get("go")]
    show = [i for i, g in enumerate(parts) if g and any(under(g, s["fields"]["obj"]["go"], nodes) for s in makers)]
    return {"show": show, "show_delay": max(s["fields"].get("delay") or 0.0 for s in makers)} if show else {}


def map_logic(by, components, nodes, parts, key=""):
    """map.json's "logic": removeables and map events (renderer/src/map_logic.rs). A trigger or action
    the runtime doesn't have is left out, so an event with only such triggers never fires."""
    areas = [c for c in components if short(c) == "Area"]
    removeables = []
    for c in components:
        if short(c) != "Removeable":
            continue
        f = c["fields"]
        display = (f.get("removeableObject") or {}).get("go")
        scripts = sold_scripts(c, display, components, by, nodes)
        hiders = [h for h in scripts if short(h) == "HideObjectOnRemoveableSold"]
        hide = [(h["fields"].get("obj") or {}).get("go") for h in hiders]
        roots = [g for g in hide if g] or ([display] if display else [])
        # No display of its own: what its sold event animates away. STAND-IN until prop clips play:
        # it just goes.
        if not roots:
            sold = [e for e in components if short(e) == "MapEvent" and any(
                comp_id(by[t]["fields"].get("removeable")) == c["id"] for t in ids(e["fields"].get("triggers")) if t in by)]
            for e in sold:
                for a in ids(e["fields"].get("unityActions")):
                    target = by[a]["fields"].get("anim") or by[a]["fields"].get("animator") if a in by else None
                    if target and target.get("go"):
                        roots.append(target["go"])
        removeables.append({"id": c["id"], "name": f.get("menuName") or nodes[c["go"]]["name"], "cost": f.get("removealCost", 0),
                            "active": bool(f.get("isActive")), "destroy_area": bool(f.get("destroyArea")),
                            "areas": [a["id"] for a in areas if under(a["go"], c["go"], nodes)],
                            "hide": [i for i, g in enumerate(parts) if g and any(under(g, r, nodes) for r in roots)],
                            # HideObjectOnRemoveableSold.delay: a display-side wait (WaitUntilHide; the
                            # sim's Map.SellRemoveable @0x180f5e810 destroys the removeable at once).
                            "hide_delay": max([h["fields"].get("delay") or 0.0 for h in hiders] or [0.0]),
                            # The panel's text: Removeable.textKey ("Build Map Object" = "Build for
                            # ${0}" on High Finance), else "Removable Cost" (recording
                            # obstacle_buy_highfinance).
                            **({"text_key": f["textKey"]} if f.get("textKey") else {}),
                            # CreateObjectOnRemoveableSold: its obj (inactive in the scene, exported
                            # "inactive") shown `delay` s after the sale (High Finance's BuildingDone).
                            **created(scripts, parts, nodes),
                            **sold_display(c, scripts, components, nodes, key)})

    def trigger(t):
        k, f = short(t), t["fields"]
        if k == "AfterRoundTrigger":
            return {"kind": "AfterRound", "round": f["round"], "nth": f["everyNthRound"], "primes": bool(f["usePrimeNumbers"]),
                    "missed": bool(f.get("triggerOnceIfRoundMissed", 0))}
        if k == "StartRoundTrigger":
            return {"kind": "StartRound", "round": f["round"], "nth": f["everyNthRound"], "primes": bool(f["usePrimeNumbers"]),
                    "from_start": bool(f["countFromStartRound"])}
        if k == "SimTimeElapsedTrigger":
            return {"kind": "SimTime", "frames": round(f["time"] * 60), "round_time": bool(f["useRoundTime"])}
        if k == "LivesLowerThanTrigger":
            return {"kind": "LivesLower", "lives": f["lives"], "percent": f["percent"] if f["usePercent"] else None}
        if k in ("StartMapTrigger", "OnMapCreatedTrigger"):
            return {"kind": "StartMap"}
        if k == "PreBloonSpawnTrigger":
            return {"kind": "PreBloonSpawn", "tag": f["bloonTag"]}
        if k == "RemoveableSoldTrigger" and comp_id(f.get("removeable")):
            return {"kind": "RemoveableSold", "id": comp_id(f["removeable"])}
        if k == "OnMapLoadedWithActiveRegenRemovableTrigger":
            # HYPOTHESIS P-REGENLOAD (map_logic.rs): at a new game's start, with
            # applyActionsWhenInactiveOnLoad and no RegenRemovable active, its event runs.
            return {"kind": "RegenLoad", "apply_inactive": bool(f.get("applyActionsWhenInactiveOnLoad"))}
        if k == "InteractableClickTrigger" and comp_id(f.get("interactableClick")) in by:
            # The name Map.InteractableClicked gets: the InteractableClick's GameObject's.
            return {"kind": "Click", "name": nodes[by[comp_id(f["interactableClick"])]["go"]]["name"],
                    "cd": round(f.get("cooldownDuration", 0) * 60)}
        if k == "InteractableClickSequenceTrigger" and comp_id(f.get("interactableClickSequence")) in by:
            return {"kind": "Click", "name": nodes[by[comp_id(f["interactableClickSequence"])]["go"]]["name"], "cd": 0}
        if k == "TowerPlacedTrigger":
            # CheckTower (VERIFIED-DECOMP 58.2 @0x1812d0940), on OnTowerCreated / Upgraded / Mutated:
            # the tower's baseId is towerId (any when empty), each of its tiers >= tiers[i], and it
            # is mutated by one of mutatorIds (all of them with mustIncludeAllMutators; none listed:
            # any tower). Luminous Cove's cave: one Mermonkey of each tier-5 path.
            return {"kind": "TowerPlaced", "tower": f.get("towerId") or "", "tiers": list(f.get("tiers") or []),
                    "mutators": list(f.get("mutatorIds") or []), "all_mutators": bool(f.get("mustIncludeAllMutators"))}
        if k == "RepeatableTrigger" and comp_id(f.get("triggeredBy")):
            # Init (@0x1812cb3e0): fires on its RegenRemovable's OnRemoved (a sale).
            return {"kind": "RegenRemoved", "id": comp_id(f["triggeredBy"])}
        return None

    def actions(refs, depth=0):
        out = []
        for i in refs:
            a = by.get(i)
            if a is None:
                continue
            k, f = short(a), a["fields"]
            if k == "PathActiveAction" and comp_id(f.get("path")):
                out.append({"kind": "Path", "id": comp_id(f["path"]), "active": bool(f["setActiveToo"])})
            elif k in ("DestroyAreaAction", "CreateAreaAction") and comp_id(f.get("area")):
                out.append({"kind": "Area", "ids": [comp_id(f["area"])], "create": k.startswith("Create")})
            elif k in ("DestroyAreasAction", "CreateAreasAction"):
                out.append({"kind": "Area", "ids": ids(f.get("areas")), "create": k.startswith("Create")})
            elif k == "RemovableActiveAction" and comp_id(f.get("removeable")):
                out.append({"kind": "Removeable", "id": comp_id(f["removeable"]), "active": bool(f["setActiveToo"])})
            elif k == "SellRemoveableAction" and comp_id(f.get("removeable")):
                out.append({"kind": "Sell", "id": comp_id(f["removeable"])})
            elif k == "MapEventActiveAction" and comp_id(f.get("mapEvent")):
                out.append({"kind": "Event", "id": comp_id(f["mapEvent"]), "active": bool(f["setToActive"])})
            elif k == "RotateAreaAction" and comp_id(f.get("area")) in by:
                # The area's pivotPoint object (world, clone frame: x, Unity z), else its own origin.
                area = by[comp_id(f["area"])]
                pg = (area["fields"].get("pivotPoint") or {}).get("go")
                wp = world_pos(nodes, pg if pg is not None else area["go"])
                out.append({"kind": "RotateArea", "id": a["id"], "area": area["id"], "rotation": f["rotation"],
                            "duration": f["duration"], "pivot": [wp[0], wp[2]]})
            elif k == "CycleAreasAction":
                # roundsPerRotate 0 in the scene; the model divides by it, so taken as 1.
                out.append({"kind": "CycleAreas", "ids": ids(f.get("areas")), "invert": bool(f.get("invert")),
                            "from_start": bool(f.get("fromStartingRound")), "per": max(1, int(f.get("roundsPerRotate") or 0))})
            elif k == "DarkDungeonsFireTriggerAction":
                # DarkDungeonsStatueModel.OnFireActivated: the statue notes the fire's real time.
                out.append({"kind": "StatueFire", "fire": f.get("fire", 0), "duration": f.get("activationDuration", 0.0)})
            elif k == "SetRegenRemovableActiveAction" and comp_id(f.get("regenRemovable")):
                out.append({"kind": "RegenActive", "id": comp_id(f["regenRemovable"]), "active": bool(f.get("isActive"))})
            elif k == "SetAreaActiveAction" and comp_id(f.get("area")):
                # PerformAction (VERIFIED-DECOMP @0x180f8e530): the area's Area.isActive (+0xa4) =
                # isActive (Polyphemus's EyeClickArea, off from the map's start: the water placeable).
                out.append({"kind": "AreaActive", "id": comp_id(f["area"]), "active": bool(f.get("isActive"))})
            elif k == "SuspendTowersOnAreaAction" and comp_id(f.get("area")):
                # PerformAction (VERIFIED-DECOMP 58.2 @0x1812cfcf0): Tower.Suspend / Unsuspend
                # (isUnsuspendAction) for the towers whose areaPlacedOn is the area (Polyphemus's
                # Water while the eye is open).
                out.append({"kind": "Suspend", "area": comp_id(f["area"]), "unsuspend": bool(f.get("isUnsuspendAction"))})
            elif k == "ToggleSplitterAction":
                # PerformAction (VERIFIED-DECOMP @0x180f90c00): Map.TogglePathSplitter (only
                # ToggleSplitters: Ancient Portal's), Map.ChangePathActiveness on for each of
                # pathsToActivate then off for each of pathsToDeactivate, the active paths worked
                # out again, then Tower.UpdateThrowCache for every tower.
                out += [{"kind": "Path", "id": p, "active": True} for p in ids(f.get("pathsToActivate"))]
                out += [{"kind": "Path", "id": p, "active": False} for p in ids(f.get("pathsToDeactivate"))]
                out.append({"kind": "ThrowCache"})
            elif k == "EnablePathTargetZoneAction":
                out.append({"kind": "EnableTargetZone", "id": a["id"]})
            elif k == "MovingPlatformAction":
                out.append({"kind": "MovingPlatform", "id": a["id"]})
            elif (k == "EmitProjectileAction" and comp_id(f.get("projectile")) in by and comp_id(f.get("emission")) in by
                  and (f.get("position") or {}).get("go") is not None):
                # EmitProjectileAction.get_Def (VERIFIED-DECOMP @0x181823e20): the position object's
                # Transform.position as (x, -z, y) (here the clone frame's x, z and the height);
                # the model's delayFrames = (int)(delay x 60) (ctor @0x181481a50). The projectile
                # and emission models are game.json's "map_projectiles" ["<key>:<id>"]
                # (build_game_data.py, from this scene's authoring components).
                # (A node's "pos" is already its world position (node(): world(tid)); world_pos
                # would add the parents' again: Castle Revenge's EngineEject objects sit under two
                # x -5 parents, and the engine's projectiles start at x -121 in
                # map_castlerevenge_engine_tw.)
                pn = nodes.get(f["position"]["go"]) or nodes.get(str(f["position"]["go"])) or {}
                # (Unrounded when exporting from the scene: map_ravine_sword_tw's sword starts at
                # x 40.214775, the node's 4-place 40.2148.)
                wp = list(RAW_WORLD[f["position"]["go"]][0]) if f["position"]["go"] in RAW_WORLD else pn.get("pos", [0.0, 0.0, 0.0])
                out.append({"kind": "Emit", "proj": f"{key}:{a['id']}", "pos": [wp[0], wp[2]], "z": wp[1],
                            "delay": int(f.get("delay", 0.0) * 60), "set_dir": bool(f.get("setDirection")),
                            "rot": f.get("emitRotationDegrees", 0.0), "priority": f.get("targetPriority") or "",
                            "range": f.get("targetRange", 0.0)})
            elif k == "TriggerMapActionsAction" and depth < 8 and comp_id(f.get("mapActions")) in by:
                out += actions(ids(by[comp_id(f["mapActions"])]["fields"].get("actions")), depth + 1)
        return out

    # Tappable props only turned on by events: every EnableGameObjectAction over the click's
    # GameObject has turnOn, no turnOff, delay 0. HYPOTHESIS P-CLICKGATE (map_logic.rs): such a prop
    # starts untappable (EnableGameObjectAction.SetToOriginalState @0x181824200 sets a turnOn
    # action's objects inactive; mapmech_luminouscove_*: "# mapitem click DoorClick ... active 0"),
    # until an event runs one of those actions. gated_on: action id -> click names.
    click_gos = {c["go"]: nodes[c["go"]]["name"] for c in components if short(c) == "InteractableClick"}
    over = {}
    for c in components:
        if short(c) == "EnableGameObjectAction":
            gos = [g["go"] for g in c["fields"].get("gameObjects") or [] if g and "go" in g]
            for cg in click_gos:
                if any(under(cg, g, nodes) for g in gos):
                    over.setdefault(cg, []).append(c)
    gated_on = {}
    gated = set()
    for cg, acs in over.items():
        if all(a["fields"].get("turnOn") and not a["fields"].get("turnOff") and not a["fields"].get("delay") for a in acs):
            gated.add(click_gos[cg])
            for a in acs:
                gated_on.setdefault(a["id"], []).append(click_gos[cg])
    events = []
    for c in components:
        if short(c) != "MapEvent":
            continue
        f = c["fields"]
        triggers = [t for t in (trigger(by[i]) for i in ids(f.get("triggers")) if i in by) if t]
        acts = actions(ids(f.get("actions")))
        # PlayMusicUnityAction.PerformAction (VERIFIED-DECOMP @0x1814c2da0):
        # InGameMusicFactory.SwitchNewMusicTrack(newMusicTrack.id) (Skull Peak's eruption).
        for u in ids(f.get("unityActions")):
            if u in by and short(by[u]) == "PlayMusicUnityAction" and (by[u]["fields"].get("newMusicTrack") or {}).get("music"):
                acts.append({"kind": "Music", "id": by[u]["fields"]["newMusicTrack"]["music"]})
        # EnableGameObjectAction.PerformAction / ShowGameObjects (VERIFIED-DECOMP 58.2 @0x181824100,
        # @0x1818242c0): with delay 0, its gameObjects SetActive(turnOn) at once; a tappable prop
        # under one can then be tapped (SimRecorder taps only isActiveAndEnabled handlers).
        for u in ids(f.get("unityActions")):
            for name in gated_on.get(u, []):
                acts.append({"kind": "ClickActive", "name": name, "active": True})
        # PlayAnimationAction (VERIFIED-DECOMP 58.2): PerformAction (@0x181829480, from
        # MapEvent.Trigger -> MapEventModel.PerformActions) is anim.SetTrigger(triggerLabel);
        # GotoPostAction (@0x1818293f0, from MapEvent.PostTrigger -> GotoPostActions: CheckIfTriggered
        # at UnityToSimulation.MatchReady) is SetTrigger(postTriggerLabel); empty labels do nothing.
        # Only the renderer reads it (map_motion.rs Driver); the simulation does nothing with it.
        for u in ids(f.get("unityActions")):
            a = by.get(u)
            if a is None or short(a) != "PlayAnimationAction":
                continue
            af = a["fields"]
            go = (af.get("anim") or {}).get("go")
            if go is None or go not in nodes or not (af.get("triggerLabel") or af.get("postTriggerLabel")):
                continue
            acts.append({"kind": "Anim", "id": a["id"], "path": scene_path(go, nodes),
                         "trigger": af.get("triggerLabel") or "", "post": af.get("postTriggerLabel") or ""})
        # CycleAnimationsAction (VERIFIED-DECOMP 58.2 PerformAction @0x181823450 / GotoPostAction
        # @0x181823330): index (currentRound [- startRound] - 1) / Max(1, roundsPerRotate); a new
        # index SetTriggers triggerLabels[i % n] (post: postTriggerLabels) on animations[i % m];
        # currentRound from MapLoader.UpdateRound (map_logic.rs Action::CycleAnim). A null Animator
        # stays null (the game throws there: nothing plays).
        for u in ids(f.get("unityActions")):
            a = by.get(u)
            if a is None or short(a) != "CycleAnimationsAction":
                continue
            af = a["fields"]
            paths = [scene_path(x["go"], nodes) if isinstance(x, dict) and x.get("go") in nodes else None
                     for x in af.get("animations") or []]
            acts.append({"kind": "CycleAnim", "id": a["id"], "paths": paths, "triggers": af.get("triggerLabels") or [],
                         "posts": af.get("postTriggerLabels") or [], "from_start": bool(af.get("fromStartingRound")),
                         "per": int(af.get("roundsPerRotate") or 0)})
        if triggers and acts:
            events.append({"id": c["id"], "once": bool(f["oneTimeEvent"]), "all": bool(f["allTriggersRequired"]),
                           "active": not f["inactiveByDefault"], "triggers": triggers, "actions": acts})
    # EnablePathTargetZoneAction (EnablePathTargetZone @0x180f7c900): the path segments whose point
    # is within `range` of its object become targetable (canTargetSegment); enableOnInit ones at
    # the map's start (Mushroom Grotto: the track is dark, disablePathTargeting, till lit).
    zones = []
    for c in components:
        if short(c) == "EnablePathTargetZoneAction":
            wp = world_pos(nodes, c["go"])
            zones.append({"id": c["id"], "pos": [wp[0], wp[2]], "range": c["fields"].get("range", 0.0),
                          "init": bool(c["fields"].get("enableOnInit"))})
    out = {"removeables": removeables, "events": events}
    # MovingPlatformAction (Sanctuary): its areas, triggerNumToStateNum / stateTimes, the x / z
    # position and y rotation AnimationCurves as [time, value, inSlope, outSlope] keys, and each
    # area's authored outline (local points and its Transform's world position, f32 as serialized:
    # the runtime makes the simulation outline from them, map.json's being a mid-game dump).
    def keys(curve):
        return [[k["time"], k["value"], k["inSlope"], k["outSlope"]] for k in ((curve or {}).get("m_Curve") or [])]
    platforms = []
    for c in components:
        if short(c) != "MovingPlatformAction":
            continue
        f = c["fields"]
        authored = []
        for aid in ids(f.get("areasToMove")):
            a = by.get(aid)
            if a is None:
                continue
            node = nodes[a["go"]]
            # (Unrounded: the Transform's own f32 values when its parents are at the origin.)
            pos, rot, scale = RAW_WORLD.get(a["go"], (node.get("pos"), node.get("rot"), node.get("scale")))
            polys = a["fields"].get("polygons") or []
            authored.append({"id": aid, "pos": pos, "rot": rot, "scale": scale,
                             "points": [[q["x"], q["z"]] for q in (polys[0]["points"] if polys else [])],
                             "holes": [[[q["x"], q["z"]] for q in h["points"]] for h in polys[1:]]})
        platforms.append({"id": c["id"], "areas": ids(f.get("areasToMove")), "map": list(f.get("triggerNumToStateNum") or []),
                          "times": list(f.get("stateTimes") or []), "start": f.get("startingState", 0),
                          "x": keys(f.get("xPosCurve")), "z": keys(f.get("zPosCurve")), "r": keys(f.get("yRotCurve")),
                          "authored": authored})
    if platforms:
        out["platforms"] = platforms
    # RegenRemovables (Polyphemus's eye lid, Ancient Portal's switches, Castle Revenge's engine):
    # id and isActive (bought by the player; not modelled beyond their active state).
    # area: the Area under its GameObject (MapLoader.GatherMapAreasAndBlockers: the last one wins);
    # cost: its LinearRoundBasedCost (Map.SellRegenRemovable; none: free).
    def regen(c):
        f = c["fields"]
        r = {"id": c["id"], "name": nodes[c["go"]]["name"], "active": bool(f.get("isActive")),
             "inactive_on_removed": bool(f.get("setInactiveOnRemoved"))}
        under_it = [a["id"] for a in areas if under(a["go"], c["go"], nodes)]
        if under_it:
            r["area"] = under_it[-1]
        cf = by.get(comp_id(f.get("costFormula")))
        if cf is not None and short(cf) == "LinearRoundBasedCost":
            g = cf["fields"]
            r["cost"] = {"base": g.get("baseCost", 0.0), "inc": g.get("costIncrease", 0.0),
                         "first": g.get("firstRoundForIncrease", 0), "between": g.get("roundsBetweenIncreases", 1)}
        return r
    regens = [regen(c) for c in components if short(c) == "RegenRemovable"]
    # Map props the player taps (renderer/src/map_clicks.rs): the OnClickHandler an InteractableClick
    # is wired to (its GameObject's name is what Map.InteractableClicked gets), and the steps of
    # InteractableClickSequences that tell the simulation. "at": the handler object's ground point
    # in the clone frame (x, z + y / tan 60, as Vector3.ToSimulationSpace).
    t60 = math.tan(math.radians(60))

    def handler(ref):
        h = by.get(comp_id(ref))
        if h is None:
            return None
        f, w = h["fields"], world_pos(nodes, h["go"])
        hd = {"id": h["id"], "go": h["go"], "at": [w[0], w[2] + w[1] / t60], "clicks": f.get("clicksBeforeActivate", 1),
               "till": f.get("activationsTillDestroy", -1), "lock": f.get("activationLockTime", -1.0),
               "interval": f.get("clickInterval", -1.0)}
        # PlayAnimationOnClick.OnActivate (VERIFIED-DECOMP 58.2 @0x180525090): after the wired
        # callback, outside the map editor, SetTrigger(trigger) on every Animator of
        # GetComponentsInChildren<Animator>() (active ones: the scene's initial state here).
        if short(h) == "PlayAnimationOnClick" and f.get("trigger"):
            paths = [scene_path(g, nodes) for g in nodes if "Animator" in (nodes[g].get("unity") or [])
                     and under(g, h["go"], nodes) and active_in_hierarchy(g, nodes)]
            if paths:
                hd["anim"] = {"trigger": f["trigger"], "paths": paths}
        return hd
    clicks = []
    for c in components:
        if short(c) == "InteractableClick":
            h = handler(c["fields"].get("onClickHandler"))
            if h:
                clicks.append({"name": nodes[c["go"]]["name"], "handler": h, **({"inactive": True} if nodes[c["go"]]["name"] in gated else {})})
        elif short(c) == "InteractableClickSequence" and c["fields"].get("syncToSimulation"):
            steps = [handler(r) for r in c["fields"].get("sequence") or []]
            if steps and all(steps):
                clicks.append({"name": nodes[c["go"]]["name"], "steps": steps,
                               "break": c["fields"].get("timeToBreakSequence", 0.0)})
    if clicks:
        out["clicks"] = clicks
    # MapGizmos (bought from their area's popup; UnityToSimulation.OnInteractWithGizmo): name (the
    # MapGizmoModel's, its GameObject's), the Area under it (the one named after it first) and its
    # behaviours' models (renderer/src/map_gizmos.rs).
    gizmos = []
    for c in components:
        if short(c) != "MapGizmo":
            continue
        name = nodes[c["go"]]["name"]
        under_it = [a for a in areas if under(a["go"], c["go"], nodes)]
        area = next((a for a in under_it if nodes[a["go"]]["name"] in (name + "Area", name)), under_it[0] if under_it else None)
        behaviors = []
        for b in components:
            if b["go"] != c["go"]:
                continue
            k, f = short(b), b["fields"]
            if k in ("WorkshopPowerCore", "WorkshopReverseMotor"):
                g = {"kind": k[len("Workshop"):], "duration": f.get("duration", 0.0), "first": f.get("firstUseCost", 0),
                     "round_cost": f.get("roundCost", 0), "tier": f.get("roundsPerCostTier", 1), "per_use": f.get("costPerTimesUsed", 0)}
                if k == "WorkshopPowerCore":
                    g["normal"] = ids(f.get("normalPaths"))
                    g["extended"] = ids(f.get("extendedPaths"))
                else:
                    g["speed"] = f.get("globalMapSpeedSet", 1.0)
                behaviors.append(g)
            elif k == "DarkDungeonsStatue" and comp_id(f.get("createStatueTower")) in by:
                # Its CreateTowerAction (ReleaseTower): the tower, the release markers' world [x, z],
                # the delay.
                t = by[comp_id(f.get("createStatueTower"))]["fields"]
                at = lambda m: (lambda w: [w[0], w[2]])(world_pos(nodes, m["go"])) if isinstance(m, dict) and m.get("go") is not None else None
                behaviors.append({"kind": "Statue", "cost": f.get("cost", 0), "tower": t.get("towerId", ""),
                                  "at": at(t.get("preferredReleaseMarker")), "at_rev": at(t.get("preferredReverseReleaseMarker")),
                                  "force": bool(t.get("forceReleaseMarker", 0)), "delay": round(t.get("delay", 0.0) * 60),
                                  # rotationY: the created tower's rotation (TowerManager.CreateTower's
                                  # rotation argument, CreateTowerActionSimBehaviorModel +0x5c).
                                  "rot": t.get("rotationY", 0.0)})
            elif k == "TrickyTracksTrainController":
                # TrickyTracksTrainController.get_Def (VERIFIED-DECOMP @0x18182fa50): delay / wait /
                # cooldown in seconds (the model's *Frames), cost and costIncrease; the train
                # projectile is game.json map_projectiles["<key>:<id>"] (build_game_data.py, from
                # mechanics.json "shared").
                behaviors.append({"kind": "TrainController", "proj": f"{key}:{b['id']}", "delay": f.get("delay", 0.0),
                                  "wait": f.get("wait", 0.0), "cooldown": f.get("cooldown", 0.0),
                                  "cost": f.get("cost", 0), "cost_increase": f.get("costIncrease", 0)})
            elif k == "TrickyTracksTrainSender" and b.get("track"):
                # TrickyTracksTrainSender.get_Def (VERIFIED-DECOMP @0x18182fcf0): senderIndex and
                # the track (Unity world points; see export()).
                behaviors.append({"kind": "TrainSender", "index": f.get("senderIndex", 0), "track": b["track"]})
        gizmos.append({"id": c["id"], "name": name, "area": area["id"] if area else 0, "behaviors": behaviors})
    if gizmos:
        out["gizmos"] = gizmos
    if regens:
        out["regens"] = regens
    if zones:
        out["target_zones"] = zones
    # ShipCaptureController (Ship Capture): each side's paths, active while its ship is docked
    # (ShipCaptureControllerModel.GetLeft/RightShipStatus by round; UpdateActivePaths).
    ship = next((c for c in components if short(c) == "ShipCaptureController"), None)
    if ship:
        out["ship_capture"] = {"left": ids(ship["fields"].get("leftPaths")), "right": ids(ship["fields"].get("rightPaths"))}
    # ApplyTowerFreeze (Glacial Trail): towers frozen stunDurationRounds every stunFrequencyRounds
    # (map_logic.rs tower_freeze; ignoreList the base ids it leaves alone).
    freeze = next((c for c in components if short(c) == "ApplyTowerFreeze" and c.get("enabled", True)), None)
    if freeze:
        f = freeze["fields"]
        out["tower_freeze"] = {"every": f.get("stunFrequencyRounds", 0), "rounds": f.get("stunDurationRounds", 0),
                               "ignore": [x for x in (f.get("ignoreList") or "").split(",") if x]}
    return out if removeables or events or zones or ship or platforms or clicks or gizmos or freeze else None


# TowerSet flags (TowerSetHelpers): the names filterInTowerSets lists.
TOWER_SETS = {"Primary": 1, "Military": 2, "Magic": 4, "Support": 8, "Hero": 16}
# DamageTypeAreaBuff's damageType as immuneBloonProperties (build_game_data.py's table).
DAMAGE_TYPES = {"Sharp": 0x10, "Explosion": 0x2, "Fire": 0x2, "Shatter": 0x1, "Cold": 0x9, "Glacier": 0x9,
                "Energy": 0x49, "Plasma": 0x48, "Frigid": 0xC, "Acid": 0x40, "Normal": 0}


def area_buffs(components, areas):
    """map.json area "buffs": the AreaBuff scripts on each Area's GameObject (AreaModel.buffs), each
    {kind, value, sets, id, priority} (Tower.set_AreaPlacedOn @0x180c1b740 adds each one's mutator
    unless the tower's set misses filterInTowerSets; TowerManager.GetAreaDiscount @0x180c28530 sums
    the PriceAreaBuffs' multipliers). Returns whether any area's list changed."""
    area_go = {c["id"]: c["go"] for c in components if c["type"].endswith(".Area")}
    changed = False
    for a in areas:
        go = area_go.get(a.get("id"))
        out = []
        for c in components:
            k = short(c)
            if go is None or c["go"] != go or not k.endswith("AreaBuff"):
                continue
            f = c["fields"]
            value = f.get("increase", f.get("pierce", f.get("multiplier", 0.0)))
            if k == "DamageTypeAreaBuff":
                value = DAMAGE_TYPES.get(f.get("damageType", "Normal"), 0)
            sets = 0
            for name in (f.get("filterInTowerSets") or "").replace(",", " ").split():
                sets |= TOWER_SETS.get(name, 0)
            out.append({"kind": k[:-len("AreaBuff")], "value": value, "sets": sets,
                        "id": f.get("mutatorId", ""), "priority": f.get("priority", 0)})
        if out != a.get("buffs", []):
            changed = True
            if out:
                a["buffs"] = out
            else:
                a.pop("buffs", None)
    return changed


def refresh_area_buffs(d):
    """`--buffs <out dir> <key>...`: area buffs from an existing mechanics.json (no game needed)."""
    mech = os.path.join(d, "mechanics.json")
    path = os.path.join(d, "map.json")
    if not (os.path.exists(mech) and os.path.exists(path)):
        return
    components = json.load(open(mech, encoding="utf-8"))["components"]
    data = json.load(open(path, encoding="utf-8"))
    if data.get("logic") is None or not data["areas"] or "id" not in data["areas"][0]:
        return
    if area_buffs(components, data["areas"]):
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as stream:
            json.dump(data, stream)
        os.replace(tmp, path)
        print(os.path.basename(d), "area buffs written", flush=True)


def write_spawner(d, components, nodes, scene_order, parts, first_spawner):
    """map.json's "spawner": the forward splitter of the map's PathSpawner, when it isn't a plain Splitter,
    and "reverse_spawner": its reverse splitter (renderer/src/map_routes.rs)."""
    path = os.path.join(d, "map.json")
    if not os.path.exists(path):
        return
    by = {c["id"]: c for c in components}

    def active(go):
        while go in nodes:
            if not nodes[go]["active"]:
                return False
            go = nodes[go]["parent"]
        return True

    def splitter_def(first):
        f = first["fields"]
        return {"kind": short(first), "paths": [r["comp"] for r in f["paths"] if r and "comp" in r],
                   "rounds_per_path": f.get("roundsPerPath", 0), "round_offset": f.get("currentRoundOffset", 0),
                   "does_not_loop": bool(f.get("doesNotLoop", 0)), "moab_only": list(f.get("moabOnlyPath") or []),
                   "tags": list(f.get("tagOnlyPath") or []), "groups": list(f.get("groupPaths") or []),
                   # BloonTagSplitter's (path, tag) pairs, as tags in `paths` order.
                   "path_tags": [next((q.get("tag") or "" for q in f.get("pathTagPairs") or []
                                       if comp_id(q.get("path")) == r["comp"]), "") for r in f["paths"] if r and "comp" in r],
                   # RuleSplitter's rule per path.
                   "rules": [short(by[i]) if i in by else "" for i in ids(f.get("pathsRules"))]}

    fields = by[first_spawner]["fields"] if first_spawner in by else {}
    first = by.get(comp_id(fields.get("forwardSplitter")))
    spawner = splitter_def(first) if first and short(first) != "Splitter" else None
    # The reverse splitter, plain ones too: Reverse mode spawns through it in its own paths order
    # (ReverseModel.Mutate @0x18112d0c0 swaps the spawner's splitters; Balance's lists PathLHEnd
    # before PathRHEnd, the side the game's first reversed Green takes). P-REVSPLITTER.
    back = by.get(comp_id(fields.get("reverseSplitter")))
    reverse_spawner = splitter_def(back) if back else None
    with open(path, encoding="utf-8") as stream:
        data = json.load(stream)
    # Each area's id: map.json has the scene's Area scripts with polygons, in the scene's order.
    areas = [c for c in scene_order if c["type"].endswith(".Area") and c["fields"].get("polygons")]
    logic = None
    if len(areas) == len(data["areas"]) and all(nodes[c["go"]]["name"] == a["name"] for c, a in zip(areas, data["areas"])):
        for c, a in zip(areas, data["areas"]):
            a["id"] = c["id"]
        logic = map_logic(by, components, nodes, parts, os.path.basename(d))
    elif len(areas) == len(data["areas"]) and {c["id"] for c in areas} == {a.get("id") for a in data["areas"]}:
        # (Areas already carrying their ids, put in Map.areas' runtime order by import_paths.py.)
        logic = map_logic(by, components, nodes, parts, os.path.basename(d))
    elif len(areas) == len(data["areas"]) and len({nodes[c["go"]]["name"] for c in areas}) == len(areas)             and {nodes[c["go"]]["name"] for c in areas} == {a["name"] for a in data["areas"]}:
        # (Unique names in another order: import_paths.py put the dump's areas in Map.areas' runtime
        # order; Sanctuary.)
        by_name = {nodes[c["go"]]["name"]: c["id"] for c in areas}
        for a in data["areas"]:
            a["id"] = by_name[a["name"]]
        logic = map_logic(by, components, nodes, parts, os.path.basename(d))
    else:
        print("areas don't line up with map.json:", os.path.basename(d), len(areas), len(data["areas"]), flush=True)
    buffs_changed = logic is not None and area_buffs(components, data["areas"])
    # MapMods.bloonSpeed -> Map.mapWideBloonSpeed (Bloon.get_TotalSpeedFrames multiplies by it).
    mods = next((c["fields"] for c in components if c["type"].endswith(".MapMods")), None)
    bloon_speed = float(mods["bloonSpeed"]) if mods else 1.0
    if data.get("spawner") != spawner or data.get("reverse_spawner") != reverse_spawner or data.get("logic") != logic or "id" not in (data["areas"] or [{}])[0]             or data.get("bloon_speed", 1.0) != bloon_speed or buffs_changed:
        data["spawner"] = spawner
        data["reverse_spawner"] = reverse_spawner
        data["logic"] = logic
        if bloon_speed != 1.0 or "bloon_speed" in data:
            data["bloon_speed"] = bloon_speed
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as stream:
            json.dump(data, stream)
        os.replace(tmp, path)


def export(key, scripts):
    bundle = glob.glob(os.path.join(AA, f"map_{key}_scenes_all_*.bundle"))[0]
    env = UnityPy.load(bundle)
    # A map bundle is the scene plus its .sharedAssets, whose path ids overlap the scene's; a
    # reference with file id 0 always means the scene.
    objs = {o.path_id: o for o in env.objects if not o.assets_file.name.endswith(".sharedAssets")}
    shared = {(o.assets_file.name, o.path_id): o for o in env.objects if o.assets_file.name.endswith(".sharedAssets")}
    externals = None
    cache = {}

    def tt(pid):
        if pid not in cache:
            cache[pid] = objs[pid].read_typetree()
        return cache[pid]

    # Every GameObject's transform, and every script of the map.
    transform_of = {}
    behaviours = []
    for pid, o in objs.items():
        if o.type.name in ("Transform", "RectTransform"):
            transform_of[tt(pid)["m_GameObject"]["m_PathID"]] = pid
        elif o.type.name == "MonoBehaviour":
            behaviours.append(pid)

    def world(tid):
        """(position, rotation, lossy scale) of a transform."""
        chain = []
        while tid and tid in objs:
            chain.append(tt(tid))
            tid = chain[-1]["m_Father"]["m_PathID"]
        pos, rot, scale = (0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0)
        for t in reversed(chain):
            lp, lr, ls = t["m_LocalPosition"], t["m_LocalRotation"], t["m_LocalScale"]
            p = qrot(rot, (lp["x"] * scale[0], lp["y"] * scale[1], lp["z"] * scale[2]))
            pos = (pos[0] + p[0], pos[1] + p[1], pos[2] + p[2])
            rot = qmul(rot, (lr["x"], lr["y"], lr["z"], lr["w"]))
            scale = (scale[0] * ls["x"], scale[1] * ls["y"], scale[2] * ls["z"])
        return pos, rot, scale

    nodes = {}

    def node(go_id):
        """Adds a GameObject (and its parents, for the hierarchy and active state)."""
        if go_id in nodes or go_id not in objs:
            return
        go = tt(go_id)
        tid = transform_of.get(go_id)
        father = tt(tid)["m_Father"]["m_PathID"] if tid else 0
        parent = tt(father)["m_GameObject"]["m_PathID"] if father in objs else 0
        n = nodes[go_id] = {"name": go["m_Name"], "active": bool(go["m_IsActive"]), "parent": parent}
        if tid:
            pos, rot, scale = world(tid)
            RAW_WORLD[go_id] = (list(pos), list(rot), list(scale))
            n.update(pos=[round(x, 4) for x in pos], rot=[round(x, 5) for x in rot],
                     scale=[round(x, 4) for x in scale])
        kinds = sorted({objs[c["component"]["m_PathID"]].type.name for c in go["m_Component"]
                        if c["component"]["m_PathID"] in objs} - {"Transform", "RectTransform", "MonoBehaviour"})
        if kinds:
            n["unity"] = kinds
        # Its MonoBehaviours in m_Component order (GetComponents' order: a map projectile's
        # behaviours run in it; "components" below is sorted by type).
        order = [c["component"]["m_PathID"] for c in go["m_Component"]
                 if c["component"]["m_PathID"] in objs and objs[c["component"]["m_PathID"]].type.name == "MonoBehaviour"]
        if len(order) > 1:
            n["order"] = order
        if parent:
            node(parent)

    def asset_name(o):
        try:
            return o.peek_name()
        except Exception:
            return tt(o.path_id).get("m_Name", "") if o.path_id in objs else ""

    def convert(v):
        nonlocal externals
        if is_pptr(v):
            pid, fid = v["m_PathID"], v["m_FileID"]
            if not pid:
                return None
            if fid:
                if externals is None:
                    externals = next(iter(objs.values())).assets_file.externals
                ref = {"file": externals[fid - 1].name.rsplit("/", 1)[-1] if fid <= len(externals) else fid, "id": pid}
                # A MusicItem in the map's own shared assets: its id (the clip's name).
                o = shared.get((ref["file"], pid))
                if o is not None and o.type.name == "MonoBehaviour":
                    t = o.read_typetree()
                    if "locKey" in t and "clip" in t:
                        ref["music"] = t["id"]
                return ref
            o = objs.get(pid)
            if o is None:
                return {"missing": pid}
            t = o.type.name
            if t == "GameObject":
                node(pid)
                return {"go": pid}
            if t in ("Transform", "RectTransform"):
                go = tt(pid)["m_GameObject"]["m_PathID"]
                node(go)
                return {"go": go}
            if t == "MonoBehaviour":
                return {"comp": pid}
            go = tt(pid).get("m_GameObject") if t not in NAMED else None
            if go and go.get("m_PathID"):
                node(go["m_PathID"])
                return {"type": t, "go": go["m_PathID"]}
            return {"type": t, "name": asset_name(o)}
        if isinstance(v, dict):
            return {k: convert(x) for k, x in v.items()}
        if isinstance(v, list):
            # Raw byte arrays (a Unity event's cached data) as they are.
            return [convert(x) for x in v]
        return v

    components, unknown = [], 0
    for pid in behaviours:
        t = tt(pid)
        name = scripts.get(t["m_Script"]["m_PathID"])
        if name is None:
            unknown += 1
            continue
        if name in SKIP or name.startswith(SKIP_PREFIX):
            continue
        go = t["m_GameObject"]["m_PathID"]
        node(go)
        components.append({"id": pid, "type": name, "go": go, "enabled": bool(t.get("m_Enabled", 1)),
                           "fields": {k: convert(v) for k, v in t.items() if k not in BOILERPLATE}})
    scene_order = list(components)
    components.sort(key=lambda c: (c["type"], c["id"]))

    def world_f32(tid):
        """Transform.position in f32, per level from the point up (export_map.py's world_f32)."""
        import numpy as np
        f = np.float32
        p = [f(0.0), f(0.0), f(0.0)]
        while tid and tid in objs:
            tr = tt(tid)
            s, q, lp = tr["m_LocalScale"], tr["m_LocalRotation"], tr["m_LocalPosition"]
            p = [p[0] * f(s["x"]), p[1] * f(s["y"]), p[2] * f(s["z"])]
            if not (q["x"] == 0 and q["y"] == 0 and q["z"] == 0 and abs(q["w"]) == 1):
                p = [f(c) for c in qrot((q["x"], q["y"], q["z"], q["w"]), tuple(float(c) for c in p))]
            p = [p[0] + f(lp["x"]), p[1] + f(lp["y"]), p[2] + f(lp["z"])]
            tid = tr["m_Father"]["m_PathID"]
        return [float(c) for c in p]

    # A TrickyTracksTrainSender's "track": TrickyTracksTrainSender.GetTrainTrackPointsArray
    # (VERIFIED-DECOMP <GetTrainTrackPointsArray>d__5.MoveNext @0x181833e40) walks its path's
    # GetPoints (PolyLineNodes <GetPoints>d__4.MoveNext @0x18181bc70: each child's
    # Transform.position, or a child's own point source's points), as Unity world positions (f32).
    # (The path is a PolyLineNodes, a SKIP type: not in "components".) A child with a point source
    # of its own isn't followed: no track then.
    for c in components:
        if not c["type"].endswith(".TrickyTracksTrainSender"):
            continue
        pid = comp_id(c["fields"].get("path"))
        if pid not in objs:
            continue
        go = tt(tt(pid)["m_GameObject"]["m_PathID"])
        tid = transform_of.get(tt(pid)["m_GameObject"]["m_PathID"])
        kids = [k["m_PathID"] for k in tt(tid)["m_Children"]] if tid else []
        nested = any(objs[x["component"]["m_PathID"]].type.name == "MonoBehaviour"
                     for k in kids for x in tt(tt(k)["m_GameObject"]["m_PathID"])["m_Component"]
                     if x["component"]["m_PathID"] in objs)
        if go and kids and not nested:
            c["track"] = [world_f32(k) for k in kids]

    # MonoBehaviour assets of the map's own .sharedAssets that a component references, when they
    # are Assets.Scripts.Data.Behaviors.* (a projectile authored as an asset: TrickyTracks' train),
    # with what they reference in turn: "shared" {"<file>:<id>": {"type", "name", "fields"}}, a
    # reference within that file as {"file", "id"}.
    shared_out = {}

    def dump_shared(file, pid):
        key = f"{file}:{pid}"
        o = shared.get((file, pid))
        if key in shared_out or o is None or o.type.name != "MonoBehaviour":
            return
        t = o.read_typetree()
        name = scripts.get(t["m_Script"]["m_PathID"])
        if not name or not name.startswith("Assets.Scripts.Data.Behaviors."):
            return
        shared_out[key] = None

        def conv(v):
            if is_pptr(v):
                if not v["m_PathID"]:
                    return None
                if v["m_FileID"] == 0:
                    dump_shared(file, v["m_PathID"])
                    return {"file": file, "id": v["m_PathID"]}
                return {"file_id": v["m_FileID"], "id": v["m_PathID"]}
            if isinstance(v, dict):
                return {k: conv(x) for k, x in v.items()}
            if isinstance(v, list):
                return [conv(x) for x in v]
            return v
        shared_out[key] = {"type": name, "name": t.get("m_Name", ""),
                           "fields": {k: conv(v) for k, v in t.items() if k not in BOILERPLATE}}

    def find_refs(v):
        if isinstance(v, dict):
            if isinstance(v.get("file"), str) and "id" in v:
                dump_shared(v["file"], v["id"])
            for x in v.values():
                find_refs(x)
        elif isinstance(v, list):
            for x in v:
                find_refs(x)
    for c in components:
        find_refs(c["fields"])
    def active_chain(go):
        while go in objs:
            if not tt(go)["m_IsActive"]:
                return False
            tid = transform_of.get(go)
            father = tt(tid)["m_Father"]["m_PathID"] if tid else 0
            go = tt(father)["m_GameObject"]["m_PathID"] if father in objs else 0
        return True

    # Which scene object each model part of models/map_<key> is: export_model.py writes the parts in
    # this order, a renderer's submeshes in a row; a renderer it dropped simply has no parts.
    parts = []
    meta = os.path.normpath(os.path.join(OUT, "..", "models", f"map_{key}", "meta.json"))
    if os.path.exists(meta):
        metas = json.load(open(meta, encoding="utf-8"))["parts"]
        names = [q["name"] for q in metas]
        i = 0
        for o in env.objects:
            if o.type.name in ("MeshRenderer", "SkinnedMeshRenderer"):
                # A NestedPrefab's renderers are in .sharedAssets: parts of no scene object (null).
                in_shared = o.path_id not in objs or objs[o.path_id] is not o
                renderer = o.read_typetree()
                ref = renderer["m_GameObject"]["m_PathID"]
                go = o.assets_file.objects[ref].read_typetree() if in_shared else tt(ref)
                # export_model.py's add_renderer drops these; inactive copies share names (FallingPalmTrees).
                # (Except the inactive ones it keeps, "inactive": a sold removeable's animationPrefab.)
                kept_inactive = i < len(names) and metas[i].get("inactive") and names[i] == go["m_Name"]
                if not in_shared and (not renderer.get("m_Enabled", 1) or not (active_chain(ref) or kept_inactive)):
                    continue
                if i < len(names) and names[i] == go["m_Name"] and not in_shared:
                    node(ref)
                # One part per submesh; the next renderer may have the same name.
                for _ in renderer["m_Materials"]:
                    if i < len(names) and names[i] == go["m_Name"]:
                        parts.append(None if in_shared else ref)
                        i += 1
        if i != len(names):
            print(key, "parts matched", i, "of", len(names), flush=True)
            parts = []
    # Animators, for the props that play clips.
    animators = []
    for pid, o in objs.items():
        if o.type.name == "Animator":
            t = tt(pid)
            go = t["m_GameObject"]["m_PathID"]
            node(go)
            animators.append({"go": go, "enabled": bool(t.get("m_Enabled", 1)), "controller": convert(t["m_Controller"])})
    d = os.path.join(OUT, key)
    os.makedirs(d, exist_ok=True)
    tmp = os.path.join(d, "mechanics.json.tmp")
    with open(tmp, "w", encoding="utf-8") as stream:
        out = {"key": key, "components": components, "animators": animators, "parts": parts,
               "nodes": {str(k): v for k, v in nodes.items()}}
        if shared_out:
            out["shared"] = shared_out
        json.dump(out, stream, separators=(",", ":"))
    os.replace(tmp, os.path.join(d, "mechanics.json"))
    # MapLoader.GatherMapBloonPathSpawners: currentMap.GetComponentInChildren<PathSpawner>(), the first
    # active one depth first, a GameObject before its children.
    # (GetComponentInChildren takes a GameObject's FIRST PathSpawner: Bazaar has two on one object,
    # an AlternateRoundSplitter's and a BloonTagOnlySplitter's; recording map_bazaar_dart_205_r40
    # alternates by round.)
    spawners = {}
    for c in components:
        if c["type"].endswith(".PathSpawner") and c["enabled"]:
            spawners.setdefault(c["go"], c["id"])
    map_go = next((c["go"] for c in components if c["type"].endswith(".Unity.Map.Map")), None)
    first_spawner, stack = None, [map_go] if map_go else []
    while stack and first_spawner is None:
        go = stack.pop()
        if go not in objs or not tt(go)["m_IsActive"]:
            continue
        first_spawner = spawners.get(go)
        children = tt(transform_of[go])["m_Children"] if go in transform_of else []
        stack += [tt(ch["m_PathID"])["m_GameObject"]["m_PathID"] for ch in reversed(children) if ch["m_PathID"] in objs]
    write_spawner(d, components, nodes, scene_order, parts, first_spawner)
    print(key, len(components), "scripts", len(nodes), "nodes", unknown, "unknown", flush=True)


def refresh_logic(d):
    """`--logic <out dir> <key>...`: map.json's "logic" again from an existing mechanics.json (no game
    needed), when map.json's areas already carry their ids."""
    mech = os.path.join(d, "mechanics.json")
    path = os.path.join(d, "map.json")
    if not (os.path.exists(mech) and os.path.exists(path)):
        return
    m = json.load(open(mech, encoding="utf-8"))
    data = json.load(open(path, encoding="utf-8"))
    if not data["areas"] or "id" not in data["areas"][0]:
        return
    components = m["components"]
    nodes = {int(k): v for k, v in m["nodes"].items()}
    logic = map_logic({c["id"]: c for c in components}, components, nodes, m.get("parts") or [], os.path.basename(d))
    # (Platforms' authored outlines come from the unrounded transforms only a full export has.)
    if logic and (data.get("logic") or {}).get("platforms"):
        logic["platforms"] = data["logic"]["platforms"]
    if data.get("logic") != logic:
        data["logic"] = logic
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as stream:
            json.dump(data, stream)
        os.replace(tmp, path)
        print(os.path.basename(d), "logic written", flush=True)


def main():
    if GAME == "--logic":
        for key in KEYS:
            refresh_logic(os.path.join(OUT, key))
        return
    if GAME == "--buffs":
        for key in KEYS:
            refresh_area_buffs(os.path.join(OUT, key))
        return
    scripts = monoscripts()
    for key in KEYS:
        export(key, scripts)


main()

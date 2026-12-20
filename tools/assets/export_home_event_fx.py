"""The home island's Map Decorations particle effects (Settings > Map Decorations; proprietary
output remains local).

Usage: export_home_event_fx.py <game install> <out dir>

The particle systems the Seasonal group's HolidaySkin scripts turn on (export_model.py EVENTS:
the Christmas SnowFallMainMenu, the Fireworks FireworksFX bursts, the Halloween fountain's water),
each top-level one as effects/home_event_<n>, listed in models/mainmenu_anim/event_fx.json with its
world position and the settings that show it (home_world.rs plays them while one is chosen), its\nroot active (the HolidaySkin's SetActive).
Left out: the removed objects' event displays (export_model.SWAP_REMOVED) and the firework
rockets' spark trails, which follow their props' animation (not exported)."""
import glob
import json
import math
import sys
from pathlib import Path

import UnityPy

game, root = sys.argv[1:3]
root = Path(root)
sys.argv = [sys.argv[0], game, str(root / "models/mainmenu"), "scene", "ui_scenes_all_"]
import export_model as em  # noqa: E402

bundle = glob.glob(str(Path(em.AA) / "ui_scenes_all_*.bundle"))[0]
env = UnityPy.load(bundle)
em._envs[Path(bundle).name] = env
af = next(o.assets_file for o in env.objects if o.assets_file.name == "CAB-613509f63417784aa3960cd4dc66a279")
sys.argv = [sys.argv[0], game, str(root / "effects")]
import export_particles as ep  # noqa: E402
ep.EXTERNAL_RESOLVE = em.resolve

em.EVENTS.clear()
em.EVENTS.update(em.event_rules(env))
# (Seasonal displays of removed objects: SwapEventObject hosts in export_model.SWAP_REMOVED.)
SKIP = ("DailyChest", "GiftBox", "EventMonkey", "CoopEventMonkey", "PatchQuestMonkey", "FireworksProps")


def tr_of(go_pid):
    go = af.objects[go_pid].read_typetree()
    return next(c["component"]["m_PathID"] for c in go["m_Component"]
                if af.objects[c["component"]["m_PathID"]].type.name in ("Transform", "RectTransform"))


def has_ps(go_pid):
    return any(af.objects[c["component"]["m_PathID"]].type.name == "ParticleSystem"
               for c in af.objects[go_pid].read_typetree()["m_Component"])


def quat(m):
    """Rotation quaternion [x, y, z, w] of a scale-free 3x3 matrix."""
    t = m[0][0] + m[1][1] + m[2][2]
    if t > 0:
        s = math.sqrt(t + 1) * 2
        return [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4]
    i = max(range(3), key=lambda k: m[k][k])
    j, k = (i + 1) % 3, (i + 2) % 3
    s = math.sqrt(1 + m[i][i] - m[j][j] - m[k][k]) * 2
    q = [0.0] * 4
    q[i], q[j], q[k], q[3] = s / 4, (m[j][i] + m[i][j]) / s, (m[k][i] + m[i][k]) / s, (m[k][j] - m[j][k]) / s
    return q


placed = []
for pid, o in af.objects.items():
    if o.type.name != "GameObject" or not has_ps(pid):
        continue
    tid = tr_of(pid)
    path = em._go_path(af, pid)
    if not path.startswith("MainMenuWorld/Seasonal/") or any(s in path for s in SKIP):
        continue
    # Top-level systems only (export_root takes a system's children with it).
    t = af.objects[tid].read_typetree()["m_Father"]["m_PathID"]
    top = True
    while t:
        tt = af.objects[t].read_typetree()
        if has_ps(tt["m_GameObject"]["m_PathID"]):
            top = False
            break
        t = tt["m_Father"]["m_PathID"]
    events = em.event_visibility(af, tid)
    if not top or not events or 0 in events:
        continue
    w = em.world_matrix(af, tid)
    scale = [float(sum(w[r][c] ** 2 for r in range(3)) ** 0.5) for c in range(3)]
    rot = quat([[w[r][c] / (scale[c] or 1) for c in range(3)] for r in range(3)])
    name = f"home_event_{len(placed)}"
    ep.export_root(env, o.read(), name, {"pos": [0, 0, 0], "rot": rot, "scale": scale}, parts=False)
    # A system the scene keeps inactive (FireworksFX) is what the EnableEventObjects turns on.
    fx = root / "effects" / name / "effect.json"
    data = json.loads(fx.read_text())
    data["nodes"][0]["active"] = True
    ep.write_effect_json(data, fx)
    placed.append({"effect": name, "object": path, "pos": [float(x) for x in w[:3, 3]], "events": events})
out = root / "models/mainmenu_anim/event_fx.json"
out.write_text(json.dumps(placed, indent=1))
print("Home event effects:", [(p["object"], p["events"]) for p in placed])

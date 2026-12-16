"""Compare the effect root names a real-game vis_* capture shows with what the clone plays.
usage: python tools/mod/fx_audit.py <Tower> <path-digits or ''> <tiers e.g. 500|000> [frames]
Runs the dev BTD6.exe autotest with RRBTD6_FXDUMP and prints only-real / only-ours root names."""
import json, os, re, subprocess, sys, collections
tower, paths, tiers = sys.argv[1], sys.argv[2], sys.argv[3]
frames = sys.argv[4] if len(sys.argv) > 4 else "900"
REAL = r"C:\Program Files (x86)\Steam\steamapps\common\BloonsTD6\UserData\SimRecorder"
OLD = r"C:\Users\Admin\AppData\Local\Temp\visual_old"  # first captures (CHIMPS popup in the PNGs; .fx fine)
def roots(path, real):
    c = collections.Counter()
    for l in open(path, errors="replace"):
        if not l.startswith("S "): continue
        p = l.split(" ")[1]
        p = re.sub(r"\(Clone\)", "", p)
        if real:
            p = p.removeprefix("Engine/Objects/")
        c[p.split("/")[0]] += 1
    return c
ours_f = os.path.join(os.environ.get("TEMP", "/tmp"), f"fxa_{tower}_{tiers}.fx")
env = dict(os.environ, RRBTD6_FXDUMP=ours_f, RRBTD6_SPEED="1", RRBTD6_AUTOTEST=ours_f + ".png", RRBTD6_TOWERS=tower,
           RRBTD6_PATHS=paths, RRBTD6_ABILITY=os.environ.get("AUDIT_ABILITY", "600"), RRBTD6_CASH="10000000", RRBTD6_ROUND="30", RRBTD6_FRAMES=frames)
# Place the one tower where the capture's scenario had it (the clone's y is the game's negated).
sc = os.path.join(os.path.dirname(__file__), "scenarios", "visual", f"vis_{tower.lower()}_{tiers}.json")
if os.path.exists(sc):
    s = json.load(open(sc))
    env["RRBTD6_PLACE_AT"] = ";".join(f"{t['x']},{-t['y']}" for t in s["towers"])
    env["RRBTD6_MAP"] = s["map"].lower()  # (water towers: the capture's map)
subprocess.run(["./BTD6.exe"], env=env, timeout=150, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
# (An aircraft's recorded spot can be on the track: the clone places nothing, so again with its own.)
if "UpgradeEffect" not in open(ours_f, errors="replace").read() and env.pop("RRBTD6_PLACE_AT", None):
    subprocess.run(["./BTD6.exe"], env=env, timeout=150, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
rf = os.path.join(REAL, f"vis_{tower.lower()}_{tiers}.fx")
if not os.path.exists(rf): rf = os.path.join(OLD, os.path.basename(rf))
real = roots(rf, True)
ours = roots(ours_f, False)
skip = {"Leaves", "PlacementEffect", "Map", "UpgradeEffect", "UpgradeEffectTier5"}
ro = sorted(k for k in real if k not in ours and k not in skip and not k.startswith("Ambient"))
oo = sorted(k for k in ours if k not in real and k not in skip)
print(f"{tower} {tiers}: only real: {ro}  | only ours: {oo}")

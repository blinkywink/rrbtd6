"""Per-tower asset export (what build_local_assets.sh does in its tower loops), for adding towers.

Usage: tools/.venv/Scripts/python.exe tools/assets/export_tower_assets.py <game install> <TowerId>...

For each tower: the display plan, every tier model, the base model (models/<TowerId>), the
projectile displays, the upgrade icons and the portraits. Needs all_container_paths.json and the
catalog JSONs from build_local_assets.sh. Proprietary art: local use only.
"""
import json
import unicodedata
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

GAME = sys.argv[1]
# --with-hero-portraits: also the heroes' portraits (export_hero_portraits.py), after the art below
# and beside the models (extended_towers ran it after this whole script).
HERO_PORTRAITS = "--with-hero-portraits" in sys.argv[2:]
TOWERS = [a for a in sys.argv[2:] if a != "--with-hero-portraits"]
PY = sys.executable
# Upgrade icon folders that aren't named after the tower id.
# Portrait folders that don't hold "<key>-<tower id>.png" files.
PORTRAIT_DIRS = {"WizardMonkey": "Wizard"}
ICON_DIRS = {"Druid": "DruidMonkey", "DartlingGunner": "DartlingMonkey", "Skywarden": "SkyWarden"}


def run(*args, span=(.65, .25)):
    lines = []
    began = time.time()
    with subprocess.Popen([PY, *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, encoding="utf-8", errors="replace", bufsize=1) as child:
        for line in child.stdout:
            if line.startswith("@@RRBTD6_PROGRESS "):
                if span is None:
                    continue  # a background step: the foreground one moves the bar
                event = json.loads(line[len("@@RRBTD6_PROGRESS "):])
                event["done"] = span[0] + span[1] * event["done"] / max(1, event["total"])
                event["total"] = 1
                print("@@RRBTD6_PROGRESS " + json.dumps(event), flush=True)
            else:
                lines.append(line.rstrip())
                if len(lines) > 25: lines.pop(0)
        code = child.wait()
    try:  # Each step's wall time, beside extract_all's per-exporter times.
        with open("local_extracted/.extract_profile.jsonl", "a", encoding="utf-8") as log:
            log.write(json.dumps({"script": "export_tower_assets > " + args[0], "args": [str(a) for a in args[2:5]],
                                  "seconds": round(time.time() - began, 2)}) + "\n")
    except OSError:
        pass
    print(args[0], "ok" if code == 0 else "FAILED", (lines or [""])[-1][:160], flush=True)
    if code:
        print("\n".join(lines), flush=True)
        raise subprocess.CalledProcessError(code, args)


background = []


def in_background(*args):
    """Run a step beside the others (it neither needs nor touches their output); errors surface at
    the end, through finish_background()."""
    error = []

    def go():
        try:
            run(*args, span=None)
        except BaseException as e:
            error.append(e)
    thread = threading.Thread(target=go)
    thread.start()
    background.append((thread, error))


def finish_background():
    for thread, error in background:
        thread.join()
        if error:
            raise error[0]


run("tools/assets/build_display_plan.py", GAME, *TOWERS)
# The projectile displays need only the display plans: they export while the tiers do.
in_background("tools/assets/export_projectiles.py", GAME)
# Every tier's model (export_tower_tiers.py), exported on one pool with the models below.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import export_tower_tiers
tier_jobs, tier_indices = export_tower_tiers.plan(TOWERS)
TIER_OUTS = {os.path.normpath(job[0]) for job in tier_jobs}


def tier_made(folder):
    """The folder's model is there, or the tiers' export (on the same pool) makes it."""
    return os.path.exists(f"{folder}/meta.json") or os.path.normpath(folder) in TIER_OUTS


paths = json.loads(Path("local_extracted/all_container_paths.json").read_text(encoding="utf-8"))
PREFABS = {}  # prefab file name -> its container paths (a lookup, not a scan of every path)
for _p in paths:
    if "/" in _p:
        PREFABS.setdefault(_p.rsplit("/", 1)[1], []).append(_p)
art_jobs = []
model_jobs = {}
model_indices = []
for t in TOWERS:
    plan = json.loads(Path(f"local_extracted/display_plans/{t}.json").read_text(encoding="utf-8"))
    base = plan["towers"].get("000")
    if base and not os.path.exists(f"local_extracted/models/{t}/meta.json"):
        out = f"local_extracted/models/{t}"
        model_jobs.setdefault(out, [out, base["bundle"].rsplit("_", 1)[0], base["prefab"]])
    icon_dir = ICON_DIRS.get(t, t)
    icons = [p for p in paths if p.startswith(f"Assets/ResizedImages/UI/UpgradeIcons/{icon_dir}/")]
    if icons:
        art_jobs.append({"out": "local_extracted/ui/upgrades", "paths": icons, "prefix_numeric": t, "ascii_names": True})
    for f in os.listdir("local_extracted/ui/upgrades") if os.path.isdir("local_extracted/ui/upgrades") else []:
        if len(f) > 3 and f[:3].isdigit() and f[3:] == "UpgradeIcon.png":
            os.replace(f"local_extracted/ui/upgrades/{f}", f"local_extracted/ui/upgrades/{t}{f}")
        # Upgrade names are ASCII ("Pouakai") where the icon file isn't ("Pouākai").
        a = unicodedata.normalize("NFKD", f).encode("ascii", "ignore").decode()
        if a != f and os.path.exists(f"local_extracted/ui/upgrades/{f}"):
            os.replace(f"local_extracted/ui/upgrades/{f}", f"local_extracted/ui/upgrades/{a}")
    ps = [p for p in paths if p.startswith("Assets/ResizedImages/MonkeyPortraits/")]
    dirs = {os.path.dirname(p) for p in ps if p.lower().endswith(f"-{t}.png".lower())}
    if t in PORTRAIT_DIRS:
        dirs.add(f"Assets/ResizedImages/MonkeyPortraits/{PORTRAIT_DIRS[t]}")
    portraits = [p for p in ps if os.path.dirname(p) in dirs]
    if portraits:
        art_jobs.append({"out": f"local_extracted/ui/portraits/{t}", "paths": portraits, "portrait_tower": t})
        # The HUD looks portraits up by tower id ("500-Skywarden", not "500-SkyWarden").
        pd = f"local_extracted/ui/portraits/{t}"
        for f in os.listdir(pd) if os.path.isdir(pd) else []:
            k, _, rest = f.partition("-")
            if k.isdigit() and rest.endswith(".png") and rest != f"{t}.png":
                os.replace(f"{pd}/{f}", f"{pd}/{k}-{t}.png")
    print(t, len(icons), "upgrade icons,", len(portraits), "portraits", flush=True)


def start_art(serial):
    """The upgrade icons and portraits (only the asset paths needed), then (--with-hero-portraits)
    the heroes' portraits, beside the models below. serial: models are exported beside them, which
    free memory was counted for, so one process each; without (a re-run whose models are all
    there) their PNG encoding takes workers of its own. The manifest stays until
    finish_background()."""
    if serial:
        os.environ["RRBTD6_ART_WORKERS"] = "1"
    art = None
    if art_jobs:
        with open(art_manifest, "w", encoding="utf-8") as stream:
            json.dump(art_jobs, stream)
        in_background("tools/assets/export_textures.py", GAME, "--jobs", art_manifest)
        art = background[-1]
    if not HERO_PORTRAITS:
        return
    hero_error = []

    def heroes_thread():
        try:
            # After the art (it can write a hero's portrait folder, which this one clears first).
            if art is not None:
                art[0].join()
                if art[1]:
                    return
            game_tiers = json.loads(Path("local_extracted/game/game.json").read_text(encoding="utf-8")).get("tower_tiers", {})
            heroes = [t for t, d in game_tiers.items() if d.get("hero") is not None]
            if heroes:
                run("tools/assets/export_hero_portraits.py", GAME, *heroes, span=None)
        except BaseException as e:
            hero_error.append(e)
    hero_portraits = threading.Thread(target=heroes_thread)
    hero_portraits.start()
    background.append((hero_portraits, hero_error))


art_manifest = "local_extracted/.extended_art_jobs.json"


def sub_prefabs(v, out):
    """Stand and turret prefab names of every create_tower and pet spec in game.json data `v`."""
    if isinstance(v, dict):
        for s in (v.get("create_tower") or []) + (v.get("pets") or []):
            out.update(n for n in (s.get("base"), s.get("model")) if n)
        for x in v.values():
            sub_prefabs(x, out)
    elif isinstance(v, list):
        for x in v:
            sub_prefabs(x, out)


# Paragon display (game.json tower_tiers[t].paragon.display) -> models/<t>/tiers/<prefab>, listed
# as "paragon" in that tiers/index.json.
def paragon_displays(tt):
    """The tower display ("paragon") and the attack display on top of it ("paragon_top"), plus
    each display degree's version: "paragon_top<N>" from displayDegreePaths, "paragon<N>"
    where a "...Lvl<N>" prefab of the base exists."""
    pg = tt.get("paragon") or {}
    wanted = [("paragon", pg.get("display")), ("paragon_top", pg.get("top"))]
    wanted += [(f"paragon_top{i + 1}", n) for i, n in enumerate(pg.get("tops") or [])]
    wanted += [(f"paragon{i + 1}", n) for i, n in enumerate(pg.get("bases") or [])]
    base = pg.get("display") or ""
    if "Lvl1" in base and not pg.get("bases"):
        wanted += [(f"paragon{i}", base.replace("Lvl1", f"Lvl{i}")) for i in range(1, (pg.get("levels") or 1) + 1)]
    return wanted


def export_paragon(t, tt):
    d = f"local_extracted/models/{t}/tiers"
    for key, n in paragon_displays(tt):
        if not n:
            continue
        if not f"{n}.prefab" in PREFABS and not tier_made(f"{d}/{n}"):
            continue
        if not tier_made(f"{d}/{n}"):
            cand = sorted((p for p in PREFABS.get(f"{n}.prefab", ())), key=lambda p: (f"/{t}/" not in p, p))
            if not cand:
                print(t, "paragon prefab not found:", n, flush=True)
                continue
            out = f"{d}/{n}"
            model_jobs.setdefault(out, [out, paths[cand[0]].rsplit("_", 1)[0], cand[0]])
    model_indices.append((t, tt))


def paragon_index(t, tt):
    """tiers/index.json as the tiers' export wrote it, with the Paragon displays that have a model or
    a prefab (what export_paragon queued): the same entries as when it was read before the models
    below were exported (a display without either is never exported here)."""
    d = f"local_extracted/models/{t}/tiers"
    idx_path = f"{d}/index.json"
    idx = json.loads(Path(idx_path).read_text(encoding="utf-8")) if os.path.exists(idx_path) else {}
    for key, n in paragon_displays(tt):
        if not n:
            continue
        if not f"{n}.prefab" in PREFABS and not os.path.exists(f"{d}/{n}/meta.json"):
            continue
        if not os.path.exists(f"{d}/{n}/meta.json") and not PREFABS.get(f"{n}.prefab"):
            continue
        idx[key] = n
    return idx_path, idx


# Sub-tower displays (Engineer sentries) -> models/subtowers/, and air units (Heli Pilot) ->
# models/air/, from game.json (build_game_data.py).
game = json.loads(Path("local_extracted/game/game.json").read_text(encoding="utf-8"))
for t in TOWERS:
    tt = game.get("tower_tiers", {}).get(t) or {}
    export_paragon(t, tt)
    names = set()
    sub_prefabs(tt, names)
    # Air units: the tower's own (Heli, Ace, Bloonscrapper x-x-3+) and its pets' (Beast Handler birds).
    air = {(tr.get(k) or {}).get("display") for tr in (tt.get("tiers") or {}).values() for k in ("air", "hover")}
    air |= {((p.get("tier") or {}).get("air") or {}).get("display")
            for tr in (tt.get("tiers") or {}).values() for p in tr.get("pets") or []}
    # ... and its spawned sub-towers' (Aircraft Carrier planes).
    def sub_air(v, out):
        if isinstance(v, dict):
            for c in v.get("create_tower") or []:
                out.add(((c.get("tier") or {}).get("air") or {}).get("display"))
            # Comanche Defense's mini Comanches.
            if isinstance(v.get("comanche"), dict):
                out.add(((v["comanche"].get("tower", {}).get("tier") or {}).get("air") or {}).get("display"))
            for x in v.values():
                sub_air(x, out)
        elif isinstance(v, list):
            for x in v:
                sub_air(x, out)
    sub_air(tt, air)
    air -= {None}
    # Monkey Fan Club fans (the ability's towerDisplay) -> models/fans/.
    fans = {((a.get(k) or {}).get("display")) for tr in (tt.get("tiers") or {}).values()
            for a in tr.get("abilities") or [] for k in ("fan_club", "switch", "morph")} - {None}
    for kind, ns in (("subtowers", names), ("air", air), ("fans", fans)):
        for n in sorted(ns):
            if os.path.exists(f"local_extracted/models/{kind}/{n}/meta.json"):
                continue
            cand = sorted((p for p in PREFABS.get(f"{n}.prefab", ())),
                          key=lambda p: (f"/Monkeys/{t}/" not in p, p))
            if cand:
                out = f"local_extracted/models/{kind}/{n}"
                model_jobs.setdefault(out, [out, paths[cand[0]].rsplit("_", 1)[0], cand[0]])
            else:
                print(t, kind, "prefab not found:", n, flush=True)
# Geraldo's shop items: towers and merges defined outside every tower's own data.
def spec_prefabs(v, out):
    if isinstance(v, dict):
        out.update(v[k] for k in ("base", "model") if isinstance(v.get(k), str) and v[k])
        for x in v.values():
            spec_prefabs(x, out)
    elif isinstance(v, list):
        for x in v:
            spec_prefabs(x, out)


def spec_air(v, out):
    if isinstance(v, dict):
        if isinstance(v.get("air"), dict) and v["air"].get("display"):
            out.add(v["air"]["display"])
        for x in v.values():
            spec_air(x, out)
    elif isinstance(v, list):
        for x in v:
            spec_air(x, out)


shop_items = set()
spec_prefabs(game.get("geraldo") or [], shop_items)
# The Genie Bottle's floating genie.
shop_air = set()
spec_air(game.get("geraldo") or [], shop_air)
for n in sorted(shop_air):
    out = f"local_extracted/models/air/{n}"
    if not os.path.exists(f"{out}/meta.json"):
        cand = sorted((p for p in PREFABS.get(f"{n}.prefab", ())), key=lambda p: ("/Monkeys/Geraldo/" not in p, p))
        if cand:
            model_jobs.setdefault(out, [out, paths[cand[0]].rsplit("_", 1)[0], cand[0]])
        else:
            print("Geraldo air unit prefab not found:", n, flush=True)
for n in sorted(shop_items):
    out = f"local_extracted/models/subtowers/{n}"
    if not os.path.exists(f"{out}/meta.json"):
        cand = sorted(p for p in PREFABS.get(f"{n}.prefab", ()))
        if cand:
            model_jobs.setdefault(out, [out, paths[cand[0]].rsplit("_", 1)[0], cand[0]])
        else:
            print("Geraldo item prefab not found:", n, flush=True)


# One-off Animator clips the "Generated" tier bakes lack, taken from the original prefabs
# (export_animated.py) and grafted on (graft_clips.py): the Sun Temple opening when it
# sacrifices (SunTempleUpgrade -> TempleBaseUpgrade: top lifts, doors slide apart, the head rises
# out) and True Sun God appearing (SunTempleUpgradeTier5 -> TrueSunGodUpgrade).
# (tower, target tier model, source prefab, only this renderer (or None), clips, graft flags)
GRAFTS = [
    ("SuperMonkey", "SunTempleBase", "TrueSunGodBase", None, ["TempleBaseUpgrade"], []),
    ("SuperMonkey", "SunTempleBaseRed", "TrueSunGodBaseRed", None, ["TempleBaseUpgrade"], []),
    # The head is switched off in TrueSunGodBase but animated; the tier's bake of it is turned,
    # scaled and reordered (--match).
    ("SuperMonkey", "SunTempleMonkey", "TrueSunGodBase", "SunTempleHead", ["TempleBaseUpgrade"], ["--match"]),
    ("SuperMonkey", "TrueSunGodBase", "TrueSunGodBase", None, ["TrueSunGodUpgrade"], []),
    ("SuperMonkey", "TrueSunGodBaseRed", "TrueSunGodBaseRed", None, ["TrueSunGodUpgrade"], []),
    ("SuperMonkey", "TrueSunGodMonkey", "TrueSunGodMonkey", None, ["TrueSunGodUpgrade"], []),
]
# The sources go with the models above (one load of their large bundle).
sources = {}
for t, target, source, only, clips, flags in GRAFTS:
    src = f"local_extracted/models/_originals/{only or source}"
    prefab = f"Assets/Monkeys/{t}/Graphics/{source}.prefab"
    if t in TOWERS and not os.path.exists(f"{src}/meta.json"):
        sources[src] = [src, paths[prefab].rsplit("_", 1)[0], prefab, {"RRBTD6_ANIM_ONLY": only} if only else {}]
# The tiers' models (quantized as they export) and the rest (kept as floats for the finish step's
# pass) on one pool of workers: neither waits for the other's slowest group.
start_art(bool(tier_jobs or model_jobs or sources))
if tier_jobs or model_jobs or sources:
    manifest = "local_extracted/.extended_model_jobs.json"
    try:
        with open(manifest, "w", encoding="utf-8") as stream:
            json.dump({"compact": tier_jobs, "keep_floats": list(model_jobs.values()) + list(sources.values())}, stream)
        run("tools/assets/model_batch.py", GAME, manifest, span=(0., .99))
    finally:
        if os.path.exists(manifest):
            os.unlink(manifest)
export_tower_tiers.write_indices(tier_indices)
for t, tt in model_indices:
    path, index = paragon_index(t, tt)
    Path(path).write_text(json.dumps(index, indent=1), encoding="utf-8")
def grafted(folder, clips):
    """An earlier run grafted the model: graft_clips.py turns the bake's skin.bin (or a raw
    anim_q.bin) into anim_q.bin, which the finish step packs (anim_q.bin.dz); a model with neither
    unpacked form was grafted and finished. A second graft onto that quantized, packed data gave a
    model unlike a fresh install's. (The bakes have the clip names too, so the names can't tell.
    Changing a graft needs its target exported again: delete that tier's folder.)"""
    return not (Path(folder, "skin.bin").exists() or Path(folder, "anim_q.bin").exists())


grafts = [("tools/assets/graft_clips.py", *flags, f"local_extracted/models/{t}/tiers/{target}",
           f"local_extracted/models/_originals/{only or source}", *clips)
          for t, target, source, only, clips, flags in GRAFTS
          if t in TOWERS and not grafted(f"local_extracted/models/{t}/tiers/{target}", clips)]
if grafts:
    # Side by side: each writes only its own target model (the sources are only read).
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(min(4, len(grafts))) as pool:
        for future in [pool.submit(run, *g, span=None) for g in grafts]:
            future.result()
try:
    finish_background()
finally:
    if art_jobs and os.path.exists(art_manifest):
        os.unlink(art_manifest)

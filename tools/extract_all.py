"""Extract everything the game loads from your own BTD6 install, in one command, without bash.

Runs every exporter in dependency order with this Python interpreter, from ROOT (a folder
holding tools/; the output goes to ROOT/local_extracted and ROOT/research/dumps). Finished
steps are recorded in local_extracted/.extract_state.json and skipped on the next run unless
the game build changed (everything re-runs) or the step's STEP_VERSIONS entry was raised. Output is proprietary game data: keep it local, never
redistribute.

Usage: python -I tools/extract_all.py --game "<BTD6 folder>" [--root DIR] [--only STEP ...] [--force]
"""
import argparse
import glob
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import threading

# Every Python this starts reads and writes text as UTF-8 whatever the Windows code page (cp932,
# cp936 ...): -I ignores PYTHON* variables, so the launches also pass -X utf8.
os.environ["PYTHONUTF8"] = "1"
import time
from pathlib import Path
from collections import deque
sys.path.insert(0, str(Path(__file__).resolve().parent))
from extraction_progress import Progress, load_history

TOWERS = ["DartMonkey", "TackShooter", "BombShooter", "SniperMonkey", "BoomerangMonkey", "IceMonkey", "GlueGunner",
          "NinjaMonkey", "WizardMonkey", "SuperMonkey", "SpikeFactory", "BananaFarm", "MonkeyVillage", "Druid",
          "Alchemist", "Desperado", "MortarMonkey", "DartlingGunner", "EngineerMonkey", "HeliPilot", "MonkeyAce"]
FRONTEND_SCENES = ["QuestBrowserUI", "TowerGiftBoxUI", "GameEventsUI", "LinkFriendsUI", "TeamsBrowserUI", "PerksUI",
                   "CoopQuickMatchUI", "CoopJoinMatchUI", "MonkeySelectUI", "HeroDetailsUI", "KnowledgeMainUI",
                   "KnowledgeSkillTreeUI", "PlaySocialUI", "PowersSelectUI", "StoreUI",
                   "TrophyStoreUI", "MailboxUI", "MapSelectUI"]
CORE_SCENES = {
    "MainMenuUI": "Assets/UI - New/MainMenuUi.unity",
    **{name: f"Assets/UI - New/Scenes/{name}.unity" for name in
       ["DifficultySelectUI", "ModeSelectUI", "SettingsUI", "ExtraSettingsUI", "AccessibilitySettingsUI", "HotkeysUI",
        "LanguageSelectUI"]},
    # (CoopVictoryUI / CoopDefeatUI: a co-op match's end screens, CoopVictoryScreen / CoopDefeatScreen.)
    **{name: f"Assets/UI - New/Scenes/EndGame/{name}.unity" for name in ["VictoryUI", "DefeatUI", "CoopVictoryUI", "CoopDefeatUI"]},
}


class Chain(list):
    """A Ctx.parallel job made of jobs run one after another on one worker (each reads what the
    one before it wrote)."""


class Ctx:
    def __init__(self, game, root):
        self.game, self.root = Path(game), Path(root)
        self.aa = self.game / "BloonsTD6_Data/StreamingAssets/aa/StandaloneWindows64/Full"
        self.meta = self.game / "BloonsTD6_Data/il2cpp_data/Metadata/global-metadata.dat"
        self.out = self.root / "local_extracted"
        self.progress = None
        self.log_lock = threading.Lock()

    def py(self, script, *args, env=None, progress=(0., 1.)):
        """Run one tools/ script with this interpreter (isolated mode), from ROOT."""
        cmd = [sys.executable, "-X", "utf8", "-I", str(self.root / script), *map(str, args)]
        # unitypy_lowmem (via sitecustomize) streams large bundles through a disk cache.
        full_env = dict(os.environ, OPENBLAS_NUM_THREADS="1", OMP_NUM_THREADS="1", MKL_NUM_THREADS="1", PYTHONIOENCODING="utf-8", PYTHONUTF8="1", RRBTD6_TOOLS=str(self.root / "tools"),
                        RRBTD6_BUNDLE_CACHE=str(self.out / "_bundle_cache"), **(env or {}))
        print("  Preparing:", Path(script).stem.replace('_', ' '), flush=True)
        began = time.time()
        try:
            self._run(cmd, full_env, progress, script)
        finally:
            # Per-exporter wall time, for finding where setup time goes.
            try:
                with open(self.out / ".extract_profile.jsonl", "a", encoding="utf-8") as log:
                    log.write(json.dumps({"script": script, "args": [str(a) for a in args][1:4],
                                          "seconds": round(time.time() - began, 2)}) + "\n")
            except OSError:
                pass  # Never let the timing log hide the exporter's own result.

    def _run(self, cmd, full_env, progress, script=""):
        if self.progress is None:
            subprocess.run(cmd, cwd=self.root, env=full_env, check=True)
            return
        tail = deque(maxlen=30)
        with subprocess.Popen(cmd, cwd=self.root, env=full_env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace", bufsize=1) as child:
            for line in child.stdout:
                line = line.rstrip()
                if self.progress.child(line, progress):
                    continue
                tail.append(line)
                # Everything exporters print, for finding failures they catch and carry on from.
                try:
                    with self.log_lock, open(self.out / ".extract.log", "a", encoding="utf-8") as log:
                        log.write(f"{Path(script).stem}: {line}" + chr(10))
                except OSError:
                    pass
                if os.environ.get("RRBTD6_SETUP_VERBOSE") == "1":
                    print(line, flush=True)
            code = child.wait()
        if code:
            print("\n".join(tail), flush=True)
            raise subprocess.CalledProcessError(code, cmd)

    def parallel(self, label, jobs, per_worker):
        """Run independent, repeatable [script, *args, optional env dict] jobs on a worker pool sized by free memory
        (per_worker: measured peak per process plus headroom). A failure stops unstarted jobs;
        those and the failed ones then run again one at a time, in case it was memory (other
        programs can use it up after the pool was sized), and a second failure is raised."""
        from concurrent.futures import ThreadPoolExecutor, as_completed
        from assets.model_batch import worker_count
        if not jobs:
            return
        count = min(len(jobs), worker_count(per_worker=per_worker, max_workers=12),
                    max(1, int(os.environ.get("RRBTD6_SETUP_WORKERS", "12"))))
        print(f"{label}: {count} parallel worker(s), {len(jobs)} job(s)", flush=True)
        stopped = threading.Event()

        def call(job):
            # Each job's own progress says nothing about the group's; finished jobs move the bar.
            if isinstance(job, Chain):
                for step in job:
                    call(step)
            elif isinstance(job[-1], dict):
                self.py(*job[:-1], env=job[-1], progress=(0., 0.))
            else:
                self.py(*job, progress=(0., 0.))

        took = []

        def run(job):
            if stopped.is_set():
                return False
            began = time.time()
            try:
                call(job)
                took.append((time.time() - began, job))
                return True
            except Exception:
                stopped.set()
                return False

        done = 0

        def report():
            if self.progress is not None:
                self.progress.update(done, len(jobs), f"{label}: {done}/{len(jobs)}")

        with ThreadPoolExecutor(max_workers=count) as pool:
            futures = {pool.submit(run, job): job for job in jobs}
            again = []
            for future in as_completed(futures):
                if future.result():
                    done += 1
                    report()
                else:
                    again.append(futures[future])
        # The slowest jobs: when one dominates, more workers can't shorten the group.
        if took:
            slow = sorted(took, key=lambda t: -t[0])[:3]
            name = lambda job: (" + ".join(name(s) for s in job) if isinstance(job, Chain) else
                                ' '.join(os.path.basename(str(a)) for a in job[:1] + job[2:4] if not isinstance(a, dict)))
            print(f"{label}: slowest " + ", ".join(f"{secs:.0f}s {name(job)}" for secs, job in slow), flush=True)
        if again:
            print(f"{label}: retrying {len(again)} job(s) one at a time", flush=True)
        for job in again:
            call(job)
            done += 1
            report()

    def beside(self, script, *args):
        """Start one exporter in the background (its own progress isn't shown) while the step goes
        on; the returned function waits for it and raises its error. Only for an exporter whose
        output nothing before that wait reads, and which reads nothing written meanwhile."""
        error = []

        def go():
            try:
                self.py(script, *args, progress=(0., 0.))
            except BaseException as e:
                error.append(e)
        thread = threading.Thread(target=go)
        thread.start()

        def wait():
            thread.join()
            if error:
                raise error[0]
        return wait

    def bundle(self, pattern):
        found = sorted(glob.glob(str(self.aa / pattern)))
        if not found:
            raise FileNotFoundError(f"no bundle matches {pattern}")
        return found[0]

    def containers(self):
        return json.loads((self.out / "all_container_paths.json").read_text(encoding="utf-8"))


# ---- steps ---------------------------------------------------------------------------------

# Budget for an exporter process in a parallel group: a UI dump opening five bundles measured
# 0.77 GiB at peak, an effects process 1.06 GiB. 1.5 GiB (with worker_count's 2 GiB kept free):
# on a 24 GB Mac 11 effects workers instead of 7, setup 557 s -> 538 s with the whole run's peak
# memory 11.6 -> 11.8 GiB; a job that still fails is retried one at a time. Jobs in a group write
# separate files; what reads them runs after the group.
UI_WORKER = 3 << 29


def ensure_metadata(c):
    """The game metadata dumps a later step reads, made again when they're missing: an update re-runs
    a bumped step in a staged tree, and a finished install doesn't keep research/dumps."""
    dumps = c.root / "research/dumps"
    # (And when they're from another game build: the decoder reads the build's own methods and setter
    # schemas; 58.2's model with 58.0's dumps stopped in decode.py, no Read_ call found.)
    stamp = dumps / "metadata_fingerprint.txt"
    fresh = stamp.is_file() and stamp.read_text(encoding="utf-8").strip() == fingerprint(c)
    if not fresh or not all((dumps / n).is_file() for n in ("methods-all.jsonl", "types.jsonl", "field_offsets.json", "setter_schemas.json")):
        metadata(c)


def metadata(c):
    dumps = c.root / "research/dumps"
    dumps.mkdir(parents=True, exist_ok=True)
    # Field and base types straight from the game's files (tools/il2cpp/type_dump.py), so setup needs
    # neither MelonLoader nor a first start of BTD6.
    c.parallel("Game metadata", [
        ["tools/il2cpp/type_dump.py", c.meta, c.game / "GameAssembly.dll", dumps / "types.jsonl"],
        ["tools/il2cpp/il2cpp_meta.py", c.meta, c.game / "GameAssembly.dll", dumps / "methods-all.jsonl", "*"],
        ["tools/il2cpp/field_offsets.py", c.meta, c.game / "GameAssembly.dll", dumps / "field_offsets.json"]], UI_WORKER)
    c.py("tools/il2cpp/setter_schema.py", c.game / "GameAssembly.dll", dumps / "methods-all.jsonl", dumps / "setter_schemas.json")
    (dumps / "metadata_fingerprint.txt").write_text(fingerprint(c), encoding="utf-8")


def sim_model(c):
    ensure_metadata(c)
    dumps = c.root / "research/dumps"
    gm = c.out / "game_model"
    c.py("tools/unityfs/unityfs.py", "extract", c.bundle("game_model_assets_all_*.bundle"), gm)
    import UnityPy
    env = UnityPy.load(glob.glob(str(gm / "CAB-*"))[0])
    for o in env.objects:
        if o.type.name == "TextAsset":
            t = o.read()
            data = t.m_Script.encode("utf-8", "surrogateescape") if isinstance(t.m_Script, str) else bytes(t.m_Script)
            (gm / f"{t.m_Name}.bytes").write_bytes(data)
    c.py("tools/sim_model/decode.py", c.game / "GameAssembly.dll", dumps / "methods-all.jsonl",
         dumps / "setter_schemas.json", gm / "sim_model.bytes", c.out / "decoded")
    # types.jsonl; installs prepared before it existed have MelonLoader's dump in the same shape.
    types = dumps / "types.jsonl" if (dumps / "types.jsonl").exists() else dumps / "Assembly-CSharp.jsonl"
    c.py("tools/sim_model/name_records.py", c.out / "decoded", dumps / "field_offsets.json", types)


def cab_index(c):
    """CAB name (lower case) -> bundle file (resolves cross-bundle references), Full and the
    bundles only in Half: tools/assets/cab_index.py, the format its readers expect."""
    c.py("tools/assets/cab_index.py", c.game)


def container_index(c):
    """Addressables container path -> bundle file (what build_display_plan.py builds when missing),
    built again on every run of this step: after a BTD6 update the old index named the previous
    build's bundles (and where its prefabs were), which every exporter that asks it then missed.
    Before the catalogs, which find sprites by it (index_sprite_guids.py)."""
    (c.out / "all_container_paths.json").unlink(missing_ok=True)
    c.py("tools/assets/build_display_plan.py", c.game)


def rounds_maps(c):
    c.py("tools/assets/export_rounds.py", c.game, c.out / "data")
    keys = sorted({Path(b).name[4:].split("_scenes_all_")[0] for b in glob.glob(str(c.aa / "map_*_scenes_all_*.bundle"))} - {"baseeditormap"})
    # One map pair measured 0.16-0.26 GiB peak working set; 1 GiB each leaves ample headroom.
    c.parallel("Maps", [["tools/assets/export_map_pair.py", c.game, k, c.out / "maps", c.out / f"models/map_{k}"] for k in keys
                        if not ((c.out / f"maps/{k}/map.json").exists() and (c.out / f"models/map_{k}/meta.json").exists())], 1 << 30)


def map_mechanics(c):
    """Removeables, map events, clickable items and prop scripts (maps/<key>/mechanics.json)."""
    keys = sorted({Path(b).name[4:].split("_scenes_all_")[0] for b in glob.glob(str(c.aa / "map_*_scenes_all_*.bundle"))})
    # Only playable maps: baseeditormap has no map.json.
    keys = [k for k in keys if (c.out / f"maps/{k}/map.json").exists()]
    c.py("tools/assets/export_map_mechanics.py", c.game, c.out / "maps", *keys)
    c.py("tools/assets/export_map_clips.py", c.game, c.out / "maps", *keys)
    # The co-op divisions' placement areas, the same for every map (Game.coopLayouts).
    c.py("tools/assets/export_coop_areas.py", c.game, c.out / "game/coop_areas.json")


def map_props(c):
    """Map props' idle animation (models/map_<key>/motion.json: the Animators that sway trees,
    bushes and grass, map_motion.rs) and the scenes' transparent materials (blend.json)."""
    keys = sorted(p.parent.name[4:] for p in (c.out / "models").glob("map_*/meta.json"))
    c.py("tools/assets/export_map_blend.py", c.game, *keys)
    # Four maps a process (a few seconds each); 2 GiB covers the largest scenes (-ouch).
    c.parallel("Map props", [["tools/assets/export_map_motion.py", c.game, *keys[i:i + 4]]
                             for i in range(0, len(keys), 4)], 2 << 30)


def map_editor(c):
    """The Map Editor's items for community custom maps (docs/dev/research/custom-maps.md):
    map_editor/map_editor.json (props with their baked areas, stamps, area / terrain / track
    textures) and their textures, then the props' models (models/map_editor) and ambient effects."""
    c.py("tools/assets/export_map_editor.py", c.game, c.out / "map_editor")
    c.py("tools/assets/export_map_editor_models.py", c.game)


def catalogs(c):
    cat = c.game / "BloonsTD6_Data/StreamingAssets/aa/catalog.bin"
    c.parallel("Catalogs", [
        ["tools/assets/catalog_guids.py", cat, c.out / "catalog_guids.json"],
        ["tools/assets/catalog_audio.py", cat, c.out / "catalog_audio.json"],
        ["tools/assets/catalog_audio.py", cat, c.out / "catalog_prefabs.json", "prefab"],
        ["tools/assets/catalog_audio.py", cat, c.out / "catalog_sprites.json", "png"],
        ["tools/assets/index_sprite_guids.py", c.game, c.out / "catalog_sprite_paths.json"]], UI_WORKER)


def sprites(c):
    # The full export includes the gameplay atlases. Exporting those first decoded and
    # wrote the exact same sprites twice on every fresh installation.
    c.parallel("Sprites and fonts", [
        ["tools/assets/export_sprites.py", c.game, c.out / "sprites"],
        ["tools/assets/export_font.py", c.game, "localization_assets_all", "Btd6FontTitleSDF", "Luckiest Guy", c.out / "fonts/title"],
        ["tools/assets/export_font.py", c.game, "localization_assets_all", "Btd6FontBodySDF", "Source Sans Pro", c.out / "fonts/body"],
        ["tools/assets/export_text.py", c.game, c.out / "text", "localization_assets_all_*.bundle",
         "Assets/Data/Localization/Locs/English/English.xml"]], UI_WORKER)


def languages(c):
    """Every language's text table, its fonts (and their fallbacks) and the Language screen's list
    (text/languages.json): export_languages.py, docs/dev/research/languages.md."""
    c.py("tools/assets/export_languages.py", c.game, c.out)


def mapset(c):
    """MapSet (map ids, tiers, music); matches map images, so it runs after sprites."""
    c.py("tools/assets/export_mapset.py", c.game, c.out / "data/mapset.json")
    # Where the game's menus read it (frontend.rs, local_profile.rs, main.rs).
    (c.out / "ui").mkdir(exist_ok=True)
    shutil.copyfile(c.out / "data/mapset.json", c.out / "ui/mapset.json")


def drop_map_models(c):
    """Once, on installs from before rounds_maps 3: remove the maps' models (their meta.json, which
    the step checks) so they are exported again with one-bone skinned meshes posed by their bones."""
    models = c.out / "models"
    dropped = 0
    for meta in models.glob("map_*/meta.json") if models.is_dir() else []:
        meta.unlink(missing_ok=True)
        dropped += 1
    print(f"{dropped} map models will be exported again", flush=True)


def drop_castle_revenge_map(c):
    """Once, on installs from before rounds_maps 7: remove Castle Revenge's map.json (which the step
    checks) so it is exported again without the paths under its inactive "Paths" group (the only map
    with such paths; map_mechanics 17 then adds its logic again)."""
    (c.out / "maps/castlerevenge/map.json").unlink(missing_ok=True)


# The maps with a rotated level over their track nodes or areas (export_map.qrot_f32, P-QUATMULVEC).
QUATMULVEC_MAPS = ("ascent", "darkpath", "mushroomgrotto", "scrapyardderby", "spapits", "spillway", "trickytracks")


def drop_rotated_maps(c):
    """Once, on installs from before rounds_maps 8: remove the map.json of the maps with a rotated
    level (which the step checks) so they are exported again with the native rotation's f32 rounding
    (Spillway's track points, area corners on Ascent / Dark Path / Mushroom Grotto; map_mechanics 19
    then adds their logic again)."""
    for k in QUATMULVEC_MAPS:
        (c.out / f"maps/{k}/map.json").unlink(missing_ok=True)


def drop_sold_anim_maps(c):
    """Once, on installs from before rounds_maps 9: remove the models (their meta.json, which the
    step checks) of the maps with a PlayAnimationOnRemoveableSold, so they are exported again with
    its inactive animationPrefab ("inactive" parts: Cracked's pickaxe worker)."""
    for mech in (c.out / "maps").glob("*/mechanics.json") if (c.out / "maps").is_dir() else []:
        if "PlayAnimationOnRemoveableSold" in mech.read_text(encoding="utf-8"):
            (c.out / f"models/map_{mech.parent.name}/meta.json").unlink(missing_ok=True)


def drop_event_object_maps(c):
    """Once, on installs from before rounds_maps 11: remove the models (their meta.json, which the
    step checks) of the maps with HolidaySkin scripts, so they are exported again with their event
    objects ("events" parts, Settings > Map Decorations)."""
    for mech in (c.out / "maps").glob("*/mechanics.json") if (c.out / "maps").is_dir() else []:
        if "EventObjects" in mech.read_text(encoding="utf-8"):
            (c.out / f"models/map_{mech.parent.name}/meta.json").unlink(missing_ok=True)


def drop_scaled_root_sprites(c):
    """Once, on installs from before extended_towers 11: export again the sprite projectiles whose
    prefab root is scaled (their size now ignores it, as the game does)."""
    for name in ("GreenGlueSplatter", "BOMBParagonClusterBomb2", "BOMBParagonClusterBomb3", "DarkDungeonsProjectileLvl1"):
        (c.out / "models/projectiles" / name / ".export_complete").unlink(missing_ok=True)


def drop_skinned_projectiles(c):
    """Once, on installs from before extended_towers 5: forget the projectile meshes with skinned
    parts (their .export_complete, which export_projectiles.py checks) so they are exported again:
    one-bone skinned meshes posed by their bones, and what an Animator drives posed as its clips
    leave it (Blade Trap, Coffin Drop, the Sniper Paragon crates, the Beast Handler's beasts,
    Mermonkey's tentacles)."""
    folder = c.out / "models/projectiles"
    dropped = 0
    for meta in folder.glob("*/meta.json") if folder.is_dir() else []:
        try:
            parts = json.loads(meta.read_text(encoding="utf-8")).get("parts", [])
        except (OSError, ValueError, AttributeError):
            continue
        if any(isinstance(p, dict) and p.get("skinned") for p in parts):
            (meta.parent / ".export_complete").unlink(missing_ok=True)
            dropped += 1
    print(f"{dropped} projectile meshes will be exported again", flush=True)


def drop_geraldo_item_models(c):
    """Once, on installs from before extended_towers 10: remove Geraldo's shop-item models
    (models/subtowers/<the base / model of every game.json geraldo item tower>) so
    export_tower_assets.py exports them again. They were made before exports read the animation
    controller's placementConfigs, so their clips carry no roles and the ShootyTurret didn't
    unfold as it is made (meta.json "role": "place")."""
    try:
        game = json.loads((c.out / "game/game.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return
    names = set()

    def visit(v):
        if isinstance(v, dict):
            names.update(v[k] for k in ("base", "model") if isinstance(v.get(k), str) and v[k])
            for x in v.values():
                visit(x)
        elif isinstance(v, list):
            for x in v:
                visit(x)

    visit(game.get("geraldo") or [])
    dropped = 0
    for n in sorted(names):
        folder = c.out / "models/subtowers" / n
        if folder.is_dir() and not folder.is_symlink():
            shutil.rmtree(folder, ignore_errors=True)
            dropped += 1
    print(f"{dropped} Geraldo shop item models will be exported again", flush=True)


def drop_textureless_effects(c):
    """Once, on installs from before particles 5: remove the effects with a drawn particle
    material but no texture, so every step that exports effects makes them again. On 58.0 a
    material in asset_references takes its texture from asset_library, which loads from its cached
    CAB files: export_particles.py looked only inside bundles, and wrote no texture."""
    folder = c.out / "effects"
    dropped = 0
    for meta in folder.glob("*/effect.json") if folder.is_dir() else []:
        try:
            nodes = json.loads(meta.read_text(encoding="utf-8")).get("nodes", [])
        except (OSError, ValueError, AttributeError):
            continue
        if any(isinstance(n, dict) and isinstance(n.get("renderer"), dict) and n["renderer"].get("material")
               and n["renderer"].get("enabled", True) and "texture" not in n["renderer"] for n in nodes):
            shutil.rmtree(meta.parent, ignore_errors=True)
            dropped += 1
    print(f"{dropped} effects will be exported again with their textures", flush=True)


def drop_vertex_frame_models(c):
    """Once, on installs from before skin.bin: remove animated models stored as vertex frames so
    the exporters write them again as skinning data (a much smaller form). Maps are static."""
    models = c.out / "models"
    if not models.is_dir():
        return
    names = ("anim.bin", "anim.bin.z", "anim.bin.dz", "anim_q.bin", "anim_q.bin.z", "anim_q.bin.dz", "anim_q.bin.wz")
    dropped = 0
    for directory, folders, files in os.walk(models):
        if "meta.json" in files and any(n in files for n in names) and "skin.bin" not in files:
            # Only the marker the exporters check: a re-export replaces the rest of the folder.
            for name in names + ("meta.json",):
                (Path(directory) / name).unlink(missing_ok=True)
            dropped += 1
    print(f"{dropped} animated models will be stored in the smaller form", flush=True)


def drop_outline_models(c):
    """Once, on installs from before the outline pass's rule (export_animated.py "vertex_outline"):
    remove the animated models' meta.json, the marker the exporters check, so the model steps
    export them again with the game's outlines (none on LitMonkey / 3DMoab / Shader Graph parts,
    _OutlineColor.a wide on SimpleUnlitOutline ones). Maps are static."""
    models = c.out / "models"
    if not models.is_dir():
        return
    dropped = 0
    for directory, folders, files in os.walk(models):
        if "meta.json" in files and "outline.bin" in files:
            meta = Path(directory) / "meta.json"
            try:
                fresh = json.loads(meta.read_text(encoding="utf-8")).get("vertex_outline")
            except (OSError, ValueError, AttributeError):
                fresh = False
            if not fresh:
                clear_model(Path(directory))
                dropped += 1
    print(f"{dropped} animated models will be exported again with the game's outlines", flush=True)


def clear_model(folder):
    """A model to export again: its own files and tex/ (a re-export kept the old textures, which
    the new one names differently), not the models below it (a tower's tiers/); the folder itself
    once empty, so pending_models (which skips a name with a folder) exports its ones again."""
    for entry in list(folder.iterdir()):
        if entry.is_file() or entry.is_symlink():
            entry.unlink(missing_ok=True)
        elif entry.name == "tex":
            shutil.rmtree(entry, ignore_errors=True)
    if not any(folder.iterdir()):
        folder.rmdir()


def repair_dropped_models(c, state):
    """Once, on installs updated by 0.815-0.818: drop_outline_models removed only meta.json, so the
    models no step re-exported (pending_models skips a name with a folder) were left without it.
    Those folders are cleared and the steps that own them run again."""
    models = c.out / "models"
    if state.get("repaired_dropped_models") or not models.is_dir():
        return False
    broken, orphans = [], []
    for d, folders, files in os.walk(models):
        if "outline.bin" in files and "meta.json" not in files:
            broken.append(Path(d))
        # (And the compressed copies of the textures a re-export renamed: a .bct beside no PNG,
        # which a fresh install never has.)
        orphans += [Path(d, f) for f in files if f.endswith(".bct") and f[:-4] + ".png" not in files]
    for folder in broken:
        clear_model(folder)
    # (The textures with no PNG beside them stay: pack_storage leaves the PNG out of an install where its
    # .bct is the one drawn, so a .bct without a PNG is no longer a sign of a stale export.)
    orphans = []
    state["repaired_dropped_models"] = 1
    if broken:
        for step in ("extended_towers", "frontend", "pending_models", "anim_states"):
            state["done"].pop(step, None)
    print(f"{len(broken)} models without their meta.json will be exported again; {len(orphans)} stale textures removed", flush=True)
    return True


def tower_models(c):
    # Load shared Unity bundles once per bounded group, rather than once per model. Each prefab's
    # bundle by the container index (58.0 moved DartMonkey.prefab to asset_library).
    paths = c.containers()
    holder = lambda prefab, default: paths[prefab].rsplit("_", 1)[0] if prefab in paths else default
    dart = "Assets/Monkeys/DartMonkey/Graphics/DartMonkey.prefab"
    jobs = [[str(c.out / "models/DartMonkey"), holder(dart, "asset_references_assets_all"), dart]]
    special = {"WizardMonkey": "Wizard", "MonkeyVillage": "MonkeyVillage", "Desperado": "000-Desperado"}
    folder = {"MonkeyVillage": "graphics"}
    for t in ["WizardMonkey", "MonkeyVillage", "Desperado", "TackShooter", "BombShooter", "SniperMonkey", "BoomerangMonkey",
              "IceMonkey", "GlueGunner", "NinjaMonkey", "SuperMonkey", "SpikeFactory", "BananaFarm", "Druid", "Alchemist",
              "MortarMonkey", "DartlingGunner", "EngineerMonkey"]:
        prefab = f"Assets/Generated/Assets/Monkeys/{t}/{folder.get(t, 'Graphics')}/{special.get(t, t)}.prefab"
        jobs.append([str(c.out / f"models/{t}"), holder(prefab, "generated_assets_all"), prefab])
    plan = c.out / ".base_model_jobs.json"
    atomic_write(plan, json.dumps(jobs))
    try:
        c.py("tools/assets/build_display_plan.py", c.game, *TOWERS)
        # The projectile displays need only the display plans: beside the tiers (as
        # export_tower_assets.py does). The base models go on the tiers' workers.
        projectiles = c.beside("tools/assets/export_projectiles.py", c.game)
        c.py("tools/assets/export_tower_tiers.py", c.game, "--extra-jobs", plan, *TOWERS, progress=(0., .98))
        projectiles()
    finally:
        plan.unlink(missing_ok=True)


def misc_art(c):
    c.parallel("Art", [
        ["tools/assets/export_textures.py", c.game, c.out / "ui", "Assets/Monkeys/Materials/Range.png",
         "Assets/Icons/PlayerIcon/HandCursorDefault.png", "Assets/Icons/PlayerIcon/HandCursorDownDefaultSprite.png"],
        ["tools/assets/export_cursor.py", c.game],
        ["tools/assets/export_bloon_displays.py", c.game, c.out / "bloon_displays"],
        ["tools/assets/export_effect_sprites.py", c.game, "Assets/Bloons/Graphics/Effects/Pop.prefab", c.out / "effects/pop"]], UI_WORKER)


def upgrade_art(c):
    paths = c.containers()
    jobs = []
    portraits_all = [p for p in paths if p.startswith("Assets/ResizedImages/MonkeyPortraits/")]
    # Keep the original tower order for names shared by multiple towers.
    for t in TOWERS + ["MonkeySub", "MonkeyBuccaneer", "BeastHandler", "Skywarden", "Mermonkey", "Bloonscrapper"]:
        icon_dir = {"Druid": "DruidMonkey", "DartlingGunner": "DartlingMonkey"}.get(t, t)
        icons = [p for p in paths if p.startswith(f"Assets/ResizedImages/UI/UpgradeIcons/{icon_dir}/")]
        if icons:
            jobs.append({"out": str(c.out / "ui/upgrades"), "paths": icons, "prefix_numeric": t})
        dirs = {os.path.dirname(p) for p in portraits_all if p.lower().endswith(f"-{t}.png".lower())}
        portraits = [p for p in portraits_all if os.path.dirname(p) in dirs]
        if portraits:
            jobs.append({"out": str(c.out / f"ui/portraits/{t}"), "paths": portraits})
    # The Insta Monkeys' icons (TowerModel.instaIcon; the Powers page's Insta collection).
    insta = [p for p in paths if p.startswith("Assets/ResizedImages/InstaMonkeyIcons/")]
    if insta:
        jobs.append({"out": str(c.out / "sprites/InstaMonkeyIcons"), "paths": insta})
    plan = c.out / ".upgrade_art_jobs.json"
    atomic_write(plan, json.dumps(jobs))
    try:
        c.py("tools/assets/export_textures.py", c.game, "--jobs", plan)
    finally:
        plan.unlink(missing_ok=True)


def ingame_ui(c):
    p = "Assets/UI - New/InGameUi/Prefabs"
    themes = [x for x in c.containers() if "/TowerSelectionMenuPrefabs/TSMTheme" in x and x.endswith(".prefab")]
    b = "Assets/ResizedImages/UI/BigPanels"
    dump, prefabs = "tools/assets/dump_ui_prefab.py", c.out / "ui/prefabs"
    c.parallel("In-game UI", [
        [dump, c.game, prefabs,
         f"{p}/BossUI-RushUi.prefab", f"{p}/PowersMenu.prefab", f"{p}/GameMessageManager.prefab", f"{p}/MainHudLeftAlign.prefab", f"{p}/MainHudRightAlign.prefab", f"{p}/LeastCashUsed.prefab", f"{p}/RightPanel.prefab", f"{p}/TowerSelectionMenu.prefab", f"{p}/RemovablePanel.prefab",
         f"{p}/TowerSelectionMenuPrefabs/TSMThemeDefault.prefab", "pid:6659321379417877030=TowerPurchaseButton",
         f"{p}/TowerSelectionMenuPrefabs/TSMThemeMortarMonkey.prefab", f"{p}/TowerSelectionMenuPrefabs/TSMThemeSelectPointInput.prefab"],
        [dump, c.game, prefabs, *themes],
        # The AbilityMenu along the bottom left and its buttonPrefab (StackedAbilityButton).
        [dump, c.game, prefabs, f"{p}/AbilitiesPanel.prefab",
         "field:Abilities16:9/AbilityMenu.buttonPrefab=StackedAbilityButton"],
        [dump, c.game, prefabs,
         "scene:PauseMenuPanel=PauseScreen", "scene:UpgradeScreen=UpgradeScreen",
         "scene:ForegroundScreen=CommonForeground", "scene:CommonBackground=CommonBackground",
         "field:UpgradeScreen/UpgradeScreen.upgradePrefab=UpgradeDetails",
         "field:UpgradeScreen/UpgradeScreen.upgradePopupPrefab=UpgradePopup",
         "field:UpgradeScreen/UpgradeScreen.upgradePopupLeftPrefab=UpgradePopupLeft"],
        # The pause screen's Animators (the jukebox EQ, the Drag & Drop radio); the upgrade
        # screen's (its Open clip's path lines, the selected upgrade's pulse).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", "PauseScreenUI", "TowerUpgradesUI"],
        # RightPanel's CancelPurchase animators (placement cancel / Lock & Drop confirm buttons).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", f"prefab:{p}/RightPanel.prefab",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        # GameMessageManager's Animators (the HelperMessage slide, HintMessage controller).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", f"prefab:{p}/GameMessageManager.prefab",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        # The in-game Powers menu's Animators (its open / close slide).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", f"prefab:{p}/PowersMenu.prefab",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        # The map obstacle popup's Animators (RemovableAnim Open / Close, its buttons' GlobalButtonAnimation).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", f"prefab:{p}/RemovablePanel.prefab",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        # Geraldo's shop Animators (its open / close, the item cards' states).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", f"prefab:{p}/GeraldoShop.prefab",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        ["tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "ui_*.bundle",
         "CircleUi", "ControlBtn", "GlowUi", "GlowyStar", "GodRay", "GodRaySmallUi", "LightGradientWhite", "PerksBtn",
         "ResetIcon", "SmallPanelWhite", "SpeechBubblePoint", "SpeechBubbleSquare", "TowerContainerT5Bottom",
         "TowerContainerT5Top", "YellowRibbonShop", "GiftboxIconSmall", "TowerContainerMilitaryLarge",
         "TowerContainerHeroLarge", "TowerContainerParagonLarge"],
        ["tools/assets/export_textures.py", c.game, c.out / "ui/panels",
         *[f"{b}/{n}.png" for n in ["TowerContainerPrimary", "TowerContainerPrimaryLarge", "TowerContainerMilitary",
                                     "TowerContainerMagic", "TowerContainerMAgicLarge", "TowerContainerSupport",
                                     "TowerContainerSupportLarge", "TowerContainerHero"]]]], UI_WORKER)


def game_data(c):
    root_index = struct.unpack("<i", (c.out / "game_model/sim_model.bytes").read_bytes()[-4:])[0]
    c.py("tools/assets/build_game_data.py", c.out, "tutorial", root_index)
    # The bloon overlay table (game.json "overlays": each overlay type's prefab per bloon class), which
    # build_game_data.py keeps from the previous game.json: without it a fresh install planned 122
    # of the 279 overlay prefabs (plan_overlays.py's "<class><type>" guess).
    c.py("tools/assets/export_overlays.py", c.game)
    # The arrows run along the track between rounds (game/track_arrows.json and its sprite).
    c.py("tools/assets/export_track_arrows.py", c.game, c.out)
    # The client's Monkey Knowledge models (game_mk.json) were built from the old game.json: drop
    # their key so the client rebuilds them from the new one.
    (c.out / "game/game_mk.key").unlink(missing_ok=True)
    c.py("tools/assets/export_missing_upgrade_icons.py", c.game)


def extended_towers(c):
    # Include every current tower/hero and all paragon, air-unit and pet displays.
    # A short hand-maintained list omitted most paragons and all hero models.
    game = json.loads((c.out / "game/game.json").read_text(encoding="utf-8"))
    towers = game["tower_tiers"]
    # Installs from before the Genie's shots were planned; tower_models doesn't run again for them.
    # (export_tower_assets rebuilds every listed tower's plan first, so only when Geraldo isn't listed.)
    if "Geraldo" not in towers:
        c.py("tools/assets/build_display_plan.py", c.game, "Geraldo")
    # (With the heroes' portraits, beside its models: export_hero_portraits.py.)
    c.py("tools/assets/export_tower_assets.py", c.game, *towers, "--with-hero-portraits")


def core_menus(c):
    prefabs = c.out / "ui/prefabs"
    c.parallel("Menus", [
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs,
         *[f"scenefile:{path}={name}" for name, path in CORE_SCENES.items()],
         "Assets/UI - New/Popups/Prefabs/CommonPopup.prefab",
         "Assets/UI - New/Popups/Prefabs/ParagonConfirmationPopup.prefab",
         # PopupScreen.setValuePopup: sandbox Set Cash / Set Health (InGame.CheatSetCash).
         "Assets/UI - New/Popups/Prefabs/SetValuePopup.prefab",
         # PopupScreen.setNamePopup: a Named Monkey's name (InGame.SetNamedMonkeyName).
         "Assets/UI - New/Popups/Prefabs/SetNamePopup.prefab",
         # PopupScreen.eventPopupPR / apopalypseWarningPopup: the modes' start popups
         # (InGame.CheckGameType: CHIMPS, Half Cash, Impoppable, Deflation; Apopalypse).
         "Assets/UI - New/Popups/Prefabs/FirstTimePanel.prefab",
         "Assets/UI - New/Popups/Prefabs/ApopalypsePanel.prefab",
         "Assets/UI - New/InGameUi/Prefabs/SandboxBloonsMenu.prefab",
         "Assets/UI - New/InGameUi/Prefabs/BuffManager.prefab",
         "Assets/UI - New/InGameUi/Prefabs/GeraldoShop.prefab",
         "field:SandboxBloonsMenu/BloonMenu.spawnBloonButtonPrefab=SpawnBloonButton",
         # LanguageSelectScreen.buttonPrefab: one Language screen entry (languages.md).
         "field:LanguageSelectScreen/LanguageSelectScreen.buttonPrefab=LanguageSelectButton",
         # DefeatScreen.bloonCauseDeathDisplayPrefab: a Bloons Leaked entry.
         "field:DefeatPanel/DefeatScreen.bloonCauseDeathDisplayPrefab=BloonCauseDeathDisplay"],
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime",
         "MainMenuUi", *[name for name in CORE_SCENES if name != "MainMenuUI"]],
        # The sandbox bloon menu's slide in / out (SandBoxSlideOut).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime",
         "prefab:Assets/UI - New/InGameUi/Prefabs/SandboxBloonsMenu.prefab=SandboxBloonsMenu"],
        # The mode start popups' scale in / out (FirstTimePopUpAnim, ApopalypsePopUpAnim).
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime",
         "prefab:Assets/UI - New/Popups/Prefabs/FirstTimePanel.prefab=FirstTimePanel",
         "prefab:Assets/UI - New/Popups/Prefabs/ApopalypsePanel.prefab=ApopalypsePanel",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}]], UI_WORKER)
    # ApopalypsePanel's sprites outside the atlases (its chain fence, sign panel and pole).
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "@assets",
         "ChainLinkTile", "WarningPanel", "WarningSignPole")
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "ui_scenes_all_*.bundle", "SignScrew")
    c.py("tools/assets/resolve_ui_sprites.py", c.game, c.out, "@assets",
         *CORE_SCENES, "CommonPopup", "ParagonConfirmationPopup", "SetValuePopup", "SetNamePopup", "SandboxBloonsMenu", "SpawnBloonButton", "BuffManager", "GeraldoShop",
         "BloonCauseDeathDisplay")


def tower_indices(c):
    """Repair indices on existing installs, reusing all completed animation bakes."""
    data = json.loads((c.out / "game/game.json").read_text(encoding="utf-8"))
    c.py("tools/assets/export_tower_tiers.py", c.game, *data["tower_tiers"])


def particles(c):
    game = json.loads((c.out / "game/game.json").read_text(encoding="utf-8"))
    names = {"UpgradeEffect", "UpgradeEffectTier5", "HeroUpgradeEffect", "HeroUpgradeEffectLv20", "SellEffect"}

    def visit(value):
        if isinstance(value, dict):
            for key, item in value.items():
                # (degree_text: ParagonTowerModel.degreeTextEffectId, the degree pop-up over a new Paragon.)
                if key == "fx" or key.endswith("_fx") or key == "degree_text":
                    effect = item[0] if isinstance(item, list) and item else item
                    if isinstance(effect, str) and effect:
                        names.add(effect)
                    # [[effect, scale], ...] (contact_fx, expire_fx, eject_fx ...): every entry's effect.
                    if isinstance(item, list):
                        for entry in item:
                            first = entry[0] if isinstance(entry, list) and entry else entry
                            if isinstance(first, str) and first:
                                names.add(first)
                visit(item)
        elif isinstance(value, list):
            for item in value:
                visit(item)

    visit(game)
    # What Geraldo's items show on the towers they buff (buffDisplayPath, a display GUID).
    buffs = [g for item in game.get("geraldo") or [] if (g := (item.get("params") or {}).get("buffDisplayPath"))]
    if buffs:
        catalog = json.loads((c.out / "catalog_prefabs.json").read_text(encoding="utf-8"))
        names.update(catalog[g].removesuffix(".prefab") for g in buffs)
    index = c.containers()
    paths = []
    for name in sorted(names):
        matches = sorted(path for path in index if path.endswith(f"/{name}.prefab"))
        # (A BTD6 update can rename or duplicate a prefab: setup carries on without that effect, or
        # with the first match, rather than stopping; the log names it for fixing.)
        if not matches:
            print(f"WARNING effect {name}: no prefab of that name; not exported", flush=True)
            continue
        if len(matches) > 1:
            # (Several variants of one name: the model's own prefab, the baked Assets/Generated copy and
            # the one in an Effects folder, which is what the effect plays: GlueSplatter, IceShards...)
            fx_only = [m for m in matches if "/effects/" in m.lower() and not m.startswith("Assets/Generated/")]
            matches = fx_only or matches
            print(f"WARNING effect {name}: {len(matches)} prefabs of that name; using {matches[0]}", flush=True)
        paths.append(matches[0])
    script, effects = "tools/assets/export_particles.py", c.out / "effects"
    # Separate processes bound UnityPy memory across maps. A process keeps its loaded tower
    # bundle for every tower it is given, so towers go in a few groups (one load each)
    # instead of one process per tower. Every job writes its own effect folders.
    towers = list(game["tower_tiers"])
    # 12 groups: with big bundles read from the disk cache (unitypy_lowmem) a load is cheap, while
    # 4 groups left one slow group running long after the others (Sniper + Ninja: 79 s on a Mac).
    groups = max(1, min(12, len(towers)))
    jobs = [[script, c.game, effects, *paths], [script, c.game, effects, "projectiles"]]
    # Air units' displays (Heli, Ace, the Bloonscrapper x-x-3+ Hoverscrapper's wind circle and jet
    # flames): their particle systems as air_<display>, played on the model's joints (main.rs).
    air = set()

    def visit_air(value):
        if isinstance(value, dict):
            for key in ("air", "hover"):
                if isinstance(value.get(key), dict) and isinstance(value[key].get("display"), str):
                    air.add(value[key]["display"])
            for item in value.values():
                visit_air(item)
        elif isinstance(value, list):
            for item in value:
                visit_air(item)

    visit_air(game["tower_tiers"])
    air_jobs = []
    for name in sorted(air):
        matches = sorted((p for p in index if p.endswith(f"/{name}.prefab")), key=lambda p: ("/Monkeys/" not in p, p))
        if matches:
            air_jobs.append(f"air:{matches[0]}")
    if air_jobs:
        jobs.append([script, c.game, effects, *air_jobs])
    # Sub-towers' displays (the Sentry Paragon turret's lightning): their particle systems as sub_<model>.
    sub_jobs = []
    # (The towers' extra mesh displays too: the Mermonkey 5xx base's ink whirlpool.)
    subs = {d.name for k in ("subtowers", "extra") if (c.out / "models" / k).is_dir() for d in (c.out / "models" / k).iterdir()}
    for name in sorted(subs):
        matches = sorted((p for p in index if p.endswith(f"/{name}.prefab")), key=lambda p: ("/Monkeys/" not in p, p))
        if matches:
            sub_jobs.append(f"sub:{matches[0]}")
    if sub_jobs:
        jobs.append([script, c.game, effects, *sub_jobs])
    jobs += [[script, c.game, effects, *(f"tiers:{t}" for t in towers[i::groups])] for i in range(groups)]
    # Maps four to a process: most maps' effects take about a second, about what starting a
    # process (Python, UnityPy) costs; each map's bundles are freed before the next.
    maps = [f"scene:{m.parent.name}" for m in sorted((c.out / "maps").glob("*/map.json"))]
    jobs += [[script, c.game, effects, *maps[i:i + 4]] for i in range(0, len(maps), 4)]
    # Measured 0.94-1.09 GiB peak for tier and projectile processes.
    c.parallel("Effects", jobs, UI_WORKER)


def audio(c):
    c.py("tools/assets/export_audio.py", c.game)
    c.py("tools/assets/export_jukebox.py", c.game)
    # The menus' and HUD's click sounds (needs export_audio.py's audio/clip_index.json).
    c.py("tools/assets/export_ui_sounds.py", c.game)
    c.py("tools/assets/compress_audio.py", c.out / "audio")


def bloon_models(c):
    # Boss tiers' behaviours and models (game/bosses.json, models/bosses): read by nothing below
    # until compact_anims, so they export beside the rest.
    bosses = c.beside("tools/assets/export_bosses.py", c.game)
    # The sim's animation curves (game/anim_curves.json): the boss spawns' flights.
    c.py("tools/assets/export_anim_curves.py", c.game)
    c.py("tools/assets/export_bloon_models.py", c.game)
    c.py("tools/assets/export_powers.py")
    # Bloon overlays (glue, ice, bleed... on each bloon class: WhiteRegrowGlueBasic, MoabIce).
    c.py("tools/assets/plan_overlays.py")
    # The displays both planned (the Power projectiles': Cash Drop's crate, the track items; the
    # overlays), in one run: one load of each bundle.
    names = set()
    for planned in ("Powers", "Overlays"):
        plan = json.loads((c.out / f"display_plans/{planned}.json").read_text(encoding="utf-8"))
        names |= {p["name"] for p in plan["projectiles"].values()}
    c.py("tools/assets/export_projectiles.py", c.game, *sorted(names))
    # The towers Powers place (game.json power_towers): display plans, models and portraits.
    game = json.loads((c.out / "game/game.json").read_text(encoding="utf-8"))
    c.py("tools/assets/export_tower_assets.py", c.game, *sorted({t["name"] for t in game.get("power_towers", {}).values()}))
    bosses()
    c.py("tools/assets/compact_anims.py", c.out / "models")


def frontend(c):
    prefabs = c.out / "ui/prefabs"
    # What each Trophy Store item changes in game (game/trophy_changes.json, its models, effects,
    # sprites and emote prefabs): it reads only earlier steps' catalogs and indexes, so it runs
    # beside the rest until the menu chrome, which reads every prefab (the emotes' too).
    trophies = c.beside("tools/assets/export_trophy_changes.py", c.game, c.out)
    backgrounds = [k for k in c.containers() if "/Heroes/HeroBackgrounds/" in k and k.endswith(".prefab")]
    c.parallel("Front-end scenes", [
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs,
         *[f"scenefile:Assets/UI - New/Scenes/{s}.unity={s}" for s in FRONTEND_SCENES],
         "scenefile:Assets/Main/Scenes/LoadingUI.unity=LoadingUI", "Assets/UI - New/Popups/Prefabs/BloonsMonkeyTalesPopup.prefab"],
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs, *backgrounds,
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;@assets"}],
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", "MainMenuUi", "LoadingUI", *FRONTEND_SCENES, "DifficultySelectUI", "ModeSelectUI", "SettingsUI", "AccessibilitySettingsUI", "HotkeysUI"],
        # (These read none of the above.) The hero skin images (PNG encoding: most of
        # export_frontend_data) apart from its data, which needs the scenes.
        ["tools/assets/export_frontend_data.py", c.game, c.out, "--images-only"],
        ["tools/assets/export_rank_info.py", c.game, c.out],
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs,
         "field:StoreScreen/StoreScreen.productButtonSmallPrefab=StoreProductSmall",
         "field:StoreScreen/StoreScreen.productButtonLargePrefab=StoreProductLarge",
         "field:TrophyStoreScreen/TrophyStoreScreen.trophyPrefab=TrophyStoreCard",
         "Assets/UI - New/Prefabs/Store/Loot/SmallBaseLootItem.prefab",
         "Assets/UI - New/Prefabs/Store/Loot/SmallInstaTowerLootItem.prefab"]], UI_WORKER)
    # The menus' data from those scenes, in three independent chains side by side (each step reads
    # what the one before it in its chain wrote; nothing reads another chain's files).
    c.parallel("Front-end data", [
        # Heroes (sort_heroes reads hero_shop.json and rank_info.json), then the Power portraits
        # (powers.json).
        Chain([["tools/assets/export_frontend_data.py", c.game, c.out],
               ["tools/assets/sort_heroes.py", c.out],
               ["tools/assets/export_power_portraits.py", c.game, c.out]]),
        # No Legends menu: the Legends DLC modes aren't supported (DEVIATIONS.md 4).
        Chain([[f"tools/assets/{s}.py", c.out] for s in ["export_knowledge_menu", "export_upgrade_xp", "export_social_menu"]]),
        # One after the other: both write ui/menu_icons.
        Chain([["tools/assets/export_store_menu.py", c.game, c.out],
               ["tools/assets/export_menu_catalogs.py", c.game, c.out, "--images"]])], UI_WORKER)
    trophies()
    # The pets' Animator controllers (models/pets/<display>/animator.json), beside their models.
    c.py("tools/assets/export_pet_animators.py", c.game, c.out)
    c.py("tools/assets/export_menu_chrome.py", c.game, c.out)


def startup(c):
    """Splash, initial loading and title screens, account management and the version line."""
    ensure_metadata(c)
    prefabs = c.out / "ui/prefabs"
    boot = "*_monoscripts_*.bundle;initial_loading_ui_scenes_all_*.bundle;sprite_atlases_assets_all_*.bundle;localization_assets_all_*.bundle;@assets"
    c.parallel("Startup screens", [
        ["tools/assets/export_startup_plane.py", c.game, c.out],
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs,
         "scenefile:Assets/Main/Scenes/NinjaKiwiSplashUI.unity=NinjaKiwiSplashUI",
         "scenefile:Assets/Main/Scenes/InitialLoadingUI.unity=InitialLoadingUI", {"RRBTD6_UI_BUNDLES": boot}],
        ["tools/assets/dump_ui_prefab.py", c.game, prefabs,
         "scenefile:Assets/Main/Scenes/TitleScreenUI.unity=TitleScreenUI",
         "scenefile:Assets/Main/Scenes/DataConflictUI.unity=DataConflictUI",
         "scenefile:Assets/UI - New/Scenes/AccountManagementUI.unity=AccountManagementUI",
         "scenefile:Assets/UI - New/Scenes/LinkAccountUI.unity=LinkAccountUI",
         "Assets/UI - New/Popups/Prefabs/LogoutPopup.prefab"],
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", "NinjaKiwiSplashUI", "InitialLoadingUI",
         "TitleScreenUI", "DataConflictUI", "AccountManagementUI", "LinkAccountUI",
         {"RRBTD6_UI_BUNDLES": "*_monoscripts_*.bundle;initial_loading_ui_scenes_all_*.bundle;ui_scenes_all_*.bundle;@assets"}]], UI_WORKER)
    # One after another: each updates the folder's shared borders file.
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "ui_scenes_all_*.bundle", "TitleBg", "BTD6Logo")
    # The splash and initial loading screens' sprites live in their own scene bundle.
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "initial_loading_ui_scenes_all_*.bundle",
         "NZoA_RGB_Game Sector Logo_WhiteText", "NkLogoKiwiIcon", "NkLogoKiwiText", "NkLogoMask", "NkLogoNinjaText",
         "NkLogoText0", "NkLogoTextA", "NkLogoTextE", "NkLogoTextM", "NkLogoTextR", "NkLogoTextS", "NkLogoTextW",
         "NkSheenSquare", "DartpointIconInitialAsset", "GreenBtnLongInitialAsset", "LoadPlane01", "LoadPlaneProp01",
         "LoadPlaneScarf01", "LoadingCloud", "LoadingCloudPuff", "LoadingSky", "MainBGPanelBlueInitialAsset",
         "SmallSquareWhiteLoadBar", "TitleBannerCommonInitialAsset", "WhiteSquareGradientLoadBar", "YellowBtnLongInitialAsset")
    c.py("tools/assets/export_game_version.py", c.game, c.root / "research/dumps/methods-all.jsonl", c.out / "game_version.json")


def home(c):
    # The event panels (ui/prefabs, menu chrome) need nothing from the home world: beside it.
    events = c.beside("tools/assets/export_home_events.py", c.game, c.out)
    c.py("tools/assets/export_model.py", c.game, c.out / "models/mainmenu", "scene", "ui_scenes_all_",
         "cab:CAB-613509f63417784aa3960cd4dc66a279")
    # Each reads models/mainmenu and writes its own files under models/mainmenu_anim.
    c.parallel("Home world", [[f"tools/assets/{s}.py", c.game, c.out]
                              for s in ["export_home_animations", "export_home_vegetation", "export_home_interactions",
                                        "export_home_event_fx"]], UI_WORKER)
    events()


def social(c):
    # Both menus' sprite passes read every prefab dump and update sprites/MenuChrome/_borders.json
    # (resolve_ui_sprites, export_menu_chrome): side by side, one's update could be lost or see the
    # other's dumps half done. So only the event menus' dumps run beside the co-op menus, into a
    # folder of their own, moved into ui/prefabs after; their sprite passes follow: what a run one
    # after the other (co-op, then events) writes.
    stage = c.out / ".event_ui_stage"
    shutil.rmtree(stage, ignore_errors=True)
    stage.mkdir(parents=True)
    try:
        c.parallel("Co-op and event menus", [["tools/assets/export_coop_ui.py", c.game, c.out],
                                             ["tools/assets/export_event_ui.py", c.game, c.out, "--stage", stage]], UI_WORKER)
        for dump in sorted(stage.iterdir()):
            os.replace(dump, c.out / "ui/prefabs" / dump.name)
    finally:
        shutil.rmtree(stage, ignore_errors=True)
    c.py("tools/assets/export_event_ui.py", c.game, c.out, "--post")


MOD_EDITOR_PREFABS = ("ModPackageView", "ModPackageItemDisplay", "GameEditorEntityView", "ComponentGameView",
                      "ComponentTowerView", "ComponentBloonView", "ParameterEditorPanel", "ParameterModListPanel",
                      "ModEditorSidePanel", "ModEditorSectionHeader", "ModEditorParameterSlider",
                      "ModEditorParameterContainer", "ModEditorTag", "ModEditorTagContainer", "ModEditorTab",
                      "ModEditorTabGroup", "ModEditorUpgrade", "ModEditorItemDisplay", "IconStudio/IconStudio",
                      # 58.0's Mod Manager popup, its list row and the Mod List popup (mod_browser.rs).
                      "ModManagerUI", "SubscribedModItem", "ModListPopup",
                      # The round set view, the link type editor and the bloon children / visual states.
                      "ComponentRoundSetView", "LinkEditorPanel", "ModEditorChildrenContainer", "ModEditorChildCard",
                      "ModEditorVisualStatesContainer", "ModEditorVisualStatesCard",
                      # The sub-tower tab's list (ModEditorSecondaryItem is one row).
                      "ModEditorSecondaryItemsScroll", "ModEditorSecondaryItem")


def menu_additions(c):
    """New menu assets without invalidating already completed map/tower bakes."""
    c.parallel("Menu additions", [
        ["tools/assets/dump_ui_prefab.py", c.game, c.out / "ui/prefabs",
         "scenefile:Assets/UI - New/Scenes/DailyRewardUI.unity=DailyRewardUI",
         "scenefile:Assets/UI - New/Scenes/JukeboxUI.unity=JukeboxUI",
         # The rank up screens (level_up.rs).
         "scenefile:Assets/UI - New/Scenes/LevelUpUI.unity=LevelUpUI",
         "scenefile:Assets/UI - New/Scenes/LevelUpMonkeyMoneyUI.unity=LevelUpMonkeyMoneyUI",
         "scenefile:Assets/UI - New/Scenes/LevelUpKnowledgeUnlockUI.unity=LevelUpKnowledgeUnlockUI",
         # The co-op Custom match editor (challenge_editor.rs).
         "scenefile:Assets/UI - New/Scenes/ChallengeEditor.unity=ChallengeEditor",
         # Insta Monkeys' round-100 gift screen (insta.rs; the collection is PowersSelectUI's).
         "scenefile:Assets/UI - New/Scenes/RewardsUI.unity=RewardsUI",
         "field:JukeboxScreen/JukeBoxScreen.trackItemPrefab=JukeboxTrack",
         # 58.0's Content Browser (its Mods tab: mod_browser.rs) and its mod card.
         "scenefile:Assets/UI - New/Scenes/ContentBrowserUI.unity=ContentBrowserUI",
         "field:ContentBrowser/ContentBrowser.modPanelTemplate=ContentBrowserModPanel",
         # Its challenge card (the Challenges tab: community_index.rs).
         "field:ContentBrowser/ContentBrowser.chalPanelTemplate=ContentBrowserChallengePanel",
         # Its map card (the Maps tab: custom_maps.rs).
         "field:ContentBrowser/ContentBrowser.mapPanelTemplate=ContentBrowserMapPanel",
         # 58.0's Creator Hub (the Content Browser's Create on its Mods tab).
         "scenefile:Assets/UI - New/Scenes/CreatorHubUI.unity=CreatorHubUI",
         # 58.0's Mod Editor (mod_editor.rs): the mod's page, the editor's frame, the entity
         # browser, the tower / entity view, the value editor, the side panel and the pieces
         # its views clone; the Icon Studio's for later (docs/dev/MOD_EDITOR.md).
         *(f"Assets/UI - New/Prefabs/GameEditor/{p}.prefab" for p in MOD_EDITOR_PREFABS),
         *(f"Assets/UI - New/InGameUi/Prefabs/GameEditor/{p}.prefab" for p in ("GameEditorGridView", "GridListItemIcon")),
         "Assets/UI - New/Prefabs/Store/Loot/MediumBaseLootItem.prefab",
         "Assets/UI - New/Prefabs/Store/Loot/MediumInstaTowerLootItem.prefab"],
        ["tools/assets/export_ui_runtime.py", c.game, c.out / "ui/runtime", "DailyRewardUI", "JukeboxUI",
         "LevelUpUI", "LevelUpMonkeyMoneyUI", "LevelUpKnowledgeUnlockUI", "ChallengeEditor",
         "RewardsUI"]], UI_WORKER)
    # The rank up screens' sprites outside the atlases.
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "ui_scenes_all_*.bundle", "TutorialMonkey02")
    c.py("tools/assets/export_bundle_sprites.py", c.game, c.out / "sprites/_loose", "@assets",
         "MonkeyMoneyShop", "KnowledgePointShop")
    c.py("tools/assets/export_menu_chrome.py", c.game, c.out)
    c.py("tools/assets/export_home_buttons.py", c.game, c.out)


def profile_menu(c):
    """The profile page opened from the main menu's avatar."""
    c.py("tools/assets/export_profile_ui.py", c.game, c.out)


def builtin_ui_sprites(c):
    """Sprites UI prefabs reference outside the bundles the dump reads: Unity's built-in UISprite,
    Background, InputFieldBackground and UIMask (scrollbars, input fields, dropdowns) and
    PowerProBundleBanner. After every UI step, so a later dump can't bring the raw ids back."""
    names = sorted(p.stem for p in (c.out / "ui/prefabs").glob("*.json"))
    # (58.0 moved most menu sprites a scene references - the hero button's portrait, panels,
    # icons - out of the atlases into asset_library_assets_all: 2,200 Images had raw ids. "@assets":
    # every bundle holding art, tools/assets/bundle_index.py, wherever an update puts them.)
    for pattern in ("*_unitybuiltinassets_*.bundle", "ui_assets_all_*.bundle", "@assets"):
        c.py("tools/assets/resolve_ui_sprites.py", c.game, c.out, pattern, *names)
    c.py("tools/assets/export_buff_icons.py", c.game, c.out)
    # Sprites named by a prefab dumped after the earlier chrome passes (SquareRadialShadow).
    c.py("tools/assets/export_menu_chrome.py", c.game, c.out)
    # Each prefab Image's sprite atlas ("atlas"), for dumps from before dump_ui_prefab.py wrote it:
    # a sprite name can be in several atlases / loose art (Ui/PowersIcon, the Trophy Store's).
    c.py("tools/assets/dump_ui_prefab.py", c.game, c.out / "ui/prefabs", "--annotate-atlases")
    # The node paths, sprites and fields our UI code uses, against this extraction: after a game
    # update the log lists what moved or went missing. A warning only; it never stops setup.
    try:
        c.py("tools/ui_refs_check.py", "--data", c.out, "--warn")
    except Exception as e:  # noqa: BLE001
        print("  UI reference check skipped:", e, flush=True)


def pending_models(c):
    """Models for mechanics not built yet (Paragon degree add-ons, Magus Perfectus' phoenix...)."""
    c.py("tools/assets/export_pending_models.py", c.game)


def anim_states(c):
    """Each tower model's animationStates order (states.json): which clip a throw's state plays."""
    # Beside it, the Trophy Store skins' effects whose originals pending_models exported after the
    # frontend step chose them (a skin effect is exported when the effect it replaces is): without
    # this pass a fresh install lacked them and only a later re-run of frontend added them.
    skin_effects = c.beside("tools/assets/export_trophy_changes.py", c.game, c.out, "--effects-only")
    c.py("tools/assets/export_anim_states.py", c.game)
    skin_effects()


def finish(c):
    c.py("tools/assets/canonical_anims.py", c.root, c.out / "models")
    # Home/startup models are exported after bloon_models' earlier compaction pass.
    # Keep that earlier pass to bound peak disk usage; finish compresses late models too.
    c.py("tools/assets/compact_anims.py", c.out / "models")
    c.py("tools/assets/pack_anims.py", c.out / "models")
    c.py("tools/assets/delta_anims.py", c.out / "models")
    # Installs packed before exports used zlib level 6: recompress (verified, lossless).
    c.py("tools/assets/repack_anims.py", c.out / "models")
    c.py("tools/assets/word_anims.py", c.out / "models", "--root", c.root)
    c.py("tools/assets/patch_tmp_gradients.py", c.game, c.root)
    c.py("tools/assets/rebuild_shader_glsl.py", c.out)
    c.py("tools/assets/share_model_textures.py", c.out / "models")
    c.py("tools/assets/compact_json.py", c.out)


def gpu_assets(c):
    """The game's own DXT data beside model / effect textures (uploaded compressed), with mips; and
    the parts the game spins in code (helicopter rotors, drone fans) and projectiles' tweens."""
    # Spins and tweens (spin.json, tweens.json from meta.json and the prefabs) beside the textures
    # (.bct files only): neither reads what the other writes. One after the other, so the one
    # process beside the texture workers (~0.6 GiB) stays inside the 2 GiB their count leaves free.
    error = []

    def spins_and_tweens():
        try:
            c.py("tools/assets/export_spin.py", "--game", c.game, "air", "subtowers", progress=(0., 0.))
            c.py("tools/assets/export_tweens.py", "--game", c.game, progress=(0., 0.))
        except BaseException as e:
            error.append(e)
    beside = threading.Thread(target=spins_and_tweens)
    beside.start()
    c.py("tools/assets/export_compressed.py", "--game", c.game, "--dirs", "models", "effects", progress=(0., 0.8))
    c.py("tools/assets/export_compressed.py", "--dirs", "models", "effects", "--mips", progress=(0.8, 0.2))
    beside.join()
    if error:
        raise error[0]


def dedupe(c):
    """Byte-identical runtime assets stored once (hard links; paths and bytes unchanged)."""
    c.py("tools/assets/link_duplicates.py", c.out)


def projectile_effects(c):
    """Projectile particle effects, again, once every display plan exists. The particles step reads
    display_plans/*.json when it starts, but TrophyProjectiles.json (frontend) and Overlays.json
    (bloon_models) are written after it: a fresh install got 159 proj_* effects, not 243 (an update
    had them from its seeded plans). Rewrites proj_index.json whole."""
    c.py("tools/assets/export_particles.py", c.game, c.out / "effects", "projectiles")


def has_packed(c):
    """Any file pack_storage left as X.zst (the marker isn't copied into an update's staged tree)."""
    import importlib.util
    if not (c.root / "tools/assets/pack_storage.py").is_file():
        return False
    spec = importlib.util.spec_from_file_location("pack_storage", c.root / "tools/assets/pack_storage.py")
    ps = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ps)
    if (c.out / ps.MARKER).exists():
        return True
    for dp, _dn, fn in os.walk(c.out):
        for f in fn:
            if f.endswith(".zst") and ps.wanted((Path(dp) / f).relative_to(c.out).as_posix()[:-4]):
                return True
    return False


def pack_storage(c):
    """Textures (.bct), effect.json and motion.json as verified zstd files (X.zst; the renderer reads
    them in place of X). Last: later runs unpack first (main()), since exporters read the originals."""
    c.py("tools/assets/pack_storage.py", c.out)


def hosted_data(c):
    """Last: the hosted numbers pack (tools/data_pack.py, BTD6 58.1) over this install's non-art files,
    so every player runs the rules the sim is verified against whatever BTD6 they extracted; art stays
    their own. Not in a dev checkout (its local_extracted is the pack's source). A failed download
    keeps the install's own data."""
    if (c.root / ".git").exists():
        return
    c.py("tools/data_pack.py", "fetch", c.out)


def prune_achievements(c):
    c.py("tools/assets/prune_achievements.py", c.out)


# (map_mechanics right after the maps: it adds the mechanics to maps/<key>/map.json, which
# game_data embeds; after game_data, a fresh install's game.json had the map without them and an
# update's re-run of game_data the map with them.)
STEPS = [prune_achievements, metadata, sim_model, cab_index, container_index, catalogs, rounds_maps, map_mechanics, sprites, languages, mapset, tower_models, misc_art, upgrade_art,
         ingame_ui, core_menus, game_data, extended_towers, tower_indices, particles, audio, bloon_models, frontend, startup, home, social, menu_additions, profile_menu, builtin_ui_sprites, map_props, map_editor, pending_models, anim_states, projectile_effects, finish, gpu_assets, dedupe, pack_storage, hosted_data]


def install_hook(root):
    """Put tools/sitecustomize.py in this interpreter's site-packages (loads unitypy_lowmem)."""
    import sysconfig
    target = Path(sysconfig.get_paths()["purelib"]) / "sitecustomize.py"
    source = (root / "tools/sitecustomize.py").read_text(encoding="utf-8")
    if not target.exists() or target.read_text(encoding="utf-8") != source:
        atomic_write(target, source)


def atomic_write(path, text):
    """Keep the previous checkpoint/hook intact until its replacement is complete. A write that
    fails (a full disk) leaves the previous file as it was and no half-written .pending beside it."""
    pending = path.with_name(path.name + ".pending")
    try:
        with pending.open("w", encoding="utf-8") as stream:
            stream.write(text)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(pending, path)
    except BaseException:
        try:
            pending.unlink()
        except OSError:
            pass
        raise


def load_state(path, fp):
    try:
        state = json.loads(path.read_text(encoding="utf-8"))
    except (FileNotFoundError, json.JSONDecodeError, UnicodeDecodeError):
        state = None
    if not isinstance(state, dict) or state.get("fingerprint") != fp or not isinstance(state.get("done"), dict):
        return {"fingerprint": fp, "done": {}}
    return state


# Raise a step's number when its output must be regenerated for existing installs (a fixed or
# extended exporter). Other tools changes do not make players re-extract.
# Steps over every earlier step's output, run again after any earlier step does (main()).
POST_STEPS = ("builtin_ui_sprites", "projectile_effects", "finish", "gpu_assets", "pack_storage", "hosted_data")
STEP_VERSIONS = {s.__name__: 1 for s in STEPS}
# Files a step writes that later steps read (checked before a step is skipped).
# The earlier steps whose files a step reads that change with the game build (see `stamps` in main).
STEP_INPUTS = {
    "game_data": ("sim_model", "cab_index", "container_index", "catalogs", "rounds_maps", "map_mechanics"),
}

# Steps that merge into another step's files: when the first runs again (rewriting them), these
# run after it too. rounds_maps writes maps/<key>/map.json fresh; map_mechanics adds the map's
# logic, spawner and removeables to it. 0.875 rebuilt map.json (rounds_maps 11) without them, and
# every map recording diverged.
RERUN_AFTER = {"rounds_maps": ("map_mechanics",)}
STEP_OUTPUTS = {
    "catalogs": ["catalog_guids.json", "catalog_audio.json", "catalog_prefabs.json", "catalog_sprites.json",
                 "catalog_sprite_paths.json"],
    # The Power and bloon overlay display plans: export_projectiles.py (extended_towers' run, an
    # update's re-export) reads every plan, and nothing else plans Cash Drop's crate, the track items
    # or the overlays.
    "bloon_models": ["game/powers.json", "display_plans/Powers.json", "display_plans/Overlays.json", "game/anim_curves.json"],
    # The upgrade screen's ability badges (export_upgrade_xp.py; frontend 18).
    "frontend": ["ui/runtime/upgrade_abilities.json"],
    # Community custom maps' item tables (props' baked areas, textures).
    "map_editor": ["map_editor/map_editor.json"],
}
# Of those, display plans that must plan something: one planned from stale or missing inputs (an
# older game.json without the overlay classes, an incomplete decoded model) was written empty and
# kept by the checkpoint, so its displays were never exported again.
PLANNED_OUTPUTS = {"display_plans/Powers.json", "display_plans/Overlays.json"}


# What a step must have made, as (glob under local_extracted, what it is): after the step, a pattern
# matching nothing is logged as a warning (it never stops setup). 58.0 moved prefabs between bundles
# and exporters that named a bundle exported nothing for them, silently.
EXPECTED = {
    "catalogs": [("catalog_sprite_paths.json", "Sprite GUID index")],
    "tower_models": [("models/DartMonkey/meta.json", "Dart Monkey model"), ("models/*/tiers/*/meta.json", "tower tier models")],
    "misc_art": [("bloon_displays/*.png", "bloon display sprites"), ("effects/pop/effect.json", "pop effect")],
    "ingame_ui": [("ui/prefabs/TowerSelectionMenu.json", "upgrade panel dump")],
    "extended_towers": [("models/projectiles/*/meta.json", "projectile models"), ("models/air/*/meta.json", "air unit models")],
    "particles": [("effects/*/effect.json", "effects")],
    "audio": [("audio/*.ogg", "sound clips"), ("ui/runtime/ui_sounds.json", "UI click sounds"), ("audio/map_sounds.json", "map sale sounds")],
    "bloon_models": [("models/bloons/*/meta.json", "bloon models"), ("models/bosses/*/meta.json", "boss models")],
    "frontend": [("models/pets/*/meta.json", "pet models"), ("ui/hero_skins/*", "hero skin images"),
                 ("ui/menu_icons/*", "menu icons"), ("game/trophy_changes.json", "Trophy Store changes")],
    "home": [("models/mainmenu/meta.json", "home world model")],
    "languages": [("text/languages.json", "language list"), ("fonts/lang/ChineseSimplified/body/font.json", "CJK fonts")],
}


def check_outputs(c, name):
    """Warn (the log and the console) about an expected export that came out empty."""
    for pattern, what in EXPECTED.get(name, []):
        if not any(Path(p).is_file() and Path(p).stat().st_size for p in [*glob.iglob(str(c.out / pattern)), *glob.iglob(str(c.out / pattern) + ".zst")]):
            print(f"WARNING {name}: no {what} ({pattern}); an exporter may be looking in the wrong bundle", flush=True)


def output_missing(c, path):
    """A step output later steps need is absent, or (a display plan that must plan something) empty."""
    file = c.out / path
    if not file.is_file():
        # packed by pack_storage (X.zst stands in for X)
        return not file.with_name(file.name + ".zst").is_file()
    if path in PLANNED_OUTPUTS:
        try:
            return not json.loads(file.read_text(encoding="utf-8")).get("projectiles")
        except (OSError, ValueError, AttributeError):
            return True
    return False
# core_menus 2: the sandbox menu's slide animation (ui/runtime/SandboxBloonsMenu.json).
STEP_VERSIONS["core_menus"] = 5  # 3: SetNamePopup (Named Monkeys); 4: the co-op end screens (and override controllers' clips); 5: LanguageSelectUI and its button prefab.
# startup 2: the splash and initial loading screens' sprites.
# startup 4: the title screen's BTD6Logo and the game's window icon.
# startup 5: its plane model as skin.bin.
STEP_VERSIONS["startup"] = 5
# finish 9: remove runtime JSON whitespace while preserving every value token.
# rounds_maps 2: renderers with a RectTransform are kept. particles 2: override controllers' clips.
# rounds_maps 3: one-bone skinned meshes posed by their bones (Candy Falls' trees, Tinkerton's robots).
# rounds_maps 4: track points built as the game does (Bezier / PolyLine / CurvedLineNodes), all 269 paths equal to its dumps.
# rounds_maps 5: point heights, PointSource settings (speed, invulnerable, disablePathTargeting), isHidden.
# rounds_maps 6: map.json base_type (the BaseArea component's type: water on Erosion).
# rounds_maps 7: paths under an inactive parent left out (MapLoader.GatherMapPaths: Castle Revenge's old Paths group).
# rounds_maps 8: rotated levels as the native Transform rounds them (P-QUATMULVEC: Spillway's track, area corners).
STEP_VERSIONS["rounds_maps"] = 8
# rounds_maps 9: a removeable's inactive PlayAnimationOnRemoveableSold.animationPrefab exported, its parts "inactive" (Cracked's pickaxe worker).
STEP_VERSIONS["rounds_maps"] = 9
# rounds_maps 10: HolidaySkin objects (Enable/DisableEventObjects) exported with "events", inactive ones too (Settings > Map Decorations).
STEP_VERSIONS["rounds_maps"] = 10
# rounds_maps 11: SwapEventObject / SwapEventTexture too, and the FourthOfJuly / Bastille Day settings in "events".
STEP_VERSIONS["rounds_maps"] = 11
# map_props 2: every map's skinned props move (nested rigs, shared paths; motion.json "slot", "within").
STEP_VERSIONS["map_props"] = 2
# map_props 3: motion.json "controller" (every Animator with more than one state: states, transitions, params, clips per node) for triggered prop animations (map_motion.rs Driver).
STEP_VERSIONS["map_props"] = 3
# map_props 4: motion.json clips also carry GameObject m_IsActive (5), Renderer m_Enabled (6) and material property (7: "prop", "comp") channels; rigs with only those are exported too.
STEP_VERSIONS["map_props"] = 4
# map_props 5: rigs under a sold removeable's inactive animationPrefab, with "sold" (map_motion.rs play_sold).
STEP_VERSIONS["map_props"] = 5
# map_props 6: rigs of HolidaySkin objects a Map Decorations setting shows.
STEP_VERSIONS["map_props"] = 6
STEP_VERSIONS["particles"] = 6  # 3: Geraldo's buff effects and the Genie's shots; 4: Overclock / Take Aim markers; 5: the Worn Hero's Cape transformation (game.json items' effect_fx); 6: SpriteRenderer colour tracks in effect clips, OffsetTowardsCamera and FullScreenEffectLayout (full-screen effects).
STEP_VERSIONS["particles"] = 16  # 16: removeables' PlayEffectOnRemoveableSold effects (map_<key>_fx<id>: Cracked's rock burst). 15: the Paragon degree pop-up (degree_text: ParagonDegree). 14: map ambient effects marked "toggle" (under a GameObject tagged AmbientMapFxToggle: Ambient Map Effects). 13: same-named projectile prefabs' own effects, by display GUID (the Village's Shuriken trail). 12: extra mesh displays' particle systems as sub_<name> (MermonkeyBase5xx whirlpool); 11: a projectile with no particles of its own takes the same-named Effects-folder prefab (Druid BallLightning); 10: sub-towers' display effects (sub_<model>); 9: the Effects-folder prefab of a name with several variants (GlueSplatter, IceShards...); 8: every [effect, scale] entry of the *_fx lists (GlueSplatter...); 7: air units' display effects (air_<display>: the Hoverscrapper's wind circle and jet flames)
# mapset 2: also at ui/mapset.json, where the menus read it.
STEP_VERSIONS["mapset"] = 2
# finish 10, tower_models 2 and the other model steps' raises: animated models as skin.bin.
# finish 11: packs pending_models' animations.
STEP_VERSIONS["finish"] = 23  # 12: packs the Trophy Store bloon skins (frontend 3); 13-17: and the decals, props, tower effects and projectile skins, pets, Power skins and emotes (frontend 5-14); 22: heroes' swapped-clip models (frontend 16); 23: the full-screen emotes' effects (frontend 17).
for _step, _version in (("tower_models", 2), ("extended_towers", 2), ("bloon_models", 2), ("home", 2), ("menu_additions", 14)):
    STEP_VERSIONS[_step] = _version  # menu_additions 3: the rank up screens (LevelUpUI and its rewards'); 4: ChallengeEditor; 5: RewardsUI; 6: the Mod Editor's prefabs; 7: the Mod Manager's; 8: the Content Browser; 9: script SpriteReferences (the Content Browser's Create icons); 10: the Creator Hub; 11: the Content Browser's challenge card; 12: its map card; 13: the round set view, LinkEditorPanel, bloon children / visual state cards; 14: ModEditorSecondaryItem(sScroll)
# extended_towers 3: Geraldo's shop item models.
STEP_VERSIONS["extended_towers"] = 4  # 4: the Genie Bottle's genie (models/air).
# extended_towers 5: projectile meshes with skinned parts again (drop_skinned_projectiles; its
# export_projectiles.py run makes every planned one whose checkpoint is gone).
STEP_VERSIONS["extended_towers"] = 5
# extended_towers 6: mesh projectiles whose Animator plays on its own, baked animated with their
# timeline into models/projectiles/<name>/anim (its export_projectiles.py run queues every planned
# mesh projectile without anim/meta.json or anim/none).
STEP_VERSIONS["extended_towers"] = 6
# extended_towers 7: the Paragon entries of tiers/index.json, which tower_indices dropped on fresh installs.
STEP_VERSIONS["extended_towers"] = 7
# extended_towers 8: the Sun Temple grafts again where 0.799 skipped them (a fresh 0.799 install has the bakes).
STEP_VERSIONS["extended_towers"] = 8
# extended_towers 9 (10 with the bump below): Geraldo's shop-item models again, with their clips'
# roles (drop_geraldo_item_models: the ShootyTurret's placement clip).
STEP_VERSIONS["extended_towers"] = 9
STEP_VERSIONS["extended_towers"] = 10  # 10: the Bloonscrapper x-x-3+ Hoverscrapper (AirUnit `hover` display, models/air); installs made before it drew a grey cube.
# extended_towers 11: sprite projectiles ignore a scaled prefab root (drop_scaled_root_sprites).
STEP_VERSIONS["extended_towers"] = 11
# home 3: the home world's one-bone skinned meshes posed by their bones (Monkey Sub, pop-up faces).
STEP_VERSIONS["home"] = 3
# home 4: the Seasonal group's HolidaySkin objects exported with "events" (Settings > Map Decorations).
STEP_VERSIONS["home"] = 4
# home 5: SwapEventObject / SwapEventTexture (the Fireworks night sky, Halloween / Christmas island textures, event windmills and pop-ups), FourthOfJuly / Bastille Day settings; the Seasonal particle effects (export_home_event_fx.py: snowfall, fireworks).
STEP_VERSIONS["home"] = 5
# home 6: SwapEventTexture reaches child MeshRenderers (the Fireworks night clouds); the Seasonal group's click animations, idle loops (event_manifest.json) and skinned grass / pine trees; FireworksFX root active.
STEP_VERSIONS["home"] = 6
# home 7: the Seasonal click animations' PlayInteractableEffects (interactions.json "effects": the Ninja pop-ups' puff, Bomb Shooters' muzzle flashes, firecracker sparks; home_click_effects.py).
STEP_VERSIONS["home"] = 7
# home 8: the pop-ups' renderers with the scene's own .sharedAssets materials (lost when the scene
# bundle loaded from _bundle_cache: Christmas sub's hull, Easter Boomerang, Halloween pirate ship),
# the Christmas Ace's Santa loop from its PlayableAnimatorSimple; interact_N / event_idle_N re-made.
STEP_VERSIONS["home"] = 8
# ingame_ui 2: RightPanel's animators.
STEP_VERSIONS["ingame_ui"] = 10  # 10: AbilitiesPanel + StackedAbilityButton, Image fillOrigin / fillClockwise; 9: RemovablePanel (map obstacle popup) and its Animators; 8: LeastCashUsed (Cash Spent Tracker); 3: the boss HUD; 4: the Powers menu; 5: its Animators; 6: GameMessageManager; 7: TowerUpgradesUI's Animators.
# builtin_ui_sprites 2: prefab sprite references' atlases (dump_ui_prefab.py --annotate-atlases).
STEP_VERSIONS["builtin_ui_sprites"] = 2
# misc_art 3, game_data 3: bloon sprites at their true size (Simple draw mode) with trim, per axis.
STEP_VERSIONS["misc_art"] = 4  # 4: bloon displays from every bundle holding them (58.0 moved Red... Ceramic to asset_library).
STEP_VERSIONS["upgrade_art"] = 2  # 2: the Insta Monkeys' icons (sprites/InstaMonkeyIcons).
STEP_VERSIONS["game_data"] = 52  # 52: tiers' insta_icon (TowerModel.instaIcon). 51: Bloonscrapper Patrol Points (P-PATROL). 50: the embedded map's reverse_spawner (P-REVSPLITTER). 49: the track arrow at the game's size (not the prefab's 0.6) over its whole rect. 48: game/track_arrows.json (export_track_arrows.py). 47: on_contact cpoep_fx (CreateProjectileOnExhaustPierceModel's own effect: Super Mines' ExplosionMedium), grapple no_grab_fx (PouakaiFx), submerge display_fx. 46: projectiles' cleanse_more (later RemoveBloonModifiersModels: Ezili SplatRemoveDdtCamo, P-CLEANSEMORE). 45: mark effects' ign (IgnoreDmgImmunityModel removeBloonProperties on a bloon mutator: Ezili HeartstopperBreakPurple, P-IGNMUTATOR). 44: SaudaAffliction lv7 / lv11 bonuses as tag modifiers' `sauda` (P-SAUDALV7). 43: SaudaAffliction lv19 tag modifiers (moab_add, P-SAUDALV19). 42: projectiles' wall_cash (WallOfTreesModel projectile / emission / rbeCashMultiplier, P-WALLCASH). 41: MultiInstantEmissionModel weapons (kind MultiInstant, count amount: Vine Crush, P-MULTIINSTANT). 40: abilities' gz_buff (GroundZeroBombBuffModel, P-GZPMSWITCH). 39: abilities' block_during (BlockAbilityDuringAbilityModel, P-BLOCKDURING). 38: DarkShift finish (P-DARKSHIFTFINISH). 37: abilities' warcry (WarcryModel, DanD); AddBehaviorToBloonModel effects' glue (glueLevel). 36: abilities' share_cd (P-SHARECD). 35: MorphTowerModel LinkedAbilityCooldowns (morph links, P-MORPHLINKCD). 34: bosses' cash 0 kept (the packed decode leaves zero floats out: DistributeCashModel came as {}); every other .get(field, non-zero default) on a decoded model field now defaults to its zero (isActive, layers, multiplier, chance, fraction, expireOnArrival, ... ; spellType / offsetRotation / canEffectThisTower by model type). 33: a MultiEmission secondary's range_radius (LinkProjectileRadiusToTowerRange naming it: the Bloonscrapper x-x-3 suction); 32: projectiles' cant_hit_immune (FilterBloonIfDamageTypeModel.damageModel, P-CANTHITDMG: Metal Muncher takes Leads); 31: FilterWithTags any-of tags ("Grow|Purple"), abilities' cancel-without-target / exhaust passOnCollidedWith fields (BAD and type sets); 30: weapons' upgrades (HasUpgradeableProjectilesModel), projectiles' upgrade_cost, tiers' block_selling / doesnt_rotate; 29: projectiles' orbit_track (TrackTargetOrOrbitTowerModel, the DungeonStatue light); 28: map_projectiles also TrickyTracks' train (TrickyTracksTrainController, mechanics.json "shared" Data.Behaviors assets); 27: map_projectiles (EmitProjectileActions' projectile / emission, from maps/*/mechanics.json); 26: supports' highest_tier (FilterHighestTowerTierModel: the Skywarden's +3 range only on towers up to tier 2 .. 5); 25: decks' area (AddMakeshiftAreaModel newAreaType), abilities' expire_after / tech_link / tech_unlink / ambush_radius / on_leak, power_towers' totem and AbilityModel:<type>, sub-towers' expires (unreleased, one bump for the power towers); 24: Geraldo items' buff_fx / effect_fx; 23: an untagged CollideExtraPierceReduction costs 1 (58.0, pierce_cost); 22: attacks' rot_main (RotateToTarget useMainAttackRotation); 21: attacks whose RotateToTarget uses the main attack's rotation don't turn the tower; 20: the bloons' display sprites again (misc_art 4: 58.0 exported none); 19: attacks' offtrack_filter (FilterOfftrackModel); 18: the Bloonscrapper's suction offset (scrapper.suction); 17: the Bloonscrapper (58.0) models: tiers' scrapper / hover, projectiles' cone_angle / scrapper_add / scrap_proj; 16: the embedded map with its mechanics (map_mechanics now before it); 15: heroes' xp_transform (Monkey Knowledge hero XP); 14: Geraldo items' worth, tiers' restock_items (and game_mk.json rebuilt); 13: abilities' leak_mult (Magic Barrier); 12: sub-towers' paragon_bonus (Paragon Power Totem); 11: LimitProjectile globalForPlayer, DiscountZone dontAffectOthersInCoop; 9: weapons' anim_state / alt_anim; 10: cycle_anim; 8: abilities' between_rounds, tap_banned, overclock displays; 4: power_projectiles and power_towers; 5: Desperado's panel toggles, portraits;
# 6: the lightning flag; 7: bloon overlay classes and effect overlay types.
# audio 3: the game's own Vorbis as .ogg (fsb_vorbis.py) instead of FLAC decoded by FMOD.
# audio 4: also the asset library's clips.
STEP_VERSIONS["audio"] = 8  # 8: audio/map_sounds.json + the map scenes' clips a sold removeable plays (PlaySoundOnRemoveableSold); 5: the UI scenes' UIPlayerLevelUp; 6: ui/runtime/music.json (title theme, bosses' music); 7: all the UI scenes' clips, audio/clip_index.json, ui/runtime/ui_sounds.json (click sounds)
STEP_VERSIONS["dedupe"] = 1
STEP_VERSIONS["pack_storage"] = 1
# hosted_data re-runs whenever tools/hosted_data.json names another pack (its version is the pack's sha).
try:
    STEP_VERSIONS["hosted_data"] = int(json.loads((Path(__file__).with_name("hosted_data.json")).read_text(encoding="utf-8"))["sha256"][:12], 16)
except (OSError, ValueError, KeyError):
    STEP_VERSIONS["hosted_data"] = 1
STEP_VERSIONS["projectile_effects"] = 1
STEP_VERSIONS["anim_states"] = 3  # 2: the whole animationStatesByIndex list; 3: the Trophy Store skin effects pass
STEP_VERSIONS["anim_states"] += 1  # the Bloonscrapper x-x-3+ Hoverscrapper models (extended_towers 10) get their states.json
# bloon_models 2: boss models and data.
STEP_VERSIONS["bloon_models"] = 10  # 3: also game/powers.json; 4: keyed by the Powers' ids; 5-6: Power projectile displays; 7: Power towers' models;
# 8: bloon overlays (glue, ice...). 9: each model from the bundle the container index names (58.0 moved
# Moab3D... ZomgFortified3D and many boss tiers to asset_library; they exported as empty folders).
# 10: game/anim_curves.json (the boss spawns' flight curves).
# map_mechanics 4: part ids, animators, clips, the spawner and logic in map.json; more triggers.
# map_mechanics 5: area "buffs" in map.json, SetAreaActiveAction (AreaActive) and ToggleSplitterAction.
# map_mechanics 6: logic "regens", RegenLoad triggers and RegenActive actions.
# map_mechanics 7: Music actions (PlayMusicUnityAction: Skull Peak's eruption).
# map_mechanics 8: logic "platforms" (MovingPlatformAction: curves, authored outlines), area ids by unique name (Sanctuary).
STEP_VERSIONS["map_mechanics"] = 28  # 28: sold scripts also from RemoveableSoldTrigger map events, useGameObjectPosition placements; 27: removeables' sold_sounds (PlaySoundOnRemoveableSold clips); 26: removeables' sold_anims / sold_fx; parts matching the models' "inactive" ones. 25: removeables' hide_delay (HideObjectOnRemoveableSold.delay). 24: logic "CycleAnim" actions (CycleAnimationsAction). 23: logic "Anim" actions (PlayAnimationAction) and clicks' handler "anim" (PlayAnimationOnClick). 22: 22: map.json reverse_spawner (PathSpawner.reverseSplitter, plain ones too: P-REVSPLITTER). 21: TowerPlaced triggers and ClickActive actions / clicks "inactive" (Luminous Cove's cave door); 20: logic "Suspend" actions (SuspendTowersOnAreaAction, Polyphemus); 19: the rotated maps' map.json again (rounds_maps 8 exports them anew); 18: logic "tower_freeze" (ApplyTowerFreeze, Glacial Trail); 17: Castle Revenge's map.json again (rounds_maps 7 exports it anew); 16: the statue's CreateTowerAction rotationY ("rot"); 15: TrickyTracks train gizmos (TrainController / TrainSender with its "track"), mechanics.json "shared" (Data.Behaviors assets of the map's .sharedAssets); 14: logic "gizmos" (MapGizmos, Workshop behaviours); 13: logic "Emit" actions (EmitProjectileAction), nodes' component "order"; 12: Click triggers and logic "clicks" (tappable props); 11: regens' name / area / cost, RegenRemoved (RepeatableTrigger) triggers; 10: after rounds_maps 5; 9: again over the exact track points (rounds_maps 4)
# builtin_ui_sprites 3: also buff icons under the names towers ask for.
STEP_VERSIONS["builtin_ui_sprites"] = 3
# builtin_ui_sprites 4: also asset_library_assets_all (58.0 menu sprites outside the atlases); the UI reference check.
STEP_VERSIONS["builtin_ui_sprites"] = 4
STEP_VERSIONS["frontend"] = 19  # 2: game/trophy_changes.json (what Trophy Store items change); 3: bloon skin models; 4: pop effects; 5: decals; 6: tower props; 7: tower placement / upgrade effects; 8: projectile skins; 9: their explosion effects; 10: pets; 11: Power skins; 12: sound names; 13: Power tower looks; 14: co-op emotes; 15: Power skin icons and portraits; 16: heroes' Place & Upgrade clip swaps (models/<hero>/tiers/<level>@<item>); 17: the full-screen co-op emotes (effects, buttons); 18: the upgrade cards' ability badges (ui/runtime/upgrade_abilities.json). 19: pets' outlines (outline.bin by the outline pass's vertex colour rule) and their own particle systems (effects/pet_<display>).
# Outlines as the game draws them (export_animated.py: only NinjaKiwi/SimpleUnlitOutline has an
# Outline pass; its width is vertex alpha x _OutlineColor.a, not _Outline): tower_models 3 drops
# every animated model exported before (drop_outline_models) and the steps that make them run again.
for _step in ("tower_models", "extended_towers", "bloon_models", "frontend", "startup", "home", "menu_additions",
              "pending_models", "anim_states"):
    STEP_VERSIONS[_step] += 1
# Assets found by the container index, not by a bundle's name (tools/assets/bundle_index.py: 58.0 moved
# prefabs and 2,300 sprites from asset_references to asset_library). container_index 2: rebuilt on
# every run of the step (an update kept the previous build's index), and a changed index re-runs every
# later step. catalogs: 4,480 Sprite GUID paths (2,116). misc_art: the pop effect, the cursor.
# ingame_ui / core_menus / startup / home / social / menu_additions / profile_menu / builtin_ui_sprites:
# UI dumps and sprites from every bundle holding art (GlowyStar, MonkeyMoneyShop, KnowledgePointShop).
# game_data: the bloon overlay table (export_overlays.py; a fresh install had none). particles: the
# dependencies' dependencies (clips into asset_references), textures from a cached CAB file (an
# asset_references material's asset_library texture; drop_textureless_effects) and the degree-1
# Paragon displays (two copies in 58.0); pending_models makes its dropped effects again. audio: every bundle with sounds. bloon_models: 279 overlays (122). frontend: hero
# skin and menu icons from catalog_sprite_paths. tower_models / anim_states: models by the index.
STEP_VERSIONS["container_index"] = 2
for _step in ("catalogs", "tower_models", "misc_art", "ingame_ui", "core_menus", "game_data", "particles", "audio",
              "bloon_models", "frontend", "startup", "home", "social", "menu_additions", "profile_menu",
              "builtin_ui_sprites", "pending_models", "anim_states"):
    STEP_VERSIONS[_step] += 1
STEP_VERSIONS["gpu_assets"] = 12  # 12: spin.json for sub-towers too (the Rare Quincy Action Figure's turntable); 2-9: compressed textures for the Trophy Store skins, pop effects, decals, props, tower effects and projectile skins; 10: the heroes' swapped-clip models; 11: the full-screen emotes' effects.

# Banana Farmer Pro assets: game_data +1 (export_missing_upgrade_icons.py: the Pro Powers' upgrade
# icons, UpgradeIcons/Powers/<Power>/, as "<Power>__<name>"); frontend +1 (export_upgrade_xp.py maps
# PowerProUpgradeModel names to them); bloon_models +1 (build_display_plan.py walks power_towers too:
# BananaCamo / BananaRegrow projectile displays, sprites: no gpu_assets pass).
for _step in ("game_data", "frontend", "bloon_models"):
    STEP_VERSIONS[_step] += 1

def drop_old_game_exports(c):
    """After a BTD6 update: remove models, maps and audio, which exporters keep when they already
    exist, so they are made again from the new game instead of staying on the old version.
    Everything else is overwritten by its step. Refuses links, as cleanup_bundle_cache does."""
    is_link = lambda path: path.is_symlink() or getattr(path, "is_junction", lambda: False)()
    if is_link(c.out):
        return
    for name in ("models", "maps", "audio"):
        folder = c.out / name
        if folder.is_dir() and not is_link(folder):
            shutil.rmtree(folder)
            print(f"== {name}: re-exporting from the updated game", flush=True)


def cleanup_bundle_cache(c):
    """Remove only this install's regenerable decompression cache, after success.

    Preserve caches on interrupted/partial runs. Refuse links/junctions, including
    nested ones, before removing anything. Never follow a path outside the output.
    """
    cache = c.out / "_bundle_cache"
    if not cache.exists():
        return 0
    is_link = lambda path: path.is_symlink() or getattr(path, "is_junction", lambda: False)()
    base = c.out.resolve()
    if is_link(c.out) or is_link(cache) or cache.resolve().parent != base or cache.resolve().name != "_bundle_cache":
        print("== retaining bundle cache: unexpected linked cache path", flush=True)
        return 0
    try:
        size = 0
        for directory, folders, files in os.walk(cache, followlinks=False):
            for name in folders + files:
                entry = Path(directory) / name
                if is_link(entry):
                    print("== retaining bundle cache: linked cache entry", flush=True)
                    return 0
            for name in files:
                size += (Path(directory) / name).stat().st_size
        shutil.rmtree(cache)
    except OSError as error:
        # A virus scanner may temporarily hold a cached file. Extraction itself succeeded.
        print(f"== bundle cache cleanup deferred ({type(error).__name__}); next full run will retry", flush=True)
        return 0
    print(f"== removed {size / 1e9:.2f} GB of temporary bundle data", flush=True)
    return size


def read_index(path):
    """The container index ({path: bundle}), None when absent or unreadable."""
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def fingerprint(c):
    """The game build: an update re-runs every step."""
    h = hashlib.sha256()
    for f in [c.game / "GameAssembly.dll", c.meta]:
        st = f.stat(); h.update(f"{f.name}:{st.st_size}:{int(st.st_mtime)}".encode())
    return h.hexdigest()


def asset_revision():
    """Release contract: bump a step version when its required output changes."""
    return hashlib.sha256(json.dumps(STEP_VERSIONS, sort_keys=True).encode("utf-8")).hexdigest()


def game_problem(c):
    """Why setup can't read this BTD6 folder (None: it can). A folder Steam is still downloading or
    updating has GameAssembly.dll but not yet the files setup reads first."""
    if not (c.game / "GameAssembly.dll").is_file():
        return f"Not a BTD6 install: {c.game}"
    needed = [(c.meta, c.meta.is_file()), (c.aa.parent.parent / "catalog.bin", (c.aa.parent.parent / "catalog.bin").is_file()),
              (c.aa, any(c.aa.glob("*.bundle")) if c.aa.is_dir() else False)]
    missing = [str(path.relative_to(c.game)).replace(os.sep, "/") for path, there in needed if not there]
    if missing:
        return (f"BTD6's files are incomplete in {c.game} (missing: {', '.join(missing)}). "
                "Let Steam or Epic finish downloading BTD6, or have it verify the game's files, then try again.")
    return None


def raise_open_file_limit():
    """macOS allows 256 open files per process by default and Linux often 1024; reading the game's
    bundles opens far more. Raise this process's limit (its workers inherit it) as far as the system
    allows. Windows has no such limit."""
    if os.name != "posix":
        return
    import resource
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    for want in (65536, 24576, 10240, 4096):
        if hard != resource.RLIM_INFINITY:
            want = min(want, hard)
        if want <= soft:
            return
        try:
            resource.setrlimit(resource.RLIMIT_NOFILE, (want, hard))
            return
        except (ValueError, OSError):
            continue


def forget_missing_outputs(c, state):
    """A step whose files later steps read must have them, whatever the checkpoint says: an update's
    staged tree is seeded from the installed one by a fixed list (an older launcher's seed_assets)
    that left out the catalogs, so game_data, re-run for its new version, found no prefab names and
    wrote null placement effects, which the game can't load (crash on start, 0.742)."""
    for name, outputs in STEP_OUTPUTS.items():
        if name in state["done"] and any(output_missing(c, o) for o in outputs):
            print(f"== {name}: its files are missing; preparing it again", flush=True)
            state["done"].pop(name)


def only_run(only, stamps, fp, names):
    """The steps an `--only` run runs (empty without --only): the ones named, and before them any
    input of theirs (STEP_INPUTS) whose files were made from another game build or nobody knows
    which (`stamps`: each step's build, kept through --force, which only forgets the checkpoint).
    `--only game_data` after an update otherwise built game.json from the previous build's decoded
    model and container index (58.2: the Bloonscrapper's 58.1 camo, an icon path the old index put in
    the wrong bundle). An unknown step name stops setup with the list."""
    for n in only or []:
        if n not in names:
            sys.exit(f"unknown step {n}; steps: {', '.join(names)}")
    run = set(only or [])
    for n in only or []:
        for need in STEP_INPUTS.get(n, ()):
            if need not in run and stamps.get(need) != fp:
                print(f"== {n}: {need} is from another game build (or unknown); preparing it first", flush=True)
                run.add(need)
    for n in list(run):
        run.update(RERUN_AFTER.get(n, ()))
    return run


def run_steps(c, steps, state, state_file, stamps, stamps_path, fp, only, run):
    """Runs the steps that need it, in order, checkpointing after each: a step already prepared at its
    STEP_VERSIONS number is skipped (without --only); before a step, the clean-ups an older version
    of it needs, unpacking packed files, and forgetting the final steps (POST_STEPS, then dedupe and
    pack_storage) that must run again over its new files; after it, the checkpoint (`state`) and the
    build it was made from (`stamps`). With --only, just `run`'s steps (see only_run). Separate from
    main() so the scheduling can be tested without the game (tools/tests/test_setup_steps.py)."""
    names = [s.__name__ for s in steps]
    split = False
    for step in steps:
        name = step.__name__
        if only and name not in run:
            continue
        if not only and state["done"].get(name) == STEP_VERSIONS[name]:
            print(f"== {name}: already prepared", flush=True)
            c.progress.complete(name, skipped=True)
            continue
        if name not in ("pack_storage", "hosted_data") and has_packed(c):
            # Exporters read and overwrite the originals: unpack the zstd copies first (verified; the
            # last step packs them again). Hard links are made again by dedupe.
            c.py("tools/assets/pack_storage.py", "--unpack", c.out)
            state["done"].pop("pack_storage", None)
            state["done"].pop("dedupe", None)
            atomic_write(state_file, json.dumps(state))
        if name == "tower_models" and not only and state["done"].get(name, 2) < 2:
            drop_vertex_frame_models(c)
        if name == "tower_models" and not only and state["done"].get(name, 3) < 3:
            drop_outline_models(c)
        if name == "rounds_maps" and not only and state["done"].get(name, 3) < 3:
            drop_map_models(c)
        if name == "rounds_maps" and not only and state["done"].get(name, 7) < 7:
            drop_castle_revenge_map(c)
        if name == "rounds_maps" and not only and state["done"].get(name, 8) < 8:
            drop_rotated_maps(c)
        if name == "rounds_maps" and not only and state["done"].get(name, 9) < 9:
            drop_sold_anim_maps(c)
        if name == "rounds_maps" and not only and state["done"].get(name, 11) < 11:
            drop_event_object_maps(c)
        if name == "extended_towers" and not only and state["done"].get(name, 5) < 5:
            drop_skinned_projectiles(c)
        if name == "extended_towers" and state["done"].get(name, 0) < 11:
            drop_scaled_root_sprites(c)
        if name == "extended_towers" and not only and state["done"].get(name, 10) < 10:
            drop_geraldo_item_models(c)
        if name == "particles" and not only and state["done"].get(name, 5) < 5:
            drop_textureless_effects(c)
        if name not in POST_STEPS and name not in ("dedupe", "pack_storage") and not only:
            # The steps that process every earlier step's output (builtin_ui_sprites: every
            # prefab dump's sprites and atlases; finish: animation packing, JSON compaction;
            # gpu_assets: compressed textures; dedupe, below) run again after any earlier
            # one: an update re-running a step otherwise left its new files unlike a fresh
            # install's (unresolved sprites, uncompacted JSON, unpacked animations). Recorded
            # before the step runs, so an interrupted update still runs them next time.
            later = names[names.index(name) + 1:]
            if any([state["done"].pop(t, None) is not None for t in POST_STEPS if t in later]):
                atomic_write(state_file, json.dumps(state))
        if name in POST_STEPS and name not in ("pack_storage", "hosted_data") and not only:
            # A final step running (new files) leaves the sharing and packing after it to run again.
            if any([state["done"].pop(t, None) is not None for t in ("dedupe", "pack_storage")]):
                atomic_write(state_file, json.dumps(state))
        if name not in ("dedupe", "hosted_data") and not split:
            # Exporters overwrite files in place: if an earlier run linked duplicates, give them
            # their own copies first (dedupe links them again at the end).
            if state["done"].pop("dedupe", None) is not None:
                c.py("tools/assets/link_duplicates.py", "--split", c.out)
                atomic_write(state_file, json.dumps(state))
            split = True
        if not only and any([state["done"].pop(t, None) is not None for t in RERUN_AFTER.get(name, ())]):
            atomic_write(state_file, json.dumps(state))
        print(f"== {name}", flush=True)
        c.progress.start(name)
        began = time.time()
        index_before = read_index(c.out / "all_container_paths.json") if name == "container_index" else None
        step(c)
        if index_before is not None and read_index(c.out / "all_container_paths.json") != index_before:
            # Assets moved between bundles (or the index was a previous build's): every later
            # step looked them up there, so each runs again, as after a game update.
            later = [t for t in names[names.index(name) + 1:] if state["done"].pop(t, None) is not None]
            if later:
                print(f"== the container index changed; preparing again: {', '.join(later)}", flush=True)
        check_outputs(c, name)
        print(f"== {name}: {time.time() - began:.0f}s", flush=True)
        c.progress.complete(name)
        state["done"][name] = STEP_VERSIONS[name]
        atomic_write(state_file, json.dumps(state))
        stamps[name] = fp
        atomic_write(stamps_path, json.dumps(stamps))


def main():
    if sys.argv[1:] == ["--asset-revision"]:
        print(asset_revision())
        return
    raise_open_file_limit()
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--game", required=True, help="BTD6 install folder")
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[1]), help="folder holding tools/")
    ap.add_argument("--only", nargs="*", help="run just these steps")
    ap.add_argument("--force", action="store_true", help="ignore recorded progress")
    ap.add_argument("--keep-bundle-cache", action="store_true", help="retain temporary decompressed bundles for exporter development")
    args = ap.parse_args()
    c = Ctx(args.game, args.root)
    problem = game_problem(c)
    if problem:
        sys.exit(problem)
    c.out.mkdir(parents=True, exist_ok=True)
    install_hook(c.root)
    state_file = c.out / ".extract_state.json"
    fp = fingerprint(c)
    state = {"fingerprint": fp, "done": {}} if args.force else load_state(state_file, fp)
    if not args.only and not args.force:
        try:
            previous = json.loads(state_file.read_text(encoding="utf-8")).get("fingerprint")
        except (OSError, ValueError, AttributeError):
            previous = None
        if previous and previous != fp:
            drop_old_game_exports(c)
    forget_missing_outputs(c, state)
    names = [s.__name__ for s in STEPS]
    stamps_path = c.out / ".extract_stamps.json"
    stamps = load_history(stamps_path)  # ({} when absent, unreadable or not a JSON object)
    run = only_run(args.only, stamps, fp, names)
    selected = [name for name in names if not args.only or name in run]
    history_path = c.out / ".extract_timings.json"
    c.progress = Progress(selected, load_history(history_path))
    print("RustTD6 setup", flush=True)
    print("Time remaining is an estimate and will adjust as stages finish.", flush=True)
    print("Setup uses a lot of CPU, memory and disk. It goes faster with more free memory: close programs you aren't using, then let it finish.", flush=True)
    print(f"Install data: {c.out} | Free space: {shutil.disk_usage(c.out).free / 1e9:.1f} GB", flush=True)
    c.progress.begin()
    success = False
    try:
        if not args.only and repair_dropped_models(c, state):
            atomic_write(state_file, json.dumps(state))
        run_steps(c, STEPS, state, state_file, stamps, stamps_path, fp, args.only, run)
        if not args.only and not args.keep_bundle_cache:
            cleanup_bundle_cache(c)
        if not args.only:
            atomic_write(c.out / "assets_version.json", json.dumps({"revision": asset_revision(), "source": fp}))
        success = True
        print("Asset preparation complete. Starting RustTD6...", flush=True)
    finally:
        c.progress.finish(success)
        try:
            atomic_write(history_path, json.dumps(c.progress.history))
        except OSError:
            print("Could not save setup timing estimates; completed extraction checkpoints remain valid.", flush=True)



if __name__ == "__main__":
    main()

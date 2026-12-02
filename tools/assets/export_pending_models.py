"""Models the game's tower data uses that no other step exports, so they're on disk before the mechanics
that show them are built (docs/dev/NOT_BUILT.md): Magus Perfectus' phoenix and graveyard markers, the
Paragons' degree add-ons, Beast Handler's upgraded pets, Rosalia's weapons...

    tools/.venv/Scripts/python.exe -I export_pending_models.py <game install>

Reads the decoded model (local_extracted/decoded) for the fields below. A TowerModel's display goes to
models/subtowers/<name> (where sub-towers load from), anything else to models/extra/<name>, and
models/extra/index.json maps each display GUID to its folder. Then the effects (EffectModel.assetId,
AssetPathModel.assetPath, text pop-ups) and the prefabs above with no mesh go to effects/<name>, as the
particles step writes them. Proprietary art: local use only.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

GAME = sys.argv[1]
L = Path("local_extracted")
# (model type, field) whose prefab is a model shown in game.
FIELDS = {
    ("TowerModel", "display"),
    ("ParagonAssetSwapModel", "newDisplay"),
    ("ParagonAssetSwapModel", "displayToSwap"),
    ("ParagonAssetSwapPerDegreeModel", "newDisplay"),
    ("BeastHandlerPetDisplayStepModel", "display"),
    ("BeastHandlerPetDisplayStepModel", "projectileDisplay"),
    ("AirUnitModel", "display"),
    ("MagusPerfectusGraveyardStateManagerModel", "graveyardDisplay1"),
    ("MagusPerfectusGraveyardStateManagerModel", "graveyardDisplay2"),
    ("MakeshiftAreaTowerDisplayModel", "towerDisplay"),
    ("FreezeNearbyWaterModel", "freezeAsset"),
    ("MonkeyFanClubModel", "towerOriginDisplay"),
    ("MoabTakedownModel", "displayAtEjectId"),
    ("TargetSelectedPointModel", "display"),
    # A tower's extra displays (TowerModel.behaviors DisplayModel besides its body): Mermonkey's base,
    # Arctic Wind's snow, Ball Lightning's base, Superstorm's cloud, the Paragon platforms.
    ("DisplayModel", "display"),
    ("SpiritOfTheForestModel", None),
    ("RosaliaMovementModel", None),
    ("JungleVineEffectModel", None),
    ("CreateRopeEffectModel", None),
    # The Great White / Orca / Megalodon grab's display (CreateGreatWhiteEffectModel.display):
    # animated, under models/extra (its static projectile copy has no clips).
    ("CreateGreatWhiteEffectModel", "display"),
}
# (model type, field) whose prefab is a particle effect or text pop-up.
EFFECT_FIELDS = {
    ("EffectModel", "assetId"),
    ("AssetPathModel", "assetPath"),
    ("CreateTextEffectModel", "assetId"),
    ("ShowTextOnHitModel", "assetId"),
    ("IncreaseWorthTextEffectModel", "assetId"),
    ("PerRoundCashBonusTowerModel", "assetId"),
    ("BankModel", "fullBankAssetId"),
    ("OverclockModel", "buffDisplayPath"),
    ("MagusPerfectusGraveyardStateManagerModel", "textDisplayPrefab"),
    # Their effect as their own assetId, no EffectModel (Mortar's Shell Shock explosions, First
    # Strike's, Wall of Fire's exit; tools/assets/audit_dropped_displays.py).
    ("Assets_Scripts_Models_Towers_Projectiles_Behaviors_CreateEffectOnExpireModel", "assetId"),
    ("CreateEffectOnExhaustedModel", "assetId"),
    ("CreateProjectileOnExhaustPierceModel", "assetId"),
}


def key(name):
    return name.strip().lower().replace(" ", "_")


def main():
    prefabs = json.loads((L / "catalog_prefabs.json").read_text(encoding="utf-8"))
    paths = json.loads((L / "all_container_paths.json").read_text(encoding="utf-8"))
    PREFABS = {}  # prefab file name -> its container paths (a lookup, not a scan of every path)
    for _p in paths:
        if "/" in _p:
            PREFABS.setdefault(_p.rsplit("/", 1)[1], []).append(_p)
    have = set()
    have_models = set()
    for top in ("models", "effects", "bloon_displays"):
        for parent, _, _ in os.walk(L / top):
            have.add(key(os.path.basename(parent)))
            if top == "models":
                have_models.add(key(os.path.basename(parent)))
    # The models an earlier run of this step exported (models/extra/index.json's folders): an
    # effect of the same name it exported after them (HotSpotGlow, the Mega Mines...) mustn't make
    # a re-run (an update that dropped the models) skip them, as a fresh install has them.
    index_path = L / "models/extra/index.json"
    try:
        exported_before = set(json.loads(index_path.read_text(encoding="utf-8")).values())
    except (OSError, ValueError, AttributeError):
        exported_before = set()

    wanted = {}  # name -> (kind, guids)
    effects = set()  # effect prefab names
    with open(L / "decoded/named/objects.jsonl", encoding="utf-8") as stream:
        for line in stream:
            record = json.loads(line)
            typ = record["type"]
            model = any(t == typ for t, _ in FIELDS)
            if not model and not any(t == typ for t, _ in EFFECT_FIELDS):
                continue
            for field, value in record["f"].items():
                effect = (typ, field) in EFFECT_FIELDS
                if not effect and (typ, field) not in FIELDS and (typ, None) not in FIELDS:
                    continue
                guid = value.get("guidRef") if isinstance(value, dict) else value
                if not isinstance(guid, str) or guid not in prefabs:
                    continue
                name = os.path.splitext(prefabs[guid].rsplit("/", 1)[-1])[0]
                # (The Great White grab display is wanted animated under models/extra even where a
                # static projectile copy exists.)
                gw = typ == "CreateGreatWhiteEffectModel"
                kind = "subtowers" if typ == "TowerModel" else "extra"
                # (An effect only when exported as one: a fresh install queues it before the model of
                # the same name exists (TackParagonMeteorUpT1), so a re-run whose effect was dropped
                # must too.)
                own = any(f"{k}/{name.strip()}" in exported_before for k in ("extra", "subtowers"))
                found = ((L / "effects" / name / "effect.json").exists() or (key(name) in have and not own)) if effect else \
                    key(name) in have and (key(name) in have_models or f"{kind}/{name.strip()}" not in exported_before)
                if (found and not (gw and not (L / "models/extra" / name.strip() / "meta.json").exists()))                         or key(name) in ("empty", "emptyprefab", "#emptyasset"):
                    continue
                if effect:
                    effects.add(name)
                    continue
                wanted.setdefault(name, (kind, set()))[1].add(guid)

    jobs, missing = [], []
    for name, (kind, _) in sorted(wanted.items()):
        cand = sorted(p for p in PREFABS.get(f"{name}.prefab", ()))
        if cand:
            # Windows folders can't end in a space ("210-NinjaMonkey .prefab").
            out = str(L / "models" / kind / name.strip())
            jobs.append([out, paths[cand[0]].rsplit("_", 1)[0], cand[0]])
        else:
            missing.append(name)
    print(len(wanted), "pending models;", len(jobs), "to export,", len(missing), "without a prefab path", flush=True)

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import threading
    from concurrent.futures import ThreadPoolExecutor
    from model_batch import run as run_models, worker_count

    def pending_effects(names):
        """The effect prefabs of these names not exported yet."""
        todo = []
        for name in sorted(names):
            cand = sorted(p for p in PREFABS.get(f"{name}.prefab", ()))
            if cand and not (L / "effects" / name / "effect.json").exists():
                todo.append(cand[0])
        return todo

    def export_effects(todo):
        """Effects, a few dozen prefabs a process (each keeps its bundles loaded). Chunks are
        independent (each writes its own effect folders, as the particles step's parallel jobs do):
        side by side, as many as free memory allows (~2 GB each, measured)."""
        chunks = [todo[i:i + 40] for i in range(0, len(todo), 40)]
        if not chunks:
            return
        count = max(1, min(len(chunks), worker_count(per_worker=2 << 30, max_workers=12),
                           int(os.environ.get("RRBTD6_SETUP_WORKERS", "12"))))

        def export(chunk):
            subprocess.run([sys.executable, "tools/assets/export_particles.py", GAME, str(L / "effects"), *chunk], check=False)
        with ThreadPoolExecutor(count) as pool:
            list(pool.map(export, chunks))

    # The effects the model names start once the models' last groups have (the models' tail leaves
    # workers idle); the prefabs that turn out to have no mesh follow the models.
    first = pending_effects(effects)
    models_drained = threading.Event()
    effect_errors = []

    def first_effects():
        models_drained.wait()
        try:
            export_effects(first)
        except BaseException as error:
            effect_errors.append(error)
    effect_thread = threading.Thread(target=first_effects)
    effect_thread.start()
    try:
        if jobs:
            try:
                run_models(GAME, jobs, keep_floats=True, on_drained=models_drained.set)
            except Exception as error:
                # (As when this was a separate process: a failed batch leaves its models out.)
                print("model batch failed:", type(error).__name__, error, flush=True)
    finally:
        models_drained.set()
        effect_thread.join()
    if effect_errors:
        raise effect_errors[0]

    # GUID -> folder, for what exported (a prefab with no mesh writes no meta.json).
    index = {}
    for name, (kind, guids) in wanted.items():
        if (L / "models" / kind / name.strip() / "meta.json").exists():
            for g in guids:
                index[g] = f"{kind}/{name.strip()}"
    extra = L / "models/extra"
    extra.mkdir(parents=True, exist_ok=True)
    old = json.loads((extra / "index.json").read_text(encoding="utf-8")) if (extra / "index.json").exists() else {}
    old.update(index)
    (extra / "index.json").write_text(json.dumps(old, indent=1, sort_keys=True), encoding="utf-8")
    meshless = {n for n, (k, _) in wanted.items() if not (L / "models" / k / n.strip() / "meta.json").exists()}
    print(len(index), "display GUIDs indexed;", len(meshless), "had no mesh", flush=True)
    rest = pending_effects(meshless - effects)  # (the effects' own were tried above)
    export_effects(rest)
    todo = first + rest
    print(len(todo), "pending effects exported", flush=True)
    done = sum((L / "effects" / p.rsplit("/", 1)[-1].removesuffix(".prefab") / "effect.json").exists() for p in todo)
    print(done, "of", len(todo), "effects exported (a prefab without particles writes none)", flush=True)


if __name__ == "__main__":
    main()

"""Batch-export every tier's display prefab (animated) per local_extracted/display_plans/<TowerId>.json.

Usage: tools/.venv/Scripts/python.exe tools/assets/export_tower_tiers.py <game install> [--extra-jobs <manifest>] <TowerId>...
Writes local_extracted/models/<TowerId>/tiers/<prefab-stem>/ (shared by tiers using the same prefab;
already exported ones are kept) and local_extracted/models/<TowerId>/tiers/index.json {tier: dir}.
--extra-jobs: more model_batch jobs ([out, bundle, prefab], exported the same way) on the same
workers (tower_models' base models).
"""
import json, os, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))


def plan(towers):
    """(model_batch jobs still to export, the towers' indices): the tiers' folders are made."""
    pending = {}
    indices = []
    for tower in towers:
        with open(f"local_extracted/display_plans/{tower}.json", encoding="utf-8") as plan_file:
            plan = json.load(plan_file)
        root = f"local_extracted/models/{tower}/tiers"
        os.makedirs(root, exist_ok=True)
        index, done, attack_index = {}, {}, {}
        # (tier, prefab, bundle) of every model to export: the tier's display, then its attack
        # displays (attack.json: tier -> [{dir, offset, scale}], drawn on the tower at its aim).
        jobs = []
        for tier, t in sorted(plan["towers"].items()):
            stem = os.path.splitext(os.path.basename(t["prefab"]))[0].strip().replace(" ", "_")
            index[tier] = stem
            jobs.append((tier, t))
            for a in t.get("attack_displays", []):
                astem = os.path.splitext(os.path.basename(a["prefab"]))[0].strip().replace(" ", "_")
                attack_index.setdefault(tier, []).append({"dir": astem, "offset": a["offset"], "scale": a["scale"], "attack": a.get("attack", 0)})
                jobs.append((tier, a))
        for tier, t in jobs:
            stem = os.path.splitext(os.path.basename(t["prefab"]))[0].strip().replace(" ", "_")
            if stem in done:
                continue
            out = os.path.join(root, stem)
            meta = os.path.join(out, "meta.json")
            if os.path.exists(os.path.join(out, "outline.bin")) and os.path.exists(meta):
                with open(meta, encoding="utf-8") as meta_file:
                    if "shadow" in json.load(meta_file):
                        done[stem] = 0
                        continue
            bundle_glob = t["bundle"].rsplit("_", 1)[0]
            pending.setdefault(out, [out, bundle_glob, t["prefab"]])
        indices.append((root, index, attack_index))
    return list(pending.values()), indices


def write_indices(indices):
    for root, index, attack_index in indices:
        # The Paragon's entries ("paragon", "paragon_top3"...: export_tower_assets.py) stay: the
        # tower_indices step, after extended_towers, dropped them from every fresh install.
        try:
            with open(os.path.join(root, "index.json"), encoding="utf-8") as index_file:
                old = json.load(index_file)
        except (OSError, ValueError):
            old = {}
        index = dict(index)
        index.update((k, v) for k, v in old.items() if k.startswith("paragon") and k not in index)
        with open(os.path.join(root, "index.json"), "w", encoding="utf-8") as index_file:
            json.dump(index, index_file, indent=1)
        with open(os.path.join(root, "attack.json"), "w", encoding="utf-8") as attack_file:
            json.dump(attack_index, attack_file, indent=1)
        print(root, "prepared", len(index), "tier references", flush=True)


if __name__ == "__main__":
    from model_batch import run as run_models
    game, args = sys.argv[1], sys.argv[2:]
    extra = []
    if args[:1] == ["--extra-jobs"]:
        extra = json.loads(Path(args[1]).read_text(encoding="utf-8"))
        args = args[2:]
    pending, indices = plan(args)
    run_models(game, extra + pending)
    write_indices(indices)

"""What each Trophy Store item changes in game, from the game's own data.

Usage: python -I export_trophy_changes.py GAME EXTRACTED

Every TrophyStoreItem (Assets/Data/TrophyStore/*.asset) lists itemTypes: an itemType
(Assets.Scripts.Data.TrophyStore.TrophyItemType) and an itemTarget, an AssetChangeItem in the same
file: TowerAssetChange (prefab / animation / audio swaps for some towers), Pet, Prop, BloonAssetChange
(prefab swaps for one bloon), BloonDecal (overlay layers), BloonPopFX, PowerAssetChange, and the
music / avatar / banner / emote items the menus already read. Writes
<EXTRACTED>/game/trophy_changes.json: {item id: [{"type": <TrophyItemType name>, "change": {...}}]}
with each change's fields as the game stores them (GUID references as {"guidRef": ...}; managed
references such as a pet's behaviours resolved inline). Proprietary data: local use only.
"""
import glob
import json
import sys
from pathlib import Path

import UnityPy

# Assets.Scripts.Data.TrophyStore.TrophyItemType, in declaration order (Invalid is not stored).
ITEM_TYPES = ["TowerAssetChange", "TowerPet", "NamedMonkeys", "CoopEmote", "BloonAssetChange", "BloonDecal",
              "BloonPopEffect", "Invalid", "MusicTrack", "Avatar", "PowerAssetChange", "Prop", "Banner"]
SKIP = {"m_GameObject", "m_Enabled", "m_Script"}


def resolve_references(tree):
    """Managed references ([SerializeReference]: {"rid": n} pointing into references.RefIds) inline,
    each as {"class": <type name>, **its data}."""
    refs = {r["rid"]: r for r in (tree.get("references") or {}).get("RefIds", [])}
    if not refs:
        return {k: v for k, v in tree.items() if k != "references"}

    def walk(value):
        if isinstance(value, dict):
            if set(value) == {"rid"} and value["rid"] in refs:
                r = refs[value["rid"]]
                return {"class": r["type"]["class"], **walk(r.get("data") or {})}
            return {k: walk(v) for k, v in value.items() if k != "references"}
        if isinstance(value, list):
            return [walk(v) for v in value]
        return value
    return walk(tree)


def export_bloon_skins(game, root, items, names):
    """The MOAB-class skins' models (BloonAssetChange swap targets) to models/bloons/<name>, as
    export_bloon_models.py exports the originals (existing exports are kept)."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from model_batch import run
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path, bundle in paths.items():
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append((path, bundle))
    jobs = {}
    for changes in items.values():
        for c in changes:
            if c["type"] != "BloonAssetChange" or not c["change"]:
                continue
            for swap in c["change"].get("prefabSwaps", []):
                name = names.get(swap["swapToo"]["guidRef"])
                found = sorted(by_name.get(name or "", []))
                if not found:
                    print("bloon skin prefab not found:", name, flush=True)
                    continue
                path, bundle = found[0]
                out = str(root / "models/bloons" / name)
                jobs[out] = [out, bundle.rsplit("_", 1)[0], path]
    print(len(jobs), "bloon skin models", flush=True)
    run(str(game), list(jobs.values()))


def export_pop_effects(game, root, items, names):
    """The pop effects' prefabs (BloonPopFX.popFX: particle systems, not the default Pop flipbook) to
    effects/<name>, as the other effects are exported."""
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    wanted = set()
    for changes in items.values():
        for c in changes:
            if c["type"] == "BloonPopEffect" and c["change"]:
                name = names.get(c["change"]["popFX"]["guidRef"])
                found = sorted(p for p in paths if name and p.endswith(f"/{name}.prefab"))
                if found:
                    wanted.add(found[0])
                else:
                    print("pop effect prefab not found:", name, flush=True)
    todo = sorted(p for p in wanted if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(wanted), "pop effects,", len(todo), "to export", flush=True)
    if todo:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_particles.py")),
                        str(game), str(root / "effects"), *todo], check=True)


def export_decals(game, root, items, names):
    """The decals' prefabs (BloonDecal.bloonOverlayLayers[].decal, Assets/Bloons/Graphics/CosmeticOverlays)
    to models/projectiles/<name>, as the bloon overlays (glue, ice...) are: a display plan
    (display_plans/TrophyDecals.json) that export_projectiles.py reads."""
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path in paths:
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append(path)
    plan = {}
    for changes in items.values():
        for c in changes:
            if c["type"] != "BloonDecal" or not c["change"]:
                continue
            for layer in c["change"].get("bloonOverlayLayers", []):
                guid = layer["decal"]["guidRef"]
                found = sorted(by_name.get(names.get(guid, ""), []))
                if found:
                    plan[guid] = {"name": names[guid], "prefab": found[0]}
                else:
                    print("decal prefab not found:", names.get(guid, guid), flush=True)
    plans = root / "display_plans"
    plans.mkdir(parents=True, exist_ok=True)
    (plans / "TrophyDecals.json").write_text(json.dumps({"projectiles": plan}, indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "decals,", len(todo), "to export", flush=True)
    if todo:
        # export_projectiles.py works from the folder that holds local_extracted.
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_projectiles.py")),
                        str(game), *todo], check=True, cwd=str(root.parent))


def export_props(game, root, items, names):
    """The tower props' displays (Prop.display: the Monkey Village flags) to models/props/<name>, as
    animated models (the flags wave)."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from model_batch import run
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    jobs = {}
    for changes in items.values():
        for c in changes:
            if c["type"] != "Prop" or not c["change"]:
                continue
            name = names.get(c["change"]["display"]["guidRef"])
            found = sorted(p for p in paths if name and p.endswith(f"/{name}.prefab"))
            if not found:
                print("prop prefab not found:", name, flush=True)
                continue
            out = str(root / "models/props" / name)
            jobs[out] = [out, paths[found[0]].rsplit("_", 1)[0], found[0]]
    print(len(jobs), "tower props", flush=True)
    run(str(game), list(jobs.values()))


def export_tower_effects(game, root, items, names):
    """The placement and upgrade effects tower changes swap in (TowerAssetChange prefab swaps in the
    placement and placement-upgrade-fx slots, exclusivity 0 and 2: PlacementEffectBats,
    UpgradeEffectBatsTier5...) to effects/<name>, as the effects they replace are."""
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path in paths:
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append(path)
    wanted = set()
    for changes in items.values():
        for c in changes:
            if c["type"] != "TowerAssetChange" or not c["change"] or c["change"].get("exclusivity") not in (0, 2):
                continue
            for swap in c["change"].get("prefabSwaps", []):
                found = sorted(by_name.get(names.get(swap["swapToo"]["guidRef"], ""), []))
                if found:
                    wanted.add(found[0])
    todo = sorted(p for p in wanted if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(wanted), "tower placement / upgrade effects,", len(todo), "to export", flush=True)
    if todo:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_particles.py")),
                        str(game), str(root / "effects"), *todo], check=True)


def export_projectile_skins(game, root, items, names):
    """Projectile skins (TowerAssetChange, projectile slot, exclusivity 1): each swap whose original
    is a projectile display the game exports (models/projectiles/index.json) gets its replacement
    exported beside it, through a display plan (display_plans/TrophyProjectiles.json) as the decals."""
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    index = root / "models/projectiles/index.json"
    displays = set(json.loads(index.read_text(encoding="utf-8")).values()) if index.exists() else set()
    by_name = {}
    for path in paths:
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append(path)
    plan = {}
    for changes in items.values():
        for c in changes:
            if c["type"] != "TowerAssetChange" or not c["change"] or c["change"].get("exclusivity") != 1:
                continue
            for swap in c["change"].get("prefabSwaps", []):
                original, guid = names.get(swap["original"]["guidRef"]), swap["swapToo"]["guidRef"]
                found = sorted(by_name.get(names.get(guid, ""), []))
                if original in displays and found:
                    plan[guid] = {"name": names[guid], "prefab": found[0]}
    # Their effect swaps (ExplosionMedium -> PupmkinExplosionMedium): where the original is an exported
    # effect, the replacement is exported as one too.
    effects = set()
    for changes in items.values():
        for c in changes:
            if c["type"] != "TowerAssetChange" or not c["change"] or c["change"].get("exclusivity") != 1:
                continue
            for swap in c["change"].get("prefabSwaps", []):
                original = names.get(swap["original"]["guidRef"])
                found = sorted(by_name.get(names.get(swap["swapToo"]["guidRef"], ""), []))
                if original and found and (root / "effects" / original / "effect.json").exists():
                    effects.add(found[0])
    todo_fx = sorted(p for p in effects if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(effects), "projectile skin effects,", len(todo_fx), "to export", flush=True)
    if todo_fx:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_particles.py")),
                        str(game), str(root / "effects"), *todo_fx], check=True)
    plans = root / "display_plans"
    plans.mkdir(parents=True, exist_ok=True)
    (plans / "TrophyProjectiles.json").write_text(json.dumps({"projectiles": plan}, indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "projectile skin displays,", len(todo), "to export", flush=True)
    if todo:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_projectiles.py")),
                        str(game), *todo], check=True, cwd=str(root.parent))


def export_pets(game, root, items, names):
    """The pets' displays (Pet.display) to models/pets/<name> as animated models (idle and walk,
    animation states 0 and 1; docs/dev/PETS.md), and their place / sell effects to effects/."""
    import subprocess
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from model_batch import run
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path in paths:
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append(path)
    jobs, effects = {}, set()
    for changes in items.values():
        for c in changes:
            if c["type"] != "TowerPet" or not c["change"]:
                continue
            name = names.get(c["change"]["display"]["guidRef"])
            found = sorted(by_name.get(name or "", []))
            if found:
                out = str(root / "models/pets" / name)
                jobs[out] = [out, paths[found[0]].rsplit("_", 1)[0], found[0]]
            else:
                print("pet prefab not found:", name, flush=True)
            for b in c["change"].get("behaviours", []):
                if b.get("class") in ("PetCreateEffectOnPlace", "PetCreateEffectOnSell"):
                    fx = sorted(by_name.get(names.get(b["effect"]["guidRef"], ""), []))
                    if fx:
                        effects.add(fx[0])
    print(len(jobs), "pets", flush=True)
    run(str(game), list(jobs.values()))
    todo = sorted(p for p in effects if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(effects), "pet effects,", len(todo), "to export", flush=True)
    if todo:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_particles.py")),
                        str(game), str(root / "effects"), *todo], check=True)


def export_power_skins(game, root, items, names):
    """Power skins (PowerAssetChange): replacements of the Powers' placed displays (a GUID the
    projectile index has: the traps, the mine, the crate), the Road Spikes pile sprites
    (prefabArraySwaps, swapToos only) through a display plan (display_plans/TrophyPowers.json), and of
    their effects (where the original is an exported effect) to effects/."""
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    index = root / "models/projectiles/index.json"
    displays = set(json.loads(index.read_text(encoding="utf-8"))) if index.exists() else set()
    by_name = {}
    for path in paths:
        if path.endswith(".prefab"):
            by_name.setdefault(Path(path).stem, []).append(path)
    plan, effects = {}, set()

    def display(guid):
        found = sorted(by_name.get(names.get(guid, ""), []))
        if found:
            plan[guid] = {"name": names[guid], "prefab": found[0]}
    for changes in items.values():
        for c in changes:
            if c["type"] != "PowerAssetChange" or not c["change"]:
                continue
            for swap in c["change"].get("prefabSwaps", []):
                original, guid = swap["original"]["guidRef"], swap["swapToo"]["guidRef"]
                if original in displays:
                    display(guid)
                elif names.get(original) and (root / "effects" / names[original] / "effect.json").exists():
                    found = sorted(by_name.get(names.get(guid, ""), []))
                    if found:
                        effects.add(found[0])
            for arr in c["change"].get("prefabArraySwaps", []):
                for ref in arr.get("swapToos", []):
                    display(ref["guidRef"])
    plans = root / "display_plans"
    plans.mkdir(parents=True, exist_ok=True)
    (plans / "TrophyPowers.json").write_text(json.dumps({"projectiles": plan}, indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "power skin displays,", len(todo), "to export", flush=True)
    if todo:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_projectiles.py")),
                        str(game), *todo], check=True, cwd=str(root.parent))
    # The Power towers' own looks (PlaceableItemBananaFarmer -> ...BananaCostume): beside the model
    # they replace, in that tower's tiers folder.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from model_batch import run
    towers = [p.parent.parent.name for p in (root / "models").glob("*/tiers/index.json")]
    jobs = {}
    for changes in items.values():
        for c in changes:
            if c["type"] != "PowerAssetChange" or not c["change"]:
                continue
            for swap in c["change"].get("prefabSwaps", []):
                original, target = names.get(swap["original"]["guidRef"]), names.get(swap["swapToo"]["guidRef"])
                found = sorted(by_name.get(target or "", []))
                if not (original and found):
                    continue
                for tower in towers:
                    if (root / "models" / tower / "tiers" / original / "meta.json").exists():
                        out = str(root / "models" / tower / "tiers" / target)
                        jobs[out] = [out, paths[found[0]].rsplit("_", 1)[0], found[0]]
    print(len(jobs), "power tower looks", flush=True)
    run(str(game), list(jobs.values()))
    # Their icons and portraits (spriteSwaps' replacements) to sprites/TrophyPowers, where the UI
    # finds sprites by name.
    sprite_paths = json.loads((root / "catalog_sprite_paths.json").read_text(encoding="utf-8")) if (root / "catalog_sprite_paths.json").exists() else {}
    wanted_sprites = sorted({sprite_paths[s["swapToo"]["guidRef"]] for changes in items.values() for c in changes
                             if c["type"] == "PowerAssetChange" and c["change"] for s in c["change"].get("spriteSwaps", [])
                             if s["swapToo"]["guidRef"] in sprite_paths})
    todo_sprites = [p for p in wanted_sprites if not (root / "sprites/TrophyPowers" / Path(p).name).exists()]
    print(len(wanted_sprites), "power skin sprites,", len(todo_sprites), "to export", flush=True)
    if todo_sprites:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_textures.py")),
                        str(game), str(root / "sprites/TrophyPowers"), *todo_sprites], check=True)
    todo_fx = sorted(p for p in effects if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(effects), "power skin effects,", len(todo_fx), "to export", flush=True)
    if todo_fx:
        subprocess.run([sys.executable, "-X", "utf8", "-I", str(Path(__file__).with_name("export_particles.py")),
                        str(game), str(root / "effects"), *todo_fx], check=True)


def export_emotes(game, root, items, names):
    """The co-op emotes drawn on the UI canvas (Emote.canvasEmote; the full-screen ones are 3D scenes,
    not done): each emote's gamespace display (ui/prefabs/Emote_<id>.json, shown by the player who
    sent it) and its button (EmoteButton_<id>.json, the emotes panel), their animations
    (ui/runtime/Emote_<id>.json) and sprites; game/emotes.json lists them:
    [{"id", "item", "duration", "text"}] (text: a localisation key, or "")."""
    import os
    import subprocess
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path in paths:
        if path.endswith(".prefab") and "/Emotes/" in path:
            by_name.setdefault(Path(path).stem, []).append(path)
    emotes, dumps, runtime = [], [], []
    for item, changes in items.items():
        for c in changes:
            e = c["change"]
            if c["type"] != "CoopEmote" or not e or not e.get("canvasEmote"):
                continue
            display = [p for p in by_name.get(names.get(e["prefab"]["guidRef"], ""), []) if "/EmotesGamespace/" in p]
            button = [p for p in by_name.get(names.get(e["uiPrefab"]["guidRef"], ""), []) if "/EmotesUI/" in p]
            if not display or not button:
                print("emote prefab not found:", e["id"], flush=True)
                continue
            dumps += [f"{display[0]}=Emote_{e['id']}", f"{button[0]}=EmoteButton_{e['id']}"]
            runtime.append(f"prefab:{display[0]}=Emote_{e['id']}")
            emotes.append({"id": e["id"], "item": item, "duration": e.get("displayDuration", 4.0),
                           "text": e.get("textLocString", "") if e.get("textEmote") else ""})
    emotes.sort(key=lambda x: x["id"])
    (root / "game/emotes.json").write_text(json.dumps(emotes, indent=1), encoding="utf-8")
    print(len(emotes), "canvas emotes", flush=True)
    if not emotes:
        return
    env = dict(os.environ, RRBTD6_UI_BUNDLES="*_monoscripts_*.bundle;asset_references_assets_all_*.bundle;sprite_atlases_assets_all_*.bundle;localization_assets_all_*.bundle")
    tools = Path(__file__).resolve().parent
    run_tool = lambda script, *args: subprocess.run([sys.executable, "-X", "utf8", "-I", str(tools / script), *map(str, args)], env=env, check=True)
    run_tool("dump_ui_prefab.py", game, root / "ui/prefabs", *dumps)
    run_tool("export_ui_runtime.py", game, root / "ui/runtime", *runtime)
    aliases = [d.rsplit("=", 1)[1] for d in dumps]
    run_tool("resolve_ui_sprites.py", game, root, "asset_references_assets_all_*.bundle", *aliases)


def main():
    game, root = Path(sys.argv[1]), Path(sys.argv[2])
    base = game / "BloonsTD6_Data/StreamingAssets/aa/StandaloneWindows64/Full"
    env = UnityPy.load(glob.glob(str(base / "game_data_assets_all_*.bundle"))[0])
    out, seen = {}, set()
    for path, pointer in sorted(env.container.items()):
        if not path.startswith("Assets/Data/TrophyStore/") or not path.endswith(".asset") or path in seen:
            continue
        seen.add(path)
        obj = pointer.deref() if hasattr(pointer, "deref") else pointer
        item = obj.read_typetree()
        if not item.get("id") or "itemTypes" not in item:
            continue
        changes = []
        for entry in item["itemTypes"]:
            kind = entry["itemType"]
            target = entry.get("itemTarget") or {}
            change = None
            if target.get("m_PathID"):
                if target.get("m_FileID"):
                    raise ValueError(f"{item['id']}: change in another file")
                change = obj.assets_file.objects[target["m_PathID"]].read_typetree()
                change = resolve_references({k: v for k, v in change.items() if k not in SKIP})
            changes.append({"type": ITEM_TYPES[kind] if 0 <= kind < len(ITEM_TYPES) else str(kind), "change": change})
        out[item["id"]] = changes
    # Every referenced prefab's name (catalog_prefabs.json: GUID -> file name), so the game resolves
    # swaps without the whole catalog.
    catalog = json.loads((root / "catalog_prefabs.json").read_text(encoding="utf-8"))
    # Sounds (audio swaps) by their clip names too (catalog_audio.json: GUID -> file name).
    audio = root / "catalog_audio.json"
    if audio.exists():
        catalog = {**json.loads(audio.read_text(encoding="utf-8")), **catalog}
    # Sprites (Power skins' icon / portrait swaps) by their file names too.
    sprites = root / "catalog_sprite_paths.json"
    if sprites.exists():
        catalog = {**json.loads(sprites.read_text(encoding="utf-8")), **catalog}
    names = {}

    def collect(value):
        if isinstance(value, dict):
            g = value.get("guidRef")
            if isinstance(g, str) and g in catalog:
                names[g] = Path(catalog[g]).stem
            for v in value.values():
                collect(v)
        elif isinstance(value, list):
            for v in value:
                collect(v)
    collect(out)
    dest = root / "game/trophy_changes.json"
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps({"items": out, "names": names}, indent=1, sort_keys=True), encoding="utf-8")
    export_bloon_skins(game, root, out, names)
    export_pop_effects(game, root, out, names)
    export_decals(game, root, out, names)
    export_props(game, root, out, names)
    export_tower_effects(game, root, out, names)
    export_projectile_skins(game, root, out, names)
    export_pets(game, root, out, names)
    export_power_skins(game, root, out, names)
    export_emotes(game, root, out, names)
    kinds = {}
    for changes in out.values():
        for c in changes:
            kinds[c["type"]] = kinds.get(c["type"], 0) + 1
    print(len(out), "trophy items' changes:", ", ".join(f"{k} {v}" for k, v in sorted(kinds.items())), flush=True)


if __name__ == "__main__":
    main()

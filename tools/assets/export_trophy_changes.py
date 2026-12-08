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
import json
import os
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
    WORK["models"].update(jobs)


def export_pop_effects(game, root, items, names):
    """The pop effects' prefabs (BloonPopFX.popFX: particle systems, not the default Pop flipbook) to
    effects/<name>, as the other effects are exported."""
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
        WORK["particles"].update(todo)


def export_decals(game, root, items, names):
    """The decals' prefabs (BloonDecal.bloonOverlayLayers[].decal, Assets/Bloons/Graphics/CosmeticOverlays)
    to models/projectiles/<name>, as the bloon overlays (glue, ice...) are: a display plan
    (display_plans/TrophyDecals.json) that export_projectiles.py reads."""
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
    __import__("sys").path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__))); from hosted_plans import prefer  # RustTD6's 58.1 references first (hosted data)
    (plans / "TrophyDecals.json").write_text(json.dumps(prefer("TrophyDecals", {"projectiles": plan}), indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "decals,", len(todo), "to export", flush=True)
    if todo:
        WORK["projectiles"].update(todo)


def export_props(game, root, items, names):
    """The tower props' displays (Prop.display: the Monkey Village flags) to models/props/<name>, as
    animated models (the flags wave)."""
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
    WORK["models"].update(jobs)


def export_tower_effects(game, root, items, names):
    """The placement and upgrade effects tower changes swap in (TowerAssetChange prefab swaps in the
    placement and placement-upgrade-fx slots, exclusivity 0 and 2: PlacementEffectBats,
    UpgradeEffectBatsTier5...) to effects/<name>, as the effects they replace are."""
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
        WORK["particles"].update(todo)


def export_projectile_skins(game, root, items, names):
    """Projectile skins (TowerAssetChange, projectile slot, exclusivity 1): each swap whose original
    is a projectile display the game exports (models/projectiles/index.json) gets its replacement
    exported beside it, through a display plan (display_plans/TrophyProjectiles.json) as the decals."""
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
        WORK["particles"].update(todo_fx)
    plans = root / "display_plans"
    plans.mkdir(parents=True, exist_ok=True)
    __import__("sys").path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__))); from hosted_plans import prefer  # RustTD6's 58.1 references first (hosted data)
    (plans / "TrophyProjectiles.json").write_text(json.dumps(prefer("TrophyProjectiles", {"projectiles": plan}), indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "projectile skin displays,", len(todo), "to export", flush=True)
    if todo:
        WORK["projectiles"].update(todo)


def export_pets(game, root, items, names):
    """The pets' displays (Pet.display) to models/pets/<name> as animated models (idle and walk,
    animation states 0 and 1; docs/dev/PETS.md), the particle systems inside them (the Fox's
    burning tail...) to effects/pet_<name>, and their place / sell effects to effects/."""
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
                meta = Path(out, "meta.json")
                try:
                    stale = meta.is_file() and not json.loads(meta.read_text(encoding="utf-8")).get("vertex_outline")
                except ValueError:
                    stale = True
                if stale and "--effects-only" not in sys.argv:
                    # Exported before outline.bin had the outline pass's vertex colour rule (no
                    # outlines): made again.
                    meta.unlink()
                if not (root / "effects" / f"pet_{name}" / "effect.json").exists():
                    effects.add("pet:" + found[0])
            else:
                print("pet prefab not found:", name, flush=True)
            for b in c["change"].get("behaviours", []):
                if b.get("class") in ("PetCreateEffectOnPlace", "PetCreateEffectOnSell"):
                    fx = sorted(by_name.get(names.get(b["effect"]["guidRef"], ""), []))
                    if fx:
                        effects.add(fx[0])
    print(len(jobs), "pets", flush=True)
    WORK["models"].update(jobs)
    todo = sorted(p for p in effects if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(effects), "pet effects,", len(todo), "to export", flush=True)
    if todo:
        WORK["particles"].update(todo)


def export_power_skins(game, root, items, names):
    """Power skins (PowerAssetChange): replacements of the Powers' placed displays (a GUID the
    projectile index has: the traps, the mine, the crate), the Road Spikes pile sprites
    (prefabArraySwaps, swapToos only) through a display plan (display_plans/TrophyPowers.json), and of
    their effects (where the original is an exported effect) to effects/."""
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
    __import__("sys").path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__))); from hosted_plans import prefer  # RustTD6's 58.1 references first (hosted data)
    (plans / "TrophyPowers.json").write_text(json.dumps(prefer("TrophyPowers", {"projectiles": plan}), indent=1, sort_keys=True), encoding="utf-8")
    wanted = sorted({p["name"] for p in plan.values()})
    todo = [n for n in wanted if not (root / "models/projectiles" / n).is_dir()]
    print(len(wanted), "power skin displays,", len(todo), "to export", flush=True)
    if todo:
        WORK["projectiles"].update(todo)
    # The Power towers' own looks (PlaceableItemBananaFarmer -> ...BananaCostume): beside the model
    # they replace, in that tower's tiers folder.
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
    WORK["models"].update(jobs)
    # Their icons and portraits (spriteSwaps' replacements) to sprites/TrophyPowers, where the UI
    # finds sprites by name.
    sprite_paths = json.loads((root / "catalog_sprite_paths.json").read_text(encoding="utf-8")) if (root / "catalog_sprite_paths.json").exists() else {}
    wanted_sprites = sorted({sprite_paths[s["swapToo"]["guidRef"]] for changes in items.values() for c in changes
                             if c["type"] == "PowerAssetChange" and c["change"] for s in c["change"].get("spriteSwaps", [])
                             if s["swapToo"]["guidRef"] in sprite_paths})
    todo_sprites = [p for p in wanted_sprites if not (root / "sprites/TrophyPowers" / Path(p).name).exists()]
    print(len(wanted_sprites), "power skin sprites,", len(todo_sprites), "to export", flush=True)
    if todo_sprites:
        WORK["textures"] += todo_sprites
    todo_fx = sorted(p for p in effects if not (root / "effects" / Path(p).stem / "effect.json").exists())
    print(len(effects), "power skin effects,", len(todo_fx), "to export", flush=True)
    if todo_fx:
        WORK["particles"].update(todo_fx)


def export_emotes(game, root, items, names):
    """The co-op emotes: each one's button (EmoteButton_<id>.json, the emotes panel) and display.
    A canvas emote (Emote.canvasEmote) shows its gamespace display on the UI canvas at its sender's
    spot (ui/prefabs/Emote_<id>.json, animations ui/runtime/Emote_<id>.json, and sprites); a
    full-screen one (fullscreenEmote: particles and animated sprites, EmotePlayerUi.ShowEmote's
    callback (VERIFIED-DECOMP @0x180aee250) parents it to the world emote layer at its own
    position) is exported as an effect (effects/<prefab>). game/emotes.json lists them:
    [{"id", "item", "duration", "text"}] (text: a localisation key, or ""), with "effect" for the
    full-screen ones. Two items sharing an id (Yeehaw is also "EmoteHappyHolidays" in the game's
    data, where Emotes.GetEmote finds the first): only the first is listed."""
    import os
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_name = {}
    for path in paths:
        if path.endswith(".prefab") and "/Emotes/" in path:
            by_name.setdefault(Path(path).stem, []).append(path)
    emotes, dumps, runtime, seen = [], [], [], set()
    for item, changes in items.items():
        for c in changes:
            e = c["change"]
            if c["type"] != "CoopEmote" or not e or not (e.get("canvasEmote") or e.get("fullscreenEmote")) or e["id"] in seen:
                continue
            display = [p for p in by_name.get(names.get(e["prefab"]["guidRef"], ""), []) if "/EmotesGamespace/" in p]
            button = [p for p in by_name.get(names.get(e["uiPrefab"]["guidRef"], ""), []) if "/EmotesUI/" in p]
            if not display or not button:
                print("emote prefab not found:", e["id"], flush=True)
                continue
            seen.add(e["id"])
            entry = {"id": e["id"], "item": item, "duration": e.get("displayDuration", 4.0),
                     "text": e.get("textLocString", "") if e.get("textEmote") else ""}
            dumps.append(f"{button[0]}=EmoteButton_{e['id']}")
            if e.get("canvasEmote"):
                dumps.insert(len(dumps) - 1, f"{display[0]}=Emote_{e['id']}")
                runtime.append(f"prefab:{display[0]}=Emote_{e['id']}")
            else:
                entry["effect"] = Path(display[0]).stem
                if not (root / "effects" / entry["effect"] / "effect.json").exists():
                    WORK["particles"].add(display[0])
            emotes.append(entry)
    emotes.sort(key=lambda x: x["id"])
    (root / "game/emotes.json").write_text(json.dumps(emotes, indent=1), encoding="utf-8")
    print(len(emotes), "emotes,", sum("effect" in e for e in emotes), "full-screen", flush=True)
    if not emotes:
        return
    # (@assets: every bundle holding art, bundle_index.py; the dumps add the prefabs' own bundles.)
    env = dict(os.environ, RRBTD6_UI_BUNDLES="*_monoscripts_*.bundle;@assets;sprite_atlases_assets_all_*.bundle;localization_assets_all_*.bundle")
    tools = Path(__file__).resolve().parent
    aliases = [d.rsplit("=", 1)[1] for d in dumps]
    WORK["emotes"] = [(env, [str(tools / "dump_ui_prefab.py"), game, root / "ui/prefabs", *dumps]),
                      (env, [str(tools / "export_ui_runtime.py"), game, root / "ui/runtime", *runtime]),
                      (env, [str(tools / "resolve_ui_sprites.py"), game, root, "@assets", *aliases])]


def asset_names(game, guids):
    """Addressables file names ("PatHeroPlacement.fbx") of the given GUIDs, from catalog.bin: as
    catalog_audio.py reads it, but each key's location flag can sit up to 80 bytes before it (the
    animation FBXs' sit 32 to 36 bytes before, past catalog_audio's window)."""
    import re
    import struct
    d = (Path(game) / "BloonsTD6_Data/StreamingAssets/aa/catalog.bin").read_bytes()
    u = lambda o: struct.unpack_from("<I", d, o)[0] if 0 <= o <= len(d) - 4 else 0

    def name_at(loc):
        start = u(loc)
        if not 4 <= start < len(d):
            return None
        n = u(start - 4)
        name = d[start:start + n] if 0 < n < 300 else b""
        return name.decode() if re.fullmatch(rb"[\x20-\x7e]+\.[A-Za-z0-9]+", name) else None
    out = {}
    for guid in guids:
        at = d.find(b"\x20\x00\x00\x00" + guid.encode())
        for k in range(4, 80, 4) if at >= 0 else ():
            v = u(at - k)
            if v & 0xC0000000 == 0x40000000 and (name := name_at(v & 0x3FFFFFFF)):
                out[guid] = name
                break
    return out


def export_hero_animation_swaps(game, root, items, names):
    """Heroes' Place & Upgrade items that swap the hero's placement / upgrade clips
    (TowerAssetChange.animationSwaps: PatFusty@Placement.fbx -> PatHeroPlacement.fbx): each level's
    model again, to models/<hero>/tiers/<level>@<change id>, with the replacement clips in the
    originals' roles (export_animated.py RRBTD6_ANIM_SWAPS). Only the hero's own look: a change for
    another skin (Cyber Quincy) never applies here."""
    paths = json.loads((root / "all_container_paths.json").read_text(encoding="utf-8"))
    by_file = {}
    for path, bundle in paths.items():
        if path.endswith(".fbx"):
            by_file.setdefault(Path(path).name, []).append((path, bundle))
    changes = []
    for changes_of in items.values():
        for c in changes_of:
            ch = c["change"]
            if c["type"] != "TowerAssetChange" or not ch or not ch.get("towerId") or not ch.get("animationSwaps"):
                continue
            if ch.get("skinId") not in ("", None, ch["towerId"]):
                continue
            pairs = [(a["original"]["guidRef"], a["swapToo"]["guidRef"]) for a in ch["animationSwaps"]]
            if any(o != n for o, n in pairs):
                changes.append((ch["towerId"], ch["id"], pairs))
    files = asset_names(game, sorted({g for _, _, pairs in changes for pair in pairs for g in pair}))
    count = 0
    for hero, change_id, pairs in changes:
        swaps = []
        for o, n in pairs:
            found = [sorted(by_file.get(files.get(g, ""), [])) for g in (o, n)]
            if o != n and all(found):
                swaps.append([found[1][0][1], found[0][0][0], found[1][0][0]])
            elif o != n:
                print("animation swap FBX not found:", files.get(o, o), files.get(n, n), flush=True)
        plan = root / "display_plans" / f"{hero}.json"
        if not swaps or not plan.exists():
            continue
        levels = {}
        for tier in json.loads(plan.read_text(encoding="utf-8"))["towers"].values():
            stem = Path(tier["prefab"]).stem.strip().replace(" ", "_")
            levels.setdefault(stem, tier)
        for stem, tier in sorted(levels.items()):
            out = str(root / "models" / hero / "tiers" / f"{stem}@{change_id}")
            WORK["models"][out] = [out, tier["bundle"].rsplit("_", 1)[0], tier["prefab"], {"RRBTD6_ANIM_SWAPS": json.dumps(swaps)}]
            count += 1
    print(len(changes), "hero animation swap items,", count, "models", flush=True)


# What the exporters above decided to export: run together at the end (run_work), as one model
# batch, one particles run and one projectiles run. Each exporter only reads earlier steps' files
# when deciding, so collecting first and running after exports the same.
WORK = {"models": {}, "particles": set(), "projectiles": set(), "textures": [], "emotes": []}


def run_work(game, root):
    """The collected jobs, side by side as far as free memory allows (one after another with too
    little): the model batch, the effects, the projectile displays, the Power sprites and the emotes
    write different files."""
    import subprocess
    from concurrent.futures import ThreadPoolExecutor
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from model_batch import run, worker_count
    here = Path(__file__).resolve().parent

    def tool(argv, **kw):
        subprocess.run([sys.executable, "-X", "utf8", "-I", *map(str, argv)], check=True, **kw)
    tasks = []
    if "--effects-only" in sys.argv:
        # A later pass (extract_all's anim_states step): only the effects. Some are chosen by
        # whether the effect they replace is exported (projectile and Power skins), and the
        # pending_models step exports many of those after this script's first run.
        for kind in ("models", "projectiles", "textures", "emotes"):
            WORK[kind] = type(WORK[kind])()
    if WORK["models"]:
        tasks.append(lambda: run(str(game), list(WORK["models"].values())))
    if WORK["particles"]:
        tasks.append(lambda: tool([here / "export_particles.py", game, root / "effects", *sorted(WORK["particles"])]))
    if WORK["projectiles"]:
        # export_projectiles.py works from the folder that holds local_extracted.
        tasks.append(lambda: tool([here / "export_projectiles.py", game, *sorted(WORK["projectiles"])], cwd=str(root.parent)))
    if WORK["textures"]:
        # (One process: beside the other tasks here, sized from the same free memory.)
        tasks.append(lambda: tool([here / "export_textures.py", game, root / "sprites/TrophyPowers", *WORK["textures"]],
                                  env=dict(os.environ, RRBTD6_ART_WORKERS="1")))
    if WORK["emotes"]:
        tasks.append(lambda: [tool(argv, env=env) for env, argv in WORK["emotes"]])
    if not tasks:
        return
    count = min(len(tasks), worker_count(per_worker=2 << 30, max_workers=len(tasks)))
    with ThreadPoolExecutor(count) as pool:
        for future in [pool.submit(t) for t in tasks]:
            future.result()


def main():
    game, root = Path(sys.argv[1]), Path(sys.argv[2])
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import bundle_index
    # The bundles holding the Trophy Store items, by the container index (game_data_assets_all).
    env = UnityPy.load(*bundle_index.locate(game, prefix="Assets/Data/TrophyStore/",
                                            fallback=["game_data_assets_all_*.bundle"], root=root))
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
    export_hero_animation_swaps(game, root, out, names)
    run_work(game, root)
    kinds = {}
    for changes in out.values():
        for c in changes:
            kinds[c["type"]] = kinds.get(c["type"], 0) + 1
    print(len(out), "trophy items' changes:", ", ".join(f"{k} {v}" for k, v in sorted(kinds.items())), flush=True)


if __name__ == "__main__":
    main()

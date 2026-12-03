"""Export scene-embedded menu sprites absent from the shared atlases, with slicing metadata.

Usage: python export_menu_chrome.py GAME EXTRACTED
Outputs only local, proprietary assets under EXTRACTED/sprites/MenuChrome.
"""
import gc
import json
import os
import sys
from pathlib import Path

import UnityPy
sys.path.insert(0,str(Path(__file__).resolve().parent))
from export_sprites import full_rect
from sprite_resolver import SpriteImages
import bundle_index


def cached_names(bundle, root):
    """Every Sprite name in the bundle, from an earlier run's scan, or None: kept beside the
    install's other dumps (research/sprite_names, not in local_extracted), so an update's re-run
    of a UI step has it too; keyed by the file's size and time, a game update scans again."""
    st = os.stat(bundle)
    path = root.resolve().parent / "research/sprite_names" / f"{Path(bundle).name}_{st.st_size}_{st.st_mtime_ns}.json"
    try:
        return set(json.loads(path.read_text(encoding="utf-8"))), path
    except (OSError, ValueError):
        return None, path


def save_names(path, names):
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        pending = path.with_name(f"{path.name}.{os.getpid()}.pending")
        pending.write_text(json.dumps(sorted(names)), encoding="utf-8")
        os.replace(pending, path)
    except OSError:
        pass  # (only a shortcut for the next run)


def main():
    game, root = map(Path, sys.argv[1:3])
    wanted = set()
    def walk(node):
        for component in node.get('comps', []):
            if component.get('type') in ('Image', 'SpriteRenderer') and component.get('sprite'):
                wanted.add(component['sprite'])
            # A script's Sprite field (CalloutUiData, the victory screen's award icons).
            if component.get('sprite_name'):
                wanted.add(component['sprite_name'])
            # A script's SpriteReference fields (ContentBrowser.createBtnIconSprites): addressable
            # sprites the script loads itself.
            wanted.update(n for n in component.get('sprite_refs', []) if isinstance(n, str) and n)
        for child in node.get('children', []):
            walk(child)
    for source in (root/'ui/prefabs').glob('*.json'):
        walk(json.loads(source.read_text(encoding='utf8')))
    available = {p.stem for p in (root/'sprites').glob('*/*.png')}
    wanted -= available
    # The title screen's real logo extras, replaced on purpose (DEVIATIONS.md).
    wanted -= {'TitlePlus', 'TitleKidsPlus'}
    dest = root/'sprites/MenuChrome'
    dest.mkdir(parents=True, exist_ok=True)
    metadata = {}
    base = game/'BloonsTD6_Data/StreamingAssets/aa/StandaloneWindows64/Full'
    images = SpriteImages(base)
    # Names a dump couldn't resolve ("?<path id>") are no sprite's m_Name: with only those left
    # there's nothing to look for, and the two big bundles aren't loaded at all.
    # This runs after most UI steps, each time loading both bundles (seconds) though the sprites
    # still wanted are usually in neither (Unity's built-in ones): a bundle whose Sprite names
    # (scanned once, kept in the bundle cache) include none of them isn't loaded; that load would
    # have found nothing.
    # (The scenes, then every bundle holding art, bundle_index.py: wherever an update put them.)
    for bundle in bundle_index.expand(game, ['ui_scenes_all_*.bundle', bundle_index.ASSETS], root):
        if not any(not name.startswith('?') for name in wanted):
            break
        known, names_path = cached_names(bundle, root)
        if known is not None and not (known & wanted):
            continue
        names = set()
        env = UnityPy.load(bundle)
        for obj in env.objects:
            if obj.type.name != 'Sprite':
                continue
            # (The name alone first: reading every Sprite was most of the scan.)
            name = obj.peek_name()
            if name is None:
                name = obj.read().m_Name
            names.add(name)
            if name not in wanted:
                continue
            sprite = obj.read()
            if sprite.m_Name not in wanted:
                continue
            try:
                # Late-bound sprites keep their pixels in the sprite atlas bundle.
                source = images.source(sprite)
            except KeyError:
                continue  # Another copy of this name may hold them; else reported as unresolved.
            full_rect(source).save(dest/(sprite.m_Name+'.png'))
            border = sprite.m_Border
            metadata[sprite.m_Name] = [border.x,border.y,border.z,border.w,sprite.m_PixelsToUnits]
            wanted.remove(sprite.m_Name)
            for bundle in env.files.values():
                for file in getattr(bundle,'files',{}).values():
                    if hasattr(file,'_cache'):
                        file._cache.clear()
        del env
        gc.collect()
        if names_path is not None and known is None:
            save_names(names_path, names)
    path = dest/'_borders.json'
    previous = json.loads(path.read_text()) if path.exists() else {}
    previous.update(metadata)
    path.write_text(json.dumps(previous,indent=1))
    print(len(metadata),'missing menu sprites exported; unresolved:',sorted(wanted))


if __name__ == '__main__':
    main()

"""Which bundle holds an asset, from the game's own container table rather than a bundle name.

BTD6 updates move assets between bundles (58.0 moved most bloon, tower and projectile prefabs and
2,300 sprites from asset_references_assets_all to asset_library_assets_all), and an exporter that
names a bundle then silently finds nothing. Exporters ask here instead:

    import bundle_index as bi
    bi.bundle_for("Assets/Bloons/Graphics/Effects/Pop.prefab")    # its bundle file, or None
    bi.expand(game, ["*_monoscripts_*.bundle", bi.ASSETS])        # bundle paths, Full else Half

local_extracted/all_container_paths.json {container path: bundle file} is the index (setup's
container_index step, tools/assets/build_display_plan.py, rebuilt on every run of that step).
"@assets" (ASSETS) in a bundle list stands for every bundle that holds art: each bundle the index
lists a prefab (outside Assets/Generated) or an image for, the most-used first. Without an index
it falls back to the two shared asset bundles. RRBTD6_UI_BUNDLES lists and the tools' bundle-glob
arguments accept it, and read the old "asset_references_assets_all_*.bundle" as it too.
"""
import glob
import json
import os
from collections import Counter

ASSETS = "@assets"
# Without an index (a tool run before setup's container_index step): the shared asset bundles.
FALLBACK = ("asset_references_assets_all_*.bundle", "asset_library_assets_all_*.bundle")
LEGACY = {"asset_references_assets_all_*.bundle"}
_ART = (".prefab", ".png", ".jpg", ".tga", ".psd")
_index = {}


def aa_dirs(game):
    """The install's Full bundle folder, then Half (a bundle can ship only in Half)."""
    base = os.path.join(str(game), "BloonsTD6_Data", "StreamingAssets", "aa", "StandaloneWindows64")
    return [os.path.join(base, "Full"), os.path.join(base, "Half")]


def find(game, pattern):
    """Every bundle matching a file name or glob: Full's, plus those only in Half."""
    found, names = [], set()
    for folder in aa_dirs(game):
        for path in sorted(glob.glob(os.path.join(folder, pattern))):
            if os.path.basename(path) not in names:
                names.add(os.path.basename(path))
                found.append(path)
    return found


def bundle_path(game, name):
    """A bundle file (exact name or glob) as installed, Full else Half; None when absent."""
    found = find(game, name)
    return found[0] if found else None


def extracted_root(root=None):
    """local_extracted: given, else beside setup's bundle cache, else under the working
    directory (setup runs exporters from its root), else beside tools/."""
    if root:
        return str(root)
    cache = os.environ.get("RRBTD6_BUNDLE_CACHE")
    candidates = [os.path.dirname(os.path.abspath(cache))] if cache else []
    candidates += [os.path.abspath("local_extracted"),
                   os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "local_extracted")]
    for candidate in candidates:
        if os.path.isfile(os.path.join(candidate, "all_container_paths.json")):
            return candidate
    return candidates[0]


def index(root=None):
    """{container path: bundle file}; {} when the index isn't built yet."""
    path = os.path.join(extracted_root(root), "all_container_paths.json")
    if path not in _index:
        try:
            with open(path, encoding="utf-8") as stream:
                _index[path] = json.load(stream)
        except (OSError, ValueError):
            return {}
    return _index[path]


def bundle_for(container, root=None):
    """The bundle file holding a container path (case-insensitive fallback), or None."""
    paths = index(root)
    found = paths.get(container)
    if found is None:
        lower = container.lower()
        found = next((b for p, b in paths.items() if p.lower() == lower), None)
    return found


def stem(bundle):
    """asset_library_assets_all_<hash>.bundle -> asset_library_assets_all."""
    return os.path.basename(bundle).rsplit("_", 1)[0]


def bundle_stem(container, default=None, root=None):
    """The holding bundle's name without its hash (what export_model.py's argument takes)."""
    found = bundle_for(container, root)
    return stem(found) if found else default


def bundles_for(containers, root=None):
    """The bundle files holding any of these container paths (unknown ones left out), in order."""
    out = []
    for container in containers:
        found = bundle_for(container, root)
        if found and found not in out:
            out.append(found)
    return out


def bundles_with(extensions, root=None):
    """The bundle files holding container paths with these extensions, most entries first."""
    ext = tuple(e.lower() for e in extensions)
    counts = Counter(b for p, b in index(root).items() if p.lower().endswith(ext))
    return [b for b, _ in sorted(counts.items(), key=lambda item: (-item[1], item[0]))]


def bundles_under(prefix, root=None):
    """The bundle files holding container paths under a prefix, most entries first."""
    counts = Counter(b for p, b in index(root).items() if p.startswith(prefix))
    return [b for b, _ in sorted(counts.items(), key=lambda item: (-item[1], item[0]))]


def locate(game, containers=(), prefix=None, fallback=(), root=None):
    """Bundle paths holding these container paths and / or those under a prefix, by the index;
    the fallback globs when the index names none (no index yet, or an asset it doesn't list)."""
    names = bundles_for(containers, root)
    names += [b for b in (bundles_under(prefix, root) if prefix else []) if b not in names]
    found = expand(game, names, root)
    return found or expand(game, list(fallback), root)


def game_data(game, root=None):
    """The bundle holding Assets/Data/GameData.asset (game_data_assets_all)."""
    found = locate(game, ["Assets/Data/GameData.asset"], fallback=["game_data_assets_all_*.bundle"], root=root)
    if not found:
        raise FileNotFoundError("no bundle holds Assets/Data/GameData.asset")
    return found[0]


def atlases(game, root=None):
    """The bundles holding the sprite atlases (sprite_atlases_assets_all)."""
    names = bundles_with((".spriteatlasv2", ".spriteatlas"), root)
    found = expand(game, names, root) or expand(game, ["sprite_atlases_assets_all_*.bundle"], root)
    if not found:
        raise FileNotFoundError("no sprite atlas bundle")
    return found


def art_bundles(root=None):
    """Bundle files holding art (prefabs outside Assets/Generated, images), most entries first."""
    counts = Counter(b for p, b in index(root).items()
                     if p.lower().endswith(_ART) and not p.startswith("Assets/Generated/"))
    return [b for b, _ in sorted(counts.items(), key=lambda item: (-item[1], item[0]))]


def expand(game, patterns, root=None):
    """Bundle paths for a list of globs / exact names / ASSETS, each once, in order. A glob that
    matches nothing is left out (as are bundles not installed)."""
    out = []
    for pattern in patterns:
        pattern = pattern.strip()
        if not pattern:
            continue
        # (The old name of the shared asset bundle stands for all of them: a list written before
        # 58.0 split it still finds what moved.)
        if pattern == ASSETS or pattern in LEGACY:
            names = art_bundles(root)
            found = [p for n in names for p in [bundle_path(game, n)] if p] if names else \
                [p for g in FALLBACK for p in find(game, g)]
        else:
            found = find(game, pattern)
        for path in found:
            if path not in out:
                out.append(path)
    return out

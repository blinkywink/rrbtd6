"""Display plans that follow RustTD6's hosted data (tools/data_pack.py): every plan writer passes its
plan through prefer() before writing it. An entry of our plan (BTD6 58.1) whose prefab this install's
BTD6 still has replaces the install's own entry (its bundle looked up in this install's container
index): a newer BTD6 then exports the art our data names, not what its own update moved to. Entries
whose prefab it lacks keep the install's own. Any failure, no pack, or a dev checkout: plan unchanged."""
import json
import os
import sys
from pathlib import Path

ROOT = Path("local_extracted")
_cache = {}


def _ours():
    if "plans" not in _cache:
        _cache["plans"] = {}
        try:
            sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
            import data_pack
            pack = data_pack.ensure_pack(ROOT)
            if pack is not None:
                _cache["plans"] = {Path(k).stem: json.loads(v) for k, v in data_pack.members(pack, "display_plans/").items()}
        except Exception as e:
            print(f"hosted plans: not used ({e})")
    return _cache["plans"]


def _index():
    if "index" not in _cache:
        try:
            _cache["index"] = json.loads((ROOT / "all_container_paths.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            _cache["index"] = {}
    return _cache["index"]


def prefer(name, plan):
    """plan (as the writer is about to save it as display_plans/<name>.json) with our entries where
    this install has their prefabs."""
    if os.environ.get("RRBTD6_NO_HOSTED_PLANS"):
        return plan
    ours = _ours().get(name)
    if not ours:
        return plan
    index = _index()
    used = 0
    for section, entries in ours.items():
        if not isinstance(entries, dict):
            continue
        mine = plan.setdefault(section, {})
        if not isinstance(mine, dict):
            continue
        for key, entry in entries.items():
            prefab = entry.get("prefab") if isinstance(entry, dict) else None
            if not prefab or prefab not in index:
                continue
            entry = dict(entry)
            if "bundle" in entry:
                entry["bundle"] = index[prefab]
            if mine.get(key) != entry:
                mine[key] = entry
                used += 1
    if used:
        print(f"hosted plans: {name}: {used} entries follow RustTD6's data")
    return plan

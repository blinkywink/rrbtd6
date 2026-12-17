"""What changed between two BTD6 versions' game data: the list to work through on an update day.

    python tools/version_diff.py OLD NEW            (folders holding game.json, powers.json...)
    python tools/version_diff.py --snapshot NAME    (copy local_extracted/game/*.json to
                                                     research/snapshots/NAME, the "before")

Reports the versions, new / removed towers, heroes, bloons, Powers, bosses, Trophy items and emotes,
and for every tower and hero that stayed: whether its data changed, which tiers, and how many values
(a tower whose numbers moved needs matching again). Reads local data only. Proprietary data stays
local: research/snapshots is git-ignored.
"""
import hashlib
import json
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(folder, name):
    path = Path(folder) / name
    if not path.exists():
        return None
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise SystemExit(f"version_diff: can't read {path}: {error}") from None


def data_folder(folder):
    """The folder if it holds game data; otherwise stop, so a mistyped path can't read as "everything removed"."""
    if not (Path(folder) / "game.json").is_file():
        what = "has no game.json" if Path(folder).is_dir() else "is not a folder"
        raise SystemExit(f"version_diff: {folder} {what}; give a folder that holds game.json (see --help)")
    return folder


def snapshot(name, root=ROOT):
    """Copy the extracted game data to research/snapshots/NAME; stops rather than save an empty "before"."""
    if not name or Path(name).name != name or name in (".", ".."):
        raise SystemExit(f"version_diff: a snapshot name is one plain folder name such as 57.4, not {name!r}")
    files = sorted((root / "local_extracted/game").glob("*.json"))
    if not any(f.name == "game.json" for f in files):
        raise SystemExit(f"version_diff: nothing to snapshot: no game.json in {root / 'local_extracted/game'}; run setup first")
    dest = root / "research/snapshots" / name
    dest.mkdir(parents=True, exist_ok=True)
    for f in files:
        shutil.copy(f, dest / f.name)
    if (root / "local_extracted/game_version.json").exists():
        shutil.copy(root / "local_extracted/game_version.json", dest / "game_version.json")
    return dest


def digest(value):
    return hashlib.sha1(json.dumps(value, sort_keys=True).encode()).hexdigest()


def leaves(value, prefix=""):
    """{path: scalar} of a JSON value, for counting changed numbers."""
    out = {}
    if isinstance(value, dict):
        for k, v in value.items():
            out.update(leaves(v, f"{prefix}/{k}"))
    elif isinstance(value, list):
        for i, v in enumerate(value):
            out.update(leaves(v, f"{prefix}[{i}]"))
    else:
        out[prefix] = value
    return out


def keys(value):
    if isinstance(value, dict):
        return set(value)
    if isinstance(value, list):
        return {(v.get("id") or v.get("name") or json.dumps(v, sort_keys=True)[:40]) if isinstance(v, dict) else str(v) for v in value}
    return set()


def section(title, old, new):
    added, removed = sorted(keys(new) - keys(old)), sorted(keys(old) - keys(new))
    if added or removed:
        print(f"\n{title}: {len(added)} new, {len(removed)} removed")
        for k in added:
            print("  +", k)
        for k in removed:
            print("  -", k)
    else:
        print(f"\n{title}: no new or removed ({len(keys(new))})")


def main(argv=None):
    args = sys.argv[1:] if argv is None else list(argv)
    if args[:1] in (["-h"], ["--help"]):
        print(__doc__.strip())
        return
    if args[:1] == ["--snapshot"]:
        if len(args) != 2:
            raise SystemExit("usage: python tools/version_diff.py --snapshot NAME")
        print("snapshot:", snapshot(args[1]))
        return
    if len(args) != 2 or args[0].startswith("--"):
        raise SystemExit("usage: python tools/version_diff.py OLD NEW   or   --snapshot NAME   (--help for more)")
    old, new = data_folder(args[0]), data_folder(args[1])
    ov, nv = load(old, "game_version.json") or {}, load(new, "game_version.json") or load(Path(new).parent, "game_version.json") or {}
    print("BTD6", ov.get("display", "?"), "->", nv.get("display", "?"))
    og, ng = load(old, "game.json") or {}, load(new, "game.json") or {}
    section("Towers (tower_tiers)", og.get("tower_tiers", {}), ng.get("tower_tiers", {}))
    section("Shop", og.get("shop", []), ng.get("shop", []))
    section("Heroes", og.get("heroes", []), ng.get("heroes", []))
    section("Bloons", og.get("bloons", {}), ng.get("bloons", {}))
    section("Power towers", og.get("power_towers", {}), ng.get("power_towers", {}))
    section("Top-level game.json fields", og, ng)
    section("Powers", load(old, "powers.json") or {}, load(new, "powers.json") or {})
    section("Bosses", load(old, "bosses.json") or {}, load(new, "bosses.json") or {})
    ot, nt = load(old, "trophy_changes.json") or {}, load(new, "trophy_changes.json") or {}
    section("Trophy Store items", ot.get("items", ot), nt.get("items", nt))
    section("Emotes", load(old, "emotes.json") or [], load(new, "emotes.json") or [])
    # Towers and heroes that stayed: what moved, tier by tier.
    print("\nChanged towers (tiers changed, values changed):")
    changed = 0
    for tower in sorted(set(og.get("tower_tiers", {})) & set(ng.get("tower_tiers", {}))):
        a, b = og["tower_tiers"][tower], ng["tower_tiers"][tower]
        if digest(a) == digest(b):
            continue
        changed += 1
        tiers_a, tiers_b = a.get("tiers", {}) if isinstance(a, dict) else {}, b.get("tiers", {}) if isinstance(b, dict) else {}
        moved = sorted(t for t in set(tiers_a) & set(tiers_b) if digest(tiers_a[t]) != digest(tiers_b[t]))
        la, lb = leaves(a), leaves(b)
        values = sum(1 for k in set(la) | set(lb) if la.get(k) != lb.get(k))
        print(f"  {tower}: {len(moved)} tiers ({', '.join(moved[:12])}{'...' if len(moved) > 12 else ''}), {values} values")
    print(f"  {changed} changed" if changed else "  none")
    bloons_changed = [b for b in sorted(set(og.get("bloons", {})) & set(ng.get("bloons", {}))) if digest(og["bloons"][b]) != digest(ng["bloons"][b])]
    print(f"\nChanged bloons: {', '.join(bloons_changed) if bloons_changed else 'none'}")


if __name__ == "__main__":
    main()

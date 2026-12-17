"""What a BTD6 update's extraction lost: the whole OLD local_extracted against the NEW one.

    python -I tools/version_output_diff.py OLD_local_extracted NEW_local_extracted [--depth N] [--all]

For an update day (tools/version_diff.py compares the game data; this compares setup's output):
  - every folder (to --depth levels) whose entries NEW lacks, each name classified: "renamed in
    NEW" (NEW has it under a prefix / suffix: tier_<Tower>_X, proj_X, X@...), "moved" (NEW's
    container index has an asset of that name, in the bundle named: an exporter looking in the old
    bundle), "not in NEW's index" (gone from the game, or never a container asset: an old leftover
    or a name setup makes up), and "NEEDED" when NEW's game data still names it (a real gap);
  - folders in both whose file count fell under 90% (an export that came out partly empty);
  - JSON files whose entry count dropped (top level, and the sections of game.json & co.).
Reads local data only and prints the report; keep it local (the names are proprietary data).
"""
import argparse
import collections
import json
import os
import re
import sys

SKIP = {"_bundle_cache", "decoded", "game_model", ".event_ui_stage"}
DATA = ("game/game.json", "game/trophy_changes.json", "game/powers.json", "game/bosses.json")


def tree(root, depth):
    """{folder relative to root (to depth levels): (set of child names, files at or below it)}."""
    out = {}
    for d, dirs, files in os.walk(root):
        rel = os.path.relpath(d, root).replace(os.sep, "/")
        parts = [] if rel == "." else rel.split("/")
        if parts and parts[0] in SKIP:
            dirs[:] = []
            continue
        for k in range(min(len(parts), depth) + 1):
            key = "/".join(parts[:k]) or "."
            names, count = out.get(key, (set(), 0))
            if k == len(parts):
                names = names | set(dirs) | set(files)
            out[key] = (names, count + len(files))
    return out


def entry_count(value):
    return len(value) if isinstance(value, (dict, list)) else None


def json_counts(root):
    counts = {}
    for d, dirs, files in os.walk(root):
        rel = os.path.relpath(d, root).replace(os.sep, "/")
        if rel.split("/")[0] in SKIP or rel.count("/") > 1:
            dirs[:] = []
            continue
        for f in files:
            path = os.path.join(d, f)
            if not f.endswith(".json") or os.path.getsize(path) > 64 << 20:
                continue
            key = f if rel == "." else f"{rel}/{f}"
            try:
                value = json.load(open(path, encoding="utf-8"))
            except (OSError, ValueError):
                continue
            counts[key] = entry_count(value)
            if key in DATA and isinstance(value, dict):
                for k, v in value.items():
                    if entry_count(v) is not None:
                        counts[f"{key}:{k}"] = entry_count(v)
    return counts


def folder_problem(label, path):
    """Why PATH can't be compared (None when it can): a missing or empty folder reads as "nothing lost"."""
    if not os.path.isdir(path):
        return f"{label} folder not found: {path}"
    try:
        if not os.listdir(path):
            return f"{label} folder is empty: {path}"
    except OSError as error:
        return f"{label} folder can't be read: {path} ({error})"
    return None


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("old")
    ap.add_argument("new")
    ap.add_argument("--depth", type=int, default=2, help="folder levels compared (default 2: effects/<name>)")
    ap.add_argument("--all", action="store_true", help="every missing name, not the first 12 of each kind")
    args = ap.parse_args(argv)
    if args.depth < 0:
        ap.error("--depth can't be negative")
    problems = [p for p in (folder_problem("OLD", args.old), folder_problem("NEW", args.new)) if p]
    if not problems and os.path.realpath(args.old) == os.path.realpath(args.new):
        problems = [f"OLD and NEW are the same folder: {args.old}"]
    if problems:
        ap.error("; ".join(problems))
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # (names aren't all ASCII)
    old, new = tree(args.old, args.depth), tree(args.new, args.depth)
    try:
        index = json.load(open(os.path.join(args.new, "all_container_paths.json"), encoding="utf-8"))
    except (OSError, ValueError):
        index = {}
    stems = collections.defaultdict(set)
    for path, bundle in index.items():
        stems[os.path.splitext(os.path.basename(path))[0].lower()].add(bundle.rsplit("_", 1)[0])
    referenced = set()
    for name in DATA + ("ui/runtime/trophy_items.json", "ui/runtime/store_menu.json"):
        try:
            text = open(os.path.join(args.new, name), encoding="utf-8").read()
        except OSError:
            continue
        referenced |= {m.lower() for m in re.findall(r'"([^"/\\]{3,120})"', text)}
        referenced |= {os.path.splitext(m)[0].lower() for m in re.findall(r'/([^"/\\]{3,120})"', text)}
    limit = None if args.all else 12
    print(f"OLD {args.old}\nNEW {args.new}\n")
    totals = collections.Counter()
    print("== names NEW lacks, by folder (renamed / moved / not in NEW's index; NEEDED: NEW's data names it)")
    for key in sorted(old):
        if key not in new:
            continue  # (its parent lists it)
        gone = sorted(old[key][0] - new[key][0])
        if not gone:
            continue
        have = new[key][0]
        kinds = collections.defaultdict(list)
        for name in gone:
            stem = os.path.splitext(name)[0]
            low = stem.lower()
            if any(h != name and (h.endswith("_" + stem) or h.startswith(stem + "@") or h == "proj_" + stem
                                  or os.path.splitext(h)[0].endswith("__" + stem)) for h in have):
                kind = "renamed in NEW"
            elif low in stems:
                kind = "moved: in " + "/".join(sorted(stems[low]))
            else:
                kind = "not in NEW's index"
            if low in referenced:
                kind += ", NEEDED"
            kinds[kind].append(name)
        print(f"  {key}/  ({len(old[key][0])} -> {len(new[key][0])} entries)")
        for kind, names in sorted(kinds.items(), key=lambda kv: -len(kv[1])):
            totals[kind] += len(names)
            shown = names if limit is None else names[:limit]
            print(f"      {len(names):5d} {kind}: {', '.join(shown)}{' ...' if len(shown) < len(names) else ''}")
    print("\n== folders in both with under 90% of their files (old -> new)")
    for key in sorted(old):
        if key in new and new[key][1] < old[key][1] * 0.9 and old[key][1] >= 3:
            print(f"  {key:60s} {old[key][1]:7d} -> {new[key][1]:7d}")
    print("\n== JSON files / data sections with fewer entries (old -> new)")
    jo, jn = json_counts(args.old), json_counts(args.new)
    for key in sorted(jo):
        a, b = jo[key], jn.get(key)
        if a is not None and (b is None or b < a):
            print(f"  {key:60s} {a:7d} -> {b if b is not None else 'missing'}")
    print("\n== missing names by kind")
    for kind, n in totals.most_common():
        print(f"  {n:6d} {kind}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Promote a fresh (58.0) export's game data into local_extracted/game (backup of the old files first).

  python tools/rec/promote58.py <fresh local_extracted root> [--mk]

- game.json: the fresh export's game.json + `map` / `grid_offsets` from the current one (hybrid_json.py);
  the old file is kept as game/game.json.bak-<old version> once (never overwritten).
- --mk: every game/mk/<masks>.json is rebuilt from the fresh root's decoded models
  (mk_subset.build with that root, same masks), `map` / `grid_offsets` / `overlays` patched in
  from the new game.json, and the old ones moved to game/mk.bak-<old version>/ once.
Output is proprietary game data: keep it local.
"""
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
LOCAL = os.path.join(REPO, "local_extracted")
KEEP = ("map", "grid_offsets", "overlays")


def main():
    fresh = os.path.abspath(sys.argv[1])
    old_ver = json.load(open(os.path.join(LOCAL, "game_version.json")))["version"]
    game = os.path.join(LOCAL, "game")
    gj = os.path.join(game, "game.json")
    bak = gj + ".bak-" + old_ver
    new = json.load(open(os.path.join(fresh, "game", "game.json")))
    if not os.path.exists(bak):
        shutil.copyfile(gj, bak)
    cur = json.load(open(bak))
    for k in KEEP:  # the fresh export's map is only the tutorial's; the recorder-dump one is the full table
        if k in cur and (k != "overlays" or k not in new):
            new[k] = cur[k]
    json.dump(new, open(gj + ".tmp", "w"), indent=1)
    os.replace(gj + ".tmp", gj)
    print("game.json promoted, old kept as", os.path.basename(bak))
    if "--mk" not in sys.argv:
        return
    sys.path.insert(0, HERE)
    import mk_subset
    mk_subset.ROOT = fresh
    t = mk_subset.table()
    mk_dir = os.path.join(game, "mk")
    mk_bak = os.path.join(game, "mk.bak-" + old_ver)
    keys = sorted(f[:-5] for f in os.listdir(mk_dir) if f.endswith(".json"))
    if not os.path.exists(mk_bak):
        shutil.copytree(mk_dir, mk_bak)
    for key in keys:
        masks = key.replace("_", ",")
        mk_subset.build(masks, t, force=True)
        p = os.path.join(fresh, "game", "mk", key + ".json")
        d = json.load(open(p))
        # (round_sets: the knowledge build runs the working tree's build_game_data, which may know more
        # round sets than the export game.json was made with; keep one table for both.)
        for k in KEEP + ("round_sets",):
            if k in new and (k != "overlays" or k not in d):
                d[k] = new[k]
        json.dump(d, open(os.path.join(mk_dir, key + ".json"), "w"), indent=1)
        print(key, "rebuilt")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""A game.json from a fresh export plus the recorder-dump imports the export doesn't have.

  python tools/rec/hybrid_json.py <fresh game.json> <out> [<keys from local_extracted/game/game.json>]

Default imported keys: map, grid_offsets (import_paths.py / the grid dump). Everything else comes
from the fresh export (e.g. the 58.0 one in %TEMP%\\x58\\local_extracted\\game).
"""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
fresh = json.load(open(sys.argv[1]))
local = json.load(open(ROOT / "local_extracted/game/game.json"))
keys = sys.argv[3:] or ["map", "grid_offsets"]
for k in keys:
    fresh[k] = local[k]
json.dump(fresh, open(sys.argv[2], "w"), indent=1)
print("wrote", sys.argv[2], "with", keys, "from local")

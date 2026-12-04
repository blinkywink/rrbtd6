"""Print what the last `official_mods.py import` did: one line per skipped package (why), and the edit
count of each imported one.

    python tools/assets/import_report.py <mods dir> [name-part ...]

<mods dir> is the --mods folder of the import (it holds .btd6_official_import.json); the name parts
filter the packages by source path."""
import json
import os
import sys


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    with open(os.path.join(sys.argv[1], ".btd6_official_import.json"), encoding="utf-8") as f:
        rep = json.load(f)
    parts = sys.argv[2:]

    def shown(src):
        return not parts or any(p in src for p in parts)
    for s in rep["skipped"]:
        if shown(s["source"]):
            print("skipped", os.path.basename(s["source"].replace("\\", "/")), "|", "; ".join(s["why"])[:300])
    for i in rep["imported"]:
        if shown(i["source"]):
            print("imported", os.path.basename(i["source"].replace("\\", "/")), i.get("edits"))


if __name__ == "__main__":
    main()

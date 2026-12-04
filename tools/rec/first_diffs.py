#!/usr/bin/env python3
"""One line per recording: its first state / bloon / position difference rt.

  python tools/rec/first_diffs.py pending/bucc/bucc_010 pending/sky/sky_010 ...
  python tools/rec/first_diffs.py --set bucc sky      # every recording of pending/<set>

Runs `sh tools/rec/compare.sh --one` per recording (the build is cached after the first).
"""
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NEW_AFTER = time.mktime((2026, 12, 1, 0, 0, 0, 0, 0, -1))  # 58.0 recordings only


def first(rec):
    p = rec if rec.endswith(".rec") else rec + ".rec"
    out = subprocess.run(["sh", "tools/rec/compare.sh", "--one", p], cwd=ROOT,
                         capture_output=True, text=True).stdout
    if out.startswith("MATCH"):
        return "MATCH"
    rts = []
    for key in ("state", "bloon", "position", "list order"):
        m = re.search(r"first %s difference[^\n]*? at roundTime (\d+)" % key, out)
        if m:
            rts.append("%s@%s" % (key.split()[0], m.group(1)))
    st = re.search(r"first state difference[^:]*: ([^\n]{0,90})", out)
    return " ".join(rts) + ("  | " + st.group(1) if st else "")


def main():
    args = sys.argv[1:]
    recs = []
    if args and args[0] == "--set":
        for s in args[1:]:
            for f in sorted((ROOT / "research/dumps/recordings/pending" / s).glob("*.rec")):
                if f.stat().st_mtime < NEW_AFTER:
                    continue
                recs.append("pending/%s/%s" % (s, f.stem))
    else:
        recs = args
    for r in recs:
        res = first(r)
        if res != "MATCH":
            print("%-40s %s" % (r, res), flush=True)


main()

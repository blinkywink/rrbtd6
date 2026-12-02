"""Update day: the game-model types a new BTD6 version uses that our pipeline doesn't read yet.

    python tools/update/model_types.py OLD_EXTRACTED NEW_EXTRACTED

Counts every model type in decoded/records.jsonl (setup's decode of the game model) of both
versions and prints:
  - NEW types (not in OLD's model at all): new behaviours, each a feature to decompile and model
    (58.0: AddToScrapperModel, ScrapProjectileModel, HoverMovementModel ... the Bloonscrapper);
  - GONE types (only in OLD: code reading them is dead or must follow a rename);
  - types whose count changed a lot (a behaviour spreading to / leaving towers);
  - of the NEW types, which tools/assets/build_game_data.py never names (nothing reads them yet).
Reads local data only.
"""
import collections
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def counts(extracted):
    c = collections.Counter()
    with open(os.path.join(extracted, "decoded/records.jsonl"), encoding="utf-8") as f:
        for line in f:
            k = line.find('"type": "')
            if k >= 0:
                e = line.index('"', k + 9)
                c[line[k + 9:e]] += 1
    return c


def main():
    old_root, new_root = sys.argv[1:3]
    a, b = counts(old_root), counts(new_root)
    src = open(os.path.join(ROOT, "tools/assets/build_game_data.py"), encoding="utf-8").read()
    new = sorted((t for t in b if t not in a), key=lambda t: -b[t])
    gone = sorted((t for t in a if t not in b), key=lambda t: -a[t])
    print(f"model types {len(a)} -> {len(b)}; records {sum(a.values())} -> {sum(b.values())}")
    print(f"\n== NEW types ({len(new)})")
    for t in new:
        read = "read" if t in src or t.removesuffix("Model") in src else "NOT READ by build_game_data"
        print(f"  {t}: {b[t]}  [{read}]")
    print(f"\n== GONE types ({len(gone)})")
    for t in gone:
        print(f"  {t}: {a[t]}{'  (build_game_data names it)' if t in src else ''}")
    moved = sorted(((b[t] - a[t], t) for t in b if t in a and abs(b[t] - a[t]) >= max(3, a[t] // 5)),
                   key=lambda x: -abs(x[0]))
    print(f"\n== Count changed ({len(moved)})")
    for d, t in moved[:40]:
        print(f"  {t}: {a[t]} -> {b[t]}")


if __name__ == "__main__":
    main()

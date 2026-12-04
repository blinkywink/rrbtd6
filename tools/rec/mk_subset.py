"""Monkey Knowledge subsets for recordings: masks <-> item names, and their game data.

    python -I tools/rec/mk_subset.py names <masks>        the items a mask set holds
    python -I tools/rec/mk_subset.py masks <item> ...     the mask set for those items
    python -I tools/rec/mk_subset.py build <masks> ...    local_extracted/game/mk/<key>.json for each

<masks> is the recorder's "# knowledge" form: six hex masks, comma-separated, one per category
(Primary, Military, Magic, Support, Heroes, Powers); KnowledgeModel `idx` is the bit. <key> is the
masks with "_" for ",". The harness (game.rs) plays a recording whose masks aren't the full
recorded set with that file; `build` skips one that's already there unless --force.
Output is proprietary game data: keep it local.
"""
import os
import subprocess
import sys
import tempfile
import json

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
ROOT = os.path.join(REPO, "local_extracted")
sys.path.insert(0, os.path.join(REPO, "tools", "assets"))


def table():
    """(category, idx) -> item name, from the decoded KnowledgeModels."""
    from mk_mutate import Model
    m = Model(os.path.join(ROOT, "decoded"))
    return {(o["f"]["category"], o["f"]["idx"]): o["f"]["_name"] for o in m.objs.values() if o["type"] == "KnowledgeModel"}


def key(masks):
    return masks.lower().replace(",", "_")


def names(masks, t):
    vals = [int(x, 16) for x in masks.split(",")]
    return sorted(n for (c, i), n in t.items() if c < len(vals) and vals[c] >> i & 1)


def masks_of(items, t):
    vals = [0] * 6
    by_name = {n: ci for ci, n in t.items()}
    for it in items:
        c, i = by_name[it]
        vals[c] |= 1 << i
    return ",".join(f"{v:x}" for v in vals)


def build(masks, t, force=False):
    dest = os.path.join("game", "mk", key(masks) + ".json")
    if os.path.exists(os.path.join(ROOT, dest)) and not force:
        print(f"{dest} already built")
        return
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as f:
        json.dump(names(masks, t), f)
    try:
        subprocess.run([sys.executable, "-I", os.path.join(REPO, "tools", "assets", "build_mk.py"), ROOT, f.name, "--out", dest],
                       check=True)
    finally:
        os.unlink(f.name)


def main():
    cmd, args = sys.argv[1], [a for a in sys.argv[2:] if a != "--force"]
    t = table()
    if cmd == "names":
        print("\n".join(names(args[0], t)))
    elif cmd == "absent":
        # items of the owner's full set (1fffff Support) that <masks> lacks
        full = names("ffffffff,3fffffff,3fffff,1fffff,1fff,7fff", t)
        have = set(names(args[0], t))
        print("\n".join(n for n in full if n not in have))
    elif cmd == "masks":
        print(masks_of(args, t))
    elif cmd == "build":
        for m in args:
            build(m, t, "--force" in sys.argv)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()

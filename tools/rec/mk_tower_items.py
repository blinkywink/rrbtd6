"""Which Monkey Knowledge items touch one tower, and which of them a mask set lacks.

    python -I tools/rec/mk_tower_items.py <tower id substring> [<masks>]

For every TowerModel whose _name contains the substring: each ApplyModModel in its `mods` (name, the
ModModel's mutator types, target filter). With <masks> (the recorder's six hex masks): items the set
has are marked "+", items it lacks "-" (the ones a *_mksN recording must not apply). Output is derived
from local game data: keep it local.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "tools", "assets"))
sys.path.insert(0, HERE)
from mk_mutate import Model, name_of  # noqa: E402
import mk_subset  # noqa: E402


def main():
    sub = sys.argv[1]
    m = Model(os.path.join(mk_subset.ROOT, "decoded"))
    have = None
    if len(sys.argv) > 2:
        have = set(mk_subset.names(sys.argv[2], mk_subset.table()))
    mods = {name_of(o): o for o in m.objs.values() if o["type"] == "ModModel"}
    gm = next(o for o in m.objs.values() if o["type"] == "GameModel")
    for tid in m.items(gm["f"]["towers"]):
        t = m.objs.get(tid)
        if not t or sub not in name_of(t):
            continue
        print("==", name_of(t))
        for am in m.items(t["f"].get("mods")):
            a = m.objs.get(am)
            if not a or a["f"].get("mod") not in mods:
                continue
            nm = a["f"]["mod"]
            types = [m.objs[x]["type"] for x in m.items(mods[nm]["f"].get("mutatorMods")) if x in m.objs]
            mark = "?" if have is None else ("+" if nm in have else "-")
            print(f"  {mark} {nm}: {','.join(types)} target={a['f'].get('target') or ''}")


if __name__ == "__main__":
    main()

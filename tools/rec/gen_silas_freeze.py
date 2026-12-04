"""Silas L5+ freeze x1.5 scenarios (P-SILASFREEZEDUR, current-notes.md): Silas next to freeze towers.

    python tools/rec/gen_silas_freeze.py     # writes tools/mod/scenarios/silasfreeze_*.json

The L4 + IceMonkey-200 case is the control (no Silas freeze buff yet).
"""
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
CASES = [(5, "IceMonkey-000"), (5, "IceMonkey-200"), (5, "IceMonkey-030"), (5, "IceMonkey-050"),
         (5, "IceMonkey-205"), (4, "IceMonkey-200"), (5, "GlueGunner-203"), (5, "MonkeyVillage-020"),
         # filter owners per tools/rec/silas_freeze_towers.py: Druid 4xx/5xx, Mermonkey 02x+,
         # Skywarden 004 (FreezeModel + Chilled); Skywarden-003 is Chilled-only = filter passes,
         # Mutate finds no FreezeModel (no-op control)
         (5, "Druid-400"), (5, "Mermonkey-020"), (5, "Mermonkey-040"), (5, "Skywarden-004"),
         (5, "Skywarden-003")]

for lv, tw in CASES:
    n = "silasfreeze_l%d_%s_r40" % (lv, tw.lower().replace("-", ""))
    d = {"name": n, "map": "Tutorial", "difficulty": "Hard", "mode": "Clicks", "round": 40,
         "frames": 3600, "seed": 699336078, "quit": True, "cash": 10000000, "ability": 400,
         "towers": [{"id": "Silas", "x": -112.815414, "y": -30.9, "level": lv},
                    {"id": tw, "x": -96.815414, "y": -46.9}]}
    with open(os.path.join(SCEN, n + ".json"), "w") as f:
        json.dump(d, f)
    print(n)

"""Knowledge items whose effect isn't in the tower data (make_mkt_scenarios.py found no data change:
the game applies them in code), on vs off on every tower of their category at its three tier 5s,
round 63 (and the camo round 33 for Wingmonkey). Writes tools/mod/scenarios/mkt/<category>/."""
import json, os
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenarios")
OUT = os.path.join(D, "mkt")
ITEMS = {"military": ["EliteMilitaryTraining", "Wingmonkey"], "magic": ["DeadlyTranquility", "ThereCanBeOnlyOne", "TheOceansChosen"]}
TOWERS = {"military": [("SniperMonkey", "sniper"), ("MonkeySub", "sub"), ("MonkeyBuccaneer", "bucc"), ("MonkeyAce", "ace"),
                       ("HeliPilot", "heli"), ("MortarMonkey", "mortar"), ("DartlingGunner", "dartling"), ("Bloonscrapper", "scrapper")],
          "magic": [("WizardMonkey", "wizard"), ("SuperMonkey", "super"), ("NinjaMonkey", "ninja"), ("Alchemist", "alch"),
                    ("Druid", "druid"), ("Mermonkey", "mermonkey"), ("Skywarden", "sky")]}
n = 0
for cat, items in ITEMS.items():
    for tid, pre in TOWERS[cat]:
        home = json.load(open(os.path.join(D, f"{pre}_000.json")))
        t0 = home["towers"][0]
        for tk in ("500", "050", "005"):
            for item in items:
                for rnd in ([63, 33] if item == "Wingmonkey" else [63]):
                    sfx = "" if rnd == 63 else f"_r{rnd}"
                    base = dict(map=home["map"], round=rnd, frames=3600, ability_auto=True, seed=777125, quit=True,
                                difficulty="Hard", mode="Clicks", cash=10000000, spec_index=True,
                                towers=[dict(id=f"{tid}-{tk}", x=t0["x"], y=t0["y"])])
                    on = dict(base, name=f"{pre}_{tk}_mk{item}{sfx}_on", mk_nodes=[item])
                    off = dict(base, name=f"{pre}_{tk}_mk_off{sfx}")
                    for s in (on, off):
                        p = os.path.join(OUT, cat, s["name"] + ".json")
                        if not os.path.exists(p):
                            json.dump(s, open(p, "w")); n += 1
print(n)

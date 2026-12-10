"""One full game on every map in every mode: a strong defense (allowed in that mode) placed at the
map's spot (make_full_scenarios.py's) at the start, played from the mode's first round to its
win, ending on victory or the first loss (end_on_defeat). Physics, pathing, spawns and every mode's
rules over whole games. Writes tools/mod/scenarios/fullgame/<mode>/<map>.json; record with
tools/mod/record_full.sh fullgame/<mode> (one at a time: they are big)."""
import json, os, glob
HERE = os.path.dirname(os.path.abspath(__file__))
D = os.path.join(HERE, "scenarios")
OUT = os.path.join(D, "fullgame")

# Tower categories the restricted modes allow; each defense pops camo and lead.
PRIMARY = ["TackShooter-502", "DartMonkey-025", "BombShooter-502", "BoomerangMonkey-502"]   # Tack hits camo
MILITARY = ["SniperMonkey-205", "DartlingGunner-502", "MortarMonkey-052", "MonkeyAce-205"]  # Sniper 2xx: camo
MAGIC = ["SuperMonkey-502", "NinjaMonkey-502", "WizardMonkey-502", "Druid-205"]           # Super xx2: camo
ALL = ["MonkeyVillage-030", "SuperMonkey-502", "TackShooter-502", "SniperMonkey-205", "MortarMonkey-052",
       "NinjaMonkey-502", "DartlingGunner-502"]
# (folder, difficulty, mode, first round, defense); the last round is LAST's (the recorder stops when
# the round after it starts: the victory screen pauses the game without ending the recording).
MODES = [
    ("chimps", "Hard", "Clicks", 6, ALL), ("hard", "Hard", "Standard", 3, ALL), ("impoppable", "Hard", "Impoppable", 6, ALL),
    ("medium", "Medium", "Standard", 1, ALL), ("easy", "Easy", "Standard", 1, ALL),
    ("abr", "Hard", "AlternateBloonsRounds", 3, ALL), ("doublehp", "Hard", "DoubleMoabHealth", 3, ALL),
    ("halfcash", "Hard", "HalfCash", 3, ALL), ("magic", "Hard", "MagicOnly", 3, MAGIC),
    ("reverse", "Medium", "Reverse", 1, ALL), ("apopalypse", "Medium", "Apopalypse", 1, ALL),
    ("military", "Medium", "MilitaryOnly", 1, MILITARY), ("deflation", "Easy", "Deflation", 31, ALL),
    ("primary", "Easy", "PrimaryOnly", 1, PRIMARY),
]
LAST = {"easy": 40, "primary": 40, "medium": 60, "military": 60, "reverse": 60, "apopalypse": 60, "deflation": 60,
        "hard": 80, "magic": 80, "abr": 80, "doublehp": 80, "halfcash": 80, "impoppable": 100, "chimps": 100}
n = 0
for f in sorted(glob.glob(os.path.join(D, "full140", "*.json"))):
    s = json.load(open(f)); t = s["towers"][0]; m = s["map"]
    for folder, diff, mode, first, defense in MODES:
        d = os.path.join(OUT, folder); os.makedirs(d, exist_ok=True)
        sc = dict(name=f"fg_{folder}_{m.lower()}", map=m, difficulty=diff, mode=mode, round=first, frames=1200000,
                  seed=777126, quit=True, cash=10000000, ability_auto=True, end_on_defeat=True, until_round=LAST[folder],
                  towers=[dict(id=tid, x=t["x"], y=t["y"]) for tid in defense])
        json.dump(sc, open(os.path.join(d, sc["name"] + ".json"), "w")); n += 1
print(n)

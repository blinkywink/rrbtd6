"""Wide coverage toward ~20k recordings (after the tier, type, gap and full-game sets). Writes
tools/mod/scenarios/more/<family>/*.json; record with TYPES_DIR=more tools/mod/record_types.sh.
Names hold the towers' scenario prefixes (dart, tack, ..., adora, ...) as "_" tokens so the site
counts each recording for every tower / hero in it.

  mk      Monkey Knowledge combinations: each tower's 5xx/05x/005/4xx/04x/004 with only its own
          category's knowledge, and with three fixed random halves of all knowledge; each hero at
          level 20 with only hero knowledge and with the random halves. Round 63.
  modes   every tier 5 (each path) in Alternate Bloons Rounds, Double HP MOABs, Impoppable,
          Half Cash and Reverse, round 63 (ABR / Reverse change what comes and from where).
  combo   seeded random games: 2-4 towers (one path to 0-5, another to 0-2) and maybe a hero
          (random level) on spots the scenarios already use on that map, a random round (1-100),
          random mode, sometimes mid-round upgrades, sells or Monkey Knowledge.
  tower   top-up so every tower has >= 120 recordings of its own: its tiers at rounds 13, 37, 52,
          76, 81 and 98 on other maps.
  hero    top-up so every hero has >= 40: levels 1, 3, 5, 7, 10, 13, 16, 20 at rounds 30, 63 and 95.
"""
import json, os, glob, random, re, sys
from collections import Counter, defaultdict
HERE = os.path.dirname(os.path.abspath(__file__))
D = os.path.join(HERE, "scenarios")
OUT = os.path.join(D, "more")
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(REPO, "tools", "rec"))
G = json.load(open(os.path.join(REPO, "local_extracted", "game", "game.json"), encoding="utf-8"))
rng = random.Random(20261210)
n = Counter()


def put(fam, s):
    s.setdefault("seed", 777127); s.setdefault("quit", True); s.setdefault("difficulty", "Hard")
    s.setdefault("mode", "Clicks"); s.setdefault("cash", 10000000); s.setdefault("spec_index", True)
    s.setdefault("ability_auto", True); s.setdefault("frames", 3600)
    d = os.path.join(OUT, fam); os.makedirs(d, exist_ok=True)
    json.dump(s, open(os.path.join(d, s["name"] + ".json"), "w")); n[fam] += 1


# Tower id -> scenario prefix and its home spot; every (map -> spots) any scenario uses.
PRE = {"DartMonkey": "dart", "BoomerangMonkey": "boomerang", "BombShooter": "bomb", "TackShooter": "tack", "IceMonkey": "ice",
       "GlueGunner": "glue", "Desperado": "desperado", "SniperMonkey": "sniper", "MonkeySub": "sub", "MonkeyBuccaneer": "bucc",
       "MonkeyAce": "ace", "HeliPilot": "heli", "MortarMonkey": "mortar", "DartlingGunner": "dartling", "WizardMonkey": "wizard",
       "SuperMonkey": "super", "NinjaMonkey": "ninja", "Alchemist": "alch", "Druid": "druid", "Mermonkey": "mermonkey",
       "BananaFarm": "farm", "SpikeFactory": "spike", "MonkeyVillage": "village", "EngineerMonkey": "engineer",
       "BeastHandler": "beast", "Skywarden": "sky", "Bloonscrapper": "scrapper"}
CAT = {0: ["DartMonkey", "BoomerangMonkey", "BombShooter", "TackShooter", "IceMonkey", "GlueGunner", "Desperado"],
       1: ["SniperMonkey", "MonkeySub", "MonkeyBuccaneer", "MonkeyAce", "HeliPilot", "MortarMonkey", "DartlingGunner"],
       2: ["WizardMonkey", "SuperMonkey", "NinjaMonkey", "Alchemist", "Druid", "Mermonkey"],
       3: ["BananaFarm", "SpikeFactory", "MonkeyVillage", "EngineerMonkey", "BeastHandler"]}
WATER = {"MonkeySub", "MonkeyBuccaneer", "Mermonkey"}
home, spots = {}, defaultdict(set)
for f in glob.glob(os.path.join(D, "*.json")) + glob.glob(os.path.join(D, "*", "*.json")):
    try:
        s = json.load(open(f))
    except Exception:
        continue
    for t in s.get("towers", []):
        if "x" not in t or "id" not in t:
            continue
        b = t["id"].split("-")[0]
        spots[(s.get("map", "Tutorial"), b in WATER)].add((round(t["x"], 3), round(t["y"], 3)))
        nm = os.path.basename(f)
        if b in PRE and re.match(rf"^{PRE[b]}_[0-5]{{3}}\.json$", nm) and (b not in home or s.get("map") == "Tutorial"):
            home[b] = (s["map"], t["x"], t["y"])
heroes = {}
for f in sorted(glob.glob(os.path.join(D, "types", "t42", "*_l20_t42.json"))):
    s = json.load(open(f)); heroes[os.path.basename(f).split("_l20")[0]] = s

# ---- mk
import mk_subset
table = mk_subset.table()
full = [0] * 6
for (c, i) in table:
    full[c] |= 1 << i
def masks(vals):
    return ",".join(f"{v:x}" for v in vals)
only = {c: masks([full[k] if k == c else 0 for k in range(6)]) for c in range(5)}
halves = []
for k in range(3):
    vals = [sum(1 << i for (c, i) in table if c == cat and rng.random() < 0.5) for cat in range(6)]
    halves.append(masks(vals))
TIERS6 = ["500", "050", "005", "400", "040", "004"]
for b, pre in PRE.items():
    if b not in home:
        continue
    mp, x, y = home[b]
    cat = next((c for c, l in CAT.items() if b in l), None)
    for tk in TIERS6:
        tw = [dict(id=f"{b}-{tk}", x=x, y=y)]
        if cat is not None:
            put("mk", dict(name=f"{pre}_{tk}_mkown", map=mp, round=63, mk=True, mk_masks=only[cat], towers=tw))
        for k, m in enumerate(halves):
            put("mk", dict(name=f"{pre}_{tk}_mkhalf{k}", map=mp, round=63, mk=True, mk_masks=m, towers=tw))
for h, s in heroes.items():
    base = {k: v for k, v in s.items() if k not in ("name", "round", "frames")}
    put("mk", dict(base, name=f"{h}_l20_mkhero", round=63, mk=True, mk_masks=only[4]))
    for k, m in enumerate(halves):
        put("mk", dict(base, name=f"{h}_l20_mkhalf{k}", round=63, mk=True, mk_masks=m))

# ---- modes
MODES = [("abr", "Hard", "AlternateBloonsRounds"), ("doublehp", "Hard", "DoubleMoabHealth"), ("impop", "Hard", "Impoppable"),
         ("halfcash", "Hard", "HalfCash"), ("reverse", "Hard", "Reverse")]
for b, pre in PRE.items():
    if b not in home:
        continue
    mp, x, y = home[b]
    for tk in ("500", "050", "005"):
        for short, diff, mode in MODES:
            put("modes", dict(name=f"{pre}_{tk}_{short}", map=mp, difficulty=diff, mode=mode, round=63,
                              towers=[dict(id=f"{b}-{tk}", x=x, y=y)]))

# ---- combo
def tier():
    t = [0, 0, 0]
    a, c = rng.sample(range(3), 2)
    t[a] = rng.choice([1, 2, 3, 3, 4, 4, 5, 5])
    t[c] = rng.choice([0, 0, 1, 2])
    return "".join(map(str, t))
maps_ok = [k for k, v in spots.items() if not k[1] and len(v) >= 3]
MODEPICK = [("Hard", "Clicks")] * 6 + [("Hard", "Standard"), ("Medium", "Standard"), ("Hard", "AlternateBloonsRounds"),
            ("Hard", "Reverse"), ("Hard", "DoubleMoabHealth"), ("Hard", "Impoppable")]
for k in range(4000):
    key = rng.choice(maps_ok) if rng.random() < 0.6 else ("Tutorial", False)
    mp = key[0]
    pool = sorted(spots[(mp, False)])
    wpool = sorted(spots.get((mp, True), set()))
    m = rng.choice([2, 2, 3, 3, 4])
    picks = rng.sample(pool, min(m, len(pool)))
    towers, toks = [], []
    for (x, y) in picks:
        b = rng.choice([t for t in PRE if t not in WATER])
        towers.append(dict(id=f"{b}-{tier()}", x=x, y=y, checked=True)); toks.append(PRE[b])
    if wpool and rng.random() < 0.5:
        b = rng.choice(sorted(WATER)); x, y = rng.choice(wpool)
        towers.append(dict(id=f"{b}-{tier()}", x=x, y=y, checked=True)); toks.append(PRE[b])
    if heroes and rng.random() < 0.45 and len(pool) > m:
        h = rng.choice(sorted(heroes)); ht = dict(heroes[h]["towers"][0])
        x, y = rng.choice([p for p in pool if p not in picks])
        ht.update(x=x, y=y, level=rng.randint(1, 20), checked=True); towers.append(ht); toks.append(h)
    diff, mode = rng.choice(MODEPICK)
    rnd = rng.choice([rng.randint(1, 40), rng.randint(30, 80), rng.randint(60, 100)])
    s = dict(name=f"cmb{k:04d}_" + "_".join(toks), map=mp, difficulty=diff, mode=mode, round=rnd, towers=towers)
    r = rng.random()
    if r < 0.15:
        i = rng.randrange(len(towers))
        if "level" not in towers[i]:
            towers[i]["upgrades"] = [dict(frame=rng.randint(200, 2400), path=rng.randrange(3))]
    elif r < 0.25:
        towers[rng.randrange(len(towers))]["sell_frame"] = rng.randint(300, 2400)
    elif r < 0.35:
        s.update(mk=True, mk_masks=rng.choice(halves))
    put(f"combo{k // 500}", s)  # 500 a set (the PC holds a set uncompressed until it is sent)

# ---- top-ups (count what exists plus everything generated so far, by name token)
def tokens(nm):
    return set(re.split(r"[_.]", nm.lower()))
alias = {pre: b for b, pre in PRE.items()}
alias.update(bananafarm="BananaFarm", monkeyvillage="MonkeyVillage", alchemist="Alchemist", boomer="BoomerangMonkey")
have = Counter()
for f in glob.glob(os.path.join(D, "**", "*.json"), recursive=True):
    tk = tokens(os.path.basename(f)[:-5])
    for a, b in alias.items():
        if a in tk:
            have[b] += 1
    for h in heroes:
        if h in tk:
            have[h] += 1
EXTRA_MAPS = sorted({k[0] for k in maps_ok if k[0] != "Tutorial"})
for b, pre in PRE.items():
    if b not in home:
        continue
    need = 120 - have[b]
    k = 0
    while need > 0 and k < 400:
        mp = EXTRA_MAPS[k % len(EXTRA_MAPS)] if b not in WATER else home[b][0]
        pool = sorted(spots[(mp, b in WATER)]) or [home[b][1:]]
        x, y = pool[k % len(pool)]
        tk = ["500", "050", "005", "302", "320", "230", "032", "203", "023", "400", "040", "004", "200", "020", "002"][k % 15]
        rnd = [13, 37, 52, 76, 81, 98][k % 6]
        put("tower", dict(name=f"{pre}_{tk}_r{rnd}_{mp.lower()}", map=mp, round=rnd, towers=[dict(id=f"{b}-{tk}", x=x, y=y, checked=True)]))
        need -= 1; k += 1
for h, s in heroes.items():
    need = 40 - have[h]
    k = 0
    while need > 0 and k < 100:
        lv = [1, 3, 5, 7, 10, 13, 16, 20][k % 8]; rnd = [30, 63, 95][(k // 8) % 3]
        base = {kk: v for kk, v in s.items() if kk not in ("name", "round", "frames")}
        t = dict(s["towers"][0], level=lv)
        put("hero", dict(base, name=f"{h}_lv{lv}_r{rnd}", round=rnd, towers=[t]))
        need -= 1; k += 1
print(dict(n), sum(n.values()))
print("lowest:", sorted(((have[b], b) for b in PRE))[:4], sorted(((have[h], h) for h in heroes))[:4])
print("mk keys:", sorted(set(only.values()) | set(halves)))

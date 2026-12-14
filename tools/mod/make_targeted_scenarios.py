"""Tower-targeted abilities: Support Chinook's Redeploy (Heli 0-4-0 / 0-5-0) and Overclock /
Ultraboost (Engineer 0-4-0 / 0-5-0), plus Take Aim (Desperado), Blood Sacrifice (Adora) and
Darkshift (Super Monkey, a point). Writes tools/mod/scenarios/chinook/*.json and
tools/mod/scenarios/overclock/*.json (record with TYPES_DIR=chinook / overclock).

Every use goes through AbilitySpec target / point with `ui`: the game UI's own checks first (the
ability's CIData validTowerIds; for Redeploy also the drop's placement check), so a spot or tower
the UI refuses sends nothing ("# tabilityat_refused"); "# tabilityat_ui" lists, at every use, the
towers the UI offers (which towers can and can't be picked up / boosted). The `_raw` variants send
the input without the UI checks (ui false): what the simulation itself does with it.

Map Blons (Hard, Standard, round 40, cash 10M): open land, one pond (game x 76..135, y 52..102;
map.json y is the game's negated), a short track in the lower left (game y < -55, x < -90).
"""
import json, os, math

HERE = os.path.dirname(os.path.abspath(__file__))
D = os.path.join(HERE, "scenarios")
REPO = os.path.dirname(os.path.dirname(HERE))
# (A worktree has no local_extracted: the checkout above it.)
while not os.path.isdir(os.path.join(REPO, "local_extracted")) and os.path.dirname(REPO) != REPO:
    REPO = os.path.dirname(REPO)
G = json.load(open(os.path.join(REPO, "local_extracted", "game", "game.json"), encoding="utf-8"))
MAPJ = json.load(open(os.path.join(REPO, "local_extracted", "maps", "blons", "map.json"), encoding="utf-8"))
SEED = 812345
n = {}

POND = [(p[0], -p[1]) for a in MAPJ["areas"] if a["type"] == 1 for p in a["points"]]


def inside(x, y, poly):
    c = False
    for i in range(len(poly)):
        x1, y1 = poly[i]; x2, y2 = poly[i - 1]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


def edge(x, y, poly):
    m = 1e9
    for i in range(len(poly)):
        x1, y1 = poly[i]; x2, y2 = poly[i - 1]; dx, dy = x2 - x1, y2 - y1
        t = max(0, min(1, ((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)))
        m = min(m, math.hypot(x - x1 - t * dx, y - y1 - t * dy))
    return m


# Spots (game coordinates).
HELI = (0.0, 0.0)          # the Chinook / the Engineer
L1 = (-40.0, 20.0)         # the land target
L2 = (40.0, -40.0)         # a land drop
L3 = (-60.0, 60.0)         # more land (paragon parts, neighbours)
L4 = (-20.0, 60.0)
NEAR_TRACK = (-80.0, -45.0)  # land in range of the track (mid-attack picks)
W1 = (95.0, 70.0)          # the water target
W2 = (118.0, 85.0)         # a water drop
W3 = (105.0, 90.0)
TRACK = (-115.0, -63.0)    # on the track
OFF = (0.0, 200.0)         # off the map
for p in (W1, W2, W3):
    assert inside(*p, POND) and edge(*p, POND) >= 9, p
for p in (HELI, L1, L2, L3, L4, NEAR_TRACK):
    assert not inside(*p, POND) and edge(*p, POND) > 20, p

TT = G["tower_tiers"]
TOWERS = G["towers"]
PRE = {"DartMonkey": "dart", "TackShooter": "tack", "BombShooter": "bomb", "SniperMonkey": "sniper",
       "BoomerangMonkey": "boomerang", "IceMonkey": "ice", "GlueGunner": "glue", "NinjaMonkey": "ninja",
       "WizardMonkey": "wizard", "SuperMonkey": "super", "SpikeFactory": "spike", "BananaFarm": "farm",
       "MonkeyVillage": "village", "Druid": "druid", "Alchemist": "alch", "Desperado": "desperado",
       "MortarMonkey": "mortar", "DartlingGunner": "dartling", "EngineerMonkey": "engineer",
       "HeliPilot": "heli", "MonkeyAce": "ace", "BeastHandler": "beast", "Skywarden": "sky",
       "MonkeySub": "sub", "MonkeyBuccaneer": "bucc", "Mermonkey": "mermonkey", "Bloonscrapper": "scrapper"}
BASES = [b for b in TOWERS if b in TT and not TT[b].get("hero")]
HEROES = [b for b in TOWERS if b in TT and TT[b].get("hero")]
PARAGONS = [b for b in BASES if TT[b].get("paragon")]
missing = [b for b in BASES if b not in PRE]
assert not missing, missing
WATER_ONLY = {b for b in TOWERS if TOWERS[b]["areas"] == [1]}
BOTH = {b for b in TOWERS if 1 in TOWERS[b]["areas"] and 2 in TOWERS[b]["areas"]}
# Tower-placed things and moving towers: tiers whose sub-towers / placed objects / flight matter.
SUBS = [("EngineerMonkey-200", "sentries"), ("EngineerMonkey-400", "sentry_champ"), ("SpikeFactory-200", "spikes"),
        ("SpikeFactory-040", "spike_mines"), ("BananaFarm-200", "bananas"), ("BananaFarm-040", "central"),
        ("BeastHandler-030", "pet"), ("BeastHandler-300", "pet_bird"), ("WizardMonkey-040", "phoenix"),
        ("Druid-030", "druid_vines"), ("MonkeyAce-200", "ace_flying"), ("HeliPilot-200", "heli_flying"),
        ("MonkeyVillage-030", "village_mib"), ("Alchemist-004", "alch_bloon"), ("Skywarden-200", "sky_200"),
        ("MortarMonkey-200", "mortar_point"), ("DartlingGunner-200", "dartling_aim"), ("SniperMonkey-030", "sniper_crate"),
        ("SuperMonkey-200", "super_200"), ("NinjaMonkey-040", "ninja_sticky")]
HERO_SPOT = {h: (W1 if TOWERS[h]["areas"] == [1] else L1) for h in HEROES}


def put(fam, s):
    s.setdefault("seed", SEED)
    s.setdefault("quit", True)
    s.setdefault("map", "Blons")
    s.setdefault("difficulty", "Hard")
    s.setdefault("mode", "Standard")
    s.setdefault("round", 40)
    s.setdefault("cash", 10000000)
    s.setdefault("spec_index", True)
    d = os.path.join(D, fam); os.makedirs(d, exist_ok=True)
    path = os.path.join(d, s["name"] + ".json")
    assert s["name"] not in done, s["name"]
    done.add(s["name"])
    json.dump(s, open(path, "w")); n[fam] = n.get(fam, 0) + 1


done = set()
import shutil
for fam in ("chinook", "overclock"):
    shutil.rmtree(os.path.join(D, fam), ignore_errors=True)


def tw(tid, p, **k):
    return dict(id=tid, x=p[0], y=p[1], **k)


def hero(h, p, level, **k):
    return dict(id=h, x=p[0], y=p[1], level=level, **k)


def spot_of(tid):
    return W1 if tid.split("-")[0] in WATER_ONLY else L1


def drop_of(tid):
    return W2 if tid.split("-")[0] in WATER_ONLY else L2


def paragon_parts(b, at):
    """Three tier 5s (the first is upgraded to the paragon at frame 60); spec 0 becomes the paragon."""
    water = b in WATER_ONLY
    ps = [W1, W2, W3] if water else [at, L3, L4]
    return [tw(f"{b}-500", ps[0], upgrades=[dict(frame=60, path=3)]), tw(f"{b}-050", ps[1]), tw(f"{b}-005", ps[2])]


# ---------------------------------------------------------------- chinook
CH = "chinook"
RD = "Redeploy"


def chinook(name, targets, uses, chinook_tier="040", frames=2400, heli_extra=None, **k):
    """targets: the other spec towers (spec 1..); uses: AbilitySpecs for the Chinook (spec 0)."""
    h = tw(f"HeliPilot-{chinook_tier}", HELI, abilities=uses)
    if heli_extra:
        h.update(heli_extra)
    put(CH, dict(name=name, frames=frames, towers=[h] + targets, **k))


def redeploy(frame, target, point, ui=True):
    return dict(frame=frame, name=RD, target=target, point=list(point), ui=ui)


# Every tower type at tier 000 picked up at frame 600 and dropped on its own kind of ground.
for b in BASES:
    tid = f"{b}-000" if b != "BeastHandler" else "BeastHandler-000"
    chinook(f"ch_{PRE[b]}_000", [tw(tid, spot_of(tid))], [redeploy(600, 1, drop_of(tid))])
# Every tower type at a tier 5 (the 5xx), as some T5s are banned (IsBanned).
for b in BASES:
    tid = f"{b}-500"
    chinook(f"ch_{PRE[b]}_500", [tw(tid, spot_of(tid))], [redeploy(600, 1, drop_of(tid))])
# Towers that leave things behind / sub-towers / moving towers.
for tid, tag in SUBS:
    p = NEAR_TRACK if tid.split("-")[0] in ("SpikeFactory", "BananaFarm") else spot_of(tid)
    chinook(f"ch_sub_{tag}", [tw(tid, p)], [redeploy(900, 1, L2)], frames=2700)
# A sub-tower itself as the target: the census lists whether sentries etc. are offered; here the
# Engineer's sentry is spec-less, so the Chinook picks the Engineer, and the sentries stay or go.
# Heroes (level 1 and 20).
for h in HEROES:
    for lv in (1, 20):
        p = HERO_SPOT[h]
        chinook(f"ch_hero_{h.lower()}_l{lv:02d}", [hero(h, p, lv)], [redeploy(600, 1, W2 if p == W1 else L2)])
# Paragons.
for b in PARAGONS:
    parts = paragon_parts(b, L1)
    chinook(f"ch_paragon_{PRE[b]}", parts, [redeploy(600, 1, W2 if b in WATER_ONLY else L2)], frames=2400)
# Ground: every kind of drop for a land tower, a water-only tower and the both-ground towers,
# with the UI checks and raw (sent anyway).
GROUND = {"land": L2, "water": W2, "track": TRACK, "offmap": OFF, "ontower": L3, "same": None}
for tid in ("DartMonkey-000", "MonkeySub-000", "Mermonkey-000", "IceMonkey-005", "MonkeyAce-000"):
    b = tid.split("-")[0]
    for g, pt in GROUND.items():
        for ui in ((True,) if g in ("land", "same") else (True, False)):
            p0 = spot_of(tid)
            others = [tw("DartMonkey-000", L3)]  # for "ontower"
            pt2 = p0 if g == "same" else pt
            chinook(f"ch_ground_{PRE[b]}_{tid.split('-')[1]}_{g}{'' if ui else '_raw'}",
                    [tw(tid, p0)] + others, [redeploy(600, 1, pt2, ui)])
for h in ("PatFusty", "AdmiralBrickell", "Silas"):
    for g in ("land", "water", "track"):
        p0 = HERO_SPOT[h]
        chinook(f"ch_ground_hero_{h.lower()}_{g}", [hero(h, p0, 10)], [redeploy(600, 1, GROUND[g])])
# Timing: mid-attack, during the target's ability, the target / the Chinook moving or changed
# while carried, two Chinooks, the Chinook picking itself / another Chinook.
NT = NEAR_TRACK
chinook("ch_t_midattack", [tw("DartMonkey-000", NT)], [redeploy(900, 1, L2)], frames=2700)
chinook("ch_t_midattack_bomb", [tw("BombShooter-200", NT)], [redeploy(905, 1, L2)], frames=2700)
chinook("ch_t_ability_boomerang", [tw("BoomerangMonkey-040", NT, abilities=[dict(frame=850, index=0, force=True)])],
        [redeploy(860, 1, L2)], frames=2700)
chinook("ch_t_ability_super", [tw("SuperMonkey-040", NT, abilities=[dict(frame=850, index=0, force=True)])],
        [redeploy(860, 1, L2)], frames=2700)
chinook("ch_t_ability_ace", [tw("MonkeyAce-040", NT, abilities=[dict(frame=850, index=0, force=True)])],
        [redeploy(860, 1, L2)], frames=2700)
chinook("ch_t_ability_engineer_oc", [tw("DartMonkey-000", NT), tw("EngineerMonkey-040", L4, abilities=[dict(frame=850, index=0, target=1, point=[], ui=True)])],
        [redeploy(860, 1, L2)], frames=2700)
chinook("ch_t_sold_midflight", [tw("DartMonkey-000", L1, sell_frame=640)], [redeploy(600, 1, L2)])
chinook("ch_t_upgraded_midflight", [tw("DartMonkey-000", L1, upgrades=[dict(frame=640, path=0)])], [redeploy(600, 1, L2)])
chinook("ch_t_chinook_sold_midflight", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], heli_extra=dict(sell_frame=640))
chinook("ch_t_chinook_upgraded_midflight", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)],
        heli_extra=dict(upgrades=[dict(frame=640, path=1)]))
chinook("ch_t_chinook_pursuit", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], chinook_tier="240",
        heli_extra=dict(target="Pursuit"))
chinook("ch_t_far", [tw("DartMonkey-000", (-150.0, 100.0))], [redeploy(600, 1, (150.0, -100.0))])
chinook("ch_t_self", [tw("DartMonkey-000", L1)], [redeploy(600, 0, L2)])
chinook("ch_t_other_chinook", [tw("HeliPilot-040", L1)], [redeploy(600, 1, L2)])
chinook("ch_t_two_chinooks", [tw("DartMonkey-000", L1), tw("HeliPilot-040", L4, abilities=[redeploy(602, 1, L3)])],
        [redeploy(600, 1, L2)])
chinook("ch_t_twice", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2), redeploy(3400, 1, L1)], frames=4500)
chinook("ch_t_on_cooldown", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2), redeploy(1400, 1, L1)], frames=2700)
chinook("ch_t_round_start", [tw("DartMonkey-000", L1)], [dict(round=41, name=RD, target=1, point=list(L2), ui=True)],
        frames=4000)
chinook("ch_t_050", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], chinook_tier="050")
chinook("ch_t_050_sub", [tw("MonkeySub-000", W1)], [redeploy(600, 1, W2)], chinook_tier="050")
chinook("ch_t_140", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], chinook_tier="140")
chinook("ch_t_042", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], chinook_tier="042")
# With the knowledge (ChargedChinooks) and without, the same picks; reuse on its cooldown.
for mk in (False, True):
    sfx = "_mk" if mk else "_nomk"
    kw = dict(mk_nodes=["ChargedChinooks"]) if mk else {}
    chinook(f"ch_k_dart{sfx}", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2)], **kw)
    chinook(f"ch_k_sub{sfx}", [tw("MonkeySub-000", W1)], [redeploy(600, 1, W2)], **kw)
    chinook(f"ch_k_reuse{sfx}", [tw("DartMonkey-000", L1)],
            [redeploy(600, 1, L2), redeploy(2200, 1, L1), redeploy(3000, 1, L2), redeploy(3800, 1, L1)], frames=5000, **kw)
    chinook(f"ch_k_050{sfx}", [tw("DartMonkey-000", L1)], [redeploy(600, 1, L2), redeploy(2200, 1, L1)],
            chinook_tier="050", frames=3600, **kw)
# Census: one of every tower type (land on land, water in the pond), the heroes' first, a
# paragon's parts and the sub-tower tiers; the Chinook's use lists every tower the UI offers.
cs = []
for i, b in enumerate(BASES):
    if b in WATER_ONLY:
        continue
    cs.append(tw(f"{b}-000", (-150.0 + (i % 9) * 30.0, -10.0 + (i // 9) * 30.0)))
for i, (tid, _) in enumerate(SUBS):
    cs.append(tw(tid, (-150.0 + (i % 10) * 30.0, -45.0 - (i // 10) * 25.0)))
cs += [tw("MonkeySub-000", W1), tw("MonkeyBuccaneer-000", W2), tw("Mermonkey-000", W3)]
chinook("ch_census", cs, [redeploy(600, 1, L2)])
chinook("ch_census_mk", cs, [redeploy(600, 1, L2)], mk_nodes=["ChargedChinooks"])
chinook("ch_census_heroes", [hero(h, (-150.0 + (i % 9) * 35.0, 100.0 - (i // 9) * 25.0) if TOWERS[h]["areas"] != [1] else W1, 10)
                             for i, h in enumerate(HEROES)], [redeploy(600, 1, L2)])
chinook("ch_census_paragon", paragon_parts("DartMonkey", L1) + [tw("DartMonkey-000", (60.0, 0.0))], [redeploy(600, 1, L2)])

# ---------------------------------------------------------------- overclock
OC = "overclock"


def engineer(name, targets, uses, tier="040", frames=4200, **k):
    put(OC, dict(name=name, frames=frames, towers=[tw(f"EngineerMonkey-{tier}", HELI, abilities=uses)] + targets, **k))


def boost(frame, target, ui=True):
    return dict(frame=frame, index=0, target=target, ui=ui)


for b in BASES:
    for tier in ("000", "500"):
        tid = f"{b}-{tier}"
        engineer(f"oc_{PRE[b]}_{tier}", [tw(tid, spot_of(tid))], [boost(300, 1)])
    engineer(f"ub_{PRE[b]}_000", [tw(f"{b}-000", spot_of(b))], [boost(300, 1)], tier="050")
    engineer(f"ub_{PRE[b]}_005", [tw(f"{b}-005", spot_of(b))], [boost(300, 1)], tier="050")
for tid, tag in SUBS:
    engineer(f"oc_sub_{tag}", [tw(tid, NEAR_TRACK if tid.startswith(("Spike", "Banana")) else spot_of(tid))], [boost(300, 1)])
for h in HEROES:
    engineer(f"oc_hero_{h.lower()}", [hero(h, HERO_SPOT[h], 10)], [boost(300, 1)])
    engineer(f"ub_hero_{h.lower()}", [hero(h, HERO_SPOT[h], 10)], [boost(300, 1)], tier="050")
for b in PARAGONS:
    engineer(f"oc_paragon_{PRE[b]}", paragon_parts(b, L1), [boost(300, 1)])
    engineer(f"ub_paragon_{PRE[b]}", paragon_parts(b, L1), [boost(300, 1)], tier="050")
# Ultraboost's permanent stacks: one use per cooldown on the same tower; a second target; the
# Engineer itself; another Engineer; raw (banned target sent anyway).
engineer("ub_stack_dart", [tw("DartMonkey-000", NEAR_TRACK)], [boost(300 + 2760 * i, 1) for i in range(4)], tier="050", frames=9000)
engineer("ub_stack_switch", [tw("DartMonkey-000", NEAR_TRACK), tw("SniperMonkey-000", L1)],
         [boost(300, 1), boost(3060, 2), boost(5820, 1)], tier="050", frames=7200)
engineer("oc_self", [tw("DartMonkey-000", L1)], [boost(300, 0)])
engineer("oc_self_raw", [tw("DartMonkey-000", L1)], [boost(300, 0, ui=False)])
engineer("oc_engineer", [tw("EngineerMonkey-000", L1)], [boost(300, 1)])
engineer("oc_village_raw", [tw("MonkeyVillage-000", L1)], [boost(300, 1, ui=False)])
engineer("oc_farm_raw", [tw("BananaFarm-000", L1)], [boost(300, 1, ui=False)])
engineer("oc_twice", [tw("DartMonkey-000", NEAR_TRACK)], [boost(300, 1), boost(1000, 1)])
engineer("oc_two_engineers", [tw("DartMonkey-000", NEAR_TRACK), tw("EngineerMonkey-040", L4, abilities=[boost(305, 1)])], [boost(300, 1)])
engineer("oc_then_sold", [tw("DartMonkey-000", NEAR_TRACK, sell_frame=900)], [boost(300, 1)])
engineer("oc_then_upgraded", [tw("DartMonkey-000", NEAR_TRACK, upgrades=[dict(frame=900, path=0), dict(frame=901, path=0)])], [boost(300, 1)])
put(OC, dict(name="oc_engineer_sold", frames=4200, towers=[tw("EngineerMonkey-040", HELI, abilities=[boost(300, 1)], sell_frame=900),
                                                              tw("DartMonkey-000", NEAR_TRACK)]))
engineer("oc_round_start", [tw("DartMonkey-000", NEAR_TRACK)], [dict(round=41, index=0, target=1, ui=True)], frames=4000)
for mk in (False, True):
    sfx = "_mk" if mk else "_nomk"
    kw = dict(mk_nodes=["LongerBoosts"]) if mk else {}
    engineer(f"oc_k_dart{sfx}", [tw("DartMonkey-000", NEAR_TRACK)], [boost(300, 1)], frames=4800, **kw)
    engineer(f"ub_k_dart{sfx}", [tw("DartMonkey-000", NEAR_TRACK)], [boost(300, 1)], tier="050", frames=4800, **kw)
    engineer(f"ub_k_stack{sfx}", [tw("DartMonkey-000", NEAR_TRACK)], [boost(300 + 2760 * i, 1) for i in range(3)],
             tier="050", frames=7000, **kw)
# Census: every tower the UI offers.
engineer("oc_census", cs, [boost(300, 1)])
engineer("ub_census", cs, [boost(300, 1)], tier="050")
engineer("oc_census_heroes", [hero(h, (-150.0 + (i % 9) * 35.0, 100.0 - (i // 9) * 25.0) if TOWERS[h]["areas"] != [1] else W1, 10)
                              for i, h in enumerate(HEROES)], [boost(300, 1)])
engineer("oc_census_paragon", paragon_parts("DartMonkey", L1) + [tw("DartMonkey-000", (60.0, 0.0))], [boost(300, 1)])

# Other tower-targeted abilities: Take Aim (Desperado 030 / 040), Blood Sacrifice (Adora), and
# a point: Darkshift (Super Monkey 003 / 004).
for dt in ("030", "040"):
    for tid in ("DartMonkey-000", "SniperMonkey-000", "MonkeySub-000", "SuperMonkey-500"):
        put(OC, dict(name=f"takeaim_{dt}_{PRE[tid.split('-')[0]]}", frames=4200,
                     towers=[tw(f"Desperado-{dt}", HELI, abilities=[dict(frame=300, name="TakeAim", target=1, ui=True)]),
                             tw(tid, spot_of(tid) if tid.split("-")[0] in WATER_ONLY else NEAR_TRACK)]))
    put(OC, dict(name=f"takeaim_{dt}_census", frames=1200,
                 towers=[tw(f"Desperado-{dt}", HELI, abilities=[dict(frame=300, name="TakeAim", target=1, ui=True)])] + cs))
for lv in (7, 10, 20):
    for tid in ("DartMonkey-000", "BananaFarm-000", "MonkeyVillage-200", "SuperMonkey-300"):
        put(OC, dict(name=f"bloodsac_l{lv:02d}_{PRE[tid.split('-')[0]]}", frames=3000,
                     towers=[hero("Adora", HELI, lv, abilities=[dict(frame=300, name="BloodSacrifice", target=1, ui=True)]),
                             tw(tid, L1)]))
put(OC, dict(name="bloodsac_census", frames=1200,
             towers=[hero("Adora", HELI, 20, abilities=[dict(frame=300, name="BloodSacrifice", target=1, ui=True)])] + cs))
for st in ("003", "004"):
    for g, pt in (("land", L2), ("water", W2), ("track", TRACK), ("offmap", OFF)):
        put(OC, dict(name=f"darkshift_{st}_{g}", frames=1800,
                     towers=[tw(f"SuperMonkey-{st}", L1, abilities=[dict(frame=300, name="Darkshift", point=list(pt), ui=True)])]))

print(n)

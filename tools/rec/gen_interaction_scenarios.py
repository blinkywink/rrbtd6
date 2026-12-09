"""Targeted INTERACTION scenarios: one tower / hero / power acting on OTHER towers or on prices.

    python tools/rec/gen_interaction_scenarios.py            # dry run: counts per category
    python tools/rec/gen_interaction_scenarios.py --write    # tools/mod/scenarios/x_int_*.json and
                                                             # tools/update/interaction_scenarios.txt (names)
    python tools/rec/gen_interaction_scenarios.py --md       # the catalogue table (docs/dev/research/interactions.md)

ENTRIES below is the single source for both the catalogue and the scenarios. Each entry: id, category,
source (tower-tier / hero level), effect, data field (game.json tower_tiers[..].tiers[..]), what the
recording must show, and the scenario builders. Placement: the source in the middle of a free site, the
receivers at distances from it computed from the source's range in game.json: "in" (well inside),
"edge_in" (just inside), "edge_out" (just outside), "out" (far outside); every spot is checked against
the map path (>= 14 from it) and blocker areas. Never recorded here; see docs/dev/research/recording-rules.md
(seeds pinned from the name, frames <= 3600 unless the effect needs longer).
Reads game.json and local_extracted/maps/<map>/map.json; local data only.
"""
import hashlib
import json
import math
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
GAME = os.environ.get("RRBTD6_GAME_JSON") or os.path.join(ROOT, "local_extracted/game/game.json")
MAPS = os.path.join(ROOT, "local_extracted/maps")
_G = None


def game():
    global _G
    if _G is None:
        _G = json.load(open(GAME, encoding="utf-8"))
    return _G


def seed_of(name):
    return int(hashlib.sha1(name.encode()).hexdigest()[:7], 16)


def split_id(tid):
    """'MonkeyVillage-320' -> ('MonkeyVillage', '320'); a hero id has no state."""
    b, _, s = tid.partition("-")
    return b, s


def range_of(tid, level=0):
    t = game()["tower_tiers"][split_id(tid)[0]]
    s = split_id(tid)[1]
    if t.get("hero"):
        s = str(max(level, 1) * 100)
    return float(t["tiers"][s]["range"])


# ---------------------------------------------------------------- map / placement
def pip(pt, poly):
    x, y = pt
    c = False
    n = len(poly)
    for i in range(n):
        x1, y1 = poly[i][:2]
        x2, y2 = poly[(i + 1) % n][:2]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            c = not c
    return c


class Map:
    def __init__(self, key):
        m = json.load(open(os.path.join(MAPS, key, "map.json"), encoding="utf-8"))
        self.path = m["path"]
        self.lo, self.hi = m["terrain"]["min"], m["terrain"]["max"]
        self.block = [a.get("points") or a.get("blockers") for a in m["areas"]
                      if a["type"] == 3 and a["isBlocker"] and (a.get("points") or a.get("blockers"))]
        self.water = [a["points"] for a in m["areas"] if a["type"] == 1 and a.get("points")]
        self._cache = {}

    def dpath(self, p):
        return min(math.dist(p, q) for q in self.path)

    def land_ok(self, p, lo=14.0):
        if not (self.lo[0] + 25 < p[0] < self.hi[0] - 25 and self.lo[1] + 25 < p[1] < self.hi[1] - 25):
            return False
        if any(pip(p, b) for b in self.block) or any(pip(p, w) for w in self.water):
            return False
        return self.dpath(p) >= lo

    def water_ok(self, p, lo=6.0):
        if not any(pip(p, w) for w in self.water):
            return False
        # inside by a margin: all four sides
        return all(any(pip((p[0] + dx, p[1] + dy), w) for w in self.water) for dx, dy in
                   ((lo, 0), (-lo, 0), (0, lo), (0, -lo))) and self.dpath(p) >= 8

    def grid(self, kind, band, step=4.0):
        key = (kind, band, step)
        if key not in self._cache:
            pts = []
            x = self.lo[0] + 25
            while x < self.hi[0] - 25:
                y = self.lo[1] + 25
                while y < self.hi[1] - 25:
                    p = (round(x, 1), round(y, 1))
                    if kind == "water":
                        ok = self.water_ok(p)
                    else:
                        ok = self.land_ok(p) and band[0] <= self.dpath(p) <= band[1]
                    if ok:
                        pts.append(p)
                    y += step
                x += step
            self._cache[key] = pts
        return self._cache[key]


_MAPS = {}


def get_map(name):
    key = {"Tutorial": "tutorial", "Logs": "logs"}[name]
    if key not in _MAPS:
        _MAPS[key] = Map(key)
    return _MAPS[key]


WIN = {"in": lambda R: (max(12.0, 0.35 * R), max(R - 8.0, 14.0)), "edge_in": lambda R: (R - 7.0, R - 3.0),
       "edge_out": lambda R: (R + 4.0, R + 9.0), "out": lambda R: (R + 16.0, R + 70.0)}


def layout(mapname, R, kinds, band=(16.0, 26.0), terrain="land", src=None, src_terrain="land", gap=12.0):
    """Source position + one position per receiver kind ('in' ... 'out'); deterministic first fit."""
    mp = get_map(mapname)
    cand = mp.grid(terrain, band)
    srcs = [src] if src else sorted(mp.grid(src_terrain, (14.0, 80.0)), key=lambda p: (abs(p[0]) + abs(p[1]), p))
    for S in srcs:
        chosen, ok = [], True
        for kd in kinds:
            lo, hi = WIN[kd](R)
            opts = [c for c in cand if lo <= math.dist(S, c) <= hi and math.dist(S, c) >= gap
                    and all(math.dist(c, o) >= gap for o in chosen)]
            if not opts:
                ok = False
                break
            # nearest to the middle of the window, first by (x, y) for determinism
            mid = (lo + hi) / 2
            opts.sort(key=lambda c: (round(abs(math.dist(S, c) - mid), 1), c))
            chosen.append(opts[0])
        if ok:
            return S, chosen
    raise SystemExit(f"no layout for R={R} kinds={kinds} on {mapname}")


# ---------------------------------------------------------------- scenario helpers
def sc(name, rnd, frames, towers, mapname="Tutorial", **kw):
    d = {"name": name, "map": mapname, "difficulty": "Hard", "mode": "Standard", "round": rnd,
         "frames": frames, "quit": True, "cash": 10000000, "seed": seed_of(name), "towers": towers}
    d.update(kw)
    return d


def tw(tid, p, **kw):
    d = {"id": tid.split("@")[0], "x": round(p[0], 2), "y": round(p[1], 2)}
    if "@" in tid:  # hero level: "StrikerJones@5"
        d["level"] = int(tid.split("@")[1])
    d.update(kw)
    return d


KINDS = ["in", "in", "edge_in", "edge_out", "out"]


def aura(name, src, recv, rnd, frames, kinds=None, mapname="Tutorial", band=(16.0, 26.0), sell=None,
         level=0, extra=(), R=None, **kw):
    """src placed first (so `sell` = its sell frame); receivers per kind; `recv` is one id or a list
    aligned with kinds."""
    kinds = kinds or KINDS
    recvs = recv if isinstance(recv, list) else [recv] * len(kinds)
    R = R or range_of(src.split("@")[0], int(src.split("@")[1]) if "@" in src else 0)
    S, pts = layout(mapname, R, kinds, band)
    towers = [tw(src, S, **({"sell_frame": sell} if sell else {}))]
    towers += [tw(r, p) for r, p in zip(recvs, pts)]
    towers += list(extra)
    return sc(name, rnd, frames, towers, mapname, **kw)


def discount(name, src, rnd=3, frames=1500, ups=5, path=0, recv="DartMonkey-000", sell=700, kinds=None,
             extra_src=()):
    """Source first, then receivers bought after it exists (place_frame) and upgraded (cash logged):
    in x2, edge_in, edge_out, out; the source sold at `sell`; a second wave placed in range after that."""
    kinds = kinds or ["in", "in", "edge_in", "edge_out", "out"]
    R = range_of(src)
    S, pts = layout("Tutorial", R, kinds + ["in"], band=(14.0, 70.0))
    towers = [tw(src, S, sell_frame=sell)]
    for k, (kd, p) in enumerate(zip(kinds, pts[:-1])):
        pf = 60 + 40 * k
        ups_l = [{"frame": pf + 30 + 20 * j, "path": path} for j in range(ups)]
        towers.append(tw(recv, p, place_frame=pf, upgrades=ups_l))
    pf = sell + 100
    towers.append(tw(recv, pts[-1], place_frame=pf,
                     upgrades=[{"frame": pf + 30 + 20 * j, "path": path} for j in range(ups)]))
    return sc(name, rnd, frames, towers)  # last tower: the second wave, in range of the (sold) source


# ---------------------------------------------------------------- catalogue + scenarios
ENTRIES = []


def E(eid, cat, source, effect, field, show, *scens):
    ENTRIES.append({"id": eid, "cat": cat, "source": source, "effect": effect, "field": field,
                    "show": show, "scens": list(scens)})


V = "MonkeyVillage"
D0 = "DartMonkey-000"


def build_entries():
    ENTRIES.clear()
    # ---- Village tiers (tower_tiers.MonkeyVillage[..].supports / discount_zones / abilities)
    E("v_range", "village", "Village 0-0-0", "range x1.10 (range_life) to towers in range",
      "supports Range:Support mult 0.1", "Dart at 33.5-35 from the path shoots only when buffed (in) vs never (out/edge_out); sold source: stops",
      lambda: aura("x_int_v_range", V + "-000", D0, 6, 1800, band=(33.4, 35.0), sell=1200))
    E("v_radius", "village", "Village 1-0-0..5-0-0 (Bigger Radius)", "aura radius 40 -> 48 (tier 2) -> ... from tower range",
      "tiers[1xx].range", "edge_in / edge_out darts differ exactly by the tier's radius; compare with v_range",
      lambda: aura("x_int_v_radius", V + "-200", D0, 6, 1800, band=(33.4, 35.0)),
      lambda: aura("x_int_v_radius5", V + "-500", D0, 6, 1800, band=(33.4, 35.0)))
    E("v_camo", "village", "Village 0-2-0 (Radar Scanner)", "towers in range detect camo",
      "supports Village:Visibility kind camo", "Dart-000 in range pops camo on r24-27, out of range lets them pass",
      lambda: aura("x_int_v_camo", V + "-020", D0, 24, 2400, sell=1500))
    E("v_mib", "village", "Village 0-3-0 (MIB)", "damage-type immunity / DDT modifier for towers in range",
      "supports Village:DamageType (immune), Village:DdtDamageModifier (unfilter)",
      "Dart and Bomb in range vs out on r28 (lead) and a camo lead round later; per-bloon damage lines",
      lambda: aura("x_int_v_mib", V + "-030", ["DartMonkey-000", "BombShooter-000", "DartMonkey-000", "DartMonkey-000", "DartMonkey-000"], 28, 2400))
    E("v_drums", "village", "Village 2-0-0 (Jungle Drums)", "attack rate x0.85 (faster) in range", "supports Village:Rate",
      "shot spacing of in-range darts 15% shorter; edge_in/edge_out boundary; sell: back to base",
      lambda: aura("x_int_v_drums", V + "-200", D0, 6, 1800, sell=1200))
    E("v_primary", "village", "Village 3-0-0 (Primary Training)", "+1 pierce, +25% projectile speed, +10% range, Primary set only",
      "supports Village:PrimaryTraining:* sets [1]",
      "Dart + Boomerang (primary) buffed, Bomb + Ninja (not primary) in the same range stay base",
      lambda: aura("x_int_v_primary", V + "-300", ["DartMonkey-000", "BoomerangMonkey-000", "BombShooter-000", "NinjaMonkey-000", "DartMonkey-000"],
                   6, 1800, kinds=["in", "in", "in", "in", "out"]))
    E("v_mentor", "village", "Village 4-0-0 (Primary Mentoring)", "tier-1 upgrades of Primary towers free (discount mult 1.0 cap 1), ability cooldown x1.15, +5 range",
      "supports Village:PrimaryMentoring (discount), PrimaryMentoringAbilityCooldown",
      "cash drop on the first upgrade of an in-range primary tower is 0; Dart-040 in range has a longer ability cooldown",
      lambda: discount("x_int_v_mentor", V + "-400"),
      lambda: aura("x_int_v_mentor_cd", V + "-400", "DartMonkey-040", 6, 3600, ability_auto=True, kinds=["in", "out"]))
    E("v_expert", "village", "Village 5-0-0 (Primary Expertise)", "tier-1 and 2 upgrades of Primary towers free (cap 2)",
      "supports Village:PrimaryExpertise (discount) cap 2",
      "first two upgrades of in-range primary towers cost 0, the third full price",
      lambda: discount("x_int_v_expert", V + "-500"))
    E("v_cta", "village", "Village 0-4-0 (Call to Arms)", "ability: global x1.5 attack rate 15 s", "abilities[].supports HomelandDefense cta global",
      "every tower (also out of range) speeds up for 15 s; cooldown 45 s",
      lambda: aura("x_int_v_cta", V + "-040", D0, 6, 3000, ability_auto=True, kinds=["in", "out"]))
    E("v_homeland", "village", "Village 0-5-0 (Homeland Defense)", "ability: global x2 attack rate 20 s", "abilities[].supports HomelandDefense (mult 2)",
      "all towers speed up x2 for 20 s",
      lambda: aura("x_int_v_homeland", V + "-050", D0, 6, 3000, ability_auto=True, kinds=["in", "out"]))
    for tid, nm in (("001", "Monkey Business"), ("002", "Monkey Commerce"), ("003", "Monkey Town"), ("004", "Monkey City")):
        E("v_disc" + tid, "village", f"Village 0-0-{tid[2]} ({nm})",
          {"001": "10% discount (DiscountZoneMajor, stack 1, tier cap 3)",
           "002": "adds DiscountZoneMinor 5% (stack 3)",
           "003": "same discount zones + cash support (mult 0.5)",
           "004": "same discount zones + income x1.2 (farms) + a free Dart Monkey per round"}[tid],
          "discount_zones / supports kind cash, income; free_tower",
          "cash drop of towers and upgrades bought in vs out of range (edge pair), then source sold: full price again",
          lambda tid=tid: discount("x_int_v_disc" + tid, V + "-" + tid))
    E("v_city", "village", "Village 0-0-4 (Monkey City)", "farm income x1.2 in range; free Dart (free_tower rounds 1)",
      "supports MonkeyCityIncomeSupportModel; free_tower {tower DartMonkey, rounds 1}",
      "farms in range earn 1.2x per round; the free Dart appears after the round change",
      lambda: aura("x_int_v_city", V + "-004", "BananaFarm-000", 5, 3600, kinds=["in", "in", "edge_in", "edge_out", "out"]))
    E("v_metro", "village", "Village 0-0-5 (Monkey Metropolis)", "farms in range: crates (mopolis: base 1000, value 2000, 10 crates of 200)",
      "tiers[005].mopolis", "farm cash with / without source; crate pickups",
      lambda: aura("x_int_v_metro", V + "-005", "BananaFarm-000", 5, 3600, kinds=["in", "in", "edge_out", "out"]))
    E("v_stack", "village", "2-3 Villages", "stacks: same support ids do not stack (range / rate), different ids do; discounts: Major 1 + Minor up to 3",
      "supports stacks 1; discount_zones stack_limit 1 / 3",
      "dart under 1 / 2 / 3 villages 2-0-0 shoots at the same rate as under 1; purchases under Major + 3 Minor",
      lambda: stack_aura("x_int_v_stack_drums", V + "-200", 3),
      lambda: stack_disc("x_int_v_stack_disc"))

    # ---- Alchemist (attacks[].brew)
    A = "Alchemist"
    for st, nm, ef in (("200", "Acidic Mixture Dip", "acid: +1 dmg vs Ceramic/Moab, Lead/Fortified (30 shots, max 10 towers)"),
                       ("220", "Acidic Mixture Dip (wider)", "same, max 12 towers"),
                       ("300", "Berserker Brew", "+1 dmg, +2 pierce, rate/range 10%, 5 s, 25 shots"),
                       ("400", "Stronger Stimulant", "replaces Berserker: pierce +3, 15%, 12 s, 40 shots"),
                       ("500", "Permanent Brew", "perma acid + perma berserker for towers in range")):
        r = {"200": "DartMonkey-000", "220": "DartMonkey-000", "300": "DartMonkey-000", "400": "DartMonkey-000", "500": "DartMonkey-000"}[st]
        rnd = {"200": 38, "220": 38, "300": 12, "400": 12, "500": 38}[st]
        E("a_" + st, "alchemist", f"Alchemist {st[0]}-{st[1]}-{st[2]} ({nm})", ef, "attacks[].brew",
          "darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed",
          lambda st=st, r=r, rnd=rnd: aura("x_int_a_" + st, A + "-" + st, [r, r, "BombShooter-000", "BananaFarm-000", r], rnd, 2400,
                                           kinds=["in", "in", "in", "in", "out"]))
    E("a_stack", "alchemist", "2 Alchemists (3-0-0 + 4-0-0)", "BerserkerBrewBetter replaces BeserkerBrew (replaces[]); acid and berserk stack with each other",
      "brew.replaces", "dart between a 3-0-0 and 4-0-0 alchemist: berserk values of the better one only",
      lambda: alch_stack("x_int_a_stack"))
    E("a_tonic", "alchemist", "Alchemist 0-4-0 / 0-5-0 (Transforming Tonic)", "ability: +27 range for 1200 frames (self)", "abilities[].range_up",
      "range of the alchemist itself only; nothing on neighbours (control)",
      lambda: aura("x_int_a_tonic", A + "-040", D0, 6, 3000, ability_auto=True, kinds=["in", "out"]))

    # ---- global / per-base tower buffs
    E("s_shinobi", "tower", "Ninja 0-3-0 (Shinobi Tactics)", "other ninjas: rate x0.92 and pierce per Shinobi (stacks cap 20, bases NinjaMonkey)",
      "supports ShinobiTactics (kind rate, pierce_pct) stacks 20", "ninja-000 in range with 1 / 3 shinobis; out of range unchanged",
      lambda: aura("x_int_s_shinobi", "NinjaMonkey-030", ["NinjaMonkey-000"] * 5, 8, 2400),
      lambda: aura("x_int_s_shinobi3", "NinjaMonkey-030", ["NinjaMonkey-000", "NinjaMonkey-030", "NinjaMonkey-030", "NinjaMonkey-000", "NinjaMonkey-000"], 8, 2400))
    E("s_elite", "tower", "Sniper 0-0-5 (Elite Defender)", "all snipers (global): attack rate x0.75", "supports EliteDefenderRate global bases SniperMonkey",
      "a Sniper-000 anywhere on the map speeds up once the source exists",
      lambda: aura("x_int_s_elite", "SniperMonkey-050", "SniperMonkey-000", 20, 2400, kinds=["in", "out"], band=(16.0, 90.0), R=48.0))
    E("s_absolute", "tower", "Ice 0-0-5 (Absolute Zero)", "ability: all Ice Monkeys (global) rate x0.667 for 10 s", "abilities[].supports AbsoluteZeroRateBuff",
      "Ice-000 out of range speeds up while the ability runs",
      lambda: aura("x_int_s_absolute", "IceMonkey-050", "IceMonkey-000", 20, 3000, kinds=["in", "out"], ability_auto=True, R=48.0))
    E("s_sabotage", "tower", "Ninja 0-0-5 (Grand Saboteur)", "ability: all ninjas range +10, +2 vs Moab-class for 30 s", "abilities[].supports RangeSupport, DamageSupport",
      "ninjas anywhere gain range and MOAB damage while it lasts (round 40: MOAB)",
      lambda: aura("x_int_s_sabotage", "NinjaMonkey-050", "NinjaMonkey-000", 40, 3000, kinds=["in", "out"], ability_auto=True, R=48.0))
    E("s_overclock", "tower", "Engineer 0-4-0 / 0-5-0 (Overclock / Ultraboost)", "ability: towers in range rate x0.6 for 3600 frames, tier-scaled (tier 4 x0.75, tier 5 x0.5)",
      "abilities[].overclock", "dart-000, dart-400, dart-500 in range; one out",
      lambda: aura("x_int_s_overclock", "EngineerMonkey-040", ["DartMonkey-000", "DartMonkey-400", "DartMonkey-500", "DartMonkey-000", "DartMonkey-000"], 20, 3000, ability_auto=True, kinds=["in", "in", "in", "edge_out", "out"]),
      lambda: aura("x_int_s_ultraboost", "EngineerMonkey-050", ["DartMonkey-000", "DartMonkey-400", "DartMonkey-500", "DartMonkey-000", "DartMonkey-000"], 20, 3000, ability_auto=True, kinds=["in", "in", "in", "edge_out", "out"]))
    E("s_skywarden", "tower", "Skywarden 1-0-0 (Range Support)", "+3 range to Skywardens in range (stacks 3)", "supports SkyWarden:RangeSupport add 3 stacks 3",
      "Skywarden-000 range with 1 / 3 sources",
      lambda: aura("x_int_s_skywarden", "Skywarden-100", "Skywarden-000", 20, 2400, kinds=["in", "in", "edge_out", "out"]))
    E("s_mermonkey", "tower", "Mermonkey 0-0-2 (Natures Clarity range)", "global range x1.075 per Mermonkey (stacks 10)", "supports BuffMermonkeyRange global stacks 10 min_tiers [0,0,2]",
      "mermonkey range with 1 / 3 / 6 sources (pond of Logs)",
      lambda: logs_group("x_int_s_mermonkey", "Mermonkey-002", ["Mermonkey-002", "Mermonkey-002", "Mermonkey-000"]))
    E("s_subcmd", "tower", "Sub 0-0-5 (Sub Commander)", "nearby subs: pierce +4, damage x2 (bases MonkeySub)", "supports SubCommanderSupportModel",
      "Sub-000 in the pond with and without the commander",
      lambda: logs_group("x_int_s_subcmd", "MonkeySub-005", ["MonkeySub-000", "MonkeySub-000"]))
    E("s_farm_central", "economy", "Farm 5-0-0 (Banana Central)", "all farms income x1.25 (global)", "supports BananaCentralBuff global bases BananaFarm",
      "farms anywhere earn more per round once the source exists",
      lambda: aura("x_int_s_central", "BananaFarm-500", "BananaFarm-000", 5, 3600, kinds=["in", "in", "out"], band=(16.0, 90.0), R=48.0))
    E("s_farm_market", "economy", "Farm 0-0-4 (Central Market)", "Buccaneer income x1.1 per market (stacks 10)", "supports CentralMarketBuff bases MonkeyBuccaneer",
      "Buccaneer 0-0-3 merchant income with 0 / 1 / 3 markets",
      lambda: logs_group("x_int_s_market", "BananaFarm-004", ["MonkeyBuccaneer-003"], src_terrain="land"))
    E("s_druid_bounty", "economy", "Druid 0-4-0 / 0-5-0 (Jungle's Bounty)", "cash per banana farm / druid-paragon tree in range (base 120, per_tier ..)", "abilities[].bounty",
      "cash events from farms in range vs out",
      lambda: aura("x_int_s_bounty", "Druid-040", "BananaFarm-000", 5, 3600, kinds=["in", "in", "edge_out", "out"]),
      lambda: aura("x_int_s_bounty5", "Druid-050", "BananaFarm-000", 5, 3600, kinds=["in", "in", "edge_out", "out"]))
    E("s_temple", "tower", "Super Monkey 4-x-x (Sun Temple)", "upgrade sacrifices towers in range (sets 1/2/4/8 by cost groups 10001..50001)", "tiers[400].temple",
      "towers in range disappear after temple.delay 4 s; the temple's extra attacks match the sacrificed set / cost; towers out of range stay",
      lambda: temple("x_int_s_temple_primary", ["DartMonkey-500"] * 3 + ["BoomerangMonkey-500"] * 3),
      lambda: temple("x_int_s_temple_mixed", ["DartMonkey-500", "BombShooter-500", "WizardMonkey-500", "MonkeyVillage-500", "SniperMonkey-500", "IceMonkey-500"]))

    # ---- heroes
    E("h_jones_lead", "hero", "Striker Jones L5 / L6+ (global at 6, 10, 20)", "SupportRemoveFilterOutTag: nearby (L5 radius 9999999, L6+ global) towers pop what they filter out (lead; black for explosive towers)",
      "supports SupportRemoveFilterOutTagModel", "Dart-000 pops lead (r28) only with Jones L5+; control L4; Bomb pops black (r20) only with L5+",
      lambda: aura("x_int_h_jones4_lead", "StrikerJones@4", D0, 28, 2400, kinds=["in", "out"]),
      lambda: aura("x_int_h_jones5_lead", "StrikerJones@5", D0, 28, 2400, kinds=["in", "edge_out", "out"]),
      lambda: aura("x_int_h_jones6_lead", "StrikerJones@6", D0, 28, 2400, kinds=["in", "out"]),
      lambda: aura("x_int_h_jones20_lead", "StrikerJones@20", D0, 28, 2400, kinds=["in", "out"]),
      lambda: aura("x_int_h_jones4_black", "StrikerJones@4", "BombShooter-000", 20, 2400, kinds=["in", "out"]),
      lambda: aura("x_int_h_jones5_black", "StrikerJones@5", "BombShooter-000", 20, 2400, kinds=["in", "edge_out", "out"]))
    E("h_rosalia", "hero", "Rosalia L4 pierce, L6+ discount", "TinkerTarget: +1 pierce (Tack, Sub, Ace); 10% discount for Tack, Sub, Ace, Heli, Spike, Bloonscrapper",
      "supports TinkerTargetPierce, discount_zones TinkerTargetDiscount", "cash drop for listed towers bought in vs out of range; Dart control full price",
      lambda: rosalia_disc("x_int_h_rosalia6", 6),
      lambda: rosalia_disc("x_int_h_rosalia5", 5),
      lambda: aura("x_int_h_rosalia_pierce", "Rosalia@4", "TackShooter-000", 12, 2400, kinds=["in", "in", "out"]))
    E("h_silas", "hero", "Silas L8 range, L13 discount", "Ice Monkeys range +5 (global), Skywardens x1.1; L13 15% discount on Ice Monkeys (global)", "supports IceHero:IceMonkeyRange, SilasColdchainRangeBuff; discount SilasDiscountZone",
      "ice monkey range far from Silas; cash drop of ice monkeys anywhere",
      lambda: aura("x_int_h_silas8", "Silas@8", "IceMonkey-000", 12, 2400, kinds=["in", "out"], band=(14.0, 21.0)),
      lambda: silas_disc("x_int_h_silas13", 13), lambda: silas_disc("x_int_h_silas12", 12))
    E("h_obyn", "hero", "Obyn L2 / L5 / L8 / L11", "Druids+Skywardens: pierce +1 (L2), income x1.5 (L5), camo (L8); L11: pierce +2, range +5 for Magic",
      "supports Obyn:NaturesWrath:*, MonkeyCityIncomeSupportModel, ObynUAV", "Druid-000 in range vs out per level; Wizard control for L11",
      lambda: aura("x_int_h_obyn2", "ObynGreenfoot@2", "Druid-000", 12, 2400, kinds=["in", "in", "out"]),
      lambda: aura("x_int_h_obyn8", "ObynGreenfoot@8", "Druid-000", 24, 2400, kinds=["in", "in", "out"]),
      lambda: aura("x_int_h_obyn11", "ObynGreenfoot@11", ["Druid-000", "WizardMonkey-000", "BombShooter-000", "Druid-000"], 12, 2400, kinds=["in", "in", "in", "out"]),
      lambda: aura("x_int_h_obyn5", "ObynGreenfoot@5", "Druid-050", 5, 3600, kinds=["in", "out"]))
    E("h_brickell", "hero", "Admiral Brickell L4 pierce, L3+ Naval Tactics", "L4 pierce +1; ability Naval Tactics rate x0.66 (L3), pierce/damage/camo (L5/L14), range 2000 at L19",
      "supports AdmiralBrickellPierce; abilities[].supports NavalTactics*", "land and water towers in range during the ability",
      lambda: brickell("x_int_h_brickell4", 4),
      lambda: brickell("x_int_h_brickell14", 14, ability=True),
      lambda: brickell("x_int_h_brickell19", 19, ability=True))
    E("h_etienne", "hero", "Etienne L2 / L16", "range +10% (Range:Etienne), +10% again (Range:Etienne2) for towers in range", "supports Range:Etienne, Range:Etienne2",
      "dart at edge of range gains / loses reach",
      lambda: aura("x_int_h_etienne2", "Etienne@2", D0, 6, 1800, band=(33.4, 35.0)),
      lambda: aura("x_int_h_etienne16", "Etienne@16", D0, 6, 1800, band=(33.4, 38.4)))
    E("h_pat", "hero", "Pat Fusty L3 / L14 (Rallying Roar)", "ability: damage +1 / +2 / +3 for 8-10 s to towers in range", "abilities[].supports PatFusty:RallyingRoar",
      "bomb / dart in range deal more per hit while it runs; cooldown 45 s",
      lambda: aura("x_int_h_pat3", "PatFusty@3", D0, 20, 3000, kinds=["in", "in", "out"], ability_auto=True),
      lambda: aura("x_int_h_pat14", "PatFusty@14", D0, 20, 3000, kinds=["in", "in", "out"], ability_auto=True))
    E("h_dan", "hero", "DanD Monke L10 (Battlecry)", "ability: rate x1.2 and tag damage 10 s for towers in range", "abilities[].supports battlecry:damage, battlecry:rate",
      "darts in range speed up during it", lambda: aura("x_int_h_dan10", "DanDMonke@10", D0, 20, 3000, kinds=["in", "in", "out"], ability_auto=True))
    E("h_benjamin", "hero", "Benjamin L3+ (Biohack)", "ability: towers in range (except farms, villages, totems ...) get a damage/bloon-eating buff (count 4-6, 6-9 s)", "abilities[].biohack",
      "dart in range during the ability; village / farm in range unaffected (filter list)",
      lambda: aura("x_int_h_benjamin3", "Benjamin@3", [D0, D0, V + "-000", "BananaFarm-000", D0], 20, 3000, kinds=["in", "in", "in", "in", "out"], ability_auto=True))
    E("h_adora", "hero", "Adora L7 (Blood Sacrifice) / L3 (Long Arm of Light)", "sacrifices towers in range to power Adora; Long Arm boosts herself", "abilities[].boosts, buff Blood Sacrifice",
      "fodder darts in range removed when the ability fires, ones out of range stay",
      lambda: aura("x_int_h_adora7", "Adora@7", D0, 12, 3000, kinds=["in", "in", "out"], ability_auto=True))
    E("h_ezili", "hero", "Ezili L7 (Sacrificial Totem)", "creates a totem: buff for nearby towers (BuffIconSacrificialTotem)", "buff_order SacrificialTotem (rules not in game.json)",
      "darts near the totem vs far", lambda: aura("x_int_h_ezili7", "Ezili@7", D0, 20, 3000, kinds=["in", "in", "out"], ability_auto=True))
    E("h_gwen", "hero", "Gwendolin (Heat It Up)", "BuffIconGwendolinHeatItUpBuff: rate buff for towers in range while fire-vulnerable bloons burn (rules not in game.json)", "buff_order only",
      "fire-based towers / darts in range", lambda: aura("x_int_h_gwen10", "Gwendolin@10", D0, 20, 3000, kinds=["in", "in", "out"], ability_auto=True))
    E("h_geraldo", "hero", "Geraldo items (potion / stone / fertilizer ...)", "shop items buff towers in a radius (potion: camo, stone: sharpening, fertilizer: farms)", "geraldo[].kind potion/stone/fertilizer",
      "(existing geraldo_item_* cover one tower per item) in vs out of the item's radius",
      lambda: geraldo_item("x_int_h_geraldo_potion", "SeeInvisibilityPotion", D0, 24),
      lambda: geraldo_item("x_int_h_geraldo_stone", "SharpeningStone", "DartMonkey-000", 6),
      lambda: geraldo_item("x_int_h_geraldo_fert", "Fertilizer", "BananaFarm-000", 5))
    # ---- powers
    E("p_power", "power", "Powers: Monkey Boost, Dart Time, Energising Totem, Thrive, Super Monkey Storm", "tower buffs in a radius for a time; Energising Totem resets ability cooldowns in range", "power_towers / power_projectiles",
      "dart, ice-050 in and out of the power's radius at the power frame",
      lambda: power_case("x_int_p_boost", "MonkeyBoost", D0, 20, 600),
      lambda: power_case("x_int_p_darttime", "DartTime", D0, 20, 600),
      lambda: power_case("x_int_p_thrive", "Thrive", D0, 20, 600),
      lambda: power_case("x_int_p_energise", "EnergisingTotem", "IceMonkey-050", 20, 700, ability_auto=True))
    # ---- monkey knowledge
    E("k_mk_village", "knowledge", "Monkey Knowledge (DiscountZone, village / alchemist / farm nodes)", "knowledge nodes that change what a source gives (26 DiscountZone nodes etc.)", "game_mk.json (decoded_mk); see modes-and-knowledge.md",
      "village discount scenario with the owner's knowledge on; per-node subsets via tools/rec/mk_subset.py (not generated here)",
      lambda: dict(discount("x_int_k_village", V + "-003"), mk=True))


# ---- scenario shapes needing more than aura / discount
def stack_aura(name, src, n):
    R = range_of(src)
    S, pts = layout("Tutorial", R, ["in", "in", "out"])
    towers = [tw(src, S, sell_frame=1300), tw(D0, pts[0]), tw(D0, pts[2])]
    # extra identical villages placed beside the first, all covering the same receiver
    for k in range(n - 1):
        towers.append(tw(src, (S[0] + 16 * (k + 1), S[1])))
    return sc(name, 6, 1800, towers)


def stack_disc(name):
    R = range_of(V + "-002")
    S, pts = layout("Tutorial", R, ["in"] * 6, band=(14.0, 70.0))
    towers = [tw(V + "-001", S, sell_frame=1000), tw(V + "-002", pts[0]), tw(V + "-002", pts[1]), tw(V + "-002", pts[2])]
    for k, p in enumerate(pts[3:5]):
        pf = 100 + 60 * k
        towers.append(tw(D0, p, place_frame=pf, upgrades=[{"frame": pf + 30 + 20 * j, "path": 0} for j in range(5)]))
    towers.append(tw(D0, pts[5], place_frame=1100, upgrades=[{"frame": 1130 + 20 * j, "path": 0} for j in range(5)]))
    return sc(name, 3, 1500, towers)


def alch_stack(name):
    R = range_of("Alchemist-300")
    S, pts = layout("Tutorial", R, ["in", "in", "out"])
    towers = [tw("Alchemist-300", S), tw("Alchemist-400", pts[0], place_frame=600), tw(D0, pts[1]), tw(D0, pts[2])]
    return sc(name, 12, 2400, towers)


def temple(name, fodder):
    R = range_of("SuperMonkey-300")
    S, pts = layout("Tutorial", R, ["in"] * len(fodder) + ["out"], band=(14.0, 80.0), gap=14.0)
    towers = [tw("SuperMonkey-300", S, upgrades=[{"frame": 900, "path": 0}])]
    towers += [tw(t, p) for t, p in zip(fodder, pts[:-1])]
    towers.append(tw(fodder[0], pts[-1]))
    return sc(name, 5, 1800, towers)


def rosalia_disc(name, level):
    R = range_of("Rosalia", level)
    ids = ["TackShooter-000", "MonkeyAce-000", "HeliPilot-000", "SpikeFactory-000", "Bloonscrapper-000", "DartMonkey-000"]
    kinds = ["in"] * 6 + ["out"] * 4
    S, pts = layout("Tutorial", R, kinds, band=(14.0, 70.0))
    towers = [tw(f"Rosalia@{level}", S, sell_frame=900)]
    for k, (t, p) in enumerate(zip(ids + ["TackShooter-000", "HeliPilot-000", "DartMonkey-000", "SpikeFactory-000"], pts)):
        pf = 60 + 30 * k
        towers.append(tw(t, p, place_frame=pf, upgrades=[{"frame": pf + 20, "path": 0}]))
    return sc(name, 3, 1500, towers)


def silas_disc(name, level):
    R = range_of("Silas", level)
    S, pts = layout("Tutorial", R, ["in", "in", "out", "out", "in"], band=(14.0, 70.0))
    towers = [tw(f"Silas@{level}", S, sell_frame=700)]
    for k, p in enumerate(pts[:4]):
        pf = 60 + 40 * k
        towers.append(tw("IceMonkey-000", p, place_frame=pf, upgrades=[{"frame": pf + 20 + 20 * j, "path": 0} for j in range(3)]))
    towers.append(tw("DartMonkey-000", pts[4], place_frame=100, upgrades=[{"frame": 130, "path": 0}]))
    return sc(name, 3, 1500, towers)


def water_pts(S, lo, hi, n, gap=12.0):
    out = []
    for p in sorted(get_map("Logs").grid("water", None), key=lambda p: (round(math.dist(p, S), 1), p)):
        if lo <= math.dist(p, S) <= hi and all(math.dist(p, o) >= gap for o in out):
            out.append(p)
        if len(out) == n:
            break
    return out


def brickell(name, level, ability=False):
    mp = get_map("Logs")
    S = (-2.8, 3.0)
    R = range_of("AdmiralBrickell", level)
    water = water_pts(S, 12, 24, 2)
    S2, land = layout("Logs", R, ["in", "in", "out"], src=S, src_terrain="water")
    towers = [tw(f"AdmiralBrickell@{level}", S)] + [tw("MonkeySub-000", p) for p in water] \
        + [tw("DartMonkey-000", p) for p in land]
    kw = {"ability_auto": True} if ability else {}
    return sc(name, 20, 3000, towers, "Logs", **kw)


def logs_group(name, src, recv, src_terrain="water"):
    """Pond (water) scenario: source in the middle of the Logs pond, receivers around it."""
    mp = get_map("Logs")
    S = (-2.8, 3.0)
    if src_terrain == "land":
        R = 40.0
        S, pts = layout("Logs", R, ["in"], src=None, band=(14.0, 70.0))
        rec = [tw(src, S)]
        water = mp.grid("water", None)
        rec += [tw(r, water[k * 5 % len(water)]) for k, r in enumerate(recv)]
        # more markets: two more beside the first
        rec += [tw(src, p, place_frame=900) for p in layout("Logs", R, ["in", "in"], band=(14.0, 70.0))[1]]
        return sc(name, 10, 3600, rec, "Logs")
    water = water_pts(S, 12, 24, len(recv))
    towers = [tw(src, S)] + [tw(r, p) for r, p in zip(recv, water)]
    return sc(name, 10, 3000, towers, "Logs")


def geraldo_item(name, item, recv, rnd, frames=3000):
    R = 40.0
    S, pts = layout("Tutorial", R, ["in", "edge_out"], band=(16.0, 26.0))
    towers = [tw("Geraldo@20", S), tw(recv, pts[0]), tw(recv, pts[1])]
    return sc(name, rnd, frames, towers, geraldo=[{"item": item, "frame": 120, "x": round(pts[0][0], 2), "y": round(pts[0][1], 2)}])


def power_case(name, power, recv, rnd, pframe, **kw):
    S, pts = layout("Tutorial", 54.0, ["in", "out"], band=(16.0, 26.0))
    towers = [tw(recv, pts[0]), tw(recv, pts[1])]
    return sc(name, rnd, 3000, towers, powers=[{"id": power, "frame": pframe, "x": round(pts[0][0], 2), "y": round(pts[0][1], 2)}], **kw)


# ---------------------------------------------------------------- main
def build():
    build_entries()
    out = []
    for e in ENTRIES:
        for f in e["scens"]:
            s = f()
            s["_entry"] = e["id"]
            out.append((e, s))
    return out


def md():
    build_entries()
    lines = ["| id | category | source | effect | data field | recording must show | scenarios |", "|---|---|---|---|---|---|---|"]
    for e, s in build():
        pass
    names = {}
    for e, s in build():
        names.setdefault(e["id"], []).append(s["name"])
    for e in ENTRIES:
        lines.append("| %s | %s | %s | %s | `%s` | %s | %s |" % (
            e["id"], e["cat"], e["source"], e["effect"], e["field"], e["show"], ", ".join(names.get(e["id"], [])) or "(none)"))
    return "\n".join(lines)


def main():
    scs = build()
    cats = {}
    for e, s in scs:
        cats[e["cat"]] = cats.get(e["cat"], 0) + 1
    print("entries", len(ENTRIES), "by category", {c: sum(1 for e in ENTRIES if e["cat"] == c) for c in sorted({e['cat'] for e in ENTRIES})})
    print("scenarios by category:", dict(sorted(cats.items())), "total", len(scs))
    # (frames <= 3600 unless the effect needs longer: the recorder has no frame cap (fortified
    # rounds etc. run 9000+); a scenario past 3600 must say so with "long": True on its entry.)
    bad = [s["name"] for e, s in scs if s["frames"] > 3600 and not e.get("long")]
    assert not bad, bad
    if "--md" in sys.argv:
        print(md())
    if "--write" in sys.argv:
        names = []
        for e, s in scs:
            s.pop("_entry", None)
            p = os.path.join(SCEN, s["name"] + ".json")
            if not os.path.exists(p):
                json.dump(s, open(p, "w", encoding="utf-8"))
                names.append(s["name"])
        open(os.path.join(ROOT, "tools/update/interaction_scenarios.txt"), "w").write("\n".join(n["name"] for _, n in [(0, s) for _, s in build()]) + "\n")
        print(f"wrote {len(names)} scenarios; names in tools/update/interaction_scenarios.txt")


if __name__ == "__main__":
    main()

"""Monkey Knowledge on/off recordings: one targeted set per knowledge item.

Writes tools/mod/scenarios/mkt/<category>/*.json, category = primary military magic support heroes
powers (one Mac set per category; record with TYPES_DIR=mkt/<category> tools/mod/record_types.sh).

For every KnowledgeModel (tools/rec/mk_subset.py table) the script
  1. builds the game data with that single item applied (local_extracted/game/mk/<mask key>.json,
     one per item; the replay of an `_on` recording needs the file for its mask set), plus the
     no-knowledge base (0_0_0_0_0_0.json);
  2. diffs it against the base: which towers / tiers / heroes change (tower_tiers, towers) and which
     global sections do (start cash, shop, heroes, ...). The result is cached in mkt/_affected.json;
  3. writes, for an item that changes tower data, up to 4 affected tier scenarios (spread over
     paths, a tier 5 when one is affected), each as `<tower>_<tier>_mk<Item>_on` (mk_nodes = [item]:
     the recorder plays with exactly that knowledge) and its `_off` twin (no mk keys), plus one
     control tier the item does not change (on only). A hero is recorded at level 20.
     Every distinct off scenario is written once, as `<tower>_<tier>_mk_off[_r<round>]`.
  4. an item that changes no tower data (cash, lives, income, hero XP, shop, ...) or only costs gets
     the real-cash game (gaps/play/play_tutorial shape, rounds 1-30) on and off:
     `play_mk<Item>_on`, `play_mk_off` (heroes category: with Quincy placed at round 1).
Prints per category counts and the items with no detectable data change.

    "$LOCALAPPDATA/RustTD6/python/python.exe" -I tools/mod/make_mkt_scenarios.py [--no-build]

Needs local_extracted/decoded (the first run unpacks it for the item table, then packs it again).
Each missing mk/<key>.json takes ~75 s to build; --no-build skips building (diff what exists).
"""
import json, os, glob, re, subprocess, sys, collections

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
D = os.path.join(HERE, "scenarios")
OUT = os.path.join(D, "mkt")
ROOT = os.path.join(REPO, "local_extracted")
MKD = os.path.join(ROOT, "game", "mk")
SPOT = (-112.815414, -30.9)
SEED = 777125
CATS = ["primary", "military", "magic", "support", "heroes", "powers"]
BASE_MASKS = "0,0,0,0,0,0"
ITEMS_CACHE = os.path.join(OUT, "_items.json")
AFF_CACHE = os.path.join(OUT, "_affected.json")
# Tower prefixes of the scenario names (the tier scenarios' file names differ for a few towers).
PREFIX = {"DartMonkey": "dart", "BoomerangMonkey": "boomerang", "BombShooter": "bomb", "TackShooter": "tack",
          "IceMonkey": "ice", "GlueGunner": "glue", "Desperado": "desperado", "SniperMonkey": "sniper",
          "MonkeySub": "sub", "MonkeyBuccaneer": "bucc", "MonkeyAce": "ace", "HeliPilot": "heli",
          "MortarMonkey": "mortar", "DartlingGunner": "dartling", "WizardMonkey": "wizard",
          "SuperMonkey": "super", "NinjaMonkey": "ninja", "Alchemist": "alch", "Druid": "druid",
          "Mermonkey": "mermonkey", "BananaFarm": "farm", "SpikeFactory": "spike", "MonkeyVillage": "village",
          "EngineerMonkey": "engineer", "BeastHandler": "beast", "Skywarden": "sky", "Bloonscrapper": "scrapper"}
# hero scenario prefixes: t42/<prefix>_l20_t42.json
COST_ONLY_TOWER = {"upgrades"}
n = 0


def key(masks):
    return masks.lower().replace(",", "_")


def put(cat, s):
    global n
    s.setdefault("seed", SEED)
    s.setdefault("quit", True)
    s.setdefault("difficulty", "Hard")
    s.setdefault("mode", "Clicks")
    s.setdefault("cash", 10000000)
    s.setdefault("spec_index", True)
    d = os.path.join(OUT, cat)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, s["name"] + ".json"), "w", newline="\n") as f:
        json.dump(s, f)
    n += 1


def run_py(args):
    subprocess.run([sys.executable, "-I"] + args, check=True, cwd=REPO)


def load_items():
    """[{cat, idx, name, masks}], cached (reading the table needs decoded/ unpacked)."""
    if os.path.exists(ITEMS_CACHE):
        return json.load(open(ITEMS_CACHE))
    pack = os.path.join(REPO, "tools", "assets", "pack_storage.py")
    unpacked = os.path.exists(os.path.join(ROOT, "decoded", "named", "objects.jsonl"))
    if not unpacked:
        run_py([pack, "--unpack", ROOT, "--sub", "decoded"])
    try:
        sys.path.insert(0, os.path.join(REPO, "tools", "rec"))
        sys.path.insert(0, os.path.join(REPO, "tools", "assets"))
        import mk_subset
        t = mk_subset.table()
        items = [dict(cat=c, idx=i, name=nm, masks=mk_subset.masks_of([nm], t)) for (c, i), nm in sorted(t.items())]
    finally:
        if not unpacked:
            run_py([pack, ROOT, "--sub", "decoded"])
    os.makedirs(OUT, exist_ok=True)
    json.dump(items, open(ITEMS_CACHE, "w", newline="\n"), indent=0)
    return items


def build_missing(masks_list):
    miss = [m for m in masks_list if not os.path.exists(os.path.join(MKD, key(m) + ".json"))]
    if miss:
        print(f"building {len(miss)} mk files (~75 s each)", flush=True)
        run_py([os.path.join(REPO, "tools", "rec", "mk_subset.py"), "build"] + miss)


def tier_diff(a, b):
    out = {"tiers": {}, "tfields": {}, "tower": {}, "base": {}}
    for tw, x in a["tower_tiers"].items():
        y = b["tower_tiers"].get(tw)
        if y is None:
            continue
        for k, v in x.items():
            if k == "tiers":
                for tk, tv in v.items():
                    if tv != y["tiers"].get(tk):
                        out["tiers"].setdefault(tw, []).append(tk)
                        fs = [f for f in tv if tv[f] != y["tiers"][tk].get(f)]
                        out["tfields"].setdefault(tw, [])
                        out["tfields"][tw] = sorted(set(out["tfields"][tw]) | set(fs))
            elif v != y.get(k):
                out["tower"].setdefault(tw, []).append(k)
    for tw, v in a["towers"].items():
        w = b["towers"].get(tw)
        if v != w:
            out["base"][tw] = sorted(f for f in v if v[f] != (w or {}).get(f))
    out["top"] = sorted(k for k in a if k not in ("tower_tiers", "towers") and a[k] != b.get(k))
    return out


def affected(items):
    cache = json.load(open(AFF_CACHE)) if os.path.exists(AFF_CACHE) else {}
    todo = [it for it in items if it["name"] not in cache and os.path.exists(os.path.join(MKD, key(it["masks"]) + ".json"))]
    if todo:
        base = json.load(open(os.path.join(MKD, key(BASE_MASKS) + ".json"), encoding="utf-8"))
        for it in todo:
            cache[it["name"]] = tier_diff(base, json.load(open(os.path.join(MKD, key(it["masks"]) + ".json"), encoding="utf-8")))
            print("diffed", it["name"], flush=True)
        json.dump(cache, open(AFF_CACHE, "w", newline="\n"), indent=0)
    return cache


def canonical(tk):
    return tk.count("0") >= 2


def spread(lst, k):
    """k entries of lst spread over it (first..last)."""
    if k >= len(lst):
        return list(lst)
    if k == 1:
        return [lst[len(lst) // 2]]
    return [lst[round(i * (len(lst) - 1) / (k - 1))] for i in range(k)]


def main():
    nobuild = "--no-build" in sys.argv
    items = load_items()
    if not nobuild:
        build_missing([BASE_MASKS] + [it["masks"] for it in items])
    aff = affected(items)
    G = json.load(open(os.path.join(ROOT, "game", "game.json"), encoding="utf-8"))
    tt = G["tower_tiers"]
    heroes = {tw for tw, v in tt.items() if v.get("hero")}
    # where each tower stands in its own tier scenarios (water towers on their water map)
    spots = {}
    for f in sorted(glob.glob(os.path.join(D, "*_[0-5][0-5][0-5].json"))):
        if not re.match(r"^[a-z]+_[0-5]{3}[.]json$", os.path.basename(f)):
            continue
        s = json.load(open(f))
        if not s.get("towers"):
            continue
        t = s["towers"][0]
        base = t["id"].split("-")[0]
        if base not in spots or (s["map"] == "Tutorial" and spots[base][0] != "Tutorial"):
            spots[base] = (s["map"], t["x"], t["y"])
    hero_sc = {}
    for f in sorted(glob.glob(os.path.join(D, "types", "t42", "*_l20_t42.json"))):
        s = json.load(open(f))
        hero_sc[s["towers"][0]["id"]] = (os.path.basename(f).split("_l20")[0], s)
    order = [tw for tw in tt if tw in PREFIX and tw in spots]
    play = json.load(open(os.path.join(D, "gaps", "play", "play_tutorial.json")))
    play["until_round"] = 30
    play["towers"] = [dict(t, upgrades=[u for u in t["upgrades"] if u["round"] <= 30]) for t in play["towers"] if t["place_round"] <= 30]
    hero_play = dict(play, towers=[dict(id="Quincy", x=-114.0, y=10.0, place_round=1, upgrades=[], checked=True)] + play["towers"])
    offs = {}
    summary = collections.defaultdict(lambda: collections.Counter())
    nochange = collections.defaultdict(list)
    ctl_i = 0
    for it in items:
        cat = CATS[it["cat"]]
        nm = it["name"]
        a = aff.get(nm)
        if a is None:
            print("no diff for", nm, "(mk file missing)")
            continue
        # affected (tower, tier) entries
        cand = {}
        for tw, tks in a["tiers"].items():
            cand.setdefault(tw, set()).update(tks)
        whole = {tw for tw, fs in a["base"].items() if set(fs) - {"cost"}} | {tw for tw, fs in a["tower"].items() if set(fs) - COST_ONLY_TOWER}
        for tw in whole:
            cand.setdefault(tw, set()).update(tt[tw]["tiers"])
        cost = any("upgrades" in fs for fs in a["tower"].values()) or any("cost" in fs for fs in a["base"].values())
        hs = sorted(tw for tw in cand if tw in heroes and tw in hero_sc)
        ts = [tw for tw in order if tw in cand]
        did = False
        # rounds: camo / lead hints
        rnd = 33 if "Camo" in nm else 28 if ("Lead" in nm or "Paint" in nm) else 63
        sfx = "" if rnd == 63 else f"_r{rnd}"
        mk = {"mk_nodes": [nm]}
        picks = []
        if ts:
            k = 4
            nt = min(len(ts), 4)
            chosen = spread(ts, nt)
            per = [k // nt + (1 if i < k % nt else 0) for i in range(nt)]
            has5 = False
            for tw, cnt in zip(chosen, per):
                cs = sorted((tk for tk in cand[tw] if canonical(tk)),
                            key=lambda tk: (max(range(3), key=lambda p: tk[p]), max(tk), tk))
                cs = [tk for tk in cs if tk != "000"] or cs or sorted(cand[tw])
                sel = spread(cs, cnt)
                if not has5:
                    five = [tk for tk in cs if "5" in tk]
                    if five and not any("5" in s for s in sel):
                        sel[-1] = five[0]
                has5 = has5 or any("5" in s for s in sel)
                picks += [(tw, tk) for tk in dict.fromkeys(sel)]
        for tw, tk in picks:
            pre = PREFIX[tw]
            mp, x, y = spots[tw]
            tid = f"{tw}-{tk}"
            base = dict(map=mp, round=rnd, frames=3600, ability_auto=True, towers=[dict(id=tid, x=x, y=y)])
            put(cat, dict(base, name=f"{pre}_{tk}_mk{nm}_on", **mk))
            off = f"{pre}_{tk}_mk_off{sfx}"
            if off not in offs:
                offs[off] = cat
                put(cat, dict(base, name=off))
            summary[cat]["tier"] += 1
            did = True
        for hw in hs[:2]:
            pre, hs_ = hero_sc[hw]
            base = {k: v for k, v in hs_.items() if k not in ("name", "towers", "round", "frames", "ability", "seed")}
            base.update(round=rnd, frames=3600, ability_auto=True, towers=[dict(hs_["towers"][0], level=20)])
            put(cat, dict(base, name=f"{pre}_l20_mk{nm}_on", **mk))
            off = f"{pre}_l20_mk_off{sfx}"
            if off not in offs:
                offs[off] = cat
                put(cat, dict(base, name=off))
            summary[cat]["hero"] += 1
            did = True
        if did:
            # control: a tier of the same tower (else another tower) the item does not change
            ctl = None
            pool = []
            for tw in (ts[:1] or []):
                pool += [(tw, tk) for tk in ("200", "020", "002", "300", "030", "003", "100", "010", "001") if tk not in cand[tw]]
            others = [tw for tw in order if tw not in cand]
            for j in range(len(others)):
                tw = others[(ctl_i + j) % len(others)]
                pool.append((tw, "200"))
            ctl_i += 1
            if pool:
                tw, tk = pool[0]
                pre = PREFIX[tw]
                mp, x, y = spots[tw]
                put(cat, dict(name=f"{pre}_{tk}_mk{nm}_ctl", map=mp, round=rnd, frames=3600, ability_auto=True,
                              towers=[dict(id=f"{tw}-{tk}", x=x, y=y)], **mk))
                off = f"{pre}_{tk}_mk_off{sfx}"
                if off not in offs:
                    offs[off] = cat
                    put(cat, dict(name=off, map=mp, round=rnd, frames=3600, ability_auto=True, towers=[dict(id=f"{tw}-{tk}", x=x, y=y)]))
                summary[cat]["control"] += 1
        # real-cash game: no tower data change (or costs / global sections)
        if not did or cost or a["top"]:
            pl = hero_play if it["cat"] == 4 else play
            tag = "play_hero" if it["cat"] == 4 else "play"
            put(cat, dict(pl, name=f"{tag}_mk{nm}_on", **mk))
            off = f"{tag}_mk_off"
            if off not in offs:
                offs[off] = cat
                put(cat, dict(pl, name=off))
            summary[cat]["play"] += 1
        if not (a["tiers"] or a["tower"] or a["base"] or a["top"]):
            nochange[cat].append(nm)
    print(f"{n} scenarios under {os.path.relpath(OUT, REPO)}")
    for c in CATS:
        files = glob.glob(os.path.join(OUT, c, "*.json"))
        print(f"  {c}: {len(files)} scenarios ({dict(summary[c])}); items {sum(1 for i in items if CATS[i['cat']] == c)}")
    print("items with no detectable data change:")
    for c in CATS:
        if nochange[c]:
            print(f"  {c}: {', '.join(nochange[c])}")


if __name__ == "__main__":
    main()

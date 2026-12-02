"""Update day, the recordings side: which recordings a BTD6 update makes outdated, and what to record.

    python tools/update/update_report.py OLD_EXTRACTED NEW_EXTRACTED [--write] [--gap-prefix SUFFIX]

OLD / NEW are local_extracted folders (game/game.json, ui/prefabs). It prints:
  1. per tower / hero: the tiers (hero levels) whose values changed, ignoring bookkeeping keys
     (sources, runtimeTypeIndex, stamp) and keys only NEW has (new fields read nothing old);
  2. the recordings under research/dumps/recordings/pending whose scenario uses a changed tier (a
     hero at or above its first changed level), per set: these need re-recording;
  3. changed tiers no recording covers: gap scenarios to record;
  4. UI health: per prefab, sprites the extraction could not resolve ("?<id>") and prefabs NEW lacks
     (an exporter looking in a bundle the update moved: the 58.0 heroes screen).
With --write: pins each affected recording's seed ("# seed" line) into its scenario so the
re-recording replays the same game, writes the gap scenarios (from a scenario of the same tower,
named <prefix>_<tier><SUFFIX>, default "_new"), and writes research/dumps/update/rerecord.txt and
gaps.txt (names for tools/mod/record.sh). Then record, and sort with
tools/rec/rec_diff.py --sort (keeps an old recording when the game played it the same).
Reads local data only; the report names game data, so it stays in research/dumps (git-ignored).
"""
import collections
import glob
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCEN = os.path.join(ROOT, "tools/mod/scenarios")
RECS = os.path.join(ROOT, "research/dumps/recordings/pending")
OUT = os.path.join(ROOT, "research/dumps/update")
SKIP = {"sources", "runtimeTypeIndex", "stamp"}


def diff(a, b, path=""):
    if isinstance(a, dict) and isinstance(b, dict):
        out = []
        for k in a:
            if k in SKIP:
                continue
            if k not in b:
                out.append(f"{path}/{k} gone")
            else:
                out += diff(a[k], b[k], f"{path}/{k}")
        return out
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return [f"{path}: {len(a)} -> {len(b)} entries"]
        return [d for i, (x, y) in enumerate(zip(a, b)) for d in diff(x, y, f"{path}[{i}]")]
    # (Floats written at another precision by a newer exporter are the same value.)
    if isinstance(a, float) and isinstance(b, (int, float)) and abs(a - b) <= 1e-5 * max(1.0, abs(a)):
        return []
    return [] if a == b else [f"{path}: {str(a)[:40]} -> {str(b)[:40]}"]


def changed_tiers(old, new):
    """{tower: "NEW" | {tier: [differences]}}."""
    ch = {}
    for name, tb in new["tower_tiers"].items():
        ta = old["tower_tiers"].get(name)
        if ta is None:
            ch[name] = "NEW"
            continue
        tiers = {}
        for k, v in tb["tiers"].items():
            d = ["new tier"] if k not in ta["tiers"] else diff(ta["tiers"][k], v)
            if d:
                tiers[k] = d
        base = diff(old["towers"].get(name, {}), new["towers"].get(name, {}))
        if base:
            tiers["base"] = base
        if tiers:
            ch[name] = tiers
    return ch


def hero_from(tiers):
    """A hero's first changed level ("base" counts from level 1)."""
    lv = [1 if k == "base" else int(k[:-2]) for k in tiers]
    return min(lv) if lv else None


def scenario(name):
    p = os.path.join(SCEN, name + ".json")
    return json.load(open(p, encoding="utf-8")) if os.path.exists(p) else None


def uses(sc, ch, heroes):
    why = []
    for t in sc.get("towers", []):
        base, _, tier = t.get("id", "").partition("-")
        c = ch.get(base)
        if c is None:
            continue
        if c == "NEW":
            continue  # (recorded on the new version already)
        if base in heroes:
            m = hero_from(c)
            if m is not None and t.get("level", 1) >= m:
                why.append(f"{base} l{t.get('level', 1)}")
        elif "base" in c or (tier or "000") in c:
            why.append(t["id"])
    return why


def seed_of(rec):
    for line in open(rec, encoding="utf-8", errors="ignore"):
        if line.startswith("# seed "):
            return int(line.split()[2])
        if line.startswith("F "):
            return None
    return None


def ui_health(old_root, new_root):
    def scan(root):
        res = {}
        for p in glob.glob(os.path.join(root, "ui/prefabs/*.json")):
            s = open(p, encoding="utf-8").read()
            res[os.path.basename(p)] = len(re.findall(r'"\?-?\d+"', s))
        return res
    a, b = scan(old_root), scan(new_root)
    print(f"\n== UI health: prefabs {len(a)} -> {len(b)}, unresolved sprites {sum(a.values())} -> {sum(b.values())}")
    gone = sorted(k for k in a if k not in b)
    if gone:
        print(f"  prefabs NEW lacks ({len(gone)}): {', '.join(gone[:30])}{' ...' if len(gone) > 30 else ''}")
    worse = sorted(((b[k] - a.get(k, 0), k) for k in b if b[k] > a.get(k, 0)), reverse=True)
    for d, k in worse[:20]:
        print(f"  {k}: unresolved sprites {a.get(k, 0)} -> {b[k]}")
    for name in ("catalog_sprite_paths.json", "catalog_sprites.json", "catalog_prefabs.json"):
        try:
            na = len(json.load(open(os.path.join(old_root, name), encoding="utf-8")))
            nb = len(json.load(open(os.path.join(new_root, name), encoding="utf-8")))
            flag = "  <- SHRANK" if nb < na * 0.9 else ""
            print(f"  {name}: {na} -> {nb}{flag}")
        except (OSError, ValueError):
            pass


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    write = "--write" in sys.argv
    suffix = "_new"
    if "--gap-prefix" in sys.argv:
        suffix = sys.argv[sys.argv.index("--gap-prefix") + 1]
        args.remove(suffix)
    old_root, new_root = args[:2]
    old = json.load(open(os.path.join(old_root, "game/game.json"), encoding="utf-8"))
    new = json.load(open(os.path.join(new_root, "game/game.json"), encoding="utf-8"))
    ch = changed_tiers(old, new)
    heroes = {k for k, v in new["tower_tiers"].items() if v.get("hero")}

    print("== 1. Changed towers / heroes")
    for name, c in sorted(ch.items()):
        if c == "NEW":
            print(f"  {name}: NEW (make it exact from scratch)")
            continue
        k0 = sorted(c)[0]
        print(f"  {name}{' (hero)' if name in heroes else ''}: {len(c)} tiers {sorted(c)[:14]} | e.g. {k0}: {c[k0][:2]}")
    for sec in ("bloons", "rounds", "freeplay", "modes", "income_set", "power_towers", "power_projectiles", "geraldo", "map"):
        if sec in old and sec in new:
            d = diff(old[sec], new[sec])
            if d:
                print(f"  {sec}: {len(d)} values changed, e.g. {d[:2]}  <- touches EVERY recording using it")

    print("\n== 2. Outdated recordings (scenario uses a changed tier)")
    affected, covered = collections.defaultdict(list), collections.defaultdict(set)
    unaffected = noscn = 0
    for rec in sorted(glob.glob(os.path.join(RECS, "*/*.rec"))):
        st, n = os.path.basename(os.path.dirname(rec)), os.path.basename(rec)[:-4]
        if st.endswith("_old") or st.startswith("_old"):
            continue  # (archived superseded recordings)
        sc = scenario(n)
        if sc is None:
            noscn += 1
            continue
        for t in sc.get("towers", []):
            base, _, tier = t.get("id", "").partition("-")
            covered[base].add(tier or "000")
        why = uses(sc, ch, heroes)
        if why:
            affected[st].append((n, why, rec))
        else:
            unaffected += 1
    total = sum(len(v) for v in affected.values())
    print(f"  {total} outdated, {unaffected} still valid, {noscn} without a scenario")
    for st, v in sorted(affected.items(), key=lambda x: -len(x[1])):
        print(f"  {st}: {len(v)} (e.g. {v[0][0]}: {v[0][1]})")

    print("\n== 3. Changed tiers with no recording")
    # (Scenarios already written but not recorded yet count as covered.)
    written = collections.defaultdict(set)
    for p in glob.glob(os.path.join(SCEN, "*.json")):
        try:
            ts = json.load(open(p, encoding="utf-8")).get("towers", [])
        except ValueError:
            continue
        for t in ts:
            base, _, tier = t.get("id", "").partition("-")
            written[base].add(tier or "000")
    gaps, unrecorded = [], []
    for name, c in sorted(ch.items()):
        if c == "NEW" or name in heroes:
            continue
        for tier in sorted(k for k in c if k != "base"):
            if tier not in covered.get(name, ()):
                (unrecorded if tier in written.get(name, ()) else gaps).append((name, tier))
    print(f"  scenario written, not recorded yet: {len(unrecorded)}")
    print(f"  no scenario {len(gaps)}:{', '.join(f'{n}-{t}' for n, t in gaps[:40])}{' ...' if len(gaps) > 40 else ''}")

    ui_health(old_root, new_root)

    if not write:
        print("\n(--write: pin seeds, write gap scenarios and the name lists)")
        return
    os.makedirs(OUT, exist_ok=True)
    pinned = 0
    names = []
    for v in affected.values():
        for n, _, rec in v:
            names.append(n)
            sc, seed = scenario(n), seed_of(rec)
            if seed is not None and sc.get("seed") != seed:
                sc["seed"] = seed
                json.dump(sc, open(os.path.join(SCEN, n + ".json"), "w", encoding="utf-8"))
                pinned += 1
    # Gap scenarios: a scenario of the same tower as the template (prefix = its name before "_").
    templates = {}
    for p in sorted(glob.glob(os.path.join(SCEN, "*.json"))):
        try:
            sc = json.load(open(p, encoding="utf-8"))
        except ValueError:
            continue
        ts = sc.get("towers", [])
        if len(ts) == 1 and "-" in ts[0].get("id", "") and not sc.get("mk") and "_" in sc.get("name", ""):
            templates.setdefault(ts[0]["id"].split("-")[0], sc)
    gap_names = []
    for name, tier in gaps:
        t = templates.get(name)
        if t is None:
            print(f"  no template scenario for {name}: write {name}-{tier} by hand")
            continue
        sc = json.loads(json.dumps(t))
        prefix = t["name"].split("_")[0]
        sc["name"] = f"{prefix}_{tier}{suffix}"
        sc["towers"][0]["id"] = f"{name}-{tier}"
        sc.pop("seed", None)
        p = os.path.join(SCEN, sc["name"] + ".json")
        if not os.path.exists(p):
            json.dump(sc, open(p, "w", encoding="utf-8"))
        gap_names.append(sc["name"])
    open(os.path.join(OUT, "rerecord.txt"), "w").write("\n".join(names) + "\n")
    open(os.path.join(OUT, "gaps.txt"), "w").write("\n".join(gap_names) + "\n")
    print(f"\nseeds pinned {pinned}; {len(names)} to re-record ({OUT}/rerecord.txt); {len(gap_names)} gap scenarios ({OUT}/gaps.txt)")


if __name__ == "__main__":
    main()

"""Bloon-type coverage: every single-path tier of every tower (and each hero at levels 10 and
20) against the round where one bloon type dominates (picked from the game's round data), with
abilities on auto, so a tier whose attack can or can't hit that type shows up in a recording.
Early rounds take tiers 1-4, late rounds tiers 3-5. Writes tools/mod/scenarios/types/t<round>/."""
import json, os, re
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenarios")
EARLY = {17: "regrow", 20: "black", 22: "white", 28: "lead", 33: "camo"}
LATE = {42: "rainbow", 44: "zebra", 46: "fortified ceramic", 60: "bfb", 62: "purple", 93: "ddt"}
tier = re.compile(r"^([a-z]+)_(00[1-5]|0[1-5]0|[1-5]00)\.json$")
hero = re.compile(r"^([a-z]+)_l20_r80\.json$")
n = 0
for rnd in list(EARLY) + list(LATE):
    out = os.path.join(D, "types", f"t{rnd}"); os.makedirs(out, exist_ok=True)
    tiers = range(1, 5) if rnd in EARLY else range(3, 6)
    for f in sorted(os.listdir(D)):
        m, h = tier.match(f), hero.match(f)
        if m and max(int(c) for c in m.group(2)) not in tiers:
            continue
        if not (m or h):
            continue
        base = json.load(open(os.path.join(D, f)))
        for lvl in ([10, 20] if h else [None]):
            s = dict(base)
            stem = f"{h.group(1)}_l{lvl}" if h else f[:-5]
            s["name"] = f"{stem}_t{rnd}"
            s.update(round=rnd, frames=3600, quit=True, ability_auto=True, cash=max(s.get("cash", 0), 10000000))
            if h:
                s["towers"] = [dict(t, level=lvl) if "level" in t else t for t in s["towers"]]
            for k in [k for k in s if k.startswith(("end", "perf", "sell"))]:
                del s[k]
            json.dump(s, open(os.path.join(out, s["name"] + ".json"), "w"))
            n += 1
print(n)

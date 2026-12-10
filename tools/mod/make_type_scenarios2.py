"""More bloon-type coverage (after make_type_scenarios.py):
  xpath: every tower's tier-5 crosspaths (5-2-0 5-0-2 2-5-0 0-5-2 2-0-5 0-2-5) against every
         type round, since a crosspath can add a damage type or camo detection;
  buff:  each land tower's tier-2s (and base) next to a support that changes what it can hit
         (Village 0-2-0 Radar Scanner, Village 0-3-0 MIB, Alchemist 2-0-0 Acidic Mixture Dip)
         against the lead, camo, black and purple rounds.
Writes tools/mod/scenarios/types_xpath/t<round>/ and types_buff/t<round>/."""
import json, os, re
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenarios")
ROUNDS = [17, 20, 22, 28, 33, 42, 44, 46, 60, 62, 93]
BUFF_ROUNDS = [20, 28, 33, 62]
SPOT = (-112.815414, -30.9)
BESIDE = (-96.815414, -30.9)
BUFFERS = {"v020": "MonkeyVillage-020", "v030": "MonkeyVillage-030", "a200": "Alchemist-200"}


def fix(s, name, rnd):
    s = dict(s)
    s["name"] = name
    s.update(round=rnd, frames=3600, quit=True, ability_auto=True, cash=max(s.get("cash", 0), 10000000))
    for k in [k for k in s if k.startswith(("end", "perf", "sell"))]:
        del s[k]
    return s


n = 0
seen = set()  # one scenario per tower id + tiers (some towers have two name prefixes)
for f in sorted(os.listdir(D)):
    m = re.match(r"^([a-z]+)_(520|502|250|052|205|025)\.json$", f)
    if not m:
        continue
    base = json.load(open(os.path.join(D, f)))
    if base["towers"][0]["id"] in seen:
        continue
    seen.add(base["towers"][0]["id"])
    for r in ROUNDS:
        out = os.path.join(D, "types_xpath", f"t{r}"); os.makedirs(out, exist_ok=True)
        s = fix(base, f"{f[:-5]}_t{r}", r)
        json.dump(s, open(os.path.join(out, s["name"] + ".json"), "w")); n += 1
for f in sorted(os.listdir(D)):
    m = re.match(r"^([a-z]+)_(000|200|020|002)\.json$", f)
    if not m or m.group(1) in ("monkeyvillage", "village", "alch", "alchemist") or m.group(1).startswith("x_"):
        continue
    base = json.load(open(os.path.join(D, f)))
    t = base["towers"]
    if t[0]["id"] in seen:
        continue
    seen.add(t[0]["id"])
    if base.get("map") != "Tutorial" or len(t) != 1 or abs(t[0]["x"] - SPOT[0]) > 0.01 or abs(t[0]["y"] - SPOT[1]) > 0.01:
        continue
    for bk, bid in BUFFERS.items():
        for r in BUFF_ROUNDS:
            out = os.path.join(D, "types_buff", f"t{r}"); os.makedirs(out, exist_ok=True)
            s = fix(base, f"{f[:-5]}_{bk}_t{r}", r)
            s["towers"] = [{"id": bid, "x": BESIDE[0], "y": BESIDE[1]}] + t
            json.dump(s, open(os.path.join(out, s["name"] + ".json"), "w")); n += 1
print(n)

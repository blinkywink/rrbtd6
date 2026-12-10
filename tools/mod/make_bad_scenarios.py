"""BAD-coverage scenarios: every tier-5, every paragon and every level-20 hero against
round 100's BAD (abilities on auto), so an effect the game refuses on BADs shows up in a
recording. Writes tools/mod/scenarios/bad/<name>_bad.json."""
import json, os, re, sys
d = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenarios")
out = os.path.join(d, "bad"); os.makedirs(out, exist_ok=True)
pat = re.compile(r"^([a-z]+_(500|050|005)|[a-z]+_paragon_r40|[a-z]+_l20_r80)\.json$")
n = 0
for f in sorted(os.listdir(d)):
    if not pat.match(f):
        continue
    s = json.load(open(os.path.join(d, f)))
    s["name"] = f[:-5].replace("_r40", "").replace("_r80", "") + "_bad"
    s.update(round=100, frames=7400, quit=True, ability_auto=True, cash=max(s.get("cash", 0), 10000000))
    for k in [k for k in s if k.startswith(("end", "perf", "sell"))]:
        del s[k]
    json.dump(s, open(os.path.join(out, s["name"] + ".json"), "w"))
    n += 1
print(n, "scenarios in", out)

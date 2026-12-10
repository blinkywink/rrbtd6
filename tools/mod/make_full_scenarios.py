"""All-rounds runs: every map from round 1 through freeplay to round 140 with that map's
checked Dart Monkey 2-0-5 spot (map_<key>_dart_205_r40), 2^50 start lives (exact in f32 and f64; a billion ran out by round 97) (`# lives`) so
leaks never end the game, abilities on auto. Tests pathing, round sets, freeplay scaling and map
mechanics over a whole game. Writes tools/mod/scenarios/full140/full_<key>.json."""
import json, os, re
D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scenarios")
out = os.path.join(D, "full140"); os.makedirs(out, exist_ok=True)
n = 0
for f in sorted(os.listdir(D)):
    m = re.match(r"^map_([a-z0-9]+)_dart_205_r40\.json$", f)
    if not m:
        continue
    s = json.load(open(os.path.join(D, f)))
    s.update(name=f"full_{m.group(1)}", round=1, until_round=140, frames=2000000, lives=2.0 ** 50,
             freeplay=True, quit=True, ability_auto=True, cash=max(s.get("cash", 0), 10000000))
    json.dump(s, open(os.path.join(out, s["name"] + ".json"), "w"))
    n += 1
print(n)

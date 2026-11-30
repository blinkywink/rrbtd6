"""Write the mk_sub scenarios: Monkey Knowledge subsets (scenario mk_masks) on mk_t4's towers and the
paragons.

    python -I tools/rec/mk_subset_scenarios.py      # tools/mod/scenarios/*_mks<k>.json, *_pop.json

Eight fixed subsets (every item on with odds 1/2, seed 6), one per tower in turn, so only eight
game-data files (tools/rec/mk_subset.py build) cover them; and each paragon_mk scenario with the
recorded set plus ParagonOfPower (Support bit 21, which the owner's set lacks). Prints the scenario
names and the masks to build.
"""
import json
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
SC = os.path.join(HERE, "..", "mod", "scenarios")
BITS = [32, 30, 22, 22, 13, 15]
TOWERS = ["alchemist", "bananafarm", "beasthandler", "bombshooter", "boomerangmonkey", "dartlinggunner", "dartmonkey",
          "desperado", "druid", "engineermonkey", "gluegunner", "helipilot", "icemonkey", "mermonkey", "monkeyace",
          "monkeybuccaneer", "monkeysub", "monkeyvillage", "mortarmonkey", "ninjamonkey", "snipermonkey", "spikefactory",
          "supermonkey", "tackshooter", "wizardmonkey"]
POP = "ffffffff,3fffffff,3fffff,3fffff,1fff,7fff"


def main():
    rng = random.Random(6)
    subsets = [",".join(f"{sum(rng.getrandbits(1) << i for i in range(n)):x}" for n in BITS) for _ in range(8)]
    names, k = [], 0
    for t in TOWERS:
        for tier in ("004", "040", "400"):
            src = os.path.join(SC, f"{t}_{tier}_mk.json")
            if not os.path.exists(src):
                continue
            s = json.load(open(src, encoding="utf-8"))
            s["name"] = f"{t}_{tier}_mks{k % 8}"
            s["mk_masks"] = subsets[k % 8]
            k += 1
            names.append(s["name"])
            json.dump(s, open(os.path.join(SC, s["name"] + ".json"), "w", encoding="utf-8"))
    for f in sorted(os.listdir(SC)):
        if f.endswith("_paragon_mk.json"):
            s = json.load(open(os.path.join(SC, f), encoding="utf-8"))
            s["name"] = s["name"][:-3] + "_pop"
            s["mk_masks"] = POP
            names.append(s["name"])
            json.dump(s, open(os.path.join(SC, s["name"] + ".json"), "w", encoding="utf-8"))
    print(" ".join(names))
    print(" ".join(subsets + [POP]))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Add each tower tier's `hover` (HoverMovementModel inside its AirUnitModel: the Bloonscrapper's
x-x-3+ flight, P-HOVER) to built game data without rebuilding it: tools/assets/build_game_data.py
exports it from now on.

    python -I tools/rec/patch_hover.py <local_extracted> <game.json> [<more .json> ...]

Keyed by the TowerModel name (<baseId>-<tiers>). Files are rewritten in place.
"""
import json
import os
import sys

KEYS = ("minSpeed", "maxSpeed", "decelerateAngle", "minTurnSpeed", "maxTurnSpeed", "acceleration", "deceleration",
        "maxTiltAngle", "stayInTowerRange", "chargeSpeedMultiplier", "chargeSuctionRateMultiplier", "chargeRadius",
        "speedBoostPerRedPopped", "speedBoostPerRainbowPopped", "speedBoostPerBfbPopped", "speedBoostMax",
        "terrainSpeedModifier", "chargeCooldown", "chargeRefreshAfterLeak", "maxChargeDuration", "speedBoostDuration")


def patrol_of(items, tobj):
    """As tools/assets/build_game_data.py's patrol_of (PatrolPointsSettingModel, "Patrol Points")."""
    for b in items(tobj["f"]["behaviors"]):
        if not b or b["type"] not in ("AttackModel", "AttackAirUnitModel"):
            continue
        at = 0
        for x in items(b["f"]["behaviors"]):
            if not x:
                continue
            if x["type"] == "PatrolPointsSettingModel":
                return {"at": at, "pointSwitchDistanceSquared": x["f"].get("pointSwitchDistanceSquared", 0.0),
                        "lockToInsideTowerRange": bool(x["f"].get("lockToInsideTowerRange"))}
            if any(x["type"].startswith("Target" + m) for m in ("First", "Last", "Close", "Strong")):
                at += 1
    return None


def read_text(path):
    """A decoded file, or its zstd-packed form (tools/assets/pack_storage.py)."""
    if os.path.exists(path):
        return open(path, encoding="utf-8").read()
    import zstandard
    with open(path + ".zst", "rb") as f:
        return zstandard.ZstdDecompressor().stream_reader(f).read().decode("utf-8")


def hovers(root):
    objs = {}
    for line in read_text(os.path.join(root, "decoded", "named", "objects.jsonl")).splitlines():
        r = json.loads(line)
        objs[r["i"]] = r
    conts = json.loads(read_text(os.path.join(root, "decoded", "named", "containers.json")))

    def items(v):
        if isinstance(v, dict) and "$ref" in v:
            c = conts.get(str(v["$ref"]))
            if c:
                return [objs.get(i) for i in c["items"]]
        return []

    out = {}
    for o in objs.values():
        if o["type"] != "TowerModel":
            continue
        bs = items(o["f"].get("behaviors"))
        for k, a in enumerate(bs):
            if not a or a["type"] != "AirUnitModel":
                continue
            for b in items(a["f"].get("behaviors")):
                if b and b["type"] == "HoverMovementModel":
                    h = {key: b["f"].get(key) for key in KEYS}
                    h["before"] = sum(1 for x in bs[:k] if x and x["type"] in ("AttackModel", "AttackAirUnitModel"))
                    h["patrol"] = patrol_of(items, o)
                    out[o["f"]["_name"]] = h
    return out


def main():
    root, files = sys.argv[1], sys.argv[2:]
    hv = hovers(root)
    for p in files:
        g = json.load(open(p, encoding="utf-8"))
        n = 0
        for base, tw in g.get("tower_tiers", {}).items():
            for key, tier in tw.get("tiers", {}).items():
                h = hv.get(f"{base}-{key}")
                if tier.get("hover") != h:
                    tier["hover"] = h
                    n += 1
        with open(p, "w", encoding="utf-8") as f:
            json.dump(g, f, indent=1)
        print(f"{p}: {n} tiers set, {len(hv)} hover models")


if __name__ == "__main__":
    main()

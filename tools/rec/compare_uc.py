"""Read local UCC ModByteLoader tables for an offline parity audit, without executing C#."""

import argparse
import collections
import io
import json
from pathlib import Path
import re
import struct

import zstandard as z

# Empty prefabs mapped to #empty by tools/assets/build_display_plan.py.
EMPTY = {"6f709716c169ccf4b8e4169bb868d190", "ea93504240deadd41aed8f22737322c9"}


def load(folder, name):
    cs = (folder / "Loaders" / (name + "Loader.cs")).read_text(encoding="utf-8-sig")
    filename = re.search(r'BytesFileName => "([^"]+)"', cs)[1]
    stream = io.BytesIO((folder / "Bytes" / filename).read_bytes())

    def integer():
        return struct.unpack("<i", stream.read(4))[0]

    def string():
        length = 0
        for shift in range(0, 35, 7):
            byte = stream.read(1)[0]
            length |= (byte & 127) << shift
            if byte < 128:
                return stream.read(length).decode()
        raise ValueError("invalid string length")

    readers = dict(
        Int32=integer,
        String=string,
        Boolean=lambda: bool(stream.read(1)[0]),
        Single=lambda: struct.unpack("<f", stream.read(4))[0],
        UInt16=lambda: struct.unpack("<H", stream.read(2))[0],
    )

    def reader(line):
        fields = [readers[k] for k in re.findall(r"br.Read(\w+)\(", line)]
        if "? null" in line:
            assert len(fields) == 2
            return lambda: None if fields[0]() else fields[1]()
        if len(fields) == 1:
            return fields[0]
        return lambda: tuple(fn() for fn in fields)

    methods = dict(re.findall(r"private void (\w+)\([^)]*\) \{(.*?)\n\t\}", cs, re.S))
    objects = [None]
    size = integer()

    def populate(method, start, count):
        code = methods[method]
        parent = re.search(r"(Set_v_\w+_Fields)\(start, count\)", code)
        if parent:
            populate(parent[1], start, count)
        code = re.sub(r"(\w+)Field\.SetValue\(v,\s*", r"v.\1 = ", code)
        fields = [
            (k, reader(v))
            for k, v in re.findall(r"v\.([\w.]+) = (.*br\.Read.*);", code)
        ]
        for idx in range(start, start + count):
            for k, fn in fields:
                objects[idx][k] = fn()

    for line in cs.split(" Load(byte[] bytes) {")[1].splitlines():
        op = re.split("[<(]", line.strip())[0]
        if op.startswith("Read_String_v_"):
            fields = [
                reader(s)
                for s in methods[op].splitlines()
                if "var key =" in s or "var value =" in s
            ]
            for _ in range(integer()):
                objects.append({fields[0](): fields[1]() for _ in range(integer())})
        elif op.startswith(("Read_a_", "Read_l_")):
            fn = reader(
                next(
                    s
                    for s in methods[op].splitlines()
                    if "arr[j]" in s or "arr.Add(" in s
                )
            )
            for _ in range(integer()):
                objects.append([fn() for _ in range(integer())])
        elif op in ("CreateArraySet", "CreateListSet"):
            for _ in range(integer()):
                objects.append(integer())
        elif op in ("Create_Model_Records", "Create_Records"):
            kind = line.split("<")[-1].split(">")[0].split(".")[-1]
            count = integer()
            assert 0 <= count <= size - len(objects)
            objects.extend({"type": kind} for _ in range(count))
        elif op.startswith("Set_v_"):
            populate(op, integer(), integer())
        elif op in ("LinkArray", "LinkList"):
            for _ in range(integer()):
                idx = integer()
                objects[idx] = [integer() for _ in range(objects[idx])]
    root = objects[integer()]
    assert not stream.read(1) and len(objects) == size
    return objects, root


def parts(objects, obj, key="behaviors"):
    return [objects[i] for i in (objects[obj[key]] or []) if i]


def check_air(objects, attacks, targets, tiers, k, totals, diff):
    """Replay the weapon selection and rates in FixBloonscrapperAirUnit."""

    def lookup(key, name):
        return next(
            (a["weapons"][0] for a in tiers[key]["attacks"] if a["model_name"] == name),
            None,
        )

    for target in targets:
        air = target["model_name"]
        ground = air.replace("AttackAirUnitModel", "AttackModel").replace(
            "AttackAirUnit_", "Attack_"
        )
        original = next((a for a in attacks if a["_name"] == ground), None)
        if original is None:
            # Retained air attacks without a matching ground attack keep the byte table weapon.
            original = next(a for a in attacks if a["_name"] == air)
        w = parts(objects, original, "weapons")[0]
        actual = target["weapons"][0]
        template = lookup("00" + k[2], air)
        if template is None or original["type"] == "AttackAirUnitModel":
            # Conversion copies the ground weapon, replacing only emission and firing rules.
            rate = w["rate"]
            anim = w["animation"]
            offset = w["animationOffset"]
            point = [w["eject" + axis] for axis in "XYZ"]
            display = objects[w["projectile"]]["display"]
        else:
            rate = template["rate"]
            anim = template["anim_state"]
            offset = template["animation_offset"]
            point = template["eject"]
            display = template["projectile"]["display"]
            for path in range(2):
                level = int(k[path])
                if level == 0:
                    continue

                def key(t, bottom="0"):
                    return (str(t) + "0" if path == 0 else "0" + str(t)) + bottom

                cross = lookup(key(min(2, level), k[2]), air)
                if cross:
                    rate *= cross["rate"] / template["rate"]
                if w["_name"] != "WeaponModel_" + template["name"]:
                    continue
                for i in range(2, level):
                    ancestor = lookup(key(i), ground)
                    if ancestor:
                        right = lookup(key(level), ground)
                        if right:
                            rate *= right["rate"] / ancestor["rate"]
                        break
        totals["intervals"] += 1
        totals["projectiles"] += 1
        if abs(actual["rate"] - rate) > 0.0001:
            diff["air_rate"] += 1
        if (
            actual["anim_state"] != anim
            or abs(actual["animation_offset"] - offset) > 0.0001
        ):
            diff["air_animation"] += 1
        if any(abs(a - b) > 0.0001 for a, b in zip(actual["eject"], point)):
            diff["air_eject"] += 1
        shot = actual["projectile"]["display"]
        if display != shot and not (shot == "#empty" and display in EMPTY):
            diff["air_shot"] += 1


def compare(u, root, cache):
    # Header contains the model cache digest. Use a trusted local pack with only UCC enabled.
    data = json.loads(z.open(cache, "rb").read()[32:])
    towers = data["tower_tiers"] | {
        k: v["tiers"] for k, v in data["power_towers"].items()
    }
    f = io.BufferedReader(z.open(root / "decoded/named/objects.jsonl.zst", "rb"))
    v = json.loads(z.open(root / "decoded/values.json.zst", "rb").read())
    objs = {
        x["i"]: x
        for l in f
        if any(
            b'"type": "' + kind + b'"' in l
            for kind in (
                b"TowerModel",
                b"AttackModel",
                b"AttackAirUnitModel",
                b"DisplayModel",
            )
        )
        for x in [json.loads(l)]
    }

    def beh(x):
        return [
            objs[i]
            for i in v.get(str((x["f"].get("behaviors") or {}).get("$ref")), {}).get(
                "items", []
            )
            if i in objs
        ]

    base = {}
    for t in objs.values():
        if t["type"] != "TowerModel":
            continue
        n = t["f"]["baseId"]
        k = t["f"]["_name"].split("-")[-1] if "-" in t["f"]["_name"] else "000"
        attacks = [b for b in beh(t) if b["type"].startswith("Attack")]
        disp = [
            next(
                (x["f"]["display"] for x in beh(b) if x["type"] == "DisplayModel"), None
            )
            for b in attacks
        ]
        base[n, k] = (t["f"]["display"], t["f"]["portrait"], disp)
    totals = collections.Counter()
    for f in sorted((u / "Loaders").glob("*Loader.cs")):
        n = f.stem[:-6]
        o, r = load(u, n)
        table = towers[n]
        models = root / "models" / n / "tiers"
        index = models / "attack.json"
        visuals = json.loads(index.read_text()) if index.exists() else {}
        diff = collections.Counter()
        for t in parts(o, r):
            k = t["_name"].split("-")[-1]
            totals["checked"] += 1
            state = table["tiers"][k]
            origin = table["look_like"][k]
            body, portrait, _ = base[n, origin]
            if body != t["display"]:
                diff["body"] += 1
            if (
                portrait != t["portrait"]
                or state["portrait"] != table["tiers"][origin]["portrait"]
            ):
                diff["portrait"] += 1
            if abs(t["range"] - state["range"]) > 0.001:
                diff["range"] += 1
            attacks = [
                x
                for x in parts(o, t)
                if x["type"] in ("AttackModel", "AttackAirUnitModel")
            ]
            # Bytes are from before post-merge fixes. Account for the runtime
            # changes in FixPowersPro, FixBloonscrapperAirUnit and FixSmallRanges.
            totals["layouts"] += 1
            abilities = [b for b in parts(o, t) if b["type"] == "AbilityModel"]
            if n == "TechBotPrime" and int(k[2]) >= 1:
                abilities = [
                    a
                    for a in abilities
                    if a["_name"] != "AbilityModel_AmbushTechAbility"
                ]
            totals["abilities_checked"] += len(abilities)
            for a, b in zip(abilities, state["abilities"]):
                expected_cd = (
                    60 if n == "MonkeyBoostPro" and int(k[1]) >= 1 else a["cooldown"]
                )
                if abs(expected_cd - b["cooldown"]) > 0.001:
                    diff["cooldowns"] += 1
            if len(abilities) != len(state["abilities"]):
                diff["abilities"] += 1
            elif [a["displayName"] for a in abilities] != [
                a["name"] for a in state["abilities"]
            ]:
                diff["names"] += 1

            if n == "Bloonscrapper" and int(k[2]) >= 3:
                air = [a["_name"] for a in attacks if a["type"] == "AttackAirUnitModel"]
                for a in attacks:
                    if a["type"] == "AttackModel":
                        converted = (
                            a["_name"]
                            .replace("AttackModel", "AttackAirUnitModel")
                            .replace("Attack_", "AttackAirUnit_")
                        )
                        if converted not in air:
                            air.append(converted)
                if air != [a["model_name"] for a in state["attacks"]]:
                    diff["air"] += 1
                else:
                    check_air(
                        o, attacks, state["attacks"], table["tiers"], k, totals, diff
                    )
                totals["air_states"] += 1
                continue
            if n == "TechBotPrime" and int(k[2]) >= 1:
                attacks = attacks[1:]
            lines = [
                a
                for a in attacks
                if any(
                    o[w["emission"]]["type"] == "LineProjectileEmissionModel"
                    for w in parts(o, a, "weapons")
                    if w["emission"]
                )
            ]
            if len(lines) > 1:
                attacks = [a for a in attacks if a not in lines] + lines[:1]
            targets = state["attacks"]
            if [a["_name"] for a in attacks] != [a["model_name"] for a in targets]:
                diff["attacks"] += 1
                continue
            for src, ai, i in table.get("attack_looks", {}).get(k, []):
                if ai >= 0 and base[n, src][2][ai] in EMPTY:
                    continue
                found = [row for row in visuals.get(src, []) if row["attack"] == ai]
                if not found or any(
                    not (models / row["dir"]).is_dir() for row in found
                ):
                    diff["missing_model"] += 1
            refs = {
                i: base[n, src][2][ai]
                for src, ai, i in table.get("attack_looks", {}).get(k, [])
                if ai >= 0
            }
            actual = [refs.get(i) for i in range(len(targets))]
            expected = [
                next(
                    (x["display"] for x in parts(o, a) if x["type"] == "DisplayModel"),
                    None,
                )
                for a in attacks
            ]
            if actual != expected:
                diff["attachments"] += 1
            slot = -1
            for a, h in zip(attacks, targets):
                if abs(max(t["range"], a["range"]) - h["range"]) > 0.001:
                    diff["attack_range"] += 1
                weapons = parts(o, a, "weapons")
                if len(weapons) != len(h["weapons"]):
                    diff["weapons"] += 1
                for w, y in zip(weapons, h["weapons"]):
                    slot += 1
                    if (
                        y["anim_state"] != w["animation"]
                        or abs(y["animation_offset"] - w["animationOffset"]) > 0.00001
                    ):
                        diff["animation"] += 1
                    if any(
                        abs(y["eject"][i] - w["eject" + axis]) > 0.0001
                        for i, axis in enumerate("XYZ")
                    ):
                        diff["eject"] += 1
                    if w["animateOnMainAttack"] and h.get("independent_display"):
                        diff["main_display_override"] += 1
                    if n == "MonkeyBuccaneer" and int(k[0]) >= 4:
                        rotations = [
                            b["offsetRotation"]
                            for b in parts(o, o[w["emission"]])
                            if "RotationOff" in b["type"]
                        ]
                        if rotations:
                            totals["carrier_offsets"] += 1
                            if (
                                y["aim_offset"] != rotations[0]
                                or y["emission"].get("arc_off") is not None
                            ):
                                diff["carrier_rotation"] += 1
                    rate = w["rate"]
                    # FixCannonShips indexes the flattened weapon list.
                    if (
                        n == "MonkeyBuccaneer"
                        and min(map(int, k[:2])) >= 3
                        and slot in (4, 5)
                    ):
                        rate /= 5
                    totals["intervals"] += 1
                    if abs(rate - y["rate"]) > 0.0001:
                        diff["rates"] += 1
                    for behavior in parts(o, w):
                        if behavior["type"] == "AlternateAnimationModel" and y[
                            "alt_anim"
                        ] != [behavior["states"], behavior["originState"]]:
                            diff["alternate_animation"] += 1
                        if behavior["type"] == "CycleAnimationModel" and y[
                            "cycle_anim"
                        ] != dict(
                            min=behavior["minAnimationState"],
                            max=behavior["maxAnimationState"],
                            mode=behavior["loopMode"],
                            random=behavior["randomize"],
                        ):
                            diff["cycle_animation"] += 1
                    if not w["projectile"]:
                        continue
                    projectile = o[w["projectile"]]
                    shot = y["projectile"]
                    if abs(projectile["pierce"] - shot["pierce"]) > 0.001:
                        diff["pierce"] += 1
                    damage = next(
                        (
                            b["damage"]
                            for b in parts(o, projectile)
                            if b["type"] == "DamageModel"
                        ),
                        None,
                    )
                    if damage is not None and abs(damage - shot["damage"]) > 0.001:
                        diff["damage"] += 1
                    p = projectile["display"]
                    q = y["projectile"]["display"]
                    totals["projectiles"] += 1
                    if p != q and not (q == "#empty" and p in EMPTY):
                        diff["shots"] += 1
        totals.update(diff)
        if diff:
            print(n, dict(diff))
    print(dict(totals))
    return totals["checked"] != 4374 or bool(
        set(totals)
        - {
            "checked",
            "layouts",
            "abilities_checked",
            "air_states",
            "carrier_offsets",
            "intervals",
            "projectiles",
        }
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "source", type=Path, help="local checkout of ultimate-crosspathing at ff0f451"
    )
    parser.add_argument(
        "pack",
        type=Path,
        help="trusted local mod-tiers .zst with only Ultimate Crosspathing enabled at default settings",
    )
    parser.add_argument("--root", type=Path, default=Path("local_extracted"))
    args = parser.parse_args()
    raise SystemExit(int(compare(args.source, args.root, args.pack)))

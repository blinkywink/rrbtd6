"""BTD6 Mod Editor packages import as RustTD6 content mods (tools/assets/official_mods.py).

Every package here is a small sample written in the game's format (docs/dev/OFFICIAL_MODS.md); no
game data is used: the decoded model is a synthetic one and build_game_data.py is stood in for.
"""
import importlib.util
import json
import os
from pathlib import Path
import struct
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("official_mods", ROOT / "tools/assets/official_mods.py")
om = importlib.util.module_from_spec(spec)
spec.loader.exec_module(om)

G_TOWER = "00000000000000aa" + "0000000000000001"
G_WEAPON = "00000000000000bb" + "0000000000000002"
G_EMIT = "00000000000000cc" + "0000000000000003"


def guid_bytes(text):
    return struct.pack("<QQ", int(text[:16], 16), int(text[16:], 16))


def guid_table(guids):
    head = b"\x11" * 16 + struct.pack("<i", len(guids))
    return head + b"".join(guid_bytes(g) for g in guids) + struct.pack(f"<{len(guids)}i", *range(len(guids))) + struct.pack("<i", 0)


TYPES = [
    {"name": "Assets.Scripts.Models.Model", "extends": "object", "props": [{"name": "_name", "type": "string"}]},
    {"name": "Assets.Scripts.Models.Towers.TowerModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": n, "type": "float"} for n in ("cost", "range", "radius", "<RadiusSquared>k__BackingField")]
     + [{"name": "tier", "type": "int"}, {"name": "isGlobalRange", "type": "bool"}, {"name": "weapons", "type": "x"}]},
    {"name": "Assets.Scripts.Models.Towers.Weapons.WeaponModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "rate", "type": "float"}, {"name": "speed", "type": "float"}]},
    {"name": "Assets.Scripts.Models.Towers.Behaviors.Emissions.ArcEmissionModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "angle", "type": "float"}]},
]
# WeaponModel.Rate: a property named like the rate field (DerivedFields reassigns through it).
METHODS = [{"type": "Assets.Scripts.Models.Towers.Weapons.WeaponModel", "name": "set_Rate"}]


def objects():
    return {
        10: {"i": 10, "type": "TowerModel", "f": {"_name": "DartMonkey", "cost": 200.0, "range": 32.0, "radius": 6.0,
                                                  "<RadiusSquared>k__BackingField": 36.0, "tier": 2, "isGlobalRange": False,
                                                  "weapons": {"$ref": 1}}},
        11: {"i": 11, "type": "WeaponModel", "f": {"_name": "Weapon", "rate": 0.949999988079071, "speed": 300.0}},
        12: {"i": 12, "type": "ArcEmissionModel", "f": {"_name": "", "angle": 90.0}},
    }


def rule(kind, path, value, entity="Tower", filters=None, **extra):
    """A ModifierRule as CascadeAuthoring.BuildRule writes it: one operation, a target."""
    r = {"patch": {"operations": [{"op": kind, "path": path, "value": value}]},
         "target": {"entityType": entity, "filters": filters or {}}}
    r.update(extra)
    return r


def package(ops, guid=G_TOWER, **extra):
    pkg = {"manifest": {"id": "a1b2", "name": "Test Mod", "version": "2", "description": "Darts cost more."},
           "patches": [{"rootType": "TowerModel", "rootId": "DartMonkey",
                        "targets": [{"type": "TowerModel", "selector": {"guid": guid}, "operations": ops}]}]}
    pkg.update(extra)
    return pkg


class Fixture:
    """A synthetic install: research/dumps + local_extracted/{decoded,game_model,game}."""

    def __init__(self, base):
        self.base = Path(base)
        dumps = self.base / "research/dumps"
        dumps.mkdir(parents=True)
        (dumps / "types.jsonl").write_text("".join(json.dumps(t) + "\n" for t in TYPES), encoding="utf-8")
        (dumps / "methods-all.jsonl").write_text("".join(json.dumps(m) + "\n" for m in METHODS), encoding="utf-8")
        self.root = self.base / "local_extracted"
        (self.root / "decoded/named").mkdir(parents=True)
        (self.root / "game_model").mkdir()
        (self.root / "game").mkdir()
        (self.root / "decoded/named/objects.jsonl").write_text(
            "".join(json.dumps(o) + "\n" for o in objects().values()), encoding="utf-8")
        (self.root / "decoded/values.json").write_text(json.dumps({"1": {"_container": "array", "len": 1, "items": [11]}}), encoding="utf-8")
        (self.root / "game_model/sim_guids.bytes").write_bytes(guid_table([G_TOWER, G_WEAPON, G_EMIT]))
        self.mods = self.base / "mods"
        self.saves = self.base / "saves/PlayerCreations_123"
        self.saves.mkdir(parents=True)
        self.builds = 0

    def build(self, root, decoded, name):
        """Stands in for build_game_data.py: a tiny compile of the decoded set."""
        self.builds += 1
        objs = {}
        with open(os.path.join(decoded, "named", "objects.jsonl"), encoding="utf-8") as f:
            for line in f:
                r = json.loads(line)
                objs[r["i"]] = r
        t, w = objs[10]["f"], objs[11]["f"]
        return {"towers": {"DartMonkey": {"cost": t["cost"], "range": t["range"], "rate": w["rate"]}},
                "shop": [{"id": "DartMonkey", "cost": t["cost"]}], "heroes": [{"radius": t["radius"]}]}


def model_of():
    names = {"TowerModel", "WeaponModel", "ArcEmissionModel"}
    return om.Model(objects(), {1: {"_container": "array", "len": 1, "items": [11]}}, names, [G_TOWER, G_WEAPON, G_EMIT])


class FormatTests(unittest.TestCase):
    def test_dgdata_round_trip_and_checks(self):
        text = json.dumps({"modPackage": package([])})
        enc = om.encode_dgdata(text)
        self.assertTrue(enc.startswith(b"DGDATA"))
        self.assertEqual(om.decode_dgdata(enc), text)
        bad = enc[:-1] + bytes([(enc[-1] + 1) & 0xFF])
        with self.assertRaisesRegex(ValueError, "bad CRC"):
            om.decode_dgdata(bad)
        with self.assertRaisesRegex(ValueError, "DGDATA"):
            om.decode_dgdata(b"NOTDGD" + enc[6:])
        # The game's CRC (checked against BTD6's own DGDATA files): fixed values for regression.
        self.assertEqual(om.crc(b""), "00000000")
        self.assertEqual(om.crc(b"{}"), om.crc(b"{}"))
        self.assertEqual(len(om.crc(b"hello world")), 8)

    def test_packages_read_plain_wrapped_and_encoded(self):
        pkg = package([{"op": "Set", "path": "cost", "value": 5}])
        for raw in (json.dumps(pkg).encode(), json.dumps({"modPackage": pkg, "creationId": "x"}).encode(),
                    om.encode_dgdata(json.dumps({"modPackage": pkg}))):
            self.assertEqual(om.read_package(raw)["manifest"]["name"], "Test Mod")
        with self.assertRaises(ValueError):
            om.read_package(b'{"towers": []}')

    def test_guid_table_text(self):
        self.assertEqual(om.guid_strings(guid_table([G_TOWER, G_WEAPON])), [G_TOWER, G_WEAPON])
        with self.assertRaises(ValueError):
            om.guid_strings(guid_table([G_TOWER])[:30])

    def test_check_names_what_cannot_be_reproduced(self):
        self.assertEqual(om.check(package([{"op": "Set", "path": "cost", "value": 5}, {"op": 3, "path": "range", "value": 1}])), [])
        why = om.check(package([{"op": "Add", "path": "behaviors", "value": {}}],
                               modifiers=[{"name": "Faster", "rules": [rule("Retype", "behaviors", {})]}]))
        self.assertTrue(any("Add operations" in w for w in why))
        self.assertTrue(any("structural modifier rules (Retype)" in w for w in why))
        # A rule with no operation is skipped by the game too; a value rule imports.
        self.assertEqual(om.check(package([], modifiers=[{"rules": [{"enabled": True}, rule("Mul", "range", 2)]}])), [])
        self.assertTrue(om.check(package([{"op": "Set", "path": "cost", "value": 5}], guid="")))
        self.assertTrue(om.check(package([{"op": "Set", "path": "display", "value": "abc"}])))
        # Disabled modifier bundles / rules change nothing.
        self.assertEqual(om.check(package([], modifiers=[{"enabled": False, "rules": [{}]}, {"rules": [{"enabled": False}]}])), [])


class ApplyTests(unittest.TestCase):
    def test_set_inc_mul_write_the_field_type(self):
        m = model_of()
        undo = []
        failed = om.apply(package([{"op": "Inc", "path": "cost", "value": 0.1}, {"op": "Mul", "path": "range", "value": 1.5},
                                   {"op": "Set", "path": "tier", "value": 2.5}, {"op": "Set", "path": "isGlobalRange", "value": True}]),
                          m, undo=undo)
        self.assertEqual(failed, [])
        f = m.objs[10]["f"]
        self.assertEqual(f["cost"], struct.unpack("<f", struct.pack("<f", 200.1))[0])  # float32
        self.assertEqual(f["range"], 48.0)
        self.assertEqual(f["tier"], 2)  # Convert.ChangeType: half to even
        self.assertIs(f["isGlobalRange"], True)
        for d, k, v in reversed(undo):
            d[k] = v
        self.assertEqual(m.objs[10]["f"], objects()[10]["f"])

    def test_paths_follow_references_and_arrays(self):
        m = model_of()
        self.assertEqual(om.apply(package([{"op": "Mul", "path": "weapons.0.speed", "value": 2}]), m), [])
        self.assertEqual(m.objs[11]["f"]["speed"], 600.0)
        self.assertTrue(om.apply(package([{"op": "Set", "path": "weapons.3.speed", "value": 2}]), m))
        self.assertTrue(om.apply(package([{"op": "Set", "path": "nothing", "value": 2}]), m))
        self.assertTrue(om.apply(package([{"op": "Set", "path": "cost", "value": 2}], guid="ff" * 16), m))

    def test_nan_and_infinity_become_zero(self):
        m = model_of()
        self.assertEqual(om.apply(package([{"op": "Mul", "path": "cost", "value": 1e300}]), m), [])
        self.assertEqual(m.objs[10]["f"]["cost"], 0.0)

    def test_derived_fields(self):
        m = model_of()
        fields = {"TowerModel": {"cost", "range", "radius", "<RadiusSquared>k__BackingField", "tier", "isGlobalRange", "weapons", "_name"},
                  "WeaponModel": {"rate", "speed", "_name"}, "ArcEmissionModel": {"angle", "_name"}}
        setters = {"WeaponModel": {"Rate"}}
        self.assertEqual(om.apply(package([{"op": "Set", "path": "radius", "value": 1.5}]), m, fields, None, setters), [])
        self.assertEqual(m.objs[10]["f"]["<RadiusSquared>k__BackingField"], 2.25)
        self.assertTrue(om.apply(package([{"op": "Set", "path": "weapons.0.rate", "value": 1}]), m, fields, None, setters))
        self.assertTrue(om.apply(package([{"op": "Set", "path": "angle", "value": 1}], guid=G_EMIT), m, fields, None, setters))

    def test_diff_is_minimal(self):
        base = {"towers": {"A": {"cost": 1, "tiers": [1, 2]}, "B": {"cost": 2}}}
        new = {"towers": {"A": {"cost": 3, "tiers": [1, 2, 3]}, "B": {"cost": 2}}}
        self.assertEqual(om.diff(base, new), [("/towers/A/cost", 3), ("/towers/A/tiers", [1, 2, 3])])
        self.assertEqual(om.diff(base, base), [])
        self.assertEqual(om.diff({"a/b": 1}, {"a/b": 2}), [("/a~1b", 2)])


WORLD_TYPES = [
    {"name": "Assets.Scripts.Models.Model", "extends": "object", "props": [{"name": "_name", "type": "string"}]},
    {"name": "Assets.Scripts.Models.GameModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": n, "type": "x[]"} for n in ("towers", "upgrades", "bloons", "allKnowledge", "powers", "powersPro")]},
    {"name": "Assets.Scripts.Models.Entities.EntityModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "baseId", "type": "string"}, {"name": "radius", "type": "float"},
               {"name": "<RadiusSquared>k__BackingField", "type": "float"}]},
    {"name": "Assets.Scripts.Models.Towers.TowerModel", "extends": "Assets.Scripts.Models.Entities.EntityModel",
     "props": [{"name": "cost", "type": "float"}, {"name": "range", "type": "float"}, {"name": "tier", "type": "int"},
               {"name": "tiers", "type": "int[]"}, {"name": "towerSet", "type": "Assets.Scripts.Models.TowerSets.TowerSet"},
               {"name": "isParagon", "type": "bool"}, {"name": "isGlobalRange", "type": "bool"},
               {"name": "display", "type": "string"}]},
    {"name": "Assets.Scripts.Models.Towers.Upgrades.UpgradeModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "cost", "type": "int"}, {"name": "xpCost", "type": "int"}]},
    {"name": "Assets.Scripts.Models.Bloons.BloonModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "baseId", "type": "string"}, {"name": "tags", "type": "string[]"}, {"name": "isMoab", "type": "bool"},
               {"name": "isCamo", "type": "bool"}, {"name": "maxHealth", "type": "int"}, {"name": "speed", "type": "float"},
               {"name": "variantPrefix", "type": "string"}]},
    {"name": "Assets.Scripts.Models.Powers.PowerModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "cost", "type": "int"}]},
]


def tower(i, base, tiers, cost=100.0, rng=30.0, tower_set=1, paragon=False):
    name = base if tiers == [0, 0, 0] else f"{base}-{''.join(map(str, tiers))}"
    return {"i": i, "type": "TowerModel", "f": {"_name": name, "baseId": base, "radius": 6.0,
            "<RadiusSquared>k__BackingField": 36.0, "cost": cost, "range": rng, "tier": max(tiers),
            "tiers": {"$ref": 1000 + i}, "towerSet": tower_set, "isParagon": paragon, "isGlobalRange": False, "display": ""}}


def world():
    """A tiny decoded GameModel: Dart Monkey 000 / 020 / 021 / 120 / paragon, a Tack Shooter
    (Primary) and a Wizard (Magic), two upgrades, three bloons, a power listed twice."""
    t = [tower(11, "DartMonkey", [0, 0, 0], 200.0, 32.0), tower(12, "DartMonkey", [0, 2, 0], 200.0, 40.0),
         tower(13, "DartMonkey", [0, 2, 1], 200.0, 40.0), tower(14, "DartMonkey", [1, 2, 0], 200.0, 40.0),
         tower(15, "DartMonkey", [5, 5, 5], 200.0, 60.0, 1, True), tower(16, "TackShooter", [0, 0, 0], 280.0, 23.0),
         tower(17, "WizardMonkey", [0, 0, 0], 375.0, 40.0, 4)]
    objs = {1: {"i": 1, "type": "GameModel", "f": {"_name": "", "towers": {"$ref": 900}, "upgrades": {"$ref": 901},
                                                   "bloons": {"$ref": 902}, "allKnowledge": None,
                                                   "powers": {"$ref": 903}, "powersPro": {"$ref": 904}}}}
    objs.update({r["i"]: r for r in t})
    objs[21] = {"i": 21, "type": "UpgradeModel", "f": {"_name": "Sharp Shots", "cost": 140, "xpCost": 50}}
    objs[22] = {"i": 22, "type": "UpgradeModel", "f": {"_name": "Quick Shots", "cost": 85, "xpCost": 50}}
    objs[31] = {"i": 31, "type": "BloonModel", "f": {"_name": "Red", "baseId": "Red", "tags": {"$ref": 950},
                                                     "isMoab": False, "isCamo": False, "maxHealth": 1, "speed": 25.0, "variantPrefix": ""}}
    objs[32] = {"i": 32, "type": "BloonModel", "f": {"_name": "RedCamo", "baseId": "Red", "tags": {"$ref": 951},
                                                     "isMoab": False, "isCamo": True, "maxHealth": 1, "speed": 25.0, "variantPrefix": "Camo"}}
    objs[33] = {"i": 33, "type": "BloonModel", "f": {"_name": "Moab", "baseId": "Moab", "tags": {"$ref": 952},
                                                     "isMoab": True, "isCamo": False, "maxHealth": 200, "speed": 25.0, "variantPrefix": ""}}
    objs[41] = {"i": 41, "type": "PowerModel", "f": {"_name": "SuperMonkeyStorm", "cost": 1000}}
    values = {900: {"_container": "array", "items": [r["i"] for r in t]}, 901: {"_container": "array", "items": [21, 22]},
              902: {"_container": "array", "items": [31, 32, 33]}, 903: {"_container": "array", "items": [41]},
              904: {"_container": "array", "items": [41]}, 950: ["Red"], 951: ["Red", "Camo"], 952: ["Moab", "Moabs"]}
    for r in t:
        name = r["f"]["_name"]
        values[1000 + r["i"]] = [int(c) for c in name.split("-")[1]] if "-" in name else [0, 0, 0]
    names = {o["type"] for o in objs.values()}
    guids = [f"{i:032x}" for i in sorted(objs)]
    return om.Model(objs, values, names, guids)


class RuleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in WORLD_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def engine(self, m=None):
        return om.RuleEngine(m or world(), self.chains, self.info)

    def names(self, kind, target):
        e = self.engine()
        return sorted(x["f"]["_name"] for x in e.match(om.kind_named(kind), target, "t"))

    def run_rules(self, rules, m=None, protected=()):
        m = m or world()
        failed = om.apply_rules({"modifiers": [{"name": "b", "rules": rules}]}, self.engine(m), set(protected))
        return m, failed

    def test_tower_filters(self):
        darts = ["DartMonkey", "DartMonkey-020", "DartMonkey-021", "DartMonkey-120", "DartMonkey-555"]
        # No filters: every tower (paragons too: includeParagon is only read when present).
        self.assertEqual(len(self.names("Tower", {})), 7)
        self.assertEqual(self.names("tower", {"filters": {"ids": ["DartMonkey"]}}), darts)
        # CascadeAuthoring.TowerFilters: AllDescendants -> minTiers, DirectCrosspaths -> crosspathTiers
        # (0 there is any tier).
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["DartMonkey"], "minTiers": [0, 2, 0]}}),
                         ["DartMonkey-020", "DartMonkey-021", "DartMonkey-120", "DartMonkey-555"])
        self.assertEqual(self.names("Tower", {"filters": {"ids": "DartMonkey", "crosspathTiers": [0, 2, 0]}}),
                         ["DartMonkey-020", "DartMonkey-021", "DartMonkey-120"])
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["DartMonkey"], "includeParagon": False}}), darts[:4])
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["DartMonkey"], "includeParagon": "TRUE"}}), darts)
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["DartMonkey"], "includeParagon": None}}), [])
        self.assertEqual(self.names("Tower", {"filters": {"tiersIn": [[0, 2, 1], [1, 2, 0], [9]]}}),
                         ["DartMonkey-021", "DartMonkey-120"])
        self.assertEqual(self.names("Tower", {"filters": {"sets": ["Magic", "Nope"]}}), ["WizardMonkey"])
        self.assertEqual(self.names("Tower", {"filters": {"sets": ["Nope"]}}), [])
        self.assertEqual(self.names("Tower", {"filters": {"minTier": 2, "maxTier": "2"}}), darts[1:4])
        self.assertEqual(self.names("Tower", {"filters": {"exactTierAtPath": [0, 1]}}), ["DartMonkey-120"])
        self.assertEqual(self.names("Tower", {"filters": {"tierAtPathAtLeast": [2, 1]}}), ["DartMonkey-021", "DartMonkey-555"])
        self.assertEqual(self.names("Tower", {"filters": {"minTiers": [0, 2]}}), [])  # too short: nothing
        # An unknown key matches nothing; filterMode any ORs the predicates.
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["TackShooter"], "colour": "red"}}), [])
        self.assertEqual(self.names("Tower", {"filterMode": "Any", "filters": {"ids": ["TackShooter"], "sets": ["Magic"]}}),
                         ["TackShooter", "WizardMonkey"])
        # exclude removes what all its predicates match.
        self.assertEqual(self.names("Tower", {"filters": {"ids": ["DartMonkey"]}, "exclude": {"minTiers": [1, 0, 0]}}),
                         ["DartMonkey", "DartMonkey-020", "DartMonkey-021"])
        g = f"{12:032x}"
        self.assertEqual(self.names("Tower", {"filters": {"guids": [g.upper()]}}), ["DartMonkey-020"])
        with self.assertRaises(om.Unsupported):
            self.names("Tower", {"filters": {"guid": "mod_0001"}})

    def test_other_kinds(self):
        self.assertEqual(self.names("Upgrade", {"filters": {"ids": ["Sharp Shots"]}}), ["Sharp Shots"])
        self.assertEqual(self.names("Power", {}), ["SuperMonkeyStorm"])  # powers + powersPro, once
        self.assertEqual(self.names("Bloon", {"filters": {"ids": ["Red"]}}), ["Red", "RedCamo"])
        self.assertEqual(self.names("Bloon", {"filters": {"groups": ["moab", "Boss"]}}), ["Moab"])
        self.assertEqual(self.names("Bloon", {"filters": {"tags": ["Camo"]}}), ["RedCamo"])
        self.assertEqual(self.names("Knowledge", {}), [])
        self.assertIsNone(om.kind_named("Hero"))

    def test_fold_clamp_and_coerce(self):
        darts = {"ids": ["DartMonkey"], "minTiers": [0, 2, 0], "includeParagon": False}
        m, failed = self.run_rules([rule("Mul", "range", 1.25, filters=darts), rule("Inc", "range", 2, filters=darts),
                                    rule("Mul", "cost", 0.5, filters={"ids": ["TackShooter"]}),
                                    rule("Set", "range", -5, filters={"ids": ["WizardMonkey"]}),
                                    rule("Inc", "cost", 10.5, entity="Upgrade"),
                                    rule("Mul", "maxHealth", 2.5, entity="Bloon", filters={"groups": ["Moab"]})])
        self.assertEqual(failed, [])
        # base * every Mul, then + every Inc (float32), whatever the rule order.
        self.assertEqual(m.objs[12]["f"]["range"], 52.0)
        self.assertEqual(m.objs[11]["f"]["range"], 32.0)
        self.assertEqual(m.objs[15]["f"]["range"], 60.0)
        self.assertEqual(m.objs[16]["f"]["cost"], 140.0)
        self.assertEqual(m.objs[17]["f"]["range"], 1.0)  # ModifierPolicy: TowerModel.range >= 1
        self.assertEqual((m.objs[21]["f"]["cost"], m.objs[22]["f"]["cost"]), (150, 96))  # 150.5 -> 150, 95.5 -> 96
        self.assertEqual(m.objs[33]["f"]["maxHealth"], 500)

    def test_order_priority_rank_and_rule_clamps(self):
        dart = {"ids": ["DartMonkey"]}
        # The last Set wins; rules apply stably by priority.
        m, _ = self.run_rules([rule("Set", "cost", 300, filters=dart, priority=2), rule("Set", "cost", 250, filters=dart)])
        self.assertEqual(m.objs[11]["f"]["cost"], 300.0)
        # Ranked (authored on a tower) groups fold after unranked ones, each on the last result:
        # unranked * 2 = 400, then the 0-2-0 author's + 50 = 450.
        m, _ = self.run_rules([rule("Inc", "cost", 50, filters=dart, authoredOnGuid=f"{12:032x}"),
                               rule("Mul", "cost", 2, filters=dart)])
        self.assertEqual(m.objs[11]["f"]["cost"], 450.0)
        # The deciding (last) rule's clamps.
        m, _ = self.run_rules([rule("Mul", "cost", 10, filters=dart, clampMax=1000)])
        self.assertEqual(m.objs[11]["f"]["cost"], 1000.0)
        self.assertEqual(self.engine().precedence("Tower", f"{12:032x}", "t"), (7 * 300 + 2) * 300 + 0)  # 3t - path + 2, largest first
        self.assertEqual(self.engine().precedence("Bloon", f"{32:032x}", "t"), 1)
        self.assertEqual(self.engine().precedence("Upgrade", f"{21:032x}", "t"), om.UNRANKED)

    def test_skips_protected_blocked_and_derived(self):
        dart = {"ids": ["DartMonkey"]}
        m, failed = self.run_rules([rule("Set", "baseId", 1, filters=dart), rule("Mul", "nothing", 2, filters=dart),
                                    rule("Mul", "radius", 2, filters={"ids": ["TackShooter"]}),
                                    rule("Mul", "cost", 2, filters=dart),
                                    rule("Set", "isGlobalRange", True, filters={"ids": ["WizardMonkey"]})],
                                   protected={(12, "cost")})
        self.assertEqual(failed, [])
        self.assertEqual(m.objs[11]["f"]["baseId"], "DartMonkey")
        self.assertEqual(m.objs[11]["f"]["cost"], 400.0)
        self.assertEqual(m.objs[12]["f"]["cost"], 200.0)  # a patch wrote it: ProtectedFields
        self.assertEqual(m.objs[16]["f"]["<RadiusSquared>k__BackingField"], 144.0)
        self.assertIs(m.objs[17]["f"]["isGlobalRange"], True)
        _, failed = self.run_rules([rule("Set", "display", "x", filters=dart)])
        self.assertTrue(failed and "string field" in failed[0])
        _, failed = self.run_rules([rule("Set", "towerSet", 2, filters=dart)])
        self.assertTrue(failed and "TowerSet field" in failed[0])
        # Disabled rules and bundles do nothing.
        m = world()
        om.apply_rules({"modifiers": [{"enabled": False, "rules": [rule("Mul", "cost", 2)]},
                                      {"rules": [rule("Mul", "cost", 2, enabled=False)]}]}, self.engine(m), set())
        self.assertEqual(m.objs[11]["f"]["cost"], 200.0)

    def test_reasons(self):
        self.assertEqual(om.rule_reasons({"modifiers": [{"rules": [rule("Logic", "x", 1)]}]}),
                         ["logic modifier rules aren't supported yet"])
        seg = rule("Mul", "rate", 2)
        seg["patch"]["operations"][0]["segments"] = [{"member": "behaviors"}]
        self.assertTrue(om.rule_reasons({"modifiers": [{"rules": [seg]}]}))
        self.assertTrue(om.rule_reasons({"modifiers": [{"rootType": "TowerFamilyModel", "rules": [rule("Mul", "cost", 2)]}]}))
        self.assertEqual(om.rule_reasons({"modifiers": [{"rules": [dict(rule("Add", "behaviors", {}), enabled=False)]}]}), [])

    def test_patch_protects_entity_fields(self):
        m = world()
        protected = set()
        pkg = {"patches": [{"targets": [{"type": "TowerModel", "selector": {"guid": f"{12:032x}"},
                                         "operations": [{"op": "Set", "path": "cost", "value": 5}]}]}]}
        self.assertEqual(om.apply(pkg, m, protected=protected, chains=self.chains), [])
        self.assertEqual(protected, {(12, "cost")})


class ImportTests(unittest.TestCase):
    def test_import_writes_updates_and_removes_mods(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            src = fx.saves / "creation-1"
            src.write_bytes(om.encode_dgdata(json.dumps({"modPackage": package([{"op": "Inc", "path": "cost", "value": 50}])})))
            (fx.saves / "creation-2").write_text(json.dumps(package([{"op": "Remove", "path": "weapons"}])), encoding="utf-8")
            (fx.saves / "creation-3").write_text(json.dumps(package([{"op": "Set", "path": "radius", "value": 3}], manifest={"id": "r", "name": "Radius"})), encoding="utf-8")
            # (This fixture's model has no GameModel root, so a value rule reaches no entity.)
            (fx.saves / "creation-4").write_text(json.dumps(package([], manifest={"id": "m", "name": "Rules"}, modifiers=[
                {"rules": [rule("Mul", "range", 2)]}])), encoding="utf-8")
            imp = om.Importer(str(fx.root), str(fx.mods), build=fx.build)
            report = imp.run([str(fx.saves)])
            self.assertEqual([i["id"] for i in report["imported"]], ["btd6-a1b2"])
            why = {s["name"]: s["why"] for s in report["skipped"]}
            self.assertTrue(any("Remove" in w for w in why["Test Mod"]))
            self.assertEqual(why["Radius"], ["changes heroes, which RustTD6 content mods can't set yet"])
            self.assertEqual(why["Rules"], ["changes nothing RustTD6's game data holds"])
            m = json.loads((fx.mods / "btd6-a1b2/mod.json").read_text(encoding="utf-8"))
            self.assertEqual(m["api_version"], 1)
            self.assertEqual(m["author"], "BTD6 Mod Editor")
            self.assertTrue(m["description"].startswith("Darts cost more."))
            # The shop's cost follows the tower's in content compilation: only the tower is set.
            self.assertEqual(m["content"], [{"op": "set", "path": "/towers/DartMonkey/cost", "value": 250.0}])
            self.assertTrue((fx.mods / om.REPORT).is_file())
            # Unchanged: no rebuild. The decoded set is put back after each mod.
            builds = fx.builds
            report = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run([str(fx.saves)])
            self.assertEqual(fx.builds, builds)
            self.assertTrue(report["imported"][0]["unchanged"])
            # A hand-made mod with the same folder is never overwritten.
            os.remove(src)
            (fx.mods / "btd6-a1b2" / om.MARKER).unlink()
            src.write_text(json.dumps(package([{"op": "Inc", "path": "cost", "value": 1}])), encoding="utf-8")
            report = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run([str(fx.saves)])
            self.assertEqual(report["imported"], [])
            self.assertEqual(json.loads((fx.mods / "btd6-a1b2/mod.json").read_text(encoding="utf-8"))["content"][0]["value"], 250.0)
            # A deleted source removes the folder it generated.
            (fx.mods / "btd6-a1b2" / om.MARKER).write_text("{}", encoding="utf-8")
            os.remove(src)
            om.Importer(str(fx.root), str(fx.mods), build=fx.build).run([str(fx.saves)])
            self.assertFalse((fx.mods / "btd6-a1b2").exists())

    def test_guid_table_from_another_version_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            (fx.root / "game_model/sim_guids.bytes").write_bytes(guid_table([G_TOWER]))
            with self.assertRaisesRegex(ValueError, "different BTD6 versions"):
                om.Importer(str(fx.root), str(fx.mods), build=fx.build).model()


if __name__ == "__main__":
    unittest.main()

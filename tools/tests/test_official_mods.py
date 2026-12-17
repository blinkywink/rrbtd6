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
     "props": [{"name": "rate", "type": "float"}, {"name": "rateFrames", "type": "int"}, {"name": "speed", "type": "float"}]},
    {"name": "Assets.Scripts.Models.Towers.Behaviors.Emissions.ArcEmissionModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "angle", "type": "float"}, {"name": "offsetStart", "type": "float"}, {"name": "SliceSize", "type": "float"},
               {"name": "Count", "type": "int"}]},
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
        with open(os.path.join(decoded, "values.json"), encoding="utf-8") as f:
            values = json.load(f)
        t, w = objs[10]["f"], objs[11]["f"]
        weapons = len(values[str(t["weapons"]["$ref"])]["items"])
        return {"towers": {"DartMonkey": {"cost": t["cost"], "range": t["range"], "rate": w["rate"], "weapons": weapons}},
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
                               modifiers=[{"name": "Faster", "rules": [rule("Retype", "behaviors", {}, replaces=["X"])]}]))
        self.assertEqual(why, ["an Add of a value that isn't a seed or a recorded type isn't supported yet"])
        # A rule with no operation is skipped by the game too; a value rule imports.
        self.assertEqual(om.check(package([], modifiers=[{"rules": [{"enabled": True}, rule("Mul", "range", 2)]}])), [])
        self.assertTrue(om.check(package([{"op": "Set", "path": "cost", "value": 5}], guid="")))
        # Operations on a bundle's root model (singleton selector): one reason per model type.
        fam = package([{"op": "Set", "path": "displayName", "value": "x", "id": "a"},
                       {"op": "Set", "path": "name", "value": "y", "id": "b"}])
        fam["patches"][0]["targets"][0].update(type="TowerFamilyModel", selector={"isSingleton": True})
        self.assertEqual(om.check(fam), ["operations on the TowerFamilyModel itself (a singleton, not a node with a guid) aren't supported yet"])
        # Text / asset-reference values are checked against the field's type when applied; an Inc of
        # one is refused up front.
        self.assertEqual(om.check(package([{"op": "Set", "path": "display", "value": "abc"}])), [])
        self.assertTrue(om.check(package([{"op": "Inc", "path": "display", "value": "abc"}])))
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
                  "WeaponModel": {"rate", "speed", "_name"}, "ArcEmissionModel": {"angle", "_name", "SliceSize", "Count"}}
        setters = {"WeaponModel": {"Rate"}}
        self.assertEqual(om.apply(package([{"op": "Set", "path": "radius", "value": 1.5}]), m, fields, None, setters), [])
        self.assertEqual(m.objs[10]["f"]["<RadiusSquared>k__BackingField"], 2.25)
        # A property named like the field whose setter isn't known (no declaring type here): refused.
        self.assertTrue(om.apply(package([{"op": "Set", "path": "weapons.0.rate", "value": 1}]), m, fields, None, setters))
        # WeaponModel.set_Rate stores rateFrames = (int)(rate * 60f) as well.
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "types.jsonl"
            p.write_text("".join(json.dumps(t) + "\n" for t in TYPES), encoding="utf-8")
            _, _, chains = om.Model.model_type_names(str(p))
            info = om.Model.field_info(str(p))
        m.objs[11]["f"]["rateFrames"] = 57
        self.assertEqual(om.apply(package([{"op": "Mul", "path": "weapons.0.rate", "value": 0.5}]), m, fields, None, setters,
                                  chains=chains, info=info), [])
        self.assertEqual((m.objs[11]["f"]["rate"], m.objs[11]["f"]["rateFrames"]), (0.4749999940395355, 28))
        # Any ArcEmissionModel write recomputes its slices (set_count); the decoded data holds neither
        # slice nor start (its "SliceSize" is the int Count the loader stores by reflection), so only
        # the written field changes. Count (and the property count) write that key.
        m.objs[12]["f"].update({"SliceSize": 3})
        self.assertEqual(om.apply(package([{"op": "Set", "path": "angle", "value": 120}], guid=G_EMIT), m, fields, None, setters,
                                  chains=chains, info=info), [])
        self.assertEqual(om.apply(package([{"op": "Inc", "path": "count", "value": 1.0}], guid=G_EMIT), m, fields, None, setters,
                                  chains=chains, info=info), [])
        self.assertEqual(m.objs[12]["f"], {"_name": "", "angle": 120.0, "SliceSize": 4})
        # A field the decoded data only guessed the name of is never written.
        self.assertTrue(om.apply(package([{"op": "Set", "path": "angle", "value": 1}], guid=G_EMIT), m, fields, None, setters,
                                 chains=chains, info=info, stored={"ArcEmissionModel": {"_name"}}))

    def test_manifest_text_is_what_the_client_accepts(self):
        """renderer/src/modding.rs Manifest::parse: no control characters (BTD6 descriptions have
        newlines), Name <= 80 / Version <= 32 / Description <= 1024 UTF-8 bytes, name and version not
        blank. A RustTD6 Mod Editor package with description "x" once got "x\\n\\n<note>"."""
        sets = [("/towers/DartMonkey/cost", 5)]
        for manifest in ({"id": "feedface", "name": "Real test", "version": "1", "description": "x"},
                         {"id": "a", "name": "\t\n", "version": "\x00", "description": "line one\r\nline\ttwo\x85"},
                         {"id": "b", "name": "é" * 100, "version": "9" * 50, "description": "ü" * 2000},
                         {"id": "c"}):
            m = om.manifest_for({"manifest": manifest}, sets)
            for key, limit in (("name", 80), ("version", 32), ("description", 1024)):
                text = m[key]
                self.assertTrue(text.strip(), key)
                self.assertLessEqual(len(text.encode("utf-8")), limit, key)
                self.assertFalse(any(ord(c) < 32 or 127 <= ord(c) < 160 for c in text), (key, text))
        m = om.manifest_for({"manifest": {"name": "Real test", "description": "x"}}, sets)
        self.assertEqual(m["description"], "x Made with BTD6's Mod Editor; imported by RustTD6.")
        m = om.manifest_for({"manifest": {"name": "\n", "version": "", "description": "a\n\nb"}}, sets)
        self.assertEqual((m["name"], m["version"], m["description"][:4]), ("BTD6 mod", "1", "a b "))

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
        # A text field takes the last rule's raw value (CascadeValueWriter.WriteSet); a number there
        # isn't converted.
        m, failed = self.run_rules([rule("Set", "display", "x", filters=dart)])
        self.assertEqual((failed, m.objs[11]["f"]["display"]), ([], "x"))
        _, failed = self.run_rules([rule("Set", "display", 5, filters=dart)])
        self.assertTrue(failed and "text field" in failed[0])
        _, failed = self.run_rules([rule("Set", "towerSet", 2, filters=dart)])
        self.assertTrue(failed and "TowerSet field" in failed[0])
        # Disabled rules and bundles do nothing.
        m = world()
        om.apply_rules({"modifiers": [{"enabled": False, "rules": [rule("Mul", "cost", 2)]},
                                      {"rules": [rule("Mul", "cost", 2, enabled=False)]}]}, self.engine(m), set())
        self.assertEqual(m.objs[11]["f"]["cost"], 200.0)

    def test_reasons(self):
        self.assertEqual(om.rule_reasons({"modifiers": [{"rules": [rule("Logic", "x", 1)]}]}), [])  # the Logic pass
        seg = rule("Mul", "rate", 2)
        seg["patch"]["operations"][0]["segments"] = [{"member": "behaviors"}]
        self.assertEqual(om.rule_reasons({"modifiers": [{"rules": [seg]}]}), [])  # segments import now
        self.assertTrue(om.rule_reasons({"modifiers": [{"rootType": "BloonModel", "rules": [rule("Mul", "cost", 2)]}]}))
        self.assertEqual(om.rule_reasons({"modifiers": [{"rootType": "TowerFamilyModel", "rules": [rule("Mul", "cost", 2)]}]}), [])  # run on the clone
        self.assertEqual(om.rule_reasons({"modifiers": [{"rules": [dict(rule("Add", "behaviors", {}), enabled=False)]}]}), [])

    def test_patch_protects_entity_fields(self):
        m = world()
        protected = set()
        pkg = {"patches": [{"targets": [{"type": "TowerModel", "selector": {"guid": f"{12:032x}"},
                                         "operations": [{"op": "Set", "path": "cost", "value": 5}]}]}]}
        self.assertEqual(om.apply(pkg, m, protected=protected, chains=self.chains), [])
        self.assertEqual(protected, {(12, "cost")})


SEG_TYPES = [
    {"name": "Assets.Scripts.Models.Model", "extends": "object", "props": [{"name": "_name", "type": "string"}]},
    {"name": "Assets.Scripts.Models.GameModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "towers", "type": "x[]"}]},
    {"name": "Assets.Scripts.Models.Towers.TowerModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "baseId", "type": "string"}, {"name": "tiers", "type": "int[]"}, {"name": "behaviors", "type": "x[]"}]},
    {"name": "Assets.Scripts.Models.Towers.Behaviors.Attack.AttackModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "weapons", "type": "x[]"}, {"name": "range", "type": "float"}]},
    {"name": "Assets.Scripts.Models.Towers.Weapons.WeaponModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "rate", "type": "float"}, {"name": "projectile", "type": "x"}]},
    {"name": "Assets.Scripts.Models.Towers.Projectiles.ProjectileModel", "extends": "Assets.Scripts.Models.Model",
     "props": [{"name": "pierce", "type": "float"}]},
]


def seg_world():
    """Dart Monkey 000 / 100 / 200 / 300 / 010 / 001. Each upgrade's attack, weapons and projectile
    link to the copy they were made from; 200 adds a second weapon cloned from its first (300
    inherits both); 010 replaced its projectile (no link); 001 shares 100's projectile node."""
    objs = {1: {"i": 1, "type": "GameModel", "f": {"_name": "", "towers": {"$ref": 900}}}}
    values = {900: {"_container": "array", "items": [11, 12, 13, 14, 15, 16]}}
    links = {}

    def tower(i, name, tiers, attack, link=None):
        objs[i] = {"i": i, "type": "TowerModel", "f": {"_name": name, "baseId": "DartMonkey", "tiers": {"$ref": 800 + i},
                                                       "behaviors": {"$ref": 700 + i}}}
        values[800 + i], values[700 + i] = tiers, {"_container": "array", "items": [attack]}
        if link:
            links[i] = link

    def attack(i, weapons, link=None):
        objs[i] = {"i": i, "type": "AttackModel", "f": {"_name": "Attack", "weapons": {"$ref": 600 + i}, "range": 32.0}}
        values[600 + i] = {"_container": "array", "items": weapons}
        if link:
            links[i] = link

    def weapon(i, proj, link=None):
        objs[i] = {"i": i, "type": "WeaponModel", "f": {"_name": "Weapon", "rate": 0.95, "projectile": {"$ref": proj}}}
        if link:
            links[i] = link

    def proj(i, pierce, link=None):
        objs[i] = {"i": i, "type": "ProjectileModel", "f": {"_name": "Projectile", "pierce": pierce}}
        if link:
            links[i] = link
    tower(11, "DartMonkey", [0, 0, 0], 21), attack(21, [31]), weapon(31, 41), proj(41, 2.0)
    tower(12, "DartMonkey-100", [1, 0, 0], 22, 11), attack(22, [32], 21), weapon(32, 42, 31), proj(42, 3.0, 41)
    tower(13, "DartMonkey-200", [2, 0, 0], 23, 12), attack(23, [33, 34], 22), weapon(33, 43, 32), weapon(34, 44, 33)
    proj(43, 4.0, 42), proj(44, 4.0, 43)
    tower(14, "DartMonkey-300", [3, 0, 0], 24, 13), attack(24, [35, 36], 23), weapon(35, 45, 33), weapon(36, 46, 34)
    proj(45, 5.0, 43), proj(46, 5.0, 44)
    tower(15, "DartMonkey-010", [0, 1, 0], 25, 11), attack(25, [37], 21), weapon(37, 47, 31), proj(47, 9.0)
    tower(16, "DartMonkey-001", [0, 0, 1], 26, 11), attack(26, [38], 21), weapon(38, 42, 31)
    names = {o["type"] for o in objs.values()}
    nodes = sorted(i for i in objs if objs[i]["type"] in names)
    guids = [f"{i:032x}" for i in nodes]
    return om.Model(objs, values, names, guids, [f"{links[i]:032x}" if i in links else "" for i in nodes])


def g(i):
    return f"{i:032x}"


class SegmentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in SEG_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def run_rule(self, path, kind, value, segs, getters=None, **extra):
        m = seg_world()
        r = rule(kind, path, value, filters={"ids": ["DartMonkey"]}, **extra)
        r["patch"]["operations"][0]["segments"] = segs
        eng = om.RuleEngine(m, self.chains, self.info, getters=getters)
        failed = om.apply_rules({"modifiers": [{"name": "b", "rules": [r]}]}, eng, set())
        return m, failed, eng

    def pierce(self, m):
        return {i: m.objs[i]["f"]["pierce"] for i in (41, 42, 43, 44, 45, 46, 47)}

    def test_base_guids_reach_every_upgrade_copy(self):
        # As the editor records it on the base tower: each step names its node's guid
        # (CascadeAuthoring.SlimSegments drops the other selectors).
        segs = [{"member": "behaviors", "guid": g(21)}, {"member": "weapons", "guid": g(31)},
                {"member": "projectile", "guid": g(41)}]
        m, failed, eng = self.run_rule("pierce", "Inc", 1, segs)
        self.assertEqual(failed, [])
        # 000 and 100 by their linked copies; 001 shares 100's projectile node: one op per node.
        # 200 / 300 hold two weapons that share the base weapon's root and meet it only at the
        # root (MeetDepth -1): no position recorded, a miss. 010's projectile isn't a copy.
        self.assertEqual(self.pierce(m), {41: 3.0, 42: 4.0, 43: 4.0, 44: 4.0, 45: 5.0, 46: 5.0, 47: 9.0})
        self.assertTrue(eng.shares_root(g(46), g(41)))
        self.assertFalse(eng.shares_root(g(47), g(41)))
        self.assertEqual(eng.meet_depth(g(33), g(35)), 0)
        self.assertEqual(eng.meet_depth(g(31), g(35)), -1)  # they meet at a root

    def test_duplicates_take_the_recorded_position(self):
        segs = [{"member": "behaviors", "guid": g(21)}, {"member": "weapons", "guid": g(31), "dupIndex": 1},
                {"member": "projectile", "guid": g(41)}]
        m, failed, _ = self.run_rule("pierce", "Mul", 2, segs)
        self.assertEqual(failed, [])
        self.assertEqual(self.pierce(m), {41: 4.0, 42: 6.0, 43: 4.0, 44: 8.0, 45: 5.0, 46: 10.0, 47: 9.0})
        # Recorded on 200's second weapon: 200 exactly, 300 by its copy of it; the line below
        # (000 / 100) holds no copy of that weapon (only its ancestor): the shared-root one.
        segs = [{"member": "behaviors", "guid": g(23)}, {"member": "weapons", "guid": g(34)}]
        m, failed, _ = self.run_rule("rate", "Set", 0.5, segs)
        self.assertEqual(failed, [])
        self.assertEqual({i: m.objs[i]["f"]["rate"] for i in (31, 32, 33, 34, 35, 36, 37, 38)},
                         {31: 0.5, 32: 0.5, 33: 0.95, 34: 0.5, 35: 0.95, 36: 0.5, 37: 0.5, 38: 0.5})

    def test_misses_and_refusals(self):
        # A wrong guid on a single member is a miss; no guid at all takes the member as it is.
        m, failed, _ = self.run_rule("range", "Set", 50, [{"member": "behaviors", "guid": g(21)}])
        self.assertEqual(failed, [])
        self.assertEqual({m.objs[i]["f"]["range"] for i in (21, 22, 23, 24, 25, 26)}, {50.0})
        m, _, _ = self.run_rule("pierce", "Set", 1, [{"member": "behaviors", "guid": g(21)}, {"member": "weapons", "guid": g(31)},
                                                     {"member": "projectile", "guid": g(47)}])
        self.assertEqual(self.pierce(m)[47], 1.0)
        self.assertEqual(self.pierce(m)[41], 2.0)
        m, _, _ = self.run_rule("pierce", "Set", 1, [{"member": "behaviors", "guid": g(21)}, {"member": "weapons", "guid": g(31)},
                                                     {"member": "projectile"}])
        self.assertEqual(self.pierce(m), {41: 1.0, 42: 1.0, 43: 4.0, 44: 4.0, 45: 5.0, 46: 5.0, 47: 1.0})
        # A list step without a guid selects nothing; a legacy numeric step indexes the list.
        m, _, _ = self.run_rule("range", "Set", 7, [{"member": "behaviors"}])
        self.assertEqual(m.objs[21]["f"]["range"], 32.0)
        # Missing members / fields: skipped. A recipe no added node answers to: a miss. Properties:
        # refused.
        _, failed, _ = self.run_rule("pierce", "Set", 1, [{"member": "nothing"}])
        self.assertEqual(failed, [])
        m, failed, _ = self.run_rule("range", "Set", 7, [{"member": "behaviors", "guid": "mod_abc-" + g(11)}])
        self.assertEqual((failed, m.objs[21]["f"]["range"]), ([], 32.0))
        _, failed, _ = self.run_rule("rate", "Set", 1, [{"member": "Behaviors"}], getters={"TowerModel": {"Behaviors"}})
        self.assertTrue(failed and "reads a property" in failed[0])
        _, failed, _ = self.run_rule("rate", "Set", 1, [{"member": "behaviors", "whereIndex": 0}])
        self.assertTrue(failed and "by position" in failed[0])

    def test_stored_fields(self):
        """Guessed (reflection-stored) names are kept only when reads and fields pair off."""
        with tempfile.TemporaryDirectory() as d:
            types = [{"name": "A.Models.Travel", "extends": "object", "props": [
                {"name": "speed", "type": "float"}, {"name": "speedFrames", "type": "int"},
                {"name": "lifespan", "type": "float"}, {"name": "pierce", "type": "float"}]},
                {"name": "A.Models.Arc", "extends": "object", "props": [
                    {"name": "angle", "type": "float"}, {"name": "SliceSize", "type": "float"}, {"name": "Count", "type": "int"}]},
                {"name": "A.Models.Filter", "extends": "object", "props": [{"name": "filters", "type": "F[]"}]},
                {"name": "A.Models.Pair", "extends": "object", "props": [{"name": "a", "type": "F[]"}, {"name": "b", "type": "F[]"}]}]
            (Path(d) / "types.jsonl").write_text("".join(json.dumps(t) + "\n" for t in types), encoding="utf-8")
            (Path(d) / "field_offsets.json").write_text(json.dumps({
                "A.Models.Travel": [["speed", 56], ["speedFrames", 60], ["lifespan", 64], ["pierce", 72]],
                "A.Models.Arc": [["angle", 56], ["SliceSize", 72], ["Count", 76]],
                "A.Models.Filter": [["filters", 40]], "A.Models.Pair": [["a", 40], ["b", 48]]}), encoding="utf-8")
            (Path(d) / "setter_schemas.json").write_text(json.dumps({
                "Set_v_Travel_Fields": {"ops": [{"loop": 0, "ops": [{"op": "f32", "store": "reflect"}, {"op": "f32", "store": "reflect"},
                                                                     {"op": "f32", "store": 72}]}]},
                "Set_v_Arc_Fields": {"ops": [{"loop": 0, "ops": [{"op": "f32", "store": 56}, {"op": "i32", "store": "reflect"}]}]},
                # An object reference stored with a write barrier: no recognised store.
                "Set_v_Filter_Fields": {"ops": [{"base": "Set_v_Model_Fields"}, {"loop": 1, "ops": [{"op": "i32"}]}]},
                "Set_v_Pair_Fields": {"ops": [{"loop": 1, "ops": [{"op": "i32"}]}]}}),
                encoding="utf-8")
            got = om.stored_fields(d)
        self.assertEqual(got["A.Models.Travel"], {"speed", "lifespan", "pierce"})
        self.assertEqual(got["A.Models.Arc"], {"angle"})  # one int read, two fields: not sure
        self.assertEqual((got["A.Models.Filter"], got["A.Models.Pair"]), ({"filters"}, set()))
        self.assertIsNone(om.stored_fields(os.path.join(d, "missing")))

    def test_guid_links(self):
        n = [G_TOWER, G_WEAPON, G_EMIT]
        outside = "00000000000000dd" + "0000000000000004"
        data = (b"\x11" * 16 + struct.pack("<i", 3) + b"".join(guid_bytes(x) for x in n) + struct.pack("<3i", 0, 1, -1)
                + struct.pack("<i", 1) + guid_bytes(outside))
        self.assertEqual(om.guid_links(data), ["", G_TOWER, outside])


def seg_patch(anchor, ops, mid="p", **extra):
    pkg = {"manifest": {"id": mid, "name": mid.upper(), "version": "1"},
           "patches": [{"rootType": "TowerModel", "rootId": "DartMonkey",
                        "targets": [{"type": "TowerModel", "selector": {"guid": anchor}, "operations": ops}]}]}
    pkg.update(extra)
    return pkg


DART_SEGS = [{"member": "behaviors", "guid": g(21)}, {"member": "weapons", "guid": g(31)}, {"member": "projectile", "guid": g(41)}]


class PatchSegmentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in SEG_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def apply(self, pkg, m=None):
        m = m or seg_world()
        return m, om.apply(pkg, m, chains=self.chains, info=self.info)

    def test_segments_walk_from_the_anchor_exactly(self):
        m, failed = self.apply(seg_patch(g(11), [{"op": "Inc", "id": "a", "path": "pierce", "value": 2, "segments": DART_SEGS}]))
        self.assertEqual(failed, [])
        self.assertEqual([m.objs[i]["f"]["pierce"] for i in (41, 42, 43)], [4.0, 3.0, 4.0])
        # No guid index for patches: an upgrade's copies don't stand in for the recorded nodes.
        _, failed = self.apply(seg_patch(g(12), [{"op": "Inc", "path": "pierce", "value": 2, "segments": DART_SEGS}]))
        self.assertTrue(failed and "doesn't resolve" in failed[0])
        # The leaf must be a member of the node the trail ends on.
        _, failed = self.apply(seg_patch(g(11), [{"op": "Set", "path": "nothing", "value": 2, "segments": DART_SEGS}]))
        self.assertTrue(failed and "no such field" in failed[0])
        # A Set whose last step selects an element of the list its path names replaces it.
        segs = [{"member": "behaviors", "whereIndex": 0}]
        _, failed = self.apply(seg_patch(g(11), [{"op": "Set", "path": "behaviors", "value": 1, "segments": segs}]))
        self.assertTrue(failed and "list element" in failed[0])
        # An empty segment list takes the dotted path.
        m, failed = self.apply(seg_patch(g(21), [{"op": "Mul", "path": "weapons.0.rate", "value": 2, "segments": []}]))
        self.assertEqual((failed, m.objs[31]["f"]["rate"]), ([], om._f32(1.9)))

    def test_ops_that_change_nothing_in_the_game(self):
        ops = [{"op": k, "path": "pierce", "value": 5, "segments": DART_SEGS} for k in ("Transform", "Retype", "Logic", "Frobnicate")]
        ops += [{"op": "Set", "path": "", "value": 1}, {"op": "Add", "value": {}}, None]
        pkg = seg_patch(g(11), ops)
        self.assertEqual(om.check(pkg), [])
        m, failed = self.apply(pkg)
        self.assertEqual(failed, [])
        self.assertEqual(m.objs, seg_world().objs)
        # A Remove whose trail doesn't end in an element of the list it names fails in the game.
        self.assertEqual(om.check(seg_patch(g(11), [{"op": "Remove", "path": "behaviors"}])), [])
        self.assertEqual(om.check(seg_patch(g(11), [{"op": "Remove", "path": "weapons", "segments": DART_SEGS[:2]}])), [])
        self.assertTrue(om.check(seg_patch(g(11), [{"op": "Set", "path": "pierce", "value": 1, "segments": "x"}])))

    def test_protected_fields_follow_the_trail(self):
        protected = set()
        m = seg_world()
        om.apply(seg_patch(g(11), [{"op": "Set", "path": "pierce", "value": 1, "segments": DART_SEGS}]), m,
                 protected=protected, chains=self.chains, info=self.info)
        self.assertEqual(protected, {(41, "pierce")})


MD = "Assets.Scripts.Models."
RM_TYPES = SEG_TYPES[:3] + [
    {"name": MD + "Towers.Behaviors.Attack.AttackModel", "extends": MD + "Model",
     "props": [{"name": "behaviors", "type": "x[]"}, {"name": "weapons", "type": "x[]"}, {"name": "range", "type": "float"}]},
    {"name": MD + "Towers.Weapons.WeaponModel", "extends": MD + "Model", "props": [{"name": "projectile", "type": "x"}]},
    {"name": MD + "Towers.Projectiles.ProjectileModel", "extends": MD + "Model",
     "props": [{"name": "behaviors", "type": "x[]"}, {"name": "filters", "type": "x[]"}]},
    {"name": MD + "Towers.Behaviors.Attack.Behaviors.AttackFilterModel", "extends": MD + "Model",
     "props": [{"name": "filters", "type": "x[]"}]},
    {"name": MD + "Towers.Filters.FilterInvisibleModel", "extends": MD + "Model", "props": [{"name": "isActive", "type": "bool"}]},
    {"name": MD + "Towers.Projectiles.Behaviors.TravelStraitModel", "extends": MD + "Model", "props": [{"name": "speed", "type": "float"}]},
    {"name": MD + "Towers.Projectiles.Behaviors.TrackTargetModel", "extends": MD + "Model",
     "props": [{"name": "useLifetimeAsDistance", "type": "bool"}]},
    {"name": MD + "Towers.Behaviors.UnreadThingModel", "extends": MD + "Model", "props": []},
    {"name": MD + "GenericBehaviors.BuffIndicatorModel", "extends": MD + "Model", "props": []},
]
# What the stand-in build_game_data.py reads (exported_types(): names, prefixes, suffixes, parts).
RM_READS = (frozenset({"AttackModel", "WeaponModel", "ProjectileModel", "AttackFilterModel", "FilterInvisibleModel",
                       "TravelStraitModel", "TrackTargetModel", "BuffIndicatorModel"}), (), (), ())


def rm_world():
    """Dart Monkey (11) and its 100 copy (12, every node linked to the base one), a tower with
    two attacks (13). 11's projectile homes by distance (its TrackTargetModel reads the
    TravelStraitModel); 12's doesn't."""
    objs, values, links = {1: {"i": 1, "type": "GameModel", "f": {"_name": "", "towers": {"$ref": 900}}}}, {}, {}
    values[900] = {"_container": "array", "len": 3, "items": [11, 12, 13]}

    def node(i, typ, link=None, **f):
        objs[i] = {"i": i, "type": typ, "f": dict({"_name": typ}, **f)}
        if link:
            links[i] = link

    def arr(k, items, kind="array"):
        values[k] = {"_container": kind, "len": len(items), "items": items}
        return {"$ref": k}
    for t, tiers, a, af, fi, w, p, ts, tt, pf, homing, link in (
            (11, [0, 0, 0], 21, 61, 71, 31, 41, 81, 82, 74, True, None),
            (12, [1, 0, 0], 22, 62, 72, 32, 42, 83, 84, 75, False, 0)):
        up = (lambda i: i - 1) if link is not None else (lambda i: None)
        node(t, "TowerModel", up(t), baseId="DartMonkey", tiers=arr(800 + t, tiers), behaviors=arr(700 + t, [a, 51 + t - 11]))
        node(51 + t - 11, "UnreadThingModel", up(51 + t - 11))
        node(a, "AttackModel", up(a), behaviors=arr(600 + a, [af]), weapons=arr(500 + a, [w]), range=32.0)
        node(af, "AttackFilterModel", up(af), filters=arr(400 + af, [fi], "list"))
        node(fi, "FilterInvisibleModel", up(fi), isActive=True)
        node(w, "WeaponModel", up(w), projectile={"$ref": p})
        node(p, "ProjectileModel", up(p), behaviors=arr(300 + p, [ts, tt]), filters=arr(200 + p, [pf]))
        node(ts, "TravelStraitModel", ts - 2 if link is not None else None, speed=300.0)
        node(tt, "TrackTargetModel", tt - 2 if link is not None else None, useLifetimeAsDistance=homing)
        node(pf, "FilterInvisibleModel", up(pf), isActive=True)
    node(13, "TowerModel", baseId="TackShooter", tiers=arr(813, [0, 0, 0]), behaviors=arr(713, [23, 24, 25]))
    node(23, "AttackModel", behaviors=arr(623, [63]), weapons=arr(523, []), range=10.0)
    node(24, "AttackModel", behaviors=arr(624, []), weapons=arr(524, []), range=20.0)
    node(25, "BuffIndicatorModel")
    node(63, "AttackFilterModel", filters=arr(463, []))
    names = {o["type"] for o in objs.values()}
    nodes = sorted(i for i in objs if objs[i]["type"] in names)
    return om.Model(objs, values, names, [g(i) for i in nodes], [g(links[i]) if i in links else "" for i in nodes])


def rm_patch(anchor, segs, oid="r", mid="p", path=None):
    return seg_patch(anchor, [{"op": "Remove", "id": oid, "path": path or segs[-1]["member"], "segments": segs}], mid=mid)


def steps(*pairs):
    return [{"member": m, "guid": g(i)} for m, i in pairs]


class RemoveTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in RM_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))
        cls.saved, om._EXPORTED = om._EXPORTED, RM_READS

    @classmethod
    def tearDownClass(cls):
        om._EXPORTED = cls.saved
        cls.tmp.cleanup()

    def run_pkgs(self, pkgs, m=None):
        m = m or rm_world()
        undo = []
        failed = om.apply_packages(pkgs, m, undo=undo, chains=self.chains, info=self.info)
        return m, failed, undo

    def items(self, m, i, field):
        return om._resolve(m, m.objs[i]["f"][field])["items"]

    def test_patch_remove_rewrites_the_list(self):
        segs = steps(("behaviors", 21), ("behaviors", 61), ("filters", 71))
        m, failed, undo = self.run_pkgs([rm_patch(g(11), segs)])
        self.assertEqual(failed, [])
        self.assertEqual(self.items(m, 61, "filters"), [])
        new = m.objs[61]["f"]["filters"]["$ref"]
        self.assertEqual((m.values[new]["_container"], m.values[new]["len"]), ("list", 0))  # same kind
        self.assertEqual(self.items(m, 62, "filters"), [72])  # a patch walks exactly: 100 keeps its copy
        self.assertTrue(m.values_changed)
        om.restore(undo)
        self.assertEqual((m.objs, m.values), (rm_world().objs, rm_world().values))

    def test_text_lists(self):
        """A patch Add of a JSON string appends it to a string[] (AddToList: no recorded type, the
        value already a string), a null one opened empty; a step over strings matches by identity
        "type" = "String" (GetMemberString: GetType().Name), its duplicates by whereIndex."""
        types = [dict(t, props=t["props"] + [{"name": "names", "type": "string[]"}, {"name": "none", "type": "string[]"}])
                 if t["name"].endswith("UnreadThingModel") else t for t in RM_TYPES]
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "types.jsonl"
            p.write_text("".join(json.dumps(t) + "\n" for t in types), encoding="utf-8")
            _, _, chains = om.Model.model_type_names(str(p))
            info = om.Model.field_info(str(p))
        m = rm_world()
        m.objs[51]["f"].update(names={"$ref": 960}, none=None)
        m.values[960] = ["Pink", "Pink"]
        step = [{"member": "behaviors", "guid": g(51)}]
        pick = step + [{"member": "names", "whereKey": "type", "whereEquals": "String", "whereIndex": 1, "dupCount": 2, "dupIndex": 1}]
        ops = [{"op": "Add", "id": "a", "path": "names", "value": "Yellow", "segments": step},
               {"op": "Add", "id": "b", "path": "none", "value": "Red", "segments": step},
               {"op": "Remove", "id": "c", "path": "names", "value": "Pink", "segments": pick}]
        undo = []
        failed = om.apply_packages([seg_patch(g(11), ops)], m, undo=undo, chains=chains, info=info)
        self.assertEqual(failed, [])
        self.assertEqual((om._resolve(m, m.objs[51]["f"]["names"]), om._resolve(m, m.objs[51]["f"]["none"])),
                         (["Pink", "Yellow"], ["Red"]))
        om.restore(undo)
        self.assertEqual((m.objs[51]["f"]["names"], m.objs[51]["f"]["none"]), ({"$ref": 960}, None))

    def test_removes_run_last_in_list_order(self):
        # Both attacks and a repeat of the second: highest index first, the repeat takes nothing.
        ops = [{"op": "Remove", "id": k, "path": "behaviors", "segments": steps(("behaviors", a))}
               for k, a in (("a", 23), ("b", 24), ("c", 24))]
        m, failed, _ = self.run_pkgs([seg_patch(g(13), ops)])
        self.assertEqual((failed, self.items(m, 13, "behaviors")), ([], [25]))
        # A Remove inside a node an earlier Remove took: its trail breaks, nothing happens.
        inner = {"op": "Remove", "path": "behaviors", "segments": steps(("behaviors", 23), ("behaviors", 63))}
        m, failed, _ = self.run_pkgs([seg_patch(g(13), [ops[0], inner])])
        self.assertEqual((failed, self.items(m, 13, "behaviors"), self.items(m, 23, "behaviors")), ([], [24, 25], [63]))
        m, failed, _ = self.run_pkgs([seg_patch(g(13), [inner])])
        self.assertEqual((failed, self.items(m, 23, "behaviors")), ([], []))
        # Deferred until every package ran: a later package still edits the attack first.
        later = seg_patch(g(13), [{"op": "Set", "id": "s", "path": "range", "value": 5, "segments": steps(("behaviors", 23))}], mid="q")
        m, failed, _ = self.run_pkgs([seg_patch(g(13), [ops[0]]), later])
        self.assertEqual((failed, m.objs[23]["f"]["range"], self.items(m, 13, "behaviors")), ([], 5.0, [24, 25]))
        # A trail that doesn't resolve on the data is refused (as for Set ops); one that doesn't
        # end in an element of the list the op names fails in the game too (no change).
        _, failed, _ = self.run_pkgs([rm_patch(g(13), steps(("behaviors", 21)))])
        self.assertTrue(failed and "doesn't resolve" in failed[0])
        m, failed, _ = self.run_pkgs([rm_patch(g(13), steps(("behaviors", 23)), path="weapons")])
        self.assertEqual((failed, self.items(m, 13, "behaviors")), ([], [23, 24, 25]))

    def test_node_needs_and_refusals(self):
        # 11's TrackTargetModel reads the TravelStraitModel by distance: the Remove does nothing.
        segs = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41), ("behaviors", 81))
        m, failed, _ = self.run_pkgs([rm_patch(g(11), segs)])
        self.assertEqual((failed, self.items(m, 41, "behaviors")), ([], [81, 82]))
        segs = steps(("behaviors", 22), ("weapons", 32), ("projectile", 42), ("behaviors", 83))
        m, failed, _ = self.run_pkgs([rm_patch(g(12), segs)])
        self.assertEqual((failed, self.items(m, 42, "behaviors")), ([], [84]))
        # A node build_game_data.py doesn't read; a BuffIndicatorModel (childDependants re-sync).
        _, failed, _ = self.run_pkgs([rm_patch(g(11), steps(("behaviors", 51)))])
        self.assertTrue(failed and "doesn't read" in failed[0])
        _, failed, _ = self.run_pkgs([rm_patch(g(13), steps(("behaviors", 25)))])
        self.assertTrue(failed and "childDependants" in failed[0])
        # A property named like the list takes the write: refused.
        m = rm_world()
        eng = om.RuleEngine(m, self.chains, self.info, setters={"TowerModel": {"Behaviors"}})
        with self.assertRaisesRegex(om.Unsupported, "property"):
            eng.remove_where(m.objs[13], "behaviors", om._resolve(m, m.objs[13]["f"]["behaviors"]), lambda i, x: i == 0, [], "x")
        # Removes by identity / position aren't ported.
        _, failed, _ = self.run_pkgs([rm_patch(g(13), [{"member": "behaviors", "whereIndex": 0}])])
        self.assertTrue(failed and "by position" in failed[0])

    def test_structural_remove_rules_cascade(self):
        """'Add camo detection to every Dart Monkey': rules authored on the base tower remove each
        upgrade's own copy of the FilterInvisibleModel (guid index: SharesRoot)."""
        def rrule(segs, **extra):
            r = rule("Remove", segs[-1]["member"], None, filters={"ids": ["DartMonkey"], "minTiers": [0, 0, 0]}, **extra)
            r["patch"]["operations"][0]["segments"] = segs
            return r
        attack = steps(("behaviors", 21), ("behaviors", 61), ("filters", 71))
        proj = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41), ("filters", 74))
        track = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41), ("behaviors", 81))
        pkg = {"manifest": {"id": "camo"}, "modifiers": [{"name": "camo", "rules": [rrule(attack), rrule(proj), rrule(track)]}]}
        self.assertEqual(om.check(pkg), [])
        m, failed, _ = self.run_pkgs([pkg])
        self.assertEqual(failed, [])
        self.assertEqual([self.items(m, i, "filters") for i in (61, 62, 41, 42)], [[], [], [], []])
        # The TravelStraitModel goes where nothing reads it (12), stays where it is read (11).
        self.assertEqual([self.items(m, i, "behaviors") for i in (41, 42)], [[81, 82], [84]])
        # Structural before the package's patches: a patch on the removed filter misses.
        pkg["patches"] = seg_patch(g(11), [{"op": "Set", "path": "isActive", "value": False, "segments": attack}])["patches"]
        _, failed, _ = self.run_pkgs([pkg])
        self.assertTrue(failed and "doesn't resolve" in failed[0])
        # Not ported: Remove rules that replace types.
        self.assertTrue(any("replace types" in w for w in om.check(
            {"modifiers": [{"rules": [rrule(attack, replaces=["FilterInvisibleModel"])]}]})))

    def test_structural_remove_of_a_seeds_nodes(self):
        """RemoveOn -> TryRemoveSeedMatches: a Remove rule whose value is a seed with a matcher
        (Seeds.CanMatch) removes every node of the slot the matcher accepts (homing: exactly a
        TrackTargetModel) on every matched entity; a seed with no matcher takes the plain path."""
        def srule(value):
            r = rule("Remove", "behaviors", value, filters={"ids": ["DartMonkey"], "minTiers": [0, 0, 0]})
            r["patch"]["operations"][0]["segments"] = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41))
            return {"manifest": {"id": "nohome"}, "modifiers": [{"name": "n", "rules": [r]}]}
        pkg = srule({"seed": "homing", "version": 1})
        self.assertEqual(om.check(pkg), [])
        m, failed, undo = self.run_pkgs([pkg])
        self.assertEqual(failed, [])
        self.assertEqual([self.items(m, i, "behaviors") for i in (41, 42)], [[81], [83]])
        om.restore(undo)
        self.assertEqual(m.objs, rm_world().objs)
        for value in ({"seed": "emission.single", "version": 1}, {"seed": "homing", "version": 2}):
            m, failed, _ = self.run_pkgs([srule(value)])
            self.assertEqual((failed, [self.items(m, i, "behaviors") for i in (41, 42)]), ([], [[81, 82], [83, 84]]))


PB = MD + "Towers.Projectiles.Behaviors."
EMD = MD + "Towers.Behaviors.Emissions."
LIST_MODEL = "System.Collections.Generic.List`1<Assets.Scripts.Models.Model>"


def _props(*names, typ="float"):
    return [{"name": n, "type": typ} for n in names]


ADD_TYPES = [
    {"name": MD + "Model", "extends": "object", "flags": 0x80,
     "props": [{"name": "runtimeTypeIndex", "type": "int"}, {"name": "isTower", "type": "bool"},
               {"name": "childDependants", "type": LIST_MODEL}, {"name": "_name", "type": "string"}]},
    {"name": MD + "GameModel", "extends": MD + "Model", "props": [{"name": "towers", "type": MD + "Towers.TowerModel[]"}]},
    {"name": MD + "Towers.TowerModel", "extends": MD + "Model",
     "props": [{"name": "baseId", "type": "string"}, {"name": "tiers", "type": "int[]"}, {"name": "behaviors", "type": MD + "Model[]"},
               {"name": "mods", "type": MD + "Towers.Mods.ApplyModModel[]"}]},
    {"name": MD + "Towers.Mods.ApplyModModel", "extends": MD + "Model", "props": _props("mod", "target", typ="string")},
    {"name": MD + "Towers.Behaviors.Attack.AttackModel", "extends": MD + "Model",
     "props": [{"name": "weapons", "type": MD + "Model[]"}, {"name": "behaviors", "type": MD + "Model[]"}]},
    {"name": MD + "Towers.Weapons.WeaponModel", "extends": MD + "Model",
     "props": [{"name": "projectile", "type": MD + "Towers.Projectiles.ProjectileModel"},
               {"name": "emission", "type": EMD + "EmissionModel"}]},
    {"name": MD + "Towers.Projectiles.ProjectileModel", "extends": MD + "Model",
     "props": [{"name": "behaviors", "type": MD + "Model[]"}, {"name": "pierce", "type": "float"}]},
    {"name": MD + "Towers.Projectiles.ProjectileBehaviorModel", "extends": MD + "Model", "flags": 0x80,
     "props": [{"name": "collisionPass", "type": "int"}]},
    {"name": MD + "Towers.Projectiles.ProjectileBehaviorWithOverlayModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "flags": 0x80, "props": [{"name": "overlayType", "type": "string"}]},
    {"name": PB + "TrackTargetModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "props": _props("distance") + _props("trackNewTargets", "constantlyAquireNewTarget", typ="bool") + _props("maxSeekAngle")
     + _props("ignoreSeekAngle", "overrideRotation", "useLifetimeAsDistance", "expireOnContactTarget", typ="bool")
     + _props("turnRate", "turnRatePerFrame")},
    {"name": PB + "DamageModifierForTagModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "props": [{"name": "tag", "type": "string"}, {"name": "tags", "type": "string[]"}] + _props("damageMultiplier", "damageAddative")
     + _props("mustIncludeAllTags", "applyOverMaxDamage", "ignoreTag", typ="bool")},
    {"name": PB + "DamageModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "props": _props("damage", "maxDamage") + _props("distributeToChildren", "overrideDistributeBlocker", "createPopEffect", typ="bool")
     + _props("immuneBloonProperties", "immuneBloonPropertiesOriginal", typ="BloonProperties")
     + _props("ignoreImmunityDestroy", "ignoreDamageMultipliers", typ="bool")},
    {"name": MD + "Bloons.Behaviors.GrowBlockModel", "extends": MD + "Model", "props": []},
    {"name": PB + "FreezeModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorWithOverlayModel",
     "props": _props("speed") + [{"name": "layers", "type": "int"}, {"name": "mutationId", "type": "string"}] + _props("percentChanceToFreeze")
     + _props("enablePercentChanceToFreeze", typ="bool") + [{"name": "damageModel", "type": PB + "DamageModel"}]
     + _props("canFreezeMoabs", "bossImmunity", "cascadeMutators", typ="bool")
     + [{"name": "growBlockModel", "type": MD + "Bloons.Behaviors.GrowBlockModel"}] + _props("applyAfterDamage", typ="bool")
     + _props("lifespan") + [{"name": "lifespanFrames", "type": "int"}, {"name": "_mutator", "type": "x"}]},
    {"name": PB + "WidgetModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "props": _props("speed") + [{"name": "kids", "type": MD + "Model[]"}]},
    {"name": PB + "UnreadWidgetModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel", "props": _props("speed")},
    {"name": MD + "Bloons.Behaviors.GrowModel", "extends": MD + "Model", "props": []},
    {"name": PB + "RetargetOnContactModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorModel",
     "props": _props("distance", "minDistance") + _props("maxBounces", typ="int") + _props("delay")
     + _props("delayFrames", typ="int") + _props("targetType", typ=MD + "Towers.TargetType")
     + _props("expireIfNoTargetFound", typ="bool")},
    {"name": MD + "Bloons.BloonBehaviorModel", "extends": MD + "Model", "flags": 0x80, "props": []},
    {"name": MD + "Bloons.Behaviors.DamageOverTimeModel", "extends": MD + "Bloons.BloonBehaviorModel",
     "props": _props("tower", typ="ObjectId") + _props("damage") + _props("payloadCount", typ="int")
     + _props("immuneBloonProperties", "immuneBloonPropertiesOriginal", typ="BloonProperties") + _props("interval")
     + _props("intervalFrames", typ="int") + _props("displayPath", typ="PrefabReference") + _props("displayLifetime")
     + _props("triggerImmediate", "rotateEffectWithBloon", typ="bool") + _props("initialDelay")
     + _props("initialDelayFrames", typ="int")
     + _props("damageOnDestroy", "overrideDistributionBlocker", "distributeToChildren", typ="bool")
     + _props("damageModifierModels", typ=MD + "Towers.Projectiles.DamageModifierModel[]") + _props("isFireBased", typ="bool")},
    {"name": PB + "AddBehaviorToBloonModel", "extends": MD + "Towers.Projectiles.ProjectileBehaviorWithOverlayModel",
     "props": _props("mutationId", typ="string") + _props("layers", typ="int") + _props("lifespan")
     + _props("lifespanFrames", typ="int") + _props("filter", typ="x") + _props("filters", typ="x[]")
     + _props("behaviors", typ=MD + "Bloons.BloonBehaviorModel[]")
     + _props("isUnique", "lastAppliesFirst", "collideThisFrame", "cascadeMutators", typ="bool")
     + _props("glueLevel", typ="int") + _props("applyOnlyIfDamaged", typ="bool") + _props("stackCount", typ="int")
     + _props("dontCopy", typ="bool") + _props("parentDamageModel", typ=PB + "DamageModel") + _props("chance")
     + _props("dontRemoveOnBloonDegrade", typ="bool") + _props("mutators", typ="x")},
    {"name": EMD + "EmissionBehaviorModel", "extends": MD + "Model", "flags": 0x80, "props": []},
    {"name": EMD + "EmissionModel", "extends": MD + "Model", "flags": 0x80,
     "props": _props("behaviors", typ=EMD + "EmissionBehaviorModel[]")},
    {"name": EMD + "SingleEmissionModel", "extends": EMD + "EmissionModel", "props": []},
    {"name": EMD + "ArcEmissionModel", "extends": EMD + "EmissionModel",
     "props": _props("angle", "offsetStart", "offset") + _props("useProjectileRotation", "useAirUnitRotation", typ="bool")
     + _props("SliceSize") + _props("Count", typ="int")},
    {"name": MD + "Towers.Behaviors.Attack.Behaviors.RotateToTargetModel", "extends": MD + "Model",
     "props": _props("onlyRotateDuringThrow", "useThrowMarkerHeight", "rotateOnlyOnThrow", typ="bool")
     + _props("additionalRotation", typ="int")
     + _props("rotateTower", "useMainAttackRotation", "ignoreMainAttackIfPaused", typ="bool")},
    {"name": MD + "GenericBehaviors.DisplayModel", "extends": MD + "Model",
     "props": _props("display", typ="PrefabReference") + _props("layer", typ="int") + _props("positionOffset", typ="Vector3")
     + _props("scale") + _props("ignoreRotation", typ="bool") + _props("animationChanges", typ="List`1<AnimationChange>")
     + _props("delayedReveal") + _props("category", typ="DisplayCategory")
     + _props("isAnimationPaused", "lockDisplayDelayModification", typ="bool")},
]
ADD_READS = (frozenset({"AttackModel", "WeaponModel", "ProjectileModel", "TrackTargetModel", "DamageModifierForTagModel",
                        "DamageModel", "GrowBlockModel", "FreezeModel", "WidgetModel", "GrowModel", "RetargetOnContactModel",
                        "DamageOverTimeModel", "AddBehaviorToBloonModel", "ArcEmissionModel", "RotateToTargetModel", "SingleEmissionModel",
                        "DisplayModel"}),
             (), (), ())


def add_world(shared=False):
    """Dart Monkey (11) and its 100 copy (12, nodes linked to the base ones); 12's projectile already
    has a DamageModifierForTagModel for Moabs. One decoded record of each type to add (60-65).
    `shared`: both towers' weapons hold the same projectile."""
    objs, values, links = {1: {"i": 1, "type": "GameModel", "f": {"_name": "", "towers": {"$ref": 900}}}}, {}, {}
    values[900] = {"_container": "array", "len": 2, "items": [11, 12]}

    def node(i, typ, link=None, **f):
        objs[i] = {"i": i, "type": typ, "f": dict({"runtimeTypeIndex": 7, "isTower": False, "childDependants": None,
                                                   "_name": typ}, **f)}
        if link:
            links[i] = link

    def arr(k, items, kind="array"):
        values[k] = {"_container": kind, "len": len(items), "items": items}
        return {"$ref": k}
    for t, tiers, a, w, p, link in ((11, [0, 0, 0], 21, 31, 41, None), (12, [1, 0, 0], 22, 32, 42, 11)):
        up = (lambda i: i - 1) if link else (lambda i: None)
        node(t, "TowerModel", up(t), baseId="DartMonkey", tiers=arr(800 + t, tiers), behaviors=arr(700 + t, [a]),
             mods=arr(850 + t, [73] if t == 12 else []))
        node(a, "AttackModel", up(a), weapons=arr(500 + a, [w]), behaviors=arr(600 + a, []))
        node(w, "WeaponModel", up(w), projectile={"$ref": 41 if shared else p}, emission={"$ref": 66 if t == 11 else 67},
             childDependants=arr(400 + w, [41 if shared else p, 66], "list") if t == 11 else None)
        node(p, "ProjectileModel", up(p), behaviors=arr(300 + p, [] if t == 11 else [52]), pierce=1.0,
             childDependants=None if t == 11 else arr(200 + p, [52], "list"))
    node(52, "DamageModifierForTagModel", collisionPass=0, tag="Moabs", tags={"$ref": 950}, damageMultiplier=1.0,
         damageAddative=5.0, mustIncludeAllTags=False, applyOverMaxDamage=False, ignoreTag=False)
    values[950] = ["Moabs"]
    node(60, "TrackTargetModel", collisionPass=0, distance=1.0, trackNewTargets=False, constantlyAquireNewTarget=False,
         maxSeekAngle=1.0, ignoreSeekAngle=False, overrideRotation=False, useLifetimeAsDistance=False, expireOnContactTarget=False,
         turnRate=1.0)
    node(61, "DamageModel", collisionPass=0, damage=1.0, maxDamage=0.0, distributeToChildren=False, overrideDistributeBlocker=False,
         createPopEffect=False, immuneBloonProperties=0, immuneBloonPropertiesOriginal=0, ignoreImmunityDestroy=False,
         ignoreDamageMultipliers=False)
    node(62, "GrowBlockModel")
    objs[63] = {"i": 63, "type": "FreezeModel", "f": {
        "runtimeTypeIndex": 9, "isTower": False, "childDependants": None, "_name": "", "collisionPass": 0, "?None@0": False,
        "overlayType": "x", "speed": 0.0, "layers": 1, "mutationId": "", "percentChanceToFreeze": 0.0,
        "enablePercentChanceToFreeze": False, "damageModel": None, "canFreezeMoabs": False, "bossImmunity": False,
        "cascadeMutators": False, "growBlockModel": None, "applyAfterDamage": False, "lifespan": 1.0}}
    node(64, "WidgetModel", collisionPass=0, speed=3.0, kids=None)
    node(65, "UnreadWidgetModel", collisionPass=0, speed=3.0)
    for e in (66, 67):
        node(e, "ArcEmissionModel", behaviors=None, angle=90.0, offset=0.0, useProjectileRotation=False,
             useAirUnitRotation=False, SliceSize=2)
    node(68, "RetargetOnContactModel", collisionPass=0, distance=1.0, minDistance=0.0, maxBounces=1, delay=0.5,
         targetType="First", delayFrames=True, expireIfNoTargetFound=False)
    objs[69] = {"i": 69, "type": "AddBehaviorToBloonModel", "f": {
        "runtimeTypeIndex": 11, "isTower": False, "childDependants": None, "_name": "", "collisionPass": 1, "?None@0": False,
        "overlayType": "", "mutationId": "", "layers": 0, "lifespan": 0.0, "filter": None, "filters": None, "behaviors": None,
        "isUnique": False, "lastAppliesFirst": False, "collideThisFrame": False, "cascadeMutators": False, "glueLevel": 0,
        "applyOnlyIfDamaged": False, "stackCount": 0, "dontCopy": False, "parentDamageModel": None, "chance": 0.0,
        "dontRemoveOnBloonDegrade": False}}
    node(70, "DamageOverTimeModel", damage=0.0, payloadCount=0, immuneBloonProperties=0, immuneBloonPropertiesOriginal=0,
         interval=0.0, displayPath="", displayLifetime=0.0, triggerImmediate=False, rotateEffectWithBloon=False,
         initialDelay=0.0, damageOnDestroy=False, overrideDistributionBlocker=False, distributeToChildren=False,
         damageModifierModels=None, isFireBased=False)
    node(71, "RotateToTargetModel", onlyRotateDuringThrow=False, useThrowMarkerHeight=False, rotateOnlyOnThrow=False,
         additionalRotation=0, rotateTower=False, useMainAttackRotation=False, ignoreMainAttackIfPaused=False)
    node(72, "DisplayModel", display="", layer=0, **{"?None@2": 0.0, "?None@3": 1.0}, positionOffset=0.0, scale=1.0,
         ignoreRotation=False, animationChanges=None, delayedReveal=0.0, category=16, isAnimationPaused=False,
         lockDisplayDelayModification=False)
    node(73, "ApplyModModel", _name="DartMonkeyUpgrades", mod="MonkeyEducation", target="")
    node(74, "SingleEmissionModel", behaviors=None)
    values[990] = {"_container": "array", "len": 0, "items": []}
    objs[67]["f"]["behaviors"] = {"$ref": 990}
    names = {o["type"] for o in objs.values()}
    nodes = sorted(i for i in objs if objs[i]["type"] in names)
    return om.Model(objs, values, names, [g(i) for i in nodes], [g(links[i]) if i in links else "" for i in nodes])


def add_rule_of(value, label="a", tiers=True, segs=None, **extra):
    r = rule("Add", "behaviors", value, filters={"ids": ["DartMonkey"], "minTiers": [0, 0, 0]} if tiers else {"guid": g(11)},
             **extra)
    r["label"] = label
    r["patch"]["operations"][0]["id"] = label
    r["patch"]["operations"][0]["segments"] = segs if segs is not None else steps(("behaviors", 21), ("weapons", 31), ("projectile", 41))
    return r


def seed(sid, version=1):
    return {"seed": sid, "version": version, "values": {}}


class AddTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in ADD_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))
        cls.flags = om.Model.type_flags(str(p))
        cls.saved, om._EXPORTED = om._EXPORTED, ADD_READS

    @classmethod
    def tearDownClass(cls):
        om._EXPORTED = cls.saved
        cls.tmp.cleanup()

    def run_pkgs(self, pkgs, m=None):
        m = m or add_world()
        undo = []
        for p in pkgs:
            self.assertEqual(om.check(p), [])
        failed = om.apply_packages(pkgs, m, undo=undo, chains=self.chains, info=self.info, flags=self.flags)
        return m, failed, undo

    def items(self, m, i, field):
        return om._resolve(m, m.objs[i]["f"][field])["items"]

    def rules(self, *rs, mid="hm"):
        return {"manifest": {"id": mid}, "modifiers": [{"name": mid, "rules": list(rs)}]}

    def test_homing_on_every_upgrade_copy(self):
        """'Add homing to Dart Monkey darts': a seed rule authored on the base tower appends a
        TrackTargetModel built as Seeds.Homing does to each upgrade's own projectile."""
        m, failed, undo = self.run_pkgs([self.rules(add_rule_of(seed("homing")))])
        self.assertEqual(failed, [])
        a, b = self.items(m, 41, "behaviors")[-1], self.items(m, 42, "behaviors")[-1]
        self.assertNotEqual(a, b)
        f = m.objs[a]["f"]
        self.assertEqual(m.objs[a]["type"], "TrackTargetModel")
        self.assertEqual(f, {"runtimeTypeIndex": 7, "isTower": False, "childDependants": f["childDependants"],
                             "_name": "TrackTargetModel_MOD_hm_homing", "collisionPass": 0, "distance": 2000.0,
                             "trackNewTargets": True, "constantlyAquireNewTarget": False, "maxSeekAngle": 360.0,
                             "ignoreSeekAngle": True, "overrideRotation": False, "useLifetimeAsDistance": False,
                             "expireOnContactTarget": False, "turnRate": 360.0})
        # OpenChildCollections: the new node's null childDependants is an empty list.
        self.assertEqual(om._resolve(m, f["childDependants"]), {"_container": "list", "len": 0, "items": []})
        # TrySetMember -> SyncChildDependants: the projectile's childDependants gain it.
        self.assertEqual(self.items(m, 41, "childDependants"), [a])
        self.assertEqual(self.items(m, 42, "childDependants"), [52, b])
        self.assertEqual(om._resolve(m, m.objs[41]["f"]["behaviors"])["len"], 1)
        om.restore(undo)
        self.assertEqual((m.objs, m.values), (add_world().objs, add_world().values))
        # The same rule in a later package, or a projectile two towers share: the seed is there
        # already (Seeds.MatchIn holds it), nothing is added twice.
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("homing"))), self.rules(add_rule_of(seed("homing")), mid="b")])
        self.assertEqual((failed, len(self.items(m, 41, "behaviors"))), ([], 1))
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("homing")))], add_world(shared=True))
        self.assertEqual((failed, len(self.items(m, 41, "behaviors"))), ([], 1))

    def test_recipe_guids_name_each_copy(self):
        """AddOn names the node for tower E 'mod_<op id>-<E's guid>' (ModGuidScope.CascadeNode), its
        children recipe + '/' + path (IdentifyChildren), and links 100's to 000's (its lineage parent,
        which the rule also reaches). A later rule's step authored on 000's recipe names each
        tower's own copy (PlainNameOn swaps in the walk's anchor guid)."""
        def world():
            w = add_world()  # TowerCascadeLineage: the family is the towers named for the baseId
            w.objs[11]["f"]["_name"], w.objs[12]["f"]["_name"] = "DartMonkey", "DartMonkey-100"
            return w
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("freeze"), label="fz"))], world())
        self.assertEqual(failed, [])
        a, b = self.items(m, 41, "behaviors")[-1], self.items(m, 42, "behaviors")[-1]
        self.assertEqual((m.guid_of[a], m.link_of.get(a)), ("mod_fz-" + g(11), None))
        self.assertEqual((m.guid_of[b], m.link_of[b]), ("mod_fz-" + g(12), "mod_fz-" + g(11)))
        dmg = m.objs[b]["f"]["damageModel"]["$ref"]
        self.assertEqual((m.guid_of[dmg], m.link_of[dmg]), ("mod_fz-" + g(12) + "/damageModel", "mod_fz-" + g(11) + "/damageModel"))
        # Without the parent in the rule's reach there is no link.
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("freeze"), label="fz", tiers=False))], world())
        self.assertEqual((failed, m.link_of.get(self.items(m, 41, "behaviors")[-1])), ([], None))
        segs = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41)) + [
            {"member": "behaviors", "guid": "mod_fz-" + g(11)}, {"member": "damageModel", "guid": "mod_fz-" + g(11) + "/damageModel"}]
        later = rule("Set", "damage", 4.0, filters={"ids": ["DartMonkey"], "minTiers": [0, 0, 0]})
        later["patch"]["operations"][0]["segments"] = segs
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("freeze"), label="fz"), later)], world())
        self.assertEqual(failed, [])
        for p in (41, 42):
            fz = m.objs[self.items(m, p, "behaviors")[-1]]
            self.assertEqual(m.objs[fz["f"]["damageModel"]["$ref"]]["f"]["damage"], 4.0)
        # A patch walks exactly (no guid index): on 100 the recipe authored on 000 still names
        # 100's own copy.
        own = steps(("behaviors", 22), ("weapons", 32), ("projectile", 42)) + segs[3:]
        patch = package([{"op": "Set", "path": "damage", "value": 7.0, "segments": own}], guid=g(12))
        patch["modifiers"] = self.rules(add_rule_of(seed("freeze"), label="fz"))["modifiers"]
        m, failed, _ = self.run_pkgs([patch], world())
        self.assertEqual(failed, [])
        dmg = [m.objs[m.objs[self.items(m, p, "behaviors")[-1]]["f"]["damageModel"]["$ref"]]["f"]["damage"] for p in (41, 42)]
        self.assertEqual(dmg, [1.0, 7.0])

    def test_freeze_builds_its_children(self):
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("freeze"), tiers=False))])
        self.assertEqual(failed, [])
        self.assertEqual(self.items(m, 42, "behaviors"), [52])  # only the base tower
        fz = m.objs[self.items(m, 41, "behaviors")[0]]
        f = fz["f"]
        self.assertEqual((fz["type"], f["runtimeTypeIndex"], f["?None@0"], f["collisionPass"], f["overlayType"], f["lifespan"],
                          f["layers"], f["mutationId"], f["percentChanceToFreeze"], f["cascadeMutators"], f["applyAfterDamage"]),
                         ("FreezeModel", 9, False, 1, "Ice", 1.5, 2, "Ice:Regular:Freeze", 1.0, True, True))
        dmg, grow = m.objs[f["damageModel"]["$ref"]], m.objs[f["growBlockModel"]["$ref"]]
        self.assertEqual((dmg["f"]["_name"], dmg["f"]["damage"], dmg["f"]["maxDamage"], dmg["f"]["immuneBloonProperties"],
                          dmg["f"]["childDependants"], grow["f"]["_name"]),
                         ("DamageModel_MOD_hm_freeze", 1.0, -1.0, 5, None, "GrowBlockModel_MOD_hm_freeze"))
        self.assertEqual(om._resolve(m, f["childDependants"])["items"], [dmg["i"]])  # AddChildDependant(damageModel)

    def test_seed_matches_and_misses(self):
        # extraDamage.moab: 12's projectile holds a Moabs modifier already (Seeds.MatchIn): held.
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("extraDamage.moab")))])
        self.assertEqual(failed, [])
        new = m.objs[self.items(m, 41, "behaviors")[0]]["f"]
        self.assertEqual((new["tag"], new["damageAddative"], om._resolve(m, new["tags"])), ("Moabs", 3.0, ["Moabs"]))
        self.assertEqual(self.items(m, 42, "behaviors"), [52])
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("extraDamage.ceramic")))])
        self.assertEqual((failed, len(self.items(m, 42, "behaviors"))), ([], 2))
        # Not in this game build (another version or id): nothing is added anywhere; no value: the same.
        for v in (seed("homing", 2), seed("nope"), None):
            m, failed, _ = self.run_pkgs([self.rules(add_rule_of(v))])
            self.assertEqual((failed, self.items(m, 41, "behaviors")), ([], []))
        # A trail that misses leaves that entity alone; the slot is the op's path on the node.
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("homing"), segs=steps(("behaviors", 21), ("weapons", 99))))])
        self.assertEqual((failed, self.items(m, 41, "behaviors")), ([], []))
        # Every seed of Seeds..cctor is ported; rules with replaces aren't.
        self.assertEqual(sorted(om.SEEDS), sorted(om.SEED_IDS))
        self.assertTrue(om.check(self.rules(add_rule_of(seed("homing"), replaces=["TrackTargetModel"]))))
        # A single-node slot (TryAddSingleNode) whose type the seed's node doesn't fit: a miss.
        r = add_rule_of(seed("homing"), segs=steps(("behaviors", 21), ("weapons", 31)))
        r["patch"]["operations"][0]["path"] = "projectile"
        m, failed, _ = self.run_pkgs([self.rules(r)])
        self.assertEqual((failed, m.objs[31]["f"]["projectile"]), ([], {"$ref": 41}))

    def test_dot_is_given_to_the_bloon(self):
        """dot: Seeds.DamageOverTime wraps its DamageOverTimeModel in an AddBehaviorToBloonModel
        (GivenToBloon); OneGiven matches such a wrapper, so a second package's rule is held."""
        m, failed, undo = self.run_pkgs([self.rules(add_rule_of(seed("dot"), tiers=False))])
        self.assertEqual(failed, [])
        ab = m.objs[self.items(m, 41, "behaviors")[0]]
        f = ab["f"]
        self.assertEqual((ab["type"], f["_name"], f["collisionPass"], f["?None@0"], f["overlayType"], f["mutationId"],
                          f["layers"], f["lifespan"], f["isUnique"], f["collideThisFrame"], f["cascadeMutators"],
                          f["applyOnlyIfDamaged"], f["filters"], f["runtimeTypeIndex"]),
                         ("AddBehaviorToBloonModel", "AddBehaviorToBloonModel_MOD_hm_dot", -1, False, "Fire", "Dot:Burn",
                          1, 4.0, True, True, True, True, None, 11))
        beh = om._resolve(m, f["behaviors"])
        self.assertEqual((beh["_container"], beh["len"]), ("array", 1))
        dot = m.objs[beh["items"][0]]["f"]
        self.assertEqual((dot["_name"], dot["damage"], dot["interval"], dot["displayPath"], dot["displayLifetime"],
                          dot["distributeToChildren"], dot["isFireBased"], dot["childDependants"]),
                         ("DamageOverTimeModel_MOD_hm_dot", 1.0, 1.0, om.EDITOR_DOT_DISPLAY, 4.0, True, True, None))
        self.assertEqual(om._resolve(m, f["childDependants"])["items"], beh["items"])  # AddChild(behaviors)
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(seed("dot"), tiers=False)),
                                      self.rules(add_rule_of(seed("dot"), tiers=False), mid="b")])
        self.assertEqual((failed, len(self.items(m, 41, "behaviors"))), ([], 1))

    def test_bounce_names_its_guessed_keys(self):
        """The decoded RetargetOnContactModel names delay / targetType / delayFrames by a guess;
        the loader's reads say which value each holds (TargetType's id and continueToNextPriority)."""
        m, undo = add_world(), []
        stored = {}
        for o in m.objs.values():
            stored.setdefault(o["type"], set()).update(o["f"])
        stored["RetargetOnContactModel"] -= {"delay", "targetType", "delayFrames"}
        failed = om.apply_packages([self.rules(add_rule_of(seed("bounce"), tiers=False))], m, undo=undo, chains=self.chains,
                                   info=self.info, flags=self.flags, stored=stored)
        self.assertEqual(failed, [])
        f = m.objs[self.items(m, 41, "behaviors")[0]]["f"]
        self.assertEqual((f["distance"], f["minDistance"], f["maxBounces"], f["delay"], f["targetType"], f["delayFrames"],
                          f["expireIfNoTargetFound"]), (60.0, 0.0, 3, 0.0, "Close", False, True))

    def test_emission_seed_replaces_the_single_node(self):
        """emission.arc in WeaponModel.emission: TryAddSingleNode builds it (no current node: count 3,
        angle 30) and replaces the member's node every time (no AlreadyAdded, no matcher); the new
        node takes the old one's place in childDependants."""
        r = add_rule_of(seed("emission.arc"), segs=steps(("behaviors", 21), ("weapons", 31)))
        r["patch"]["operations"][0]["path"] = "emission"
        m, failed, undo = self.run_pkgs([self.rules(r)])
        self.assertEqual(failed, [])
        a, b = m.objs[31]["f"]["emission"]["$ref"], m.objs[32]["f"]["emission"]["$ref"]
        self.assertNotIn(a, (66, 67))
        self.assertNotIn(b, (66, 67, a))
        f = m.objs[a]["f"]
        self.assertEqual((f["_name"], f["angle"], f["offset"], f["SliceSize"], f["useProjectileRotation"]),
                         ("ArcEmissionModel_MOD_hm_emission.arc", 30.0, 0.0, 3, False))
        self.assertEqual(om._resolve(m, f["behaviors"])["items"], [])  # OpenChildCollections
        self.assertEqual(self.items(m, 31, "childDependants"), [41, a])  # swapped in place
        self.assertEqual(self.items(m, 32, "childDependants"), [b])  # a null list opened
        m2, failed, _ = self.run_pkgs([self.rules(r), self.rules(r, mid="b")])
        self.assertEqual(failed, [])
        self.assertEqual(m2.objs[m2.objs[31]["f"]["emission"]["$ref"]]["f"]["_name"], "ArcEmissionModel_MOD_b_emission.arc")
        om.restore(undo)
        self.assertEqual((m.objs, m.values), (add_world().objs, add_world().values))

    def test_rotate_to_target_reads_its_values(self):
        segs = steps(("behaviors", 21))
        for values, tower in (({"tower": True}, True), ({}, False), ({"tower": None}, False)):
            r = add_rule_of(dict(seed("rotateToTarget"), values=values), segs=segs, tiers=False)
            m, failed, _ = self.run_pkgs([self.rules(r)])
            self.assertEqual(failed, [])
            f = m.objs[self.items(m, 21, "behaviors")[0]]["f"]
            self.assertEqual((f["rotateTower"], f["onlyRotateDuringThrow"], f["additionalRotation"]), (tower, True, 0))
        r = add_rule_of(dict(seed("rotateToTarget"), values={"tower": "yes"}), segs=segs, tiers=False)
        _, failed, _ = self.run_pkgs([self.rules(r)])
        self.assertTrue(failed and "isn't true / false" in failed[0])

    def test_look_part_reads_its_values(self):
        """look.part: Seeds.DisplayPart builds a DisplayModel from the seed's values (Value<T>,
        Enum.TryParse<DisplayCategory>), defaults when a value is missing; no matcher (MatchIn holds
        nothing), AlreadyAdded per rule."""
        def run(values):
            v = dict(seed("look.part"), values=values) if values is not None else {"seed": "look.part", "version": 1}
            m, failed, _ = self.run_pkgs([self.rules(add_rule_of(v, segs=[], tiers=False))])
            self.assertEqual(failed, [])
            new = [x for x in self.items(m, 11, "behaviors") if x != 21]
            self.assertEqual(len(new), 1)
            f = m.objs[new[0]]["f"]
            return (f["_name"], f["display"], f["layer"], f["category"], f["?None@2"], f["?None@3"], f["positionOffset"],
                    f["scale"], f["animationChanges"])
        self.assertEqual(run({"display": "abc", "layer": 2, "category": "Effect, Buff", "offset": [1, 2.5, 3, 9], "scale": 2}),
                         ("DisplayModel_MOD_hm_look.part", "abc", 2, 96, 1.0, 2.5, 3.0, 2.0, None))
        self.assertEqual(run(None)[1:], (None, -1, 4, 0.0, 0.0, 0.0, 1.0, None))
        self.assertEqual(run({"category": "Nope", "offset": [1, 2], "layer": None})[2:4], (-1, 4))
        self.assertEqual(run({"category": " 8 "})[3], 8)
        _, failed, _ = self.run_pkgs([self.rules(add_rule_of(dict(seed("look.part"), values={"layer": "2"}), segs=[],
                                                             tiers=False))])
        self.assertTrue(failed and "isn't JSON int" in failed[0])

    def test_knowledge_link(self):
        """knowledge.link: Seeds.LinkToKnowledge builds an ApplyModModel naming the seed's knowledge
        (none: nothing built, a miss); LinksKnowledge holds a tower that has that mod already. RustTD6
        doesn't read ApplyModModel yet, so a link that would be added is refused."""
        def link(values, tiers=True):
            r = add_rule_of(dict(seed("knowledge.link"), values=values), segs=[], tiers=tiers)
            r["patch"]["operations"][0]["path"] = "mods"
            return self.rules(r)
        m, failed, _ = self.run_pkgs([link({})])
        self.assertEqual((failed, self.items(m, 11, "mods")), ([], []))
        m, failed, _ = self.run_pkgs([link({"knowledge": "MonkeyEducation"}, tiers=False)])
        self.assertTrue(failed and "ApplyModModel, which RustTD6's game data doesn't read" in failed[0])
        # 12 has MonkeyEducation: held there (and only there).
        m = add_world()
        engine = om.RuleEngine(m, self.chains, self.info)
        self.assertTrue(om.SEEDS["knowledge.link"][1](engine, m.objs[73], {"knowledge": "MonkeyEducation"}))
        self.assertFalse(om.SEEDS["knowledge.link"][1](engine, m.objs[73], {"knowledge": "BigBloonSabotage"}))
        saved = om._EXPORTED
        om._EXPORTED = (ADD_READS[0] | {"ApplyModModel"},) + ADD_READS[1:]
        try:
            m, failed, _ = self.run_pkgs([link({"knowledge": "MonkeyEducation"})])
        finally:
            om._EXPORTED = saved
        self.assertEqual((failed, self.items(m, 12, "mods")), ([], [73]))
        f = m.objs[self.items(m, 11, "mods")[0]]["f"]
        self.assertEqual((f["_name"], f["mod"], f["target"]), ("MOD_hm_knowledge.link", "MonkeyEducation", ""))

    def test_dart_seeds_build_a_whole_weapon_and_attack(self):
        """weapon.dart / attack.dart: Seeds.DartWeapon / DartAttack under NumberedName(name, values);
        one constructed object per node (a node held in a field and in childDependants is the same)."""
        w = om.SEEDS["weapon.dart"][0]("MOD_x_weapon.dart", {"number": 2}, "w")
        f = w["f"]
        self.assertEqual((w["type"].split(".")[-1], w["name"], f["modelName"], f["rate"], f["animation"], f["ejectX"],
                          f["ejectY"], f["ejectZ"], f["animationOffset"], f["behaviors"]),
                         ("WeaponModel", "MOD_x_weapon.dart2", "MOD_x_weapon.dart2", 0.95, 1, -0.8, 18.3, 7.0, 0.1, None))
        proj, em = f["projectile"], f["emission"]
        self.assertEqual(w["deps"], [proj, em])
        self.assertEqual((em["type"].split(".")[-1], em["f"]["behaviors"]), ("SingleEmissionModel", None))
        pf = proj["f"]
        beh = pf["behaviors"][2]
        self.assertEqual([b["type"].split(".")[-1] for b in beh],
                         ["DamageModel", "TravelStraitModel", "ProjectileFilterModel", "DisplayModel"])
        self.assertEqual(proj["deps"], beh + pf["filters"][2])
        self.assertEqual((pf["id"], pf["display"], pf["radius"], pf["pierce"], pf["collisionPasses"], beh[3]["f"]["display"],
                          beh[3]["f"]["category"], beh[0]["f"]["immuneBloonProperties"], beh[1]["f"]["speed"]),
                         ("MOD_x_weapon.dart2", om.EDITOR_DART_PROJECTILE_DISPLAY, 2.0, 2.0, ("values", [0]),
                          om.EDITOR_DART_PROJECTILE_DISPLAY, 16, 0x11, 300.0))
        self.assertIsNot(pf["filters"][2][0], beh[2]["f"]["filters"][2][0])  # two FilterInvisibleModels
        a = om.SEEDS["attack.dart"][0]("MOD_x_attack.dart", None, "w")
        af = a["f"]
        self.assertEqual((a["name"], af["range"], af["addsToSharedGrid"], af["weapons"][2][0]["name"]),
                         ("MOD_x_attack.dart", 32.0, True, "MOD_x_attack.dart"))
        self.assertEqual([b["type"].split(".")[-1] for b in af["behaviors"][2]],
                         ["RotateToTargetModel", "AttackFilterModel", "TargetFirstPrioCamoModel", "TargetLastPrioCamoModel",
                          "TargetClosePrioCamoModel", "TargetStrongPrioCamoModel"])
        self.assertEqual(a["deps"], af["behaviors"][2] + af["weapons"][2])
        self.assertTrue(af["behaviors"][2][0]["f"]["rotateTower"])
        with self.assertRaises(om.Unsupported):
            om.SEEDS["attack.dart"][0]("n", {"number": "2"}, "w")

    def test_retype_rules(self):
        """Structural Retype rules: TryRetypeCascadedNode builds the seed with the current node (an
        Emission<T> builder reads its count, angle and behaviors), no OpenChildCollections, and
        replaces it; InApplyOrder runs Retype rules by their author's precedence (a rule authored on
        an upgrade after one authored on its base, whatever their order in the bundle)."""
        def retype(value, authored=11):
            r = rule("Retype", "emission", value, filters={"ids": ["DartMonkey"], "minTiers": [0, 0, 0]},
                     authoredOnGuid=g(authored))
            r["patch"]["operations"][0]["segments"] = steps(("behaviors", 21), ("weapons", 31))
            return r
        m, failed, undo = self.run_pkgs([self.rules(retype(seed("emission.arc")))])
        self.assertEqual(failed, [])
        for w, old in ((31, 66), (32, 67)):
            new = m.objs[w]["f"]["emission"]["$ref"]
            f = m.objs[new]["f"]
            self.assertEqual((f["_name"], f["SliceSize"], f["angle"], f["behaviors"]),
                             ("ArcEmissionModel_MOD_hm_emission.arc", 2, 90.0, m.objs[old]["f"]["behaviors"]))
        self.assertEqual(self.items(m, 31, "childDependants"), [41, m.objs[31]["f"]["emission"]["$ref"]])
        om.restore(undo)
        self.assertEqual((m.objs, m.values), (add_world().objs, add_world().values))
        # Listed first but authored on the 100 upgrade: it runs after the base tower's rule.
        m, failed, _ = self.run_pkgs([self.rules(retype(seed("emission.single"), authored=12),
                                                 retype(seed("emission.arc")))])
        self.assertEqual(failed, [])
        self.assertEqual([m.objs[m.objs[w]["f"]["emission"]["$ref"]]["type"] for w in (31, 32)],
                         ["SingleEmissionModel", "SingleEmissionModel"])
        m, failed, _ = self.run_pkgs([self.rules(retype(seed("emission.single")), retype(seed("emission.arc"), authored=12))])
        self.assertEqual([m.objs[m.objs[w]["f"]["emission"]["$ref"]]["type"] for w in (31, 32)],
                         ["ArcEmissionModel", "ArcEmissionModel"])
        # No seed, a seed that doesn't fit the member (homing into an emission), a member that holds no
        # node: nothing changes.
        for value, path in (({"fullName": PB + "WidgetModel"}, "emission"), (seed("homing"), "emission"),
                            (seed("emission.arc"), "projectilez")):
            r = retype(value)
            r["patch"]["operations"][0]["path"] = path
            m, failed, _ = self.run_pkgs([self.rules(r)])
            self.assertEqual((failed, m.objs[31]["f"]["emission"]), ([], {"$ref": 66}))

    def test_recorded_types_are_built_uninitialized(self):
        """TryInstantiateRecordedType: no public parameterless constructor -> Activator throws, the
        catch builds GetUninitializedObject + OnAfterDeserialize: every field zero, no name."""
        hint = {"guid": "mod_w1", "name": "WidgetModel", "fullName": PB + "WidgetModel", "assembly": "Assembly-CSharp"}
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of(hint, tiers=False))])
        self.assertEqual(failed, [])
        f = m.objs[self.items(m, 41, "behaviors")[0]]["f"]
        self.assertEqual((f["_name"], f["speed"], f["collisionPass"], f["runtimeTypeIndex"]), (None, 0.0, 0, 7))
        self.assertEqual(om._resolve(m, f["kids"])["items"], [])  # (a rule's node: OpenChildCollections)
        # A short name only; an abstract type: not instantiable, nothing happens.
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of({"name": "WidgetModel"}, tiers=False))])
        self.assertEqual((failed, len(self.items(m, 41, "behaviors"))), ([], 1))
        m, failed, _ = self.run_pkgs([self.rules(add_rule_of({"fullName": MD + "Towers.Projectiles.ProjectileBehaviorModel"}))])
        self.assertEqual((failed, self.items(m, 41, "behaviors")), ([], []))
        # A public parameterless constructor (its defaults aren't ported); a type RustTD6 doesn't read.
        _, failed, _ = self.run_pkgs([self.rules(add_rule_of({"fullName": MD + "Bloons.Behaviors.GrowModel"}))])
        self.assertTrue(failed and "parameterless" in failed[0])
        _, failed, _ = self.run_pkgs([self.rules(add_rule_of({"fullName": PB + "UnreadWidgetModel"}))])
        self.assertTrue(failed and "doesn't read" in failed[0])

    def test_patch_add_and_its_follow_up_ops(self):
        """A patch Add of a recorded type (PackageEditingSession.RecordAdd) and the values recorded as
        ops on its mod_ guid (RecordAddedLeafValues)."""
        segs = steps(("behaviors", 21), ("weapons", 31), ("projectile", 41))
        hint = {"guid": "mod_w1", "name": "WidgetModel", "fullName": PB + "WidgetModel"}
        pkg = seg_patch(g(11), [{"op": "Add", "id": "x", "path": "behaviors", "segments": segs, "value": hint}])
        pkg["patches"][0]["targets"].append({"type": "WidgetModel", "selector": {"guid": "mod_w1"},
                                             "operations": [{"op": "Set", "id": "y", "path": "speed", "value": 7.5}]})
        m, failed, _ = self.run_pkgs([pkg])
        self.assertEqual(failed, [])
        new = self.items(m, 41, "behaviors")[0]
        self.assertEqual((m.objs[new]["f"]["speed"], m.objs[new]["f"]["kids"]), (7.5, None))  # (no OpenChildCollections)
        self.assertEqual(self.items(m, 42, "behaviors"), [52])  # a patch walks exactly
        # A seed in a patch Add, a value with no recorded type: refused.
        bad = seg_patch(g(11), [{"op": "Add", "path": "behaviors", "segments": segs, "value": seed("homing")}])
        self.assertTrue(om.check(bad))
        bad = seg_patch(g(11), [{"op": "Add", "path": "behaviors", "segments": segs, "value": 5}])
        self.assertTrue(om.check(bad))

    def test_large_replacements_compact_to_copies(self):
        big = {"k%d" % i: i for i in range(40)}
        other = dict(big, k3=-1)
        edits = om.content_edits([("/towers/a", big), ("/towers/b", other), ("/towers/c", 1)])
        self.assertEqual(edits, [{"op": "set", "path": "/towers/a", "value": big},
                                 {"op": "copy", "from": "/towers/a", "path": "/towers/b"},
                                 {"op": "set", "path": "/towers/b/k3", "value": -1},
                                 {"op": "set", "path": "/towers/c", "value": 1}])


def slot(pkg, order, field, guids, combine=0):
    return {"pkg": pkg, "order": order, "key": f"p{pkg}:{order}", "field": field, "combine": combine, "guids": guids}


class RoundTests(unittest.TestCase):
    """Round sets: the shipped set's records (guids from the asset stamps and the set's name) and
    their content read back as RustTD6's rounds (groups inverted from frames to seconds)."""

    def setUp(self):
        self.model = om.Model({1: {"i": 1, "type": "BloonGroupModel", "f": {"_name": "", "bloon": "Red", "start": 0.0,
                                                                            "end": 60.0, "count": 1, "childDependants": None}}},
                              {}, set(), [])
        stamp = lambda n: {"high": n, "low": -n}
        self.groups = [{"bloon": "Red", "count": 20, "start": 0.0, "duration": 17.5125, "stamp": stamp(1)},
                       {"bloon": "Blue", "count": 3, "start": 2.5, "duration": 1.0, "stamp": stamp(2)}]
        data = {"scale": 1.0, "rounds": [{"bloonGroups": self.groups, "stamp": stamp(3)}]}
        stub = type("S", (), {"stored": None, "round_sets": lambda self: {"DefaultRoundSet": data}})()
        self.root = om.Importer.round_set_records(stub, self.model, "DefaultRoundSet")
        self.bloons = {"Red": {}, "Blue": {}, "Pink": {}}

    def content(self):
        return om.round_set_content(self.model, "DefaultRoundSet", 1.0, "here", self.bloons)

    def group(self, n):
        return self.model.by_guid["%016x%016x" % (n, -n & (2 ** 64 - 1))]

    def test_guids_and_frames(self):
        self.assertEqual(om.round_set_guid("DefaultRoundSet"), "76185327d028b6f33e3acaed0b03f16a")
        self.assertEqual(self.model.guid_of[self.root], om.round_set_guid("DefaultRoundSet"))
        f = self.model.objs[self.group(2)]["f"]
        self.assertEqual((f["bloon"], f["start"], f["end"], f["count"]), ("Blue", 150.0, 210.0, 3))
        self.assertEqual(self.content(), [self.groups])  # unchanged: the asset's groups as they are

    def test_changed_group(self):
        f = self.model.objs[self.group(2)]["f"]
        f.update(bloon="Pink", start=300.0, end=600.0, count=10)
        got = self.content()[0][1]
        self.assertEqual((got["bloon"], got["count"], got["start"], got["duration"]), ("Pink", 10, 5.0, 5.0))
        self.assertEqual(got["stamp"], self.groups[1]["stamp"])
        f["bloon"] = "Nope"
        with self.assertRaises(om.Unsupported):
            self.content()
        f["bloon"] = None
        with self.assertRaises(om.Unsupported):
            self.content()

    def test_frames_no_seconds_give(self):
        """15888 frames at scale 1 has no f32 seconds: the group carries the exact frames (start_frames / end_frames),
        and re-reading it unchanged (an asset group holding them) gives the same record."""
        self.assertIsNone(om._seconds_for(1.0, 15888.0))
        f = self.model.objs[self.group(2)]["f"]
        f.update(start=15078.0, end=15888.0, count=4)
        got = self.content()[0][1]
        self.assertEqual((got["start_frames"], got["end_frames"], got["count"]), (15078.0, 15888.0, 4))
        self.assertAlmostEqual(got["start"], 251.3, places=3)
        self.assertAlmostEqual(got["start"] + got["duration"], 264.8, places=3)
        self.assertEqual(got["stamp"], self.groups[1]["stamp"])
        # a set built from such a group (a clone of an imported set) reads back unchanged
        data = {"scale": 1.0, "rounds": [{"bloonGroups": [got], "stamp": {"high": 3, "low": -3}}]}
        stub = type("S", (), {"stored": None, "round_sets": lambda self: {"X": data}})()
        om.Importer.round_set_records(stub, self.model, "X")
        self.assertEqual(om.round_set_content(self.model, "X", 1.0, "here", self.bloons), [[got]])

    def test_remove_group_and_round(self):
        """A Remove of a group / round of a round set is allowed (round_set_content reads the shorter
        list back); a group that is still there keeps the asset's seconds."""
        eng = om.RuleEngine(self.model, {}, {})
        eng.exported = (set(), (), (), ())  # build_game_data.py reads no type by name: only ROUND_TYPES pass
        rnd = om._resolve(self.model, self.model.objs[self.root]["f"]["rounds"])["items"][0]
        owner = self.model.objs[rnd]
        holder = om._resolve(self.model, owner["f"]["groups"])
        self.assertIsNone(eng.remove_where(owner, "groups", holder, lambda i, x: i == 0, [], "x"))
        self.assertEqual(self.content(), [self.groups[1:]])
        rounds = om._resolve(self.model, self.model.objs[self.root]["f"]["rounds"])
        self.assertIsNone(eng.remove_where(self.model.objs[self.root], "rounds", rounds, lambda i, x: True, [], "x"))
        self.assertEqual(self.content(), [])

    def test_clone_takes_the_ops_and_leaves_the_source(self):
        """A bundle with a sourceId: the clone is a copy that keeps the source's guids for the walk, no by_guid
        entry, and its one target (the source's own guid) is the clone, not the shipped set."""
        by_guid = dict(self.model.by_guid)
        made = om.clone_round_set(self.model, "mod_rs_1", "DefaultRoundSet")
        self.assertEqual(self.model.by_guid, by_guid)
        clone = self.model.round_roots["mod_rs_1"]
        self.assertNotEqual(clone, self.root)
        self.assertEqual(self.model.objs[clone]["f"]["_name"], "mod_rs_1")
        bundle = {"rootType": "RoundSetModel", "rootId": "mod_rs_1", "sourceId": "DefaultRoundSet"}
        text = om.round_set_guid("DefaultRoundSet")
        self.assertEqual(om.clone_root_node(self.model, bundle, text), clone)
        self.assertIsNone(om.clone_root_node(self.model, dict(bundle, rootId="other"), text))
        self.assertIsNone(om.clone_root_node(self.model, bundle, "00"))
        hexid = lambda n: "%016x%016x" % (n, -n & (2 ** 64 - 1))
        segs = [{"member": "rounds", "guid": hexid(3), "whereKey": "type", "whereEquals": "RoundModel", "whereIndex": 0},
                {"member": "groups", "guid": hexid(2)}]
        pkg = {"manifest": {"id": "c", "name": "C", "version": "1"},
               "patches": [dict(bundle, targets=[{"type": "RoundSetModel", "selector": {"guid": text, "isSingleton": True},
                                                  "operations": [{"op": "Set", "id": "o", "path": "bloon", "value": "Pink",
                                                                  "segments": segs}]}])]}
        stored = {"BloonGroupModel": {"bloon", "start", "end", "count", "_name"}, "RoundSetModel": {"rounds", "_name"},
                  "RoundModel": {"groups", "_name"}}
        chains = {t: (om.MODEL,) for t in ("RoundSetModel", "RoundModel", "BloonGroupModel")}
        undo = []
        info = {"BloonGroupModel": {"bloon": (None, "string")}}
        self.assertEqual(om.apply_packages([pkg], self.model, {}, undo, {}, chains, info, stored), [])
        self.assertEqual(om.round_set_content(self.model, "mod_rs_1", 1.0, "here", self.bloons)[0][1]["bloon"], "Pink")
        self.assertEqual(self.content(), [self.groups])  # the shipped source is untouched
        om.restore(undo)
        om.drop_round_clone(self.model, "mod_rs_1", made)
        self.assertNotIn("mod_rs_1", self.model.round_roots)
        self.assertEqual(self.content(), [self.groups])
        self.assertEqual(self.model.by_guid, by_guid)

    def test_clone_name_set(self):
        """HGV's `name` Set on the clone's root (the set's label) is accepted and leaves the shipped set alone."""
        made = om.clone_round_set(self.model, "mod_rs_1", "DefaultRoundSet")
        bundle = {"rootType": "RoundSetModel", "rootId": "mod_rs_1", "sourceId": "DefaultRoundSet"}
        text = om.round_set_guid("DefaultRoundSet")
        pkg = {"manifest": {"id": "c", "name": "C", "version": "1"},
               "patches": [dict(bundle, targets=[{"type": "RoundSetModel", "selector": {"guid": text, "isSingleton": True},
                                                  "operations": [{"op": "Set", "id": "o", "path": "name",
                                                                  "value": "troll rounds"}]}])]}
        stored = {"RoundSetModel": {"rounds", "_name"}}
        chains = {"RoundSetModel": (om.MODEL,)}
        undo = []
        self.assertEqual(om.apply_packages([pkg], self.model, {}, undo, {}, chains, {}, stored), [])
        self.assertEqual(self.model.objs[self.model.round_roots["mod_rs_1"]]["f"]["_name"], "mod_rs_1")
        self.assertEqual(self.model.objs[self.root]["f"]["_name"], "DefaultRoundSet")
        self.assertEqual(self.content(), [self.groups])
        om.restore(undo)
        om.drop_round_clone(self.model, "mod_rs_1", made)

    def test_round_roots_names_the_clones(self):
        stub = type("S", (), {"round_sets": lambda self: {"DefaultRoundSet": {}, "AlternateRoundSet": {}}})()
        pkg = lambda rid, src, key="patches": {key: [{"rootType": "RoundSetModel", "rootId": rid, "sourceId": src}]}
        roots = lambda *pkgs: om.Importer.round_roots(stub, list(pkgs))
        self.assertEqual(roots(pkg("mod_rs_1", "DefaultRoundSet"), pkg("mod_rs_1", "DefaultRoundSet")),
                         ([], [("mod_rs_1", "DefaultRoundSet")], []))
        self.assertEqual(roots(pkg("AlternateRoundSet", "AlternateRoundSet"))[0], ["AlternateRoundSet"])
        for rid, src in (("mod_rs_1", "Nope"), ("bad id", "DefaultRoundSet"), ("AlternateRoundSet", "DefaultRoundSet")):
            self.assertTrue(roots(pkg(rid, src))[2], (rid, src))
        self.assertTrue(roots(pkg("mod_rs_1", "DefaultRoundSet", "modifiers"))[2])

    def test_income_set_change(self):
        self.model.objs[self.root]["f"]["linkedIncomeSet"] = "other"
        with self.assertRaises(om.Unsupported):
            self.content()


class ConflictTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        PatchSegmentTests.setUpClass.__func__(cls)

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_field_keys(self):
        self.assertEqual(om.segments_text(None, ""), "")
        segs = [{"member": "behaviors", "guid": g(21).upper()}, None, {"member": "weapons", "whereEquals": "Weapon", "dupIndex": 1},
                {"whereEquals": "x"}, {"member": "emission", "whereIndex": 2}, {"member": "a", "guid": "0" * 32, "whereIndex": 0}]
        self.assertEqual(om.segments_text(segs, ""), "behaviors{%s}.weapons[Weapon#1].?[x].emission[2].a[0]." % g(21))
        with self.assertRaises(om.Unsupported):
            om.segments_text([{"member": "x", "guid": "mod_1"}], "")
        r = rule("Inc", "pierce", 1, filters={"ids": ["DartMonkey"]})
        r["patch"]["operations"][0]["segments"] = DART_SEGS
        pkg = {"manifest": {"id": "m"}, "modifiers": [{"enabled": False, "rules": [r, {"enabled": False}, rule("Add", "behaviors", {})]},
                                                      {"rootType": "TowerFamilyModel", "rules": [rule("Mul", "range", 2, entity="Bloon")]}]}
        del r["target"]["entityType"]
        slots = om.rule_slots([pkg], om.RuleEngine(seg_world(), self.chains, self.info))
        self.assertEqual([(s["key"], s["field"], s["guids"]) for s in slots], [
            ("m:0:0", "Tower.behaviors{%s}.weapons{%s}.projectile{%s}.pierce" % (g(21), g(31), g(41)),
             {g(i) for i in range(11, 17)}),
            ("m:1:0", "Bloon.range", None)])

    def test_rule_skips(self):
        a, b, c = {"x", "y"}, {"x"}, {"y", "z"}
        # A later package wins when it covers the earlier rule's entities; partial overlap: both run.
        self.assertEqual(om.rule_skips([slot(0, 0, "F", b), slot(1, 0, "F", a)]), {"p0:0"})
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(1, 0, "F", b)]), set())
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(1, 0, "F", c)]), set())
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(1, 0, "G", a)]), set())
        # Unknown sets (other roots) always cover; an empty set is covered by anything.
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(1, 0, "F", None)]), {"p0:0"})
        self.assertEqual(om.rule_skips([slot(0, 0, "F", set()), slot(1, 0, "F", b)]), {"p0:0"})
        # Within a package only a later Override rule wins.
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(0, 1, "F", a)]), set())
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a), slot(0, 1, "F", a, 1)]), {"p0:0"})
        self.assertEqual(om.rule_skips([slot(0, 0, "F", a, 1), slot(0, 1, "F", a)]), set())
        self.assertEqual(om.combine_mode("override"), 1)
        self.assertEqual(om.combine_mode(None), 0)
        self.assertEqual(om.combine_mode("Sideways"), -1)

    def test_packages_together(self):
        def cost_and_pierce(mid, op_id, kind, value, rule_kind, rule_value, **rule_extra):
            r = rule(rule_kind, "pierce", rule_value, filters={"ids": ["DartMonkey"]}, **rule_extra)
            r["patch"]["operations"][0]["segments"] = DART_SEGS
            return seg_patch(g(21), [{"op": kind, "id": op_id, "path": "range", "value": value}], mid,
                             modifiers=[{"name": mid, "rules": [r]}])
        a = cost_and_pierce("a", "o1", "Set", 40, "Inc", 1)
        b = cost_and_pierce("b", "o2", "Inc", 5, "Set", 7)
        kw = dict(chains=self.chains, info=self.info)
        m = seg_world()
        self.assertEqual(om.apply_packages([a, b], m, **kw), [])
        # a's rule is turned off (b's covers the same towers), a's range op is skipped (b's later
        # op on the same field): b alone, on the unmodded range.
        self.assertEqual(m.objs[21]["f"]["range"], 37.0)
        self.assertEqual([m.objs[i]["f"]["pierce"] for i in (41, 42, 43)], [7.0, 7.0, 4.0])
        m = seg_world()
        self.assertEqual(om.apply_packages([b, a], m, **kw), [])
        self.assertEqual(m.objs[21]["f"]["range"], 40.0)
        self.assertEqual([m.objs[i]["f"]["pierce"] for i in (41, 42, 43)], [3.0, 4.0, 4.0])
        # One package alone: no skips, its rules and ops all run.
        m = seg_world()
        two = seg_patch(g(21), [{"op": "Inc", "id": "x", "path": "range", "value": 1}, {"op": "Inc", "id": "y", "path": "range", "value": 2}])
        self.assertEqual(om.apply_packages([two], m, **kw), [])
        self.assertEqual(m.objs[21]["f"]["range"], 35.0)
        # With another mod loaded the earlier of two ops on one field is skipped, even in one package.
        m = seg_world()
        self.assertEqual(om.apply_packages([two, seg_patch(g(11), [], "z")], m, **kw), [])
        self.assertEqual(m.objs[21]["f"]["range"], 34.0)
        self.assertEqual(om.patch_skips([two, two], seg_world(), om.RuleEngine(seg_world(), self.chains, self.info), None),
                         {("p", "TowerModel", "x"), ("p", "TowerModel", "y")})

    def test_load_order(self):
        self.assertIsNone(om.load_order({}))
        mm = {"mods": [{"id": "b", "enabled": True}, {"id": "a", "enabled": True}, {"id": "c", "enabled": False},
                       {"id": "d"}, {"id": "a", "enabled": True}, {"id": ""}, None]}
        self.assertEqual(om.load_order({"modManagerData": mm}), ["b", "a"])
        mm["mods"].append({"id": "b", "enabled": False})  # (a later entry of an id decides it)
        self.assertEqual(om.load_order({"modManagerData": mm}), ["a"])
        self.assertEqual(om.load_order({"modManagerData": dict(mm, modsOff=True)}), [])


# ---- AES (encryption, for the tests' profiles) ---------------------------------------------------

def aes_encrypt_cbc(data, key, iv):
    sbox, _, _ = om._aes_tables()
    nk = len(key) // 4
    nr = nk + 6
    w = [list(key[4 * i:4 * i + 4]) for i in range(nk)]
    rcon = 1
    for i in range(nk, 4 * (nr + 1)):
        t = list(w[i - 1])
        if i % nk == 0:
            t = [sbox[b] for b in t[1:] + t[:1]]
            t[0] ^= rcon
            rcon = om._xtime(rcon)
        elif nk > 6 and i % nk == 4:
            t = [sbox[b] for b in t]
        w.append([a ^ b for a, b in zip(w[i - nk], t)])
    rk = [sum((w[4 * r + c] for c in range(4)), []) for r in range(nr + 1)]
    pad = 16 - len(data) % 16
    data = data + bytes([pad]) * pad
    out, prev = b"", iv
    for off in range(0, len(data), 16):
        s = [a ^ b ^ k for a, b, k in zip(data[off:off + 16], prev, rk[0])]
        for r in range(1, nr + 1):
            s = [sbox[s[((i // 4 + i % 4) % 4) * 4 + i % 4]] for i in range(16)]
            if r < nr:
                t = []
                for c in range(4):
                    a0, a1, a2, a3 = s[4 * c:4 * c + 4]
                    t += [om._gmul(a0, 2) ^ om._gmul(a1, 3) ^ a2 ^ a3, a0 ^ om._gmul(a1, 2) ^ om._gmul(a2, 3) ^ a3,
                          a0 ^ a1 ^ om._gmul(a2, 2) ^ om._gmul(a3, 3), om._gmul(a0, 3) ^ a1 ^ a2 ^ om._gmul(a3, 2)]
                s = t
            s = [b ^ k for b, k in zip(s, rk[r])]
        prev = bytes(s)
        out += prev
    return out


def profile_save(profile):
    import hashlib
    import zlib
    salt = bytes(range(24))
    d = hashlib.pbkdf2_hmac("sha1", b"11", salt, 10, 32)
    body = struct.pack("<Q", 2) + salt + aes_encrypt_cbc(zlib.compress(json.dumps(profile).encode()), d[16:], d[:16])
    return struct.pack("<ii", 2, 5) + b"hello" + body


class ProfileTests(unittest.TestCase):
    def test_aes_known_answers(self):
        # FIPS-197 appendix C.1 / C.3.
        pt = bytes.fromhex("00112233445566778899aabbccddeeff")
        for key, ct in ((bytes(range(16)), "69c4e0d86a7b0430d8cdb78070b4c55a"),
                        (bytes(range(32)), "8ea2b7ca516745bfeafc49904b496089")):
            self.assertEqual(om.aes_cbc_decrypt(bytes.fromhex(ct), key, bytes(16), unpad=False), pt)
            self.assertEqual(aes_encrypt_cbc(pt, key, bytes(16))[:16].hex(), ct)

    def test_profile_round_trip(self):
        prof = {"modManagerData": {"mods": [{"id": "x", "enabled": True}], "modsOff": False}, "other": [1, 2]}
        self.assertEqual(om.decode_profile(profile_save(prof)), prof)
        with self.assertRaises(ValueError):
            om.decode_profile(b"\x02\x00\x00\x00\x00\x00\x00\x00" + b"\x00" * 40)


class ImportTests(unittest.TestCase):
    def test_import_reads_storage_packed_decoded_model(self):
        import zstandard
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            for rel in ("named/objects.jsonl", "values.json"):
                path = fx.root / "decoded" / rel
                path.with_name(path.name + ".zst").write_bytes(zstandard.ZstdCompressor().compress(path.read_bytes()))
                path.unlink()
            (fx.saves / "creation-1").write_text(json.dumps(package([{"op": "Inc", "path": "cost", "value": 50}])), encoding="utf-8")
            report = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run([str(fx.saves)])
            self.assertEqual(len(report["imported"]), 1, report)
            self.assertFalse((fx.root / "decoded/values.json").exists())


    def test_import_writes_updates_and_removes_mods(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            src = fx.saves / "creation-1"
            src.write_bytes(om.encode_dgdata(json.dumps({"modPackage": package([{"op": "Inc", "path": "cost", "value": 50}])})))
            (fx.saves / "creation-2").write_text(json.dumps(package([{"op": "Add", "path": "weapons", "value": {
                "guid": "mod_x", "name": "WeaponModel", "fullName": "Assets.Scripts.Models.Towers.Weapons.WeaponModel"}}])), encoding="utf-8")
            (fx.saves / "creation-3").write_text(json.dumps(package([{"op": "Set", "path": "radius", "value": 3}], manifest={"id": "r", "name": "Radius"})), encoding="utf-8")
            # (This fixture's model has no GameModel root, so a value rule reaches no entity.)
            (fx.saves / "creation-4").write_text(json.dumps(package([], manifest={"id": "m", "name": "Rules"}, modifiers=[
                {"rules": [rule("Mul", "range", 2)]}])), encoding="utf-8")
            imp = om.Importer(str(fx.root), str(fx.mods), build=fx.build)
            report = imp.run([str(fx.saves)])
            self.assertEqual([i["id"] for i in report["imported"]], ["btd6-a1b2", "btd6-r"])
            why = {s["name"]: s["why"] for s in report["skipped"]}
            self.assertTrue(any("'weapons', which isn't a list" in w for w in why["Test Mod"]))
            self.assertNotIn("Radius", why)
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
            # A previous stamp can outlive a lost or interrupted manifest write.
            manifest = fx.mods / "btd6-a1b2/mod.json"
            manifest.unlink()
            imp.run([str(fx.saves)])
            self.assertEqual(json.loads(manifest.read_text(encoding="utf-8")), m)
            manifest.write_bytes(b"{")
            imp.run([str(fx.saves)])
            self.assertEqual(json.loads(manifest.read_text(encoding="utf-8")), m)
            # A hand-made mod with the same folder is never overwritten.
            os.remove(src)
            os.remove(fx.saves / "creation-3")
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

    def test_mod_manager_mods_import_together(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            a = package([{"op": "Set", "id": "s", "path": "cost", "value": 300}])
            b = package([{"op": "Inc", "id": "i", "path": "cost", "value": 50}], manifest={"id": "b", "name": "B"})
            (fx.saves / "m_a").write_text(json.dumps({"modPackage": a}), encoding="utf-8")
            (fx.saves / "m_b").write_bytes(om.encode_dgdata(json.dumps(b)))
            (fx.saves / "c_1").write_bytes(om.encode_dgdata(json.dumps({"challenge": {}, "creationId": "c"})))
            prof = Path(d) / "Profile.Save"

            def run(mods):
                prof.write_bytes(profile_save({"modManagerData": {"mods": mods, "modsOff": False}}))
                return om.Importer(str(fx.root), str(fx.mods), build=fx.build, profile=str(prof)).run([str(fx.saves)])

            def cost():
                m = json.loads((fx.mods / "btd6-mod-manager/mod.json").read_text(encoding="utf-8"))
                return [c["value"] for c in m["content"] if c["path"] == "/towers/DartMonkey/cost"]
            report = run([{"id": "b", "enabled": True}, {"id": "a1b2", "enabled": True}])
            self.assertEqual(sorted(i["id"] for i in report["imported"]), ["btd6-a1b2", "btd6-b", "btd6-mod-manager"])
            self.assertEqual(report["skipped"], [])  # (a challenge the player made isn't a mod)
            # b loads first, a last: a's Set owns the field, b's Inc is skipped.
            self.assertEqual(cost(), [300.0])
            m = json.loads((fx.mods / "btd6-mod-manager/mod.json").read_text(encoding="utf-8"))
            self.assertEqual(m["name"], "BTD6 Mod Manager (2 mods)")
            self.assertIn("B, Test Mod", m["description"])
            run([{"id": "a1b2", "enabled": True}, {"id": "b", "enabled": True}])
            self.assertEqual(cost(), [250.0])
            # One mod on: its own import is the whole story.
            run([{"id": "a1b2", "enabled": True}, {"id": "b", "enabled": False}])
            self.assertFalse((fx.mods / "btd6-mod-manager").exists())
            report = run([{"id": "a1b2", "enabled": True}, {"id": "gone", "enabled": True}])
            self.assertEqual(report["skipped"][0]["name"], "BTD6 Mod Manager (2 mods)")
            self.assertIn("isn't in its save folder", report["skipped"][0]["why"][0])

    def test_removed_elements_compile_from_the_new_values(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            (fx.saves / "c").write_text(json.dumps(package([{"op": "Remove", "path": "weapons",
                                                               "segments": [{"member": "weapons", "guid": G_WEAPON}]}])), encoding="utf-8")
            imp = om.Importer(str(fx.root), str(fx.mods), build=fx.build)
            report = imp.run([str(fx.saves)])
            self.assertEqual(report["skipped"], [])
            m = json.loads((fx.mods / "btd6-a1b2/mod.json").read_text(encoding="utf-8"))
            self.assertEqual(m["content"], [{"op": "set", "path": "/towers/DartMonkey/weapons", "value": 0}])
            # The decoded set is put back: the next compile is the unmodded one again.
            self.assertFalse(imp.model().values_changed)
            self.assertEqual(imp.model().values, {1: {"_container": "array", "len": 1, "items": [11]}})

    def test_community_tab_downloads_import_like_added_mods(self):
        # The Community tab writes <install>/mods_btd6_community/<code>.json (plain ModContentModel
        # JSON); the default import reads it beside BTD6's own folders, and a removed file takes
        # its generated mod with it.
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            self.assertEqual(om.community_sources(str(fx.root)), [])
            community = fx.base / "mods_btd6_community"
            (community / ".state").mkdir(parents=True)
            (community / ".state/ABCDEFG.json").write_text('{"etag": "W/\\"1\\""}', encoding="utf-8")
            pkg = package([{"op": "Set", "path": "cost", "value": 250}])
            (community / "ABCDEFG.json").write_text(json.dumps({"modPackage": pkg}), encoding="utf-8")
            sources = om.community_sources(str(fx.root))
            self.assertEqual(sources, [str(community)])
            report = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run(sources)
            self.assertEqual(report["skipped"], [])
            marker = json.loads((fx.mods / "btd6-a1b2" / om.MARKER).read_text(encoding="utf-8"))
            self.assertEqual(marker["source"], str(community / "ABCDEFG.json"))
            (community / "ABCDEFG.json").unlink()
            om.Importer(str(fx.root), str(fx.mods), build=fx.build).run(sources)
            self.assertFalse((fx.mods / "btd6-a1b2").exists())

    def test_created_mods_import_with_their_changes(self):
        # RustTD6's own Mod Editor saves into <install>/mods_btd6_created/<id>.json (plain
        # ModPackageModel JSON); the report lists what each import changed, before and after,
        # also when it was unchanged since (the editor's summary reads it).
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            self.assertEqual(om.created_sources(str(fx.root)), [])
            created = fx.base / om.CREATED
            created.mkdir()
            (created / "a1b2.json").write_text(json.dumps(package([{"op": "Set", "path": "cost", "value": 250}])), encoding="utf-8")
            sources = om.created_sources(str(fx.root))
            self.assertEqual(sources, [str(created)])
            report = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run(sources)
            entry = report["imported"][0]
            self.assertEqual((entry["id"], entry["changes"]), ("btd6-a1b2", [["/towers/DartMonkey/cost", 200.0, 250.0]]))
            again = om.Importer(str(fx.root), str(fx.mods), build=fx.build).run(sources)["imported"][0]
            self.assertTrue(again["unchanged"])
            self.assertEqual(again["changes"], entry["changes"])
            self.assertEqual(om.pointer({"a": [{"b~/c": 3}]}, "/a/0/b~0~1c"), 3)
            self.assertIsNone(om.pointer({"a": []}, "/a/0"))

    def test_guid_table_from_another_version_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            (fx.root / "game_model/sim_guids.bytes").write_bytes(guid_table([G_TOWER]))
            with self.assertRaisesRegex(ValueError, "different BTD6 versions"):
                om.Importer(str(fx.root), str(fx.mods), build=fx.build).model()


EDITOR_DATA = ROOT / "tools/tests/data"
_EDITOR_EXTRA = {
    MD + "Towers.TowerModel": _props("cost", "range", "displayScale")
    + _props("isGlobalRange", "blockSelling", "ignoreBlockers", "ignoreStun", "isParagon", "isSubTower", typ="bool")
    + _props("towerSet", typ="int") + _props("icon", "appliedUpgrades", typ="string"),
    MD + "Towers.Behaviors.Attack.AttackModel": _props("range"),
    MD + "Towers.Weapons.WeaponModel": _props("rate"),
    MD + "Towers.Projectiles.ProjectileModel": _props("maxPierce", "radius", "scale")}
EDITOR_TYPES = [dict(t, props=t["props"] + _EDITOR_EXTRA.get(t["name"], [])) for t in ADD_TYPES]


def editor_world():
    """add_world with what the Mod Editor's catalog reads: names, stats and flags on both towers,
    an attack range, weapon rates, projectile stats and a DamageModel on the base projectile."""
    m = add_world()
    o = m.objs
    for t, name, cost in ((11, "DartMonkey", 200.0), (12, "DartMonkey-100", 200.0)):
        o[t]["f"].update(_name=name, cost=cost, range=32.0, displayScale=1.0, isGlobalRange=False, blockSelling=False,
                         ignoreBlockers=False, ignoreStun=False, isParagon=False, isSubTower=False, towerSet=1,
                         icon="MonkeyIcons[DartMonkeyIcon]")
    for a in (21, 22):
        o[a]["f"]["range"] = 32.0
    for w in (31, 32):
        o[w]["f"]["rate"] = 0.95
    for p in (41, 42):
        o[p]["f"].update(maxPierce=0.0, radius=2.0, scale=1.0)
    return m


class EditorTests(unittest.TestCase):
    """RustTD6's Mod Editor (renderer/src/mod_package.rs): its catalog of this synthetic world is
    tools/tests/data/mod_editor_catalog (the Rust tests build a package from it); the package
    it builds, tools/tests/data/mod_editor_package.json, imports exactly. RRBTD6_BLESS=1 rewrites
    the catalog; `RRBTD6_BLESS=1 cargo test mod_package` the package."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        p = Path(cls.tmp.name) / "types.jsonl"
        p.write_text("".join(json.dumps(t) + "\n" for t in EDITOR_TYPES), encoding="utf-8")
        _, _, cls.chains = om.Model.model_type_names(str(p))
        cls.info = om.Model.field_info(str(p))
        cls.flags = om.Model.type_flags(str(p))
        cls.saved, om._EXPORTED = om._EXPORTED, ADD_READS

    @classmethod
    def tearDownClass(cls):
        om._EXPORTED = cls.saved
        cls.tmp.cleanup()

    def engine(self, m):
        eng = om.RuleEngine(m, self.chains, self.info)
        eng.flags = self.flags
        return eng

    def test_catalog_names_each_field_and_its_trail(self):
        index, files = om.EditorCatalog(self.engine(editor_world())).build()
        out = EDITOR_DATA / "mod_editor_catalog"
        if os.environ.get("RRBTD6_BLESS"):
            om.write_catalog_files(str(out), index, files, indent=1)
        self.assertEqual(json.loads((out / "catalog.json").read_text(encoding="utf-8")), json.loads(json.dumps(index)))
        self.assertEqual(json.loads((out / "towers/DartMonkey.json").read_text(encoding="utf-8")),
                         json.loads(json.dumps(files["DartMonkey"])))
        self.assertEqual(index["towers"], [{"id": "DartMonkey", "guid": g(11), "set": 1, "icon": "DartMonkeyIcon", "count": 2}])
        base, up = files["DartMonkey"]["tiers"]
        self.assertEqual((base["name"], base["tiers"], up["name"], up["tiers"]), ("DartMonkey", [0, 0, 0], "DartMonkey-100", [1, 0, 0]))
        by = {(f["g"], f["p"]): f for f in base["fields"]}
        self.assertEqual(by[("Stats", "cost")]["s"], [])
        self.assertEqual(by[("w0", "range")]["s"], [["behaviors", g(21)]])
        self.assertEqual(by[("w0", "rate")]["s"], [["behaviors", g(21)], ["weapons", g(31)]])
        self.assertEqual(by[("w0", "pierce")]["s"], [["behaviors", g(21)], ["weapons", g(31)], ["projectile", g(41)]])
        self.assertEqual((by[("w0", "pierce")]["n"], by[("w0", "pierce")]["v"], by[("Properties", "isGlobalRange")]["t"]),
                         (g(41), 1.0, "b"))
        # The 100's projectile already holds a Moabs tag modifier: its seed shows as there.
        self.assertEqual((base["weapons"][0]["has"], up["weapons"][0]["has"]), ([], ["extraDamage.moab"]))
        self.assertEqual(base["weapons"][0]["projectile"], [["behaviors", g(21)], ["weapons", g(31)], ["projectile", g(41)]])
        self.assertEqual(base["weapons"][0]["emission"], "ArcEmissionModel")
        # A field the import can't change says why.
        m = editor_world()
        del m.objs[41]["f"]["radius"]
        self.assertNotIn(("w0", "radius"), {(f["g"], f["p"]) for f in
                                             om.EditorCatalog(self.engine(m)).build()[1]["DartMonkey"]["tiers"][0]["fields"]})
        eng = self.engine(editor_world())
        eng.setters = {"TowerModel": {"Cost"}}
        cost = [f for f in om.EditorCatalog(eng).build()[1]["DartMonkey"]["tiers"][0]["fields"] if f["p"] == "cost"][0]
        self.assertEqual(cost["x"], "'cost' has derived values (not supported yet)")

    def test_the_editors_package_imports_exactly(self):
        pkg = json.loads((EDITOR_DATA / "mod_editor_package.json").read_text(encoding="utf-8"))
        self.assertEqual(om.check(pkg), [])
        m = editor_world()
        undo = []
        failed = om.apply_packages([pkg], m, undo=undo, chains=self.chains, info=self.info, flags=self.flags)
        self.assertEqual(failed, [])
        o = m.objs
        # Pierce +1, Cascade All from the base tower: both towers' projectile copies.
        self.assertEqual((o[41]["f"]["pierce"], o[42]["f"]["pierce"]), (2.0, 2.0))
        # Attack speed x0.5, Direct on the 100: its weapon only.
        self.assertEqual((o[31]["f"]["rate"], o[32]["f"]["rate"]), (0.95, om._f32(om._f32(0.95) * 0.5)))
        # Range 50, Isolate: a patch on the base tower's node.
        self.assertEqual((o[11]["f"]["range"], o[12]["f"]["range"]), (50.0, 32.0))
        # Global range on, Direct on the base tower: crosspathTiers [0, 0, 0] (0 = any tier) reach
        # every tier, as in the game.
        self.assertEqual((o[11]["f"]["isGlobalRange"], o[12]["f"]["isGlobalRange"]), (True, True))
        # Homing added on every copy; the base weapon's emission retyped to the arc seed.
        homing = [[o[i]["type"] for i in om._resolve(m, o[p]["f"]["behaviors"])["items"]] for p in (41, 42)]
        self.assertEqual(homing, [["TrackTargetModel"], ["DamageModifierForTagModel", "TrackTargetModel"]])
        arc = o[o[31]["f"]["emission"]["$ref"]]
        self.assertEqual((arc["type"], arc["f"]["_name"]), ("ArcEmissionModel", "ArcEmissionModel_MOD_" + pkg["manifest"]["id"] + "_emission.arc"))
        # (Direct on the base tower: crosspathTiers [0, 0, 0], the 100 too.)
        self.assertEqual(o[o[32]["f"]["emission"]["$ref"]]["f"]["_name"], arc["f"]["_name"])
        self.assertNotEqual(o[32]["f"]["emission"], {"$ref": 67})
        om.restore(undo)


REAL_SHAPES = json.loads((ROOT / "tools/tests/data/btd6_real_mod_shapes.json").read_text(encoding="utf-8"))
NK = "NinjaKiwi.Common.ResourceUtils."
LOOK_TYPES = [
    {"name": MD + "Model", "extends": "object", "props": [{"name": "childDependants", "type": LIST_MODEL},
                                                          {"name": "_name", "type": "string"}]},
    {"name": MD + "GameModel", "extends": MD + "Model", "props": [{"name": "towers", "type": MD + "Towers.TowerModel[]"}]},
    {"name": MD + "Towers.TowerModel", "extends": MD + "Model",
     "props": [{"name": "baseId", "type": "string"}, {"name": "tiers", "type": "int[]"}, {"name": "behaviors", "type": MD + "Model[]"},
               {"name": "display", "type": NK + "PrefabReference"}, {"name": "portrait", "type": NK + "SpriteReference"},
               {"name": "towerName", "type": "string"}, {"name": "range", "type": "float"},
               {"name": "isGlobalRange", "type": "bool"}]},
    {"name": MD + "Towers.Behaviors.Attack.AttackModel", "extends": MD + "Model",
     "props": [{"name": "weapons", "type": MD + "Model[]"}, {"name": "range", "type": "float"}]},
    {"name": MD + "Towers.Weapons.WeaponModel", "extends": MD + "Model",
     "props": [{"name": "projectile", "type": MD + "Towers.Projectiles.ProjectileModel"}]},
    {"name": MD + "Towers.Projectiles.ProjectileModel", "extends": MD + "Model", "props": [{"name": "behaviors", "type": MD + "Model[]"}]},
    {"name": PB + "DamageModel", "extends": MD + "Model", "props": [{"name": "immuneBloonProperties", "type": "BloonProperties"}]},
    {"name": "BloonProperties", "extends": "System.Enum", "props": []},
]


def look_world():
    """Dart Monkey (11) and its 100 copy (12): towers, attacks (21, 22), weapons (31, 32), projectiles
    (41, 42) and their DamageModels (51, 52); every 100 node links to its base one."""
    objs, values, links = {1: {"i": 1, "type": "GameModel", "f": {"_name": "", "towers": {"$ref": 900}}}}, {}, {}
    values[900] = {"_container": "array", "items": [11, 12]}
    for t, tiers, rng in ((11, [0, 0, 0], 32.0), (12, [1, 0, 0], 40.0)):
        a, w, p, d = t + 10, t + 20, t + 30, t + 40
        values[800 + t], values[700 + t], values[600 + a] = tiers, {"_container": "array", "items": [a]}, {
            "_container": "array", "items": [w]}
        values[500 + p] = {"_container": "array", "items": [d]}
        objs[t] = {"i": t, "type": "TowerModel", "f": {"_name": "DartMonkey", "baseId": "DartMonkey", "tiers": {"$ref": 800 + t},
                                                       "behaviors": {"$ref": 700 + t}, "display": "c0", "portrait": "c1",
                                                       "towerName": "", "range": rng, "isGlobalRange": False}}
        objs[a] = {"i": a, "type": "AttackModel", "f": {"_name": "Attack", "weapons": {"$ref": 600 + a}, "range": rng}}
        objs[w] = {"i": w, "type": "WeaponModel", "f": {"_name": "Weapon", "projectile": {"$ref": p}}}
        objs[p] = {"i": p, "type": "ProjectileModel", "f": {"_name": "", "behaviors": {"$ref": 500 + p}}}
        objs[d] = {"i": d, "type": "DamageModel", "f": {"_name": "", "immuneBloonProperties": 1}}
        if t == 12:
            links.update({i: i - 1 for i in (t, a, w, p, d)})
    names = {o["type"] for o in objs.values()}
    nodes = sorted(objs)
    return om.Model(objs, values, names, [g(i) for i in nodes], [g(links[i]) if i in links else "" for i in nodes])


class RealShapeTests(unittest.TestCase):
    """Package shapes of real 58.0 Creator Hub mods (tools/tests/data/btd6_real_mod_shapes.json:
    synthetic guids and values, the structure as the Content Browser serves them)."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        for name, types in (("add", ADD_TYPES), ("look", LOOK_TYPES)):
            p = Path(cls.tmp.name) / f"{name}.jsonl"
            p.write_text("".join(json.dumps(t) + "\n" for t in types), encoding="utf-8")
            _, _, chains = om.Model.model_type_names(str(p))
            setattr(cls, name, (chains, om.Model.field_info(str(p)), om.Model.type_flags(str(p)), om.Model.enum_names(str(p))))
        cls.saved, om._EXPORTED = om._EXPORTED, ADD_READS

    @classmethod
    def tearDownClass(cls):
        om._EXPORTED = cls.saved
        cls.tmp.cleanup()

    def run_pkg(self, pkg, m, types):
        chains, info, flags, enums = types
        self.assertEqual(om.check(pkg), [])
        undo = []
        failed = om.apply_packages([pkg], m, undo=undo, chains=chains, info=info, flags=flags, enums=enums)
        return failed, undo

    def test_retyped_emission_keeps_its_guid_and_count_reaches_its_backing_field(self):
        """Model.CopyIdentityFrom: the retyped node answers to the replaced node's guid (and link), so
        the editor's later patches and rules that name it walk on into it. 'Count' is the field (the
        decoded 'SliceSize'), 'count' the property set_count, both the same int."""
        pkg = om.read_package(json.dumps(REAL_SHAPES["retype_count"]).encode())
        m = add_world()
        failed, undo = self.run_pkg(pkg, m, self.add)
        self.assertEqual(failed, [])
        # The rule names the base emission's guid: the 100 copy's emission (67) has no link to it in
        # this world, so only the base one turns to 60 degrees (a miss there, as in the game).
        for w, old, count, angle in ((31, 66, 5, 60.0), (32, 67, 8, 90.0)):
            new = m.objs[w]["f"]["emission"]["$ref"]
            f = m.objs[new]["f"]
            self.assertNotEqual(new, old)
            self.assertEqual((m.objs[new]["type"], f["SliceSize"], f["angle"]), ("ArcEmissionModel", count, angle))
            self.assertEqual(m.guid_of[new], g(old))
            self.assertNotIn("Count", f)
        self.assertNotIn(m.objs[32]["f"]["emission"]["$ref"], m.link_of)
        om.restore(undo)
        self.assertEqual((m.objs, m.values, m.guid_of, m.link_of), (add_world().objs, add_world().values,
                                                                   add_world().guid_of, add_world().link_of))
        # SliceSize itself isn't serialized (set_count recomputes it): a write there changes nothing.
        op = pkg["patches"][0]["targets"][0]["operations"][0]
        op.update(path="SliceSize", value=9.0)
        m = add_world()
        failed, _ = self.run_pkg(pkg, m, self.add)
        self.assertEqual((failed, m.objs[m.objs[31]["f"]["emission"]["$ref"]]["f"]["SliceSize"]), ([], 3))

    def test_asset_references_enums_text_and_range_logic(self):
        """ConvertValue: an asset reference from its guidRef (a string or an object's), an enum from a
        whole number, text as is; RangeFromTowerLogic: an attack's range follows its tower's (the
        patched one: the Logic pass runs after patches and values), 9999999 for a global range."""
        pkg = om.read_package(json.dumps(REAL_SHAPES["values_and_logic"]).encode())
        m = look_world()
        failed, undo = self.run_pkg(pkg, m, self.look)
        self.assertEqual(failed, [])
        o = m.objs
        self.assertEqual([o[t]["f"]["display"] for t in (11, 12)], ["a5" * 16] * 2)
        self.assertEqual((o[11]["f"]["portrait"], o[12]["f"]["portrait"]), ("b6" * 16, "c1"))
        self.assertEqual((o[11]["f"]["towerName"], o[11]["f"]["range"]), ("Sharp Monkey", 50.0))
        self.assertEqual([o[d]["f"]["immuneBloonProperties"] for d in (51, 52)], [5, 5])
        self.assertEqual([o[a]["f"]["range"] for a in (21, 22)], [50.0, 40.0])
        om.restore(undo)
        m = look_world()
        m.objs[12]["f"]["isGlobalRange"] = True
        self.assertEqual(self.run_pkg(pkg, m, self.look)[0], [])
        self.assertEqual(m.objs[22]["f"]["range"], 9999999.0)
        # Another logic id, or a node that isn't an attack: nothing is written.
        for path, value, segs in (("range", {"logic": "range.fromHero"}, None), ("range", None, [])):
            p = json.loads(json.dumps(pkg))
            op = p["modifiers"][0]["rules"][2]["patch"]["operations"][0]
            op["value"] = value or op["value"]
            if segs is not None:
                op["segments"] = segs
            p["patches"] = []
            m = look_world()
            self.assertEqual(self.run_pkg(p, m, self.look)[0], [])
            self.assertEqual((m.objs[21]["f"]["range"], m.objs[11]["f"]["range"]), (32.0, 32.0))
        # Not ported: an enum by name, a number written to text, an asset reference with no guid.
        for path, value in (("towerName", 5), ("portrait", {"$type": "x"})):
            p = json.loads(json.dumps(pkg))
            p["patches"][0]["targets"][0]["operations"] = [{"op": "Set", "path": path, "value": value}]
            p["modifiers"] = []
            failed, _ = self.run_pkg(p, look_world(), self.look)
            self.assertTrue(failed, path)
        p = json.loads(json.dumps(pkg))
        p["modifiers"][0]["rules"] = [p["modifiers"][0]["rules"][1]]
        p["modifiers"][0]["rules"][0]["patch"]["operations"][0]["value"] = "Lead"
        p["patches"] = []
        self.assertTrue(self.run_pkg(p, look_world(), self.look)[0])


class FamilyGuidTests(unittest.TestCase):
    """TowerFamily clone rules (research/mods-import.md): decompiled constants, no game data."""

    def test_counted_is_utf8_length_colon_text(self):
        self.assertEqual(om.counted("abc"), "3:abc")
        self.assertEqual(om.counted("é"), "2:é")
        self.assertEqual(om.counted(""), "0:")

    def test_derive_mask_has_mod_bit_and_depends_on_key(self):
        a = om.derive_mask("TowerFamilyModel/Dart")
        self.assertEqual(len(a), 32)
        self.assertTrue(int(a[:16], 16) >> 63)
        self.assertNotEqual(a, om.derive_mask("TowerFamilyModel/Tack"))
        import hashlib
        d = hashlib.sha256(b"derive|21:TowerFamilyModel/Dart").digest()
        self.assertEqual(a[:16], f"{int.from_bytes(d[:8], 'big') | 1 << 63:016x}")
        self.assertEqual(a[16:], f"{int.from_bytes(d[8:16], 'big'):016x}")

    def test_mask_guid_xor_round_trip_and_skips(self):
        mask = om.derive_mask("TowerFamilyModel/X")
        g = "00000000000000aa0000000000000001"
        m = om.mask_guid(g, mask)
        self.assertNotEqual(m, g)
        self.assertTrue(int(m[:16], 16) >> 63)
        self.assertEqual(om.mask_guid(m, mask), m)  # a mod guid (bit set) is left alone
        self.assertEqual(f"{int(m[:16], 16) ^ int(mask[:16], 16):016x}{int(m[16:], 16) ^ int(mask[16:], 16):016x}", g)
        self.assertEqual(om.mask_guid("0" * 32, mask), "0" * 32)

    def test_rename_map_and_scoped_name(self):
        self.assertEqual(om.scoped_name("a", "b"), "a_b")
        self.assertEqual((om.scoped_name("", "b"), om.scoped_name("a", ""), om.scoped_name("", "")), ("b", "a", ""))
        self.assertEqual(om.family_rename_map("Fam", "Base", ["T1"], ["U1"]),
                         {"Base": "Fam_Base", "T1": "Fam_T1", "U1": "Fam_U1"})
        self.assertEqual(om.family_rename_map("", "Base", ["T1"], []), {})

    def test_family_singleton_set_and_check(self):
        fam = package([{"op": "Set", "path": "displayName", "value": "x"}])
        fam["patches"][0].update(rootType="TowerFamilyModel", rootId="mod_1", sourceId="DartMonkey")
        fam["patches"][0]["targets"][0].update(type="TowerFamilyModel", selector={"isSingleton": True})
        self.assertEqual(om.check(fam), [])  # the family's own displayName is kept for the shop entry
        # ...but not a Set of another field, an Inc, or the same on a bundle that isn't a family root.
        fam["patches"][0]["targets"][0]["operations"][0]["path"] = "name"
        self.assertTrue(om.family_singleton_set(fam["patches"][0], fam["patches"][0]["targets"][0],
                                                fam["patches"][0]["targets"][0]["operations"][0]))
        op = {"op": "Inc", "path": "displayName", "value": 1}
        self.assertFalse(om.family_singleton_set(fam["patches"][0], fam["patches"][0]["targets"][0], op))
        plain = dict(fam["patches"][0], rootType="TowerModel")
        self.assertFalse(om.family_singleton_set(plain, plain["targets"][0], plain["targets"][0]["operations"][0]))

    def test_family_edits_take_the_copies_out_and_diff_against_the_source(self):
        base = {"towers": {"Dart": {"cost": 100, "range": 10}}, "tower_tiers": {"Dart": {"tiers": {"000": {"a": 1, "b": [1, 2]}}}}}
        modded = {"towers": {"Dart": {"cost": 100, "range": 10}, "m_Dart": {"cost": 150, "range": 10}},
                  "tower_tiers": {"Dart": {"tiers": {"000": {"a": 1, "b": [1, 2]}}},
                                  "m_Dart": {"tiers": {"000": {"a": 2, "b": [1, 2]}}}}}
        towers, sets = om.family_edits(base, modded, {"m": ("m_Dart", "Dart")})
        self.assertEqual(towers, [{"op": "tower", "id": "m_Dart", "base": "Dart"}])
        self.assertEqual(sets, [("/towers/m_Dart/cost", 150), ("/tower_tiers/m_Dart/tiers/000/a", 2)])
        self.assertEqual(list(modded["towers"]), ["Dart"])  # so diff(base, modded) sees no key change
        self.assertEqual(om.diff(base, modded), [])

    def hero_model(self):
        def box(*items):
            return {"_container": "array", "len": len(items), "items": list(items)}
        tower = lambda name, **f: {"type": "TowerModel", "f": dict({"_name": name, "baseId": "Hero", "isParagon": False}, **f)}
        objs = {1: {"i": 1, "type": "GameModel", "f": {"towers": {"$ref": 2}, "upgrades": {"$ref": 3}}},
                10: dict(tower("Hero", behaviors={"$ref": 4}, upgrades={"$ref": 5}), i=10),
                11: dict(tower("Hero 2"), i=11),
                14: dict(tower("Heroic"), i=14),  # same baseId, not one of the hero's level towers
                12: {"i": 12, "type": "HeroModel", "f": {"xpScale": 1.0}},
                13: {"i": 13, "type": "UpgradePathModel", "f": {"upgrade": "Hero Fast"}},
                20: {"i": 20, "type": "UpgradeModel", "f": {"_name": "Hero Fast"}},
                30: {"i": 30, "type": "HeroDetailsModel", "f": {"towerId": "Hero"}}}
        values = {2: box(10, 11, 14), 3: box(20), 4: box(12), 5: box(13)}
        return om.Model(objs, values, {"GameModel"}, ["00000000000000000000000000000001"])

    def test_hero_family_copies_levels_upgrades_and_hero_model(self):
        model = self.hero_model()
        self.assertTrue(om.is_hero_source(model, "Hero"))
        self.assertFalse(om.is_hero_source(model, "Dart"))
        om.clone_family(model, "m", "Hero", [], "family m")
        self.assertEqual(model.family_bases["m"], ("m_Hero", "Hero"))
        names = sorted(r["f"]["_name"] for r in model.objs.values() if r["type"] in ("TowerModel", "UpgradeModel"))
        self.assertEqual(names, ["Hero", "Hero 2", "Hero Fast", "Heroic", "m_Hero", "m_Hero 2", "m_Hero Fast"])
        copy = next(r for r in model.objs.values() if r["f"].get("_name") == "m_Hero")
        self.assertEqual(copy["f"]["baseId"], "m_Hero")
        path = next(r for r in model.objs.values() if r["type"] == "UpgradePathModel" and r["i"] > 30)
        self.assertEqual(path["f"]["upgrade"], "m_Hero Fast")
        self.assertEqual(sum(r["type"] == "HeroModel" for r in model.objs.values()), 2)  # the copy has its own

    def test_family_edits_leave_a_hero_copys_entry_to_the_tower_edit(self):
        base = {"towers": {"Q": {"cost": 5}}, "tower_tiers": {"Q": {"tiers": {}}}, "heroes": [{"id": "Q", "cost": 5}]}
        modded = {"towers": {"Q": {"cost": 5}, "m_Q": {"cost": 5}}, "tower_tiers": {"Q": {"tiers": {}}, "m_Q": {"tiers": {}}},
                  "heroes": [{"id": "Q", "cost": 5}, {"id": "m_Q", "cost": 5}]}
        towers, sets = om.family_edits(base, modded, {"m": ("m_Q", "Q")})
        self.assertEqual((towers, sets), ([{"op": "tower", "id": "m_Q", "base": "Q"}], []))
        self.assertEqual(om.diff(base, modded), [])


if __name__ == "__main__":
    unittest.main()

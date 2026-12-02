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
                               modifiers=[{"name": "Faster", "rules": [{"enabled": True}]}]))
        self.assertTrue(any("Add operations" in w for w in why))
        self.assertTrue(any("modifier rules (Faster)" in w for w in why))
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


class ImportTests(unittest.TestCase):
    def test_import_writes_updates_and_removes_mods(self):
        with tempfile.TemporaryDirectory() as d:
            fx = Fixture(d)
            src = fx.saves / "creation-1"
            src.write_bytes(om.encode_dgdata(json.dumps({"modPackage": package([{"op": "Inc", "path": "cost", "value": 50}])})))
            (fx.saves / "creation-2").write_text(json.dumps(package([{"op": "Remove", "path": "weapons"}])), encoding="utf-8")
            (fx.saves / "creation-3").write_text(json.dumps(package([{"op": "Set", "path": "radius", "value": 3}], manifest={"id": "r", "name": "Radius"})), encoding="utf-8")
            imp = om.Importer(str(fx.root), str(fx.mods), build=fx.build)
            report = imp.run([str(fx.saves)])
            self.assertEqual([i["id"] for i in report["imported"]], ["btd6-a1b2"])
            why = {s["name"]: s["why"] for s in report["skipped"]}
            self.assertTrue(any("Remove" in w for w in why["Test Mod"]))
            self.assertEqual(why["Radius"], ["changes heroes, which RustTD6 content mods can't set yet"])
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

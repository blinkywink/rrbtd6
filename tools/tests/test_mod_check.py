import contextlib
import importlib.util
import io
import json
from pathlib import Path
import re
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


def module(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "tools" / (name + ".py"))
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


checker = module("mod_check")


def no_repeats(pairs):
    keys = [key for key, _ in pairs]
    repeated = sorted({key for key in keys if keys.count(key) > 1})
    if repeated:
        raise AssertionError(f"key written twice in one object: {repeated}")
    return dict(pairs)


SCHEMA_TEXT = (ROOT / "mods" / "mod.schema.json").read_text(encoding="utf-8")
SCHEMA = json.loads(SCHEMA_TEXT)
GOOD = {"api_version": 1, "id": "my-mod", "name": "My mod", "version": "1.0.0",
        "content": [{"op": "tower", "id": "my-dart", "base": "DartMonkey", "patch": {"cost": 100}}]}


def run(*args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = checker.main([str(arg) for arg in args])
    return code, out.getvalue(), err.getvalue()


class RuleTests(unittest.TestCase):
    def test_shipped_mods_pass(self):
        files = sorted((ROOT / "mods").glob("*/mod.json"))
        self.assertGreaterEqual(len(files), 2)
        for file in files:
            self.assertEqual(checker.problems(json.loads(file.read_text(encoding="utf-8")), SCHEMA), [], file)

    def test_each_kind_of_rule_the_schema_uses(self):
        schema = {"$defs": {"key": {"type": "string", "pattern": "^[0-5]{3}$"}}, "type": "object", "properties": {
            "pair": {"type": "array", "prefixItems": [{"$ref": "#/$defs/key"}, {"type": "integer", "minimum": 0, "maximum": 255}]},
            "tags": {"type": "array", "minItems": 1, "maxItems": 3, "uniqueItems": True, "items": {"enum": ["a", "b", 1]}},
            "states": {"type": "object", "minProperties": 1, "maxProperties": 2, "propertyNames": {"pattern": "^[0-5]{3}$"},
                       "additionalProperties": {"$ref": "#/$defs/key"}},
            "xp": {"type": ["number", "null"], "exclusiveMinimum": 0},
            "limit": {"oneOf": [{"type": "integer"}, {"type": "object", "required": ["$setting"]}]},
            "name": {"type": "string", "minLength": 1, "maxLength": 4},
            "lost": {"$ref": "#/$defs/gone"},
            "upgrade": {"type": "object", "if": {"required": ["create"], "properties": {"create": {"const": True}}},
                        "then": {"required": ["cost"]}}}}
        good = {"pair": ["012", 255], "tags": ["a", 1], "states": {"000": "100"}, "xp": None, "limit": {"$setting": "x"},
                "name": "ab", "upgrade": {"create": False}}
        self.assertEqual(checker.problems(good, schema), [])
        bad = {"pair": ["9", 256], "tags": ["a", "a", True, "c"], "states": {"abc": "100", "000": 7, "111": "111"}, "xp": 0,
               "limit": 1.5, "name": "", "lost": 1, "upgrade": {"create": True}}
        self.assertEqual(checker.problems(bad, schema), [
            'pair[0]: "9" doesn\'t have the allowed form ^[0-5]{3}$',
            "pair[1]: must be 255 or less, not 256",
            "tags: takes at most 3 entries (it has 4)",
            "tags: lists the same entry twice",
            'tags[2]: must be one of "a", "b", 1, not true',
            'tags[3]: must be one of "a", "b", 1, not "c"',
            "states: takes at most 2 keys (it has 3)",
            'states: key "abc" doesn\'t have the allowed form ^[0-5]{3}$',
            "states.000: must be string, not number (7)",
            "xp: must be more than 0, not 0",
            "limit: fits none of the allowed forms: must be integer, not number (1.5); or must be object, not number (1.5)",
            "name: must not be empty",
            "lost: can't be checked: the schema points at #/$defs/gone, which it doesn't define",
            'upgrade: is missing "cost"'])
        self.assertEqual(checker.problems({"tags": [], "states": {}, "limit": 2.0}, schema),
                         ["tags: needs at least 1 entry (it has 0)", "states: needs at least 1 key"])


class MessageTests(unittest.TestCase):
    def problems(self, **changes):
        return checker.problems({**GOOD, **changes}, SCHEMA)

    def test_good_manifest_has_no_problems(self):
        self.assertEqual(self.problems(), [])

    def test_mistakes_say_where_and_what_is_allowed(self):
        missing = checker.problems({"id": "my-mod", "name": "My mod"}, SCHEMA)
        self.assertEqual(missing, ['mod.json: is missing "api_version", "version"'])
        self.assertEqual(self.problems(id="My Mod!"), ['id: "My Mod!" doesn\'t have the allowed form ^[a-z0-9][a-z0-9._-]{0,63}$'])
        unknown = self.problems(**{"$schema": "x"})
        self.assertEqual(len(unknown), 1)
        self.assertIn('mod.json: has a key the game doesn\'t know: "$schema"; allowed here: ', unknown[0])
        self.assertIn("api_version", unknown[0])
        self.assertEqual(self.problems(content={}), ["content: must be array, not object ({})"])

    def test_content_mistakes_name_the_entry_and_only_its_own_op(self):
        typo = self.problems(content=[GOOD["content"][0], {"op": "towr", "id": "x", "base": "DartMonkey"}])
        self.assertEqual(len(typo), 1)
        self.assertTrue(typo[0].startswith('content[1]: has an unknown "op": "towr"; it is one of "'), typo[0])
        self.assertEqual(self.problems(content=[{"op": "tower", "id": "x"}]), ['content[0]: is missing "base"'])
        self.assertEqual(self.problems(content=[{"id": "x"}])[0].split(";")[0], 'content[0]: is missing "op"')
        self.assertEqual(self.problems(content=[{"op": "remove", "path": "/rounds", "index": "0"}]),
                         ['content[0].index: must be integer, not string ("0")'])
        self.assertEqual(self.problems(content=[{"op": "set", "path": "/start/cash", "value": 1, "note": "hi"}]),
                         ['content[0]: has a key the game doesn\'t know: "note"; allowed here: op, path, value'])
        self.assertEqual(self.problems(content=[{"op": "script", "id": "s"}]),
                         ['content[0]: fits none of the allowed forms: is missing "source"; or is missing "module", "digest"'])
        self.assertEqual(self.problems(content=[{"op": "shop", "tower": "DartMonkey", "visible": 1}]),
                         ["content[0].visible: must be boolean, not number (1)"])


class CommandTests(unittest.TestCase):
    def test_folder_file_and_exit_codes(self):
        with tempfile.TemporaryDirectory() as temp:
            mod = Path(temp) / "Mods é 模组" / "my mod"
            mod.mkdir(parents=True)
            (mod / "mod.json").write_bytes(b"\xef\xbb\xbf" + json.dumps(GOOD).encode())  # Notepad's UTF-8 mark
            code, out, err = run(mod)
            self.assertEqual((code, err), (0, ""))
            self.assertEqual(out, f"{mod / 'mod.json'}: OK\n")
            (mod / "mod.json").write_text(json.dumps({**GOOD, "version": 1, "extra": True}), encoding="utf-8")
            code, out, err = run(mod / "mod.json")
            self.assertEqual(code, 1)
            self.assertEqual(out.splitlines()[0], f"{mod / 'mod.json'}: 2 problems")
            self.assertIn('  version: must be string, not number (1)', out.splitlines())

    def test_unreadable_files_get_one_line_each_and_no_traceback(self):
        with tempfile.TemporaryDirectory() as temp:
            broken = Path(temp) / "mod.json"
            broken.write_text('{\n  "id": "x",\n  "name": "y",,\n}', encoding="utf-8")
            code, out, err = run(broken, Path(temp) / "missing")
            self.assertEqual((code, out), (1, ""))
            lines = err.splitlines()
            self.assertEqual(len(lines), 2)
            self.assertTrue(lines[0].startswith(f"mod_check: {broken}, line 3, column "), lines[0])
            self.assertEqual(lines[1], f"mod_check: no such file: {Path(temp) / 'missing'}")
            broken.write_bytes(b"\xff\xfe{\x00}\x00")
            self.assertEqual(run(broken)[2], f"mod_check: {broken} isn't UTF-8 text; save it as UTF-8\n")
            self.assertEqual(run(broken, "--schema", Path(temp) / "none.json")[0], 2)


if __name__ == "__main__":
    unittest.main()

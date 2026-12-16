"""mods/mod.schema.json is what editors check a hand-written mod.json against; keep it loadable and current."""
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
TEXT = (ROOT / "mods" / "mod.schema.json").read_text(encoding="utf-8")


def no_repeats(pairs):
    keys = [key for key, _ in pairs]
    repeated = sorted({key for key in keys if keys.count(key) > 1})
    if repeated:
        raise AssertionError(f"key written twice in one object: {repeated}")
    return dict(pairs)


class SchemaTests(unittest.TestCase):
    def test_no_key_is_written_twice_and_every_reference_resolves(self):
        # A second "$defs" used to replace the first, so the shader hook references pointed at nothing.
        schema = json.loads(TEXT, object_pairs_hook=no_repeats)
        references = set(re.findall(r'"\$ref": "([^"]+)"', TEXT))
        self.assertGreater(len(references), 3)
        for reference in references:
            self.assertRegex(reference, r"^#/\$defs/\w+$")
            self.assertIn(reference.rsplit("/", 1)[1], schema["$defs"])

    def test_website_copy_is_the_same_file(self):
        self.assertEqual((ROOT / "website/public/mods/mod.schema.json").read_text(encoding="utf-8"), TEXT)

    def test_schema_knows_every_content_op_the_game_reads(self):
        source = (ROOT / "renderer/src/mod_content.rs").read_text(encoding="utf-8")
        body = source[source.index("pub enum Edit {"):source.index("pub(crate) fn identifier")]
        game = {re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower() for name in re.findall(r"^    ([A-Z]\w*)\s*[{(]", body, re.M)}
        schema = {branch["properties"]["op"]["const"] for branch in json.loads(TEXT)["properties"]["content"]["items"]["oneOf"]}
        self.assertGreater(len(game), 15)
        self.assertEqual(game, schema)


if __name__ == "__main__":
    unittest.main()

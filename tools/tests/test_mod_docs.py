"""Every manifest field and content operation the game reads is in the schema and described in mods/README.md."""
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = json.loads((ROOT / "mods" / "mod.schema.json").read_text(encoding="utf-8"))
README = (ROOT / "mods" / "README.md").read_text(encoding="utf-8")


def manifest_fields():
    source = (ROOT / "renderer/src/modding.rs").read_text(encoding="utf-8")
    body = source[source.index("pub struct Manifest"):]
    body = body[:body.index("\n}\n")]
    fields = set()
    for line in body.splitlines():
        if "#[serde(skip)]" in line:
            continue
        found = re.search(r'rename\s*=\s*"(\w+)"', line) or re.search(r"pub (\w+)\s*:", line)
        if found:
            fields.add(found.group(1))
    return fields


def content_ops():
    return {branch["properties"]["op"]["const"] for branch in SCHEMA["properties"]["content"]["items"]["oneOf"]}


class ModDocsTests(unittest.TestCase):
    def test_schema_has_every_manifest_field(self):
        fields = manifest_fields()
        self.assertGreater(len(fields), 15)
        self.assertEqual(fields, set(SCHEMA["properties"]))

    def test_readme_describes_every_manifest_field(self):
        missing = [f for f in sorted(SCHEMA["properties"]) if not re.search(rf'[`"]{f}[`"]', README)]
        self.assertEqual(missing, [])

    def test_readme_describes_every_content_op(self):
        listed = set(re.findall(r"^- `(\w+)`(?: / `(\w+)`)?:", README, re.M))
        listed = {op for pair in listed for op in pair if op}
        self.assertEqual(sorted(content_ops() - listed), [])

    def test_examples_are_named_in_the_readme(self):
        for folder in sorted((ROOT / "mods/examples").iterdir()):
            if (folder / "mod.json").is_file():
                self.assertIn(f"mods/examples/{folder.name}", README)


if __name__ == "__main__":
    unittest.main()

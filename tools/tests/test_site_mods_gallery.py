"""The site's Mods gallery (website/build_mods.py): the page is built from the catalogue copy, mods/
and tools/mod_examples/, and a catalogue entry can't put markup or a stray link on it.

    python -I tools/tests/test_site_mods_gallery.py
"""
import json
import sys
import unittest
from pathlib import Path

WEBSITE = Path(__file__).resolve().parents[2] / "website"
sys.path.insert(0, str(WEBSITE))
import build_mods  # noqa: E402

GOOD = {"id": "a-mod", "name": "A Mod", "version": "1.0.0", "api_version": 1, "author": "Someone",
        "description": "Does a thing.", "tags": ["utility"],
        "download": "https://github.com/blinkywink/rusttd6-mods/releases/download/a-mod-v1.0.0/a-mod-1.0.0.zip"}


def index(*mods):
    return {"index_version": 1, "mods": list(mods)}


class ModsGalleryTests(unittest.TestCase):
    def test_the_checked_in_catalogue_copy_builds_a_page_with_every_source(self):
        data = json.loads((WEBSITE / "mods_catalog.json").read_text(encoding="utf-8"))
        page = build_mods.build(data)
        for mod in build_mods.catalogue(data):
            self.assertIn(f'id="{mod["id"]}"', page)
        for folder in ("practice-start", "ultimate-crosspathing"):   # mods/
            self.assertIn(f'id="{folder}"', page)
        self.assertIn('id="versus-lanes"', page)                      # tools/mod_examples/
        ids = [line.split('id="')[1].split('"')[0] for line in page.splitlines() if 'class="modcard"' in line]
        self.assertEqual(len(ids), len(set(ids)), "a mod is listed once")
        self.assertIn(f"{len(ids)} in all", page)

    def test_every_example_folder_is_listed(self):
        folders = {p.parent.name for p in (WEBSITE.parent / "tools" / "mod_examples").glob("*/mod.py")}
        self.assertEqual({m["source"].rsplit("/", 1)[1] for m in build_mods.examples()}, folders)

    def test_a_catalogue_mod_is_not_listed_again_from_the_repository(self):
        page = build_mods.build(index({**GOOD, "id": "practice-start", "name": "Practice Start"}))
        self.assertEqual(page.count('id="practice-start"'), 1)

    def test_catalogue_text_is_escaped(self):
        page = build_mods.build(index({**GOOD, "name": "<script>x</script>", "description": 'a "b" <img src=x>', "author": "<b>"}))
        self.assertNotIn("<script>", page)
        self.assertNotIn("<img", page)
        self.assertNotIn("<b>", page)
        self.assertIn("&lt;script&gt;x&lt;/script&gt;", page)

    def test_entries_that_cannot_be_listed_are_left_out(self):
        bad = [
            {**GOOD, "download": "https://example.com/a.zip"},
            {**GOOD, "download": "https://github.com/blinkywink/rusttd6-mods/releases/download/a\" onclick=\"x.zip"},
            {**GOOD, "download": "javascript:alert(1)"},
            {**GOOD, "id": "Bad Id"},
            {**GOOD, "id": 'x"><b'},
            {**GOOD, "name": ""},
            {**GOOD, "name": "n" * 81},
            "not a mod", None,
        ]
        self.assertEqual(build_mods.catalogue(index(*bad)), [])
        self.assertEqual([m["id"] for m in build_mods.catalogue(index(GOOD, dict(GOOD)))], ["a-mod"], "a repeated id is listed once")

    def test_odd_optional_fields_are_dropped_not_shown(self):
        mod = build_mods.catalogue(index({**GOOD, "tags": ["ok", "<b>", 3], "version": ["1"], "api_version": "9", "description": "x\x00y"}))[0]
        self.assertEqual((mod["tags"], mod["version"], mod["api"], mod["description"]), (["ok"], "", None, ""))

    def test_something_that_is_not_an_index_is_refused(self):
        for data in ([], {"index_version": 2, "mods": []}, {"index_version": 1, "mods": {}}):
            with self.assertRaises(SystemExit):
                build_mods.build(data)


if __name__ == "__main__":
    unittest.main()

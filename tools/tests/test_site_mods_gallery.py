"""The site's Mods gallery (website/build_mods.py): the page is built from the copy of the mod
catalogue's index.json and nothing else, and a catalogue entry can't put markup or a stray link on it.

    python -I tools/tests/test_site_mods_gallery.py
"""
import json
import re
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
    def test_the_checked_in_catalogue_copy_builds_a_page_of_just_its_mods(self):
        data = json.loads((WEBSITE / "mods_catalog.json").read_text(encoding="utf-8"))
        page = build_mods.build(data)
        listed = [m["id"] for m in build_mods.catalogue(data)]
        self.assertIn("rusttd6-utility", listed)
        tiles = re.findall(r'class="modtile" href="#mod-([^"]+)"', page)
        sheets = re.findall(r'<article class="modsheet" id="mod-([^"]+)"', page)
        self.assertEqual(tiles, listed, "the catalogue's mods, in its order, and no others")
        self.assertEqual(tiles, sheets, "every tile opens a sheet of its own")

    def test_the_catalogue_is_the_only_source(self):
        page = build_mods.build(index(GOOD))    # mods/ and tools/mod_examples/ here add nothing
        self.assertEqual(re.findall(r'class="modtile" href="#mod-([^"]+)"', page), ["a-mod"])
        self.assertIn("1 mod so far", page)
        self.assertIn(f'href="{GOOD["download"]}"', page)
        self.assertNotIn("practice-start", page)
        self.assertNotIn("versus-lanes", page)

    def test_every_mod_has_a_wide_picture_and_a_download(self):
        data = json.loads((WEBSITE / "mods_catalog.json").read_text(encoding="utf-8"))
        page = build_mods.build(data)
        public = WEBSITE / "public"
        for tile in re.findall(r'<li><a class="modtile".*?</li>', page):   # the first gallery picture, or a drawn card
            self.assertEqual(tile.count('class="modthumb"'), 1)
        for sheet in page.split('<article class="modsheet"')[1:]:
            self.assertGreaterEqual(sheet.count('class="modthumb"'), 1)
            self.assertEqual(sheet.count('class="modbutton"'), 1)
        self.assertIn('src="/mod-gallery/shots/rusttd6-utility-1.png"', page)
        for kind, side in (("modicon", 512), ("modthumb", 2048)):
            for src in re.findall(rf'<img class="{kind}" src="([^"]+)"', page):
                self.assertTrue(build_mods.png((public / src.lstrip("/")).read_bytes(), side), src)
        self.assertNotIn("http", " ".join(re.findall(r'<img[^>]*>', page)), "pictures come from the site itself")

    def test_a_tile_line_is_short(self):
        self.assertEqual(build_mods.short("Does a thing. And more."), "Does a thing")
        long = build_mods.short("Bloons, projectiles and effects look warmer, and darker near the edge of the screen in a way that goes on")
        self.assertLessEqual(len(long), 65)
        self.assertTrue(long.endswith("…"))

    def test_only_a_real_small_png_counts_as_an_icon(self):
        head = b"\x89PNG\r\n\x1a\n" + b"\x00\x00\x00\rIHDR"
        self.assertTrue(build_mods.png(head + (256).to_bytes(4, "big") * 2 + b"x"))
        self.assertFalse(build_mods.png(head + (4096).to_bytes(4, "big") * 2 + b"x"))
        self.assertFalse(build_mods.png(b"<svg onload=x>" + b" " * 40))
        self.assertFalse(build_mods.png(None))
        self.assertTrue(build_mods.png(head + (1920).to_bytes(4, "big") + (1080).to_bytes(4, "big") + b"x", 2048), "a gallery picture")

    def test_a_mod_without_a_gallery_gets_a_drawn_card_with_its_name(self):
        mod = build_mods.catalogue(index({**GOOD, "name": "A <Long> Name For A Mod", "gallery": [{"url": "https://example.com/x.png", "sha256": "0"}]}))[0]
        card = build_mods.thumb(mod)
        self.assertEqual(mod["shots"], [])
        self.assertTrue(card.startswith('<svg class="modthumb" viewBox="0 0 320 180"'))
        self.assertIn("&lt;Long&gt;", card)
        self.assertNotIn("example.com", card)
        self.assertEqual(card.count("<text "), 2)

    def test_catalogue_text_is_escaped(self):
        page = build_mods.build(index({**GOOD, "name": "<script>x</script>", "description": 'a "b" <img src=x>', "author": "<b>"}))
        self.assertNotIn("<script>", page)
        self.assertNotIn("<img src=x", page)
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
        odd = build_mods.build(index({**GOOD, "accent": '"><b>', "icon": {"url": "https://example.com/x.png", "sha256": "0"}}))
        self.assertNotIn("example.com", odd)
        self.assertNotIn("<b>", odd)

    def test_something_that_is_not_an_index_is_refused(self):
        for data in ([], {"index_version": 2, "mods": []}, {"index_version": 1, "mods": {}}):
            with self.assertRaises(SystemExit):
                build_mods.build(data)


if __name__ == "__main__":
    unittest.main()

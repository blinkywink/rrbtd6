import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import data_pack  # noqa: E402


class DataPackTests(unittest.TestCase):
    def test_numbers_and_text_travel_art_and_player_files_do_not(self):
        data = ["game/game.json", "decoded/values.json.zst", "game/game_mk.key", "display_plans/Powers.json",
                "game_model/sim_model.bytes", "ui/runtime/music.json", "text/en.json", "maps/logs/map.json",
                "maps/logs/mechanics.json", "ui/prefabs/x.json"]
        art = ["models/X/tex.png", "models/X/tex.bct.zst", "models/X/verts.bin.zst", "models/X/motion.json.zst",
               "audio/a.ogg", "shaders/s.json", "fonts/f.json", "effects/X/mesh_Geo1", "models/X/anim_q.bin.wz",
               "models/X/meta.json", "effects/X/effect.json.zst", "sprites/_borders.json", "maps/logs/binds.json",
               "catalog_sprites.json", "cab_index.json", "all_container_paths.json"]
        private = ["settings.json", "local-profile.json", "online/x.json", "cache/x.json", "assets_version.json",
                   "game_version.json", ".extract_state.json", "instance.json", "tower-xp.json"]
        for rel in data:
            self.assertTrue(data_pack.is_data(rel), rel)
        for rel in art + private:
            self.assertFalse(data_pack.is_data(rel), rel)

    def test_build_then_apply_makes_the_data_exactly_the_packs_and_keeps_art_and_indexes(self):
        try:
            import zstandard  # noqa: F401
        except ImportError:
            self.skipTest("zstandard")
        with tempfile.TemporaryDirectory() as t:
            src, dst, pack = Path(t, "src"), Path(t, "dst"), Path(t, "p.tar.zst")
            for root, files in ((src, {"game/game.json": "ours", "ui/runtime/u.json.zst": "fx",
                                       "models/M/t.png": "art-src", "models/M/meta.json": "meta-src"}),
                                (dst, {"game/game.json": "theirs", "ui/runtime/u.json": "old",
                                       "models/M/t.png": "art-dst", "models/M/meta.json": "meta-dst",
                                       "game/extra.json": "new-tower", "catalog_sprites.json": "index",
                                       "settings.json": "mine"})):
                for rel, text in files.items():
                    (root / rel).parent.mkdir(parents=True, exist_ok=True)
                    (root / rel).write_text(text)
            data_pack.build(src, pack)
            self.assertEqual(data_pack.apply(pack, dst), 3)  # game.json, u.json, the art list
            self.assertEqual((dst / "game/game.json").read_text(), "ours")
            self.assertEqual((dst / "ui/runtime/u.json.zst").read_text(), "fx")
            self.assertFalse((dst / "ui/runtime/u.json").exists())
            self.assertEqual((dst / "models/M/t.png").read_text(), "art-dst")
            self.assertEqual((dst / "models/M/meta.json").read_text(), "meta-dst")
            self.assertFalse((dst / "game/extra.json").exists())
            self.assertEqual((dst / "catalog_sprites.json").read_text(), "index")
            self.assertEqual((dst / "settings.json").read_text(), "mine")

    def test_relink_finds_renamed_or_moved_art_and_reports_the_rest(self):
        try:
            import zstandard
        except ImportError:
            self.skipTest("zstandard")
        with tempfile.TemporaryDirectory() as t:
            ours, theirs = Path(t, "ours"), Path(t, "theirs")
            art = {"models/Dart/tex.png": "dart-tex", "models/Dart/meta.json": "dart-meta",
                   "models/Dart/tiers/000/verts.bin": "dart-verts", "models/Dart/tiers/000/idx.bin": "dart-idx",
                   "models/Dart/tiers/000/skin.bin": "dart-skin", "effects/Boom/tex.png": "boom",
                   "audio/pop.ogg": "pop", "models/Gone/tex.png": "gone"}
            for rel, text in art.items():
                (ours / rel).parent.mkdir(parents=True, exist_ok=True)
                (ours / rel).write_text(text)
            manifest = data_pack.art_manifest(ours)
            self.assertEqual(set(manifest["files"]), set(art))
            # A newer BTD6: the Dart folder renamed with one texture redrawn, the effect's texture
            # moved (and packed), the pop sound moved, the Gone model removed.
            new = {"models/DartV2/tex.png": "dart-tex-redrawn", "models/DartV2/meta.json": "dart-meta",
                   "models/DartV2/tiers/000/verts.bin": "dart-verts", "models/DartV2/tiers/000/idx.bin": "dart-idx",
                   "models/DartV2/tiers/000/skin.bin": "dart-skin", "audio/sfx/pop_renamed.ogg": "pop"}
            for rel, text in new.items():
                (theirs / rel).parent.mkdir(parents=True, exist_ok=True)
                (theirs / rel).write_text(text)
            (theirs / "effects/Moved").mkdir(parents=True)
            (theirs / "effects/Moved/tex.png.zst").write_bytes(zstandard.ZstdCompressor().compress(b"boom"))
            report = data_pack.relink(theirs, manifest)
            self.assertEqual((theirs / "audio/pop.ogg").read_text(), "pop")
            self.assertTrue((theirs / "effects/Boom/tex.png.zst").is_file())
            self.assertEqual((theirs / "models/Dart/tex.png").read_text(), "dart-tex-redrawn")
            self.assertEqual((theirs / "models/Dart/tiers/000/verts.bin").read_text(), "dart-verts")
            self.assertFalse((theirs / "models/Gone/tex.png").exists())
            self.assertEqual(report["still_missing_files"], ["models/Gone/tex.png"])
            # Nothing missing: nothing to do.
            self.assertEqual(data_pack.relink(ours, manifest)["missing"], 0)

    def test_relink_finds_a_renamed_picture_redrawn_a_little_by_its_look(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest("Pillow")
        with tempfile.TemporaryDirectory() as t:
            ours, theirs = Path(t, "ours"), Path(t, "theirs")
            for d in (ours / "sprites", theirs / "sprites"):
                d.mkdir(parents=True)
            import random
            rng = random.Random(7)
            grad = Image.new("RGB", (64, 32))
            grad.putdata([(v, v, v) for v in (rng.randrange(256) for _ in range(64 * 32))])
            grad = grad.resize((8, 4)).resize((64, 32))  # blocky: a clear picture at dHash's scale
            grad.save(ours / "sprites/Icon.png")
            other = Image.new("RGB", (64, 32))
            other.putdata([(v, v, v) for v in (rng.randrange(256) for _ in range(64 * 32))])
            other = other.resize((8, 4)).resize((64, 32))
            other.save(ours / "sprites/Other.png")
            manifest = data_pack.art_manifest(ours)
            self.assertEqual(set(manifest["look"]), {"sprites/Icon.png", "sprites/Other.png"})
            # A newer BTD6: Icon renamed and touched up (a few pixels), Other gone, an unrelated picture added.
            touched = grad.copy()
            for x in range(5):
                touched.putpixel((x, 0), (0, 0, 0))
            touched.save(theirs / "sprites/IconNew.png")
            Image.new("RGB", (64, 32), (200, 10, 10)).save(theirs / "sprites/Red.png")
            report = data_pack.relink(theirs, manifest)
            self.assertEqual(report["by_look"], 1)
            self.assertTrue((theirs / "sprites/Icon.png").is_file())
            self.assertFalse((theirs / "sprites/Other.png").exists())
            self.assertEqual(report["still_missing_files"], ["sprites/Other.png"])

    def test_hosted_pack_was_built_by_these_export_tools(self):
        """tools/hosted_data.json's pack takes its art list from an install these tools made: after
        raising a STEP_VERSIONS entry, update the installed RustTD6, then `sh tools/publish_data.sh`."""
        cfg = json.loads(data_pack.CONFIG.read_text(encoding="utf-8"))
        self.assertEqual(cfg.get("tools"), data_pack.tools_fingerprint(),
                         "export tools changed since the hosted pack was built: run sh tools/publish_data.sh")

    def test_plans_follow_our_prefabs_where_the_install_still_has_them(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "assets"))
        import hosted_plans
        ours = {"towers": {"000": {"prefab": "A/Dart.prefab", "bundle": "old.bundle"},
                           "100": {"prefab": "A/Sharp.prefab", "bundle": "old.bundle"},
                           "200": {"prefab": "A/Gone.prefab", "bundle": "old.bundle"}},
                "projectiles": {"g1": {"name": "Dart", "prefab": "A/DartProj.prefab"}}}
        hosted_plans._cache.update(plans={"DartMonkey": ours},
                                   index={"A/Dart.prefab": "new.bundle", "A/Sharp.prefab": "new.bundle",
                                          "A/DartProj.prefab": "p.bundle"})
        theirs = {"towers": {"000": {"prefab": "A/DartV2.prefab", "bundle": "new.bundle"},
                             "200": {"prefab": "A/Their200.prefab", "bundle": "new.bundle"}},
                  "projectiles": {}}
        out = hosted_plans.prefer("DartMonkey", theirs)
        self.assertEqual(out["towers"]["000"], {"prefab": "A/Dart.prefab", "bundle": "new.bundle"})
        self.assertEqual(out["towers"]["100"]["prefab"], "A/Sharp.prefab")
        self.assertEqual(out["towers"]["200"]["prefab"], "A/Their200.prefab")  # ours is gone from this install
        self.assertEqual(out["projectiles"]["g1"]["prefab"], "A/DartProj.prefab")
        self.assertIs(hosted_plans.prefer("Unknown", theirs), theirs)


if __name__ == "__main__":
    unittest.main()

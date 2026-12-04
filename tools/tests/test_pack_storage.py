"""pack_storage: lossless zstd packing of .bct / effect.json / motion.json, hard links kept, unpack exact."""
import importlib.util
import os
import sys
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("pack_storage", Path(__file__).resolve().parents[1] / "assets/pack_storage.py")
ps = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ps)


def run(*args):
    old = sys.argv
    sys.argv = ["pack_storage.py", *args]
    try:
        ps.main()
    finally:
        sys.argv = old


class PackStorage(unittest.TestCase):
    def test_roundtrip_links_and_small_files(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "effects/a").mkdir(parents=True)
            (root / "models/m").mkdir(parents=True)
            big = (b"RBCT" + bytes(range(256)) * 200) * 3
            js = b'{"nodes":[' + b'{"x":1},' * 3000 + b'{}]}'
            (root / "effects/a/effect.json").write_bytes(js)
            (root / "models/m/t.bct").write_bytes(big)
            try:
                os.link(root / "models/m/t.bct", root / "effects/a/t.bct")
                linked = True
            except OSError:
                (root / "effects/a/t.bct").write_bytes(big)
                linked = False
            (root / "models/m/tiny.bct").write_bytes(b"RBCT")
            (root / "models/m/other.json").write_bytes(js)
            (root / "decoded/named").mkdir(parents=True)
            (root / "game").mkdir()
            (root / "decoded/named/objects.jsonl").write_bytes(js * 2)
            (root / "game/game_mk.json").write_bytes(js)
            (root / "game/game.json").write_bytes(js)
            run(str(root), "--threads", "2")
            self.assertFalse((root / "decoded/named/objects.jsonl").exists())
            self.assertFalse((root / "game/game_mk.json").exists())
            self.assertTrue((root / "game/game.json").exists())         # co-op hashes its bytes: stays
            self.assertTrue((root / ps.MARKER).exists())
            self.assertFalse((root / "models/m/t.bct").exists())
            self.assertTrue((root / "models/m/t.bct.zst").exists())
            self.assertTrue((root / "effects/a/t.bct.zst").exists())
            self.assertFalse((root / "effects/a/effect.json").exists())
            self.assertTrue((root / "models/m/tiny.bct").exists())      # too small: stays
            self.assertTrue((root / "models/m/other.json").exists())    # not a packed name
            if linked:
                self.assertEqual((root / "models/m/t.bct.zst").stat().st_ino, (root / "effects/a/t.bct.zst").stat().st_ino)
            run("--unpack", str(root))
            self.assertFalse((root / ps.MARKER).exists())
            self.assertEqual((root / "models/m/t.bct").read_bytes(), big)
            self.assertEqual((root / "effects/a/t.bct").read_bytes(), big)
            self.assertEqual((root / "effects/a/effect.json").read_bytes(), js)
            self.assertEqual((root / "decoded/named/objects.jsonl").read_bytes(), js * 2)
            self.assertEqual((root / "game/game_mk.json").read_bytes(), js)
            self.assertFalse(list(root.rglob("*.zst")))


class DropPngs(unittest.TestCase):
    def test_png_left_out_where_the_bct_is_drawn(self):
        try:
            import numpy as np
            from PIL import Image
        except ImportError:
            self.skipTest("needs numpy and PIL")
        def bct(path, w, h):
            path.write_bytes(b"RBCT" + (1).to_bytes(4, "little") + (1).to_bytes(4, "little") + w.to_bytes(4, "little")
                             + h.to_bytes(4, "little") + bytes(200))
        rng = np.random.default_rng(3)
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "models/map_x/tex").mkdir(parents=True)
            (root / "models/shared_textures").mkdir(parents=True)
            (root / "models/Dart").mkdir(parents=True)
            big = rng.integers(0, 256, (1100, 2100, 4), dtype=np.uint8)
            Image.fromarray(big, "RGBA").save(root / "models/map_x/tex/big.png")
            bct(root / "models/map_x/tex/big.bct", 2100, 1100)
            small = rng.integers(0, 256, (16, 16, 4), dtype=np.uint8)
            for p in ("models/map_x/tex/small", "models/shared_textures/s", "models/map_x/tex/shadow"):
                Image.fromarray(small, "RGBA").save(root / (p + ".png"))
                bct(root / (p + ".bct"), 16, 16)
            Image.fromarray(small, "RGBA").save(root / "models/Dart/t.png")      # not a map / shared folder
            bct(root / "models/Dart/t.bct", 16, 16)
            Image.fromarray(small, "RGBA").save(root / "models/map_x/tex/nobct.png")
            run(str(root), "--threads", "2")
            self.assertFalse((root / "models/map_x/tex/big.png").exists())
            half = np.asarray(Image.open(root / "models/map_x/tex/big.half.png"))
            self.assertEqual(half.shape, (550, 1050, 4))
            x = big.astype(np.uint32)
            exp = ((x[0::2, 0::2] + x[1::2, 0::2] + x[0::2, 1::2] + x[1::2, 1::2] + 2) // 4).astype(np.uint8)
            self.assertTrue(np.array_equal(half, exp))
            self.assertFalse((root / "models/map_x/tex/small.png").exists())
            self.assertFalse((root / "models/map_x/tex/small.half.png").exists())
            self.assertFalse((root / "models/shared_textures/s.png").exists())
            self.assertTrue((root / "models/map_x/tex/nobct.png").exists())      # no .bct: kept
            self.assertTrue((root / "models/Dart/t.png").exists())
            self.assertTrue((root / "models/map_x/tex/shadow.png").exists())     # read directly by the renderer


if __name__ == "__main__":
    unittest.main()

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


if __name__ == "__main__":
    unittest.main()

"""Setup's first check of the BTD6 folder (tools/extract_all.py game_problem); needs no game files."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
import extract_all  # noqa: E402

META = "BloonsTD6_Data/il2cpp_data/Metadata/global-metadata.dat"
CATALOG = "BloonsTD6_Data/StreamingAssets/aa/catalog.bin"
BUNDLES = "BloonsTD6_Data/StreamingAssets/aa/StandaloneWindows64/Full"


def game(folder, *files):
    """A stand-in BTD6 folder holding empty files of these names."""
    for rel in files:
        path = Path(folder) / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"")
    return extract_all.Ctx(folder, Path(folder) / "root")


class GameFolderTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        # Spaces and non-ASCII letters, as in a Steam library on another drive.
        self.folder = Path(tmp.name) / "Steam Biblioth\u00e8que \u65e5\u672c" / "BloonsTD6"
        self.folder.mkdir(parents=True)

    def test_a_folder_without_the_game_is_not_an_install(self):
        self.assertEqual(extract_all.game_problem(game(self.folder)), f"Not a BTD6 install: {self.folder}")

    def test_a_complete_folder_has_no_problem(self):
        c = game(self.folder, "GameAssembly.dll", META, CATALOG, BUNDLES + "/a.bundle")
        self.assertIsNone(extract_all.game_problem(c))

    def test_each_missing_part_is_named(self):
        c = game(self.folder, "GameAssembly.dll", CATALOG)
        problem = extract_all.game_problem(c)
        self.assertTrue(problem.startswith(f"BTD6's files are incomplete in {self.folder} (missing: "), problem)
        self.assertIn(META, problem)
        self.assertIn(BUNDLES, problem)
        self.assertNotIn(CATALOG, problem)
        self.assertIn("then try again", problem)
        (self.folder / BUNDLES).mkdir(parents=True)  # the folder is there, with no bundles yet
        self.assertIn(BUNDLES, extract_all.game_problem(c))

    def test_setup_stops_with_that_line_and_writes_nothing(self):
        game(self.folder, "GameAssembly.dll", META)
        root = self.folder.parent / "root"
        root.mkdir()
        run = subprocess.run([sys.executable, "-X", "utf8", "-I", str(TOOLS / "extract_all.py"), "--game", str(self.folder),
                              "--root", str(root)], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(run.returncode, 1)
        self.assertIn("BTD6's files are incomplete", run.stderr)
        self.assertNotIn("Traceback", run.stderr)
        self.assertEqual(list(root.iterdir()), [])

    def test_a_damaged_stamps_file_reads_as_empty(self):
        stamps = self.folder / ".extract_stamps.json"
        for text in ("[]", "null", "{broken", ""):
            stamps.write_text(text, encoding="utf-8")
            self.assertEqual(extract_all.load_history(stamps), {})


if __name__ == "__main__":
    unittest.main()

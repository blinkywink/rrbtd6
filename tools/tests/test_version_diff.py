"""version_diff.py's arguments and folders, on tiny made-up data (no game data needed)."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("version_diff", Path(__file__).resolve().parents[1] / "version_diff.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


def run(*args):
    """(what it printed, the message it stopped with or None)."""
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        try:
            tool.main([str(arg) for arg in args])
        except SystemExit as stop:
            return out.getvalue(), stop.code
    return out.getvalue(), None


def write(folder, game, version=None):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "game.json").write_text(json.dumps(game), encoding="utf-8")
    if version:
        (folder / "game_version.json").write_text(json.dumps({"display": version}), encoding="utf-8")
    return folder


OLD = {"tower_tiers": {"Dart": {"tiers": {"000": {"range": 32}, "100": {"range": 32}}}, "Gone": {}}, "bloons": {"Red": {"speed": 25}}}
NEW = {"tower_tiers": {"Dart": {"tiers": {"000": {"range": 32}, "100": {"range": 40}}}, "Fresh": {}}, "bloons": {"Red": {"speed": 26}}}


class VersionDiffTests(unittest.TestCase):
    def test_report_lists_new_removed_and_changed(self):
        with tempfile.TemporaryDirectory() as temp:
            old, new = write(Path(temp) / "old é", OLD, "57.4"), write(Path(temp) / "new data", NEW, "58.0")
            out, stop = run(old, new)
            self.assertIsNone(stop)
            lines = out.splitlines()
            self.assertEqual(lines[0], "BTD6 57.4 -> 58.0")
            self.assertIn("Towers (tower_tiers): 1 new, 1 removed", lines)
            self.assertIn("  + Fresh", lines)
            self.assertIn("  - Gone", lines)
            self.assertIn("  Dart: 1 tiers (100), 1 values", lines)
            self.assertEqual(lines[-1], "Changed bloons: Red")

    def test_wrong_arguments_get_usage_not_a_traceback(self):
        for args in ([], ["only-one"], ["a", "b", "c"], ["--snapshot"], ["--snapshot", "a", "b"], ["--bogus", "x"]):
            out, stop = run(*args)
            self.assertEqual(out, "", args)
            self.assertTrue(isinstance(stop, str) and stop.startswith("usage: python tools/version_diff.py"), (args, stop))
        out, stop = run("--help")
        self.assertIsNone(stop)
        self.assertIn("--snapshot NAME", out)

    def test_a_mistyped_folder_stops_instead_of_reporting_everything_removed(self):
        with tempfile.TemporaryDirectory() as temp:
            old = write(Path(temp) / "old", OLD)
            empty = Path(temp) / "empty"
            empty.mkdir()
            self.assertEqual(run(old, empty), ("", f"version_diff: {empty} has no game.json; give a folder that holds game.json (see --help)"))
            missing = Path(temp) / "nope"
            self.assertEqual(run(missing, old)[1], f"version_diff: {missing} is not a folder; give a folder that holds game.json (see --help)")
            (empty / "game.json").write_text("{ not json", encoding="utf-8")
            out, stop = run(old, empty)
            self.assertTrue(stop.startswith(f"version_diff: can't read {empty / 'game.json'}: "), stop)

    def test_snapshot_copies_the_data_and_refuses_an_empty_one(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with self.assertRaises(SystemExit) as stop:
                tool.snapshot("57.4", root)
            self.assertIn("nothing to snapshot: no game.json in", stop.exception.code)
            self.assertFalse((root / "research").exists())
            write(root / "local_extracted/game", OLD)
            (root / "local_extracted/game/powers.json").write_text("{}", encoding="utf-8")
            (root / "local_extracted/game_version.json").write_text('{"display": "57.4"}', encoding="utf-8")
            dest = tool.snapshot("57.4", root)
            self.assertEqual(dest, root / "research/snapshots/57.4")
            self.assertEqual(sorted(f.name for f in dest.iterdir()), ["game.json", "game_version.json", "powers.json"])
            for name in ("", "..", "a/b", "../57.4"):
                with self.assertRaises(SystemExit) as stop:
                    tool.snapshot(name, root)
                self.assertIn("one plain folder name", stop.exception.code)
            self.assertEqual(run(dest, root / "local_extracted/game")[0].splitlines()[0], "BTD6 57.4 -> 57.4")


if __name__ == "__main__":
    unittest.main()

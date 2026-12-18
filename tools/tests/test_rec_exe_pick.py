"""tools/check_test_exe_pick.py: the recording scripts pick the game's test program out of cargo's
JSON even when the build makes several programs (see that file)."""
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_test_exe_pick as pick  # noqa: E402

OLD_PICK = ("| grep '\"executable\":\"[^\"]' | grep '\"name\":\"btd6-game\"' "
            "| grep -o '\"executable\":\"[^\"]*\"' | tail -1 | cut -d'\"' -f4")
GOOD_PICK = ("| grep '\"executable\":\"[^\"]' | grep '\"name\":\"btd6-game\"' | grep '\"profile\":{[^}]*\"test\":true' "
             "| grep -o '\"executable\":\"[^\"]*\"' | tail -1 | cut -d'\"' -f4")


@unittest.skipIf(shutil.which("bash") is None, "needs bash")
class PickTests(unittest.TestCase):
    def test_every_script_in_the_repository_picks_the_game_tests(self):
        found = pick.picks()
        names = [p for p, _ in found]
        for script in ("tools/rec/compare.sh", "tools/rec/rec_runner.sh", "tools/rec/cash_sweep.sh",
                       "tools/rec/mac_compare.sh"):
            self.assertIn(script, names)
        self.assertEqual(pick.check(), [])

    def test_the_old_pick_takes_the_plain_game_program(self):
        stream, want = pick.made_up_stream()
        self.assertEqual(pick.run(GOOD_PICK, stream), want)
        self.assertEqual(pick.run(OLD_PICK, stream), "/r/btd6-game-wrong")

    def test_real_output_with_one_program(self):
        stream = pick.artifact("btd6-game", "bin", True, "/t/deps/btd6_game-abc") + "\n"
        self.assertEqual(pick.right_program(stream), ("/t/deps/btd6_game-abc", ["btd6-game (bin)"]))
        self.assertEqual(pick.run(GOOD_PICK, stream), "/t/deps/btd6_game-abc")

    def test_a_script_without_the_filter_is_reported(self):
        with tempfile.TemporaryDirectory() as root:
            Path(root, "tools").mkdir()
            Path(root, "tools", "bad.sh").write_text(
                "EXE=$(cargo test --no-run --message-format=json 2>/dev/null \\\n  " + OLD_PICK + ")\n")
            Path(root, "tools", "good.sh").write_text(
                "EXE=$(cargo test --no-run --message-format=json 2>/dev/null " + GOOD_PICK + ")\n")
            # A weak filter ("test":true anywhere also matches the target's own test flag) is caught
            # by running the pick, not by reading it.
            weak = OLD_PICK.replace("| grep -o", "| grep '\"test\":true' | grep -o")
            Path(root, "tools", "weak.sh").write_text(
                "EXE=$(cargo test --no-run --message-format=json | " + weak[2:] + ")\n")
            problems = pick.check(root=root)
        self.assertEqual(len(problems), 2, problems)
        self.assertTrue(problems[0].startswith("tools/bad.sh: keep only test builds"), problems)
        self.assertTrue(problems[1].startswith("tools/weak.sh: picks '/r/btd6-game-wrong'"), problems)

    def test_escaped_remote_command_is_read(self):
        with tempfile.TemporaryDirectory() as root:
            Path(root, "remote.sh").write_text(
                '$M "cd x && EXE=\\$(cargo test --no-run --message-format=json 2>/dev/null '
                + GOOD_PICK.replace('"', '\\"') + ') && \\$EXE run"\n')
            found = pick.picks(root)
            self.assertEqual(found, [("remote.sh", GOOD_PICK)])
            self.assertEqual(pick.check(root=root), [])

    def test_a_real_build_that_lacks_the_game_tests_is_reported(self):
        stream = pick.artifact("other", "bin", True, "/t/other") + "\n"
        self.assertIn("no test build", " ".join(pick.check(stream)))


if __name__ == "__main__":
    unittest.main()

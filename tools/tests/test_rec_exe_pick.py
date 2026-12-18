"""tools/rec/pick_test_exe.py: the recording scripts get the game's test program from cargo's JSON,
not the plain game program, also when cargo puts programs under build/<package>/<hash>/out/."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
PICKER = ROOT / "tools" / "rec" / "pick_test_exe.py"
sys.path.insert(0, str(PICKER.parent))
import pick_test_exe  # noqa: E402

TEST_EXE = "/t/release/build/btd6-game/0f3a9c/out/btd6_game-0f3a9c"


def artifact(name, kind, profile_test, exe, target_test=True):
    return json.dumps({
        "reason": "compiler-artifact",
        "package_id": "path+file:///r/renderer#btd6-game@0.1.0",
        "target": {"kind": [kind], "crate_types": [kind], "name": name, "src_path": "/r/src/main.rs",
                   "edition": "2021", "doctest": False, "test": target_test},
        "profile": {"opt_level": "3", "debuginfo": 0, "debug_assertions": False,
                    "overflow_checks": False, "test": profile_test},
        "features": [], "filenames": [exe or "/t/release/deps/lib.rlib"], "executable": exe, "fresh": False,
    })


def stream():
    """A build where every wrong program comes after the right one."""
    return "\n".join([
        json.dumps({"reason": "build-script-executed", "package_id": "x", "out_dir": "/t/out"}),
        artifact("serde", "lib", False, None, target_test=False),
        json.dumps({"reason": "compiler-message", "message": {"rendered": "warning: \"test\":true"}}),
        artifact("btd6-game", "bin", True, TEST_EXE),
        # The plain game program: its target object says "test":true too, its profile doesn't.
        artifact("btd6-game", "bin", False, "/t/release/btd6-game"),
        # Another test program of the same package (an integration test).
        artifact("replays", "test", True, "/t/release/deps/replays-77aa"),
        json.dumps({"reason": "build-finished", "success": True}),
        "",
    ])


class PickTests(unittest.TestCase):
    def test_picks_the_game_test_program_not_the_plain_one(self):
        self.assertEqual(pick_test_exe.pick(stream().splitlines()), TEST_EXE)

    def test_matching_text_would_pick_the_plain_program(self):
        # Why the scripts parse JSON: a text match on "test":true also takes the plain program.
        hits = [json.loads(l)["executable"] for l in stream().splitlines()
                if '"name": "btd6-game"' in l and '"test": true' in l]
        self.assertEqual(hits[-1], "/t/release/btd6-game")

    def test_nothing_to_pick(self):
        self.assertIsNone(pick_test_exe.pick([artifact("btd6-game", "bin", False, "/t/btd6-game"), "not json"]))

    def test_command_line_stdin_and_file(self):
        out = subprocess.run([sys.executable, "-I", str(PICKER)], input=stream(), capture_output=True,
                             text=True, check=True)
        self.assertEqual(out.stdout.strip(), TEST_EXE)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d, "cargo.json")
            path.write_text(stream(), encoding="utf-8")
            out = subprocess.run([sys.executable, "-I", str(PICKER), str(path)], capture_output=True,
                                 text=True, check=True)
        self.assertEqual(out.stdout.strip(), TEST_EXE)

    def test_command_line_fails_without_a_test_build(self):
        out = subprocess.run([sys.executable, "-I", str(PICKER)], input="", capture_output=True, text=True)
        self.assertEqual(out.returncode, 1)
        self.assertEqual(out.stdout, "")
        self.assertIn("no test build", out.stderr)

    def test_recording_scripts_use_the_picker(self):
        for name in ("compare.sh", "cash_sweep.sh", "rec_runner.sh", "mac_compare.sh"):
            text = (ROOT / "tools" / "rec" / name).read_text(encoding="utf-8")
            self.assertIn("../tools/rec/pick_test_exe.py", text, name)
            self.assertNotIn("grep -o '\"executable\"", text, name)
            self.assertNotIn("grep -o '\\\"executable", text, name)


if __name__ == "__main__":
    unittest.main()

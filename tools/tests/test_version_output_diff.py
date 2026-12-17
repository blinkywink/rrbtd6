"""tools/version_output_diff.py: a missing, empty or repeated folder is an error, not an empty report.

    python -I tools/tests/test_version_output_diff.py

Uses made-up folders only (no game data).
"""
import contextlib
import io
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import version_output_diff as vod  # noqa: E402


def run(*argv):
    """(exit status, stdout, stderr) of the tool's main()."""
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            status = vod.main(list(argv))
        except SystemExit as stop:
            status = stop.code
    return status, out.getvalue(), err.getvalue()


def write(root, name, text="x"):
    path = os.path.join(root, *name.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


class FolderChecks(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.old = os.path.join(self.tmp.name, "old data é")
        self.new = os.path.join(self.tmp.name, "new data")
        write(self.old, "effects/a.png")
        write(self.old, "effects/b.png")
        write(self.new, "effects/a.png")

    def tearDown(self):
        self.tmp.cleanup()

    def test_report_names_what_new_lacks(self):
        status, out, err = run(self.old, self.new)
        self.assertEqual(status, 0, err)
        self.assertIn("b.png", out)
        self.assertIn("not in NEW's index", out)

    def test_missing_folder_is_an_error(self):
        gone = os.path.join(self.tmp.name, "nope")
        for argv, label in (((gone, self.new), "OLD"), ((self.old, gone), "NEW")):
            status, out, err = run(*argv)
            self.assertEqual(status, 2)
            self.assertEqual(out, "")
            self.assertIn(f"{label} folder not found", err)

    def test_empty_folder_is_an_error(self):
        empty = os.path.join(self.tmp.name, "empty")
        os.mkdir(empty)
        status, out, err = run(self.old, empty)
        self.assertEqual(status, 2)
        self.assertIn("NEW folder is empty", err)

    def test_same_folder_twice_is_an_error(self):
        status, out, err = run(self.old, os.path.join(self.old, "."))
        self.assertEqual(status, 2)
        self.assertIn("same folder", err)

    def test_negative_depth_is_an_error(self):
        status, out, err = run(self.old, self.new, "--depth", "-1")
        self.assertEqual(status, 2)
        self.assertIn("--depth", err)


if __name__ == "__main__":
    unittest.main()

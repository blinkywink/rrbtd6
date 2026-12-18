"""tools/deny_summary.py (the dependency check's job summary) and the files the deps workflow uses:
deny.toml parses, and the workflow pins cargo-deny by version and checksum and never fails a
pull request on findings."""
import io
import json
import re
import sys
import unittest
from contextlib import redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import deny_summary  # noqa: E402


def diagnostic(severity, span, advisory=None, code="vulnerability", message="", notes=()):
    fields = {"severity": severity, "code": code, "message": message, "notes": list(notes),
              "labels": [{"span": span, "line": 1, "column": 1, "message": ""}], "graphs": []}
    if advisory:
        fields["advisory"] = advisory
    return json.dumps({"type": "diagnostic", "fields": fields})


LINES = [
    "    Updating crates.io index",
    diagnostic("error", "url 2.5.8 registry+https://github.com/rust-lang/crates.io-index",
               {"id": "RUSTSEC-2026-0592", "title": "Stack overflow in `Url::origin()`"},
               notes=["ID: RUSTSEC-2026-0592",
                      "Solution: Upgrade to >=2.5.9 (try `cargo update -p url`)"]),
    diagnostic("error", "zip 2.6.1 registry+https://github.com/rust-lang/crates.io-index",
               {"id": "RUSTSEC-2026-0367", "title": " A | pipe\nand a newline"},
               notes=["2 dependents have version requirements that preclude updating:"]),
    diagnostic("warning", "serde 1.0.229 registry+https://github.com/rust-lang/crates.io-index",
               code="yanked", message="detected yanked crate"),
    "{not json",
    json.dumps({"type": "summary", "fields": {}}),
]


class Summary(unittest.TestCase):
    def test_one_row_per_finding_with_its_fix(self):
        rows = list(deny_summary.findings(LINES))
        self.assertEqual([r[1] for r in rows], ["RUSTSEC-2026-0592", "RUSTSEC-2026-0367", "yanked"])
        self.assertEqual(rows[0], ("error", "RUSTSEC-2026-0592", "url 2.5.8",
                                   "Stack overflow in `Url::origin()`", "upgrade to >=2.5.9"))
        self.assertEqual(rows[1][4], "no fix within the current version requirement")
        self.assertEqual(rows[2][2:4], ("serde 1.0.229", "detected yanked crate"))

    def test_the_table_stays_one_row_per_line(self):
        text = deny_summary.summary(LINES)
        table = [line for line in text.splitlines() if line.startswith("| ")]
        self.assertEqual(len(table), 4)
        self.assertIn("A \\| pipe and a newline", text)
        self.assertIn("3 finding(s)", text)

    def test_nothing_found_and_no_file_are_short_notes(self):
        self.assertIn("No findings.", deny_summary.summary(["", "junk"]))
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(deny_summary.main(["x", str(ROOT / "no such file.json")]), 0)
        self.assertIn("No output to summarise", out.getvalue())


class Workflow(unittest.TestCase):
    def test_deny_toml_parses_and_allows_the_project_license(self):
        try:
            import tomllib
        except ImportError:
            self.skipTest("tomllib needs Python 3.11")
        config = tomllib.loads((ROOT / "deny.toml").read_text(encoding="utf-8"))
        self.assertIn("MIT", config["licenses"]["allow"])
        self.assertIn("advisories", config)

    def test_cargo_deny_is_pinned_and_warn_only(self):
        text = (ROOT / ".github" / "workflows" / "deps.yml").read_text(encoding="utf-8")
        self.assertRegex(text, r"DENY_VERSION: '\d+\.\d+\.\d+'")
        self.assertTrue(re.search(r"DENY_SHA256: '[0-9a-f]{64}'", text))
        self.assertIn("sha256sum -c", text)
        self.assertIn("set +e", text)
        self.assertNotIn("exit \"$status\"", text)
        self.assertIn("tools/deny_summary.py", text)


if __name__ == "__main__":
    unittest.main()

"""The Progress page (website/public/progress/) stays current, light and readable on a phone.

- The checked-in page is what website/build_progress.py writes from website/progress.json.
- Everything the page loads comes from the site itself: no outside scripts, styles, fonts or images
  (no trackers), and no inline scripts.
- The page and everything it loads stay under a byte budget, so it opens fast on a phone connection.
- Row names wrap instead of being cut short (many differ only at the end), and the count column is wide
  enough for the longest count.
Reads the checked-in files only; no browser needed.
"""
from html.parser import HTMLParser
from pathlib import Path
import json
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
SITE = ROOT / "website"
PUBLIC = SITE / "public"
PAGE = PUBLIC / "progress" / "index.html"
SETS_PAGE = PUBLIC / "progress" / "sets" / "index.html"
CSS = PUBLIC / "styles.css"

# Bytes before compression of the page plus every file it loads (stylesheet, script, fonts, images and
# the pictures the stylesheet pulls in). About 180 KB today; the budget leaves room for more rows.
BUDGET = 220_000


class Refs(HTMLParser):
    """Every URL the page loads, and the bodies of inline scripts."""

    def __init__(self):
        super().__init__()
        self.urls, self.inline_scripts, self.viewport = [], [], None
        self._in_script = False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "script":
            if a.get("src"):
                self.urls.append(a["src"])
            else:
                self._in_script = True
                self.inline_scripts.append("")
        elif tag == "link" and a.get("rel") in ("stylesheet", "preload", "icon", "apple-touch-icon"):
            self.urls.append(a["href"])
        elif tag in ("img", "source", "iframe", "video", "audio") and a.get("src"):
            self.urls.append(a["src"])
        elif tag == "meta" and a.get("name") == "viewport":
            self.viewport = a.get("content", "")

    def handle_endtag(self, tag):
        if tag == "script":
            self._in_script = False

    def handle_data(self, data):
        if self._in_script:
            self.inline_scripts[-1] += data


def refs(text):
    p = Refs()
    p.feed(text)
    return p


def local(url):
    """The file behind a same-site URL ("/styles.css" -> website/public/styles.css), else None."""
    if not url.startswith("/") or url.startswith("//"):
        return None
    return PUBLIC / url.split("?")[0].split("#")[0].lstrip("/")


def css_urls(text):
    return re.findall(r'url\(\s*"?([^")\s]+)"?\s*\)', text)


def rule(css, selector):
    """The declarations of the first top-level rule for exactly this selector."""
    m = re.search(r"(?m)^" + re.escape(selector) + r"\s*\{([^}]*)\}", css)
    return m.group(1) if m else None


class ProgressPageTests(unittest.TestCase):
    def setUp(self):
        self.html = PAGE.read_text(encoding="utf-8")
        self.page = refs(self.html)
        self.css = CSS.read_text(encoding="utf-8")

    def test_page_is_what_the_build_writes(self):
        sys.path.insert(0, str(SITE))
        try:
            import build_progress
        finally:
            sys.path.remove(str(SITE))
        data, days, sets = build_progress.inputs()
        body = build_progress.build(data, True, days, sets)
        self.assertIn(body, self.html, "run python website/build_progress.py and commit the result")
        self.assertIn(build_progress.sets_page(sets, data["updated"]), SETS_PAGE.read_text(encoding="utf-8"),
                      "run python website/build_progress.py and commit the result")
        # The home page's summary card is current too.
        home = (PUBLIC / "index.html").read_text(encoding="utf-8")
        self.assertIn(build_progress.build(data, False), home,
                      "run python website/build_progress.py and commit the result")
        # Every row is on the page with its whole name.
        for _, rows in data["sections"]:
            for name, _, _ in rows:
                self.assertIn(f'<span class="pname">{name.replace("&", "&amp;")}</span>', self.html)

    def test_everything_it_loads_is_from_the_site(self):
        for page in (self.page, refs(SETS_PAGE.read_text(encoding="utf-8"))):
            urls = page.urls + css_urls(self.css)
            self.assertTrue(urls)
            outside = [u for u in urls if local(u) is None]
            self.assertEqual(outside, [], "the Progress pages load only the site's own files (no trackers)")
            self.assertEqual([s for s in page.inline_scripts if s.strip()], [], "no inline scripts")
            for u in urls:
                self.assertTrue(local(u).is_file(), f"{u} is missing from website/public")
            self.assertIn("/progress.js", page.urls, "the sort buttons' script")

    def test_whole_page_fits_the_byte_budget(self):
        files = {PAGE}
        for u in self.page.urls:
            files.add(local(u))
        # The stylesheet's small cloud pictures show beside each block on wide screens. Its fonts are
        # counted through the page's preload links (the two it uses); the home page's hero pictures, its
        # about-text font and the cursors only load elsewhere or on hover.
        for u in css_urls(self.css):
            if u.startswith("/decor/cloud"):
                files.add(local(u))
        total = sum(f.stat().st_size for f in files)
        self.assertLessEqual(total, BUDGET, f"{total} bytes: " + ", ".join(
            f"{f.relative_to(PUBLIC)} {f.stat().st_size}" for f in sorted(files)))

    def test_phone_viewport_is_set(self):
        self.assertEqual(self.page.viewport, "width=device-width, initial-scale=1")

    def test_row_names_wrap_and_counts_fit(self):
        pname = rule(self.css, ".pname")
        self.assertIsNotNone(pname)
        self.assertNotIn("ellipsis", pname, "long names (\"Every tier vs ...\") must not be cut short")
        self.assertNotIn("nowrap", pname)
        data = json.loads((SITE / "progress.json").read_text(encoding="utf-8"))
        longest = max(len(f"{d}/{t}") for _, rows in data["sections"] for _, d, t in rows if t)
        # The count column, in em of the row's font: at least 0.65em per character of the longest
        # count (bold digits at the count's smaller size), on desktop and on phones.
        widths = re.findall(r"(?m)^\s*\.prow \{[^}]*grid-template-columns:[^;]*\s([\d.]+)em;", self.css)
        self.assertEqual(len(widths), 2, "a desktop and a phone .prow rule")
        for w in widths:
            self.assertGreaterEqual(float(w), 0.65 * longest, f"count column {w}em for {longest} characters")
        # The Over time rows' column holds "100% → 100%".
        widths = re.findall(r"(?m)^\s*\.phist \.prow \{[^}]*grid-template-columns:[^;]*\s([\d.]+)em;", self.css)
        self.assertEqual(len(widths), 2, "a desktop and a phone .phist .prow rule")
        for w in widths:
            self.assertGreaterEqual(float(w), 0.65 * len("100% → 100%"), f"history column {w}em")


    def test_every_section_links_to_its_recording_sets(self):
        sets_html = SETS_PAGE.read_text(encoding="utf-8")
        data = json.loads((SITE / "progress.json").read_text(encoding="utf-8"))
        links = re.findall(r'href="/progress/sets/#([a-z0-9-]+)"', self.html)
        self.assertGreaterEqual(len(links), len(data["sections"]) - 1, "a link per section")
        for anchor in links:
            self.assertIn(f'id="{anchor}"', sets_html)

    def test_sortable_rows_carry_their_counts(self):
        rows = re.findall(r'<li class="prow[^"]*"([^>]*)>', self.html)
        sortable = [r for r in rows if "data-total" in r]
        self.assertGreater(len(sortable), 100)
        for r in sortable:
            self.assertRegex(r, r'^ data-done="\d+" data-total="\d+"$')


def load_site(name):
    sys.path.insert(0, str(SITE))
    try:
        return __import__(name)
    finally:
        sys.path.remove(str(SITE))


class ProgressHistoryTests(unittest.TestCase):
    """website/progress_history.py: the history file is current, and is rebuilt from git correctly."""

    def setUp(self):
        self.history = load_site("progress_history")
        self.build = load_site("build_progress")

    def test_history_has_todays_counts_and_one_entry_per_day(self):
        days = json.loads((SITE / "progress_history.json").read_text(encoding="utf-8"))["days"]
        dates = [d["date"] for d in days]
        self.assertEqual(dates, sorted(set(dates)), "one entry per day, oldest first")
        current = self.history.entry(json.loads((SITE / "progress.json").read_text(encoding="utf-8")))
        self.assertEqual(days[-1], current, "run python website/progress_history.py after count_progress.py")

    def test_old_shapes_of_progress_json_are_read(self):
        old = {"updated": "2026-11-01", "towers": [["Dart Monkey", 70, 70], ["Bomb Shooter", 28, 34]], "areas": []}
        self.assertEqual(self.history.entry(old), {"date": "2026-11-01", "totals": [98, 104], "sections": {"Towers": [98, 104]}})
        new = {"updated": "2026-12-18", "sections": [["Towers", [["A", 1, 2]]], ["Maps", [["B", 3, 4]]]], "totals": [5, 9]}
        self.assertEqual(self.history.entry(new)["sections"], {"Towers": [1, 2], "Maps": [3, 4]})
        self.assertEqual(self.history.entry(new)["totals"], [5, 9])

    def test_rebuilt_from_git_the_last_version_of_each_day_wins(self):
        import subprocess
        import tempfile
        with tempfile.TemporaryDirectory() as repo:
            git = lambda *a: subprocess.run(["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                            check=True, capture_output=True)
            git("init", "-q")
            (Path(repo) / "website").mkdir()
            for updated, done in [("2026-11-01", 1), ("2026-11-01", 2), ("2026-11-03", 5)]:
                (Path(repo) / "website" / "progress.json").write_text(json.dumps(
                    {"updated": updated, "towers": [["Dart Monkey", done, 10]]}))
                git("add", "website/progress.json")
                git("commit", "-q", "-m", updated)
            # A version that doesn't parse is skipped.
            (Path(repo) / "website" / "progress.json").write_text("{")
            git("commit", "-q", "-am", "broken")
            days = self.history.from_git(repo)
        self.assertEqual([(d["date"], d["totals"]) for d in days], [("2026-11-01", [2, 10]), ("2026-11-03", [5, 10])])

    def test_the_history_block_draws_a_line_per_section(self):
        days = [{"date": "2026-11-01", "totals": [1, 2], "sections": {"Towers": [1, 2]}},
                {"date": "2026-11-11", "totals": [4, 5], "sections": {"Towers": [3, 4], "Maps": [1, 1]}}]
        text = "\n".join(self.build.history_block(days, ["Towers", "Maps"]))
        self.assertEqual(text.count("<polyline"), 3)
        self.assertIn("50% → 80%", text)
        self.assertIn("Maps: 100% on 11 November 2026, 100% now", text)
        self.assertEqual(self.build.history_block(days[:1], ["Towers"]), [], "no history from one day")

    def test_recording_sets_follow_count_progress_groups(self):
        text = "== dart: 5/6 match\n== quincy: 2/2 match\n== gaps_los: 4/4 match\n== _bt_x: 0/1 match\n== nope_probe: 1/1 match\n== zzz: 1/2 match\n"
        sets = self.build.recording_sets(text)
        self.assertEqual(list(sets), ["Towers", "Heroes", "Maps", "Other checks"])
        self.assertEqual(sets["Towers"], [("dart", "Dart Monkey", 5, 6)])
        self.assertEqual(sets["Maps"], [("gaps_los", "Line of sight on every map", 4, 4)])
        self.assertEqual(sets["Other checks"], [("zzz", "Other checks", 1, 2)])


if __name__ == "__main__":
    unittest.main()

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
        data = json.loads((SITE / "progress.json").read_text(encoding="utf-8"))
        body = build_progress.build(data, True)
        self.assertIn(body, self.html, "run python website/build_progress.py and commit the result")
        # The home page's summary card is current too.
        home = (PUBLIC / "index.html").read_text(encoding="utf-8")
        self.assertIn(build_progress.build(data, False), home,
                      "run python website/build_progress.py and commit the result")
        # Every row is on the page with its whole name.
        for _, rows in data["sections"]:
            for name, _, _ in rows:
                self.assertIn(f'<span class="pname">{name.replace("&", "&amp;")}</span>', self.html)

    def test_everything_it_loads_is_from_the_site(self):
        urls = self.page.urls + css_urls(self.css)
        self.assertTrue(urls)
        outside = [u for u in urls if local(u) is None]
        self.assertEqual(outside, [], "the Progress page loads only the site's own files (no trackers)")
        self.assertEqual([s for s in self.page.inline_scripts if s.strip()], [], "no inline scripts")
        for u in urls:
            self.assertTrue(local(u).is_file(), f"{u} is missing from website/public")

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
        widths = re.findall(r"\.prow \{[^}]*grid-template-columns:[^;]*\s([\d.]+)em;", self.css)
        self.assertEqual(len(widths), 2, "a desktop and a phone .prow rule")
        for w in widths:
            self.assertGreaterEqual(float(w), 0.65 * longest, f"count column {w}em for {longest} characters")


if __name__ == "__main__":
    unittest.main()

"""The built site (website/build_pages.py) runs every script it ships under its own security policy:
each inline <script> is allowed by its hash, and no page has an inline event handler or a
javascript: link, which the policy would block without a word. Builds the site into a temp folder."""
import base64
import hashlib
from html.parser import HTMLParser
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

WEBSITE = Path(__file__).resolve().parents[2] / "website"


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=False)
        self.policies, self.inline, self.handlers, self.js_links = [], [], [], []
        self._script = None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "meta" and (attrs.get("http-equiv") or "").lower() == "content-security-policy":
            self.policies.append(attrs.get("content") or "")
        if tag == "script" and "src" not in attrs:
            self._script = []
        self.handlers += [f"<{tag} {name}>" for name in attrs if name.lower().startswith("on")]
        self.js_links += [f"<{tag} {name}>" for name, value in attrs.items()
                          if name in ("href", "src", "action") and (value or "").strip().lower().startswith("javascript:")]

    def handle_data(self, data):
        if self._script is not None:
            self._script.append(data)

    def handle_endtag(self, tag):
        if tag == "script" and self._script is not None:
            self.inline.append("".join(self._script))
            self._script = None


def script_sources(policy):
    for part in policy.split(";"):
        words = part.split()
        if words and words[0] == "script-src":
            return words[1:]
    return []


class BuiltSitePolicyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory()
        cls.root = Path(cls.temp.name) / "site"
        subprocess.run([sys.executable, str(WEBSITE / "build_pages.py"), str(cls.root)], check=True, capture_output=True)
        cls.pages = sorted(cls.root.rglob("*.html"))

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def read(self, path):
        page = Page()
        page.feed(path.read_text(encoding="utf-8"))
        return page

    def test_every_inline_script_is_allowed_by_its_page_policy(self):
        scripts = 0
        for path in self.pages:
            name = path.relative_to(self.root).as_posix()
            page = self.read(path)
            self.assertEqual(len(page.policies), 1, name)
            allowed = script_sources(page.policies[0])
            self.assertNotIn("'unsafe-inline'", allowed, name)
            for text in page.inline:
                digest = base64.b64encode(hashlib.sha256(text.encode("utf-8")).digest()).decode()
                self.assertIn(f"'sha256-{digest}'", allowed, f"{name}: an inline script the policy blocks")
                scripts += 1
        self.assertGreater(scripts, 0, "the docs pages' head script was found")

    def test_no_page_has_an_inline_handler_or_a_javascript_link(self):
        for path in self.pages:
            page = self.read(path)
            name = path.relative_to(self.root).as_posix()
            self.assertEqual(page.handlers, [], f"{name}: the policy blocks inline event handlers")
            self.assertEqual(page.js_links, [], f"{name}: the policy blocks javascript: links")

    def test_a_docs_page_allows_exactly_its_head_script(self):
        page = self.read(self.root / "docs" / "index.html")
        self.assertEqual(len(page.inline), 1)
        self.assertIn('classList.add("js")', page.inline[0])
        hashes = [s for s in script_sources(page.policies[0]) if s.startswith("'sha256-")]
        self.assertEqual(len(hashes), 1)


if __name__ == "__main__":
    unittest.main()

"""Every site page with a menu lets the Tab key jump past it: the first link is "Skip to content",
and it points at the page's one <main id="main">. Reads the checked-in pages only."""
from html.parser import HTMLParser
from pathlib import Path
import unittest

PUBLIC = Path(__file__).resolve().parents[2] / "website" / "public"


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links, self.mains, self.navs = [], [], 0

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "a":
            self.links.append(attrs)
        elif tag == "main":
            self.mains.append(attrs)
        elif tag == "nav":
            self.navs += 1


def read(path):
    page = Page()
    page.feed(path.read_text(encoding="utf-8"))
    return page


class SkipLinkTests(unittest.TestCase):
    def test_pages_with_a_menu_start_with_a_skip_link_to_main(self):
        checked = 0
        for path in sorted(PUBLIC.rglob("*.html")):
            page = read(path)
            if not page.navs:
                continue  # redirect stubs and the join card have nothing to skip
            name = path.relative_to(PUBLIC).as_posix()
            self.assertEqual([m.get("id") for m in page.mains], ["main"], name)
            self.assertTrue(page.links, name)
            first = page.links[0]
            self.assertEqual((first.get("class"), first.get("href")), ("skip", "#main"), name)
            checked += 1
        self.assertGreater(checked, 40)

    def test_docs_stylesheet_shows_the_skip_link_on_focus(self):
        css = (PUBLIC / "docs" / "docs.css").read_text(encoding="utf-8")
        self.assertIn(".skip:focus", css)


if __name__ == "__main__":
    unittest.main()

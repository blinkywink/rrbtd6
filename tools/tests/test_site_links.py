"""The site's links lead somewhere: on every checked-in page under website/public, each link and
picture inside the site names a file that is there, each #part names an id on its page, and each
link into this repository on GitHub (tree/main or blob/main) names a path that exists in the
checkout. Every page says its language and every picture has alt text (empty for decoration).
Reads the checked-in pages only; nothing is fetched."""
from html import unescape
from html.parser import HTMLParser
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
PUBLIC = ROOT / "website" / "public"
REPO = re.compile(r"^https://github\.com/blinkywink/rrbtd6/(?:tree|blob)/main/([^#?]+)")
OUTSIDE = re.compile(r"^(?:[a-z][a-z0-9+.-]*:|//)", re.I)
# Links that point at no id on purpose: the Mods gallery's sheet closes by moving the #part away
# from the open sheet (its :target).
NO_ID = {("mod-gallery/index.html", "browse")}


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids, self.refs, self.images, self.lang = set(), [], [], None

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if attrs.get("id"):
            self.ids.add(attrs["id"])
        if tag == "html":
            self.lang = attrs.get("lang")
        if tag == "img":
            self.images.append(attrs)
        for key in ("href", "src"):
            if attrs.get(key):
                self.refs.append(attrs[key])


def pages():
    out = {}
    for path in sorted(PUBLIC.rglob("*.html")):
        page = Page()
        page.feed(path.read_text(encoding="utf-8"))
        out[path] = page
    return out


def target(page, ref):
    path = ref.split("#", 1)[0].split("?", 1)[0]
    if not path:
        return page
    found = PUBLIC / path.lstrip("/") if path.startswith("/") else page.parent / path
    found = found.resolve()
    return found / "index.html" if found.is_dir() else found


class SiteLinks(unittest.TestCase):
    def setUp(self):
        self.pages = pages()
        self.assertTrue(self.pages, "no pages under website/public")

    def test_links_inside_the_site_lead_to_a_file_and_an_id(self):
        problems = []
        for path, page in self.pages.items():
            name = path.relative_to(PUBLIC).as_posix()
            for ref in page.refs:
                if OUTSIDE.match(ref):
                    continue
                found = target(path, ref)
                if not found.is_file():
                    problems.append(f"{name}: {ref} (no such file)")
                    continue
                part = unescape(ref.split("#", 1)[1]) if "#" in ref else ""
                if part and found in self.pages and part not in self.pages[found].ids:
                    if (found.relative_to(PUBLIC).as_posix(), part) not in NO_ID:
                        problems.append(f"{name}: {ref} (no id {part!r} there)")
        self.assertEqual(problems, [])

    def test_links_into_the_repository_name_paths_that_exist(self):
        problems = set()
        for path, page in self.pages.items():
            for ref in page.refs:
                m = REPO.match(ref)
                if m and not (ROOT / m.group(1).rstrip("/")).exists():
                    problems.add(f"{path.relative_to(PUBLIC).as_posix()}: {ref}")
        self.assertEqual(sorted(problems), [])

    def test_pages_say_their_language_and_pictures_have_alt_text(self):
        problems = []
        for path, page in self.pages.items():
            name = path.relative_to(PUBLIC).as_posix()
            if not page.lang:
                problems.append(f"{name}: <html> has no lang")
            problems += [f"{name}: <img src={img.get('src')!r}> has no alt" for img in page.images if "alt" not in img]
        self.assertEqual(problems, [])

    def test_a_missing_page_or_id_is_found(self):
        page = Page()
        page.feed('<html lang="en"><a href="/no-such-page/">x</a><a href="#nowhere">y</a></html>')
        here = PUBLIC / "index.html"
        self.assertFalse(target(here, "/no-such-page/").is_file())
        self.assertNotIn("nowhere", page.ids)
        self.assertTrue(target(here, "/docs/").is_file())


if __name__ == "__main__":
    unittest.main()

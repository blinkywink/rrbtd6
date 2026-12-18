"""The Rust mod SDK's public API is documented and shown: every item of tools/modsdk-rs/src/lib.rs has a doc
comment, every function and method is called in a Rust sample on the docs site, and the "Rust SDK reference"
page (website/public/docs/sdk-reference/) lists them all. Every Rhai function the engine registers is named in
the mod guide.

The doc comments are also enforced by the compiler (`#![deny(missing_docs)]`, built by CI's mod-sdk job, which
compiles the samples too); this test runs without Rust and also covers the examples. Needs no game data.
"""
import html
from pathlib import Path
import re
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "website"))
import sdk_api  # noqa: E402
import build_docs  # noqa: E402

LIB = ROOT / "tools" / "modsdk-rs" / "src" / "lib.rs"
PAGE = ROOT / "website" / "public" / "docs" / "sdk-reference" / "index.html"


class SdkReference(unittest.TestCase):
    def setUp(self):
        self.items = sdk_api.items()

    def test_the_reader_finds_every_public_function(self):
        # Every `pub fn` line of lib.rs is an item, except the host's exports, the private panic module's and the
        # one `fields!` writes.
        found = {it["line"] for it in self.items if it["kind"] in ("fn", "method")}
        missed = []
        for no, line in enumerate(LIB.read_text(encoding="utf-8").split("\n"), 1):
            if re.match(r"\s*pub (const )?fn ", line) and 'extern "C"' not in line and no not in found \
                    and not re.match(r"\s*pub fn (record\(|\$name)", line):
                missed.append(f"{no}: {line.strip()}")
        self.assertEqual(missed, [], "lib.rs functions the reader skipped (website/sdk_api.py)")
        # And the modules the docs talk about are there.
        modules = {it["module"] for it in self.items}
        for m in ("", "ctx", "entity", "visual", "status", "input", "present::frame", "shader", "camera"):
            self.assertIn(m, modules)

    def test_every_item_has_a_doc_comment(self):
        bare = [sdk_api.qualified(it) for it in self.items if not it["doc"]]
        self.assertEqual(bare, [], "public SDK items without a /// comment")

    def test_every_function_is_called_in_a_docs_sample(self):
        samples = build_docs.RUST_BLOCKS
        calls = [it for it in self.items if it["kind"] in ("fn", "method", "macro")]
        self.assertGreater(len(calls), 150)
        unshown = [sdk_api.qualified(it) for it in calls if not sdk_api.shown(it, samples)]
        self.assertEqual(unshown, [], "SDK functions no docs sample calls: add them to an example in "
                                      "website/build_docs.py (SDK_EXAMPLES), then run python website/build_docs.py")

    def test_the_reference_page_lists_every_item(self):
        page = re.sub(r"(?s)<(script|style)\b.*?</\1>", "", PAGE.read_text(encoding="utf-8"))
        page = html.unescape(re.sub(r"<[^>]+>", " ", page))
        missing = [sdk_api.qualified(it) for it in self.items
                   if it["kind"] != "mod" and not re.search(rf"\b{re.escape(it['name'].rstrip('!'))}\b", page)]
        self.assertEqual(missing, [], "run python website/build_docs.py")

    def test_every_rhai_function_is_in_the_mod_guide(self):
        # The Rhai side of the same API: every function the engine registers for scripts is named in
        # mods/README.md or on the docs site (`test_*` ones are the host's own tests).
        names = set()
        for f in (ROOT / "renderer" / "src").glob("*.rs"):
            names |= set(re.findall(r'register_fn\("([A-Za-z_][A-Za-z0-9_]*)"', f.read_text(encoding="utf-8")))
        self.assertGreater(len(names), 40)
        guide = (ROOT / "mods" / "README.md").read_text(encoding="utf-8") + \
            (ROOT / "website" / "build_docs.py").read_text(encoding="utf-8")
        missing = sorted(n for n in names if not n.startswith("test_") and not re.search(rf"\b{n}\b", guide))
        self.assertEqual(missing, [], "Rhai functions with no mention in mods/README.md or the docs")

    def test_the_reader_handles_the_shapes_lib_rs_uses(self):
        src = '''
/// Root fn.
pub fn a(x: [u8; 4], f: impl FnOnce(&mut [u8]) -> u32) -> Option<&'static str> { let c = '{'; None }
/// A module.
pub mod m {
    /// Numbers.
    pub mod n { numbers!(
        /// One.
        one = ONE,
        /// Two.
        two = TWO); }
    /// A type.
    pub struct T<'a> { x: &'a str }
    impl<'a> T<'a> {
        /// A method.
        pub fn go(mut self, v: &'a str) -> Self { let s = "}}}"; self }
        fn private(&self) {}
    }
    impl core::fmt::Write for T<'_> { fn write_str(&mut self, s: &str) -> core::fmt::Result { Ok(()) } }
    pub(crate) fn hidden() {}
    /// A constant.
    pub const C: u32 = 1;
}
mod private { pub fn no() {} }
#[cfg(test)]
mod tests { pub fn no() {} }
/// After.
pub fn z() {}
'''
        with tempfile.TemporaryDirectory() as d:
            tmp = Path(d) / "lib.rs"
            tmp.write_text(src, encoding="utf-8")
            got = [(sdk_api.qualified(it), it["kind"], it["sig"]) for it in sdk_api.items(str(tmp))]
        self.assertEqual(got, [
            ("a", "fn", "fn a(x: [u8; 4], f: impl FnOnce(&mut [u8]) -> u32) -> Option<&'static str>"),
            ("m", "mod", ""),
            ("m::n", "mod", ""),
            ("m::n::one", "fn", "fn one() -> f64"),
            ("m::n::two", "fn", "fn two() -> f64"),
            ("m::T", "struct", ""),
            ("m::T::go", "method", "fn go(self, v: &'a str) -> Self"),
            ("m::C", "const", ""),
            ("z", "fn", "fn z()"),
        ])


if __name__ == "__main__":
    unittest.main()

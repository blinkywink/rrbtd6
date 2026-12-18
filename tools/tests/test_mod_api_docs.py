"""The mod API reference on the website (website/public/docs, built by website/build_docs.py) names
every part of the mod API in the code: each hook, Rhai function, helper, Wasm host import, script
command (op) and its fields, spec and its fields, and UI widget field. Reads the source and the
checked-in pages only, so a new hook or op without docs fails here."""
from pathlib import Path
import html
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "renderer" / "src"
DOCS = ROOT / "website" / "public" / "docs"


def read(path):
    return path.read_text(encoding="utf-8")


def code(path):
    """A Rust file up to its first test module."""
    return re.split(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*mod ", read(path))[0]


def docs_text():
    pages = sorted(DOCS.rglob("*.html"))
    assert pages, f"no pages under {DOCS}"
    return " ".join(html.unescape(re.sub(r"<[^>]+>", " ", read(p))) for p in pages)


def snake(name):
    return re.sub(r"(?<!^)([A-Z])", r"_\1", name).lower()


def api():
    """{kind: set of names} from the code."""
    out = {}
    add = lambda kind, names: out.setdefault(kind, set()).update(names)
    runtime = code(SRC / "mod_runtime.rs")
    for p in sorted(SRC.glob("mod*.rs")):
        # (Test-only registrations, e.g. #[cfg(test)] test_host_panic, aren't part of the API.)
        s = "\n".join(l for l in code(p).split("\n") if "#[cfg(test)]" not in l)
        add("Rhai function", re.findall(r'register_fn\(\s*"([A-Za-z_][A-Za-z0-9_]*)"', s))
        add("Rhai function", re.findall(r'\("([a-z0-9]+)",libm::', s))  # deterministic_math's list
        add("Wasm host import", re.findall(r'func_wrap\(\s*"rtd6(?:_present)?",\s*"([a-z_0-9]+)"', s))
    helpers = runtime[runtime.index("fn helper("):runtime.index("pub(crate) fn scoped_helpers")]
    add("helper", re.findall(r'^\s*"([a-z_]+)"=>', helpers, re.M))
    add("hook", re.findall(r"\"((?:on|before)_[a-z_]+)\"", code(SRC / "mod_events.rs")))
    add("hook", [h for h in re.findall(r"\"((?:on|before)_[a-z_]+)\"", runtime) if not h.endswith("_")])
    commands = code(SRC / "mod_commands.rs")
    blocks = re.findall(r"records! \{ (\w+), \w+, \w+;(.*?)\n\}", commands, re.S)
    assert blocks, "mod_commands.rs: no records! blocks found (did its layout change? update this test)"
    for block, body in blocks:
        for variant, fields in re.findall(r"^\s*\d+ (\w+) \{(.*?)\}\s*$", body, re.M | re.S):
            add(f"{block} op", [snake(variant)])
            add(f"{block} field ({snake(variant)})", re.findall(r"\d+ (\w+):", fields))
    widget = runtime[runtime.index("pub struct Widget"):]
    add("UI widget field", re.findall(r"pub ([a-z_]+):", widget[:widget.index("\n}")]))
    return out


class ModApiDocs(unittest.TestCase):
    def test_every_api_name_is_in_the_reference(self):
        found = api()
        for kind in ("Rhai function", "Wasm host import", "helper", "hook", "UI widget field"):
            self.assertTrue(found.get(kind), f"no {kind} found in the code: did its layout change? update this test")
        text = docs_text()
        missing = sorted(
            f"{kind}: {name}"
            for kind, names in found.items()
            for name in names
            if not re.search(r"(?<![A-Za-z0-9_])" + re.escape(name) + r"(?![A-Za-z0-9_])", text)
        )
        self.assertEqual(missing, [], "not in website/public/docs: document them in website/build_docs.py and rebuild")


if __name__ == "__main__":
    unittest.main()

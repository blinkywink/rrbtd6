"""Runs every Python sample on the mod docs pages against tools/modsdk.py, so a renamed or removed
SDK call shows up here and not on a modder's screen. (The docs' Rust samples have their own check,
tools/check_doc_snippets.py.)

A page's samples run in order and share their names, the way a reader builds on the one above. Most
are fragments, so each page starts with `mod` and `tower` already made, and the files a sample names
(scripts, Wasm modules, icons, baked models) get stand-ins in a temporary mod folder. Reads the
checked-in pages only; needs no game data.
"""
import html
import importlib.util
import os
from pathlib import Path
import re
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / "website" / "public" / "docs"
SAMPLE = re.compile(r'<pre class="code" data-lang="python"[^>]*>(.*?)</pre>', re.S)
FILE = re.compile(r'"([\w./-]+\.(?:rhai|wasm|png|glsl|json|obj))"')
MODEL = re.compile(r'model(?:\(|=)\s*"([A-Za-z0-9_-]+)"')
PNG = b"\x89PNG\r\n\x1a\n" + (13).to_bytes(4, "big") + b"IHDR" + (16).to_bytes(4, "big") * 2 + bytes(9)
WASM = b"\0asm\x01\0\0\0"

spec = importlib.util.spec_from_file_location("modsdk", ROOT / "tools" / "modsdk.py")
sdk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sdk)


def samples(page):
    """The page's Python samples as plain text, in page order."""
    return [html.unescape(re.sub(r"<[^>]+>", "", m)) for m in SAMPLE.findall(page)]


def stand_ins(folder, code):
    """The files `code` names, where the SDK looks for them: beside mod.py and under assets/."""
    for name in FILE.findall(code):
        data = PNG if name.endswith(".png") else WASM if name.endswith(".wasm") else b"fn on_new_game() {}\n"
        for path in (folder / name, folder / "assets" / name):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    for asset in MODEL.findall(code):
        meta = folder / "assets" / asset / "meta.json"
        meta.parent.mkdir(parents=True, exist_ok=True)
        meta.write_text("{}", encoding="utf-8")


def run_page(blocks, temp):
    """Runs one page's samples; returns (sample number, sample, error) for the first that fails."""
    folder = Path(temp) / "example"
    folder.mkdir()
    sdk.Mod.author_directory = folder
    os.chdir(folder)
    names = {k: v for k, v in vars(sdk).items() if not k.startswith("_")}
    names["mod"] = sdk.Mod("example", "Example", api_version=2)
    names["tower"] = names["mod"].tower("example-tower")
    for number, code in enumerate(blocks, 1):
        own = re.search(r'\bMod\(\s*"([^"]+)"', code)
        if own:  # a whole mod: its folder carries its ID, as the SDK asks
            folder = Path(temp) / own.group(1)
            folder.mkdir(exist_ok=True)
            sdk.Mod.author_directory = folder
            os.chdir(folder)
        stand_ins(folder, code)
        try:
            exec(compile(code, f"sample {number}", "exec"), names)
        except Exception as error:
            return number, code, f"{type(error).__name__}: {error}"
    return None


def check(blocks):
    home, author = os.getcwd(), sdk.Mod.author_directory
    try:
        with tempfile.TemporaryDirectory(prefix="rrbtd6-docs-samples-") as temp:
            try:
                return run_page(blocks, temp)
            finally:
                os.chdir(home)  # (Windows can't remove the folder we stand in)
    finally:
        sdk.Mod.author_directory = author


class DocsPythonSamples(unittest.TestCase):
    def test_every_python_sample_on_the_docs_pages_runs(self):
        count = 0
        for path in sorted(DOCS.rglob("index.html")):
            blocks = samples(path.read_text(encoding="utf-8"))
            count += len(blocks)
            failed = check(blocks)
            if failed:
                number, code, error = failed
                self.fail(f"docs/{path.parent.relative_to(DOCS).as_posix()}, Python sample {number}: {error}\n{code.strip()}")
        self.assertGreaterEqual(count, 30, "the docs pages' Python samples weren't found")

    def test_a_sample_using_a_call_the_sdk_lacks_is_caught(self):
        ok = 'bomb = mod.projectile("grenade", base_tower="BombShooter", damage=10)'
        self.assertIsNone(check([ok, "tower.upgrade(0, 2, projectile=bomb)"]))
        number, _, error = check([ok, 'mod.no_such_call("x")'])
        self.assertEqual(number, 2)
        self.assertIn("AttributeError", error)
        self.assertIn("TypeError", check(['mod.tower("t", "DartMonkey", "extra")'])[2])

    def test_samples_are_read_as_text(self):
        page = '<pre class="code" data-lang="python" data-doc-lang="wasm"><code><span class="k">x</span> = &quot;a&quot;</code></pre>'
        self.assertEqual(samples(page), ['x = "a"'])


if __name__ == "__main__":
    unittest.main()

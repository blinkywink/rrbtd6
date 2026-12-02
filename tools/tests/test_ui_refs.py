"""tools/ui_refs_check.py: the committed reference list matches the Rust UI code, and a synthetic
extraction's moved / missing nodes and sprites are reported (no game data needed)."""
import importlib.util
import io
import json
from contextlib import redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest

TOOLS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("ui_refs_check", TOOLS / "ui_refs_check.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

FOREGROUND = {"name": "CommonForeground", "children": [{"name": "Canvas", "children": [{"name": "ForegroundScreen", "children": [
    {"name": "ButtonsLayoutGroup", "children": [
        {"name": "ChangeHeroButton", "children": [{"name": "HeroIcon", "comps": [{"type": "Image", "sprite": "HeroIconQuincy"}]}]},
        {"name": "Perks", "children": [{"name": "PerksButton"}]}]},
    {"name": "Back", "comps": [{"type": "CommonPanel", "showBackButton": 1}]}]}]}]}

RUST = '''
const FORE: &str = "Canvas/ForegroundScreen";
const MODS_BUTTON_SPRITE:&str="MainMenuUiAtlas/CreateChallengeIcon";
fn draw(f: &mut Node) {
    for n in ["Back", "PerksButton"] {
        f.set_active(&format!("{FORE}/{n}"), false);
    }
    f.set_sprite(&format!("{FORE}/ChangeHeroButton/HeroIcon"), Some("HeroIconQuincy"));
    f.set_active("Canvas/ForegroundScreen/Friends", false);
    f.set_text("Label", "relative paths are not checked");
    let made = Node { name: "Mine".into() };
    f.set_active(&format!("{FORE}/Mine/Inner"), true);
}
#[cfg(test)]
mod tests {
    fn t(n: &Node) { n.find("Canvas/OnlyInATest"); }
}
'''


class UiRefs(unittest.TestCase):
    def test_committed_refs_match_the_rust_sources(self):
        if not check.SRC.is_dir():
            self.skipTest("no renderer sources (packaged tools)")
        # The release build rescans before packaging the tools (.github/workflows/release.yml), so
        # the committed list may lag the code; here the scan only has to work and cover every kind.
        committed = json.loads(check.REFS.read_text(encoding="utf-8"))
        scanned = json.loads(json.dumps(check.scan()))
        self.assertEqual(set(committed), set(scanned))
        self.assertTrue(all(scanned[kind] for kind in scanned), "the scan found no references of some kind")

    def test_moved_and_missing_nodes_and_sprites_are_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            (tmp / "src").mkdir()
            (tmp / "src" / "screen.rs").write_text(RUST, encoding="utf-8")
            data = tmp / "data"
            (data / "ui" / "prefabs").mkdir(parents=True)
            (data / "ui" / "prefabs" / "CommonForeground.json").write_text(json.dumps(FOREGROUND), encoding="utf-8")
            (data / "sprites" / "MainMenuUiAtlas").mkdir(parents=True)
            (data / "sprites" / "MenuChrome").mkdir(parents=True)
            (data / "sprites" / "MenuChrome" / "HeroIconQuincy.png").write_bytes(b"")
            refs = check.scan(tmp / "src")
            self.assertNotIn("Canvas/OnlyInATest", refs["paths"])
            result = check.check(refs, data)
            rows = {(kind, r[0], r[1]): r[2] for kind, rs in result.items() for r in rs}
            self.assertEqual(rows[("paths", "moved", "Canvas/ForegroundScreen/PerksButton")],
                             "Canvas/ForegroundScreen/ButtonsLayoutGroup/Perks/PerksButton")
            self.assertIn(("paths", "moved", "Canvas/ForegroundScreen/ChangeHeroButton/HeroIcon"), rows)
            self.assertIn(("paths", "missing", "Canvas/ForegroundScreen/Friends"), rows)
            self.assertIn(("sprites", "missing", "MainMenuUiAtlas/CreateChallengeIcon"), rows)
            # Found as written, relative, or under a node the code makes itself: not reported.
            reported = {r[2] for r in rows}
            for ok in ("Canvas/ForegroundScreen/Back", "Label", "Canvas/ForegroundScreen/Mine/Inner", "HeroIconQuincy"):
                self.assertNotIn(ok, reported)
            # The baseline hides known misses; only new ones fail.
            new, lines, fixed = check.report(result, {"paths": ["Canvas/ForegroundScreen/Friends"]}, False)
            self.assertEqual(new, 3)
            self.assertFalse(any("Friends" in line for line in lines))
            self.assertEqual(fixed, [])

    def test_setup_mode_never_fails(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(io.StringIO()) as out:
            self.assertEqual(check.main(["--data", tmp, "--warn"]), 0)
        self.assertIn("no extraction", out.getvalue())


if __name__ == "__main__":
    unittest.main()

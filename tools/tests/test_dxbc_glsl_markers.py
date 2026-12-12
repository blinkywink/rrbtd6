"""dxbc_glsl.py's generated programs carry the mod-shader hook markers (renderer/src/mod_shaders.rs,
docs/dev/research/mod-shaders.md 1.3): each once, in its stage, where the splicer expects it. A
program without them can never be swapped, so a generator change that drops one fails here."""
import re
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/assets"))
try:
    import lz4.block  # noqa: F401  (only for reading bundles; not needed to translate)
except ImportError:
    lz4 = types.ModuleType("lz4"); lz4.block = types.ModuleType("lz4.block")
    sys.modules["lz4"] = lz4; sys.modules["lz4.block"] = lz4.block
import dxbc_glsl  # noqa: E402

MARKER = re.compile(r"^\s*//\s*@rtd6-hook\s+(\w+)(?:\s+([A-Za-z_]\w*))?\s*$")
STAGE = {"vs": {"decl", "vertex_position", "vertex_out"}, "fs": {"decl", "fragment_color"}}

VS = """// Input signature:
// POSITION                 0   xyz         0     NONE   float   xyz
// TEXCOORD                 0   xy          1     NONE   float   xy
// Output signature:
// SV_POSITION              0   xyzw        0      POS   float   xyzw
// TEXCOORD                 0   xy          1     NONE   float   xy
vs_4_0
dcl_input v0.xyz
dcl_input v1.xy
dcl_output_siv o0.xyzw, position
dcl_output o1.xy
mov o0.xyzw, v0.xyzw
mov o1.xy, v1.xyxx
ret
"""
PS = """// Input signature:
// SV_POSITION              0   xyzw        0      POS   float
// TEXCOORD                 0   xy          1     NONE   float   xy
// Output signature:
// SV_Target                0   xyzw        0   TARGET   float   xyzw
ps_4_0
dcl_input_ps linear v1.xy
dcl_output o0.xyzw
mov o0.xyzw, v1.xyxx
ret
"""


def markers(src, stage):
    """(name, var, line index) of each marker; fails on a malformed, misplaced or repeated one."""
    found = []
    for i, line in enumerate(src.splitlines()):
        if "@rtd6-hook" not in line:
            continue
        m = MARKER.match(line)
        assert m, f"malformed marker {line!r}"
        assert m.group(1) in STAGE[stage], f"{m.group(1)} in the {stage} stage"
        assert m.group(1) not in [f[0] for f in found], f"{m.group(1)} twice"
        found.append((m.group(1), m.group(2), i))
    return found


def check(vs, fs):
    v = {n: (var, i) for n, var, i in markers(vs, "vs")}
    f = {n: (var, i) for n, var, i in markers(fs, "fs")}
    assert set(v) == STAGE["vs"] and set(f) == STAGE["fs"], (v, f)
    vl, fl = vs.splitlines(), fs.splitlines()
    # decl before the first function; vertex_position first in main; vertex_out last in main;
    # fragment_color right before the colour is written out.
    assert vl.index("void main() {") > v["decl"][1] and v["vertex_position"][1] == vl.index("void main() {") + 1
    assert v["vertex_position"][0] == "position" and vl[v["vertex_out"][1] + 1] == "}"
    assert f["decl"][1] < fl.index("void main() {")
    assert f["fragment_color"][0] == "o0" and fl[f["fragment_color"][1] + 1].strip() == "fragColor = o0;"


class MarkerTests(unittest.TestCase):
    def test_generated_programs_have_their_markers(self):
        vs, fs, *_ = dxbc_glsl.build(VS, PS)
        check(vs, fs)

    def test_extracted_programs_have_their_markers(self):
        """Programs extracted since the generator emits markers (older extractions have none)."""
        import json
        shaders = ROOT / "local_extracted" / "shaders"
        checked = 0
        for f in (sorted(shaders.glob("*.json")) if shaders.is_dir() else []):
            try:
                d = json.loads(f.read_text(encoding="utf-8"))
            except (ValueError, OSError):
                continue
            vs, fs = d.get("vs", ""), d.get("fs", "")
            if not isinstance(vs, str) or "@rtd6-hook" not in vs + fs:
                continue
            check(vs, fs)
            checked += 1
        if not checked:
            self.skipTest("no extracted programs with markers (extract again to check them)")


if __name__ == "__main__":
    unittest.main()

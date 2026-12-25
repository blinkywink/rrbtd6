# Tower Fusion: pick two towers, one absorbs the other. Rhai only, no Rust build.
# Build: python -I tools/modsdk.py build tools/mod_examples/fusion/mod.py --out tools/mod_examples/fusion/out/mod.json
import json
from pathlib import Path

mod = Mod("fusion", "Tower Fusion", api_version=2,
          description="A Fuse button: pick two towers and one absorbs the other. It stays one tower with one attack, "
                      "and every upgrade it absorbed changes that attack. Keep merging into a mega tower.")
mod.icon_file("icons/fuse.png")
mod.manifest["icon"] = "assets/icons/fuse.png"
mod.script("fusion", file="fusion.rhai", tick_interval=30)
mod.input(claim_keys=["Grave"], mouse_move=True)

# The game works out all 405 upgrades by itself. fusions.json adds the hand-made ones on top (a name,
# a shape, more shots), one to a line; `base` left out means any tower. mods/README.md, "Tower fusion".
mod.fusion(**json.loads((Path(__file__).parent / "fusions.json").read_text(encoding="utf-8")))

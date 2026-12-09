import json
from pathlib import Path

mod = Mod("stacking-poison", "Stacking Poison", api_version=2)
# (The status list is shared with the engine test: renderer/src/game/mod_status_tests.rs.)
mod.icon_file("icons/poison.png")
for status in json.loads((Path(__file__).parent / "statuses.json").read_text()):
    mod.status(status.pop("id"), **status)
mod.wasm_script("poison", file="target/wasm32-unknown-unknown/release/stacking_poison.wasm", tick_interval=60)

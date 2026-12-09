import json
from pathlib import Path

mod = Mod("war-drums", "War Drums", api_version=2)
# (The status list is shared with the engine test: renderer/src/game/mod_status_tests.rs.)
mod.icon_file("icons/drum.png")
for status in json.loads((Path(__file__).parent / "statuses.json").read_text()):
    mod.status(status.pop("id"), **status)
mod.wasm_script("drums", file="target/wasm32-unknown-unknown/release/war_drums.wasm", tick_interval=30)

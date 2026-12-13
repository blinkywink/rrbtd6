# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/versus-lanes/mod.py --out tools/mod_examples/versus-lanes/out/mod.json
# The Rhai twin (lanes.rhai, the same rules) is on the docs page: mod.script("lanes", file="lanes.rhai", tick_interval=60).
mod = Mod("versus-lanes", "Versus Lanes", api_version=2,
          description="Two players, a lane each (Party Parade for left/right or Twin Lanes for top/bottom in private co-op): "
                      "waves every 20 s, income every 6 s, send bloons to the other lane, 100 lives each.")
mod.wasm_script("lanes", file="target/wasm32-unknown-unknown/release/versus_lanes.wasm", tick_interval=60)
# Twin Lanes: the map. map/make_map.py bakes assets/twin-lanes/ (ground quad + preview.png) and writes the
# geometry (map/twin-lanes.json); run it again after changing the layout there. Track 0 is the top lane,
# track 1 the bottom one; a player's side is the one nearer their lane.
import json
mod.map("twin-lanes", "Twin Lanes", 0, "twin-lanes",
        json.loads((Mod.author_directory / "map" / "twin-lanes.json").read_text(encoding="utf-8")))

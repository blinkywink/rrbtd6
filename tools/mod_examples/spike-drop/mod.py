# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/spike-drop/mod.py --out tools/mod_examples/spike-drop/out/mod.json
mod = Mod("spike-drop", "Spike Drop", api_version=2,
          description="Press B with the mouse over the map to drop road spikes there (once a second per player).")
# Ten-pierce road spikes, from the Power.
mod.spawn_template("spikes", "RoadSpikes", pierce=10)
# B is this mod's (not the Heli Pilot hotkey); on_mouse also gets moves.
mod.input(claim_keys=["B"], mouse_move=True)
mod.wasm_script("drop", file="target/wasm32-unknown-unknown/release/spike_drop.wasm", tick_interval=60)

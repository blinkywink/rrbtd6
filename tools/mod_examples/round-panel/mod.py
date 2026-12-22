# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/round-panel/mod.py --out tools/mod_examples/round-panel/out/mod.json
# (or sh tools/mod_examples/build_all.sh round-panel, which does both).
mod = Mod("round-panel", "Round Panel", api_version=2,
          description="A small HUD panel on the left of the screen: bloons popped this round, in the whole game and "
                      "on the map now. Each player can hide or show their own copy. An example of a UI overlay: "
                      "see the comments in src/lib.rs.")
# tick_interval=30: on_tick runs twice a simulated second, often enough for a counter.
mod.wasm_script("panel", file="target/wasm32-unknown-unknown/release/round_panel.wasm", tick_interval=30)

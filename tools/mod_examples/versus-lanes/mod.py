# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/versus-lanes/mod.py --out tools/mod_examples/versus-lanes/out/mod.json
# The Rhai twin (lanes.rhai, the same rules) is on the docs page: mod.script("lanes", file="lanes.rhai", tick_interval=60).
mod = Mod("versus-lanes", "Versus Lanes", api_version=2,
          description="Two players, a lane each (play it on Infernal in a private co-op room): waves every 20 s, "
                      "income every 6 s, send bloons to the other lane, 100 lives each.")
mod.wasm_script("lanes", file="target/wasm32-unknown-unknown/release/versus_lanes.wasm", tick_interval=60)

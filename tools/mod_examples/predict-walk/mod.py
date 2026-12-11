# SPIKE (docs/dev/research/mod-presentation-layer.md): client-side prediction with a separate
# presentation module. W A S D walk a first-person eye around the map (look mode: the mouse
# looks). The presentation module (present/, every rendered frame on this machine) shows the walk
# at once and sends it to the sim module (sim/, lockstep) as messages; the sim applies exactly
# those, so confirming never moves the eye. Both share shared/ (movement and formats).
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/predict-walk/mod.py --out tools/mod_examples/predict-walk/out/mod.json
mod = Mod("predict-walk", "Predict Walk", api_version=2,
          description="Spike: W A S D walk a first-person eye, predicted locally every frame and sent to the simulation as messages.")
mod.input(claim_keys=["W", "A", "S", "D"])
mod.wasm_script("walk", file="target/wasm32-unknown-unknown/release/predict_walk_sim.wasm",
                present="target/wasm32-unknown-unknown/release/predict_walk_present.wasm", tick_interval=1)

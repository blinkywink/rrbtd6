# predict-walk (Rhai twin): tools/mod_examples/predict-walk with its sim script and its presentation module
# both written in Rhai (sim.rhai, present.rhai): no Rust build. W A S D walk a first-person eye around the
# map (look mode: the mouse looks); the presentation module shows the walk at once and sends it to the
# sim script as messages, which applies exactly those, so confirming never moves the eye.
# Build: python -I tools/modsdk.py build tools/mod_examples/predict-walk-rhai/mod.py --out tools/mod_examples/predict-walk-rhai/out/mod.json
# Enable one of predict-walk and predict-walk-rhai, not both (they claim the same keys and cameras).
mod = Mod("predict-walk-rhai", "Predict Walk (Rhai)", api_version=2,
          description="Spike: W A S D walk a first-person eye, predicted locally every frame and sent to the simulation as messages, all in Rhai.")
mod.input(claim_keys=["W", "A", "S", "D"])
mod.script("walk", file="sim.rhai", present="present.rhai", tick_interval=1)

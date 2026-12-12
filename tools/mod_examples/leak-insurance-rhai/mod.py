# Leak Insurance (Rhai twin): tools/mod_examples/leak-insurance with its sim script and its presentation
# module both written in Rhai (sim.rhai, present.rhai): no Rust build.
# Build: python -I tools/modsdk.py build tools/mod_examples/leak-insurance-rhai/mod.py --out tools/mod_examples/leak-insurance-rhai/out/mod.json
mod = Mod("leak-insurance-rhai", "Leak Insurance (Rhai)", api_version=2)
mod.script("insurance", file="sim.rhai", present="present.rhai", tick_interval=1)

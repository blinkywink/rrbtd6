mod = Mod("leak-insurance", "Leak Insurance", api_version=2)
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/leak-insurance/mod.py --out tools/mod_examples/leak-insurance/out/mod.json
mod.wasm_script("insurance", file="target/wasm32-unknown-unknown/release/leak_insurance.wasm",
                present="target/wasm32-unknown-unknown/release/leak_insurance_present.wasm", tick_interval=1)

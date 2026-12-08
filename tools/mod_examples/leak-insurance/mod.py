mod = Mod("leak-insurance", "Leak Insurance", api_version=2)
mod.wasm_script("insurance", file="target/wasm32-unknown-unknown/release/leak_insurance.wasm", tick_interval=1)

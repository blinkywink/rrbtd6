mod = Mod("wasm-shield", "Wasm Shield", api_version=2)
mod.wasm_script("shield", file="target/wasm32-unknown-unknown/release/wasm_shield.wasm")

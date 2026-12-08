mod = Mod("ricochet", "Ricochet", api_version=2)
mod.wasm_script("ricochet", file="target/wasm32-unknown-unknown/release/ricochet.wasm", tick_interval=1)

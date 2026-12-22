# The mod's manifest. Build the module first, then this (see README.md).
mod = Mod("{{project-name}}", "{{mod_name}}", api_version=2,
          description="What the mod does, in a sentence or two.")
# tick_interval: on_tick runs every 60 simulation steps (once a simulated second).
mod.wasm_script("main", file="target/wasm32-unknown-unknown/release/{{crate_name}}.wasm", tick_interval=60)

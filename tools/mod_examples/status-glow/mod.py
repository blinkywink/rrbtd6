# Status Glow (api_version 2): tower hits poison bloons, and the `sprites` shader makes poisoned
# bloons glow, pulsing faster with more stacks. The sim module (sim/) only poisons; the presentation
# module (present/, this machine, every frame) reads the poisoned bloons and writes the shader's data:
# the `glow` data texture (one texel per poisoned bloon, its index the look's `slot`) and the `Glow`
# uniform. Shader data is written only by a presentation module.
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/status-glow/mod.py --out tools/mod_examples/status-glow/out/mod.json
mod = Mod("status-glow", "Status Glow", api_version=2,
          description="Tower hits poison bloons; poisoned bloons glow and pulse with their stacks.")
mod.status("poison", on="bloon", duration=5.0, max_stacks=8, reapply="add_refresh", tick=1.0, tick_damage_per_stack=1)
mod.shader_hook("sprites", "shaders/glow.glsl", about="Poisoned bloons glow and pulse with their stacks.")
mod.shader_data("glow", 256, 1)
mod.shader_uniform("Glow")
mod.wasm_script("glow", file="target/wasm32-unknown-unknown/release/status_glow_sim.wasm",
                present="target/wasm32-unknown-unknown/release/status_glow_present.wasm", tick_interval=60)

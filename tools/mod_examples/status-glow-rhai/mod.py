# Status Glow (Rhai twin): tools/mod_examples/status-glow with its sim script and its presentation module
# both written in Rhai (sim.rhai, present.rhai): no Rust build. Same status, shader and glow.glsl.
# Build: python -I tools/modsdk.py build tools/mod_examples/status-glow-rhai/mod.py --out tools/mod_examples/status-glow-rhai/out/mod.json
# Enable one of status-glow and status-glow-rhai, not both (they declare the same shader hook).
mod = Mod("status-glow-rhai", "Status Glow (Rhai)", api_version=2,
          description="Status Glow written entirely in Rhai: tower hits poison bloons; poisoned bloons glow and pulse with their stacks.")
mod.status("poison", on="bloon", duration=5.0, max_stacks=8, reapply="add_refresh", tick=1.0, tick_damage_per_stack=1)
mod.shader_hook("sprites", "shaders/glow.glsl", about="Poisoned bloons glow and pulse with their stacks.")
mod.shader_data("glow", 256, 1)
mod.shader_uniform("Glow")
mod.script("glow", file="sim.rhai", present="present.rhai", tick_interval=60)

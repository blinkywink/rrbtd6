# Status Glow (api_version 2): tower hits poison bloons, and the `sprites` shader makes poisoned
# bloons glow, pulsing faster with more stacks. Script data reaches the shader through the `glow`
# data texture (one texel per poisoned bloon, its index the look's `slot`) and the `Glow` uniform.
# Build: python3 tools/modsdk.py build tools/mod_examples/status-glow/mod.py
mod = Mod("status-glow", "Status Glow", api_version=2,
          description="Tower hits poison bloons; poisoned bloons glow and pulse with their stacks.")
mod.status("poison", on="bloon", duration=5.0, max_stacks=8, reapply="add_refresh", tick=1.0, tick_damage_per_stack=1)
mod.shader_hook("sprites", "shaders/glow.glsl", about="Poisoned bloons glow and pulse with their stacks.")
mod.shader_data("glow", 256, 1)
mod.shader_uniform("Glow")
mod.script("glow", file="glow.rhai", tick_interval=6)

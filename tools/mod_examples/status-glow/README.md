# Status Glow

The spec's worked example (`docs/dev/research/mod-shaders.md` 7), in Rhai: tower hits poison
bloons; `glow.rhai` writes one texel per poisoned bloon into the `glow` data texture
(`shader_texel`, then one `shader_dirty`) and gives the bloon the same index as its look's `slot`;
`assets/shaders/glow.glsl` reads it with `glow_slot(rtd6_slot)` and pulses on the shader clock
(`rtd6_phase`), so the glow stops while paused and speeds up on fast forward. `Glow` is a uniform
set once in `on_new_game`. In Rust the same loop uses `rtd6::shader::Data` and `Look::slot`
(see the spec's section 7).

Build: `python3 tools/modsdk.py build tools/mod_examples/status-glow/mod.py`, put the folder
(named `status-glow`) in the Mods folder and switch it on.

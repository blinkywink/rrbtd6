# Status Glow

The shaders spec's worked example (`docs/dev/research/mod-shaders.md` 7), as a Wasm sim module plus a
presentation module. Tower hits poison bloons (`sim/`, the only game state). `present/` runs on every
machine each frame: it queries the poisoned bloons, writes one texel each into the `glow` data texture
(`shader::Data::texel`, one `flush`), gives the bloon the same index as its look's `slot`
(`frame::show(r, Look::new().slot(i))`) and sets the `Glow` uniform. `assets/shaders/glow.glsl` reads
it with `glow_slot(rtd6_slot)` and pulses on the shader clock (`rtd6_phase`), so the glow stops
while paused and speeds up on fast forward.

Shader data is written only by a presentation module, so nothing about the glow is in the lockstep
or the co-op checksum, and a machine can show it however it likes.

Build: `sh tools/mod_examples/build_all.sh status-glow`, put the `out` folder (named `status-glow`)
in the Mods folder and switch it on.

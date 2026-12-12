# Status Glow (Rhai twin)

`tools/mod_examples/status-glow` written entirely in Rhai: `sim.rhai` poisons bloons a tower hits (the
only game state), `present.rhai` runs every rendered frame on each machine, writes one texel of the
`glow` data texture per poisoned bloon (`shader_texel`), gives the bloon the same index as its look's
`slot` (`show(r, #{slot: i, seconds: 0.2})`) and sets the `Glow` uniform. Same status, shader and
`glow.glsl` as the Wasm original; nothing here is in the co-op checksum.

Difference from the Wasm original (a Rhai presentation module has 5,000 operations a frame): at most
24 bloons glow at a time (the 24 furthest along the track) where the Wasm one lights 256.

Build (no Rust needed): `sh tools/mod_examples/build_all.sh status-glow-rhai`, put the `out` folder in
the Mods folder. Enable this or `status-glow`, not both (the same shader hook).

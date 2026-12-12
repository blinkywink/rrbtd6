# Predict Walk (Rhai twin)

`tools/mod_examples/predict-walk` written entirely in Rhai. W A S D walk a first-person eye around the
map. `present.rhai` (every rendered frame, on each machine) turns each frame's keys and look into a
segment, shows the walk at once (the eye is the sim's confirmed position plus every segment the sim has
not applied yet) and sends the segments to `sim.rhai` as messages (`send`, about one per 1/60 s). The
sim script applies exactly those in `on_message` (untrusted bytes: malformed, old and repeated
messages change nothing; a per-player time budget caps a flood), publishes the positions and each
player's last applied message every step, and sends the sim camera, so confirming never moves the eye.

Differences from the Wasm original:

- A Rhai presentation module has 5,000 operations a frame, so each segment's step is worked out once,
  when the segment is made, and a frame only adds the stored steps up (the Wasm one re-advances every
  pending segment each frame).
- The movement is the same polynomial `sin` (pure arithmetic, the same bits on every machine) written
  once in each file; there is no shared crate in Rhai, so `psin`, `velocity` and `moves` are copied
  between `sim.rhai` and `present.rhai` and must be kept identical.
- Messages carry dt and yaw as f64 (17 bytes a segment, at most 14 a message) where the Wasm ones carry
  f32 (9 bytes, 28 a message): Rhai blobs read and write f64 directly.

Build (no Rust needed): `sh tools/mod_examples/build_all.sh predict-walk-rhai`. Enable this or
`predict-walk`, not both (the same keys and cameras).

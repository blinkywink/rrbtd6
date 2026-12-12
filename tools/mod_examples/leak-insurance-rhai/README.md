# Leak Insurance (Rhai twin)

`tools/mod_examples/leak-insurance` written entirely in Rhai: `sim.rhai` banks a point per 20 tower pops
(up to 10), spends points on leaks before they cost lives, caps a leak at 10 lives and pays $25 per
leaked bloon, and `publish`es `[points, pops, pops per point]` as a blob; `present.rhai` shows that as
one line of screen text (`overlay_text`) every frame on each machine. Nothing in the presentation
module is in the co-op checksum.

Same behaviour as the Wasm original, no differences (the line is a few operations a frame). Build (no
Rust needed): `sh tools/mod_examples/build_all.sh leak-insurance-rhai`. Enable this or `leak-insurance`,
not both (two caps and two payouts).

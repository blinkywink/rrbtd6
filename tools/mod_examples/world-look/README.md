# World Look

A shader-only mod (`api_version: 2`) using the world targets: `map` and `models` share an
evening grade (`dusk.glsl`), `particles` get warmer and sway (`embers.glsl`, vertex hook
`sway.glsl`; `#if RTD6_BLEND == 1` leaves additive effects alone), and `post` darkens the edges of
the finished world view (`vignette.glsl`; the HUD is never post-processed).

Build: `python3 tools/modsdk.py build tools/mod_examples/world-look/mod.py`, put the folder (named
`world-look`) in the Mods folder and switch it on. See `mods/README.md`, Shaders.

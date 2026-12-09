# Sprite Tint

A shader-only mod (`api_version: 2`): `assets/shaders/tint.glsl` is a `sprites` fragment hook that
makes bloons, projectiles and effects warmer and darker towards the map's edges. No scripts.

Build: `python3 tools/modsdk.py build tools/mod_examples/sprite-tint/mod.py`, then put the folder
(named `sprite-tint`) in the Mods folder, switch it on, and switch on **Allow its shaders** on its
page: a mod's shaders stay off until the player allows them. See `mods/README.md`, Shaders.

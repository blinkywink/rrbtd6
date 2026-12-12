# Sprite Tint

A shader-only mod (`api_version: 2`): `assets/shaders/tint.glsl` is a `sprites` fragment hook that
makes bloons, projectiles and effects warmer and darker towards the map's edges. No scripts.

Build: `python3 tools/modsdk.py build tools/mod_examples/sprite-tint/mod.py`, then put the folder
(named `sprite-tint`) in the Mods folder and switch it on: its shaders draw with the mod (the
player can turn them off on its page, "Use its shaders"). See `mods/README.md`, Shaders.

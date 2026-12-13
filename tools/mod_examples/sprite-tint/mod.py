# A shader-only mod (api_version 2): a hook on the `sprites` target, no scripts.
# Build: python3 tools/modsdk.py build tools/mod_examples/sprite-tint/mod.py
mod = Mod("sprite-tint", "Sprite Tint", api_version=2,
          description="Bloons, projectiles and effects look warmer, and darker near the map's edges.")
mod.shader_hook("sprites", "shaders/tint.glsl",
                about="Tints the game's sprites warm and darkens them towards the edges of the map.")

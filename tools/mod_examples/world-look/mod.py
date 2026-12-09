# A shader-only mod (api_version 2) using every world target: an evening grade on the map and
# models, warmer effects that sway, and a vignette on the finished world view.
# Build: python3 tools/modsdk.py build tools/mod_examples/world-look/mod.py
mod = Mod("world-look", "World Look", api_version=2,
          description="An evening grade on the map and monkeys, warmer effects, and a vignette.")
mod.shader_hook("map", "shaders/dusk.glsl")
mod.shader_hook("models", "shaders/dusk.glsl")
mod.shader_hook("particles", "shaders/embers.glsl", vertex="shaders/sway.glsl")
mod.shader_hook("post", "shaders/vignette.glsl",
                about="Evening colours on the map and monkeys, warmer effects, and darker screen edges.")

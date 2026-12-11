# First Person (Rhai): the Rhai twin of tools/mod_examples/first-person (same rules, art and
# shader), for comparing the Rhai and Wasm script engines. Enable one of the two, not both (they
# claim the same keys and cameras).
# Build: python3 tools/modsdk.py build tools/mod_examples/first-person-rhai/mod.py
mod = Mod("first-person-rhai", "First Person (Rhai)", api_version=2,
          description="The Rhai version of First Person, for comparing script engines: play Bloons from a monkey's eye, "
                      "Minecraft style. W A S D walk, Left Ctrl sprints, Space jumps; right click places, left click mines; "
                      "blocks on the track are road spikes worth their price; E frees the mouse; F the normal camera.")
for block in ("grass", "dirt", "stone", "planks", "log", "brick", "glass", "gold"):
    mod.model(f"block_{block}")
for stage in (1, 2):
    mod.model(f"crack_{stage}")
for n in range(4):
    mod.model(f"player_{n}")
mod.shader_hook("models", "shaders/glass.glsl")
mod.shader_uniform("Look")
mod.spawn_template("spikes", "RoadSpikes", pierce=1, pierce_sprites=[], display="#empty")
mod.input(claim_keys=["W", "A", "S", "D", "E", "F", "Space"], claim_mouse=["right", "middle"], mouse_move=True)
mod.script("eye", file="eye.rhai", tick_interval=1)

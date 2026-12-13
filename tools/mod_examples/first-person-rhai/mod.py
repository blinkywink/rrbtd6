# First Person (Rhai presentation): the twin of tools/mod_examples/first-person (same rules, art and
# shader) with its presentation module written in Rhai (present.rhai) instead of Wasm, for
# comparing the two engines' presentation modules. The sim module is the same Rust source as
# ../first-person/sim, built here with its `twin` feature (it only changes the prop assets' mod id). A Rhai
# sim script cannot have a presentation module: it has no `publish` / `to_present`. Enable one of the two,
# not both (they claim the same keys and cameras).
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
#   python -I tools/modsdk.py build tools/mod_examples/first-person-rhai/mod.py --out tools/mod_examples/first-person-rhai/out/mod.json
mod = Mod("first-person-rhai", "First Person (Rhai)", api_version=2,
          description="First Person with its presentation module in Rhai, for comparing script engines: play Bloons from a monkey's eye, "
                      "Minecraft style. W A S D walk, Left Ctrl sprints, Space jumps; right click places, left click mines; "
                      "1-8 or the wheel pick a block; blocks on the track are road spikes worth their price; E frees the mouse; F the normal camera.")
for block in ("grass", "dirt", "stone", "planks", "log", "brick", "glass", "gold"):
    mod.model(f"block_{block}")
mod.model("select")
for stage in (1, 2):
    mod.model(f"crack_{stage}")
for n in range(4):
    mod.model(f"player_{n}")
mod.shader_hook("models", "shaders/glass.glsl")
mod.shader_uniform("Look")
mod.spawn_template("spikes", "RoadSpikes", pierce=1, pierce_sprites=[], display="#empty")
mod.input(claim_keys=["W", "A", "S", "D", "E", "F", "Space"], claim_mouse=["right", "middle"])
mod.wasm_script("eye", file="target/wasm32-unknown-unknown/release/first_person_rhai_sim.wasm", tick_interval=1,
                present="present.rhai")

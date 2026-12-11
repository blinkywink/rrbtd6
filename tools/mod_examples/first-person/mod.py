# First Person (api_version 2): Bloons from the player's eye, Minecraft style. The game draws the
# world with the mod camera (look mode: the mouse turns the view; the pointer is locked so clicks
# land on the crosshair). Walk, sprint, jump, place blocks (props: assets/block_*, made by
# blocks/make.py) from a hotbar; E frees the mouse for the game's shop. One body per co-op player. The Wasm script (src/lib.rs) is the
# player: input, physics, blocks, placing, the camera, the hotbar.
# Build: cargo build --release --target wasm32-unknown-unknown (add --features selftest for the
# self test), copy the module to eye.wasm, then
#   python3 tools/modsdk.py build tools/mod_examples/first-person/mod.py
mod = Mod("first-person", "First Person", api_version=2,
          description="Play Bloons from a monkey's eye, Minecraft style, alone or in co-op. The mouse looks; W A S D walk, "
                      "Left Ctrl sprints, Space jumps. Right click places the hotbar block: grass $1, dirt $2, stone $5, planks $10, log $25, brick $50, glass $100, gold $200. A block on the track is a road spike: it pops a layer off as many bloons as it cost (not lead), cracking, then breaks. Mining a block gives back what's left of it. F switches to the normal camera and back. 1-8 "
                      "or the wheel pick a block. E frees the mouse to buy towers from the shop; E again takes it back. Up to "
                      "256 blocks. Glass is see-through and gold shines.")
for block in ("grass", "dirt", "stone", "planks", "log", "brick", "glass", "gold"):
    mod.model(f"block_{block}")   # checks the baked model is there; props use it by name
for stage in (1, 2):
    mod.model(f"crack_{stage}")   # light and heavy cracks, drawn over a worn block
for n in range(4):
    mod.model(f"player_{n}")      # a co-op player's body (player/make.py), shirt colour by slot
# Glass: every model pixel whose texture alpha is the glass mark (about half) is skipped in a
# checkerboard, so glass reads as see-through. Gold (its mark: alpha 200) gets a sun highlight. (A models hook runs for every 3D model; others draw
# as usual unless their texture is half transparent there too.)
mod.shader_hook("models", "shaders/glass.glsl")
mod.shader_uniform("Look")   # the view (yaw, pitch, tan half fov) for gold's shine
# Under each ground block (src/lib.rs spikes), hidden inside it: no spike pictures, and the
# display "#empty" (the game's empty placeholder: with no display at all, a still area projectile
# is drawn as a burst when made).
mod.spawn_template("spikes", "RoadSpikes", pierce=1, pierce_sprites=[], display="#empty")   # pierce: set per block
mod.input(claim_keys=["W", "A", "S", "D", "E", "F", "Space"], claim_mouse=["right", "middle"], mouse_move=True)
mod.wasm_script("eye", file="eye.wasm", tick_interval=1)

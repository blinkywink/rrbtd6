# First Person (api_version 2): Bloons from the player's eye, Minecraft style. The game draws the
# world with the mod camera (look mode: the mouse turns the view; the pointer is locked so clicks
# land on the crosshair). Walk, sprint, jump, place blocks (props: assets/block_*, made by
# blocks/make.py) from a hotbar; E frees the mouse for the game's shop. One body per co-op player.
# Two Wasm modules (presentation layer, mods/README.md): the sim module (sim/, lockstep) owns the
# game state (the players' positions, blocks, road spikes, cash) and the camera's settings; the
# presentation module (present/, each machine every frame) predicts this player's walk and puts the
# eye there, locks the pointer, draws the hotbar and crosshair text, sets the glass shader's view
# and tells the sim the walk as messages. Both share shared/ (the rules and wire formats).
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
#   python -I tools/modsdk.py build tools/mod_examples/first-person/mod.py --out tools/mod_examples/first-person/out/mod.json
mod = Mod("first-person", "First Person", api_version=2,
          description="Play Bloons from a monkey's eye, Minecraft style, alone or in co-op. The mouse looks; W A S D walk, "
                      "Left Ctrl sprints, Space jumps. Right click places the hotbar block: grass $1, dirt $2, stone $5, planks $10, log $25, brick $50, glass $100, gold $200. A block on the track is a road spike: it pops a layer off as many bloons as it cost (not lead), cracking, then breaks. Mining a block gives back what's left of it. F switches to the normal camera and back. 1-8 "
                      "or the wheel pick a block. E frees the mouse to buy towers from the shop; E again takes it back. Up to "
                      "250 blocks. Glass is see-through and gold shines.")
for block in ("grass", "dirt", "stone", "planks", "log", "brick", "glass", "gold"):
    mod.model(f"block_{block}")   # checks the baked model is there; props use it by name
mod.model("select")           # the frame on the block in sight (a presentation prop; blocks/make.py)
for stage in (1, 2):
    mod.model(f"crack_{stage}")   # light and heavy cracks, drawn over a worn block
for n in range(4):
    mod.model(f"player_{n}")      # a co-op player's body (player/make.py), shirt colour by slot
# Glass: every model pixel whose texture alpha is the glass mark (about half) is skipped in a
# checkerboard, so glass reads as see-through. Gold (its mark: alpha 200) gets a sun highlight. (A models hook runs for every 3D model; others draw
# as usual unless their texture is half transparent there too.)
mod.shader_hook("models", "shaders/glass.glsl")
mod.shader_uniform("Look")   # the view (yaw, pitch, tan half fov) for gold's shine; the presentation module sets it
# Under each ground block (sim/src/lib.rs spikes), hidden inside it: no spike pictures, and the
# display "#empty" (the game's empty placeholder: with no display at all, a still area projectile
# is drawn as a burst when made).
mod.spawn_template("spikes", "RoadSpikes", pierce=1, pierce_sprites=[], display="#empty")   # pierce: set per block
# (Clicks and the wheel are the sim's input events; the keys are read live by the presentation module.)
mod.input(claim_keys=["W", "A", "S", "D", "E", "F", "Space"], claim_mouse=["right", "middle"])
mod.wasm_script("eye", file="target/wasm32-unknown-unknown/release/first_person_sim.wasm", tick_interval=1,
                present="target/wasm32-unknown-unknown/release/first_person_present.wasm")

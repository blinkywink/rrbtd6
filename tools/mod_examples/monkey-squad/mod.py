# Monkey Squad: a survivors mode on an island of its own. One tower walks, bloons come from every
# side, level ups are a choice of three cards. README.md says how to play it and what's what.
# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/monkey-squad/mod.py --out tools/mod_examples/monkey-squad/out/mod.json
import runpy
import shutil

mod = Mod("monkey-squad", "Monkey Squad", api_version=2, version="0.1",
          description="A survivors mode: pick any monkey and walk it around a big island while bloons come from every side. "
                      "Level up to add monkeys that follow you, or to give yours real upgrades. Play the Monkey Squad map in Squad mode.")
# The island and its things, drawn by a script: map/make_map.py writes assets/ (they aren't in the repository).
island = runpy.run_path(str(Mod.author_directory / "map" / "make_map.py"))
island["main"]()
for asset in ("crate", "cart", "puff"): mod.model(asset)
mod.map("island", "Monkey Squad", 1, "island", island["map_data"]())

mod.wasm_script("squad", file="target/wasm32-unknown-unknown/release/monkey_squad.wasm", tick_interval=1)
mod.input(claim_keys=["W", "A", "S", "D", "Up", "Left", "Down", "Right", "1", "2", "3", "R"], claim_mouse=["right"], mouse_move=True,
          stick_keys=["W", "A", "S", "D"])

# The boss: a BAD with less health, that comes apart into MOABs. It and the BFB are quicker than the game's, which nobody
# on foot would ever meet.
boss = mod.bloon("boss", base="Bad", maxHealth=9000, speed=20, children=["Moab"] * 4)
mod.bloon("bfb", base="Bfb", speed=20)
# The rounds only keep the time (farms, end of round effects, the last one's Victory): 45 seconds in, a bell, which
# the script takes away at once, and in the last round the boss. The bloons that matter are the script's (src/kinds.rs).
bell = mod.bloon("bell", base="Red", children=[])
ROUNDS = 18
rounds = f"{mod.id}-rounds"
mod.manifest["content"].append(dict(op="round_set", id=rounds, base="DefaultRoundSet"))
for r in range(ROUNDS):
    last = r == ROUNDS - 1
    mod.set(f"/round_sets/{rounds}/{r}", [{"bloon": boss if last else bell, "count": 1, "start": 2 if last else 45, "duration": 0}])
lives = mod.setting("squad_lives", "Lives", default=150, min=50, max=500, step=50, description="How many lives a Squad match starts with.")
mod.mode("Squad", base="Medium", round_set=rounds, end_round=ROUNDS, lives=lives, cash=200)

# out/ is the whole mod: copy what's in it to mods/monkey-squad/ next to the game.
shutil.copytree(Mod.author_directory / "assets", Mod.author_directory / "out" / "assets", dirs_exist_ok=True)

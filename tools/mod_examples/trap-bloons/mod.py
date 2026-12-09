# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/trap-bloons/mod.py --out tools/mod_examples/trap-bloons/out/mod.json
mod = Mod("trap-bloons", "Trap Bloons", api_version=2,
          description="Spike Bloons leave road spikes where they pop; Bomb Bloons explode like a bomb. Both join rounds 3 to 8.")
# Single-layer bloons (no children), a little tougher than their base.
spike = mod.bloon("SpikeBloon", base="Pink", children=[], maxHealth=2)
bomb = mod.bloon("BombBloon", base="Yellow", children=[], maxHealth=3)
# Templates the script spawns: a five-pierce road spike pile, and the Bomb Shooter's explosion.
mod.spawn_template("spikes", "RoadSpikes", pierce=5)
mod.spawn_template("bomb", "/tower_tiers/BombShooter/tiers/000/attacks/0/weapons/0/projectile/on_contact/0/projectile")
for r in range(2, 8):
    mod.insert(f"/rounds/{r}", 0, dict(bloon=spike, count=3, start=1.0, duration=3.0))
    mod.insert(f"/rounds/{r}", 0, dict(bloon=bomb, count=2, start=4.0, duration=2.0))
mod.wasm_script("traps", file="target/wasm32-unknown-unknown/release/trap_bloons.wasm", tick_interval=60)

# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/orbit-camera/mod.py --out tools/mod_examples/orbit-camera/out/mod.json
mod = Mod("orbit-camera", "Orbit Camera", api_version=2,
          description="Press C: an orbit around the map, then a mouse look from the map's edge (pointer locked), then the normal view.")
# C is this mod's (no game hotkey while it's loaded).
mod.input(claim_keys=["C"])
mod.wasm_script("orbit", file="target/wasm32-unknown-unknown/release/orbit_camera.wasm", tick_interval=1)

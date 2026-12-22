# Build: cargo build --release --target wasm32-unknown-unknown (here), then
# python -I tools/modsdk.py build tools/mod_examples/pop-bounty/mod.py --out tools/mod_examples/pop-bounty/out/mod.json
mod = Mod("pop-bounty", "Pop Bounty", api_version=2,
          description="Each player earns $1 for every 10 bloons their own towers pop in a round, paid when the round ends. "
                      "Written to be co-op safe: see the comments in src/lib.rs.")
mod.wasm_script("bounty", file="target/wasm32-unknown-unknown/release/pop_bounty.wasm", tick_interval=60)

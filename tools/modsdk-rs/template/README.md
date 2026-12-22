# {{mod_name}}

A RustTD6 mod written in Rust, compiled to WebAssembly.

## Build

You need Rust with the Wasm target (`rustup target add wasm32-unknown-unknown`), Python 3.10 or
newer, and a RustTD6 checkout for `tools/modsdk.py`:

```sh
cargo build --release --target wasm32-unknown-unknown
python <path to RustTD6>/tools/modsdk.py build mod.py --out <your game>/mods/{{project-name}}/mod.json
```

The mod must sit in a folder named after its ID (`{{project-name}}`). In the game, press Reload Mods,
switch it on and start a new match.

## Where next

- `src/lib.rs`: the hooks. Each is an exported function named after a game event.
- The mod docs: <https://rusttd6.com/docs/wasm/> (WebAssembly mods) and the
  [examples](https://github.com/blinkywink/rrbtd6/tree/main/tools/mod_examples).

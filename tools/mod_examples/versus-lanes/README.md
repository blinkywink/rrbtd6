# Versus Lanes (and its map, Twin Lanes)

A two-player versus mod (`src/lib.rs`, Rhai twin `lanes.rhai`) with its own original map, **Twin Lanes**:
two mirrored wavy tracks (track 0 the top lane, track 1 the bottom one, both running left to right),
10 units wide, with an unplaceable stone strip between them. Each player's side is the one nearer
their lane. Nothing in the map comes from the game.

## Build

    RTD6_WASM_TOOLCHAIN=<dir with rustup/ and cargo/> sh tools/mod_examples/build_all.sh versus-lanes

`map/make_map.py` (Python standard library only, deterministic) writes `map/twin-lanes.json` (the map's
`data`) and `assets/twin-lanes/` (`meta.json`, `verts.bin`, `idx.bin`: one ground quad;
`preview.png`: the drawn ground, which is its texture and the 2D view's terrain). The generated files
are committed (small, original); run the script again after changing the layout in it, then rebuild.
`mod.py` adds the map with `mod.map("twin-lanes", "Twin Lanes", 0, "twin-lanes", <data>)`.

## Play it locally

The mod folder is the example folder with the built manifest as `mod.json`:

    mkdir -p <install>/mods/versus-lanes
    cp -R tools/mod_examples/versus-lanes/assets <install>/mods/versus-lanes/assets
    cp tools/mod_examples/versus-lanes/out/mod.json <install>/mods/versus-lanes/
    cp tools/mod_examples/versus-lanes/out/assets/scripts/lanes.wasm <install>/mods/versus-lanes/assets/scripts/

Enable "Versus Lanes" on the Mods screen, open a private co-op room and pick **Twin Lanes** in the map
list (under Beginner), then start with a second player. For a quick local room:
`RRBTD6_COOP_HOST=1 RRBTD6_COOP_MODS=versus-lanes RRBTD6_COOP_MAP=versus-lanes-twin-lanes` before launching.

Verified by host tests only (`cargo test --bin btd6-game -- twin_lanes`: the map is in the catalogue, its
placement and a whole match on it). Nobody has seen the map rendered in a window yet.

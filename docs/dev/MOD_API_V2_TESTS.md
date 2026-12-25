# The mod API v2 test suite

One command runs everything that checks the mod API, with no skips:

```
sh tools/mod_api_tests.sh          # builds every example, then the 4 parts below
sh tools/mod_api_tests.sh --quick  # only the host tests that need no extracted data and no builds
```

On Windows without `sh`: `powershell -ExecutionPolicy Bypass -File tools\mod_api_tests.ps1` (`-Quick` for
the quick run) and `tools\mod_examples\build_all.ps1`; they run the same steps.

It needs a Rust toolchain with the `wasm32-unknown-unknown` target (`RTD6_WASM_TOOLCHAIN=<dir with
rustup/ and cargo/>` points `tools/mod_examples/build_all.sh` at another one) and, for the full run, the
game data extracted into `local_extracted/` (the tests that play real games compile a mod into
`game.json` and run the sim). An example that is not built **fails** its test with the command that
builds it (`sh tools/mod_examples/build_all.sh <example>`); before 2026-12-11 four of them only printed
"skipped" and passed, which hid that orbit-camera and predict-walk no longer ran against the current SDK (the
command wire refused the camera's `mode`; fixed in `mod_wire`).

| Part | Command | What it checks |
|---|---|---|
| 1 Examples | `tools/mod_examples/build_all.sh` | every example under `tools/mod_examples` builds against the current Rust SDK (`tools/modsdk-rs`) and bakes its manifest with `tools/modsdk.py` |
| 2 Rust SDK | `cargo test --manifest-path tools/modsdk-rs/Cargo.toml` | the SDK natively: the ABI header against the host's linker, the typed command builders, the presentation block, shader data |
| 3 Python SDK | `python3 -I tools/tests/test_modsdk.py` | the authoring helpers' manifest output |
| 4 Host | `cargo test --bin btd6-game mod -- --include-ignored --skip <timings>` | everything below |

Timings, probes and one-off prints (`mod_bench`, `*_cost`, `sim_only_mod_digest`, ...) are
`#[ignore]`d and run on their own: `cargo test --release --bin btd6-game <name> -- --ignored --nocapture`.

## What the host tests cover, by API feature

| Feature | Tests (module::file) | Examples that exercise it |
|---|---|---|
| Manifest, content ops, limits, schema | `modding`, `mod_schema` (field rows read and write back, same game as the queue), `mod_commands`, `mod_wire` (the Wasm command wire) | all |
| Wasm host: ABI, fuel, hashing, tables refused, command buffer | `mod_wasm` (16) | wasm-shield |
| Entities: references, get / set, data slots, timers, queries, damage, interception | `game::mod_entity_tests`, `mod_refs`, `mod_helpers`, `mod_runtime` | ricochet |
| Events: one path per lifecycle, causes, layers, leaks, shields, properties | `game::mod_event_tests` | leak-insurance |
| Statuses: stacks, modifiers, per stack, towers, inheritance | `game::mod_status_tests`, `mod_status` | stacking-poison, war-drums, status-glow |
| Visuals: tints, icons, bars, effects, floating text; never reach the sim | `game::mod_status_tests::mod_visuals_never_reach_the_simulation`, `mod_visual` | status-glow, first-person |
| Projectiles: templates, caps, road spikes, mod credit | `game::mod_spawn_tests` | trap-bloons, spike-drop, first-person |
| Input: keys, mouse, claims, load order, co-op agreement | `game::mod_input_tests`, `mod_input` | spike-drop, orbit-camera, predict-walk, first-person |
| Camera: look mode, pointer lock, blending, picking | `mod_camera`, `game::mod_input_tests` | orbit-camera, predict-walk, first-person |
| Shaders: hooks, GLSL checks, data textures, uniforms, slots | `mod_shaders` (20) | sprite-tint, world-look, status-glow, first-person |
| Presentation layer: the block interface, validation, Rhai and Wasm modules, messages both ways, camera, shader data single writer, the checksum never changes | `mod_present` (20: includes the presentation `spawn_effect` / `prop` / `remove_prop`: decode, validation, caps, Rhai twins, own namespace), `game::mod_input_tests` (predict-walk, message order), `game::mod_example_tests` (including a Rhai sim script with a Rhai presentation module: `publish`, `to_present`, checksum unchanged), `game::mod_first_person_tests` (effect and selection prop appear, per machine, checksum unchanged) | predict-walk, status-glow, leak-insurance, first-person |
| Players, versus, end_match, per-player UI / picks, lanes | `game::mod_versus_tests` (25) | versus-lanes |
| Heroes and crosspaths: levels, abilities, hero_xp, upgrade_tower | `mod_runtime`, `game::mod_versus_tests` | (none yet: see gaps) |
| UI: widgets, popups, map picks | `mod_runtime`, `game::mod_versus_tests`, `frontend` | versus-lanes |
| Co-op: every mod runs on every peer with the same checksum | the `*_coop_peers_agree`, `*_agree_in_order` tests, `Replica` pairs | spike-drop, predict-walk, versus-lanes, first-person |
| Package, catalogue, icons, Mods screen | `mod_package`, `mod_catalog`, `mod_icon`, `mod_browser`, `frontend` | |

## The examples

Every example is built by `build_all.sh` and is the subject of at least one host test. The ones with a
presentation module follow the rules in `mods/README.md` ("Presentation layer"): the sim module owns
the game state, the presentation module everything a machine shows by itself.

| Example | Sim module | Presentation module | Tested in |
|---|---|---|---|
| wasm-shield | Wasm | | `mod_wasm` |
| ricochet, stacking-poison, war-drums, trap-bloons | Wasm | | `mod_entity_tests`, `mod_status_tests`, `mod_spawn_tests` |
| leak-insurance | Wasm (`publish`es the points) | Wasm (screen text) | `mod_event_tests`, `mod_example_tests` |
| status-glow | Wasm | Wasm (shader data, uniform, slots) | `mod_example_tests` |
| predict-walk | Wasm | Wasm (predicted walk, messages) | `mod_input_tests` |
| leak-insurance-rhai, status-glow-rhai | Rhai (`publish`, `on_hit`, `before_leak`) | Rhai (screen text; shader data, uniform, slots; at most 24 glowing bloons) | `mod_example_tests` |
| predict-walk-rhai | Rhai (`on_message`, `publish`, camera commands) | Rhai (predicted walk, messages; each segment's step stored once for the 5,000-op budget) | `mod_input_tests` |
| fusion | Rhai (`fuse_towers`, `pick_map`, keys and mouse) | | `fusion_mod_tests` (made-up towers, no game data) |
| first-person | Wasm | Wasm | `mod_first_person_tests` |
| first-person-rhai | Wasm | Rhai | `mod_first_person_tests` |
| orbit-camera, spike-drop | Wasm + Rhai twin | | `mod_input_tests` |
| versus-lanes | Wasm + Rhai twin; own map Twin Lanes (`map` op, `mod.map`, `map/make_map.py`) | | `mod_versus_tests` (Infernal match; `twin_lanes_*`: catalog, geometry / own-side placement, a full match on the mod's map) |
| sprite-tint, world-look | (shaders only) | | `mod_shaders` |

## Not covered

- Nobody has played the examples in a real window since the block interface and the typed commands
  landed; the tests drive the engine headless (the same `Game`, `Layer` and `Replica` the app uses).
- No example uses heroes, crosspaths or the content ops that edit upgrades; the Rhai tests in
  `mod_runtime` cover them.
- The Genshin Impact and Bad Apple mods that exercised the API in the `wasm-mods` worktree are not
  in the repository (content not ours to publish), and their in-game acceptance tests
  (`genshin-reactions/game_tests.rs`, `play_tests.rs`, about 25 tests of reactions and hero kits) are
  tied to that mod and to a local install path; they are kept with the mod's backup in
  `/Volumes/OmData/mod-backups/wasm-worktree-2026-12-11/` and are not part of this suite.

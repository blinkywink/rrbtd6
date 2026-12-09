# WebAssembly mod scripts (branch `wasm-mods`, 2026-12-08)

Host `renderer/src/mod_wasm.rs`, guest `tools/modsdk-rs/` (`src/abi.rs` is the raw ABI header: imports with docs,
field ids, api versions; test `abi_header_matches_host_imports` compares it with the host linker),
game glue `Payload` / `GameView` in `mod_runtime.rs`.

- `wasmi`, not wasmtime: iOS builds forbid runtime code generation.
- Fuel 1,000,000 per call; per script 20,000,000 per sim step + 2,000,000 `on_tick` reserve; a call
  starts only with a full 1,000,000 left, else it is skipped (Rhai: 100,000 operations shared, disables);
  4 MiB memory; module <= 1 MiB. NaNs are canonical: wasmi's `deterministic` feature (the Wasm 3.0
  deterministic profile; every float op goes through `wasmi_core::wasm`, no SIMD) plus `num` results;
  test `wasm_nans_are_canonical` fails without the feature on ARM.
- Modules are translated eagerly at load (2026-12-08), so first calls cost no extra fuel. The per-hook fuel
  figures below were measured before that and are upper bounds.
- Timing, one trivial hand-written `before_damage`, `game` profile, Mac: Rhai 5024 ns, Wasm 205 ns per hit.
- Before merging: `sh tools/rec/compare.sh --root dart boomerang` (game.rs changed; not run), and
  tell the sessions that own game.rs and the mod files.
- Guest toolchain: `/Volumes/OmData/rust-wasm` (`RUSTUP_HOME`, `CARGO_HOME`).

A Rhai -> Rust translator was built and then removed (owner's call, 2026-12-08): about 1,350 lines to
maintain for 2.4x on a trivial hook (interpreted 5073 ns, translated 2071 ns, hand-written 222 ns).

## Mod API 2

The damage-path calls first added for `genshin-reactions` were removed (2026-12-08, git 10a74083 has
them); `mod-api-v2.md` replaces them. The co-op checksum hashes mod state, including queued queries and
damage; for Wasm that is memory and globals. Tables are not hashed: `mod_wasm::check` refuses modules
that can change them (`table.set/grow/fill/copy/init`, `elem.drop`), mutable reference globals and more
than 4096 globals. The checksum runs once per co-op frame (6 steps). Hashing a Rust guest's whole
memory (17 pages) cost 0.64 ms per script each time (`wasm_checksum_cost`, game profile, Mac); now
each 4 KiB chunk keeps a hash and a copy, so a checksum after a call costs 47 us (memcmp plus the
changed chunks) and 1.3 us when no hook ran since the last one.
Stage B (entities) is in `mod_refs.rs`; its imports (`entity_get`, `entity_set`, `data`, `set_data`,
`timer`, `damage`, `query`) are linked for api 2 only. Stage C (events) is in `mod_events.rs`;
it adds the `shield` import, `decide` field 7 (`before_leak`'s lives) and `num` ids 9 and 160-172,
all api 2 only.

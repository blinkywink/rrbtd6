# Mod field schema: one row per field, the rest generated from it

Branch `spike/mod-schema` (worktree `/Volumes/OmData/rrbtd6-spike-schema`, from `wasm-mods` at
`aebd143f`). Not merged. Goal (owner): adding an engine field must take no
work beyond declaring it, and already-built mods must keep working; the Rust / Wasm side should
do as little JSON and text formatting as possible. Owner, 2026-12-10: no ABI / API compatibility
is needed with mod api 2, nor with api 1 *Wasm* mods (Rhai api 1 stays).

## Before: one field written out by hand in up to 8 places

`mod_refs.rs` (name table, `field_kind` ranges, three getters, `settable`), `game/mod_api.rs`
(the write's effect), `mod_runtime.rs` (a second name table and a second bloon getter for
`num`), `mod_entities.rs` (JSON snapshots), the SDK (`abi.rs` constants, `numbers!`), README,
`website/build_docs.py`.

## Why rows, not `#[derive]` on the sim structs

Most exposed fields are computed, not stored (`is_moab` from the def, `camo(d)` a method,
lead / black / white from a bitmask, `tower.target` an enum index, `projectile.remaining` frames
/ 60). Writes patch pairs (writing `x` keeps `y`). A derive would need an attribute holding an
expression on nearly every field; a row holding the expression directly is shorter and keeps the
rules next to each other.

## As built (`renderer/src/mod_schema.rs`)

- `entity_fields!` per kind: `id "name" "doc" => get |(g, b, d)| expr [, set |v| check => |cur, x| effect];`
  generates `FIELDS`, `get`, `settable`, `apply` per kind. `info_rows!` holds context / event /
  source fields (values stay in `GameView::num`, they depend on the hook) and `decide` ids.
- The hand tables are gone: `mod_refs` `Api::get` / `set`, `mod_runtime::field_id` and `num`'s
  bloon arms, and `Game::mod_apply_writes` all call the schema.
- Proven identical before deleting them (commit `376899e4`, test since removed): same ids and
  names, the same `field_kind` for 0-199, the same write check for 30 boundary values per id,
  bit-identical reads for every bloon, tower and projectile over 600 steps (6 bloon kinds,
  4 towers, 22 projectile rows), and every allowed write leaves the same co-op digest as the
  queued path (`mod_schema_writes_leave_the_same_game_as_the_queue`).
- **Generated files**, checked by `mod_schema_generated_files_are_current` (run it with
  `RRBTD6_BLESS=1` to rewrite):
  - `renderer/src/mod_schema.lock`: every id. A changed or missing line fails; new lines need
    the bless. Ids only grow, so a mod built against an older SDK keeps reading the right fields
    without a rebuild (the reason to keep it even without compatibility promises).
  - `tools/modsdk-rs/src/schema_gen.rs` (`rtd6_mod::fields`): `id::BLOON_HP`, `decide_id::*`,
    and typed accessors `bloon_ref::hp(r)`, `bloon_ref::set_hp(r, v)`, ... per kind.
  - `mods/FIELDS.md`: the field reference table (id, name, r / rw, api, doc).
- Adding a field: one row, run the test with the bless. Forgetting the bless fails the test.
- Every writable row is also checked through the real queue (`mod_schema_every_write_reads_back`):
  the value reads back and a pair's other coordinate is untouched; a write the game refuses
  (a target point on a tower that doesn't aim at points) must leave the game unchanged. It loops
  the rows, so new writable fields are covered without editing it.

**Still written by hand** (not touched because stage 2 is editing them; migration step 1 deletes
them and points at `fields::id` / `FIELDS.md`): the SDK's `abi.rs` field constants (with other
names: `EVENT_CAUSE` for `source.cause`, `CTX_*`, `DECIDE_*`) and `lib.rs`'s `ctx` / `bloon` /
`event` `numbers!` modules; the README field bullet (around line 462); the field table in
`website/build_docs.py`; the Rhai `context` struct and the `get` scalar list in `mod_runtime`.
Until then, a new field also needs those touched by hand.

## Reads and writes without strings

Already true before the spike for Wasm: names resolve once at load (`field`), then
`entity_get` / `entity_set` take numbers, and writes are queued and applied at the boundary.

- `entity_rows(fields, n, out, cap)` (spike): one call writes, per live bloon, its reference
  and the requested fields as f64 into guest memory. 4 fields of 256 bloons, optimised:

  | Path | Time / call | Fuel |
  |---|---|---|
  | `entity_get` per field | 65.5 us | 21,810 |
  | `entity_rows` | **6.8 us** | 14,897 |
  | `call("query_bloons_near")` (JSON tree, host only) | 324 us | 62,480 |

  Fuel doesn't follow cost (per-field calls are 10x slower but 1.5x the fuel): recalibrate per
  call fuel against measured time before relying on it (a visible behaviour change: bump api).
- `command_bin` (spike): a command as one encoded map (the existing `get` tag format), built by
  the SDK's generic `Cmd` (`Cmd::<256>::new("cash").num("amount", 12.5).send()`): numbers go as
  raw bytes, so the guest formats no floats (the SDK documents each formatted f64 at thousands of
  instructions). The host reads it into the same serde `Command` enum, so no per-command code.
  Byte-exact tests on both sides (`cmd_bytes`, `command_bin_reads_the_sdk_bytes`). Host side, a
  `spawn` command: JSON text 1053 ns (74 bytes), encoded 547 ns (101 bytes). The host saving is
  small; the point is the guest's. Limits: on the host the spike still goes through JSON
  (decode, `to_writer`, then the runtime's `from_slice`) so the runtime is unchanged; the real
  version passes decoded values to `from_value` or deserialises from the tag bytes directly.
  `Cmd` has no nested values, so widget and popup trees (which versus stage 2 uses) still need
  JSON `command` until it does.

## Verified (2026-12-10)

- `cargo test -p btd6-game --release mod -- --include-ignored`: 246 pass. The 9 that fail need
  inputs this worktree lacks (built example modules, `RTD6_GUEST_WASM`, `RRBTD6_OGG_FIXTURES`,
  a local `mods/portal_monkey`). With `.wasm` files built by the *old* SDK copied in from the
  `rrbtd6-wasm` worktree, `ricochet`, `trap-bloons`, `stacking-poison`, `war-drums` and
  `wasm-shield` pass, so already-built mods are unaffected. `leak-insurance` wasn't built anywhere.
- `coop` filter: 52 pass. `tools/check.sh`: only the known `test_dxbc_disasm` failure.
- `entity_rows` timing re-measured: 65.0 us per-field vs 7.0 us bulk; JSON helper 679 us.

## Still JSON or strings, and the plan for each

| Today | Replace with |
|---|---|
| Wasm `get(path)` / `call(name, args)`: Value trees | Remove (no Wasm compatibility needed). Context reads are `num`; entity reads `entity_get` / `entity_rows`; helpers with fixed shapes (`track_info`, `point_at`, `closest_point`, `cash_of`, `players`) become typed imports writing f64 rows. |
| `query_bloons*` / `query_towers` (JSON entities) | `entity_rows` for all three kinds, with `query`'s filters and furthest-first order. |
| `command` JSON text | `command_bin` only; Wasm `Command` text parsing goes. Typed builders per command can then be generated from the `Command` enum (needs a serde type tracer such as `serde-reflection`, not vendored here; or move the command structs into a small crate the SDK shares). |
| Rhai `get(r, "bloon.hp")` name lookup per call | Register Rhai property getters from the rows (`b.hp`), resolved by Rhai's hashed function cache. |
| Status / timer / damage tags: a string per call | Intern once (`status_id("burn")`), as fields are. |
| Rhai command output: `from_dynamic` to JSON, `to_vec` for the size limit | Keep for Rhai api 1 (its size check decides what is refused). |
| `mod_entities` JSON snapshots (`inspect`, api 1 shapes) | Keep frozen for Rhai api 1; don't generate them from rows (adding a row would change their output). |

## Migration (after versus stage 2 lands on `wasm-mods`)

Stage 2 edits the same files (`mod_refs`, `mod_runtime`, `mod_wasm`, commands), so this lands
after it, as: (1) the schema and generated files (this branch's first commits, rebased: new
fields stage 2 adds become rows), deleting the hand-kept copies listed above; (2) `entity_rows` for all kinds with filters; (3) remove Wasm
`get` / `call` / JSON `command` (kept on this branch only because of the stage 2 overlap), give `Cmd` nested values first, rebuild the Wasm examples (owners of `first-person`,
`video-player`, `bad-apple`, `genshin-reactions` rebuild theirs); (4) fuel recalibration with an
api bump; (5) Rhai property getters.

## Stage 3a as built (2026-12-11): commands without JSON or host calls

Rebased on `wasm-mods` after versus stage 2 (it added only commands, no fields).

- **Wasm needs api_version 2** (owner, 2026-12-11): `Script::new` refuses api 1, every import is
  always linked, `modsdk.py wasm_script` refuses api 1, `abi.rs` `API_VERSION_MIN = 2`. Rhai keeps
  api 1.
- **Command buffer** (`abi.rs` "Commands"): the guest exports `rtd6_commands() -> u32`, the
  address of `{ptr, len}`; it appends encoded commands to its own memory and the host reads them
  after the hook (after a trap too) and zeroes `len`. No `command` import (a module importing
  `command` / `command_bin` is refused: "rebuild it with the current rtd6-mod SDK"). The host
  only bounds-checks and copies the bytes (`Output::commands: Vec<u8>`).
- **No JSON on the host for Wasm**: `mod_wire.rs` is a serde `Deserializer` over the tag format,
  so `mod_wire::commands::<Command>` reads the bytes into the engine's `Command` with no
  `serde_json::Value` (serde's internal tagged-enum buffering only). A whole f64 is offered as an
  integer, so integer fields read numbers the SDK writes as f64. Rhai is unchanged (Dynamic ->
  JSON -> `Command`, its size check included).
- **SDK**: `Cmd::new(op).num/int/bool/str/nums/ints/map/list/end(...).send()` writes straight
  into a 64 KiB static buffer (no zeroing, no host call); `send` commits, so an unfinished or
  oversized command queues nothing. `Text<N>` / `text()` format strings into a never-zeroed stack
  buffer. `command`, `command_fmt`, `try_command_fmt`, `command_bin` are gone; camera, pointer
  lock and `end_match` use `Cmd`.
- **Tests**: the WAT test modules send encoded commands through their own buffer
  (`mod_wasm::test_guest`: `BUFFER`, `$send`, `cmd`, `data`); no JSON shim.
- **Verified**: every example rebuilt (OmData rustup); example / versus / SDK-example tests pass
  and log the **same 78 decoded command batches** as the JSON build (test-only
  `RRBTD6_MOD_COMMAND_LOG`); `mod` filter 260 pass (the 3 failures need fixtures / a local mod);
  `coop` 52 pass; SDK tests; all 26 website Rust samples compile; `check.sh` only
  `test_dxbc_disasm`.
- **Breaks** the off-branch Wasm examples (`first-person`, `genshin-reactions`, `video-player`,
  `bad-apple` in `rrbtd6-wasm`): rebuild with `api_version=2` and `Cmd`.

**Next (owner, 2026-12-11): constants, not strings.** `Cmd` still writes the op and keys as
text. One `commands!` declaration (as `entity_fields!`) should give each op and field a fixed id
(in the lock), generate the `Command` enum with its serde attributes (Rhai), a typed decoder by id,
typed SDK builders (`cmd::cash(25.0).player(1).send()`) and the docs table. Free-form payloads
(`Ui`'s tree, `Inspect` / `EntityPatch` specs) stay nested values decoded by `mod_wire`.
Then stage 3b/c: `call` -> typed imports and `entity_rows` for all kinds; `get` -> event rows.

## Stage 3a, part 2 (2026-12-11): commands by number

- `renderer/src/mod_commands.rs`: one `commands!` declaration, `id Variant { id field: Type [= default] }`
  (23 commands), generates the engine's `Command` (moved out of `mod_runtime`, which keeps
  `validate` and the apply match), `COMMANDS` (the table) and `build(op, source)`: fields by id,
  each value read with serde (plain types need no code; a nested one, the widget tree or an entity
  query / patch, is a map with its own keys), defaults from the declaration, unknown / repeated /
  missing fields refused. `camera` is a plain typed command now (its fields are `Request`'s;
  `Command::camera_request` builds the request).
- Wire (`mod_wire::commands`): tag 8, command id u16, field count u16, then (field id u16, value).
  Rhai: its map (as JSON, size-checked as before) goes through `from_json`, names turned into
  ids, into the same `build`; serde no longer derives `Command`.
- Generated (`mod_schema`, staleness test, `RRBTD6_BLESS=1`): `mod_schema.lock` holds every command
  id and field id (`command 11 cash`, `command 11.1 cash.amount f64`); the SDK's
  `tools/modsdk-rs/src/commands_gen.rs` has one typed builder per command, required fields as
  arguments and optional ones as methods (`cmd::cash(25.0).player(1).send()`,
  `cmd::ui(|w| w.str("id", "p")).send()`); `mods/FIELDS.md` "Commands".
- SDK: `Op` (a command by id, for one the SDK doesn't know yet) and `Value` (nested values)
  replace `Cmd`; examples, README and website samples use `cmd::`.

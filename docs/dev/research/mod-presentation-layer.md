# Mod presentation layer (spike)

**Update 2026-12-11 (merged into `spike/mod-schema`):** the layer is now part of the mod API.
- *Anything that doesn't affect game state is the presentation module's.* Its `rtd6_present` imports
  gained read-only entity access (`field`, `entity_get`, `status_get`, `query`, `query_rows`,
  `helper`), looks and floating text (`visual_show`, `visual_hide`, `float_text`: queued and handed to
  the game's look store each frame) and this machine's camera (`camera`, `camera_reset`,
  `pointer_lock`: a local `mod_camera::Store` that replaces the sim's for the slot). Anything in the
  checksum, a rejoin snapshot or readable by the sim stays the sim module's.
- *Messages both ways, each waiting for a step.* Presentation to sim: `send` through the lockstep input
  batch (as below). Sim to presentation: `to_present` (a queue in `Runtime::to_present`, 1 KiB each, 16 a
  hook call, the last 256 kept; `Layer::pull` hands them to each module's inbox, read with `recv` on a
  frame after the step), besides `publish`'s latest buffer.
- *Shader data has one writer: the presentation module.* The sim module and Rhai have no
  `shader_id/write/dirty/uniform` (a write from a sim hook reached the GPU a lockstep batch late in
  co-op). So a texture never has two writers and no ownership handoff exists. (An earlier draft of this
  change had a sim-driven `shader_owner` handoff; the owner decided against it.)
- Protocol VERSION is 31 on this branch (28 on the original spike).

Status: a spike on branch `spike/presentation-layer` (from wasm-mods e8eca2c7), reworked
2026-12-10 into the owner's shape: a separate presentation module, a fixed presentation API
checked at link time, and `send` messages through the lockstep input path. A working prototype,
not production code. Code: `renderer/src/mod_present.rs` (host, linker, `Layer`),
`renderer/src/mod_wasm.rs` (sim `publish`, `message`), `renderer/src/mod_runtime.rs`
(`Definition::present`, `Published`, `Game::mod_input` messages), `coop/src/match_flow.rs`
(`ModMessage`), `renderer/src/main.rs` (wiring), `tools/modsdk-rs` (abi.rs `rtd6_present` block,
`present`), `tools/modsdk.py` (`wasm_script(..., present=)`), example
`tools/mod_examples/predict-walk` (`shared/`, `sim/`, `present/`).

## Problem

A Wasm mod runs only at sim steps. Its memory is in the co-op checksum, and its presentation
calls (camera, shader uniforms) are made from sim hooks, so in co-op they lag by the batch delay
(0.1 s and more). A first-person mod feels that lag in movement. The first spike predicted
locally but reconciled by host timing, and live co-op showed a 3.2 unit snap on release: the
down took 10-11 steps to apply and the up 6, so the sim's hold time differed from the local one
(see "Live check 1" below).

## Design

- **A separate module.** A manifest script op may name `present: {module, digest}` beside its
  `module` (assets/<dir>/<name>.wasm; co-op sends it like the module; the room check requires both
  files). `load_modules` reads and hashes it (at most 1 MiB); a missing one leaves the script
  without a presentation module. `Runtime::frame_modules` lists (script id, bytes) for api >= 2
  scripts; `mod_present::Layer` (main loop, never in `Game`) instantiates one per script on each
  machine. Never hashed, never in a rejoin snapshot, no game view.
- **One hook.** `on_frame(dt: f64)` is required. No `init`: a module sets up lazily on its first
  frame (or in a Wasm start function, run at load with START_FUEL 1M); nothing earlier has output.
- **A fixed API, checked at link time.** Presentation imports live in Wasm import module
  `rtd6_present` (`mod_present::IMPORTS`). Before instantiation every import is checked; any other
  (an `rtd6.*` sim call, `env.*`, a memory import) fails with "Presentation module imports
  rtd6.command: it may import only rtd6_present.{frame, ...}". The sim module refuses any
  `rtd6_present.*` import by name. The first spike's role gating (one linker, calls that did
  nothing in the other role) is gone from `mod_wasm.rs`.
- **Limits.** 1 MiB file, 8 MiB memory, FRAME_FUEL 200k per frame; a trap or exhausted fuel
  disables that module only.
- **Reading confirmed state.** The sim calls `publish(ptr, len)` (<= 16 KiB, last call wins); the
  bytes ride in `Runtime::published` (not hashed; the sim never reads them) into the render copy.
- **Messages.** `send(ptr, len)` (<= 256 bytes) queues bytes for the script's sim module. The queue
  goes out with this player's next input batch (`Action::ModInput.messages`, `ModMessage{to:
  script id, bytes}` base64 on the wire; protocol VERSION 28). At most 16 per batch: `send`
  returns FULL (3) past that, synchronously, and `Layer::dropped` counts it, so a module never
  predicts a message the host dropped. A batch with only messages is still sent. `Action::valid`
  refuses > 16 messages, > 256 bytes or a bad id; the base64 decoder refuses long strings.
  `Game::mod_input` delivers each message, in batch order after the key/mouse events, to the
  named script's `on_message` hook (api 2; the player via EVENT_PLAYER, the bytes via the sim
  import `message(out, cap)`), so every player sees the same order at the same step. The sim
  treats the bytes as untrusted.
- **Reconciliation is the mod's, by its own sequence numbers.** No host timing is needed any
  more: `sent`/`confirmed`/`sim_time` and `input_seq` were removed, and with them the rejoin and
  refused-batch problems of the first spike.

## ABI (api_version 2, additive)

Sim module (`rtd6`): `publish(ptr, len) -> u32` (0 / 2 too long), `message(out, cap) -> i32`
(size, written if it fits; -1 outside `on_message`); hook `on_message()`.

Presentation module (`rtd6_present`; results 0 done, 2 refused, 3 full):

| import | meaning |
|---|---|
| `frame(field) -> f64` | FRAME_DT, TIME, YAW, PITCH (NaN without look mode), SLOT, PUBLISHED_TICK (NaN none), STEPS_PER_SECOND, SCREEN_W, SCREEN_H |
| `key_held(code) -> u32` | mod key held on this machine now (no menu, focused, in a match) |
| `published(out, cap) -> i32` | the sim's last buffer: size, written if it fits; -1 none |
| `eye(x, y, z) -> u32` | this frame's mod-camera eye (look stays local) |
| `send(ptr, len) -> u32` | message for the sim's `on_message`; 2 too long, 3 batch full (dropped, counted) |
| `shader_id/write/dirty/uniform` | the mod's shader data, same staging copies as the sim's calls (latest write wins) |
| `overlay_text(x, y, ptr, len, rgb, size) -> u32` | screen text this frame (<= 128 bytes, 64 a frame) |

SDK: `rtd6_mod::present::{publish, message}` and `rtd6_mod::present::frame::*`.
`abi_header_matches_host_imports` checks the `rtd6_present` block against `mod_present.rs`'s
linker and `IMPORTS`.

## Example: predict-walk

A cargo workspace: `shared` (pure no_std: `velocity`, `advance`, message and published formats,
limits), `sim` and `present` (cdylibs, both depending on `shared` and `rtd6-mod`). mod.py:
`wasm_script("walk", file=.../predict_walk_sim.wasm, present=.../predict_walk_present.wasm)`.
- **Presentation.** Each frame with W A S D held becomes a segment (dt f32 <= 0.1 s, held, yaw
  f32), merged into the previous one if nothing changed. About every 1/60 s the unsent segments
  go as one message `seq | segments` (<= 28 segments, so <= 16 messages a 0.1 s batch at any
  frame rate). The eye is the published position of its slot plus every pending (sent, not yet
  applied) and unsent segment, folded in order with `shared::advance`: the same f64 operations
  the sim will do, so acknowledging a message never moves the eye. Standing still sends nothing.
  On its first frame (also after a rejoin) it continues after the sim's published seq.
- **Sim.** `on_message` decodes (any bad length, NaN, dt > 0.1 or held > 15: ignored), ignores a
  seq <= the player's last, and applies the segments, each cut to the player's walking budget
  (refilled 1/60 s a step, at most 1 s banked; only walking spends it). `on_tick` publishes
  position + last seq per player and sends the sim camera (the view without the module).
- A budget cut is the only way the sim and the eye differ; it shows as a correction once the
  message is acknowledged. Honest play hits it only if the co-op sim falls more than the bank
  behind the local clock while walking.

## Verification

- `mod_present::tests`: `sim_imports_are_refused_at_load` (rtd6.command, an unknown
  rtd6_present name, env.abort, a memory import, no on_frame; and the sim refusing
  rtd6_present.send), `send_caps` (16 queued in order, 2 dropped and counted, 257 bytes refused,
  room from earlier frames honoured; wire validity and base64 limits), `frame_fuel_stops_a_loop`.
- `mod_wasm::tests::publish_and_message`; `abi_header_matches_host_imports` (both blocks).
- `game::mod_input_tests::presentation_module_predicts_and_never_snaps` (built predict-walk; the
  test fails if it is not built): twin games get the same batches, only one runs the module every
  frame; `coop_digest` equal after every step. 200 frames, W then D+S with a turning look,
  batches every 6 frames applied 6-11 frames late (varying), a 22-frame sim stall: the eye moves
  on the press frame, never more than one frame's walk, stays bit-identical while no key is held,
  and the sim ends exactly at the eye. No drops.
- `mod_messages_coop_peers_agree_in_order`: two players' `ModInput.messages` in one frame, through
  JSON (base64) and `Replica::apply` on two peers: `on_message` sees them in action order with the
  right player on both, digests agree, 17 messages refused.
- `modding::tests::room_packages_carry_the_presentation_module`: the room package of the packaged
  predict-walk carries both `walk.wasm` and `walk.present.wasm` (not exercised live: both live
  clients read the same `mods/`, so the guest downloaded nothing).
- The example tests print "SKIPPED" and pass when predict-walk is not built (needs the wasm32
  guest toolchain); they ran here.
- `predict_walk_refuses_bad_messages`: malformed, wrong-target, old and repeated messages change
  nothing; a 1.6 s flood walks at most the 1 s bank.
- Digests unchanged against 6829b94e: `mod_free_scratch_game_digest` (6 and 1 towers),
  `mod_free_support_game_digest`, `mod_free_many_towers_digest`, `sim_only_mod_digest` (wasm,
  rhai): identical.
- `cargo test --profile game --bin btd6-game mod`: 175 passed; `coop`: 46 passed; coop crate 40.
  `sh tools/check.sh`: all pass except `test_dxbc_disasm` (no corpus on this machine; unrelated).
- Single player after the rework: tests only (no live single-player run).
  `sh tools/check.sh --only modsdk` passes.

## Live check 2 (2026-12-10, after the rework)

Two local clients over the relay (`target/tmp/coop_run2.sh`, same env vars as check 1:
`RRBTD6_COOP_TEST_MODS=predict-walk`, `RRBTD6_PRESENT_KEYS=W:200-240,D:320-350` on the guest,
`RRBTD6_PRESENT_LOG`, `RRBTD6_PRESENT_STATS`). It ran from a spike-local data root
(`target/liveroot`: the binary copied there, per-entry links into the shared
`local_extracted`, real copies of settings/profile/instance, its own `mods/`), so the rejoin
ticket landed in `target/liveroot/local_extracted` and was deleted by the script; the stale
`rrbtd6-wasm/local_extracted/coop-rejoin.json` was not touched (mtime unchanged).
- **Snap on release: 0.** With no key held the guest's eye never changed (no frame differs at
  the log's 0.01 resolution) while the sim confirmed the walk: at the W release (frame 240) the
  sim stood 20 units behind the eye and caught up by frame ~258; at the D release (350) 18 units
  behind, caught up at 366 (11-16 frames of confirmation delay, varying). The final eye equals
  the sim's camera position (30.80, -99.21). Largest per-frame move 1.52 units (one long frame
  at 60 units/s). No drops, no errors, no "out of sync"; result JSONs equal.
- `on_frame` 7-19 us mean, worst 0.15-0.57 ms (one-off; the first run's worst included load).
- A first rework run found the budget problem: the guest's sim stalled (22 frames at one step,
  overall 62% of wall time) and idle segments had spent the budget, so the walk was cut and the
  eye snapped 31 units back on confirmation. Fixed by not sending or charging standing still and
  banking 1 s; the unit test now includes a stall.

## Measurements

`mod_present::tests::presentation_frame_cost` (`--profile game`, Apple Silicon, wasmi): empty
`on_frame` 60 ns; predict-walk with nothing ever confirmed (pending log at its 64-message cap)
12 us, 26k fuel (13% of FRAME_FUEL). Live, normal confirmation: 7-19 us.

## Remaining work

1. Budget fairness: a sim-time walking budget conflicts with wall-clock walking when the co-op
   sim stalls longer than the bank; consider budgeting by lockstep frame or a mod-side pause
   when the published tick stops (FRAME_PUBLISHED_TICK gives it). Single player pause: walking
   continues locally and is cut after the bank (no pause flag yet).
2. Camera fov/near/far from the presentation module; mouse deltas and buttons; overlay is only
   plain screen text (no sprites, world-anchored items, fonts).
3. Share the compiled module? (Now two different modules, so nothing to share.) Load errors in
   the mod status UI; per-mod disable / re-enable UI and the stall dialog for a frame budget.
4. `Runtime::published` is not pruned when a script is disabled; `before_*` intercepts' publish
   is ignored.
5. Wire size: 16 x 256 bytes base64 is about 5.6 KB per player batch; 4 players with two batches
   in one frame stays under MAX_FRAME (64 KiB) but leaves less room for other actions.
6. Rejoin: the presentation module re-bases on the published seq; messages in flight from before
   the rejoin are ignored as old (a brief correction). Not tested live.
7. `mod_camera::View::update` blend bug (below) is pre-existing; mods without a presentation
   module still see it.
8. SDK docs (`mods/README.md`), doc snippets, `first-person` port.

## Live check 1 (2026-12-10, first spike: second instance, host-timed replay)

Run in a real window on macOS (`--profile game`, AdorasTemple, predict-walk built with the guest
toolchain and installed in `mods/predict-walk`). Debug env vars added on this branch, autotest
only:
- `RRBTD6_PRESENT_KEYS=W:120-140,D:300-320`: holds mod keys over those frames, counted from the
  layer's first active frame. Each key gets a down / up in the capture batch, and the layer sees
  it as held.
- `RRBTD6_PRESENT_LOG`: one line a frame with the sim camera's eye, the layer's eye and the camera
  request.
- `RRBTD6_PRESENT_SHOTS=a,b`: screenshots at those frames.
- `RRBTD6_PRESENT_OFF`: skips `on_frame`, for timing.
- `RRBTD6_COOP_TEST_MODS=predict-walk`: the playtest host's room mods, with their files.
  `RRBTD6_COOP_TEST_MANIFEST` sends no files, so `room_json` refuses a Wasm module.

Settings came from `RRBTD6_BENCH_SETTINGS` (with `RRBTD6_FRAME_BENCH` and
`RRBTD6_BENCH_REALTIME`), so the shared `local_extracted/settings.json` was not touched. Outputs
are in `target/tmp/live` and `target/tmp/coop4`. The two-client script is
`target/tmp/coop_run.sh`.

**Single player: wiring works.**
- `on_frame` ran on every rendered frame, with no `layer_eye None` lines.
- The eye moved on the frame W went down: frame 120, +3 units at 3 steps a frame (sandbox
  speed).
- The eye never moved backward. It ends exactly at the sim's position.
- No errors in the log.
- This does not test prediction. The batch applies before the same frame's steps, so the layer's
  eye equals the published position on every frame (per-frame dz = steps that frame).
- Cost: `on_frame` mean 5.3 us, worst 18.8 us.
- Frame time: layer on and layer off (`RRBTD6_PRESENT_OFF`), same keys, each run twice. Wall
  median 16.68 ms in all runs (vsync). CPU median 1.82 / 1.60 ms with the layer on and
  1.58 / 1.58 ms with it off. Run-to-run noise is about 0.25 ms, so there is no measurable
  difference.
- The CPU spike at about frame 403 is in the no-mod baseline too.
- Screenshots: `target/tmp/live/pw2.png.{119,140,330}.png`: before, after W, after D.

**Co-op, two local clients over the relay: prediction works, but reconciliation snaps.**
- No desync was seen.
  - The result JSONs are identical, but they are written at step 180, before any input.
  - During input, the host's per-frame digest check (`transport.rs` `settle_diverged`, which
    removes a diverged guest) never fired. The guest kept stepping with input for about 1900
    steps and its log has no "out of sync".
  - `on_frame` cost 8-11 us mean, 86 us worst.
- The guest's eye moved on the press frame (frame 200). The sim's camera request first moved
  at frame 211 (W) and 6 steps after the release (up). So the down took 10-11 steps to apply
  and the up took 6. Likely cause: the relay round trip varies. Not measured: logging each
  batch's send frame against its applied step would confirm it.
- As a result, the sim walked 36 steps while the key was held locally for 40 frames.
  - The layer stood at -100.8 and then **snapped 3.2 units back** to -104 in one frame (frame
    247) when the up confirmed.
  - D: a 0.9 unit snap forward.
  - During the hold there were short stalls (3 frames at the same z when the down
    confirmed), and while standing there was ±0.02 jitter.
- Cause: the sim's hold time is the up's application step minus the down's. That equals the
  local hold time plus the difference between the two latencies, which the layer cannot know.
  The "no visible correction" claim in Example holds only at a constant delay.
- Fix options:
  - Decay the error in the mod. The SDK could offer a helper.
  - Or put the sender's press step in `ModInput` events, so the sim can apply the missed
    steps deterministically.
- Screenshots: `target/tmp/coop4/p1.png.{199,203,240,330}.png`.
- From about frame 786, real keyboard and mouse input reached the focused guest window, through
  pointer lock. Ignore that part of the log; it still converged.

**Found (pre-existing in the mod camera, not the spike's wiring; `mod_camera.rs` and the `render_time` / `update` call are unchanged since e8eca2c7):** `mod_camera::View::update`
with a request every step. Each request restarts the blend from the shown pose at
`start = steps`, while `t` is about `steps` plus a small fraction.
- In co-op (render fraction ~0 right after a step), the sim camera's eye stayed at its first
  position for 130+ frames while the requests moved (seq and eye in the log).
- In single player it lags about 10 units.
- The layer hides it here because it replaces the eye. Without the layer, predict-walk's camera
  would barely move in co-op.
- To fix in `mod_camera.rs` (wasm-mods): blend toward the newest target from the pose shown
  then, without restarting the span every step.

Wiring bugs in `mod_present`: none found.

Left over:
- Test clients killed by the run script leave a `coop-rejoin.json` (a dead room's ticket) in
  `local_extracted`. Delete it by hand.
- Pointer lock grabs the real mouse in autotest windows.

## Interface cost and a buffer interface (research, 2026-12-11)

Question (owner): optimise the presentation interface the way the sim module's was (guest-side
command buffer, bulk reads, no per-item host calls, fuel against measured time): the fewest
instructions to pass messages, above all on the presentation module's side.

### Measured (release build, wasmi, this machine; `cargo test --release -p btd6-game --bin btd6-game
presentation_call_cost presentation_interface_cost -- --ignored --nocapture`)

One host call, loop overhead removed (200 calls a frame), and what the guest is charged:

| import | ns a call | fuel a call |
|---|---|---|
| `frame(field)` / `key_held` / `entity_get` | 10-12 | 2-3 |
| `published` (96 bytes) | 21-28 | 3 |
| `eye` / `camera` | 12-18 | 4-8 |
| `send` (32 bytes) | 35-37 | 3 |
| `overlay_text` (5 bytes) | 44 | 7 |
| `shader_dirty` / `shader_uniform` | 40-42 | 4-6 |
| `shader_id` (a name lookup, per texture per call) | 55 | 3 |
| `shader_write` (16 bytes) | 65 | 5 |
| four plain `i32.store`s in the guest | 2.8 | 12 |
| `memory.copy` of 32 bytes in the guest | 8 | 4 |

- **A guest instruction is about 0.25 ns; a host call is 10-65 ns, i.e. 40-260 instructions, and is
  charged 2-8 fuel.** The same finding as the sim side (`mod-schema.md`: fuel doesn't follow cost). So
  a call-per-item interface is slow *and* under-metered: a module can spend its 200,000-fuel frame on
  host calls that cost ten to thirty times more time than their fuel says.
- **A realistic frame** (9 frame fields, 6 keys, the published buffer, 8 messages of 32 bytes, 4
  texts, a shader texture write, dirty mark and uniform: 33 calls): **1,230 ns** today against
  **590 ns** through memory (a prototype in WAT with the host's side included: write the frame block,
  read the out buffer, decode the messages, copy the dirty texels). The floor of the entry itself is
  87 ns, so the interface part is 1,140 ns against 500 ns. The prototype's guest runs *more*
  instructions (696 fuel against 359: the loops and copies are guest work now), and is still twice as
  fast, because a call costs more than a hundred instructions.
- Today's per-item calls are also where the host allocates (`Vec` per message, `String` per text,
  a lock and a name lookup per shader call).

### Proposal: one block in guest memory, no per-item calls

Like `rtd6_commands`: the module exports `rtd6_present() -> u32`, the address of a `#[repr(C)]` block the
SDK keeps in a static (addresses in a wasm memory never move, so the host looks it up once at load).
Everything the host gives or takes goes through it; the host bounds-checks every pointer and length
it reads (a module can write what it likes into its own block).

| Part | Who writes | Content | Replaces |
|---|---|---|---|
| `frame` | host, before `on_frame` | dt, time, yaw, pitch, slot, steps per second, screen size, key bitmask (u128), published tick, counts | `frame(field)` x N, `key_held` x K: one load each, nothing for what is not read |
| `published` | host, only when its tick changed | the sim's latest buffer, into a guest array (`published_ptr`, `cap` in the block) | `published` copy every frame (a 16 KiB copy 60 times a second when nothing changed) |
| `inbox` | host | the sim's `to_present` messages since the last frame, length-prefixed, into a guest array | `recv` x M |
| `outbox` | guest | `count`, `len`, length-prefixed messages for the sim, in a guest array; the host drains and zeroes it | `send` x M |
| `commands` | guest | `Cmd`-encoded commands in a guest array (the sim module's own encoding and `mod_wire` reader): overlay text, looks, floating text, camera reset, pointer lock | `overlay_text`, `visual_*`, `float_text`, `camera_reset`, `pointer_lock` |
| `camera` | guest | a slot: `flag` (none / set / reset), eye, yaw, pitch, fov, look, lock | `camera`, `eye`: 7 stores, latest wins, nothing queued |
| `shader` | guest | per texture: its address and size (static, in manifest order: no `shader_id`), dirty `lo` / `hi`; per uniform: a vec4 and a dirty mask | `shader_id`, `shader_write`, `shader_dirty`, `shader_uniform`: the guest writes texels where they live, the host copies only the dirty range after the frame |

What stays an import is what has to look at the game: `entity_get`, `status_get`, `query`, `query_rows`,
`helper`, `field` (10-30 ns each; prefer `query_rows`, one call for a set, and prefer the sim
module's `publish`, which hands over exactly what the module draws, with no reads at all).

**Guest cost of a message** (SDK: `out.message(n, |buf| ...)`): `reserve` (load `len`, add, compare with
the array's capacity) about 6 instructions, the fields written in place (the stores the module needs anyway: no
second copy), `commit` (store `len`, bump `count`) about 6. About 12 instructions of overhead a message
against 5 for a call plus the 40-260 instruction equivalent of the call's time, and no buffer to
build first. Camera, eye and shader uniforms are "latest wins" slots, so they cost only their stores
(7 for a camera) however often they are set in a frame. Texels cost one store each and the
dirty range is two compare-and-stores.

**Sim to presentation without a call, too.** The sim module already has a command buffer. `publish` and
`to_present` can be two more *commands* in it (`Cmd::new("to_present").bytes(..)`), applied at the step
boundary like every command: no host call, no new import, and "waits for the next step" holds by
construction (the commands of a hook are applied after it). They need a bytes field in `Cmd` / `mod_wire`
(today's `Cmd` has numbers, strings and lists; bytes can ride as an int list until then, or a small
`bytes` tag is added).

**Host cost.** Per frame: one memcpy of the frame block (about 200 bytes) in, headers (24 bytes) out,
the outbox, command array and dirty texel ranges only when their lengths are not zero, no per-item
allocation (the host reuses its vectors; messages are decoded as slices). The prototype's host side was
210 ns of its 590 ns, mostly the decode into owned `Vec`s and two mutex locks, which a real version
cuts (one lock for both shader copies, borrowed slices).

**Metering.** Charge what costs time: host work by bytes and counts (the sim does this for entity
calls), and recalibrate import fuel from the table (one fuel is about 0.25 ns: `entity_get` about 40,
`query` by its work, `send` is gone). The presentation ABI is unreleased, so no version bump is
needed, but the 200,000-fuel frame budget should be revisited with the new charges.

**Messages to the sim, the wire.** Unchanged: at most 16 a batch, 256 bytes each, `ModMessage` in
`Action::ModInput`. Optional: a **mailbox slot** (a fixed record the guest overwrites, the host sends
only when changed) for state-like messages; not for predict-walk, which needs its ordered segments.

### What it costs to build

SDK: the block, `frame::dt()` and friends become loads from it (same names, so modules only recompile),
`send`/`message` helpers write in place, `shader::Data` registers its address in the block. Host:
`mod_present` loses most of its linker (the 11 per-item imports go; the reads stay), gains the block
reader/writer and a shared `mod_wire` read for the command array. Tests: the two benchmarks above
(A is today's interface, B the prototype) and `abi_header_matches_host_imports` for the block layout.
About a day, and predict-walk can't be rebuilt here (no wasm32 target), so its real numbers need one
build somewhere with the target.

### Built (2026-12-11, owner asked for it)

The block interface is in: `renderer/src/mod_present.rs` (`blk` offsets, `write_block` / `read_block` /
`clear_block`), `mod_shaders::apply_block`, the SDK (`tools/modsdk-rs`: `PresentBlock`, `present` module),
docs and tests. Layout in the doc-comment of `mod_present::blk`; the SDK has a test that its offsets are
the documented ones and `abi_header_matches_host_imports` compares them with the host's.

**Measured** (`presentation_interface_cost`, ignored; release, wasmi, the same 33-item frame as A above;
best of three runs, the machine is noisy: 777 to 1,641 ns):

| | per-item calls (A) | block, host work included |
|---|---|---|
| host calls | 33 | 0 |
| time a frame | 1,230 ns | about 780 ns |
| of that, an idle module (write block, call, read, zero) | | about 100 ns |
| of that, the guest's own work with nothing reported | | about 240 ns beyond the floor |
| fuel | 359 | 545 |

So it is about 35% faster, not the 2x the prototype (B, 590 ns) suggested: B did none of the host's
checking (bounds, UTF-8, finite and range checks, a `Vec` per message, the shader lock). And the fuel is
**higher**: the guest now composes the records itself (8 messages, 4 texts, 4 texels are straight-line
stores and a `memory.copy` each) where the old interface charged the host's side of those at 2 to 8 fuel a
call. Guest instructions are 0.25 to 0.7 ns each against 10 to 65 ns for a host call, so time falls while
the instruction count rises. Reading the frame (9 fields, 6 keys, the published buffer) is now a load
each, which is the part that got cheaper in instructions too. Not measured: a compiled module (no wasm32
target here), so predict-walk's real numbers still need one build where the target exists.

**Choices made while building**
- Commands use a **private fixed record format** (`[op, 0, u16 len][payload]`: text, show, hide, float,
  camera reset, pointer lock), not `mod_wire::Cmd`: the visual calls need no return values, and a record
  is a handful of stores. Show carries the existing `mod_wire` look spec.
- **Visuals are fire and forget** (no return codes; an invalid look is ignored). `overlay_text` still
  answers `INVALID` / `FULL` from the SDK's own checks of size and the 16 KiB array.
- **Camera order**: commands (reset, pointer lock) first, then the slot's `Set`; the SDK's `camera_reset`
  clears the camera flag so a reset after a set wins.
- Buffers are registered once, in `rtd6_present()`: published 16 KiB, inbox 8 KiB, outbox 16 messages of
  256 bytes, commands 16 KiB. The host checks every pointer, length and count; a lying block stops the
  module like a trap. Outbox messages over 256 bytes are skipped, past the batch room are counted and
  reported next frame (`frame::dropped()`). The inbox delivers whole messages that fit; the rest stay
  queued (cap 64).
- `shader_id` stays an import, used only in setup (`Data::flush(name)` resolves it once).
- Host work is charged to the fuel it reports (`len / 8` for buffers, texel ranges, the entity-call fuel
  of the look commands), so a module cannot make the host work for free.
- **Not done**: the sim side's `publish` and `to_present` are unchanged (they are sim module calls, not
  presentation ones); turning them into commands is the same idea but a different module.

### Rhai presentation modules: feasible (research, 2026-12-11)

`rhai_presentation_cost` (ignored test, release): a compiled AST, `call_fn` of `on_frame(dt)` with a persistent
scope and `this`, the same 33-item frame as registered functions (frame, key_held, published, send,
overlay_text, shader_texel, camera): empty call **46 ns**, 33-item frame **9.1 us**, 40-iteration arithmetic
loop (~400 operations) **15.5 us** (about 39 ns an operation). Against Wasm: 1.2 us through per-item calls,
0.6 us through the buffer. So Rhai is about 8-10x slower than Wasm for the same work, but a 60 fps frame is
16,700 us: a typical Rhai presentation script (a few dozen calls, a few hundred operations) costs 10-30 us, 0.1-0.2%
of a frame. Needed: a per-frame operation cap far below the sim's 30,000 (about 5,000 operations is roughly 200 us), the
same disable-on-overrun as Wasm, and the presentation functions registered as Rhai functions over the same host
state (the sim-side Rhai API stays unavailable to it: a separate engine, not a flag). No determinism concern (it
never touches the checksum). Rhai gets the call-per-item shape (its calls cost 10-20 ns on top of Rhai's own
dispatch, so a buffer would not help it), and `this` keeps its state between frames.

**Built (2026-12-11).** `mod_present::RhaiModule`: a separate engine (`rhai_engine`) with the presentation functions
only, over a thread-local `RState` (same host state shape as the Wasm `Host`); the reads and looks are the sim engine's
own registrations (`mod_runtime::entity_reads`, `scoped_helpers`, entered with `GameScopeGuard` as the sim does), so
there is one definition of `get` / `status` / `query` / `show` / `hide` / `float_text`. Budget `RHAI_OPS` = 5,000 operations
a frame through `on_progress`; entity host work is charged to the same counter (`Call.ops`). A manifest's `present` is
`.wasm` or `.rhai` (`Present` validation); the layer tells them apart by the `\0asm` magic (`Kind::load`). Rhai-only
names: `shader_texel`, `shader_texels`, `shader_uniform` by declared name (texels marked for upload by the call),
`frame(field)`, `published()` / `recv()` returning a blob or `()`. A Rhai sim script may have a presentation module too (2026-12-11, owner asked): it gets `publish(blob)` and `to_present(blob)` (`mod_refs::Api::publish` / `to_present`, taken after the call by `mod_runtime` exactly as the Wasm path's), `Mod.script(..., present=)` in the SDK, and `on_message` already reached Rhai. Test: `a_rhai_sim_script_feeds_a_rhai_presentation_module_and_changes_nothing_else`. Tests: `rhai_module_*`,
`layer_loads_either_kind`, the ignored `rhai_presentation_module_reads_and_shows_without_touching_the_game`.

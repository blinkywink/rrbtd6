# Mod API 2: draft spec (2026-12-08, approved by the owner with the default answers)

Agreed direction: entities, events, engine-tracked statuses, then visuals. Genshin is ported by its
own session and is the acceptance test. The host gets no Genshin-specific code.
Out of scope: new tower behaviors, custom maps, extra upgrade paths.

## 0. Compatibility

Baseline (owner, 2026-12-08): the engine just after Wasm scripting was added, before the
Genshin-driven API changes. Only the baseline has to keep working. (No commit holds that state; a
copy is at `/Volumes/OmData/rust-wasm/checkpoint-before-api`.)

- Kept unchanged, for `api_version: 1`, Rhai and Wasm: the existing hooks and commands; imports
  `num`, `is_name`, `has_tag`, `get`, `call`, `decide`, `command`; numeric fields 0-7, 10-17, 20-27.
- Not kept (replaced or redesigned below): `on_hit`, `on_bloon_timer`, `bloon_data`, `bloon_timer`,
  `damage_area`, `shield`, `remove_camo`, `text_effect`, `data_*` / `timer_*` imports, numeric
  fields 30-39 and the bloon property bits. No aliases.
- Everything new needs `api_version: 2`. The host accepts 1 and 2; today's clients reject 2.
- Rhai and Wasm expose the same functions with the same timing.
- Host fixes from that round that are not API (fuel budgets, eager compilation, dropping excess
  queued commands) stay.

## 1. Entities

A reference is `(kind, id)`, kind = bloon, tower or projectile. A call on a dead reference returns
"gone" and does nothing. Bloon writes may add `layer` to reject a stale layer, as in v1.

| Call | Meaning | Takes effect |
|---|---|---|
| `get(ref, field)` | native field | read |
| `set(ref, field, value)` | native field, validated per kind | queued, in call order |
| `data(ref)` / `set_data(ref, bytes)` | this mod's bytes, 512 per entity | immediately |
| `timer(ref, name, ticks)` | up to 8 named timers per entity; 0 cancels | immediately |
| `damage(ref, amount, tag, credit)` | bloons | queued |

- Field names are dotted, by kind: `bloon.hp`, `tower.target`, `projectile.velocity.x`. In v2,
  Wasm resolves them to ids at load (`field("bloon.hp")`), so adding a field never breaks a module.
- Bloon fields include the baseline patch fields plus `camo`, `fortified`, `regrow`. (A bloon
  `shield` was a spec mistake; owner, 2026-12-08: replaced by a game-level shield, stage C.) Tower: `target`, `point`. Projectile: `damage`, `pierce`, `velocity`,
  `remaining`. Full list: `mods/README.md`, "Mod API 2".
- Inheritance: bloon children copy data and timers. A tower keeps them through upgrades.
  A projectile emitted by a projectile copies them.
- A mod sees only its own data and timers.

### Queries

`query(kind, shape, filter, limit)` returns ids immediately (v1's `inspect` answers a step later).
Shape: all, circle, or distance range along a path. Filter: property bits, bloon type, tag, status,
excluded id. Order: nearest first (track order for "all"), ties by id. Fuel is charged per candidate
examined. Area damage is a query plus `damage`; the SDK may offer a `damage_area` helper.
Allowed in every hook. `before_damage` and `on_hit` run while the engine is mid-update, so stage B
must define and test what a query sees there (never a dead bloon).

## 2. Events

Baseline hooks stay. Added in v2:

| Event | When | Can change |
|---|---|---|
| `on_hit` | see below | - |
| `on_bloon_spawn` | created, including children | - |
| `on_bloon_layer` | layer changes on the same bloon | - |
| `before_leak` | about to cost lives | lives lost, cancel |
| `on_bloon_gone` | popped, leaked or removed (reason given) | - |
| `on_projectile_spawn` | created | - |
| `on_projectile_end` | expired or out of pierce (reason given) | - |
| `on_timer` | any named timer, any kind | - |
| `on_status_tick`, `on_status_end` | section 3 | - |

`on_hit` returns in v2: every landed hit (not immune ones), after `before_damage` and before damage
applies; it fires when damage is cancelled or zero (`status_only`), cannot change damage, runs once
per hit, and carries the source and projectile reference.

**Source**, on every damage and destroy event: attacker id, owning tower, definition, tiers, paragon,
cause (attack, ability, damage over time, status, mod), projectile id. It is a snapshot taken when
the attack or effect is created, so it survives selling the tower. This closes today's gaps:
ability attacks report "attack", damage over time knows only the credited tower, and a sold tower
loses its definition.

Cost: an event with no listener costs one bit test.

## 3. Statuses

Declared in the manifest, tracked by the engine, so a script does not run to count down.

```json
"statuses": [{
  "id": "poison", "on": "bloon",
  "duration": 5.0, "max_stacks": 8, "reapply": "add_refresh",
  "tick": 1.0, "tick_damage_per_stack": 1,
  "inherit": true, "immune": ["lead"],
  "modify": { "speed": 0.9 }
}]
```

- `apply(ref, id, stacks, duration, source)`, `remove(ref, id)`, `status(ref, id)` (stacks, time
  left, source). All immediate.
- `reapply`: `refresh`, `add_refresh`, `longest` or `ignore`.
- Bloon modifiers: `speed`, `damage_taken_add`, `damage_taken_mult`.
- Tower modifiers: `range`, `rate`, `damage`, `pierce`. These need hooks into native stat
  calculation and are the riskiest part; they land after bloon statuses.
- `on_status_tick` runs only if subscribed. Declared tick damage needs no script.
- Applying and ending order: by due step, then entity id, then mod id, then status id.

## 4. Visuals (after 1-3)

A status may declare `visual`: tint, icon, bar (stacks or time), effect. Scripts may set the same on
an entity directly, plus floating text. Presentation only: it never affects the simulation and is
not part of the co-op hash.

## 5. Determinism and limits

- **Existing gap to fix first:** `Game::coop_digest` hashes no mod state (bloon data, timers, tags,
  script state), so a mod desync goes unnoticed until it changes native state. v2 hashes data,
  timers, statuses and script state.
- NaN bits from Wasm are canonicalised before they reach simulation or hashed state.
- Fuel limits stay as now. New high-frequency events are skipped, not queued, when fuel runs out,
  the same way on every player.
- Per mod: 32 status types. Per entity per mod: 512 bytes, 8 timers, 16 statuses.
- Without mods, gameplay and state hashes are unchanged.

## 6. Stages

Each stage is one or more commits, with Rhai and Wasm tests, a no-mod state-hash comparison, and
`tools/rec/compare.sh` before merging (needs a machine with recordings).

| Stage | Content | Proof mod |
|---|---|---|
| A | versioning, name-resolved fields, mod state in the co-op hash, remove the replaced calls | baseline `wasm-shield` still runs. Done 2026-12-08 (`compare.sh` not run) |
| B | references, get/set, data, timers, queries | ricochet (retargets projectiles). Done 2026-12-08 (`compare.sh` not run) |
| C | new events, source snapshots, game-level mod shield | leak insurance / economy. Done 2026-12-08 (`compare.sh` not run) |
| D | bloon statuses, then tower statuses | stacking poison; tower aura. Done 2026-12-08 (`compare.sh` not run) |
| E | visuals | poison and aura gain tint and bars. Done 2026-12-08 (`compare.sh` not run) |
| Acceptance | Genshin session ports; no host changes should be needed | `genshin-reactions` |

Main engine risks: projectiles are removed at about a dozen sites in `game.rs`, which need one path
before `on_projectile_end` is reliable (done 2026-12-09: `game::Projectiles` / `End`, below); source snapshots add a field to projectiles and effects
(measure the cost without mods); tower modifiers touch exact native stat math.

## Stage B as built (2026-12-08)

Code: `renderer/src/mod_refs.rs` (shared by Rhai and Wasm), `Game::mod_apply_writes` /
`mod_fire_timers` / `mod_store_slot` (`game/mod_api.rs`), tests `game/mod_entity_tests.rs`.

- A reference is one integer, `kind << 48 | id` (1 bloon, 2 tower, 3 projectile): the same in Rhai,
  Wasm (i64) and `num` (exact as f64). A bloon reference follows the id, which a degrade's first
  child keeps; `layer` on `set` / `damage` rejects a stale one.
- Data and timers are "immediate" without a mutable game in hooks: a call's writes go to its own
  pending list, which its reads see first, and are stored on the entities right after the hook
  returns (a mod sees only its own, so nothing can tell). `intercept` now takes `&mut Game` for this.
- `set` and `damage` share one queue (max 4096 per step), applied in call order at the next
  boundary: after `on_tick`, or at the start of the next step. api 1's `damage_bloon` queue is
  applied just before it.
- Timers fire at the start of a step, before `on_tick` (after queued work and v1 queries), in the
  order due step, entity kind (bloon, tower, projectile), id, mod id, name. `Runtime::timer_due`
  skips the scan until something is due.
- Queries: bloons with health above 0 only (a pass can leave popped ones listed); from
  `before_damage` that includes the hit bloon at its health before the hit. Circle: nearest first;
  otherwise bloons furthest along first, towers / projectiles by id; ties by id then layer. Each
  candidate examined costs 10 Wasm fuel (Rhai: one operation per 16), as does each lookup.
- Projectile inheritance: `Game::mod_emit_slots` around every child emission found
  (contact, `map_now`, exhaust, track expiry, kinetic and area spawns, `emit_as` in the collision
  pass); the contact / exhaust tuples carry the parent's slots. Review (`mod-api-v2-stage-b-review.md`)
  found six more (Windlash, rods, FrozenRemains, chill shrapnel, Great White, Silas Rime) and an
  exhaust's EmissionOverTime; fixed (now `Origin`, below).
- `damage(ref, amount, tag, credit)`: `tag` reaches `before_damage` as `event.tag`
  (`Game::mod_damage_tag`), so a mod can tell its own damage.
- No mods: a scratch run (six towers, 15,000 steps, 10 rounds, 761 pops) gave the same 125
  `coop_digest`s as stage A (2199a3f0); `Projectile` and `Tower` grew 8 bytes each, nothing else.
- `shield` as a bloon field: dropped (owner, 2026-12-08). The only native shield is the map-wide
  Mana Shield; stage C adds a separate game-level mod shield instead.

## Stage C as built (2026-12-08)

Code: `renderer/src/mod_events.rs` (bits, sources, notes, the shield), `game/mod_event_api.rs`
(`Game::mod_source`, `damage_from`, `mod_on_hit`, `mod_before_leak`, `mod_drain_events`), tests
`game/mod_event_tests.rs`; user docs `mods/README.md`, "Events".

- `Runtime::notify`: one bit per event that a live api 2 script defines (and hasn't muted). Each
  engine site tests its bit; without listeners nothing else runs.
- `on_hit` / `before_leak` are intercepts at their sites (`damage_inner` after `before_damage`;
  the leak, before the Mana Shield). `on_hit` runs once per hit: further Bloon.Damage calls of the
  same hit (cleanse, morph, splash of a pop, DoT bursts, Galvanized stun) are `quiet`.
  Status-only hits: the 0-damage Bloon.Damage of an attack, and the effect-only blazing hits.
- Lifecycle events are derived at the end of the step (`mod_drain_events`): every bloon removal
  (`remove_bloon`, leak, `clear_bloons`) and regrowth leaves a note; an id still listed (or noted
  again) is a layer change, otherwise gone. New bloons: ids from `next_id` at the last drain.
  Projectiles: the uids live at the last drain plus those made since, against the live ones now
  (uids come only from projectiles); `retire_projectile` and the no-target expiry record the
  reason, anything else is `removed`. (Revised 2026-12-09: recorded at one place each, see
  "Small changes after stage E".)
- Sources are interned (`Events::sources`, index on `Projectile.mod_src` / `Effect.src`, 0
  unknown; at most 65,536, then 0). A sold tower's definition comes from its last source. Causes:
  an ability's ActivateAttack weapons (`mod_cause` while emitting), Moab Barrage, powers'
  `damage_all` are `ability`; effect ticks use the effect's source with cause
  `damage_over_time`; `damage` / `damage_bloon` from scripts `mod`.
- Shield (revised 2026-12-08, owner; **removed 2026-12-09**, see "Small changes after stage E"): `shield(amount, cap)` writes the native Mana Shield
  (`Game::shield`, f32; `mod_events::add_shield`), `Write::Shield` queued like `set`; the separate
  mod shield is gone. Leak order: `before_leak`, Mana Shield, lives. Native behaviour unchanged:
  a held leak still sets `took_leak_damage` (no ShieldPerRound refill next round, no
  lives-lost abilities / Vigilante buff), a `cancel` does not; the native refills
  (`ShieldPerRound`, `ProjectileCreateShieldOnPop`) cap with `dmin`, now at
  `max(native cap, Game::mod_shield_cap)`: the highest `cap` any mod has passed to a positive
  `shield(amount, cap)` this match (0 = none, so no mod is bit-identical; never lowered, so mod
  order does not matter). A mod shield above the native cap survives the refill and grows past it
  up to the mod cap, and a shield-on-pop hit adds up to it. Continue resets the shield to
  `start_shield` and the cap to 0; `no_mana_shield` modes accept a mod shield (there the native
  refills do not run: max_shield is 0) and the HUD shows it.
- Checksum: with an api 2 script, `Events` (notes, ends, marks, live uids, sources, last), the
  Mana Shield, `mod_shield_cap` and `took_leak_damage` (not hashed natively), every projectile's and effect's
  source index are in `coop_digest`.
- No mods: the scratch run in `mod_free_scratch_game_digest` (six towers with an upgrade and a
  sale, and one tower with leaks; 125 checksums each) gives the same digests as 6a142527. Growth
  (test build): `Projectile` 1272 -> 1280, `Effect` 120 -> 128, `Runtime` 872 -> 896 (24 of it
  the test-only event log), `Game` 8920 -> 9136; `Bloon`, `Tower` unchanged.
- Origin (2026-12-08): every emit function takes `Origin` (`Tower`, `Ability`, `Child(slots, src)`);
  there is no ambient emit state, so a new path cannot compile without choosing. A projectile's
  children outside a hit take its source's cause (an ability's stay `ability`), as do the later
  volleys of an over-time emission. Emissions of bloon effects are `Tower`, also when a hit of a
  child emission sets them off (no inherited slots).

## Small changes after stage E (2026-12-09)

- `bloon.properties` (field 106) and `bloon.lead` / `black` / `white` / `zebra` / `purple` /
  `frozen` (107-112), api 2, Rhai `get` and Wasm `entity_get` / `entity::properties`:
  `mod_refs::bloon_bits_of`, i.e. `Bloon::properties` (model bits, frozen, less Unarmor) plus
  query's camo / fortified / regrow / MOAB. One name table (`mod_refs::LEAD`.., used by statuses'
  `immune`). Game data (game.json `bloonProperties`) for the cases a mod can't get from tags:
  Zebra 6 (tags Zebra, Ice), Ddt 3 (+ camo by variant), Golden by variant (Golden 0, GoldenLead 1,
  GoldenLeadPurple 9, GoldenLeadPurpleZebra 15; tags only Golden / Camo / Fortified),
  Dreadbloon1-5 1 (lead) with `badImmunity` (not a property; the engine doesn't simulate the
  Dreadbloon's armour phases). Test `mod_v2_bloon_properties_are_the_native_bits`.
- One path per lifecycle event (as `Origin` for emission): `game::Projectiles`
  (`game/projectile_list.rs`) wraps the projectile list, derefs to a slice, and its only
  removing methods (`remove`, `swap_remove`, `retain`, `retain_mut`, `truncate`, `clear`) take an
  `End` (`Pierce`, `Expired`, `Removed`, `Spent` = from its pierce / lifespan), so a new removal
  site can't compile without one. Every removal is recorded (`Projectiles::ends`, a push; dropped
  at step start without an api 2 script), so the record doesn't depend on the runtime being in
  the game (it is taken out during hooks). The release reorder in `towers_phase` sorts the slice
  in place (stable, as before). Bloons: `Game::bloon_id(Birth)` is the only id maker, used by
  `spawn_at` and by `spawn_children`'s virtual layers (a layer popped through unlisted: its id
  lives on in its first child, which the old `next_id` range covered and a `spawn_at`-only
  record missed); `Birth::FirstChild` records nothing (the id carries on). Leaks:
  `Game::bloon_leaks` (moved out of `move_bloon_track` unchanged). The drain checks the
  projectile record against the uid diff (test-only `Events::unrecorded`). Test
  `mod_v2_every_removal_birth_and_leak_is_one_event` (17 towers incl. Druid lightning, Banana
  Farm pickups collected and expiring, spikes cleared at round end, Corvus, a sale; 9000 steps):
  each projectile one spawn and one recorded end (942), each bloon one spawn, at most one gone,
  one `before_leak` per "leaked" (36); it prints the removal sites reached (7 source lines; the
  collision pass's pickups / map / retire count as its two invocation lines). No mods: scratch
  and support digests equal 92102f01's.
- Query cost, measured (`mod_hook_cost_query`, `--profile game`, 2,500 bloons along the track,
  circle r 60, limit 16): 25,000 Wasm fuel per query (10 per bloon examined; 1/40 of a call's
  1,000,000, 1/800 of a step's 20,000,000), 30 us wall per query, 20 us after testing the shape
  before the filters (same result and fuel; `bloon_bits` only with `has` / `lacks`); an "all"
  query 37 us; through a Wasm `on_tick` the same per query. No spatial index added: 50 queries a
  step cost about 1 ms. Recommendation if mods need hundreds per step: a per-step query grid
  built lazily from `bloons` on the first circle query (not the collision `GameGrid`, which can be
  out of step mid-pass where `before_damage` / `on_hit` run), keeping fuel per candidate examined.
  No-mod digest of the 17-tower lifecycle setup (`mod_free_many_towers_digest`) equals 92102f01's
  (6fbc51c7...).
- Per-mod visual limits (`mod_visual::Visuals::share`): `MAX_SHOWN` 4096 looks and `MAX_TEXTS`
  128 texts split equally over the loaded mods (`Runtime::new` counts distinct `mod_of` ids, the
  same on every player). Past its share a mod's new look is not kept (replacing or hiding its own
  still works) and its new text drops its own oldest. Presentation only, not hashed. Test
  `mod_visual_limits_are_shared_per_mod`.
- Other limits one mod can use up for all (not changed; documented in `mods/README.md`,
  "Current limits"): the shared Rhai budget (100,000 ops per step, `Runtime::new`'s
  `on_progress`; the script running when it runs out is disabled), props 256 and widgets 64 in
  all (the command that passes them disables its script), `mod_refs::MAX_WRITES` 4096 per step,
  `MAX_DAMAGE` 512, `MAX_QUERIES` 64, `mod_events::MAX_NOTES` 16384 notes / ends per step and
  `MAX_SOURCES` 65,536 interned sources per game (then source 0). Recommendation: per-mod shares
  for the write queue and the Rhai budget, and refuse (status / dropped command) rather than
  disable at the prop / widget limits; the notes and sources limits are engine-side and far
  above what a game reaches.

- Mod shield removed (owner, 2026-12-09): `shield(amount, cap)` / `shield()` (Rhai), the Wasm
  `rtd6.shield` import and SDK `shield` module, the `game.shield` field (9), `Write::Shield`,
  `mod_events::add_shield`, and `Game::mod_shield_cap` with its clamps (36417d61: the round
  refill and shield-on-pop are back to the native cap only, Continue no longer resets it) and its
  digest entry. Leaks stay `before_leak`, the native Mana Shield (if the mode has one), lives; the
  api 2 digest still carries the shield and `took_leak_damage` (`before_leak` changes them).
  `leak-insurance` now banks points in its own state and spends them in `before_leak`. No mods:
  scratch / support / many-tower digest tests unchanged.

## Projectiles from scripts, as built (2026-12-09)

Owner request: mods spawn arbitrary projectiles (road spikes, mines, a bolt). Code:
`renderer/src/mod_spawn.rs` (templates, caps, `Spawn`, `Room`), `mod_refs::Api::spawn_projectile`,
`Game::mod_apply_spawns` (`game/mod_api.rs`), `Origin::Mod`; tests `game/mod_spawn_tests.rs`;
user docs `mods/README.md`, "Projectiles"; example `tools/mod_examples/trap-bloons`.

- Templates: manifest `projectiles` (api 2, at most 64): `{name, from, projectile}`; `from` a
  `power_projectiles` key or a JSON pointer under tower_tiers / heroes / power_projectiles,
  `projectile` merged with `mod_content::merge` (unknown field = error). Compiled after all
  content edits into the game JSON's `mod_projectiles["<mod id>:<name>"]`, so the final
  `GameData` load type-checks them and co-op peers get them. No from-scratch templates:
  `Proj` has no `deny_unknown_fields` and the exported projectiles come in 91 key sets (111-123
  keys), so a misspelt key in a full object couldn't be caught.
- Reference returned: the uid the projectile will get. A dispatched hook's spawns are queued in
  `Runtime::spawns` and made in `Game::mod_event_payload` right after the dispatch (nothing
  native in between), so `ref = next_uid at the dispatch + queue index + 1` is exact; each emit
  is checked to give exactly that uid, else the rest of the batch is dropped. In the same hook
  the reference is usable: `set` queues (lands at the boundary, after it exists), data / timers
  are kept (`Runtime::spawn_slots`) and stored after it is made, visuals are kept by reference,
  `get` answers id / owner / x / y only (velocity, lifespan can draw on synced RNG at emit).
- Hit hooks refused (0). A held variant (made at the next boundary, returning -1) was built and
  removed at the owner's request: a reference must name the projectile at once. Creating the
  projectile inside the hook would need mutable game access during hooks (`Api` and the Wasm
  `GameView` hold `&Game` for the call) and the runtime is out of the game then (source 0,
  `before_fire` unseen).
- `Origin::Mod`: cause `mod` (`mod_proj_source`), no slots; children inherit as usual.
  Mod spawns skip `before_fire` (`emit_inner`) so no script can cancel one or change its count.
  The emission is TrackPower's single one (`Game::single_emission`, shared with powers).
- Caps (all mods): 64 per step, 512 alive (`Runtime::spawn_live`, pruned from
  `Projectiles::ends` at the drain); hashed with the api 2 state. Owner: a tower reference or
  0 (no power_owner: its `actor` is a player action's, not deterministic for a script).
- No mods: the `mod_free_*` digest tests are unchanged (no-mod paths untouched beyond the
  `matches!(origin, Origin::Mod)` test in `emit_inner`, behind the FIRE intercept bit).

## Input events (2026-12-09)

Owner request: arbitrary mouse and keyboard events for mods. Code: `renderer/src/mod_input.rs`
(key table, batches, claims), `rrbtd6_coop::InputEvent` / `Action::ModInput`,
`Game::mod_input`; user docs `mods/README.md`, "Input"; example `tools/mod_examples/spike-drop`.

- Hooks (api 2, Rhai and Wasm, `mod_events::v2_only`): `on_key` (action down / up / repeat) and
  `on_mouse` (down / up for left, right, middle; move; wheel). Keys come from a fixed table of
  physical keys (US layout names, our own stable codes, `mod_input::KEYS`; others are not
  delivered); modifiers shift / ctrl / alt / meta. Mouse events carry world and screen positions
  and `over_map` (false over the HUD or off the ground). miniquad reports no extra buttons, so
  none are delivered. Payload fields: `player`, `action`, `key` / `code`, `button`,
  `x` / `y`, `screen_x` / `screen_y`, `over_map`, `wheel_x` / `wheel_y`, `shift` ..
  `meta`, `dropped`; `num` ids 173-183 for Wasm.
- Opt-in: capture runs only while a loaded script exports `on_key` or `on_mouse` (the macroquad
  input subscriber is registered the first time; nothing at all without such a script). Moves
  only for mods whose manifest says `input.mouse_move: true`.
- Determinism: input is local but hooks change the game, so every event goes through the player
  action path. A player's events since the last send form one batch (`Action::ModInput`, at most
  one per 0.1 s in co-op, as `Pointer`; once per rendered frame in single player): key and button
  events in order, then one move (the last position), then one wheel (deltas summed). It is
  applied where `ModPick` is, `Game::mod_input` under the player's actor, a step boundary
  (co-op: the frame's start; single player: before the frame's steps), stamped with the player
  slot. Co-op replays record frames, so they carry it. Caps per batch: 16 key and 16 button
  events (the rest dropped and counted in `dropped`), coordinates bounded (`InputEvent::valid`).
- Claims (the manifest's `input.claim_keys` / `claim_mouse`): since a hook runs a step later, a
  hook can't stop the game's handling; a mod instead claims keys or buttons, and the game ignores
  them during a match (`Binds::pressed`; mouse only over the map). A claimed key's or button's
  events go only to the claiming mod. Reserved, never claimable: Escape, Enter, Num Enter,
  F1-F6, F11 (the game's direct checks in `main.rs`), the modifier keys, left mouse (placing and
  selecting). The local `pause` binding is never suppressed. Two mods claiming one key: the
  first in load order has it, the other's claim is ignored, with a warning on its Mods card.
- Privacy: only while the window is focused, in a match, with no menu, popup or text field
  (sandbox, Named Monkey, mod modal) open; no text stream, no clipboard.
- Cost: each delivered event is one hook call from the script's step fuel (Wasm) or the shared
  Rhai budget; per step at most 4 players x 34 events. No listener: nothing captured or sent.

## Camera (2026-12-10)

Owner request (with the first-person mod): a mod-set world camera, an engine-side mouse look and a
pointer lock. Code: `renderer/src/mod_camera.rs` (commands, clamps, the store, the local view:
interpolation, look, lock; the math), `mod_runtime` `Command::Camera` / `CameraReset` /
`PointerLock`, `main.rs` (the fork, picking, the lock); user docs `mods/README.md`, "Camera";
example `tools/mod_examples/orbit-camera`.

- Commands (api 2, Rhai `#{op:...}` and Wasm `command`; SDK `rtd6_mod::camera`):
  `camera {eye:[x,y,z], yaw, pitch, fov, near, far, player, blend_ticks, mode, sensitivity,
  pitch_min, pitch_max}`, `camera_reset {player}`, `pointer_lock {on, player}`. `player` is a
  co-op slot; absent = every player. Only `eye` is required: `yaw` / `pitch` absent keep the
  view's current ones; `fov` 60, `near` 1, `far` 5000, `blend_ticks` 1, `mode` "fixed",
  `sensitivity` 0.15, `pitch_min` -89, `pitch_max` 89.
- Coordinates: Unity's. `eye[0]` is the map x and `eye[2]` the map y (the `x` / `y` of every
  other mod position), `eye[1]` the height above the ground (y up). Degrees. Yaw 0 looks toward
  +z (up the screen in the stock view), yaw 90 toward +x (right); pitch positive looks up. The
  forward vector is (sin yaw cos pitch, sin pitch, cos yaw cos pitch) (Unity's
  `Quaternion.Euler(-pitch, yaw, 0) * forward`). Test `mod_camera_forward_signs`.
- Limits: a NaN / infinite number or a `player` past 3 is an invalid command (disables the
  script, as any); everything else is clamped: eye to |x|, |z| <= 1000 and -100 <= y <= 2000,
  pitch to [-89, 89] (and to [pitch_min, pitch_max] in look mode), fov 20-120 (vertical, a
  perspective view), near 0.01-100, far near+1 - 20000, blend_ticks <= 600, sensitivity
  0.001-10 degrees a pixel. Test `mod_camera_commands_validate_and_clamp`.
- Smoothing: each command is a target. The view goes from where it is when the command arrives to
  the target over `blend_ticks` simulation steps, measured in render time (steps done plus the
  frame loop's fraction of the next: single player `acc * FPS`; co-op, whose steps come in
  lockstep frames, the real time since the last stepped frame over the time per step), so a
  command each tick with `blend_ticks` 1 moves smoothly a step behind. 0 snaps. Yaw takes the
  shorter way round. Test `mod_camera_interpolates_by_step_fraction`.
- Look mode (`mode: "look"`): the engine turns the local mouse's movement into yaw (right turns
  right) and pitch (up looks up) every rendered frame, `sensitivity` degrees a logical pixel,
  pitch within [pitch_min, pitch_max], whatever the game speed (paused or not), only while the
  window has focus and no game menu, popup, text field or mod modal is open. A command with `yaw`
  / `pitch` snaps the look to them; one without leaves the player's look alone (send the eye each
  tick, not the look). Look mode ends with a `mode: "fixed"` camera or a reset.
- The look is deterministic input: `Action::ModInput` carries `look: Option<[f32; 2]>` (the
  player's yaw and pitch when it changed since their last send; co-op `VERSION` 27), applied
  before that batch's events at the same step boundary (`Runtime::looks`, per slot, hashed in the
  co-op digest once set). Payloads: `on_key` / `on_mouse` carry `look_yaw` / `look_pitch` (the
  event's player's, after the batch's look; 0 without one) on every event; `on_tick` carries, once
  any player has sent a look, `looks` (`[[yaw, pitch]; 4]` by slot) and `look_yaw` / `look_pitch`
  = slot 0's (the single player, or the co-op host: read `looks[player]` for others); before any
  look `on_tick`'s event stays empty as before. Wasm `num` 184 / 185, SDK `input::look_yaw()` /
  `look_pitch()` / `look(player)`.
- Pointer lock (`pointer_lock {on}`): the cursor is grabbed and hidden
  (`macroquad::input::set_cursor_grab` + the hand cursor not drawn) while the match is in front:
  released whenever a game menu, popup, text field or mod modal is open or the window loses focus,
  and taken again when it closes. Escape always releases it, until the mod sends `pointer_lock
  {on:true}` again. While locked the game's pointer is the centre of the map view (clicks place,
  select and pick there; the HUD isn't clickable) and `on_mouse` moves carry `dx` / `dy`, the raw
  movement in logical pixels since the batch's last move (also unlocked: the cursor's movement);
  Wasm `num` 186 / 187, SDK `input::dx()` / `dy()`. `InputEvent::Move` carries `delta`.
  Platforms (miniquad 0.4): macOS hides the cursor and detaches it from the mouse
  (`CGAssociateMouseAndMouseCursorPosition`), raw deltas from the mouse events; Windows clips the
  cursor to the window (`ClipCursor`) and reads raw input (`WM_INPUT`); X11 grabs the pointer
  (`XGrabPointer`) with XInput2 raw motion; Wayland locks it with `zwp_pointer_constraints_v1` and
  reads `zwp_relative_pointer_v1` (a compositor without them: no raw movement while locked); none
  releases the grab on focus loss itself (we do). The moves' deltas while locked count from last
  frame's pin (`Capture::pin`: the grab adds raw movement to the pinned position). The game hides
  the OS cursor and draws its own, so the hand isn't drawn.
- Also changed: `on_mouse` positions (`screen_x` / `screen_y`, and the map position picked from
  them) were the window events' physical pixels, off by the HiDPI scale on a Retina display;
  they are logical pixels now, like `mouse_position()`.
- While a mod camera is active on this player: the world is drawn with it (perspective, the
  stock map viewport and aspect), picking (`render3d::pick_ground`: clicks, placement, range
  circles, the input events' world positions) uses the same matrix, and a pick behind the eye or
  past the eye box is no pick (`over_map` false); billboards (bloons, pops) face the camera,
  projectile and effect sprites turn about their own direction to face it, particles get the
  camera's right / up, MOABs and props stand on their real ground spot (the stock view's height
  offsets are for its 60 degree look), and points behind the eye aren't drawn by overlays. The
  stock camera path is unchanged without one (the fork is one `Option` test per use).
- Reset: `camera_reset`, a script disabled, a new match. Escape and the pause menu don't force the
  stock camera; the pause menu shows a "Reset camera" button (not in BTD6: `docs/DEVIATIONS.md`)
  while a mod camera is active, which shows the stock camera until the mod's next `camera`.
- Presentation only: the camera, its blend and the lock are not hashed (`Runtime::hash_state`
  leaves them out); the looks are input and are.

## Stage D as built (2026-12-08)

Code: `renderer/src/mod_status.rs` (declarations, instances, modifiers, inheritance),
`mod_refs::Api::apply` / `remove` / `status` and the query's `status` filter,
`game/mod_status_api.rs` (`Game::mod_status_step`), tests `game/mod_status_tests.rs`; user docs
`mods/README.md`, "Statuses".

- Declarations: `Manifest::statuses` (api 2 only, at most 32), passed by `content::compile` into the
  game JSON's `mod_statuses` with the mod's id (`Decl::owner`), so co-op peers get the same list;
  `Game::mod_statuses`, a status's key is its index.
- Storage: a status is a `mod_status::Status` in the slot owned by the bare mod id (script slots
  are `mod:script`), so statuses are per mod (16 per entity), hashed with the slots, shared with
  bloon children and kept through upgrades like data. Each instance copies its declaration's
  modifiers and flags (`Fx`), so `Bloon::speed_mult` and `damage_inner` read them off the bloon.
- Defaults chosen: `modify` applies once per status unless it declares `per_stack` (then
  `Decl::fx_for`: m^stacks by repeated squaring, add x stacks, clamped to one value's range; set at
  every `apply`, the only place stacks change);
  `refresh` keeps the larger stacks; a reapply never moves the next tick; `apply` with 0 seconds
  takes the declared duration; a status a script removes gets `on_status_end` ("removed") at the
  next boundary (hooks can't dispatch); a popped bloon's or sold tower's statuses end silently.
  Non-inherited statuses are dropped for every child, the first one too (as `mod_tags`).
- Ticks and ends: `Runtime::status_due` skips the scan until one is due (`None` without statuses,
  so `pending_entities` and the step gate are unchanged without mods); they run after timers,
  before `on_tick`. Tick damage: `damage_from` with `Hit::of(src, STATUS)`, `src` interned when the
  status is stored (`mod_source_in_hook`: the runtime is out of the game during a hook), tag
  `mod:id`, pops credited to the status's tower.
- Damage taken: `(damage + add) x mult`, rounded, in `damage_inner` at the top of a pass for hits
  that do damage, before `before_damage`.
- No mods: the scratch runs (`mod_free_scratch_game_digest`, 6 and 1 towers) and a support run
  (`mod_free_support_game_digest`: a Jungle Drums Village and a Berserker Brew Alchemist buffing
  four towers; asserts the buffs are on) give the same digests as 8673b87a. Growth (test build):
  `Game` 9128 -> 9192, `Runtime` 896 -> 936; `Bloon`, `Tower`, `Projectile`, `Effect` unchanged
  (`Slot`, on the heap, gained a `Vec`).
- Tower modifiers (second commit): `Buff::mod_status` (range, rate, damage, pierce), set by
  `compute_buffs_raw` around the unchanged native pass (`compute_buffs_native`) only for towers
  with mod slots, and read only where it is Some, so native values are bit-identical without a
  status. Not folded into the native fields, so `Buff::touched` (UpdatedModel) and the Trance Totem's
  range copy don't see it. Range: end of `range_with` (after the Fan Club floor). Rate: the
  weapons' `buff_rate` (both places it is set, so a change re-derives `rate_frames`) and the
  Gyrfalcon's thrash rate; before the model's `rate_min` floor. Damage / pierce: end of
  `Buff::projectile` (every damaging projectile and sub-projectile, chill shards and state emits,
  as Sub Commander / CallToArms reach them; damage also scales tag / type additives) and bloon
  effects' emitted projectiles (P-EFFECTBUFF). The track-point signature hashes the multipliers
  only when present. Not applied (no sound single place): damage-over-time ticks (bloon effects
  carry their own damage), sub-towers / pets (towers of their own), the Gyrfalcon thrash's damage,
  powers. Growth: `Buff` 472 -> 496. Proof mod `tools/mod_examples/war-drums`.

## Stage E as built (2026-12-08)

Code: `renderer/src/mod_visual.rs`; user docs `mods/README.md`, "Visuals".

- Status visuals live on the declaration (`Decl::visual`), never in `Status` / `Fx` (hashed).
  Script looks and texts: `Call::visuals` -> `Runtime::visuals` (not hashed), pruned in
  `mod_drain_events`. Calls return only gone / invalid from sim state and the compiled manifest.
- Icons: manifest `icons` -> `mod_icons` keys; decoded at `Catalog::scan`; `room_json` requires
  each in the room's files. Time bar: time left / declared duration, capped at 1.
- Renderer: gated on `mod_visual::active`. Tint is the body vertex colour (`anim::set_tint`) for
  towers and MOAB-class models (a tinted one leaves the instancer) and the sprite colour for the
  rest; icons, bars, effects and text are a screen pass (`draw_overlay`).
- Co-op: the room check (`coop/src/mods.rs`) refused every `api_version` but 1, so no api 2 mod
  could be in a room (a gap since stage A); it takes 1 and 2 now. No two-client room was run.
- Projectile tint (added later): scripts' looks only (`projectile_tints`; projectiles have no
  status visuals), `tint` / `seconds` accepted, the rest refused. Tinted paths: sprite, layered
  sprites, animated model, static / tweened model (CPU posed, not instanced), dart-mesh and fiery
  disc stand-ins, 2D view lines. Tinted projectiles are drawn after the others, so untinted mesh
  instances stay merged. Split / emitted projectiles have new uids: no look.
- Not done: projectiles' icon / bar / effect; tint of particle effects, translated-shader parts,
  lightning bolts; native particle effects as `effect`.

## Questions for the owner (defaults apply if unanswered)

1. May one mod read another's statuses? Default: read only, by `modid:status`; no data access.
2. May tower statuses stack with native buffs? Default: yes, applied after them.

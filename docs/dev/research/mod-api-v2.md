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
before `on_projectile_end` is reliable; source snapshots add a field to projectiles and effects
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
- Lifecycle events are derived at the end of the step (`mod_drain_events`), so they cannot miss a
  removal site: every bloon removal (`remove_bloon`, leak, `clear_bloons`) and regrowth leaves a
  note; an id still listed (or noted again) is a layer change, otherwise gone. New bloons: ids from
  `next_id` at the last drain. Projectiles: the uids live at the last drain plus those made since,
  against the live ones now (uids come only from projectiles); `retire_projectile` and the
  no-target expiry record the reason, anything else is `removed`.
- Sources are interned (`Events::sources`, index on `Projectile.mod_src` / `Effect.src`, 0
  unknown; at most 65,536, then 0). A sold tower's definition comes from its last source. Causes:
  an ability's ActivateAttack weapons (`mod_cause` while emitting), Moab Barrage, powers'
  `damage_all` are `ability`; effect ticks use the effect's source with cause
  `damage_over_time`; `damage` / `damage_bloon` from scripts `mod`.
- Mod shield: `Events::shield`, `Write::Shield` queued like `set`; leak damage goes Mana Shield,
  then mod shield, then lives.
- Checksum: with an api 2 script, `Events` (notes, ends, marks, live uids, sources, last, shield),
  every projectile's and effect's source index are in `coop_digest`.
- No mods: the scratch run in `mod_free_scratch_game_digest` (six towers with an upgrade and a
  sale, and one tower with leaks; 125 checksums each) gives the same digests as 6a142527. Growth
  (test build): `Projectile` 1272 -> 1280, `Effect` 120 -> 128, `Runtime` 872 -> 896 (24 of it
  the test-only event log), `Game` 8920 -> 9136; `Bloon`, `Tower` unchanged.
- Origin (2026-12-08): every emit function takes `Origin` (`Tower`, `Ability`, `Child(slots, src)`);
  there is no ambient emit state, so a new path cannot compile without choosing. A projectile's
  children outside a hit take its source's cause (an ability's stay `ability`), as do the later
  volleys of an over-time emission. Emissions of bloon effects are `Tower`, also when a hit of a
  child emission sets them off (no inherited slots).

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

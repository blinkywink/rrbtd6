# Mod API 2 stage B: review (2026-12-08)

Review of 6a142527 (stage B) on branch `wasm-mods-btest`. Spec: `mod-api-v2.md`. Code:
`mod_refs.rs`, `game/mod_api.rs`, inheritance in `game.rs`.

## Projectile inheritance: every emission site

Every projectile is built in one place, `Game::emit_native`, with `mod_data: self.mod_emit_slots`.
The only other ways to make one are the Druid / lightning split clones (`lightning_phase_one`:
`pr.clone()`, so they share the parent's Arc) and the release reorder (`towers_phase`, which moves
the structs and swaps uids). Inheritance therefore depends on `mod_emit_slots` being set around
each `emit` call that has a parent projectile.

| Site (fn) | Parent | Before | Now |
|---|---|---|---|
| `collide_pass` contact `emit_as` (5 sites), `map_now`, deferred / contacts tuple | projectile | yes | yes |
| `retire_projectile` track expiry (`track_expire_emit`) | projectile | yes | yes |
| `spawn_exhausted` (exhaust, `exhaust_line`, distance fraction) | projectile | yes | yes |
| `kc_explode`, `area_spawn_step`, `interval_shots` | projectile | yes | yes |
| `lightning_phase_one` splits (clone) | projectile | yes | yes (tested) |
| `state_emit` (FrozenRemains, EmitOnDamageWithState) | projectile | **no** | fixed |
| `rod_emit_hit` (LightningRodEmit: the rod) | projectile | **no** | fixed (tested) |
| `windlash_hit` arrows and WindVacuum | projectile | **no** | fixed (tested) |
| `great_white_hit` (bloonFollowProjectile) | projectile | **no** | fixed |
| `pre_damage_effects` chill shrapnel (IceShards) | projectile | **no** | fixed |
| `silas_rime_hit` explosion (SilasApplyRime) | projectile | **no** | fixed |
| exhaust EmissionOverTime (supply crate Collectables) | projectile | first volley only | fixed: all volleys |
| `rod_manager_hit` (LightningRodManager zap at a rod) | tower in-game, at a rod projectile | no | open, see Q1 |
| `gw_step` (GreatWhiteEffect explosion later) | an effect a projectile made | no | open, Q2 |
| Bloon-effect emissions: EmitOnTime sticky bomb (`step_native`), `emitOnDestroy` / EmitOnDestroy (`damage_inner`), `emit_pop`, `attach_carries_as`, DoT emits (`tick_bloon_effects`) | an effect on a bloon | no | open, Q2 |
| Towers a projectile makes (CreateTowerModel in the contacts loop), `fire_on_destroy` | tower | no (`spawn_sub` sets None) | open, Q3 |
| Tower weapons, `over_time_step` for weapons, `dup_per_emit`, `blazing_created`, abilities, powers, Geraldo, `cross_the_streams`, `charge_projectile`, `leap_step`, boss / map emits | tower or none | no (correct) | - |

Fix (narrow): `Game::with_mod_slots(slots, f)` (save, set, run, restore) and `Game::emit_child(p,
...)` (`emit_as` with projectile `p`'s slots), used at the six sites above; `OverTime.mod_parent` (the exhausting projectile's uid, carried in
the exhaust tuple, set only with mods loaded): each volley in `over_time_step` copies that
projectile's slots as they are then (none once it is gone). A snapshot taken when the entry was
made would hand later volleys timers that already fired on the parent, due in the past, which
`timer_due` may then skip until another timer is due. No gameplay change: `mod_emit_slots` only
feeds `mod_data`, which the co-op digest hashes only when some entity has slots.

Tests (`game/mod_entity_tests.rs`, all `#[ignore]`, need extracted data):
- `mod_slots_are_inherited_on_every_emission_path`: marks every live projectile each step and
  counts new projectiles by model with / without slots. Skywarden 4-0-0 (WindlashArrow,
  WindVacuum), 0-5-0 (LightningRod, Explosion), Bomb 0-0-2 (Frag, Explosion), Druid 2-0-0
  (LightningProj splits); tower shots stay clean. Before the fix: WindlashArrow 0/54, WindVacuum
  0/13, LightningRod 0/9 inherited (fails); after: all.
- Not reached by a quick tower setup (fixed the same way, untested in-game): FrozenRemains,
  IceShards, Great White, Silas Rime, the crate's Collectables. Skywarden's bottom path fired only
  about 13 shots in 1800 steps in the survey setup.
- `mod_bloon_slots_reach_every_descendant`: ZOMG, Rainbow and Lead popped several layers by one
  hit (the recursive `spawn_children`); every descendant carries the slot; a spawner bloon does not.
- `mod_tower_slots_survive_the_paragon`: three 5-tier Dart Monkeys to a paragon: the upgraded one
  keeps its slot, the sacrificed ones' slots go with them.

## Bloon and tower inheritance

- Bloons: all are made by `spawn_at`; only `spawn_children` makes children, and it copies
  `parent_mod_data` to every child (first child and copies), also through the overflow recursion.
  Boss spawns (`boss_round_start`, `boss_process`) are not children and start clean. Good.
- Towers: upgrades and the paragon change the tower in place (`buy_paragon` keeps `towers[t]`), so
  slots survive. Sub-towers (`spawn_sub`) start clean. Good.
- Style: the copy in `spawn_children` is spliced onto one line inside `if n == 0 { ... }` braces
  (`... } if parent_mod_data.is_some() { ... } if parent_mod_tags.is_some() { ...`). It is
  correct (applies to every child) but reads as if it were first-child only; worth reformatting.

## Bugs and risks

1. **Uid swap after creation (stage C risk).** The release reorder in `towers_phase` (P-NEWWEAPONS,
   ~line 28850) reassigns uid / cseq among projectiles made this step. Their `mod_data` moves with
   the struct, so no stage B bug, but once `on_projectile_spawn` (stage C) hands out references
   before the reorder, a reference would point at a different projectile. Fire the spawn event
   after the reorder, or swap the slots with the uids.
2. **Snapshot time.** Contact / exhaust children take the parent's slots as captured in the
   collision tuple (`pr.mod_data.clone()` when the hit is recorded), not at emission. Data a hook
   writes to the parent between the two (e.g. `before_damage` of a later hit in the same pass) is
   not seen by those children. Document it ("as of the hit") or capture later.
3. **Reset instead of restore.** `retire_projectile`, `spawn_exhausted` and the contacts loop set
   `mod_emit_slots = None` afterwards instead of restoring. Correct today (all top level), but a
   future nested call would leak or clear slots. Suggest `with_mod_slots` everywhere.
4. Timers inherit their absolute due step, so a parent's pending timer fires once per descendant
   (by spec). Mods cannot opt out per slot; see ergonomics.
5. Timers on an entity that goes away vanish silently (no `on_timer`, no end event until C).
6. Determinism: ordering is total everywhere looked at (timers by due, kind, id, owner, name;
   queries by `total_cmp` key then id then layer; slots sorted by owner; writes in call order).
   No hash-map use in `mod_refs.rs` or `game/mod_api.rs`.

7. **Pre-existing, not mods (found by the new test):** Druid 2-0-0 on Ceramics / Zebras from
   the test map (`game()`), a bloon every 30 steps, 1800 steps, no mods: freeplay seeds 2, 4, 7, 9
   panic in a debug build at `GameGrid::push`'s `debug_assert_eq!(self.of.len(), i)` (86 vs 85),
   via `lightning_phase_one` -> `instant_pass` -> `damage` -> `spawn_children` (nested) ->
   `spawn_at`. Same on 6a142527 without this change. In release the grid's per-bloon index lists
   would silently go out of step with `bloons`. `game()` is unseeded, so tests using it vary per
   run; the new inheritance test sets `freeplay_seed = 1`. Worth a sim session.
   Fixed: the lightning phase rebuilds only the broad-phase grid, so `GameGrid` could be out of
   step when `instant_pass` turned upkeep on; its writes now stop until the next fill. Not checked against
   recordings (none on this Mac).

## No-mod cost

`Projectile` and `Tower` +8 bytes; the contact / exhaust tuples +8 bytes; `Option<Arc>` clones of
None per emission; `OverTime` +8 bytes. `coop_digest` scans all bloons, towers and projectiles
with `any()` when no mod is loaded: O(n) per digest, small next to hashing. The exhaust
tuple +8 bytes (parent uid). Nothing measurable
expected; the stage's digest comparison (125 digests equal) still applies, since the fix touches
only `mod_emit_slots`.

## API ergonomics (suggestions)

- An `inherit` choice per mod (manifest: `"inherit": {"data": true, "timers": false}`) or per
  timer, since "explode in 60 ticks" copied to 4 children is rarely wanted. Statuses (stage D)
  already plan `inherit`.
- Route every projectile child emission through one call taking the parent (e.g. make `emit_as`
  take the parent index and drop the tuple slot copies), so a new native behaviour cannot forget
  inheritance. Then a debug assertion is possible: `emit_by.is_some()` implies slots were set.
- Expose the parent: `projectile.parent` (the emitting projectile's ref, 0 for a tower shot) would
  let a mod tell a child from a fresh shot without data tricks.
- Queries take a JSON spec on every call; for Wasm a pre-parsed handle (`query_prepare` once,
  `query_run(handle, x, y, r)`) would avoid encoding per call.

## Questions for the owner

1. Q1: Should the LightningRodManager zap (made by the tower at a rod projectile) inherit the
   rod's slots? Default: no (the game's EmittedBy is the tower).
2. Q2: Should emissions of effects a projectile left on a bloon (sticky bomb, DoT emits, Great
   White's later explosion) inherit that projectile's slots? Needs a slots field on `Effect`.
   Default: no.
3. Q3: Should a tower a projectile creates (Engineer sentries etc.) take the projectile's slots?
   Default: no.

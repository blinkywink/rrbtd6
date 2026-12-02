# Handoff: continue exactly where the last session stopped

Every session working on rrbtd6 reads this first and keeps it current. The goal now is making
every tower's simulation **exact**: each recording of the real game matches the clone frame for
frame. A session can run out of context at any moment, so progress is saved in small steps:

1. Pick the top item of **Now** (below). Work on it.
2. As soon as something is verified (a recording newly matches, a rule is confirmed in the
   decompile, or a dead end is ruled out): update **Status**, **Now** and **Log** in this file,
   then run `sh tools/checkpoint.sh "<one line: what changed>"`. That commits on `master` in
   this folder, so the next session sees it immediately. Don't wait for a big batch.
3. Never leave work only in your head: a half-finished idea goes in **Now** as notes
   (file:line, decompile address, recording + roundTime) and gets checkpointed.

Work directly in `C:\Users\Admin\Desktop\rrbtd6` on `master`. No worktrees, no new branches,
no `git push` of branches. Every commit is published to the public repo (owner, 2026-11-23: "we are
committed to the public repo, not just the local machine"): `tools/checkpoint.sh` runs
`tools/publish.sh` after committing; after a plain `git commit`, run `sh tools/publish.sh`. The
iOS IPA is never published.

Versions (owner, 2026-11-24): `VERSION` at the root (0.651 to start). CI tests and builds every
push, but a GitHub release (tag `v<VERSION>`, title "Version <VERSION>", shown on the website) is
made only when VERSION has none yet, and that deletes every older release. Raise it by 0.001 for a
player-facing update (small steps: the numbers must last until 1.0); 1.0 only once everything looks
and plays exact with co-op working, on the owner's word. `version.json` keeps "build" (the run
number) rising for installed launchers.

POWERS (2026-11-27): scenarios take "powers": [{id, frame, x, y}] (SimRecorder: UnityToSimulation.ActivatePower after that frame, `# power frame id x y`; the harness queues it); pending/powers has the nine Powers the clone builds (Super Monkey Storm, Monkey Boost, Thrive, Dart Time, Cash Drop, Road Spikes, Glue Trap, MOAB Mine, Camo Trap): 9/9 exact once a Power acts at the start of the next step (Game.queued_powers, HYPOTHESIS P-POWERQUEUE; the UI now queues too via queue_power; co-op's Action::Power still uses use_power at once). Tower Powers (placed as their power_towers TowerModel): Banana Farmer, Tech Bot, Portable Lake, Energising Totem exact; Cave Monkey: the game made no tower at all (no W lines for it), likely the recording profile owns none (an event Power) so ActivatePower does nothing; recordings dropped. Pontoon (Logs water) exact.

## Asset formats changed (2026-11-01)

Only matters when exporting or inspecting assets (simulation code is unaffected; details in
tools/EXTRACTION.md):
- Animated models: `skin.bin` (tools/assets/skin_anims.py) instead of `anim.bin` / `anim_q.bin*`. The
  runtime rebuilds the same frames. Read one with `skin_anims.float_frames(folder)`. Set
  `RRBTD6_VERTEX_ANIMS=1` on export_animated.py to get the old `anim.bin`. A few models keep vertex
  frames: grafted Sun Temple ones and any f32 can't match (IceMonkey AbsoluteZero).
- Audio: the game's own Vorbis as `audio/<clip>.ogg` instead of `.flac`.
- `tools/build_local_assets.sh` now just runs `tools/extract_all.py`; add new exports there, or a
  fresh install won't get them.
- Don't verify by launching the game unless the owner asks; check files and code.

Map mechanics: `maps/<key>/mechanics.json` (tools/assets/export_map_mechanics.py) has every game script of
a scene with its fields: Removeable (cost, area), MapEvent with triggers and actions, clickable items, route
rules (MoabOnlySplitter, AlternateRoundSplitter...), area buffs, prop animators. Nothing reads it yet; the
runtime knows paths, areas and the spawner rules below. `summarize_map_mechanics.py` prints what each map
needs. `mechanics.json` "parts" gives each model part's scene object (null: a NestedPrefab source, none left
after re-export); `maps/map_clips.json` and `maps/<key>/binds.json` have prop clips, controllers and bone
bindings. Map models are still static.

Map spawning: `renderer/src/map_routes.rs` routes AlternateRound, MoabOnly, BloonTagOnly and
AlternateRoundMultiPath spawners from map.json "spawner" (the map's first active PathSpawner, as
GatherMapBloonPathSpawners). Still open: RuleSplitter, AlternateBloonSplitter, BloonTagSplitter; exit splitters
of those types (Splitter.Rout is still round-robin).
Removeables and map events: `renderer/src/map_logic.rs` from map.json "logic". Events run on AfterRound, StartMap,
PreBloonSpawn and RemoveableSold, with Path, Area, Removeable, Sell and Event actions; `Game::areas` is now live
(disabled areas start off it). The buy button is hud.rs `remove_menu`. Not modelled: StartRound, SimTime and click
triggers, other actions (moving areas, projectiles, towers), RegenRemovable, Removeable.textKey and cost formulas,
towers destroyed by a new area, Path deactivation (no map uses it).
Start-of-round, sim time and lives-lost triggers are hooked in `game.rs`; lives are only hooked at leaks.
Not built yet: clickables, prop animation (bought objects without a display just vanish), NestedPrefab placement.
Bosses: docs/dev/BOSSES.md, with `renderer/src/boss_logic.rs` written and tested but not hooked up.
2 tests fail (2026-11-02): beast_tests::sub_commander and tests::necromancer_graveyard. (heroes_pop passes again:
lightning (Geraldo, Corvus, Druid) had stopped hitting once dontUseCollisionChecker skipped the collision pass;
`ProjectileSpec::lightning` keeps it there, P-LIGHTNING. The real Lightning.Process (@0x180cc84d0: GetTargets,
CreateSplit, CollideBloons) isn't built; Geraldo level 20 pops nothing in that test.)

Speed-only changes to `game.rs` must leave the simulation bit-identical. Check them with
`RRBTD6_SIGNATURE_TRACE=<file> cargo test --profile game -p btd6-game signature_trace -- --ignored` before and
after (simulation_signature every frame of a heavy mixed load, fixed seed; the files must be identical), plus the
recording regression with the same per-recording lines. `sim_bench` (RRBTD6_BENCH_BLOON picks the flood) shows
where the time goes.

Ground rules follow.

## Ground rules (from the owner)

- (2026-11-01) "Done" = fully exact: bloons AND projectile positions bit-identical (float drift
  isn't done). One tower at a time, one session; re-record that tower's scenarios with `# seed`
  just before working on it (only Ninja has seeds for all; Wizard half).

- Never guess: every behaviour comes from the decompiled game or a recording. Unproven rules are
  marked `HYPOTHESIS P-NAME:` in comments; verified ones cite `VERIFIED-DISASM @0x...` or the
  recording that shows them. The only intended differences are in DEVIATIONS.md.
- Don't ask the owner which task is next: take the top of **Now**. Only stop for real blockers.
- Commit whole files, including other sessions' old uncommitted work in them, as long as it
  builds and the regression below doesn't drop.
- Everything is unlocked; Monkey XP is display only. No tower or upgrade locks.
- NK online calls: allowed for features, never in bursts.
- Memory files live in `C:\Users\Admin\.claude\projects\C--Users-Admin-Desktop-rrbtd6\memory\`.

## Tools

- **Compare recordings**: `sh tools/rec/compare.sh wizard sub` (pending sets),
  `sh tools/rec/compare.sh --root dart boomerang` (top-level), `sh tools/rec/compare.sh --one
  pending/wizard/wizard_005.rec` (one, with the first-difference report). In `renderer/`,
  `RRBTD6_REC_AT=a..b` dumps the clone's bloons / darts / towers per roundTime for that range.
  Compare only CHIMPS (`mode=Clicks`) recordings: Monkey Knowledge is on in the owner's
  Standard games and absent in the clone.
- **Recording format** (`research/dumps/recordings/**.rec`): `F frame roundTime round cash`,
  `B id kind distance x y hp`, `W towerId weaponIndex lastEmission animStart rateFrames
  missedRate rotation x y`, `P id x y pierce rotation startX startY ...`, `H projectile bloon
  ...` (hits). Game coordinates; the clone's y is flipped.
- **Record in the real game**: `sh tools/mod/record.sh tools/mod/scenarios/<name>.json` (one
  launch per scenario, kills the game, replaces the Monkey Meadow save). First check
  BloonsTD6 isn't running (the owner may be playing). The game's `Mods` folder must hold only
  `SimRecorder.dll` (and `RustTD6SetupPreview/`); the owner's own mods (Mod Helper,
  HiddenIdentities) live in `DisabledMods` while recording. New recordings carry `# seed`
  (the game's random seed); copy them into `research/dumps/recordings/pending/<set>/`.
  Menu screenshots: a scenario with `"menu": "<MenuName>"`, optional `"menu_clicks"`.
  Rebuild the recorder after editing it: `sh tools/mod/build.sh`.
  Never let a scenario reach a game's last round end (CHIMPS round 100): the win still reached
  RewardsUI and gave the owner an Insta Monkey on 2026-11-02 (wizard_500_bad, now capped at
  7400 frames, before round 100's end at 7498).
- **Decompile**: `python tools/il2cpp/decompile.py "Type::Method"` (or a VA; it uses the newest Ghidra under
  tools/external/ghidra: the project is saved by 12.2 and 12.1.4 refuses it, every function then "missing"),
  `python tools/il2cpp/methods_of.py "Type"`, offsets in `research/dumps/field_offsets.json`,
  string/float literals `python tools/il2cpp/literal.py 0x...`, the class behind a TypeInfo slot
  `python tools/il2cpp/type_usage.py 0x...`. A vtable call at offset X is
  slot (X - 0x138) / 16.
- **Game data**: after editing `tools/assets/build_game_data.py`, regenerate with
  `ROOT=$(tail -c 4 local_extracted/game_model/sim_model.bytes | python -I -c "import
  sys,struct;print(struct.unpack('<i',sys.stdin.buffer.read())[0])"); python -I
  tools/assets/build_game_data.py local_extracted tutorial "$ROOT"`.
- **Performance**: `sh tools/simbench.sh` (five sim_bench runs of the test exe, late-game step
  averages; noisy, compare sorted medians). Profile without admin rights:
  `python -I tools/sample_prof.py -- <exe> sim_bench --ignored --nocapture` (build the test exe
  with `CARGO_TARGET_DIR=../target/prof CARGO_PROFILE_RELEASE_DEBUG=limited` for names; samply
  needs elevation here). Frames: `python -I tools/benchmark_frames.py --exe BTD6.exe --round 200
  --baseline-only --pairs 1 --frames 8000`, add `--profile` (with a game build from
  `CARGO_TARGET_DIR=target/gameprof CARGO_PROFILE_GAME_DEBUG=limited cargo build --profile game
  -p btd6-game`) for a `<label>.prof` report. `RRBTD6_BIDX_CHECK=1` checks every bloon index
  lookup against a scan (run the regression with it after touching bloon list mutation).
- **Build the game**: `RUST_MIN_STACK=268435456 CARGO_BUILD_JOBS=2 sh tools/build_exe.sh`
  (BTD6.exe in the project folder). If a build fails with a linker "unresolved external" after
  a crash, delete `target/game/game/incremental/btd6_game-*` and build again.

## Regression baseline (must not drop)

Current (2026-11-23): every set full, plus churchill 2 and brickell 3 (merge 17; spike 28, sub 35, mortar 26, bomb 35, dartling 26, sniper 35, bucc 36, dart 71, tack 26, alch 35, druid 35, ninja 35, ice 26, wizard 36, ace 26, spike 29, super 35, heli 27, boomerang 100, dart 72, mortar 27, desperado 35, dartling 27 after the 2026-11-20 additions). Run all of: `sh tools/rec/compare.sh ninja wizard alch bomb glue ice
sniper tack sub beast engineer desperado dartling mortar bucc druid super ace heli spike farm mermonkey village
paragon sky quincy gwen jones sauda obyn ezili adora brickell pat churchill combo moab logs maps maptowers merge village_std farm_std` and `sh tools/rec/compare.sh --root dart boomerang` (maps 82, maptowers 95, village_std 4, farm_std 1, sky 39, quincy 14, moab 5,
logs 3, dart 72, boomerang 100, paragon 12, adora 2, brickell 2, pat 2).

Last full run (2026-11-07): dart 70/70, boomerang 99/99, wizard 35/35, ninja 34/34, bomb 34/34,
glue 34/34, ice 25/25, sniper 34/34, tack 25/25, sub 32/32, beast 34/34, engineer 34/34, desperado 34/34
(+ pending/_desperado_g 5/5), and 0 for ace, alch, bucc, dartling, druid, farm, heli, mermonkey, mortar,
spike, super, village. Alchemist 34/34. Druid 34/34 (2026-11-09). Mermonkey 34/34, Banana Farm 25/25, Monkey Village 25/25, Spike Factory 24/25, Super Monkey 28/34 (2026-11-10; heli / ace / super re-recorded, old ones in pending/<set>_old). Full run 2026-11-10: every set above at full count (mortar 25/25, bucc 34/34). Monkey Ace 25/25 (2026-11-10): add `ace` to the regression run.
Unit tests (`cargo test -p btd6-game --release`, 2026-11-16): all 237 pass. Fixed the 5 that failed: paragon_degree_and_upgrade / round_bench (sacrificed towers stay until the end of the next step: tests step, the bench calls Game::remove_sacrificed), sub_commander (supports reach towers from the frame after their tower's first; Sub Commander's pierce is `pierce_all`), necromancer_graveyard (a new Necromancer attack has no track points until a round event: the test uses set_round), targeted_darkshift (co-op Darkshift now waits ds.delay through Tower.shift like single player; it teleported at once).
compare.sh now builds once and runs recordings in parallel (RRBTD6_JOBS, default 12): the whole
regression takes ~1.5 min. Run `sh tools/rec/compare.sh --root dart boomerang` and the sets you touched before each
checkpoint that changes `renderer/src/game.rs`.

## Status (recordings matching; update as they change)

| Tower | Match | Notes |
|---|---|---|
| Dart | 70/70 | done |
| Boomerang | 99/99 | done (paragon too) |
| Tack | 25/25 | EXACT (2026-11-05): seeking launch along the normalized line; a TravelStrait lifespan and an AgeModel each end a shot, the shorter wins (tack_520's meteors, 20 s). |
| Sub | 32/32 | done (2026-11-04) |
| Wizard | 34/34 | all re-recorded with R lines; done |
| Glue | 34/34 | done (mutator order, PostDegrade) |
| Ice | 25/25 | done (re-recorded with seeds 2026-11-02) |
| Sniper | 34/34 | EXACT (2026-11-05). Lost double shots end on MapBlockers (CollisionChecker, VERIFIED by the SimRecorder XS stack log) from the frame after they are made; instant shots take their bloon's height; Elite: SwitchTargetSupplierOnUpgrade also on placing at the tier, MOAB targets at the centre (GetTargets), the key from TargetEliteTargetting.Sort (@0x180de19d0, .ctor buffers), equal keys in GetTargets' order (leader, segments front to back, each in list order; SimRecorder ES lines); bounces from where the shot's Instant left it, lastBloonPosition on SetTarget, instant shots meet bloons by the grid's cell; RandomPositionBasic's angle uses 2 pi as a float; ability weapons numbered by ability order. |
| Bomb | 34/34 | EXACT (2026-11-05): ArcEmission.GetDirection takes the owner tower's current rotation (bomb_032's frags). |
| Desperado | 34/34 | EXACT (2026-11-06): an `unplaced` bloon (spawned, or made by an instant / line shot's pop, not moved yet) isn't met by grid collisions at all (040 rt 678). Earlier notes:  (2026-11-04: TheBlazingSun found through SimRecorder Q lines, 13 -> 19) re-recorded with seeds 2026-11-04. BloonDistanceRateBonus uses Attack.GetVisibleTarget Close, StandoffModel ported, Instant shots from throw markers start on the eject point. Open: 002 rt 1614, 003, 004, 005, 020, 025, 03x, 04x, 05x, 205, 250, 300, 320, 420_x, 50x, 520, upgrades_r30 |
; 2026-11-05 (first diffs moved, count unchanged): plain LineProjectileEmission ported (Emit @0x180c42910: 400 long, CollisionGrid.GetInLine samples at thickness, 3x, ... (MoveNext @0x18281ef30, address found with SimRecorder's getinline_movenext probe), nearest first, collided at once; the projectile sits at the start); instant / line hits now land as each attack fires (instant_pass before every attack: desperado_050 rt 73, pistol mark and rifle pop before the mark attack aims); FilterIfAttackHasTarget (@0x180c1ec30) on Attack.hadValidTarget (FindTarget's result when the weapon is ready). Next: BurstWeaponBehavior.Process with alwaysEmptyClip (@0x180c6c250, the shotgun's clip; desperado_005 rt 73-100: lastEmission 18 then 100). DONE 2026-11-05: fireBetweenRounds weapons run on Simulation.time (sim_elapsed, not steps); Vagrant counts in the weapon's own attack range (Q lines: pistol 60 counts a MOAB 42 away, shotgun 36 doesn't); BurstWeaponBehavior.OnRoundEnd per weapon slot (two weapons named "Weapon"). Next: 005 rt 78 a pellet's y step is 5.036886 in the game vs 5.0368857 (direction rounding), bloons differ from rt 90; pistol held too long (80 vs 12 throws). alwaysEmptyClip DONE (2026-11-05): a ready weapon with a part-used clip (from the frame after it became ready) aims at the point its attack range ahead along the tower's rotation (005 2360 -> 24 bloon frames, 205 bloons exact). NEXT 205 rt 139: those pellets start 2.05 off along the facing (eject point for an override target?). 250 (2026-11-06): bloons + weapons exact: a plain line collides inside Emit (before CalcRateFrames), and AttackMinimumRange.FilterTarget (@0x180dac2f0) applies in the visible-target queries of BloonDistanceRateBonus / Standoff. 005h MATCHES (2026-11-06, all 5 fresh runs match): VigilanteMutator.Mutate (@0x18124f180) also adds loseLifeRangeBuff / speedFrames x 1/60 to the first TravelStrait lifespan of each attack without fixedRange (shotgun pellets 15 frames under the buff, rt 3038). 032 MATCHES (2026-11-06): Zoned<Bloon>.BehaviorCreated: a bloon the round spawns goes into each Vagrant bloon zone it is in at once (rt 1001: a Black spawned 47.9 away counts for the rifle's shot; INFERRED not pops' children, desperado_003 rt 2634); this also covers 052 rt 2598 (replaces the buff-end zone refresh). 025 MATCHES (2026-11-06, fresh 025g too): EmitOnDamage's fragments are made before Damage.Collide's crit roll and carry the shot's crit roll as it is then (unrolled: each rolls at its own first damaging hit; rolled: never again). 004 MATCHES (2026-11-06): a bloon already knocked back takes Knockback again (a new mutator, full lifespan; INFERRED: Knockback.Collide's IsMutatedBy check isn't its own mutator's id): rt 261, a pellet a frame after the first two keeps the MOAB going back 12 frames. 052 MATCHES (2026-11-06): a mutator ending (Vigilante buff) comes after that frame's Zoned<Bloon>.Process, still at the old range: the rate is worked out from the zone refreshed with this frame's bloons at the zone's last range (rt 2598: 6 Zebras within 96, one new this frame, 117 frames). 003 MATCHES (2026-11-06): BurstWeaponBehavior.Process (@0x180c6c250) stores the alwaysEmptyClip point (Weapon+0xdc) as the weapon's frame ends, with the tower's rotation then; the next frame's shot uses that stored point (rt 952: the pistol turning the tower to a Lead first doesn't move the shotgun's point). (040 / 005h: one-off position frames.) EMITONDAMAGE + VIGILANTE WEAPONS (2026-11-06, 005 MATCHES, 003 bloons exact, fresh 005h 6 position frames): EmitOnDamage.Collide (@0xcbb8c0) asks Bloon.WillDamageBloon, its fragments are made before the hit's pops (005h rt 1338: pellet Shrapnel ids before the Desert Phantom explosion of the Yellow it popped); the Vigilante rate buff finds each weapon by (name, occurrence) (two weapons are named "Weapon": the shotgun took the pistol's rate, 005h rt 3002). 040: the fresh run (pending/_desperado_g/desperado_040g) matches; the stored one's rt 678 is a rare child-in-grid case. VAGRANT RANGE DONE (2026-11-06): VigilanteMutator.Mutate (@0x126e830) adds loseLifeRangeBuff to the tower and to every attack without AttackModel.fixedRange (+0x66); the 0-3-x attack is fixed at 40, the 0-0-2 one isn't (fresh 032g now matches, 002 still does). 030 / 050 / 250 MATCH: a Line emission's start adds the turned eject offset first, then the height (P-LINEEJECT). Open: 003 004 005 025 032 040 052. EMIT FROM TARGET (2026-11-06): the 030-040 rifle line starts on the Target, emitFromTargetLength (36) long, the shot itself at the barrel: 030 / 040 bloons + weapons exact (an instant shot is limited to its Target only with FilterAllExceptTarget (@0x180c1d3c0, ObjectId equality): 040's mark shot hits whatever it meets. Left: 040 rt 678 that mark shot meets child Ceramic 586 a frame later in the game (586 made at 677 by the MOAB's pop); 030 rt 673 1 ulp), 032 / 052 improved. 050 (2026-11-06): bloons exact to the end once the rifle's line shot can't collide after its sweep (Emit ends with canCollideWithBloons = false); 6 position frames left: rt 2938 a rifle shot's start 1 ulp off in y. MARKED TO POP PORTED (2026-11-06; 050 bloons exact to rt 1602, weapons same): Game::mtp_step + the activation's own check (no marking target -> execution at once, firing the next frame), FilterMutatedTarget inverse (need_effects), FilterMarkedToPop lineages; Instant destroyIfInvalid shots go at the frame's end once their target is gone. Was: MARKED TO POP (next, 050/052/250 rt 120): port MarkedToPop (Activate @0x180e3b6d0, Process @0x180e3c0b0): phase 1 marking attack (others paused) while its weapon is ready, it has a valid target and now - activatedAt < markingTimeFrames; else phase 2: marking paused, execution unpaused, executionStartedAt; FilterMarkedToPop lineages cleared. Models (Desperado-050 'Marked To Pop2'): marking attack (W3, rate 0.2) filters FilterMutatedTarget DesperadoMark (skip marked) + FilterMarkedToPop; its instant shot (destroyIfInvalid) adds DesperadoMark (layers 1, endless, kept on degrade) and, through MarkedToPopProjectileBehavior.SetTarget (@0x180ccc970), the target's lineage to its attack's FilterMarkedToPop (FilterBloon @0x180c1fe30 rejects any bloon with a lineage id in it). Execution attack (W4, rate 0.05): FilterMutatedTarget inverse (marked only) + FilterMarkedToPop; 300 damage instant. In 050 the marking attack has no target at 120 (the mark attack marked them), so execution fires at once (W4 at 120). DONE: an Instant shot with no lifespan lives till its target / pierce goes (050 rt 105 mark shot). 205 MATCHES (2026-11-06): the empty-clip override point starts from the tower raised 10 in display space (BurstWeaponBehavior.Process: +10, or ejectZ with RotateToTarget.useThrowMarkerHeight), so the tower doesn't turn for that shell. 005: the stored recording's rt 90 explosion split doesn't happen in fresh runs (pending/_desperado_g, 005g matches); 005h (fresh, HB radius lines) differs from rt ~? -> next. rt 92, bloons rt 173). 205 (2026-11-05): HYPOTHESIS P-DESTROYEMIT, a child made and popped through by the same hit emits no EmitOnDestroy (Desert Phantom explosions only where the Ceramics went; survivors' later ones as before); first position diff now rt 139, bloons rt 1260. DONE: RandomEmission's speed multiplier scales speedFrames (speed x 1/60) after it is computed (pellet steps exact). VAGRANT ZONE DONE (2026-11-05, 002 MATCHES): each Vagrant weapon keeps Zoned<Bloon>.inZone (IsInZone @0x18239f320, Process @0x18239f600): after the tower's attacks, the bloons within its attack range (2D, no margin); a shot counts that list, destroyed bloons included. upgrades_r30 MATCHES (2026-11-05): a new tower model (place / upgrade) recalculates rateFrames with BloonDistanceRateBonus / Standoff on the bloons then. 300 MATCHES (2026-11-05): bloons made anywhere in this step (also the towers' instant pops) skip this frame's Grow tick. 420_close MATCHES (2026-11-05): an instant shot on a bloon is pre-filtered by the bloon's grid cell (cell_pos) too, as its hit test (SimRecorder HS lines: the hit is CollisionChecker.Process -> CollideBloons, the shot still on its eject point) |
| Beast Handler | 34/34 | Exact. Re-recorded with seeds 2026-11-04. GyrfalconPattern ported from the disasm (fly_birds, GyrState): targets through GetGlobalBest (bestFirst/bestLast) then segment brackets of the handler's target type, snatch/hit around the target by Close bracket order, grapple uses the initial damage, held bloons are off track (Bloon.held: not filed, taken by range + radius) with blockSpawnChildrenCount (unmake_bloon), idle moves through Map bounds. Pets start a frame after they're made and sync the handler's target. CycleAnimation randomize draws. InstantDamage shot with a dead target stays till round end. |
| Engineer | 34/34 | EXACT (2026-11-05): Pin re-stun slot rule and duplicate non-cascading slows (SimRecorder S / M lines). |
| Ninja | 34/34 | done (all R-line recordings) |
| Alchemist | 34/34 | EXACT (2026-11-07): DamageOverTime ticks run in the order the behaviours were made, across bloons (Effect.seq), not the bloons' order: the list-order frames of 005 / 025 / 205 / 052. Re-recorded with seeds 2026-11-06. upgrades_r30 MATCHES (2026-11-07): attacks run in creation order across towers (an attack newer than one on a later tower is put off, `deferred_attack`: the Alchemist's brew attack made at rt 600 acts after the older Dart Monkey's), and a brew goes with its last shot, in that frame. ArriveAtTarget at a bloon times from its Position.z (20 once moved). TargetTrackOrDefaultAcidPool ported (Close-ordered in-range segments shuffled with syncedRandom.Next(i, n); points in turn, 2 up). A throw started at a point keeps it (and its height) until release. The acid-pool attack's bloon targets are points too (the bloon's Position, z less 180 boss / 120 MOAB / 20), and it takes its next track point only as a throw starts with no bloon (one per such throw). BREWS PORTED: thrown potions (ArriveAtTarget to the tower, z 0) landing on expiry (AddAcidicMixture/BerserkerBrewToProjectile.Exhausted): acid via TargetFriendly (MutatedOrder: one synced NextDouble per tower, unbrewed first; ignore list with the Village / GlueGunner rules; AcidicMixtureBuff vs PermaBuff exclusive), count maxCount (10), a re-brew adds maxCount up to cap (30); berserk via BrewTargetting (GetClosestTowerInRange, <=, later ties win; no tower already berserked); rateUp takes that fraction off the interval; a brew acts and counts down from the frame after it lands, its timer only while rounds run. ACID POOLS PORTED: AcidPoolEmission.OnEmit counts emits per tower (INFERRED), every alwaysPoolOnCount-th splash always pools; AcidPool.Process pools at lifespanFrames if alwaysMakePool or nothing hit, lasting lifespanFramesIfMisses more (002 / 003 / 502x match). Acid-pool points reshuffle on any model change, range included, even while the attack is off (052: transformation 121 / its end 1320), keeping the enumeration index; a throw at a point turns the tower as it starts; Total Transformation's morph ends lifespan + 1 frames on with fresh weapons (052 now bloon / position exact; 005 / 025 / 205 / 052 differ only in list order: simultaneous acid pops order their second children by path list, e.g. 052 rt 2577 8455 < 8600 < 8033, though b.order / path_rank as the DoT order breaks glue). A missed-frame double shot doesn't use up a brew's count (250 rt 137). The acid brew clears the Lead immunity bit of the tower's DamageModels (AddAcidicMixtureToProjectileMutator.Mutate); a brew's last frame doesn't buff that frame's shots (300 rt 799). A mutator with no exported behaviour (Rubber to Gold) is still kept (kind mark) for FilterMutatedTarget, its GiveCashOnPop cashMultiplier 1 as the mark's pop cash x2 (GiveCashOnPop.PreDegrade: pops x income x cashMultiplier + flat); Lead to Gold shows its LeadToGoldPopEffect with "${0}" of the cash (Simulation.CreateTextEffect), not the CashUp "+$"; bloon overlays come from GameData.bloonOverlayData (tools/assets/export_overlays.py: AlchemistGold -> <class>RubberToGold); RemoveBloonTypeModifier as RemoveDamageTypeModifier; lifespan -1 mutators stay (UnstableExplosion). MorphBloon ported (Bloon Master Alchemist: Damage for total health - 1 with children blocked, then the model becomes Red); a round-spawned bloon's Position.z is set in its spawn frame (120 MOAB / 20), so ArriveAtTarget at it arcs right; 005 / 025 / 205 are bloon- and position-exact, only list order differs (rt 1672: three acid pops of 2783, 2382, 2988 make their second children in path-list order 2783 < 2382, not creation order; ordering the DoT ticks by path rank broke glue). ArriveAtTarget.SetTarget on its bloon's destroy retimes an altSpeed shot from startPos to the new Target (3D, the bloon's z), startFrame kept (000_close). |
| Ace | 25/25 | EXACT (2026-11-10). Re-recorded with SimRecorder PM lines (PathMovement planes' AirUnit transform, t, onPath, takingOff, tt, pitch, lastBank, tpf; compared as kind 'plane'). PathMovement ported (Process @0x180d58bd0, FindCurrSupplier @0x180d583f0, TakeOffPath @0x180d5f100, Circle / FigureEight / CenterElipse GetPathPosition and lengths, TruncateVector2 and heading truncation, DeltaAngle / CapAngle180 / LerpAngle bank, TakeOffAnimation) in `fly_pattern`. Process order: the Attacks the tower has when its plane first moves come before its PathMovement (they fire from last frame's spot and rotation); an Attack an upgrade adds comes after it (fires from the moved plane: upgrades_r30's 1-1-0 pineapple). An upgrade re-picks the path supplier (one catch-up step). Weapons: only FireFromAirUnit ones start at the plane (Weapon.GetEjectPosition; Ground Zero at the tower), z = the plane's (0 before its first move, 250 after) + ejectZ (a z-0 Spectre dart hit a tree); non-Arc ones leave along the AirUnit rotation (EmitRotation) without a seek launch; an Arc is round 0 (or the rotation with useAirUnitRotation); ThrowMarker offsets spread across the shots turned with the rotation (Dart Storm). Pineapples: CheckAirUnitOverTrack.FilterEmission (@0x180c6df80, a targetable segment within 5), EmissionOverTime for air attacks (Emit @0x180c3a5b0 / Process @0x180c3a920, in Simulation.time, from the plane at z 250 toward TargetInFrontOfAirUnit), FallToGround (@0x180cbce30 / @0x180cbcd50). AdoraTrackTarget ported (`adora_step`: Process @0x180c84eb0, UpdateVelocity @0x180c85730, UpdateRotation @0x180c85340, Collide @0x180c84860; after the bloons move; search clock from creation; *Frames = x (1/60)). |
| Dartling | 25/25 | Re-recorded with seeds and cash 2026-11-07 (Locked at (-130, -22.9)). Weapons same in all 25. Done: RotateToPointer.Process (@0xdd6270) = SmoothDampAngle (@0xf20a60, Unity's SmoothDamp @0x183971800 in f32) toward the point raised by weaponEjectZ / tan 60, smoothTime = |RoundAngle(want - cur)| / rate, yVelocity per tower (`turn_vel`); the harness reads `# point`; EmissionWithOffsets randomRotationCone (one synced NextDouble a shot, (float)(d x cone) - cone x 0.5, the direction only); CreateProjectileOnExhaustPierce (@0xca4050 / Process @0xca48a0): where the shot is unless useBloonPosition, count / minimumTimeDifferenceInFrames per shot, not on map hits, and canCollideWithBloons = gap <= now - last + 1 (later hits in the spawning frame refused, and the next frame's); CreateProjectileOnBlockerCollide exported (map hits only); TravelStraitSlowdown.Process (@0xcf65c0): no lifespan, expires at maxDistance, slowdown / min *Frames are 0 (not serialized), so each pellet keeps its speed. Rocket Storm: TravelCurvyModel exported as straight travel, and TravelCurvy.Initialise (@0xcf5ee0) draws a syncedRandom Next() per rocket after the emission's draws (d d d n): 040 / 250 now bloon-exact. ROCKETS DO SWING (2026-11-07, recording 250 D lines): TravelCurvy.Process turns the direction 12 degrees a frame (turnRatePerFrame = 720 / 60 IS set on load) between initial +- maxTurnAngle (45), reversing at the bound (that frame's step is (rot - min) + min, i.e. it holds a frame); incrementing = (TravelCurvy.Initialise's Next() is even) (odd: first steps go down: 593 -39.2, -51.2, -63.2, -75.2, -75.2, -63.2 ...); the P line's rotation stays the initial one, only the direction (D) turns. PORTED (2026-11-07): TravelCurvy swing (`curvy`, `curvy_turn`) and the draw order (BaseEmit makes the rocket, so its Initialise Next() comes before RandomEmission's rotation draw: rotation = 4th draw x angle + tower - angle / 2, exact for all ten in 250): 040 / 050 / 052 / 250 bloon-exact; 040 / 050 / 052 / 250 MATCH: a RandomEmission with useMainAttackRotation takes the tower's stored rotation as its base and the projectile keeps the rotation it drew (not one rebuilt from radians / the direction). The initial rotations still don't fit RandomEmission with one base (250, angle 36, useMainAttackRotation): probe RandomEmission.Emit's base (main attack rotation chain) with SimRecorder. DARTLING 4xx BEAM (LineProjectileEmission @0xc43e80 with useLengthSpeed): the emission object keeps currentMagnitude across shots; Emit sets targetMagnitude = |target - start| and draws the line (Simulation.EmitLine) at currentMagnitude; Process (@0xc45bb0) moves currentMagnitude toward targetMagnitude by lengthPerFrame (6) each frame; projectileAtEnd (endProjectileSharesPierce) via emissionAtEnd at the line's end. Recording 400: each shot makes the line projectile at the eject point and the end projectile (pierce 50 both); their gaps per shot are 1.0 (rt 4, the first: currentMagnitude 0 then, so EmitLine seems to give 1 at least), 17.4848 (rt 16: = |target - start|, the beam grown past it), 7.3285, then 1.4835 for every later shot (the barrel 19.5 out reaching the Locked point as the tower turns): the end goes to the target once currentMagnitude >= targetMagnitude. The line projectile's D points back along the beam (414: (0.069, -0.998) with the tower at -3.97), the end one's forward. upgrades_r30 differs only from rt 1312, the same beam (4-1-0 bought at rt 1300). PORTED (2026-11-07, 400 / upgrades_r30 MATCH): currentMagnitude / targetMagnitude start at -1 (the 1.0 first gap is a length of -1: Simulation.EmitLine @0xb460a0 puts the end at start + (0, 1) turned by the tower's rotation x length, so it points back), Emit sets targetMagnitude = |Target - start| and draws at the current length, Process grows it by lengthPerFrame; the line collides along it at once and the end projectile is emitted at its end (`line_grow`, `line_end`, WeaponState.line_mag). Map-blocker clipping (FindBlockerIntersection) isn't ported. Open: 500 / 502 / 520 (Ray of Doom, first diff 500 rt 64: the clone's MOAB survives). Its LineProjectileEmissionModel: useTargetAsEndPoint and useTowerRotation off, useLengthSpeed on but no target length (so no growth: Emit's length is the constant 400 @0x183e5005c), ignoreBlockers off (Map.FindBlockerIntersection clips the end), projectileInitialHitModel (pierce 1, damage 140, LaserShock4 +20) and emissionAtEnd; the line projectile pierce 999 damage 30. Emit @0xc43e80: with an initial-hit model (and the line able to collide) each bloon on the line passing Projectile.IsCollisionValid gets an initial-hit projectile emitted at it and CollideBloon'd at once (H lines: 500 rt 52 shot 468 on MOAB 442 at health 60, rt 64 shot 487 at 10); the 50 between (30 + LaserShock 20) is the line projectile's own hit through the list CollideBloons the recorder doesn't log. Rotation with useTowerRotation off: the attack entity's parent rotation if any, else Vector2.get_Rotation(Target - start). TRIED (2026-11-07, reverted): 400 long along the tower's rotation + an initial-hit projectile per listed bloon gets the MOAB's first hit at rt 52 like the game (a 400 line along -45.9 passes ~24 from it: its circles reach), but the game's MOAB health goes 200 -> 60 (rt 52, initial 140 only) -> 10 (rt 64, then popped by the rt 64 initial hit): the line projectile's own 30 (+20 LaserShock) lands at rt 64 only, not with every list hit, and before that frame's initial hit. Leads: the line projectile collides normally at its own (start) position during its 3-frame life (MOAB 23.8 from the start at 64, 30.7 at 52), (LaserShock4 IS a DamageOverTimeModel, 20 every 0.95 s from 52 -> first tick ~109, so not it; the rt 64 +20 is the line's DamageModifierForBloonState on a shocked bloon). PORTED (2026-11-07): Emit's branch (@0xc43e80): with an initial-hit model and the line able to collide (Projectile.CanProjectileCollide @0xc8b920: not destroyed, canCollideWithBloons, pierce > 0) it walks the list to the FIRST bloon passing IsCollisionValid, makes the initial-hit projectile on it and CollideBloon's it, then the line CollideBloons the list after that one; the Ray of Doom draws 400 (no useTargetAsEndPoint) clipped by Map.FindBlockerIntersection (@0xf57390, `Game::blocker_clip`). 500 now exact to rt 75 (the MOAB 200 -> 60 -> popped at 52 / 64 as the game). NEXT 500 rt 76: the initial hit takes Ceramic 442 (nearest), the line then hits 506 and 515 but not 497 of three stacked Ceramics (H lines): CollideBloons' count argument is (int)param_2->0x3c - 1 (param_2 = Emit's 2nd argument: find which object / field, maybe a max-collisions count) or IsCollisionValid refuses 497. Checked (2026-11-07): param_2 is the line's ProjectileModel and +0x3c its pierce (count 998); CollideBloons/3 (@0xc8bd70) walks the list (IsCollisionValid @0xc8d840: destroyed / vtable 0x778 / FilterBloon / map LOS) and stops at the first CollideBloon that returns false. The clone's line hits all three stacked Ceramics; the game only two: add a SimRecorder probe logging the GetInLine list (ids in order) for the Ray of Doom's Emit. Keeping list collisions for both broke 500 / 502 / 520 further; growing the RoD line (target length) kept upgrades_r30 matching, so check whether 4-x-x -> 5-x-x keeps the emission state. NEXT (040 rt 185, 250 rt 125): the rockets' rotations don't fit RandomEmission's d x angle + base - angle / 2 with one base (250 rt 124: -39.2, -29.3, -55.5 from tower -41.32); RandomEmission.Emit (@0xc4a7a0) with useMainAttackRotation takes the main attack entity's rotation (+0x48 -> +0x60 -> +0x58 / +0x50 chain), and TravelCurvy.Process may swing them if turnRatePerFrame is set on load (check: the swing is +-maxTurnAngle 45 at turnRate 720 / 60). 004 / 025 / 205 MATCH (2026-11-07): RateBasedAnimationOffset.Initialise (@0xc908d0) sets the weapon's animationOffsetFrames = (int)(rate / baseRate x offset x 60) (the 0-0-4 guns leave 0 / 18 / 36 / 54 frames after their shared throw), and a RotateToPointer with rotateTower off turns its own attack from 0 (`aim_rots`), the gun's shots along it. 005 MATCHES: KnockbackMutator.Mutate (@0x1811e7110) picks light / heavy / MOAB by the bloon's current model, so a knocked Ceramic's children go back at the light multiplier (`Knock { m: [light, heavy, moab] }`). DONE 2026-11-08 (25/25): the Ray of Doom's Emit (@0xc43e80) passes CollideBloons OrderBy(GetInLine).Skip(i + 1), all lazy (SimRecorder CB lines: an Enumerable.Skip iterator over an OrderedEnumerable over GetInLine's iterator). Count / ElementAt find the first bloon passing the line projectile's IsCollisionValid (index i; none, no initial hit: a Camo Rainbow the 5-0-0 can't see). The initial-hit projectile is made and CollideBloon'd, and only then is the line's list walked: GetInLine again, so a bloon the initial hit destroyed is gone and Skip skips the next one (500 rt 76: three stacked Ceramics, the line on two). |
| Buccaneer 34/34 (re-recorded with seeds 2026-11-07), Mortar 25/25, Druid 34/34 (2026-11-09), Banana Farm 25/25 (2026-11-10) | | |
| Super Monkey | 34/34 | EXACT (2026-11-12): super_upgrades_r30 matches. Projectile.CollideBloon (VERIFIED-DECOMP @0x180c8b970) runs the projectile's behaviours in model order: the Super Monkey blasts' chance-0 WindModel is listed before the DamageModel, so Wind.Collide rolls on the bloon before the hit (rstack: the roll of 4287's hit that pops Red 4150); exporter `wind.first`, clone `pre_roll` / `wind_valid`. Earlier: DONE (2026-11-10): the Robo hands split (TargetRightHand <GetTargets>d__9.MoveNext @0x180df3eb0: A for the right hand's type, B for TargetLeftHand's (ctor @0x180de7b70: strong), m = Normalize((A - T) + (B - T)) + T, A stays right when (A.y - T.y)(m.x - T.x) - (m.y - T.y)(A.x - T.x) >= 0, else swapped; both must be valid or neither fires; `left_hand`), and an arm turned with rotateTower off stores its rotation relative to the tower and ejects through the tower's child transform (super_030 rt 973): 050 / 052 now match. FOUND (2026-11-11, not fixed yet): super_032's 5 position frames (rt 352-354 dart 2662, rt 352 / 364-365 dart 2953) are the RandomArcEmission angle 1 ulp low: game rotation 25.528013, clone 25.528011 (recording P/D lines; with the game's angle, D = Vector2.Rotate((0,1)) and v = D.x x 350/60 = 2.5138888 reproduce every game x bit for bit, the clone's 2.5138886 drifts only from rt 352). TravelStrait.Process is pos + velocity x elapsed (same as the clone). GetDirection (@0x180c4a000) sums (((r - angle/2) + offset) + k x slice + (float)NextDouble x randomAngle) - randomAngle x 0.5 in the clone's order, so suspect r (read from the arm entity's transform, +0x60 -> +0x10, i.e. the arm's stored rotation after RotateToMiddleOfTargets / RotateToTarget; dart made rt 319) or the draw: print r / rarc / sum in emit_native's RandomArc arm for rt 319. Back-solved from the recording's draws (rt 318 block: arm A Emit 0.8926 / 0.8378, dir 0.20800033; arm B Emit 0.02195 / 0.50166, dir 0.67234113): the game's arm rotation is exactly 27.86401 (arm A) or 24.149284 (arm B), the only f32 that sums to 25.528013; the clone's r is so 1 ulp low, most likely in the body + (arm - body) composition from 8c12257. Suspect: the clone composes with ONE body rotation (tr0 + (g - tr0), at both the throw-start store ~14323 and the release store ~14620), but the game stores g - body when the arm turns and adds the body back when GetDirection reads the transform; if RotateToMiddleOfTargets moves the body in between (store B1, read B2), the game's r is B2 + (g - B1). Test: print tr0 at the store and game_rot at the emission for rt 319 and see whether B2 + (g - B1) gives 27.86401 / 24.149284. Earlier: 030 21 / 032 7 position frames (rt 973: still 1 ulp in x after GetEjectPosition's single Vector2.Rotate by the arm's stored rotation, VERIFIED-DECOMP @0x180c4f390; next suspect the add order onto the tower position or the first move), upgrades_r30 rt 1572. SUN TEMPLE (2026-11-10): a tower made at a temple tier now runs temple_upgraded (OnTowerCreated -> ActOnSacrifice), mute reset to the harness's frame-adjusted weaponDelay (super_400 bloon frames 1691 -> 1440). Still: the game fires ~25 weapons (3..24) and a second entity ('tower 1', 124 throws from rt 226) with NOTHING sacrificed; the clone none. Not the CheckTempleUnderLevel mutators: Evaluate (@0x180c1ce10) = templeId matches && MonkeyTemple.ContainsTowerSet(set) && GetTowerSetWorth(set) < cost, false with no sacrifice. FOUND (2026-11-10): a temple MADE at its tier presets its worth (MonkeyTemple.OnTowerCreated / OnInstaPlacement @0x180d405c0: templeTowers = {1, 2, 4: 40001 (@0x183e501d4), 8: 0}; tier 5 trueTempleTowers {1, 2, 4, 8: 40001}; SetTempleSacrificeValuesFromModel @0x180d42d60 applies a group when its set is selected and worth >= (int)cost): `temple_created` (super_400 bloon frames 1440 -> 822, weapon 0 131 vs 129 throws). DONE (2026-11-10, later): the temple's mutators are applied one by one in the game's order. MonkeyTemple inserts each applied group's mutators (model order) into mutatorsToApply with a sorted insert (@0x181ffcdb0, recursive binary search @0x18014ca90 by SortMutators: priority descending, an equal priority goes in AT the probed midpoint), then OnTowerCreated mutates the model in that order (MutateFromCache). Simulated, this gives exactly the probe's weapon order (missiles v2, v1, plane, storms, arcane v3/v2/v1, missiles v3, glaives v3, blade, glaives v2/v1). Consequences now in temple_tier: the priority-20 stat mutators touch only the temple's own attacks (the sacrifice weapons fire at their raw rates: 30/48/78/120/300); Range (1) runs last over all. Mutate bodies VERIFIED-DECOMP: Reload @0x180c225f0 rate - rate*m; Speed @0x180c22830 speed*m + speed (compounds: 1.12*1.24*1.36); Size @0x180c21e70 radius*m + radius (assetSizeModifier on scale); Pierce @0x180c22180 + (int); Range @0x180c22a70 tower and attack range + v. Stat mutators carry their own CheckTempleUnderLevel too, so the exporter writes every mutator (TempleGroup.muts: priority, kind, value, attack index, condition, supports) and the upgrade path drops each failed one. The missiles never firing is just AttackMinimumRange 100 + MOAB-only filter (the MOAB sat ~40 from the tower). super_400 first position diff rt 225 (many projectiles) -> 226 (the plane's first shot only). DONE (2026-11-10, Ace exact): the PlaneSpawner sub-tower flies the Ace PathMovement port (its CirclePattern isn't selectable; a plane whose target type names no pattern flies its first). UseParentEject (EmitPosition @0x180c978e0): a weapon ejects from the tower's first Attack's first Weapon (the Arcane Blasts from the main blast, turned by its stored rotation, z 21.58). A SingleEmmisionTowardsTarget shot isn't seek-launched (its offset stands: Arcane Blasts +-40 / 80 / 120). FollowPath + TravelStrait (glaives): each frame's path point gets one TravelStrait step on top, TravelStrait's lifespan holds; FollowPath advances speed x (1/60) (1 ulp; boomerang still 99/99). Probe super_400: every weapon's throws now match. DONE: a carried parent's children are all made at its z (the blown MOAB's four Ceramics at 120, so they drift back in 3D at the game's speed); not for an uncarried parent (druid_500 rt 138). DONE: MoveWithWind.Attatched (VERIFIED-DECOMP @0x180ffec70): a distanceMax over 99999 is the bloon's distanceTraveled (the blown MOAB 54.31 back; super_400 0 bloon frames). DONE: AlternateProjectile.GetEmission (VERIFIED-DECOMP @0x180c69170): an alternate without its own emissionModel uses the weapon's (the plane's bombs go at their target). DONE: super_400 MATCHES. A towards-target shot whose target died in the throw aims at the Target's cached spot (emit_aim; a glaive along -67.23). TravelStraitModel.set_Lifespan (VERIFIED-DECOMP @0x181202b90): lifespanFrames = (int)(lifespan x 60 + 0.5), half up (a 0.875 s plane shot moves 53 frames); AgeModel's stays half to even. DONE: RetargetOnContact.Retarget (VERIFIED-DECOMP @0x180cd8170) on a FollowPath shot sets its Direction and Rotation; FollowPath.ProcessFrame lays the path from the start point turned by the rotation, so the glaive is re-laid along the new heading the frame it bounces (the game retargets before the frame's path move). NEXT: super_420_close rt 231: glaive 1031 (pierce 49) hits 11 of 12 Zebras in the game, skipping 1101 (same lineage 1106,1049,747 as 1092, which it hits) and hitting 1111..1148 twice at pierce 39; the clone pops all 12: collision candidate order / grid cells. Detail (2026-11-12): all Ceramics and their Zebra children sit at the entrance clamp (-73.98, dist 173.6); the hits on Zebras do nothing (0), so nothing degrades after the Ceramics; the visit order [1043, 1053, 1063, 1083, 1092, 1111..1148, 1111..1148 again, 1157] skipping 1101 (child k = 3 of 1043, spawned 20 behind) fits candidates gathered cell by cell from the BloonGrid, a bloon filed in two queried cells visited twice and 1101 filed (by its spawn spot, before the entrance hold) in a cell the glaive doesn't query. RESOLVED 2026-11-12: SimRecorder can now replay a game's seed (scenario "seed": SeedPatch sets GameModel.randomSeed before Simulation.Initialise @0x180b48de0); super_420_close / last / strong re-recorded with their own seeds all match (the old ones, object ids 9 apart, in pending/super_old/*_unseeded.rec), so that run's difference wasn't reproducible. super_030 / 032 / upgrades_r30 re-recorded with their seeds reproduce their differences exactly: real. DONE: RotateToMiddleOfTargets.ApplyRotation (@0x180dd5530) sets the tower's rotation to Rotation(sum of Normalized(Target.Position - tower) over the hands' attacks with a target); the arms store theirs relative to it (super_030 exact, super_032 rt 301). DONE 2026-11-12 (SimRecorder AT lines: each Attack's Target per frame): the body is set once, in the first hand's attack at its release, from its new Target and the other hand's still-held one at their frame-start positions; super_032 exact. (Old analysis: the game applies it only while a weapon is in a throw (model +0x28), with each hand's current Target, and before the arms compose (352: arm 0 with the frame's final 6.6377); the clone takes the last stored aims as each attack sets its aim (363: 50.63 vs the game's 50.11).) DONE (5xx): AttackMinimumRange applies to carried (off-track) targets too (no missiles at a MOAB blown back 71 from the temple); SubTowerFilter's createdProjectiles is per weapon (the True Sun God's second plane spawner isn't held by the first's projectile). super_500 re-recorded with WN / PM lines as pending/super_probe/super_500.rec: weapons all match. DONE: RangeSupport's lifespan step lands on the attack's first TravelStrait descendant: with an AlternateProjectile on the first weapon, the alternate's (the True planes' bombs 100 -> 120 frames, darts keep 53). super_500 / 520 match. DONE: a carried bloon moves at its speedFrames without Knockback's slowing (super_502 rt 289: knocked at 287, carried at the full 0.5208; a freeze still holds it, druid_400); super_502_* match. NEXT: super_upgrades_r30 (2026-11-12, SimRecorder rstack: synced draws with their native callers): the extra early draws (0.2430 at rt 1550, 0.1273 at 1551) come from Wind.Collide (@0x180cf7fd0) called by Projectile.CollideBloon (@0x180c8b970) during the main blast's repeated no-pierce contacts with Reds 4305 / 4150 (H lines with pierce unchanged every frame from 1546; rolls only from 1550, logged after that frame's H lines, so possibly a CollideBloon whose postfix didn't run); the clone never calls the wind code for such contacts. Earlier note: rt 1551: the 4-1-0's main blast (RandomArc, randomAngle 8) leaves along 70.65 in the game, 73.07 in the clone. The game's angle is exactly the clone's next-frame collision-pass draw (wind roll, 0.07544 from T = 74.0457): in the game the two wind rolls of projectile 4262's hits on Black 4158 / White 4166 (main blasts carry WindModel chance 0, a roll per valid hit) come BEFORE the tower's rt-1551 emission, in the clone a step later. Positions at frame 1550 are 22.4 apart (radius 9), at 1551 14.2: find why the game collides there before the throw (weapon animation 1: a deferred release?). Then super_420_* rt 231 (glaive 1031 skips Zebra 1101), super_030 / 032 (1 ulp), upgrades_r30 rt 1572. Then super_420_* rt 231, super_5xx (main weapon 246 vs 155 throws). Earlier: (2026-11-10, later) CritMultiplier ported (Initialise / GetProjectile @0x180c71590 / 0x180c71010: nextCritAt = syncedRandom.Next(lower, upper + 1) when the weapon is made, its ability attacks' weapons right after the tower's own (`temp_crit`), and after each crit). DistributeToChildrenBloonModifier (Collide @0x180cb9360): the hit bloon's own layer passes the overkill on (Tech Terror's blast through a MOAB's Ceramics). A Sun Temple made at its tier holds fire weaponDelay frames from Simulation.time 0 (MonkeyTemple.CanFire @0x180d3f010; the harness offsets by the recording's first frame). OPEN (NEXT): Robo / Tech Terror / Anti-Bloon hands: TargetRightHand's <GetTargets>d__9.MoveNext (@0x180df3eb0) takes its own type's target A and the left hand's type's target B, m = Normalize((A - T) + (B - T)) + T, and if (A.y - T.y)(m.x - T.x) - (m.y - T.y)(A.x - T.x) >= 0 the right hand gets A and the left B, else swapped (super_050 rt 118: left -46.54, right -64.5; the clone gives both the same target); super_040 rt 189 the right arm's eject; 030 21 position frames; 050 2 bloon frames; 4xx / 5xx: the temple's other weapons (3, 4) never fire in the clone. Earlier: | Re-recorded 2026-11-10. RandomArcEmission ported (Emit @0x180c49d20: two synced draws, an offset the start doesn't use; GetDirection @0x180c4a000: (rotation - angle / 2) + offset + k x slice + NextDouble x randomAngle - randomAngle / 2). Darkshift (StartDarkshift / Process / EndDarkshift @0x180e22bd0 / 0x180e225e0): the tower moves towerSpawnDelay frames after the activation, after that frame's attacks; a point-less Activate (the recorder's) goes to (0, 0). Knockback isn't applied by the hit that pops a MOAB-class bloon (INFERRED; super_004 rt 128). RetargetOnContact behind a TravelStrait in the behaviour list re-aims after the frame's move (super_004 rt 139). rotateTower-off attacks of a tower with RotateToMiddleOfTargets eject along their own aim (INFERRED scope). NEXT super_040 rt 74: the Tech Terror arms aim differently in the clone (game: both at -68.67, the shared target); then 030/032 (Robo), 050/052, 205/250, 300/320, 400-520 (Sun Avatar+), upgrades_r30. |
| Spike Factory | 25/25 | Re-recorded 2026-11-10 (old in pending/spike_old). checkCollisionInterval's timer runs only while canCollideWithBloons (Projectile.HasValidBloonCollision @0x180cabcf0); a CreateProjectileOnExhaustPierce with no gap turns canCollide back on every frame, so Super Mines piles collide in flight from their second frame. RandomRotationWeaponBehavior: one synced draw per shot at ProjectilesCreated, once for a weapon's missed-frame shots. One TrackTargetSupplier per TargetTrack attack (`Tower.track_sets`); ability attacks' lists are made after the tower's own first attack and kept between activations. StartOfRoundRateBuff on/off remakes the points (a round start only refreshes it). ActivateAbilityAfterInterval.Process (@0x180ce2b60): round time, fires when more than intervalFrames since the last try (first at once), Activate(true) (no cooldown; IsReady refuses while active, Ability.get_IsActive); its attacks act that frame and count their lifespan from the next. AgeRandom: Next(min, max) frames per shot. Ability weapons keep missedRate between activations (`temp_missed`, reset at round start). OPEN 052: the first storm fires on the placement frame (rt 1) where 050's fires at 2; 052 also has StartOfRoundRateBuff, whose mutator goes on in that frame. Both towers' weapon 0 fires at 1, so the tower does process at 1: ActivateAbilityAfterInterval.Process (@0x180ce2b60) only gates on Ability.CanUseAbility (@0x180df8db0: a count at f42080 == 0 and every behaviour of interface 0x184f6ffe8 on the tower's entity allowing it, vtable +0x8e8) and the interval, so in 050 one of those blocks at rt 1 and in 052 the model update clears it. The behaviours are the ability's IAbilityBehaviors (AbilityBehavior.CanUseAbility, slot 123): for Spike Storm ActivateAttack.CanUseAbility (@0x180e029b0): refused while active (slot 124); with rounds not active, only with model +0x71 and a weapon check. So at 050's rt 1 the round is likely not active yet as the tower processes; in 052 the round-start mutator's model update (StartOfRoundRateBuff.OnRoundStartSim) must let it through: check the round-start event order against Tower.UpdatedModel next. PORTED 2026-11-12: cancelIfNoTargets wants a tower attack with fireWithoutTarget or Attack.CanHaveTarget (@0x180dcb260: its activeTargetSupplier, set up at its first Process or a model update); with StartOfRoundRateBuff going on in the placement frame the storm goes off ahead of the tower's attack: Spike Storm's four lists made at Activate, its shots, the tower's list and shot, then the four lists again with the cursor carried (spike_052 exact to rt 129). Then: StartOfRoundRateBuff going on at each round start remakes the ability attacks' lists (cursor carried) before the tower acts (rt 129), coming off remakes only the tower's own (rt 308); the early storm's spikes start ageing next frame. spike_052 EXACT. |
| Monkey Village | 25/25 | EXACT (2026-11-10, re-recorded; old ones in pending/village_old). RangeSupport.MutatorTower (@0x180d795b0) also adds the model's TravelStrait lifespan x multiplier (or additive / speedFrames / 60) to each attack's first TravelStrait (both kinds add; ability range zones use the plain Mutator @0x180d79db0, range only: `Support.range_life`). Call to Arms (CallToArms.Activate @0x180e19600, CallToArmsMutator @0x181274ad0): global unless useRadius, never the village, mutates at once (no next-frame delay, `Support.instant`), rate / multiplier and pierce x multiplier on every projectile (`Buff.pierce_x`). Grow Blocker zones test the bloon's frame-start position. Monkeyopolis: cratesPerRound and (max(worth / valueRequired, 1) x cashFromCrate + baseIncome) / cratesPerRound per crate; STAND-IN: farms in range aren't absorbed yet (needs a recording with farms). RotateToTarget.ApplyRotation (@0x180dd7930): useThrowMarkerHeight aims from the tower raised by the weapons' highest ejectZ; rotateTower off turns only the attack (`Tower.ent_rots`), the shot ejecting along it, re-aimed at the release. SingleEmmisionTowardsTarget.GetDirection (@0x180c4d0f0): normalized(Target - eject point). A tower made at a tier takes its model's first TargetTypes entry (Tower.UpdateTargetType @0x180c19880; the 5-x-x ballista lists Last first). |
| Heli | 26/26 EXACT | Re-recorded 2026-11-11 with SimRecorder HM (heliTransformBehavior) and IN (the tower owner's InputManager cursor, active, ignore) lines; the harness compares HM positions as kind 2 and feeds IN as `Game.cursor`. PORTED (VERIFIED-DECOMP/DISASM): FollowTouchSetting.Process (@0x180db8c70: currentPosition = cursor while active, not ignored and IsPointOnMap; starts at the heli's spot), HeliMovement.Process destination switch (@0x180d2c950), ApplyMovement (@0x180d29c30), GetPointWithinMap (+-150 / +-116), UpdateRotation (@0x180d2d460: no turn within strafeDistance or while a RotateToTargetAirUnit applied; LerpAngle by rotationSpeed toward atan2(dir.x, dir.y)), RotateToTargetAirUnit.ApplyRotation (@0x180dd6e00: snaps to Rotation(target - heli) before the heli moves; recording heli_000 rt 14 -84.26471). Order: the heli's attacks, then its movement (move_helis after towers_phase). A Python f32 check of the movement matches heli_000-003/030/032 bit for bit over 3600 frames. FireFromAirUnit for helis: shots from the heli (z 250 once it has moved) along its rotation, the EmissionWithOffsets markers turned with it (recording heli_000 rt 14). Also: the heli transform's z is 250 from placement (heli_032/500); RotateToTargetAirUnit aims at Target.Position (a MOAB's targeted circle, heli_032) and on cooldown frames the attack keeps its target, the heli still turning to where it is now (heli_400 rt 388, heli_500 rt 152); TargetFirst/Last/StrongAirUnit go through BloonManager.GetTarget -> Targetting.GetTargets (MOAB centre, heli_400); AngleToMapCenter (@0x180c69c90) for the Support Chinook crates, synced Range(0, 1000) each (INFERRED P-CRATEROT: from rotation 0). MoabShoveZone.Process (@0x180d3bb00) ported: every 30 roundTime frames BloonManager.GetTarget First from the heli with IsBloonValid (@0x180d3b7b0: MOAB-class, filters, not another zone's, dot(heading, bloon - heli) <= 0, PercThroughMap >= 0.01) gets MoabShoveMutator (@0x18121ff50: speed x moab/bfb/zomg cap by baseId) for 30 frames of movement (heli_004 rt 99-128). Comanche Defence (not immediate) PORTED, heli_004 exact: decided in the tower's turn (bloon positions as the frame began), helis made after the towers act; Process gets elapsed (1), so they never retreat and only OnRoundStarted clears the flags; the minis stay locked where made, facing Rotation(-spot). Comanche Commander PORTED (heli_005/025/205 exact): its minis are made at the tower in the tower's turn (before its HeliMovement; they act and move from the next frame) in FollowTouch from there; HeliGroupOffset (CalculateAvailableOffsets @0x18102dbf0: (0,0), then rings of 15 r) gives every heli of the target type its slot in tower order; heliPositionsInRepulseRange (INFERRED P-HELIREPULSE, fitted exactly to heli_005 rt 2-40 by brute force over the lists): each heli, after an ApplyMovement, lists the others now within range (enter order kept), in use from its next move. RotateToTargetAirUnit turns first to the attack's held Target (alive, any range), then to a new one its search finds (heli_025 rt 2357). PursuitSetting.Attatched sets the target type Pursuit (an upgrade into 2-x-x switches). NEXT heli_upgrades_r30 rt 615: the 2-1-0 (Pursuit, weapons new: W 0/1 lastEmission int.MinValue) shoots a Lead 48 from the heli (attack range 42) a frame before the clone: in Pursuit the attack's target supplier is the PursuitSetting (PathSupplierHeli.GetTargets @0x180dcd9c0 -> Targets(attack.range) -> BloonManager.GetTargets from the heli, the static TargetType at +0x18); FOUND 2026-11-12: its turn -147.27158 = Rotation(the Lead after its rt 615 move - the heli after its 615 move), so the weapons act after the bloons AND the heli have moved; an upgrade that changes a kept Attack's weapon count rebuilds all its Weapons (recording: at rt 200 the 1-0-0 resets w0 = 59 to int.MinValue too), new objects at the end of the process list. DONE: the w0 reset is ResetRateOnInitialise (VERIFIED-DECOMP @0x180c90a80, ported); a heli's own HeliMovement now runs before its young weapons act. DONE too: a heli's young weapon (ready) moves the heli, then the bloons, then does its own FindTarget (fresh, First from the heli) and turns the heli to it (rt 615, 649, 1193); a heli's Attack made after it (3-1-0 Rotor Blades) acts after its HeliMovement (rt 901). The young weapon's own search is final (none: no shot, rt 1638), and the weapons are listed with the attacks in the order they were made (the 4-1-0's missiles after the Rotor Blades): heli_upgrades_r30 EXACT. Wind-carried copies: spaced k x min(26.7 / count, 8.6) behind the blown parent over the final child list (a multi-layer pop flat), then each its own MoveWithWind draw (heli_040 / heli_250 exact). DONE 2026-11-12: heli_050 re-recorded (seed pinned, with AT lines) matches; the old run (pending/heli_old/heli_050_unseeded.rec) can't be replayed (the heli follows the mouse, which differs per run). Old note: heli_050 rt 238 (checked 2026-11-12: Target.IsValid @0x180c09350 keeps a degraded bloon valid (same object, same id), and taking the degraded / new bloons off the segment lists changed nothing, so the clone and the game likely hold different bloons since an earlier throw, stacked at one spot until 238): the Marine (made at 123, so before these bloons) fires after this frame's collisions (Black 1481 degraded to Yellow, children 1894/1904/1914 made) and takes a bloon at -131.437, not 1481 (first in Path.bloonsList, at -132.17); all are held at 173.6 on one segment. Likely the segment lists' own order (a degraded bloon re-filed at the end of its PathSegment list) - check with a SimRecorder dump of the segment lists. heli_040/250: Downdraft wind children; heli_050 rt 238: Marine target at round end. Earlier notes, from the decomp in research/dumps/decomp/ComancheDefence: Process (@0x180d0bdf0: not immediate: activated25/50/75 by GetGlobalBest First's PercThroughMap >= 0.25/0.5/0.75 -> GetMeDaChoppas(1/2/3, its position), activationTime = roundTime; after durationFrames every heli Retreat; HasRetreated (DistanceSquared to its startingPosition < const @0x183e50040) destroys it; cooldownFrames after activation clears all three flags; OnRoundStarted clears them; immediate: keep reinforcementCount helis made at the tower), GetPositionOnEdgeOfMapClosestToo (@0x180d0b600: nearest of the four world edges, pushed 50 past it), CreateDefenceHeli (@0x180d0a950: TowerManager.CreateTower, target type, LockInPlace at its start, PatrolPoints default path, heli rotation = Rotation(start - ...)), Retreat (LockInPlace target type), CancelRetreat (Pursuit). PursuitSetting PORTED (recording heli_200_pursuit exact; Path.DistanceToPoint is the path's own line, 4 above where bloons are drawn on Tutorial): GetPath = lastDestination = FinalTweak(GetPursuitDestination(GetPursuitTarget())) (FinalTweak is identity), path [lastDestination]; GetPursuitTarget (@0x180dd1c40) = PathSupplierHeli.Targets(range 99999) (@0x180dcda20: BloonManager.GetTargets(range, the static First type, the heli's position, count 999999999, the attack's BloonFilter, cantTargetMoab/Camo)).FirstOrDefault; GetPursuitDestination (@0x180dd1730): no valid Target (or destroyed) -> lastDestination; else HeliGroupOffset.Update, heli lastGroupOffset = GetAvailableOffset, off = Bloon.radius (+0x150, from BloonModel.radius) x 0.5 + pursuitDistance (model +0x34), d = distanceTraveled + off; 0 <= d <= path.totalPathLength (@0x180f6f920): p = Path.DistanceToPoint(d) else p = bloon position + Bloon.Heading (@0x180fb8b10: (0,1) Vector2.Rotate by the path point's rotation) x off; IsPointOnMap(p) -> p, else Map.WrapLineAroundMapEdge(bloon position, p) (@0x180f61540: Math.FindIntersectionLineLine with each world edge, then WrapLineAroundMapEdgeIntersect @0x180f613f0 carries the rest of the length along the edge toward the nearer angle) -> it, else lastDestination. OnSwitchedTo sets lastDestination = the AirUnit's position. HeliMovement's Pursuit branch adds lastGroupOffset and GetPointWithinMap. Then heli_040 rt 2310 / heli_250 rt 2413 (wind children: Downdraft), upgrades_r30. heli_050/052 (Special Poperations): the Marine is made by the Spawner attack's CreateTowerModel positionAtTarget at the UsePresetTarget point (UsePresetTarget.SetTarget @0x180e0c390: the player's pick); recording heli_050 has it at (-92.96, -28.49), 20 from the heli, the clone at the tower: the harness takes it from the first tower made within 10 frames after the abilities; CreateTowerModel.useProjectileRotation off keeps the Marine's own rotation. heli_050 left: rt 238, the Marine's last shot of the round at a Yellow just made in a bunched group (target pick). OPEN: Pursuit (STAND-IN P-HELIPURSUIT), PatrolPoints, HeliGroupOffset (Comanche groups), repulsion list membership (INFERRED P-HELIREPULSE: HeliEnter/HeliExit are delegates), canMoveOutsideScreen / ignoreRepulsion flags, the heli step inside each tower's processing rather than after all towers. |
| Heroes (2026-11-23) | jones 3, sauda 3, obyn 3, ezili 3, adora 3, brickell 3, pat 2, churchill 2, benjamin 3, geraldo 3 | Open in pending/hero_open: churchill_l10 (2 frames, rt 2588: Explosion 6177 hits only 6145 there in the game, the clone also the two Greens popped out at 2587; they are hit at 2589). pat 3/3 (2026-11-26): Big Squeeze ported: DelayBloonChildrenSpawning -> PatsBigSqueezeWind (`Bloon::squeeze`; Process @0x181001b80: held at the shot's spot till framesAtStart (hit frame + 1) + lifespanFrames, then 3.5 a frame in 3D to its track point, off within 110.25 squared), HYPOTHESIS P-SQUEEZECOPY (only the squeezing hit's children held), P-SQUEEZEHIDE (held ones aren't off-track targets till carried back). pending/hero_new (9 open; Silas 3/3, DanD 3/3, Psi 3/3): etienne (2026-11-27 lead: in l03 the drift starts at rt 1410 because drone 35's pursuit target (pursuit_target, picked at its HeliMovement after its turn) switches from Yellow 59 (190.27 -> 191.93, path rank 2) to Blue 56 (194.64, rank 1, slowed to 0.73 a frame), both now in segment 27; until 1409 59 was in segment 26 and still chosen over 56 in 27, and the game keeps following 59 at 1410 (its destination +1.57). Tried and rejected: keeping the target while it lasts, picking it at the frame start, moving drones before their attacks, skipping unplaced bloons. Find which bloon GetPursuitTarget / PursuitSettingCustom.GetTargets really prefers (its sort is not First by segment then rank). PursuitSettingCustom.GetTargets (@0x180dd0b40): BloonManager.GetTargets(99999, currentTargetType, from a cached position, a BloonFilter of the attack); Close instead of First is worse. CORRECTION (later 2026-11-27): drone 35's type is Last (not First) and parent_sees passes both; Last goes by segment (seg_dist) then list order, so at 1410 59 (seg_dist 190.27, segment 27) and 56 (193.91, 27) tie and rank 1 (56) wins; the game switches to 56 at 1411 (its velocity then turns the clone's 1410 way), i.e. it files 59 into segment 27 a move later: 59 is younger than the drone, so at the drone's turn it hasn't moved this frame and its segment is from two moves back. Path.AddBloon (@0x180f6d270) files by (uint)(distanceTraveled / segment length) at Path.Process (clears and refills every segment), so 59 is in segment 27 in the game too; tried Last's tie within a segment by distance (furthest back first, by dist or seg_dist) for the pursuit only: l10 then exact to 1720 (bloons all exact) but l03 breaks at 522 with the same pursuit picks to 522 (unexplained), so not kept. Model that lag for bloons after the drone in the process list (segment-based parent visibility was tried: no change). Earlier guess: FilterParentTowerRange (`parent_sees`): the clone checks the bloon's exact spot against Etienne's range, the game takes the parent attack's GetVisibleTargets (segments / its own turn's list): 56 enters it at 1410 in the clone, later in the game. drones ported; l03 bloons and weapons exact, drones drift from rt 1409 (0.008 off); l10 weapons exact, 1 bloon frame off (rt 1659, from the drift), first position diff rt 1643: swarm drone 780 (Last) takes 834, the game keeps 837 on the same segment 25 (837 crossed into it at 1642). Tried for the Last tie: furthest back / latest segment entrant (both fix l10 and break l03 rt 461 / 522), a two-move segment lag (breaks l10 rt 939); l20 first diff rt 1308: the Close pet (540) moves to Bfb 8687 (listed first on segment 33) while the Last pets keep 8696 on the same segment (from 1309; a bracket's order is not plain list order: l03 rt 461 Last took the first-listed), bloons 1481), corvus 2/3 (2026-11-26: l03 exact; l20 exact (cut to 2494 frames) after mana / Dark Ritual, in pending/corvus. SpiritTowerMovement (`spirit_step`), SyncProjectileMovementToTower, Haunt (`Bloon::haunt` on every layer; + bonusEnergyDamage to damage types with bit 8; the last haunted bloon popped with no children emits the explosion, through the popped-through-layer path too; LimitByHauntSpell holds the Haunt weapon while any bloon is haunted), spell attacks off the Spirit. Hero weapon order (`unlock`, build_game_data hero_unlock): the recorder places a hero at level 1 and UpgradeToLevel's in one step, so level-1 attacks / abilities come first in the game's weapon list, then those the jump adds in behaviour order (fixes corvus_l03, keeps obyn_l20). Corvus's spell attacks (AncestralMight, Malevolence...) are `spell`: on the tower (in the weapon list) but paused. SpiritTowerMovement *Frames fields are (int)(seconds x 60) (R lines: Range(79, 180)). Corvus mana (2026-11-26 (2)): the recorder writes `CM owner availableMana isAttunementActive isRecovering` each frame (compare prints the first mana difference). Ported: CorvusManager.AddMana (cap 800) with Balance.ManaGenerationEquation (BalanceModel, level 8+: x3 below 10% of 800, x1 above 35%, linear between, truncated), AddCorvusMana (OnEmit amountOnEmit; Collide the hit's damage), SpiritualWill (manaPerSecond each 60 frames while the round's spawner emits, HYPOTHESIS P-WILLEMIT: spawns queued), Haunt mana (lowestLayerNumber x manaPerRbe at the first haunt, paid when the last haunted bloon goes), Attunement (level 20: the Spirit's acceleration and max speed x (mana / 800 x 0.2 + 1)). An attack with no Target*Model and fireWithoutTarget (Dark Ritual) has no Target: its Instant shot stays on Corvus. l03 mana-exact. Open: the Spirit's attunement damage (x2.5 scale), Spirit Walk (Corvus to (0,0) at rt 415, 15 frames after the abilities), spells. The l10 / l20 re-records get a Boomerang placed mid-run at 11.95,-23.41 (l10 rt 2044 once, l20 rt 2808 and 2495: after Spirit Walk; not the recorder's place code, cause unknown); corvus_l20_r80 is cut to 2494 frames (exact), l10's clean re-record is used. Open: corvus_l10 rt 2162: the Haunt (TargetStrong, VERIFIED-DECOMP @0x180def490: over GetVisibleTargets as First, the first strictly higher BloonModel.danger) takes Blue 659 (the path's lead, 342.9) over in-range Blacks 719 / 736 (Corvus at (0,0) after Spirit Walk); every game Haunt pick in l10 is the lead except rt 3481 (Blue 1800 at 762.1 over 1370 at 785.5). 2026-11-28: the game's Haunt (AT 392 1) takes Blue 659 at rt 2142 (its throw; at (0, 0) the Blue is 52.96 away, the Blacks ~29) and AT keeps 659 every frame to 2162 and on; Attack.FindTarget (@0x180dace60) only runs with newTarget (+0xa5) set, HasValidTarget (@0x180daeee0) keeps a live frameTarget: compare when the clone's Haunt re-picks. The clone's Haunt throw at 2142 goes to Black 736's spot (Strong: Black danger 6 > Blue 2). The Haunt AttackModel's filters (raw model): FilterOutTag Moabs / Golden, FilterInvisible isActive (VERIFIED-DECOMP @0x180c1fb70: drops BloonModel.isCamo); the Blacks aren't camo, not haunted (fresh spawns 1990 / 2009), Haunt has no damage: why the game passes them over is still open. Lead-only Strong fixes corvus_l10 entirely but breaks 40 *_strong recordings: the visible list after the darkshift is the suspect (Attack segments not refreshed?). 2026-11-28: ruled out for a plain move: Darkshift.EndDarkshift (@0x180e214a0) calls Tower.PositionTower(teleportPos, true) (@0x180c15230) -> Tower.UpdateThrowLocation -> Attack.UpdateThrowCache (@0x180db0d30) -> InitTargetPathSegments (UpdateRange, GetPathSegmentsInRange, SetVisiblePathSegments) for every attack whose byte +0x21 is 0, and StartDarkshift pauses nothing (HideTower, RemoveMutatorsById only); what +0x21 is (a Behavior base flag) is still unknown.), rosalia (3/3 since 2026-11-27: BloonsInRangeAttackSpeed counts the bloons as they were at the end of two frames before round the AirUnit's current position, radius range + 1, HYPOTHESIS P-BIRLAG; fitted on every shot of l10 and l20; older notes: rosalia 1/3: l03 exact. Ported 2026-11-26: RosaliaMovement (ApplyMovement from the disasm, UpdateMovement, GetPursuitDestination, GetHeight terrain while AirUnitModel.blocksPlacement else 250, UpdateJump / StartJump / EndJump with PauseAttacks; `move_rosalia`), FlightBoostAbility (TogglePursuit on for lifespanFrames, SwapProjectile.emitBoth), CreateProjectilesInArea (Scatter Missile: SeededRandom seed |(startedAt roundTime + n) x 0xccccccc|, `area_spawn_step`), KineticChargeProjectile (deploy ease sin(t pi/2) to a syncedRandom point, MOAB-only GetBloonTarget, fly travelSpeed/60, attach, Explode at 6000 taken / 600 frames / death with +min(4500, lost); `kinetic_step`), SwapProjectile eject A/B turned by AirUnit.Rotation, AttackAirUnit LOS and segment LOS from her z, shots from her z (260 flying). Also ported 2026-11-26 (2): SwapProjectile emitBoth (grenade from eject B during Flight Boost), ChangeProjectilePerEmit (10th laser a Palm Blast), DuplicateProjectilePerEmit (each boosted grenade counted twice: the 5th tripled), BloonsInRangeAttackSpeed (worked out as it fires; zone range + 1 round the AirUnit, start-of-frame positions), IgnoreCollisionAfterCollide ((int)(time x 60) frames), RetargetOnContact minDistance, on-contact emissions listed after a RetargetOnContact only when the shot lives on (after_retarget), TrackTarget: a pending ClearHitBloons clears before the look; STAND-IN P-FIRSTTARGET (a ClearHitBloons shot hitting its thrown-at Target looks next frame). rosalia 2/3 (2026-11-26 (3): l10 exact). BloonsInRangeAttackSpeed's zone is the Vagrant zone_in list (range + 1 round the AirUnit). Grenade Cluster (CreateProjectileOnContact after RetargetOnContact) only when the retarget finds a next target, spent pierce or not, fanned round the shot's rotation after the retarget (useProjectileRotation). STAND-IN P-FIRSTTARGET widened: a ClearHitBloons shot (Palm Blast) starts its TrackTarget on its thrown-at bloon. Open: l20 rt 1477, the zone count: Q-line stacks 14 at rt 1425 where the clone's list (bloons at the previous frame's end, round 1424's AirUnit spot) has 30 (her rt 1425 spot gives 29); rt 1596 / 1600 (boost end, jump) fit no timing tried.). |
| Paragons (pending/paragon) | 12/12 (wizard, ice, tack, bomb, ninja, spike, druid, sub, bucc, ace, engineer, sniper exact) | 2026-11-11: 10 more paragon recordings (tools/mod/scenarios/*_paragon_r40.json: three 5-0-0s, 0-0-5, 0-5-0, upgrade to paragon at frame 60). BOMB: CollisionChecker.Process (@0x180f31590) runs before the projectile lifespan Process, so a projectile at frames_left 0 still hits map blockers (rt 766). NINJA exact: supports go on in process order (a support tower before a tower placed the same frame reaches it on its first frame, its own after its first attack: one Caltrops list); a sacrificed tower does not process in its last frame (no W/AT lines at rt 61, only its sub-towers act); ProjectileOverTime.OnDestroy (@0x181004b20) with emitOnDestroy emits once more when the bloon object goes (MOAB-class pop / no children) or the mutator ends; Tower.AddMutator (@0x180c0a530) refuses every mutator on a Paragon or its sub-towers except artifact ones and AddParagonMutator (Support.AddMutator uses it only for onlyAffectParagon), so no Shinobi Tactics / Village buffs on paragons. SPIKE exact: an ability's TargetTrack lists are made in their tower's turn after its attacks (9, 25, 128x4, then the 0-0-5's); SpikeParagonDamageZone is SpiritOfTheForest with one zone (GeneratePositions / Update / AddObjectAtPosition the same; GetRange @0x180cb58b0 = currentGeneratedRadius) plus its DamageModifierForTag mods, Initialised at the purchase (184 draws at rt 61); a zone made after bloons runs after their Process (spirit_born, like the boomerang paragon orbit); the zone's ring growth runs in the tower's turn after its attacks; TargetTrack points are remade at the Paragon purchase and the next frame, under the current attack range; CreateProjectilesOnTrackOnExhaustFraction.Initialise shuffles the segments within range of (0,0) (the shot's Target isn't set yet: 22 every time), and at each round end every live pile reshuffles round its position (INFERRED: 25/12/27/12 at rt 2845, no MiniSpikes). DRUID exact: a zone made by a purchase doesn't run on its creation frame (the MOAB 47.97 away at rt 61 enters the 48 zone at 62); RandomPosition.Initialise shuffles at the purchase, after the vines' 184 positions (its 1771 Next(count) draws aren't in the R lines; the recording's first 184 placement draws aren't either). NOT YET MODELLED: DamageModifierForCashAmount on the vines' DoT (bloons die either way in this recording). SNIPER open: a bloon whose Process ran ahead of a newer attack (process_bloons_before) pops from where it is now (rt 181, the Paragon's shot after the MOAB's move); NEXT: TrackTargetAfterDelay (the shrapnel, no TravelStrait; decomp in research/dumps/decomp/TrackTargetAfterDelay): Initialise velocity 0, lastTargetSearch = roundTime, random = new System.Random(emmisionIndex + Simulation.time); OnEmit currentVelocity = maximumSpeedFrames, movementDirection = the shot's direction, Target cleared; Process: after delayFrames GetNewTarget (Random type: Next(0,4) -> First / Last / Close / Strong, BloonManager.GetTarget), moves (UpdateVelocity: accelerate unless the target is over startDecelerating degrees off, clamp min / max speed frames, turn up to rotation degrees, expire after lifespanFrames) while roundTime - lastSearch < 5, else retargets if invalid. PORTED (2026-11-12, uncommitted work of the previous session committed): AdoraSpec.after_delay / target_type, Projectile.tad (completedIntialDelay + System.Random(emmisionIndex + time)), FilterCollision until the delay, GetNewTarget clearing collidedWith and taking a Random type through typed_target_from; the shrapnel's path is exact to rt 226. Still first off at rt 227: shrapnel 684 (born 181) takes Ceramic 513 from health 10 to a Rainbow at 1 (H's third field is the bloon's health after the hit: 10 damage), while 674 a frame later takes the Rainbow to a Green (5 damage, the model's). The clone's 684 does 5. No R lines, no crit on the weapon, degree too low for +5; the Explosion child (damage 500, no filter) touches the Ceramic at 182-187 without damage (health stays 10). In frame 227 the order is "M deplete 513 1", "M copy 727", then "X expire 684" (stack through TrackTargetAfterDelay.Collide @0x180cef9b0: it Expires the shot when the bloon it collides with is its own Target; the shrapnel's damage behaviours run first), then the H line; nothing else touches 513 that frame and the weapon has no crit. A Harmony prefix on Bloon.Damage (13 params: float, object, 3 bytes, object, two BloonProperties, 4 bytes, object) does NOT work: the Il2CppInterop trampoline throws (234 NullReferenceExceptions in Memmove per run, no DG lines, the run's sim suspect), with __args or typed params alike; such a probe was removed and its recordings deleted. Established: the paragon degree is 1 (as the other 9 paragons), 613 is the main shot and 634-684 its six shrapnel (same model); 684's hit leaves the Ceramic a Rainbow at health 1 (10 damage) and 674's leaves a Rainbow a Green (5, or the excess spread over its children). SimRecorder now writes "HP proj bloon health-before bloonModel projectileModel" before each CollideBloon (works, no interop errors); probe recording pending/paragon_probe/sniper_paragon_r40.rec (same first difference). It shows: the single CollideBloon of shrapnel 684 takes Ceramic 513 from 10 to a Rainbow at 1, with no nested collision (the Explosion made on contact logs no HP/H of its own); shrapnel hits never hurt Blacks (1 -> 1 at rt 627-635, 653, 660), i.e. their damage is explosion-type although the Shrapnel's DamageModel has immuneBloonProperties 0; the main shot 613 hits the Ceramic at 182-187 for 0. SOLVED: the paragon's main shot has AddBehaviorToSingleBloonModel "SniperParagon:Inisghts" (collisionPass 1, layers 1, isUnique) with IncreaseDamageFromAllTypesModel amount 5 (GetModifiedDamage @0x180ff8470: damage + amount unless the bloon has armour): the MOAB popped by the shot at 181 leaves the mark on the Ceramic it became, so shrapnel 684's 5 is 10; the pop spends the layer, so 674's next hit is 5. Exported as a brittle effect after damage; sniper_paragon_r40 now to rt 228 (positions) / 233 (bloons). NOT YET: the "single" part (AddBehaviorToSingleBloon.Collide @0x180c81f70 builds the mutation id from the tower / projectile and may move the mark off the previous bloon) and the armour exception. FIXED: the shrapnel's System.Random is seeded with Simulation.time alone (emmisionIndex isn't set for an on-contact emission: all six of a hit draw the same target types, rt 193 / 228 all on 513 then all on 794); TrackTargetAfterDelay.FilterCollision (@0x180cefa30) after the delay lets through only its Target while that is valid (anything when it isn't; rt 233, shrapnel heading for 794 passes a Green). sniper_paragon_r40 now to rt 973 (positions) / 1004 (bloons). rt 973: the paragon's two shots at 941 make 12 shrapnel (1448-1558); at 953 (delay done) eleven take Black 945 (the furthest and the nearest: First / Close / Strong agree), only 1558 takes Last (1420), while the clone's 1558 takes 945 too. With seed = Simulation.time (957) Random.Next(0,4) gives 2 (Close) for all (the clone's DotNetRandom checked against a reference: 196 -> 0, 957 -> 2, 960 / 962 / 941 -> 1); no per-index seed (957 + k) fits eleven non-Last and one Last. GetNewTarget's mapping is 0 First, 1 +0x30 (Last), 2 +0x48 (Close), 3 +0x78. SimRecorder "TI proj emmisionIndex time roundTime" (TrackTargetAfterDelay.Initialise postfix) in pending/paragon_probe/sniper_paragon_r40_ti.rec: emmisionIndex is 0 for every shrapnel and the seed time is the F line's time of the frame they are made, so a batch of six shares one Random sequence (as the clone now does); the old recording's "12 at 941" were two batches (932 / 941). In the _ti recording (first off at rt 977, same kind): batch 941 (1460-1510): 1470-1490 take Black 935 at 957, but 1460 has no Target at 957 (PT -1) and takes Black 1340 (277.66, mid-track) at 958; the clone's twin (uid39) takes First -> 427 at 958. So the game's 1460 found nothing on its first GetNewTarget (filtered: line of sight / its collidedWith?) and searched again the next frame (not 5 frames later): PORTED: on the frame the delay ends Process searches (GetNewTarget), then — the frames since lastTargetSearchElapsed (Initialise) being >= 5 — goes on into the every-5-frames check the same frame, which searches again when the Target is invalid (a second Random draw). The _ti batch's seed 955 draws Close, First, Last: 1460's first two find nothing, its 958 search (third draw) Last -> 1340. _ti now to rt 985. GetNewTarget's BloonFilter is IsBloonValid (@0x180c84d00, AdoraTrackTarget's): Projectile.FilterBloon and, unless the model ignores blockers, Map.IsTargetLineClear(bloon, shot) — likely why 1460 (leftmost of its batch, off the top of the map) finds nothing (the clone's seek_valid already tests line of sight from the bloon's height; using the shot's z 120 instead changed nothing). STILL OPEN: the original recording's 1558 (seed 957 draws Close, Close, Close, Strong, Last, yet 1558 has 1420 at 953); _ti rt 985: shrapnel 1420 (batch 933, seed 947: Last, Close, Close, Close, Strong, First, ...) took 1372 at 945 (Last), lost it at 953 (Process top: FilterBloon / line of sight), 1340 at 955 (Close), lost at 956, nothing at 960 / 965, then 1521 (198.9, between 1539 at 181.1 and 1372 at 216.7) at 970; the clone's twin takes the 1372-like 611 at 970. SOLVED (rt 970): BloonManager.GetTargets (@0x180fcacc0) sorts the brackets only for First / Last / Close; for Strong, Targetting.GetTargets (@0x180fdbe70) takes Targetting.GetGlobalBest (@0x180fdb5f0: Path.FindBestBloon's strongest, highest danger, ties strictly further along) when it passes the filter, else the first valid bloon in GetPathSegmentsInRange order (paths in order, segments ascending = least far along first, list order within) — strong_target_from; the clone's 1420 now takes 1521. _ti now to rt 998 (pending/paragon still 973; the paragon_probe/sniper_paragon_r40.rec HP probe was already off at rt 213 before this change). rt 998: when Black 935 dies (997), batch 941's shrapnel 1470/1480/1490/1510 retarget to the leader 1140 (First, their second draw of seed 955) but 1500 takes 1547 (189.5, near the start: Last, i.e. a third draw), while the clone's twins all take the leader. No tree blocker lies between 1500 (-87, 43.6) and 1140 (-50.8, 1.7), so not line of sight: 1500 must have made one more draw earlier (a failed first search at the delay end, as 1460 did, or a lost-target retry); BloonManager.GetClosestTarget (@0x180fc9bf0) is the clone's seek_pick (nearest bracket first, its first valid bloon). Clone draw log (uid39-44 = 1460-1510): uid43 (1500) draws Close at 953 and First at 998, as its batch-mates; the game's 1500 acts as if on its third draw (Last). The polygons (clone frame) never block 1500 from 935 (953-997) nor from 1140 at 997, so not line of sight; TrackTargetAfterDelay.Process (@0x180cf02c0) drops the Target at the top when Projectile.FilterBloon or Map.IsTargetLineClear(bloon, shot) fails, and its every-5-frames check (958, 963, ..., 993) re-draws when invalid, so some frame made 1500's 935 invalid for one check only (it re-took 935 with First). Projectile.FilterBloon (@0x180c8c980) is HaveAlreadyCollidedWithBloonInLineage plus the shot's static filters, so not that either (after the delay it only collides with its Target, which expires it). Target.get_IsValid (@0x180c09350): the bloon not destroyed, its ObjectId (+0x14) still the Target's cached one, and a virtual (+0x778, likely untargetable) false. FOUND (2026-11-13): the shrapnel's System.Random seed is the emmisionIndex its POOLED OBJECT held from its previous projectile + time: the factory creates and Initialises the projectile (TrackTargetAfterDelay.Initialise reads emmisionIndex) before Emission.BaseEmit (@0x180c3dce0) writes the new one (ArcEmission passes 0..n-1, Single 0). Probe recordings pending/paragon_probe/sniper_paragon_r40_tg.rec (TG: every GetNewTarget, same run as the main recording) and sniper_paragon_r40_pool.rec (XO: each destroyed projectile's object pointer + emmisionIndex; TO: each shrapnel's pointer): batch 941's 1548 / 1558 had indices 4 / 3 from reused shrapnel objects; the rt 605 / 613 batches got NEW objects (0) although the rt 181 batch's six were freed at 226-233 (other projectiles took them); later batches reuse shrapnel / explosion objects, ranks not plain LIFO. PORTED: Projectile.pool_emit (the object's previous emit_index via proj_obj_emit) seeds the Random. NOT EXACT: the clone's projectile pool (proj_pool, LIFO, freed at proj_flush) hands out different objects (its rt 607 batch gets 3 / 4 / 2); FIFO is no better. Pool data (sniper_paragon_r40_pool.rec now also has PO: every Projectile.Initialise with its object pointer, stale emmisionIndex and model id; 332 projectiles, the 0-5-0 / 0-0-5 shots being instant): one pool shared by all projectile models (Shrapnel reuses Projectile / Explosion objects, Collectables reuse Shrapnel ones); within a batch the reuse runs from the most recently freed object back (stack-like), but objects freed at rt 226-234 (just before round 40 starts at 235) are not taken until rt 1868 while NEW objects are made at 605 / 613 with them free; a plain LIFO / FIFO / per-model replay of the XO / PO lines fits 8-23 of ~170 reuses. HYPOTHESES to test on this data: the push order at the flush differs from the X destroy order; objects freed across a round start sit elsewhere; an object returns only once its display is gone (would not be reproducible from the sim). (Emission.BaseEmit makes the projectile with FUN_1818625c0 = Entity.AddBehaviorFromModel on an Entity it got from *(emission.sim + 0x60): the pooled object is the behaviour on a pooled Entity; trace the entity factory's Create / Destroy next. Behaviours come from FactoryFactory.CreateBehavior (@0x180fa1020), a Factory`1 per type, flushed every 60 frames as the clone's proj_flush; yet the rt 181 batch's six objects, X-destroyed at 226-233, stay out of the pool until rt 1868 while only 17 objects exist by rt 606: the entity / factory entry likely stays live after Projectile.OnDestroy (another behaviour or its display keeping it) - check what releases it. A replay of the PO / XO lines with the clone's own rules (Factory flush every 60 sim frames, dead entries swap-removed front to back into the pool, newest taken first) is wrong from rt 605 on: 9 objects in the pool, yet the game makes 7 new ones; so a destroyed projectile's object isn't in the projectile pool at the next flush.) NEXT: make the pool exact from these lines; then 1500's extra draw (ti recording) likely falls out of it. (935's own history: hit without damage by 1440 / 1450 at 991-993, degraded Black -> Red by 1430 at 995 (BL layer id 940 -> 1560 at 996, so the cached id check fails from then: PT 935 0 at 997), popped by Explosion 1562 at 996; none of it singles out 1500.) NEXT: Target.get_IsValid in the 5-frame check (the bloon object / its id changing, e.g. another shot degrading it), or record a probe of TrackTargetAfterDelay.GetNewTarget calls (shot, roundTime) to see when 1500 draws.
ACE paragon (2026-11-13): CenterElipsePattern.Attatched (@0x180db2ad0) sets the tower's target type to Centered whenever a new one is attached: the Paragon (from a Circle 5-0-0) flies the 90 ellipse round (0, 0) (tpf 40 / (2pi 90) / 60 = 0.00117893); a tower placed with one still flies its first type (ace_002: Circle). FilterTargetAngle.FilterBloon (@0x180c402b0) on a tower with an AirUnit measures from the AirUnit's position and rotation (the Paragon's Red Tipped Darts: 60 degree cone ahead of the plane, first at rt 322). A TrackTarget shot's CreateProjectileOnExhaustFraction at its lifespan's end emits where it was before the frame (TravelStrait expires it instead of moving it; rt 360); NOT for every lifespan expiry (Alchemist / Engineer / Boomerang shots then go off). ENGINEER EXACT (2026-11-13): the upgraded 5-0-0's own Sentry Champion sentry fires its CreateProjectileOnTowerDestroy (BeforeExplosion) as the purchase removes it, its fuse from the next frame (the purchase is processed then); RoundBasedAttackSpeed (OnRoundComplete @0x180d87120): numRoundsPassed + 1 at each round end, a mutator of bonusAttackSpeedPerRoundPercent x rounds (120-frame weapons to 92 at rt 183; maxWeaponAttackSpeed NOT modelled); RotateToDefaultPositionTower on the Paragon's model (Rotation 0 from rt 61); a plain RotateToTarget with rotateTower off stores the attack's own rotation (tower + (aim - tower)) and the eject turns with it (the nail guns at rt 181).
ACE EXACT: TargetStrongAirUnit.GetTarget is BloonManager.GetTarget Strong: the global strongest (Path.FindBestBloon) if it passes the filters, else segments ascending (rt 2897: the cone misses the furthest Pink, so the least progressed Pink). the shrapnel's raw model (ProjectileModel_Shrapnel 223809) has only DamageModel 5, DamageModifierForTag Moabs +135, CreateProjectileOnContact Explosion (500, AgeModel 1 s, SlowModel stun) and TrackTargetAfterDelay. BUCC exact: the upgraded tower's own sub-towers go at the purchase (the 5-0-0's plane has no W lines from rt 61); the Flagship rate buff refuses Paragons and their sub-towers; TargetGrapplable attacks only take MOAB-class bloons, no Boss / BAD (MultiHookManager's hook sharing / reload NOT modelled: no hook fires); a Weapon belongs to its Attack (kept by AttackModel name), so a new attack's weapons start afresh. SUB exact: PreEmptiveStrikeLauncher.OnBloonEnterTrack (@0x180d5e670): a Paragon's fires at every bloon entering (once its ParagonTower is active), others only at MOAB-class; Launch (@0x180d5e190) uses throwOffsetSecond on even launches when set, the offset turned by minus the tower's rotation; a kept-at-0-pierce shot whose lifespan ends is still Expired (CreateProjectileOnExpire); a strike's Target holds the bloon object, so a TargetDamage inherits the pooled object's new bloon (1512 -> 1570); an instant target-only shot with no Target hits nothing; the round end flushes the path lists but not the bloon factory (a Zebra popped at round 41's end keeps its object out of the pool). WIZARD: the Dark Phoenix is an isAirBasedTower (TowerCreateParagonTower.Process @0x180da3fe0 creates it at z 250, constant @0x183e4fed8), so its balls fly at 257 over the map blockers; MagusPerfectusGraveyardStateManager.UpdateGraveyardFillThreshold (@0x180d37d30): on each state switch, AvailableMana / max >= rateBonusThreshold puts RateSupportMutator(rateMultplierAmount) (get_RateMutator @0x18121bc70) on the paragon (the Arcane Spike at 8 frames, not 16). ICE: SimRecorder's CB line now enumerates the OrderedEnumerable it walks: CollisionGrid.GetInLine yields a bloon at every sample that meets it (the MOAB's object four times), so Skip(1) after the initial hit leaves it; the list is ordered by distance to the emit's ejectPoint (the BaseProjectile's spot) and holds no bloon made since the grid was filled (`unplaced`); children made after the frame's movement (a projectile's Process) aren't held from the next frame's move; a MOAB-class pop drops its carried projectiles at once (CarryProjectile.OnDestroy: the Icicles at age 0); TravelStraitSlowdown's slowdownSpeedFrames / minimumSpeedFrames apply for a paragon's (run-time cloned) models, 0 for loaded ones (dartling); the paragon starts on its model's first target type (INFERRED: First after a Close 5-0-0). Earlier work on these: Magus graveyard states, weapon gates, consume / generate, sacrificed towers' last frame, OrbitingTower, SpawnZombieOnBloonDestroyed; Ice beam exhaust_line. |

TOWERLESS RECORDINGS (found 2026-11-07, owner saw it on screen): the game starts with 650 and
CreateTowerAt refuses a tower it can't pay for, silently (log: `placed ... False`), so nearly all old
pending dartling (23/23), ace, heli, spike (24/25 each) and super (32/33) recordings have no tower (no
W lines). All their scenarios now have "cash": 10000000 (gen_scenarios.py gives every scenario that);
re-record them before use. Dartling's targetTypes ids are "Normal" (pointer) and "Locked" (selected
point), not "Point": scenarios use Locked. Normal (follow the mouse) can't be recorded by hand; plan:
have SimRecorder set the input manager's cursor from the scenario each frame, so it's scripted.

TOWERS.md has the longer per-tower notes.

## Now (top = next)

- 58.0 CODE RE-READ LIST (2026-12-02): research/dumps/update/code-diff-57.4-58.0.txt (tools/update/
  code_snapshot.py diff 57.4 58.0). Sim methods we cite whose calls changed, re-read each with the
  clone code that cites it: FlagshipAttackSpeedIncrease.CanBuff (now IsWater checks), Slow.Collide
  (SlowModel.get_Mutator), GalvanizedBehavior.OnBloonDamaged, FlightBoostAbility.Activate/Deactivate
  (Rosalia), WindlashBehavior.Process + StartStage1 GONE (Skywarden), DesperadoMark.PreDegrade GONE,
  TowerManager.GetTowerCost / GetTowerUpgradeCost / GetFreeUpgrade (+GetSimulationBehaviorAdditive-
  Discount), ArriveAtTarget.SetTarget, RotateToTarget.Process / ApplyRotation, Pickup.Process,
  FreezeNearbyWater.*, BloonWorthMutator.Mutate, ChimpsModModel.Mutate, Bloon.PreCheckDamageOutcome,
  MutatorTower.Mutate. (Some CALLS entries are identical-code-folding noise: check the decompile.)
- 58.0 UI (2026-12-02): the user's install showed a broken heroes screen. Cause: setup for 58.0 stopped at
  76.7% (export_game_version.py needs research/dumps/methods-all.jsonl, which an install doesn't keep; fixed
  0.832), so the install kept build 1024's extraction, made before the container index (c354f340):
  catalog_sprite_paths 2,116 entries, hero icon / icon_square both "HeroIconX.png". After 0.832 installs,
  re-check the heroes screen. REAL 58.0 change, modelled in uitree.rs (Node::from_json): every screen's
  SafeArea component lost safeValue / ignoreX / ignoreY / isCustom and gained minLeft / minRight /
  minBottom 50, minTop 0; SafeArea.Update (@0x180b65290) insets the screen by them on a desktop monitor.
  Not modelled: +80 bottom while the gamepad JewelBar is active. Screens our code lays out by hand on
  top of these prefabs may need a look once 0.832+ data is installed.
- GERALDO ITEMS IN RECORDINGS (2026-11-30): SimRecorder scenario `geraldo` [{item, frame, x, y}] calls
  UnityToSimulation.PurchaseGeraldoItem(geraldoId, point, GeraldoItemModel) after the frame and writes
  '# geraldo ...'. First try (dart_paragon_totem{0,1,2}_r40, top level of recordings): the calls run
  (MelonLoader log: "SimRecorder geraldo ParagonPowerTotem ... frame 60/61") but buy NOTHING (cash,
  damage identical in all three). Suspects: Geraldo's normal placement failed ("placed Geraldo at
  -80.8,-30.9: False", then force-created by CreateTower, which may skip his shop stock / GeraldoShop
  set-up), stock not refreshed after UpgradeToLevel(20), or the purchase needs the bridge's input id /
  a frame of action processing. Next: log bridge.GetGeraldoShopInventory(id) and
  CheckGeraldoPurchaseLocation before buying; place Geraldo on a spot that places normally. The clone's
  harness doesn't read '# geraldo' yet either.
  (2026-12-01) HYPOTHESIS P-SACRIFICELATE (RRBTD6_NO_SACRIFICELATE): the three dart_paragon_totem*_r40 failed at
  rt 121 (purchase after rt 120): the sacrificed 0-5-0 (446) released darts 792/799/806. Not off cadence: its
  throw started at rt 115 (W animStart frame 134) and Weapon.Process (@0x180c50670) releases it
  animationOffsetFrames (6) on, at 121. So the sacrificed towers DO process in the purchase frame:
  ParagonTower.Process (@0x180d52a90) runs StartSacrifice -> TowerManager.DestroyTower on each, and
  ProcessRootObject (@0x180f415e0) skips destroyed objects, so the sacrifice must come after their Process (the
  Paragon 424 also starts a throw at 121 before the sacrifice pauses it; INFERRED: the Paragon model's new
  behaviours join the end of the process list). The old "sacrificed towers skip their last frame" rule
  (ninja_paragon_r40) is replaced: what it hid there was the Ninja Paragon's new Support (x0.92 rate, +10 range)
  reaching the 0-0-5 at rt 61 and remaking its Caltrops points; in the purchase frame a Paragon's supports now
  reach no other tower (supports_at_ex). totem0/1/2: state 125 -> 0 frames; ninja_paragon_* still match; no
  losses over geraldo paragon paragon_probe mk_up mk_sub merge combo lives maptowers mk_combo mk_maptowers rerec.
  FIXED (2026-12-01) HYPOTHESIS P-BASESEEN (RRBTD6_NO_BASESEEN), all three + mk_sub/dart_paragon_pop (rt 1273) +
  mk_up/dart_paragon_mk (rt 1379, the same cause after all): the Juggernaut split read the turret 0.5 deg off.
  The base itself was a frame early: W 424 (SimRecorder writes t.Rotation in the Simulate postfix, i.e. the
  post-turn base) shows a Black spawned at rt 382 -> first step 384 (clone 383), the last bloon popped at 396 (by
  Geraldo's Explosion, in its own Process) -> last step 397 (clone 396); a Zebra spawned at 1936 -> first step
  1938 (clone 1937). The throw at 396 stores its offset (aim - base) on the base before that frame's turn, so the
  clone's early step put the offset 0.5 off and the split at 400 along -75.388 instead of -75.888. Cause: the
  turn's pause/resume test (BloonManager.GetGlobalBest @0x180fca710 = PathManager.targets[First], cleared and
  refilled once a frame by PathManager.Process @0x180f6c720; null when the cached bloon is destroyed) sees the
  bloons as the frame began. The clone's frame-end step now takes the bloons as the towers began (`any_bloon`
  before towers_phase) for a Paragon. Not for Churchill: his clone turn runs a frame AHEAD of his W line (pre-move
  = W, see the churchill_l14 entry), so the frame-end test already is his next frame's start; with the new test
  churchill_l13_r60 (rt 862, the last bloon popped by his own machine gun) and churchill_l03_mk (rt 1294, a
  spawn) break, so the rule is scoped to `tw.paragon`. The Paragon's clone turn sits on the game's frame (W at rt
  1447 is -75.388, the post-move angle, the frame its throw starts). Why the two differ in the clone is open (both
  list ChurchillBaseRotationModel before their AttackModel). TRIED, REVERTED: P-BASELAG (the turret's transform
  holding the pre-turn base for a frame, UpdatePositionFromParent @0x18103ae90): totem0 to rt 1451 only and
  churchill_l10_r40 / l20_r80 broke. Totals: geraldo 18 -> 21/21, mk_up 95 -> 96/98, mk_sub 82 -> 83/92; paragon
  12/12, paragon_probe 8/10, merge 17, combo 17, mk_combo 14/19, maptowers 96, mk_maptowers 26, lives 397/400,
  churchill 3/3, brickell 3/3, hero_levels 277/285, mk_hero 50/52, root dart 72/72 unchanged.
  bucc_paragon_mk / _pop (plane spawner) are a different cause: unchanged by this.

- KNOWLEDGE SUBSETS (2026-11-30, pending/mk_sub: tools/rec/mk_subset_scenarios.py, scenario
  mk_masks; harness loads game/mk/<masks>.json built by tools/rec/mk_subset.py build): 8 random
  subsets over mk_t4's towers (*_mks0..7) plus *_paragon_pop (recorded set + ParagonOfPower,
  Support bit 21, which every earlier "all knowledge" recording LACKS: the owner's set is
  1fffff). First 58: 55 match. OPEN: alchemist_400_mks2 rt 2679 (a Red 0.21 further in the
  clone; alchemist_400_mk with the full set matches, so suspect an item ABSENT from mks2 that
  the clone still applies: absent ones touching an Alchemist include SpeedyBrewing,
  CheaperSolution, ExtraBurnyStuff, BigBloonBlueprints; list with `comm -13` of mk_subset.py
  names), druid_400_mks2 rt 2653 (a BallLightningProj pops a Red only in the game: the known
  druid_400_mk ball lightning / TinyTornadoes family), desperado_004_mks5 (one throw 1 frame
  late at 2091). The *_paragon_pop batch decides P-POPOFF (ParagonOfPower's rate buff).
  Re-recorded (pending/mk_rr, 2026-11-30): the game reproduces all three (F lines identical
  but a one-frame start offset) and the clone shows the same differences against both runs,
  so they are clone bugs, not game nondeterminism. Full batch: 82/92 (paragon_pop leftovers:
  ice / sub / bucc, position-only dart / sniper / combo6 / combo7_ninja).
  (2026-11-30, the tower session) alchemist_400_mks2: the Red is bloon 1024, a Pink copy of 954 ("M copy 1024 from
  954" at 2318, so it carries 954's acid DoT), re-acided at 2436 by AcidSplash 1132 ("M add ... alchemist:acid time
  243 ... before 126 after 243": a refresh), then "M deplete" at 2436, 2438 and 2558 (120 apart), so the next tick
  is due ~2678, where the clone's Red is a frame further on. Two ticks two frames apart at 2436 / 2438 suggest two
  acid DoTs on the bloon (the copied one and the refreshed one) on their own beats. Same family as combo5_status_mk
  (a re-applied DoT's beat). Next: the clone's DoT list on 1024 at 2436-2440 against the BD lines (lastTick per
  DoT index), and which absent knowledge item changes the acid (AcidStability is present; SpeedyBrewing /
  ExtraBurnyStuff / CheaperSolution / BigBloonBlueprints absent).
  bucc_paragon_pop: matches bloons / positions / state since 0.742 (P-FPGRAPPLE); its weapon index is the known
  one-frame plane.

### STRICT STATE COMPARE (2026-11-30)
- MATCH now also needs every frame's cash (F field 4), lives (F field 5, recordings from 2026-11-30),
  bloon health (B field 6), projectile pierce (P field 4; a game projectile with a clone one at the same
  bits) and no frame-count drift. SimRecorder also writes BM lines (every bloon mutator id:removeAt).
- Baseline run (1219 recordings): 53 matched only before; now 1206/1219 (2026-11-30). FIXED: pickups /
  traps spend pierce (CollideBloon); the Full trap's own pierce 500; a PierceSupport % (Shinobi) leaves
  ActivateAttack attacks; "Ice" state counts Arctic Wind's zone slow (Bloon.ice_zone); Paragon money is
  worth / the difficulty-scaled Paragon cost, and CreateTowerAt towers start at worth 0; Takedown cash x the
  round's income multiplier. Open:
  - ninja_050 / 052 / 250, glue_250, mortar_040: MOAB health (unlooked).
    (2026-12-01) glue_250 FIXED: Bloon.Damage -> ExecuteDamageTask -> GetModifiedBloonDamage (VERIFIED-DECOMP
    @0x180fb33b0) adds BloonModel.bonusDamagePerHit (+0xcc; AddBonusDamagePerHitToBloonModel's Mutator.Mutate
    @0x1811cb8e0 raises it) to every Damage, so DamageOverTime ticks (and the zone-exit ticks) take it too: Glue
    Storm's 1-damage CorrosiveDot takes 3 off the MOAB under its DamageBoost (+2). RRBTD6_NO_DOTBONUS.
    (2026-12-01) mortar_040 rt 191: shell 787 expires and its Explosion 995 (radius 20, damage 2, pierce 25) hits MOAB
    446 (centre 43.7 away) in the game, by the back circle (0, -11, r 13.18): with the MOAB's own heading (rot 90,
    moving +x) that circle is 31.6 from the blast (< 33.18). The clone's blast hits nothing: its circle_off uses the
    family rotation `mrot` (kind_rot), which must not be 90 there (another family member's last SetRotation). Same
    family-rotation theme as the DDT bolt note; check kind_rot's value at 190 and who set it.
    (later) Not the rotation: kind_rot is 90 there. It's the broad phase: grid_hit's centre test uses blast radius +
    BloonModel.radius (20 + 21 = 41 < 43.66), while the back circle reaches 24.18 from the centre. TRIED: the
    MOAB's circle extent as the broad-phase radius: mortar_040 MATCH but 634 others break (2409 -> 1776). So the game's
    CollisionGrid reaches this MOAB some other way (its bucket span / the blast's instant first pass).
    TRIED 2: a per-circle grid_hit (each MOAB circle offset tested with its own radius): mortar_040 MATCH again but 636
    break (2411 -> 1776), e.g. wizard_032 rt 218 MOAB health 112 vs clone 110 (pierce 5 vs 4: an extra hit) and
    ability_ace_040 "0 vs 36 throws". Extra MOAB hits are wrong in general: the game's broad phase must be the
    centre test, and this blast reaches 446 through something else (its position, or a second bucket pass).
  - wizard_040 rt 1075: a bloon at 0 health hit again before it goes (pendingDamageTasks, see Obyn).
  - ezili_l10_r40 rt 464 / l20_r80 rt 1087: round-end cash (game +521, clone +141; l20 +1400.2 vs
    +180.2, the difference 1220 = that frame's HX amount at l20).
  - sky_052 (and likely sky_320 / sky_rod_super): an Explosion hits a bloon already at 0 health (as
    wizard_040).
    (2026-12-01) sky_052 rt 436 in detail: Skywarden 0-5-2 shot 896 expires at frame 453 and makes ThunderLightning
    916 (hits Black 889 to 0 health, "HB 889 Black True") and Explosion 925 (model pierce 10, P shows 10.5) at
    889's spot. 925 first collides in frame 454 (H lines after F 453: 889 at 0 health, no pierce cost, then Black
    909 10.5 -> 9.5); 889 stays in the L lists through rt 437. The clone's state at rt 436 has two projectiles
    there, pierce 1.0 and 6.0: its Explosion collided in its creation frame (4.5 spent) and the game's 739 (pierce
    1, z 20, at the same spot) is still listed. Next: when an Explosion made by an expiring shot's on-expire
    projectile first collides, and what removes 739.
    (later) Not timing: the Explosion's pierce. CreateDistanceProjectileOnExhaustFraction measures the tower to the
    shot's Target; the clone found no Target when the shot's hit had destroyed it and used n = 0. Fixed by
    P-PERDISTGONE (RRBTD6_NO_PERDISTGONE): sky_052 and sky_rod_super MATCH, full Mac regression 2347 -> 2349. sky_320 rt 2541 is something else: Windlash arrows 1857 / 1878 (radius 2, 675
    speed, parallel 2.3 apart, made 2539): in the game 1857 hits only Yellow 1383 and 1878 hits Red 1067 and Blue
    1273; the clone's 1857 also takes one of them (game 3 / 2 pierce, clone 2 / 3). Next: the arrows' first-frame
    collision sweep (spawn spot to moved spot) against those bloons.
    druid_upgrades_r30 rt 2310: tornado 1831's first hit (no damage) a frame apart.
    (2026-12-01) Detail: 1831 (pierce 60, radius 7, made 2309 at (-121.04, -33.17), PT 1742 valid) hits its Target, Black
    1742 at (-140.32, -22.9), 22.7 away, in its first pass at 2310 (H 1831 1742 1 59) before shot 1860 pops it. The
    clone's tornado (uid 115) has no Target and its grid query at its prev spot finds no candidate. Next: how the
    tornado meets its Target at that distance (a Target-collision behaviour on the Druid's tornado, or its emission).
    (later, 2026-12-01) Not a Target rule: projectile ORDER. All five weapons threw at 2306 (animationOffset 3) and
    released at 2309; the game made them as Weapon (1757-1813), Lightning (1821), Tornado (1831, attack 1),
    BallLightning (1847), SuperstormTornado (1860): W index order (attack 0: Weapon, Lightning, BallLightning,
    Superstorm; attack 1: Tornado) is NOT the release order. The release follows the process list: Lightning came with
    the 2xx upgrade, the Tornado Attack with 3xx, BallLightning 4xx and Superstorm 5xx are weapons added to the kept
    attack 0 later (P-NEWWEAPONS' weapon_born stamps). So the Tornado collides before the Superstorm and gets Black
    1742 first. The clone emits attack 0's weapons, then attack 1, so its Superstorm (uid 113) pops 1742 before its
    tornado (uid 115) looks. Fix to do: release delayed throws (and fire weapons) in stamp order across attacks
    (weapon_born / attack_born), i.e. the towers_phase attack loop iterating (attack, weapon) by process-list stamp.
    FIXED (2026-12-01, HYPOTHESIS P-RELEASEORDER, RRBTD6_NO_RELEASEORDER): after a tower's attack loop the shots it made
    that turn are stably reordered by their weapon's stamp (weapon_born, else attack_born) when it has several attacks
    and a young weapon; uid / cseq handed out again in that order. druid 35/35; full regression nothing lost (the
    Sanctuary map recordings that differ are the map-features agent's work in progress: they differ with it off too).
  - combo2_big rt 410: StickyBombExplosion (model pierce 10) has 13 in the game (Stronger Stimulant's +3?);
    adding pierce_all to effects[].projectile didn't change it (the clone's 10 comes another way) and
    pushed combo7_lotus to 13 where the game has 10: reverted (RRBTD6_NO_PIERCEEFFECTS draft).
  - combo_abilities rt 243: Berserker Brew (+1 dmg, 40 shots) still on shot 751 in the clone, off in the
    game (739 does 3, 751 does 2 to ZOMG 516); one state frame.
  - map_haunted_beast_402_r60 rt 3135: a Zebra-regrow pop's cash, game +19.000000476837 (f32 just above
    19, as 95 x 0.2f32 in f32), clone +19.0.
  - Grand Sabotage FIXED (ActivateDamageModifierSupportZoneModel, kind tag_damage). DanD's level-11+
    zone of that type has a DamageModifierForBloonStateModel with no states (bloonStates []): no effect
    in dand_l11-l14, left unported.
  - map_sanctuary_rosalia (hero_maps_bm) rt 474: Kinetic Charge 212 spends its pierce a frame early in
    the clone (bloons agree).
- Lives set pending/lives (2026-11-30, 41 recordings, one late-round scenario per tower set, F lines with
  lives + BM lines): 41/41 strict after two fixes it found: abilities' livesCost (Sacrificial Totem 10)
  and Hex pops paying every layer (ezili_l10 rt 464). Add `lives` to the regression run.
- Lives batch 2 (pending/lives, +34: every hero *_l20_r80 and *_l10_mk): FIXED Benjamin's Skimming
  (SkimBloons.OnBloonCreate, +1 a spawned bloon) and a Trojan-stripped bloon leaking its own leakDamage
  only (benjamin_l10_mk). lives 72/75 + those. OPEN dand_l10_mk rt 3062: Green 963 (a Black's copy, last
  hit at 2422 by LightningProj 1271, no BM statuses at all) leaks for 2 lives in the game, 3 in the clone;
  later Green leaks cost 3 on both sides. Look at GetModifiedTotalLeakDamage for a copy (its lowestLayer /
  layer bookkeeping; 2026-11-30 later: likely 1 extra shield point instead, see below). Not ReduceLeakDamage (the Taunt's 0.5 mark isn't on it); a draft for that mark
  (half, ceil) changed nothing here and was dropped.
  (2026-11-30, LEAKDBG on a Mac copy) The clone's Green has lowest 3 = its layer (no regrow), so a leak counted to
  lowest (as cash_in_paid) changes nothing. Likelier the shield: the MOAB at rt 1898 (the round 39 -> 40 frame) costs
  616 before the shield in the clone, 591 after in both, so a 25 shield empties there. A 2-life Green means the game
  had 1 shield point again by 3062. ShieldPerRound.OnRoundStart (@0x180f29c40) is the clone's rule (skip when
  Simulation +0x260 hasTakenLeakDamage). So check which round the 1898 leak counts for in the game (before or after
  RoundStart in that frame) and the MK shield numbers (mk_shield: starting / max / perRound).
- (2026-11-30 later) Ruled out for the DanD shield family: ProjectileCreateShieldOnPop is only on DanDMonke
  19 / 20 (shield_on_pop [1, 100]), and DanDMonke 10's model graph has no behaviour type naming shield /
  lives / leak / health. dand_quad (map_quad_dand_l10_r40, level 10, no knowledge, CHIMPS) still
  absorbs 5. Next: GameModel / the CHIMPS mode's shield fields, and DanD's level 1-10 abilities.
  No shield exists there without knowledge (modes: no shield fields; mk_sim empty), so read the 6 as
  LEAK DAMAGE instead: 6 = Black 1 + ONE Pink 5 (the clone's 11 = 1 + 5 + 5). Look at
  Bloon.GetModifiedTotalLeakDamage / leak-damage children walk for a bloon a DanD effect touched
  (or a child already counted / despawned that frame), not at shields.
  FOUND (decomp research/dumps/decomp/Bloon/GetModifiedTotalLeakDamage@180fb3710.c): the leak is
  BloonDegradeStepper.GetStep(bloon).GetEffectiveHealth(), the CURRENT DEGRADE STEP's effective health,
  not a children sum. A Black's single chain Black>Pink>Yellow>Green>Blue>Red is exactly 6 layers: the
  game's 6 for Black 411, while 434 cost 11. Next: decompile BloonDegradeStepper.GetStep /
  BloonDegradeStep.GetEffectiveHealth and see why 411's step (spawned 871, never hit) differs from 434's
  (a step cache keyed by model, a shared stepper reset by a DanD effect?). The same rule likely gives
  dand_l10_mk's Green leaking 2 vs 3.
  Decompiled both (research/dumps/decomp/BloonDegradeStep/GetEffectiveHealth@180faf9f0.c,
  BloonDegradeStepper/GetStep@180fc7e10.c): GetStep looks the step up by the bloon MODEL NAME
  (bloonDegradeStepsByName); GetEffectiveHealth = maxHealth + every descendant step's, computed ONCE and
  cached in the step (effectiveHealth != -1). So a plain Black is 11; 411's 6 means its model name maps to
  a step whose chain has one Pink (a different Black model, e.g. one made by a mutation / DanD effect), or
  the cached value was computed while that model's children list was different. Check 411's model name in
  the recording (M / PO lines around its spawn at 871) against 434's.
- dand_l10_mk extra shield point (2026-11-30): set_Shield (@0x180b534e0) is called only by
  MapSaveLoader.LoadMapSaveData and ProjectileCreateShieldOnPop.OnBloonDegrade (ported; DanD 19-20 only).
  GainShieldOnAttackModel is SwordOfPower's. So the point comes from a direct write to the shield field
  (TakeDamage / ShieldPerRound inline) or the leak value; next: xrefs on Simulation's shield field.
- FIXED round-end / leak cash family (2026-11-30): Desperado's Vigilante (OnBloonLeaked pays 2x worth,
  GetModifiedLeakLivesLost caps Rainbow-and-under leaks at 1, lives-lost hooks only on a real loss).
- Mermonkey damage multiplier (mermonkey_040_mk rt 623, mermonkey_050_mk rt 607): no statuses on the MOAB
  (BM), base 8 + Moabs 8 (040) / 15 + 15 (050); the clone's hit is 17.6 = 16 x 1.1 / 33.75 = 30 x 1.125, the
  game's 18 < d <= 19 / 37.5 (= 30 x 1.25). Look at the Mermonkey damage scaling the clone applies (where the
  1.1 / 1.125 come from) against the game's. Found: ScaleDamageWithTime (scale_damage [1, 0.75, 3]):
  GetDamageMultiplier (VERIFIED-DISASM @0x180cd98c0) = clamp(base + (Simulation.time - startedAt + 1) x
  scalePerSecond / 60, low, max); Initialise (@0x180cd9a10) sets startedAt = Simulation.time and base = the
  model's +0x38. The game's multiplier fits 20 frames (050) / 10-15 (040) where the clone's pr.age gives 10 / 8;
  adding just the +1 breaks mermonkey_032, so the clone's age start differs (a pooled object's Initialise, a
  returning trident's restart?).
- supermonkey_500_mk (mk_t5 / lives, Standard): pop cash +142.5 at rt 290 = three Ceramics x 1.5. BM lines
  show BonusCash on bloons: the Sun Temple's Support group (TempleTowerMutatorGroupTierOne/Two
  Support_15001: AddBehaviorToTowerMutator with BonusCashZoneModel x1.5, stackName TempleBonusCash /
  TrueTempleBonusCash; range = towerModel.range, BonusCashZone.GetRange @0x180c36130). The clone's
  temple_created presets Support's worth to 0; giving it 40001 (with the zone exported into TempleMut)
  turned the zone on but also the group's other mutators, which the game doesn't show (weapon 5 throws
  55 vs 11), so reverted. RESOLVED which group: MonkeyTemple.OnInstaPlacement (@0x180d3fb40) presets the
  4xx model's sets 1/2/4 at the preset and 8 (Support) at 0 (as the clone), and for a tier 5 the 5xx model's
  all four: the zone is the True Sun God's tier-two Support group, which the clone already applies; only its
  BonusCashZone (TempleMut cash_zones) is missing. Semantics from the BM lines (rt 270-290): the zone's
  mutator stays on a bloon while within towerModel.range (70 with knowledge; the MOAB at 69.8 keeps it); a
  degrade that keeps the object (MOAB 1088 -> its first Ceramic) removes it BEFORE that layer's cash (the
  MOAB layer pays 1, not 1.5) and the zone doesn't give it back to that object while it stays in; the new
  children (1727 / 1737 / 1747) get it at the zone's next tick (same frame as made) and pay 1.5 x their
  worth when popped. Needs per-object zone membership (enter / exit), not a range test at pop time.
- Round-end cash family (older notes) (mk_up desperado_022/202_mk +762, supermonkey_500_mk (mk_t5) +190,
  druid_paragon_mk +100, sniper_paragon_mk +200, bananafarm_022/202_mk +22.1): cash stays flat through the
  round on both sides and jumps at the round change. desperado_022_mk rt 1837: MOAB (hp 113, dist 1098 =
  the leak point) leaks; the clone pays nothing (no staged cash), the game 762 = 2 x 381. Lead:
  AbilityCancelLeakModel / ActivateNearbyOnLeakAbilitiesOnAbilityModel (45 / 22 with all knowledge vs
  18 / 11 base): a knowledge pre-leak ability cancelling the leak and paying the bloon's worth.
  supermonkey_500_mk rt 292: the clone stages 380 for the four Ceramics popped that frame, the game 570.
- Mac-only DIFFs are gone: the PC gives the Mac's results (mk_maptowers, t5_maps, mk_t5); RRBTD6_REC_FD
  prints a per-frame sim digest for future platform diffs.
- Game self-nondeterminism: same-seed re-records (pending/hero_maps_bm) of 14 hero_maps DIFFs: the
  game's own bloon states part between launches in 7 (peninsula_psi 2802, cargo_silas 2030,
  erosion_corvus 2462, fourcircles_etienne 1000, resort_etienne 763, encrypted_etienne 829,
  muddypuddles_obyn 1786); past those frames an old recording can't be matched. map_peninsula_psi
  MATCHES its re-record. Reproducible (clone bugs): dand_quad, sanctuary_rosalia, chutes_corvus,
  coveredgarden_corvus, erosion_etienne, endoftheroad_etienne, firingrange_etienne.
- dand_quad (hero_maps_bm, 2026-11-30 later): first difference now rt 1281, lives. Game losses: 616 (MOAB, rt 851),
  then Black 411 (spawned 871, never hit: no HP / M / S lines) costs 6 at 1281 and Black 434 costs 11 at 1283; another
  6 at 2123. The clone charges 11 for both. So 5 of 411's 11 are absorbed: a 5-point lives shield present in a
  no-knowledge CHIMPS game (dand_l10_mk's 25-shield / 1-point puzzle is the same family). TRIED: DanD's Taunt
  (ReduceLeakDamage mark x0.5, ceil) on the leaking bloon: the clone's Blacks carry no effects and the game's 411 was
  never hit, so not that. Next: what gives a shield without knowledge (GameModel / CHIMPS startingShield? DanD level
  1-10 behaviours? set_Shield callers besides ProjectileCreateShieldOnPop) and when it refills (ShieldPerRound).
- dand_quad rt 2684: DanD's lightning (targetLast off) asks for TargetType.random (static 0xa8);
  the game's bounce picks [1736, 1503] skipping 1743 (prev_dist 196.0033, 0.0033 into segment 28).
  (2026-12-01) DONE, HYPOTHESIS P-LTNTPREV: Quad's path 0 is nonTargetable to point 166 (dist 196.14); 1743 is newer
  than the bolt, so at the bounce it still has the flag its last Bloon.Process set (frame-start 196.0033, in the
  tunnel); the clone read it at its moved 196.52. The bounce's nonTargetable test now uses prev_dist for bloons
  newer than the bolt. map_quad_dand (hero_maps, hero_maps_bm) MATCH; full Mac regression 2341 -> 2343.
  RRBTD6_NO_LTNTPREV.

### REGRESSIONS ON THE MAC (2026-11-29)
- Builds / regressions run on the owner's Mac (~/rrbtd6-regress, ssh -i ~/.ssh/verity_mac
  evan@10.1.10.221; sync the repo with `git ls-files -z | tar --null -cf - -T - | ssh ... tar -xf -`, the
  .rec files the same way; RRBTD6_JOBS=8). After a tools/assets/build_game_data.py change, rebuild the knowledge subsets the harness reads (`python -I tools/rec/mk_subset.py build <masks> --force`, the full set ffffffff,3fffffff,3fffff,1fffff,1fff,7fff included) and game_mk_all.json: `python -I tools/assets/mk_mutate.py local_extracted local_extracted/decoded_mk_engine` then `RRBTD6_DECODED=local_extracted/decoded_mk_engine RRBTD6_GAME_JSON=game_mk_all.json python -I tools/assets/build_game_data.py local_extracted tutorial <root>`, compact it, and copy it (and game.json) to the Mac's local_extracted/game (refreshed 2026-11-29; the Mac's was from 11-28; MK counts unchanged). Mac baseline (0.697, with DetMath: sim trig / powf return Windows' CRT bits) matches the PC's except mk_maptowers 24/26, mk_t5 74/75, t5_maps 24/25 (left Mac-only differences, check on the PC before chasing). The root sets (dart, boomerang) aren't copied.

### HERO LEVELS (2026-11-28, pending/hero_levels: every missing level 1-20 per hero, tools/mod/gen_hero_levels.py)
- STATE at the app restart (2026-11-29 01:25): recorded so far: Rosalia, Corvus, Etienne, Psi, Adora (all),
  Benjamin l01 / l02 / l04 / l05. Next: Benjamin l06-l19, Corvus l02 again (the SM lines), then
  brickell, churchill, dand, ezili, geraldo, gwen, jones, obyn, pat, sauda, silas (scenario names:
  names: tools/mod/scenarios/<hero>_lNN_rRR.json for every level 1-20; skip any .rec already in pending/hero_levels).
  Uncommitted: XRANGEEND (env-gated) in game.rs: Long Arm of Light's range_up ends before its last
  frame's attacks (adora_l14 rt 1000: the game aims at the MOAB's front circle). Build, check
  adora_l14_r60, full regression with XRANGEEND=1, then make it default and commit. Don't record during
  a regression or a build (out-of-memory twice).
- Owner priority: heroes (every level, every ability) and maps before bosses / modes.
- Adora 18/19 new levels (fixed l11 / l12 / l14: boosts and range-ups end before their last frame's
  attacks). OPEN l15 rt 887: the Ball of Light tower (840, weapon every 3 frames, pierce 11) makes
  projectile 4638 at (-93.65, -55.34) whose hits land 90 away, at (-1, -32) (Black 4162, White 4525,
  five Reds: 7 hits, pierce 11 -> 4); the clone's (same spot, same frame) hits 6 other bloons. A beam /
  line projectile: compare the clone's line (its target and reach) with the game's.
  2026-11-29: the clone's line hits the same White target and the same five Reds; it only misses Black
  4162, which the game meets first (no damage, pierce 11 -> 10). The Black (-3.03, -28.17) is 94.1
  along the line to the White (94.9 long) and 9.8 off it; radius 1 + Black 8 = 9, so only the grid's
  bucket walk can take it (CollisionGrid.GetInLine: bloons by bucket, as adora_l20_mk's Yellows).
- Benjamin 17/17, Psi 17/17.
- Brickell 16/17 (2026-11-29). FIXED l07 (HYPOTHESIS P-BLASTINHERIT): a projectile made from Blast
  Chain's mutated model keeps the mutator: made by the tower while it lasts, or by a projectile that
  has it (recording brickell_l07_r40 rt 1306: mine 979 from the SeaMineThrowing 968 thrown at 1284,
  the ability over at 1300, seeks at double speed). Exhaust::blast / Game::emit_blast;
  RRBTD6_NO_BLASTINHERIT. OPEN l11 rt 1951: the mine thrown at 1951 leaves from the throw marker at
  (3.55, 14.97): the game's base turned 0.5 a frame from 1906 (pistol's last throw 1784) to
  -55.688, the direction of that mine, so ChurchillBaseRotation's turret display follows the mine
  attack's aim (AT 204 1, a point) too; the clone's base_rotation_step only looks at the pistol's
  offset_aim and stays at -71.36, so EmissionClosestOffset picks the old marker (-6.2, -4.6).
  More: the mines leave along the base (rot -71.3561 at 1801 = the base then; -55.688 at 1951 = the
  base after its turn); the base reached -71.3561 at 1664, so 1906 is its 240-frame pause ending
  (2026-11-30) TRIED (Mac copy): past ignoreParentRotationFrames the display = base + turret_rel (the turret riding
  the base with its old offset): no effect, the clone's pistol aim at 1784 is -71.3561 (DBGBASE offset_aim), the
  base's own angle, so turret_rel is 0. The -55.688 has to come from the mine attack (AT 204 1, a point target),
  not the pistol: find what sets the turret display's rotation from AttackSeaMine before its 1951 throw.
  (1664 + 240 + 2) and it turns to the turret display's angle then. The pistol's last throw was at
  1784 (ATP (-80.30, 40.20), offset (0, -11.6)): its angle from the tower doesn't come to -55.688
  by atan2(x, y) from (-9, 9) (-66.4) or from the offset origin (-59.0 / -74.6). Where -55.688
  comes from is the open question (the pistol's display after ignoreParentRotationFrames?).
- Rosalia 17/17 (with l03 / l10 / l20 already: 20/20). Fixed: Flight Boost lasts lifespanFrames of
  ROUND time from the activation (`rm_boost` = end round clock): rt 1600 whether or not a frame
  between rounds came in between (l16 vs l10_mk); her level-1 weapon (no SwapProjectile) still
  ejects by the AirUnit rotation (FireFromAirUnit). P-BOOSTENDORDER holds (one more pursuit step).
- Corvus 8/16 (l12 to re-record). Open:
  - l01 rt 1203: on the frame between rounds 20 and 21 the game destroys the Spirit's body projectile
    (472, SyncProjectileMovementToTower, AgeModel rounds 9999999) and its weapon makes a new one (664)
    at rt 1204 at the Spirit's exact spot; the Spirit also moves on that frame. The clone keeps 472
    and holds the Spirit. l03_r20 keeps one body all run. What removes it at round end?
    2026-11-29: corvus_l02_r20 does the same at rt 2792 (round 20 -> 21, body 484 -> 1263); l05 / l09
    never. Tried P-SPIRITBODY (drop the body and refire on a hero level-up): no effect, the clone's
    Corvus levels at different frames (DBGXP: l01 210 xp at rt 1203, level 2 only at 2793; l02 no
    level-up by 2793) and the game's replacements don't line up with that XP either way (per-level vs
    cumulative thresholds 257 / 656 / 1425). Reverted.
    FIXED (2026-11-29): the clone split each round's XP over Corvus AND his Spirit (a sub-tower with
    his def; the co-op DistributeXpToHeroes change): HX lines (l01 rt 1202: +420, level-up, 0 -> 163;
    l02 rt 2792: +460 -> level-up) say all of it goes to Corvus. Sub-towers are no longer counted.
    The bodies are replaced on those level-up frames; dropping the body and refiring the Spirit's
    weapon on a level-up (P-SPIRITBODY) still leaves a clone body at rt 1203 and moved l01's first
    bloon difference to 1263: reverted, open.
  - l02 (1240 bloon frames), l09 (1438, the l10 Spirit re-hit family), l14 / l15 (620+), l06-l08
    (~50 bloon frames from rt ~3542).
  - l02 rt 2224: the idle Spirit (no target, no draws) near the map's bottom edge (y 111.4-111.9)
    turns harder in the game ((-17.769, 111.398) vs the clone's (-17.817, 111.49)); exact to 2223.
    Re-recorded with SM lines (SimRecorder: dir, state, speed, accelerating, nextIdle, lastSearch,
    lastBloonValid, paused) and DBGSPIRIT in the clone: at rt 2219 the clone drops its Bloon target
    (Green 950, 0.79 away in 2D, tolerance 1.41) as reached and turns to a point; the game keeps the
    bloon valid until rt 2223 (SM lastBloonValid frame 2241 = rt 2223, when 950 crosses y 116 off the
    map). Dropping the reached test altogether breaks every other Corvus recording, so the game's
    'reached' measures differently: try 3D (Spirit z vs bloon z), the bloon's position before its move,
    or the destination point the Spirit steers to rather than the bloon.
    UpdateTargetingState (@0x180d97cb0, decomp read): a Bloon target stays while not destroyed (+0x21),
    camo-visible (tower +0x196 / model +0x8a), model +0x8f clear, Map.IsPointOnMap(bloon), and
    tolerance^2 <= DistanceSquared(tower Position (behaviour +0x60), Target.Position) - the clone's rule.
    Every alignment of the positions at rt 2218 / 2219 still says reached (0.65-1.40 < 1.41), so check
    first that the game's target is the clone's Bloon(125): it may be another bloon (log the
    currentTarget's bloon id in the SM line).
  - The Spirit-body family (l07 rt 3550, l10 rt 2161): the game's body hits a bloon one frame
    before the clone's, and at 3550 only positions after both moved put the Black in reach (15.9 vs
    16.8). TRIED and reverted: colliding sync_tower projectiles after their sync (instant_pass,
    after-move) instead of in the frame-start pass: l07's first difference moved to rt 1954, worse.
    Next idea: the body's own radius / the Spirit's offset from the tower, or the body's collision
    using the Spirit tower's position this frame rather than the truncated sync position.
  - FIXED l04 rt 401: one Haunt explosion per hit (a bloon popped through in one hit makes no layer
    objects, so OnBloonDegrade runs once; the clone's virtual layers each looked like the last).

- Etienne 0/17 new levels exact, but bloon-exact at l01-l09, l16, l17, l19 (drone positions only).
  l11-l15 (1312 bloon frames from rt 2288) and l18 follow from drone drift: etienne_l11 rt 1798, swarm
  drone 906 lands home (within 14) and is removed; drones 850 / 878 / 934's velocities are off by
  ~0.04 with the clone's heli_ghosts for it (same residual as etienne_l03 rt 1510). The exact
  repulsion of a drone removed that frame: FIXED (P-GHOSTORIGIN) - the destroyed drone stays in the
  others' lists that frame with its AirUnit position read as (0, 0): etienne_l03_r20 exact,
  hero_new 2/4, mk_hero 46/52.
- P-ETIENNEBUFF (2026-11-29): darts mapped to their drone (nearest HM at creation): pets' darts 32
  frames at l01-l07, 29 from l08; swarm drones' 32 at l03-l09, 29 from l10. The clone now keeps
  Etienne's own support on pets to level 7 and on swarm drones to level 9: etienne_l04-l09 exact,
  l16 / l17 better, nothing worse. The game mechanism (DroneSupport.SyncMutators vs the support's
  re-application per upgrade) is still to be read in the decomp.
- P-DRONEKEEP (2026-11-29): HeliGroupOffset (Update @0x18102e330) refills idsOfHelisUsingOffset /
  availableOffsets only when needsUpdate is set, which a drone's creation does and its removal
  doesn't: the 7 slots made with the swarm at rt 401 stay after the swarm dies (etienne_l11_r60
  rt 2254: drone 509 is back on slot 2's (12.99, 7.5); the HM line's 8th / 9th columns are the
  drone's lastGroupOffset). Game::drone_offset_ids. l16-l18 exact.
- P-ENTRYSEG (2026-11-29): a bloon Bloon.Move clamps to 1.25 x radius behind the entrance is on
  its new path segment at once (the segment lists otherwise trail a move behind, seg_dist):
  etienne_l11_r60 rt 2263, a Pink clamped 160.14 -> 173.6 was still on segment 22 for the Last
  drone. l12-l14 exact. RRBTD6_NO_ENTRYSEG turns it off.
- OPEN etienne_l11_r60 rt 2264 (drone 481, 7e-4), etienne_l15_r60 rt 1380 (three drones),
  etienne_l19_r80 rt 1975: drones 452 / 484 / 512 / 540 all fire at 1975 at Bfb 593 (AT ... 593 1)
  and the game snaps each to face it (RotateToTargetAirUnit; HM rotation 540: 19.54 -> -73.88), so
  shot 9813 leaves 540 at (-30.38, -25.93). The clone snaps 452 / 484 / 512 (105.56 / 142.91 /
  -121.47, exact) but not 540 (21.41), whose shot leaves at (-17.12, -19.40); 540's rotation is
  already off at 1974 (clone -39.52, game 19.54) though its position is exact. Look at why
  air_rotate_to gets no target for drone 540 (game_rot vs hm_rot, its hm_target / `best`).
- OPEN etienne_l01_r20 rt 3498 / etienne_l02_r20 rt 3501 (3 position frames each): pet darts live
  29 frames in rounds 19 and 21 but 32 in round 20 (l01: made at 1-471 -> 29, 1091-2657 -> 32,
  3468 -> 29); the clone's dart 1425 (made 3468) lives past 29. Lead: Etienne's own Range support
  reaches his pets from a level-up (round 20) until the next round start re-syncs them
  (DroneSupport.SyncMutators); compare with P-ETIENNEBUFF's level <= 7 rule.
  (2026-11-29) Levels in l01 (DBGXP): 1 to rt 1085, 2 from 1085 (the round-21 start), 3 from 3467 (round 22). So
  the pets' darts are buffed (32) only while he is level 2: placed at 1 -> 29, levelled to 2 -> 32, to 3 -> 29.
  Neither P-ETIENNEBUFF's level <= 7 nor a plain round-start re-sync gives that; check what the 1 -> 2 and
  2 -> 3 upgrades do to the pets (remade or only synced: sig(1) vs sig(2) vs sig(3) in P-DRONESYNC).
  FIXED (0.710, HYPOTHESIS P-SYNCFROM, diagnosis by the co-op session from the decomp): DroneSupport's
  spawnAndUpdateDrones runs SyncMutators once per upgrade, stripping the parent's own support (Etienne's support
  doesn't buff himself); Support has no Process, so its mutator goes back on only when it is new or its model
  changed. DroneState.sync_from (0 at spawn, else the previous sync level): keep_own needs the support's signature
  to differ between sync_from and sync_level, under P-ETIENNEBUFF's cap (the support is identical 2-15, so the
  l8 cut stays empirical). etienne_l01 / l02 MATCH; hero_levels 271 -> 273, no losses. RRBTD6_NO_SYNCFROM.
- OPEN corvus_l06 / l07 / l08 (from rt 3542 / 3551): the Spirit body (547, damage 3) takes Black
  1306 to Blue in the game (deplete 4: Haunt's +1, Haunt.GetModifiedDamage) and to Green in the
  clone: the game's Haunt went on 1306 at rt 3481 (Projectile 1735, PO and its only hit that frame,
  no W update on Corvus or the Spirit; 1306 at (40.8, -18.09), 801.7 along), the clone's on a Zebra
  at (-0.46, -36.92) (DBGDMG rt 3482). Earlier Haunts: 1959, 2139, 2319, 2521, 2821 (the previous
  haunted bloon 1196 gone at 3429). The clone casts at the same frames (RRBTD6_DBGHAUNT: 1960 ...
  3482, its +1) but picks Zebra 514, 112 from Corvus and 77 from the Spirit; the game's 1306 is 35.5
  from the Spirit at (75.86, -22.72) (1289, 35.1 away, not taken; all Blacks). Corvus's Haunt
  attack (AT 392 1, Strong) holds Green 1720 at that time, so the cast doesn't use it.
  Re-recorded with SM lines (pending/hero_rerec/corvus_l07_r40, 2026-11-29): the Haunt does NOT go to
  the Spirit's target (SM's last field: 570 at 1959 matches, then -1 / 729 / 770 / 941 / 1237 vs
  haunted 654 / 770 / 941 / 1196 / 1306); AT 392 1 holds the previously haunted bloon until the next
  cast (770 at 2520, 941 at 2820). At 3481 Explosion 1728 is made the same frame at (73.27, -34.72)
  (it then hits 1281 / Green 1720 / 1289); 1306 is 36.8 from it.
  The cast is AttackModel_Haunt_'s weapon (rate 3 s, LimitByHauntSpell.CanFire: only while no Haunt is
  active; TargetStrongModel, range 50 from Corvus, who stands at (0, 0) here; AttackFilter: not
  Moabs / Golden, not camo). Its Projectile (pierce 1, AgeModel 0.05) hits 1306 the frame it's made.
  Within 50 of Corvus at 3481: Zebras 1637 (36.9, 341.4 along) / 1645 (29.4) and Blacks (1306 44.3,
  801.7 along; others nearer the start); the game takes Black 1306 though Zebra's danger (7) beats
  Black's (6); the clone's strong_target_from takes Zebra 1637 (its clone id 514). So this Strong is
  not "highest danger": 1306 is the furthest-along bloon in range. TargetStrong.GetTarget
  (decomp/TargetStrong/GetTarget@180def490.c) does rank Attack.GetVisibleTargets by BloonModel +0xac
  (danger, field_offsets), strictly greater keeps the first; so in the game Zebras 1637 / 1645 were
  not among the Haunt attack's visible targets at 3481 (map Tutorial: no tunnels; its ATP has been
  near (-0.4, -41) at other times). AT 392 1 at 3480 / 3481 is Green 1720 (valid 0). Next: what
  GetVisibleTargets returns for this attack then (its range from Corvus at (0, 0), the shared
  grid, framesBeforeRetarget 0), or whether the Haunt projectile's bloon isn't the attack's target.
  (2026-11-29) Every cast in pending/hero_rerec/corvus_l07_r40 (Corvus at (0, 0), Spirit 547; data: Haunt
  is Strong, range 50, not MOABs; BloonModel +0xac is danger: Black / White 6, Zebra / Lead 7):
    cast  haunted        from Corvus  from Spirit  SM target  AT 392 1 (held)
    1959  570 Green      52.7         10.0         570        -1
    2139  654 Black      27.0         17.2         -1         0
    2319  770 Black      51.0         51.8         729        923
    2521  941 Black      43.5         90.5         770        770
    2821  1196 Black     38.8         132.0        941        941
    3481  1306 Black     44.3         35.6         1237       1720
  Strong within 50 of Corvus explains 2139 / 2521 / 2821 (the haunted one is among the best); 3481 fits
  Strong within 50 of the SPIRIT (only Blacks 1306 / 1289 / 1281 / 1340 there, 1306 picked; from
  Corvus the Zebras 1637 / 1645 would win); 1959 is the Spirit's own target; 1959 and 2319 are just
  past 50 from Corvus at the frame before. So the cast's target isn't one plain search: check
  LimitByHauntSpell / the Haunt weapon's emission for a target source other than the Attack (the
  Spirit's target when it has one? a search from the Spirit otherwise?), with the bloons' spots at
  the cast's own process time (not the frame before).
  At 2821 and 3481 an Explosion is made the same frame just before the Haunt projectile (1313 / 1728;
  1728 at (73.27, -34.72) by the attack's held target Green 1720, ATP (66.4, -40.2)); Strong within 50
  of that ATP fits 2139 / 3481 but not 2319 / 2521 / 2821. No single origin (Corvus, Spirit, attack
  target) explains all six: likely needs the Haunt weapon's emission / LimitByHauntSpell.CanFire
  (@0x180c7c330) / Haunt.EmitProjectile (@0x180ff6030) read, or a probe recording that logs the
  cast's candidate list.
  Haunt.EmitProjectile (decomp @0x180ff6030) emits the hauntModel's Explosion at the HAUNTED bloon's Position:
  so 1313 / 1728 are the old Haunt ending (its bloon's explosion), and the weapon (free again, LimitByHauntSpell)
  casts the same frame. That fixes the cast timing; the target pick is still the open part.
  (2026-11-29) map_cracked_corvus_l10_r40 is the same open part: the cast at rt 2737 (Projectile 803, AT 126 1 = 502)
  haunts Blue 502 (488.9 along, at (-19.31, -16.69); Corvus at (12, -6)); the clone haunts a Black 51 behind (its
  id 92, 438). Nothing differs until the Spirit's body (307) pops 502 through at 2761 (Haunt +1) and its Explosion
  821 comes at 502's spot (first position difference 2762). Not a leak (tried P-HAUNTLEAK: no leak there).
  SOLVED (2026-11-29, HYPOTHESIS P-HAUNTFIRST): the cast goes to the First bloon in the Haunt attack's range, not
  the Strong one its model lists: cracked / cornfield / corvus_l10 MATCH, chutes 1281 -> 694, coveredgarden 1952 ->
  13, erosion 1509 -> 413; hero_levels 264 -> 268, hero_maps2 54 -> 56, hero_new 2 -> 3, mk_hero 47 -> 48, no
  losses. (Whether it is First or the tower's selected mode is untested: every recording keeps First.)
  RRBTD6_NO_HAUNTFIRST.
- FIXED 0.746 (P-SPIRITLEAD, RRBTD6_NO_SPIRITLEAD): the Spirit's First is the frame-start path leader when
  IsBloonValid passes it, else the segment brackets (distanceUntilLeak order, a segment's bloons in list order).
  +6: map_coveredgarden / chutes / erosion _corvus_l10_r40, corvus_l03_mk, corvus_l14_r60, corvus_l15_r60; no
  losses. (The earlier "bracket First" try had no leader step.) Was:
- OPEN map_coveredgarden_corvus rt 3462 (13 bloon frames from 3482) and likely map_chutes_corvus rt 2502: the Spirit's
  new target (SM last field) is Green 2032 at x 142.4, on a row of Greens heading off the map's right edge (x 150);
  the clone's spirit_target takes the Green ~3 ahead of it (clone id 960; on the map, 2.3 from the Spirit at
  (150, -27.2)), so it drops it a few frames earlier (off the map at 3467 vs 2032 at 3472) and the Spirit's x is
  0.1 off at 3472. SpiritTowerMovement.GetTarget (decomp @0x180d964c0) is BloonManager.GetTarget from the parent's
  position with the parent's TargetType and a BloonFilter of the Spirit (GetTargets + a sort for one special type).
  Tried and reverted: bracket First (segments by distanceUntilLeak; every Corvus recording much worse), segment
  centre on the map with the no_target flags (worse from 1213). Next: what in the BloonFilter / GetTarget leaves
  the front Green out (its segment, its filing, the filter's on-map test with the bloon's radius?).
  Also tried (reverted): the Spirit's filter needing the bloon's segment centre on the map (prev_dist filing):
  corvus_l02 1240 -> 1078, l14 203 -> 194, but coveredgarden 13 -> 2111, erosion 413 -> 2334.
  (2026-11-30, decomp) SpiritTowerMovement.IsBloonValid @0x180d96e00: not destroyed (+0x21); camo needs the tower's
  camo (+0x196) else BloonModel +0x8a false; BloonModel +0x8f isInvulnerable false;
  then Map.IsPointOnMap(the bloon's Position via vtable +0x828 -> ToVector2, border 0), which is worldXMin/Max and
  the Z pair (Map.IsPointOnMap @0x180f5c2b0). The clone's spirit_target ok() is b.hp > 0, camo, on_map(b.pos, 0)
  with WORLD_X 150 and bloon_nontarget. The game drops the front Green (x ~147-150, on the map by 150), so either
  its Position isn't b.pos there (the +0x828 getter: display / after-move spot) or worldXMax isn't 150 here
  (the "150 + 28 under a runtime flag" note at the Rosalia lead). Next:
  print the front Green's b.pos / prev against x 150 at rt 3462.
  (2026-11-29) map_erosion_corvus rt 1950 is the same kind: the Spirit at (116.56, 114.82) (by the top edge) retargets
  and its next step (7.1 deg turn, then accelerating) points at Blue 915 (444.12 along, 7.2 away, -113.6 deg); the
  clone's First takes Blue 1238 (449.27, 2.9 away, -80.3 deg). Tried and reverted: leaving out bloons within 4 / 6 / 8
  of the Spirit, and bloons its body projectile has in collidedWith: every Corvus recording much worse.
- hero_levels status 2026-11-29: 159/181 exact (open: adora_l15, brickell_l07/l11, churchill
  l11-l15/l17, corvus l01/l02/l06-l09/l14/l15, etienne l01/l02/l11/l15/l19).
- (older) NEXT Etienne lead: Etienne's Range:Etienne support (+10%, range_life: TravelStrait lifespan x 1.1)
  reaches his pets in the game at l04 / l05 / l07 (darts living 32 frames, data 28.8: rt 31 / 60)
  but the clone doesn't buff them; at l16 (rt 90) it's the other way round (the clone's darts outlive
  the game's). Which drones a support reaches (their tower position vs the air unit, when the game
  re-checks TowerInRange) is the question; the clone checks the sub-tower's pos against the support's
  radius every frame (supports_for).
  Data so far (most common lifetime of 4.17-a-frame darts per recording, frames): l01-l07 32,
  l08 / l09 both 29 and 32, l10-l20 29. The drone weapon's lifespan is 0.48 s (28.8) at every level
  and Range:Etienne only comes at level 2, yet l01 shows 32: so 32 isn't (only) the range buff -
  first map each dart to the tower that fired it (W lastEmission + the P line's start) before
  changing P-DRONESYNC (`sync_level` / `sig`, which the l03 / l10 / l20 recordings fit).

### ETIENNE (pending/hero_new, 2026-11-28)
- A drone's First / Last (PursuitSettingCustom.GetTargets -> Targetting.GetTargets): GetGlobalBest's
  leader (frame-start distance, list order on ties, camo the filter refuses left out) first when its
  segment is in range and the filter passes, then the brackets. etienne_l03 rt 1410 (swarm drone
  5's Last keeps Yellow 951 behind Blue 941 on the same segment); etienne_l10's bloon frame gone.
- DroneSwarm.Process / StartMovingBack (VERIFIED-DECOMP @0x180e2c420 / @0x180e2d470): at activatedAt +
  durationFrames (1110; the ability's frame, one before the drones' born) the swarm drones get a
  custom movement to Etienne (ignoreTargeting, dontStrafe; canEndCustomMovement off) and each is
  removed once within droneEndRadius 14 of him (checked that frame too). SubTower::back.
- A drone removed this frame still repels the others (its spot stays in heliPositionsInRepulseRange
  till their next check): Game::heli_ghosts. etienne_l03 position frames 721 -> 130.
- OPEN etienne_l03 rt 1510: swarm drone 648's velocity 0.11 off (pet 442's 5e-4) with 732's ghost
  in its list (near [35, 2, 33]); 676 / 704 exact. DBGHELI prints HELI / HELIT / HELIR lines.
- OPEN etienne_l10 rt 1720 (positions), etienne_l20 rt 1308 (positions) / 1481 (bloons).

### CHURCHILL levels (pending/hero_levels, 2026-11-29)
- 11/17 exact. FIXED l05 / l06: Armor Piercing Shells' MutateCreateProjectileOnExhaustPierceOnAbility
  (countIncrease 2 on CreateProjectileOnExhaustPierceModel_MainProjectileCPOEP for 600 frames) is now
  exported (boost `cpoep`, contact `cpoep_name`) and raises max_count on shells fired while it runs
  (rt 809: a shell keeps flying after its third explosion).
- OPEN l11 rt 1525 (l12 rt 1665, l13 rt 1519 look alike): Explosion 5149 (the game's, born 1518)
  on its last frame (X expire in block 1524) re-collides only with bloons it already hit; it doesn't
  meet Zebra 4506's three Green copies (M copy in block 1523, made by a MachineGun pop) though they
  are within 18 + 8. The clone's Explosion (uid 250) pops them. Tried: leaving bloons on their first
  move (newer than the projectile) out of its candidates - l11 unchanged, l12 / l13 worse; reverted.
  Look at how a MachineGun (InstantDamage) pop's copies enter the CollisionGrid.
- OPEN l14 / l15 rt 1118 (one projectile 0.2 off), l17 rt 2398 (a projectile 0.5 off).

### HERO MAPS (pending/hero_maps, 2026-11-29): 29/37
- FIXED map_middleoftheroad_obyn (Wall of Trees' Damage overrides the distribution blocker).
- FIXED map_geared_churchill (HYPOTHESIS P-GEARHERO): Geared's RotateArea doesn't carry a hero;
  Churchill on the big gear (area 1186, inside its polygon at every turn) stays at (-36, -58) all
  run in the game while the darts / druids / sentries placed on it turn. One recording: it could
  also be Churchill's footprint. RRBTD6_NO_GEARHERO turns it off.
- FIXED (P-PUSHSEG, below) map_blons_dand rt 1620: the level-10 Macaque's Stomp (plain Single from the eject point at
  this level; at_tower only through level 9) leaves at (-105.86, -65.08) in the game with the tower's
  W rotation -108.04 (it turns only at throws: -164.02 at 1500, -109.92 at 1560, -108.04 at 1620)
  and direction (-0.951, -0.310) (-161.96 deg) at Target 1535; the clone's tower turns to -158.48
  for that throw. Find what the game's turret takes at an alternate's throw.
  (2026-11-29) Same lead in map_darkdungeons_dand rt 3146 (StompProjectile 3469, made 3145): its D (0.8504,
  -0.5262) is exactly (sin, cos) of the tower's W rotation at the throw (121.74677): the Stomp flies along
  the tower's rotation (as blons: -108.04 -> (-0.951, -0.310)). That rotation is NOT the angle to the
  target (Black 3243 at (-28.89, 2.40) from DanD (-48, 20): atan2(dx, dy) 132.6; blons: Yellow 1535
  -121.4 vs -108.04). In Dark Dungeons the rotation points at about (-19.6, 2.4), 9.3 ahead of the Black
  along its path (its 0.9375 a frame x 10); blons' Yellow is held (still), and the turn is 13.4 deg off
  too. Next: the Macaque's RotateToTarget / turret model for an alternate (a lead along the path by the
  projectile's travel time? the target's PathMovement prediction?), from the decomp.
  SOLVED the angle (2026-11-29): the rotation is atan2(dx, dy) from the tower's spot raised by 5.8 in y (10 /
  tan 60 = DISPLAY_TOWER_HEIGHT's lift, aim_origin_y): blons -107.98 vs -108.04, dark dungeons 121.69 vs 121.75
  (target at its spot one frame before the throw); no lead. The clone's turn-toward-target block already lifts
  the origin, but DanD's Macaque throws don't pass through it (DBGROT never printed for tower 0), and the
  throw-start `tw.aim = atan2(p - pos)` isn't it either (lifting it changed nothing). Next: find where the
  morphed Macaque's alternate Stomp gets its game_rot / emission angle, and lift that origin.
  FIXED map_darkdungeons_dand (2026-11-29, HYPOTHESIS P-PUSHSEG): the angle was right; the TARGET differed.
  The previous Stomp (3469, made 3145) knocks the leading Red from 282.0 to 242.0 in rt 3146's collision pass,
  and the Macaque's throw that frame goes to Zebra 3243 (274.3): the knockback's Bloon.Move files the bloon on
  its new segment at once, so Path.Process's leader and First's brackets see it there. The clone kept the
  frame-start prev_dist / seg_dist, so the Red still led. Now set at the PushBack site (not wind).
  RRBTD6_NO_PUSHSEG. (Setting the position there as well, P-PUSHPOS, isn't it: the Red stays in range.)
  map_blons_dand MATCH with it too (rt 1620: a Stomp knocks Zebra 1687 back 20 on the throw's frame).
- OPEN map_cargo_silas (the Silas freeze / Rime lead above), map_erosion_corvus rt 1142 (Haunt,
  mana +12 missing at 1142), map_fourcircles_etienne / map_resort_etienne (drone positions),
  map_blons_dand rt 1620, map_quad_dand rt 2685, map_luminouscove_adora
  rt 3587 (see ADORA homing).

### HERO MAPS 2 (pending/hero_maps2, 2026-11-29: tools/mod/gen_hero_maps.py, 68 scenarios)
- HYPOTHESIS P-ROUTCELL: a bloon a route jumps to another path (Ancient Portal's portal, more than 10
  moved) is met by a line (GetInLine) at its new spot for a frame; not by the CollisionChecker
  (map_bloonariusprime_dart_205: a Black routed to a path start isn't hit there). Bloon::jumped.
  map_ancientportal_adora first difference 623 -> 2889.
- (2026-11-29) HYPOTHESIS P-LINEMOVED: the line of a tower made by an ability (Adora's Ball of Light)
  meets bloons in the CollisionGrid cell of their moved spot, not last frame's; bloons made this
  frame keep the parent's cell (adora_l20_r80 rt 1070). map_ascent_adora rt 644 (Green 1473 is in
  the line's cell only by its new spot) and map_alpinerun_adora rt 623 (six bloons, not eight) now
  MATCH; hero_maps 30/37, hero_maps2 48/65. Placed towers' lines (desperado / sniper) keep last
  frame's cells. Why is open: the game made the Ball of Light (244, rt 400) before those bloons, so
  process order doesn't explain it. RRBTD6_NO_LINEMOVED.
  (2026-11-29) Bloons made this frame too (P-LINENEW): at their own spot, without the BloonGrid slot
  test (which holds the parent's cell). mk_hero/adora_l20_mk rt 998: Yellow copies 5490 / 5498 / 5506
  of 3876, made in block 997 off the line, aren't met by line 5514; adora_l20_r80 rt 1070 still
  matches (that case had failed only through ggrid.visits). Every Adora recording matches except
  adora_l15 (its retarget lead). RRBTD6_NO_LINENEW.
- map_adorastemple_adora now MATCHES too (P-LINEMOVED).
- OPEN adora_l15_r60 rt 1070 (first bloon diff 887 -> 1120 with P-LINEMOVED): bolt 6007 (AdoraTrackTarget)
  hits MOAB 5816 in block 1069 and takes a new Target: the game's is Zebra 6125 (the parent, at
  173.6 / 174.54), the clone's (DBGADORA) is the newest copy (game 6160) at 154.51 (-179.09), 13.4
  away against 19.8, so it turns 7.67 deg, the game the full 9. The copies were made by a deplete
  (Projectile 6133) in block 1069. TRIED P-SEEKNEW (seek_pick skips bloons made this frame): fixes
  1070 but breaks rt 1078, where the game's bolt 5205 does take copy 6195 (made 1077, at 167.86).
  So it's not when the copy was made but where it is: 154.5 is on Tutorial's first segment
  (one straight line from (-333.6) to (-19.2), no no_target flags), past the screen edge, while
  167.86 (x -165.74) is nearer. Next: what GetClosestTarget / Path.IsSegmentInRange does with a
  bloon held behind the entrance (dist below the 1.25 x radius clamp), or the segment's on-map test.
  (2026-11-29) Tried (reverted): no seek candidates past x +-178 (worldXMin / Max + 28): adora_l15 0 bloon frames (34
  position), but ace 26 -> 24, combo 17 -> 13, mk_combo 15 -> 12, wizard 36 -> 34, ninja / mermonkey / adora /
  rosalia -1: other seekers do take bloons out there. So the rule is narrower than x alone (only this copy's state:
  made this frame by a deplete, behind the spawn clamp?).
  Narrower, also reverted: only bloons made this frame past +-178: adora_l15 still 0 bloon frames, but ace_205,
  ace_205_village_r102, combo7_ninja_paragon and wizard_250 lose position frames (their seekers take such new
  bloons). So it's AdoraTrackTarget's own pick, or the copy's spot against the spawn clamp (154.51 left out, 167.86
  taken; Tutorial spawn 183.6).
  (2026-12-01) It is process order: AdoraTrackTarget.GetNewTarget (@0x180c84980) is BloonManager.GetTarget with
  TargetType Close (static +0x48), range 99999, BloonFilter(IsBloonValid: FilterBloon + IsTargetLineClear), run in
  the bolt's own Process. rt 1070 (frame 1089): bolt 6007 hits MOAB 5816 and retargets; copy 6160 is made later that
  frame by Projectile 6133's deplete of 6125, so the bolt can't see it and takes 6125. rt 1078 (frame 1097): copy
  6195 is made by bolt 5229's hit, and 5229 is listed before 5205 in PL (5237 5229 5197 5205 ...: pooled objects keep
  their list place), so 5205 sees it. TRIED (Mac only): P-SEEKMADEBY, seek_pick skips bloons made this step by the
  hit of a projectile later in the clone's `projectiles` Vec: adora_l15 first diff 1070 -> 1135 (bloon frames 40 ->
  11), but the full regression drops 2342 -> 2298 (ace, adora_l08 / l10_mk / l13, maps adora, obyn, wizard, ninja
  close / last, heli). By uid order instead: rt 1078 breaks. So the clone's Vec order isn't the game's process
  order for these seekers. Next: model the process list's pooled order (PL lines) or find what else differs in
  those recordings' same-frame copies (made by the seeker itself? by towers?).
- OPEN map_erosion_etienne rt 152 (9 bloon frames; plane positions from 152): drone 197 idles at
  (139.18, 109) next to Etienne (143, 109) and IdleMoves at 152. The clone's three tries: (128.37,
  130.28) off the map, (121.89, 92.5) taken, (129.44, 111.74) taken (last passing wins). The game's
  drone heads for the second try (its first step (-5.94, -5.03), towards (121.89, 92.5)). Checked against
  DroneIdle.IdleMove (decomp): IsPointOnMap margin 0, neighbour test DistanceSquared < the drone's
  TowerModel RadiusSquared (EntityModel +0x44, 36 here) against each DroneSupport drone's
  CustomMovement.position while isActive, else its Position; all as the clone. Tried "first passing
  try wins" (the decomp's goto after SetCustomMovement): breaks every Etienne level; the last one
  is right. So the game's third try must fail: off the map only if worldZMax < 111.74, which
  Rosalia's on-map pursuit points (y 115.84) rule out; or its third spot differs (draws, or the
  parent's Position). Next: an RNG probe of the three draws at 152, or the game's Etienne Position.
- OPEN map_fourcircles_etienne rt 950 (first position diff; bloons from 1001): drone 379 (clone tower 7, Last) matches
  to 949; at 950 both velocities are capped at 45 but the game's turns less: back-solved with the clone's own
  acceleration (3.818 a frame), the game's pre-cap pull is at 123.88 deg, the clone's dest (-67.42, -82.67) at
  125.32. That frame the clone's pursuit target goes 16 -> 34 (HELIT) with the dest kept from 949; the
  repulsion (near [11, 9, 5, 10], sum (16.52, -40.11)) also feeds the pull. Next: which of the two differs
  Re-derived from the HM lines (range 30, force 15): the game's velocity is reproduced to 2e-6 (dest pull 121.6)
  with neighbours 323 / 351 at their rt 950 spots (moved already this frame) and 150 / 295 at their 949 spots;
  the clone takes all four at 950. So the repulsion positions aren't the neighbours' live positions for every
  heli: either the drones' process order differs (379 after 323 / 351, before 150 / 295) or the stored
  heliPositionsInRepulseRange entries are refreshed only for some (HeliEnter / Exit timing, P-HELIREPULSE).
  Next: the process order of Etienne's drones (sub-towers by creation? by drone slot?) against more frames.
- (2026-11-29) HYPOTHESIS P-IDLESTART: a drone's DroneIdle counts from the frame after it is made
  (map_endoftheroad_etienne: the two pets' R r 120 300 draws 151 / 201 at rt 1, their first idle moves
  at 153 / 203; the clone's were one frame early, and on Erosion the late IdleMove draws other
  numbers, so its spot differed too). Position frames: endoftheroad 1526 -> 1043 (first 152 -> 688),
  erosion 1191 -> 563 (first 754), resort 1103 -> 736, firingrange 2844 -> 2119. RRBTD6_NO_IDLESTART.
  (The erosion note above about IdleMove's third try was this one-frame shift.)
- OPEN map_endoftheroad_etienne rt 688: all six drones (pets 100 / 132, swarm 221 / 249 / 277 / 305,
  pursuing) differ: the First ones (pet 132, swarm 277) still match; the Strong ones (pet
  100, swarm 221 / 249) and the Last one (305) don't. HM velocities: pet 100 (16.09, -28.90) at 687 ->
  (9.40, -17.05) at 688 -> (13.08, -19.59) at 689 (221 / 249 the same shape): a one-frame near-halving,
  ~x0.584 / x0.590 per axis (not a pure scale), then speeding up again. The clone's (DBGHELI) eases
  to (15.47, -25.22) heading for (103.15, -6.05) as its Strong pick moves 7 -> 14 (687) -> 18 (688);
  the AT lines (attack targets) stay 185. Likely the game's pursuit had no target for that frame
  (noTargetSlowdownDistance / noTargetVelocityScale near lastDestination) or a destination right by
  the drone. Next: read HeliMovement's pursuit (PursuitSettingCustom.GetTarget for Strong) for when
  it returns none, and back-solve the 688 destination.
- (2026-11-29) HYPOTHESIS P-PRELEAKCD (harness only): SimRecorder's forced `# ability` activation starts an
  activateOnPreLeak ability's cooldown (Magic Barrier forced at 399, its pre-leak casts at 1129 / 1902 / 2681 /
  3432; the clone's cooldown from placement made it fire at 1016 on a Black the game lets leak; the 399
  barriers end at 633, so it isn't IsActive). Not for Bomb Blitz (activateOnLivesLost too, once a round:
  bomb 35 -> 32 with it). map_darkdungeons_dand 1847 -> 152 bloon frames, first diff 1027 -> 3448 (a
  projectile 2 off at 3146). RRBTD6_NO_PRELEAKCD.
- (2026-11-29) HYPOTHESIS P-SPAWNPATHS, replaces P-PATHSBLOONS: TargetTrack.pathsWithBloonsThisRound is
  Spawner.GetAllPathsForRound (GeneratePoints @0x180e07b10 -> Spawner @0x180f73320 -> the junction's
  PossibleRoutsForRound: the base Splitter's is its Paths, same code as get_Paths @0x18055dee0;
  AlternateRoundSplitter / the multi-path one that round's, INFERRED as their SpawnRout), not the paths of
  the bloons out now (SpawnRoute::paths_for_round). map_spillway_silas (Ice Wall every 600 frames from rt 1)
  MATCHES; Ravine's Totem still never throws after rt 1 (it sees only split paths). hero_maps2 52/65.
  RRBTD6_NO_SPAWNPATHS.
  The gate still only applies while bloons are out: applying it at rt 1 too (no bloons yet) stops
  Muddy Puddles' extra rt-1 Totem (the clone throws one the game doesn't) but breaks Ravine, where the game
  does throw at rt 1. Both are AlternateRoundSplitter maps: likely the list is made for another round at
  rt 1 (GeneratePoints before the round is set). map_muddypuddles_obyn's bloons (from 1105) are the Totem
  zone lead, unchanged.
  DONE (2026-12-01, HYPOTHESIS P-TRACKPATHS, replaces the bloons-out gate): TargetTrack.GetTargets
  (<GetTargets>d__8.MoveNext @0x180e0b7d0) walks the points from the cursor once, passing over (cursor + 1)
  each point whose segment's path isn't in pathsWithBloonsThisRound; no bloons need be out. The list is
  Spawner.GetAllPathsForRound: the spawn paths plus GetAllExitPathsForRound's exits on down (Ravine: round
  39's Path1 splits are in the Totem's range, round 40's Path2 splits aren't). It takes the new round only at
  the next FactoryFactory.Flush (every 60 frames), not at the round start: Muddy Puddles round 40 from rt 660,
  first Totem at sim frame 720 in both recordings (hero_maps2 rt 704, hero_maps_bm rt 701, 3 frames apart),
  right after the FF 0 line (`Game::track_round`; INFERRED, the mechanism isn't found). Both
  map_muddypuddles_obyn MATCH, Ravine still MATCH; full Mac regression 2411 -> 2413, nothing lost.
  RRBTD6_NO_TRACKPATHS.
- (2026-11-29) HYPOTHESIS P-AREATRACK: on a map whose logic cycles areas after every round (Midnight Mansion's
  doors: AfterRound nth 1 + CycleAreas), the round end also remakes the TargetTrackOrDefault ability lists,
  twice each as when made, before the onlyTargetPathsWithBloons ones (map_midnightmansion_obyn rt 1101: three
  40-point shuffles, Brambles, Brambles, Totem; on the Tutorial only the Totem's). Applied everywhere it broke
  obyn l04-l10 / middleoftheroad / mushroomgrotto. map_midnightmansion_obyn MATCHES; hero_maps2 51/65.
  RRBTD6_NO_AREATRACK. (Muddy Puddles also improved under the unconditional version: 2479 -> 1960.)
- OPEN map_firingrange_etienne rt 930 (bloons from 2577): swarm drone 668 (HELI t 7, group offset (-14.27, 4.64))
  matches through 929, where its pursuit destination jumps (-86.25 -> -94.95, the pursuit point p from
  (-71.98, 34) to (-80.68, 34): a new target). At 930 the clone's destination is (-94.85, -29.36) (p +0.10,
  its target moving) and its velocity (23.236, -35.809) vs the game's HM (23.288, -35.781): the game's
  destination moved differently that frame (its new target's spot before / after the move, or seg_dist).
- Batch (65 recorded, 3 failed to record): 39 exact: Benjamin 2/4, Churchill 2/3, DanD 3/4, Ezili
  4/4, Geraldo 4/4, Gwen 4/4, Jones 4/4, Obyn 1/3, Pat 3/3, Psi 2/4, Quincy 3/3, Rosalia 2/4, Sauda
  4/4, Silas 3/4. Corvus 0/4 (the Haunt lead), Etienne 0/4 (drone drift), Adora 0/4 (lines / bolts).
- FIXED map_bloodypuddles_benjamin (HYPOTHESIS P-RANDTLEAK): RandomTarget's candidates go by each
  segment's distance to its own path's exit, nearest first (Bloody Puddles' shorter path 5's
  segments before path 0's: the Trojan's 3rd of 14 is Black 560). map_balance_benjamin now to
  rt 3142. RRBTD6_RANDT_SEG brings back the segment-index order; DBGRANDT prints the list.
  FIXED map_balance_benjamin (HYPOTHESIS P-ROUTESEG): a bloon a splitter routes onto its next path
  is filed on that path's segment for the frame (prev_dist / seg_dist = its new distance): a Black
  routed onto PathLHEnd at 0.6 was the game's 35th Trojan candidate, the clone's segment index came
  from the old path (95 of 17). RRBTD6_NO_ROUTESEG. hero_maps2 43/65.
- (2026-11-29) HYPOTHESIS P-INSTANTCOPY: an instant shot's pop marks a copy's own layers unplaced too
  (parent_unplaced, as P-DOTCHILD): map_candyfalls_churchill 81 -> 3 bloon frames (one Black at 488
  left). Tried with P-INSTANTPASS (every InstantDamage hit as instant): mortar / sniper / wizard /
  mk_ab / mk_t5 / mk_up worse; dropped. RRBTD6_NO_INSTANTCOPY.
- (2026-11-29) P-INSTANTCOPY also on the virtual copies: a virtual copy's own first virtual child
  keeps its parent's unplaced (vunplaced = in_instant && (!first || parent_unplaced)). The deplete
  cascade's second level dropped it, so one copy (game 1300, clone 222: processed false, cell = pos)
  was in the grid a frame early and the lingering Explosion met it in block 487. map_candyfalls_churchill
  and map_cargo_churchill now MATCH. RRBTD6_NO_INSTANTCOPY turns both off.
- FIXED (P-TRACKPATHS above) map_muddypuddles_obyn rt 1105: Pinks slow to x0.6 from ~423.4 along Path3 (track speeds all
  1.0 there): Nature's Ward Totem's zone (radius 32, x0.6 non-MOAB). The game's totem is projectile
  135, thrown at rt 399, at (39.58, 97.21) (gone 1098); its other throws 703 / 1783 / 2863. The
  clone's totems go at rt 4 and 1084, both to (-32.81, 105.43). On Tutorial / Mushroom Grotto /
  Midnight Mansion the game throws one before rt 1, then 399 / 1080 (as the clone): on Muddy
  Puddles (Obyn at (2, 108), the paths come in from y ~281) the game's TotemAttack (range 43,
  track_only_bloons) has nothing at the start; find what the clone's attack 1 takes at rt 4.
  Tried P-PATHSONMAP (only on-map bloons count for P-PATHSBLOONS): no change, the clone's rt-4 throw
  isn't decided there (the fresh-placement refresh / an empty bloon list lets it through). Reverted.
- DONE (2026-12-01, P-ROSAHEADWRAP, shipped in 0.751): past the path's end (Path.IsInBoundsOfPath false)
  GetPursuitDestination's heading point that leaves the map goes to WrapLineAroundMapEdge with the bloon's position as
  both ends, so it never wraps and she keeps lastDestination (RM velocities at rt 596-612 all point at (62.17, 115.84)).
  map_sanctuary_rosalia (hero_maps2 and hero_maps_bm) MATCH; full Mac regression 2337 -> 2338, nothing lost. Old notes:
- OPEN map_sanctuary_rosalia (and map_ravine_rosalia rt 743 likely): RosaliaMovement (RM lines, not
  compared by the harness) drifts from rt 598, where she flies past the map's top edge (y 123.55,
  then 124.3 / 125.0; the clone 0.03 / 0.07 behind and growing); by 794 she sees a Black the game's
  doesn't (game throws at 662 and 816, the clone at 794). Look at her pursuit destination / clamp
  off the map edge (DBGROSA prints the clone's spot one frame ahead of the RM line).
  DBGROSA's ROSAD line (target, dest, velocity): the clone's velocity matches the RM line's to rt
  596 and is 0.02 off from 597, the frame its destination reaches the map edge (dest y 115.84 ->
  116.0 from WrapLineAroundMapEdge; its x 61.9 then 60.61 / 60.09). Tried: no clamp (no change: the
  116 is the wrap's) and no wrap (the off-map path point: worse, from much earlier). So the game's
  wrapped point differs near the corner: compare wrap_line_around_map_edge with the decomp
  (Map.WrapLineAroundMapEdge) for a line leaving through the top edge.
  (2026-11-29) Compared: the clone's wrap is the decomp's (WrapLineAroundMapEdge @0x180f61540: edges
  bottom (worldZMin -116), right, top (worldZMax), left; directions (1, 0) / (-1, 0) and (0, -1) /
  (0, 1); WrapLineAroundMapEdgeIntersect @0x180f613f0: hit + way x (Distance(from, to) -
  Distance(from, hit)), way by signed AngleBetween), and GetPursuitDestination / UpdateMovement
  match (GetPointWithinMap margin 0, then TruncateVector2(2)). worldXMin/Max are 150 + 28 under a
  runtime flag (Constants @0x18149c290 / c250); worldZMax's value is set at runtime (unread).
  Back-solved from the RM velocities (direction of the change, uncapped): the game's destination
  is on y = 116 at x 62.00 (597), 62.03 (598), 62.06 (599). The clone's pre-wrap points are
  (62.42, 116.31) / (62.25, 116.99) / (62.49, 117.45) from bloon (39.30, 73.67) / (39.55, 74.13),
  crossing y 116 at x 62.25 / 61.73 with leftovers 0.35 / 1.12, wrapped left to 61.91 / 60.61 /
  60.09. The game's x is neither the crossing nor crossing +/- leftover, so its pre-wrap point or
  origin differs (Bloon Position via vtable +0x828 vs the path point; Path.DistanceToPoint near
  the edge). Tried and reverted: edges at 178 / 144 (WRAPX / WRAPZ), the nearer direction
  (WRAPNEAR): all worse or no better.
- FIXED silas_l12 / l13 / l15 (2026-11-29, HYPOTHESIS P-MOABFREEZEDUP): Silas's Freeze (moabs true) put again on a
  MOAB-class bloon that has it is a second timed mutator behind the first, which keeps its time (rt 611 "before 51
  after 51"; the BFB slowed to 671). Frostbite (DetonateEffect) at 658 takes the first, 5 left, 1 damage; the clone
  had refreshed it to 60 (14 left, 3 damage, and the slow gone). Levels 12-15 only because the Rime explosion's 5
  damage shows it. hero_levels 268 -> 271, no losses. RRBTD6_NO_MOABFREEZEDUP.
- (2026-11-29) HYPOTHESIS P-PERCROUTE: Bloon.PercThroughMap's MaxDistUntilSpawn / MaxDistUntilLeak count the routed
  paths before (the longest way in) and after (maximumDistanceUntilLeak) (map_ravine_rosalia rt 670: Rosalia keeps
  Black 1217, routed onto path 5 at 0.1, over a bloon 53 along the 71-long entry path 3; her velocity change fits only
  1217's pursuit point (72.44, -65.99)). Ravine first diff 738 -> 798 (2638 -> 2540 bloon frames), nothing else
  changes. Tried first: her First by distanceUntilLeak brackets (P-ROSABRACKET): ravine fine, rosalia 3 -> 1,
  hero_levels 264 -> 256.
- FIXED map_ravine_rosalia (2026-11-29, HYPOTHESIS P-ROSAUNTIL): her pursuit First goes by the distance until leak
  (leak_dist through exit routers - dist), not PercThroughMap: rt 744 (Red 1413 just destroyed) she takes Black 1266
  on path 5 (299.8 to go, perc 0.167; its pursuit point (40.24, -57.97) fits the velocity change at -82.4 deg) over
  1236 on path 4 (327.8, perc 0.192). One path alone orders them the same; rosalia 3/3, hero_maps2 54/65.
  RRBTD6_NO_ROSAUNTIL. (Other First users on routed maps may want the same; untested.)
- (2026-11-29) HYPOTHESIS P-ELITEPATH: Elite's equal keys go path by path in PathManager order, then
  segment (map_patspond_psi rt 2861: past 50% every key is 1000000.125 in f32; the global leader, a
  White past BottomPath's leak, isn't a candidate, so Attack2 takes TopPath's Yellow 2920 (seg 81) over
  BottomPath's Black 2584 (seg 85)). map_patspond_psi MATCHES; hero_maps2 49/65. RRBTD6_NO_ELITEPATH.
- RESOLVED 2026-11-30, game-side, not a clone rule: re-recorded with the same seed (pending/hero_maps_bm/,
  recorder with F lives + BM mutator lines), the game's own run parts from the old one at rt 2802 (the White
  copy walks on, as in the clone) and the clone MATCHes it. The old run's held copy was that launch's pool
  state; don't model it. Old notes kept below. map_peninsula_psi rt 2802 (map_patspond_psi was a different case, see P-ELITEPATH): Psi's
  DestructiveResonance 2894 pops Zebra 2187 at 2800; its copy White 2903 (8.6 behind, 475.8025)
  never moves again in the game until destroyed at 2855, and 2894's Target becomes 2903 (PT 2894
  2903 0 from 2801): the copy takes over the psychic hold. The clone's copy walks on.
  (2026-11-29) Mechanism, from the recording: held White 2801 runs out at 2799 (its OnDestroy emits
  2894 with 2801 as Target, Psi damage destroys it whole, so its object goes straight back to the
  pool, as P-POOLBACK). At 2800 2894's first hit is "HP 2894 0 0 White": on that dead pooled
  object (id 0). DestructiveResonance has no psi spec, so the hold 2903 carries isn't 2894's: Psi's
  splash 2861 (BaseProjectileSplash, psi [1, 0.15, 0, 900]) hits 2801 at 2797, 2798 and 2799, each
  a PsiEffect.Collide (RemoveAllMutators, then a new PsiBloonMutator; Mutate @0x1811f6910 mutates
  the model). A White's hold is total 6 x 0.15 x 60 = 54 frames: on at 2800, out at 2854, and its
  OnDestroy resonance 2959 pops 2903 at 2855 (HP 2959 2903), as recorded. So the 2799 / 2800
  mutator landed on 2801's object after 2801 was destroyed (its old hold's OnDestroy damage, or
  RemoveAllMutators firing it), and the next bloon made on that object, copy 2903, took it with
  the model. Open: the exact order (why the 2797 / 2798 hits don't kill it). To model: a bloon
  destroyed whole by its Psi damage gives its object back at once (P-POOLBACK past fresh /
  childless); a Psi hold put on in the same pass after that stays with the object; fact_create's
  next bloon on it takes b.psi / psi_destroy. RemoveAllMutators: PsiEffect.Collide @0x180cd3850.

### PAT / SAUDA / SILAS levels (pending/hero_levels, 2026-11-29)
- Pat 17/17, Sauda 17/17 exact on the first compare. Silas 18/18 since 0.705 (P-MOABFREEZEDUP, below). Was OPEN l12 / l13 / l15 rt 658: BFB
  513's step (base 0.1875) is 0.0938 to rt 602 (Ice:Regular:Freeze from 573 + Silas:Rime stacks), -0.24
  at 603-607 and 612 (pushed back), then 0.06 from 608 on through 668 in the game, though Silas's
  own Silas:Regular:Freeze (added 602, 60 frames; again at 611, not refreshed) is over by 662. The
  clone's BFB returns to 0.0937 when its Silas freeze goes (rt 658, right after the Ice freeze's
  refresh at 657). Find what holds the game's BFB at 0.32x after 608 (Rime's slow per stack on a
  MOAB? the Ice freeze's own slow for MOAB-class?).
  Simpler case, hero_maps/map_cargo_silas_l10_r40 rt 480-481: MOAB 374 has Silas:Regular:Freeze
  (added 448, again 452; 100 frames left in the clone at 480) when Rime re-applies
  Ice:Regular:Freeze at 480. The game keeps Silas's freeze (step 0.0792 on) and its Silas shot 428
  takes the MOAB 136 -> 110 that frame (26; the clone's: 1, spec damage 0 + Rime's 1); the clone's
  Silas freeze is gone at 481 (not removed by silas_rime_hit, which only drops the Ice freeze id).
  Find which clone path drops it (a layer depletion on the MOAB's hit?) and where the game's 26
  comes from (a frozen-bloon bonus).
  Later: the 26 is Frostbite's DetonateEffect (dps x 100 frames left / 60; it then removes the freeze),
  so the freeze going is right. The difference is the MOAB's speed after: the game's step stays
  0.0792 (as since well before 448: not the Silas freeze), the clone's jumps to ~0.49 at 481 (more
  than a plain MOAB's 0.4167). Look at frozen_speed / speed_mult for a MOAB with Rime stacks and
  the Ice freeze's x1 slow once the Silas freeze is detonated. (Base step on Cargo: 0.4948; Silas's
  ability freeze from 400, 180 frames, holds it at 0.0792 = freeze speed 5 x 0.95.) Tried P-DETONATEMOAB
  (a MOAB keeps the detonated freeze): silas l11-l19 broke, reverted.
  FIXED (2026-12-01, HYPOTHESIS P-RIMEKIDKEEP, RRBTD6_NO_RIMEKIDKEEP; full Mac regression 2433 -> 2435, nothing lost):
  both map_cargo_silas recordings exact. SilasApplyRime's freeze cascades to the hit's copies, but a copy that already has
  the freeze (taken from its frozen parent as it was made) keeps its time; only the hit bloon is refreshed (rt 3194:
  Zebra 2528 "Freeze before 66 after 150", copy 2795 moves on at 3261).

### JONES / OBYN levels (pending/hero_levels, 2026-11-29)
- Jones 17/17 on the first compare. Obyn 17/17: FIXED l11-l15, WallOfTrees.FilterCollision
  (VERIFIED-DECOMP @0x180cf7890): a MOAB-class bloon whose total leak damage takes the wall's
  rbeCollected past rbeCapacity (2500) is refused; Collide adds GetModifiedTotalLeakDamage
  (Proj::wall_cap, Projectile::wall_rbe; rt 401, a BFB walks through the wall).

### GERALDO / GWEN levels (pending/hero_levels, 2026-11-29)
- Geraldo 17/17 exact on the first compare. Gwen 14/14: FIXED l15, DamageOverTimeForTagModel (her
  Cocktail of Fire's GwendolinCocktailMoabDot, 5 a second on MOAB-class) is now exported as a dot
  with its tag (it was a plain mark: the BFB at rt 1207 had 64 health left in the clone, 4 in the game).

### EZILI levels (pending/hero_levels, 2026-11-29)
- l01-l09, l11-l18 exact. FIXED (HYPOTHESIS P-PIERCEALL): PierceSupport's mutator reaches every
  ProjectileModel of the tower, sub-projectiles too, as SubCommanderSupport's does: Sacrificial
  Totem's +1 on Ezili's Splat (recording ezili_l11_r60 rt 901: the Splat at 6, data 5).
  RRBTD6_NO_PIERCEALL turns it off; the full regression is unchanged.

### DANDMONKE levels (pending/hero_levels, 2026-11-29)
- FIXED l04: DestroyWhenCollidingWithModel (collisionCount 4) counts the bloons in the
  trap's hit list (ClearHitBloons empties it every 0.1 s), not hits; the raw pierce 9999999 stays
  (rt 145: Black 499 re-hit every 6 frames from 64; the trap goes when a 4th bloon joins three in
  one window). Proj::destroy_count, P-DESTROYCOUNT.
- FIXED l02: HYPOTHESIS P-ALTRESET, a single AlternateProjectile counts from 0 under a new model
  (rt 2748: level 3 reached mid-round, the first Distraction is the 4th throw after it; the clone
  counted from placement and threw it at 2688). WeaponState::alt_from. RRBTD6_NO_ALTRESET.
- FIXED l08 rt 2997: the Macaque's Stomp alternate emits with SingleEmissionAtTowerModel, at the
  tower itself at z 0, not the weapon's eject point; now exported as Emission::at_tower. All 17
  recorded levels exact.

### ADORA homing and leaks (2026-11-28)
- The process list runs in creation order, so a bloon made after an AdoraTrackTarget projectile
  moves (and leaks) after its Process: the projectile still turns for it, at the bloon's spot
  before the move, and its Target stays that bloon that frame (no new search). Game::leaked_now.
  map_luminouscove_adora_l10_r40 49 -> 13 position frames.
- (2026-11-29) HYPOTHESIS P-SEEKLEAKED: a new-target search (seek_pick, GetClosestTarget) also sees a
  bloon newer than the projectile that leaked this step (Game::leaked_snap, the bloon as it left;
  it is still on its segment when the older projectile processes), turning for it at its spot
  before the move. map_ancientportal_adora rt 2873 (bolt 5452 takes Yellow 5478 as it leaks off
  PathRight at 202.5) and map_luminouscove_adora rt 3587 (Pink 6713) now MATCH. RRBTD6_NO_SEEKLEAKED.

### OPEN one-frame differences (2026-11-28, small leads)
- monkeyace_040_ab_mk / monkeyace_050_ab_mk rt 401: the Ace's PM spot the frame after the ability
  (steps 0.93, 1.12, 0.75, 0.94: two steps' worth over 401 + 402, so only the logged spot at 401 is
  ahead; the non-knowledge ace_040 / 050 match). Look at what knowledge does at Ground Zero / Tsar.
- monkeysub_050_mk rt 2205: projectile 3328 (no target at 2204) snaps onto White 3358, a child made
  that frame, in the game; the clone's takes no target that frame.
- map_quad_dand_l10_r40 rt 2685 (2026-11-29): LightningProj 1757 (made 2683, PT Red 1503, 1 bounce
  left) hits 1503 at 2684 and sits at its spot at 2685; the clone's bolt (uid 67, DBGE "DBGAIM
  bounce rt 2684") bounces on to copy 1743 (clone 444) instead, so the Red and the bolt swap spots.
  The game's LG line has the family's shared list as 1740, 1755 (two layers); the clone's has only
  [202]: a sibling bolt of the family claimed another layer in the game (1740, likely one of 1503's
  copies 1736 / 1743 / 1750 made 2681) that the clone's family never claims. Next: list the family's
  bolts and splits at 2683-2684 in both.
- helipilot_040_ab_mk rt 3585 (3 bloon frames from 3588, 2026-11-29): Projectile 8624 (PO 3584, speed
  256.8, D (-0.798, -0.603), PT 7061) and a second one start 0.3 off ((5.30, 12.00) vs the clone's
  (5.01, 12.09)); no W line threw at 3584 (an ability / sub-tower shot). Heli 420's HM rotation
  turns -113.87 -> -111.09 over 3580-3584, then jumps to -127.06 at 3585, so the eject offset's
  rotation is the suspect. Next: which behaviour fires 8624, and its origin.
  (2026-11-29) It is weapon 0 (W 420 0 last 3585, rate 33; PO 3584): two shots, 8617 from (-7.96, 29.55) and 8624 from
  (5.30, 12.00), both D (-0.798, -0.603) at 7061, heli at (11.28, 34.28). The clone's 8617 matches; its 8624 is
  (5.01, 12.09): same 23.07 from the heli, 0.8 deg round (-105.8 vs -105.0). So the second emission's eject offset
  is turned by another rotation than the first's (the heli snapping toward its target between them? HM -111.09
  -> -127.06 that frame). Next: print the clone's rotation per emission of that throw.
- (2026-12-01) etienne_l03_mk MATCH, two causes. (1) Hero XP under knowledge: DistributeXpToHeroes (@0x180b45920)
  passes the share through Tower.TransformXp (@0x180c17c40) before Hero.AddXp: each TransformTowerXp behaviour
  (TowerXpModModel; heroes: MonkeyEducation 0.08 then SelfTaughtHeroes 0.1) does xp x m + xp (@0x180dbd130).
  HX 1248: 420 -> 498.96 (x 1.05 MonkeysTogetherStrong = 523.908), HX 3168 levels him 3 -> 4. Exported as the hero's
  `xp_transform` (build_game_data.py; mk/*.json and game_mk.json rebuilt). The level-up at 3168 is what strips
  Range:Etienne from the pet (P-SYNCFROM: sup_sig(3) == sup_sig(4)). (2) The harness re-ran sync_pets on the placed
  hero after place_at (meant for towers placed at a tier), which counted as a sync at level 3: with EmpoweredHeroes
  he is made at 3, so from 3 -> 3, the support stripped and darts 29 frames from rt 2 (game 32). Heroes now skip that
  call, and `# herolevel` at the level he already has does nothing (Hero.UpgradeToLevel @0x180d2eec0 returns
  before any upgrade when no level is gained).
- (old) etienne_l03_mk rt 3199 (first bloon diff 3270, 2026-11-29): drone 473's BaseProjectile 1949 (made 3169,
  speed 250, lifespan 0.48 s) expires after 29 frames in the game; the clone's lives 32 (0.5333 s),
  because the drone carries Etienne's own RangeSupport "Range:Etienne" (x1.1, range_life; inherited
  from the parent's supports in buff_for). The game's drone has it too (ATR 473 66 from rt 1) but
  loses it at the round start of 3168 (ATR 66 -> 60), not at the one of 1249; Etienne doesn't level
  (DBGXP: level 3 both times) and the drone stays ~22 from him (range 62). Find what removes the
  BiggerRadiusBuff from a drone at a round start (SyncMutators? the swarm drones of 401 gone by
  then?) and drop the inherited support then.
- churchill_l14_r60 / l15 rt 3287 (1 bloon frame each, 2026-11-29): the clone's lingering Explosion
  (uid 612) sits at (-87.58, 32.56), the game's 9958 at (-87.32, 34.11), 1.6 nearer the track, so it
  reaches Purple 9878 (at -111.57) a frame early. The spot comes from the shell, whose path already
  drifts from rt 1118 (projectile 2946 starts 0.2 off: the turret angle). Fix the turret angle first
  (see the Churchill turret notes); these follow.
- mk_up/bucc_paragon_mk (first bloon diff 109, 2026-11-29): the clone's Paragon makes a plane at 62 that
  the game's doesn't (the game's first comes at 183), and that plane pops a MOAB early. Cause: (1) weapons
  carry through the upgrade by (name, nth among the tower's weapons); the 5-0-0's Plane Spawner "Weapon" is
  its 2nd "Weapon" but the Paragon's 1st, so the Paragon's spawner starts fresh (NEVER) and fires at 61;
  the game keeps it with its Attack (W 232 0 last 59, rate 73, paused to 181, plane at 183). (2) The
  upgraded tower's OLD model still acts in the purchase frame before the switch: in bucc_paragon_r40 (no
  MK) the 5-0-0's spawner (rate 60, last 1) fires at 61 and that throw makes the Paragon's plane 807 at
  62, and the Paragon's spawner shows last 61. The clone switches before rt 61's weapons, which matched
  r40 only because a fresh spawner also fires at 61. TRIED: keying by (attack, name, nth in attack):
  bucc_paragon_mk 109 -> 186, but r40 breaks (no plane at 62). Fix both together: let the upgraded
  tower's old model act in the purchase frame, then rebuild its weapons keyed by attack. (Note: the
  game's W lines list a kept weapon first: slot numbers in the throw report differ from the clone's.)
  (later 2026-11-29) TRIED P-PARAGONLATE (old model acts in the purchase frame, its subs removed at that
  frame's start, weapons kept by attack): engineer / tack / wizard / kartsndarts paragons (exact) break
  and bucc r40 still lacks the plane, so the old model does NOT act. A rule fitting both bucc recordings:
  the kept Plane Spawner keeps its old READY time (last + the old rate): r40 1 + 60 = 61 = the purchase
  frame (not paused), so it fires and plane 807 comes at 62; MK 59 + 58 = 117, inside the pause, so it
  fires at 181 and the plane comes at 183. The W line still shows lastEmission 59 at 61 (MK), so the
  game's Weapon keeps a separate cooldown / next-fire time through Weapon.UpdatedModel. Next: decompile
  Weapon.UpdatedModel / Weapon.Process for the field it counts down; then keep weapons by attack and
  carry that.
  (2026-11-29) HYPOTHESIS P-PARAGONRATE, in: Weapon.UpdatedModel (@0x180c51b50) leaves rateFrames
  (+0xa0) alone, so on the Paragon purchase a weapon is kept with its Attack (attack + weapon name, nth
  within it) and a tower-making one (max_subs) holds its old rateFrames until it next fires (WeaponState
  ::hold_rate). bucc_paragon_r40 still matches, bucc_paragon_mk 1926 -> 1689 bloon frames (first 109 ->
  186); boomerang_paragon_mk shows a non-spawner weapon must NOT hold it. RRBTD6_NO_PARAGONRATE.
  Next (bucc_paragon_mk from rt 181): the Navarch's ten Grapple attacks (AttackModel_Grapple1_.. _10_, range
  9999999, Moabs only, rate 0.06 s) are exported as plain attacks: build_game_data only exports MOAB Takedown
  (TargetGrapplableModel + MoabTakedownModel -> `takedown`) inside ActivateAttackModel (the x-4-x / x-5-x
  ability), so the clone's grapples throw every 4 frames (11 throws of Grapple1 by 3600; the game's one at 181,
  MOAB 501 tagged GrappleTagMutator 30 frames at 180, destroyed at 185). Port: export the takedown fields on a
  tier's own attacks too and run Game::takedown for them (hooks, the tag, its hold), then re-check
  bucc_paragon_r40 / _mk and map_*_bucc_paragon recordings.
  (Raw model: AttackModel_Grapple1_ (object 210181) has its TargetGrapplableModel as the attack's targetProvider,
  hooks 1, zomgHooksRequired 2, badHooksRequired 9999999; the export's ability path looks in behaviors.)
  (2026-11-30, decompiled with Ghidra 12.2) MultiHookManager (the Navarch's tower behaviour; fields hooks +0x70,
  availableHooks +0x80, model +0x68, hookReelSpeedFrames +0x78, hookDestroyBloonRadius +0x7c):
  - CanFireAtBloon(bloon, model) @0x180d49b20: n = TargetGrapplable.GetHooksRequired; counts hooks whose
    availableAt (+200) <= Simulation time (+0x38 -> +0x10); fires only when count >= n.
  - SetHooksNoLongerAvailable(bloon, model, ..) @0x180d4a020: for the first n available hooks: availableAt = now +
    model+0x34 + (int)((Distance(from, bloon.Position.xy) - hookDestroyBloonRadius) / hookReelSpeedFrames); every
    other one (index >= n) gets now + model+0x2c (a shared short reload).
  - GetTimeUntilBloonDestroy @0x180d49dd0: (int)((Distance - hookDestroyBloonRadius) / hookReelSpeedFrames).
  - UpdateHooks @0x180d4a610: builds the hook list once from the tower's display (its hook nodes).
  Port plan: tier.multi_hook {count, reel_frames, destroy_radius, reload (+0x2c), extra (+0x34)} from the
  MultiHookManagerModel; per-tower Vec<i64> availableAt; a Grapple attack (export `grapple` = the takedown fields
  from its TargetGrapplableModel + projectile MoabTakedownModel) fires only if CanFireAtBloon, then books the hooks
  and throws a Hook (Game::takedown's hook) instead of a projectile; its target filter skips grappled bloons
  (GrappleTagMutator, 30 frames). Check against bucc_paragon_mk (one hook at 181, MOAB 501 gone at 185, cash 381).
  Model values: MultiHookManagerModel minTimeBetweenHooks 1.0 s, reloadTime 10.0 s (so +0x2c / +0x34 are likely
  their frame counts, 60 / 600). SetHooksNoLongerAvailable's two branches: n == the number of available hooks ->
  EVERY hook in `hooks` gets now + 600 + reel; else the available hooks from index n on get now + 60 and the first n
  aren't touched there, so something else (the hook projectile in flight?) must hold them. Find that before
  porting (decompile the Grapple weapon's projectile behaviours / GrappleEmission.Emit's hook bookkeeping), or the
  port won't give the recording's single hook in 3600 frames. ANSWERED: GrappleEmission.Emit @0x180c41090 calls
  SetHooksNoLongerAvailable(manager, bloon, model, eject) when it fires; with a manager and a live bloon (+0x21 == 0)
  the hooks needed are 1. So with several free hooks the used one stays free and the rest wait 60 frames; when the
  last free one goes, every hook waits 600 + reel. TargetGrapplable.FilterBloon @0x180de4010 counts free hooks
  (availableAt <= now) >= needed, as CanFireAtBloon. In bucc_paragon_mk only MOAB 501 is hookable and the hook
  destroys it at 185, so the port's essentials are the hook (Game::takedown's Hook from the weapon's eject) and the
  grappled filter; the booking only matters with several MOAB-class bloons out. Clone anchor: after the weapon's emit chain in
  towers_phase (before "Once per SpawnDart"), swap the new projectiles for a Hook (Game::takedown's), and a grapple
  check in visible_spot (it already finds the tower by pos).
- combo3_engineer_sniper_mk rt 1760, combo4_beast_mermonkey_mk rt 1404: one projectile frame each.
- OPEN mk_up/sniper_paragon_mk rt 593 (2026-11-29): the Paragon's weapon 0 fired at 181 (rate 7.275, leakDanger 1)
  waits 412 frames in the game, 413 in the clone: its danger at 181 is 0.05805 (r 6.8759 s); 412 needs >= 0.05947.
  That frame the leading MOAB 553 (235.47 at 180) pops into Ceramics (553 at 235.995, 742 at 229.32); even the
  Ceramic's next-frame 237.3 gives only ~0.0585.
  SOLVED (HYPOTHESIS P-DANGERLIVE): Tutorial's spawn 183.6 / leak 1077.22; GetRate works PercThroughMap out live, and
  the Paragon, newer than the bloons in the process list, sees this frame's moves: the Ceramic at 235.995 gives
  0.05889, 6.8704 s, 412 frames. The clone now calls compute_danger at the rate calc. First bloon diff 593 -> 1473
  (2988 -> 1981 frames), nothing else changes. RRBTD6_NO_DANGERLIVE. Next there: rt 1471, the shot that makes six
  Shrapnel leaves Black 1748 (509.2) whole in the game; the clone pops it.
  Detail: bullet 2201 (not instant, speed 48.27) bounces at 1470 to Black 1578 (rotation -90) and pops it at 1471;
  its six Shrapnel fan -112.5..-67.5 as the clone's (heading 180, grots the same) and move 6 a frame from 1472->1473
  (P lines). Black 1748 is 5.86 from the hit (radius 8 + 0.2), yet no hit in the game: the game's Shrapnel are
  already out when it collides. The clone's have vel 0 at their first collision (rt 1472, their adora step skips
  born-this-frame projectiles) and hit it at the origin. Tried (reverted): letting collision-pass births (phase 0)
  step that frame: both sniper_paragon_mk (first 614) and sniper_paragon_r40 (662) much worse. Next: whether
  the Shrapnel's first collision is skipped (Projectile created during the CollisionChecker not checked until
  after its first move) rather than moved.
  SOLVED (HYPOTHESIS P-PASSBORNSKIP): a TrackTargetAfterDelay projectile made in the last frame's collision pass
  (born == (now - 1) x 4, vel still 0) skips this pass's collisions but ages (frames_left / age). sniper_paragon_mk
  MATCH (mk_up 94 -> 95), nothing else changes (paragon_probe 8/10 as before: its r40 / _pool 60 position frames
  are older). RRBTD6_NO_PASSBORNSKIP.
- paragon_probe/sniper_paragon_r40 and _pool rt 2952 (60 position frames, older): projectile 5517 (pierce 10, z 20, D
  (-0.888, -0.460), PT -1) sits 60 frames at (-145.79, -75.58), where Shrapnel 5138 was destroyed (X destroy, no
  hit, not an expire) at 2951; these probes have no PO lines, so its maker is unknown. The clone has nothing there.
- (2026-11-29) HYPOTHESIS P-CELLCIRCLE: CreateProjectileOnInterval's carried bloons (BloonGrid query) come only from
  cells whose centre is within range + half a cell diagonal (7.07) of the point: mk_up/druid_400_mk rt 2673, carried
  Black 2969 in cell (7, 14), centre 51.96 from the Ball Lightning, isn't zapped at range 43 (its cell's nearest
  corner 44.97); druid_502_strong rt 1903, cell (6, 14) at 49.3 (nearest corner 43.11) is taken. druid_400_mk
  831 -> 320 bloon frames (first 2674 -> 3040), nothing else changes. RRBTD6_NO_CELLCIRCLE. (A plain cell-square
  vs circle test breaks druid_502_strong; the real rule may be another, both fit this.)
  (2026-12-01) druid_400_mk now to rt 3571 (bloon frames 320 -> 27). Fixed:
  - rt 3040: a lightning split (CreateSplit) was stamped `born` = frame x 4 (phase 0), so Yellows a
    lightning pop made earlier in the same pass (phase 2, lower cseq) counted as newer and the hit
    rolled them back to their frame-start spot. Splits now take the current phase, so cseq orders
    them (game ids: Yellows 4256 / 4264 < split 4272). RRBTD6_NO_SPLITPHASE.
  - rt 3312 HYPOTHESIS P-LTWINDPREV: a bounce's carried (wind) candidates are tested at their spot at
    the bolt's turn, the frame-start one when their MoveWithWind is newer than the bolt (as
    `carried_key` already sorted them): split 5099 leaves Yellows 4643 / 4635 51.18 / 51.19 away
    (range 43 + radius 8), split 5221 takes them. RRBTD6_NO_LTWINDPREV.
  - rt 3408 P-CELLCIRCLE's limit is now range + the bloon's radius (8), not + half a cell's diagonal
    (7.07): Blue 5584's cell centre 50.1 from Ball 4880 is taken in the game (2673's 51.96 is
    still left, druid_502_strong's 49.3 taken). RRBTD6_CELLHALFDIAG restores the old limit.
  - OPEN rt 3571: split 6234 (clone uid 371, from -120.63) bounces to carried Blue 1075 (game, at
    -86.89 after the move), the clone to 1077 (-93.56): both in grid cell (11, 14) with 1080 in
    (10, 14); same-cell order (slot / P-OFFCELL) or the hit-by list differs. DBGE=1 prints the
    candidates ("DBGAIM bounce").
- DONE (2026-12-01, P-DOTSAMEMODEL, RRBTD6_NO_DOTSAMEMODEL) combo4_dartling_sky_mk (ZOMG 5238 vs 5239 at rt 244): a
  DamageOverTime put on again by the same model (same damage, interval and lifespan) refreshes the mutator it has
  (M lines "LaserShock1 ... before 48 after 60"), which keeps its own damage and tag modifiers: the Laser Shock from
  rt 130 carries the acid dip's +1 vs MOABs and ticks 3 after the dip ran out. Another model with the id (Blazing
  Sun's 363 / 723-frame burns, desperado_502_village_r102) still goes in as its own copy. combo4_dartling_sky_mk and
  glue_205_village_r102 MATCH; full Mac regression 2345 -> 2347.
- (was) OPEN mk_combo/combo4_dartling_sky_mk (first bloon diff 942, 2026-11-29): DDTs 4180 / 4830 have 6 more health in the
  clone at 940 (139 vs 133, 29 vs 23): one Dartling bullet hit (damage 6) missing. First position diff 533: bullet
  3682 (clone uid 270, made 512 at (-123.87, -24.84), Dartling 2-0-4 Projectile, lifespan 99999, no edge expire)
  flies on to (-244.6, 129.7) at 534 in the game; the clone's is destroyed at rt 517 by blocker_hit from its frame
  start (-141.12, -2.76 game). No Tutorial tree circle is within its radius of that point (nearest: Entrance
  (-155.1, -7.26) r 3.98 at 14.7), so it is the `k == 0` rule (any blocker listed in the projectile's own cell).
  The game's bullets heading straight left do end at x -150..-160 and the up-left ones at ~(-240, 130) (hits or
  none). (Wrong guess: it isn't a blocker.)
  FIXED (0.709) with two: HYPOTHESIS P-BREWLASTSHOT, the shots that spend a brew's last charge are still made from its
  mutated model (the 0-0-4's pellets released at 512, the brew's 40th shot, keep the runtime TravelStraitSlowdown
  copy: maxDistance 200 under the village, not 182; the clone dropped the brew before building them). And the 6
  missing health was HYPOTHESIS P-ACIDDOT: the Acidic Mixture dip's lead-popping reaches the shot's DamageOverTime
  (LaserShock1, immune 1) too, so its 2 + 1 ticks land on the DDTs (rt 834). mk_combo 14 -> 15, no losses.
  RRBTD6_NO_BREWLASTSHOT / RRBTD6_NO_ACIDDOT.
- combo_open/combo4_dartling_sky (no MK; 4 position frames, 2026-11-29): at rt 919 Chilled.EmitIceShrapnel gives two
  IceShards (5864 / 5873 from (-69.04, -22.9), rotation -90) in the game; the clone makes a third, at (-72.17, -16.09)
  by 921 (heading ~114 deg): one more bloon within shrapnelRange of the projectile in the clone (or the hit one not
  left out). Check the range test (<= vs <, centre vs radius) against the shard targets.
### LONG RECORDINGS (2026-11-29, pending/long, tools/mod/scenarios/long_*.json)
- Full games for late-round drift: Tutorial Hard, seeded, abilities auto, 19 towers (Dart Paragon, Adora l20, Village
  2-2-0, Alchemist 4-0-1, 15 mixed tier 4/5). long_mixed_r1 rounds 1-80 (127000 frames, 2.84 GB); long_mixed_r1_mk the
  same with all knowledge; long_freeplay_r75 from 75 through the round-80 victory into freeplay (SimRecorder
  `freeplay`: StartFreePlay at the blocked victory). The harness streams the file (BufReader): 127000 frames compare
  in 22.6 s / 752 MB on the Mac. Not in the regular regression yet (size); copy with scp to the Mac's pending/long.
  Freeplay is NOT recorded yet: SimRecorder's `freeplay` (StartFreePlay at the blocked victory, then StartRound)
  still leaves the game waiting on its freeplay/rewards screen (the user clicked it once: that run was thrown
  away). Next: press the VictoryScreen's FreeplayClick (or what it calls) from the mod. Meanwhile late rounds come
  from long_imp_r81 (Impoppable 81 -> ~99, no end screen).
- OPEN long_mixed_r1: the synced RNG IS in step (RRBTD6_RNG_LOG: the clone's 201 setup draws at rt 0 are before the
  recording's first R line; from there all 3799 draws, d and r alike, match through ~rt 1692). The first difference
  is Engineer 2-0-4's sentry-deploy throw at rt 1: projectile 1118 leaves from offset (-11.04, -1.29) of the Engineer
  (-62.8, 4.47) in the game, (-11.77, -2.62) in the clone (~6 deg and 0.9 longer), so its random target point (and
  the sentry it makes) differs. Lead: the point's radius from the Engineer's range, buffed by Village 2-2-0 placed
  before it: is the buff on at rt 1 in the clone? The first bloon diff (rt 1055, Red 7259 at x -158) follows: the
  clone's sentry shot (uid 544, at (-168.84, 29.02)) pops it; the game's sentry sits at (-116.37, -49.15) and its
  8-way shots fly off far away.
  (2026-11-30) The 201 RES draws (synced, before the .rec opens: 200 `m 102 k` from 0x180f32c85, one `r 5 6`) match
  the clone's 201 rt-0 draws one for one, so the whole stream is in step. The game's first sentry (tower 1237, W
  from rt 11) stands at (-82.41, 0.58), 19.99 from the Engineer at -168.8 deg; no pair of synced doubles (setup or
  rt 0-11) gives it as min + (max - min) x d1, d2 x 360 (8 / 40, either sign, lin or sqrt). So the spawner's point
  isn't RandomPositionBasic on two fresh draws here: look at the Engineer 2-0-4 spawner model (its
  RandomPosition / track-point mode) and compare with what the clone throws at rt 1.
  (2026-11-30) It is RandomPosition (decomp RandomPosition/: CalculatePossibleOffsets, UpdateValidPositions,
  CheckPositions, GetTargets), not Basic: a precomputed offset grid, filtered by what is placeable, taken from the
  32-shuffle (`r 0..k 32` at rt 1, random_pos_init / random_pos_target). So on this crowded board the valid set
  differs (another tower's footprint, the Paragon's, the forced Adora's no-area, the track): print the clone's
  valid offsets and the pick at rt 1 against the game's (-82.41, 0.58). long_imp_r81 (Impoppable 81-98, 736 MB)
  starts with the same rt-1 difference (first bloon diff 547).
  SOLVED (2026-11-30, 0.711 P-CRITATMAKE): the valid set was right (13 unblocked near spots, the same as the game's:
  its sentries from rt 1 to 3901 visit all 13 once, in order, and the order is the clone's shuffle). The shuffle was
  one draw off. The game's first setup draw, `RES r 5 6 5`, is CritMultiplier.Initialise (@0x180c71590, a crit
  weapon on a tower made before the Engineer) and comes BEFORE the 200 `m 102` draws. The clone rolled crits when it
  first built weapons (rt-1 towers phase), so its shuffle took that draw. Now crit_preroll rolls each tower's crit
  weapons (then its ability weapons') when the tower is made, before its RandomPosition shuffle. Also
  P-RANDPOSCANPLACE: CheckPositions' "blocked" uses can_place's tower rule (overlaps_towers: sub-towers,
  rectangles, doesntBlockTowerPlacement); no change in these recordings. Now: long_mixed_r1 positions first differ at
  rt 61 (the Paragon purchase at frame 60), long_imp_r81 at rt 158, long_mixed_r1_mk still at rt 1 (Dartling-area
  projectiles near (-25, 7), an MK path). Full Mac regression unchanged.
  OPEN long_mixed_r1 rt 61 (2026-11-30): the Paragon purchase (after frame 60) makes projectile 1651 (z 250, at the
  5-0-0's spot), which pops Red 1513 at once (HP/H lines in the rt-60 block, health 0, pierce 11 -> 10). Yet in frame
  61 Adora's older bolts (1153, 1161, 1193, all aimed at 1513) still turn and decelerate toward it (P/D: 4.67 ->
  4.33, then 4.67 at 62 with PT -1); PT says 1513 0 at the end of 61. So a bloon popped between frames still counts
  as a valid Target in the next frame's Process for shots older than it (destroyed on its own Process?). The clone
  makes the Paragon's twin (uid 54) in frame 61, pops 1513 in that frame's collide pass, then adora_step sees no
  target and accelerates. Probe idea: a TV line (Target.get_IsValid per tracking shot) or the bloon's IsDestroyed
  frame for 1513.
  OPEN long_imp_r81 rt 158: Adora bolt 2480 (Long Arm, adora_mult 2: accel 0.667/frame) decelerates 6 -> 5.33 ->
  4.67, then HOLDS 4.67 for the 158 move, then 5.33. The clone goes 4.67 -> 4.0 (angle 10.02, between accel_in 5
  and decel_gt 30: flag stays false). Process (@0x180c84eb0) always calls UpdateVelocity (+-accel, clamp min 2.33),
  so the hold is unexplained; frame 157 has a repeat CollideBloon of 2480 on BFB 2577 (H 619 -> 619, pierce stays 21)
  right after its real hit at 156. Check whether a no-damage repeat collision changes the frame's Process (e.g. the
  TravelStrait move uses the speed from before UpdateVelocity on a collision frame).
  FIXED long_mixed_r1_mk rt 1 (0.712 P-RECPOINTER): its first frame has the InputManager cursor active at (58.02,
  96.65) (IN line; inactive after). The Dartling 2-0-4 (Normal = TargetPointer, BADS guns turning on their own) turns
  for it at rt 1, then holds: RotateToPointer.Process (@0x180dd6270) returns while the cursor is inactive / ignored
  (unless positionOverride). The harness now sets `pointer` from an active on-map cursor (None when inactive), and
  per-gun turners with no pointer / point hold. Now rt 61, as long_mixed_r1.
- (2026-11-30) hero_maps_bm re-recordings (same seeds), first differences on the reproducible ones (HEAD 522fcb96):
  chutes_corvus 2502 / coveredgarden_corvus 3472 (the Spirit's 1-decimal spot 0.1 off at the map edge: the known
  Spirit edge-target lead), erosion_etienne 754, endoftheroad_etienne 688 (drone HM spots), firingrange_etienne 930:
  drone 7 (HM 668) matches to 929 and its velocity is (23.236, -35.809) vs the game's (23.288, -35.781) at 930. Its
  pursuit point (DBGHELI HELIF) jumps (-71.98, 34) -> (-80.68, 34) at 929 and moves to (-80.58, 34) at 930 (the target
  bloon 0.1 a frame along y = 34); the game's point at 930 is a little further on. Try the bloon's frame-end spot vs
  prev for the drone's pursuit point, or a different target that frame. sanctuary_rosalia re-record: rt 602 (her
  map-edge destination, above), and a state diff at rt 474 (pierce 9999999 vs the clone's 9999998 at (-11.71, 11.71),
  from the new pickup-pierce rule).
- MK near-misses (2026-11-29, position frames only): monkeyace_040 / 050_ab_mk rt 401: plane 420's PM spot steps
  1.122 then 0.752 (normally 0.94) while its path t advances evenly, so only rt 401's position is off (+0.19 along);
  the clone steps evenly. combo4_beast_mermonkey_mk rt 1404: TridentAOE 1887 (PO 1403, PT Bfb 1109) sits at 1109's
  spot after 1109 is moved back 232.8 -> 157.5 at 1403 (-105.35, -22.69); the clone's is at (-63.07, -6.71) (its
  trident 1879 hits 890 / 1109 / 1738 as the game's). combo3_engineer_sniper_mk rt 1760, combo3_druid_spike_mk rt
  1590: LightningProj 3494's split onto DdtFortifiedCamo 3105 (at (-49.75, -67.90)) carries the front circle (0, 10.4)
  turned to (-10.40, 0) in the game, the clone the rear (0, -9.6) at (-9.60, 0): the family's shared rotation `mrot`
  (kind_rot, the model's last SetRotation) is 180 off at the bolt's turn, i.e. another DDT of the family set it last.
  combo3_engineer_sniper_mk rt 1760 (1 position frame): sentry 9774 at (-101.21, -7.63) (W rot 21.78, last 1760, rate
  57) throws two shots at 9702 (D (0.730, 0.683), rot 46.91, z 7.78) from (-96.46, -9.73) / (-98.51, -7.54): offsets
  (4.75, -2.10) / (2.70, 0.09) in the game, (4.20, -1.23) / (1.76, 0.52) in the clone, so their lengths differ too
  (5.19 / 2.70 vs 4.38 / 1.84), not only the turn: check the MK sentry's eject points. combo3_mortar_heli_mk: 1e-5
  float only.
- churchill_l10_mk rt 1307 (2026-12-01: bloons now exact, 9 position frames left): the shell is 0.5 deg
  off because the base is one step ahead since rt 797. Game W: the base steps at 797 (-81.67) and is
  paused from 798; the clone steps once more (-81.17). Both sides have the same bloons: Blue 2367
  popped at 796, 2395 at 797's collisions. ChurchillBaseRotation.Process (decomp) steps, then pauses
  when BloonManager.GetGlobalBest(tower position, 99999, ...) is null (current build: range literal
  99999.0 at 0x1843e910c, capped to 2000.0 (0x1843e8dbc) inside GetGlobalBest @0x181303a70, so
  distance is no factor). GetGlobalBest (decomp @0x180fca710) only looks at PathManager.targets' ONE
  bloon of the type and fails if that one is destroyed (+0x21). So at game 797 the filed best was
  presumably still 2367, destroyed at 796. Tried (reverted): "the First after this frame's moves,
  still alive" for Churchill's turn: churchill_l10_mk 9 -> 18 position frames and churchill_l03_mk
  breaks (non-mk sets still match). Next: find when PathManager files `targets` (PathManager.Process
  / FindGlobalBest) and which type key the base's call passes (static at +0x18..0x28), and whether
  a popped First's object (the first child keeps it) still counts.
- map_alpinerun_adora rt 623: shot 1311 (made 622) hits 926 / 991 / 88 / 744 / 983 / 975 and keeps
  pierce; Black 753, 0.9 from Green 926, is never hit in the game (a candidate-list question: the
  shot sweeps from Adora at (-18, 36) to (-34.4, 8.4) by 623).

### ETIENNE DRONE TARGETING (2026-12-01): 38/38 Etienne recordings exact (was 22/38)
- PursuitSettingCustom.GetTargets (VERIFIED-DECOMP @0x180dd0b40): Close -> BloonManager.GetTargets from the parent;
  Strong -> BloonManager.GetTargets with TargetType.first (static +0x18) then Enumerable.OrderByDescending by
  TargetSupplier.OrderByStrong (danger; usage slots 0x184fb1650 = method def 14215, 0x184fc1a30 =
  OrderByDescending<Target, float>, resolved with tools/il2cpp/type_usage.py), a stable sort; everything else
  GetTargets of its own type. GetTargets' brackets: PathManager.GetPathSegmentsInRange (paths in order, segments
  ascending) List.Sort by CompareBracketFirst / Last (distanceUntilLeak), each segment's bloons in list order.
- HYPOTHESIS P-DRONEFIRSTBRACKET (RRBTD6_NO_DRONEFIRSTBRACKET): a First drone uses that (leader, then brackets read
  at the frame's start, prev_dist) instead of plain furthest-along: map_cracked_etienne rt 2215, pet 215 takes Blue
  7842 (listed first on segment 109) over Blue 7850 1.15 ahead. map_cracked / map_resort MATCH.
- HYPOTHESIS P-DRONESTRONGFIRST (RRBTD6_NO_DRONESTRONGFIRST): Strong = the most dangerous bloon first in that First
  order (Game::drone_first_order); etienne_l11 rt 2264 (Pink 9992 over Pink 10002 0.94 ahead on segment 25), l15 MATCH.
- HYPOTHESIS P-LASTSEGNOW (RRBTD6_NO_LASTSEGNOW): Last reads the segments at the frame's start too (not seg_dist):
  map_fourcircles_etienne rt 950, pet 379 keeps Blue 15 (listed first) as Blue 33 reaches its segment 88. l19,
  fourcircles, endoftheroad, firingrange MATCH (the HANDOFF's "process order" / idle-RNG leads were this).
- HYPOTHESIS P-DRONESUPPLIERORDER (RRBTD6_NO_DRONESUPPLIERORDER): a First / Last / Strong drone's attack takes the first
  bloon of that supplier list its own checks pass (Game::drone_supplier_order); P-DRONEBRACKETSORT
  (RRBTD6_NO_DRONEBRACKETSORT): the brackets in dotnet_sort (IntroSort) order (Game::drone_bracket_rank). erosion 9
  bloon frames -> 0.
- FIXED map_encrypted_etienne (both sets): BloonManager.GetTargets calls PathManager.GetPathSegmentsInRange with its
  sixth argument true (VERIFIED-DISASM @0x180fcaee7, byte [rsp+28h] = 1), and Path.IsSegmentInRange (VERIFIED-DECOMP
  @0x180f6fa50) then skips a segment whose bloon list is empty: the IntroSort runs over the segments holding bloons
  only (Game::drone_bracket_rank). With that, rt 2442's tie between equal-length paths comes out path 1 first.
  36/38 Etienne recordings exact.
- Confirmed from the decomp (labels changed): P-DRONESTRONGFIRST (GetTargets as First + OrderByDescending(danger)),
  P-DRONESUPPLIERORDER (Attack.FindTarget @0x180dcb970 asks activeTargetSupplier; TargetSupplier.GetTarget
  @0x180df0d30 is the first of GetTargets), P-DRONEBRACKETSORT. Still HYPOTHESIS: only the segment timing in
  P-DRONEFIRSTBRACKET / P-LASTSEGNOW (bloons filed by their frame-start distance, as every Attack's targeting).
- FIXED map_erosion_etienne (both sets) rt 761: UCAV missile 1992's Black 2120 leaks at 760; the missile is older, so
  its TrackTarget runs before 2120's Bloon.Process moves (and leaks) it and still turns for it at its spot before the
  move (D (0.0997, 0.995)); the clone had already removed it. TrackTarget now uses `leaked_now` as AdoraTrackTarget
  does (between looks; RRBTD6_NO_SEEKLEAKEDPOS). All 38 Etienne recordings exact.
  (TRIED, reverted: any bloon removed this step as a Target: broke 20+ recordings; it is the leak, not pops.)

### OPEN etienne_l20_r80 (pending/hero_new, 2026-11-29): first diff rt 1308 (planes), bloons 1481
- (2026-11-30) SOLVED 1308 / 1315 (0.751): the game's 540 heads for Bfb 8687 for exactly rt 1308-1310, the frames
  8696 (prev_dist 231.04 from 1307) and 8687 (237.85-237.98) are both on segment 33 by the frame-start distance; 8687 is
  listed first, so Close (no GetGlobalBest leader; BloonManager.GetTargets @0x180fcacc0 brackets sorted by
  CompareBracketClose @0x180fc9650, PathSegment.point (+0x2c) to compareClosePosition = the parent) takes it until 8687
  moves to 34. HYPOTHESIS P-CLOSESEGNOW: a drone's Close reads the frame-start segments (prev_dist), not seg_dist
  (RRBTD6_NO_CLOSESEGNOW; First / Last keep seg_dist, no recording tells them apart since their leader decides).
  rt 1315: the drone's attack (its supplier is the PursuitSettingCustom) fires at 8696, nearest Etienne, not 599
  nearest the drone: HYPOTHESIS P-DRONECLOSEPARENT, the attack's Close brackets ranked from the parent at range 99999
  (RRBTD6_NO_DRONECLOSEPARENT). bloon frames 2118 -> 1618, positions 2293 -> 2000; mk_hero 49 -> 50.
  NEXT rt 1600: UCAV 2647 is replaced by 15567 in one frame (Deactivate + Activate again, as 573 -> 2647 at rt 400);
  the game's new weapon (W lastEmission MinValue at 1600) fires at 1601, the clone's at 1600 (10 UCAVMissiles at
  (-72.41, 127.65) a frame early). Check the clone's order there: UCAV.Deactivate runs in the destroy pass and the
  re-Activate's `uav` search skips spec.ucav towers.
  (2026-12-01) SOLVED, etienne_l20_r80 MATCH: no re-Activate at 1600; 15567 is level 20's permanent UCAV made again by
  UCAV.Deactivate (W lastEmission MinValue, PM = 2647's of 1599, listed after the swarm drones). UCAV.Process
  (VERIFIED-DECOMP @0x180e7c9a0) deactivates in Etienne's turn, so the tower it makes gets no turn that frame
  (no move, no fire); the clone's expire_subs made it before the tower pass, so it fired at 1600. HYPOTHESIS
  P-UCAVBACKTURN (Game::ucav_back, RRBTD6_NO_UCAVBACKTURN): that tower skips its turn in the frame it is made.
  Etienne's three base recordings (l03 / l10 / l20) all MATCH: moved from pending/hero_new to pending/etienne
  (`sh tools/rec/compare.sh etienne`; website/count_progress.py counts the folder).
- Swarm drone 540 (Close, group offset (12.99, -7.5)) reverses at 1308 in the game (HM x velocity
  -7.05 -> +2.80 -> +12.78), its twin 512 (Last, same offset y +7.5) keeps easing as in the clone.
  The clone's Close and Last drones both pursue BFB 8696 (clone 18, 230.9 along; DBGHELI p
  (-42.82, 18.9), dest (-29.83, -26.40)). Only four BFBs are out (599 / 8678 / 8687 / 8696, x -82 to
  -103) and none is made or popped then; AT 540 is 599 throughout. Measured from Etienne
  (-112.8, 30.9) 8696 is the nearest (54.7 vs 61.7); from the drone 599 is (53.7 vs 74). So the
  game's Close pursuit switched at 1308 (to 599?) while the clone's stays. Next: PursuitSetting
  Custom.GetTarget for Close (from which point, how often it re-picks) and back-solve the 1308
  destination from the HM velocities.
- (2026-11-30, HEAD f0db5db3, DBGHELI) The clone's pets at 1308: 1 First / 2 Strong / 6, 7 Strong / 8 First on 599
  (clone 9), 3 Last / 9 Last / 4 Close on 8696 (clone 18; seg_dist 230.91 -> seg 32, prev_dist 231.04 -> seg 33:
  1308 is the first frame its two segment lists differ). From Etienne (clone (-112.8, 30.9)) 8696 is 13.1 away, 8687
  18.8, 599 31.6, so a plain Close from the parent can't leave 8696. The game's 540 jumps +9.84 in x velocity in one
  frame (others ease by about 1.6), so its destination moved well to the right: 599's (dest x about -9.3) or 8687's
  (about -22.9); both lie right of the drone at -28.9. Since the switch comes exactly when 8696's lagging segment
  differs from its current one, test: Close's GetTargets misses a bloon whose seg_dist and prev_dist segments differ
  that frame (moving between the bracket lists), so 8687 is the nearest; Last keeps it (the 2026-11-25 entry).
  TRIED (Mac-only, not committed): skipping such a bloon in a drone's Close (full_filter): first diff 1308 -> 130
  (another pet, plane at -142.2), so not as a blanket rule.
  Decomp (PursuitSettingCustom.GetTargets @0x180dd0b40): currentTargetType Strong (TargetType +0x78) ->
  BloonManager.GetTargets then a List.Sort with a comparer; Close (+0x48) with the model's +0x40 (useParentForClose)
  -> BloonManager.GetTargets from parentTower's position; else from the drone. Targetting.GetTargets puts
  GetGlobalBest first, but Path.FindBestBloon keeps only bestFirst / bestLast / bestStrong (All / NonMoab), so Close
  has no leader. Still unexplained; next: BloonManager.GetTargets' Close bracket walk (which segments it lists from
  the point and in what order) against the clone's typed_target_from_ex.

### OPEN corvus_l01_r20 / l02 (2026-11-29): the Spirit across Corvus's level-up
- Corvus reaches level 2 at the round start of 1203 (DBGXP). The game removes Spirit projectile 472
  (XO 1203, at (-17.9, 55.8)) and makes 664 (PO 1203), which carries on the chase from there:
  (-17.981, 56.522) at 1204, (-17.9, 56.8), (-17.7, 57.1). The clone's sync_pets remakes the Spirit
  with a fresh SpiritState (Initialise: state 3, dir (0, 1)) and it idles off to (-124.7, -32.8).
  TRIED: keeping the old air.sp and spot on the remade pet (as drones keep air): corvus_l01 position
  frames 2397 -> 2320, bloons unchanged (first 1263 -> 1282), nothing else changes; the clone's kept
  Spirit still steps once more in the doubled round-start frame ((-18.0, 56.1) at 1203). Next: what
  the game's SpiritTowerMovement keeps on UpdatedModel (state, target, direction, speed) and when
  the new projectile moves first; then keep that state (reverted for now).
- (2026-11-29) HYPOTHESIS P-SPIRITKEEP, done in sync_pets: the remade Spirit keeps air.sp and its spot,
  and the old body (speed 0, lifespan 9999999, emitted by the Spirit) goes so the new tier's attack
  makes one with the new model (level 2: radius 8, pierce 6; the game's 664 hits Yellow 678 at 1281).
  The path then matches the game's to the 0.1 (1204 (-17.981, 56.522), 1205 (-17.907, 56.843)).
  corvus_l01 2310 -> 2167 bloon frames (first 1263 -> 1324); the body still differs at 1203 (the
  game lists the old one that frame). RRBTD6_NO_SPIRITKEEP / RRBTD6_NO_SPIRITBODY2.
  (2026-11-29) The first bloon diff (1324) is the new body's RefreshPierce (60 frames): the game's 664 refreshes at
  1324 / 1384 / 1444 (H lines: 678 hit again with pierce 5 at 1324), the clone's at its rt 1324, one frame earlier
  than its other hits' offset (game 1281 / 1284 / 1317 = clone 1282 / 1285 / 1318). So the new body's lastRefresh
  (creation sim time) is one frame early in the clone: the level-up is at a round start (round time held, sim
  time on), so look at which of the two frames the new body is made in. Tried (reverted): old body kept one more
  frame and the body weapon ready a round-clock frame later: no change to the hits.
- (2026-12-01) HYPOTHESIS P-SPIRITBODYLATE: the old body stays listed for two more steps after the level-up and
  goes as the second one starts (corvus_l02 rt 2812: body 484 listed at that frame's end, "X destroy" in 2813). corvus_l01 /
  l02 now have 0 bloon frames (1 position frame each); corvus_l01 still has a state diff (cash 186 vs 184 at rt 1203).
  Full Mac regression 2336 -> 2337 matching, nothing lost. RRBTD6_NO_SPIRITBODYLATE.
- (2026-12-01) DONE the cash diff: HYPOTHESIS P-PETCASHKEEP, sync_pets' remade pet keeps the old one's staged_cash
  (the game's pet is the same Tower; the old body's last two Reds at rt 1203 staged +2 on it). corvus_l01 state
  frames 2398 -> 0; left: one position frame at 1203 (the kept Spirit steps once more in the doubled round-start
  frame). RRBTD6_NO_PETCASHKEEP.
- (2026-12-01) DONE: HYPOTHESIS P-SPIRITBODYEND, the old body's removal at the end of the step after the level-up's
  (after that frame's collisions), not the start of the one after: the doubled round-start frame's second half lists no
  body in the game (l01 rt 1203, l02 rt 2792). corvus_l01_r20 and corvus_l02_r20 MATCH; full Mac regression 2340 -> 2342.
  RRBTD6_NO_SPIRITBODYEND.

### OPEN corvus_l02_r20 (2026-11-29): first diff rt 2224 (Spirit 484), bloons 2232
- (2026-11-30, after P-SPIRITLEAD: bloons 1240 -> 686, first position diff now rt 2792) Round 2792 ends that frame
  ("X 2792 460") and the round change doubles the frame: the clone's Spirit steps twice at rt 2792 (DBGSPIRIT
  now 2793 / 2794: (-21.863, 98.423) then (-22.108, 98.643)). The game's body 484 is P (-22.1, 98.6) at rt 2792,
  the second-step spot (SyncProjectileMovementToTower, TruncateVector3), then "X destroy 484 2792" (gone at the
  round end, pierce 4). The clone has no projectile there in that frame. Check which of the doubled frame's two
  dumps the harness compares, where the clone's body is in each, and whether the round end destroys the body
  (the game does, the clone?). Same doubled-frame family as corvus_l01 (the level-up at 1203).
  (later) The game's P line for 484 under F2812 is its end-of-2812 state and "X destroy 484" comes during 2813, so the
  game destroys it a frame after the round end. TRIED P-ROUNDCLEARNEXT (the round end's projectile clear at the start
  of the next step): corvus_l02's 2792 diff goes (next: rt 2912, the new body 1263 (PO frame 2813) refreshes its
  pierce a frame early: game 5 at 2912, clone 6), but 785 other recordings break: the general clear's timing is
  right. TRIED P-SYNCCLEARNEXT (only sync_tower projectiles deferred): no change, so the body leaves the clone some
  other way that frame (the Spirit remade at the round change taking its synced body, "gone with the tower"?).
  Next: print when the clone's body goes at 2792 and why; then the new body's refresh_t / sim_now in the doubled
  frame.
- The Spirit's path matches to 2223 (clone DBGSPIRIT now = block + 2). Its body's hits match too (pierce
  spent on Red 907 2210-2220, refreshed at 2221). At the search of block 2223 the clone takes
  Bloon(125) = Green 950 again (at the top, y ~115.5 before its move, 116.4 after) and steps (-0.31,
  -0.10); the game's steps (-0.2, -0.2), (-0.1, -0.3): it turns down-left for another target.
  IsBloonValid (decomp @0x180d96e00): not destroyed, camo, +0x8f (invulnerable), IsPointOnMap(Position,
  0), as the clone. So the difference is GetTarget (Corvus's First from his spot, BloonManager
  GetTarget): check which bloon the game's First gives then (950 vs 841 / 959 near y 100-110).
  SM lines (this recording has them): the game's target stays valid 2216-2221 (field 10) and ends as Red
  907 pops at 2221, so its search at 2215 took Red 907 (1071.7 along), not Green 950 (1074.1, which the
  Spirit reaches by 2218); both are on segment 153, 907 listed first. TRIED: GetTarget's bracket order
  (segment, then list order, as MoabShoveZone): breaks corvus l03 / l04 / l05 / tinkerton / winterpark
  (all exact before), so no. Something else rules 950 out at 2215 (it is newer than the Spirit; the
  ok filter: camo, on the map, nonTargetable).

### OPEN corvus_l03_mk (mk_hero, 2026-11-29): first diff rt 3419 (Spirit 548), bloons 3475
- The Spirit chases Red 1407 (clone 284) up off the top edge: the Red crosses y 116 at 3411 (116.504),
  the clone drops it then (DBGSPIRIT: Point(-16.58, 116.504), last_search = now 3414), searches again
  6 frames on (now 3420) and takes Bloon 300, speed 0.33 -> 0.5 -> 0.67. The game's Spirit speeds up
  about a frame earlier (P steps 0.28 / 0.36 / 0.36 / 0.5 / 0.64 from 3414; (-19.6, 111.3) at 3419
  vs the clone's (-19.5, 111.4)). Its projectile also hits the off-map Red at 3414 (HP 548 1407,
  pierce 1 -> 0). Next: whether that hit (or IsBloonValid's on-map test on the bloon's spot before
  its move) makes the game search a frame earlier.
  TRIED (reverted): last_search = now - 1 when the bloon is lost (any reason, or only off the map):
  breaks most Corvus recordings, so the clock itself is right.

### DONE Psi DestructiveResonance pierce (2026-12-01, HYPOTHESIS P-TICKORDER, RRBTD6_NO_TICKORDER): Bloon.Process (the
  mutator timers, Psi's hold ending, DoTs) runs in the bloons' creation order (`order`), not the bloon list's. Two holds
  ending in one frame make their DestructiveResonances in that order, and the first one's hit on a Black makes the split's
  copy carry its hit (map_balance_psi rt 2117: 818's Resonance before 1052's). map_balance_psi, map_patspond_psi and
  map_polyphemus_psi MATCH; full Mac regression 2357 -> 2360, no losses. Old notes:
  (was) OPEN Psi DestructiveResonance pierce (2026-12-01): map_patspond_psi rt 2257, map_polyphemus_psi rt 2663
- The only differences left in both (bloons, positions and weapons match): a DestructiveResonance projectile's pierce
  (patspond: 2345 at (-154.42, -4.42), game 8, clone 7; polyphemus: 1928 at (-108.90, 6.41), game 1, clone 2).
- The recording logs HP / H lines even for collisions that do nothing: hits on a bloon already in the projectile's
  hit list, or on a child that inherited it (distribute; patspond 2256: 2345 "hits" Pink 2360, split off White 2337 by
  2345's own pop at 2255, and it stays Pink with pierce unchanged), and every hit in a projectile's expiring frame
  (2327 at 2256, 2345 / 2352 at 2257: no damage, no pierce). Only hits whose HB line shows a change cost pierce.
- polyphemus rt 2661: 1892 hits Red 1356 (HP field 1) with no pop and no pierce, then pops it at 2662 as HP field 0.
  The HP / H third field (0 / 1) isn't decoded yet (0 = the projectile's PT target?).
- Next: a clone per-hit trace (projectile uid, bloon id, layers popped, pierce before / after) for rt 2255-2257 and
  2660-2663, mapped to the game's ids by spot, to find which collision the clone charges that the game doesn't.

### HERO MAPS MK (2026-12-01, pending/hero_maps_mk: *_mk copies of six hero_maps3 scenarios, Standard, all knowledge)
- 6/6 on the first compare (Corvus, Psi, Rosalia, two maps each).
- hero_maps_mk2 (nine more heroes, one map each, all knowledge): 8/9. OPEN map_balance_adora_l10_r40_mk rt 2703
  (10 position frames, bloons / state exact): AdoraTrackTarget bolt 5854 on Pink 5817 keeps its 1.5 step in the game
  as it turns in (D -0.237,-0.971 -> -0.172,-0.985), the clone's slows to 1.17 that frame: the accelerate /
  decelerate angle test (accel_in / decel_gt) or the target spot (prev vs pos) on that frame.

### HERO MAPS 7 / 8 (2026-12-01, pending/hero_maps7: Rosalia / Corvus / Psi, 2 maps each; hero_maps8: nine heroes)
- hero_maps7 6/6 on the first compare. hero_maps8 8/9: OPEN map_cracked_etienne (positions only, 1385 frames: drones;
  the Etienne drone work's area).

### HERO MAPS 6 (2026-12-01, pending/hero_maps6: batch 4, nine heroes one map each): first compare 7/9
- FIXED map_coveredgarden_ezili (HYPOTHESIS P-AREASELL, RRBTD6_NO_AREASELL): Map.DestroyArea (VERIFIED-DECOMP
  @0x180f55750) checks every tower on the area with Map.CanPlace and sells one that can't stay. The round-40
  CycleAreas takes WindowLowerLeft away from over Ezili's Sacrificial Totem, which stands on the Track, so it is sold
  at rt 539 (and its x1.2 range support with it: the clone's Ezili kept 51.6 range and threw at 665). Done for
  sub-towers only (land-only, on a Track area, overlapping a tower, or failing land_clear). Full Mac regression +1.
- (was) OPEN map_coveredgarden_ezili rt 665: Ezili (-18, 48), range 43, has no target in the game from 662 to 680 (AT 602 0
  -1); the clone throws at 665 (its 7th, game 680) to Black 909's spot (-69.03, 64.18), 52.6 away. No range areas or
  invulnerable points on Covered Garden; find what the clone's attack 0 took (DBGVIS only prints in the visibility
  harness path).
- FIXED (2026-12-01, HYPOTHESIS P-IGNLAYERS, RRBTD6_NO_IGNLAYERS; full Mac regression 2432 -> 2433, nothing lost): the
  IgnoreDmgImmunity Unarmor (RemoveBloonProperty) stays through degrades onto the copies, and a freeze holds a bloon whose
  immune property such a mutator took off (holding_freeze). The export was already there (Silas ignore_zone [4, 0.5]). Was:
  map_darkpath_silas rt 3461: a White 0.52 apart (game 490.17, clone 490.69; 139 bloon frames, state none).
  White 3732 is the copy of Zebra 3003's pop (M copy at 3459), made frozen (BM "Ice:Regular:Freeze:150 Silas:Rime
  Silas:Rime WhiteResist RemoveBloonProperty") and never moving in the game; the clone's takes one step (0.52) first.
  The game's Zebra and copy carry a "RemoveBloonProperty" mutator (Silas's, taking the White / freeze immunity off)
  that no clone export has (no "unarmor" effect anywhere under Silas in game.json), so the clone's White copy
  isn't held on its first move. Next: find Silas's RemoveBloonPropertyModel (which projectile / behaviour) and export
  it as an unarmor effect.

### BLOONSCRAPPER (58.0's new tower; port started 2026-12-01)
- Split with the other session: it owns the 58.0 setup / extraction pipeline and the mod maker (editor only, in our
  mod system); this session owns the simulation (Bloonscrapper, 58.0 balance in game.rs, the recorder on 58, matching).
- 58.0 extracted into C:/Users/Admin/Desktop/rrbtd6_58 (local_extracted stays 57.4 until both switch). Tower models
  dumped per tier in research/dumps/towers/Bloonscrapper/*.txt (64 tiers); decompiles in research/dumps/decomp/
  {Bloonscrapper, ScrapperBloonBehavior, HoverMovement, BloonscrapperAttackFilter, AddToScrapper, ScrapProjectile,
  ScrapToCash, BloonscrapperAbilityBehavior, MoveSpeedSupport, BloonscrapperDisplayBehavior}.
- Base: $850, range 36, Support (towerSet 8), radius 8. BloonscrapperModel: maxCapacity 6, suctionSpeed 2, shredBloonHits 1,
  maxMoabDamage 500, moabLimit 1, moabsBlockBloons, depositAmount 1000, scrapPerDeposit 0.5, ejectWindModel (24-48, x3
  speed, Grow x0.2), shredHitProjectile (damage 1, immune 17). Attack (rate 0.3): SuctionProjectile (pierce 3, 45 deg cone,
  AddToScrapper ignoring Moabs, extra pierce Black/White/Zebra/Lead +1, Rainbow/Ceramic +2) and BaseProjectile (pierce 6,
  Bloonscrapper:Slow 0.35 s, MOAB slow x0, removes Glue). Upgrades: 1st path Suckier 350 / Heavy Duty Suction 450 /
  Xenofitted Bloonchipper 2500 / Super Warp Funnel 9500 / Omni-scrapper 43210; 2nd Wider Maw 200 / Metal Muncher 500 /
  Scrap Chomper 1200 / Scrap Belcher 7200 / Molten Maw 50000; 3rd Long Range Suck 150 / Larger Capacity 650 / All-Terrain
  Vac 1100 / Red-Activated Grind Engine 3000 / Roving Instrument Of Termination 48000.
- 58.0 balance changes elsewhere (diff of the two game.json): Dart 0-4-x rate 0.239 -> 0.477, Glue base lifespan 11 -> 9,
  Sniper 0-4-0 ammo 6 -> 24, Bomb Paragon ability 150k -> 200k, Village 0-0-3+ support mult 1.5 -> 0.5, Spike / Wizard
  upgrade costs, Rosalia lvl 1 laser, Brickell / DanD / Etienne / Pat / Mermonkey / Skywarden / Buccaneer tweaks. They come
  in with the data switch; recordings must be redone for those towers.
- 2026-12-02 base port (024f88be, c617818e): AddToScrapper capture, FilterConeAngle (projectile rotation = the tower's
  for a speed-0 Single shot), suction centre (display offset (0, 19.6, 10) Vector2.Rotate-d by the tower's rotation,
  y - z/tan60, z + 10), Move at suctionSpeed in 3D, Chip (3 synced draws x 3), shred every shredRate x 60 frames with
  the shredHit projectile, release with the eject wind; PostDegrade copies; SetMainAttackPaused; the standing shredHit
  projectile (UpdateProjectile) whose pierce the first shred spends. Held bloons process in behaviour creation order
  (P-SCRAPORDER). FilterOfftrack on attacks (attacks.offtrack_filter, game_data 19) and shots. 58.0 MoveWithWind lands
  within speedMultiplier x speedFrames x 1.2 (RRBTD6_WIND57: the 57.4 3 x speedFrames). scrapper_000 MATCHES but for
  noise; scrapper_000_r40 OPEN: a MOAB at rt 1834 (clone leaks it; MOABs: ApplyWindToMoab, moabsBlockBloons not modelled).
  Still hidden behind RRBTD6_SCRAPPER. Next: the MOAB path, then record the upgrade tiers.
  2026-12-02 later: BOTH base recordings MATCH (scrapper_000, scrapper_000_r40) on fresh-export 58.0 data. Fixes on
  the way: grid order built in the sim, exact track tables built in the sim (complete_map_path), 58.0 MoveWithWind
  (land within m x sf x 1.2, step dir x (m x sf)), CollideExtraPierceReduction comma tag lists (any), a held
  bloon's copies start at its spot. Tier recordings scrapper_{100..500,010..050,001..005} (Tutorial, seed 449595945,
  r10 for tiers 1-2, r40 for 3+) recorded 2026-12-02 into pending/scrapper. New behaviours by tier: 3xx second attack
  (SingleEmissionAtTower, FilterMutatedTarget); 03x ScrapToCash ability (scrap mode); 04x/05x ScrapProjectile ability
  (+ ArriveAtTarget, exhaust-fraction projectiles; 050 CreateProjectilesOnTrackOnExpire, AgeRandom); 003+ the hover
  air unit (HoverMovement, PatrolPointsSetting, SlowBloonsZone, AttackMinimumRange; 005 PushBack, EmissionWithOffsets).
  First compare: 10 of 17 MATCH (000, 000_r40, 100, 200, 010, 020, 001, 002, 030, 300). Segment targetability fix on
  the way (ea0fa63c: disablePathTargeting, not the map edge, when the sim builds the tables).
  OPEN 040 (24 state frames): ScrapProjectile (the ability's shot) at rt 120 hits a MOAB 17 away in the game: its
  OnEmit (ScrapProjectile @0x180ffac60) puts a mutator on the shot with damage + damagePerRBE x (scrap / rbeThreshold)
  and radius + radiusPerRBE x that (scrap: the model's fixed +0x60 if >= 0, else the tower's, then RemoveScrap), scale
  (rbe / maxCapacity) x (maxDisplayScale - 1) + 1; Collide instakills a bloon of health <= instaKillHpThreshold without
  the kill tags. Needs scrap mode first: AddToScrapper.Collide's isScrapMode branch (camo / regrow stripped, lead
  damaged, then Bloonscrapper.AddScrap(bloon, amount)); the amount argument is lost in the decompile (xmm2) and
  tools/il2cpp/disasm.py needs dumpbin (not installed here): get it from the disassembly or a probe.
  FOUND (capstone, the install's python): the amount is (int) r15 x scrapPerLayer (model +0x4c, int) as float, r15 = 1
  + one per property the scrap branch strips: 0 at start, 1 at camo (0x180fa2e57), +1 at regrow (0x180fa2efa), +1 on
  the third branch (0x180fa3023); the other call site passes (r15 + 1) x scrapPerLayer (0x180fa3083). Map each
  branch to its BloonType test in the decompile (IsCamo / IsRegrow / IsLead -> Bloon.Damage; isFortified +0x92 ->
  PhayzeBehavior.RemoveCamo?) before porting.
  UPDATE 2026-12-02: 12 of 17 MATCH (+ 030, 040, 050): scrap mode, ScrapProjectile (radius / damage from scrap, damage
  only onto a DamageModel, collides through its flight, instakill = the whole bloon), ApplyWindToMoab (forward by
  TotalSpeedFrames x timeShredded x health factor x moabDistanceMultiplier, constantSpeed = suctionSpeed: 2.0 a frame
  in 3D), maxShredTimeFrames = maxShredTime x 60. Field offsets for 58.0 now in research/dumps/field_offsets.json
  (was 57.4: decompile annotations were stale).
  UPDATE 2: 13 of 17 (400 matches: game_data 21 makes the MoabCloseAttack (RotateToTarget useMainAttackRotation) not
  turn the tower; a popped held MOAB's hold ends with it, new children moving from the next frame; a held bloon's copies,
  through copied layers too, start at its spot). OPEN 500: there the MoabCloseAttack (attack 1) DOES turn the tower to
  its own target every frame (onlyRotateDuringThrow false; recording scrapper_500 rt 83-84: AT 393 1 = held MOAB 441,
  rotation -67.16665 -> -67.08784 -> -67.006485 with attack 0 targetless), while in 400 attack 1 loses its target the frame
  after the capture (rt 80, AT 393 1 -1) and the tower holds. So the right model: attack 1 rotates the tower (undo the
  game_data 21 exclusion) and find why 400's attack 1 drops the just-held MOAB at rt 80 but 500's keeps it (its
  AttackFilterModel; the attack offsets (-441, 462 / 538, 370) look like garbage but are what the model holds). Also in
  500 the release at rt 82 aims from the rotation before that frame's turn.
  2026-12-02: Bloonscrapper IN THE SHOP (afd1c4ed, the user asked to play it; 13 of 17 exact). P-ROTMAIN in place: 400
  still matches; 500's rotation now matches frame by frame, its rt 82 shot position still off (the release aims from
  the rotation before attack 1's turn that frame?). Next: hover (003-005): HoverMovement Process @0x181056020 /
  ApplyMovement @0x181054b00, PatrolPointsSetting (GetPatrolPosition: next point within its +0x40 radius, z 250).
  500 rt 82: the shot released then leaves from the eject turned by -67.243 (the rotation before this frame's turns);
  the clone turns by -67.16665 first. Tried: releasing along the tower facing when the aimed MOAB is off-track (no
  change: the clone's eject isn't from that dir). Look at where attack 1's rotate_always turn (towers_phase ~24730 /
  ~25766) runs relative to attack 0's release: in the game attack 0 releases, then attack 1's RotateToTarget turns.
  58.0 RE-RECORDINGS: druid / sky sets moved to recordings/pending_574 (they hold 57.4 behaviour: 58.0's MoveWithWind,
  RRBTD6_WIND57 restores 35/35, 39/39); re-recorded on 58.0 2026-12-02 into pending/druid, pending/sky. Next wind sets:
  ninja (Distraction), pat, psi, heli.
  DONE 2026-12-02: sky 25/25 on 58.0 (druid 33/35: druid_040 state-only, druid_420_last). What it took: galvanize
  emitCooldown; Thunder Charge counts a rod expiring that frame (towers before projectiles) and its zap lines skip
  bloons made by this frame's collisions; Windlash in 58: a degrade copy already carried still turns windActive on
  (IsBloonValidForPushback has no wind check), nested-pop copies spaced from the pre-push distance (P-WLPRE), no push
  when the hit destroys the bloon (RRBTD6_NO_WLKILL), a hit keeps the Wind carry (separate mutator).
  rec_diff --sort now ignores the absolute frame and bloon ids (58 shifts ids by one): rerec58 so far 71 replaced
  (57 copies in pending_574/<set>), 75 kept.
  (old) OPEN 400: first position drift rt 81 (a MOAB's first suction step 0.0008 off: its start z / the centre?), bloons
  differ from rt 1606. OPEN 500: shot positions at rt 82 off by ~0.015 (the tower's aim at a MOAB circle?), bloons
  from 177. OPEN 003-005: the hover air unit (HoverMovement), not started.
- FOUND 2026-12-02 (affects every player): game.json's grid_offsets (CollisionGrid.orderedNeighborOffsets) only ever came
  from a recorder dump, kept from the previous game.json, so fresh setups (the user's included) had none and every hit
  order fell back. Fixed in the sim (ordered_neighbor_offsets, equal to the dump). Same story for track points: the
  57.4 maps here were patched from recorder dumps (tools/mod/import_paths.py); setup's export_map.py sampled curves at
  16 steps. The game: BezierLineNodes 60 steps (t = i/59), f32, shared ends twice, ToSimulationSpace tilt; export_map.py
  now does that and 70 of 269 paths equal the 57.4 dumps (to print precision). The other 199 have other node kinds
  (straight runs the game subdivides, PointSource settings: PolyLineNodes.GetPointInfo @0x1814A7330 in 57.4, not yet
  transcribed); e.g. alpinerun Path 600 game points vs 31 exported. Until done, fresh setups' tracks differ slightly.
  The maps step version isn't bumped yet (a re-export would overwrite the dumped exact paths on machines that have them).
  UPDATE: export_map.py now builds every path as the game: node components by MonoScript path id (BezierLineNodes
  3379854572401624756, PolyLineNodes -7984048801271634057, CurvedLineNodes 4273315148634419817 with samplesPer100Units:
  CubicSpline.FitParametric on (x, z), y along the arc). 227 of 269 paths equal the 57.4 dumps in count and to ~3e-5
  (2-3 f32 steps: world transforms here are double). The other 42 (castlerevenge, darkcastle, enchantedglade,
  springspring) have no dump to compare: their 57.4 points are the old exporter's. Verify those with a 58.0 recorder
  path dump (tools/mod/import_paths.py input) before bumping the maps step.

### 58.0 RE-RECORDING PLAN (2026-12-02, the user: "make new ones first, then discard the specific outdated ones")
- Real 58.0 changes (game.json 57.4 vs 58.0, value changes only): Dart x4x (rate 0.239 -> 0.477), Glue (lifespan 11 -> 9, all
  tiers), Sniper x4x (pierce), Village xx3+ (support mult 1.5 -> 0.5), Desperado (MOAB knockback), Dartling x5x (ability),
  Skywarden (pierce 4 -> 3, stance range), Sub x5x / 4xx, Buccaneer x1x+ (lifespans), Mermonkey (water range 1.35 -> 1.3),
  Super 4xx / 5xx (temple), Bomb 032, heroes Pat 7+, Brickell 4+, Etienne 8+, Rosalia (range 60 -> 50, lvl 1 laser), DanD 2+;
  the 58.0 MoveWithWind (druid / sky). Not changed: bloons, rounds (only a new stamp field), MK, Ice (upgrade effect only),
  Beast Handler, Silas.
- Queued 2026-12-02: re-record the 363 recordings using a changed tower / hero level (seeds pinned from the old recordings),
  then 147 new scenarios (changed tiers with no recording, and _mk58 MK checks). Logs: $TEMP/rerec58.log, $TEMP/new58.log.
- Then: python tools/rec/rec_diff.py --sort research/dumps/recordings/pending research/dumps/recordings (keeps an old
  recording the game played the same, moves an outdated one to recordings/pending_574/<set>/ and puts the new one in its
  place). The druid / sky sets were moved to pending_574 before this check: run rec_diff old vs new for them and restore any
  SAME ones. New scenarios' recordings go to pending/update58/.

### BTD6 58.0 (2026-12-01 14:42): Steam updated the game (buildid 27023642, globalgamemanagers '58.0'; GameAssembly.dll,
UnityPlayer.dll, BloonsTD6.exe new; version.dll (MelonLoader) still there). The project targets 57.4 (BTD6_VERSION). Since
then record.sh can't record: the game never writes MelonLoader/Latest.log (two tries of map_alpinerun_benjamin_l10_r40,
16:19-16:26; batch hero_maps12 stopped, nothing recorded). Recording is blocked until either the game is rolled back to
57.4 or SimRecorder / the addresses (tools/il2cpp) are brought to 58.0 (the user's call). Existing recordings still compare.

### HERO MAPS 11 (2026-12-01, pending/hero_maps11: nine more, one new map each): first compare 7/9
- OPEN map_cubism_silas rt 460 (MOAB 141 health 127 game, 106 clone): Silas's shot 184 (BaseProjectile, fired 410, Frostbite
  active 400-880: detonate Freeze, 15 dps) hits after the Rime puts Ice:Regular:Freeze on; the game deals 10 and no
  detonation, the clone 10 + 21 (DetonateEffect on a Freeze-keyed mutator with 84 frames left). The game's MOAB had
  Silas:Regular:Freeze from Frozen Burial's Ice Walls (H 225 / 285, "time 60 layers 10 before 56 after 56", then
  "before 40 after 40": re-adds that don't refresh, the MOAB time_mult 1/3). Next: which Freeze-keyed timed mutator
  GetTimedMutatorByKey finds at 460 (the Ice freeze the Rime just added replacing the key's slot? a MOAB's Ice freeze
  not timed?) and why the clone's Silas freeze has 84 frames left.
- FIXED map_coveredgarden_psi and map_blons_psi (HYPOTHESIS P-PSINEWCOPY, RRBTD6_NO_PSINEWCOPY; full Mac regression
  2832 -> 2834, nothing lost): a bloon made this frame (a Resonance's copy) held by Psi the same frame is held one frame
  longer (copy 2770 made at 2919, held by splash 2753, goes at 2965 not 2964).

### HERO MAPS 10 (2026-12-01, pending/hero_maps10: nine more heroes, one new map each): first compare 7/9, now 8/9
- FIXED map_bazaar_pat (HYPOTHESIS P-ONESHOTLIFE, RRBTD6_NO_ONESHOTLIFE; full Mac regression 2453 -> 2454, nothing lost):
  ActivateAttack.Process (VERIFIED-DECOMP @0x180e03360) removes the attacks once roundTime - createdAt reaches
  lifespanFrames, one-shot too: no 1 s grace for a one-shot with a lifespan (Big Squeeze, 0.05 s, used at 400 with no
  MOAB in range never fires; the clone's grabbed a MOAB at 455). One-shots with lifespan 0 keep the old rule.
- FIXED (HYPOTHESIS P-STARTIDLE, RRBTD6_NO_STARTIDLE; full Mac regression 2454 -> 2456, nothing lost): map_ancientportal_ezili
  and map_ancientportal_gwen exact. The start point is PathBoss segment 14 (125.258, 73.044): PathManager.GetPathSegmentsInRange
  (@0x180f6ba10) has every path not (hidden and inactive), so the inactive boss path's segments count (`idle_segs`). Was:
  OPEN map_ancientportal_ezili rt 401 (2 position frames) = the map_ancientportal_gwen lead: both towers at (114, 88),
  both point_start_track attacks (Ezili's TotemSpawner, Gwen's Wall), and the game puts both points at (125.258, 73.044),
  PathRight distance 170.71 (cache table), where the clone takes segment 24's centre (171.5: (125.98, 73.37)).
  PathSegment.ctor (VERIFIED-DECOMP @0x180f6d050) is DistanceToPointInfo(centre) as the clone, and Path.Init
  (@0x180f6f240) lays segments from 0. TRIED: the true closest track point inside the segment (122.94, 71.88, 18.43
  off): wrong, the game's is 18.72 off. So the game's point is 0.79 back along the path from what the imported quick
  table gives at 171.5. Not stale data: the fresh AncientPortal.map dump's own "seg 24" line has centre 171.5 and point
  (125.98, 73.37), and its q table matches the import (170.70 -> (125.25, 73.05)). So the attack doesn't use the segment's
  point: find what point_start_track / TargetSelectedPoint.Process reads (GetVisibleInRangePathSegment then something
  0.79 back along the path: a min / max point, a bloon-offset lookup, or a different distance).

### HERO MAPS 9 (2026-12-01, pending/hero_maps9: nine heroes, one new map each): first compare 7/9, now 8/9
- FIXED map_bloonariusprime_dand (full Mac regression 2444 -> 2445, nothing lost), three Stomp (WindModel) rules:
  P-WINDKIDSD: a blown copy is clamped against its own path's spawnDist, not the hit bloon's (the parent routed back
  onto PathPrime1, copy 1446 stays on PathPrime2 at 10.99); P-WINDSPAWNONLY: IsBloonValidForPushback (VERIFIED-DECOMP
  @0x180fb4240) makes its spawnDist and first-on-map-segment tests only on a path with a spawnDist (Black 1399 at 12.48
  on PathPrime2 blown back at 2419); P-WINDPATHZ: MoveWithWind aims at the path point's z + 20 / 120 / 180 (paths at
  12.3 here: 7.2916 a frame flat). RRBTD6_NO_WINDKIDSD / NO_WINDSPAWNONLY / NO_WINDPATHZ.
- OPEN map_blons_adora rt 400 (6 bloon frames from 405): at the ability a few of Adora's bolts are a fraction off
  ((-114.05, -114.62) game vs (-114.53, -115.31)); the Adora bolt / line lead.
  (later) Process order: at 400 Adora's Ball of Light (sub-tower 396, made by the ability, newer than the bolts in
  flight) fires projectile 420 that destroys Green 297, the bolts' Target. In the game the bolts (226-344) process first
  and still see 297 (bolt 328 turns and decelerates, 4.0 -> 3.67 a frame; PT 297 then invalid). The clone runs the towers
  phase (the Ball's beam) before the projectiles, so its bolts have no Target and accelerate (4.33). Next: let
  adora_step treat a Target destroyed this frame by a tower / projectile newer than the bolt as still there (its
  frame-start spot), like `leaked_now` does for leaks.
  PARTLY DONE (HYPOTHESIS P-LATEKILL, RRBTD6_NO_LATEKILL; full Mac regression 2457 both ways, nothing lost): a bolt keeps a
  Target a newer tower destroyed in the towers phase (`destroyed_late`, the tower's `turn_cseq`), at its death spot:
  blons_adora 6 -> 0 bloon frames; bolts 234 / 242 (older than Green 297) still 0.04 off at 400 (its frame-start spot
  instead changed nothing).

### HERO MAPS 5 (2026-12-01, pending/hero_maps5: nine more heroes, one new map each): first compare 6/9
- FIXED map_balance_pat (HYPOTHESIS P-KNOCKROUTE, RRBTD6_NO_KNOCKROUTE): a bloon knocked back past its path's start goes
  on to the path its entry router gives it, as push_back does (Black 2336, 1.43 - 2.81 -> 121.82 at rt 3111); full Mac
  regression +1, no losses.
- OPEN map_ancientportal_gwen rt 419 (positions only): her lobbed Projectile 806 (ArriveAtTarget to (125.26, 73.04), a
  point ~5 off MOAB 777's centre: a collision circle) leaves 2 deg off in the clone: another circle / family rotation.
  (2026-12-01) 806 is the Wall attack's (AttackModel_Wall_, W 695 1: fired 400, its 2nd field 419: a delayed emission), not
  a plain MOAB-circle aim: the point (125.26, 73.04) is 4.78 from MOAB 777's centre at 418 at 46.5 deg, neither circle
  (6.3 / -11) along the MOAB's heading (~104 deg). Next: the Wall's target at 400 (MOAB 777 then at (122.7, 65.5)) and
  how the delayed emission keeps / offsets it.
  (later) The point is right: the Wall attack is TargetSelectedPoint with startWithClosestTrackPoint, and the game's
  tower rotation at 400 (129.20) points at the clone's pick, PathRight segment 24 (125.98, 73.37; 129.31). No synced
  draws at 399-402. What differs is the lob: 806 (made 418, moving from 419) heads 1.85 deg off that point, along
  (0.6013, -0.7990) toward ~(125.26, 73.04), the clone's straight at it. Next: ArriveAtTarget's start / target for a
  delayed (animation offset 0.3 s) emission: its Target after 18 frames, or the throw from an eject / offset point.
- FIXED (2026-12-01, HYPOTHESIS P-JUMPCLOSEST, RRBTD6_NO_JUMPCLOSEST; full Mac regression 2436 -> 2437, nothing lost):
  map_bloonariusprime_silas exact. In the collision pass of the frame after a route jump, GetClosestTarget doesn't see the
  jumped bloon (rt 2115: shot 1363 bounces off 1346 and finds no target, Black 1355 routed at 2114 28 away). Was:
  map_bloonariusprime_silas rt 465: MOAB 462 under Silas:Regular:Freeze (from rt 400) moves 0.0833 a frame in the
  game (0.5208 x 0.16); the clone's ends up 0.42 behind by 465 (~0.0065 a frame less): its frozen-MOAB speed on this map
  (track / map speed multiplier with the freeze's) differs.
  (later) Not the speed: the clone's MOAB is hit at 464 by its tenth placed projectile (uid 12, damage 0, a second
  Freeze and a Knockback, step -0.333), which the game never places there. From rt 430 Silas places one pierce-15
  projectile every 4 frames (495, 510, 525, ... 615 at 462: (21.46, -62.29), (22.82, -61.81), (-17.59, -66.07), ...
  (43.97, -95.03)), apparently at chosen bloons (no synced draws in 401-466); the clone's tenth goes to (-37.91,
  -21.45). Next: which attack places them and its target pick at 462.
  (later) PARTLY FIXED (HYPOTHESIS P-BURIALALL, RRBTD6_NO_BURIALALL): they are Frozen Burial's Ice Walls, and
  GeneratePositions walks every map path, inactive and hidden ones too (615 is on inactive PathPrime2, 495 on PathBoss);
  first bloon diff 465 -> 2119, weapons same; full Mac regression unchanged (2371), no losses. Now rt 2119: Black 1355
  routes from PathStandard onto PathPrime2 at 2114 (181.84 -> 0.29 at (45.92, -101.57)); the clone's Silas Rime slow
  lands on it a frame early (clone 2119, game 2120): the collision grid's filing of a bloon the frame after a route
  jump (the `jumped` rule).

### HERO MAPS 4 (2026-12-01, pending/hero_maps4: Corvus / Psi / Rosalia, 3 more maps each): first compare 4/9
- FIXED (P-PSINEWCOPY, see HERO MAPS 11) map_blons_psi rt 3251 (1 frame): Zebra 4255 is split by Resonance 4315 into Black 4255 + copy White 4323 (block
  3197); Psi's shot 4331 hits the White the same block; next block its splash 4343 hits the White AND the Black; both
  stay put 54 frames and release together at 3252. The clone holds the White at sim 3217 (from 4331) and the Black at
  3218 (splash), so the White releases a frame early: its splash doesn't reach / refresh the held White (held bloons
  are non-targetable from the hold on). TRIED: non-targetable only once psi_active (much worse, rt 394); no hold on a
  copy made this frame (the White then leaks: the clone's splash never touches it). Next: why the game's splash meets
  the held White (its collision path vs bloon_nontarget) and whether that hit refreshes the hold.
  (later) TRIED: Psi's own hold projectiles (spec.psi) colliding with Psi-held bloons (refreshing the hold): much
  worse (rt 342, a pierce). So only this splash / this copy case meets a held bloon.
- FIXED (2026-12-01, HYPOTHESIS P-KCATTACHHIT, RRBTD6_NO_KCATTACHHIT; full Mac regression 2429 -> 2430, nothing lost): the attach's
  CollideBloon puts the bloon in the charge's collidedWith, so the touch test doesn't take it again a frame later. Was:
  map_bloonariusprime_rosalia rt 483 (state only): Kinetic Charge 460 hits MOAB 443 once (9999999 -> 9999998); the
  clone's ends at 9999997 and shows a pierce-1 projectile at the MOAB a frame before the game's ScatterExplosion
  (PO 531 at 483). Its hits don't go through the collide macro's DBGDMG print.
- OPEN map_balance_corvus (first bloon diff 1924): Haunt (attack 1, Strong, range 50, rate 3 s) first fires at rt 1739 in
  the game at Black 719, 50.52 from Corvus (30, 6) by centre at 1738, so it's in by another rule (its path segment
  within range + 2, or range + radius); the clone's first Haunt is at 1761. Next: which in-range test the clone's
  Strong pick uses for Haunt vs the segment rule (BloonManager.GetTargets brackets).
  (2026-12-01) Narrowed: the clone's Black (id 15 there) has seg_dist 41.75 (k 5, point (73.997, 21.898), 52.10 from
  Corvus) at the start of rt 1739 and k 6 (point 45.45 away) only from 1740's; Haunt excludes Moabs, so the reach is
  range 50 with no + 2, and k 5 is out. The game fires at 1739, so it sees the bloon on k 6 (its distance 42.68 at
  the end of 1738) or by its own position (50.52 < 50 + radius 8). Either Corvus's attacks run after the bloons'
  Process that frame (the segment updated before the move), or Haunt's Strong pick doesn't go by segments. Test
  one of those on all four corvus map recordings (all 0/4 on this lead) plus a full regression.
  FIXED (2026-12-01, HYPOTHESIS P-AREAFIRST, RRBTD6_NO_AREAFIRST): not the targeting. The clone's Corvus had gone to
  (0, 0) at rt 416 (Spirit Walk), the game's stays at (30, 6). Map.CanPlace (@0x180f513d0), when the 0.75 x radius
  circle crosses its own area's edge, walks the other areas in scene order (base land last): the first active one
  within -5..=5 of its height that holds the point refuses if its type isn't placeable (IsPlaceableInAreaType), one
  the circle crosses is passed over. At (0, 0) LandMedium's edge is crossed and NonPlace (height 0) comes before the
  base land: refused. Balance now to rt 2426 (the Spirit's MainProjectile 0.2 off: the Spirit lead); tinkerton /
  cornfield still MATCH; full Mac regression 2427 both ways, nothing lost.
- FIXED (2026-12-01) map_balance_corvus (from rt 2426) and map_ascent_corvus (rt 3172): the Spirit's First leader across
  paths. PathManager.FindGlobalBest (VERIFIED-DECOMP @0x180f6a7d0) takes each path's Path.FindBestBloon (@0x180f8d160,
  the furthest distanceTraveled, Bloon +0x21c) and compares them with Path's <Init>b__27_0 (@0x180f78eb0): the
  proxies' PathSegment.distanceUntilLeak (+0x38), smaller first, an equal one keeping the earlier path. So the
  segment's distance until leak, not the bloon's exact one (P-SPIRITUNTIL's key coarsened). balance rt 2423: Red 978
  (path 10, segment 45: 366.60) over Blue 986 (path 4, segment 44: 367.94; exactly 0.88 nearer). Game::spirit_target,
  RRBTD6_NO_SPIRITLEADSEG. All 46 Corvus recordings MATCH (corvus_l10 in hero_new already did).
  (Note: typed_target_from_ex's drone leader still takes the largest prev_dist over all paths; the same per-path +
  segment rule likely applies there and to the attacks' GetGlobalBest on multi-path maps; untested.)
- FIXED (2026-12-01) sky_320 rt 2541, HYPOTHESIS P-HOLDNOTCHILD (RRBTD6_NO_HOLDNOTCHILD): Blue 1067, blown back by
  Windlash and popped to Red at 2540 by Explosion 1840, is met by the next collision pass on its track spot
  (-94.19, 15.24), not the carried spot (coll_hold) its parent had: arrow 1857 (2.24 from the carried spot) passes
  it, 1878 takes it. The degraded child no longer inherits coll_hold. Ruled out: a shared hit list (Windlash.EmitArrows,
  VERIFIED-DECOMP @0x180cf87d0, gives the arrows a fresh collidedWith holding only the source bloon's layerId,
  Bloon +0x170). All 39 sky recordings and every other Skywarden recording unchanged or MATCH.
- (2026-12-01) The per-path leader + segment rule: `path_leads` (attacks) already did it; its comparer is now
  VERIFIED-DECOMP (Path's <Init>b__27_0 / _1). The drones' leader (Game::drone_global_lead, used by
  typed_target_from_ex, drone_first_order and drone_supplier_order's Last) now does the same: each path's
  FindBestBloon, then the least (First) / most (Last) segment distance until leak, an equal one keeping the earlier
  path (RRBTD6_NO_DRONEGLOBALLEAD). Full regression: nothing lost.
- FIXED map_bloodypuddles_psi (HYPOTHESIS P-ELITEBRACKET, RRBTD6_NO_ELITEBRACKET): after the leader, equal Elite
  keys keep GetTargets' brackets in First's order, segments by distance until leak (seg_until_leak), not path by path:
  636 (31.7 from the leak) over 644 (48.6); patspond rt 3283's 821 (47.01) over 704 (47.28) agrees. Full Mac regression
  +1, no losses. (NOTE: env_flag! counts an empty value as set; use 1 / unset, never FLAG= for "off".)
- (was) OPEN map_bloodypuddles_psi rt 1171: Psi's Attack2 (Elite, elite_perc 0.5) holds Black 636 (Path5, perc 0.878) in the
  game, the clone's takes 644 (Path1, perc 0.804). Past 50% both keys are 1000000.125 in f32, so the tie decides: the
  clone's tie is (its path's leader, lower path index, ...), and neither is its path's leader (Path1's leader 61 is
  Psi-held, Path5's 62 is past the leak / off screen, 138 at 349 on Path1 is further), so Path1 wins. The game took
  636: by the global First leader among the bloons the attack's filter takes (offscreen 2, cant_hit 8, held ones out)
  636 would be first; but "no leader when the global best fails the filter, then path order" would give 644, and
  P-ELITEPATH (patspond) shows path order otherwise. Next: decompile Targetting.GetGlobalBest / GetTargets' leader
  rule with a filter (does it fall back to the next best passing the filter?).
  (later) GetGlobalBest (@0x180fdb5f0) reads PathManager.targets by key + camo / MOAB offsets and returns nothing if
  that bloon fails the filter. TRIED (Mac copy): Elite's tie led by the global leader by perc among on-map,
  targetable bloons: bloodypuddles MATCH but patspond (MATCH now) breaks at 1629; also excluding bloons past their
  path's leak: both break (1688 / 1629). So the cached leader's own rule (Path.FindBestBloon's skips) is the gap.

### HERO MAPS 3 (2026-12-01, pending/hero_maps3: Corvus / Psi / Rosalia on 3 more maps each, gen_hero_maps.py --per 3)
- First compare 6/9. FIXED map_blons_rosalia (HYPOTHESIS P-BIRABILITY, RRBTD6_NO_BIRABILITY): an ability's activation
  works the BloonsInRangeAttackSpeed weapons' rates out again with the bloons in range now (W 27 0 rate 60 -> 59 at
  Flight Boost, rt 399; the next shot 342 + 59 = 401); full Mac regression +1, no losses.
- DONE (P-SPIRITUNTIL, RRBTD6_NO_SPIRITUNTIL: the leader by distance until leak; MATCH, full Mac regression +1, no losses) map_ancientportal_corvus rt 1868: the Spirit searches at 1869 both sides but heads for another bloon (game
  dir (-0.534, 0.844) toward 1198, clone (-0.247, 0.968)); Ancient Portal's paths differ in length, and
  P-SPIRITLEAD's leader is the largest prev_dist. Next: the leader by distance until leak (as P-ROSAUNTIL), draft
  RRBTD6_SPIRITUNTIL.
- DONE (P-TICKORDER, see the Psi section) map_balance_psi rt 2119 (state only): DestructiveResonance 1120 (clone uid 34) makes the same three hits at
  2118 (two Blacks to Pinks, a Yellow to Green), then the clone's also hits the two Pink COPIES those Black splits
  made (122 / 124; the game's 1135 / 1144, "M copy ... from 884 / 855"), which the game's never touches: the copies
  should carry the hit (lineage). Next: print uid 34's hit list and the copies' lineage at 2119. (H / HP field 3 is
  the bloon's health: hits on 0-health bloons cost nothing.)

### OPEN corvus_l10_r40 (pending/hero_new, 2026-11-28): first diff rt 2162
- The Spirit-Tower's MainProjectile (game 573, pierce 6, ClearHitBloons 1 s, CollisionChecker) hits
  695 / 794 / 659 / 719 / 811 at rt 2161 (frame 2178) in the game; the clone's hits come at rt 2162. The
  clone clears its hit list at frame 2178 after that frame's collisions (clear_t from creation frame 18;
  ClearHitBloons order per recording boomerang_003). Starting clear_t one frame earlier makes it worse
  (first diff rt 1981: the frame-1998 re-hits fit the current base), so the 2178 re-hits come from
  something else: the game re-hits bloons at irregular gaps (4, 9, 13, 16, 34 frames), so also look
  at the hit list's removals (a bloon leaving the projectile, degrade / child ids, Haunt) around
  frames 2165-2178 for 794 and 659.

### GAME MODES + GOLDEN BLOON (2026-11-28, pending/modes: one scenario per mode)
- Reverse MATCH: the game's own reversed path tables (`import_paths.py --reverse <dump> <key>` ->
  map.json reverse_paths; only Tutorial so far, other maps fall back to the reversed forward tables,
  STAND-IN), and ReverseModel.Mutate (@0x18112d0c0): with M the round's latest group end, each group's
  start = M - end, end = M - start (list order kept). Impoppable MATCH (mode key without difficulty).
- Apopalypse MATCH: Spawner.IsRoundOver (@0x180f74180) ends a round only when it has no emissions left,
  isn't blocked, and no live bloon has it as spawnRound (Bloon+0x178). The next round's emissions start
  once the emitted round's are done (Game::emit_round = spawnedRound, begin_round), and the current
  round (RoundEnd: list flush, XP, round += 1) ends when its own bloons are gone (rt 2250, not 2202).
  P-APOP retired. Not ported: CheckForRoundEnd ending rounds out of order (a later round's bloons all
  gone first) and the tag 0x80 bloons IsRoundOver skips. Modes 12/12.
- Golden Bloon: Spawner.Init makes a GoldenBloonManager when GameModel.goldenBloonActive (the
  profile's Golden Bloon map for the difficulty; it rotates). GoldenBloonManager.Init (@0x180f4f410)
  draws spawnOnRounds = synced Next(20,30), Next(30,40) .. Next(90,100), the sim's first 8 draws.
  This was the Bazaar Standard "8 hidden draws". SimRecorder writes `# golden` and buffers pre-.rec
  draws (`RES` synced, `REU` unsynced, `RE` other); Game::golden_init. map_bazaar_ninja_204_std MATCH
  (pending/maptowers). OUT OF SCOPE (owner, 2026-11-28): Golden Bloons and Monkey Teams are not in
  this version; keep their data and textures, don't implement the features. The draws stay only so
  Golden-map recordings replay exactly.

### IN PROGRESS (2026-11-26): Monkey Knowledge
- The owner's profile has every knowledge item, switched off (knowledgeDisabled). SimRecorder scenario
  keys: `mk` (ProfileModel.get_ActiveKnowledge postfix, armed after the mode pick: a new
  ActiveKnowledge with the owner's masks ffffffff,3fffffff,3fffff,1fffff,1fff,7fff; the profile is never
  written; a prefix that flipped knowledgeDisabled crashed the game on entering a match, an
  InGame.set_ActiveKnowledge prefix came too late) and `mkdump` (ModelDiff: Simulation.model, i.e.
  GameModel.CreateModded, against Game.instance.model by reflection with runtime-type downcasts; tab
  separated MD / MS / MA / MF lines, file in the game's UserData/SimRecorder). Scenarios mk_dump (all
  knowledge) and mk_dump0 (none), Standard Hard; dumps kept in research/dumps/mk/{all,none}.mkdump.
- Knowledge is per model: TowerModel.mods lists ApplyModModel {mod, target}; each knowledge's ModModel
  has mutatorMods (86 types: UpgradeCostModModel, ProjectilePierceModModel, DamageModifierForTagModModel,
  WeaponReloadPercentageModModel (rate - rate x multiplier), RangeModModel, ...).
- tools/assets/apply_mk.py applies the all-minus-none dump to the decoded set (copy on write per tower;
  ArcEmissionModel `count` is the decoded `SliceSize`; added behaviours built from MF lines, fields per
  field_offsets.json) -> local_extracted/decoded_mk; `RRBTD6_DECODED=local_extracted/decoded_mk
  RRBTD6_GAME_JSON=game_mk.json python -I tools/assets/build_game_data.py ...` exports game_mk.json
  (1944 of 2024 tiers change: e.g. Tack 2-0-0 rate 0.63 -> 0.5622, hits Frozen, lifespan 0.23; Dart
  pierce 3; rates x 0.97). Limits: towers sharing a name (Marine, SpiritTower) are ambiguous in the
  dump; Vector3 struct arrays (path / easePath) compare by reference (noise, skipped).
- tools/assets/mk_mutate.py (2026-11-26): the engine. Per GameModel.towers entry a private copy of its
  tree (sharing inside it kept: the game changes a shared model once); each ApplyModModel of an active
  mod runs its ModModel's mutatorMods; Model.GetDescendants = childDependants, not into nested
  TowerModels (oracle: Buccaneer 4-0-0's plane keeps its rate); HasTargetName: the model's _name (one
  trailing '_' dropped) ends with a target. Ported (24): reload %, reload reduction, pierce (minTier:
  any tier >= it), ability cooldown % / time (min 0.05), projectile range % (TravelStrait + Age
  lifespan), range (tower + attacks without fixedRange), projectile speed / radius, damage type,
  knockback, retarget, track target, ignore blockers, DoT (min 0.05), push back, wind, tower expire,
  slow / freeze / slow-for-tag modifiers, increase range, arc count (by weapon name), damage modifier
  for tag (existing first one with the tag, else a new one). `--oracle local_extracted/decoded_mk`
  counts differences by (type, field): 17199 -> 5608 -> 2341 -> 1772 -> 1162 -> 354 -> 239 -> 213 (DiscountZone by specificScriptId in the name; UpgradeCostModModel on GameModel.upgrades, exported as upgrades[].mk_cost steps: the cut is (int)(base x p) + a on the unscaled cost, taken off the difficulty-scaled price (Hard: Artillery Battery 7020 - 600, Flying Fortress 97200 - 9000), all 12 match the game; game_mk.json now comes from the engine: RRBTD6_DECODED=local_extracted/decoded_mk_engine. SimTowerDiscountModModel is a runtime discount (charges), for the sim. Clone side still to do: load game_mk.json for Standard games with knowledge, mk_cost in the cost code, the runtime models knowledge adds (WeaponReloadPercentageOnTargetPrio, DetectCamoOnAbility, BankDeposits, BonusLivesPerRound, TowerSell, Wingmonkey...), and the launcher's extraction running mk_mutate.py; 2026-11-26 (4): Wingmonkey (attacks with a CirclePatternModel, P-MKWING), TargetedPineapples, CreateEffectOnAbility, GrantCamoDetectForAbility (displayName in the target; run after the tower's others, P-MKLATE; duration from the TurboModel's frames, else the ability effect's lifespan, P-MKCAMOLIFE), the oracle reads 'Glass' (64) immunities; appended behaviours follow each tower's mods list order (the global allKnowledge order scored 3005). Left: Dartling 0-4-0's EmergencyUnlock ability slows (its Mutate is empty), DiscountZone (26), Ace 0-0-4 TrackTarget turn rate (no mod on its list does it), Druid 0-5-0 collision passes, SlowForBloon lists (oracle side); UpgradeCost / SimTowerDiscount not compared (upgrades / costs); 2026-11-26 (3): GetDescendants<T> includes subclasses (SUBCLASSES: TravelStrait -> Curvy / Slowdown, Slow -> SlowForBloon, DamageOverTime -> Custom / ForTag, Attack -> AttackAirUnit); economy mods (discount zone, cash increase, bank, IMF, lives (int)(x p) + x, bank deposits with the theme id, healthy bananas by path-3 tier), acid pool, eat bloon, damage for bloon type, ignore immunity, door gunner, TCBOO, support max range (isGlobal), turbo, activate attack (P-MKACTIVATE), TowerExpireModModel goes into each CreateTowerModel's tower only; pets left out of the oracle. Left: Wingmonkey, TargetedPineapples, ColdFront, GorgonStorm, TinyTornadoes, CreateEffectOnAbility, AlternateArc, PaintStripper, GrantCamoDetect, TierFiveCount, UpgradeCost / SimTowerDiscount (upgrades and cost), DiscountZone conditions (26), Super 3-0-0 immunity 64 vs 72. AddAbilityToTower: a clone of abilityModel appended and AddChildDependant'd, as DamageModifierForTag's new model is (later mutators find them: HeliPilot 0-5-0's added ability 60 -> 58.2); the comparer skips fields the oracle's built models lack; P-MKLINK only for MorphTowerModel.towerModel, not secondaryTowerModel. Open: TowerExpireModModel reaches Engineer's nested sentries but not the standalone Sentry entry (27 vs 25), unlike the reload mods and Buccaneer's plane; TravelStraitSlowdownModel lifespan; Wingmonkey / bank / IMF / village mods; nested towers: the game copies each GameModel.towers entry (a model shared between towers is changed once per tower: Churchill's shared projectile 15 -> 17 in each), doesn't walk into nested TowerModels (Etienne's drones, Buccaneer's plane copies keep their values), but a MorphTowerModel's towerModel that is a GameModel.towers entry is that entry, modded: HYPOTHESIS P-MKLINK, Morph only (linking CreateTowerModel / UCAV / Echo / AbilityCreateTower ones scores worse); 2026-11-26 (2): + TowerXp / TowerSell / target-priority reload (tower behaviours appended, named <Type>_<mod>), hero cost to level, cash, cash per round, CeramicShock (a clone of slowModelToUse on every projectile); comparer compares plain-value containers by value; apply_mk builds added models with a decoded object's own keys, inherited fields included). Left: TowerXp / TowerSell (tower behaviours),
  UpgradeCost, hero XP / cost, the economy mods (cash, bank, discount zone...), AddAbility, nested
  tower models inside abilities (DanD 3's towerModel IS modded: unlike CreateTowerModel's), the
  comparer's plain-list containers (`$ref` noise).
- Clone side (2026-11-26 (5)): game_data (main.rs) uses game/game_mk.json in single-player non-CHIMPS games when the local profile owns knowledge and game_mk.key lists exactly those items; otherwise tools/assets/build_mk.py (mk_mutate --active + build_game_data, ~25 s, the launcher's python/ or tools/.venv) rebuilds it in the background. upgrade_cost_mk applies upgrades[].mk_cost. The recording harness uses game_mk_all.json when a recording's `# knowledge` masks are non-zero. Flanking Maneuvers (tiers' reload_prio: while the tower targets targetType, rate x (1 - multiplier): P-MKPRIO) and Healthy Bananas (tiers' round_lives: + amount lives each round end) ported. Sell value with knowledge: tiers' sell_transforms (TowerSellModel multipliers) summed into Tower.GetTotalSaleTransforms (TowerSell.TransformSalePerc while charges last; OnSold spends one). pending/mk 25/25 (2026-11-26 (8)): every base tower with all knowledge on (Standard Hard r40; Sub / Buccaneer / Mermonkey on Logs). Bloon models' own mods lists run too: BigBloonSabotage's BloonHealthModModel (Towers.Mods @0x181282400: not a boss: maxHealth - (int)(maxHealth x p), at least 1; MOAB 180, BFB 630, ZOMG 3600, BAD 18000), found by supermonkey_000_mk's MOAB. Game-level knowledge (2026-11-26 (7)): mk_sim now holds every game-level mutator by type (GAME_LEVEL in mk_mutate.py, listed mods too: FlatPackBuildings / FarmSubsidy discounts). Ported in the clone: MoreCash (CalcStartingCash: + addition x the mode's starting-cash multipliers, modes[].cash_start_mult), first-buy / standing discounts (TowerInventory.GetTowerDiscount: every SimTowerDiscount with charges left naming the baseId or useAllHeroes, multipliers and subtractions summed; GetTowerCost: round5((1 - (area + zone + inventory + sim behaviours)) x (scaled cost - subtraction)); a purchase spends a charge), ComeOnEverybody's discount (Primary, while every Primary is tier 3 or 4, none placed counts), free towers (BonusMonkey / BonusGlueGunner, using one drops the other: P-MKFREEX). ManaShield ported (2026-11-26 (9), VERIFIED-DECOMP only: recordings keep lives at 1e6 and don't log the shield; a recorder line on Simulation.set_Shield would check it): StartingShieldModModel (startingShield 25, maxShield 25, a ShieldPerRound 5), Simulation.RoundStart refills by shieldPerRound unless the last round took leak damage (hasTakenLeakDamage, cleared after), capped at maxShield; Simulation.TakeDamage takes leaks off the shield first; Impoppable's RemoveManaShieldModModel (modes[].no_mana_shield) drops it; HUD ShieldDisplay '+N' while above 0. pending/mk_up (upgraded towers 220 / 022 / 202 with all knowledge on, plus *_000_last_mk; Monkey Ace has no Last target, dropped). Acid pools: AcidPool.Process restarts the projectile's age when it pools, so the AgeModel (7 s) still caps knowledge's 11.95 s lifespanIfMisses (alchemist_022 / 202_mk). CrossTheStreams ported (2026-11-26 (10), CrossTheStreamsSimBehavior.Process: every rateFrames of round time, each pair of DartlingGunners with top path >= 4, where their lines cross (eject to eject + (0,1) turned by the rotation x (400 + endPointOffset -2 at tier 4 and 5: P-CTSLEN), blocker-clipped, from GetEjectPosition at the current rotation, no shot needed; FindIntersectionLineLine on both segments) its acid projectile, moved by positionRandomness x NextDouble along NextDouble x 360 (synced random, length draw first); fires only on multiples of rateFrames of round time (rt 60, 150 ...); P-CTSORDER: before the towers turn; recordings dartling_400_400_mk / dartling_500_500_mk (no abilities) both exact. With abilities on (frame 120) knowledge's Emergency Unlock on the Locked Dartlings breaks them: the open Emergency Unlock item). ParagonOfPower: recordings bomb_paragon_mk (a tier-5 Bomb placed at 1500 too) and ninja_paragon_mk (pending/mk_up, 2026-11-27) are exact only WITHOUT its rate buff, so the clone applies none (P-POPOFF; the decompiled CheckBuffs would buff a Paragon while no tier 5 of its base id is placed; why it doesn't show is open). OPEN: sniper_paragon_mk (2026-11-27 numbers: the clone's danger at rt 181 is MOAB 553's (235.47423 - 183.6) / (1077.22 - 183.6) = 0.058050 (Path.MaxDistUntilSpawn / Leak decompiled: same formulas; rate 7.5 x 0.97 = 7.275 both); 412 frames needs > 0.0581818, i.e. +0.12 distance; tried and rejected: recomputing it after a young tower's bloon pass (the Paragon keeps the 5-0-0's object 420, not young), working the reload out on the next frame (fixes 181, then the 593 shot's reload is 325 not 320); GetRate reads PathManager.targets[0] (Map.pathManager +0x60 'targets', TryGetValue key 0) whose Bloon may not be the furthest one) shot 2 at 593 in the game, 594 in the clone (reload after the shot at 181: game 412 frames, clone rate 6.8758593 s = 412.55 -> 413; 7.275 / 1.058063, the game's needs <= 6.875); the factor is LeakDangerAttackSpeed's (leakDanger 1.0; the Paragon's degree is 1, no damage before 60): the clone's danger 0.05806 (furthest bloon's PercThroughMap, P-LEAKDANGER), the game's at least 0.05818 (the shot at 181 pops MOAB 553: 235.47 at 180, 235.995 at 181 in both; the game's danger needs about 0.5 more distance, one more MOAB step; projecting each bloon one step ahead in compute_danger didn't change it); ace_paragon_mk FIXED: ProjectileTrackTargetModModel (@0x1812acdc0) raises the TrackTargetModels under ProjectileModels named by the target, not TrackTargetModels named so (AcceleratedAerodarts 160 -> 192); oracle 296 -> 274 differences. AlternateArcModModel ported (4And4: Triple Shot's every 4th throw 4 darts; recording dart_030_mk exact) although the game's GameModel dump lacks it, so a mod missing from that dump can still act in a match: record before trusting the oracle. PaintStripperModModel ported (VERIFIED-DECOMP @0x1812aaef0: the RemoveBloonModifiersModels under the CamoRemoval / StripExplosion projectiles drop "Ddt" from bloonTagExcludeList; Mortar 0-0-4+'s strip then cleanses DDTs); the game's dump lacks it too, HYPOTHESIS P-MKPAINT that it acts in a match as 4And4 does; a check needs fortified DDTs (late rounds). ColdFrontModModel ported (VERIFIED-DECOMP @0x1812a12c0: a clone of its FreezeModel (1.5 s, 4 layers) on projectiles named ...BallLightningProj; in the game's dump, oracle 294 -> 279); recording druid_400_mk matches to rt 2309, where the game's lightning 1712 (from the tower, pierce 54) ends at 2308 and six pierce-5 BallLightningProj shots come out of its end (two 3-way sets, 54.27 / 174.27 / -65.73) that the clone didn't make: TinyTornadoesModModel (VERIFIED-DECOMP @0x1812b22a0) now ported: a Druid with top path 3+, the projectile of each attack whose name contains "Tornado" gets CreateProjectileOnExpire and CreateProjectileOnExhaustFraction (1, -1, passOnCollidedWith) of the mod's 3-way tiny tornado (middle path 2+: a HeartOfOak copy cleansing regrow) with its EmissionRotationOffProjectileDirection (-120 / 120; the game puts it on the projectile, here in the emissions); not in the game's GameModel dump either (oracle 279 -> 453 from it, as 4And4). druid_400_mk now to rt 2673: OPEN, the clone's ball (2595, at -92.09,15.58 game) bolts at Black 459 the tornado 2984 caught that frame (blown from 204.5 to 173.6, at -129.07,-22.9, 53 away; interval_target's off-track grid square takes it); the game makes no bolt at 2673 nor 2674. TinyTornadoes keys on WEAPON names containing "Tornado" (WeaponModel_Tornado, WeaponModel_SuperstormTornado): druid_500_mk exact. Tier-5 knowledge set pending/mk_t5 (each tower 500 / 050 / 005, all knowledge, 2026-11-27): minor OPEN ones, bloons exact: druid_050_mk FIXED (2026-11-27): rt 421's 47 synced draws are the same values on both sides; the game spends the first 15 on Spirit of the Forest's ring (AddObjectAtPosition) and then the thorns' RandomEmission (24) and Offset (8 Next(0, 1000)), the clone grew the ring after the attacks. The vines now grow before a throw the Druid releases that turn (HYPOTHESIS P-SPIRITRELEASE: the delayed SpawnDart after SpiritOfTheForest's Process; spike_paragon_r40's ring after its attacks still holds), monkeysub_050_mk rt 2205 (one projectile, one frame: the missile Instant 3328, its target 3302 dead since 2195 (PT valid 0), still at its last spot (-26.91, -63.89); at 2205 the Sub's attack takes White 3358 (AT 232 1 3358 0) and the game's P line puts 3328 on the White for that frame only (PT 3328 3358), back at (-26.91, -63.89) at 2206: Instant's Target looks shared with the attack's; the clone shows it at its spawn point (-26.93, -49.31) at 2205; no hit either side). Tried without success: filing a freshly blown bloon at its old segment for that look (then the clone bolts at 2674), the grid cell from cell_pos; it isn't frozen (properties 2). GorgonStormModModel ported (VERIFIED-DECOMP @0x1812a6780: in AbilityModels named ...RocketStorm..., ProjectileModels named ...Blast... get clones of its SlowModel (GorgonStormStun, 0.5 s) and SlowModifierForTagModel (Moabs, 0.1 s); in the game's dump, oracle 453 -> 433); recording dartling_040_mk exact (Rocket Storm only: scenarios take "ability_only", SimRecorder writes `# ability_only` and the harness fires only abilities whose name contains it). EmergencyUnlockModModel.Mutate is the empty stub; the Emergency Unlock ability (EmergencyUnlockModel: swivel x 1.5 for 900 frames, EmergencyUnlockSimBehavior unlocks Locked Dartlings) is now modelled (2026-11-27): EmergencyUnlockSimBehavior.OnActivate (@0x180e70350) puts every Locked / TargetIndependant DartlingGunner of the player on Normal with the EmergencyUnlockMutator for durationFrames (its RotateToPointerModel rates x 1.5, @0x1812835a0; the clone's timed_muts "swivel"); with no cursor yet it keeps aiming at its locked point. Recording dartling_400_unlock_mk exact (cursor inactive all along, so the swivel change isn't exercised). Unported mutators left (mk_mutate 'not ported'): TierFiveCountModModel (MasterDoubleCross: + maxCountAdditive on a GameModel.towerTierRestrictions entry for DartMonkey path 2 tier 5; the base GameModel has no restriction models, TowerInventory.SetTowerTierRestrictions @0x180fac3f0 only fills mode limits, so nothing to raise in Standard), (tier 4/5 abilities, no recording yet); UpgradeCost / SimTowerDiscount / HeroXpInjection / OnMonkeyKnowledgePurchase are handled elsewhere or are profile-side. HeroXPBonus (MonkeysTogetherStrong): Hero.AddXp adds xp x xpBonus, xpBonus starts 1 and HeroXPBonus.OnTowerCreated adds percentMultiplier per created tower with some behaviour (the generic GetBehavior<T>'s T unresolved: Hero most likely); recording quincy_dart_mk: 498.96 -> 523.908 with a Dart Monkey placed too, so heroes only (ported). OPEN: quincy_dart_mk differs from rt 389: the game's knowledge bolt (731) hits Yellow 714 (pierce 4 -> 3), then on the next frame the Green it became for free (H ... 3 stays 3) before Yellow 640 (-> 2); the clone's bolt is a pierce ahead (2 at 389, gone at 391). The knowledge changes on Quincy's bolt are only speed 420 -> 483, rate 0.95 -> 0.88464, range 52 and DamageModifierForTag +1 (Fortified, Ceramic, behaviors[4]); find why that re-hit costs nothing (CollisionChecker / the per-bloon collided list at the faster speed?). Same family: brickell_l10_mk rt 643 (hero knowledge batch, 2026-11-27): her sea-mine blast 712 (knowledge's +1 Moabs / Fortified / Ceramic modifiers) takes Ceramic 354 (2 health) and the three behind; in the game the Ceramic's children are still Blues at 643 and are hit one each by the same blast with no pierce cost, in the clone the whole line is already Red. Damage.Collide (@0x180cb6b50) sums the modifiers' additives (applyOverMaxDamage false: inside DamageModel.CapDamage, true: added after it) and multiplies once; with multipliers 1 that equals the clone's order, so look at how the game passes the extra to the children. Hero knowledge batch (pending/mk_hero, *_l10_mk: each hero's l10_r40 scenario in Standard with all knowledge on): adora, benjamin, dand, ezili, geraldo, jones, obyn, quincy, sauda, silas exact. OPEN: psi_l10_mk bloons and positions exact, only the two ability weapons' slots swapped (game: slot 1 the 120-frame Psychic Blast fired at 400, slot 2 the 47-frame one from 1869; the clone the other way). rosalia_l10_mk: MOAB 528 one health lower from rt 455 (game 115 -> 101 that frame: EnergyProjectile, ScatterExplosion, Explosion), then more; the MOAB pops 13 frames early. EmpoweredHeroes (HeroXpInjectionModModel, levels 2): HeroXpInjection.OnTowerCreated (@0x180e71a90) raises the player's first hero placed by `levels` (Hero.UpgradeToLevel) and adds `amount` xp; now exported in mk_sim and done in place_at_inner (Game.hero_injected), and the exporter's hero_unlock takes that level's model as the start (abilities in it listed with the level-1 attacks). Fixed quincy_dart_mk (Quincy starts at level 3: the 'free re-hit' was a level-3 bolt) and psi_l10 / l20_mk (with the harness's slot remap also used when an ability comes before an attack by unlock level). Level 20 with knowledge (*_l20_mk, 2026-11-27): 10/13 exact (Quincy has no l20 scenario); OPEN: adora_l20_mk rt 983 (tower 1 weapon 0 two throws more in the game by 1001; bloons near 223-233 and three projectiles differ; 2026-11-27: the Ball of Light's Line shot at 983 (game 5160, pierce 11) aims at the same target both sides (game 4598, clone 3069, the clone's line from (-129.18, 58.45) to the target's 982 spot); the game's line also takes Yellows 4746/4803/4974/4860/4917 (-111.88 at 982, -113.55 at 981: they crossed grid column 8 -> 9 at 982), the clone's GetInLine doesn't (their cell_pos is the 981 spot, column 8; the line's points meet only column 9 in row 14), so its pierce reaches the front Yellows. Moab 3848 shares that column-8 bucket (span >= 1). Tried: a bloon one bucket away counting for the line (breaks rt 947). Look at CollisionGrid.GetInLine's bucket walk / which Fill those Yellows were filed by), psi_l20_mk (weapon slots only, as l10), rosalia_l20_mk FIXED (DuplicateProjectilePerEmit copies turn from the shot's stored Direction, not its velocity normalised: one float step at knowledge's speed 345); rosalia_l10_mk FIXED (2026-11-27): Flight Boost ends at rt 1600 and she jumps home; in the game her RosaliaMovement.Process still takes that frame's pursuit step (-55.17 -> -56.18) before FlightBoostAbility.Deactivate starts the jump, so the clone now toggles pursuit off after her movement (HYPOTHESIS P-BOOSTENDORDER); the jump then lands at 1636 and ends at 1656, and her next shot at 1657 matches (attacks are paused through the jump, which is what kept the Black untargeted). FIXED brickell_l10_mk (2026-11-27): a shot without a DamageModel (SeaMineSet, damage 0) took knowledge's +1 Ceramic; the modifiers are only summed in Damage.Collide, so the clone now applies tag modifiers only with a DamageModel. pat_l10_mk FIXED (2026-11-27): the punch at rt 881 is on Rallying Roar's last frame (+2 damage, self, 8 s from 401); in the game Pat's own attacks that frame still have it (punch 6 on Black 1409: TD +11; its AOE 5) and his model is rebuilt after them (weapon 1's rate changes at 881). The clone keeps an ability's temp support on its own tower one frame longer than on others (HYPOTHESIS P-SELFBUFFEND). rosalia_l10_mk now from rt 675: the third shot of a 3-way spread (rotation 162.14655 - 22.5) made at 674 moves 4.381871 a frame in y in the clone, 4.381873 in the game (knowledge's speed 300 -> 345, TravelStrait speed x FRAME_TIME 0.016666668 = 5.7500005; at 300 it was exact), so look at the order of speed, 1/60 and the turned direction for spread shots; bloons from 1660. Level 3 with knowledge (*_l03_mk, 2026-11-27): 14/14 exact. silas_l03_mk fixed: SilasApplyRime is collisionPass 1, so a shot an immune bloon destroys in pass 0's Damage.Collide (Frigid on a White: DestroysProjectilesIfImmune) puts no Rime on it (rt 3219, shot 1907 exhausted on White 1900, which moves on at full speed); the clone drops the Rime from that hit's effects. Combo knowledge set pending/mk_combo (2026-11-28, the combo*_ scenarios with all knowledge, 19): 13/19. FIXED combo2_big_mk: DamageModifierForBloonStateModel.mustBeModified (IsCheckPassed @0x180cb3000: the state's mutator must have mutated the bloon, BehaviorMutator.WasModelMutated): a 0-2-4 Ninja's +4 vs Stun doesn't count a weak stun on a DDT (its slow factor 1). OPEN (projectile positions only, bloons exact): combo3_mortar_heli_mk rt 1189 (a Heli dart 1 ulp in y; the Heli follows the resting cursor at 91.32, 113.40), combo3_druid_spike_mk rt 1590 (one projectile 0.8 off in x), combo3_engineer_sniper_mk rt 1760 (two projectiles ~0.6 off), combo4_beast_mermonkey_mk rt 1404 (projectile 1887, z 120, no weapon fire that frame: the bird's? at -105.35, -22.69 in the game, -63.07, -6.71 in the clone, one frame; 2026-11-28: 1887 is the Mermonkey Trident's on-contact TridentAOE (PO at 1403, PT 1109), made at Bfb 1109's spot, which the Condor (PM 590) snatched that same frame (dist 232.80 -> 157.5 held, at the bird's -105.35, -22.69, z 120): look at which bloon / spot the clone's trident touched that frame); combo4_dartling_sky_mk (bloons from rt 942; first at rt 533: a 2-0-4 pellet (TravelStraitSlowdown, maxDistance 182, the clone's speed 9.338 a frame vs the model's 520 / 60) expires after 20 steps (186.7) in the clone, 21 in the game (its sibling at 8.992 a frame goes at 21 both sides); scaling maxDistance by the speed buff fixes it but breaks 6 dartling recordings (dartling_205_village_r102 ...), reverted; the game's pellets both live one frame longer than the clone's (3682: 21 vs 20 steps, its sibling 3708: 22 vs 21), only with knowledge (the base combo4_dartling_sky matches); lead: the run-time-copy rule (a brewed tower's TravelStraitSlowdownModel.Clone sets maxDistance = lifespanFrames x speedFrames) fits the game's 21 steps, so at rt 513 the game has the Dartling brewed and the clone doesn't: the Alchemist's Berserker Brew is thrown again at 513 (weapon 2: 1, 513), which resets the clone's brew `added` to that frame; keeping the first application for the run-time-copy test changed nothing (still 20 steps), and the run-time copy wouldn't fit both pellets anyway (3682 needs 21 steps at 9.338, 3708 22 at 8.992 against 182)), combo7_ninja_paragon_mk FIXED (projectile FilterMoabModel now exported as require/exclude 'Moabs': the Paragon's sticky bomb flies through its DDT's Ceramic to its lifespan). UI: Geraldo's shop opens only from the TSM theme's ShopButton (TSMThemeGeraldo.OnButtonPress @0x180b91720 toggles TowerSelectionMenu's secondary menu); its close button hides the shop alone. Ability knowledge set pending/mk_ab (2026-11-28, 25 recordings: the tier 4/5 ability towers with all knowledge, ability at 400). FIXED: Pickup.Process's cursor collection (VERIFIED-DECOMP @0x180ccf400 / UpdateInputCursorLocation @0x180ccf840: an active cursor within collectRadius claims a pickup past its delayFrames; it then lerps 0.25 to the point a frame (z too) and is picked up within innerCollectRadius 10 or after maxCollectFrames 120, Pickup..ctor): the recorder's resting cursor collected the Support Chinook's crates (helipilot_040/050_ab_mk); the lives crate is now exported (LivesModel with a PickupModel: cash 0 + lives min/max) and its Lives.Pickup draws NextDouble (get_Amount @0x180ccc140) and adds (int)amount; TargetMoab as an attack's only supplier (OnlyTargetsMoab) targets MOAB-class only (bombshooter_050_ab_mk: MOAB Eliminator with no MOAB throws nothing). OPEN: helipilot_040_ab_mk rt 3585 (the Heli retargets 7707 -> 7061 and turns -111 -> -127 the frame it fires; the dart pair 0.3 off: 7061 is an off-track Green (dist 648.1183 held, x -18.15 at 3584, -19.09 at 3585, y ~12.0); the game's ATP is its 3585 spot (-19.09, 12.01), the clone's throw aims at (-18.76, 12.28), neither frame's spot: look at the off-track target point (Downdraft's blown bloon) for a Heli); monkeyace_040/050_ab_mk one plane position at rt 401 (-140.636 game, -140.823 clone). Tier-4 knowledge set pending/mk_t4 (2026-11-28, 74 recordings: every tower 400 / 040 / 004 with all knowledge, Standard Hard r40): 74/74 exact on the first compare. Knowledge batch 2 (2026-11-27, 20 recordings: churchill / corvus / etienne _l03/_l10/_l20_mk, gwen_l20_mk, {boomerang,bucc,dart,druid,engineer,ice,spike,sub,tack,wizard}_paragon_mk): gwen, churchill_l03 and 7 paragons exact on the first compare. FIXED wizard_paragon_mk: the harness now sets every placed tower's necro_points as the round is set (SimRecorder sets the round after placing: TargetTrack.OnRoundSet), so the 0-0-5's first wave goes at rt 57 off the MOAB's pop. OPEN bucc_paragon_mk: the Paragon's Plane Spawner weapon shows lastEmission 59 at 61 (the 5-0-0's Plane Spawner weapon, the tower's second 'WeaponModel_Weapon', fired at 59) and next throws at 182, 255, 344 (base bucc_paragon_r40: 61 (the old weapon ready that frame, 1 + 60), 181, 273); the clone keys weapon states by (name, occurrence over the whole tower), so the Paragon's (first) gets a fresh state and throws at 61. Tried: occurrence within the Attack (breaks desperado_003/004/032/052, combo4_quincy); only for Paragons, with kept Attacks paused after the first frame (HYPOTHESIS P-KEPTPAUSE): fixes the Plane Spawner to its 3rd throw but makes the base recording's Grapple 'Weapon's (new Attacks, rate 15/4) fire 11 times from 181 (their per-attack keys all ('WeaponModel_Weapon', 1): something else keys on it; looking the model weapon up by state position (the buff-rate loop's name/occurrence lookup) as well doesn't stop it: the Grapples still fire 11 times from 181, the remaining dependency on the key is elsewhere); all reverted. FIXED 2026-11-28 corvus_l20_mk and the l03/l10_mk weapon slots: hero_unlock now has three groups with EmpoweredHeroes (the level-1 model's, the injection jump's, the recorder's jump's), so Soul Harvest (level 3) follows Haunt (level 1). Was: OPEN corvus_l03/l10/l20_mk: weapon slots 0/1 swapped (Haunt vs Soul Harvest, tied at unlock 1 with EmpoweredHeroes; making hero ties attacks-first breaks obyn_l10/l20 and corvus_l20_r80, reverted), and l03's Spirit heads off a little after it pops Red 1407 at rt 3416 (tower 508 at 3418: game -20.191, clone -20.182): the game's Spirit then heads for Red 1453, the clone's for Blue 1481 (same segment 153; at 3416's end 1453 is at 1073.607, 1481 at 1073.5997, after 3417's move 1481 leads), so the clone picks on positions after the move or on another frame (the Spirit's attack stamp is early: those bloons don't move before it); tried GetTarget First by bracket (with and without the seg_dist lag): breaks corvus_l03_r20 at rt 1027 / 357, reverted. Look at SpiritTowerMovement's search timing (last_search / search_frames) around 3416; churchill_l10/l20_mk 3 frames each (l10_mk rt 963 is the base churchill_l10 rt 2588 pattern again: MachineGun 2788 pops Black 2748 to Blue at 962 making sibling 2799; Explosion 2776 hits 2748 at 963 and 2799 only at 964, the clone both at 963. Tried: leaving bloons that haven't run their first Process (pop copies, lineage set) out of the CollisionGrid Fill: churchill_l10_r40 and churchill_l10_mk's bloons become exact, but ninja_004 rt 1677 (an older projectile 1518 hits copy 1565 the frame after it's made) and ~400 others break; so the skip is the new Explosion's, not the grid's. FIXED 2026-11-27 (HYPOTHESIS P-YOUNGBLOON): on a projectile's first pass it skips bloons born after it in the frame it was made (born stamps: Explosion 3908, the MachineGun's copy 3909); churchill_l10_r40 and churchill_l20_mk exact, churchill_l10_mk down to 1 bloon frame. Also, and rt 1307's shell leaves 0.5 deg off: the base (ChurchillBaseRotation) is one 0.5 step ahead since rt 797, where the round's last bloon pops in that frame's collisions and the game's base takes no step (W at 798 still -81.66557) while the clone steps once more then holds; stopping before the step when no bloon is out (any_bloon false) is harmless to Brickell but doesn't help: at that frame (rt 797, offset 14) the clone's base_rotation_step still sees a bloon, so its last bloon dies later in the clone's frame (tower phase?) than in the game's (its collisions); remaining: rt 1307 shell 0.5 deg off, rt 3078 one Green), etienne *_mk the drone issues; dart_paragon_mk: FIXED bloons (2026-11-27): 4And4 (AlternateArcModModel.Mutate) also takes a ParallelEmissionModel (count + increase, field +0x38): the Paragon's every 4th Juggernaut throw is 4 balls (rt 273); left: rt 1379, a 3-ball throw's y 1 ulp off (-24.387455 game, -24.387459 clone). (Before: weapon 0 #24 game 1050 clone 1059, ready at 1050 = 1021 + 29; the game's old Target 12069 at -151.57 is invalid from 1048 and at 1050 it takes Black 12585 (dist 191.41 at 1049, x -142.19, 30 from the Paragon, range 85); the clone finds nothing till 1059 and its throws at 945 / 1021 / 1059 all go to x -151.57: look at segment 27's visibility / why a spot at -151.57 keeps being the target). Not yet: MonkeyMoney (display), bank deposits, camo-on-ability runtime. pending/mk 6/6 (2026-11-26 (6)): ComeOnEverybody (rate x 0.95 on Primary towers while all are below tier 3; the 5% discount when all are tier 3/4 still to do), PreGamePrep (its projectile at the track exit less distFromEdgeOfMap at game start; 2026-11-28: PreGamePrep.OnMatchReady -> Map.GetTrackEndPoints(d, true, true) takes every path but a hidden inactive one, PathBoss and one with an exit router, inactive ones too, at Path.GetEndDistanceExcludeInvulnerable (last on-map cache step not bloonsInvulnerable); map set pending/mk_maps (dart 2-0-5 on every map, all knowledge) found it: Ancient Portal, Bloody Puddles, Dark Dungeons, Adora's Temple...; FIXED 2026-11-28 map_mushroomgrotto_dart_205_mk (line of sight from the weapon's ejectZ, not the ground; full regression unchanged). Was: map_mushroomgrotto_dart_205_mk: throw #10 at rt 1508 in the game (Black 1231 at 484.745 on Path2, (17.24, -32.12); ATR range 83 both sides), 1515 in the clone: Path2's segment 69/70 points are 86.08 / 86.06 from the tower (16, 54) in the clone's frame, past range + 2; the base map recording (range 80) never meets this edge. (the '4 off' table reading was a misreading; look at the tower's attack position and the segment list with a debug print as for Geared)), RecurringRangs (FollowPathModel path by tier ranges); game-level knowledge exported as game.json mk_sim. The stray Boomerangs in recordings (same spot every time: -37.97,-48.13; 11.95,-23.41 on Corvus) were the owner's Verity bot mod (VerityBTD6.dll, a brain on 127.0.0.1:47321) playing along: record.sh now moves every mod but SimRecorder.dll to the game's DisabledMods/ before recording; SimRecorder also ignores the player's placement and hotkeys while recording. Earlier: First Standard + mk recordings (pending/mk: dart_000, tack_200, bomb_002, boomerang_000, ninja_000, ice_000, Hard round 40): 0/6. Found: (1) game-level knowledge the tower dump doesn't cover: PreGamePrep (projectile 409 on the track before any tower: 20 pierce at -16.49,106.99), MoreCash, ManaShield, free towers (BonusMonkey / BonusGlueGunner), SimTowerDiscount first-buy discounts, ComeOnEverybody, CrossTheStreams, ParagonOfPower; (2) placed towers reload faster than the dumped model: Dart 53 frames vs model 55.29, Tack 32 / 33.73, Bomb 83 / 87.3, Boomerang 66 / 69.84, Ice 133 / 139.68, Ninja 36 / 36.08 (about x0.96, QuickHands's 4%, which isn't on those towers' lists; Boomerang / Ice a frame more). NEXT: dump a placed tower's Tower.towerModel against GameModel.GetTowerFromId's.
- NEXT: the dump can't ship (it needs the modded game), so it is the ORACLE: implement each mutator's
  Mutate (decomp) in the extraction pipeline driven by ApplyModModel, until the result equals the
  dump-applied decoded_mk; then the clone loads game_mk.json in Standard modes with knowledge, and
  Standard + mk recordings check the sim.

### DONE (2026-11-20): MOAB Takedown order (was HYPOTHESIS P-TAKEDOWN), shared collision circles by family, angle filters regathered by supports
- MOAB Takedown target order:
  - TargetGrapplable.GetTargets (VERIFIED-DECOMP @0x180de4610): BloonManager.GetTargets First
    within the ability attack's range (exported `takedown.range`; 9999999 on every Buccaneer),
    with FilterBloon (@0x180de4010: Attack.FilterTarget, MOAB-class tag 0x2000, not grappled).
  - Then OrderByDescending(BloonModel.danger), stable. The clone had sorted by RBE; DDT danger
    13 is above ZOMG 12.
  - GrappleEmission.Emit (@0x180c41090) walks that list, skipping what it can't afford.
  - GetHooksRequired (@0x180de40f0): Zomg (0x400) zomgHooksRequired; Bad (0x1000) or Miniboss
    (0x8000) badHooksRequired; else 1. The tag bits are in BloonModel/Tag order (Camo 1 ... Moabs
    0x2000, Boss 0x4000, Miniboss 0x8000).
- CollisionGroupData sharing: probe cg_probe (scenario flag `cgprobe`: "# cg model groupModel
  array data0" lines).
  - Every BloonModel of a baseId shares its CollisionGroupData objects (Fortified, Camo, Glued,
    Shielded); each boss tier has its own.
  - So `kind_rot` (precalculatedOffset = the family's last SetRotation) is keyed by
    `coll_group`.
  - Recording bucc_050_danger_r102 rt 794: a Zomg's frags meet it by the ZomgFortified's 90, not
    its own 37.4.
  - `visible_spot` (GetVisibleTargets' CanHitMoab) now uses `mrot` too (rt 941).
- FilterTargetAngleFilter (Initialise @0x180c76d80, FilterEmission @0x180c76350): a look pushes
  its time / result into the filters on its list.
  - Initialise lists the shareFilterTargets filters already there; UpdatedModel regathers,
    appending.
  - So once any support's mutator has changed the tower (a Radar Scanner village), the lists hold
    each other both ways, for good. New recorder line "FG tower weapon names..." shows the lists.
  - `Buff::touched` sets `Tower.upgraded`.
- DONE: recording bucc_050_danger_r102 (pending/bucc) MATCHES; the rt 1149 DDT hit was the
  spawn order below.

### DONE (2026-11-20): round-102 village batch 4 (3 of 6 fixed to MATCH)
- mortar_205 MATCH (mortar 27):
  - RemoveBloonModifiers.Collide (@0x180cd5820): bloonTagExcludeList / bloonTagExplicitList
    (export `cleanse_exclude` / `cleanse_require`). Shattering Shells leave Zomgs and Bads
    fortified.
  - With no DamageModel, cleanseOnlyIfDamaged's WillDamageBloon test is skipped (the
    StripExplosion).
  - Bloon.UpdatedModel (@0x180fb7b40): a new maxHealth scales health:
    (int)((float)health / old x new).
- desperado_502 MATCH (desperado 35): TheBlazingSun.ProjectilesCreated (@0x180c961a0), at
  stacksToBurn stacks, puts burnBehaviorModel straight on each shot's Target bloon and emits
  burnBehaviorArea at Target.Position through its emission (`blazing_created`; export
  `blazing_burn` / `blazing_area` / `blazing_emission`). This was missing entirely before.
- dartling_502 MATCH (dartling 27): the weapon path's Ray of Doom scan skips `unplaced` bloons,
  like `exhaust_line`. The line walked again after the initial hit doesn't take the new MOABs of
  the BFB it popped.
- DONE (2026-11-20): combo set (pending/combo, round 102, 1800 frames): two villages + Ninja
  2-0-5, Alchemist 4-0-0 + village + Dart 2-0-5, Super 0-4-0 + Village 0-3-0 + Alchemist 4-0-1
  with abilities at 120, Tack 2-0-5 + Village 2-2-0 + Alchemist 4-0-0 + Ice 0-3-0 + Sniper 0-2-3.
  Three matched as recorded; combo_abilities (rt 287) fixed: a brew gone with its last shot is
  off at once, so the tower's later weapons that frame run at the plain rate (the Tech Terror's
  first arm doubled at the brewed rate, its second didn't: `brew_rate` in the weapon loop).
- DONE (2026-11-20): combo batch 2: combo2_two_alch MATCH as recorded; combo2_abilities MATCH
  after (a) RangeMutatorClass's name pairing: the lifespan add comes from the first attack of the
  same name in the unmutated model (Blade Maelstrom's attack is named like the main one: 2 s +
  0.342 x 0.1 = 122 frames) and (b) Turbo Charge off for the weapons in its last frame (as brews).
- DONE (2026-11-20): combo batch 3 (Mortar 2-0-4 + Heli 2-0-3 + Village 2-2-0 + Alchemist 4-0-0;
  Druid 2-0-4 + Spike 2-0-4 + Village 0-2-0 + Farm 2-0-3, abilities; Engineer 2-0-4 + Sniper 2-0-4
  + Village 0-3-0 + Alchemist 4-0-1 + Bomb 2-0-4, abilities), all MATCH after:
  (a) a banana's RandomPosition point is drawn the frame it goes, in the farm's turn (after the
  Spike Factory's reshuffle that frame; farm_004 alone can't tell);
  (b) BeserkerBrewMutator.Mutate (@0x1811bf5d0): set_Rate(rate - rate x rateUp), not rate x
  (1 - rateUp) (a 1.5 s Bomb at 76 frames, not 77): `Buff::brew_up` / `WeaponState::brew_up`;
  (c) MoabShoveMutator.Mutate (@0x18121ff50): Zomg and Ddt take zomgPushSpeedScaleCap even with
  the zone's Zomg filter (`MoabShove::zomg_cap`; a 2-0-3's DDT at x0.75);
  (d) compare: the ability throw pass keyed towers without weapons (a village) too.
- combo batch 4 (pending/combo_open, round 102): fixes so far, all sets still full:
  (a) RateBasedAnimationOffset from the MUTATED model rate, redone as it changes (Dartling 0-0-4's
  guns leave 15 / 26 / 39 frames on under a Jungle Drums village and a brew landing mid-wait);
  (b) a brewed tower's projectile models are run-time copies (TravelStraitSlowdown maxDistance =
  lifespanFrames x speedFrames: a 0-0-4 pellet under a village goes 199.3, not 182).
  OPEN combo4_dartling_sky rt 921 (4 frames): EmitIceShrapnel (count 2, range 300) skips a camo
  DDT at (-100, 40) 52 from the bolt for two Bfbs ~60 away (both shards at -90), yet at rt 1494
  targets another camo DDT; not camo, not path-segment order, not segment distance, not LOS.
  GetTargets(range = model +0x5c, count = +0x60, segments from the BloonManager static at
  +0x48..0x58, camo flag false). Chilled.BloonFilter (@0x180c99ba0): not tag bits 0x1000/0x8000,
  not BloonModel.isImmuneToSlow (+0x93).
  (2026-11-21) Not a plain camo filter: with `!b.camo()` rt 921 matches but rt 1494 breaks.
  There the shards (from ZomgFortified 3854 at (-61.89, -22.9)) go to Bfb 4700 (24.35) and camo
  DDT 7772 (34.85, never decamoed), skipping Bfbs 4847 (24.56) and 4769 (27.72) on the same
  segment as 4700 (all three under IceShardFreeze since 1441). At 920 (from Zomg 627) they go to
  4700 (76.28) and 3854 (78.27), skipping DDT 4631 (72.08). So the pick is not by bloon distance:
  look at BloonManager.GetTargets (@0x180fcacc0: PathManager.GetPathSegmentsInRange(pos, range
  + 40 unless param_7, ...), then the brackets) for the order it hands out (segment point
  distance? one bracket per segment?).
  combo4_quincy: rt 214 FIXED, a hero counts in VagrantWeaponBehavior's tower zone (Quincy +
  village + Alchemist: 3 towers, 22 frames); the first shot is rate-timed (no target: the Zomg's
  circle is behind the entrance trees). rt 1032 FIXED: at the Vigilante recompute a
  non-fixedRange Vagrant weapon counts the bloons of the tower-range attack's zone (the
  shotgun's 36 zone held 1, the 60 one 5: 38 frames as the game's), a fixedRange one and an
  attack at the tower's range keep their own (desperado_032 / 052). Bloons now match all 1800
  frames; OPEN rt 1230: Quincy's L15 LongProjectile arrows (6940 / 6952, made 1218; seek 360
  deg/s, RetargetOnContact distance 54) hit DDT 6477 at 1229 and the game's snap 82.97 -> 95.73
  (12.8 deg in one frame, so a retarget, not the 6 deg/frame seek) toward +x; every bloon within
  54 is already in their hit list (3259, 4284, 4358, 4403, 584 at 1218, 6764 at 1219, 6477 at
  1229), so the clone finds none and keeps 82.97. Find what Retarget aims at then (GetClosestTarget
  ignoring collidedWith? the seek target's circle?): the heading fits neither 6477's centre
  (-2.8 deg) nor its back circle (-4.4 deg) from the shot.
  FIXED 2026-11-21: the retarget is DDT 5322, 74 off; GetClosestTarget's CanHitMoab turns the
  circles by the family's shared rotation (`mrot`), not the bloon's own, so its front circle
  (10.4 ahead, r 19.85) is within 54. rt 1480 FIXED: a berserker brew's pierce goes on every
  projectile (the exploding arrow's Explosion 10 + 3 = 13). combo4_quincy MATCHES (moved to
  pending/combo). OLD NOTES rt 214: Desperado 2-0-4 placed after Quincy / Village 2-2-0 / Alchemist
  4-0-0. (1) Its placement rates 18 / 29 are VagrantWeaponBehavior with 0 towers: 1.2 x 0.85 /
  1.45 / dist 1.5 / standoff 1.6 = 17.6 frames (the clone counts the 2 towers already standing:
  20 / 33), so the zone starts empty; 22 / 33 later. (2) The first throw: game 214, clone 216,
  both weapons; the only bloon is a Zomg 87.5 away, so it is the moment its collision circle
  reaches the 66 range (0.3 apart): the Zomg family's shared rotation (kind_rot) or the circle
  reach, not the rate (an empty-zone start changed nothing).
  DONE combo4_beast_mermonkey MATCH: a TranceBloon projectile takes its attack's FilterOutTag
  tags (a 2-0-4 totem passes a Zomg with pierce unspent and trances the DDT; the 2-0-5 has no
  filter, so its Zomg trances stay); a MermonkeyTrance made after a seeking shot moves its bloon
  after the shot's look (the trident aims at the DDT's spot before that frame's orbit step).
- OPEN combo batch 5 (pending/combo_open):
  combo5_water (Logs: Bucc 2-0-4, Sub 2-0-4, Mermonkey 0-2-4, Village 2-2-0): FIXED rt 739
  (PlacementAreaTypeRangeBuff's RangeMutator @0x181245af0 multiplies range on water: `Buff::
  range_m`, no lifespan stretch; was P-WATERRANGE additive) and rt 958
  (CollideExtraPierceReduction.FilterCollision @0x180c9ca40: without
  destroyProjectileIfPierceNotEnough a tagged bloon is met only while pierce >= extra + 1:
  `pierce_tags_need`; the totem's 2-pierce trance passes a DDT). OPEN rt 769: the Buccaneer
  2-0-4's secondary (FireWhenAlternateWeaponIsReady, fov [90, -90, 19]) fires 2 frames after its
  main's 767 shots; set_FireWeapon (@0x180c77eb0) sets frameOfValidFire = clock + 1 and Process
  (@0x180c77da0) clears it once that is < its frame, so it should lapse at 769. A sim-vs-round
  clock lag would fit here but breaks 6 bucc recordings. The recording's FA lines: the
  secondary's filter looked at 749 (false; 729 before), its next look at 769 (true), and it fired
  then: the main's 767 arming still counted at 769 here, while bucc_010 (main ~846, look true at
  848) shows no fire then (game 1105).
  FIXED 2026-11-21: the arming lasts through main + 2 (Process clears it only once
  frameOfValidFire = time + 1 is below the clock, after the fire check); bucc 36/36 still, and
  combo5_water now MATCHES (moved to pending/combo).
  combo5_status (Ice 2-0-5, Glue 0-2-5, Village 2-2-0, Sniper 0-2-5): DDT 6686 (37 hp) is
  popped at 854 in the game by its MoabDamageOnHit DoT; the game's re-adds at 683 / 734 / 785
  reset the mutator to 57 frames (M add before 6 after 57) but the one at 836 doesn't (before 6
  after 6); the clone refreshes it at 836 (40 left at 853). Mutable.AddMutator (@0x180f34f20):
  with its duration-modifier flag (param 4) the time is (int)(time x the smallest modifier the
  bloon's vtable +0x298 returns, entries with their flag set), at least 1; an existing mutator of
  that id (refresh path, param 8) is reset to ITS OWN initial time (+0x28) only when its time
  left is under that scaled time. So at 836 some modifier on the DDT cut 57 to <= 6: find which
  bloon behaviour / mutator reports duration modifiers (the DDT had Glue, SuperGlue,
  GlueDegradeSplat, then CryoIce / Permafrost; Ice 2-0-5's or Glue 0-2-5's?).
  (2026-11-21) The refreshes per id (M add before / after): Glue 810 is reset at 684 / 735 (759,
  708 left) but not at 786 / 837 (759, 708 kept); GlueDegradeSplat 405 is never reset (354 /
  303 / 252 / 201 kept) while GlueDegradeSplatEffect 405 always is; MoabDamageOnHit 57 is reset at
  684 / 735 / 786, not 837. So the scaling is per mutator, not one bloon-wide factor. The DDT's
  model has no BadImmunity / MinibossImmunity / MutationImunity (the only FilterMutation
  implementers besides Tower's), so look at a mutator-side rule instead (AddMutator's refresh
  path: the existing mutator's own fields, e.g. its initial time +0x28 and a 'dontRefresh' /
  stacking flag on the model) before chasing bloon behaviours.
- combo batch 7 (pending/combo_open): combo7_ninja_paragon rt 332 FIXED (an emitOnDestroy
  explosion off a popped bloon has that bloon in its collidedWith, as the timed splash: the
  Zomg's sticky bomb blast passes its four Bfbs, pierce unspent); OPEN rt 380 (two Ceramics only
  in the game after a long chain of blast / sticky hits at 378). 2026-11-21: the first position diff was
  rt 282 (FIXED: CreateProjectileOnContact.Collide @0x180cc1570 sets its emission's Target to the
  hit bloon, so the Ascended Shadow's seeking Shurikens start on the Zomg they came off, though
  it's in their collidedWith, and turn 1 / 3.48 of the way to it each frame: `contact_seek`).
  Now rt 380: Ceramics 2288 / 2316 at the entrance clamp take 32 (1609) and 27 (1700, M deplete
  5: DepleteMutatorsForNumLayers, down to a 1-hp Yellow), the Explosion 1713 and Shurikens 1724
  then hit the Yellows for nothing, and at the frame's end the recording has them as Ceramics
  with 60 hp at 174.65 (1.05 past the clamp); the clone destroys them. Find what turns a 1-hp
  Yellow back into a full Ceramic (the Ninja paragon? a regrow-like behaviour?). Not reused
  objects: both keep their lineage (2294,1986,1534,581 / 2322,2005,1543,581) through 381, and
  they move 1.05 that frame (a Ceramic's speed), so the bloon really is a 60-hp Ceramic again.
  CORRECTION 2026-11-21: a frame's event lines (HP / H / M / X / R) are written BEFORE its F
  line, its state lines (B / P / W) after: the "380" hits above are frame 381's. So in frame 380
  the game destroys 2270 / 2279 / 2298 / 2307 (three shuriken hits each) and nothing touches
  2288 / 2316; the clone's Shurikens 103 (pierce 4, radius 12) hit them (its 209 / 210). The
  game's Shurikens (1724 / 1768 / 1812 / 1900, from FlashBomb contacts on BFB 575) only ever log
  contacts with 575 (no damage: it's in their collidedWith), never with the Ceramics ~12 away.
  CollideBloon adds one id (the bloon's layer, +0x170) and HaveAlreadyCollidedWithBloonInLineage
  is a plain intersection with the bloon's lineage, so collidedWith doesn't explain it: check
  the clone's Shurikens' positions (103 at (-148.59, 17.50) has no game twin) and the collision
  candidates (grid cells?) next. DONE meanwhile: passOnCollidedWith copies the shot's whole
  collidedWith (CreateProjectileOnContact.Collide @0x180ca2a60: UnionWith on +0x160).
  NARROWED 2026-11-21: ids map by creation order (per FlashBomb: Explosion, then three Shurikens),
  so the clone's Shurikens 103 is the game's 1878, and their hits agree at 377 (BFBs 1528 /
  1537), 378 (three Moabs), 379 (2008); the game's 1878 then hits 2288 / 2316 in frame 381, the
  clone's 103 in frame 380, one frame early. Those two are non-first children made at 378 at dist
  119.5 (BFB 1986's pop) whose first move (379) snapped them to the entrance clamp (173.6): in the
  game they aren't collision candidates in frame 380 (their BloonGrid cell still the pre-snap
  one?) but are in 381 after a normal move. Check how the clone files a bloon whose first move is
  the clamp snap (cell_pos / cell_next at rt 380, grid_hit) against BloonGrid's update in
  Bloon.Move.
  FIXED 2026-11-21 (INFERRED from the recording): the collision grid's bucket index is
  y x width + x with x unclamped, so a bloon filed left of the grid (its spawn spot at -214, the
  grid from -202) sits in the previous row's last cell: the paragon's global Sabotage still
  reaches it, shurikens beside the entrance don't. Now rt 574: ZomgFortified 2971, spawned at
  573, gets Sabotage (M add) that frame in the game and moves at half speed; the clone's
  Sabotage misses it (0.152 vs 0.076 a frame). The paragon's SabotageAttack (rate 1 s, fireWithoutTarget,
  lifespan 1 s of round time) throws match (481 / 541 in the round gap too); its projectile 2957
  (made 541) logs its HP on 2971 in frame 573, the frame 2971 first appears (at its spawn
  distance 133.6, not yet moved). The clone makes the Zomg after that frame's collision pass and
  it is unplaced (no grid cell) in 574's, so its first Sabotage is 575. Find whether the radius
  999 Sabotage collides outside the CollisionChecker grid pass (its own Process, after the
  Spawner) and reaches unplaced bloons, or whether the Spawner runs before the collision pass.
  (2026-11-21) CollisionChecker.Process (@0x180f31590) has no large-radius special case. In this
  recording all 25 round-spawned bloons (all MOAB-class, at their spawn distance 146.1 / 133.6)
  take their first Sabotage hit in the frame they first appear in the B / L lines; popped
  children (390) a frame later. Making the frame's spawns before the collision pass (and
  collidable then) takes this recording to rt 739, but in general it breaks nearly every set
  (boomerang 5/100, ninja 15/35...), so the clone's spawn frame is right for everything else.
  Likely model: the Spawner makes the bloon at the end of frame N-1; the path list (L) and the
  B lines only show it from frame N (Path.Process files it on its first Process), but frame N's
  CollisionGrid.Fill already has it at its spawn spot. Only global projectiles (radius 999)
  can reach bloons behind the entrance, so implement just that: in frame N's collision pass,
  let projectiles with a huge radius meet the bloons the Spawner is about to make this frame
  (or run a small extra pass for them right after emit_frame_spawn), effects and
  DamagePercentOfMax included (Sabotage: 12000 -> 9000 on 2971, slow x0.5).
  FIXED 2026-11-21: it's DamagePercentOfMax.OnBloonSpawned (@0x180cb5d40): a bloon the round
  spawns with the model's tags is collided at once by each projectile with an offscreen-only
  DamagePercentOfMax (offscreenDamageOverride on: + (uint)(maxHealth x 0.25)); `spawn_global_pass`
  runs that collision right after the frame's spawns (`pct_max` exported). Now matches to rt 1202.
  Then FIXED: a carried (wind) bloon moves at its slowed model speed (SlowMutator sets
  BloonModel speed; rt 1203), and an altSpeed ArriveAtTarget shot retimed by OnBloonDestroyEvent
  also re-derives its arrival / expiry frame (rt 1543: 31 frames, not 30). Bloons now exact all
  1800 frames. OPEN rt 1774 (11 position frames): Alchemist potion 13253 released at 1773 for a
  throw begun at 1768 at Ceramic 12361, which left the B lines after 1768 (destroyed during the
  windup; its id stays in the L list); the game's potion expires at age 1 on its start spot
  (XS through ArriveAtTarget.SetTarget @0x180c87ad0: isInitialTargetValid = Target.IsValid
  (@0x180b9bb90: false for a destroyed bloon or one whose object id no longer matches), false ->
  perc = 1, so it arrives / expires at once) and the AcidSplash is made there. The clone flies it to
  the spot (`lost`, recording sky_052 rt 502). Find what differs from sky_052 (that bolt's Target
  replaced by a point when the Black died? the bloon object reused?). Not object reuse: in the clone the dead
  Ceramic's object (130) is still unclaimed at the release. Both cases have the same
  ArriveAtTarget model (altSpeed, expireOnArrival, no keepUpdating) and the attack's Target still
  names the dead bloon (AT lines); the difference seen so far: sky_052's Black died in the frame
  the throw began (its Target made on an already-destroyed bloon), combo7's Ceramic during the
  windup. Next: decompile Weapon.SpawnDart / Emission (what Target the projectile gets when the
  attack's bloon is gone) and Target..ctor(bloon) (what it stores when the bloon is already dead).
  FIXED 2026-11-21: Weapon.Emit (@0x180c4ea20) swaps an invalid Target for storedTargetPosition,
  which Weapon.Process stores at the throw's start only with WeaponModel.storeTargetOnAnimationStart
  (the Skywarden's ArcWeapon alone); any other ArriveAtTarget shot gets an invalid Target, perc 1,
  and expires where it starts (`store_target`). combo7_ninja_paragon MATCHES (pending/combo). combo7_lotus (Lotus Island):
  the Sniper 2-0-5's LeakDangerAttackSpeed (GetRate @0x180c7bd00: rate / (PercThroughMap x
  leakDanger + 1) of the FIRST bloon of a map-level list, map +0x98 -> +0x60) halves its rate at
  120 in the game (4 -> 2 frames) and quarters it at 501; the clone goes 4 -> 1 at 121
  The cause is the danger at Retaliation's activation (scenario ability at 120; Retaliation is
  TurboModel x0.25 for 7 s, ends at 540 in both): game 2 frames = 0.0649 x 0.25 / (perc + 1)
  with perc ~ -0.5 until 501 (then ~0: 1 frame); the clone recomputes then with st.danger 0 (it
  only refreshes danger on shots) and the only listed bloon, Zomg 315 at 25.7 on path 0 (spawn
  58.11, leak 1049.01), gives -0.033 by Path.get_MaxDistUntilSpawn / Leak (@0x180f70c20 /
  0x180f70b10, no routers on Lotus). So the game's PathManager.targets[0] (Process @0x180f6c720,
  FindGlobalBest @0x180f6a7d0 per path, the Path.targets comparers) is another bloon, likely an
  off-map / unlisted one near dist -437: probe it (log targets[0] and its PercThroughMap).
  Also refresh st.danger whenever a leakDanger weapon's rate is recomputed (GetRate reads it
  live), once the right bloon is known.
  UPDATE 2026-11-21: rt 120 FIXED (probe combo7_lotus_pm PMT lines: targets[0] is Zomg 315 at
  -0.0325, the same as the clone; 0.0649 x 0.25 / 0.9675 = 1.007 frames rounds UP to 2 since the
  rate is under 0.1 s; st.danger is now refreshed whenever a leakDanger weapon's rate is
  recomputed). rt 634 FIXED: support reach is the tower's position within the support radius
  (Support.IsInZone @0x180d9e020, distance^2 <= radius^2), no footprint: the Sniper 44.94 from
  the Radar Scanner village (40) has no camo, so it never sees DDT 599. rt 861 FIXED: an acid
  brew's mutator ending is a model change, the Caltrops' TrackTargetSupplier points are remade
  (acid flag + tag mods in the signature). rt 1410 FIXED: AbilityModel.activateOnLivesLost
  (Retaliation): Ability.OnLivesLost (@0x180dfa4b0) activates it when not active (Activate needs
  IsReady): the Sniper goes to 1 frame as a camo Ceramic leaks. rt 753 FIXED: an acid brew's
  DamageModifierForTag models also reach the tower's DamageOverTime models and its effects'
  projectiles (the Master Bomber's sticky tick 3001 on a Zomg, its splash 601 on a
  ZomgFortified); a berserker brew's +1 damage reaches neither (`Buff::acid_mods`). rt 1251
  FIXED: a shot in the frame a brew lands doesn't count against it (the Sniper's acid lasts ten
  shots after rt 1221). combo7_lotus now MATCHES (moved to pending/combo).
- OPEN pending/combo_open/combo2_big rt 200: Ninja 0-2-4's second Caltrops: game at -105.51
  (list made rt 1, first point -102.55 matches), clone at -124.84 (its list remade at rt 2 as the
  later-placed Village 2-2-0's +10% range arrives; without any remake the clone's second point is
  -110.69, also wrong). The game also puts two Caltrops at -125.08 at rt 230. Find when the game
  regenerates the TrackTargetSupplier points (UpdatedModel on a support mutator? the range used)
  and the exact range of the rt 2 list.
  FIXED 2026-11-21 (after combo7_lotus's acid-remake fix the early lists match): rt 407, the
  Ninja's shuriken takes its acid brew's last shot and the Caltrops attack, processed after it
  in that frame, remakes its points then (combo7_lotus: the Caltrops' own last shot, remade the
  next frame). A brew dropped mid-turn refreshes the tower's buffs and its TrackTargetSupplier
  lists before the tower's next attack (`buffs_stale`). combo2_big MATCHES (moved to
  pending/combo).
- OPEN (recordings in research/dumps/recordings, not in sets):
  - sky_205_village_r102: rt 601 FIXED. TravelStraitSlowdownModel.Clone (@0x181202bd0) sets
    maxDistance = lifespanFrames x speedFrames; the village's RangeMutatorClass (@0x18122cb10)
    raises the lifespan 0.19333 -> x1.1 (set_Lifespan: 13 frames), so 97.5, not 90 (slowdown
    now exports the model's lifespan as its 4th value). Only for run-time model copies (paragon /
    DamageBasedAttackSpeed towers, as slow_frames): a village Dartling's pellets keep 130
    (dartling_205_village_r102 rt 33). rt 1054 FIXED: StatePoppedBasedPierce
    (x-x-2+; OnBloonDamaged @0x180d990e0, Process @0x180d99210, PierceMutator.Mutate
    @0x180d92b80): a hit on a bloon with a mutator id containing "Freeze" (IceShardFreeze; not
    the x-x-2 freeze's empty id: sky_025) puts pierce x1.5 on every projectile model of the
    tower (the Chilled shards and FrozenRemains too) for (int)(1 s x 60) round frames; and
    DamageImmunityBypassModel (Damage.Collide @0x180cd5660: the property comes off
    immuneBloonProperties; the bolts' Frozen) so a bolt isn't spent on a frozen bloon. OPEN at
    rt 1240: the game's EmitIceShrapnel comes off the 4th bloon of the bolt's hits (Bfb 616),
    the clone's off the first (607, stage 3 in the clone). Chilled.Collide (@0x180c99c50)
    reads the stage from the ChilledBehavior on the bloon (behaviours +0x768); with the
    mutator but no behaviour it restarts at stage 1. NOT the freeze (tried: 607 frozen from
    the 1178 shards, no change). Look at what 607's two damaging shard hits at 1178 do to its
    ChilledBehavior (the shards' own Chilled? a re-add making a fresh behaviour?).
  - DONE mermonkey_205_village_r102 MATCHES (mermonkey 35): (rt 474) a tranced bloon walking
    back keeps the orbit's z (tower z + 45; MermonkeyTrance.MoveTowardsTarget @0x180fbf090 sets
    x / y only), so move_bloon_track leaves an off-track bloon's height: the Zomg at 45 is behind
    the entrance trees (100) for TrackTarget.IsBloonValid's line test (@0x180cf44e0); (rt 624)
    FilterTowerParentModel (FilterTower @0x180c216a0) keeps the Trance Totem's Conch +3 pierce
    off its own Mermonkey (`Support.not_parent`): tridents of 2, as in every recording.
  - beast_205_village_r102: rt 632 FIXED. The Gyrfalcon's grab (`bird_grab`, Targetting.
    GetTargets) also takes a MOAB-class bloon through CanHitMoab circles within radius + 40: a
    ZomgFortified 68 away. rt 1435 FIXED, now MATCHES (moved to beast): UpdateMovement
    (@0x180dc8130) tests each extra bloon against GetPierceUsage of the TARGET's model (the
    stack copy taken before the loop), then takes off the snatched one's own cost: after three
    Bfbs and a DDT a Zomg is still taken though less is left than its own cost.

### DONE (2026-11-20): round-102 village batch 3 (7 of 8 MATCH)
- MATCH first time: wizard_205, ace_205, spike_502, boomerang_502, dart_205.
- Fixed to MATCH:
  - super_250 (rt 614): the Anti-Bloon faces the middle of its arms' Target.Positions,
    including a MOAB circle's offset (`face_offs`).
  - heli_205, Comanche Commander + village:
    - FollowTouchSetting.Process (@0x180db8c70) calls HeliGroupOffset.Update only while the
      cursor is active and on the map. Before that GetAvailableOffset (@0x18102df90) gives
      (0, 0), so with no cursor the minis stay on the Heli (`touch_group`).
    - MoabShoveZone counts the tower's camo buff.
    - Its GetTarget First takes a segment's bloons in list order, not by how far along
      (`typed_target_from_ex` bracket; INFERRED for GetTarget, Pursuit's GetTargets is
      unchanged).
    - A bloon made the frame it's shoved moves shoved 31 frames' worth (30 moves from the next
      frame).
- New counts: wizard 36, ace 26, spike 29, super 35, heli 27, boomerang 100, dart 72.
- engineer_502_village_r102 (pending/engineer_open):
  - rt 642 FIXED. Tower.AddMutatorIncludeSubTowers (VERIFIED-DECOMP @0x180c0a1c0): a support's
    mutator on a tower also goes on its child towers (TowerManager.GetChildTowers), wherever
    they stand. A sentry 48 from a 0-2-0 village, its Engineer inside, sees and shoots a camo
    DDT (probe engineer_502_rotprobe RP lines: ApplyRotation's target is the DDT's moved spot,
    106.08). Clone: `compute_buffs` merges the parent's supports by id.
  - rt 1256 FIXED: the Engineer aims at DDT 5631's front circle by the family's rotation,
    which ends each frame on the newest mover's (DDT 20, 160.43) in process-list creation order.
    The clone's bloon list is swap-removed, so its last mover was DDT 19 (263.3). A move now
    sets the family's `kind_rot` only if no newer bloon (create_seq) set it this step
    (`kind_rot_cseq`). Probe engineer_502_rotprobe_1258 (RP lines).
  - rt 1602 FIXED (MATCHES now, engineer_open 1/1): Bloon.Process (VERIFIED-DECOMP @0x180fb5be0)
    sends a bloon past leakDistance (distance - radius) or at Path.IsEndOfMap straight to Leaked,
    without SetRotation. DDT 6899 (older than Sentry 7404) leaked at 1602 before the sentry looked,
    so the family's shared circle offsets kept DDT 11834's +x rotation: the throw's Target is the
    back circle (-9.6, 0) at 9227's frame-start spot, aimed from 10 / tan 60 down (heading 24.79).
    The clone set `kind_rot` before its leak test (offset (0.07, -9.6), heading 14.4). Now
    `move_bloon` skips the rotation for a leaking move.
    - Eject geometry, for reference: a Sentry Champion shot appears at tower + (0, -9.89 / tan 60)
      + 8.74 x D in the game's frame (eject (0, 8.74, 9.89)); fits every shot of 7404 exactly.

### DONE (2026-11-20): round-102 village batch 2 (tack 502, alch 502 MATCH; glue fixes)
- New sets: tack 26, alch 35. Glue Gunner 2-0-5 fixes (VERIFIED-DECOMP):
  - SlowForBloon.Collide (@0x180cdd420) has its own Collide: no SlowModifierForTag lifespan
    override, removeMutatorIfNotMatching, chance or Permafrost test (export `for_bloon`).
    Super Glue on a ZOMG 60 frames, not 13.5 s.
  - It tests BloonModel.baseId (+0x30): baseId.Contains(bloonId), or one of bloonIds
    Contains(baseId). Super Glue's Moab / Ddt variant holds a DdtCamo.
  - AddBehaviorToBloon.Collide (@0x180c81390): lifespanFrames x each
    AddBehaviorModifierForTagModel whose tag the bloon has and whose mutatorId equals the
    mutationId (export `ab_mods`, effect `abtb`). Corrosive Glue's dot / splat on MOABs:
    1080 x 0.375 = 405 frames.
  - (BloonModel +0x93 isImmuneToSlow: SlowForBloon.Collide returns at once. The clone has no
    isImmuneToSlow check anywhere yet. OPEN.)
- OPEN pending/glue_open/glue_205_village_r102: bloons and positions match all 1800 frames.
  - From rt 1677 the path list order differs: DDTs 899 and 978 both pop to their CorrosiveDot
    tick, and the game's 899 children come first.
  - The DoT ticks go in DoT-behaviour creation order. Check how the copies' seq is set (game M
    lines: the first copy by id keeps "45" left on every re-add after 1376).
- DONE druid_250_village_r102 MATCHES (druid 35). Lightning bounces (`lightning_phase_one`):
  - Candidates on a segment within range + 40 and MOAB-class go through the real
    Targetting.CanHitMoab circle test: each circle at the family's precalculatedOffset (`mrot`)
    under range + its radius. It was the centre within range + the largest radius. rt 1349:
    Bfbs 107.6 away by their back circles.
  - The bolt's own new Target is the bloon's centre. A split on a MOAB whose segment isn't in
    range carries the reaching circle's offset (rt 652 / 790).
- ninja_502_village_r102 (still pending/ninja_open), fixed so far:
  - TrackTarget's Target is the bloon's centre, never a circle (rt 576: a Seeking Shuriken's
    turn 135.4 / 3.48 to a ZomgFortified's centre).
  - TargetCamo.prioritiseCamo (+0x68; Initialise @0x180dde240 copies the tower's toggle, off
    until the player turns it on): camo priority is `prio_camo && camo_prio`, not `||`
    (rt 620: First takes a Zomg over a camo DDT).
  - `circle_off` turns by the family rotation (`mrot`), like every other CanHitMoab user.
  - rt 1465: the Spawner runs before the towers. Its bloon's SetRotation is what the towers'
    targeting reads that frame: the Grandmaster aims at DDT 5691's back circle by the new DDT's
    90.
    - The projectiles' collisions don't see it: the CollisionChecker comes before the Spawner
      (bucc_050_danger rt 1148).
    - Clone: `spawn_rot`, set where the frame's spawns are queued, read only by `mrot_target`
      in the towers' segment / circle targeting, cleared after `towers_phase`.
  - MATCHES now (ninja 35).
- ice_205_village_r102 MATCHES after these fixes (ice 26).

### DONE (2026-11-20): round-102 village stress batch (5 new recordings, all MATCH)
- New recordings: bomb_502, dartling_205 (Locked), sniper_250 and sub_052 (Logs), each with a
  0-2-0 village at round 102, plus bucc_050_danger. Sets: bomb 35, dartling 26, sniper 35,
  sub 35, bucc 36. Fixes:
  - RangeSupport's MutatorTower stretches the attack's GetDescendant<TravelStraitModel>
    (VERIFIED-DECOMP @0x180d795b0: FUN_1818cec20, depth first).
    - With an instant Sniper bullet, that's the Shrapnel (`sub_life_stretch` in `emit`):
      sniper_250 rt 242, fragments 13 frames.
    - The first weapon's own shot is still stretched where it's fired.
  - The Spawner's bloon is made before the frame's moves. Its SetPath -> SetRotation (Bloon.
    SetRotation @0x180fb6750 always rewrites the shared precalculatedOffset) is overwritten by
    the family's moves that frame.
    - The clone makes spawns after the moves, so `emit_frame_spawn` keeps a family rotation set
      by this step's moves (`kind_rot_moved`).
    - Probe sub_052_village_sr SR lines; sub_052 rt 1696 (Ballistic Missile at DDT 2616's
      front circle by ~0); bucc_050_danger rt 1149.
  - Tried and wrong: keeping the Attack's old bloonTargetOffset while it holds the same bloon
    (sub_052 broke at rt 1455).

### NOTE (2026-11-20): P-HELIREPULSE source found; P-COMANCHE5 comment was stale
- HeliMovement.Attatched (@0x180d2a160) puts a `Zoned<HeliMovement>` behaviour on the heli's
  transform entity (FUN_18195c330 = Entity.AddBehavior<T> then Init @0x18239f1a0).
  - Its arguments: GetRangeDelegate (HeliMovement.GetRange @0x180d2b260), zoneEnter = HeliEnter
    (@0x180d2b600: adds the other heli to heliPositionsInRepulseRange unless it's itself),
    zoneExit = HeliExit (@0x180d2b6b0).
  - The Zoned`1 fields: transform, getRange, zoneEnter, zoneExit, filter, range, inZone, outZone.
  - Its generic Process isn't in methods_live.tsv (a shared instantiation). To finish it, find
    the Zoned<HeliMovement> vtable's Process and port the enter / exit order.
  - The clone's INFERRED rule (each heli checks after its own move, the list used from its next
    move) reproduces heli_005 exactly.
- STAND-IN P-COMANCHE5 in `comanche_defence` was stale: Comanche Commander is ported (heli_005 /
  025 / 205 exact). Comment fixed.

### DONE (2026-11-20): Mark / Trojan cash order (was STAND-IN P-THRIVEORDER)
- DesperadoMark.PreDegrade (VERIFIED-DECOMP @0x180fe5ff0) multiplies the hit's DamageResult cash
  (+0x34, every layer the hit pops) by popCashMultiplier (+0x34), once.
- IncreaseBloonWorthWithTier.Collide (@0x180cc1520) puts a BloonWorthMutator (Mutate
  @0x1811d1d60) on the bloon for one layer. It adds layerNumber x cashPerTier to the bloon
  model's DistributeCashModel.additive (+0x30); a bloon with tag bit 0x20000 also gets
  additionalCash (+0x34) = 0.
- DistributeCash.PostDegrade (@0x180fea0e0) pays ((cash x income) x multiplier + additive) x
  Thrive.
- The clone took both from every popped layer carrying them and added the worth after the
  multiplier. It now reads both from the hit bloon (`damage`, `hit_mark`) and pays
  ((raw x mark x income) x multiplier + (additive + worth)) x Thrive.
- INFERRED: the mark's PreDegrade runs before GiveCashOnPop's (the gold reads the marked cash).
- NOT MODELLED: the 0x20000-tag additionalCash = 0.

### DONE (2026-11-20): Mortar's starting point (was STAND-IN P-CLOSETRACK in init_point); dead P-ACEPATH removed
- TargetSelectedPoint.Initialise (VERIFIED-DECOMP @0x180dec5d0), without startWithClosestTrackPoint:
  only a tower whose baseId is "MortarMonkey" gets a point, Map.GetTrackStartPoint(40)
  (@0x180f5b3a0). That point is on the first path that isn't hidden-and-inactive and has no entry
  router, at spawnDist + 40 via Path.DistanceToPath / DistanceToPoint.
- Every other point tower (Dartling's Locked) has no point until one is set. The clone gave both
  the nearest track point.
- Recording mortar_000_nopoint (pending/mortar, set now 26) MATCHES: a Mortar placed with no point.
- Removed: `closest_track_point` (no callers left) and `pattern_point` (STAND-IN P-ACEPATH, dead
  code).

### DONE (2026-11-20): Paragon power from damage dealt and cash earned (was STAND-IN P-PARAGONPOWER)
- ParagonTower.GetTowerInvestment (VERIFIED-DECOMP @0x180d519f0), per sacrificed tower:
  - [0] = (float)Tower.damageDealt (long, +0x160) / popsOverX + cashEarnedContributionModifier
    (+0x5c, 4) x Tower.cashEarned (float, +0x170) / popsOverX.
  - Below tier 5: [2] = tier sum x nonTier5TowersMultByX, [1] = worth / (paragon cost /
    moneySpentOverX).
  - A tier 5 from the fourth on: [3] = tier5TowersMultByX.
  - The clone used the pop count with no cash; it now uses `damage` and `cash_earned`
    (export: cashEarnedContributionModifier).
- SimRecorder writes `TD tower damageDealt cashEarned` each frame. The harness prints the
  clone's numbers with RRBTD6_REC_TD=1. Recording dart_paragon_dmg_r40 (pending/paragon_dmg):
  the game's 417 / 25 / 1225 at rt 1799 equal the clone's exactly. The degree is 1 either way
  (9 power), so this recording can't show the degree change.
- INFERRED: the tier 5s are counted in placement order.
- DONE P-AIMULP (2026-11-20): a Dart Paragon bought from a 5-0-0 that had turned keeps that
  Tower.Rotation as its ChurchillBaseRotation base. The upgrade keeps the Tower; the clone had
  started the base at 0. The aim origin and target were already right (RP / ATP / ATE recorder
  lines).
  - RotateToTarget.ApplyRotation (@0x180dd7930) stores the aim relative to the tower's rotation,
    and the throw reads tower + (aim - tower). With the base at -44.741474 that's 61.14343, one
    float step off the bare aim.
  - Now `paragon_buy` starts base_rot at the tower's facing with turret_rel 0.
  - Recording dart_paragon_dmg_r40 MATCHES (moved into the dart set: 71).
  - New recorder probe: scenario flag `rotprobe` gives RP / RQ lines, read-only before / after
    ApplyRotation.

### DONE (2026-11-20): placement overlap ported (was STAND-IN P-SUBBLOCK)
Map.CanPlace (@0x180f513d0) checks every tower entity, sub-towers included, skipping one whose footprint
model has doesntBlockTowerPlacement (FootprintModel +0x28; +0x29 ignoresPlacementCheck, +0x2a
ignoresTowerOverlap). Map.OverlapsOtherEntity (@0x180f5d590): the entity's radius (TowerModel +0x40) <= 0 never
blocks; an entity at z >= _DAT_183e4fed8 never blocks; a RectangleFootprintModel (xWidth / yWidth, +0x30 / +0x34)
is an AABB about the entity's position tested against the placing circle; otherwise circle-circle, strict <.
The constant is 250.0. Ported: `foot` (rect, no_block, ignore_overlap) on shop towers and sub-towers
(`place_radius` = TowerModel.radius) and the four circle / AABB cases in `can_place`; so Comanche helis,
Marines, totems and Geraldo's items now block, sentries / drones / planes don't, and Banana Farm (30 x 30),
Heli Pilot (27 x 27), Monkey Ace (28 x 18), Rosalia and Pontoon block as rectangles (test
rectangle_footprint_blocks_its_corners). NOT ported yet: CanPlace's area-height check (area flag +0x6b) and
AirUnitModel.blocksPlacement / blockingRadius (+0x44 / +0x48): an air unit blocks placement within
blockingRadius + the placed radius (<=) of where it flies; only Rosalia's has it (6), and her
RosaliaMovementModel flight isn't modelled yet (hero work); a footprint per upgrade
tier (the base tower's is used). The AABB-circle edge is taken strict as the circles are (INFERRED).

Not worth a stand-in note any more: P-CASHROLL (no CashModel with minimum != maximum exists), P-COMANCHE5
(heli_005, Comanche Commander, MATCHes with the helis compared).

### DONE (2026-11-20): Submerged Sub 5-0-0 exact (was STAND-IN P-SUBMERGE) + ability cooldown speed
New SimRecorder scenario flag `ability_auto` (every frame Activate(false) on each ready ability, `AB` lines;
the harness does the same through `activate_ability`). Recording pending/sub/sub_500_cd (Logs: Sub 5-0-0 set to
Submerge, Boomerang 0-4-0 near and far, abilities auto) MATCH; sub 34/34. What it took:
- Submerge.OnChangeTargetPriority (VERIFIED-DECOMP @0x180d9a610): the "Submerge" target submerges the Sub, any
  other surfaces it: `Game::set_target` (harness, UI, co-op).
- LinkProjectileRadiusToTowerRange.OnRangeChanged (@0x180d34730): the TOWER model's range + offset, not the
  attack's (the submerged attack's range is 2000).
- ProjectileModel.usePointCollisionWithBloons (only the Sub's pulses): the bloon's centre within the radius
  (`point_collision`).
- AddTagToBloon.Collide (@0x180c842c0) + FilterOutTag (@0x180c3f810, BloonModel.HasTag): the reactor pulse tags
  a bloon ReactorDamage for (int)(lifespan x 60) = 16 frames, all layers, and skips tagged bloons
  (`add_tags`, EffectKind::Tag). The exporter reads the lifespan under the `_mutator` key (fields one off).
- Ability cooldown speed: AbilityCooldownScaleSupport's mutator (CooldownMutator.Mutate @0x181171710) adds
  (scale - 1) to AbilityModel.cooldownSpeedScale; Ability.Process takes 1 / (1 - it) a frame. Turbo Charge
  every 2160 frames under Submerge's 1.2 (was 2250). Monkey Village's Primary Mentoring uses the same rule now.
- INFERRED: a tower in range of both Submerge supports gets one (both Boomerangs at 1.25).

### DONE (2026-11-20): Spike Factory Close / Smart / Automatic targeting (were STAND-IN P-CLOSETRACK / P-SMARTTRACK) and the Flagship buff (was STAND-IN P-FLAGSHIP)
New seeded recordings (all MATCH): pending/spike/spike_002_close, spike_002_smart, spike_005_auto (spike 28/28),
pending/bucc/bucc_500_flag (Logs: Flagship, Monkey Ace and Dart Monkey on land, Mermonkey on water; bucc 35/35).
- The attack's TrackTargetSupplier exists whatever target type is selected: its point list is made and shuffled
  (12 Next draws) before the selected supplier's first throw (`track_supply_touch`); that was the whole first diff.
- Close = CloseTargetTrack: the verified track_closest branch (Attack.GetVisibleInRangePathSegment point,
  two jitter draws at throw time).
- Smart = SmartTargetTrack (GeneratePoints @0x180ddcda0, <GetTargets>d__10.MoveNext @0x180df1360, FilterBloon
  @0x180ddcc50, FindSegAlongPath @0x180ddccb0): `smart_track_point`.
- Automatic = AutoTargetTrack (GeneratePoints @0x180db19a0, MoveNext @0x180dbda40, FindSegmentWithFirstBloon
  @0x180db17d0, FindFutureIntersectingSegmentOfFirstBloon @0x180db1470, ConvertToTargetWithRandomOffset
  @0x180db1290): `auto_track_point`. TargetType statics: First +0x18, Last +0x30, Close +0x48, Strong +0x78.
- INFERRED in both: Spawner.GetAllPathsForRound (@0x180f73320: the spawn junction's paths for the round plus
  what follows them) taken as the active paths; only single-path Tutorial recorded. To do: a multi-path map.
- FlagshipAttackSpeedIncrease.CanBuff (@0x180c77f00): amphibious models (areaTypes water + land) only on a water
  area (or with areaType 6); else water-based models (areaTypes has water) or baseId "MonkeyAce" (literal
  0x184f7ad80); nothing else. The old "any tower on water" rule fails bucc_500_flag (the Ace's 45 throws vs 36).
- Still STAND-IN P-CLOSETRACK: `closest_track_point` for the tower's starting `point` (a different use).

### DONE (2026-11-20): Advanced Intel's SharedTowerGrid is stateful (was STAND-IN P-SHARED)
Recording pending/sub/sub_200_sentry (Logs: Sub 2-0-0 on water, Engineer 1-0-0 on land; sub 33/33) MATCH.
- Sub-towers' attacks are in the grid too (no tower filter in Attack.InitTargetPathSegments @0x180daeef0 or
  SharedTowerGrid.TowerPathSegmentsChanged @0x180f28f70; sentries have addsToSharedGrid): the Sub fires at
  rt 2051 at a bloon only a sentry reaches.
- Entries are {segment record (segment, inRange, canSeeCamo, line of sight), tower model name}. A changed list
  first removes EVERY entry on the old list's segments with an equal record and the same name, then adds;
  Attack.OnDestroy (@0x180daf600) -> TowerPathSegmentsRemoved (@0x180f295a0) removes the same way. So an
  expiring sentry erases its same-named siblings' entries on its segments (rt 3540: the Sub takes Pink 1125,
  not the Black on a segment only an older sentry still covered). `shared_grid_update` keeps the grid
  (lists recomputed when an attack's position / range / camo / model change).

### DONE (2026-11-20): Necromancer undead start through Path.DistanceToPath (was STAND-IN P-NECROPATH); P-TRACKTRAVEL verified
- NecromancerEmission.Emit (VERIFIED-DECOMP @0x180c66360): `path` (+0xb0) is the target segment's path at the
  start of each Emit; each undead's distance (the segment centre, less Next(maxPathRandomRange) + half when the
  player didn't choose the segment) goes through Path.DistanceToPath on it, the returned path REPLACING the
  emission's (kept for the next undead in that Emit), then Path.DistanceToPointSTL there. The clone clamped to
  the one path. The router chain is now one function, `distance_to_path` (shared with TravelAlongPath.Process).
- TravelAlongPathModel.ctor (VERIFIED-DECOMP @0x181202680): speedFrames = speed x 0.016666668f (literal
  0x183e4fca0), lifespanFrames = (int)(lifespan x 60f) (`TrackTravel::speed_frames` / `lifespan_frames`).
- Full regression: every set full. Not exercised by a recording yet: undead past a path's end on a multi-path map.

### DONE (2026-11-19): Sauda's Sword Charge from the decomp (was OPEN P-SWORDCHARGE) + TravelAlongPath path chain
VERIFIED-DECOMP. The clone sent one track projectile per track at once from its end, with no active state.
- SwordCharge (Initialise @0x180e5b720, Activate = StartCharge @0x180e5a0c0 / @0x180e5c2c0, Process
  @0x180e5bcc0, CreateBaseProjectiles @0x180e5a300, CreateProjectile @0x180e5a790, HideTower @0x180e5b130,
  Finish @0x180e5ab90, OnProjectilePathChanged @0x180e5b950, CanUseAbility @0x180e5a0d0, IsActive
  @0x180e5b930). StartCharge: rounds not active -> isPendingStart; else isActive, HideTower (shares
  `leap_paused`: the two abilities refuse each other), initialDelayFrames (30) -> initialDelayEndsAt.
  Process (`charge_step`, after `leap_step`): pending starts once rounds are active; at initialDelayEndsAt
  CreateBaseProjectiles; with every listed projectile gone ++currentIteration, below `iterations`
  (1 / 2 at Sauda 14+ / 3 at 20) another round, else abilityEndsAt = now + endDelayFrames (30) -> Finish
  (attacks back, currentIteration 0). Destroyed projectiles leave the list at the end of Process.
- CreateBaseProjectiles: every PathManager.GetValidExitPaths path (MoveNext @0x180f78680: isActive and
  leakDist != -1) gets one projectile at its leakDist (the clone started at the track's end point).
- OnProjectilePathChanged (the projectile's TravelAlongPath.OnPathChangedCallback): if the OLD path has an
  entry router, each of that router's paths (Splitter.get_Paths, slot 10) other than old / new gets a
  projectile at its totalPathLength (`charge_events`, run right after the projectile's Process).
- TravelAlongPath.Process (@0x180cf57c0), every track projectile (Necromancer undead too): distance
  +- speedFrames, Path.DistanceToPath (@0x180f6df20: chained through the ORIGINAL path's exit / entry
  router with Splitter.Rout, slot 8, the bloons' round-robin `routs`; clamped without one), then
  IsStartOfMap / IsEndOfMap (@0x180f6fb70 / @0x180f6f8d0, inclusive false per the disasm: no router on
  the new path and the distance EXACTLY 0 / totalPathLength / spawnDist / leakDist) -> destroyed where it
  is (no last move); else Position = the path point. P-TRACKTRAVEL since VERIFIED (2026-11-20, below).
- Exporter `track_charge` = {projectile, initial, end, iterations}. Test sauda_abilities checks the delay,
  leakDist start, end delay, Finish and the mutual refusal.
- No Sauda recording yet: a hero set (Sauda 3 / 14 / 20 with Sword Charge at a fixed frame) would confirm
  the frame timing; multi-path maps (Haunted, Spillway) would exercise the router branch.

### DONE (2026-11-19): Sauda's Leaping Sword from the decomp (was STAND-IN P-LEAP)
VERIFIED-DECOMP (LeapingSword: Activate @0x180e37bb0, CanUseAbility @0x180e37c60, GetTarget @0x180e38600,
StartJumpTo @0x180e39ff0, HideTower @0x180e38a00, Process @0x180e39a10, Land @0x180e39230, Finish @0x180e38070,
IsActive @0x180e39210). The clone dropped one impact on the furthest bloon after landDelay. Now:
- GetTarget: BloonFilter <GetTarget>b__14_0 (position inside worldX/Y min..max). TargetType other than Strong:
  BloonManager.GetTarget(the tower's targetType, range 99999 (literal 0x47c34f80), from the tower). Strong
  (TargetType static +0x78): GetTargets(First, 99999, 999999999) then MaxOrDefaultBy(bloonModel.danger)
  (@0x1818ba140: replaced only on a strictly greater key). INFERRED: the First order as typed_target_from
  ranks it (carried bloons last). CanUseAbility: not pending, finishAt -1, a target, and no ability whose
  name holds "SwordCharge" active (SwordCharge.IsActive, since ported).
- Activate: tower rotation 0 (CommonBehaviorProxy.set_Rotation), StartJumpTo(bloon position, bloon): put off
  while rounds aren't active (isPendingStart); else landAt = now + landDelayFrames (30), finishAt = now +
  timeUntilFinishFrames (90), HideTower (every Attack's pauseCount + 1, displays scaled to 0: `leap_paused`,
  main.rs hides the tower).
- Process (`leap_step`, after the towers with the other ability behaviours): the spot follows the bloon while
  it lives; at landAt Land emits impactProjectileModel then dotProjectileModel through the
  singleEmissionModel's emission at the spot, rotation 0; at finishAt Finish (pauseCount - 1, displays back).
- Exporter `leap` = {projectile, dot, land, finish} (frames as LeapingSwordModel's ctor: (int)(x * 60f)).
  Test sauda_abilities checks landAt / finishAt and the pause. Display only, not drawn yet: the landing
  effect (effectAtTarget / impactEffectModel) and finishingEffectModel at createFinishingEffectAt.
- No Sauda recording yet: a hero recording set (Sauda 10 / 20 with the ability at a fixed frame) would
  confirm the landing frame against the game's projectiles.
- P-SWORDCHARGE DONE (above).

### DONE (2026-11-19): CollectCashZone exact (Banana Farm x-x-5, Banana Farmer; was HYPOTHESIS P-COLLECT)
VERIFIED-DECOMP. The clone collected a landed banana within the zone's radius at the start of the frame.
CollectCashZone.Process (@0x180d09440) runs in its tower's turn (towers_phase, `collect_zone_step`):
- collectPoint = the tower's Position; over the Pickup factory (CheckDestroyedEnumerable): skip unless
  PickupModel.isCamoPickup == onlyAttractsCamo; with minEmitWaitTimeFrames >= 1, skip while made under that
  many frames ago; skip another owner's (co-op), foundPoint (cursor) or farmerPickup ones; skip while
  (float)(frame - made) < PickupModel.delayFrames (a float, (float)(int)(delay x 60), ctor @0x1811e9fa0:
  crates 60 / 30); skip one emitted by a tower whose baseId equals towerFilter (always "").
- offset = collectPoint - Position (2D): |offset| < collectRange (10) -> PlayAnimation, Projectile.Pickup
  (@0x180c8dd20, the sum of its behaviours' Pickup; Cash.Pickup @0x180c99510 pays and returns RollAmount)
  added to the ZONE tower's cashEarned too (the farm's own share as before); BananaPeelLimitProjectile
  counts (no zone tower has one). Else within the attract radius (TowerModel.range with useTowerRange: all
  16 models; attractRange otherwise): Pickup.StartFarmerPickup (farmerPickup = 1, @0x180ccf830), its
  FollowPath / ArriveAtTarget (arrivedAtTarget) / ScaleProjectile completed and paused, Position =
  Vector3.Lerp(Position, collectPoint, lerpMultiplier). In-flight bananas are pulled in too.
- Pickup.Process (@0x180ccf400) clears farmerPickup in the projectile's own Process (a banana pulled on
  the frame it was made skips the next frame's zones: its first Process comes after them).
- Exporter: tier `collect_zone` is now {attract, collect, lerp, use_range, camo, wait, filter}; cash
  `pickup_delay`, `pickup_camo`. Projectile `farmer_pickup`, `made_at`. Test
  wall_street_pulls_bananas_in_and_collects_them. No recording has a zone tower (CHIMPS has no bananas);
  a Standard-mode farm_std recording with a 0-0-5 beside a farm would confirm the frame timing.
- P-TEMPLESTAT closed (comment only): ReloadTimeTowerMutator's Mutate (@0x180c225f0) walks every WeaponModel
  descendant (GetDescendants) with rate - rate x multiplier; Sun Temple 4xx / 5xx models have no ability or
  sub-tower, so that is the clone's attack-weapon loop.
- Still STAND-IN: ScaleProjectileModel's pop-in scale (visual, not modelled), and the cursor pickup
  (`collect_cash`: instant within a quarter of collectRadius). NEXT (read, not ported: needs main.rs,
  which the visuals session was editing): Pickup.Process (@0x180ccf400), in the projectile's Process, only
  with an InputManager: when InputManager.cursorActive (+0x78; main.rs sets `Game.cursor` exactly then),
  UpdateInputCursorLocation(cursorLocation +0x70) (@0x180ccf840): not for isCamoPickup; not while
  (float)(frame - CreatedAt) < delayFrames; if |cursor - Position| (2D) < collectRadius: collectPoint =
  cursor (z 0), foundPoint = true (sticky). Then farmerPickup = false; if foundPoint: ++currentCollectFrames;
  |collectPoint - Position| < innerCollectRadius (10.0, ctor @0x180ccfa90) or currentCollectFrames >=
  maxCollectFrames (120) -> ICommonBehaviorProxy.Pickup(null) (Cash.Pickup pays, destroys); else Position
  = Vector3.Lerp(Position, collectPoint, 0.25) (literal 0x183e4fd18). So the banana flies to the cursor
  spot over a few frames. Port: run it in the projectile pass from `Game.cursor`, drop main.rs's direct
  `collect_cash(mouse_world)`; co-op's Action::Collect and the RRBTD6_COLLECT autotest still need a path.
- Note: compact_json.py over local_extracted compacted 6984 other files too (values unchanged).

### DONE (2026-11-19): Total Transformation, Fan Club and Biohack tower selection from the disasm (was HYPOTHESIS P-MORPH, STAND-IN P-BIOHACK)
VERIFIED-DISASM. The clone took Total Transformation's towers within the Alchemist's range, and Fan Club's
from every tower on the map with an unstable List.Sort. Both call TowerManager.GetClosestTowers/4
(@0x180c28d60; Total Transformation through the 3-argument overload @0x180c29140) with range 99999.0
(literal 0x183e4fe00), which it squares only when below 99999: so DistanceSquared (f32) < 99999, about 316
units, inserted after every equal or smaller distance (stable, tower order).
- MorphTower.FinishActivation (@0x180e3f240, mutateAll): skips the Alchemist itself, destroyed towers, a Hero,
  TowerModel.tier > maxTier (paragons are tier 6), worth > maxCost (9999999 everywhere; exported as
  `max_cost`, serde default), IsSuspended, ignoreTowerForSelection, IsMutatedBy an ignoreWithMutators id
  (<FinishActivation>b__0 @0x180e43ee0 -> Mutable.IsMutatedBy; "MonkeyFanClub" / "MonkeyFanClubPlasma",
  MonkeyFanClub.Initialise @0x180e3dd50 names a fan's mutator Plasma iff immuneBloonProperties & 8), then
  takes it iff affectList.Contains(baseId) (String.Contains on the whole comma list) until maxTowers.
  No sub-tower / hero / power TowerModel has a baseId inside any affectList (checked over every model).
- HYPOTHESIS P-MORPHAGAIN (narrow): a still-transformed tower (TransformedBaseMonkey: baseId Alchemist, tier 0)
  would be picked again; the clone skips it. Unreachable in normal play (cooldown 40 s > lifespan 20 s, one
  x-5-x Alchemist); the double TimedMutator that AddMutator would leave isn't traced.
- MonkeyFanClub.Activate (@0x180e3d400; same code as the old build's @0xe5bf10): the GetClosestTowers list,
  then Enumerable.OrderBy (stable) on <Activate>b__11_0 (@0x180e3e5e0): a Plasma club keys 2 for a tower
  with "MonkeyFanClubPlasma", else 1 with "MonkeyFanClub", else 0; the plain club 1 with "MonkeyFanClub",
  else 0 (towers not yet fans first). ignoreWithMutators is "morph_mutator" (a transformed tower's baseId is
  Alchemist, so the baseId test already drops it).
- Biohack.Activate (@0x180e16da0): GetClosestTowers(position, affectedCount, FilterTower) (same reach, the
  filter before the distance, list cut to affectedCount). Biohack.FilterTower (@0x180e17400): not the hero
  itself, not isSubTower / isParagon / a power tower, not IsMutatedBy its DamageMutator or BehaviorMutator
  (`Tower::biohacked`, the longer of lifespan and lifespan + GetShutOffFrames), and no baseId on filterTowers
  (BananaFarm, MonkeyAcademy, MonkeyVillage, NaturesWardTotem, BananaFarmer, Pontoon, PortableLake, Benjamin,
  TechBot, EnergisingTotem) except "MonkeyVillage" with a top path of 5. Other heroes are NOT refused (the
  clone refused every hero). Both mutators go through AddMutatorIncludeSubTowers (child towers too). Exporter
  biohack `filter`, `shutoff` (GetShutOffFrames @0x1812721d0: the first DelayedShutoffModel's
  shutoffTimeFrames, 120; None without behaviors). STAND-IN P-BIOHACK left (narrowed): the shut-off itself,
  DelayedShutoff.Process (@0x180d1c1d0: after delayFrames from Attatched's startedAt, AddMutatorIncludeSubTowers
  of ShutoffMutator for shutoffTimeFrames; Mutate -> BehaviorMutator.StunTower @0x180f30510, which rewrites the
  tower model) isn't modelled: needs the tower stun ported (no clone support yet; candidate next item).
- Local game.json regenerated with build_game_data.py and re-compacted (only the new fields differ).
- Tests: total_transformation_morphs_nearby_towers (Alchemist in a corner: a Dart 290..315 away is taken, one over 318 isn't); hero_barrage_and_biohack (a Banana Farm is filtered out).

### DONE (2026-11-19): Monkey City free Dart Monkeys exact (was HYPOTHESIS P-FREEDART) + crit text spot (P-CRITTEXT)
VERIFIED-DECOMP. The clone gave one free Dart a round (unused ones lost) at cost x MonkeyCityModel.multiplier.
- MonkeyCity.OnRoundPassed (@0x180d3dc70, OnEarlyRoundEnd delegate): ++roundCount (+0x70); from
  roundsTillMultiplier (1) on, unless IsSuspended: TowerInventory.AddFreeTowers(towerId, 1, "") (@0x180fa8fc0:
  freeTowers list, an entry with the same towerId / upgrades / flag gets += count, else appended; game mode 13
  goes to the Rogue insta inventory instead). OnDestroy resets roundCount; the free towers stay.
- TowerManager.GetTowerCost (@0x180c2a420): IsFreeTowerAvailable (GetFreeTowerCount @0x180fa9ce0: sum of
  matching counts) -> UseFreeTowerCharge (@0x180fac840: first matching entry with count >= 1, -1) and cost 0.
  TowerInventory.GetTowerCost (@0x180faa0a0, the shown price) returns 0 too. multiplier is read by nothing.
- Clone: Game::free_towers, Tower::city_rounds, monkey_city_round_end (after Bank.PayInterest), place_cost 0
  while free_tower_count > 0, place spends one. Exporter free_tower `rounds`. Test monkey_city_free_darts_accumulate.
- P-CRITTEXT VERIFIED: ShowTextOnHit.Collide (@0x180cdb530) shows nothing while text is "" (all 50 models);
  CritMultiplier.GetProjectile (@0x180c71010) sets every ShowTextOnHitModel.text to "Crit" on a crit only.
  The text sits at the projectile's Position (useTowerPosition false everywhere): the clone used the bloon's.
- NEXT candidates (remaining HYPOTHESIS / STAND-IN tags): `grep -n "HYPOTHESIS\|STAND-IN" renderer/src/game.rs`
  (169 at this point); e.g. P-THRIVEORDER, P-BIOHACK's shut-off (P-SWORDCHARGE, P-COLLECT, P-TEMPLESTAT, P-LEAP done, above).
- P-COLLECT first read (since PORTED, see the DONE entry above; game.rs collect_zones collects a landed banana at once): CollectCashZone.Process
  (@0x180d09440, ~370 lines): skipped while the tower IsSuspended; collectPoint = the tower's position; per cash
  projectile of the same owner (onlyAttractsCamo +0x44 must equal the projectile model's +0x3c; minEmitWaitTimeFrames
  +0x4c against the projectile's creation frame +0xb4; towerFilter +0x38 against its emitting tower's baseId):
  offset = collectPoint - position (2D); attract radius = useTowerRange (+0x40) ? TowerModel.range : attractRange
  (+0x28); within collectRange (+0x2c, 10): PlayAnimation, the projectile's collect vfunc (0x848) -> tower
  cashEarned (+0x170) += and a count; else within attract radius: FollowPath / ScaleProjectile completed and the
  position = Vector3.Lerp(position, collectPoint, lerpMultiplier +0x30) each frame. Models: 20 (attractRange
  60..9999999, lerp 0.25..0.4, camo ones 0.03 with minEmitWaitTime 0.6). A Standard-mode farm recording with a
  Marketplace / Banana Central would check the timing (farm_std is the set).

### DONE (2026-11-19): Sun Temple sacrifice selection exact (was HYPOTHESIS P-TEMPLE / P-TEMPLEWIND)
VERIFIED-DECOMP. The clone skipped every other Super Monkey, every sub-tower and every deck tower, counted
the edge of the range in, and applied every set whose worth reached a cost. The game:
- MonkeyTemple.StartSacrifice (@0x180d43510): TowerManager.GetTowersInRange(position, TowerModel.range;
  a TowerRadius behaviour's range would replace it, none on a temple) = `<GetTowersInRange>d__31` (dist^2 <
  range^2, strict, tower order). Skipped: the temple itself; a Hero (only lifted by heroOverlapYAdjustment,
  display); isSubTower with _name containing "Phoenix" or an AirUnit in its dependants; isPowerTower
  (powerName != null), isParagon, ignoreTowerForSelection, isGeraldoItem (geraldoItemName != null); a Beast
  Handler pet; Tower.isBeingRedeployed (+0x197) / IsSuspended (+0xbc, CommonBehaviorProxy order after
  PlayerOwnerId +0xb8); a tower whose createdAreas hold the temple's areaPlacedOn (the Flagship it stands on);
  baseId "TranceTotem" (literal 0x184f884c0). Everything else goes, other Super Monkeys and sub-towers
  (Sentries, Marines, mini Sun Avatars, totems) included.
- worth[GameModel.GetTowerFromId(baseId).towerSet (else the model's)] += Tower.worth (f32 Dictionary,
  first-seen order); selectedTowers = OrderByDescending(value) (stable), the first
  MonkeyTempleModel.towerGroupCount (+0x28: Sun Temple 3, True Sun God 4). Destroyed (SortTowersForSacrifice,
  TowerSacrificed, Simulation.DestroyTower), then ActOnSacrifice (@0x180d3e140): a group applies iff its set is
  in selectedTowers and GetTowerSetWorth >= (float)cost; CheckTempleUnderLevel.Evaluate (@0x180c1ce10):
  templeType == the temple's templeId (true for all 215 in the data), ContainsTowerSet, worth < (float)cost.
  checkForThereCanOnlyBeOne (+0x70, the Vengeful / SacrificeBatmanAndRoboCop branch) is false in all 10 models.
- WindChanceTowerMutator.Mutator.Mutate (@0x180c223c0, token 0x600212d; nested-type tokens follow the outer
  type's): GetDescendants<WindModel> chance += windChance, unclamped (the clone clamped at 1; the roll is
  `<= chance`, so the same result).
- Exporter: tier `no_sacrifice` (the model flags), temple `group_count`; local game.json regenerated (content
  identical apart from the two new fields; re-compacted). Test sun_temple_keeps_three_richest_sets.
- P-TEMPLESTAT left as is (mutatorsToApply shows no id dedupe; super recordings cover the stacking).
- Not changed (still as before, unverified): a sacrificed tower's sub-towers out of range are removed with it
  (DestroyTower -> Tower.OnExpire; per-behaviour expiry not traced). Not reached by any recording (CHIMPS
  super set unchanged 34/34): a Sun Temple recording with 4 sets in range would show the top-3 cut.

### DONE (2026-11-19): Trade Empire exact (was HYPOTHESIS / STAND-IN P-TRADEEMPIRE)
VERIFIED-DECOMP / DISASM. The clone paid one lump at round end (per other merchant ship x 10 + Favored Trades x
20, one Trade Empire only) and gave every merchant ship the damage buffs. The game (Game::trade_empire_mutators):
- TradeEmpireBuff.Process (@0x180da8e70) redoes UpdateMutators when the counts of non-suspended Trade Empires,
  Merchantmen (MerchantShip, TowerModel.tiers[2] == 3) or Favored Trades (== 4) change. The lambdas are
  `<>c` methods named by token (current build: b__8_0..2 @0x180dc01a0.., b__9_0..3 @0x180dc0310..; the
  methods-*.jsonl VAs are from an older build: list nested types by token next to the outer type's).
  type_usage.py names the generic MethodRefs: FactoryFactory.GetUncast<MerchantShip>, Where,
  OrderByDescending (key tiers[2]), Take, Count.
- UpdateMutators (@0x180da9760): remove its mutatorId from every MerchantShip and TradeEmpireBuff tower;
  n = GetMatchingTradeEmpireCount (same mutatorId, not suspended); taken = MerchantShips not suspended,
  OrderByDescending(tiers[2]).Take(maxMerchantmanCapBonus x n); cashBonus = (taken with tier 3) x
  cashPerRoundPerMechantship + (tier 4) x cashPerRoundPerFavouredTrades (f32); each taken ship gets
  TradeEmpireBuffMutator(cashBonus, damage, ceramic, moab, indicator, stacks = taken count; priority 1,
  unique). Mutate (@0x180dbacf0): PerRoundCashBonusTowerModel.cashPerRound += cashBonus (EVERY taken ship
  gets the whole bonus), DamageModel.damage += damageBuff, each ProjectileModel gets DamageModifierForTag
  Ceramic / Moabs (x1 + buff). The Trade Empire itself isn't a MerchantShip (its own 800 only).
  mutatorId "TradeEmpire" vs the Paragon's "TradeEmpireParagon": separate groups that stack.
- PerRoundCashBonusTower.OnRoundComplete (@0x180d5a0a0): (round + 1) x cashRoundBonusMultiplier (0 in every
  model) + cashPerRound, f32. CHIMPS (@0x1811189b0) zeroes cashPerRound and cashRoundBonusMultiplier and
  TradeEmpire's per-Merchantman cash ONLY: a CHIMPS Favored Trades taken by a Trade Empire pays 20 x
  (Favored Trades taken) a round. MonkeyCityIncomeSupport's incomeModifier is 0 in CHIMPS (`income_n`).
- HYPOTHESIS P-TECITY: on a ship that also has Monkey City's mutator (both priority 1), the clone applies
  Trade Empire's first ((cashPerRound + bonus) x multiplier). Mutable.ApplyMutation runs the list from index
  0; the real order is the ship's SortedInsert history (not modelled for towers). INFERRED: Factory order is
  tower order (only matters for equal tiers past the cap). Not reached by any recording (CHIMPS Favored
  Trades + Trade Empire would show it: a candidate for a bucc recording). Test buccaneer_trade (230 / 530 /
  800, icon stacks 2). Exporter: trade_empire id, icon, buff_name, buff_max (local game.json patched).

### DONE (2026-11-19): GiveCashOnPop exact (Lead to Gold, Rubber to Gold; was HYPOTHESIS P-LEADGOLD)
VERIFIED-DECOMP. The clone paid Lead to Gold's flat 50 when a projectile carrying it popped a Lead, and
Rubber to Gold as a x2 pop-cash multiplier on a "mark" effect (which also shadowed a Desperado mark's
damage multiplier when both were on a bloon). The game:
- AddBehaviorToBloonModel (collisionPass -1, before the damage) puts GiveCashOnPopModel on the bloon:
  Lead to Gold through `filters` (FilterWithTag Lead), lifespan -1 (stays), layers 1, isUnique; Rubber to
  Gold no filter, 14 s, layers 9999999. Exported as bloon effect kind "gold" (mult = flatCashAmount,
  damage = cashMultiplier, fx = text effect + lifespan, tags); clone EffectKind::Gold.
- Bloon.Degrade (@0x180fb1ad0; RecieveDamage calls it only when the damage reaches the health) runs every
  behaviour's PreDegrade (IBloonBehavior slot 5) before OnBloonDegrade / SpawnChildren, then PostDegrade
  (DistributeCash). GiveCashOnPop.PreDegrade (@0x180ff00e0): return when DamageResult.cash (+0x34) and
  flatCashAmount are both 0; GetTower (@0x1811511d0: the factory's tower with the tracked id, else return:
  a sold tower pays nothing); Simulation.AddCash((float)nonRegrowLayers (+0x30) x
  GetIncomeMultiplierForRound(spawnRound) x cashMultiplier + flat) at once (not staged); a "${0}" text
  effect of AddCash's result (@0x180b43190: 0 when the amount isn't > 0) when assetId is set.
- nonRegrowLayers (GetNonRegrowLayersForLayers @0x180fc7ab0): 1 + layerCountOffset per popped layer with
  layerNumber <= lowestLayerNumber or alwaysRecordsDamage (only boss minions). Clone `hit_layers`
  (held bloons' unmade children counted by the same lowest != 0 rule as their cash, `tree_layers`).
- Clone: Game::damage (top hit) collects the bloon's Gold effects before the hit and calls
  give_cash_on_pop before pay_hit; `earn` returns what it added. Test give_cash_on_pop_pays_in_pre_degrade.
- INFERRED: the tracked tower id is the projectile's owner. CHIMPS zeroes both amounts (adds 0, shows
  "$0"): every regression recording unchanged, alch cash-exact. No non-CHIMPS recording reaches it.

### DONE (2026-11-19): sale value exact (was STAND-IN P-CASHBACK)
Every regression set is full and maps_open / maptowers_open are empty, so this run took stand-ins the
recordings can't reach (CHIMPS has DisableSellTowerModModel and no Monkey Knowledge). PORTED, VERIFIED-DISASM:
- Tower.get_SaleValue (@0x180c1b520): f = TransformSellAmount + GetTotalSaleTransforms (vtable slot 119; only
  TowerSell behaviours, from the FlatPackBuildings / BetterSellDeals TowerSellModModels = Knowledge, 0 here);
  unless TowerModel.ignoreMaxSellPercent (+0x12d): min(min(f, 0.95f) x worth, worth), else worth x f; +
  GetAdditionalSaleAmounts (slot 120, no override: 0); x GameModel.sellValueMultiplier (+0xdc); min 1e7; then
  `(float)(int)Math.Ceiling((double)v)` (0x18048b9d0 -> roundsd mode 0x0A). The clone FLOORED an f64:
  a $215 Dart now sells for 151 (0.7f x 215 = 150.5f), not 150.
- TowerManager.TransformSellAmount (@0x180c2d860, Ghidra drops the loops; read from the disasm): SellIncreaseZone
  groups (max per group, summed) and a sell-reduction sum come first (no tower in the data has either);
  CashbackZones unless the tower isParagon (+0x12c) or GameModel.gameMode is "Clicks": EVERY zone in the
  Simulation's list (no identity test: Favored Trades counts its own ship, the clone excluded it) whose
  baseIdsArray (+0x60) is empty or holds the tower's baseId and whose tower's TowerModel.range (+0x5c) reaches
  (DistanceSquared <= range^2): per groupName (sum, count) += cashbackZoneMultiplier while maxStacks <= 0 or
  count < maxStacks (the zone's own maxStacks), groupMax = least cashbackMaxPercent. Share = sum of group sums +
  GameModel.sellMultiplier (+0x3c) + TowerModel.sellbackModifierAdd (+0x140: Banana Farm x-x-2+ 0.1, never
  exported before), capped at the greatest groupMax when any group exists; a share of 0 returns sellMultiplier.
  The IncreaseTowerWorthOverRounds branch (Rare Quincy Action Figure, Geraldo stock item count) isn't ported
  (no such tower in the clone).
- Exporter: tier `sellback`, `ignore_max_sell`; cashback `group`, `bases`. Clone: Game::sell_fraction (f32),
  Game::sale_value; hud.rs sell button / stats and coop test use sale_value. Test sale_value_ceiling_and_sellback.
- INFERRED (no recording): the zone list order is the order towers gained their CashbackZone; the clone walks
  towers in list order, the same wherever it matters (only the Buccaneer Paragon's 0.12 x 1-stack zone differs
  from the 0.04 x 3 ones, and buying it sacrifices every other Buccaneer).
- Bank deposits are Monkey Knowledge, not a tower feature: KnowledgeModel "BankDeposits" -> ModModel ->
  BankDepositsModModel (depositPercent 0.5, towerSelectionMenuThemeId "BananaFarmDeposit"), whose Mutate
  (@0x18129eb20) sets the bank tower's TSM theme and adds BankDepositsModel. OnTsmThemeAction (@0x180cfa510):
  amount = GetDepositAmount (@0x180cfa2e0: room = capacity - cash; (float)(int)(room x depositPercent) unless
  that int is 0; min with the player's cash; 0 below 1.0), Simulation.RemoveCash(amount, type 6),
  Bank.DepositCash, a "$n" text effect (displayPath, displayLifetime). Port with Knowledge effects
  (NOT_BUILT.md); the "IMF loan" ApplyModModel (mod BankDeposits) is referenced by nothing in the dump.
- Not testable by recording: CHIMPS can't sell, and Standard recordings carry the owner's Knowledge (Better
  Sell Deals adds a TowerSell 0.05). A recording that sells would need Knowledge applied first.

### DONE (VERIFIED 2026-11-18, set `farm_std`): Monkey Bank exact (was HYPOTHESIS P-BANK; 2026-11-18)
VERIFIED: farm_bank_std recorded into pending/farm_std: sim MATCH and cash-exact on every frame (the sold bank's
collect, interest, the 0-3-2 bank that never fills). coop_cash::* pass. Cash sweep 2026-11-18 of alch_003,
desperado_300, every engineer, merge, beast_030, map_haunted_beast_402_r60, spike_paragon_r40, quincy_l17_r70:
all 57 cash-exact (the "Remaining" list in the cash section below is stale). record.sh now resolves a bare
scenario name to tools/mod/scenarios/<name>.json and refuses an unknown one before launching (a bare name used
to launch the game with no scenario.json: record_one runs under `||`, where set -e is off).
CODED from the research below: Tower.bank is Bank.cash in f32 plus `bank_from` (calculateInterestFrom);
SendToBank pays (bonus + (Monkey City mult - 1) + 1) x maximum in f32 with set_Cash's cap; round end runs
PayInterest (from x interest + cash, cap, from = cash) and auto-collects only a FULL bank; collect_bank is
Bank.Collect (unfloored, cashEarned +=, through earn_for); a sold bank collects after the sell refund
(SellTower: AddCash then DestroyTower -> OnDestroy -> Collect). Bananas' Cash.RollAmount: the fixed case in
f32 with no draw (the clone's unsynced rand() call there is gone); the ranged case stays STAND-IN
P-CASHROLL (unreachable: belongs at Pickup on syncedRandom). Regression full (every set), cash sweep of
farm / village / village_std unchanged. NOT VERIFIED by a recording yet: scenario
tools/mod/scenarios/farm_bank_std.json (Standard Hard round 30, a 0-3-0 bank sold at frame 3000 after the
round-30 end at ~2550, a 0-3-2 auto-collect bank that never fills, a Dart) is written but not recorded
(another session was building). Record it into pending/farm_std, then `sh tools/rec/cash_sweep.sh
'pending/farm_std/*.rec'`. Unit tests coop_cash::* panicked loading game.json while the other session
was regenerating it: re-run `cargo test -p btd6-game --release coop_cash`. Deposits (BankDeposits /
MonkeyBanker) still NOT DONE.
Research:
Every recording set is full and maps_open / maptowers_open are empty; the scheduled prompt's Super Monkey
items are long done. The bank is the clearest remaining non-exact sim rule (no CHIMPS recording can show it:
ChimpsModModel zeroes the CashModel, so deposits are 0). The 2026-11-18 scheduled run stopped before coding
because another session was building (tools/build_exe.sh at 22:19) with uncommitted game.rs changes.
VERIFIED-DECOMP (research/dumps/decomp/Bank/, SendToBank/, Cash/):
- Bank fields (f32): cash +0x80, depositedCash +0x84, calculateInterestFrom +0x88; Initialise sets all 0.
  BankModel: capacity +0x28, interest +0x2c, autoCollect +0x44.
- SendToBank.Emit (@0x180c4bd30): returns if Tower +0xbc (the suspended flag: ChangeSuspendedState
  @0x180c0bde0 writes it). amount = (CashModel.bonusMultiplier + 1) x CashModel.maximum (+0x34), f32, no
  draw (Monkey City adds (mult - 1) to bonusMultiplier, as for bananas); Bank.set_Cash(cash + amount)
  (@0x180cee130: cash = it, but = capacity when it is >= capacity); calculateInterestFrom += amount
  (unclamped); a "$n" text effect. The clone uses cash_value (min..max x unsynced rand) in f64.
- PayInterest (@0x180cede50) is an OnEarlyRoundEnd delegate (Attatched @0x180ced510 adds it, OnDestroy
  removes it): returns if the tower is suspended; cash = calculateInterestFrom x interest + cash (f32);
  if capacity <= cash: cash = capacity (DisplayFull); calculateInterestFrom = cash; then ONLY when
  cash >= capacity and autoCollect: Collect. The clone compounds the whole balance in f64 and auto-collects
  every round (0-3-2 / 0-4-2 / 0-5-2 have autoCollect).
- Collect (@0x180ced5a0): nothing when cash == 0; Tower.cashEarned (+0x170) += cash - deposited;
  Simulation.AddCash(deposited, type 6) then AddCash(cash - deposited, type 1) (AddCash @0x180b43190 runs
  the simulation behaviours, e.g. loan collection, then returns at <= 0); text effect; cash = 0,
  depositedCash = calculateInterestFrom = 0. NO floor: the clone floors in collect_bank and on sell.
- OnDestroy (@0x180ceddb0) calls Collect, so selling pays the bank through AddCash (debt repayment applies);
  the clone adds tw.bank.floor() straight to cash.
- DepositCash (@0x180ceda40): cash += v (capped, DisplayFull), depositedCash += what actually went in; not
  calculateInterestFrom. Callers: BankDeposits.OnTsmThemeAction and MonkeyBanker.Deposit / Process. The
  clone hides the TSM BankDeposit button (hud.rs) and has no deposits: a separate feature to port.
- Cash.RollAmount (@0x180c999b0, CLOSES P-CASHROLL's question): min != max draws Simulation +0x2a8 =
  syncedRandom (field_offsets: syncedRandom 680, unsyncedRandom 688). No CashModel in game.json has
  min != max, so it is unreachable; port it with synced_double anyway when touching cash_value.
Plan: Tower.bank -> f32 + bank_from (calculateInterestFrom); the to_bank weapon path (game.rs ~19500), the
round-end block (~25690), collect_bank (~13388), sell_native (~14401: collect before the refund?
Tower.Sell order unread: TowerManager methods_of hit a MemoryError, RAM was full), hud.rs 1129 sum (as
f64), coop_cash.rs test (expects the floored 123.0). Then a Standard (not CHIMPS) recording to verify:
e.g. a 0-3-0 / 0-3-2 Farm through rounds 1-30 with a scenario collect (SimRecorder needs a collect input;
check tools/mod/scenarios for one) and the F-line cash.

### DONE: cash parity (2026-11-18; every sim matches and every regression recording is cash-exact)
Cash was never part of the match. Check: `sh tools/rec/cash_sweep.sh 'pending/<set>/*.rec' ...` (paths or
quoted globs under research/dumps/recordings; per recording MATCH/DIFF and its first cash difference,
tools/rec/cashcmp.py, tolerance 1e-5). The harness starts the clone at the recording's own cash (first F line)
and places scripted towers free, as SimRecorder's CreateTowerAt does. DONE this session (109 -> 20):
- Simulation.GetIncomeMultiplierForRound (VERIFIED-DECOMP @0x180b47310): DefaultIncomeSet (game.json
  `income_set`: round index < 50 x1, < 60 x0.5, < 85 x0.2, < 100 x0.1, < 120 x0.05, < 140 x0.04, else 0.02) on
  the bloon's spawnRound (Bloon +0x178; children copy it in SpawnChildren.CreatedChildren @0x181008930), in f32
  in DistributeCash.PostDegrade.
- CHIMPS (Game::chimps, ChimpsModModel list in the Village item below), at each pay site: CashModel 0
  (bananas, SendToBank deposits), PerRoundCashBonusTower 0 (Merchantman), TradeEmpire per ship 0,
  CashPerTowerInRange nothing (Jungle's Bounty), DesperadoMark x1, MoabTakedown plain worth (Monkey Pirates),
  ImfLoan none, Monkeyopolis cashFromCrate 0, EatBloon x1, CashIncrease (Monkey Town) x1.
  NOT DONE (no recording reaches them yet): SkimBloons, DepletionToCash, IncreaseBloonWorth(+WithTier),
  WallOfTrees, Syphon, BonusCashZone, Vigilante, MonkeyCityIncomeSupport (incomeModifier 0).
  DONE: GiveCashOnPop (Lead to Gold) flatCashAmount and cashMultiplier 0 (8 bytes at +0x30): pays $0 in
  CHIMPS (alch_003). Its PreDegrade (@0x180ff00e0) pays n x income x cashMultiplier + flat (n = DamageResult
  +0x30, nonRegrowLayers). DONE (2026-11-19): ported exactly, see Now (was P-LEADGOLD).
- Held bloons (blockSpawnChildrenCount): the children a hit doesn't make still pay their whole worth
  (cash_in x the income multiplier) in that hit (beast_001..205, merge, maptowers beast now cash-exact; left:
  beast_030 rt 2477 (+4 in the clone), map_haunted_beast_402_r60 rt 2678 (+0.2 in the clone)).
- EatBloon (Bloon Trap / XXXL Trap; Collide @0x180cb96c0, EmitCash @0x180cb98d0, VERIFIED-DECOMP): an eaten
  bloon pays its whole worth at once (the trap's Bloon.Damage; clone: cash_in x income mult x Monkey Town),
  cashCollected += income mult x total layers (clone: pops_in, INFERRED equal to GetModifiedTotalLayers), the
  full trap is worth (rbeCashMultiplier - 1) x cashCollected (0 in CHIMPS). engineer_004 and every maptowers
  Engineer now cash-exact; engineer_005 / 025 / 205 first off at rt ~3300 (+1..3). OPEN: the trap still removes
  the bloon instead of Bloon.Damage (other pop effects), and Collide's tag-bitmask 0x80 skip isn't checked.
- Bloon.lowestLayerNumber (`Bloon.lowest`): Initialise = model layerNumber, UpdatedModel (VERIFIED-DECOMP
  @0x180fb7b40) min with each new model's, CreatedChildren gives the extra children of a regrown parent 0, and
  GetCashForLayers (@0x180fe5ba0) pays a layer only when its layerNumber <= it: regrown layers pay nothing
  (dart_002 rt 2601). Fixed dart_002, ace_030, alch_030 / 300 / upgrades, glue_300, heli_003, ninja_300,
  sub_030, tack_052, mortar_upgrades_r30, beast_030, engineer_004 / 025.
- MorphBloon (Bloon Master Alchemist): lowest = min(it, 1) first; its Damage pays nothing (INFERRED from
  alch_005 / 025 / 205 rt 65; the Damage call's flags aren't named yet).
- STAGED CASH (VERIFIED-DECOMP / DISASM, 2026-11-18): DistributeCash.PostDegrade (@0x180fea0e0) runs once
  per Bloon.Damage on its DamageResult cash: GetCashForLayers' sum of the paid layers' raw cash, x the income
  multiplier, x the model multiplier + additive, x Thrive, all f32 (clone `pay_hit`, `hit_acc`). With a tower
  that isn't destroyed it goes to Tower.appliedCash (AddPoppedCash @0x180c0ac90, f32 +=); Simulation.Simulate
  calls UpdateStagedCash (@0x180b50f80) after every root object's Process: the non-destroyed towers'
  GetAppliedCash (@0x180c0dbd0: value, reset, x max(1, CashIncrease.increase)) summed in double, one
  AddSharedCash (clone `pay_staged_cash` at the end of step_native). A destroyed tower's staged cash is lost
  (spike_paragon_r40 rt 61: the sacrificed 0-0-5's pops pay nothing). This fixed every f32-drift recording
  (boomerang_paragon_r78/r90/r98, beast_merge_h400/h500, map_haunted_beast_502_r80, moab_sniper_024_r78,
  quincy_l20). A Bloon.Damage in another (the destroy ticks after a degrade) is a hit of its own: the outer
  hit pays first (boomerang_paragon_r98 rt 3318).
- The hit's whole cascade pays against the hit bloon's lowestLayerNumber (`hit_lowest`): CreatedChildren's
  lowest 0 for a regrown layer's extra children only matters for later hits (quincy_l17_r70 rt 421,
  map_haunted_beast_402_r60, desperado_300 rt 3122).
- The clone's cash log (RRBTD6_REC_CASH) now prints full precision (it was 3 decimals, which hid sub-0.001
  differences). That showed village_004_std / 005_std rt 3 (clone +0.000001): a Banana Farm beside Monkey
  City pays base x income_mult in double, 24.00000095; the game pays 24 (f32). MonkeyCityIncomeSupport's
  MutatorTower.Mutate (@0x180d45eb0) multiplies several model floats in f32 (+0x28/+0x2c, +0x30 and an int
  array at +0x38, ...); which branch is the CashModel isn't mapped yet (CashModel.minimum is +0x30). OPEN.
- Debug: RRBTD6_REC_POPS also logs HIT (each hit's pay), STAGED (the frame's flush), NOPAY (unpaid layers).
- POP CASH GOES ON Projectile.EmittedBy (VERIFIED-DECOMP, 2026-11-18): Damage.Collide (@0x180cb6b50) passes
  get_EmittedBy (Projectile vtable slot 104) to Bloon.Damage, which DistributeCash.PostDegrade stages the cash
  on; a CreditPopsToParentTower sentry is its own EmittedBy (the pop credit still goes to the Engineer), and
  CreateProjectileOnContact.Collide (@0x180ca2a60) emits children with the parent's EmittedBy. Clone:
  `Projectile.emitted_by` (set from `emit_by`: (owner, emitter) while a credit-parent sentry fires,
  `emit_as` / the contacts and exhausted tuples' (owner, emitted_by) for children). So a sentry's hit in
  the frame the sentry expires is staged on it and lost; a hit after it is gone pays at once
  (engineer_502_last rt 1510: projectile 2380's pop of 2406 pays $0, its next pays $3). Fixed
  engineer_420_close / 420_last / 500 / 502_last / 502_strong. (The earlier "hit-target difference" note
  was wrong: H lines are written before their frame's F line, so the game's hits were the clone's.)
- EatBloon pays through GetCashForLayers against the eaten bloon's lowestLayerNumber (`cash_in_paid`):
  engineer_005 rt 3482, a regrown Green eaten pays its Blue and Red only. Fixed engineer_005.
- Monkey City (VERIFIED-DECOMP): MonkeyCityIncomeSupport's MutatorTower.Mutate (@0x180d45eb0) adds
  (multiplier - 1) to each CashModel's bonusMultiplier (+0x38, f32; fVar3 is 1.0) and scales
  PerRoundCashBonusTowerModel cashPerRound / cashRoundBonusMultiplier x multiplier (f32); Cash.RollAmount
  (@0x180c999b0) pays (bonusMultiplier + 1) x maximum in f32 when minimum == maximum, else
  NextDouble x ((b+1) max - (b+1) min) + (b+1) min in double. village_004_std / 005_std rt 3 now pay exactly 24
  (1.2f x 20 is a tie that rounds to 24.0). STAND-IN P-CASHROLL: a min != max CashModel still draws the
  clone's own unsynced rand (`cash_value`), not the synced BufferedRandom; no recording reaches one yet.
Remaining (cash sweep over the whole regression, 2026-11-18): none.
  Not in the regression: dart_paragon_fx / fxp / rot3d (rt 208, -1) and dart_paragon_hand_lvl2 (rt 6) also
  differ in the sim; left alone.
OPEN from the same rule, not reached by a recording: the held-bloon path (beast) still pays each unmade
  child's whole cash_in when its lowest != 0, not GetCashForLayers against the hit's lowest.

NOTE for the owner (not changed): website/public/hero/*.webp (7 images, commit 18e44a2 of 2026-11-09) are
tracked and have been in the public repo since then, though the rules say hero/ stays uncommitted. Removing
them from the public history is the owner's call.

### DONE: Monkey Village money effects, cash-exact (2026-11-18, set `village_std`)
New set pending/village_std (scenarios village_00{2,3,4,5}_std: Standard Hard, not CHIMPS, round 30): Commerce
discount on four Dart upgrades, Monkey Town pops, Monkey City with a Marketplace (BananaFarm-003) beside, and a
0-0-4 -> 0-0-5 upgrade absorbing the farm. All four match and their CASH matches the F lines every frame
(check: `RRBTD6_REC_CASH=1 sh tools/rec/compare.sh --one <rec>`, then set the `DBGAIM CASH rt cash` lines against
the F lines' 3rd (roundTime) and 5th (cash) fields, as deltas from the first frame; the harness now charges
scripted upgrades' cost). Fixed, VERIFIED-DECOMP:
- Upgrade prices: GlobalCostModModel.Mutate (@0x181121130) stores an UpgradeModel's cost as the int
  cost + (int)((mult - 1) x cost) (f32, truncated); TowerManager.GetTowerUpgradeCost (@0x180c2acc0) rounds
  (1 - discounts) x that int. `upgrade_cost` (upgrades, Paragons); towers keep `game_cost` (float cost).
  Hard Long Range Darts with Business + Commerce: 90 -> 97 -> 80 (was 85).
- MonkeyopolisUpgradeCost's farms x 5000 replaces the scaled cost: no difficulty multiplier (5000, was 5400).
- Monkey Town: CashIncrease.OnBloonDamaged's BloonWorthMutator does raise the pop's cash (DistributeCash
  multiplier + 0.5): $1.5 a pop in Standard (`hit_cash_for`, set around the damage calls). The old "gone before
  PostDegrade" note was wrong: ChimpsModModel.Mutate (@0x1811189b0) sets every CashIncreaseModel to increase 0,
  multiplier 1, which is why CHIMPS village_003 pays $1. ChimpsModModel's full list (type_usage.py now names
  MethodRef slots, GetDescendants<T>): CashPerTowerInRange, PerRoundCashBonusTower, TradeEmpireBuff, CashModel,
  DepletionToCash, SkimBloons, ImfLoan, CashIncrease, IncreaseBloonWorth(+WithTier), Monkeyopolis, EatBloon,
  WallOfTrees, MoabTakedown, Syphon, MonkeyCityIncomeSupport, BonusCashZone, VigilanteTowerBehavior,
  DesperadoMark, GiveCashOnPop. OPEN: only CashIncrease is applied per mode in the clone; the others matter only
  for CHIMPS towers that earn (Benjamin's skims, Wall of Trees, Merchantman...), check each with a recording.
- CHIMPS keeps the round bonus ($100 + round): the clone's data had none (village_003 / upgrades_r30 cash now
  exact). build_game_data.py fixed; local_extracted/game/game.json patched the same way.

### DONE: Beast Handler merges (BeastHandlerLeash.Contribute; 2026-11-18, set `merge`)
New regression set `merge` (research/dumps/recordings/pending/merge, scenarios beast_merge_*): SimRecorder's
per-tower `"merges": [{"frame", "into", "slot"}]` calls the target leash's Contribute(this leash,
towerModel / towerModelSecond) as ApplyCustomInputData's Merge branch does (@0x180cfa7d0); `# merge src into slot
frame` lines; the harness calls Game::merge_beast (towers counted among non-sub towers). PORTED (VERIFIED-DECOMP):
Contribute (@0x180cfadf0), GetTotalPowerForBeast (@0x180cfc560: basePower + each contributor's total, capped at
maxPower), IsTowerValidForMerge (@0x180cfdc70, `merge_ok`), ProcessLeashedTower (@0x180cffd80: a lost beast's pet
destroyed in the handler's turn; `leash_step` at the start of the towers phase), UpdatePowerMutator /
ContributionMutator.Mutate (@0x181208b50, `pet_power_spec`; floats checked in the disasm: 1 - r x
destroyTimeScaleRangePiranha, maxMoabDamagePercentPerSecond = (1 - (1 - s x it)) + it, set_Rate / set_Lifespan
(int)(x * 60)), OnDestroy / RemoveContribution (a sold target gives its contributors their beasts back). Birds:
IsBloonValidAndInsideTowerRange (@0x180dc52a0) also takes bloons in a contributing handler's TowerModel.range
(beast_merge_003_max: the max-power eagle's MOAB); IsBloonValid (@0x180dc5620) skips another bird's currentTarget
(beast_merge_002: two Horned Owls) and has no grab-cost test (the clone's old `grab_cost <= amount` filter is gone,
beast / maptowers unchanged); a bird destroyed by a merge lets go of its bloons after the frame's moves, where it is
(beast_merge_002 rt 301). Data: pets' `power` (BeastHandlerPetModel), tiers' `leash_power` (piranhaPetModel /
microraptorPetModel / gyrfalconPetModel), Grapple `extra` (extraGrabAmount) / `rot_speed`, StateMod `state`, Ability
`speed_scale` (cooldownSpeedScale: Ability.Process takes 1 / (1 - it) a frame). Tutorial has no water: the Piranha
merges are recorded on Haunted (beast_merge_h*). Piranhas: a lost pet's latched follow goes with it
(LatchToBloon.Process @0x180cc7200: emittedByTower destroyed) and its slow comes off after the frame's moves;
each latch has its own slow, so another latch on the bloon keeps it slowed (h300_max rt 452: the clone's one
"LatchToBloon" effect id was being dropped by any latch's end); CreateProjectileOnInterval.OnEmit (@0x180ca5400)
isBuffedByRate makes the follow's thrash interval (int)(Tower.GetTotalRateModifier x 36), GetTotalRateModifier
(@0x180c0ef90) = the model's first weapon rate / the unmutated pet model's (`model_rate_mod`; h300 rt 390: 33
frames); the pulled GreatWhiteEffect's thrash rate takes it too. merge 14/14. MERGE UI (2026-11-18, coded, NOT checked on screen): the InfoPanel's
Upgrade_N/MergeBtnContainer (UpgradeObject.UpdateSpecialButtons @0x180b9e6d0: active when
BeastHandlerToSimulation.CanBeastHandlerMergeBeast @0x18157dc50 for beastTowerTypeByPath[path] (.cctor
@0x1811f40b0: Piranha, Microraptor, Gyrfalcon): beast alive, its pet model tier <= 4, some tower
IsTowerValidForMerge; Game::can_merge_button / merge_slot); MergeButton (TowerSelectionMenu.BeastHandlerMergeButton
@0x180b801e0) primes BeastHandlerMergeInput with the MergeCIData (GetTowerBehaviorCustomInputData @0x180cfc930:
validMergeTargetObjectPath = BeastHandlerSelectedTowerMarker, the valid tower ids, helper
SelectBeastHandlerToMergeInto, invalid CannotMergeToTower); main.rs `merge_pick`: Enter/ExitCustomMode like
Overclock, the marker on each listed tower, CursorUp (@0x180a3e520): nearest listed tower within 20 (d^2 <= 400,
ties to the later) gets the merge, else with an unlisted one there the CannotMergeToTower message. Contribute's
presentation: mergeSound (SoundModel_UIMerged), CreateTextEffect(mergedTextDisplayPrefab, 2 s, "Merged") and
(powerTextDisplayPrefab, 2 s, N0 of min(maxPower, total power)) over the target's pet (a Gyrfalcon: its air unit,
text_fx now has a height). game.json tier fields merge_fx / merged_fx / power_fx / merge_sound: data rebuilt
2026-11-18 (BeastHandlerSelectedTowerMarker / BeastMergeTextFloat / BeastMergeFx, sound UIMerged; the three
effects exported with export_particles.py, one per process with OPENBLAS_NUM_THREADS=1 after an OpenBLAS
allocation failure; extract_all picks *_fx keys up). BTD6.exe rebuilt; not published (UI not seen on screen yet). OPEN: co-op merge
action; the contribution dot lines (contributedTo/FromLineDisplayPath, dot offset / spacing / speed);
buffedTextDisplayPrefab and dontShowBuffedText.

### DONE: Gyrfalcon enableAdjacentHover (GetTowerTarget; 2026-11-18)
PORTED (VERIFIED-DECOMP): GyrfalconPattern.GetTowerTarget (@0x180dc4800): without enableAdjacentHover (game.json
grapple `adjacent`; true on the x-x-3+ birds) the parent handler; with it, the parent, replaced by each handler in
the parent leash's contributingHandlersByBeast["Gyrfalcon"] (a HashSet: `Game::leash_sets` keeps its entry slots and
LIFO free list, so a merge after a removal takes the freed slot) that is strictly nearer (Vector2.DistanceSquared)
to GetDestinationPathSegment's point; with no destination segment, the last of them. IsValidForHovering
(@0x180dc5f40): the parent's own leash or one in that set (`hover_ok`). UpdateTargeting (@0x180dc93c0): no bloon
and nothing hovered -> Target(GetTowerTarget); hovering over a handler no longer valid -> the same; a Tower target
(or an idle move, whose Target is the hovered tower) re-asks GetTowerTarget each frame and switches (idle point
dropped) when it differs. `GyrState.hov` = hoveredTower: the idle move goes round it within its range; HoverOverTower
(@0x180dc4bd0) sets it, and with no idle point turns that handler to the bird (rotation = Vector2.Rotation(bird -
handler)) with handlerHoverAnimationState; finding a bloon turns the hovered handler to it (handlerSendAnimationState).
UpdateMovement lets hoveredTower go whenever it gets past its early returns (cooldown, or no target while hovering),
snapped or not; Process drops a destroyed one; a bloon target clears the idle point (+300). Verified: merge 14/14 and
beast 34/34 unchanged; with the distance test reversed beast_merge_003 diverges at rt 332 (the merged Golden Eagle
then flies to the contributor), so the rule is exercised and the game kept the parent there. RECORDED
beast_merge_003_adj (contributor at (-128.8, -30.9), nearer the destination segment (-169.1, -18.9) than the parent):
the game's merged bird hovers over the contributor (GY hoveredTower 428, 1360 frames); MATCH first time (merge 15/15).
RECORDED (2026-11-18) with SimRecorder's new tower `"sell_frame": N` (UnityToSimulation.SellTower after recorded
frame N, the k-th placed non-sub tower at that time; `# sell k N` header, `# sold ...` log line; the harness
calls Game::sell): beast_merge_003_sold (the contributor the merged bird hovers over, sold at 1450: Process
drops hoveredTower, UpdateTargeting targets the parent, UpdateMovement skips the snap test with no hovered
tower, so the bird takes one step toward its idle point, then hovers over the parent) and
beast_merge_003_readd (contributors merged at 300 / 600, the first sold at 1200, a third merges at 1500 into the
freed HashSet slot): both MATCH first time once the harness's sell skips the clone's CHIMPS no_sell gate
(TowerManager.SellTower @0x180c2d0f0 has no mode test; DisableSellTowerModModel.Mutate @0x18111d160 only clears
GameModel.towerSellEnabled (+0x60), the sell button's flag). merge 17/17. Scenario note: a sale shifts the
indices of later-created towers for later merges / sells, so list a tower that is sold after the ones that
still act.

### DONE: map_haunted_beast_402_r60 MATCH (2026-11-17; moved to pending/maptowers, maptowers 91/91)
Fixed, each from the recording (SimRecorder's new read-only "AA projectile targetPos.x targetPos.y arrived"
line for ArriveAtTarget showed targetPos lags one frame while 498 is carried, but not on the snatch frame):
(1) the carrying runs after projectiles made before the snatch: Bloon.held_at (set at the first snatch or
carry, kept through a degrade's first child, cleared on release) and held_prev (its spot as the frame
began); ArriveAtTarget's follow (pr.born < held_at) and the Great White grab's createdAtPosition (its
Explosion's source bite, Projectile.src_born) take held_prev; (2) Knockback.Collide (VERIFIED-DECOMP
@0x180cc6bd0) returns for offTrackCount > 0 (a carried bloon, wind, a trance): rt 2506, the dropped
PinkRegrows move on at full speed; (3) instant_pass keeps the collision grid on only while it still
matches the bloon list (it is the last collision pass's; a grab's chained pops in a bite's
collideOnSubProjectile hit at rt 3135 corrupted it). The no-pull branch still never happens here.
(Earlier notes, kept:)
Scenario tools/mod/scenarios/map_haunted_beast_402_r60.json (round 60, same spot). The no-pull branch
never happens in it (no BloonFollowProjectile). First difference rt 1894: Piranha bite 848 (made ~1874,
keepUpdatingTargetPos) follows ZebraRegrow 498, which the Gyrfalcon snatches at 1893 (degraded to PinkRegrow,
distanceTraveled 487.5 -> 389.5, offTrackCount 1). The game's bite at 1894 still heads for 498's 1893 spot
(-4.46, 45.02) (solved from its position: e 0.6597 on both axes), while the clone, whose birds now run before
the follow (needed by map_spillway_beast_302_r40 rt 1919, where a bite at a bloon carried since before it was
made uses the bloon's current-frame spot), uses 498's 1894 spot. Find what differs: the Target's validity
for a just-snatched bloon (TrackTarget / ArriveAtTarget Target.IsValid, its cached position) or the air unit's
place in the process list relative to the projectile. READ (2026-11-17): ArriveAtTarget.Process
(@0x180c870f0) with keepUpdatingTargetPosition sets targetPos = Target.Position whenever Target.IsValid
(@0x180c09350: the bloon not destroyed, its Id == setBloonId, not IsInvulnerable (Bloon vtable slot 100));
Target.GetPosition reads the bloon's Position (lastBloonPosition only once it is destroyed). So neither
explains a frame-old spot: next, add a SimRecorder probe line for ArriveAtTarget.targetPos (+0x7c) per
frame and re-record, to see whether targetPos itself lags or the curve differs. First bloon difference rt 2506 (PinkRegrows), likely
downstream. LatchToBloon (the no-pull branch) read: Process @0x180cc7200 (position = bloon + offset rotated
by the bloon's rotation change, z + the MOAB height offset), SetTarget @0x180cc7670, OnDestroy @0x180cc7110
(SetBeastHandlerIntoCooldown: limitUntil = (int)(postBloonDestroyTime / (1/60)) + time, the slow mutator
removed); needs a recording where a ZOMG+ reaches the pet.

### DONE: Megalodon (Beast Handler 5-x-x) grab (2026-11-18)
map_haunted_beast_502_r80 MATCH (scenario of the same name; pending/maptowers). SetGrabbedBloon's percent
branch (maxMoabDamagePercentPerSecond 0.25 at tier 5: min(maxHealth x percent, health / 5000)) is capped by
GreatWhiteEffectModel +0x6c, maxMoabGrabTimeMegalodon (6), not maxMoabGrabTime (0 at tier 5), unless Tag
Bad (game.json great_white `max_moab_time_mega`). The ZOMG (layer 12 <= 13) is pulled.
Also MATCH as recorded (no change needed): map_haunted_beast_050_r80 (T-Rex on round 80's ZOMG) and
map_haunted_beast_005_r80 (Giant Condor; pops nothing there, weak coverage). maptowers 95/95.

### DONE: Great White no-pull branch (LatchToBloon; 2026-11-17)
map_haunted_beast_402_r80 MATCH (scenario of the same name, round 80's ZOMG; pending/maptowers, maptowers 92/92).
A bloon CanPullBloon refuses gets bloonFollowProjectileModel (game.json great_white `follow`, projectile
`latch`) emitted from the Explosion at it and set as the limiter's attachedProjectile (blocking the weapon).
LatchToBloon.SetTarget (VERIFIED-DECOMP @0x180cc7670; Game::latch_set): offsetFromBloon = the nearest of the
bloon's Position and its collision circles, less the Position; starting rotations; layerId; the slow mutator
(bloonSpeedMultiplier 0.6) on the bloon. Process (@0x180cc7200; Game::latch_step, after the bloons move):
Position + offset turned by the bloon's rotation since (rotateWithBloon), else lost: a Piranha's ends at once.
Its CreateProjectileOnInterval (thrash every 36) is listed before LatchToBloon, so it fires from the spot
before that frame's latch move. Its Age (3 s, roundTime) ends it in its own Process after the towers' turn,
the bloons' moves and that frame's thrash (the clone ends it at the frame's end). OnDestroy (@0x180cc7110;
Game::latch_release): SetBeastHandlerIntoCooldown (limitUntil = (int)(postBloonDestroyTime / (1/60)) + time,
66) and the slow removed (rt 2058: next bite at 2124). NOT MODELLED: a non-Piranha emitter's
postBloonDestroyTimeFrames delay (none exists), the animation states.

### DONE: Beast Handler Great White grab (2026-11-17; no-pull branch since done, above)
PORTED (game.json projectile `great_white`, weapon `gw_limit`; Game::great_white_hit / gw_step / gw_limiter,
GwEffect, WeaponState gw_*): GreatWhiteLimitProjectile.FilterEmission (no current effect, Simulation.time >=
limitUntil, no live bite in flight or attached projectile; OnRoundEnd limitUntil = time);
CreateGreatWhiteEffect.Collide (UpdateParent: a pet's shots carry the handler's id, so the limiter is found
on its pet) with CanPullBloon, SetGrabbedBloon's grab time (constants read: Lead +2.0, x 0.25, clamp [1, 30],
frames (int)(f x 60) - 4; GreatWhiteEffectModel frames (int)(s x 60): postDrag 66, exit 360, retreat 12,
thrash 36), SetCooldown, then Bloon.Damage(GetTotalBloonHealth, distributed, blocker overridden) before the
Explosion's knockback; createdAtPosition the bloon's Position (a MOAB's centre); the Explosion lives one
frame (CreateGreatWhiteEffect.Process ends it); GreatWhiteEffect.Process: drag (UpdatePosition), thrashing
projectile every thrashingProjectileRateFrames (x rate modifier) by roundTime until the exit plays,
BlockRoundEnding until createdAt + total, destroyed at createdAt + total + postDrag - 4.
ALSO FIXED on the way: GyrfalconPattern.timeOfNextIdleMove is on Simulation.time (was roundTime: one frame
late after a round boundary); a bloon in a Gyrfalcon's claws isn't put back on the track by Bloon.Move;
the birds (fly_birds / hold_bird_bloons) now run before the projectiles' ArriveAtTarget follow and
arrival (a bite at a carried bloon follows and explodes where the bird has it this frame).
map_spillway_beast_302_r40 MATCH (moved to pending/maptowers). STAND-IN: the no-pull branch
(bloonFollowProjectileModel latched to a ZOMG+ / boss: LatchToBloon, interval thrashing) does nothing.
map_haunted_beast_402_r40 MATCH (moved to pending/maptowers; maptowers 90/90) after Path.IsEndOfMap
(VERIFIED-DECOMP @0x180f6f8d0): after its move, a bloon on a path with no exit router also ends when its
distance equals totalPathLength or exactly equals leakDist (four Pinks landing on Path (1)'s 798.19 at
rt 1967 / 2657 / 3105 / 3271; others leave at 798.19 + radius). B lines' distance is distanceTraveled.
(Earlier notes, kept:)
OPEN (pending/maptowers_open): map_haunted_beast_402_r40 (first difference rt 339) and map_spillway_beast_302_r40 (rt 1411). The 3xx / 4xx water pet's bite expires into a ProjectileModel_Explosion (collideOnSubProjectile) whose CreateGreatWhiteEffectModel grabs its Target: rt 338 the Explosion's immediate CollideBloon takes MOAB 348 (HP 200 -> 0, HB 'True') and the MOAB is gone from rt 339; the clone has no Great White at all (not exported; the beast set's 3xx / 4xx recordings never grabbed). Model fields: maxGrabBloonName Bfb, maxPullRbe, maxMoabGrabTime 6, moabDamagePerSecond 120, maxMoabDamagePercentPerSecond, postDragTime 1.1, bloonPopTimeScale 0.2, thrashingProjectileRate 0.6, exit / biting / ready / noGrab animation states and times, playRetreatAnimationAt. To port (VERIFIED-DECOMP addresses via methods_of): CreateGreatWhiteEffect (Collide @0x180ca0a30: not destroyed, DamageModel WillDamage / not WillDestroy checks, UpdateParent, the weapon's GreatWhiteLimitProjectile free (no attached projectile), CanPullBloon @0x180ca0890, then a new Entity with a TransformModel at the bloon, rotation from the parent tower, GreatWhiteEffect behaviour; Exhausted @0x180ca1430, Process @0x180ca1880, UpdateParent @0x180ca18c0), GreatWhiteEffect (Simulation.Behaviors: Initialise, Process, SetGrabbedBloon, UpdatePosition, UpdateThrashingProjectile, FinishPoppingBloon, HasEnded, OnRoundEnd, OnLost) and GreatWhiteLimitProjectile (Weapons.Behaviors: FilterEmission, ProjectilesCreated, cooldown, attached projectile). Record a probe if the grabbed bloon's state needs reading (SimRecorder has no Great White lines yet).
SPEC READ FROM THE DECOMP (2026-11-17, all VERIFIED-DECOMP; port next):
- BloonTag enum `Tag` (Assembly-CSharp interop, read with a System.Reflection.Metadata dumper): None 0, Camo 1, Lead 2, Golden 4, Ceramic 8, Fortified 16, Purple 32, Rainbow 64, Rock 128, Moab 256, Bfb 512, Zomg 1024, Ddt 2048, Bad 4096, Moabs 8192, Boss 16384, Miniboss 32768, LychSoul 65536, Super 131072, Tombstone 262144, Test 524288. Bloon.HasTag(ulong) = BloonModel.TypedTagsBitmask (its `tags` strings Enum.TryParse'd, ignoreCase) & bits.
- GreatWhiteLimitProjectile (weapon behaviour; fields currentEffect +0x70, travelingProjectile +0x78, attachedProjectile +0x80, limitUntil +0x88): FilterEmission lets the weapon fire only when no currentEffect, Simulation.time >= limitUntil, and no live travelingProjectile / attachedProjectile (destroyed ones are cleared first). ProjectilesCreated: travelingProjectile = the new shot. SetCooldown(s): limitUntil = (int)(s / (1/60)) + time. OnRoundEnd: limitUntil = time. So one bite in flight at a time (map_haunted_beast_402_r40: 22 game throws vs the clone's 44).
- CreateGreatWhiteEffect.Collide (@0x180ca0a30) on the Explosion's bloon: return if destroyed; a DamageModel with CappedDamage > 0 must WillDamage and not WillDestroy; UpdateParent (parentTower = the emitting tower, limitProjectile = its first GreatWhiteLimitProjectile); return if the limit has a currentEffect or an attached projectile. CanPullBloon (@0x180ca0890): false for isBoss, legendsType 1, (TowerModel.tier < 5 and Tag Rock), Tag Tombstone, degrade-step effective health >= maxPullRbe; true if maxGrabBloonName is empty, else layerNumber <= that model's layerNumber (Bfb 11). PULL: a new Entity (TransformModel at the bloon, rotation = Vector2.get_Rotation(bloon - tower)) with GreatWhiteEffect; SetGrabbedBloon(tower, bloon, limit); limit.currentEffect = it; then Bloon.Damage the bloon for BloonDegradeStepper.GetTotalBloonHealth (gone at once: HP 200 -> 0; read the Damage args from the disasm). NO PULL: emit bloonFollowProjectileModel (+0x98) by the model's emission from the Explosion at Target(bloon); limit.SetAttachedProjectile(first made).
- GreatWhiteEffect.SetGrabbedBloon (@0x18102cbd0): non-MOAB f = (sqrt(GetTotalLeakDamage) + 1 (+ a constant with Tag Lead)) x constant x bloonPopTimeScale; MOAB: with maxMoabDamagePercentPerSecond > 0, min(maxHealth x percent, health / moabDamagePerSecond), capped by maxMoabGrabTime unless Tag Moab(256)... else min(health / moabDamagePerSecond, maxMoabGrabTime); f clamped to [1, max constant]; totalFramesToPopBloon = (int)(f x 60) - 4; createdAtPosition = the bloon's, dragToPosition = the tower's; Spawner.BlockRoundEnding(the bloon's round); limit.SetCooldown(postDragTimeFrames / 60 + f); thrashingProjectileRateFrames = (int)(Tower.GetTotalRateModifier x thrashingProjectileRateFrames). Constants at 0x183e4fc3c / 0x183e4fd18 / 0x183e4fc4c: read with literal.py.
- GreatWhiteEffect.Process (@0x18102c8a0): tower gone -> Destroy; no rounds active -> stop; at createdAt + total + postDragFrames - 4 -> destroyed (code at 0x18102cb89); from createdAt + total: the bloon display goes, round ending unblocked; UpdatePosition (@0x18102d1c0: position = created + (drag - created) x min(1, (time - createdAt) / max(total, postDragFrames - playRetreatAnimationAtFrames))); thrashing (@0x18102d5f0) when no thrashingEffect...: every thrashingProjectileRateFrames emit thrashingProjectileModel (+0x88) by its emission at the effect's position, owner the tower, until the exit animation has played.

### DONE: Navarch Final Strike ability (FinalStrike; 2026-11-16)
EXACT: pending/maptowers/map_lotusisland_sub_paragon_040_r40 (3600 frames). Ported (Ability `final_strike`, Tower `fstrike`, Game::final_strike_step after the Comanche step): Activate sets countingFrom = Simulation.time, index -1; while it runs the tower's Attacks and its PreEmptiveStrikeLauncher are paused; after countdownFrames, a missile when none yet or launchRateFrames since the last: Strong, First, Close over the map (IsBloonValid: alive, on the map; STAND-IN: BloonModel.isInvulnerable not exported, and the Strong pick's LINQ steps taken as the Strong target type), from the tower + throwOffset turned by its rotation (as Pre-Emptive Strike), at the bloon; after the third it ends. CreateProjectilesOnTrackOnExpireModel exported (`track_expire`: projectile, emission, count, range, useRotation) and ported (Game::track_expire_emit, VERIFIED-DECOMP Expired @0x180caa930: targetable segments within range of the shot in path order, count x syncedRandom.Next(0, n - 1) picks taken out, the projectile at each segment's point): the Aftershock's 5 Fallouts at rt 1643. STAND-IN: useRotation (false on the Fallout) not applied; the ability's cooldown starts at activation, not at EndCountdown (the 240 s cooldown never comes up in a recording).
Notes from the first read (kept):
The Navarch (MonkeySub-Paragon) has AbilityModel "FinalStrikeAbility" with FinalStrikeModel (countdown 15.05 s, launchRate 0.2 s, FinalStrikeProjectile: AgeModel 0.6, Instant, CreateProjectileOnExpire -> 0.05 s -> SlowModel 15 s + DamageModel + CreateProjectilesOnTrackOnExpire (a 36 s track projectile with DamageModifierForTag, RefreshPierce, ClearHitBloons, DestroyProjectileIfTowerDestroyed)). The export gives the paragon `abilities: []`, so the clone has none. Recording pending/maptowers_open/map_lotusisland_sub_paragon_040_r40 (scenario of that name: Navarch + a 0-4-0 Sub placed at frame 120, `ability` 700 activates every ability, so the Final Strike too): bloons exact until rt 787; the game's Navarch launches no Pre-Emptive Strike from rt 700 to 1627 (its PreEmptiveStrikeLauncher behaviour paused: OnBloonEnterTrack @0x180d5e670 returns while RootObject.IsPaused @0x180f42060, while the tower IsStunned (Tower vtable slot 102), and for a Paragon while its TargetType id is "Submerge"), the clone launches at every entry. Code read so far (VERIFIED-DECOMP, research/dumps/decomp/FinalStrike/): Activate (@0x180e2f340) / StartCountdown (@0x180e30520): countingFrom (+0x70) = Simulation.time, currentMissileIndex (+0x74) = -1; for every behaviour of the tower of some type (TypeInfo 0x184f71978) bump a pause counter (get @0x180f42080 / set @0x180f422f0) and SubmergeEffect.TowerSuspendedStateChanged, the same on the behaviour of type 0x184f63f60 (likely the PreEmptiveStrikeLauncher); then by the tower's TargetType ("Submerge" or not) the model's +0x78 / +0x7c counts. EndCountdown (@0x180e2f3f0): countingFrom = -1, lastMissileFiredAt (+0x78) = -1, Ability cooldown set, the pause counters decremented, the countdown effect destroyed. Process (@0x180e30120): only while active (vtable +0x8f8); while the tower is stunned or flag +0xbc, the countdown start moves on a frame (+0x70 += 1); else cooldown 0 and UpdateMissileLaunching (@0x180e30c60, NOT read), plus the per-second countdown text. Also to read: LaunchMissile (@0x180e2fa80), IsBloonValid (@0x180e2f9f0), CanUseAbility (@0x180e2f380). READ (2026-11-16): UpdateMissileLaunching (@0x180e30c60): while Simulation.time - countingFrom < model +0x2c (countdown frames): only spawns the countdown effect once (+0x90 slot, model +0x60 effect at the tower) and returns. After it: a launch when lastMissileFiredAt (+0x78) < 0 or time - lastMissileFiredAt >= model +0x34 (launch frames), and the ability is active (vtable +0x8f8). currentMissileIndex (+0x74) -1 / 0 / 1 picks a TargetType static: TargetType's statics are 0x18-byte structs in declaration order (None 0x00, First 0x18, Last 0x30, Close 0x48, Far 0x60, Strong 0x78, StrongExceptMoab 0x90, ...; Assets.Scripts.Models.Towers.TargetType in research/dumps/Assembly-CSharp.txt), so the three missiles target Strong, then First, then Close; any other index returns. If that TargetType's intID equals Strong's (static +0x84), i.e. the first missile: BloonManager.GetTargets(range 999999999 from the tower, BloonFilter(IsBloonValid)) then two LINQ steps (OrderBy-style with cached delegates, FUN_1818460b0 / FUN_181852500) and the first; else BloonManager.GetTarget(same). No bloon: no launch. The first launch (index -1) spawns the launch effect (model +0x68) at the tower. IsBloonValid (@0x180e2f9f0): not destroyed (+0x21), BloonModel +0x8f off (likely isBoss / untargetable flag; check), its position on the map (Map.IsPointOnMap). LaunchMissile (@0x180e2fa80): Target(bloon); start = model offset (+0x50,+0x54,+0x58) turned by the tower's rotation (Vector2.Rotate), AddDisplaySpaceHeight, plus the tower position; Emission.BaseEmit(emission +0x80, model +0x40 projectile, start, target, the tower's ...); an effect (model +0x70) at the start; the bloon id into targettedBloons (+0x88); currentMissileIndex += 1, lastMissileFiredAt = time; after the third (index > 1) EndCountdown. So: three missiles, launchRate apart, after the 15.05 s countdown. The First Strike (0-4-0) part of the recording can only be checked once this is ported (the FirstStrike damage skip of the support is still unverified by a recording).

### DONE: Sub Paragon support (MonkeySubParagonSupport; 2026-11-16)
EXACT: pending/maptowers/map_lotusisland_sub_paragon_quincy_r40 (Navarch at (-112, 66), Quincy L1 at (-74, 58); scenario tools/mod/scenarios/map_lotusisland_sub_paragon_quincy_r40.json) matches all 3600 frames (bloons, positions, weapons; maptowers 36/36).
- MutatorTower.Mutate (VERIFIED-DISASM @0x180d45640, token 0x6002ef4): only for baseId MonkeySub or IsHero (@0x1811b40c0). Every ProjectileModel (sub-projectiles too): its DamageModel, unless named FirstStrike, damage += damage x (hero ? heroBonusDamage 5 : subBonusDamage 6) (DamageModifierForTag additives untouched); pierce += pierce x (hero ? 2 : 2); hasDamageModifiers = true. A HeroModel tower also gets xpScale x heroXpMultiplier (5) and every weapon SetRate(rate x heroRateMultiplier 1.3); Subs no rate. Export: support kinds `subparagon` (mult = damage bonus, add = pierce bonus; clone `Buff.sub_paragon`), `rate` (hero), `hero_xp` (hero; `add_hero_xp` multiplies xpScale by it). HX at rt 904 (1220 x 5 -> L5) now matches.
- Shared range: TargetSupplierSharedRange.PressTheGridsTogether (VERIFIED-DECOMP @0x180df0320) walks the attack's own towerFullSightPathSegments (+0x70); per segment with grid entries (the SharedTowerGrid dictionary): kept only if some entry passes the specificTowerType filters (empty passes); canSeeCamo = some entry inRange && camo && LOS; inRange = some entry inRange (else skipped); lineOfSight = (shareLineOfSight (+0x6b) || the own entry's LOS) && some entry inRange && LOS. SimRecorder SP lines (segprobe; probe recording in a scratch dir, not kept) confirmed: the Navarch can't see segments 63 / 64 from its spot, so its first shot is on 65 (rt 844). Clone: `shared_in` needs `attack.shared_los || seg_clear` (export `shared_los`).
- Sub in range EXACT (2026-11-16): pending/maptowers/map_lotusisland_sub_paragon_subs_r40 (scenario of the same name: + a 2-0-0 and a 0-2-2 Sub placed at recorded frame 120, after the purchase) matches all 3600 frames (maptowers 37/37). SimRecorder: TowerSpec `place_frame` (CreateTowerAt between recorded frames; list such towers last), written `# place k frame`; the harness (compare_one `late`) places them before that frame's step.
- Targetting.GetTargets (VERIFIED-DECOMP @0x180fdbe70) per visible segment entry: a camo bloon needs the entry's canSeeCamo; inRange && LOS -> plain target; otherwise a MOAB-class bloon goes through CanHitMoab (@0x180fdb200): per collision circle, unless usingSharedRange the circle within range + its radius, then the entry's LOS or Map.IsTargetLineClear(tower -> circle). So a shared-range attack hits a MOAB on a pressed segment it can't see when the line to a circle is clear, at any distance (the 2-0-0 Sub fires at rt 853, 90 from the MOAB). Clone: `g_in` / `g_los` (pressed flags, grid entries within range + 2 = PathSegment.IsInRange, the tower's own addsToSharedGrid attacks included) and the circle path without the distance test. TargetSupplierSharedRange presses only when sharedTowerGridChanged; towerFullSightPathSegments is made once (GenerateTowerFullSightGrid / first GetTargets) and on ThrowCacheUpdated.
- Shared camo EXACT (2026-11-16): pending/maptowers/map_lotusisland_sub_200_quincy_camo_r33 (2-0-0 Sub + Quincy L1, round 33's camo Reds / Yellows): the game's Sub never fires. Every Sub attack has FilterInvisibleSubIntelModel (isActive): CantTargetCamo = isActive (@0x180c1f8c0, shared with FilterInvisible), FilterBloon always true (@0x1804ee640). Attack.CalcCantTargetCamo (@0x180dac510): any attack behaviour's CantTargetCamo (vtable +0x8a8). GetPathSegmentsInRange (@0x180dad8f0) sets each entry's canSeeCamo = !cantTargetCamo, so Subs' own entries never see camo; PressTheGridsTogether's canSeeCamo = some entry inRange && camo && LOS; GetTargets lets a camo bloon through only on an entry with canSeeCamo (QuickTargetCheck @0x180fdc9d0 skips its camo test with usingSharedRange). Export: Sub attacks `camo` false, `intel_camo` true; clone: grid entries carry `a.camo || buff camo`, shared attacks need `g_camo`.
- NOT DONE: Silas's shared-range attacks have shareLineOfSight true and specificTowerType "IceMonkey" (only Ice Monkeys' grid entries count): the type filter isn't exported yet (Silas is unported).

### Next tower: Quincy (hero; 2026-11-15)
Every buyable tower and paragon is exact; Quincy is the shop's one hero. Scenarios tools/mod/scenarios/quincy_*.json
(SimRecorder now places a hero at a level: tower "level": N -> Hero.UpgradeToLevel after placing, written as
`# herolevel k N model xp`, which the compare harness applies; HX lines log Hero.AddXp with heroXpMultiplier
and endOfRoundHeroXpScale). Recordings in pending/quincy: quincy_r04, r30 (level 1, levels up at round end),
l05_r30, l07_r40, l10_r40 (Storm of Arrows), l14_r50, l20_r60: 7/7 MATCH (`sh tools/rec/compare.sh quincy`).
Ported for them:
- A delay-0 RetargetOnContact in the collision pass turns the shot before its TravelStrait moves it (this
  frame's move redone from the frame-start spot).
- BloonManager.GetClosestTarget (@0x180fc9bf0): during the collision pass (Path.Process runs after the
  CollisionChecker) a bloon is on the segment of its distance before its latest move (`seg_dist`; a first
  child keeps its parent's), a copy made in this pass isn't filed, a bloon not yet moved isn't, and the
  path lists are in their pre-flush order (`plist_rank_pre`); later in the frame, the frame-start distance.
- FilterWithChance (@0x180c408a0): filterChance > syncedRandom.NextDouble(), one draw per bloon asked.
- DestroyWhenHitImmuneModel.getsDestroyed false: Projectile.CanBeDepleted false, so Bloon.Damage's
  immune Deplete doesn't end it (`immune_keep`).
2026-11-15: 7 more recorded (l03_r20, l12_r60, l17_r70, l19_r80 with abilities; l10_r40_last / strong /
close): quincy 14/14 MATCH. DONE: CollisionGroupData.precalculatedOffset (MOAB-class circles) lives on the shared
BloonModel; Bloon.SetRotation (@0x180fb6750, from UpdatePositionAlongTrack and SetPath) rewrites it for the whole
model, so Targetting.CanHitMoab, the collision pass and the line checks measure every MOAB with the offsets of
the model's LAST SetRotation (`kind_rot`, `mrot`): probe pending/quincy_probe/quincy_l12_r60_cm.rec (scenario with
"canhitmoab": true -> CM lines with each circle's precalculatedOffset, SR lines with each SetRotation; seed
811805639 replays quincy_l12_r60): at rt 3033 MOAB 463 (rotation 180) is measured with MOAB 2380's -128.13.
A new bloon's SetPath sets it too (quincy_l19_r80 rt 2893: a BFB's MOABs).
NEW COVERAGE (2026-11-15): pending/moab (scenarios moab_*.json, seed 777123, rounds 60-78 single towers):
5/5 MATCH. CAUTION: a Harmony patch on Targetting.CanHitMoab (its by-ref Vector3 offset) perturbs the game:
with it installed the game aims at the MOAB's centre (the first moab_* recordings and the *_cm probes were made
so and were wrong; the patch is removed and the set re-recorded). Probes that only read (SetRotation,
RotateToTarget.ApplyRotation: SR / RT lines) are fine. DONE moab_dart_502_r60 rt 2732: a Juggernaut ball crossing two overlapping tree areas bounces off the
first in Map.areas order (ProjectileBlockerCollisionRebound.Process), and the clone's map areas were in the
asset file's object order. SimRecorder now writes "# area index name active blocker height" header lines;
Map.areas is the scene hierarchy in REVERSE (depth first by sibling index): tools/assets/export_map.py sorts
areas so. The local Tutorial / Logs map.json had only their areas reordered (export_map.py alone writes the raw bezier
path; the installed files' path (682 points with dists / speeds) comes from export_map_pair.py's later step, as
extract_all runs it: no issue). All 89 local maps' areas were then
reordered the same way, by name (plus first point for duplicate names) against a fresh export.
MORE MAPS (2026-11-15): pending/maps (scenarios map_<key>_dart_205_r40.json, land spots picked 16-22 from the
track): run tools/mod/import_paths.py <recording dir>/<Map>.map <key> first for a newly recorded map (the game's own
path points / quick table / area outlines; it now also puts the areas in the dump's order). Cubism, InTheLoop MATCH.
DONE map_treestump_dart_205_r40 (maps 3/3): the per-frame targeting uses the segment list InitTargetPathSegments keeps, from Attack.GetPathSegmentsInRange (@0x180dad8f0, not the Fast one): a segment clear from the tower is checked again from the tower plus CheckFromOffset (@0x180dac780: the first WeaponModel ejectX / ejectY) turned by RotateToTarget additionalRotation + Vector2.get_Rotation(point - tower) (= atan2 - 90). Probe scenario tools/mod/scenarios/map_treestump_dart_205_r40_seg.json (segprobe: SG / SGR lines with each PathSegmentInRange flag, AI lines for Area.Intersects hits; lines from before the .rec opens are buffered) in pending/maps_probe: segment 66 clear from (5, 22), blocked by TreeStumpBlocker from (1.40, 18.45). `seg_line_clear` in game.rs. DONE (2026-11-15): CheckFromOffset returns zero when the attack has a CheckTargetsWithoutOffsetsModel (0x184f67028 is GetDescendant<that>; 85 attack models): exported as attack "los_no_offset", Los::of. No recording exercises it on a blocker map yet. visible_segments (TargetTrack / necro / acid pool lists, the same cached list) now uses the same check (`Los`, `los_clear`); full regression unchanged.
FIXED (2026-11-15): import_paths.py keyed dumped areas by name, so maps with repeated area names (Cornfield's thirteen CornfieldBlocking1, Quad, MoonLanding, Haunted and 14 more) had every duplicate on ONE outline. patch_areas now matches each by name + nearest first point; tools/mod/repair_dup_areas.py restored the 18 affected local maps (fresh export_map.py outlines matched by each area's untouched `blockers`, ids kept, then the dump's outlines and order). Also: every path's Path.bloonsList is the one Bloon factory list (PathManager.Init), and First / Last take one global leader across paths (PathManager.FindGlobalBest; comparer INFERRED as distance until leak). maps 11/12 (Quad, Cornfield, MoonLanding, FourCircles new). DONE map_haunted (maps 12/12): the BloonGrid's buckets follow the shared factory list's order on multi-path maps too (the grid key was creation order there), and distance until leak counts to each path's leakDist, not its length (rt 813: First takes 963, 392.2 from Path's 729.59 leak, over 971, 410.1 from Path (1)'s 798.19). Cornfield's extra dump area is BaseArea, the game's runtime default (every map).
MAP TOWERS 16/16 (2026-11-15): map_quad_ace_204_r40 MATCH (moved to pending/maptowers). DONE: the cross-path First/Last leader comparison (PathManager.FindGlobalBest @0x180f6a7d0 with CompareBracketFirst @0x180dacb90 / CompareBracketLast) compares the bracket's PathSegment +0x38 = distanceUntilLeak (VERIFIED-DISASM), not each bloon's own distance until leak: rt 2534 Red 14259 on BottomtoTop segment 29 (288.74) leads Yellow 13949 on TopToBottom segment 34 (289.63). Next: more map-tower coverage (other towers on Quad / chained-path maps) or the next tower.
MAP TOWERS 34/34 (2026-11-16): + map_quad_ninja_paragon_r40 MATCH (moved to pending/maptowers; maptowers_open now holds only map_kartsndarts_druid_052_r40). DONE: RotateToTarget.Process (VERIFIED-DECOMP @0x180dd80d0) with onlyRotateDuringThrow and rotateOnlyOnThrow off calls ApplyRotation (@0x180dd7930) every frame, weapons ready or not; with Attack.HasValidTarget (@0x180daeee0: frameTarget (+0xb0, a Target struct kept until the next FindTarget) not destroyed, same setBloonId) it turns the tower to that Target where it is now. rt 182: the Paragon's reloading Sticky Bomb attack (rotate_always, a new Attack, after the MOAB's move) turns it to -3.965 while Attack 0's shurikens leave along -4.52 (the earlier note's 'aims at its rt-182 spot' was this turn, not the throw); the Sabotage zone remade at 241 uses that rotation. Tower.rot_held (id + aim offset from the bloon; INFERRED offset kept as found), applied in the all-weapons-cooling skip. Not modelled: HasValidTarget's vfunc 0x778 test.
MAP TOWERS 33/33 (2026-11-16): + map_sunkencolumns_dart_paragon_r40 MATCH (moved to pending/maptowers). DONE: ProjectileBlockerCollisionRebound.Process (VERIFIED-DECOMP @0x180cd1110) skips an area that isn't isBlocker (AreaModel +0x68) or whose height (+0x40) is below lastPosition.z (Vector3 at +0x70; SetStartPosition sets it, each Process ends by setting it to the position): rt 586, the Ultra-Juggernaut shards at z 72 (the paragon stands on SunkenColumns' raised land) fly over BlockingRight (height 50); the clone tested height >= 0 (`z_last` in collide_pass).
MAP TOWERS 42/42 (2026-11-16): + map_bazaar_wizard_502_r40, map_kartsndarts_glue_502_r40, map_mesa_ice_520_r40, map_lotusisland_sub_paragon_040_r40 (Final Strike) MATCH. map_erosion_mortar_502_r40 MATCH (maptowers 43/43). DONE (2026-11-16): the CollisionGrid query is CollisionState.Initialize @0x1824b3ed0 / MoveNext @0x1824b4110 (addresses from the SimRecorder collisionstate_method probe). Its bucket "inside" box test (all bloons of the bucket count, no distance) compares Bucket.centre, which is grid-local ((i + 0.5) x 10, (j + 0.5) x 10; the map dumps' blocker buckets show it), with the world-space query box (extent sqrt(200)), so a big query takes whole cells shifted by (-202, -168). rt 1114: Shockwave 802 at (122.08, 113.62) takes Blacks 137 / 154 away in cells (21, 19) / (20, 18), not 562 in (22, 21) at 120; 618 in (18, 17) is past the walk (rank 996 of count 961). grid_hit now does this; P-CELLCIRCLE retired. First difference now rt 3035: the clone pops Black 2671 with Shockwave 3005, which the game skips through DamageInRingRadius: 48.4 away in 2D, the bloon at z 28.2 and the blast at Position.z 8.9 (the shell lands at RandomTargetSpread's Target z, Map.GetTerrainHeight at the point; P lines: 10 / 8.9 on Erosion), 3D 52.1 < 55.5. The clone keeps the shell at 41.5 and takes the blast at 0 (the aim_z STAND-IN in the target_spread branch, and the ring test). DONE: a RandomTargetSpread Target is at Map.GetTerrainHeight there, and the instant shell takes that z (8.9 / 10 on Erosion, 0 on Tutorial); DamageInRingRadius measures z from the blast's own z (inherited from the shell). MAP TOWERS 47/47 (2026-11-16): + map_sunkencolumns_mortar_204_r40, map_mesa_mortar_052_r40, map_erosion_bomb_204_r40 MATCH first time; map_erosion_engineer_204_r40 MATCH after two fixes. (1) RandomPosition.CheckPositions (@0x180dd27f0) keeps each point with Map.GetTerrainHeight as its z, so the Sentry's ArriveAtTarget eases in over the 3D distance to 10-high land (rt 2). (2) Map.CanPlace (@0x180f513d0; constants from the DLL: -5, 5, 0.75, 250, 0.5): when the 0.75 x radius circle crosses the edge of the area holding the point, the point must also be inside another active placeable area within -5..=5 of its height whose edge the circle doesn't cross (land_clear; rt 301: (102, 101.42), 0.6 inside LandArea (2), is refused). The SimRecorder map dump now writes areaflags lines (prohibitTrackPlacement, ignoreZAxisTowerCollision, renderHeightOffset); prohibitTrackPlacement is False on every Erosion area. Still open in CanPlace: the footprint AABB terms, IsPlaceableInAreaType beyond land, and the 250 height cap. MAP TOWERS 51/51 (2026-11-16): + map_erosion_tack_204_r40, map_mesa_wizard_204_r40 MATCH first time; map_sunkencolumns_engineer_204_r40 MATCH after: land_clear takes the game's GetAreaAtPoint (the first scene area, the base last), not the clone's base first (a Sentry spot on 50-high LandRight over WaterRight at 1); Map.BlockedByBlockerZone (@0x180f4fd80) only has scene BlockerZone components (UnityToSimulation.AddBlockerZone @0x181580b50, inverse), not areas' blockerCircles, so those no longer refuse placement (STAND-IN: scene BlockerZones not exported); the BaseArea's type comes from the map dumps (map.json base_type via import_paths.py: water on Cargo / Erosion / FloodedValley / LotusIsland / Peninsula / Polyphemus / SpiceIslands, unplaceable on Geared / Infernal / MushroomGrotto / OneTwoTree / Sanctuary / SkullTweak / SulfurSprings / SunkenColumns). map_erosion_druid_204_r40 MATCH after: the attack's Target (and so RotateToTarget) is the latest throw's, ties to the lower weapon index (rt 2411: the thorns' throw turns the tower off the lightning's two frames older one). Unit tests 239 pass. MAP TOWERS 55/55 (2026-11-16): + map_polyphemus_engineer_204_r40, map_infernal_alch_204_r40 MATCH first time; map_infernal_engineer_204_r40 MATCH after: land_clear's 0..=5-above unplaceable check is Area.Intersects (@0x180f494b0 -> Polygon.Intersects @0x180f233e0), edges only, so an area holding the whole circle (Infernal / Geared's unplaceable BaseArea) doesn't refuse. map_geared_engineer_204_r40 MATCH after: Map.RotateArea (@0x180f5e130) turns every tower in Map.areaTowers for the area, Sentries included (map_logic.rs); EatBloon.EmitCash (@0x180cb98d0) replaces a full trap by its EatBloonModel.projectile (Full, AgeModel 5 s: build_game_data eat.full_lifespan), so the trap goes 300 frames after it fills (rt 2169 -> 2470). EmitCash (@0x180cb98d0) emits the Full projectile (CashModel + PickupModel collectRadius 100, AgeModel 5 s; build_game_data eat.full_cash) with min = max = (rbeCashMultiplier - 1) x cashCollected (K = 1.0 read from the DLL); uncollected, its cash goes with it. INFERRED: the clone pays no pop cash for eaten bloons, so its trap value is RBE x rbeCashMultiplier (the game pops them through Bloon.Damage and counts layers x the round's income multiplier). Note EatBloon.Collide adds GetModifiedTotalLeakDamage, not RBE, to rbeCollected (the clone uses RBE; same for these bloons). MAP TOWERS 58/58 (2026-11-16): + map_infernal_boomerang_204_r40, map_polyphemus_sniper_204_r40, map_geared_druid_204_r40 MATCH first time. Ported (decomp, not yet proven by a recording): RotateAreaAction.Process (@0x180f8d720) passes updateThrowCache on the latest spin's last frame ((frame - its start) + 1 == durationFrames) -> Tower.UpdateThrowCache -> TrackTargetSupplier.ThrowCacheUpdated (@0x180e09ec0, generatePoints) -> the next Process (@0x180e09e90) remakes and reshuffles the points (map_logic.rs logic_throw_cache). map_geared_spike_204_r40 MATCH (maptowers 59/59) after: (1) Attack.useOnTheMoveTargetting (+0xa4; Tower.PositionTower @0x180c15230 and MoveTower set it to !updateThrowCache, Map.EndTowerMovementOnArea clears it): while set, TrackTargetSupplier's GetTargets (@0x180e0b7d0) calls GeneratePoints first at every pick, and the points come from Attack.visiblePathSegmentsUnordered (path order, no Close sort). SimRecorder OM lines (new probe) show it on from rt 1 for a tower on Geared's gear (never on Tutorial): the game places the tower and the start's catch-up (GotoPostAction, Map.RotateArea with updateThrowCache off) then moves it; the clone, which catches up before placing, marks towers placed that step on a caught-up area (logic_placed_on_caught_area, STAND-IN for the order); their first points (made at placement) are Close-ordered. Spin frames set it, the spin's last frame clears it and remakes the points (logic_throw_cache). (2) RotateAreaAction.Process runs after the towers: every throw during a turn ejects from the tower's previous-frame spot (logic_spin moved after towers_phase). Next: more map towers.
MAP TOWERS 32/32 (2026-11-16, paragons): + map_kartsndarts_tack_paragon_r40 MATCH. DONE: Bloon.nonTargetable timing in the collision pass (bloon_nontarget_now): Bloon.Process clears and re-sets it on the track (Bloon.processed, cell_kind / cell_dist at the grid fill; off-track: not set), a degrade's first child (the same object) keeps it, and a bloon made since (a pop's copies: their first Process is next frame's, after that frame's collision pass) has what Bloon.SetPath (@0x180fd5050) gave it at its placed distance (its distance now; INFERRED: one held at the spawn point was placed further on); Bloon.PreCheckDamageOutcome (@0x180fd4160) gives a nonTargetable bloon no damage even when an ignoreNonTargetable projectile meets it (map_quad_ace_204_r40 rt 1627: a Spectre bomb blast spends pierce on a Red copy in Quad's entrance stretch, map_quad_ninja_paragon_r40 rt 183 / 184: a MOAB popped at 221 is still hit as its Ceramic, its copies held at 158.52 are hit, map_quad_tack_502_r40 rt 146: copies placed at 182-196 aren't). OPEN (pending/maptowers_open): map_quad_ninja_paragon_r40 (bloons exact; rt 182 the Paragon's weapon-0 throw at MOAB 260 aims at its rt-182 spot, the clone at its 181 one, so the tower's rotation (-3.965 vs -4.522) and the Sabotage zone remade at 241 differ: the game's MOAB (spawned rt 30) moves before the Paragon's attack (bought at frame 60, new objects?), but treating the Paragon's attacks as new breaks ninja / ice / sub paragons at rt 182 (tried: clearing attack_born, re-stamping it, and only for process_bloons_before)); map_sunkencolumns_dart_paragon_r40 DONE (see MAP TOWERS 33/33).
MAP TOWERS 31/31 (2026-11-16, eighth batch, tier 5s): + map_haunted_sniper_250_r40, map_mesa_bomb_052_r40 MATCH; map_quad_tack_502_r40 MATCH after: TrackTarget.IsBloonValid (@0x180d12ff0, keeping its current Target) has no nonTargetable test (FilterBloon, the angle, IsTargetLineClear unless ignoreBlockers); only a new Target (BloonManager) can't be nonTargetable (rt 635: the Inferno Ring fireball keeps a Black gone into Quad's exit stretch). Also DONE: Track::length is the game's own point distance (3D: totalPathLength) when imported, not the 2D sum of the points (KartsNDarts' tunnel dips to z -42: 35 short, 5 segments fewer); SpiritOfTheForest.GeneratePositions skips bloonsInvulnerable segments (track_seg_inv). map_kartsndarts_druid_052_r40 MATCH (moved to pending/maptowers). DONE (2026-11-16): (1) rt 481's thorn pairs are the CollisionGrid own-cell rule (every thorn in the MOAB's cell (22,19) pairs, even 11.6 away; those in (22,20) don't); the pairs on the destroyed MOAB leave pierce and health alone (H lines are health-after / pierce-after), so 481 already matched. (2) DamageOverTime.DealDamage (VERIFIED-DECOMP @0x180fe51a0) calls Bloon.Damage with ignoreNonTargetable false: PreCheckDamageOutcome (@0x180fb5650: destroyed, or IsInvulnerable without ignoreInvulnerable, or +0x218 nonTargetable without ignoreNonTargetable -> nothing) refuses ticks on nonTargetable bloons (the Spirit's zones on the MOAB's Ceramics in the tunnel, rt 482). (3) The path point of a distance is the quick table's: entry (uint)(distance / 0.01) (Path.DistanceToPointInfo @0x180f6e0d0), so the last point at or before that entry's distance (`quick_point`, used by bloon_nontarget_at / _kind and path_seg_inv): a Green at 344.80695 is on point 141 (point 142 is at 344.80457), still nonTargetable (rt 500 / 501). (4) A refused or immune DoT tick now restores the bloon's later behaviours' lastTick like an ordinary non-degrading tick (they ticked again next frame). (5) The Spirit zones run (BloonEnter) in the tower's turn after the collision pass: copies a pop made in that pass enter the zones the same frame (rt 481: the MOAB's Ceramics have Medium at -999999999 by the frame's end; the clone's zone pass runs before collisions, so those copies now enter right after the pass). DONE rt 542 / 2743 -> MATCH (2026-11-16, maptowers 35/35, pending/maptowers_open empty): (6) DamageOverTime.OnDestroy (VERIFIED-DECOMP @0x180fe5480) runs CheckTick when its mutator goes (lastTick -999999999 first only with damageOnDestroy, exported as zone `on_destroy`, false for the Spirit zones): a zone exit deals a due tick then, in the tower's turn before the bloon moves (`Game::exit_ticks`; rt 542 the Yellow takes Far + Medium, 3 layers, and its Red steps 0.52). (7) The Spirit's Zoned.Run (enter / exit) now runs right after the collision pass (it ran before it): a bloon popped in the pass never enters (rt 2743: a Zebra that came into the Far zone with its last move is popped first, its Blues carry no DoT), and a pass's copies enter that frame (replaces (5)'s copies-only pass). DONE part: Bloon.nonTargetable is set in Bloon.Process, so a degrade's first child (the same object) keeps the parent model's flag until it moves (Bloon.cell_kind; bloon_nontarget_kind in the collision check): a MOAB's Ceramic in the tunnel (bloonsInvulnerable, not moabsInvulnerable) is still hit that frame. Probe (SimRecorder "bloonscale": BS lines, trackScale / baseScale / globalBloonScale / Radius per bloon; map dump p lines now end with moabScale): pending/maptowers_probe/map_kartsndarts_druid_052_r40_bs.rec, all scales 1, MOAB Radius 21. STILL OPEN rt 481: of the 8 thorns (BaseProjectile, radius 0) near MOAB 130, the first pops it; then the game collides (HP lines) 285, 293, 301, 309, 325 with 130 as a Ceramic / Black (309, 325 after it is destroyed: the pair still forms) at 8.65-9.45 / 7.35 from its centre, and never pairs 277 / 317 at 10.44 / 10.83: an effective reach about 10 that neither the Ceramic's radius 8 (clone: 2 hits) nor the MOAB's shape kept until the next Process (clone: 4, wrongly with 277) gives; a +2 projectile radius breaks every druid recording.
MAP TOWERS 28/28 (2026-11-16, seventh batch): + map_mesa_farm_204_r40 (farm + 2-0-5 dart), map_erosion_ace_024_r40, map_sunkencolumns_ice_204_r40 MATCH; map_kartsndarts_quincy_l10_r40 MATCH after: closest_target (BloonManager.GetClosestTarget @0x180fc9bf0, RetargetOnContact's bounce) skips nonTargetable bloons (rt 1069: Quincy's arrows find no bounce in the tunnel and fly on).
MAP TOWERS 24/24 (2026-11-16, sixth batch): + map_lotusisland_sub_204_r40, map_downstream_bucc_204_r40 (water spots: area type 1 by the first holding area plus 8 footprint points, 16-22 from the track), map_quad_sky_204_r40 MATCH; map_mesa_sky_024_r40 MATCH after: a bloon's Position.z is the path's quick-table point.z plus 20 (120 MOAB-class) (Path.DistanceToPointInfoBloon @0x180f6e030; the clone had a flat 20 / 120): an arc at a Black on Mesa's 49.3 track aims at z 69.3, which sets ArriveAtTarget's 3D timeToTake (rt 1784). import_paths.py writes map.json path "quick_z" (30 local maps have non-zero heights, put on from their mapdump dumps); Game::track_qz / track_height (Bloon.Move and spawn). STAND-IN: reverse mode drops quick_z (the forward table doesn't fit).
MAP TOWERS 20/20 (2026-11-15, fifth batch): + map_bloodypuddles_mermonkey_204_r40 MATCH; map_rake_heli_204_r40, map_candyfalls_dartling_204_r40 (Locked point on the nearest segment) MATCH after: (1) MoabShoveZone acts in its heli's turn: the shove step now also runs (once a frame) before process_bloons_before moves bloons early for a newer attack (the 2-0-4's Comanche helis made the MOAB move before the shove was given: 29 shoved frames for the game's 30, rt 875); (2) ComancheDefence's Process argument is Simulation.time (RootObject.ProcessRootObject passes it; the old note "elapsed 1, never retreat" was wrong): every activation (25 / 50 / 75%, the flags cleared each round by OnRoundStarted) restamps activationTime even with all helis out, and at activationTime + durationFrames (900) the helis retreat; made 50 past the edge they're there already and are destroyed at once (rt 2308); (3) a pass-1 AddBehaviorToBloon (e.g. Laser Shock) is never added to a copy the hit made (no M add on a copy in its pop frame in the whole recording): a copy keeps the mutator it copied with its timer (rt 1720: 42 frames left, gone by 1774, so the Black isn't popped 2 extra layers); INFERRED: a copy without it still gets it (removing that broke rt 1720). Only for DamageOverTime effects: a copied emitter (Super Glue's splat) is initialised again on the copy and the re-add stands in for that (glue_005 / glue_025 lost a splat otherwise). Exported AddBehaviorToBloon after-damage effects carry "kids" (cascadeMutators). DONE map_cornfield_beast_204_r40 (maptowers 20/20): (a) the 2-0-4's Condor (a grapple pet whose tier has an AirUnit with no pattern) logs PM lines: the harness now compares its bird (Tower.air.pos, the pet's spot during its first frame) as a plane; (b) keepPickingUpBloons' TargetCheck (@0x180dc7a30: bloon distanceTraveled >= the destination segment's max, then within range of the AirUnit) measures to a bloon newer than the bird at its frame-start spot (gyr_at; rt 2873, a Black 31.4 away after its move, 32.4 before, isn't taken at keep range 32). Tried and wrong: limiting GetDestinationPathSegment to visible / targetable segments (rt 689 broke).
MAP TOWERS 16/16 (2026-11-15, fourth batch): + map_encrypted_tack_204_r40, map_sunkencolumns_super_204_r40, map_haunted_desperado_204_r40 MATCH. DONE (quad ace, Neva-Miss): TrackTarget's new targets skip nonTargetable bloons (Targetting.GetTargets / GetGlobalBest / BloonManager.GetClosestTarget all test Bloon +0x218 and IsInvulnerable), judged as Bloon.Process left the flag: a bloon newer than the projectile at its frame-start distance (bloon_nontarget_at; rt 432, a Black at 212.885 just out of TopToBottom's stretch was still in it). The flag is set by Bloon.Process, SetPath and UpdatePositionAlongTrack; WillDamageBloon refuses a nonTargetable bloon too (not ported: no case yet). The point index is the quick table's pointIndex at (int)(distance / 0.01), the same as the last point at or before it. DONE map_quad_ace_204_r40 (maptowers 16/16): the cross-path leader (PathManager.FindGlobalBest) compares the paths' bests by their PathSegment.distanceUntilLeak (the segment each is filed on), as BloonManager.GetTargets' First bracket comparer does: rt 2534, Red 14252 popped in that frame's collision pass (Path.Process runs after the CollisionChecker), so Red 14259 on BottomtoTop segment 29 (288.74) leads Yellow 13949 on TopToBottom segment 34 (289.63) although the Yellow's own distance until leak is less. BloonManager.GetTargets (@0x180fcacc0) sorts its brackets with a comparer for First / Last / Close (TargetType statics +0x18 / +0x30 / +0x48), unsorted otherwise.
MAP TOWERS 12/12 (2026-11-15, third batch): + map_cubism_sniper_204_r40, map_highfinance_mortar_204_r40 (point on the nearest targetable segment), map_quad_druid_204_r40, map_bazaar_alch_204_r40. DONE (quad druid, Heart of Thunder bolts on a map with invulnerable entrance and exit stretches): (1) the bounce search (BloonManager.GetTargets) skips nonTargetable bloons and lists only targetable segments; (2) its brackets are unsorted, path by path in PathManager order, each path's segments entrance first (the clone sorted by distance until leak across paths; on one path both agree); (3) PathSegment.GatherPathInfoData (@0x180f6ce20) takes a segment's bloonsInvulnerable / moabsInvulnerable from DistanceToExtraPointInfoBloon at its centre, and Path.IsSegmentInRange (@0x180f6fa50) never lists a segment with both, nor a bloon-invulnerable one for cantTargetMoab (or a MOAB-invulnerable one for onlyTargetsMoab; not ported: no attack here sets it): Game::path_seg_inv, track_seg_inv, folded into path_seg_ok; (4) a bolt whose Target is nonTargetable sits on it and starts its delay (Lightning.Process sets hitTarget off after CollideBloons whatever happened), like the refused hit.
MAP TOWERS (2026-11-15, set pending/maptowers): other towers on maps with mechanics, at the dart scenarios' spots: map_kartsndarts_bomb_204_r40 (tunnel), map_workshop_boomerang_204_r40 (belts, chained paths), map_sunkencolumns_wizard_024_r40 (tower on raised terrain), map_bazaar_ninja_204_r40 (two spawners). Recorded back to back: maptowers 4/4 MATCH. Second batch: map_workshop_spike_204_r40, map_cargo_ice_204_r40, map_erosion_glue_204_r40 MATCH (maptowers 7/7). DONE (workshop spike): PathManager.GetPathSegmentsInRange (@0x180f6ba10) skips a path only when Path.isHidden (+0x21) and not isActive (+0x20), so a TrackTargetSupplier / TargetTrackOrDefault also lists an inactive path's segments (the Spike Factory's piles land on P3-Extra; pops 0, weak coverage). import_paths.py now writes map.json path "hidden" (put on the 6 local maps with hidden paths from their mapdump dumps); Game::idle_segs / visible_points (the bloon targeting's own segment lists still have only active paths: no bloons on the others). DONE map_kartsndarts_engineer_204_r40 (maptowers 8/8): the First / Last leader (Path.Process's best, PathManager.FindGlobalBest) is worked out from the bloons' frame-start distances (path_leads uses prev_dist): Path.Process runs near the top of Simulation.process. SimRecorder probe "proclist_from" / "proclist_to" (recorded frames) writes PR lines (Simulation.process in order: index, type, id, destroyed); pending/maptowers_probe/map_kartsndarts_engineer_204_r40_pr.rec shows CollisionChecker, Removeables, PathManager, Spawner, ..., then towers / weapons / bloons / projectiles in creation order (Sentry 2606 after Black 2259), so at rt 2833 the Sentry acts after 2259 moved past Green 2015 and still takes 2015, the leader as the frame began. DONE (sunkencolumns wizard_024): NecromancerZone.OnBloonDegrade (@0x180d4c220) skips a degrade only when the graveyard manager's last (bloon Id +0x14, layerId +0x170) is the same, so a bloon degraded twice in one frame gathers twice (rt 1599: Yellow 1038 to Green to Red; Game::grave_last); the first child stays subscribed (the object's delegate). This replaces HYPOTHESIS P-GRAVESUB (a heard degrade used the subscription up). Note: SimRecorder logs BufferedRandom.Next(max) as R m lines (the graveyard pick, the undead's path draw): scratchpad rngx-style aligners must include them.
MAPS 56/56 (2026-11-15): + CoveredGarden, GlacialTrail, LastResort, LostCrevasse. DONE CoveredGarden: CycleAreasAction ported (PerformAction @0x180f7b680; index = GetCurrentRound / roundsPerRotate; with invert area (k - index) % n for k = 0 destroyed, the rest made: INFERRED order from the recording, round 40 without WindowUpperLeft, round 41 without WindowLowerLeft; at a round's end GetCurrentRound is already the next round's index). AfterRoundTrigger.OnRoundSet (@0x180f7a500) now re-checks TriggerCond(1) when the round is set (logic_round_set: the compare harness and set_round; RotateArea turns at once there, Geared). Map.GetTerrainHeight counts unplaceable areas for the tower's z (probe RT lines: z 200 in WindowLowerLeft, 0 once it's destroyed). CoveredGarden's map.json got area ids (two BushesUnplaceable told apart by position). DONE KartsNDarts (pending/maps/map_kartsndarts_dart_205_r40 MATCH; probe maps_probe/*_seg): the tunnel's points 276.6-345.8 have PointInfo.bloonsInvulnerable (map.json path invuln / moab_invuln, 9 maps; Game::track_inv). Bloon.Process sets nonTargetable (Bloon +0x218) from DistanceToExtraPointInfoBloon @0x180f6dc40: point i AND point i+1 flagged (bloon_nontarget), MOAB-class from moabsInvulnerable. A nonTargetable bloon is skipped by targeting (the 2-0-5 drops its Ceramic at rt 428, retargets at 437) and by Projectile.IsCollisionValid (@0x180cac350) unless ProjectileModel.ignoreNonTargetable (+0x78, exported as ignore_nontarget): darts touching a Ceramic in the tunnel do no damage and spend no pierce (rt 438).
MAPS 51/52 (2026-11-15): + AnotherBrick, Balance, Cracked, Ravine, Blons, BloodyPuddles, Carved, Infernal, CandyFalls, FiringRange, FrozenOver (recorded back to back: the owner wants no pauses). DONE Balance: Spawner.StartRound (@0x180f753e0) resets the spawn junction and PathManager.Reset (@0x180f6c840) every path's entry / exit Splitter.nextPathIndex to 0 each round (Game::routs cleared in start_round). OPEN CoveredGarden: 60 projectile position frames differ (bloons exact).
MAP TOWERS 88/88 (2026-11-17): + map_lotusisland_bucc_052, map_cracked_desperado_420, map_spillway_boomerang_420 (_r40) MATCH first time; map_haunted_beast_240_r40 MATCH after: (1) RandomPosition's water spots use Map.CanPlace's area rules as land does (`area_clear(p, r, kind)`: the point's area a placeable type, unplaceable areas 0..5 above not crossing the 0.75 x radius circle, an edge crossing needing another placeable area): the Piranha's spawner skipped (14.46, 6.61); (2) SingleEmmisionTowardsTarget aims at Target.Position = the bloon's Position + the Target's circle offset (`emit_target_off`); (3) ArriveAtTarget.Process (VERIFIED-DECOMP @0x180c870f0) keepUpdatingTargetPos (targetPos = Target.Position each Process while valid), rotateToTarget (RotateToTarget @0x180c87720: AngleBetween within maxTurnAngle), positionAboveMoabTypes (z 181 boss / 121 MOAB): exported (`arrive.keep_update / rotate / max_turn / above_moab`, bloon `isBoss`); a shot following a bloon older than itself is placed (and arrives / expires) after the bloons move (`Game::arrive_follow`, `follow_expire`), as the process list has it; (4) CreateProjectileOnExhaustFraction collideOnSubProjectile (CheckFraction @0x180ca3500): each new projectile CollideBloon's the shot's still-valid Target at once (`Exhaust.collide_sub`: line_hits + instant pass with pop_after_move). MAP TOWERS 83/83 (2026-11-17): + map_kartsndarts_village_230_r40 (Village buffing a 2-0-5 Dart) MATCH first time; map_darkpath_super_302_r40 MATCH after: a map blocker circle outside the 40 x 33 collision grid is in no bucket (the clone clamped it into the edge row: CliffNonPlace2's r 31.95 circle at row 34 killed a shot at rt 956 that the game's flies on until its age ends it at rt 972). DONE (2026-11-17): map_coveredgarden_quincy_l15_r40 MATCH (re-recorded; maptowers 84/84). It was a recorder artifact, not a game rule: the game's InputManager.CreateTowerAt refuses Quincy at (-18, 48) (log: 'placed Quincy at -18,48: False'), so SimRecorder forced it with TowerManager.CreateTower at (x, y, 0): Position.z 0, areaPlacedOn -1 (probe pending/maptowers_probe/map_coveredgarden_quincy_l01_r40_az with the new read-only `areaprobe` flag: AC / AZ / ACP lines for Map.CreateArea, FindAndDestroyTowersIfInInvalidLocations and Map.CanPlace with a tower). SimRecorder now writes `# forced k` and the harness gives that tower `Tower.z_fixed` 0 (`Game::stand_z` for a tower's height). Recordings made before 2026-11-17 08:00 lack the marker: a forced tower on raised ground needs re-recording. Still not modelled (no recording needs it yet): Map.FindAndDestroyTowersIfInInvalidLocations / Map.CanPlace when areas are made mid-game (sells towers CanPlace refuses unless TowerModel.ignoreAreaChanges; else a new area sets areaPlacedOn and Position.z = height + renderHeightOffset). MAP TOWERS 81/81 (2026-11-17): + map_peninsula_bucc_420_r40 MATCH first time (2703 pops), map_workshop_village_420_r40 MATCH (weak: the 4-2-0's ballista never finds a target at (100, 62); a Village buffing a neighbour still wants a map recording). MAP TOWERS 79/79 (2026-11-17): map_peninsula_mermonkey_204_r40 MATCH (moved to pending/maptowers; maptowers_open is empty). Last fix: a nested pop's final list (two layers at once) makes the game's new objects at their final distances, so a tranced copy there takes originalBloonPos from its final spot (rt 3375: a tranced Zebra's three Pink copies). History, oldest first: MAP TOWERS 77/77 (2026-11-17): + map_quietstreet_farm_204, map_scrapyard_desperado_204 MATCH. Then map_peninsula_mermonkey_204_r40, first difference went 487 -> 1705 -> 1740 -> 1905 -> 1935 -> 3139 -> 3375 -> MATCH after: water_at is Map.GetAreaAtPoint's area (Peninsula's BaseArea is water: no water range on land); the Trance Totem goes on the Mermonkey's spot with no placement test; a Trance outlasts its layer count on children; tranced children are made at the parent's orbit spot, a collision-pass copy holding its first step (TranceState.new), and the final spacing pass leaves them there; a tranced bloon's first trance step clears unplaced / fresh. DONE (2026-11-17, rt 1704 -> 1740): Path.Process (VERIFIED-DECOMP @0x180f6fe60) files a bloon on a segment only while offTrackCount (+0x224) is 0, else sets hasOfftrackBloons; GetClosestTarget (@0x180fc9bf0), when no segment gives one and the map has off-track bloons, walks BloonGrid.GetInRange(q, distance, margin 40) for the first off-track, live, targetable one passing the filter with Map.IsTargetLineClear (closest_target and the seeker's twin skip tranced bloons in the segment pass, then that grid pass). DONE (rt 1740 -> 1905): RefreshPierce.Process (VERIFIED-DECOMP @0x180cd54b0) refreshes once lastRefresh (creation time, then the refresh time) + intervalFrames <= now; intervalFrames = Math.Round(interval x 60) (ctor @0x1811f93d0), x Tower.GetTotalRateModifier (@0x180c0ef90: first WeaponModel rate mutated / GameModel's) truncated when isBuffedByRate (exported `refresh_pierce_rate`: Druid, Mermonkey). The 2-0-4 totem's 0.234 s is 14 frames, the clone waited 15 (a float counter to 14.04). DONE (rt 1905 -> 1935): Projectile.IsCollisionValid (VERIFIED-DECOMP @0x180c8d840) with canCollisionBeBlockedByMapLos calls Map.IsTargetLineClear from the projectile's Vector3 Position, so only blockers taller than its z count (a TridentAOE made at z 51 on a tranced Black hits past the 40-high Blocking area); the clone passed z 0. DONE (rt 1935 -> 2223): MermonkeyTrance.Initialise (VERIFIED-DISASM @0x180fbecb0; the decompiler drops it as unreachable, the stores are at @0x180fbedf5) sets elapsed 0, offTrackCount + 1, enteredOrbit 0, isInSequence 1, sequenceEndedAt 0, rotation 0, towerToOrbit null and originalBloonPos = Path.DistanceToPointInfoBloon(the bloon's own distance).point; PostDegrade copies the parent's state except originalBloonPos, so a copy returns to its own track point (Blue 608, made at 322.0525, stops within a step of it; the clone gave copies the parent's `orig`). DONE (rt 2223 -> 3139 / 3385): the trance step cleared a copy's first-step hold (unplaced / fresh) even with the Trance only cooling down (back on the track): now only in sequence (Yellow 1511, a copy of a cooling-down Black, holds its first frame as every copy does). DONE (rt 3139 -> 3375): an attack's off-track pick among tranced bloons in one grid cell goes by Path.bloonsList order (the grid fill's), not creation order (rt 3133: tranced Zebras 2472 / 2307 in cell (2, 1) from the Mermonkey, the newer 2472 is ahead in the list and taken). Tested and rejected: the fill's cell (cell_pos) for tranced bloons breaks mermonkey_003 rt 969 (its rt 963 pick needs the cell at the pre-move position). DONE (rt 3375 -> MATCH): see the line's start. SimRecorder has an `SG path segment id:dist,...` probe (frames proclist_from..proclist_to; not recorded yet). Earlier, rt 1704: the trident's RetargetOnContact (BloonManager.GetClosestTarget @0x180fc9bf0: path segments within reach, nearest first, their bloons) takes tranced Black 495 (dist 326.0, seg 46, 66.5 from the trident) over Blue 463 (seg 47, 59.5); so the game files a tranced bloon on a segment other than (int)(distance / 7): probe which (Path.AddBloon / Path.Process for off-track bloons). map_winterpark_beast_204_r40 MATCH (maptowers 78/78; the _gy probe re-recording in pending/maptowers_probe matches too) after: the Condor's idle move waits a frame within snapDistance of its hovered tower (UpdateMovement checks against the Target(hoveredTower)'s position); bird_dest_segment takes targetable segments only (no line of sight); and the snatch's distance test reads the bloon as the bird's Process sees it: PR lines (proclist_from / proclist_to) show the pet tower made after that frame's Spawner emissions (beast_001: Bloon 428, then Tower 436, GyrfalconPattern 451; WinterPark: GyrfalconPattern 573 before Bloon 588), so a bloon listed after the bird hasn't moved yet (prev_dist), one before it has (Tower.cseq, set as fly_birds first initialises the pet).
MAP TOWERS 75/75 (2026-11-17): + map_tinkerton_super_204, map_thecabin_ninja_204, map_underground_glue_204, map_patspond_bomb_204 (_r40) MATCH first time.
MAP TOWERS 71/71 (2026-11-17): + map_ascent_dartling_204_r40 (re-recorded with a Locked point: a Dartling scenario without one follows the real mouse, IN lines), map_winterpark_ace_204_r40, map_streambed_druid_204_r40 MATCH first time; map_skulltweak_heli_204_r40 MATCH after: ComancheDefence.Process (@0x180d0bdf0) retreats the helis once activationTime + durationFrames <= time whatever the activated flags (round 41's start cleared them; the heli made at rt 726 goes at 1625), and its re-arm on activationTime + cooldownFrames is sandbox only (Simulation +0x2d0 is sandbox; recording map_rake_heli_204_r40 has none at 2909).
MAP TOWERS 67/67 (2026-11-17): + map_shipcapture_engineer_204, map_mushroomgrotto_spike_204, map_midnightmansion_sniper_204, map_darkdungeons_tack_204, map_sanctuary_ice_204, map_sulfursprings_bomb_204, map_tinkerton_wizard_204 (all _r40) MATCH first time; map_threeminesaround_alch_204_r40 MATCH after: Bloon.Move sets the whole Position, so a bloon's z (height) is the track height at its new distance, set in move_bloon_track where its position is (the update at the start of the move had it one frame stale: rt 449, a MOAB at 217.7077 on z 121.842, not 121.897; the potion's ArriveAtTarget eased over the 3D distance to it). A wind carry or a trance keeps its own z (they return before the track move).
TIER-5 MAPS (2026-11-28, pending/t5_maps: each tower at 5-0-0 on another map, CHIMPS r40): 24/25 on the first compare. OPEN: map_infernal_super_500_r40 rt 974, positions only (18 frames): the True Sun God's main attack aims at Black 2750's spot after that frame's move ((-133.83, -87.37) game) where the clone takes its spot before it ((-134.28, -88.19)); its sub-towers 721 / 746 at 973 aimed at the earlier one in both: the tower's process place relative to that bloon.
KNOWLEDGE MAP TOWERS (2026-11-28, pending/mk_maptowers: one maptowers scenario per tower with all knowledge): 22/26 first compare. map_rake_heli_204_mk 3052 -> 599 bloon frames: ComancheDefence minis now take the parent's target type (P-MINIMODE; a Lock parent leaves them locked at their made-at spot), Retreat locks them at their made-at spot with canMoveOutsideScreen and HasRetreated destroys them within 5 (VERIFIED-DECOMP). OPEN there: rt 2253, the first retreat step: the game's mini held at the edge keeps its velocity (-49.36 in y) and steps from it, the clone's is larger (its stored velocity while clamped). Open too: map_bazaar_alch_204_mk / map_bazaar_ninja_204_mk (a projectile from rt 1 / 6: on Bazaar in Standard mode the game makes 8 synced draws before the first logged one (the clone's draw sequence fits the game's first shuffle from index 8; pending/_test/map_bazaar_ninja_204_std, Standard without knowledge, the same; CHIMPS none, Tutorial Standard none). SimRecorder logs draws only once InGame's Simulation exists, so these are during map setup; suspect Bazaar's four Palm Trees removables (2 each?) in Standard (Removeable.Initialise @0x180f70fa0 draws nothing; look at Map.Initialise / SetActiveRemovables / the props), or log BufferedRandom draws from Simulation creation on), map_geared_spike_204_mk (rt 1199, a pile 0.04 off).
HERO MAPS (2026-11-28, pending/hero_maps: each hero at level 10 on another map, ability at 400; gen_map_scenarios.py --tower --level --radius 10 --tag): 10/17 after the Bloon Trojan fix (map_encrypted_benjamin: random-target candidates by segment across paths). OPEN: map_cargo_silas (rt 481: Frostbite's DetonateEffect on the MOAB takes Silas:Regular:Freeze in the clone (MOAB back to full speed), the game keeps it slowed: which "Freeze"-keyed mutator Detonate picks (Ice:Regular:Freeze is there too) or what the game slows it by after; 2026-11-28: DetonateEffect.Collide (VERIFIED-DECOMP @0x180cb8d70) is Mutable.GetTimedMutatorByKey(tag) per tag, Damage(dps x timeLeft / 60), RemoveMutator; HP after (110) matches, so both sides took the 100-frame Silas:Regular:Freeze: the game's MOAB is then frozen again by something applied after the detonation that hit (collision order of the freeze vs the detonate), the clone's isn't); map_blons_dand (rt 1620: the transformed DanD's First throw (the 20th, the alternate StompProjectile, radius 34.5, pushes bloons back 20) goes to Yellow 1535 at 117.20 in the game; the clone's First takes Zebra 1687 at 136.89 (-99.86, -79.72 game), in its visible segments (0, 15..21), as the game's own B lines place it there at 1619: why the game's First passes it over (camo? its segment?) is open); map_winterpark_corvus (rt 2249: the Spirit, MainProjectile hovering at the map's bottom edge (9.0 / 9.2, -116), heads right in the game, left in the clone: the Spirit target family); map_middleoftheroad_obyn (rt 1269: shot 239 kills MOAB 231 (H health 126), then the Wall of Trees (Collidable, damage 9999999, distribute, pierce 9999999) hits it at health 0 and its four Ceramics never show; the clone keeps them whole (MOAB distributeDamageToChildren false cuts the overflow): read Bloon.Damage / RecieveDamage for a bloon already at 0 health this frame; 2026-11-28: Bloon.Damage (@0x180fb10e0) queues into pendingDamageTasks (+0x238) while isDamaging (+0x240), run by ExecuteDamageTask later; PreCheckDamageOutcome (@0x180fb5650) refuses only a destroyed bloon (+0x21), so a MOAB at 0 health not yet destroyed still takes the Wall's 9999999: the clone has no pendingDamageTasks queue; model that order next); map_ravine_obyn FIXED 2026-11-28 (Brambles takes the next point of its own twice-shuffled TrackTargetSupplier list, not the segment nearest the leak; the Totem's onlyTargetPathsWithBloons: no throw while bloons are out but none on a path it sees, P-PATHSBLOONS); map_alpinerun_adora (rt 623, 12 bloon frames: Adora's shot 1311 (made 622, pierce 7) hits 926, 991, 88, 744, 983, 975 in the game; the clone's takes Black 753 (512.68, not hit in the game) among them: a collision candidate / order difference), map_erosion_corvus (rt 1142, the corvus_l10 family: Corvus at (0, 0) after Spirit Walk, a Haunt pick), map_fourcircles_etienne (the drone family), map_geared_churchill (#5 802 vs 862; 2026-11-28: the clone's Churchill turns with GearArea 1186 (to (-11.9, -65.2) game frame by rt 801) while the game's W lines keep him at (-36, -58) all run and the recording has no OM lines; he is inside that gear both as caught up and unturned, so why the game's Map.RotateArea leaves him (areaTowers / AreaPlacedOn for a hero or his footprint?) is open; the 4-unit 'offset' noted before was a misreading of the table, the clone's bloon spots are the game's; Tower areas are now registered at creation (Game::area_of, Map.areaTowers), no change in maptowers / maps / engineer), map_quad_dand 2318 -> 4 bloon frames (2026-11-28: SingleEmissionAtTrackExit on Map.GetTrackEndPoints' paths (no PathBoss), and CreateProjectileOnAbilityActivate.IsActive while its projectiles live, so a pre-leak Magic Barrier waits for the forced one's barriers; left: rt 2685, a Red the 2122 barrier pushes 13.9 less in the clone) not looked at further.
MAPS 82/82 (2026-11-16): every map with a dump has a 2-0-5 Dart scenario (Logs has its own set): + SkullTweak, SpiceIslands, Streambed, SulfurSprings, TheCabin, ThreeMinesAround, Tinkerton, Underground, WaterPark, WinterPark, all MATCH first time. AncientPortal and MuddyPuddles re-spotted with gen_map_scenarios.py --near (their first recordings' bloon positions; old ones in pending/maps_old): both MATCH with real hits now. Next: other towers on the newer maps (maptowers), starting with maps with mechanics (ShipCapture, MidnightMansion, MushroomGrotto, DarkDungeons, Sanctuary).
MAPS 72/72 (2026-11-16): + PartyParade, PatsPond, Peninsula, ProtectTheYacht, QuietStreet, Sanctuary, Scrapyard MATCH first time; ShipCapture MATCH after: ShipCaptureController ported (map.json logic.ship_capture from export_map_mechanics.py: each side's paths; ShipCaptureControllerModel.GetLeft/RightShipStatus @0x181131a10 / @0x181131a20 by round index; OnRoundSet / OnRoundStart -> UpdateActivePaths @0x180f8f010: a side's paths active iff its ship is docked, on a state change), with path deactivation (Action Path active=false: LogicState.inactive, the spawn route and spawn tracks skip them; bloons on them carry on); and Game::leak_dist uses maximumDistanceUntilLeak (until_leak) only for a path with an exit router (PathSegment ctor @0x180f6d050), else leakDist (ShipCapture's untilLeak is float.MaxValue: First tied every path). Remaining maps without scenarios: SkullTweak SpiceIslands Streambed SulfurSprings TheCabin ThreeMinesAround Tinkerton Underground WaterPark WinterPark.
MAPS 64/64 (2026-11-16): + AncientPortal (pops nothing: weak), Ascent, DarkDungeons, LuminousCove, MuddyPuddles (pops nothing: weak), OffTheCoast MATCH first time; MidnightMansion MATCH after: Path.speed_mult takes its segment from the quick table (quick_point), so just past a point t runs over 1 (rt 81: a MOAB 0.0026 past the 10x -> 1x point steps at x 0.999825), and its map.json logic was stale (re-exported: the CycleAreasAction event that swaps the magic-fire blocker pairs every 2 rounds; SimRecorder AA lines, a new per-frame area-change probe, show the swap at the round change, rt 819). MushroomGrotto MATCH after: EnablePathTargetZoneAction (EnablePathTargetZone @0x180f7c900) ported: the dark track (PointInfo.disablePathTargeting everywhere) is targetable on the segments within an enabled zone's range of its object; enableOnInit zones at the start (map.json logic.target_zones, action EnableTargetZone; export_map_mechanics.py). A scratch re-export of every map's mechanics changed no other events. Remaining maps without scenarios (21): OffTheCoast done; PartyParade PatsPond Peninsula ProtectTheYacht QuietStreet Sanctuary Scrapyard ShipCapture SkullTweak SpiceIslands Streambed SulfurSprings TheCabin ThreeMinesAround Tinkerton Underground WaterPark WinterPark (each: import_paths.py, gen_map_scenarios.py, record).
MAPS 40/40 (2026-11-15): Erosion DONE. RotateToTarget.ApplyRotation (@0x180dd7930) aims from the tower's Position through Vector3.ToDisplaySpace (display y + 10, or the throw-marker height), then ToSimulationSpace: in f32, y' = (y + z / tan60) - (z + 10) / tan60, which rounds differently from y - 10 / tan60 once z isn't 0 (aim_origin_y; probe pending/maps_probe/map_erosion_dart_205_r40_sr: RT lines show the tower at z 10, target (51.395832, 56.187622, 128.2) -> -115.85982). Used at the main aim sites, the ability turn and rotate_always; GetOrigin (offset_rot) sites unchanged. Next: more maps (about one batch of 4 an hour), the 7 maps without dumps, other towers on raised maps.
MAPS 39/40 (2026-11-15): + FloodedValley (pops nothing: weak), SunkenColumns. DONE SunkenColumns: a tower's Position.z is Map.GetTerrainHeight where it stands (InputManager.QueryPlacementPosition @0x180f83240: the first active area holding it, unplaceable / type 5 skipped, height + renderHeightOffset); lines of sight start at that z (Attack.GetPathSegmentsInRange @0x180dad8f0; Map.IsTargetLineClear skips areas no taller) and so do its shots (tower_height). Game::terrain_z, Area.render_offset. STAND-IN: the origin's entity height term (vtable 0x228) taken as 0; z from where the tower is now. OPEN Erosion (new spot (134, 102), pops 2015; old recording pending/maps_old/map_erosion_dart_205_r40_spot2.rec): rt 582 a projectile's y is 95.56948 for the game's 95.56949 (1 ulp; bloons stay exact), 51 position frames. The tower's rotation is already an ulp off (-115.85983 for -115.85982) aiming at MOAB 131 (z 128.2 on Erosion's raised path); the same 1 ulp before the terrain-z change. Ruled out: adding the tower's terrain z (10) to the aim lift (DISPLAY_TOWER_HEIGHT) throws everything off, so the lift stays 10. Next suspect: the MOAB circle offset (kind_rot / mrot) on a path with z, or the target point CanHitMoab picks.
MAPS 38/38 (2026-11-15): Geared DONE (back in pending/maps). RotateAreaAction ported (map_logic.rs Action::RotateArea, logic_spin / logic_turn_area): Initialise rotationPerFrame = rotation / duration x 1/60 (the model's radians run the other way), durationFrames = duration x 60; PerformAction queues the next frame; Process turns the area by (spins running) x rotationPerFrame until durationFrames pass; Map.RotateArea turns the outline / holes about AreaModel.pivotPoint and each tower on it (Vector2.RotateAroundPoint by -angle, f32 sin / cos; RotateTower adds the angle to its rotation). Exported by export_map_mechanics.py (RotateArea with the pivotPoint object's world position, world_pos); Geared's map.json got its area ids by name so its logic exports. STAND-IN: the start-round catch-up (GotoPostAction with the trigger count) turns the areas only; the game's round-40 start state disagrees with a plain count (tower +90 deg, outline 225 deg), so the compare harness places a tower where the game's first W line has it on maps whose logic turns areas (logic_turns_areas). Not modelled: pets / grounded air units / tower-made areas turning.
MAPS 37/37 (2026-11-15, Geared moved to pending/maps_open): + MiddleOfTheRoad, Encrypted. CAUTION: the real game froze during FloodedValley (the ~19th launch in ~70 min, batches of 4 with 90 s pauses): batch stopped, game closed. Not yet recorded: FloodedValley, SunkenColumns (scenarios exist). Keep to about one batch of 4 per hour. Stopping a batch's background task leaves record.sh running (it relaunches the game): kill it too.
MAPS 35/36 (2026-11-15): + SpaPits, Chutes, AdorasTemple. OPEN Geared (pending/maps_open/map_geared_dart_205_r40, out of the maps set): MapEvent 1199 (AfterRound 1, everyNthRound 1, repeating) runs RotateAreaAction 1197 (area 1186, 45 deg over 4 s) and 1200 (area 1204, 108 deg); a tower on a gear turns with it (the game's W position moves from rt 803: (86.75, 10.75) on; the scenario asked for (-8, -68), so the start-round catch-up / StartMap already moved it). The clone has no Geared logic at all (map.json has no "logic": export_map_mechanics.py's areas didn't line up) and no area / tower rotation. Needs: RotateAreaAction (decompile), the catch-up rotations, towers on rotating areas, then re-check. Use a different map for coverage meanwhile. Decompiles in research/dumps/decomp/RotateAreaAction/: PerformAction @0x180f8d600 (pushes round+1 onto spinList, adds the Process once), Process @0x180f8d720 (per frame; a spin ends after durationFrames), RotateAreaBy @0x180f8db70, GotoPostAction @0x180f8d190 (catch-up: Map.RotateArea(area, n x rotation - currRotation) then the models); still to read: Map.RotateArea / RotateAreaAroundPivot (towers, paths, blockers on the area).
MAPS 32/32 (2026-11-15): Workshop DONE: First across chained paths counts from Path.maximumDistanceUntilLeak (the exit path's leakDist, else totalPathLength + the exit router's paths'; PathSegment ctor @0x180f6d050 sets distanceUntilLeak = it - the centre). Imported from the dump as map.json path "until_leak" (import_paths.py; all 83 maps patched), Game::track_until; leak_dist and seg_until_leak (was HYPOTHESIS P-SEGLEAK: length - centre) use it. Next: more maps in batches of 4 (left without a recording: run gen_map_scenarios.py on the remaining mapdump maps), and the 7 maps without dumps.
MAPS 31/32 (2026-11-15): + Spillway, SunsetGulch, BloonariusPrime. DONE BloonariusPrime: import_paths.py matched dumped paths by nearest first point and swapped PathStandard / PathBoss (same start; also SpaPits' PathBeginner / PathE): it now matches by name first (dump names can hold spaces: Quarry's "PathStandard 1"; read up to "active="); both maps re-imported. DONE (part) Workshop: MapMods.bloonSpeed 1.5 -> Map.mapWideBloonSpeed (+0xc0), a factor of Bloon.get_TotalSpeedFrames (@0x180fb8c20; the clone had 1): map.json "bloon_speed" (export_map_mechanics.py; only Workshop has MapMods), Game::map_speed in the move, knockback redo, pop children's first step and bird release. And every path's Path.spawnDistance / leakDistance now come from the dump (import_paths.py "spawn" / "leak", -1 = none; all 83 local maps patched; MapPath.spawn / leak; dropped in reverse mode): Workshop's PathStart crossing gave 71.06 for the game's 71.07. OPEN Workshop rt 1727-1728: the game's 2-0-5 fires at rt 1727 aiming down-right (projectiles at (101.5, 54.4) / (104.1, 56.0) at 1728), the clone fires at 1728 at Zebra 1524 (440, x 57.97); all the Zebras are on the belts at y = -1. Check which bloon / path segment the game targets (First across Workshop's 15 chained paths: untilLeak per path?).
MAPS 29/29 (2026-11-15): + Erosion re-recorded at (102, -48) (still pops nothing: round 40's bloons don't pass it; weak coverage), OneTwoTree, Cargo, Quarry. DONE Cargo / Quarry: a path the map logic turns on (Path action: Cargo's PathSpecial, Quarry's PathMoab, by AfterRound 39 or PreBloonSpawn Moabs) got only its Track; track_ends / track_segs / track_rot / track_seg_ok now get its entries too (Game::path_ends / path_seg_ok), so its bloons are held at its spawnDistance - radius x 1.25 like any path's (the MOAB at 106.24 = 132.49 - 26.25). gen_map_scenarios.py also falls back to 30-40 from the track (Spillway's wide channel). Next batch recording: Spillway, BloonariusPrime, SunsetGulch, Workshop.
MAPS 25/25 (2026-11-15): + Tutorial, Hedge, EndOfTheRoad, TownCentre (one batch of 4, 90 s apart: no NK trouble). DONE Erosion's refusal: AfterRoundTrigger.triggerOnceIfRoundMissed (TriggerCond @0x180f7a5b0, CheckIfTriggered @0x180f79f20: TriggerCond(0) || TriggerCond(1) at the start, then the trigger count; with the flag, a round index past `round` fires once and sets hasTriggeredFromRoundSkip, after which a count of 0 always fires). The clone's catch-up only fired on the exact round, so a round-40 start kept Erosion's round-18 / 36 land (LandArea 4067 under the refused (-44, 78)). Exported as AfterRound "missed" (export_map_mechanics.py; the 8 local maps with such triggers patched from mechanics.json: erosion, onetwotree, cargo, quarry, polyphemus, bloonariusprime, sunsetgulch, workshop). gen_map_scenarios.py applies AfterRound area actions fired by the start round before picking a spot (Erosion now (102, -48) on LandArea (4); old recording in pending/maps_old). Next batch recording: Erosion, OneTwoTree, Cargo, Quarry.
MAPS 21/21 (2026-11-15): + DarkPath, Downstream, Polyphemus, LotusIsland, Erosion. gen_map_scenarios.py now judges a spot by the FIRST area holding it (Map.areas order; BaseArea last is the fallback, water on Polyphemus) and 8 footprint points, widening to 12-30 from the track when 16-22 finds nothing. OPEN Erosion: the first spot (-44, 78) on a LandArea the game refused (no W lines; INFERRED: that land has eroded by round 40 via map logic), the clone placed it anyway; the scenario now uses (144, -48) on LandArea (5), which pops nothing (weak coverage). Model the erosion events / placement validity, then re-record a spot in range.
MAPS 16/16 (2026-11-15): + Mesa, HighFinance, Rake, Bazaar. Bazaar has two PathSpawners on one object; GetComponentInChildren takes the first (AlternateRoundSplitter: round 40 on Path2, 41 on Path1), export_map_mechanics.py took the last (fixed; only Bazaar has two). That exporter also wiped map.json "logic" when areas weren't in scene order (they are now in Map.areas order): it now accepts areas whose ids match (Bazaar's logic restored). CAUTION: re-running export_map_mechanics.py on other maps was safe only after that fix.
MAP COVERAGE (2026-11-15): tools/mod/gen_map_scenarios.py <mapdump dir> <Map> ... writes map_<key>_dart_205_r40.json (a land spot 16-22 from the track, 6 clear of track / water / unplaceable areas, nearest the path's middle). ParkPath, AlpineRun, Resort, Skates recorded: maps 7/7 MATCH. Spillway: no spot found (check its area types). Next: more maps in batches of 4-5 (each launch logs in to NK), then other towers on maps.
DONE (2026-11-15): 83 maps have the game's own paths / quick tables / area outlines and order imported
(tools/mod/scenarios/mapdump/mapdump_<key>.json, 60-frame runs, dumps in research/dumps/recordings/pending/mapdump;
then import_paths.py <Map>.map <key> for each). LEFT (their dump runs failed: no mode screen): -ouch (its map id
isn't the key; try "#ouch"), castlerevenge, darkcastle, enchantedglade, springspring, trickytracks, xfactor
(probably locked / special maps in this profile). A failed run leaves the game waiting on the menu: close it.
CAUTION: that ~85-launch batch left the real game stuck on its title screen (each launch logs in to NK): record in
small batches with pauses, no retry loops.
Next: the next hero / tower if the shop gains one; otherwise more crosspath coverage (e.g. Quincy with
other towers' MOAB-class targets on curves, where this shared offset matters most).

### Next tower: Skywarden (2026-11-13)
All towers and 12/12 paragons are exact. Skywarden has 34 scenarios (tools/mod/scenarios/sky_*.json) and no recordings: recording them into pending/sky (2026-11-13), then compare (`sh tools/rec/compare.sh sky`) and work through them. First findings (sky_000, before the batch finished): weapons same, first off at rt 21: the bolt slows 7.5 -> 7.167 -> 6.833 (TravelStraitSlowdown active: DamageBasedAttackSpeed.CreateMutators @0x180d19990 makes a mutator per stack from 0 and one is always on, so the models are run-time copies); DONE (2026-11-13): slow_frames for towers with damage_speed; damageCap (OnBloonDamaged @0x180d19ee0) as damage_speed.cap in rage_add; the 4xx BurstWeaponIncreasingArc as burst + arcs (randomAngle per shot); CreateDistanceProjectileOnExhaustFraction n = (int)(|Target.Position (pr.aim) - tower| / distanceInterval) (CheckFraction @0x180c9d8a0). MATCH (pending/sky, 34 recorded 2026-11-13): sky_000 (+ close / last / strong), 001, 002, 010, 020, 030, 100, 200 (11/34). Distance projectile: n from the Target's Position after the bloons moved (spawn_exhausted; sky_030 rt 557), with the aimed collision circle (Exhaust.target_off from pr.inst_off, set for arrive shots too; sky_040 rt 47: MOAB front circle 48.94, n 4). ArriveAtTarget z eases to the Target's Position.z (arrive_tz; sky_040: the arc climbs 7 -> 119.6 to a MOAB, so its blast at z 120 is over the entrance trees). DONE (2026-11-13): Galvanized stages + stun (Game::galvanize after the hit's damage; stage 1 on a projectile's first hit, then min(v, 2) + 1, Stun on stage 3 + first hit: stunDamage + a SlowMutator for mutatorDurations[bloon id] (from the GalvanizedProjectile's BloonTagDamageOverrideModels: Moab / Ddt 2, Bfb 1, Zomg 0.5 for the x-4-x) or stunDuration): sky_040 / 032 MATCH (13/34). NOT YET: GalvanizedBehavior's magnet / chain lightning, the stage passed to children. WINDLASH (3xx and the 4xx / 5xx bolts; decompiled research/dumps/decomp/Windlash + WindlashBehavior): Windlash.Collide (@0x180cf8360), if Bloon.WillDamageBloon: no Windlash mutator -> mutators[0] only on this projectile's first hit (hitBloon); with one of stage v (mutator +0x84): v > 1 -> EmitArrows (@0x180cf87d0: the WindlashArrow projectile, pierce 4 damage 1, e.g. sky_400 rt 102 two at the hitting bolt's direction +-45 from the bloon), v > 2 -> EmitWindVacuum (@0x180cf8f10); then the old ones removed and (first hit ? mutators : mutatorsWithoutWind)[min(v, 2)] added. WindlashModel: windlashDuration 2, distanceMin 10 / Max 20, windInterval 0.5, speedMultiplier 1, affectMoab false. The bloon side, WindlashBehavior (model fields: distanceMin +0x30, distanceMax +0x34, speedMultiplier +0x38, windInterval +0x3c, windlashDuration +0x40, stage +0x44, an ignore-MOAB flag +0x48, applyWind +0x49 (the `mutators` set have it, `mutatorsWithoutWind` not)): Initialise: lifetime 0, windActive false, stage, applyWind. Process (@0x18103c220): lifetime + 1; at (int)(duration x 60) the Windlash mutators go; else ProcessStage1, then with applyWind and not windActive interval + 1 and at (int)(windInterval x 60) StartStage1. StartStage1 (@0x18103c530): unless windActive / !applyWind / MOAB-class (unless the flag) / tag bits 0x1000 or 0x8000 / !Bloon.IsBloonValidForPushback: windActive, interval 0, offTrackCount + 1, Bloon.Move(-(BufferedRandom.NextDouble x (max - min) + min)) (max above a constant: the bloon's distanceTraveled instead). ProcessStage1 (@0x18103bf10): while windActive, target = Path.DistanceToPointInfoBloon(distanceTraveled); within (speedFrames x const)^2 of it: offTrackCount - 1, windActive false, interval 0; else position += Normalize(target - position) x bloonModel.speedFrames x speedMultiplier. PORTED (2026-11-13): Game::windlash_hit (after the hit's damage: arrows at stage > 1 from the bloon, with the hitting projectile's Rotation as emit_rot and emit_dir_rot (its ArcEmission carries EmissionRotationOffProjectileDirection [-45, 45, centre]) and its z; then stage min(v, 2) + 1 / 1, applyWind on the projectile's first hit) and Game::windlash_step (start of move_bloon: lifetime, interval, StartStage1 through push_back + the MoveWithWind carry, windActive cleared when the carry ends). sky_320 now off at rt 298 (was 223), sky_420_close at 153 (was 79). The arrows' spread: ArcEmission.GetDirection (@0x180c37590) takes the rotation its behaviours give (EmissionRotationOffProjectileDirection.OnGetDirection @0x180c3c100: k x angleInBetween + the projectile's Direction rotation + start, centred -(n-1) x step / 2) and adds - angle / 2 + offset + k x slice on top: the 3-0-0 / 4-0-0 arrows (angle 45, [-45, 45, centre]) +-45, the 3-2-0's (angle 0, [45, -45, centre]) 88.06 / 43.06; now sky_320 off at 298, sky_400 at 105, sky_420_close at 153. DONE (2026-11-13): EmitWindVacuum (stage 3): the WindVacuum made at the bloon's Position (sky_400 rt 176: (-100.73, -22.9)), then travelling along the nearest path segment's track from its distance; DamageBasedAttackSpeed.Process runs after its tower's weapons (update_rage after towers_phase: sky_400's rate goes 72 -> 66 at rt 177 but the burst's next shot waits for 178); the alwaysEmptyClip override is armed by IsReloadReady as the weapon's frame ended, with that frame's rateFrames (`empty_chk`), and its point is raised by the weapon's ejectZ with useThrowMarkerHeight (`empty_raise`); the old WindlashModel -> WindModel stand-in in build_game_data.py removed (it blew a popped MOAB's Ceramics back at once, sky_500 rt 571). sky_400 now off at rt 1928 (was 176). DONE (2026-11-14): Windlash runs in collisionPass -1 (before the DamageModel): a hit that pops a MOAB still sends its stage-2 arrows (sky_500 rt 571); the arrows may hit the bloon they came from (sky_400 487 / 497 on 432), the vacuum may not, nor its children (layer pushed; sky_520 rt 301: H lines with pierce unchanged, no wind roll); the mutators are kept through a degrade and copied (`parent_wl`; a copy's behaviour not processed in the pop frame: `fresh`); WindlashBehavior.Process runs after the bloon's own move (move_bloon -> move_bloon_track, then windlash_step) and ends, every frame, with Position += Normalize(track point - Position) x speedFrames (Process tail @0x18103c220), so a carried bloon goes 2 x speedFrames a frame and the push frame steps back once (sky_300 rt 2585-2588 exact); StartStage1 clamps at spawnDist - radius x 1.25 and checks IsBloonValidForPushback; CollideReducePierceForBloonStateModel (pass -1, before the immune bounce) draws one synced NextDouble per hit (Collide @0x180c9cf60; its percentChance 50 against a 0..1 draw never adds pierce; `pierce_draw`, sky_300 rt 28 on a Lead); the old WindlashModel -> WindModel stand-in is gone. Draws in sky_300 now match to rt 2642. OPEN (probe recording research/dumps/recordings/sky_300_wl.rec, SimRecorder WI / WD / WS lines: WindlashBehavior Initialise / OnDestroy / StartStage1 with object pointer and interval): (1) DONE (2026-11-14): StartStage1 runs right after Initialise, inside Windlash.Collide (pass -1, before the damage) on the hit bloon (sky_400 rt 2008: a push draw on a Blue the hit destroys), and on each copy a degrade of a Windlash bloon makes (`WlState.start`, run after the hit's damage in child order; validity at the copy's spaced distance: sky_400 rt 3050, a Zebra's fourth Pink near the entrance not blown); a re-hit's old behaviour going ends its carry (OnDestroy: offTrackCount - 1); copies of a blown bloon aren't carried (a Windlash carry isn't a mutator) and show at its Position until their first Process (`at_parent`), else on their track spot (sky_300 rt 2555); a MOAB-class pop drops the Windlash (sky_500 rt 571, sky_520 rt 301). Now sky_300 to rt 3350, sky_400 3068, sky_320 2081, sky_500 747, sky_520 309. DONE (2026-11-14, sky_300 MATCH, sky 14/34): the sky_320 rt 2081 "double push" was the WindVacuum's own WindModel (distance 20-40, speedMultiplier 2: carried 2 x speed + the Windlash tail); a WindlashBehavior made in this frame's collisions doesn't process until the next frame (`fresh` on new behaviours; sky_500 rt 747), but an older one does on a bloon a WindModel just blew back (sky_320 rt 2081); only copies are fresh after a degrade (the first child keeps the bloon's behaviour); a behaviour expiring while it carries its bloon goes before ProcessStage1 (no move that frame) and OnDestroy ends the carry (sky_300 rt 3350). Now sky_320 to rt 2360 (1 ulp in the tail step's y), sky_400 to 3068 (a pooled behaviour's stale interval: Pink 3489 made at 3050 blown at 3068), sky_500 773, sky_520 581. (2) DONE (2026-11-14): Initialise does NOT reset interval (0x78), so a pooled WindlashBehavior comes back with its old one. Factory`1<WindlashBehavior> (shared generics; SimRecorder's map dump now logs factory_method addresses: Flush @0x1829c94d0, Create @0x1829c8be0, CreateBehavior @0x1829c8540 in this build; fields up +0x10, pool +0x18, freePtr +0x38, createdSinceLastFlush +0x3c): Create: created + 1, pool[freePtr++] when one is free, else a new object appended; Flush(false) every 60 frames (FactoryFactory.Flush, FF lines): each destroyed object in [0, freePtr) swaps with pool[--freePtr] (index rechecked), then the free tail keeps max((int)(0.9 x free), min(created, free)) (0.1 @0x183e4fef0) and the rest are dropped; up = pool[0, freePtr). Replays every WI / WD of sky_300_wl and sky_320_wf (SimRecorder WF lines: freePtr, created, up, pool) exactly. Ported: Game::wlf_* (create in windlash_hit and for copies after the hit's damage, destroy on expiry / re-hit / bloon removal / a pop that ends the object (damage wrapper)), flushed with the other factories. sky_400 now to rt 3454. OPEN: sky_400 rt 3451: two Windlash interval pushes in one frame take the frame's draws in the other order (the clone's bloon process order); sky_500 rt 773: four Windlash arrows each pop four stacked bloons in the game, the later ones hitting children the earlier ones made in the same collision pass (1494, 1503 ...); the clone's arrows don't find those children (CollisionGrid membership of a new child: its object's dead bloon still in the grid?). DONE (2026-11-14): sky_520 MATCH (sky 15/34). Weapon.Process (@0x180c50670) uses overrideTargetPosition whenever it is set (ClearTarget, SetTarget at that point) and clears it at the end of every Process; the miss was the clone's fallback for a frame whose weapon pass left no record: it checked IsReloadReady with this frame's rate (85 after a rage stack) instead of last frame's (93), so it aimed at the override point; the check is now taken at the start of the tower's turn, before the rate is recomputed (WeaponState.empty_chk). Burst shots thrown at the empty-clip point (its Target at (x, y, 20), 20 @0x183e4fc48) are made at z 20 and eased to 20 (WeaponState.empty_throw; sky_420_close rt 318, emittedFrom.z 20), and CreateDistanceProjectileOnExhaustFraction measures to that point (the shot's exhaust spot) when the Target isn't a bloon (rt 322: pierce 4 + 5); sky_420_* now to rt 2305-3021. DONE (2026-11-14): every Factory`1 trims its free objects at the flush (max((int)(0.9 x free), min(createdSinceLastFlush, free)) kept, the rest dropped: trim_pool for Factory<Bloon> and Factory<Projectile>); sniper_paragon_r40 now to rt 1868 (was 642), every synced draw matching to rt 3507: (a) AddBehaviorToSingleBloon.Collide (@0x180c81f70) with chance > 0 draws one NextDouble (the Insights' chance is 100 against a 0..1 draw) after applyOnlyIfDamaged's WillDamageBloon; with firstHitOnly it returns once its object hasCollided, which a pooled object keeps: the Insights mark goes on once in the whole run (paragon_probe: one M add, rt 181), ported as Projectile.single_used / Game.single_free (objects freed at the projectile flush); (b) the Supply Drop: the attack's random target drawn the frame the between-rounds weapon fires (rt 1622, 12 draws), the EmissionOverTime (initialFireDelay 2 s, 0.5 s apart, 10) with EmissionSupplyRandomTarget (OnEmit @0x180c3ce60, GetTargets MoveNext @0x180c4d360: r and angle draws, IsPointOnMap(-mapBorder), 100 tries): crate at a spot 7-400 from the tower, its Target 7-30 on (the crate goes there next frame, z 2); the crate's CreateProjectileOnExhaustFraction (durationfraction 0.3 of 5 s) is another EmissionOverTime (10 Collectables 6 frames apart, each arriving at a spot 7-30 from the crate, altSpeed 100). DONE (2026-11-14, sniper_paragon_r40 MATCH, paragons 12/12): (c) a shrapnel turning for a bloon made in the same frame after it (the Ceramics of the MOAB its shot popped) aims at its spot before it moved (born, then cseq: sniper_paragon_r40_pool rt 213); (d) an EmissionOverTime made by a projectile's exhaust (the crate's Collectables) goes on in that projectile's Process, after the towers (po rt 2104: the paragon's shot and shrapnel get their pooled objects first, so the stale emmisionIndex 3 that seeds TrackTargetAfterDelay's System.Random(emmisionIndex + time) went to the wrong shrapnel at 1856); (e) a weapon's EmissionOverTime object is kept, so its next Emit skips the initial delay (Emit sets initalDelayStartedAt / delayCompleted only once; rt 3507: round 41's first crate the frame the Supply Drop fires); (f) what EmissionOverTime.Process makes isn't the weapon's ProjectilesCreated (no Offset / AngleToMapCenter draw on the fire-frame crate). Factory`1.Flush (@0x1829c94d0) RemoveRange's the trimmed free objects for good: the PO probe's pointers that come back later are new objects at a freed address (compare the stale emmisionIndex, not pointers: RRBTD6_POLOG prints the clone's as its 5th field). The round-end FactoryFactory.Flush(true) (FF 1) keeps only min(created, free) (trim_pool force). Probe recordings: research/dumps/recordings/pending/paragon_probe/sniper_paragon_r40_pool.rec (PO / XO, matches to rt 2952: an Explosion only in the game), research/dumps/recordings/sniper_paragon_r40_po.rec (PO / XO / FF, to rt 1022). Copies of a blown bloon also take its spot as their frame-start position (prev) for the next collision pass (sky_500 rt 773: Windlash arrows pop them; now to rt 2984). DONE (2026-11-14, sky 21/34: sky_500, 502, 502_close / last / strong, 420_close MATCH): bloons move in creation order (cseq, a first child keeping its parent's), not the clone's Vec order (swap_remove scrambles it): two Windlash pushes in one frame take the frame's draws older bloon first (sky_502_last rt 2533, sky_400 rt 3076). DONE (2026-11-14, x-5-x lightning rods; sky_050 / 250 now to rt 497-500, sky_052 to 436): LightningRodEmit.Collide (@0x180cc9580, pass -1): activeCooldown (int)(3 s x 60), counted down in Process (EmitOnDamage.Process @0x180cbbf50); if WillDamage and no tower rod within minEmitDistance 10, the rod at the bloon's Position (EmissionAtClosestPathSegment range 99999 @0x183e4fe00), the tower's rotation, the bolt's z (`rod_emit_hit`); Thunder Charge's ActivateLightningRodZap (Activate @0x180e05320, Process @0x180e059e0, Emit @0x180e053c0): duration 15 s, zapCooldown rate x 60 when no unlisted rod is left (list cleared), a found rod goes in rodIgnoreList even while animationDelay (delayPerJump x 60) only counts down, Emit from the tower (first rod) or emitPosition along a ThunderLightning line to the rod (`rod_zap_step` / `rod_zap_line`; reproduces sky_050's zaps at 121, 157, 193, 229, 249, then every 20 frames); SlowModel.chance (Slow.Collide @0x180cde360: a synced draw, nothing when chance < draw; the zap's 35% stun); Galvanized.Stun's Bloon.Damage counts as another OnBloonDamaged for DamageBasedAttackSpeed (rt 288: rate 72 -> 66), its duration is picked after that damage (a MOAB it pops: a 3 s Ceramic), the stun mutator has no layer count (children keep it) and the hit's copies take it. NOT YET: LightningRodManager.OnBloonDamaged's zaps (rods zapping a bloon within their radius hit by Energy / Plasma damage; zapCooldown 0.5 s), the ability's support zones (projectile speed, ricochet, damage bypass). DONE (2026-11-14, sky_050 / 250 MATCH, sky 23/34): the Galvanised stage goes on to a degrade's children and the hit's copies (a MOAB-class pop drops it); the collision loop follows its candidates by bloon id, as one hit's cascade (a stun popping several layers) can swap-remove more than the hit bloon (sky_050 rt 497). DONE (2026-11-14, sky_052 MATCH, sky 24/34): ActivateLightningRodZap processes after its tower's attacks (rt 496: the attack takes a Black the zap then destroys); a shot the collision pass found arrived goes off where its Target died later that frame (ArriveAtTarget.OnBloonDestroyEvent @0x180c86d60 SetTarget's a point Target; `Exhaust.arrive_target`, `destroyed_now`; rt 436); a bloon the spawner emitted last frame is on the zap's GetInLine (rt 456); a throw whose bloon died before the release eases in over the 2D distance (rt 502) and, with an emission rotation offset (the Skywarden's 0), the tower keeps its facing at the release (rt 560); offset 0 also turns the tower as the throw starts (rt 496). DONE (2026-11-14, sky_400 MATCH, sky 25/34): a WindlashBehavior processes in its own place in the process list (its creation; a re-hit makes a new one), not its bloon's: the move loop orders a bloon with a made behaviour by the behaviour's creation (`WlState.seq`; recording sky_420_strong_ot rt 2302, WS for 1557, 2473, 2294: neither the bloon factory's order, the Windlash factory's, the path list's nor the bloons' creation order). SimRecorder `"bloonfactory": true` writes BF lines (Factory<Bloon>.up with ids; up is only rebuilt at a flush, so new bloons show after it), and RRBTD6_BFLOG prints the clone's (BFC); recording research/dumps/recordings/sky_420_strong_bf.rec. The game's round-end FactoryFactory.Flush(true) empties the dead MOAB from the bloon factory (BF at sky_420_strong_bf rt 1837), but flushing the clone's bloon factory there broke sub_paragon_r40 rt 3441 (an object reused through the round end): left out, OPEN. DONE (2026-11-14, sky_420_last MATCH, sky 26/34): a Windlash carry ended by a re-hit leaves the bloon (its first child too) met by the next frame's collision pass at the carried spot (`Bloon.coll_hold`; sky_420_strong rt 2720, arrows 7 from a Blue's track spot pass it, blown 20 off; sky_420_last rt 3338, arrows 10.2 from a Green's track spot hit it, 8 from its carried one); sky_420_strong now to rt 3539, sky_320 36 frames off. INFERRED: the bloon's collision-grid entry moves only with its next Process. OPEN sky_420_strong rt 2304: Yellow 2473, new that frame at its parent's spot (-102.79, dist 227.77), then moves 1 x speedFrames a frame toward its track point with its distance held (only the Process tail, no ProcessStage1): a copy off its track (offTrackCount from its carried parent?) whose own behaviour isn't blowing; the clone carries it 2 x (sky_400 rt 3050's not-blown fourth copy instead walked its track: find what differs, e.g. with a probe of offTrackCount on copies). A weapon that gains its burst with an upgrade starts the clip full (the behaviour is new, Initialise: currentCount = count; sky_upgrades_r30 rt 1327, now to rt 2636). OPEN sky_upgrades_r30 rt 2630: the 5-1-0's second burst shot winds up at the override point (tower held at 68.69 from 2626 to 2636), so its burst check at the end of 2629 saw rate 85 (the frame's hit, H 921 882, already in), while in sky_400 at rt 177 the same check saw 72, not that frame's 66 (the tower turns at 178): find what differs (DamageBasedAttackSpeed vs BurstWeaponIncreasingArc process order per tier, or which hit changes the rate in which frame: OnBloonDamaged / currentDamageThisFrame timing). sky_300 rt 2584 (a bloon 1.8 further back). DONE (2026-11-14, sky_004 MATCH, sky 27/34): Chilled.Collide (@0x180c99c50, pass -1): only if WillDamageBloon, on the projectile's first such hit (hitBloon, `chill_hit`), nothing over its slow already on (GetMutatorById on the slow mutator's id, the MOAB one sharing it), a MOAB-class bloon with affectMoab at moabStageOneSlowMod (0.9; sky_004 rt 80). A slowed bloon's step is speedFrames of (multiplier x speed) (SlowMutator.Mutate @0x18121e5a0 set_Speed; sky_003 rt 2603, a chilled Pink's step rounding at 256); the Chilled slow goes when one hit pops 2 layers or more at once, not after two single-layer hits (INFERRED per-hit DepleteMutatorsForNumLayers: the clone's layers 2, reset to 2 after each hit; sky_004 rt 1910 / sky_003 rt 2555 and 3467: sky_003 MATCH, sky 31/34). NOT YET: the Chilled stage mutators (v > 1 SlowNearby @0x180c9b870, v > 2 EmitIceShrapnel @0x180c9a170 once, then mutators[min(v, 2)]; moabStageTwoSlowMod); Chilled.Initialise doesn't decompile (PIC branches) and disasm.py picks another method by name. sky_320 rt 2360: 1 ulp in a carried Blue's y on a vertical segment (x -50.799995 vs the track's -50.8): the clone's Windlash carry isn't WindlashBehavior's own Normalize(DistanceToPointInfoBloon - Position) x speedFrames step (Process @0x18103c220). DONE (2026-11-14, sky_005 MATCH, sky 28/34): Chilled's stage (`Bloon.chill`: set to 1 or raised to min(v, 2) + 1 on every hit that will damage, for chilledDuration 2 s, kept by children) puts the bloon in the Freeze state, and CollideReducePierceForBloonState (@0x180c9cf60) then gives the hit its extraPierce back, whatever its draw (sky_005 rt 2326 / 2328: draws 0.60 and 0.32, pierce kept; the field it compares at pierceModel +0x40 isn't the serialized 50). The stage still counts in the frame it ends (sky_205 rt 3383, a stage from 3263: sky_205 MATCH, sky 29/34). DONE (2026-11-14, freeze state, part 1): EmitOnDamageWithState (OnBloonDegrade @0x180cbafd0 / OnBloonDestroy @0x180cbb010 / TryEmit @0x180cbb160; no Collide): a degrade the projectile made (mustBePopped: of a bloon it destroyed) passing FilterBloonType (ids) and FilterBloonStates (Freeze mutators) emits FrozenRemains at the bloon (EmissionAtClosestPathSegment), the bloon in its collidedWith (`Proj.state_emits`, `Game::state_emit`); FrozenRemainsExplosionModel exported as another exhaust (same fields as CreateProjectileOnExhaustFraction). sky_025 now to rt 1997. OPEN sky_025 rt 1997: the second of a FrozenRemains' two blasts hits the Reds the first just froze (pierce used, M add of the freeze again) but does no damage; WillDamageBloon (@0x180fd6ae0) is immune & model properties (the freeze Mutator @0x1811e9860 ORs Frozen 0x10 in; the blast's immune is 12) then GetModifiedBloonDamage (@0x180fb33b0) through the bloon behaviours: the freeze mutator also adds behaviours (its +0x88 model, a FreezeImmunityRemovalModel from +0x90); one of them must zero the damage (BloonProperties: Lead 1, Black 2, White 4, Purple 8, Frozen 16, so 12 doesn't cover Frozen). Not the freeze either: at rt 2101 another FrozenRemains blast (1050) hits Red 726, frozen no more (M add ... before -1), and again only freezes it (H 1050 726 1 0); these Reds (first children of Blacks a blast popped 5 layers) take no damage from the Frigid blasts at all: look at what a 5-layer pop leaves on them (a mutator / model change: compare with Reds that do take blast damage). DONE (2026-11-14, sky_420_strong MATCH, sky 30/34): a bloon off its track spot (a copy still at its blown parent's Position) popped by a hit keeps that Position (and frame-start position) for its first child, the same object: the final respacing no longer puts it on the track (rt 3539: two Windlash arrows each take a copy, the second meeting the Green the first left at the parent's spot). Bloon.Damage and Bloon.Degrade can't be Harmony-patched (Il2CppInterop trampoline throws in Buffer.Memmove and perturbs the run). REMAINING sky groups (first diffs): x-5-x lightning rods (050 / 052 / 250, rt 49: a rod projectile at the track start); 3xx: the explosion's WindlashModel (windlashDuration 2, distance 10-20, windInterval 0.5) and, in 320 / 420 / 502 / 520, a contact ArcEmission (2 shots +-22.5 deg off the hitting projectile's direction from the bloon hit; sky_320 rt 223: 511 / 521 at 88.06 / 43.06 from (-76.26, -22.9)) plus EmissionAtClosestPathSegment (decompiled: Emit @0x180c382c0 takes the closest path segment within a constant range of the eject point and emits `count` projectiles whose TravelAlongPath starts at the segment's distance (+0x28) - i x spacing, Target set to the segment when invalid); 400 / 500: the burst (sky_400: bolts at rt 79 / 90 / 101, 11 frames apart, each at the tower's aim with 3 synced draws before it and 1 after; the angleIncreases override bent them and was removed: OPEN which emission it bends) and, from rt 102, the closest-segment shots (487 / 497 at -107.96 / -17.96 from (-139.28, -22.9)); 003 / 205: the Freeze state system; upgrades_r30 rt 1342. PREVIOUS NOTE - GalvanizedModel (on the x-3+-x blast; decompiled research/dumps/decomp/Galvanized): Collide (@0x180cbf710), if Bloon.WillDamageBloon: no Galvanised mutator -> mutators[0] (stage 1); with one, its stage value v (mutator +0x80): v > 2 and this projectile's first hit (hitBloon) -> Stun; then the old ones removed and mutators[min(v, 2)] added (stage 2 / 3). Stun (@0x180cc0270): unless the bloon has the stun mutator, Bloon.Damage(stunDamage 10) and the stun mutator for mutatorDurations[its type] or stunDuration 3 s (x 60), stunSpeedMultiplier 0. Model: duration 2 s, radius 30, turnStrength 0.3, maxAngle 160 (magnet: magnetBloonProperties Purple / Glass), chainLightningDamageTypes Sharp / Shatter -> GalvanizedProjectile (pierce 4, damage 3). sky_040 / 032 rt 303: the MOAB 188 -> 174 (4 + 10) and stopped from 304; The stages are AddBehaviorToBloonMutators (Galvanized.Initialise: id Galvanised, the model, stage 1 / 2 / 3) putting GalvanizedBehavior (Assets.Scripts.Simulation.Bloons.Behaviors; decompiled in research/dumps/decomp/GalvanizedBehavior: Initialise, OnBloonDamaged -> EmitProjectile (chain lightning on chainLightningDamageTypes), OnProjectileEnter / ProjectileFilter / UpdateRotation / IsTargetInSeekAngleRange (the magnet: projectiles within radius turned toward the bloon by turnStrength, maxAngle), Process, OnDestroy) on the bloon; the stun is a SlowMutator (stunSpeedMultiplier). then wind (3xx: WindModel / WindlashModel / TravelAlongPath / EmissionAtClosestPathSegment); sky_003 / 004 / 005 / 025 / 032 need the Freeze state system (bloons slowed from rt 28 / 49 / 80). NOT MODELLED: DamageBasedAttackSpeed.roundStartAdditionalTimeBonus (+0x80, added to the idle timeout; only reset to 0 in OnBloonDamaged in the methods decompiled; its setter not found). NOT EXPORTED AT ALL (tools/assets/build_game_data.py has none; tiers using each): every tier: CollideReducePierceForBloonStateModel, DamageImmunityBypassModel, DamageModifierForBloonStateAndTypeModel (a bloon "state" system: heat / frozen...; on the base tiers they only act on bloons already in a state, e.g. DamageModifierForBloonStateAndType: bloonStates [Freeze], types Blue / Green / Yellow / Pink, x1 +0, so a lone Skywarden's low tiers don't need it; x-x-3+ AddHeat makes states). Fields: AddHeatToBloonModel heatAmount -2000 (AddHeatToBloon.Collide @0x180c84050: OverheatTrigger.AddHeat on the bloon's OverheatTrigger behaviour, if it has one; only 10 OverheatTriggerModels exist (a boss's), so on ordinary bloons it does nothing); the bottom path freezes bloons itself from x-x-3 (FreezeModel), so the Freeze-state effects act from x-x-3 (SlowModel from x-x-4 / x-5-x). ORDER: the x-x-0..2 / top / middle recordings first (no states), then the state system for x-x-3+. 4xx burst (BurstWeaponIncreasingArcBehaviorModel interval 0.15 s / 9 frames, count 3, angleIncreases 35 / 45 / 55, alwaysEmptyClip): ProjectilesCreated (@0x180c6cf50) arcIndex + 1, currentCount - 1; under 1 it resets (count, arcIndex 0), else weapon.lastEmission (+0x6c) = intervalFrames - rateFrames (+0xa0) + now (roundTime or sim time by the weapon's flag +0x59), so the next shot comes intervalFrames later; Process (@0x180c6cb20) with alwaysEmptyClip waits for Weapon.IsReloadReady; GetRandomArcEmission picks the arc. Decompiled in research/dumps/decomp/BurstWeaponIncreasingArcBehavior. Middle path: x-4-x ActivateRicochetSupportZoneModel (ability: towers in range 48 / tower range get mutator ThunderAbilityRicochet for 9 s: shots bounce up to 2 times, Close, distance 100, delay 0.05 s); x-5-x LightningRodEmitModel plants LightningRod projectiles (AgeModel 12 s round time, radius 26 scaled by tower radius / 48) whose LightningRodModel zaps a Lightning (pierce 5, damage 40, zapCooldown 0.5 s) when LightningRodManagerModel sees Energy / Plasma damage; ActivateLightningRodZapModel (ability: rate 0.25, damage 50, piercePerJump 8, delayPerJump 0.05, duration 15).; CollideReducePierceForBloonStateModel [Freeze] extraPierce 1, percentChanceOfPierceReduce 50 (a random draw per hit); StatePoppedBasedPierceModel [Freeze] buffDuration 1 s, pierce x1.5; DamageImmunityBypassModel properties Frozen / None.; x-x-2+: StatePoppedBasedPierceModel; x-x-3+: AddHeatToBloonModel; x-x-4+: EmissionAtClosestPathSegmentModel, EmitOnDamageWithStateModel; x-x-5: FrozenRemainsExplosionModel, BloonTagDamageOverrideModel (also x-3+-x); x-4+-x: ActivateRicochetSupportZoneModel; x-5-x: LightningRod / LightningRodManager / LightningRodEmit / ActivateLightningRodZap; 1+-x-x: FilterHighestTowerTierModel; 4+-x-x: BurstWeaponIncreasingArcBehaviorModel, CamoBlockZoneModel.

Status (2026-11-15): sky 39/39 (5 new scenarios: sky_galv_dart, sky_rod_super, sky_ricochet_dart,
sky_chill_pair, sky_ricochet_r34), every tower and paragon exact. Ported for them:
- Galvanized chain lightning (OnBloonDamaged @0x180feec30 / EmitProjectile @0x180fede60): a hit whose DamageModel
  type is Sharp / Shatter emits the GalvanizedProjectile at the bloon, Target the bloon, its layer in
  collidedWith; a lightning whose Target is in its collidedWith sits on it and waits its delay; the stage and
  the chain go to a degrade's copies (first-hit stage 1 too); targetLast lightning searches Last (TargetType
  statics are 24-byte structs: none 0, first 0x18, last 0x30, close 0x48, ..., random 0xa8).
- Galvanized magnet (Process @0x180feefb0, ProjectileFilter @0x180fef1f0, IsTargetInSeekAngleRange @0x180fee990,
  UpdateRotation @0x180fef420): TravelStrait projectiles whose DamageModel immunity has Purple + Glass (Plasma /
  Energy) in the zone (radius 30, last frame's) turn by 0.3 x AngleBetween(dir, Target.Position - pos), clamped
  to 160, toward their own Target (aimed circle; a dead Target's cached spot, `aim_cache`). The behaviour runs in
  its own process-list place (`galv_seq`): projectiles made before it have moved (turn for their next move),
  newer ones haven't (turn and redo this frame's move); a new behaviour (every stage set / raise, a copy's)
  fills its zone from its second Process (`galv_zone_skip`).
- LightningRodManager.OnBloonDamaged (@0x180d32ea0): another tower's Energy / Plasma hit (the bloon popped or
  not) within a live rod's radius emits the rod's Lightning at the bloon; cooldown zapCooldown x 60.
- ThunderCharge's ProjectileSpeedMutator (@0x180e25680) ADDS speedIncrease to every TravelStrait speed
  (`speed_add`; the dart 350 + 200).
- Chilled.SlowNearby (@0x180c9b870) on a hit of a bloon past stage 1: bloons within slowRadius 8 of the
  projectile's frame-start spot get a radiusMultiplier 0.8 slow of their own (none in the projectile's first
  collision pass: its zone fills in its Process); EmitIceShrapnel (@0x180c9a170), once per projectile past
  stage 2: IceShards from the hit bloon at the shrapnelCount closest other bloons within shrapnelRange.
- ThunderCharge's ricochet zone (RicochetMutator.Mutate @0x180e26bf0): every TravelStrait, non-Instant
  projectile of a tower in the zone gets the zone's RetargetOnContact (distance 100, 2 bounces, delay 0.05 s,
  Close), after its TravelStrait (`Buffs.ricochet`); sky_ricochet_r34 bounces from rt 767 MATCH.
Skywarden: every behaviour the scenarios reach is exact. Next: the next tower (or more Skywarden
crosspaths if a new behaviour turns up).
- DONE: MoveWithWind is its own bloon behaviour in creation order: an older WindlashBehavior steps before a
  MoveWithWind attached later (sky_320 rt 2360, y - 0.729 - 1.458 vs - 1.458 - 0.729, 1 ulp). sky_320 MATCH.
- DONE (INFERRED): FrozenRemainsExplosionModel's blast is exported with damage 0 (in every pair the second
  blast hits without damage: sky_025 rt 1997 / 2101 / 2131). sky_025 now first off at rt 2100.
- DONE (INFERRED): ChilledModel.pierceCost -1: any projectile with a DamageModel gets its pierce back
  on a chilled bloon (sky_025 rt 2100 / 2272: blasts pop chilled Blues for free, the damage-0 one too; the
  FrozenRemains, no DamageModel, pay). The refund's code path isn't found (not in Projectile.CollideBloon,
  Damage / Freeze / Chilled.Collide or ChilledBehavior). rngcmp's "first diff at 1892" is a false alarm
  (the game logs that draw as "R r 120 240 124").
- DONE: a frozen bloon alone refunds nothing (sky_025 rt 2156, a bolt pays on six frozen Reds; the bolt's
  CollideReducePierceForBloonState 50 never passes); no chill refund on MOAB-class (rt 138). Exhaust
  projectiles of shots spent earlier in a collision pass are made before a later FrozenRemains
  (Projectile.Exhausted runs OnExhaust at once, VERIFIED-DECOMP @0x180c8c570; rt 2491). sky_025 to rt 3155.
- DONE: an immune hit destroys a DamageModel projectile whatever its damage (sky_025 rt 3155, the damage-0
  blast exhausted on a Zebra). sky_025: bloons match all 3600 frames.
- DONE: an ArriveAtTarget shot whose target died before the release goes at the spot the throw was aimed
  at as it started, over the 2D distance (sky_025 rt 3014: fits (-158.6, -22.9) exactly, 0.625 / 0.949),
  not at a new target. sky_025 MATCH.
- DONE: a burst gained by upgrade (its BurstWeaponBehavior newer than the tower's DamageBasedAttackSpeed)
  checks IsReloadReady for the empty-clip point with the rate after that frame's rage update
  (sky_upgrades_r30 rt 2629: 89 -> 85, the second shot at 2630 goes at the point). sky_upgrades_r30 MATCH.
  Sky 33/34.

### Owner-reported (2026-11-10, must be done exactly; not forgotten)
Owner's rule: nothing half done. Each fix must look and play exactly like the game (verify against
the game code / recordings), or it hides problems later.
- Monkey Village: the fire animation disappears, then reappears (visual).
  FIXED (2026-11-12): its VillageFire system (looping, max 1 particle, lifetime 1 s, 1 a second) went out for
  a cycle: particles.rs emitted before ageing the live particles, so the replacement was refused by the
  dying one at max 1 (and its count dropped). Emission now comes after the update, as in Unity. Not checked
  on screen; a test needs a GL context (EffectDef loads textures).
- Alchemist: buffs it gives other towers don't show their icon over those towers' heads.
  FIXED (2026-11-12): brews and Overclock add their mutators' indicators (AddAcidicMixture /
  AddBerserkerBrewToProjectileModel and OverclockModel ctors: buffLocsName / buffIconName, not stackable).
  DONE (2026-11-15): icon order. Not the mutator list: BuffIndicatorUi.Awake (@0x180a412f0) makes one
  icon per GameModel.buffIndicatorModels entry (99, keyed by FullName = iconName + buffName,
  @0x181118700) under buffsUi, and UpdatePlacedTowerBuffs (@0x180a43b60) only Shows the ones activeBuffs
  name (allBuffIcons TryGetValue), so icons sit in that list's order and a FullName missing from it isn't
  shown. Exported as game.json `buff_order`; Game::buff_icons sorts by it (test buff_icons_in_model_order).
  (For reference: Mutable.mutators is a SortedListLite<TimedMutator> by DESCENDING
  BehaviorMutator.priority (+0x34; SortMutators @0x180f373d0), and SortedInsert (@0x18014ca90) puts a new
  equal-priority one BEFORE the first equal element its binary search probes, not at the end.)
  UpdateBuffs (@0x180c186b0) order, READ 2026-11-16: (1) the tower's TimedMutators with a
  buffIndicator (done); (2) every Support in the game whose CanShowInactiveBuffIcon (slot 140) is true
  for this tower: an INACTIVE icon (canEventuallyBuff 1, canCurrentlyBuff 0); the base returns false,
  only MonkeySubParagonSupport overrides it (DONE: Game::buff_icons_shown step (2), test at
  "MonkeySubParagonSupport.CanShowInactiveBuffIcon"); (3) AddDiscountZoneBuffs
  (iterator MoveNext @0x180c2f200, READ): Tower +0x288 (a set of DiscountZone) cleared; for path
  0..2 with the tower's TowerModel.tiers[path], if get_owner (PlayerOwnerId +0xb8) == -1 (as
  decompiled; single player's owner IS -1: every recording's IN lines end in -1), not isParagon, not
  TowerManager.IsTowerPathTierLocked and not Tower.IsUpgradeBlocked: the set UnionWith
  Tower.FindDiscountZones(path) (MoveNext @0x180c30a00: TowerManager.GetZoneDiscount(towerModel,
  position, path, tier + 1, owner, the path's next upgrade name) -> its zones); then one ACTIVE query
  (canCurrentlyBuff 1) per zone with its TowerBehaviorBuffModel indicator. IsTowerPathTierLocked
  (@0x180c2c9f0): locked unless TowerModel.upgrades (+0xe0) has an upgrade on the path, then tier
  locks / TowerInventory (never here). DONE (2026-11-16): ported with GetZoneDiscount
  (@0x180c2bd90, Game::zone_discount): every DiscountZone (tower not IsSuspended) unless isGlobal
  needs DistanceSquared(zone tower, p) <= zone TowerModel.range^2 and, at d^2 <= 1.4e-45 (its own
  spot), affectSelf; for an upgrade (path >= 0) not 0 < tierCap < tier; tierMin <= tier;
  dontAffectOthersInCoop: same owner; upgradeId (if set) == the upgrade's name; towerBaseIdList
  holds the baseId. Grouped by stackName in TowerManager.discountStacks (a Dictionary kept for
  the game: `discount_keys` keeps its key order), each group Sorted by discountMultiplier
  (b__6_0 @0x180c32c90) then Reversed (List.Reverse @0x181c484a0), cut to its first zone's
  stackLimit; GetDiscountMultiplier (@0x180c29250) sums the kept multipliers in f32.
  GetTowerUpgradeCost (@0x180c2acc0): cost (or the override) -> TowerUpgradeLocks behaviours ->
  GetFreeUpgrade -> discount = zone + GetAreaDiscount (map area +0x48 per area model) +
  ComeOnEverybody (SimulationBehaviorDiscount) -> cost x (1 - discount) (0 when free); mode 13
  (and an artifact flag) extras; tower behaviour cost multipliers. DiscountZoneModel is now
  game.json tier `discount_zones` (no longer a "discount" support; that kind is only
  FreeUpgradeSupport, still a STAND-IN for GetFreeUpgrade). Village xx1 / xx2 icons
  (BuffIconVillagexx1 / xx2) and Sun Temple / hero ones come from the same zones. Test
  village_discount_zones. DONE (2026-11-17): GetFreeUpgrade (VERIFIED-DECOMP @0x180c294e0): any
  FreeUpgradeSupport whose tower's (mutated) TowerModel.range reaches the spot (DistanceSquared),
  upgradeTierLimit >= the tier and CheckBehavior (its filters) makes the upgrade free
  (Game::free_upgrade); GetTowerCost (@0x180c2a420) has none, so placing near a 4-x-x Village is no
  longer free (it was: the stand-in added it to every discount; test free_upgrades_not_free_placement).
  GetAreaDiscount and GetSimulationBehaviorDiscount (ComeOnEverybody) give 0: no map area model has
  a discount and no ComeOnEverybody model is in the game data. The final rounding (@0x180521800:
  half-to-even multiple of 5) was already game_cost. Mode 13 / artifact extras not here (no such mode). (4) every GenericTowerBehaviorBuff (only BuffIconSheriffGiddyUp, a
  hero), CashbackZone, SellIncreaseZone (none in the models), each via TestPlacementTowerBuff (slot
  137), added only when canCurrentlyBuff (+0x19); (5) AddOtherBuffs (iterator MoveNext
  @0x180c2f870, READ 2026-11-16): the tower's weapon behaviours (vfunc 0x958), ability behaviours
  and tower behaviours each yield their own GetBuffs(); overrides: BuffIconPerTowerInRange (Druid
  x-x-x with BuffIconDruidBananaFarm: GetBuffs MoveNext @0x180d11ab0 yields one query, active,
  availableBuffCount = the count of its zone list (behaviour +0x70, list +0xa8), nothing when 0;
  Filter @0x180d04d70: a Tower whose baseId is in towerIdFilter; GetTowerRange @0x180d04ef0:
  rangeOverride if > 0 else the tower's TowerModel.range), VagrantWeaponBehavior (Desperado
  BuffIconWanderer / Shotgun / Rifle), Overcharge (BuffIconOvercharge, ParagonOvercharge).
  DONE (2026-11-16): BuffIconPerTowerInRange (Druid x-4+-x; game.json tier `tower_count_icon`): its
  towerZone is a Zoned<Tower> (+0x70), counted live as Zoned<Bloon> tests (centre distance^2 <=
  range^2); the query's availableBuffCount is the count, and GroupStackableBuffs stores a new
  FullName with it (adds 1 only for queries with availableBuffCount 0; buff_icons now carries it).
  BuffIcon.Show (@0x180a41020): "x" + availableBuffCount when >= 1 (just the number with dontShowX,
  not modelled), else roundsRemaining for a timed one, else empty. Test druid_banana_farm_icon.
  READ (2026-11-16): VagrantWeaponBehavior.GetBuffs (MoveNext @0x180c97370): one query per Vagrant
  weapon with an indicator (BuffIconWanderer / Shotgun / Rifle, stackable false, max 0):
  n = max(0, Math.Round(noTowersRateBonus / towerRangeBonusReduction) - its tower zone's count)
  (0.45 / 0.09 = 5), availableBuffCount n, canCurrentlyBuff n > 0, canEventuallyBuff n == 0: the icon
  always shows, INACTIVE at 0 (BuffIcon.Show: inactiveObj instead of activeObj). DONE (2026-11-16):
  ported (weapon `vagrant_icon`, count from Tower.vagrant_zone / vagrant_counts; f32 ratio rounded
  half-to-even); Game::buff_icons_shown carries the stored query's canCurrentlyBuff and the HUD
  draws an inactive icon as BuffManager.prefab's BuffPrefab/Inactive: the Image 11.7 lower with
  the GrayscaleUI material (uitree::with_gray). Test vagrant_buff_icon. Not checked on screen.
  BuffPrefab also has TextMaxReached (red, same rect as Text): "x" + unavailableBuffCount when
  availableBuffCount is 0 and unavailable >= 1 (no clone query has unavailable counts yet).
  CLOSED (2026-11-16): Overcharge GetBuffs (MoveNext @0x180e65430: one active query, availableBuffCount = currentStack (+0x78), indicator from OverchargeModel.GetBuffIndicatorModel, when stacks > 0): the model's only OverchargeModel (mutationId ParagonOvercharge, BuffIconOvercharge) is referenced by no tower in the game data, so it never shows. OPEN: roundsRemaining text (TimedMutator +0x20 roundsRemaining; BuffIcon.Show shows it when availableBuffCount < 1): which mutators are added with roundsRemaining > 0 isn't found yet (Tower.AddMutator is virtual, 133 callers of AddMutatorIncludeSubTowers alone).
  BuffQuery: indicator +0, timedMutator +8, tower +0x10, canEventuallyBuff +0x18, canCurrentlyBuff
  +0x19, availableBuffCount +0x1c, unavailableBuffCount +0x20. GroupStackableBuffs: a stackable
  (+0x38) FullName adds 1 per query with availableBuffCount 0, up to maxStackSize (+0x3c).
  DONE (2026-11-16): Favored Trades' icon. CashbackZone.TestPlacementTowerBuff (@0x180d06500):
  nothing for a sub tower (TowerModel.isSubTower +0x100, exported as SubTowerSpec.is_sub) or a
  paragon (+0x12c); else canCurrentlyBuff = Vector2.DistanceSquared(zone tower, tower) <= zone
  TowerModel.range^2 (Tower.towerModel is the mutated model: Tower.UpdatedModel). The zone's own
  ship counts. BuffIconBuccaneerxx4 (maxStackSize 3) exported as tier `cashback.icon / buff_name /
  buff_max`; test favored_trades_buff_icon. Not checked on screen.
  DONE (2026-11-17): Ultraboost's permanent stack icon: OverclockPermanentMutator.ctor (@0x18128f440)
  gives the BehaviorMutator the model's child BuffIndicatorModel (GetBuffIndicatorModel @0x18128e560:
  BuffIconEngineerx5x / EngineerMonkeyOverclockUltra, stackable, max 10) and StackCount (@0x180a4a1c0)
  is its stacks: one query with availableBuffCount = stacks, "x" + n (overclock.permanent buff_icon /
  buff_name / buff_max, Tower.ultra_icon; test overclock_boosts_picked_tower). Not checked on screen.
  DONE (2026-11-17): roundsRemaining text. Every AddMutator* call site in GameAssembly (scanned: the
  roundsRemaining argument) passes -1 except passthroughs (Support / RangeSupport.AddMutator, the
  inputs, the save loader) and Geraldo's JarOfPickles / SharpeningStone / SeeInvisibilityPotion /
  Fertilizer Behavior.Activate (@0x180fa4700 ...): roundsRemaining = the model's rounds, their
  mutator's indicator (buffIconName, buffLocsName). Their icons are now queried and BuffIcon.Show's text
  (@0x180a41020: "x" + availableBuffCount when 1+, else roundsRemaining when above 0, else empty) is
  drawn from Tower.items' rounds left (buff_icons_shown's 4th field; test geraldo_shop_items). Not
  checked on screen. (3) and (5) were already done. DONE (2026-11-17) (2): MonkeySubParagonSupport.
  CanShowInactiveBuffIcon (VERIFIED-DECOMP @0x180d3ddc0): false while its tower's TargetType id
  (Tower +0xc8, Tower.SetTargetType) is "Submerged" (no TargetType in the data is: Submerge sets
  "Submerge"), else a MonkeySub or hero tower within the Navarch's TowerModel.range gets the inactive
  BuffIconMonkeySubParagon query after the tower's own (Game::buff_icons_shown; test
  sub_paragon_inactive_icon). Not checked on screen. The UpdateBuffs list is complete.
  PLAN (2026-11-12, read): the icons are Tower.activeBuffs (BuffQuery: buffIndicator, timedMutator, tower,
  canEventuallyBuff, canCurrentlyBuff, availableBuffCount, unavailableBuffCount), rebuilt by Tower.UpdateBuffs
  (@0x180c186b0): one per mutator on the tower whose BehaviorMutator has a buffIndicator (+0x40; with
  onlyShowBuffIfMutated (+0x41) only if WasModelMutated), availableBuffCount from the mutator's vfunc 0x188; then
  every tower's supporting behaviours (TowerBehaviorBuffModel.GetBuffIndicatorModel, range check vfunc 0x9f8)
  and AddDiscountZoneBuffs / AddOtherBuffs. BuffIndicatorUi.UpdatePlacedTowerBuffs (@0x180a43b60) groups them by
  BuffIndicatorModel.FullName (GroupStackableBuffs @0x180a42c00: the copy with the larger maxStackSize kept;
  a stackable one adds 1 per copy up to maxStackSize, or its unavailable counts) and BuffIcon.Show
  (@0x180a41020) shows "x" + count unless dontShowX, the inactive image when not canCurrentlyBuff. The clone's
  Game::buff_icons only sums supports (so one Village's x2): port activeBuffs from the mutators the clone
  applies (overclock, brews, village...), with BuffIndicatorModel exported per mutator.
- Monkey Village 3xx / 4xx / 5xx buffs (and MIB) show a stack count (2x) with only one village;
  these buffs don't stack in the game.
  FIXED (2026-11-12): Game::buff_icons groups as BuffIndicatorUi.GroupStackableBuffs: one icon per FullName
  (iconName + buffName), counted only when stackable (maxStackSize > 1, BuffIndicatorModel.ctor
  @0x181118650), "x" + n from BuffIcon.Show; the Village's three Primary Training supports share one icon and
  maxStackSize 0, so no count. Supports export buff_name / buff_max.
- Monkey Village middle-path ability: no buff icons or animations shown, and it may not actually
  raise attack speed as the game does.
  CHECKED (2026-11-12): the rate is right: village_040 / 050 (scenario ability at 120 with a Dart beside it)
  match frame for frame, throws included. Its buff icon (CallToArmsBuff, BuffIconVillagex4x) and the cast
  effect (CallToArms prefab) are exported and shown; between rounds it can be used (canActivateBetweenRounds).
- Monkey Village bottom path: the 5th tier must only be buyable with a Banana Farm in range; its cost
  depends on the farms in range, and it absorbs them. Implement exactly. All of the bottom path's
  extra money effects must work exactly.
  DONE (2026-11-12): MonkeyopolisUpgradeCost (IsUpgradeBlocked @0x180d48d60, GetUpgradeCost @0x180d489a0):
  on its path the 0-0-5 needs a same-owner Banana Farm below tier 5 in range (squared distance < range^2,
  GetTowersInRange <..>d__31.MoveNext @0x180c31d90) and costs costPerFarm (5000) per farm in place of the
  model's cost, before the discounts; the button shows MonkeyVillageRequirement ("Requires Banana Farm",
  UpgradeButton.UpdateSpecialLockUI @0x180b9bca0). Monkeyopolis.Process (@0x180d49350), in the tower's
  turn: every such farm in max(rangeBeforeUpgrade, range) is destroyed without refund, its (int) worth added
  to the village's; crates = max(total / 2000, 1); crate cash (crates x 200 + 1000) / 10 (EmissionMutator).
  DONE (2026-11-18, set village_std, see Now): Commerce discount, Monkey Town / City income, Monkeyopolis cost, all cash-exact.
  (Old:) the bottom path's other money effects (Monkey Commerce discount, Monkey Town / City income) are
  still to check one by one. FOUND: Monkey Town's CashIncrease (OnBloonDamaged @0x180d05d80) puts its
  mutator on every bloon the buffed tower damages (Bloon vtable +0x2a8 AddMutator, while it has health);
  the clone instead pays the buffed tower's own pops x multiplier (game.rs "Monkey Town (CashIncreaseModel)").
  RESOLVED (2026-11-12): the mutator (BloonWorthMutator @0x180d03a30: DistributeCashModel multiplier + (m-1))
  isn't dontRemoveOnBloonDegrade, so it is gone before the next DistributeCash.PostDegrade (@0x180fea0e0:
  cash x incomeMultForRound x multiplier + additive, x sim modifier) reads the model: recording village_003's
  F cash, every pop pays $1 (Dart 816 degrades Black 752 at rt 2804, its next pop at 2989 pays $1). The clone
  no longer pays Monkey Town's tower pops x1.5. Tool: RRBTD6_REC_CASH=1 with --one prints the clone's cash per
  recorded frame (DBGAIM CASH rt cash) to set against the F lines; village_002 / 003 / 004 / 005 match except
  the round-end bonus the harness doesn't pay. CHIMPS has no Village income (crates, Monkey City), so those
  need a non-CHIMPS recording to check.
- Banana Farm: picking up bananas should play a sound.
  CHECKED (2026-11-12): the game plays none. A pickup sound only comes from CreateSoundOnPickupModel (54 in the
  model data, on Collectables), and no Banana Farm cash projectile has one; Pickup.Process (@0x180ccf400) only
  calls the projectile's Pickup, Cash.Pickup (@0x180c99510) adds cash and CreateTextEffect (CashUp), and neither
  Simulation.AddCash, CashDisplay, nor the Banana / BananaCrate / CashUp prefabs (no AudioSource or sound
  script) play anything. The clone already plays CreateSoundOnPickupModel where it exists (pickup_sounds).
  If the owner hears one in the real game, record it (SimRecorder) to find its source.
- Engineer: the ability does nothing. FIXED (2026-11-12): Overclock / Ultraboost (and Take Aim, Darkshift, Mega
  Mine...) have AbilityModel.canActivateBetweenRounds, which Ability.IsReady (@0x180df9e80) honours; the clone
  refused every targeted ability between rounds (`Ability::between_rounds`, `Game::ability_ready`). Targets per
  TapTowerAbilityBehavior.IsBanned (@0x180e5dcb0, `Tier::tap_banned` / `tap_beasts`, the user itself allowed);
  duration (int)(lifespanFrames x tierBasedDurationMultiplier[min(tier, n-1)], a hero's last). OverclockInput:
  "Select a Monkey" helper message (GameMessageManager / HintMessage slide, helper_message.rs), the
  OverclockTowerMarker / TakeAimTowerMarker on every valid tower, a banned tower only shows InvalidTarget and the
  mode stays, empty ground does nothing; Enter/ExitCustomMode keep and restore the selection and show the cancel
  button. The pulse (initialEffect) and the buff display (OverclockBuff / UltraBoostBuff / TakeAimBuffedFx) play.
  DONE (commit 76c51f4): TakeAim.Activate's Tower.AddMutatorIncludeSubTowers (@0x180e5cf10) reaches child towers
  (`include_subs`). DONE (2026-11-16): the point inputs' helper texts: RepositionTowerInput / RedeployInput.GetHelperMessage (@0x180a3ee30) return their CIData's helperMsg, Darkshift.GetCustomInputData (@0x180e21b30) / Redeploy (@0x180e522c0) set it to the model's helperMessageLocsKey (DarkKnightDarkshift x-x-3, DarkChampionDarkshift x-x-4/5, "Heli Pilot Redeploy Message"; exported as darkshift.helper); DeployInput (@0x180a59b20) reads DeployCIData.helperMsg, which PlaceProjectileAt (@0x180e4dcf0, Mega Mine) sets to "MortarMessage". Texts' "{INPUT_TYPE}" is LocsTextReplacer's (Main.<LoadLocs>d__32 @0x1805007a0): GetText("Click") on PC (menus::load_loc; INFERRED "Tap" on mobile). Test point_ability_helpers. Not checked on screen. Still OPEN: the buff icon over the tower (BuffManager,
  buffIconName) as for the Alchemist item below.
- Sandbox: clicks on its menus still reach the menu behind (the bloon menu overlays the monkey
  purchase menu); nothing behind it should be clickable anywhere (the top area already blocks).
  FIXED (2026-11-12): while the cursor is over the open sandbox bloon menu or the Powers menu, Hud::draw sets
  uitree::block_input for everything handled before them (shop buttons, Go, TSM, Geraldo shop); map input was
  already blocked (Hud::blocks). Not checked on screen.
- Beast Handler: on upgrade, the beast sub-tower (e.g. the T-Rex) jumps around; it should stay where it
  was and upgrade in place. Each beast's target location must be settable exactly as in the game.
  FIXED (2026-11-12): BeastHandlerLeash.UpdatedModel (@0x180d02300) keeps the leashed pet (same tower: spot,
  id, process order) and UpdateRootModel gives it the new pet model, slots swapped by baseId; only an empty
  slot gets a new pet. sync_pets now rebuilds a kept pet in place (test beast_pet_stays_on_upgrade).
  DONE (2026-11-16): the move buttons (Game::pet_move_state / pet_move_ok / move_pet, hud MovePet,
  main.rs pet_pick; test beast_pet_move). Ported from the research below: CanMovePet (pet `can_move`),
  the 120-frame cooldown and its fill (timesOfLastMoves from -999999999, Simulation.time), the point's
  validity (pet areas without 4 / 6, the handler's range), the pet turned when rotateWhenMoved (pet
  `rotate_moved`: Microraptor), placed there, the handler turned to it (RotateToLeashedTower @0x180d00ae0,
  leash `leash_rotate`), OnPlace's PlacementEffect. STAND-IN (merges themselves are done, above; a move point may be in a contributor's range): the handler's
  moveAnimationState clip, and co-op (no pet move action) aren't done; not checked on screen.
  RESEARCHED (2026-11-16). Move flow, VERIFIED-DECOMP:
  TSMThemeBeastHandler.CanMovePet (@0x180b8d110): the slot's pet model has BeastHandlerPetModel (TypeInfo slot
  0x184f66a10) with canMove (+0x34) and a live pet of that def. The button is TSM key "MoveButton" /
  "MoveButtonSecond"; UpdateFromSimInfo (@0x180b8d9b0) reads sim info (lastMove1 +0x10, lastMove2 +0x14, now
  +0x18): interactable when now - last > 119, else the cooldownFade image shows with fill 1 - (now - last) / 120
  (constant @0x183e4ff80 = 120.0f, VERIFIED). BeastHandlerLeash.GetTowerBehaviorCustomInputData (@0x180cfc930) for
  Move: none if the slot has no pet or the pet is destroyed (+0x21); a DeployCIData: helperMsg "Select Point In
  Range", towerId = handler id, towerModelToDeploy = a copy of the pet's TowerModel with areaTypes 4 and 6
  removed, withinBaseTowerId "BeastHandler", withinBaseTowerPath = the pet behaviour's +0x2c,
  withinCircleIntersectRange = the handler TowerModel.range, towerPos = the handler's position,
  useBeastHandlerContribution true (DeployCIData.ctor @0x18119e210 defaults: withinRange -1, tier -1, path -1, circle -1; the pet sets path only). Merge
  keys "MergeButton" / "MergeButtonSecond" list the towers IsTowerValidForMerge accepts. ApplyCustomInputData
  (@0x180cfa7d0), Move: pet = leashedTower (+0x80) or leashedTowerSecond (+0x88), skipped if destroyed; if the pet
  behaviour's +0x35 (rotate flag) the pet is turned to face the new point (RotateTower((angle - current) x
  constant)); then its Z = Map.GetTerrainHeight(point), AreaPlacedOn = the area at the point (or default),
  Tower.PositionTower(point), the pet's display offset from its model, RotateToLeashedTower(handler, pet),
  timesOfLastMoves[slot] = Simulation +0x30 -> +0x10 (the sim time used by the cooldown), Tower.OnPlace(pet).
  Merge: Contribute(target handler's BeastHandlerLeash, this, towerModel / towerModelSecond).
  Point validity, VERIFIED-DECOMP DeployInput.IsPositionValid (@0x180a59dd0): false unless the pet model can be
  placed there (the normal placement check, the copied model's areaTypes); withinRange < 0 skips the distance
  limit; with withinBaseTowerId set and useBeastHandlerContribution: valid if IsSimTowerValid(the handler), else
  if any handler in the handler's ContributingHandlersByBeast[beastTowerTypeByPath[path]] is. IsSimTowerValid
  (@0x180a5a460): tier -1 skips the tier test; circle >= 0 needs dist(that tower, the input's handler) <=
  that tower's TowerModel.range + circle (= the handler's range); and dist(point, that tower) <= that tower's
  range. So a pet moves anywhere placeable within its handler's range, or within a contributing handler's range
  whose circle meets it.
- Missing textures / animations, e.g. the Wizard and Ice Monkey paragons turning wrongly: fix them as
  they're found.

### Owner-reported UI fixes (2026-11-01, must be done; not forgotten)
- (2026-11-02, owner screenshot: the Prince's undead bloons were huge grey ovals, its undead MOAB
  off the track) FIXED in the exporters, all projectiles re-exported: export_projectiles.py drew
  each atlas-trimmed sprite image over its full m_Rect, stretching it (UnpoppedArmyBloon's 120 x
  170 art over 256 x 256 = 23.5 units, a bloon is ~12); images are now padded back to the rect
  (552 PNGs changed: nearly every projectile sprite was too big and distorted). export_model.py
  baked a prefab root's own position in (UnpoppedArmyMoab 64.9, Bfb 128.5, Barracuda, Piranha,
  ammo crates, Goliath missile); prefab exports now drop it. Not checked on screen.
  Then (owner: undead MOABs turned, bloons odd, flashing; the Prince stuck facing away): the prefab
  root's rotation is dropped too (UnpoppedArmyMoab / Bfb roots turned 90 about x; Moab3D's is
  plain); layers record a mirroring parent as flip y and the renderer mirrors about the pivot (18
  projectiles, incl. UnpoppedArmyBloon, WallOfFire, MagusWallOfFire, Nail: likely the owner's Wall
  of Fire "angle"); TravelAlongPath projectiles face the track (Game::track_heading) since their
  `vel` swings -0.42 / +0.01 every other frame (the undead flipped 180 each frame); a tower none of
  whose attacks turns it any more is drawn at its placement facing (Prince of Darkness).
0. (2026-11-02, owner) Wizard: Wall of Fire's look is close but its angle is wrong; the Necromancer
   raises no undead in sandbox (the game wakes NecromancerTargetTrackWithinRange only on two round
   events TargetTrack.Initialise @0xe07c50 subscribes, generic MethodRefs 0x184f598c8 / 0x184f59790
   not named yet; owner: the real sandbox raises undead from sent bloons' pops, so HYPOTHESIS
   P-SANDBOXNECRO: sandbox Necromancers always have their track points; FIXED in the clone); sandbox abilities were dead (FIXED: Ability.IsReady
   / Process use AreRoundsActive, true in sandbox) and Reset Cooldowns gave 33% (FIXED: entries set to
   0); an upgrade's new ability now starts at 33% like Initialise. Owner doubted a lone Archmage
   soloing a BAD: recording wizard_500_bad (round 100, CHIMPS) shows the real one does, and the
   clone MATCHES it (7683 frames).
1. DONE (2026-11-02, not hand-tested): Glaive Lord's orbiting glaives are drawn where the sim's
   Orbit puts them (eased 3 <-> 15 degrees a frame, exact circle), each turned by its RotateModel
   (-720 x 0.016666668 = -12 degrees a frame, RotateModel.ctor @0x1811faeb0; `OrbitState::age`), with
   its purple Glow trail (proj_ effect). They wobbled: export_projectiles.py took a tilted node's
   height (4 up) as an in-plane offset and dropped every z; sprite layers now use full 3D transforms
   (all 368 layered prefabs re-exported, 22 changed: the 3 orbit glaives and acid puddles lost a height,
   WallOfFire, WolfSpirit, Sky arrows, NauticSeige dart, Herald lance and others gained their forward /
   back z). A sprite turned -90 about x (UnpoppedArmyBloon) lies along -z: its image is mirrored, which
   the layer format can't say (not new). Open, not done: plain spinning projectiles (boomerangs) use +spin and ignore
   their start rotation; the y flip says it should be -(start + spin x age), unverified on screen.
2. DONE (2026-11-01, not hand-tested): the "i" button on a selected tower shows a description for
   all 3 paths at once, not just the highest (owner's meaning): the next upgrade, else the one the
   path has, else a closed path's first upgrade.
3. DONE (2026-11-01, not hand-tested): the upgrade-icon strip that shows the tower's current tiers
   isn't selectable (no press animation); holding the mouse on an icon shows that upgrade's
   description pop-up on the left, which goes away when the mouse is released.
4. DONE (2026-11-01, not hand-tested): Sandbox: with the bloon menu open, a press on the map only
   closes it and never selects a tower.
5. In-game Powers menu: the MENU is built (2026-11-02, not hand-tested), `renderer/src/powers_menu.rs`:
   the shop's PowersButton opens / closes the game's PowersMenu prefab with its PowersSlideOut clips
   (Open / Close, Wide in the bottom-bar layout: HYPOTHESIS P-POWERSWIDE), one button per Power not
   isHidden that SkuSettings.CanShowPower allows (as the Powers screen), in ui/runtime/powers.json order
   (HYPOTHESIS P-POWERORDER: RebuildPowers' generic wrapper @0x184f63918 not named), its bg from
   StandardPowerButton.UpdateIcon, its count from local_profile.powers (N0; "∞" in sandbox,
   HYPOTHESIS P-SANDBOXCOUNT), the icon in lockedColor when it can't be used (no count, CHIMPS via
   ArePowersAllowed's "Clicks", or RoundDisabled), wheel scrolling. Covers the shop / map input under it.
   USING Powers (2026-11-02): a press on a usable Power takes it in hand (Action::Power, main.rs
   `power_pick`, its Selected glow), the next map click runs Game::use_power (`game/powers.rs`,
   PowerManager.Activate @0x180f37920) and PowerUseSuccess takes one from the profile (not in sandbox:
   HYPOTHESIS P-SANDBOXNOCONSUME, dontUsePlayerInventory). Built: Super Monkey Storm (DamageAll.Activate
   @0x180f31f00) and Monkey Boost (MonkeyBoost.Activate @0x180f34c60, durationFrames = (int)(duration x 60),
   TimedMutator like Vigilante's), Thrive (Thrive.Activate @0x180f42a60: roundsLeft 2, OnRoundStart
   @0x180f42ee0 counts down; pop cash x GetCashModifierFromSimBehaviors @0x180b46ae0 in
   DistributeCash.PostDegrade @0x180fea0e0, isUnique so two don't stack; HUD ThriveGlow), Cash Drop
   (CashDrop.Activate @0x180f312d0: game.json `power_projectiles`, a 2500 collectable picked up like
   bananas; its CashDropCollect mesh planned by export_powers.py, display_plans/Powers.json). Dart Time
   (DartTime.Activate @0x180f32170: endFrame = now + (int)(duration x 60); TowerTimeSlowMutatorClass.Mutate
   @0x1811138a0: WeaponModel.rate x 1 / towerAttackSpeed (and animationSpeed, Heli / Path / Fighter
   movement speeds x towerAttackSpeed: not modelled); BloonTimeSlowMutatorClass.Mutate @0x1810fd010:
   BloonModel.speed x bloonSpeed as a "DartTime" Slow effect (GrowModel / bloonSpeed not modelled);
   BloonSpawned / TowerCreated: new ones too, hooked in spawn_at and compute_buffs). Types behind
   il2cpp TypeInfo usages: `python -I tools/il2cpp/type_usage.py 0x...` names them, through the binary's
   Il2CppMetadataRegistration.types (4 slots before fieldOffsetsCount).
   Track items DONE: Road Spikes, Glue Trap, MOAB Mine, Camo Trap (TrackPower.CheckLocation @0x180f43250:
   a path within 5, HYPOTHESIS P-TRACKPOWERRANGE; CreateProjectile @0x180f43420: the projectileModel at
   the spot), from game.json power_projectiles, their displays planned in display_plans/Powers.json. Then
   Tower Powers: game.json `power_towers` (build_game_data.py power_towers(): each Power's TowerModel through
   tower() / tower_tiers(), plus "unmodelled": its tower behaviours the clone doesn't simulate); Game::new
   adds the ones with none as extra tower defs (never in the shop) and use_power places them free
   (HYPOTHESIS P-POWERTOWERPLACE). Cave Monkey and Banana Farmer (CollectCashZone as Banana Farm x-x-5's,
   P-COLLECT) qualify; Dungeon Statue (hidden, Dark Dungeons) has no tower display to export. Setup exports all 17 models
   (export_tower_assets.py in bloon_models v7). NEXT for the rest, by what each needs: TowerExpireModel
   (Sword of Power, She-Ra, Skeletor), IgnoreAllMutatorsTowerModel, AbilityModel on a Power tower (Tech
   Bot, Battle Cat, beacons), CollectCashZoneModel for Banana Farmer Pro (with PowerProTowerModel), AddMakeshiftAreaModel (Pontoon,
   Portable Lakes), EnergisingTotemBehaviorModel, SavedSubTowerModel (Dungeon Statue), PowerProTowerModel.
   Not done for any: the full-screen effects, sounds, the real placement drag (StartPowerPlacement
   @0x180ac09b0) and CheckLocation. Also not done: the
   Powers / Pro filter toggles (ToggleFilterPowers @0x180ae25b0, ToggleFilterPowersPro @0x180ae2380), GetMoreButton
   (ShowPurchasePowerUpScreen), touch-drag scrolling.
6. DONE (2026-11-02, not hand-tested): sandbox Powers button. The clone hid the bloon menu's
   SBPowersBtn; it now opens / closes the Powers menu (BloonMenu.TogglePowers @0x180b5e500; its
   powersAnimator icon flip not done). The shop's PowersButton is off in sandbox: ToggleBloons has its
   exact rect (HYPOTHESIS P-SANDBOXPOWERSBTN).
7. Sandbox test bloons (2026-11-01, not hand-tested): rendering FIXED: every bloon sprite is DrawMode
   Simple, so size comes from pixels / ppu, not the stale m_Size (Test Bloon was stretched to 23.7 x
   23.7, Regrow bloons 18% too wide, plain ones 5% too big); art trim applied; Test MOAB turns along the
   track. Health CHECKED: 999999 / 100000000 are the game's BloonModel values. Menu position FIXED: first
   two items, per the owner (BloonMenu.SortBloons wasn't conclusive).
8. DONE (2026-11-01): Glaive Dominus T-posed because its clips are relative to the model under the
   Animator's LOD_1; export_animated.py now finds the clips' root. Fixed 31 models: all five frozen
   paragons, Dan D Monke, Druid's tree and others.

### Tower parity (the main goal)
0. **Desperado 19/34 (2026-11-04): SOLVED the rate mystery below with SimRecorder's new Q lines**
   (`Q <behaviour> <rate in> <rate out>`, every weapon GetRate in call order; tools/mod/SimRecorder,
   recordings with them in `pending/_desperado_q/`). Desperado 5-x-x has **TheBlazingSun** (a weapon
   behaviour the export didn't carry): GetRate (@0x180c95dd0) = rate / (currentStacks x
   attackSpeedPerStack + 1) (attackSpeedPerStack -0.01, maxStacks 75, so it SLOWS); EmissionStarted
   (@0x180c95d90) +1 per regular shot (not the missed-frame extras), lastEmissionAt = roundTime;
   Process (@0x180c96150) resets to 0 after debuffExpiresAfterFrames (53) without one;
   OnBloonDestroy (@0x180c96080) -1 when the tower's hit destroys its bloon's own object (a degrade
   keeps the object: a MOAB popping into Ceramics is no destroy). Also: a burst's ProjectilesCreated
   runs once per SpawnDart, so missed-frame extra shots don't count as burst shots. NOT built yet:
   from stacksToBurn (50) the shots set bloons on fire (ProjectilesCreated, burnBehaviorModel /
   burnBehaviorArea / the overheat eject effect). The notes below were the hunt; their
   "distance" theories were wrong (the distance is the clone's).
0. **Desperado 13/34 (2026-11-04, superseded above).** desperado_502 (5-0-2, burst 12 x 3 frames) first differs at
   throw 3: game lastEmission 77, clone 78. The clone's rateFrames after the throw at 79 is 4 (game
   5). From the recording's missedRate deltas (x = rateFrames / (1 + delta)), the product
   vagrant x standoff x distance factor the game used per throw is 4.386, 4.293, 4.396, 4.302,
   4.210, 4.120, 4.030, 3.941, 3.854 (rt 73, 76, .., 97); only one bloon is in range (closest 42.3
   at rt 72 falling ~0.51 a frame). With Vagrant 1.45 x 1.02 and Standoff 2.2 the implied distance
   is 34.8, 31.9, 35.1, 32.2, 29.4, ..: it falls ~2.9 per throw and resets after two, so
   BloonDistanceRateBonus (@0xc6b080) or VagrantWeaponBehavior.GetRate (@0xcb69e0) reads something
   other than the closest bloon's distance at the clone's moment (a projectile? the eject point?
   the burst?). BloonDistanceRateBonus.GetRate (@0x180c6b080) re-read: rate / (max x per x
   (min(d, max) / max) + 1), d = Vector2.Distance(Target.Position of Attack.GetVisibleTarget(<static
   TargetType>), the attack entity's position): as the clone. The game is slower than the clone by
   a factor growing ~1% a throw (1.010, 1.020, 1.031, 1.042, 1.052 at rt 73..85), so look for
   something per shot (502 also has `vigilante`).
   desperado_500 (no Vagrant, rate > 0.1 so no missedRate): throws at 70, 73, 76, 79, 82, 85, **87**,
   90, 93, 96, 98, 106 while the recorded rateFrames is 6 until rt 88 and 7 from rt 91. The 85 -> 87
   gap is 2 with a 3-frame burst: the clone's `last = now + intervalFrames - rateFrames` (with the
   rateFrames just calculated) gives 88. Read BurstWeaponBehavior.ProjectilesCreated (@0xc75760)
   and Weapon.SpawnDart / CalcRateFrames order again: lastEmission may use the rateFrames from
   before this throw's recalculation, or Weapon.Process may compare against a rateFrames that
   changed in between.
   Ruled out (2026-11-04): lastEmission from the rateFrames before the recalculation (13 -> 7/34).
   Read (2026-11-04): Weapon.SpawnDart (@0x180c51420) = Emit, CalcRateFrames, UpdateMissedFrames
   (+ missed shots), then each weapon behaviour's ProjectilesCreated (vtable 0x908), so
   BurstWeaponBehavior.ProjectilesCreated (@0x180c6c5d0) sets lastEmission = clock + intervalFrames
   - the NEW rateFrames, clock = sim +0x38 if weaponModel +0x59 is 0 else +0x30. Weapon.Process
   (@0x180c50670) fires when rateFrames + lastEmission <= its clock (same choice). With one
   rateFrames between the two, the next burst shot is always 3 later; the game's 85 -> 87 means the
   two clocks differ at that moment (+0x30 vs +0x38: which is round time, which elapsed?) or 87
   is another weapon's / an extra shot. Checked: +0x59 is WeaponModel.fireBetweenRounds and the
   clocks are Simulation.time (+0x30) / roundTime (+0x38), as the clone's `clock`; so not the clocks.
   CORRECTION: the W line's lastEmission isn't the throw time; a burst throw at rt t writes
   t + 3 - rateFrames (desperado_500: throws every 3 frames, 73..106). The real difference is the
   rate: at rt 91 the game's rateFrames is 7, the clone's 6 (same in 502: the game is slower).
   desperado_500 is clean (one MOAB alone on the map until rt ~101, no Vagrant): with Standoff 2.2
   (one target) the game's rateFrames 6 / 7 / 8 at rt 73-88 / 91-100 / 103 need
   BloonDistanceRateBonus's distance to be the tower -> MOAB centre distance minus c, c in
   [7.33, 8.05) (MOAB radius is 21, so not the radius). Ruled out: a second Standoff target (no
   other bloon exists), y-flipped Vector2.ToUnity (gives rateFrames 5), an AttackModel offset
   (Desperado's is 0). Candidates: Target.Position isn't the bloon centre (a lead / predicted
   point ~15 frames ahead at MOAB speed?), or the measuring entity isn't the tower. Next: read
   Target.get_Position and what Attack.GetVisibleTarget(Close) stores in it.
   Read: Target.GetPosition (@0x180c08bd0) = bloon position + the Target's stored offset;
   BloonManager.GetClosestTarget (@0x180fc9bf0) builds Target(bloon, offset) for bloons whose model
   +0x88 flag is set (MOAB class) with Targetting.CanHitMoab's (@0x180fdb200) offset: the first
   collision circle within range + its radius, its precalculatedOffset (MOAB circle 0: 6.3
   forward, r 14.7). Ceramics get no offset (fits rt 103). Tried in visible_close (MOAB: always
   the first in-range circle, env EXP_MOABOFF, reverted): desperado_502's first difference moves
   from throw 2 to throw 9, desperado_500 unchanged (with same-frame positions it needs an offset
   of 6.79..8.31 towards the tower, circle 0 gives ~6.3: one frame of MOAB travel short), and the
   set drops 13 -> 9. So the offset is real but something else (which frame's bloon position, or
   which circle / range CanHitMoab gets from GetClosestTarget) is still off; check the callers'
   range argument (param_4) and when Attack.GetVisibleTarget's brackets were built.
   Then (2026-11-04): Attack.GetVisibleTarget (@0x180dae830) -> Targetting.GetTarget
   (@0x180fdbba0) -> GetTargets (@0x180fdbe70), which first asks GetGlobalBest (@0x180fdb5f0):
   it returns a plain Target (centre) only when the bracket entry's struct (+8) has byte 0 AND
   byte 2 set (uVar6 there; the entry's high int is a segment index); otherwise a MOAB-class bloon
   (model +0x88) gets CanHitMoab's offset with range = the attack range (param_6). GetTargets'
   per-segment loop does the same for MOABs. The clone's visible_spot returns the centre whenever
   the segment point is within range + 2, so those two flags are the thing to identify (likely
   "segment fully in range" / "...") to know when a MOAB near the tower still gets its offset.
   Those flags are the ones the clone already has (GetPathSegmentsInRangeFast: point within range
   + 2, and line clear; game.rs towers_phase notes), and for desperado_500's MOAB both hold, so
   GetGlobalBest should give its centre: that contradicts the ~7 shortfall. BLOCKED on a
   recording: next needs SimRecorder to log BloonDistanceRateBonus.GetRate's Target (bloon,
   offset, position) and the measuring position per call (tools/mod), then a re-record of
   desperado_500 / 502 in the real game (needs the owner's go-ahead: no launching the game
   unasked).
0. **Engineer 30/34 (re-recorded with seeds 2026-11-03)**, next to work on. Done: RandomTargetSpread exact
   (Vector3.RandomOffsetFromRadius on syncedRandom), ArriveAtTarget with timeToTake 0 (3D distance from the eject
   point to the ground target / altSpeed, then its curve), SlowOnPopModel (Pin: a Slow only when
   Bloon.WillPopBloon). HYPOTHESIS P-SLOWONPOPUNIQUE: a SlowOnPop re-applied over its own stun keeps the time
   left (only layer charges reset); Super Glue's "Stun" (same isUnique / no cascade) does refresh, so find what
   tells them apart in Mutable.AddMutator / Slow.Collide (isExclusiveInMutationList and AddMutatorForNumLayers'
   cascade-as-refresh switch were the leads). Sentries (2026-11-03): RandomPosition (Land) is now the game's
   algorithm (VERIFIED-DISASM: rings, syncedRandom shuffle, CheckPositions' four lists, GetTargets' index + 1),
   so engineer_100's first Sentry lands at the game's (-82.31, -40.56); a sub-tower turret aimed at a bloon
   ejects along its aim (HYPOTHESIS P-SUBEJECT). Targeting files bloons on the path segment of the distance
   they had when the frame began (prev_dist), in both the target index and the per-bloon segment test: a
   tower processed after the bloons (a Sentry) fires the frame after one comes in range, aimed at where it
   is now (by recording: all six Sentries of engineer_100). engineer_100 now first differs at rt 601 (a
   projectile). A projectile-made Sentry's turret angle is stored relative to its rotation (the projectile's,
   e.g. 97.260574), so its shot rotation is base + (aim - base) in f32 (engineer_200 rt 17: -55.11087); expired
   RandomPosition blocking ignores sub-towers. Sub-towers leave the process list by ordered RemoveAt
   (RootObject.Destroy -> @0x1d996a0), so towers process in creation order; the W lines' order is the factory
   list, which swap-removes the dead tower ~30 frames later (don't mistake it for the process order).
   CreateTowerModel.positionAtTarget puts the Sentry on the projectile's Target point. TowerExpire counts
   round time ((int)(lifespan x 60) <= roundTime - made at). Sentry Champion sentries (SentryParagon) fire
   CreateProjectileOnTowerDestroyModel's BeforeExplosion at their base rotation on expiry; the explosion's
   radius is the sentry's range (LinkProjectileRadiusToTowerRange). useParentTargetPriority gives the Sentry
   the Engineer's target type. The First/Last/Strong keys and Close's rank use the frame-start (filed)
   segment too. A projectile's active FilterInvisible passes no camo (025). 025/100/200/250/300/320/500/502*/520 match.
   Sentry Expert: CreateTypedTower.CalculateTowerModel ported (type chosen when fired). Freeze skips bloons
   its DamageModel is immune to (400 matches). Sentries are selectable/sellable/retargetable
   (ignoreTowerForSelection); TODO: a selected Sentry's panel still shows the Engineer's name and paths, not
   the game's Sentry panel. Typed sentries always take the Engineer's target type (420_* match). CloseTargetTrack (Bloon Trap) and
   LimitProjectile's delayInFrames ported (004/005); RemoveBloonModifiers cleanses lead / regrow / fortified (030).
   Left: 032/052 (Pin re-stun, see above), upgrades_r30, 205: the game makes 200 syncedRandom draws before the
   trap's two at placement, the clone 102 (one RandomPosition shuffle of 102 points). The spawner and trap
   attacks each have a behaviour model plus an identical targetProvider model (two instances); a second
   shuffle (204) is wrong too, and breaks 250 (whose first logged draw follows exactly one 239-point shuffle).
   Find the other 98 draws (RandomPosition.Initialise / Shuffle per instance?).
   OPEN (032 / 052, Cleansing Foam): PathSegment's point has pointHeight = PointInfo z + 2 (VERIFIED-DISASM
   ctor @0xf6d050, literal 2.0 at 0x183e4fc3c), and ArriveAtTarget.SetTarget times altSpeed shots by the 3D
   |targetPos - origPos| (@0xc87ad0). engineer_032's foam to (-113.1, -18.9) eases in as if the target is at z 2
   (0.662 / 0.974 of the way). Making start_track_point targets z 2 fixed 032 to rt 1990 but broke 040 / 050 / 250,
   whose foam gets a RandomTargetSpread offset and is timed as if z 0, although RandomTargetSpread.Emit
   (@0xc4b720) passes Target.Position's z on to RandomOffsetFromRadius (z + 0). Find what drops the z there
   SOLVED: RandomTargetSpread.Emit makes the new Target at Map.GetTerrainHeight (committed, 032/052 to rt 2116).
   Layers-0 slows now survive pops (AddMutatorForNumLayers adds no charge for 0).
   Engineer 32/34 (2026-11-04): 205 and upgrades_r30 solved: RandomPosition's shuffle buffer starts at 200 (R m lines:
   Next(102) x 200, then Next(239) x 239), runs when the tower gets the model and again only when the model's
   fields change; CloseTargetTrack's draws come ahead of the Spawner's shot. Left: 032 / 052 (next line).
   P-SLOWONPOPUNIQUE table ($TEMP corr.py idea: per stun, later pop, dur): stops 2056 (988, 1064, 1089) refresh at the
   pop 2099 (dur 101), 2014 (1028) and 2098 (1163) don't; all pass under the foam. Tried and wrong: any other
   mutator on the bloon, the stun first in the list. Same nail model, damage 1, layers 2, isUnique.
   OPEN P-SLOWONPOPUNIQUE: engineer_032 rt 2099 contradicts it. Green 1064 was pinned at 2057 (Pin: Stun:Weak,
   1 s, layers 2, isUnique) and popped again at 2099; the game keeps it pinned to 2158 (a full refresh), while
   engineer_002 keeps the old time. Refreshing for all drops 002/003/004 (Engineer 19). AddMutatorForNumLayers
   (@0xfb01f0): with the model's +0x4e flag it resets the existing charge entry (ResetMutatorChargeCountForId),
   else it appends a new one; the time refresh is in Mutable.AddMutator (vtable +0x2a8). Find what differs
   between the two cases (charges left? which bloon the stun is added to, before or after Degrade?).
   (2026-11-04) Mutable.AddMutator (@0x180f34f20, live build) read in full: an isUnique mutator
   (+0x30) whose id the bloon already has makes it RETURN at once (no time refresh, no new entry);
   otherwise with updateDuration it finds the entry by id and, if its time left < the new time,
   sets it to that entry's own original time (+0x28); else appends. So engineer_032's re-pin at
   2099 can only be a NEW stun after the old one was removed: Green 1064's old stun must have run
   out of layer charges (2 layers) before the nail's SlowOnPop at 2099, e.g. the pin's own pop at
   2057 or another hit used one, while in engineer_002 a charge was left. Next: per hit at
   2057 / 2099 on 1064 and its children, which projectile (P lines) popped it and in what order
   (H lines: projectile bloon ...), and whether the stun was added to the parent before Degrade
   (its child then starts with layers - 1, game.rs 7564).
   Recording facts (engineer_032): 1064 Pink -> Yellow at 2057 by nail 1192 (pinned), only foam
   (1020 / 946, no pops) touches it until nail 1232 hits at 2098; Green at 2099, pinned to 2158.
   Ruled out: a unique re-add leaving the layer charges alone (game.rs "Some(x) if unique": no
   reset) drops Engineer 32 -> 25 and moves 032's first difference to rt 1862.
   Bloon.AddMutatorForNumLayers (@0x180fb01f0, live) read: it calls AddMutator (vtable +0x2a8),
   then, unless its updateDuration-like flag (param_7) is set, APPENDS a charge entry (count,
   count, the mutator INSTANCE) even when AddMutator returned for a unique duplicate; with the
   flag it resets the existing entry. Ruled out: "an old stun with 1 charge left is replaced by a
   fresh one" (EXP, reverted): 032's first difference moves to 1911 and engineer_002 breaks at rt
   74 (a 1-charge case there keeps its time). Next: Bloon.Degrade (@0x180fb1ad0), how the charge
   entries decrement and which mutator instances the child gets (and with what time).
   Read (2026-11-04): Bloon.DepleteMutatorsForNumLayers (@0x180fb2420): every chargedMutators entry
   count -= the layers popped; at <= 0 Mutable.RemoveMutator(that entry's INSTANCE) (a never-added
   duplicate's instance removes nothing). Bloon.CopyMutatorsFromBloon (@0x180fb0f40): the child
   copies all charge entries, then Mutable.CopyMutatorsFrom (the mutators actually on it).
   Ruled out as an emulation (EXP, reverted): "unique re-add: if the old has <= 1 charge, a fresh
   stun with layers + 1, else unchanged" -> Engineer 22/34. The clone's `layers` (one number per
   effect, filtered `layers > 1` at each degrade) can't hold two entries per id; model
   chargedMutators as a list of (count, effect instance) per bloon, deplete by layers popped and
   copy to children, before trying the order again.
   BETTER LEAD (2026-11-04): SlowOnPop.Collide (@0x180cde190) = Bloon.WillPopBloon then
   Slow.Collide (@0x180cde360), which calls AddMutatorForNumLayers(bloon, mutator, time, layers
   (+ damage if SlowModel.matchLayersWithDamage), updateDuration 1, applyMutation 1,
   SlowModel.cascadeMutators, ...): the append-vs-reset choice is cascadeMutators, and AddMutator
   runs with updateDuration: an existing id whose time left < the new time is set back to its own
   original time. engineer_032 fits that alone (the 2057 pin had 19 frames left at 2098 < 60 -> 60
   again, pinned to 2158). So engineer_002's kept time must come from the NEW time: AddMutator
   scales it by the smallest multiplier from the list the bloon's vtable +0x298 call fills
   (entries (float, enabled); "Stun:Weak"?). Also check that the BehaviorMutator's own isUnique
   (+0x30, the early return) is really set for Pin's stun. Next: name vtable +0x298 on Bloon and
   find which multiplier 002's bloon has. Bloon.FilterMutation (vtable slot 22, @0x180fb2fa0) only asks
   each bloon behaviour (IBloonBehavior.FilterMutation); plain Pinks / Yellows have none, so no
   multiplier there. Tried the plain refresh (EXP, reverted): Engineer 25/34, 002 off at rt 74.
   The two cases side by side: engineer_002 bloon 414 Black -> Pink pinned at rt 15, Pink ->
   Yellow by a nail at 57 (17 frames of stun left), moves again at 74 = the ORIGINAL end (no
   refresh, and not removed by charges); engineer_032 bloon 1064 Pink -> Yellow pinned at 2057,
   Yellow -> Green by a nail at 2098 (19 left), pinned to 2158 (refreshed). Same gap, opposite
   result: look for what differs (032 is 0-3-2 with Cleansing Foam hitting the bloon every
   frame; which tower / nail model made each hit; whether 032's 2098 hit came with a second hit
   that frame).
   RECORDED (2026-11-04, SimRecorder "M" lines: AddMutatorForNumLayers with the mutator's removeAt
   before/after via GetMutatorById, DepleteMutatorsForNumLayers, CopyMutatorsFromBloon; new
   recordings in pending/_engineer_m/, the clone MATCHES their 002 and diverges in 032 at 2116 as
   before). engineer_002 bloon 414: stun at 14 (60), deplete 1; at 56 re-add "before 18 after 60"
   (GetMutatorById's removeAt refreshed), deplete 1; yet it moves at 74 = the ORIGINAL end.
   engineer_032 bloon 1064: stun at 2056 (60); at 2098 re-add "before 18 after 18" (not
   refreshed), deplete 1; yet it stays pinned to ~2158 = the NEW end. So the TimedMutator that
   GetMutatorById returns isn't what holds the bloon in one of the two (two instances with the id,
   the first one returned). Next: log Mutable.RemoveMutator and every TimedMutator on the bloon
   (id, removeAt) each frame for those bloons, and the Bloon speed / stun state.
   SOLVED the re-pin rule (2026-11-05, SimRecorder per-frame "S bloon id:removeAt ..." lines = the
   bloon's whole Mutable.mutators list in order): a repeat Pin adds a SECOND Stun:Weak TimedMutator
   at the binary-search slot (`mutator_slot`, len / 2); this pop's depletion empties the old
   charge entry and RemoveMutator takes the FIRST TimedMutator with that shared mutator: new one in
   front -> the old time stays (002), behind -> a fresh 60 (032). Built (game.rs, the `unique`
   SlowOnPop branch). Left for 032 / 052: the clone's effect list must hold the game's DUPLICATE
   instances too: Cleansing Foam's Slow (unique, refresh in the export) is added as a second
   TimedMutator by each puddle (032 bloon 967 at 1958: [Slow, Stun, Slow]), which moves the stun's
   slot; the clone merges them ([Stun, Slow]) and keeps a stun the game drops (032 now first
   differs at 2032). Model duplicate instances (only the first per id applied: ApplyMutation) in
   `Bloon::effects` before going on. DONE (2026-11-05): a slow put on again without cascadeMutators
   (AddMutator @0x180f34f20 refreshes the one it has only with cascade) is a second instance at
   `mutator_slot`; the glue level still rises on the first (highestGlueLevel). Engineer 34/34. Then the 003 / 032 / 052 / 250 / 300 / 320 / 400 / 420_* / 500 / 502_* / 520 /
   upgrades_r30 groups.
0. **Sub 32/32 EXACT (2026-11-04)**. Learned (VERIFIED-DISASM unless noted): Emission.BaseEmit raises the emit point to
   Target z less the bloon model's height (a MOAB just popped into a Ceramic: 120 - 20 = 100); CollisionChecker: a
   blocker hit is CollideMap + RootObject.Destroy, no Expire; Weapon.Process does nothing between rounds, a throw in
   progress waits too; CreateEffectProjectileAfterTime useTargetPosition (Ballistic Missile, 18 frames) gives the shot
   a new Position at GetPositionOfTarget for that frame; Target.GetPosition: destroyed bloon = the cached spot (where
   it was when the throw started; readers hold copies of the struct), a REUSED factory object = the new bloon's
   position (PT lines show it), so a blast can land on a new bloon, the frame's spawn included; a throw whose target
   died: an instant shot sits on the eject point after its first frame and keeps the Target; Submerge.Attatched sets
   target type Submerge on the upgrade that adds it. P-POOLBACK (from recordings): a bloon made and fully popped in
   the same frame frees its object at once.
0. **Sub, older notes**: sub_005 / sub_025 (Sub Commander) first
   differ at rt 675: the main dart (TrackTargetModel, pierce 1, recorded at z 8.7, P line's emittedFrom z and
   Position z) expires one frame after it's made and CreateProjectileOnExpire.Expired (@0xca4a00) emits the
   Airburst splits at the projectile's vtable-0x828 position, which the recording shows at z 100 (85 such
   lines, only in the x-x-5 recordings); the clone keeps 8.7, so a split meets a tree blocker the game's flies
   over. Find what puts the dart at z 100 (TrackTarget? the Commander buff?).
   Earlier notes: Airburst's split angles are k x step + (rotation +
   startingOffset), the sum grouped (002 / 004 / 502_* match). Open groups:
   - 040 / 050 / 052 / 250 fire their first shot one frame early (clone 476, game 477, the same aim
     -27.256102): the bloon is in range from 474, so it's the line-of-sight test (map Logs). The only data
     difference from 030 (which fires right) is the eject point (y 25 vs 19.5): check whether
     Map.IsTargetLineClear runs from the eject point, or the tower position plus something.
   - SubCommanderSupport (VERIFIED-DISASM @0x180d910d0) now exact: DamageModels not named FirstStrike x damageScale
     + damageIncrease, every DamageModifierForTag / ForBloonType additive x damageScale, +pierceIncrease on every
     ProjectileModel (sub-projectiles too). 005 / 025 are bloon-exact; open: five Airburst splits at rt 664
     start at z 100 in the game (CreateProjectileOnExhaustFraction emits at the parent's 3D position, so the
     parent dart was at z 100 when its pierce ran out on the MOAB, though recorded at 8.7): a low split then
     meets a height-100 log in the clone. 205 still diverges (look from its first difference).
   - 030: instant shots made this frame no longer age in the instant pass (Ballistic Missile's 0.6 s = 36
     frames). Now first differs at rt 955: an Instant missile whose target went at 946 holds still, then at 955
     jumps back to its first target point (Target.Position falls back to the stored point some frames after
     the bloon goes: find what marks the bloon destroyed then).
   - 040 / 050 / 052 / 250: the first shot is a frame early with the same aim (game 477, clone 476). Not line
     of sight (no blocker near the line) and not range (in range from 474). All four used First Strike
     (a one-shot processOnActivate ActivateAttack) at 120: check whether that reorders the tower's attack and
     weapon processing (weapon reading the attack's target from the frame before).
   - 001 / upgrades_r30: bloon-exact, projectile positions only.
0. **Tack 21/25 (2026-11-03)**, re-recorded with seeds. Spin (VERIFIED-DISASM @0x180c92af0 / b30): every
   SpinModel weapon of the tier (ability attacks' too) has an angle from when the tower has the model,
   + rotationPerSecond x 1/60 per frame, wrapped only at >= 360; a shot reads it before that frame's step and
   is turned by it (Vector3Boxed.Rotate) with rotation + angle (Blade Maelstrom at -810.00006). Ability
   attacks' lifespan counts round-clock frames (a held clock frame isn't counted) and an activation between
   frames doesn't count the others again. Open: tack_500/502, the Inferno Ring meteor's y is 1 ulp off at
   rt 522 (TrackTarget / TravelStrait / Vector3Boxed.Rotate all match the decompile: look at AngleBetween's
   atan2f and the target point); tack_520; tack_upgrades_r30.
   SOLVED 500 / 502 / upgrades_r30 (2026-11-05) with SimRecorder's new D lines (each projectile's
   Direction every frame): the meteor's LAUNCH direction was already 1 ulp off, it is the line to
   the target divided by its f32 length, not rebuilt from the atan2 angle (game.rs `seek_launch`).
   tack_520 SOLVED too: the meteor has TravelStrait 99999 s and AgeModel 20 s; the export kept only
   the first as `lifespan`; each ends the shot on its own, so the shorter wins. Tack 25/25.
0. **Ice 25/25 (done 2026-11-03)**, all re-recorded with seeds. What it took, all VERIFIED-DISASM:
   AddBehaviorToBloon.Collide draws syncedRandom for chance > 0 (Icicles 25%) after its filters, also on a
   hit immune to the damage (Projectile.CollideBloon's passes before the DamageModel run regardless:
   `pre_damage_effects`); Slow.Collide skips immune bloons only for "Permafrost" ids; FilterMutatedTarget
   (projectiles, `skip_mutated`) with Mutable.IsMutatedBy's id / idMajor / idMajorMinor match (icicles ignore
   bloons carrying Ice:*); copies made by a degrade get their mutators with the parent's time left as their
   total (a refresh restores that), their own CarryProjectile icicles (collidedWith = the popped bloon's
   layerId), and EmitOnPop re-armed only on copies; RemoveMutatorsById destroys carried projectiles at once.
   OPEN (INFERRED): CopyMutatorsFrom passes the source TimedMutator's removeAt (0x18) as the copy's duration,
   so a copy's totalDuration should be the parent's time left; ice_025 needs that for freezes, but glue_005 /
   glue_025 need copied glue mutators to keep the full lifespan on refresh. Applied to freezes only; find what
   differs (removeAt may be absolute, or Slow / AddBehaviorToBloon refresh another way).
0. **Glue 34/34 (done 2026-11-02)**: the last recording (glue_upgrades_r30) needed the game's mutator and
   behaviour order, now modelled from the disassembly: Mutable.AddMutator's SortedListLite insert (@0x181ffcdb0,
   binary search @0x18014ca90, Mutable.SortMutators by priority; Slow and AddBehaviorToBloon mutators are all
   priority 1) puts a new mutator at index count / 2; CopyMutatorsFrom (@0x180f35ac0) re-adds the parent's in order
   on each new child; a bloon keeps its behaviours when its model changes and adds new ones last (`Effect::seq`);
   DamageOverTime.PostDegrade (@0x180fe54d0) gives each child's first DamageOverTime the parent's last lastTick
   (only the first mutator with an id is applied). New children's DoTs start over (Initialise). The fitted
   P-DOTDEGRADE hypotheses are gone. Every other set is unchanged.
1. **Bomb (33/34, done but bomb_032's 1-ulp frags)**: re-record its scenarios with `# seed` first (ground rule), then
   work through the first differences (open: 003/005/025/205 throws, 004/032 positions).
   Re-recording (2026-11-02): bomb_000 re-recorded with its seed (no R lines: a 0-0-0 makes no synced
   draws) and MATCHES; all 34 now re-recorded with seeds: still 28/34. DIFF: 003 (throw #12), 005 / 205 (first
   throw game 132, clone 127), 025 (throw #38), 004 (801 position frames only), 032 (9 position frames).
   bomb_005 (0-0-5): SOLVED rt 78: the Cluster fragments' ProjectileModel has dontUseCollisionChecker
   (CollisionChecker.Process @0x180f31590 skips it; `Proj::no_checker`, not in the instant pass), so they
   never hit the MOAB they're made in. SOLVED rt 87: RandomRangeTravelStrait.Initialise (@0x180cd46c0)
   draws lifespanFrames = (int)(((max - min) x synced NextDouble + min) / speed x 60 + 0.5) per fragment
   (`random_range`; the clone's draws now equal the R lines). NEXT: throw #1 (the second throw) is at 132 in
   the game, 127 in the clone (first position difference rt 88, empty lists: a count difference).
   (Fixed too: compare.sh --one dropped RNG lines, a missing `|` in its filter.)
   SOLVED rt 88: the formula fits once read with Bomb Blitz's own range (20..30, not another model's
   22..40): expiry = made + lifespanFrames; the fragment was cut short by a tree, but CollisionChecker
   skips map blockers too for dontUseCollisionChecker. SOLVED rt 120: AbilityDamageAll.Activate
   (@0x180df6800) for the scenario's ability (Bomb Storm). 003 and 004 now MATCH. NEXT (005 / 025 / 205, rt
   1190) SOLVED: AbilityModel.activateOnPreLeak (Ability.OnPreLivesLost @0x180dfa8e0 -> Activate -> IsReady):
   the Bomb Storm goes off when a bloon is about to leak and pops it too; abilities start at cooldownFrames x
   0.33 (Ability.Initialise; none with startOffCooldown, all with resetCooldownOnTierUpgrade; P-ABILITYINIT:
   set on the first tick); maxActivationsPerRound counted (reset at round start); the harness's scenario
   ability is Activate(true), which keeps the cooldown; this frame's Spawner bloons exist for the storm
   (`frame_spawns`). 005 / 025 / 205 MATCH. bomb_032 (left, bloons and weapons exact): at rt 1738 four of a
   0-3-2 blast's 8 frags (rotations -100.13512, -55.135117, 79.86488, 124.86489) are 1 ulp off in position
   because one direction component is (velocity 5 x dir, so sin/cos of the angle): the same open 1-ulp
   Vector2.Rotate question as the Lord Phoenix drift (Wizard notes). Left for the sin/cos investigation.
   (2026-11-04) Frags move start + 5 x (sin r, cos r) in the recording's frame. The P line's
   rotation isn't the emission angle: ArcEmission's (r - 180) + k x 45 from the bomb's 34.864876
   gives 79.864876 for k = 5, the recording says 79.86488 (and 34.864883 for k = 4), so the
   recorded rotation is derived back from the direction; fitting sin/cos against it is misleading
   (with it, correctly rounded double sin/cos match 14 of 16 coordinates, a cumulative 45-degree
   Vector2 rotation 8). Next: compare the clone's direction vector per frag (game_dir of the
   emission angle) to the recorded displacement / 5 directly. Done: with exact sin of the clone's angles
   ((34.864876 - 180) + k x 45), frags 1 and 5 (|sin| ~ 0.984) need |dx| 1-2 ulp larger, i.e. the
   game's angles are slightly larger (towards +90 / -90 from 79.86 / -100.14), as the recorded
   34.864883 for k = 4 suggests: the emission's base rotation may be 1-2 ulp above the bomb's own
   34.864876 (Weapon / emit rotation computed separately, e.g. from the eject direction).
   (2026-11-05) The P line's rotation field IS EjectRotation, so the frags' 79.86488 etc. are their
   emission angles: ArcEmission ran from a base of 34.864883, while the explosion projectile 2564
   made the same frame carries EjectRotation 34.864876 (the bomb's). Not the base: atan2 or
   Vector2.Angle of the bomb's rotation-made direction (both give back 34.864876), nor the hit
   bloon 2409's direction. CreateProjectileOnContact.Collide (@0x180ca2a60) passes Emission.Emit
   (vtable +0x298) the projectile MODEL, spawnPosition, a Target(bloon), sim time, EmittedBy and
   the projectile's +0x1e0: no rotation, so the arc's rotation comes from inside Emit (ArcEmission's
   own field, or +0x1e0). Next: decompile ArcEmission.Emit for where `rotation` comes from, or log
   it with SimRecorder (a postfix on ArcEmission.Emit / GetDirection).
   SOLVED (2026-11-05): ArcEmission.GetDirection (@0x180c37590) takes the rotation from the OWNER
   TOWER (FUN_1824b5050 on param_7), then its emission behaviours (vtable 0x818), then (rot -
   angle/2 + offset) + k x slice. The tower had turned on to 34.864883 since throwing the bomb.
   Built for CreateProjectileOnContact Arc emissions without a direction-offset behaviour (not
   EmitOnDamage, which Sniper's fans use). Bomb 34/34.
2. **NOW: Sniper 19/34** (see Sniper notes): all 34 re-recorded with seeds (2026-11-02, still 19). sniper_040
   (Supply Drop): toggled-off abilities can't activate (ToggleableAbilityBehavior via CanUseAbility; AmmoSwap
   starts off: `toggled_off`, P-TOGGLE); RandomPositionBasic.GetTargets exact (MoveNext @0x180dd9e70: r =
   d1 x (max - min) + min, angle = (float)(d2 x 2 pi) in double, redrawn until Map.IsPointOnMap(p,
   -mapBorder)); an Instant shot follows a newer bloon at its previous spot (the TrackTarget born rule).
   First difference 121 -> 1902: Bouncing Bullet 1541 (pierce 4 -> 1, bounces used up) is gone in the game at
   1902 (Retarget doesn't expire it: Collide just returns at currentBounceCount 0); the clone keeps it.
   Find what ends it (the Instant's target, the frags' EmitOnDamage, or pierce). Its RetargetOnContact: distance
   40, maxBounces 9999999, delay 0.1, expireIfNoTargetFound; Collide (@0xcf6ae0) spends a bounce and destroys
   it when GetTarget finds nothing (no pierce check); pierce is 1 on both sides at 1901.
   NOTE: H lines are written BEFORE their frame's F line (they belong to the next F, SimRecorder.cs
   CollideBloonPatch). Read that way, sniper_205 (and its _close / _last / _strong, 10 position frames each)
   rt 954-955: shot 2643 leaves bloon 2626 at 0 hp at 954; shot 2633, made at 954 aimed at it, collides with
   it at 955 (pierce stays 1) and is removed that frame (PL x2633); the clone's shot outlives its target by
   5 frames. sniper_040's bullet also goes in the frame of its rt 1902 collision. Likely one rule: an Instant
   shot is removed after it collides with its Target (or with a Target that died); confirm in InstantModel /
   Projectile.CollideBloon before coding it. Checked: Instant.Process (@0x180cc1b30) doesn't: with an
   invalid Target it destroys only with destroyIfInvalid (+0x30); when the Target's bloon id changes
   (lastBloonId +0x70) it becomes a position Target at lastBloonPosition (+0x74). So look at the emission
   (InstantDamageEmission) and the projectile's AgeModel next: in sniper_205 the clone's shot had 6 frames
   of life left at 954. Also checked: InstantDamageEmission.Process (@0x180c421e0) collides its proj
   with its target once, the frame after Emit, whatever the bloon's state; Projectile.CollideBloon
   (@0x180c8b970) returns at IsCollisionValid false without using pierce (so the H line of a dead
   target shows pierce unchanged); InstantDamageEmission.OnDestroy only clears fields. destroyIfInvalid is
   false for the 2-0-5 shot (lifespan 0.1 s). Projectile.IsCollisionValid (@0x180c8d840) has no destroy either. Still open: what removes it at 955 (
   @? and its callers, Exhausted, PL list handling in SimRecorder).
   sniper_005 (5 position frames, first rt 457) is the same pattern: shot 3838 (the missed-frame second shot)
   targets 3801, which shot 3848 pops at 456; at 457 its H lines are with dead 3801 and with Yellow 3819 (an old
   bloon, not a child) and it's gone that frame. KEY: SimRecorder logs H on every Projectile.CollideBloon CALL,
   valid or not (hp / pierce unchanged = refused). FilterAllExceptTarget.FilterBloon (@0x180c1d3c0): valid
   Target -> ObjectId.op_Equality(target, bloon); invalid Target -> false, so 3819 was refused. So in all three
   recordings (040, 205_x, 005) the game removes an Instant shot whose Target is dead / done at its next
   collision step, without any valid hit. Still to find in the decompile: what does it (candidates: the
   CollisionChecker's handling of a refused CollideBloon, Age). Live Projectile.CollideBloons @0x180c8bd70 (grid)
   calls IsCollisionValid first and only then CollideBloon(force=1), so a refused bloon there makes no H line;
   the H with Yellow 3819 must come from the other overload @0x180c8bce0 (FUN_1824b4110 loop) or another
   caller: find which, then what destroys the shot.
   Lifetimes in sniper_205 (P lines): 7 shots live the full 6 frames (lifespan 0.1) though their Target is dead and
   their H lines are refused too (e.g. 4727 at 3206: target 4649 already dead when made) - the clone gets these
   right. The 3 that live 1 frame (1893 at 198, 2633 at 954, 3363 at 1869) had a target alive when made and killed
   that same frame by the sibling shot of a missed-frame double (2633 made before 2643, which pops 2626). So the
   rule is about that order (Instant lastBloonId set at creation, then the bloon dies; or the emission's once
   collide), not a dead target as such.
   (2026-11-02, later) This one rule is what 9 of the 15 failing recordings show (005, 020, 025, 205 x4,
   420_close, 520: bloons and weapons exact, only position frames). Ruled out in the decompile, none
   destroys or ages the shot: CollisionChecker.Process (@0x180f31590: grid query -> Projectile.CollideBloons
   list overload @0x180c8bce0, the source of the refused H lines; its only Destroy is a map-blocker hit),
   Projectile.CollideBloon (@0x180c8b970: Bloon.PreCollision first, a refused one returns 1),
   Bloon.PreCollision (@0x180fb59f0: bloon behaviours only), ProjectileFilter.FilterCollision
   (@0x180cd1f90), FilterAllExceptTarget.FilterBloon (@0x180c1d3c0), InstantDamageEmission.Emit / Process,
   Emission.BaseEmit (@0x180c3dce0: the double-shot flag isn't passed on; slot 105 is set_EmittedBy),
   Weapon.SpawnDart (@0x180c51420: the missed shot is Emit(..., doubleShot=1)). Age.Process (@0x180c862d0)
   expires at lifespanFrames <= now - the projectile's creation time (an interface call, slot 0xf); its
   only caller of SetToExpire is CreateProjectileOnTowerDestroy.CreateProjectile (@0x180d14910: unrelated). Note InstantDamageEmission keeps ONE `proj`:
   a double's second Emit overwrites the first, so the first never gets the once-collide. Next:
   check where a Projectile's creation time is set (could a double shot's be backdated
   by the missed frame?), and the map-blocker branch (an instant shot at its dead target's
   lastBloonPosition, z?). The game also draws
   `R r 0 1000` at 119 (Supply Drop) that the clone doesn't (no later draws, so no desync yet). Then Tack 17/25, Sub 16/32, Beast Handler 9/34, Engineer 7/34,
   Desperado 6/34, then the 0/x towers.
3. Powers still to build (item 5 above has the list): the tower Powers that need TowerExpire on a
   parentless tower (spawn_sub needs a parent), abilities on Power towers, makeshift water, Energising
   Totem, Pro Powers; their effects / sounds / placement drag.

## Wizard notes (done, 34/34; kept for reference)

0. **Wizard re-recorded (2026-11-01, R lines in 10)**. Necromancer graveyard: NecromancerZone hears
   a degrade only from a bloon it subscribed (BloonEnter, @0xd4bd80); a heard degrade uses the
   subscription up, every new bloon (first child too) enters afresh on the next Process
   (P-GRAVESUB, `grave_zone`, `grave_zones()` before the tower phase); with a Prince (tier 5)
   every degrade is heard (P-GRAVET5). wizard_004 / 005 / 025 MATCH. Phoenix 040/050/052/250
   MATCH: PathMovementFromScreenCenter.Process moves the Phoenix in 3D, Vector3.MoveTowards
   (@0xf47cf0, dx² + dy² + dz² unfused) to (point, 250) by speedFrames = speed x 0.016666668 (the
   model's .ctor @0x1225980); the Phoenix starts at z 250 (P-PHOENIXZ0); the point switch is
   Vector2.DistanceSquared unfused. wizard_052: OverrideCamoDetectionModel (Monkey Sense) gives
   the tower and its sub-towers camo detection (`Tier.detect_camo`, a buff), so the Phoenix takes
   a Rainbow Camo off the map's edge (Tutorial's path points are all targetable).
   500 and 520 MATCH (a non-turning attack ejects from the tower's rotation in degrees);
   502_strong MATCHES: TargetStrongPrioCamo's FindBestBloon lead is camo bloons only; without one,
   TargetStrong's own order (the path's First lead first, then First's order, strictly higher
   danger wins) for both prio and plain Strong.
1. **Lord Phoenix (wizard_050 / 052 / 250)**: flight ported (committed): harness `sync_pets`; `circle_subs` = PathMovementFromScreenCenter.Process (360 points
   radius 70 round (0, 0), closest first, next within speedFrames x 5, MoveTowards, LerpAngle 0.1);
   starts on its tower and waits its first frame; shoots from its rotation (`circling` grot).
   Committed: circling pets start at age -1 (HYPOTHESIS
   P-PETFRAME), so the summoned Phoenix turns the frame after the ability; wizard_050 bloon
   frames 1707 -> 663, first at rt 222; rt 37 still a 1-ulp y on a Phoenix shot in flight.
   Committed: the path point switch tests DistanceSquared (663 ->
   403 bloon frames); the Summon Phoenix mute lasts lifespan x 60 + 1 frames (HYPOTHESIS
   P-MUTEFRAME; main tower weapons now all match). Committed:
   Phoenix shots start 250 up (`tower_height`, HYPOTHESIS P-PHOENIXZ; recording z 257), so map
   blockers don't eat them: wizard_050 first bloon difference rt 341 -> 3341 (258 frames). The
   harness doesn't pair the Phoenixes' weapons ("tower 1 weapon 0 ... clone None").
   Committed: shots with FilterInvisibleModel from a tower
   without camo detection (`pr.camo` false) pass camo bloons in the collision test; this made
   wizard_050 bloon-exact (0 bloon frames). Leftover: 1-ulp Phoenix drift from rt 79 (position
   and rotation together; NOT a point switch: point 212 at rt 78 and 79, so MoveTowards
   arithmetic or the point's exact value; the game's cos/sin helper (FUN_18048c000) is unknown).
   wizard_250 is bloon-exact too.
   Committed: ProjectileModel.ignorePierceExhaustion
   (`keep_spent`, 143 projectiles): spent, it stays (immune-destroy now also zeroes frames_left).
   wizard_040 bloon frames 3089 -> 7, first rt 234; plus RefreshPierce applied after the
   collision pass (`refresh_due`): wizard_040 bloon-exact, 020 still matches.
   Phoenix 1-ulp drift (blocks 040 / 050 / 250 from full MATCH): Vector3.MoveTowards' squared
   length is fma(dy, dy, dx x dx) (fixed rt 79; committed). Next ulp at rt 91
   (050): with point 221 the game's step needs the target 1 ulp off; the game's cosf/sinf
   (FMA3 UCRT, constants identical to ucrt_* in game.rs) give the clone's values, so suspect the
   circle centre (func_0x180f45ed0 offset), the radius, or the Vector2/Vector3 conversions.
   Python harness for this: emulate f32 with struct, FMA with fractions.Fraction.
   Committed: RotateToTargetModel.rotateTower off
   (`turn_body` false) keeps the tower's rotation and ejects from it, the shot still aimed
   (`body_rot`; not for base-rotation turrets, dart_paragon); wizard_025 MATCHES.
   Guided Magic rule FOUND (committed): TrackTarget steers at a
   bloon's previous-frame spot when the bloon was created after the projectile (process-list
   order: it hasn't moved yet), else its moved spot (`born` comparison in track_targets).
   wizard_205 first diff 1859 -> 2821, wizard_500 12 position frames left (rt 3355),
   wizard_300 2600 -> 3105. (Bloon::first_move is set but now unused by it.)
   Next (wizard_205 rt 2820): the game's bolt re-targets the frame its Red (popped by the Prince
   ghost in 2820's collisions) dies; the clone looks a frame later on its 5-frame clock. Tried
   and rejected: "look at once when the target is gone" (breaks 205 / 300 / 500 earlier), "look
   clock from the creation frame" (no change). Open: why the game's look lands on 2820.
1. Done (committed): 3-x-x Wall of Fire (TargetSelectedPointModel
   startWithClosestTrackPoint) takes the visible in-range segment point nearest the tower in
   TargetSelectedPoint.Process (@0xdecc20), set in the attack loop (`start_track_point`). That
   made wizard_420_close / 520 bloon-exact (only homing-bolt positions differ) and fixed 320's
   wall. Remaining: Guided Magic steering (300 rt 2600, 320 rt 1902, 400, 420, 520, 205 rt 1859,
   upgrades_r30 rt 2819: small homing position drift), Phoenix 050 / 250 (rt 31: the game has a
   projectile at (-78.47, -24.42) the clone doesn't), 025 / 040 / 052.
1. Other Wizard recordings (025, 040, 050, 052, 205, 250, 300, 320, 420_x, 520; 400 /
   upgrades_r30 differ only in projectile positions): all now carry the seed; work through their first differences.
2. **wizard_500** (Guided Magic steering, open rule in TOWERS.md) and wizard_502_strong (2
   frames).

## Sniper notes (2026-11-01)

Committed: Elite Defender's LeakDangerAttackSpeed now uses the
game's PercThroughMap ((d + ((T - sd) - T)) / (((T - sd) - T) + ld), f32) computed just before
the towers act (`compute_danger`), and a missed-frame InstantDamage extra shot hits in the next
collision pass (HYPOTHESIS P-INSTANTDOUBLE). sniper_005: bloon-exact, weapons same, 5 position
frames (first rt 457). Open: rt 310 with no bloons the game's missedRate is 0.0.
Committed: EmitOnDamage (Shrapnel) emits at once from the bloon
along the shot's EjectRotation (an instant shot's: its tower's rotation) and the new fragments
can't hit that bloon; sniper_025 bloon-exact (26 frames of 1-ulp positions, first rt 114).
Committed: new child objects from an instant shot's pop are kept
out of the next frame's grid until they move (`in_instant`, HYPOTHESIS P-INSTANTCHILD):
sniper_500 / 502 MATCH, 520 bloon-exact.
Latest survey: 005 / 020 / 025 / 205_x / 420_close / 520 bloon-exact (position ulps or an
off-map shot); 030 rt 2591, 032 / 040 / 050 / 052 / 250 first differ at rt 73-74 (an instant
shot at an entrance bloon: game (-147.04, -22.9) vs clone (-153.34, -22.9)).
Committed: instant shots keep their collision-circle offset from
the target as they follow it (`inst_off`); sniper_032's rt 74 difference gone (now 1-ulp at
873; bloons rt 1867: Bouncing Bullet 2530 jumps to Blue 2523 at 1866 and pops it, the clone's
doesn't: RetargetOnContact timing, not looked at yet).
Committed: a retarget (Bouncing Bullet) moves an instant shot's
Target too (`retarget`); sniper_032 bloons now first differ at rt 2209 (three Shrapnel
fragments on one Black in a frame: game leaves a Green at 343.29, clone a Blue at 343.08).
Survey of the other sniper DIFFs (before this): many first differ at rt 73-74 (a cluster of
shrapnel-like projectiles at ~(-156, -21)) and later pop MOABs early; sniper_020 rt 12 (a Yellow
in the game only), 500 / 502 a Ceramic.

## Ninja notes (2026-11-01)

All 34 ninja recordings re-recorded with `# seed` (pending/ninja). Committed:
- TargetTrack (Caltrops; Spike Factory's plain Track mode): `supplied_track_point` = visible
  in-range segment points sorted by squared distance from the tower (stable), forward
  Fisher-Yates with syncedRandom (Next(i, n)), then each throw takes the next point plus a
  two-draw offset (VERIFIED by recording ninja_002: the game's -134.1, -99.1, -113.1, -92.1,
  -106.1 sequence and offsets match exactly).
- TrackTarget's look clock starts when the shot is made; a shot thrown with a target doesn't
  look on its first frame (ninja_002: a shuriken keeps a Black behind the entrance trees).
Committed: Sabotage's SlowMinusAbilityDurationModel exported as a
slow (`minus_age`: lifespan less the projectile's age); ninja_040 first bloon diff 121 -> 2504.
Committed: Wind (Distraction) chance and distance now use the
synced RNG (Wind.Collide @0xcf7fd0, MoveWithWind.Attatched @0xffec70). ninja_040 2504 -> 2682,
ninja_010 240 -> 402. Still to port (decompiled, see those addresses): Wind.Collide skips (no
draw) a bloon already in wind (Bloon +0x224 windCount, held by MoveWithWind until it reaches its
new track spot; MoveWithWind.Process @0xffeeb0 moves its position toward it at the bloon's
speedFrames x a constant x speedMultiplier), not IsBloonValidForPushback (@0xfb4240: on the map,
not behind spawnDist - radius x k), with tagFilter / Moab / boss tags; the clone teleports.
ninja_010 rt 402: the game rolls no wind on a Yellow the clone pushes back.
Uncommitted until the regression passes: MoveWithWind carry ported (Bloon::wind: no track move
while carried, straight at its track spot at speedFrames x speedMultiplier, ends within 3 x
speedFrames), Wind.Collide's skips (already carried, not valid for pushback, tagFilter), the
bloon looked up by id after the hit. OPEN (ninja_010): the clone's wind rolls are the seed's raw
NextDouble sequence from draw 0 (draw 13 = 0.0919 gives a wind at rt 402), but the game's first
wind is at rt 927 and draws 13 and 14 are both <= 0.15, so the game makes extra synced draws
(or skips rolls) before rt 402 that the clone doesn't. Find what else uses syncedRandom for a
0-1-0 Ninja (decompile Wind.Collide's caller order, other projectile behaviours).
Distraction wind DONE (ninja_010 MATCHES; regression held: ninja 7, others unchanged): carry with
`wind` / `wind_new` (holds still the frame it's attached, the first child inherits it with the
parent's place), validity = alive (hp > 0), not carried, on the map, not behind spawnDist - r x
1.25, not within 10 past the first on-map segment's centre, tagFilter; Wind runs after the
DamageModel. SimRecorder now logs every syncedRandom draw as `R d <value>` lines (before the
frame's F line): compare with the clone's draws to find RNG mismatches in minutes. Only
ninja_010 has R lines so far; re-record a tower (with the new recorder, installed) to get them.
ninja_002 MATCHES: Seeking Shuriken is TrackTargetWithinTimeModel (timeInFrames 3.48): the
clamped turn / (timeInFrames / elapsed), clamped again (@0xcf3560); caltrops (ArriveAtTarget,
filterCollisionWhileMoving) set canCollideWithBloons in the Process that arrives, after that
frame's collisions, so they hit from the next frame. Ninja 9/34. Re-recording (with R lines) was
paused: the PC ran out of commit memory (Ghidra/java can't start, one game launch crashed); only
ninja_000_close and ninja_010 are new. Also done: Shinobi Tactics' pierce (MutatorTower.Mutate
@0xd92090: + (1 - multiplier) x the original pierce per stack, `Buff.pierce_pct`); CollideBloon
exhausts once pierce < 1 (a 0.16 rest is spent); RandomAngleOffset (@0xc8fe40) turns each shot by
a synced draw after the eject point. Ninja 12/34. OPEN: with Shinobi, about 1 shot in 6 is made
with +1 pierce (3.16, ninja_030/040: irregular, not the target, not Wind.Initialise): likely a
synced roll; needs a recording with R lines. ("weapon 1 first throw 120 vs 134" in 040/050/250
is only units: the game's frame count, rt + 14.) TrackTarget's new-target pick takes, on the
nearest segment, the valid bloon first in Path.bloonsList order (path_rank), not storage order:
ninja_502/502_close MATCH, wizard 21 -> 26, sub 14 -> 16.
Wind, more (ninja_020 MATCHES, R lines now in pending ninja_020/030/040): no roll after an immune
hit (Leads); the hit's other children take the MoveWithWind mutator, each with its own distance
draw (a third synced draw that frame), clamped the same; a carried bloon stays filed on the
segment it was blown from (`wind_seg`: towers in range still target it); a carried child's
first-Process `fresh` is used up. RRBTD6_RNG_LOG=1 with `--one` prints the clone's draws;
compare them to the R lines (scratch script: pair R lines by the next F's rt, find the first
draw whose rt differs). Ninja 16/34.
OPEN, Shinobi +1 pierce (030/040): some throws are made with 3.16 instead of 2.16, every 6-8
throws in a run (030: rt 223, 427, 631, 869, 2649, 2853 ...), no synced draw at the throw, not
the target, eject point, rotation, missed frames (W rate 34, missed 0) or pooled leftovers.
AlternateProjectile counts per weapon (GetAnimation @0xc690c0: count + 1, back to 1 past interval,
alternate at count == interval): Flash Bomb every 2nd throw of that weapon. Slow.Collide (@0xcde360) with
matchLayersWithDamage: layers + (int) the projectile's damage (Flash Bomb's stun 1 + 3 = 4).
Grow (@0xff1b70): on its first Process on a model with overrideChildWithColor (White, Purple:
Pink; Lead: Black) the bloon keeps (child colour, parent colour) and every child copies them; a
bloon whose base has the child colour grows into growToId with its colour swapped (a White's
Pinks grow back into Whites). A White a hit passes straight through never sets them (dart_400).
ninja_003 MATCHES. Then ninja_004/005 MATCH: EmitOnTime (Sticky Bomb splash) waits a frame
like a new DoT, fires from where its bloon is after the move, with that bloon in its
collidedWith; bloon states match mutators whose id contains the state (GetMutatorsByKey
@0xf36040: "StickyBomb" = StickyBombSplash); P-LIFEFRAMES mutator lifespans truncated to whole
frames. TrackTarget's seek-angle and line checks take a bloon newer than the projectile at its
previous spot (ninja_502_last/strong). Ninja 22/34.
Wind, more (320/420_* re-recorded with R lines; 420_strong MATCHES): MoveWithWind.Attatched
(@0xffec70) adds offTrackCount and takes the distance off distanceTraveled at once (clamped);
OnDestroy (@0xffee80) takes the count off. A carried bloon is rolled for again only when the hit
pops it into more children (its behaviours are remade); every child of a carried bloon copies the
wind (no draw) from the parent's spot and distance; IsBloonValidForPushback's behind test is
strict (<). OPEN (ninja_320 rt 3150 / 3176, 420_close 3286, 420_last 3019): the game rolls for a
carried White at distanceTraveled 173.6, which the clone's "entering" rule (first on-map segment
centre + 10 = 195.5) rejects; that rule came from ninja_010 rt 15 (no roll on a Black at 186.7,
x -146), which the game's Map.IsPointOnMap may explain instead: decompile it and compare with
`on_map`. Ninja 23/34.
Shinobi + Caltrops (032/052/025/050/250/520 re-recorded with R lines; the scratch draw compare must
read every R kind: `R r lo hi res` is Next(lo,hi) = (int)(d x (hi - lo)) + lo): Shinobi's pierce
share comes from the first projectile in the tower with the same id (the caltrops get 8% of the
shuriken's 2: `shinobi_base`); support mutators reach a tower from the frame after it is placed
(its rt 1 Caltrops 6 pierce); a model change (support set) remakes the TrackTargetSupplier points
on the attack's next Process, firing or not, and the cursor carries on (P-TRACKCURSOR).
The +1 pierce SOLVED: Weapon.fractionalPierce (as EmitOnDamage.Collide @0xcbb8c0) adds up each
shot's pierce - (int)pierce; at 1 that shot gets +1 (Shinobi's 0.16: every 6-7 throws). Between-
rounds weapons (Sabotage) keep lastEmission on sim_elapsed (P-SIMTIME). Ninja 27/34. An ability's
temp support reaches towers from the frame after activation and leaves a frame after it expires;
the TrackTargetSupplier points use the tower's range at the time (ninja_052). Ninja 28/34. Left:
Wind model SOLVED (supersedes the guesses above): a bloon the wind carries (offTrackCount, from
Attatched at once) is never rolled for; the success's hit children take the mutator, each with its
own Attatched draw; and every NEW object a carried bloon's pop makes copies the mutator
(CopyMutatorsFromBloon @0xfb0f40 -> Mutable.CopyMutatorsFrom @0xf35ac0: AddMutator, ApplyMutation),
so it gets its own Attatched: a distance draw and push from the parent's spot and distance (the
first child, the parent object, keeps its wind, no draw). The entering rule stands. ninja_320 and
420_close MATCH. Ninja 30/34. A carried bloon that degrades is filed on its path again at its
distanceTraveled then (no longer targeted from the segment it was blown off: 420_last MATCHES).
Ninja 31/34. The success's child draws go once per object (a child taken further is listed again);
P-SEEKOFFTRACK: TrackTarget doesn't take a carried bloon as a new target (032 MATCHES). Ninja 32/34.
NINJA DONE, 34/34: Path.Process (@0xf6fe60) files on its segments only the bloons with
offTrackCount 0, so a carried bloon is on no segment; Targetting.GetTargets (@0xffa980) takes the
off-track ones after the segments' targets (P-OFFTRACKRANGE: within range + radius;
P-OFFTRACKORDER: newest factory object first). (The wind_seg filing above now only matters for
seek / closest, which skip carried bloons anyway.)

### FIXED map_geared_spike_204_mk (0.714, HYPOTHESIS P-THROWCACHEPOS; not a platform split)
- At a gear turn's end (logic_throw_cache) the supplier's centre is the tower's spot now (its stored args.0 was
  from the last on-the-move pick, rt 1096, 18 units back: 3 points instead of 8), and GeneratePoints runs at once
  as well as at the next Process (the game's two 8-point shuffles, 1158 and 1159). MATCH; full Mac set +1, no
  losses. RRBTD6_NO_THROWCACHEPOS. The analysis that led there:
- Spike 290 thrown at 1198 lands elsewhere because the synced stream is shifted, not because of the aim maths. The
  game's TrackTargetSupplier shuffles (R r lines) come at 1070 (Next(1)), 1095 (3), 1099 (3), 1158 (8 x Next(8)) and
  1159 (8 more). The clone (RNG log; its round_clock labels run one later) shuffles 1, 3, 3 at 1071 / 1096 / 1100,
  then only its 3 points again at 1160, and DBGSUP shows its list stuck at 3 points (around (-110, -15)) from 1096 on.
  So the clone misses the game's 1158 regeneration and has 3 points where the game has 8. The factory sits on gear
  area 0 (ATE moves every frame, OM 0 throughout); gear area 2 ends a turn at 1159 (its first point reaches x 0).
  TRIED: refreshing every tower's points at any spin's end (not only towers on that area): no change. Next: the
  clone's tower spot on the gear at 1158 vs ATE (-86.70, 27.32), its in-range segments there, and what remakes the
  points at 1158 (the non-MK recording reshuffles 10 points every 26 frames from rt 26; this one has none before 1070:
  mode Standard vs Clicks, and the factory's MK rate 1.6975).
- FIXED (0.718, HYPOTHESIS P-RETREATQUIET: a ComancheDefence mini on its Retreat takes no repulsion and doesn't
  attack; full Mac set +2: map_rake_heli_204_mk, lives/helipilot_004_mk, no losses). Was: OPEN
  map_rake_heli_204_mk (mk_maptowers): first diff 2253 (planes). That frame the game's off-map heli 3914
  (at (200, 43.39), a BallisticMissile attack) is gone, the Comanches 645 / 1658 drop their group offsets (+-15 -> 0)
  and start moving (645: velocity (-5.738, 4.386)). The clone's 645 (DBGHELI index 1) gets repulsion from "near
  [1, 232]" (total 380, sum (0.002, 33.66)), y velocity 7.557: a heli at index 232 the game doesn't have then (made
  or removed a frame apart). Caveat: this run's cursor is active and MOVES (IN lines rt 2-1026, 3293-3336), so the
  user may have touched it; the clone replays IN lines, so it stays comparable.
  SAME KIND: lives/helipilot_004_mk rt 2483 (cursor active and still at (71.43, 1.48) all run). The Comanches 655 /
  1029, held at the Heli 420's +-15 group offsets, drop them to 0 and start moving. Their velocities differ from the
  game's by exactly the clone's repulsion from 420 (DBGHELI HELIR: near [420], sum (0.009, +-15.0), total 216.6; game y
  -6.238 / +1.022, clone -2.628 / -2.589): in the game 420 is NOT in their heliPositionsInRepulseRange then. Their
  lists date from their last moves (into formation, 15 from 420). TRIED (Mac copy): symmetric HeliEnter / HeliExit
  (a heli's move also updates the others' lists): no change here, rake_heli worse from rt 599. Next: what the game's
  list holds for a heli that sat in a group offset (cleared while grouped? range 15 exactly?).
  (2026-11-30) Range is 30 (otherHeliRepulsionRange, every model), so 15 is well inside. 655 is made at rt 511 198
  away, enters 420's range at 636 by its own move, stays inside till 2526; 420 never moves (the cursor is still). So
  under the clone's rule (a heli's check after its own move lists the others inside) 655 lists 420 from 636, and
  the game evidently doesn't. TRIED: the swapped rule (a mover adds itself to the others' lists): no fix, heli
  27 -> 24. Next idea: membership cleared while a heli follows the touch with a group offset (FollowTouchSetting /
  HeliGroupOffset.Update), i.e. grouped helis don't repel; check heli_005's Comanches (grouped, yet listing the Heli).
  Also: at 2483 the clone's destinations for the two Comanches jump far off the map ((-35.0, -166) and (-200, 25.3),
  DBGHELI HELI), so they're likely LEAVING (Comanche Defense's mini-Comanches timing out, flying off to despawn by
  2526+). A leaving heli may skip repulsion (or be dropped from / drop its lists): find Comanche Defense's leave
  behaviour (the sub's model, its HeliMovement custom target on expiry) before changing the repulsion rule.
- FIXED (0.716, HYPOTHESIS P-PSIENDHOLD: the bloon stays put the frame its hold ends, one frame only, so the queued
  OnDestroy damage lands first; full Mac set +1, no losses) map_protecttheyacht_psi_l10_r40 (cash 5 short from 2056). A Pink (game 1844,
  clone 257) held by Psi at dist 473.6, at the exit, health 1. Its hold ends in frame 2056 in both. In the game
  PsiBloonBehavior.OnDestroy's Bloon.Damage pops it (HB 1844 destroyed, +5 cash) and Destructive Resonance hits it at
  health 0. In the clone the end only queues that damage (`dots`, "Psi"), the released Pink moves and LEAKS
  (removed through the leak path, no cash), and the dot finds no bloon. Fix direction: apply the Psi OnDestroy damage
  inside tick_bloon_effects, before the move. TRIED (reverted): keeping the bloon held to the end of that frame
  (psi = now + 1): a bloon survives from rt 1153, much worse. Also patspond_psi rt 2257 / polyphemus_psi rt 2663 are
  the 0-health re-hit pierce family (handed to the co-op session).
- FIXED (0.717, HYPOTHESIS P-POPKEEPROT; the SR probe pending/probe_sr/etienne_l18_r80_sr showed it): the first
  child of a pop is the parent object and keeps the parent's rotation (Zomg 565 284.48 -> its Bfb 285.06 -> 285.60);
  the clone set it to the path heading (291.7), so the family offsets (kind_rot) were off. Full Mac set: etienne_l18
  MATCH, no losses; the ordering theories below (P-POPROT / P-FRESHROT / AOE) were red herrings. Was: OPEN
  etienne_l18_r80 (hero_levels, one state frame): projectile 9694 (pierce 9, z 254, heading -175 deg) hits Bfbs
  565 and 9711 in frame 3087 in the game (565 first). The clone hits 9711 (clone 17) at 3086, from (-42.10, 54.40)
  against its pre-move spot (-31.45, 74.1), 22.3 away, then 565 at 3087. So the clone's Bfb circles reach about 3
  further that frame. Suspect the shared CollisionGroupData offset (mrot / kind_rot): 565 is on the corner (y -72.9,
  turning), 9711 / 9720 straight on y -74.1. CONFIRMED (DBGKR, Mac copy): the Zomg 565 pops during 3085 into 565 +
  9702 / 9711 / 9720; at 3085 only 565 (turning) moves and writes kind_rot (291.72); the three children are `fresh`
  (no move, no SetRotation) until 3086, so the 3086 collision uses 291.72 and reaches 9711 early. TRIED: a MOAB-class
  pop child writing kind_rot (its path rot, cseq) as it is made (P-POPROT, all children or only n > 0): etienne_l18
  MATCH, but brickell_l16-l20, churchill_l20, quincy_l19, ace_205 / super_250_village_r102 lose one Bfb-hit frame
  (brickell_l16 rt 3439: a Bfb at 682 in the clone, 700 in the game). So children do set the family offsets
  sometimes; next: where in the frame each pop happens (collision pass before the moves, or towers after) and
  whether a child's SetRotation takes the parent's rotation or the path's.
  Also TRIED (Mac copy): fresh MOAB-class bloons made this step writing kind_rot in the move loop (their process-list
  turn, no move; P-FRESHROT): etienne_l18 MATCH, brickell_l16 still loses. brickell_l16 is the same shape (Zomg 308
  pops at frame 3438 into 308 / 1720 on the corner and 1729 / 1738 straight), yet at 3439 the game's
  BaseProjectileAOE 1754 (z 120, (-14.80, 65.86)) hits 308 and 1720 but NOT 1729: the game's offsets there are not the
  straight 270. etienne_l18's hitter is a plain BaseProjectile (z 254). Next: whether explosion / AOE collisions read
  the shared offsets differently from plain projectiles (Targetting.CanHitMoab vs CollisionChecker), before any rule.
  TRIED (Mac copy): P-FRESHROT plus explosions (pid with "AOE" / "Explosion") reading a move-only kind_rot: etienne_l18 and
  brickell_l16 both MATCH, but ace_205 / super_250_village_r102, churchill_l20, quincy_l19 lose a MOAB-hit frame with
  plain projectiles (quincy_l19 rt 2895 BaseProjectile 11465, super_250_village rt 1285 Projectile 12725). So the
  projectile type isn't the split either. Parked; a SimRecorder probe of CollisionGroupData's precalculatedOffset per
  frame (or the SR lines: SetRotation on MOAB-class, already recorded in newer recordings) would settle the order. Other open etienne_l11 (rt 2264) / l15 (1380) / l19 (1975) are drone
  (plane) / projectile spot drifts, the known pet movement family.
- OPEN hero_maps2/map_patspond_psi_l10_r40 (1 state frame, pierce 8 vs 7 at rt 2257) and map_polyphemus_psi_l10_r40
  (4 state frames, pierce 1 vs 2 at rt 2663): Psi's DestructiveResonance. The game's first H is on its dead Target (health
  0, pierce unchanged: CollideBloon on a popped bloon costs nothing); then per frame it re-touches bloons with no damage
  and no pierce (H health unchanged, e.g. 2337 / 2360 at 2257: same lineage, collidedWith), paying 1 only for new
  lineages (2337 at 2256, 2370 at 2257) -> 8. The clone pays 415 (2256), 423 and 425 (2257, layers 422 / 424) -> 7: it
  treats one of those as a new lineage where the game's 2360 is not (check 2360's parent and the clone's layer ids
  for children made by the pop that spawned the Resonance; DBGE "DBGAIM hit" on the Mac).
- OPEN hero_levels/churchill_l14_r60 / l15 (positions from rt 1118, a Purple at 3287) and likely l17_r80: the base
  (ChurchillBaseRotation) turns at 0.5/frame; by frame (sim, = F) the clone's pre-move base_rot equals the game's W
  rotation exactly from 256 to 783. At 784 the game stops at 5.6704636 (rests there to 1025) while the clone, latched on
  target 78.62 (base_state.3), takes one more step to 6.17, so every later turn is 0.5 off and the shell's eject point
  ~0.1-0.2 off (rt 1118). Bloons are present at 783/784 (BL lines), so not !any_bloon (TRIED P-BASENOBLOON: it stops
  the clone at 784 but the restart is then a frame late, 1026 vs 1025). Likely: the game re-reads the turret display
  rotation each frame (the turret's AT 1 lost its target around 782), so the turn ends when the display stops leading,
  not at the latched target. Check ChurchillBaseRotation.Process @0x180d07d20 for when it latches / re-reads.
  (later) Process @0x180d07d20 latches rotationTargetAngle (rotateToTarget) and pauses after its step when it reaches
  the target OR BloonManager.GetGlobalBest(pos, 99999, First-ish static TargetType) is null. GetGlobalBest
  (@0x180fca710) is a TryGetValue on a cached best per TargetType key, null when not cached or the cached bloon is
  destroyed (+0x21). So frame 783's pause is a null GetGlobalBest with bloons out. TRIED P-BASEBEST (null when the
  frame-start leader by prev_dist was popped this frame): far worse (l14 bloons from rt 693, l17 from 1148), so the
  cache is refreshed after pops. Next: find who fills that dictionary (BloonManager field +0x18 -> +0x2a0 -> +0x98 ->
  +0x60) and when it is cleared; at 783 maybe nothing was filed for that key (e.g. filled only by towers that asked
  this frame, and the turret stopped asking when its target went).
  (2026-12-01) The cache: PathManager.targets (Map +0x98 -> +0x60), cleared and refilled once a frame by
  PathManager.Process (@0x180f6c720: Path.Process per path, then FindGlobalBest @0x180f6a7d0 merges each path's
  per-key best with the key's comparer); the base's key is TargetType.First (TargetType static +0x18, from the
  .cctor @0x1811b0f80; key = its int + 0 for camo / 0 for the other flag), range 99999 capped to 2000. Process
  turns first and then pauses on a null GetGlobalBest (same order as the clone). In l14 the clone's pre-move angle
  matches the game's W line to frame 784, where the clone's bloon list is already empty but it still turns once
  (5.67 -> 6.17); the game's last turn is frame 783 (5.17 -> 5.67), with 13 Blues still listed (dist 413-426) and its
  leader 1788 popped at 782. TRIED (Mac only, not committed) RRBTD6_BASEBEST2: the frame-start First leader (dist,
  path_rank) cached by id or by factory object `obj`, null when it's gone at the base's step: same as P-BASEBEST
  (l14 693, l17 1148): it pauses at frames 610 / 628 / 636 / 652 where the game's base keeps turning every frame
  (W -68.33 at 636 ... -30.33 at 712). So the cached First isn't the clone's leader there, or the base runs where
  pops this frame don't count yet. Next: find where in Simulation.Simulate PathManager.Process and the towers'
  Process run (which side of the bloons' moves and the collisions), and which bloon Path.Process files as First.
  (later) Simulation.Simulate (@0x180b4e390) runs RootObject.ProcessRootObject over the process list in order, then
  UpdateStagedCash: so PathManager.Process runs where the Map's root object sits in that list (likely first, before
  the bloons move), and the base in Churchill's tower Process (after older bloons' moves, before newer projectiles'
  collisions). Check the Map's place and whether PathManager.Process is called from Map.Process.
- FIXED 0.725 (P-TAKEDOWNWORTH, RRBTD6_NO_TAKEDOWNWORTH) mk_ab/monkeybuccaneer_040_ab_mk (cash 381 vs 762 at rt 404,
  Standard): MoabTakedownModel.increaseMoabBloonWorth is false on some models (the 0-4-0's), true on others (0-5-0); the
  exporter now carries it as takedown.increase and the hook pays cash x mult + add only with it (and not in CHIMPS).
- FIXED 0.726 (P-BREWATTACK, RRBTD6_NO_BREWATTACK) combo_abilities / combo_abilities_mk (ZOMG health 2759 vs 2758 at rt
  243): towers_phase copied the tower's buffs once per turn (`buff`), so after a brew went on one attack's shot the
  refresh (buffs_stale) reached self.buffs but not the later attacks' shots. The acid's last shot is the 0-4-0 Super
  Monkey's main attack (774, 3 damage); its off-hand attack's 786 that frame has 2. `buff` is now re-read at the refresh.
- FIXED 0.727 (P-EFFECTBUFF, RRBTD6_NO_EFFECTBUFF) combo7_lotus / combo7_lotus_mk: an EmitOnTime effect's projectile
  (Master Bomber's StickyBombExplosion, the bomb stuck long before) takes the tower's buffs as it is made: pierce_all
  (rt 1047: 13 = 10 + the berserker brew's 3), damage (rt 1429: 601 on a DDT under berserk alone) and tag mods (acid,
  rt 753), and no longer the throw's acid. +2; combo2_big / _mk first difference 410 -> 1197 / 1213 (DdtFortified
  health 1196 vs 1192 next).
- OPEN mk_combo/combo5_status_mk (ZOMG 538 health 3884 vs 3934 at rt 952): Glue 0-2-5's MoabDamageOnHit DoT. The glob
  ("Projectile", DoT 30 / 60 frames, lifespan 0.95 s) re-applies it every 45 frames ("M add ... before 12 after 57") and
  the beat stays (ticks 880, 940). At 951 its on-contact "Splat" (same id, DoT 50) puts it on ("before 13 after 57") and
  the DoT ticks at 952 (BD lastTick 940 -> 952, TD of tower 449 +50): a fresh DoT ticking at once (triggerImmediate),
  not the old beat. The clone's same-id, different-model path (`Some(x) if Dot`, from boomerang_paragon_r98, where a
  paragon's burn over a 0-0-5 burn KEEPS the old beat) inserts the new one behind / keeps the tick. Find what differs
  (mutator priority slot? the old one replaced vs both kept; Mutable.AddMutator @0x180f34f20) before changing it.
- FIXED 0.728 (P-DECAMOFIRST, RRBTD6_NO_DECAMOFIRST) combo2_big / combo2_big_mk (DdtFortified health 1196 vs 1192 at rt
  1197): a shot that strips camo (RemoveBloonModifiers, decamo) does it before its damage, so its own +Camo
  DamageModifierForTag doesn't count: the 0-2-4 Ninja's flash bomb Explosion (3, +1 village, +4 Camo) takes 4 off a
  DdtFortifiedCamo, a DdtFortified from then. +2, no losses.
- FIXED 0.729 (P-BOUNTYSUB, RRBTD6_NO_BOUNTYSUB) mk_up/druid_paragon_mk (+100 at the round change, rt 2838): the
  paragon's CashPerTowerInRange (base 240, extraCashPerTier for BananaFarm / DruidParagonTree) counts its trees, but the
  clone's trees are sub-towers under the parent's def ("Druid"); they now match by the sub-tower's TowerModel.baseId
  (sub.spec.id). Five tier-0 trees x 20 = 100. +1, no losses.
- DONE (2026-12-01, P-ATENDPIERCE, RRBTD6_NO_ATENDPIERCE): the line's end projectile takes the pierce the line's own
  hits spent (ray 639 hits MOAB 592, 50 -> 49, and its end projectile 648 starts at 49; 667, from a ray that hit
  nothing, at 50); the clone takes it off after the line's instant pass. dartling_400_400_mk MATCH; full Mac
  regression 2343 -> 2344. NOTE: combo_alch_*_dart give different results run to run with the same build (6 or 12
  position frames, sometimes MATCH): something in the clone is nondeterministic there (hash order?).
  (2026-12-01) FOUND: 486 of 3126 pending recordings have no `# seed` line (made before SimRecorder wrote one), and
  the harness left freeplay_seed on Game::new's clock seed, so their synced draws (the Acidic Mixture dip's tower
  pick at rt 1 in combo_alch_*_dart) changed every run. The harness now seeds those with 1: every run is the same
  (full Mac regression 2347 both ways, same DIFF list). Their real seed is unknown, so a seedless recording whose
  result depends on synced draws needs a re-record with a seed to be matched.
- (was) OPEN mk_up/dartling_400_400_mk (state, pierce 49 vs 50 at rt 52): Ray of Doom's ProjectileAtEnd (pierce 50, 4 frames,
  remade every ~11 frames at the ray's end). Tower 1's 648 (PO in the rt-51 block) shows pierce 49 on its FIRST P line
  (rt 52, written before that frame's hits), with no H line before it; its first H (rt 52, Moab 592 166 -> 153) leaves
  48. Tower 2's 658 / 667 start at 50, as did tower 1's earlier 609 (P 50, H -> 49 at rt 40). The clone's starts at 50
  and first hits at rt 53. So one pierce goes in 648's creation frame without a CollideBloon (a collision the H hook
  misses, or a model with 49?). Check which collisions cost pierce without CollideBloon (CollideMap / props), or
  whether the end projectile is made from the ray's Projectile with its spent pierce.
- PARTLY FIXED 0.736 / 0.737 (P-GRAPPLEHOOK, RRBTD6_NO_GRAPPLEHOOK; RRBTD6_NO_GRAPPLEFRESH) mk_up/bucc_paragon_mk: the
  Navarch's Grapple attacks (export `grapple` on the attack) throw a MOAB Takedown Hook from the weapon's eject point
  instead of a projectile, skip a bloon already hooked (visible_spot and the two typed-target filters), and a hook made
  in the towers' phase first moves next frame (MOAB 501 last seen 185, 381 at 186). 1689 -> 642 bloon frames, first
  bloon diff 186 -> 262; bucc_paragon_r40 still matches; no losses. MultiHookManager's hook booking isn't ported (only
  one MOAB-class bloon is out here). Next: the paragon's sub-towers: the game's 935 appears at 183 at (-9, -3.02),
  1014 at 256, 1197 at 345, and the first fires only at 356; the clone's tower 4 is at (-9, 6.98) and fires from 184.
  The sub-towers are BuccaneerParagonPlane, made by attack 6 "Plane Spawner" (rate 1.2125 s, ~73 frames: 183 -> 256;
  345 later, P-PARAGONRATE hold?) whose shot (speed 0, lifespan 0) is a CreateTower projectile from eject
  (0, -10, 3.5). The game's plane stands at y 9 - 12.02 = 10 (ejectY) + 3.5 / tan 60; the clone's at 9 - 2.02, so
  the -10 eject y is lost for this spawner (check the weapon's eject path for a CreateTower shot, the paragon's
  rotation applied to it, or the AirUnit spawn resetting the position). Second: the game's first plane only fires
  from 356 (173 frames after it appears), the clone's from 184 (initial weapon cooldown / AirUnit take-off for a
  BuccaneerParagonPlane).
  CORRECTION (2026-11-30 later, DBGPLANE on a Mac copy): the position is right. The clone's Paragon spawner shots at rt
  182 / 255 / 336 come out at clone (-9, 3.02) = game (-9, -3.02), the game's 935 spot; the 5-0-0's planes made at
  rt 1 / 59 go at the purchase (buy_paragon removes the upgraded tower's subs), as the game's do (only 232 has W
  lines from rt 62). The difference is in which sub-tower fires when: compare's "tower 4: 0 vs 149 throws (clone
  from 184)", "tower 5: game first 242 / clone 257", "tower 6: game 257 / clone 356", "tower 7: game 356 / clone
  none". The game's plane 935 (made 183) targets 983 from 242. So the game has one more sub-tower with a weapon
  that never fires, listed before the planes, and its planes each fire a frame or more after they're made; the
  clone's first plane fires at once (184). Next: list the game's TD / W tower ids in creation order around rt
  180-260 and map them to the clone's towers (what is the game's tower 4?), then the first-shot delay.
  (later) ANSWERED the mapping: game towers in first-seen order are 232 (Paragon), 281, 342 (sacrificed), 386 (the
  5-0-0's plane from rt 2), 600 (its plane from the rt-59 spawner shot: TD only at rt 60, gone with the sacrifice),
  935 (183), 1014 (256), 1197 (345). The clone makes its 600 too (DBGSUB: rt 60 sim 74, before the purchase) but the
  purchase removes it before the frame's dump, so it never shows and every later index is one lower. Aligned: 1014
  and 1197 fire a frame after they're made in both (257 / 356); the real difference is the first plane: the
  game's 935 fires first at 242 (AT target -1 until 242, then 983), the clone's at 184, while the only bloon out is
  MOAB 501 being reeled in (grappled 180, gone 185). Likely the plane doesn't target a grappled bloon
  (GrappleTagMutator). TRIED: skipping hooked bloons in visible_spot / the typed filters for every attack: no
  change, so the plane's targeting goes another way (find the AirUnit / fighter target function for
  BuccaneerParagonPlane). Also the clone's third plane comes at 337, the game's 1197 at 345.

  FIXED 0.742 (P-FPGRAPPLE, RRBTD6_NO_FPGRAPPLE): a grappled bloon (a hook on it) is no one's target, fighter_search's
  pick and every attack's filter alike. bucc_paragon_mk / bucc_paragon_pop: 0 bloon, position and state frames
  differ. Left: compare's weapon line only. The game's plane 600 (rt 60, gone with the purchase) has a tower slot,
  so the game's towers are one index further on (tower 4: 0 throws; 5 = 935, first 242). The clone's own rt-60
  plane is made in step 60 and removed by buy_paragon before step 61, but its index doesn't line up. Check how the
  harness collects clone_ids (towers seen at the frame dump) against the game's W/TD lines for a tower that lives
  one frame.
- FIXED 0.740 (P-POP, RRBTD6_NO_POP) Monkey Knowledge ParagonOfPower: a Paragon's rate x rateMultiplier (0.8333) while
  no non-paragon tower of its base id (any owner) is tier 5 (CheckBuffs @0x180e73ed0, from the co-op session's find).
  mk_sub ace / bomb / boomerang _paragon_pop MATCH (bomb's tier-5 Bomb at 1500 takes it off). Harness: every
  knowledge recording now loads local_extracted/game/mk/<masks>.json (tools/rec/mk_subset.py build <masks>), the
  owner's "full" set ffffffff,3fffffff,3fffff,1fffff,1fff,7fff too: it lacks ParagonOfPower, which game_mk_all.json
  has, so with P-POP 15 *_paragon_mk recordings broke on game_mk_all. RRBTD6_MK_ALL=1 restores the old path.
  Rebuild those files with --force after an exporter change (they are what the harness reads now).
- OPEN mk_rr/desperado_004_mks5 (compare: weapon 0 throw #35 "game 2090 / clone 2091"; first state diff 2131): those
  are lastEmission values, on the weapon's own clock (Weapon.Process reads Simulation +0x38 or +0x30 by the model's
  +0x59 flag), not round time: at rt 2082 lastEmission 2082, and it only shows 2090 at rt 2131. So the game's shot is
  at rt 2131 = 2082 + 49, the rateFrames it recalculated the frame after the 2082 shot (W: 29 at 2082, 49 from 2083;
  the leakDanger rate, P-DANGERLIVE); Weapon.Process fires when lastEmission + rateFrames <= that clock (VERIFIED-
  DECOMP @0x180c50670). The clone (DBGRATE) works the rate out only at a shot (29 at 2082, base 1.2) and fires at
  rt 2132, a frame late: its between-shots rate is 50, or its clock is a frame behind. Next: print the clone's
  rate_frames each frame 2082-2132 (and what recalculates it between shots: CalcRateFrames on danger / model
  change), against the game's 49.
  (later, DBGRF on a Mac copy) The clone's weapon 0 ("Weapon", 1): rate_frames 29 to rt 2083, then 50 from 2084 (the
  buff_rate 0.6 -> 1 change, br at 2083, recalculated at 2084), danger -0.00175 (unchanged since 2049); the game shows
  49 from 2083. So the clone's between-shots recalculation is a frame late (2084 vs 2083) and 1 frame longer. TRIED
  P-DANGERLIVE2 (compute_danger before that recalculation): no change, so not the danger. Next: what ends the 0.6
  buff at 2082/2083 (a knowledge item absent from mks5: QuickHands / BionicAugmentation / DoorGunner?) and
  st.rate()'s other factors at that frame (r for 49 is in (0.800, 0.8167], for 50 in (0.8167, 0.8333]).
  (later) It is Vagrant, not danger: this weapon has leak_danger 0 and vagrant [0.45, 0.09, 0.02, 0.5]; with no
  other tower, 0 bloons in its zone give 50 frames, 1 gives 49 (f32 worked out). DBGVG: at 2080-2082 one bloon is
  in range (39.6-41.4 away, the tower's zone (0, 1)); at 2083 it is gone (popped by the 2082 shot). The buff ends at
  2083 and the clone recalculates with the weapon's own zone_in (st.vagrant_n.1 = zone_in.len()), which is already
  empty; the game counts the zone as last kept, the popped bloon still in it ("bloons destroyed since included",
  recording desperado_002 rt 1570). TRIED P-ZONEFIRST (refresh an attack's zone right after it, before the next
  attack's instant_pass): no change, so the bloon leaves zone_in some other way at 2082. Next: print st.zone_in on
  the 2082 / 2083 frames and find the code that drops a popped bloon from it (or the refresh at 27703 runs after
  the hit), against Zoned<Bloon>.Process keeping destroyed bloons until its next Process.
  (later, DBGZI) The weapon's zone_in is [607] at the 2080 / 2081 refreshes and [] at 2082's (the refresh after the
  weapons, 27703, runs after the 2082 shot has popped 607), so the 2083 recalculation reads 0. TRIED P-ZONEPRE (the
  refresh before the weapons, after the recalculation; the post one off): desperado_004_mks5's throw #35 then
  matches (next diff #36 at 2137), but the desperado set falls to 28/35, so the general order is right as it is.
  Narrower idea: a bloon a shot pops in the tower's own turn stays in its zone until the next refresh (keep ids of
  bloons destroyed after the turn began; the game's list holds destroyed bloons until Zoned.Process runs again).
  TRIED P-ZONEKEEP (the after-weapons refresh also keeps bloons that were in range as the turn began and are gone
  now): desperado_004_mks5's #35 matches (next #36 at 2137), desperado 35/35, mk_t4 74/74, but lives/desperado_003
  breaks (weapon 1 throw #31 a frame late, 2929 vs 2928). Only childless ones: back to the old #35 diff, 003 still
  broken. So 003's frame-2928 case keeps a destroyed bloon out while mks5's keeps one in: compare the two (what
  destroyed it, the shot of which weapon, a pop vs a leak / a child of a popped bloon) before a rule.
- OPEN lives/helipilot_040_mk (2 bloon frames from 3208): projectile 6815 (made in frame 3204, z 256.8, from the
  still Heli 420 at (71.43, 1.48), cursor active there all run) starts ~0.25 deg off the game's. The Heli's rotation
  drifts ~0.0006 a frame (-85.4016 at 3203), then jumps to -85.832 at 3204, the frame it throws (likely a new target
  via RotateToTargetAirUnit). So the eject offset is turned by the rotation before vs after that jump in one of the
  two; thousands of earlier throws match, so it's specific to a turning throw. Check the clone's heli rot at 3203-3204
  and which one Weapon.Emit uses.
  (later) Not the rotation timing: a different TARGET. At 3204 the game's Heli takes Blue 6234 (dist 647.13, carried by
  Downdraft, at (29.16, 4.56), 41.7 from the Heli); the clone takes Black 4776 (dist 664.5, also carried, aim at its
  pre-move (27.29, 4.89), 44.3 away; range 42, so in only by range + radius, P-OFFTRACKRANGE). The off-track pick is the
  first valid one in the grid walk from the shooter, where 6234 (nearer) should come before 4776, so check whether the
  clone's 6234 is off_track / passes the filters at that frame (DBGHR HRF prints only 4776). TRIED: off-track range
  without the radius for wind bloons: no change here.
  FOUND (DBGOFF, Mac copy): both are in the same grid cell from the Heli's query (grid_query_key rank 52; cell_pos
  28.22 / 30.61, the frame-before spots), and the tie goes by place in the cell's list: the clone has 4776 at 0,
  6234 at 1; the game takes 6234, so its bucket list has 6234 first. Both carried by Downdraft (wind), moving -x
  0.73 a frame, 6234 entering that cell more recently. So it is the bucket's insertion / removal order for carried
  bloons (CollisionGrid add / remove as a bloon changes cell). Next: the game's bucket list update rule (append vs
  insert, swap-remove on leaving), e.g. from a BF-style probe of the bucket lists, or the CollisionGrid decomp.
  (later) The clone refills the grid every frame (CollisionGrid.Fill) in the bloon factory's list order (`obj`), so a
  cell's order IS the factory order: the game has 6234's object before 4776's (a pooled slot reused), the clone not.
  That's the Factory<Bloon> pool family (RRBTD6_BFLOG vs BF lines); this recording has no BF lines, so a re-record
  with BF on (or a factory probe) would show where the objects' slots part.
  (probe) pending/probe_bf/helipilot_040_mk_bf (same cursor (71.43, 1.48), BF lines, same rt-3204 DIFF): the game's
  Factory<Bloon> list at 3203 has 4776 at index 2 and 6234 at 18, the clone's (RRBTD6_BFLOG) 79 at 2 and 354 at 18:
  the SAME order, so not the pool. Then the cell: the clone files 4776 by cell_pos 28.22 (its 3202 spot) in 6234's
  cell; a filing by the 3203 spot (27.29) would put 4776 in the next cell out and 6234 first (the game's pick).
  TRIED: wind-carried bloons filed by their current spot (b.pos): much worse (heli 27 -> 23, druid 34 -> 32). So the
  cell boundary near x 28 and these two bloons' filing spots are the open question (grid_cell's offset? the wind
  move's phase for these two?).
- FIXED (0.720, HYPOTHESIS P-MAPNOW: CreateProjectileOnContact.CollideMap's projectile is made in the pass, in the
  shot's turn, not queued to after the pass; full Mac set +3: wizard_040, wizardmonkey_040_mk, wizardmonkey_050_mk, no
  losses; RRBTD6_NO_MAPNOW). The two Explosions were from different Fireballs (1874 meets the map, 1886 the Black).
  Was: OPEN mk_t5/wizardmonkey_050_mk (state only, pierce 14 vs 15 at rt 239): Fireball's on-contact Explosion 1968 (radius
  14, pierce 15, made in frame 238 at (-152.52, -34.91)) hits Pink 1960 in frame 239 in the game (HB 1960 destroyed;
  1960 a copy made in frame 238 from Black 1945, at (-167.67, -22.9), 19.33 from the blast). The clone's twin misses
  it. Either Pink's collision reach is bigger than the clone's (needs >= 5.33 with radius 14), or the game measures
  the copy where its parent was (1945 at (-159.07, -22.9), 13.7 away), as it is filed until the next Fill.
  (later) Pink radius is 8 (14 + 8 = 22 > 19.33), so by distance the clone would hit: it's filtered before that.
  TRIED: meeting a bloon made last frame at its cell_pos: no change. 1945 was popped by Mortar's DoT (M add Dot:Mortar),
  i.e. in its own Process after the move; the copy is probably `unplaced` (out of the grid till it moves:
  desperado_040's rule for a line-shot pop) in the clone, while the game's grid at 239 has it. Check unplaced /
  grid build for children of a DoT pop (popped after the moves).
  CORRECTION (DBGDMG): the clone DOES meet the Pink at 239, with ANOTHER Explosion (clone uid 87, at the Black's spot
  (-159.07, -22.9)), which destroys it first. The game made two Explosions together (PO 1968 emission index 0, at
  Fireball 1874's spot (-152.52, -34.91), z 7; PO 1976 index 1, at the Black, z 20); 1968 goes first and takes the
  Pink (1976 keeps 15). The clone's pair is made / processed the other way round. Find which shot makes 1976 (index 1
  of the same emission, at the bloon, z 20: the Fireball's contact emission with two, or a second on-contact) and
  emit the pair in index order.
  (DBGX trace, Mac copy) In the clone the Fireball (uid 79) in frame 238 both hits the Black (its on-contact
  Explosion, uid 87, at the bloon, made in the collision pass) and goes through the CollideMap path (line ~7408:
  `$contacts`, an Explosion at its prev spot, emitted after the pass: uid 88). So 87 is made and processed before 88;
  the game has the shot-spot one first (1968, index 0) and the bloon one second (1976, index 1). In frame 239, 87
  destroys Pink 430 and 88's candidate list is empty. Fix direction: the map-contact emission for a shot that also
  hit a bloon that frame comes first (or both from one emission, shot spot index 0).
  CollisionChecker.Process (@0x180f31590): per shot CollideBloons, then (if not destroyed, +0x21) CollideCollideables,
  then the MapBlockerGrid query -> CollideMap -> RootObject.Destroy. So the game's Fireball was still alive after its
  Black hit, and the bloon-spot Explosion (index 1) is made AFTER CollideMap's (index 0): i.e. at the shot's
  Destroy / expire, not in the bloon pass. Next: which behaviour makes the bloon-spot Explosion (the clone's P-CONTACT
  `after_damage` contact, line ~7219) and move it to the shot's destroy when it also meets the map that frame.
  PINNED (DBGX XE, Mac copy): the clone's bloon-spot Explosion (uid 87) comes from `spawn_exhausted` (the Fireball's
  exhaust list), the map one (uid 88) from `$contacts`; after the pass `spawn_exhausted` runs before the contacts loop
  (step_native ~33681 vs ~33699), so the exhaust one is first. The game has the map one first (index 0). Tried and
  dropped: reordering the shot's bloon-hit contacts within `$contacts` and an after-damage-kids rule (neither path
  makes it). Fix to try next: for a shot that both exhausted and met the map this pass, emit its map contact before
  its exhaust spawn (or the contacts loop before spawn_exhausted, with a full regression: it reorders every pair).
  TRIED: the whole contacts loop before spawn_exhausted (CONTACTFIRST): no change, so uid 87 isn't made in either
  post-pass batch either. Note the two Explosions come from DIFFERENT Fireballs (clone uid 79 meets the map, uid 80 hits
  the Black; game 1874 / 1886). PARKED: next, log every Explosion creation in frame 238 with a backtrace
  (RRBTD6_RNG_BT-style) to find the clone path that makes 87, then order the two by their shots' process order.
- FIXED 0.721 (P-EXPIREORDER, RRBTD6_NO_EXPIREORDER: lifespan-expiry exhaust spawns from the collision pass wait in expire_queue and are made in towers_phase before the first tower whose oldest attack is newer than the projectile; the rest after the towers as before; no other change) mk_t5/engineermonkey_500_mk (state only, pierce 5 vs 4 at rt 3510): Sentry Champion. A sentry's on-destroy
  BeforeExplosion expires into ExplosionOnDestroy 8428 (pierce 50, at (-95.72, -3.84)) in frame 3507, made BEFORE shot
  8435 (same frame, PO order 8428 < 8435); in frame 3510 8428 kills Yellow 8349 first and 8435 meets Yellow 8443 only
  in 3511. The clone makes its blast (uid 608) AFTER the shot (uid 607), so 607 takes 8349 (clone 2113) at 3510. Cause:
  the game runs towers and projectiles interleaved in creation order (the older fuse expires before the newer shooter
  fires); the clone runs the towers phase, then projectile expiry. Also the game's blast first touches 8349 for no
  damage (3508 block) and kills it the next frame. Fix needs the fuse's expire placed in creation order relative to the
  tower that fires (as drones / process_bloons_before do).
- FIXED 0.724 (P-EFFECTPOOL, RRBTD6_NO_EFFECTPOOL: the CreateEffectProjectileAfterTime move whose Target object has no holder yet is redone after the collision pass, where White 3358 holds 3302's pooled object; no other change) mk_t5/monkeysub_050_mk (1 position frame, nothing else): stationary Projectile 3328 (pierce 1, z 11.2 / 20)
  takes Target 3358 at rt 2205 and sits on it for that frame ((-81.36, -67.37)), then back at (-26.91, -63.89) at 2206.
  The clone moves it to (-26.93, -49.31) that frame: a different Target (or offset). Low value; find which behaviour
  moves a projectile onto its new Target for one frame (Instant-style) and which bloon the clone picks.
- FIXED 0.721, GENERALISED 0.725 (P-SALVAGE, RRBTD6_NO_SALVAGE replaces P-POWERCRATE: CashModel.salvage (0 / 0.5 / 0.85 / 1) x the cash of an uncollected pickup is paid as it expires (VERIFIED-DECOMP Cash.Exhausted @0x180c98ee0: not cashedIn and salvage > 0 -> RollAmount x salvage, split by emittedByCashEarnedMultiplier, AddCash / AddSharedCash); the Cash Drop crate has salvage 1, Banana Farm bananas 0.85 (mk_up/bananafarm_022_mk rt 1802: a 26 banana pays 22.1, f32); Mac set +4: bananafarm_022_mk, bananafarm_202_mk, power_cashdrop, sniper_paragon_mk, no losses) powers/power_cashdrop (state only, cash +2500 at rt 1020): the Cash Drop crate (power projectile "Collectable",
  CashDrop, lifespan 15 s, PickupModel) dropped at frame 120 expires uncollected at age 900 (X expire 429 900) and the
  game pays its 2500 then; the clone removes an uncollected pickup without paying (game.rs ~5711, right for bananas:
  farm sets match under the strict compare). Cursor active far away (65.1, 104.6), not a round end. Not
  AddCashOnProjectileExpireModel (that one is cashToAdd 150), not CashModel.isPowerCash (the four are 80s). Find what
  pays a Collectable on expire (Projectile.Expire -> Cash / Pickup path for power projectiles) before adding a rule.
  (later) The crate model is ProjectileModel_Collectable 229662 (via CashDropModel 354125); the decoded behaviour list
  isn't directly readable. Sniper Supply Drop Collectables match under the strict cash compare, so plain pickups
  don't pay on expiry: the likely rule is a Power's crate paying its cash on expire (HYPOTHESIS, one recording).
  Needs an exporter flag on power_projectiles' cash (e.g. cash.power = true) and the clone's pickup-expiry branch
  (game.rs ~5711) to collect_projectile_cash for it. Do it when data.rs / the exporter / game.rs are free.
- map_infernal_super_500_r40 (t5_maps, 18 position frames, no bloon difference): at 975 one projectile's direction
  is ~2.4 degrees off (game 2907 along (-0.979, 0.205) from (-77.71, -99.79) at Black 2750; the clone aims its weapons
  at (-134.28, -88.19), which gives nearly the game's direction for weapon 0, so a weapon's angle offset differs).

## Log (newest first; one entry per checkpoint)

- 2026-11-30 (0.715, P-KCPIERCE timing): a flying Kinetic Charge's collisions are found where its own Process left it
  and the bloons this frame, taken at the next frame's start (rosalia_l10_r40 rt 479: the start-of-step check from
  the rt-477 spot met the MOAB 20.85 away through its circles at 478; the game's hit is at 479). Deploying or attached
  it keeps the start-of-step check (rosalia_l11-l15, map_resort_rosalia need it). Full Mac set: rosalia_l10_r40 and
  rosalia_l10_mk MATCH, no losses.

- 2026-11-30 (0.713, HYPOTHESIS P-KCPIERCE): Rosalia's Kinetic Charge meets the CollisionChecker before its Process,
  from where the last frame left it, at every stage (deploying, no Target, attached): CollideBloon takes 1 pierce per
  bloon not yet in its collidedWith, no damage. AttachToBloon's own CollideBloon (the frame after the clone sees the
  touch) takes 1 more only when that bloon was already collided with (rosalia_l11_r60 rt 461: the Bfb it deployed
  over). hero_levels 254 -> 263, rosalia 1 -> 2, hero_maps 27 -> 30, hero_maps2 46 -> 49 (strict compare), no losses
  in the full Mac set. RRBTD6_NO_KCPIERCE.

- 2026-11-25: HeliMovement.GetRepulsionVector sums the helis in heliPositionsInRepulseRange's order (as they entered;
  recording etienne_l10_r40 rt 973, a 1-ulp velocity in tower order, all 120 orders tried in float32: only the entry
  orders give the game's). UCAV.Deactivate's UAV doesn't move in the frame it is made (rt 1480). etienne l10 first
  diff 1299 -> 1643.
- 2026-11-25: A drone's PursuitSettingCustom.GetTargets brackets by the lagging segment lists (seg_dist), as the
  collision pass: etienne_l20_r80 rt 1308, the Last pets keep the Bfb just past the segment boundary.
- 2026-11-25: Etienne's pets' target types: DroneSupport.UpdateDroneTargetTypes (VERIFIED-DECOMP @0x180d20770) by
  Etienne's type and pet index (First: all First; DivideAndConquer: even Strong, odd First; ZoneDefense: i % 4 First,
  Strong, Last, Close); HYPOTHESIS P-ETIENNEMODE: Etienne is on the last type his level unlocks (7 DivideAndConquer, 11
  ZoneDefense; Tower.UpdateTargetType keeps the current one, so where the switch happens is not found). A drone's Close
  through PursuitSettingCustom.GetTargets: segments nearest Etienne first (useParentForClose). etienne l10 1826 -> 1
  bloon frames, l20 first diff 1289 -> 1308.
- 2026-11-24: Etienne: DroneIdle.IdleMove's clash check runs over the parent's GetBehavior<DroneSupport>() drones (the
  pets; the swarm's DroneSupport comes later), the drone itself included: recording etienne_l03_r20 rt 1147, swarm drone
  648's third try taken though its second was 4.86 from swarm drone 676. etienne l03 15 -> 0 bloon frames.
- 2026-11-24: Etienne: DroneIdle.Initialise (VERIFIED-DISASM @0x180d1df28, dropped by the decomp as unreachable)
  draws currentIdleRepositionFrames = syncedRandom.Next(idleMin, idleMax) for every drone made (the recording's R r 120
  300 lines; a drone kept through its parent's level-up draws nothing, the replay's placement rewind keeps the draw):
  the rt 769 puzzle (drones inside Etienne's range waiting) solved. EmissionRotationOffBloonDirection useAirUnitPosition
  (OnGetDirection VERIFIED-DECOMP @0x180c3b750: the UCAV missile fan round Rotation(bloon - AirUnit)). UCAV.Activate takes
  the parent's first UAV tower whatever it is (level 20's permanent UCAV). etienne l03 45 -> 15 bloon frames, l10 first
  diff 402 -> 899 (weapons exact), l20 400 -> 1289.
- 2026-11-24: Etienne's UCAV ability: UCAV.Activate / Deactivate (VERIFIED-DECOMP) make the UCAV in the UAV's place
  (PathMovement.Copy: path state, the UAV destroyed) and the UAV back at the end; the copy finds its own path supplier at
  its first Process (off its path, catch-up 1.8 a frame: recording etienne_l10_r40 rt 401). etienne l10 first diff
  rt 400 -> 402. Regression full; hero_new 9/18.
- 2026-11-24: Etienne: a drone's HeliMovement.lastGroupOffset only from GetPursuitDestination with a target (0 after
  EndCustomMovement); drones keep their repulsion lists while still (P-DRONEREPULSE); supplier targets aimed at the
  bloon's centre (MOAB circles only for GetTarget); PathMovement with no takeOffModel flies its pattern at once (the
  UAV); P-DRONESYNC (DroneSupport.SyncMutators strips a drone's mutator the parent lacks: Etienne's own range buff
  stays only while the drone model hasn't changed since it came). etienne l10 first diff rt 1 -> 400, l20 rt 3 -> 62.
  Regression full; hero_new 9/18.
- 2026-11-24: Etienne drones in process order: a drone's turn moves the bloons older than it first (process_bloons_before)
  and its HeliMovement runs in its turn; GetPath runs during custom moves too (lastPositionInsideParent keeps going);
  HYPOTHESIS P-STRONGFILTER (Path.FindBestBloon skips what FilterParentTowerRange refuses), a drone's Last by
  segments then list order; DroneIdle's HasValidTarget = the kept target alive, the 8-byte resets clear
  framesSinceIdleReposition too. etienne l03 2929 -> 49 bloon frames, weapons exact. Regression full; hero_new 9/18.
- 2026-11-24: Etienne's drones ported (P-DRONE stand-in gone): DroneSupport.SpawnDrones (spawn markers off the
  parent, end markers off the drone's Tower spot, GetPointWithinMap border -radius, inactive / ignoreTargeting
  frames), DroneIdle.Process / IdleMove (all 3 tries, VERIFIED-DISASM), HeliMovement custom movement (dontStrafe,
  onlyMoveDuringRound, pause), PursuitSettingCustom (pursuitDistance 45 now decoded: name_records takes inherited
  field offsets; FinalTweak in the parent's range; target types per drone: DroneSwarm 0/1 Strong, 2 First, 3 Last),
  FilterParentTowerRange (the parent's first attack's visible targets; supplier targets ignore the drone's own range),
  swarm drones made in Etienne's next turn, drones one pursuit group. etienne l03 3592 -> 2929, l10 2871 -> 2132.
  Regression full; hero_new 9/18.
- 2026-11-24: Psi 3/3. TargetEliteTargettingModel.percentageThroughMap exported per attack (Psi's Attack2 0.5, not
  0.75: psi_l10_r40 rt 2405); Elite gets GetGlobalBest's First leader at the head of its list (equal keys: the leading
  Yellow, rt 2579); PsiPsionicScreamModel ported (PsiPsionicScream.Collide, VERIFIED-DECOMP @0x180cd3b60: a synced
  draw per bloon, WindModel mutator above psiEffectChance unless carried, else the psiEffectModel hold; psi_l20_r80
  rt 401); the hold's end damage overrides the distribute blocker (Bloon.Damage 1, 1, 1: a held ZOMG gone, rt 1300).
  Regression full; hero_new 9/18.
- 2026-11-24: Psi: PsiLimitProjectile's clock is the elapsed frame count, not roundTime (psi_l03_r20 MATCH:
  round 20 holds roundTime a frame at 636); the guessed Psi dot + PsiHold slow effects dropped (PsiEffect.Collide
  removes every mutator, adds only the PsiBloonMutator, held from the frame it's hit); projectile-level
  FilterWithTagsModel exported (VERIFIED-DECOMP FilterWithTags.FilterBloon; Psi 10's splash can't hit MOABs, grid
  margin 0: psi_l10_r40 rt 1958); contact sub-projectiles keep their shot's weapon slot (the splash's hits set
  canFireAt: rt 2057). psi_l10 1616 -> 1195. Regression full; hero_new 7/18.
- 2026-11-24: DanDMonke 3/3 (dand_l10_r40 MATCH): a bloon spawned in the same frame by a spawner
  (pre_leak_abilities emits frame spawns in phase 2 when another bloon leaks that frame) is not moved
  again by the catch-up "made while they moved" pass (rt 2967, Black 730 leaking). Regression full;
  hero_new 6/18.
- 2026-11-24: DanD alternates' EmissionOverTime (StoredAim): Emit stores the throw (direction, Target,
  aim), its Process makes one every timeBetween along it; the first volley starts in the next frame,
  a later one at once (the object and delayCompleted stay; dand_l10 rt 133 / 223). Only DanD's
  alternates have an emission over_time without a burst. dand_l10 position frames 536 -> 517, first
  difference now rt 2967 (a spawn). Regression full.

- 2026-11-24: DanDMonke l03 / l20 MATCH (dand_l10 1620 -> 513 frames). CreateProjectileOnExhaustFraction
  emits with its shot's Target (VERIFIED-DECOMP CheckFraction @0x180ca3500, vfunc 0x7d8): a lightning
  bolt so made starts on it and hits in its first Process (dand_l20 rt 650); the Target's circle
  offset comes along (aim_off when the tower's pick is the Target, dand_l20 rt 1479). The net trap's
  DestroyWhenCollidingWith subProjectile fires only once its contacts are used, not on expiry
  (`spent_only`; dand_l20 rt 2700; CreateProjectileOnExhaustFraction.Exhausted's own rule (re-decompiled
  @0x180ca3d60) would emit with fraction 1). Regression full; hero_new 5/18.

- 2026-11-24: Windows compatibility pass + versioned releases (VERSION 0.651; release.yml publishes
  only on a new VERSION and then deletes older releases; it had failed since build 353 on a stale
  test_extraction_plan assertion, fixed). Game: windowed subsystem (no console behind it), NVIDIA /
  AMD discrete-GPU exports (build.rs /EXPORT), a crash dialog (graphics-driver failures get their own
  message, platform::crash_text), `_set_FMA3_enable(0)` at start (the regression matches with it:
  one C-runtime math path on every CPU), settings written through a temp file, precision defaults
  in 6 fragment shaders, version in the window title and crash log. Vendored: no GL 2.1 fallback
  (RRBTD6_ALLOW_GL21), wglGetProcAddress's 1/2/3/-1 treated as missing, instancing only with
  glVertexAttribDivisor (RRBTD6_NO_INSTANCING), WASAPI that runs silently without a device and
  reopens on device loss or a default-output change (RRBTD6_NO_AUDIO_DEVICE). RRBTD6_COMPAT_TEST=1
  turns every fallback on (checked: same sim trace, 329 fps round 200 vs 419; 42 fps with 500 BADs).
  Extraction: every Python runs with -X utf8 (-I ignored PYTHONIOENCODING; non-English code pages
  broke it). Launcher: BTD6 found through Steam's registry / libraryfolders.vdf / Epic manifests,
  system proxy, free-space check, release SHA-256s, a standalone install offer
  (%LOCALAPPDATA%\RustTD6, desktop shortcut) when started outside an install, and a prepared Python
  runtime release (python-runtime-<hash>) before python.org / PyPI. Installer mod: recommended
  folder, folder checks (Program Files, path length, writable, 15 GB free, OneDrive warning), the
  launcher's last lines in its failure dialog (C# unbuilt locally: no .NET SDK; CI builds it).
  Not done: code signing (needs a certificate), co-op resync after a divergence (it still stops).

- 2026-11-24: Perf batch A. (1) map_logic LogicState's def / pool / paths / dormant are Shared (the
  frame copy cloned every MapPath each frame; Game::view at round 200 now ~0.02 ms; no
  copy-on-write copies in the benchmark). (2) Cargo profile `dist` (fat LTO, 1 codegen unit):
  ~4% faster bad_bench (4335 vs 4505 ms), 8 min to build, so opt-in: `sh tools/build_exe.sh
  --dist` for a build to hand out. (3) Minimized or unfocused (vendor/miniquad window::is_minimized /
  is_unfocused, from WM_SIZE / WM_ACTIVATE) the frame pacer caps at BACKGROUND_FPS 30, outside
  autotests and co-op; the sim still runs in real time. RRBTD6_FPS_LOG=1 logs fps and the window
  state each second (checked: ~145 fps focused at a 144 cap, 29 behind another window and
  minimized). Not done: a refresh-rate cap as a vsync backstop (on two monitors it could cap below
  the faster one; the FPS Limit setting covers vsync off). Frame bench round 200 unchanged within
  noise (A/B order matters: the second run of a pair reads ~4% slower).

- 2026-11-23: Frame perf (pixels identical): vendor/macroquad QuadGl::pipeline no longer forces a
  batch break on every material switch. geometry / geometry_instanced already start a new call
  when the pipeline differs and set_uniform still breaks, so the break only split every
  `gl_use_material; draw; gl_use_default_material` (each projectile sprite, layer, map piece) into a
  call of its own. Round 200 (4 paragons): 427 -> 277 draw calls a frame (projectiles 164 -> 57, map
  55 -> 19), 313 -> 406 fps; sandbox flood 683 -> 773; 500 BADs 135 -> 146. The GPU wasn't the
  limit: a quarter of the pixels (--window 800x450) gave +4%. RRBTD6_PIPELINE_BATCH_CHECK draws
  72 overlapping sprites (sprite / additive / default materials, two textures) with and without
  the break: 72 -> 42 calls, 0 of 26018 lit pixels differ. RRBTD6_PIPELINE_BREAK=1 brings the
  break back (macroquad::set_pipeline_break). What's left is real state changes (particle systems'
  textures / blends, projectile types interleaved): merging those needs reordering. Pre-existing:
  RRBTD6_RENDER_CHECK fails at anim.rs:1186 ("GPU pixels changed at tier 000, case 2"), before this
  change too.

- 2026-11-23: Frame perf (sim bit-exact, regression full; frame-bench population traces identical
  inline / threaded): the owed steps run on a sim thread while the world is drawn. Where they ran
  inline, main.rs now takes `Game::view()` (a clone; the display queues the drawing drains move to
  it), hands the real game to `sim_thread::SimWorker` (ownership moves: no unsafe, nothing can touch
  it meanwhile) and draws the world from the copy; `join_sim!` takes it back before the HUD (whose
  actions change the game), at the loop's top and so on, so the real game still sees input, steps,
  HUD actions, input ... in that order. Co-op and mods with scripts step inline; RRBTD6_SYNC_SIM=1
  steps inline everywhere. The per-step-static tables are `Shared<T>` (Arc, copy-on-write through
  DerefMut; SHARED_COPIES / RRBTD6_SHARED_LOG report a write while a copy shares one: none in
  bad_bench), so the copy is ~0.9 ms at 8.1k bloons (RRBTD6_BENCH_VIEW in bad_bench). Game and its
  parts derive Clone (mod_runtime::Runtime clones its widgets only; discount_keys is a CloneMutex).
  Frame bench (BTD6.exe, inline -> threaded): round 200 + 500 BADs 117.8 -> 143.3 fps (1% low 24.1
  -> 29.6, p95 23.6 -> 18.4 ms); plain round 200 310 -> 337 fps (1% low 112 -> 137); sandbox flood
  647 -> 655. Pre-existing test failures (also before 3f504752): coop_game
  targeted_mega_mine_matches_single_player, beast_tests hero_barrage_and_biohack.

- 2026-11-23: Sim perf (bit-exact, regression full; hero_new / hero_open lines unchanged): layers a hit
  pops straight through are no longer stored. 90% of the children a damage cascade makes died in the
  same hit (bad_bench: 6.0 M of 6.7 M), each a full spawn_at / remove_bloon. `spawn_children` (the
  child loop, moved out of damage_inner with its parent as a `PopParent`) now pops such a child
  without making it when the damage left reaches its health, distribution is on, and its inherited
  mutators are passive kinds (no wind / Windlash / Dart Time). It keeps every side effect of
  making and destroying it: next_id / next_layer / create_seq / effect_seq, the factory object
  (fact_create, `fact_kill_raw` incl. P-POOLBACK and died_after_fill), model rotation, ghost places,
  copies_now, copy_root_tick, cash / layers / pops / sounds, out_children, and the first child's
  slot (`PopParent.i`). Path list, bidx and both grids come out as before on their own.
  bad_bench 5.76 -> 4.36 s (damage 2.95 -> 1.51 s, worst step ~45 -> ~30 ms); sim_bench step
  0.71 -> 0.63 ms. RRBTD6_NO_VIRTUAL_POP=1 makes every child as before; RRBTD6_BENCH_DIGEST=1
  prints bad_bench's per-step state hash (`sim_digest`): identical on / off for Bad:500,
  Zomg:300, RainbowRegrow:3000, CeramicFortified:2000.

- 2026-11-22: Sim perf (bit-exact, regression full): shared Arc tier models, cached env switches, then
  an authoritative bloon id -> index map (`bidx`, updated at spawn_at / every swap_remove / swap /
  clear / the hex retain / the first child taking its parent's id) and a tier-triple model lookup.
  Late-game sim_bench step ~1.67 -> ~0.80 ms. The profile is now flat (towers_phase, damage,
  line_clear, speed_mult a few % each). Frames (round 200, 4 paragons): ~250 fps, median 3.8 ms,
  mostly the GL driver (SwapBuffers / batch flushes); CPU vertex transforms in Model::draw_at ~6%.
  Flood (1600 Ceramics): 620 fps.

- 2026-11-19: Trade Empire from the decomp (every taken ship's round cash + the whole bonus, OrderByDescending
  tier Take(cap x empires), damage buffs only on taken ships, per-mutatorId groups, CHIMPS keeps the Favored
  Trades part, buff icon with stacks). Regression full.

- 2026-11-19: GiveCashOnPop from the decomp (Lead / Rubber to Gold as bloon behaviours paying in
  PreDegrade: nonRegrowLayers x income x cashMultiplier + flat, at once, tower-tracked). Regression full.

- 2026-11-19: Sale value from the disasm (Math.Ceiling of the f32 value, Banana Farm sellbackModifierAdd,
  Favored Trades counts its own ship, cashback groups / baseIds / Clicks / paragon rules); bank deposits
  traced to Monkey Knowledge. Also committed the visuals session's Sniper bounce tracer (display only).
  Regression full.

- 2026-11-18: Monkey Bank from the decomp (f32 balance, interest on calculateInterestFrom, autoCollect
  only when full, unfloored Collect, sold banks collect); bananas' RollAmount fixed case exact. Regression
  full; farm_bank_std recorded later that day (pending/farm_std): MATCH, cash-exact.

- 2026-11-18: staged pop cash (DistributeCash.PostDegrade once per hit into Tower.appliedCash, paid by
  UpdateStagedCash at the frame's end; destroyed towers' lost) and the hit's cascade paying against the hit
  bloon's lowestLayerNumber: cash diffs 20 -> 9 (every f32-drift one gone, spike_paragon, quincy_l17,
  haunted_beast_402, desperado_300); Lead to Gold pays 0 in CHIMPS (alch_003) -> 8; the cash log prints full precision.

- 2026-11-18: lowestLayerNumber (regrown layers pay nothing), MorphBloon pays nothing: cash diffs 67 -> 20.

- 2026-11-18: EatBloon cash (trap pays eaten bloons' worth at once; full trap (mult - 1) x layers).

- 2026-11-18: A held bloon's unmade children pay their whole worth (Beast Handler cash diffs gone but 2).

- 2026-11-18: CHIMPS income strips at the pay sites (bananas, bank, Merchantman, Trade Empire, Jungle's Bounty,
  Desperado mark, MOAB Takedown, IMF Loan, Monkeyopolis crates, Eat): cash diffs 109 -> 67. Regression full.

- 2026-11-18: Cash parity started: pop cash x GetIncomeMultiplierForRound(spawnRound); harness starts at the
  recording's cash, places free; tools/rec/cash_sweep.sh + cashcmp.py; 109 recordings' cash still differ (listed in
  Now). Regression: every set full.

- 2026-11-18: Village money effects cash-exact (village_std 4/4): upgrade cost int rounding, Monkeyopolis
  cost unscaled, Monkey Town x1.5 outside CHIMPS (ChimpsModModel), CHIMPS round bonus kept.

- 2026-11-02: Sniper notes: H-line timing, the Instant-shot removal pattern in sniper_040 / 205_x.

- 2026-11-02: Toggled-off abilities, exact RandomPositionBasic, Instant follows newer bloons' previous spot.
  sniper_040 121 -> 1902. Regression unchanged.

- 2026-11-02: Pre-leak abilities (Bomb Blitz), abilities start at 33% cooldown, per-round limits, harness keeps
  cooldown on the scenario ability. Bomb 30 -> 33/34; rest unchanged.

- 2026-11-02: AbilityDamageAll (Bomb Storm), dontUseCollisionChecker skips map blockers too. Bomb 28 -> 30/34;
  rest of the regression unchanged.

- 2026-11-02: dontUseCollisionChecker projectiles skip collisions; RandomRangeTravelStrait lifespans drawn from
  syncedRandom. bomb_005 first difference 78 -> 88. Full regression unchanged.

- 2026-11-02: Now reordered: Wizard is done (its notes moved to Wizard notes), Bomb is next.

- 2026-11-02: Banana Farmer Power placeable (CollectCashZone already simulated); 16 Power tower models exported.
  Regression: dart 70/70, boomerang 99/99.

- 2026-11-02: Tower Powers: data for all 17, Cave Monkey placeable (the only one with every behaviour
  simulated). Full regression unchanged: dart 70, boomerang 99, wizard 34, sub 16, tack 17, bomb 28,
  sniper 19, ninja 34, engineer 7, desperado 6.

- 2026-11-02: tools/il2cpp/type_usage.py names the class behind a TypeInfo slot.

- 2026-11-02: Dart Time Power (bloon speed x 0.3, tower rate x 1 / 0.7 for 10 s). Regression: dart 70/70,
  boomerang 99/99.

- 2026-11-02: Track Powers (Road Spikes, Glue Trap, MOAB Mine, Camo Trap) and their displays. Regression:
  dart 70/70, boomerang 99/99.

- 2026-11-02: Cash Drop Power (its crate projectile and mesh). Regression: dart 70/70, boomerang 99/99.

- 2026-11-02: Thrive Power (pop cash x 1.25 this round and the next, ThriveGlow). Regression: dart 70/70,
  boomerang 99/99.

- 2026-11-02: Using Powers: Super Monkey Storm and Monkey Boost (pick in the menu, click the map). Tests pass;
  regression dart 70/70, boomerang 99/99.

- 2026-11-02: game/powers.json keyed by the Powers' ids (Pro: powerId), so the menu finds Pro rules.

- 2026-11-02: In-game Powers menu (open / close, Power buttons, counts, states); sandbox SBPowersBtn opens it.
  Using a Power not built yet. Tests pass (powers_menu, sandbox, hud).

- 2026-11-02: Setup exports the in-game Powers menu's Animators (slide in / out).

- 2026-11-02: Glaive Lord orbit glaives drawn from the sim (eased, circular), RotateModel spin, Glow
  trail; sprite layer export in 3D. Regression: dart 70/70, boomerang 99/99.

- 2026-11-01: Wind chance / distance from the synced RNG. Regression unchanged.

- 2026-11-01: Sabotage (SlowMinusAbilityDuration) slows; ninja_040 first diff 121 -> 2504. Regression
  unchanged.

- 2026-11-01: TargetTrack shuffled segment list (Caltrops), TrackTarget look clock from creation.
  Wizard 21/34; ninja re-recorded with seeds (6/34); regression otherwise unchanged.

- 2026-11-01: Bouncing Bullet retarget moves an instant shot's Target. Regression unchanged.

- 2026-11-01: instant shots follow their target with the collision-circle offset. Regression unchanged
  (sniper 19, wizard 20, dart 70, boomerang 99).

- 2026-11-01: instant-pass pop children wait a frame for the grid (P-INSTANTCHILD). Sniper 19/34;
  regression otherwise unchanged.

- 2026-11-01: EmitOnDamage emits at once along the shot's EjectRotation, its fragments can't hit
  the bloon. Sniper 17/34; regression otherwise unchanged.

- 2026-11-01: Elite Defender leak danger (PercThroughMap, at shot time), missed-frame instant shot
  next pass; sniper_005 bloon-exact. Regression unchanged.

- 2026-11-01: TrackTarget steers at a newer bloon's previous-frame spot (process order). Wizard 20/34;
  regression otherwise unchanged (dart 70, boomerang 99, sub 14, tack 17, bomb 28, sniper 14, ninja 6,
  engineer 7, beast 9, ice 20, glue 33, desperado 6).

- 2026-11-01: rotateTower off keeps the tower's rotation for the eject (wizard_025 matches).
  Regression: dart 70, boomerang 99, wizard 19, tack 17, bomb 28, sniper 14, sub 14, ice 20, glue 33,
  ninja 6, engineer 7, beast 9, desperado 6.

- 2026-11-01: Phoenix MoveTowards squared length fused like the game's build (wizard_050 exact to rt 90).
  Regression unchanged (dart 70, boomerang 99, wizard 18, beast 9, engineer 7).

- 2026-11-01: ignorePierceExhaustion (spent shots stay), RefreshPierce after the collision pass.
  wizard_040 / 050 / 250 bloon-exact (only Phoenix 1-ulp positions differ). Regression unchanged.

- 2026-11-01: FilterInvisible shots without camo detection pass camo bloons; Phoenix LerpAngle in
  Unity's float steps. wizard_050 bloon-exact. Regression: dart 70, boomerang 99, wizard 18, tack 17,
  bomb 28, sniper 14, sub 14, ice 20, glue 33, ninja 6, engineer 7, beast 9, desperado 6.

- 2026-11-01: Phoenix shots start 250 up (P-PHOENIXZ): wizard_050 258 bloon frames (first rt 3341),
  wizard_052 11. Regression: dart 70, boomerang 99, wizard 18, beast 9, engineer 7.

- 2026-11-01: Phoenix path switch on DistanceSquared; Summon Phoenix mute + 1 frame (P-MUTEFRAME).
  wizard_050 bloon frames 663 -> 403, main weapons all match. Regression: dart 70, boomerang 99,
  wizard 18, mermonkey 0/34 (not compared before), beast 9, engineer 7.

- 2026-11-01: Phoenix pets start a frame later (P-PETFRAME); wizard_050 bloon frames 1707 -> 663.
  Regression unchanged (dart 70, boomerang 99, wizard 18, beast 9, engineer 7).

- 2026-11-01: Lord Phoenix flight (PathMovementFromScreenCenter), harness spawns tier pets, Phoenix
  shoots from its rotation. wizard_050 first difference rt 31 -> 37/123. Regression: dart 70/70,
  boomerang 99/99, wizard 18/34, beast 9/34, engineer 7/34.

- 2026-11-01: Wall of Fire start point (startWithClosestTrackPoint) from TargetSelectedPoint.Process;
  wizard_420_close / 520 bloon-exact. Regression: dart 70/70, boomerang 99/99, wizard 18/34, spike
  0/25 and engineer 7/34 unchanged vs before.

- 2026-11-01: wizard_030 matches: an immune hit that destroys the shot leaves no after-damage spawn.
  Regression: dart 70/70, boomerang 99/99, wizard 18/34, tack 17/25, bomb 28/34, sniper 19/34,
  druid 0/34, desperado 6/34.

- 2026-11-01: wizard_005 matches. Prince's own path range / offset; live rate-stack mutator x (1 - 0.1 k);
  damage stacks on every DamageModel of the tower; undead lose the zombie lifespan buff while a rate
  stack is on. Regression: dart 70/70, boomerang 99/99, wizard 17/34.

- 2026-11-01: wizard_004 matches. NecromancerZone.OnBloonDegrade / AssignRbeToTower (numOfDegrades,
  a synced draw per degrade, Next(7, 11) past round 80), Next(1, 1) still draws, undead pierce =
  base + share, undead y offset sign. Regression: dart 70/70, boomerang 99/99, wizard 16/34.

- 2026-11-01: wizard_020 matches. CollisionGrid bucket is where the bloon was filed
  (BloonGrid::visits); CreateProjectileOnContact after the DamageModel (collisionPass, then
  model order) runs after the damage, at the shot when the bloon was destroyed.
  Regression: dart 70/70, boomerang 99/99, wizard 15/34, tack 17/25, sniper 14/34.

- 2026-10-31 688a544: Prince of Darkness aims at its bloon (EmissionRotationOffBloonDirection),
  Necromancer graveyard gate / First-list order / synced RNG, Boomerang hand buttons.
  Regression: dart 70/70, boomerang 99/99, wizard 13/34, ace 0/25.
- 2026-10-31 bdb1023: Wall of Fire start cooldown, track point and seed; trophies; co-op
  profiles; UI work.

## Mortar 25/25 (2026-11-08)

- Seeded recordings are in research/dumps/recordings/pending/mortar. All 25 match.
- Done:
  - RotateToPointer rotateOnlyOnEmit: one SmoothDampAngle step per throw start.
  - Target spread: sin/cos x (d x radius).
  - applyOnlyIfDamaged refuses immune bloons.
  - P-INSTANTFRESH: an instant shot doesn't meet objects popped out earlier in the same collision pass.
  - DamageInRingRadius: 3D distance, bloon at its Position.z (`height`: 20 / MOAB 120; new
    unmoved objects 20, P-RINGZ), blast at 0.
  - (P-CELLCIRCLE retired 2026-11-16: CollisionState.MoveNext @0x1824b4110 tests the bucket's
    grid-local centre against the world-space query box; see grid_hit.)
  - DoT intervalFrames = (int)(interval x 60), truncated.
  - Projectile FilterWithTagModel (MoabBurn).
  - P-ABSMARKER: Mortar 0-4-x+ shells start at the weapon's ThrowMarkerOffset markers, cycled by
    the throw count (a missed-frame double takes the next without advancing), turned and raised
    from (0,0). Not traced in code: no behaviour overrides EmitPosition, so whatever supplies the
    eject point here skips the tower position.
- Open:
  - 050 rt 178: two blasts made the same frame (rate 4.05 frames) live 2 and 3 frames in the game
    (1549 and 1535), the other way round in the clone. Look at the creation phase of the second
    (double) shell's exhaust.
  - 052 rt 1198 and 250 rt 673: one bloon each. In 250, blast 5331 destroys a Black (H health 0) at
    rt 671 and again hits its new Green child 5346 at rt 673 (pierce 44 -> 43, health 0); the clone's
    child inherits the blast's hit (lineage) and is spared. The child sat behind the entrance (166.9)
    and is snapped to 173.6 that frame. When does a child not inherit collidedWith?
    Checked 2026-11-08: SpawnChildren.CreatedChildren (@0x181008930) copies the parent's list at
    +0x180 onto every child it makes (copies too), then Bloon.UpdateLayerId on the parent. Here the
    parent 5298 itself was destroyed (H health 0; Degrade's RootObject.Destroy path), leaving only
    the copy 5346. Next: read Projectile.CollideBloon to see which id the blast records (the parent's
    id before or after UpdateLayerId) and whether +0x180 holds the parent's own current id.
    (Now: 025 first differs at rt 853, 052 at rt 1198 and 250 at rt 673, all on a bloon at the
    173.6 entrance snap.)
  - DONE 2026-11-08 (025 matches, mortar 22/25):
    - An instant shot's candidates are always put in grid order, even with pierce for all of them:
      the order sets the order their children are listed in (rt 945).
    - A bloon in the grid ranks by the bucket it was filed in (cell_pos), then its slot in that
      bucket (path-list order at the fill), not its current position / creation order (rt 2329: a
      White listed before an older Black in their cell is hit first).
    - HYPOTHESIS P-DEADCOPIES: when a projectile's hit destroys the bloon's own object (no first
      child carrying it on), the copies that pop made don't carry the layers up to the hit one, so
      the same projectile can hit them again (250 rt 633 / 652 / 672 / 843 re-hits). Not for DoT
      damage (glue_205's Ceramics stay protected). Not traced in code: SpawnChildren
      .CreatedChildren copies the parent's lineage (+0x180) to every child and UpdateLayerId lists
      each new id. Treating spawned or copied bloons' first ids as unlisted broke every MOAB.
  - DONE 2026-11-08 (050 052 250 match, mortar 25/25): Projectile.Process runs in creation
    order (the process list), not the factory list's order after a flush. Exhaust / expire
    projectiles are made in the creation order of the shots they came from (Exhaust.src; 250 rt
    670: shell 5086 expires before 5098, listed after it, so its blast takes the Black first).

## Banana Farm 25/25 (2026-11-10, DONE; re-recorded with seeds, old ones in pending/farm_old)

- CHIMPS refuses a Banana Farm in InputManager.CreateTowerAt; SimRecorder now makes such a tower
  with TowerManager.CreateTower (Scenario.forcePlace, default on), as the clone's harness does.
- EmissionsPerRoundFilter: RoundStart @0x180c76150 (roundTime + 1, RoundData.roundDuration = the
  latest emission time, Spawner.AddEmissions @0x180f71bf0), Process @0x180c75cb0 every frame:
  banana i due at (int)(i x duration / (count - 1) + start), FilterEmission first so it goes the
  next frame. RandomPositionBasic draws its point the frame before the weapon is ready, once per
  banana. Weapons made after the round began get its entry.

## Mermonkey 34/34 (2026-11-10, DONE; re-recorded with seeds, old ones in pending/mermonkey_old)

- DONE: SupportStackingRange (MutatorTower.Mutate @0x180d91c50): per Mermonkey x-x-2+ (global, max 10)
  range, attack ranges and the first TravelStrait lifespan x 1.075 (set_Lifespan rounds half up).
- DONE: Trance. TranceBloon.Collide @0x180cf4b30 adds the mutator (999 layers) and SetOrbitTower;
  MermonkeyTrance.Process @0x180fbf560: 3 a frame to tower + Rotate((0, 30), angle), circle 3 deg a
  frame at z +45, back to its track spot, then cooldown; Bloon.Process comes first (the frame the walk
  ends it still holds). The ring sits on its tower (TranceBloon.Process). Tranced bloons are off
  track; in a tower's off-track search they count in their current cell (P-TRANCECELL), in the
  CollisionChecker a frame behind. PauseOtherAttacks @0x180c802d0. LinkProjectileRadiusToTowerRange
  matches weapons by projectile id (the trident gets the ring's radius).
- DONE: 3xx-5xx: FilterTargetAngle @0x180c402b0 (flat, <= fov/2), RotateToTargetAttackOffset
  (SetRotation @0x180ddb500 from the offset spot raised 10; lost target: RotateToStartingPoint; the
  tower rotation untouched), plain-emission Instant shots start at the eject point, ignoreTargetZ,
  a placed dontFollowTarget shot outlives its target.
- DONE (030 / 040 match): ScaleProjectileOverTime (Process @0x180cdaa20: radius = scale x model,
  scale = t/60 x sps + base, <= 0 expires; CreateBonusProjectile @0x180cd9bb0 once on expire / exhaust /
  map hit, map hit vsBlockerRadius x 3 back, the bonus's baseScale = min(parent scale a Process back,
  max); ArcEmission.useProjectileRotation). RotateToTarget every frame (P-ROTALWAYS, target a frame
  back). A freeze doesn't hold a bloon its damageModel is immune to (P-FREEZEIMMUNE). processOnActivate
  attacks act lifespan + 1 frames (P-ACTIVATEFRAME). AddHeatToBloon only acts on OverheatTrigger bloons.
- DONE (050/052/250): a DamageModifierForBloonState counts the shot's own pre-damage effects
  (Snowstorm slow 'Freeze:...' makes its hit +70); MapBorderRebound.clearCollidedWith; useProjectileRotation
  follows a turned Direction (dir_rot); a TravelStrait-expired bonus starts where its parent was.
- DONE (004/005/025/205): TranceTotem as a pet, made the frame after (spawner Process), on the
  Mermonkey's spot, with its range mutators (SyncMutators); TrackTarget keeps tranced targets;
  IsTargetLineClear from the bloon's height (a MOAB at 120 over a log).

## Druid 34/34 (2026-11-09, Druid DONE)

- SOLVED druid_420_strong rt 3457 (MATCHES): CollisionGrid MoveNext (current build @0x1824b4110,
  shared generic code; GetInRange @0x1824b34e0, Initialize @0x1824b3ed0) takes every bloon in the
  query's own bucket (i == 0) with no distance test; other buckets: inside the query box, else
  distance <= (withRadiusOverride if >= 0, else the bloon's radius) + the query's radius, then
  AdditionalCollisions. Thorn 5718 at (-100.69, 21.04 clone frame) shares cell (10, 14) with Red
  5620 filed at its frame-start spot -92.74 (9.8 apart now). The Red is the Yellow a lightning
  bolt degraded after its move at rt 3456: the same object, so the grid still has it where it was
  filed. Clone: Bloon.cell_next, set on the first child of a pop made after the parent moved
  (pos != prev), the parent's prev (or its own cell_next through a chain of degrades: Yellow ->
  Green -> Blue -> Red is three pops); the next frame's re-file takes it instead of prev.
  (Setting it for every pop broke 30 recordings in other towers: stale on fresh children / CC pops.)
- SOLVED druid_502_strong rt 2018 / 2112 (MATCHES): RandomEmission.Emit (@0x180c4a7a0) from a
  projectile (CreateProjectileOnInterval) bases its angle on Vector3Boxed.get_Rotation of that
  projectile's Direction (+0xc0: atan2(x, y) x Rad2Deg), not its velocity. The clone's
  Projectile.dir is that Direction in the GAME frame (y up; vel is clone frame); MapBorderRebound
  now updates it too (normalized reflection, as the D lines show: -0.9337585 -> 0.933759).

## Druid 23/34 (2026-11-08)

- SOLVED druid_052 rt 285 (druid_052 MATCHES): JungleVineLimitProjectile. FilterEmission
  (@0x180c7b880) lets the vine weapon shoot only while one of its `limit` slots (UpdateLimits:
  made at -999999999) is at or before Simulation.roundTime. JungleVineEffect.Collide
  (@0x180cc23b0), not on MOAB-class: duration = (sqrt(GetTotalLeakDamage) + 1, +5 with the Lead
  tag, +10 with Ceramic) x 0.125; AddLimiter (@0x180c7b790) on the emitting weapon fills the
  first free slot with roundTime + delayInFrames + ageingDestroyModel.timeFrames + (int)(duration
  x 60). timeFrames = (int)(time x 60) (AgeingDestroyModel.set_Time). The 0-5-x vine's
  destroyAfterPopTime is 0.3 (18 frames, not 84): the Ceramic grabbed at 143 holds the vine to
  143 + 18 + 158 = 319. Exported as projectile vine_frames and weapon vine_limit.
- DONE: Ball Lightning's CreateProjectileOnInterval (Process @0x180ca55e0): BloonManager.GetTarget
  filters with Projectile.FilterBloon (@0x180c8c980), which skips bloons whose lineage the ball has
  already hit (druid_500 rt 97-196: ball 491 among the carried MOAB and Ceramics it touches never
  fires; the clone bolted them at 96 and 138). With onlyIfHasTarget and none it returns before
  createNextProjAt moves, so it tries again each frame. druid_500 / 502 / 520 now go to rt 138,
  druid_400 to rt 967.
- DONE: MoveWithWind.Process (@0x180ffeeb0) steps in 3D: from Position (z included) to the path
  point at its distance, whose z Path.DistanceToPointInfoBloon (@0x180f6e030) makes 180 for
  isBoss, 120 for isMoab, else 20. Step = normalised 3D direction x BloonModel.speedFrames x
  speedMultiplier; the wind ends within 3 x speedFrames (3D). A carried bloon runs no Bloon.Move,
  so it keeps its z (Bloon.height no longer reset while carried): a MOAB's first Ceramic child
  keeps the MOAB object's 120 and goes 0.945 a frame across where the other Ceramics go 2.604
  (druid_500 Ceramic 443). druid_5xx bloons now match to rt 448-469.
- DONE: MoveWithWind is a mutator keyed "Wind" (WindModel.get_mutator @0x181203f00), so
  FilterMutatedTarget "Wind" (the Tornado's) passes over carried bloons (druid_500 rt 141: the
  game's Tornado keeps pierce 60 and turns for Ceramic 443). druid_5xx positions match to 440-448.
- DONE (druid_500 / 520: bloons and weapons match all 3600 frames; 87 projectile-position frames
  left from rt 1546):
  - A carried bloon's pop: BloonDegradeStepper settles what the damage leaves before children are
    made, so a new object the same hit destroys gets no MoveWithWind and no distance draw (rt 316:
    the Superstorm's 100 popping carried Blacks outright draws nothing). The draws now wait to the
    end of the top-level damage, for the children still there.
  - CreateProjectileOnInterval: OnEmit sets createNextProjAt = roundTime + intervalFrames as it is
    made, so the creation frame doesn't count (ball made at 448 bolts at 469; a Superstorm from 316
    spawns its ball at 496). Its target (onlyIfHasTarget) is BloonManager.GetTarget: TargetType
    Random goes through GetTargets unsorted (no PathManager global best), so it is the first bloon
    in segment order (GetPathSegmentsInRange: range + 40 unless it can't hit MOABs, paths in order,
    segments ascending; Path.bloonsList order; plain within range + 2, else MOAB circles), then the
    carried ones (no range) in BloonGrid order; no draw. With range > 0 the emit point moves by
    Vector3.RandomOffsetFromRadius (@0x180f47ff0): r = (float)NextDouble x range, angle Deg2Rad x
    -(NextDouble x 360), x + cos x r, y + sin x r (two draws per bolt). The bolt sits at that point
    on its first frame, then Instant puts it on its Target. Without a target the emission turns from
    the emitting projectile's heading (the Superstorm's 57.56 degrees + the RandomEmission's spread).
- DONE (druid_500 / druid_520 MATCH): Lightning.Process, TrackTarget and CreateProjectileOnInterval
  run in process-list (creation, uid) order when bolts are out: Game::lightning_phase(bound) runs
  the bolts made before each seeker / interval projectile first (a bolt that has hit or bounced
  isn't due again in the frame, so the later full pass is safe). druid_500 rt 1546: Tornado 2205
  loses Zebra 2148 to the earlier Lightning 2195 and flies straight; druid_400 rt 2073: Ball 778
  looks before Lightning 1242 pops the Black beside it and finds nothing.
- DONE (druid_400 to rt 2369): a freeze sets a non-MOAB model's speed to its own (0), and
  MoveWithWind steps by BloonModel.speedFrames, so a frozen carried bloon holds still (rt 2220). A
  carried copy made in a Process (a lightning pop, after the moves) steps on the next frame; only
  collision-pass copies wait a frame (rt 2250). Such a copy is `unplaced` (not in the grid until
  its next fill); a carried bloon clears that at its MoveWithWind Process, not only at a track
  move (rt 2267: thorns hit both frozen Greens).
- DONE (Druid 27/34, druid_502 matches): interval shots run in uid (process-list) order even
  with no bolts out (rt 1569: Superstorm 1205's ball spawn draws before Ball 2252's bolt). The
  interval target sees the frame-start filing: a bloon blown off this frame (wind_since this
  frame) is still on its segment and not on the off-track list; off-track ones only within range
  + their radius (the BloonGrid query; druid_400 rt 2369). A spawn without a target turns from the
  emitter's direction as atan2(x, y) of its velocity in the game's frame (rt 1629: one float step).
- DONE (druid_upgrades_r30 matches, Druid 28/34): an attack lists its weapons in creation order
  (Attack.UpdatedModel keeps those it had and adds new ones after; WeaponState.seq), which is how
  the W lines number them. HYPOTHESIS P-ROTLIST: RotateToTarget.Process (@0x180dd80d0) turns the
  tower while a weapon in its cached list is in its throw, and a weapon an upgrade added isn't in
  that list, so its throw turns the tower only as it starts (rt 2547-2549: the 5-1-0 Superstorm's
  throw holds its facing). WeaponState.initial marks the placement weapons. Every tower's upgrade
  recording still matches.
- DONE (Druid 29/34): each lightning shot does its bounce search or its hit in its own Process,
  in creation order (Game::lightning_phase runs lightning_phase_one per uid; the pass is
  idempotent). druid_400 rt 2625: bolt 2577 pops a Black before bolt 2587's search picks the Green
  it became, so 2587's family holds the Green's layer and 2587 can take the Black's copy at 2629.
- DONE (Druid 30/34, druid_420_last matches; druid_502_strong bloons + weapons exact):
  - Bloons and projectiles share a creation count (cseq): a lightning Target with the shot's own
    born stamp but made after it (a copy its first hit made) is hit where it stood (420_last rt 2766).
  - A frozen Target newer than the shot is moved after the hit too: if the hit thaws it
    (SpawnChildren.CreatedChildren depletes charges by DamageResult.changeInLayers, Yellow -> Red
    = 3) it steps that frame (420_last rt 3028).
  - CreateProjectileOnInterval's off-track candidates: any carried bloon in a grid cell of the
    square range around the shooter, no distance of its own (502_strong rt 1903: one 52 away taken
    at range 43; druid_400 rt 2369: one 62 away in a cell outside left).
- DONE: HYPOTHESIS P-OFFCELL: the interval target's carried candidates, within one grid cell, the
  later-filed first (502_strong rt 1903: Greens 2845 / 2854, ranks 1 / 2, 2854 taken; bloons and
  weapons exact there now). A lightning bounce skips bloons not yet moved (`unplaced`: Bloon.Move
  sets the path Path.Process files by) unless carried (420_strong rt 2625: a pop's copy behind the
  entrance left; 420_strong to rt 3121, 420_close to rt 3357).
- OPEN: 502_strong rt 2112, a Superstorm ball one float step off after 95 frames: its spawn base
  rotation from atan2 of the storm's velocity; atan2 of velocity / speedFrames fixes it but breaks
  502 / 502_last the same way, so neither is the game's (find the storm's own direction).
- DONE (Druid 31/34, druid_400 matches):
  - A lightning bounce's carried candidates, within one grid cell, in the bucket's fill order
    (ggrid slot): 420_strong rt 3180 (4361 slot 0 over 4245 slot 2), druid_400 rt 2252.
  - HYPOTHESIS P-OFFSTRONG: a Strong attack's off-track walk takes the strongest (danger), grid
    order among equals (420_strong rt 3121: carried Yellows over the Reds beside them).
  - Removed "blown off this frame stays on its segment": 420_strong rt 3419, a Red a Tornado blew
    that frame is a Ball Lightning's off-track target (druid_400 rt 2369 is the grid-cell square).
- DONE (Druid 32/34, druid_420_close matches): a lightning bounce's carried candidate is ranked by
  the grid cell of where it is at the bolt's turn in the process list: moved if its MoveWithWind
  (wind_since) comes before the bolt, else at its frame-start spot (prev). 420_close rt 3435: a
  Yellow picked up after the bolt was made, moved out of the bolt's cell, is still taken first;
  druid_320 rt 3113 (the older carried Blues, moved) still fits. (The ggrid cell alone broke 320.)
- NEXT: 420_strong rt 3456/3457: the game's thorn 5718 (radius 0, pierce 1, at -100.69, -21.04
  after its move) destroys Red 5620 (at -91.07, -22.9, radius 8: 9.8 apart) in the collision pass,
  so bolt 5650's bounce finds nothing; the clone's thorn misses it (grid_hit false), and the bolt
  takes the Red. Work out what puts them in reach (the bloon's spot at the pass, a swept test, the
  grid's shared-cell rule) before changing anything. LEAD (2026-11-09): the thorn (speed 340, 5.67 a
  frame along D 0.6837 / 0.7298) does pop it (H health is after the hit, HB "True" = destroyed).
  Endpoints: 9.8 from the Red's spot then (-91.07), 8.16 from its frame-start spot (-92.74); the
  thorn's next step swept against -92.74 comes within 7.07 (< 8). Check Projectile.CollideBloons /
  CollisionChecker for a swept or look-ahead test before porting. 420_close rt 3436. DBGE=1: "DBGAIM throw / interval /
  offtrack / hit / bounce" (bounce prints each candidate's segment-point distance and the range).

## Druid 22/34 (2026-11-08)

- SOLVED druid_320 rt 3394 (druid_320 MATCHES). SimRecorder now logs wind-carried bloons: "WC id
  offTrackCount x y distance" as each frame starts, "WM bloon model speedFrames x y" after every
  MoveWithWind.Process, "BO id offTrackCount" in the frame's bloon dump (a Harmony patch on
  Bloon.Degrade broke the game: its trampoline throws, so degrades never happen; don't patch it).
  Fresh probe recording pending/druid_probe/druid_320w (matches).
  - A carried bloon steps in its MoveWithWind behaviour's Process, whose place in the process list
    is its pickup (WM lines interleave with the bolts' CB hits, old bloons stepping after newer
    bolts). A lightning Target picked up after the bolt was made is hit at its frame-start spot and
    steps after at what it has become (rt 3394: two Yellows turned Blue step 0.729); one picked up
    before steps first (probe rt 3394: Green 5240 steps as a Green, then turns Red; rt 2838). No
    degrade redoes a step that is done. Bloon.wind_since = pickup time x 4 + phase (the first child
    keeps it, other children of a carried pop get theirs at the pop).
  - The lightning's carried candidates go in collisionChecker.BloonGrid query order from the bolt:
    cell rank of where each one is now (moved this frame), same cell by creation (INFERRED). Probe
    druid_320w rt 3113 (2810, 3161, 3152 in cells (7, 3), (8, 3), (8, 4)) and druid_300 probe b rt 875
    (Red 875 a cell nearer than 790; same start-of-frame cell) both fit; factory-list, pickup-order and
    object-number orders each fail one of them.

## Druid 21/34 (2026-11-08)

- Re-recorded with seeds into research/dumps/recordings/pending/druid (old unseeded ones in
  pending/druid_old). The full regression now includes `druid`.
- DONE: OffsetModel (thorns, range 45): Offset.ProjectilesCreated (@0x180c7fa10). After the
  RandomEmission has made all five (three NextDouble each: offset direction, radius, rotation),
  each thorn in turn gets angle = Next(0, 1000) x range / 1000 - range / 2 + angleOffset. Its
  direction is turned by it (Vector3Boxed.Rotate) and its rotation + it. 000 / 000_* / 001 / 010
  / 020 / 100 match.
- DONE: LifeBasedAttackSpeed.GetRate (@0x180c7bfb0): rate / (baseRateIncrease + 1) at or above
  calculateFrom (Attatched @0x180c7bf20: the lives then, clamped to 0..Simulation.startingHealth),
  under it / (min(lost, lifeCap) x ratePerLife + 1 + baseRateIncrease) (002: 66 -> 60 frames).
- DONE: DamageBasedAttackSpeed (OnBloonDamaged @0x180d19ee0, Process @0x180d1a0a0, UpdateRate
  @0x180d1a160): currentDamage accumulates, stacks = (int)(currentDamage / threshold) clamped to
  maxStacks (nothing taken off per stack); idleFrames after the last damage it is re-rated and
  zeroed; each stack's mutator is a rate / (1 + stacks x increase). HYPOTHESIS P-OWNDAMAGE: a
  hit counts its damage at most the health down the hit bloon's own line, not what the copies
  took (005 rt 931-963). 002 003 004 005 match.
- DONE (030 032 040 match): the Jungle Vine attack's filters. FilterOutOffscreen
  (@0x180c3f5c0): Map.IsPointOnMap of the bloon, with its radius as border when
  includeBloonRadius (0-3-0 has both, so its centre must be on; 0-3-2 has only the radius one).
  FilterWithTagsModel (the list form, inclusive Moabs / Frontier: no MOAB-class) exported like
  FilterWithTagModel.
- Open: tornado 3xx+, 05x (Spirit of the Forest: 050 bloon-exact to rt 157), 4xx/5xx.
- Spirit of the Forest PORTED (2026-11-08):
  - SpiritOfTheForest.Initialise (@0x180d93d40) / GeneratePositions (@0x180d93560): every second
    path segment (0, 2, 4...), not bloonsInvulnerable, gets two NextDouble draws (x, y: point +
    d x offsetMax - offsetMax x 0.5), kept when on the map. The Tutorial has 184 segments: 184
    synced draws at placement (before the recorder opens its file, so unlogged; the clone's
    draw 185 is the recording's first).
  - Process (@0x180d94c20) / Update (@0x180d95240): currentRadius starts at the model range, +=
    round frames x amountPerFrame (0.05) to circleRadius (360); while it is over
    currentGeneratedRadius by more than generateRadius (6), the kept positions in the next ring
    (over gen^2, under (gen + 6)^2 from the tower) each AddObjectAtPosition (@0x180d92f10: three
    NextDouble: object, rotation, scale), gen += 6. Rings every 120 frames (rt 180, 300, 420...).
  - DamageOverTimeZones (Far, Middle, Close, in that order): ranges currentGeneratedRadius, min(100,
    gen), min(50, gen) (GetRangeMiddle / Close @0x180d93c90 / @0x180d93c60). Zoned<Bloon> runs
    before the round's bloons move: a centre within range (off the map too) gets the mutator, a
    DamageOverTimeCustom (triggerImmediate, distributeToChildren; damage + additive on its tags);
    out of range, BloonExit takes it off. Mutators go in at Mutable.AddMutator's count / 2 slot,
    and pass to children through MOAB pops (rt 153 / 154).
  - Bloon.Process after a DamageOverTime degrades the bloon goes on down the (kept) behaviour list:
    a later DoT that is due ticks the same frame (rt 153: Middle pops the MOAB, Close hits the
    Ceramic it became).
  - Zoned.Run keeps inZone: BloonEnter only for a bloon newly in, BloonExit only for one it had in,
    so a copy born outside keeps the mutators it copied (rt 158). BehaviorCreated: a spawned bloon
    enters at once (rt 156 / 157).
  - A DoT continuing after a degrade goes in behaviour (seq) order, not mutator order (rt 157).
  - Within one Damage every copy copies the bloon first hit ("copy ... from 6701" for all four of a
    RainbowRegrow's): a copy made in the same Damage keeps its source's (already copied) order
    (rt 2933); across frames a copy's copies are copy_order'd again (rt 2935).
  - ActivateAttack.Activate (@0x180e01df0) with isOneShot / processOnActivate runs its weapons once
    at the activation; lifespanFrames 0, it then RemoveProcess: Vine Crush used with only a MOAB
    about never fires (the old 1 s grace stays for other one-shots).
  - druid_050 MATCHES.
  - SimRecorder now logs "BD id index lastTick model" for every DamageOverTime behaviour and lists
    Spirit mutators in the "S" line (ground truth for the rules below; druid_052 re-recorded with
    them, extra probe recordings in pending/druid_probe).
  - A zone's mutator id is mutatorId, or the zone model's name when that is "" (0-x-2 / 2-x-0's Middle:
    "DamageOverTimeZoneModel_MediumSpiritOfTheForest", not in BloonManager's keep list, so a MOAB pop
    strips it: druid_052 rt 142).
  - PostDegrade for every copy of one Damage uses the first-hit bloon's DoTs (its last one's
    lastTick), not an intermediate copy's (druid_250 rt 154). A DoT continuation skips behaviours made
    this frame (druid_052 rt 143).
  - Open: druid_052 rt 285, the Jungle Vine fires in the clone at a DoT-popped Blue (1543) the game
    never takes, though it later takes 1570 with the same history; 1543 stays in the path's
    bloonsList after it is destroyed at 309. The two Blues' state (position, BD, S) is identical
    at 299 and 318; rateFrames stays 142 and the thorn W0 keeps its 60. Not explained yet.
  - Lightning bounces search in process-list (creation) order, not the projectile factory list's
    (which a swap-remove reorders): probe druid_200 rt 2026 MATCHES with it.
  - SimRecorder probes: "LG proj hitTarget currentDelayFrames shared:.. collided:.." per lightning,
    "BL bloon layerId lineage". Probe recordings: pending/druid_probe (druid_200 matches; druid_300 /
    druid_300b with LG, 300b also BL).
  - The search rule from the decompile (BloonManager.GetTargets @0x180fcacc0 -> Targetting.GetTargets
    @0x180fdbe70): (1) Targetting.GetGlobalBest (@0x180fdb5f0): the path's cached best for the type,
    if on a fetched segment and passing the BloonFilter, goes first (AddTemporaryTarget); (2) the
    brackets of the path segments within range + 40 (constant 0x183e4ff98), sorted by the type's
    comparer, each bloon taken with NO distance check unless MOAB-class (CanHitMoab); (3) then the
    off-track (wind-carried) bloons (pathManager +0x69 / list at +0x120). Tried in the clone: range
    + 40 segments without the global best breaks druid_200 at 306; "range + 2" by position fixes
    300b rt 319 (Green 719 at 87.19 taken) but not probe 200 rt 2716 (Green 2163 at 87.9 left by
    2442, taken by 2454: likely 2442's own collidedWith through the lineage; check with BL).
  - PORTED: each fetched segment's bracket is flagged PathSegment.IsInRange (@0x180f6ced0: segment
    point within range + 2); a bloon of a flagged segment is taken whatever its own distance, a
    MOAB-class one of another through its circles; wind-carried (off-track) bloons come after the
    brackets, by position within range + 2. targetLast off (+0xa8) matches none of First / Last /
    Close in GetTargets, so the brackets stay in fetch order (entrance first). The global best is
    not ported (no cache entry for that type, INFERRED). druid_300 probes now to rt 497 / 651 / 725.
  - Next, druid_300 (probe b) rt 494: the thorn attack starts its throw (W0 anim 509) with the tower
    turned from 61.14 to -2.73 in the game, 33.6 in the clone, then turning about -3.8 a frame
    (clone about -3.0). The candidates are wind-carried Greens circling the tower 8-21 away (distance
    173.6). The RNG stays aligned to the end, so it is the thorn attack's target / turn against
    carried bloons (Targetting's off-track list for tower attacks?), not a draw.
    Solved the aim: the game's rotation is exactly atan2 from (tower + 10 / tan60) to Green 1056's
    previous-frame position (the clone's RotateToTarget formula), so only the target choice
    differs. The four carried Greens tie at distance 173.6 (the Lead is sharp-immune); the
    tie-break is likely their wind_seg / path rank.
  - FIXED: a tower attack's off-track pass takes the newest carried bloon by creation (id), not by
    reused factory slot (P-OFFTRACKORDER's obj): rt 494, the thorns take Green 1056. ninja stays
    34/34.
  - FIXED: the lightning bounce takes carried bloons after the brackets within range + their radius
    (rt 875: a Red 93.5 away at range 86), newest factory object first (obj; by id breaks rt 737).
  - REPLACED the id order: Targetting.GetTargets walks the off-track bloons through
    collisionChecker.BloonGrid's query (sim + 0x120 -> +0x60), so a tower attack's off-track pass now
    uses CollisionGrid query order from the tower (`grid_query_key`, the instant-hit sort): probe
    druid_300 rt 648 (oldest of four carried Pinks) and probe b rt 494 (newest of four Greens) both
    fit. The lightning's carried candidates keep factory-object order (grid order breaks probe b rt
    879).
  - A bloon whose wind ended this frame is in neither list for the lightning (Bloon.wind_end; probe b
    rt 3046).
  - Probe druid_300 MATCHES; probe b is bloon-exact, positions to rt 3489 (a thorn 0.07 off).
  - One RotateToTarget per attack, at the attack's Target: the first of the attack's weapons in its
    throw (counted from the frame its throw starts) turns the tower, and a later weapon releasing
    during that throw shoots from that facing at that weapon's target (druid_300 rt 724-726: the
    lightning lands on the thorns' Pink; druid_205 rt 172: the thorns keep their own target under
    the lightning's later throw). druid_300 MATCHES.
  - Lightning hits go one shot at a time in creation order (each its own instant pass): druid_320
    rt 2148, two lightning pops' copies listed in their shots' order.
  - TrackTarget's validity includes the projectile's FilterBloonIfDamageTypeModel (cant_hit):
    druid_320 rt 3060, the tornado (can't hit White) seeks a Blue past a nearer White.
  - druid_320 now to rt 3394. There a carried Yellow (5004, also 5087) popped to a Blue by a
    lightning split (5633, newer than the bloon, so hitting in its Process after the bloon moved)
    moves that frame at Blue speed in the game (0.73) and Yellow speed in the clone (1.66). The
    tornado 5369 also touches it that frame (H lines, no pierce change). Next: re-record 3-2-0 with
    the probes and log MoveWithWind state (offTrackCount, the wind's speed) per carried bloon to see
    whether the degrade re-attaches or re-runs the move.
    Tried (reverted, uncommitted): MoveWithWind has only its model (field_offsets), so the step is the
    bloon's model speed when it moves. (a) Moving a carried lightning Target after the hit (as a newer
    Target) fixes rt 3394 (bloons exact to 3570) but breaks rt 2838, where a carried Blue the bolt
    destroys was hit at its moved spot (the bolt sits at -85.578, the moved position). (b) Redoing
    the move for a carried Target the hit degrades: the clone's `prev` already equals the moved spot
    for carried bloons, so the redo must start from the frame's start (cell_pos is a candidate,
    untested). Both cases fit "move first, and a degrade by a later bolt redoes the step at the new
    speed", or a degrade that resets the position to the frame start; a probe recording should settle
    it.
  - druid_300 (probe b) was exact in positions to rt 3046 before these (weapons same). Still open: the pending
    druid_300 (rt 725), probe druid_300 (rt 651), 3-2-0 (497 bloon frames), 4xx / 5xx.
  - Open, druid_300 rt 319 (3-0-0's lightning with the tornado): the bounce search of bolt 817 at
    -149.07 takes wind-carried Blue 590 / Red 599 (distance 173.6, blown back since before 296);
    the clone's search skips carried bloons (`b.wind.is_none()`) and finds none. Allowing them
    breaks rt 315, where the game's search from -90.11 takes Lead 810 and Pink 801 and leaves 599
    (34 away, least far along) out. Neither the wind state nor the lineage differs between 315 and
    319: look at the segment GetTargets files a carried bloon on (wind_seg) against the search's
    segment range next.
  - BloonEnter adds the mutator even when the bloon has one with that id (a copy entering): a second
    entry at count / 2 that only shapes the mutator order (behaviours are one per id, the old one keeps
    its lastTick). druid_250 rt 154 (S lines [Far, Medium, Close, Far, Close]). druid_250 MATCHES.
- Lightning PORTED 2026-11-08 (druid_200 exact to rt 1680, weapons same). Game::step_native's
  lightning block after the bloons move:
  - It stays at the eject point when made and isn't Instant-followed.
  - Its hit is in a pass of its own after the move (children start where the bloon is, not
    `fresh`). A Target newer than the shot is put back to its start-of-frame spot for the hit,
    then moved as what it became.
  - It sits where it hit. delayFrames later it looks within splitRange (First / Last order,
    off-map too, past its group's sharedCollidedWith = all hit / picked layers of the shot and
    its splits): the first is its Target, further ones (up to `splits`) are split copies there,
    all hitting next frame; none, it goes. A shot that has hit nothing goes when its Target is
    gone.
  - The P-LIGHTNING retarget export is gone (`lightning_split`).
  - The bounce search order: targetLast off takes the TargetType static at +0xa8, which behaves
    as Last (INFERRED, rt 1679: the two least far along in range).
  - sharedCollidedWith is one list per family, appended by every bounce search's picks (not the
    first Target). A search excludes its own collidedWith plus that list; splits start with an
    empty collidedWith (rt 306 / 310 / 1683).
  druid_200 MATCHES.
- Lightning, from the decompile of Lightning.Process (@0x180cc84d0):
  - LightningModel: delay 0.05 s (delayFrames at +0x48), splitRange (+0x30), splits,
    targetLast (+0x4c: TargetType First or Last).
  - Process, while not hitTarget: currentDelayFrames -= 1, and nothing until it is <= 0. Then
    BloonManager.GetTargets from the projectile's position, splitRange, BloonFilter. The first
    target is the projectile's Target (its layerId into sharedCollidedWith); each further one
    gets a CreateSplit (also into sharedCollidedWith). A valid Target: currentDelayFrames =
    delayFrames, hitTarget = 1, projectile.SetTarget (vtable 0x7e8). None: the projectile goes
    (0x808).
  - With hitTarget: the projectile's Target (0x7d8); invalid, it goes.
  - Recording druid_200 rt 22-23: lightning 466 is made at the eject point at 22 (P line). It
    hits Black 419 on frame 23 after the Black has moved at Black speed (Yellows at 194.22 /
    185.62), so the damage is in its Process (after the older bloons move), not the collision
    pass. The clone hits in the collision pass, before the move (194.95 / 184.69).

## Buccaneer 34/34 (2026-11-08)

- The 34 seeded recordings are in research/dumps/recordings/pending/bucc (old unseeded ones in pending/bucc_old).
  All 34 match.
- Done: broadside. RotateToTarget turns the tower to the target's rotation + additionalRotation
  (-90) in game degrees; the eject point turns with the tower; EmissionRotationOffTowerDirection
  (@0xc3c3c0) sends the shot at the tower's rotation + offsetRotation.
- Open, the secondary gun (FireWhenAlternateWeaponIsReady + FilterTargetAngleFilter). From the
  decompile (FilterEmission @0x180c76350):
  - shareFilterTargets: the result is re-evaluated only when clock - timeOfLastTargetUpdate >
    minTimeBetweenFilterTargetsFrames (56), else the cached lastFireResult; it is shared by the
    tower's filters.
  - It walks Attack.GetTargets: a target passes if Vector3.AngleBetween(bloon - tower, Rotate(up,
    display rotation + baseTowerRotationOffset)) is strictly inside +-fieldOfView/2.
  - FireWhenAlternateWeaponIsReady: set_FireWeapon (@0xc77eb0) lasts until clock + 1; Process
    clears it after that; EmissionStarted clears it; its FilterEmission comes first in the list.
  - Unresolved, recording bucc_001: at rt 2170 the game holds the secondary off with a Yellow 70.4
    away at -43.6 flat (it passes in 2D); at rt 538 it fires with a Yellow 70.5 away at -44.5 flat
    (it fails in 3D with z 20). So it's neither plain 2D nor 3D with the bloon at 20. Check what
    Attack.GetTargets holds (which bloons and positions) and the display rotation (+0x70 display
    behaviour).
  - DONE 2026-11-07 (bucc 10/34): the filter goes over Attack.GetTargets. With no target
    supplier list that is GetVisibleTargets (the clone's visible_spot: track segments in range + 2),
    with a flat angle; 3D with the bloon's height loses recordings. The 56-frame cache didn't change
    any recording.
- DONE (040/050/052/250 match): MOAB Takedown is a real hook (Game::hooks_step, after the bloons
  move: LinearTravel out in 3D, kill at the snap, back at 2.5/frame, gone within 6), the round end
  waits for it, and it counts as the ability weapon's throw. Grape Shot's
  EmissionArcRotationOffTowerDirection: the arc is built round the tower and each shot turns by the
  offset after (read back from its direction). The angle filters share one result for 56 frames
  (shareFilterTargets).
- DONE: DamageModifierForCashAmount, one per stackId (the last whose threshold is met), applied
  after the tag modifiers (004 / 005 match).
- Open: 010 020 032 320 (the secondary gun's rotation, below), upgrades_r30, and the Aircraft
  Carrier family 400 420_* 500 502* 520. Recording bucc_400: the planes are sub-towers flying
  FighterPilotPattern* paths (towers 1 and 2 throw 72 / 85 times in the game, 184 / 180 in the
  clone, from rt 31); the ship's own darts (weapon 0) never fire in the clone. A port of its own.
  Findings (bucc_400):
  - The ship's dart attack fires from rt 427 at rotation 0. The carrier doesn't turn; in the clone
    the planes kill everything first.
  - Each plane is a sub-tower (W ids 249 / 440 / 766) with three weapons: rate frames 13, 72 and
    180. W's position stays at the spawn spot (-2.8, -1.04).
  - Weapon 1 (72) first fires at rt 3: an 8-way radial burst (rotations 180, -135 ... 135) from
    (-2.8, 8.958549) at z 257, each dart 1.667 a frame outward (P 300-349, rt 28).
  - The clone's planes throw 184 / 180 times vs 72 / 85: rates or weapons are wrong. Start from the
    BuccaneerPlane TowerModel's weapons and the FighterPilotPattern* paths (P-FIGHTER is a stand-in).
  - BuccaneerPlane (create_tower from the "Plane Spawner" attack, max 3): air speed 50, accel 105;
    air_modes exported empty, so the FighterPilotPattern{First,Close,Last,Strong} paths aren't
    exported. Attacks: twin darts (0.21 s, markers +-2.5, no target types: fired by a filter like
    FilterBloonsToWithinAngle; the game throws 72 times vs the clone's 184), Radial 8-way arc
    (1.2 s), Anti-MOAB missile (3 s, targets First...). Port the pattern movement and the dart
    filter first.
  - The plane's dart attack has FighterPilotPattern{First,Close,Last,Strong} (offsetDistance 25) as its
    target suppliers (Initialise @0x180db72b0, GetTarget @0x180db7180, GetTargets @0x180db7230,
    GetPursuitDestination @0x180db7030, SearchForTarget @0x180db73f0, IsBloonValidAndCamo).
    Its AirUnitModel has FighterMovementModel (maxSpeed 50, turningSpeed 0.035,
    minDistanceToTargetBeforeFlyover 40, distanceOfFlyover 75, bank 70 / 0.025, roll 2.3 s /
    run-up 100 / every >= 12 s / chance 0.02 a second, loop 4.6 s / run-up 100 / >= 20 s / 0.015 a
    second / radius 36.6). FighterMovement.Process @0x180d23c90 (it inlines ApplyMovement
    @0x180d22930): Quaternion.AngleAxis turns, Math.LerpAngle, Math.TruncateVector3, flyover state,
    and barrel-roll / loop checks (lastTimeCheckedForABarrelRoll: check whether those draw synced
    randoms; R lines in the recording). Init @0x180d233a0.
  - The radial attack has fireWithoutTarget; the missile attack targets with *AirUnit suppliers
    and an attack offset (-199.1, 743.1).
  - PORT SPEC (decompiled 2026-11-07):
    - FighterMovement.Process each frame:
      - timer += 1; outside a flyover, every updatePathTime frames (Init) take currPath =
        supplier.GetPath() = [GetPursuitDestination()]: SearchForTarget's attackTarget position,
        else the parent tower's position. It keeps a valid target for 15 frames, then searches
        again: BloonManager.GetTarget from the parent tower's position, infinite range, the
        pattern's mode (First / Close / Last / Strong), the attack's filter.
      - target = currPath[0], or flyoverTarget while flyoverEngaged; TruncateVector3(target, 3).
      - dir = target - pos.
      - newRot = Math.LerpAngle(transform rotation, get_Rotation(dir), turningSpeed 0.035):
        d = (b - a) - floor((b - a) / 360) x 360, clamped to [0, 360], minus 360 if over 180;
        a + clamp01(t) x d.
      - rotation = Rotate((0, 1), newRot); pos = Truncate3(pos + rotation x (maxSpeed x 1/60));
        transform rotation = get_Rotation(Truncate3(rotation)).
      - If Distance(old pos, target) <= 40 (minDistanceToTargetBeforeFlyover): when not in a
        flyover, start one with flyoverTarget = pos + Rotate((0, 1), rotation) x 75 x
        (_UNK_183e4fc3c); otherwise the flyover ends.
      - Barrel rolls are deterministic and display only.
    - TruncateVector3(v, n): (float)(Math.Truncate((double)(v x 10^n)) / 10^n) per component.
    - Darts: AttackFilter FilterTargetAngleModel (fov 90, offset 0, the plane's rotation) +
      FilterInvisible; target = the pattern's attackTarget when Attack.FilterTarget passes.
  - PORTED (2026-11-07):
    - Game::fighter_step / fighter_search; the plane doesn't move on the frame it is made; no
      on_map filter in the search (the MOAB entering counts).
    - The plane's shots fire along its rotation (FireFromAirUnit), no seek-launch.
    - Twin darts: shot k from marker k.
    - Accelerate comes after the move and grows speedFrames / turnRatePerFrame for tracking shots.
    - bucc_400 is exact to rt 147.
  - bucc_upgrades_r30 progress (2026-11-07):
    - P-NEWWEAPONS: weapons an upgrade adds to a kept Attack get their own place in the process
      list (Tower.weapon_born): they aim after the bloons have moved (the 1-1-0's Grape Shot at
      rt 547).
    - RotateToDefaultPositionTower.OnUpgraded (@0x180d86c70): reaching tier 4 / 5 turns the
      tower to 0 by RotateTower((0 - rot) x Deg2Rad), leaving 3.8146973e-06.
    - Aircraft Carrier (RotateToTarget rotateTower off, EmissionRotationOffDisplay): the parallel
      darts are laid out on the tower's rotation and sent at the display's rotation + 90; the angle
      filter reads the display's rotation (Tower.disp_rot).
    - Carrier display (RotateToTarget.ApplyRotation @0x180dd7930, rotateTower off): the attack's
      transform turns to tower + ((additionalRotation + target rotation) - tower). The shots go at
      display - offsetRotation (main -151.11, secondary 28.889 for a display at -61.11). The main
      darts are laid out on the tower's rotation; the angle filter's facing is display + base.
      bucc_upgrades_r30 is exact to rt 1364 (then a plane shot one float step off, like bucc_400 rt
      147).
    - Lead for the plane drift: the path point is the target bloon's position when the plane reads
      it. In the game, a bloon older than the plane has already moved by then and a newer one hasn't;
      the clone reads every bloon before the move (move_air runs before the bloons move, and must
      stay before the plane's attacks). TRIED (2026-11-07): running fighter_step in the towers phase at the plane's
      place after process_bloons_before(its earliest attack stamp), once a frame before its position
      is read. It is worse (bucc_400 rt 110, upgrades rt 1312), so not that.
    - SOLVED with the FM probe. SimRecorder now writes "FM tower x y rotX rotY targetX targetY timer
      flyover" for each FighterMovement every frame; bucc_400 was re-recorded with it.
      - The plane moves after the towers' attacks each frame (from the frame after it is made),
        before the bloons move.
      - Its path point reads a bloon newer than the plane where it was at the frame's start (prev
        if the towers phase already moved it); an older bloon where it is now.
      - The radial ArcEmission (no useAirUnitRotation) goes from 0, its eject point still turned
        with the plane.
      - Planes 1 and 2 now match the game's FM lines every frame.
    - DONE: SubTowerFilter.FilterEmission counts live createdProjectiles + createdSubTowers.
      (P-SPAWNPROJ, "counts for 90 frames", is gone: 2026-11-08 below.)
    - DONE: the plane tower's own Rotation stays 0 (W lines); only the air unit turns.
      - The eject point turns with the plane (FireFromAirUnit.EmitPosition).
      - The FighterPilotPattern darts leave along the plane's heading.
      - The missile and the radial leave from 0.
    - DONE: TrackTarget validity uses the projectile's tag filters (the missile lets go of a MOAB
      that became a Ceramic, rt 311).
    - Next, bucc_400:
      - DONE (default): the carrier's darts go at display + offset, laid out normally. bucc_400 is
        now exact to rt 452 (positions), while bucc_upgrades_r30 drops back to rt 1306 (its first shot
        after the upgrade went the other way; RRBTD6_CARRIER_FIRST=1 brings back the old rule:
        display - offset, laid out on the tower). Find what makes that first shot differ.
      - Was rt 427: the carrier's first dart pair. The game sends it at -21.56, laid out along -21.56,
        i.e. display + 90 for display = target - 90. In bucc_upgrades_r30 rt 1306 the same 4-x-0
        weapon went at display - 90, laid out on 0. The two disagree under one rule; maybe the
        display rotation's state matters (it rotates every frame, onlyRotateDuringThrow off, and the
        4-1-0's was new at the upgrade). Add a probe of the attack display's rotation (Attack's
        transform +0x84 / world) per frame, like the FM line.
      - DONE 2026-11-08, bucc_400 MATCHES (all 3600 frames):
        - SearchForTarget's BloonManager.GetTarget is GetTargets(count 1). For First / Last it
          takes the path's leading bloon (Path.bestFirst, furthest along) before the segment
          order. Plane 2 at rt 452 took the Pink furthest along of four on one segment.
        - The twin darts are made in marker order on every throw: the first at marker 0 (+2.5).
          The collision pass takes them in that order (rt 416 / 466).
        - Note: the H / M / X lines after a frame's dump belong to the next frame.
      - DONE 2026-11-08, bucc_500 MATCHES (re-recorded with FM lines, as were 420_* 502* 520
        upgrades_r30):
        - EmissionWithOffsets.rotateProjectileWithTower (Emit @0x180c3d170) is off on the 5-x-x
          planes: each dart goes along the flat line from the plane to its Target (exported as
          Emission.with_tower).
        - SubTowerFilter.createdProjectiles holds pooled Projectile objects. FilterEmission (only
          as the weapon is ready) drops those whose RootObject.isDestroyed is set. A flushed object
          taken by a newer projectile (Factory: the last flushed first) counts again while that one
          lives. The third plane comes 91 / 101 frames after the second (a radial dart's object).
          Game::proj_obj / proj_pool; a projectile the clone's projectile phase ended this frame
          still holds its object at the tower's turn (proj_objs_start).
      - DONE 2026-11-08 (bucc 27/34; 502 502_close 502_last 502_strong 520 420_last match):
        - The planes' FighterPilotPattern follows the carrier's targeting (the plane tower's own is
          Pursuit), and uses its attack's camo filter (the 5-0-2's planes see camo).
        - Close is GetClosestTarget: the nearest track segment from the carrier that holds a
          bloon, its first in list order (as TrackTarget's seek_pick).
        - ArcEmission.useAirUnitRotation (4-2-0 / 5-2-0 planes' grape arc): round the plane's
          rotation, not 0 (exported as Emission.air_rot).
      - DONE: track_targets runs after the bloons' DoT damage (an older bloon's DamageOverTime ticks
        before a newer dart's TrackTarget; 420_close rt 1750, a dart whose Green burned up flies
        straight). bucc 28/34.
      - DONE (bucc 29/34): Strong for the planes is Targetting.GetTargets' Path.FindBestBloon (per
        path in list order, highest danger, ties to the one strictly further along), on the
        distances as the frame began (Path.Process files them then; 420_strong rt 400: a White 0.5
        ahead of a Black listed first). The carrier's Secondary (no EmissionRotationOffDisplay) is
        laid out on the tower's rotation and sent at display - 90; the RRBTD6_CARRIER_FIRST flag is
        gone (upgrades_r30 now exact to rt 1423).
      - DONE 2026-11-08 (bucc 31/34; 010 020 match): FilterTargetAngleFilter's shared result is
        per filter: each looks again once more than its own minTimeBetweenFilterTargetsFrames after
        its timeOfLastTargetUpdate. A look hands its time and result to the filters made before it
        (filterTargetAngleFilterBehaviors), not later ones (WeaponState.fov_last). SimRecorder now
        writes "FA tower weapon displayRotation towerZ timeOfLastTargetUpdate lastFireResult" each
        frame, and "BZ id z" for a bloon whose Position.z isn't 0 (on Logs every bloon is at 20, the
        tower at 0; the Buccaneer's filter has no display, so it uses the tower's rotation).
      - DONE (bucc 33/34; 032 320 match):
        - Dot:Buccaneer stacks as many copies (isUnique, inserted mid-list); only the first copy
          with its id drives the bloon's DamageOverTime. When copies run out together, the first
          one's lastTick goes on to the next live copy. Before, the second expiring copy
          overwrote it (bucc_320 rt 831: the MOAB's next tick at 853, not 832).
        - HYPOTHESIS P-DOTCHILD: the new objects a DamageOverTime pop makes in Bloon.Process are
          `unplaced` (not in the CollisionGrid until they move), and so are the further layers of
          one made in the same pop (bucc_320 rt 1141: a burnt Black's second Pink, on to a Yellow,
          isn't hit until 1143).
      - DONE 2026-11-08, upgrades_r30 MATCHES (bucc 34/34; re-recorded with FA lines):
        - An upgraded tower's angle filters share their look both ways (UpdatedModel regathers
          every filter; Initialise only the ones made before it): `Tower.upgraded`.
        - The carrier plane's dart rotation is the air unit's as it is. The projectile-made
          sub-tower's b + (g - b) cost an ulp at 78.049355 (rt 1423).
        - Upgrading to a tier whose plane model differs (AircraftCarrierPlane ->
          CarrierFlagshipPlane) removes the old planes (STAND-IN: told by the air display).
        - FighterMovement behaviours are pooled: a gone plane's goes back at the next 60-frame
          flush, and the next plane made takes the last flushed. It keeps that one's timer (11:
          no search on its first move) and its path point is (0, 0): it turns from 0 toward the
          origin and flies over at once (rt 1862). A fresh one has timer 15 (`fm_pool`).
        - FireWhenAlternateWeaponIsReady's set_FireWeapon lasts until clock + 1: a secondary whose
          filter fails as its main fires goes the frame after if the shared look turns true (rt
          1892; `Tower.alt_at`).
  - Open, rt 147: plane 1's radial burst x -12.256329 vs -12.255328: the plane's x truncates to
    -5.741 vs the game's -5.740, a float-step difference in the turn or step math built up since
    rt 75. Check Vector2.Rotate / get_Rotation (atan2f) against the clone's game_dir / crt_atan2,
    and the bloon position the path point takes.
  - 010 rt 665: the dart secondary fails in the game with a Black 27 away at 35.5 degrees flat, using
    the post-turn rotation (62.35). It would fail with the pre-turn rotation (-196.75), or 3D with
    z >= 15.5. But 000 rt 932 needs the post-turn rotation, and 001 rt 538 needs z <= 9.3 in 3D. The
    filter reads the display's rotation (FilterTargetAngleFilter +0x70, FindDisplay): probe when the
    display node's rotation is updated, e.g. a SimRecorder line with the display rotation vs
    Tower.Rotation at each secondary check.
- Was: 040/050/052/250 (Monkey Pirates' MOAB Takedown, scenario "ability 120"): the clone's
  P-TAKEDOWN destroys the MOAB at once; the game hooks it. Recording bucc_040: the hook projectile
  (LinearTravel, speed 2000, forceCollisionOnSnap) leaves at rt 121 (~26/frame), meets the MOAB at
  ~127-129, then the MOAB is dragged toward the ship at 150 (2.5/frame; TravelTowardsEmitTower,
  delayedActivation, lifespan 6.67) until within destroyBloonRadius 6 (MoabTakedown: x2 worth).
  Methods: LinearTravel.Process @0x180ccb620; MoabTakedown Collide @0x180cccc50 / Process
  @0x180ccd6b0 / DestroyIfReachedTarget @0x180ccd450; TravelTowardsEmitTower.Process @0x180cf6e10.
  The ability's attack: GrappleEmission with EmissionRotationOffTowerDirection(90),
  RotateToTarget(-90), weapon eject (0, 2, 3.5), TargetGrapplable hooks 1.
  LinearTravel.Process (decompiled): while age < lifespanFrames and the Target is alive:
  - d = Target.Position - Position (Vector3, so the MOAB's z 120 counts).
  - If speed^2 < |d.xy|^2 - (model +0x2a float x the same): Position += Normalized(d) x speed
    (model +0x38), 3D, so the flat step is under speed (recording: ~26/frame flat for 33.3).
  - Else: Position = Target.Position; with forceCollisionOnSnap and not yet forced,
    Projectile.CollideBloon(target, 1) and forcedCollision = true.
  MoabTakedown.Collide (@0xcccc50), first contact only (startPullingBloonTowardsTower): the bloon must
  carry tag 0x2000. Bloon.Damage with a huge amount (the bloon is destroyed at contact, worth through
  bloonWorthMutator x2). A display effect (bloonEffect) and the rope follow the projectile.
  Spawner.BlockRoundEnding until it's done. MoabTakedown.Process / TravelTowardsEmitTower (150) then
  bring the projectile back to the ship; DestroyIfReachedTarget ends it (destroyBloonRadius 6).
  To port: make the hook a real projectile (its P positions are compared): its first frame one
  LinearTravel step from the eject point (rt 121 at (-24.44,-13.78) for a ship at (-2.8,3)), the kill
  at the snap, then 2.5/frame back to the tower. Replace P-TAKEDOWN's instant kill.

### DONE (2026-11-21): Gwendolin exact (gwen 5/5) — heroes started
SimRecorder places any hero by id and level (the account owning only Quincy doesn't matter).
Recordings pending/gwen: gwen_l01_r20, l05_dart_r40 (a Dart Monkey in Heat It Up's reach),
l07_r40, l12_r60, l20_r80 (Cocktail of Fire at 400): 5/5 MATCH. Ported:
- BonusProjectileAfterInterval (ProjectilesCreated @0x180c6baf0): count + 1 each emission; at
  interval (40) and cooldownFrames (90) of round time since the last, count 0 and the bonus
  projectile from the tower's position with the shot's Target (Heat It Up).
- PierceUpTowers / HeatItUpDamageBuff.Expired (@0x180cd0960 / @0x180cc07e0): towers within the
  projectile's radius of the tower (not itself, sub-towers too) get a timed mutator for
  lifespanFrames: PierceUpMutator (+increase pierce on every projectile, `pierce_all`),
  HeatItUpDamageMutator (DamageModels lose immunity bits 0x11, `immune`). `Tower::timed_muts`.
- A point-targeted ArriveAtTarget throw with ejectZ 0 starts at its target's height (Cocktail of
  Fire at z 2; INFERRED).
NEXT: 24 scenarios written for Striker Jones, Obyn, Ezili, Pat, Churchill, Adora, Sauda (Tutorial)
and Brickell (Logs water): <hero>_l03_r20 / l10_r40 / l20_r80 (ability at 400) — record, compare,
fix; then the remaining heroes (Benjamin, Etienne, Psi, Geraldo, Corvus, Rosalia, Silas, DanDMonke).

### DONE (2026-11-21): Striker Jones exact (jones 3/3)
Recordings pending/jones: jones_l03_r20, l10_r40, l20_r80: 3/3 MATCH. Ported Black Resistance
(level 9): AddBehaviorToBloonInZoneModel with an IgnoreDmgImmunityModel gives every bloon
IgnoreDmgImmunity. Its PreCollision (@0x180ff8120) runs at CollideBloon's start, before the hit
filters: once per projectile per bloon object, chance >= 1 or syncedRandom NextDouble <= chance
adds a permanent mutator removing removeBloonProperties (Black); a failed roll remembers the
projectile. Only the first child of a pop keeps the object (and so its roll state); the others roll
again. `Bloon::ign_checked` / `ign_added`, `Game::ignore_zone`.
Also recorded (pending/hero_open): ezili, obyn, pat, churchill, adora, sauda, brickell x3.
MATCH already: ezili_l03, obyn_l03, pat_l03, pat_l20, sauda_l03, sauda_l10.
Open: churchill_l03 (1 ulp eject y rt 203), pat_l10 (ProjectileSlap pushes a MOAB back at rt 237;
the clone has no knockback on it), adora, ezili_l10/l20 (Sacrificial Totem at the track point),
obyn_l10/l20 (Brambles), sauda_l20 (Sword Charge's next wave 1 frame early), brickell (sea mine
RandomPositionModel areaType "water" lowercase: the exporter missed it).

### DONE (2026-11-21): Sauda exact (sauda 3/3); Brickell / Pat / Adora progress
Every hero recording is "# forced 0" (the account owns only Quincy): no areaPlacedOn, so
FilterTowerByPlaceableAreaModel (Naval Tactics) never passes for the hero (`tower_on_area`).
Ported (all VERIFIED-DECOMP):
- SwordCharge: a projectile ended by TravelAlongPath is still listed in that frame's Process
  (`charge_late`); ClearHitBloonsWhenNoLongerColliding keeps hits by LAYER id (it compared
  layer ids to bloon ids, so every hit was forgotten each frame).
- RandomPositionModel areaType goes through ToLower ("water").
- EmissionClosestOffset (Brickell mines): the throw marker closest to the Target, turned by
  Tower.Rotation, no display height.
- ChurchillBaseRotation for RotateToTargetAttackOffset towers (Brickell): turns before the
  attacks, target = the pistol attack's rotation at its last throw (`offset_aim`).
- BrickellFreezeOtherMines (freeze 24 frames on a mine's collide; a new mine collides only from
  2 frames after it is made) and Blast Chain's BrickellFreezeMinesMutator (freeze x0.2, seeker
  speed x2) replacing the old turbo STAND-IN. PlaceProjectileAt (Mega Mine): emitted delayFrames
  after Activate at the last location ((0,0) for Activate(true)).
- CreateProjectileOnContact: dontCreateAtBloon spawns at the shot's z; passOnDirectionToContact
  gives a 3D Direction (`dz`, TravelStrait climbs). TrackTarget listed before TravelStrait turns
  first (`before_travel`: the move is redone from prev along the new heading).
- BloonSlap (Pat 10+): knockback x4 for lifespan, counted against pierce (`slap`).
- Adora's bolt has no TravelStrait: speed 0, AdoraTrackTarget moves it alone.
Open (pending/hero_open):
- brickell_l10 rt 673 / l03 rt 505: the base's turn target is off (clone -99.63 vs game
  -91.27669 = the pistol shot's EjectRotation at 327). RotateToTargetAttackOffset.GetOrigin
  (@0x180ddaf70) is the attack's own Position (tower + offset, maybe turned by the base) raised
  10 in display space; the clone's origin formula doesn't give -91.28 here. DBGOFF prints it.
- pat_l10 rt 401: Big Squeeze (not ported; the clone's export has only the 9999999-damage
  Strong-MOAB shot with its 6 s stun, so the MOAB pops at once). Decoded so far:
  - DelayBloonChildrenSpawning.Collide (@0x180cb75e0): BehaviorMutator(model id) for lifespanFrames
    (+0x44, 228) over 999999999 layers, then a PatsBigSqueezeWind mutator (+0x74/+0x7c from the
    projectile's +0x188/+0x190: its position; +0x70 = lifespanFrames) for 1 layer. Model fields:
    createWindEffectOnChildBloons +0x30, ejectLocation +0x34, lifespan +0x40, lifespanFrames +0x44.
  - PatsBigSqueezeWind.Initialise (@0x1810019d0): framesAtStart = roundTime, distanceTraveledToReturnTo
    = distanceTraveled, returnToLocation = Position, then Position = model startLocation (+0x28/+0x2c).
  - Process (@0x181001b80): waits until framesAtStart + framesToWait (+0x34); then the track point
    at its distance (Path.DistanceToPointInfoBloon) minus Position: within _UNK_183e50318 ->
    RemoveMutatorsById(model mutatorId +0x38); else Position += normalized x _UNK_183e5030c (WIND_SPEED).
  - Constants: WIND_SPEED 3.5 (_UNK_183e5030c, a 3D step), arrival 110.25 = 10.5^2 (sqrMagnitude).
  - Recording pat_l10_r40 (M lines): at rt 400 the shot hits MOAB 462: Stun:BigSqueeze added
    (360, all layers), the MOAB depletes into 4 Ceramics (462 + copies 657/666/675 at their own
    distances), then the delay mutator (228, layers 999999999) and PatsBigSqueezeWind (1 layer) go on
    462. All four sit at Pat's spot (-112.815, -30.9) with unchanged hp until rt 628 (no hits); at 629
    462 starts back (2D step ~0.356: the 3.5 step is mostly height, so the start z matters), 657
    reappears at its track spot at 630, 462 is a Green on the track at 631 (hit at 630).
  - Still to do: how the copies follow the parent while delayed (Bloon.Degrade / SpawnChildren with
    the delay mutator), the start location's z, BigSqueezeFortifiedEffect.Collide (@0x180c87eb0).
    A recording with bloon heights (or a probe line for PatsBigSqueezeWind) would settle the z.
- adora_l03 rt 183, adora_l10/l20; ezili_l10/l20 (less DoT damage by rt 463); obyn_l10/l20
  (weapon order); churchill x3.
- (2026-11-21) Obyn Brambles: TargetTrackOrDefault without forceTargetTrack (`track_fallback`):
  bloon targets as positions (bloon height kept, the Instant shot doesn't follow), else the visible
  in-range segment with the least distanceUntilLeak. obyn_l03 MATCH; obyn_l10 now to rt 1081 and
  obyn_l20 to rt 721: the second Nature's Ward Totem throw (TargetTrack, supplier list) aims
  elsewhere (game throw rotation -50.14, clone at (-106.1, -18.9)). Counting blocking sub-towers
  in RandomPosition didn't change it (the totem isn't RandomPosition). Next: the supplier state at 721.
- (2026-11-21) Obyn: obyn_l03 and obyn_l20 MATCH; obyn_l10 to rt 1995. Ported: abilities process in
  their behaviour place (`Ability::attack_pos`: ability point lists made before the tower's later
  attacks; the recorder's weapon slots in that order when an ability sits between attacks), the
  non-forced TargetTrackOrDefault list shuffled twice at start (INFERRED: the game's three 12-point
  shuffles, the Totem's list the third), an instant create-at-target throw's tower on its point
  (`point_target`), a projectile-made sub-tower's slow zone from its second frame and gone in
  the frame its TowerExpire comes due. Open: obyn_l10 rt 1995, Wall of Trees (Collidable 567 at
  (-113.1, -18.9), radius 4) eats a Blue at x -124.3 in the game, its first hit since rt 400.
- (2026-11-21) Obyn exact (obyn 3/3): Wall of Trees eats bloons (WallOfTreesModel: Collide's
  huge Bloon.Damage; STAND-IN: rbeCapacity cash payout / MOAB filter past it not ported); a
  TargetTrack with onlyTargetPathsWithBloons remakes its points at round end (OnEarlyRoundEnd,
  cursor kept); the track fallback's Target takes its two offset draws.
- (2026-11-21) Ezili exact (ezili 3/3): MOAB Hex (HexManagerModel's HexModel, `Tier::hex`):
  Hex.Process ticks MOAB-class bloons every (int)(interval x 60) frames for (int)(maxHealth x
  damagePercentOfMax) + 1; Hex.ModifyDamageResult: a pop of a hexed bloon goes through every layer
  (the clone drops the children). STAND-IN: HexManager's jump to a new target and the tower
  damage credit aren't ported.
- (2026-11-21) Adora open (adora_l03 rt 183): bolt 505 thrown at 182 at the weapon's Target 496
  (a Black another bolt pops at 183) turns 9 degrees LEFT and slows on its first move (toward the
  new Pink 513), the clone flies straight. AdoraTrackTarget.IsBloonValid (@0x180c84d00) is
  FilterBloon + line of sight only (no collidedWith check); at rt 8 bolt 444 hits its own Target
  and doesn't turn that frame. Next: read AdoraTrackTarget.Process (@0x180c84eb0) for when a lost
  Target is replaced at once (GetNewTarget @0x180c84980) vs the 4-frame search clock.
- (2026-11-22) Adora: adora_l03 MATCH; adora_l10 to rt 402 (abilities), adora_l20 to rt 105 (1 ulp).
  AdoraTrackTarget.Collide's reset (lastTargetSearchElapsed 0 on hitting its Target) now holds when
  it comes before the behaviour's first Process (`adora_reset`); the tracker aims at Target.Position
  with the collision circle offset (`seek_off`); AdoraEmissionModel exported as an Arc of
  (count - 1) x angleBetween (INFERRED, GetDirection @0x180c36770 not read through).
- (2026-11-22) Adora l10: Long Arm of Light's mutator also scales every AdoraTrackTargetModel
  (rotation, speeds, acceleration, lifespan x multiplier: `ProjBoost::adora_mult`). adora_l10 now
  to rt 402 on Ball of Light's sub-tower projectile only (not ported).
- (2026-11-22) Adora l20 / l10 progress: LineProjectileEmission with useTargetAsEndPoint and no
  useLengthSpeed (+0x30 alone, VERIFIED-DECOMP @0x180c42910) is the plain line with length
  |Target - start| (Ball of Light: hits the frame it fires, rt 401); LongArmOfLightMutator.Mutate
  (@0x181287d60) also multiplies every ProjectileModel's pierce (+0x3c) by `multiplier`
  (`ProjBoost::pierce_mult`; the bolts' 22 at rt 1027). adora_l20 now to rt 1700 (weapons same),
  adora_l10 to rt 653. Open (l20 rt 1236): the Ball's line meets BFB 5306, spawned by the Spawner
  at 1235, before the BFB's first move; the clone's `unplaced` rule (P-SPAWNGRID, ice_050) keeps
  it out. Moving Spawner bloons before every tower (tried) breaks boomerang (83/100): the rule is
  narrower, maybe GetInLine's grid vs the CollisionChecker's. `DBGE` prints DBGLINE per plain line.
- (2026-11-22) Adora l03 + l10 exact (pending/adora 2/2; l20 open in hero_open):
  - HYPOTHESIS P-LINESPAWN: a plain line's GetInLine sees a bloon the Spawner emitted on an
    earlier frame though it hasn't moved (`Bloon::spawner`; l20 rt 1236, l10 rt 653).
  - Long Arm also scales the bolt's own lifespan when it has no TravelStrait (180 frames).
  - A plain line's exact distance ties go in grid-slot order (l10 rt 604, two Blacks at one point).
  - Open: adora_l20 rt 2652 (two long-flying bolts hit a Ceramic 6304 at 2651 in the game); the
    bolts' second move is 1 ulp off from rt 105 (bolts 552/560/568 of the rt-103 throw).
    `DBGADORA=1` prints each turn (pos, target, dir, angle). Velocity, frames constants,
    Vector2.Rotate / AngleBetween and the move match the decomp; check Target.Position's circle
    offset next.
- (2026-11-22) Churchill: MutateProjectileOnAbilityModel (Armor Piercing Shells, Frostbite) only
  mutates the ProjectileModels named like its projectileModel (ProjectileMutator.Mutate @0x181291870,
  String.Equals on the model name; `ProjBoost::proj_id`, matched by `pid`): the cannon's Explosion,
  not the machine gun. churchill_l10 now to rt 506. Next: MOAB Barrage (P-BARRAGE stand-in), read:
  MoabBarrage.Activate (@0x180e3c730) = factory bloons Where(isMoab && !virtual +0x778)
  OrderByDescending(danger) ThenByDescending((distanceTraveled + MaxDistUntilSpawn) /
  (MaxDistUntilSpawn + MaxDistUntilLeak)) Take(10), AddMutatorForNumLayers(durationFrames);
  MoabBarrageBloonBehavior: Initialise lastMissileTick = now - interval + initialDelay + synced
  Next(randomDelayMaxFrames), lastExplosionTick = now + initialDelay + same draw; Process: missile
  tick (display), explosion tick every intervalFrames up to numOfMissiles: Bloon.Damage(damage,
  immuneBloonProperties). `tools/il2cpp/type_usage.py` now names MethodDef slots (lambdas).
- (2026-11-22) MOAB Barrage ported (VERIFIED-DECOMP, replaces P-BARRAGE): `BarrageState` on the
  bloon, `barrage_tick` beside the Hex tick; plus MutateDamageOnAbilityModel (DamageMutator.Mutate
  @0x181282950: +damageIncrease on DamageModels whose name EndsWith targetDamageId, here the
  Explosion's +3 for 480 frames). churchill_l20 now to rt 765. Next (edited, not built): the
  ChurchillBaseRotation turn comes before the attacks when its model precedes the first
  AttackModel (Churchill / Brickell; the Dart Paragon turns at frame end): churchill_l10 turns
  one frame early from rt 73. TRIED, REVERTED: the Dart Paragon also lists it before its attacks
  and its frame-end turn is verified (dart 68/72 with the change); the model fields don't tell them
  apart either. The difference is elsewhere (when Churchill's turret takes its target angle).
- (2026-11-22) HYPOTHESIS P-LOSTRELEASE (base-rotation turrets only): a throw released on a later
  frame than it started keeps the attack's old Target, its cached spot once the bloon is gone, not
  this frame's best. churchill_l20 to rt 819. churchill_l10 rt 497 still off: the shell follows the
  turret, which in the clone swings to the machine gun's newer targets (73.42 -> 67.0 by rt 497)
  while the game's stays on the cannon's lost target (~73.27).
- (2026-11-22) Churchill l20 bloons exact, l10 to 2 frames (rt 2588): HYPOTHESIS P-INSTANTTHROW on
  ChurchillBaseRotation turrets: a weapon released the frame its throw starts (animationOffset 0,
  the machine gun) doesn't turn the turret at release (its broadside aim offset path), and a lost
  Target keeps the turret's facing (as sky_052 for turnBody). Open: churchill_l10 rt 2588 (corrected,
  game blocks: hits listed after "F n" happen in frame n+1): the shell 6168 hits Zebra 6145 in frame
  2587 and its CreateProjectileOnExhaustPierce Explosion 6177 (gap 3, max 5; Collide @0xca4050 only
  Emits) exists from 2587 in both. In frame 2587 the machine gun pops the Zebra into 6145 + copies
  6193/6201/6209. In frame 2588 the game's Explosion hits only 6145; the copies at 2589. The clone's
  hits all three at 2588: the copies made in 2587's collision pass are already in its grid at 2588's
  pass (their first move comes first), the game's aren't. Projectile positions 1 ulp off from rt
  203/230 (l03/l10).
- (2026-11-22) Brickell l20 exact (pending/brickell), l10 bloons exact: RotateToTargetAttackOffset.GetOrigin
  is the attack transform (ATE recorder line: tower + offsetX/offsetY turned by the tower's rotation on a
  ChurchillBaseRotation tower, offsetZ / tan60 down, `offset_z` exported) raised 10 in display space;
  mermonkey (no base rotation) keeps the unturned offset. Pat l03 + l20 exact (pending/pat). Open:
  brickell_l03 rt 1107: after the base's no-bloon pause (from 866) the clone resumes toward the pistol's
  rt-929 aim (44.86); the game waits for the next throw (1112). SetRotation (@0x180ddb500) makes the
  transform ignore its parent's rotation for ignoreParentRotationFrames (Brickell 2 s) after a throw;
  Process (@0x180ddb390) then clears it (or, alwaysIgnoreParentRotation, RotateToStartingPoint each
  frame): the turret's angle the base reads is probably the local one riding the base again. `DBGBASE`.
- (2026-11-22) Brickell l03 exact (brickell 2/2): ChurchillBaseRotation.Process (@0x180d07d20) pauses with
  rotateToTarget cleared and, unpaused (GetGlobalBest within 99999), reads the turret display's rotation;
  the pistol's aim counts only for ignoreParentRotationFrames after its throw (`offset_aim_until`, exported
  `offset_ignore`), then the turret reads the base's own angle. Open: brickell_l10 rt 1009, a sea mine's
  start x 1 ulp off (-15.368752 vs game -15.3687525): plain f32 c*x - s*y with correctly rounded sin / cos
  gives the game's value, so the clone's sin or cos of 32.46 deg is an ulp off here (or its angle input).
- (2026-11-23) brickell_l10 exact (brickell 3/3): not trig. The tower's rotation itself was an ulp off
  (-32.457542 vs -32.45754) from the pistol aim at rt 680. RotateToTargetAttackOffset.GetOrigin reads
  the attack's TransformBehavior position, which UpdatePositionFromParent (VERIFIED-DECOMP @0x18103ae90)
  builds as (parent y - offsetZ / tan60, Vector3.AdjustHeightInCameraSpace) + the turned offset, then
  raises 10 in display space. `offset_origin` does it in that order (the old single (offsetZ + 10) /
  tan60 add was a float step off).
- (2026-11-23) Churchill l03 + l20 exact (pending/churchill 2/2), l10 to 2 frames (rt 2588, the
  copies-in-grid question above):
  - A ChurchillBaseRotation turret's angle is always the base's plus (aim - base): ApplyRotation
    (VERIFIED-DECOMP @0x180dd7930) stores parentRotationOffset = aim - the tower's rotation, then
    UpdatePositionFromParent makes the rotation parent + offset. Now composed at every turret write
    (rotate-always tracking both sites, the throw start, the broadside release, and the release
    grot even with a broadside): churchill_l03 rt 203, eject and direction along 60.21595 from the
    aim 60.215946.
  - CreateProjectileOnExhaustPierce.Collide (VERIFIED-DECOMP @0x180ca4050): with destroyProjectile
    (+0x4c) the shot Expires (vtable slot 109) once creationCount reaches count (exported
    `destroy_at_count`; 41 contacts have it). Churchill's shell is gone with its third explosion
    (l03 rt 393).

- (2026-11-23) Adora l20 exact (adora 3/3): AdoraEmission.GetDirection (VERIFIED-DISASM @0x180c36770)
  is (k x angleBetween + (0 - (count - 1) x (angleBetween x 0.5))) + rotation (`Emission::adora_between`;
  the plain-arc arithmetic was a float step off from rt 103), and a target the bolt finds itself
  (GetTarget Close) carries no collision-circle offset (`seek_off` cleared; rt 1390, a bolt behind a
  BFB turned the wrong way round at -179.8 vs the centre's +179).
- (2026-11-23) New hero recordings (pending/hero_new, 24: benjamin, etienne, psi, geraldo, corvus,
  rosalia, silas, dand x l03_r20 / l10_r40 / l20_r80, Tutorial, ability at 400): 5/24 MATCH as
  recorded. Benjamin's Bloon Trojan has a RandomRateModel (RandomRate.ProjectilesCreated
  VERIFIED-DECOMP @0x180c901a0: lastEmission += (int)(offsetRateFrames x syncedRandom.NextDouble()),
  offsetRateFrames at +0x2c = 120): ported as `Weapon::random_rate`. Benjamin exact (benjamin 3/3) and
  Geraldo exact as recorded (geraldo 3/3) after: RandomTarget.GetTarget (VERIFIED-DECOMP @0x180dd3fb0,
  `Attack::random_target`): with the weapon about to fire, RandomExtensions' pick (@0x1818bc470,
  reservoir sampling: item i taken when syncedRandom Next(i) is 0, the last such) over
  Attack.GetVisibleTargets with the attack's filters (a StripChildren-marked bloon is out), in segment
  order from the exit back, list order within one (rt 2208: Next(1)..Next(18); rt 2873: the 29th of 48).
  Removed the `seek_launch` rule (a seeking shot without RotateToTarget launched at its target): TrackTarget
  sets no launch direction; tack_500's meteor leaves at its MOAB through SingleEmmisionTowardsTarget, and
  the Trojan leaves along the tower's 0 and turns on its first look (rt 2520).
  Corvus is barely built: the game runs three attacks (AT 392 0/1/2) and his Spirit sub-tower (tower
  477, two weapons, from rt 1), the export has two attacks and no Spirit.
  Psi (not ported; psi_l03 rt 126: Black 467 held at distance 232.66 from its hit to its pop, BZ z 20):
  - PsiEffect.Collide (VERIFIED-DECOMP @0x180cd3850): frames = PsiEffectModel.
    GetFramesUntilBloonCompletelyPopped (@0x1811f6d70) = min(maxDurationFrames, (int)(BloonDegradeStepper.
    GetCurrentTotalHealthPrecise / ((1 / tickRate) x (damagePerTick - superCeramicPenalty if the bloon has
    tag 0x20000)) x 60.0)); the weapon's PsiLimitProjectile.SetCanFireAt(roundTime + frames (+ a value
    from projectile+0x60 -> +0x1e0 +0xa0 unless its +0x21 flag)), only ever raised; FilterEmission
    (@0x180c8fb70) lets the weapon fire only once canFireAt <= roundTime. Then Bloon.RemoveAllMutators and
    the PsiBloonMutator (GetMutatorForTower @0x1811f6e80, cached per tower id) for `frames`.
  - PsiBloonMutator.Mutate (@0x1811f6910): adds PsiBloonBehaviorModel to the bloon model, sets
    isInvulnerable (+0x8f), calls a model setter (0x181152f40(model, 0, 0): probably speed 0), overlay.
  - PsiBloonBehavior (Initialise @0x181004ed0, addedAt = roundTime; OnBloonDamaged hook; Process /
    UpdateTremble @0x181005920 / 0x181005930: display tremble; OnBloonDegrade @0x1810050b0) - where the
    damagePerTick every tickRate is dealt is still to find (not in Process).
  - Model (level 3): damagePerTick 1, tickRate 0.15 (0.2 on level 1), maxDuration 15, tremble 24 /
    0.4-1.6 / 300-900 frames.
  - (2026-11-23) PORTED (`Proj::psi`, `Weapon::psi_limit`, `Bloon::psi`, per-weapon
    `WeaponState::psi_can_fire`, `Projectile::weapon_slot`): total health = health - maxHealth +
    BloonDegradeStepper.GetTotalHealthForBloonModel (VERIFIED-DECOMP @0x180fc7ee0: maxHealth + per
    SpawnChildren its FIRST child's total, once: Black 6, Yellow 4); frames = (int)(total / ((1 /
    tickRate) x damagePerTick) x 60) capped; canFireAt = roundTime + Weapon.rateFrames (Projectile
    +0x1e0 is its Weapon, +0xa0 rateFrames) + frames; the bloon held (speed 0), invulnerable, its
    mutators removed, and PsiBloonBehavior.OnDestroy (@0x181005390) at frames - 1 after the hit
    (STAND-IN offset, fits every hold in psi_l03) does Bloon.Damage(ceil(total)) distributed: every layer
    pops (+11 cash for a Black). psi_l03 throws match to rt 696, where the gate is one frame earlier
    than the formula after the held Black had been stunned by Psychic Blast (OPEN). psi_l10: its second
    attack (Attack2, TargetEliteTargetting) has its own PsiLimitProjectile (now per weapon). psi_l20 rt
    490: a ZOMG one step off in distance (some slow, not looked at).
    Also ported: a held bloon is invulnerable for targeting and collisions (Bloon.get_IsInvulnerable
    @0x180fb8bc0, vtable slot 100, checked by Targetting.GetTargets / Target.IsValid /
    Projectile.IsCollisionValid): psi_l10's second attack waits (rt 1869); the hold stops the bloon
    from the frame after the hit (it moves once more: psi_l03 rt 126, psi_l10 rt 1956); Psi 10+'s
    projectileOnBloonDestroy (DestructiveResonance) emitted at the bloon before the end-of-hold Damage.
    psi_l10 now to rt 1956 (OPEN: the BaseProjectileSplash made on contact with held Pink 565 at 1954
    "hits" 565 each frame for no pierce and takes copy 588 only at 1956, the clone at 1955, though 588 is
    within 6 + 8 both frames).
  DanDMonke: exact to rt 400 (dand_l03), where the Transform ability's CreateProjectileOnAbilityActivate
  (LightningSpawner: AgeModel 3 s + CreateProjectileOnInterval 30 frames, range 30, onlyIfHasTarget)
  wasn't exported: the exporter kept only chance >= 1. Activate (VERIFIED-DECOMP @0x180e1f640): chance > 0
  draws syncedRandom.NextDouble() and fires only when it is >= 1 - chance; chance 0 fires with no draw
  (so chance 1 still draws). Now exported with `act_chance` / `follow_tower` (Process @0x180e1fbb0 keeps
  the spawned projectiles on the tower when followTower; not ported, the hero doesn't move).
  Still open for DanDMonke (dand_l03 rt 403): the same ability has a MorphTowerModel (mutateSelf,
  towerModel "MasquedMacaque 3", morphDelay 3 s, lifespan -1, saveMutator) the export skips (only
  mutateAll is exported). MorphTower.Activate (@0x180e3e900) PauseTower()s and sets morphDelayStartTime;
  Process (@0x180e412e0) calls FinishActivation (@0x180e3f240) once morphDelayFrames (+0xb4) have passed
  (the self morph: a mutator with towerModel for lifespan +0xac). The game's DanD doesn't fire from rt 400
  (weapon 0 next at 1376); the clone fires at 403.
  (2026-11-23) PORTED (`Ability::morph_self`, `Tower::morph_wait`): the tower's attacks paused from
  Activate, FinishActivation after this frame's attacks once morphDelayFrames have passed (first throw
  at 581 in dand_l20), the morph for good (lifespan -1), AlternateProjectile counts restarting (new
  behaviour objects; rt 1436). dand_l03 weapons now all match; first difference rt 1498: the morphed
  sword's 4th-throw BasePlusLightning (CreateProjectileOnExhaustFraction fraction 0: Lightning + sword
  on its first Process) makes a LightningProj with no Target. Lightning.Process (@0x180cc84d0) starts
  with hitTarget off and currentDelayFrames 0, so its first Process searches (now ported: a Target-less
  lightning searches instead of being dropped). OPEN: the game takes only Blue 758 (240.99, LG "1 3"),
  the clone's search takes 3 and the least progressed first (215.27): the TargetType static the search
  uses without targetLast (+0xa8: random by the struct layout?) and whether this first search hits in
  the same frame (LG and H both in the rt-1497 block) need the decompile of the GetTargets call.
  TargetType's statics (field_offsets.json): none 0, first 0x18, last 0x30, close 0x48, far 0x60,
  strong 0x78, strongExceptMoab 0x90, random 0xa8, any 0xc0. So Lightning.Process passes Random
  without targetLast and Last with it (the clone's lightning comments call both Last; druid matches
  with that, so Random's GetTargets order must coincide there). The game's search here skipped a Yellow
  16.3 away (215.27) and took only Blue 758: check BloonManager.GetTargets for Random (and the
  Lightning BloonFilter / HaveAlreadyCollidedWithBloonInLineage @0x180cc80a0) before porting.
  Silas (not ported): EmitFromSharedTowersModel emission, SilasTrackTargetModel (rotation 9, speeds
  20-600, acceleration 10, lifespan 2.5, spawnMarker, projectileWaitTime 0.5: silas_l03 shows a shot
  sitting on its bloon, hitting it every frame), SilasApplyRimeModel (Rime slow x0.5 for all layers,
  x0.95 on MOABs; a Rimed bloon hit again freezes for freezeLayers 3, 150 frames, plus an Explosion).
  (2026-11-23) SilasTrackTarget decoded (VERIFIED-DECOMP; silas_l03 shot 457 made at rt 10):
  - OnEmit (@0x180cdc750): movingToStartingPosition, movementDirection = the shot's Direction,
    currentVelocity = model +0x38 (minimumSpeed / 60), accelerating.
  - Process (@0x180cdc970) 1st: endWaitingAt = roundTime + (int)(projectileWaitTime x 60) (0.5 s: the
    shot sits at its eject (spawnMarker) from 11 to 42), waitingToAttack, movementDirection =
    Normalized2D(Target.Position - Position) (z 0). Waiting: until roundTime >= endWaitingAt, then
    Projectile +0x1a4 = true (collisions on from then: none while waiting) and accelerating; return.
    After: Target bloon destroyed, Projectile.FilterBloon false (e.g. already collided) or (model +0x44
    off) Map.IsTargetLineClear false -> Target cleared; first time a random sound (display); then
    UpdateVelocity (@0x180cdd060): velocity +- acceleration (+0x48 frames) clamped to [+0x38, +0x40];
    UpdateRotation (@0x180cdcd40): Target valid -> movementDirection = Normalize3D(Target.Position -
    Position) (bloons at z 20 on Tutorial: D (-0.311, 0.541, 0.782) at rt 43), Direction set, rotation =
    Vector2.get_Rotation; Position += movementDirection x velocity; Expire once lifespanFrames (+0x50)
    <= roundTime - Projectile +0xb4 (creation time). Steps 0.5, 0.667, ... (20/60 + 10/60 per frame).
  - After its first hit the bloon is in collidedWith, so FilterBloon clears the Target and the shot
    flies on along its last direction (D constant from rt 44).
  - SilasApplyRime.Collide (@0x180cdb8c0, collisionPass 1): reads the bloon's rime mutator
    (rimeMutationId) / a freeze by key; no Rime yet -> AddMutatorForNumLayers(rime mutator, all
    layers); Rimed -> freeze lifespan (model getter @0x1811fccf0, freezeModifierForTagsModels scale it
    per tag) and AddMutatorForNumLayers(freeze mutator, freezeLayers); then the explosion
    (+0xb8 explosionProjectileModel) through its emission. To port next.
  (2026-11-23, later) Silas PORTED (Game::silas_step, silas_rime_hit, effect_type_bonus): silas_l03_r20
  now matches to rt 468 (was rt 96); l10 / l20 not looked at yet. Verified:
  - Collide order (decomp): not rimed -> Rime only; rimed, not frozen -> freeze (+ Rime again); rimed
    and frozen ("Freeze" keyed mutator) -> the explosion first, then the freeze. Runs after the damage
    on what the hit bloon is now (one the damage destroyed: only a Rime, rt 463); the freeze cascades to
    the copies the hit made (rt 95's 487, no M add of its own). "Rimed" is from before the hit.
  - Rime's IncreaseDamageFromType (GetModifiedDamage @0x180ff8630): + amount (1 at levels 1-17, 5 from
    18) when the hit's immuneBloonPropertiesOriginal (useOriginalType) is a listed type's
    (Cold 5 / Frigid 12 / Shatter 1 / Glacier 4); Silas's shot is Frigid, so its 0 damage pops a rimed
    bloon. One per mutator id (a re-added slow is a 2nd TimedMutator; only the first applies). Proj
    keeps `immune_orig` when a buff's mask strips `immune`. Armour not modelled.
  - H lines with unchanged pierce are not collisions (lineage already hit).
  - Homing: Target.Position by creation order (a newer bloon's frame-start spot, an older one's moved
    spot), FilterBloon = hit_by (lineage; not ids against layer ids); ...Frames = speed x (1/60f) in
    f32 (600 -> 10.000001; rt 287 one ulp).
  DONE: silas_l03_r20 MATCHES. Its rt 468 / 473 was Frostbite (the ability at frame 400):
  MutateProjectileOnAbility adds DetonateEffectModel (effectMutationIds "Freeze",
  damagePerSecondRemaining 10) to BaseProjectile for 480 frames; DetonateEffect.Collide (@0x180cb8d70,
  pass 0 after the DamageModel): a "Freeze" timed mutator's frames left / 60 x 10 through Bloon.Damage,
  then the mutator removed. Bloon.ExecuteDamageTask (@0x180fb29a0) rounds a fraction with a synced
  NextDouble (+1 when draw <= fraction; any fraction > float.Epsilon draws): `Game::round_damage`
  (found with the recorder's "rstack" on a re-recording, pending/hero_new/../silas_l03_rstack).
  OPEN P-DMGROUND: the main hit still uses .round(); round_damage there drops druid to 32/35 and
  mermonkey to 34/35 (the clone's damage has fractions the game's doesn't there): find those.
  DONE (2026-11-23): silas_l10_r40 MATCHES. Fixes: ArriveAtTarget with timeToTake and altSpeed 0
  arrives on its first Process (the Ice Wall; was skipped); a TargetTrack with
  onlyTargetPathsWithBloons on a setup-placed tower shuffles twice before frame 1 (Initialise
  subscribes OnRoundSet -> GeneratePoints; towers with Obyn's ability "twice" rule exempt, INFERRED
  the same thing); SlowBloonsZoneModel's inclusive FilterWithTagsModel excludes its tags (Silas's
  SlowAura skips White / Moabs / Zebra); Rime slow per MOAB class (mult_by_class); Silas shots'
  Target.Position adds the aimed collision circle (seek_off); SilasApplyRime freezes MOABs too (no
  canFreezeMoabs test in Collide; without it the mutator holds nothing: a x1 slow under the freeze
  id), the freeze's copies get it never depleted (u32::MAX layers); FrozenCascade ported (Activate
  @0x180e34270: the tower itself then IceMonkey / Skywarden by baseId, by distance, max 10;
  Process @0x180e348b0 the frame after: radius = frames x timeScale); FrozenBurial ported
  (GeneratePositions @0x180e33470: every (spacing % 7)-th segment, farthest first; Process
  @0x180e33d60: a wall every timePerIcewall + 1 frames from activation + delay + 1, nearest first).
  silas_l20_r80 MATCHES as well: Silas 3/3 DONE.
  (2026-11-23) dand_l20_r80 (bloons already exact; positions): now weapons-exact and positions to
  rt 650 (was 400). SingleEmissionAtTrackExitModel ported (Emit @0x180c4c320: one shot per position,
  each path's leakDist - distanceFromEdge along it; Magic Barrier / Quick Thinking at 1068.22 on
  Tutorial); ability support zones with oneShotInRange (Battlecry's rate) mutate in Activate like
  Call to Arms (`instant`: the x1.2 lands with the Transform turbo, one Net Trap reshuffle);
  HYPOTHESIS P-MORPHONESHOT: such one-shot supports are dropped when MorphTower finishes (the
  Macaque's weapon at 34 frames = 45 x 0.75, not 41); trace MorphTower.FinishActivation
  (@0x180e3f240; it RemoveMutator's at line ~155 and calls MorphTowerModel.UpdateMutatorAndSaveAbilityData)
  to verify. The OnRoundSet double shuffle only for lists made in frame 1 (the morph's are made
  later). Then: several AlternateProjectileModels on one weapon (26 DanD weapons; `alternates`):
  GetAnimation (@0x180c690c0) counts each, wrapping past interval; GetProjectile (@0x180c69510) in
  behaviour order gives its own at its interval unless another at its interval has a higher priority
  (then its count steps back one); canCollideWithBloons false exported as no_hit; a projectile with
  neither TravelStrait nor AgeModel and only fraction-0 exhausts lives for good (the Macaque's
  BasePlusLightning, every 3rd throw, from rt 648 to the end). dand_l20 positions now differ in 348
  frames, first rt 651 (a game shot at (-144.6, -22.9)).
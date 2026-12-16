# Bosses

What the game does, what's exported, and what the runtime needs. Status (2026-12-08, branch
claude/bosses-451da6): boss games simulate in `renderer/src/game/bosses.rs` (Bloonarius fully, the shared
framework for every family); `boss_bloonarius_dart_204` matches except the boss-aim projectile offset;
"## 2026-12-08" below has what runs and the list of what's left.

## What's exported

`tools/assets/export_bosses.py`, in setup's `bloon_models` step:

- `game/bosses.json`: all 60 tiers, by bloon id (`Bloonarius1`, `BloonariusElite1`...): family, elite, tier,
  model, health, speed, radius and `behaviors`. Each behaviour keeps the game's type and field names; asset
  GUIDs become prefab and clip names.
- `models/bosses/<prefab>`: skinned models with their clips and particle attach points. `game.json`'s bloon
  `model` stays empty for bosses, because `model3d()` only accepts prefabs with "3D" in the name; use
  `bosses.json` instead. `attach.bin` is stored as `attach.bin.zst` because it's most of their size.
- `ui/prefabs/BossUI-RushUi.json`: the HUD, script `Races.BossUI`: health bar, armour bars, skulls, immunity
  icons and timers. Its methods show what it needs: `ShowSkulls`, `UpdateHealthAndShield`, `UpdateHeat`,
  `UpdateTail`, `UpdateLychRegrow`, `BossPenaltyTimerUpdate`.

## The manager

From `Track.BossBloonManager` (decompile with `tools/il2cpp/decompile.py`):

| Method | What it does |
|---|---|
| `Init` | `spawnRounds` comes from the simulation (`+0x1f8`), a per-tier list of round indices, set from `InGame.BossGameData` |
| `OnRoundStart(round)` | With no current boss, a tier whose spawn round is this round spawns: bloon id is the boss name, "Elite" if elite, then tier + 1 |
| `SpawnBoss` | The same id lookup, at `SpawnDistance` |
| `get_SpawnDistance` | The map's override (`+0xc4`) unless it's the unset value |
| `GetTierFromCurrentRound` | The first tier whose spawn round is at or after the current round, skipping `-1` |
| `GetBossMustBeDefeatedByRound` | The next tier's spawn round - 1; after the last tier, its spawn round + 19 |
| `BloonLeaked` | If the current boss leaks, lives go to 0 |
| `OnRoundEnd` | Stops the penalty timer, and checks the must-be-defeated round |
| `PauseCashAbilities`, `UnpauseCashAbilites` | Cash abilities stop during a fight |

## How a boss works

A boss is a bloon with behaviours that fire named actions. A trigger lists `actionIds`, and **each time it
fires, all of them run**: a percentage isn't paired with one action. So at each of Bloonarius's 75%, 50% and
25%, its spew animation and both bloon spawns run.

`HealthPercentTrigger.Damage` only acts on a new `lowestHealth`, so healing can't fire a threshold twice. A
threshold fires when it's below the previous lowest fraction and the new one is at or below it, and
`currentSkull` becomes its index + 1. With `repeatFirst` it fires once per whole step of the first value between
the health before and after the hit, as in Bloonarius's bleed every 1%. `Damage` doesn't read
`preventFallthrough`, so that's handled elsewhere.

`renderer/src/boss_logic.rs` has the schedule and `BossScript`, with tests, but `Game` doesn't call it yet. Hooking
it up: make a `BossScript` when a boss spawns, call `damage` on each hit and `tick` each frame, and carry out the
`Effect`s it returns. Timers fire every `interval x 60` frames, and `WaitForSeconds` holds its chained actions
until its delay passes.

## The families

Standard tier health and speed, with what's special beyond the shared behaviours:

| Family | Tiers 1 to 5 health | Speed | Needs |
|---|---|---|---|
| Bloonarius | 20k, 75k, 350k, 750k, 3M | 1.25 to 1.5 | `SpawnBloonsActionModel`, with spew and bleed curves |
| Lych | 14k, 52.5k, 220k, 525k, 2.1M | 2.0 to 2.2 | `LychBossSuperScriptModel`, `AbsorbTowerBuffsActionModel`, `HealSelfActionModel`, `LychTombstoneSpawnActionModel`, `SellTriggerModel`, `WorthReductionModel`, `RemoveAllMutatorsActionModel` |
| Vortex | 20k, 62.8k, 294k, 628k, 2.51M | 3.6 to 4.2 | `StunTowersInRadiusActionModel`, `DestroyProjectilesInRadiusActionModel`, `ReflectProjectilesInRadiusActionModel`, `BuffBloonSpeedModel` |
| Dreadbloon | 7.5k, 25k, 120k, 260k, 1M | 1.25 to 1.6 | `GenerateArmourActionModel`, `SpawnBloonsUntilArmourBreaksActionModel`, `DamageReductionModel`, `ApplyTowerSetImmunityModel` |
| Phayze | 9.5k, 35k, 160k, 350k, 1.45M | 0.8 | `PhayzeBehaviorModel`, `PhayzeTimerActionModel`, `DashForwardsActionModel`, `GenerateShieldActionModel`, `RedirectBloonSpawnActionModel`, `ThrowBloonsActionModel` |
| Blastapopoulos | 17.5k, 65k, 300k, 650k, 3M | 1.0 to 1.25 | `OverheatTriggerModel`, `AddHeatActionModel`, `FireballActionModel`, `CreatePropsOnBloonActionModel`, `RangeReductionZoneModel`, `AbilityCooldownZoneModel`, `RemoveAllDotActionModel` |

Shared by all: `HealthPercentTriggerModel`, `PlayAnimTriggerActionModel`, `CreateSoundOnActionModel`,
`SpawnDeathAnimModel`, `AnimDamageStateModel`, `DistributeCashModel`, `BadImmunityModel`,
`SetSpeedPercentActionModel`, `SetInvulnerableActionModel`. Most also use `TimeTriggerModel` and
`WaitForSecondsActionModel`.

## How each family plays

From `game/bosses.json` (tier 1 numbers; higher tiers scale them) and the decompiled behaviours. Read a tier's
`behaviors` for exact values.

**Damage cap.** With `preventFallthrough` (Lych, Dreadbloon, Phayze, Blastapopoulos, Vortex),
`HealthPercentTrigger.GetModifiedDamage` limits a hit that would cross a threshold, so one big hit can't skip a
skull. Bloonarius doesn't have it, so its skulls can be skipped together, as `HealthTrigger::damage` allows.
`BossScript` doesn't apply this cap yet: `GetModifiedDamage` runs before damage lands, and its exact result needs
one more read.

**Bloonarius.** Skulls at 75, 50 and 25%: a spew animation (2.5 s pause) with two spawns, Ceramics ahead of it and
Greens along the track, becoming BADs and Rainbows by tier 5. A second trigger bleeds a few bloons every 1% of health.
`SpawnBloonsAction.SpawnBloon` picks positions from `spawnDistAhead`, or randomly between `spawnTrackMin` and
`spawnTrackMax` of the path, using the game's `BufferedRandom`, so it affects seeded replays.

**Vortex.** Skulls at 75, 50 and 25%: goes invulnerable for 0.5 s, stuns towers in radius 60 (16 s at tier 1, 27 s at
tier 5, and blocks selling them), knocks itself back 100 units, destroys and reflects projectiles. Every 5 s it
destroys projectiles again. Nearby bloons get a 2.5x speed boost (`BuffBloonSpeedModel`, radius 40).

**Dreadbloon.** Skulls at 75, 50 and 25%: regrows armour (3,750 at tier 1, 500,000 at tier 5) that slows it to 30% and
only some tags can break, changes which tower sets it's immune to (four phases), and spawns rock bloons every 4 s
until the armour breaks. Needs a separate armour health layer, which the HUD's armour bars show.

**Phayze.** Skulls at 75, 50 and 25%: stops, goes invulnerable, makes a shield of 2,375 and redirects bloon spawns to
a portal, then 2 s later dashes forward and drops invulnerability. Every 24 s it alternates timer effects for 12 s,
and throws bloons, adding camo. `PhayzeBehaviorModel` also removes camo detection from towers and speeds it up
while shielded.

**Blastapopoulos.** Skulls at 80, 60, 40 and 20%: pauses, goes invulnerable, throws a fireball (stuns towers, leaves a
magma pool) and adds 25% heat, then 2 s later makes a ring of 6 rocks and moves on. A heat meter (`OverheatTrigger`,
max 1,750 at tier 1) rises from damage and hits it's immune to, and falls over time, faster when idle or from ice.
Full heat burns up projectiles, stuns towers and adds ability cooldown for 20 s. Every 2 s it removes damage over time.
Towers near it lose 8% range and abilities cool down 10% slower.

**Lych.** No skulls from health. `LychBossSuperScriptModel` runs three timers: every 12 s it drains tower buffs in
radius 100 and freezes those towers for 5 s, every 9 s it regrows (heals 1.5%, can also raise its skull count), and
every 18 s it drops a tombstone. It also spawns Mini Lych souls, removes most mutators, slows and speeds itself,
reacts to towers being sold, and makes its pops worth 35%. It reaches into towers the most, so it should come last.

## Suggested order

1. A boss spawning at its round: model, spawn and death animations, damage states, health bar, leak = defeat,
   no children on pop, and the event's rules from the rules screen.
2. The trigger and action framework, with Bloonarius as the test: it only needs health triggers and bloon
   spawns. Spawned bloons need the game's positions (`spawnDistAhead`, `spawnTrackMin` and `spawnTrackMax`).
3. Dreadbloon, then Blastapopoulos, Vortex, Phayze and Lych, whose scripts reach furthest into towers.

Each needs its own recording before it counts as matching, as towers do.

## In the clone (2026-11-28): Bloonarius tier 1, bloon-exact

pending/boss/boss_bloonarius_dart_204: 3600 frames, bloon frames 0, list order 0, weapons same; only
projectile positions differ (from rt 358, see Open). What `Game` does (`BossGame`, harness `# boss`):

- Spawn: BossBloonManager.OnRoundStart / SpawnBoss (@0x180f4ac50 / @0x180f4b920): at round start, before
  the round's emissions, at the path's spawnDist + 40 (bossSpawnDistanceOverride unset: 40, also
  BossGameData's default). Spawn round -1 (Spawner.Emit(model, -1, ...)).
- Entrance (SpawnDeathAnim, spawnAnimLength 3 s): offTrackCount for 180 frames (`Bloon::boss_off`),
  not moved until rt 182, hits land (pierce spent) for no damage until 180; not a target (visible_spot
  and the off-track target pass skip it).
- Health triggers (boss_logic::HealthTrigger) on each hit; SpawnBloonsAction (PerformAction /
  Process / SpawnBloon @0x180fda490 / @0x180fda5f0 / @0x180fda6e0): spawnTimes now -
  (int)(i x spawnOverTime x -60) + 1; at a due time, on the boss's path at a synced NextDouble x (max -
  min) x (MaxDistUntilSpawn + MaxDistUntilLeak) + min x the same (Tutorial: -183.6 + 1077.22),
  redrawn while past MaxDistUntilLeak x max; the spawn copies the boss's spawnRound (-1).
- A spawn flies from the boss + its curve's offset at 0 (game/anim_curves.json, below) to its track
  spot, Lerp over animationLength (90 frames), off-track and invulnerable; on the track at frame 90,
  moving from 91. animIndex cycles the action's animCurveIds.
- Rounds: a boss (spawnRound -1) doesn't hold a round open; with a boss out the round still ends in
  Spawner.CheckForRoundEnd (VERIFIED-DECOMP 58.2 @0x1812b1a70: IsRoundOver -> Simulation.RoundEnd,
  currentRound = the first active round or spawnedRound + 1, then FactoryFactory.Flush + FlushProcessList),
  and the next round is sent after it (Simulate -> BossBloonManager.AutoStartNextRound @0x181289630:
  !gameWon, !gameLost, !checkForVictory, CanSendNextRound = !Spawner.AreRoundsActive, gameStarted; then
  Spawner.StartRound). P-BOSSROUNDFLUSH (`RRBTD6_NO_BOSSROUNDFLUSH`): the path lists flush at that round
  end too (gaps_boss: vortex_bananafarm_005 rt 2046, dreadbloon_bomb_050 rt 918, bloonarius_spike_005
  rt 223; the game's round goes 39 -> 40 there). The older boss recordings (x_boss_*_long,
  x_boss_bloonarius_leak, pending/boss dart_204 / super_300) are not evidence for this: every boss-out
  round end in them has a missing recorder frame just before it (vortex_long rt 195, dart_204 rt 897,
  dreadbloon_long rt 238 / 3150 / 3946, ...) and the round stays 39 all run, i.e. the game's frame was
  aborted inside RoundEnd after the bonus (no currentRound update, no flush). x_boss_dreadbloon_long
  (rt 3947) and x_boss_bloonarius_leak (rt 7620) differ in list order only for that reason. The harness
  auto-starts ignoring spawnRound -1 bloons.

Open: rt 358, the Dart's first throw at the boss leaves at rotation 26.427 in the game, 26.494 in the
clone (Target at the boss's centre, z 180, ATP (-105.95, -22.9)); the 75 / 50 / 25 % skull actions (spew
animation 2.5 s pause, Ceramic StrongSpawn with spawnDistAhead 45), the damage cap, other families,
elite, the boss HUD, the player game's boss events (rules screen, BossGameData), defeat / leak.
Next recordings: a stronger tower set so Bloonarius reaches 75 % in 3600 frames; each family.

## 2026-12-08: what runs (58.1, `renderer/src/game/bosses.rs`)

Decompiles for every boss behaviour type are in `research/dumps/decomp/<Type>/` (58.1 addresses are the
0x1812.../0x1813... ones; the 0x180f... files are 58.0). Clocks: `Simulation.time` (+0x30) and
`roundTime` (+0x38) both run every frame while a boss is out; the clone uses `round_clock` for both.

| Rule | Source | Switch |
|---|---|---|
| Entrance: `SpawnDeathAnim.OnSpawn` sets `Bloon.set_IsInvulnerable` (vtable slot 101) and offTrackCount for (int)(3 x 60) + 1 frames; an invulnerable bloon is no valid collision (no pierce spent), so hits only count from rt 181 | @0x181369050, `get_IsInvulnerable` @0x1812fcd90; super_300 rt 78-181 | `RRBTD6_NO_BOSSINVCOLL` |
| Skull `PlayAnimTriggerAction`: a `PauseMovementMutator` ("PauseMovement", model speed 0) for (int)(pause x 60) frames | @0x1813198c0, Mutate @0x181318c60; super_300 rt 3186 (PauseMovement:149, still 150 frames) | `RRBTD6_NO_BOSSPAUSE` |
| `TimeTrigger` (fires when lastActivatedAt - (int)(interval x -60) <= roundTime; triggerImmediately starts lastActivatedAt at (int)(interval x -60); paused: shifts; not while the boss IsInvulnerable), `WaitForSecondsAction` | @0x18137e660 / @0x18137e560, @0x1813396a0 / @0x1813396e0 | `RRBTD6_NO_BOSSTIMERS` |
| `SetInvulnerableAction`: InvulnerableMutator -> model isInvulnerable (no damage, no valid collision) | @0x18131f3b0, @0x18135a370 | `RRBTD6_NO_BOSSINVULN` |
| `SetSpeedPercentAction`: revert removes "SetSpeedPercent"; time or distance 0: percent for ever; else (distance / time) / speed for (int)(time x 60) frames (Vortex's knockback) | @0x1813364e0, SpeedPercentMutator.Mutate @0x1814d3950 | `RRBTD6_NO_BOSSSPEED` |
| A spawn's lowestLayerNumber = 0: `DistributeCash.PostDegrade` pays nothing for it | SpawnBloon @0x1813369a0, @0x18132eca0; dart_204 rt 722 | `RRBTD6_NO_BOSSSPAWNCASH` |
| A round's own bloons gone with the boss out: the round's end work runs (bonus 100 + round; its flush: P-BOSSROUNDFLUSH below). P-BOSSROUNDEND (Spawner.CheckForRoundEnd -> RoundEnd) | dart_204 rt 898 (+140), super_300 rt 272 / 3148 (+141 / +142) | `RRBTD6_NO_BOSSROUNDEND` |
| The boss-out round end flushes the path lists (Spawner.CheckForRoundEnd, VERIFIED-DECOMP 58.2 @0x1812b1a70). P-BOSSROUNDFLUSH | gaps_boss vortex_bananafarm_005 rt 2046, dreadbloon_bomb_050 rt 918, bloonarius_spike_005 rt 223 (+63 gaps_boss matches) | `RRBTD6_NO_BOSSROUNDFLUSH` |
| DestroyProjectilesInRadius expires each shot it takes (vtable 0x808 = slot 109 = Projectile.Expire @0x180fb1d20: Expired(false), Exhausted), so its expire / exhaust children are made where it was; from a collision pass (main or instant) at the next sweep (INFERRED). P-BOSSDESTROYEXPIRE | PerformAction @0x18130e260; gaps_boss vortex_bomb_005 rt 300 (eight shells leave eight pierce-24 blasts) | `RRBTD6_NO_BOSSDESTROYEXPIRE` |
| HYPOTHESIS: run from the boss's own Process (TimeTrigger), a shot made after the boss hasn't moved this frame: tested and expired at `prev`. P-BOSSDESTROYUNMOVED | gaps_boss vortex_dart_500 rt 300 (Ultra-Juggernaut balls one move short), vortex_bomb_005 rt 600 | `RRBTD6_NO_BOSSDESTROYUNMOVED` |
| Leak: the current boss leaking sets gameLost and `SetHealth(0)` (game over) | BloonLeaked @0x18128ebf0 | `RRBTD6_NO_BOSSLEAK` |
| Aim order (harness): towers aim at the boss where it is when their Attack runs (`Target.GetPosition`, live Position); the boss is made after the towers, so it moves after they aim. The harness made the boss before setting the clock, so it read as older; it now gets the first step's stamp | RotateToTarget.ApplyRotation @0x181111150; super_300 rt 266 / dart_204 rt 358 | `RRBTD6_NO_BOSSBORN` |
| `HealthPercentTrigger.GetModifiedDamage` with preventFallthrough (Vortex, Dreadbloon, Phayze, Blastapopoulos): a hit crossing the next skull is cut to Math.Max(1, health - (int)(max x p)); repeating: k from 1/p - 1 down | VERIFIED-DISASM 58.2 @0x1813522e0 (same code as the 58.1 decompile @0x1813582a0; constants 1.0 / -1.0) | `RRBTD6_NO_BOSSFALLTHROUGH` |
| Blastapopoulos `RangeReductionZone`: every tower (ZoneRange 99999) gets RangeMutator(rangeMultiplier) while the boss is out (tower range, attack ranges without fixedRange, TravelStrait lifespans; not a BeastHandler) | VERIFIED-DECOMP 58.2 AddDebuff @0x18135fce0, RangeMutator.Mutate @0x1814e1290; blastapopoulos_* 7 -> 30/99 | `RRBTD6_NO_BLASTRANGE` |
| The zone reaches the towers from the boss's frame + 3 (P-BLASTZONELATE) | HYPOTHESIS: obyn_l20 rt 1, spike_050 rt 2-3 | `RRBTD6_NO_BLASTZONELATE` |
| `AbilityCooldownZone`: ability cooldown speed + (multiplier) while the boss is out | VERIFIED-DECOMP 58.2 CooldownMutator (first loop only; its second loop's model type not identified) | `RRBTD6_NO_BLASTCOOLDOWN` |
| `RemoveAllDotAction` (TimeTrigger 2 s): removes every DoT effect; if any went, glue slows too | VERIFIED-DECOMP 58.2 RemoveAllDotAction.PerformAction; blastapopoulos_* 30 -> 34/99 (alch_005/050/500, ninja_005) | `RRBTD6_NO_BLASTREMOVEDOT` |
| `OverheatTrigger` heat: a hit no HealthPercentTrigger cut adds damagedHeat (originalImmune & 8: immuneHeat; & 4: -ice); OnImmuneFromHit adds immuneHeat; Process decays after idleDelay, overheats at max; `AddHeatAction` adds heatPercent x max (P-BLASTHEAT). Overheat's PerformHeatActions (tower stun 4 s, OverheatMutator burnup zone, ability cooldown +) not ported yet | VERIFIED-DECOMP 58.2 OverheatTrigger.GetModifiedDamage / Process / OnImmuneFromHit, AddHeatAction @0x181305f40 | `RRBTD6_NO_BLASTHEAT` |
| MOAB-class spawns take moabAnimCurveIds with their own index | SpawnBloon @0x1813369a0 | `RRBTD6_NO_BOSSMOABCURVE` |
| Round limit: a round ending with the boss out at or past GetBossMustBeDefeatedByRound (next tier's spawn round - 1; last tier: spawn + 19) loses the game | OnRoundEnd @0x18128f890, @0x18128ef40 | `RRBTD6_NO_BOSSROUNDLIMIT` |
| Spawn curves (`game/anim_curves.json`, `tools/assets/export_anim_curves.py`: the AnimCurves ScriptableObject in game_data_assets_all, AnimCurve.GetAnimCurveData by id). Offset = Vector3(curvePosX, -curvePosZ, curvePosY), x/y Vector2.Rotate-d by the boss's TransformBehavior.rotation + 180 (game frame); curvePosY is the height. With animateToTrackPosition (spawnTrackMax > 0, the bleeds) the offset at 0 is added to startPos once (Initialise), then the Lerp; without (the spew) the position is startPos + the offset at t = animTimer / animLengthFrames each frame | MoveWithAnimator.Initialise / Process 58.2 @0x1813599b0 / @0x181359cc0; SpawnBloon 58.2 @0x181330ad0 (startRotation: bloon +0xa0 -> +0x60 -> +0x10) | `RRBTD6_NO_BOSSCURVES` |
| AnimationCurve.Evaluate exactly as Unity: clamp outside the keys; per segment the cached cubic, dx = max(0.0001, dt), inv = 1/dx, c0 = (d2 + d1 - dy - dy) x inv² x inv, c1 = (3dy - 2d1 - d2) x inv², Horner from the left key, in f32 in that order (`boss_logic::AnimCurve::evaluate`). Reproduces the spew Ceramic's 90 positions and 48 bleeds' heights (4320 frames) bit for bit; the textbook Hermite and 1/(dx²) forms are an ulp off on some frames | UnityPlayer.dll 58.2: the Evaluate_Injected icall @0x18006d360 -> @0x18057dac0, CalculateCacheData @0x18057e2c0 (VERIFIED-DISASM; found through the icall name table @0x181d2e470 and its parallel function table @0x181d26840) | |
| Spawn flights without animateToTrackPosition (spawnTrackMax <= 0: Bloonarius's spew): after the curve, travelToPath steps speedFrames toward the track point each frame; within 3 x speedFrames the mutator goes (stays put that frame), on the track from the next | MoveWithAnimator.Process 58.2 @0x181359cc0; super_300 Ceramic 49367 (made rt 3205, curve to 3295) | `RRBTD6_NO_BOSSWALK` |
| A flight's last frame keeps t x diff + startPos at t = 1 (not the track point) | MoveWithAnimator.Process; super_300 rt 391 (11.900002) | `RRBTD6_NO_BOSSLERPEND` |
| HUD: BossUI prefab, health bar InnerBar fill, BossHpTxt, tier stars (`renderer/src/boss_hud.rs`) | prefab | |

Recordings: **both match completely** (boss_bloonarius_dart_204 and boss_bloonarius_super_300, all 3600 frames).
They need `local_extracted/game/anim_curves.json` (setup step bloon_models 10 exports it); without it the
spawns fly straight from the boss (super_300 then differs from rt 3188).

Game version: the target moved to **58.2** (Steam buildid 27219645, installed 2026-12-08 17:55; owner's
decision). Decompile files in `research/dumps/decomp/<Type>/`: the 0x1812.../0x1813... names dated before
2026-12-08 17:55 are **58.1**; anything decompiled after that is 58.2 (e.g. BloonLeaked is @0x181289a20 in
58.2); 0x180f... are 58.0. 58.1 citations stay valid: `research/dumps/update/code-diff-58.1-58.2.txt` lists no
boss method under CALLS / GONE / SHAPE (the boss methods show as NEW there: no 58.1 baseline, not compared).
The GetModifiedDamage rule is read from the 58.2 disassembly.

## What's left (exactly)

1. (done: boss animation curves, exported and evaluated as Unity does. Not kept: curvePosY (the height) and
   curveScale, display only; the renderer draws flying spawns at their bloon height.)
2. (done, P-BOSSDEATH, but the victory isn't ported.) **Death**: `SpawnDeathAnim.LayersExhaused` (@0x181368ee0): at 0 health the boss isn't destroyed; offTrackCount++,
   IsInvulnerable, RemoveAllMutators, the "Die" animation, destroyed at endDeathAnimTime = now + (int)(len x 60) + 1
   (Blastapopoulos 5 s, others 3 s); then `BossBloonManager.BloonDestroyed` (@0x18128e860: currentBoss null,
   UnblockRoundEnding, victory when it was the last tier). Not ported: cash / pop counting at the boss's 0 health
   needs a recording of a boss dying (x_boss_* with the T5 towers should kill tier 1).
3. (done: leak, the round limit, and the end round with the boss out: BossBloonManager.OnRoundEnd 58.2 @0x18128a6b0
   loses at Simulation.GetEndRound (@0x180bf2490) too; Simulation.RoundEnd (@0x180bf7d60) then skips XP / bonus /
   income; recording x_boss_bloonarius_tier2 matches. Simulation.Simulate runs on after a loss and Weapon.Process
   stops at health <= 0 (any mode): replays keep stepping, `simulate_after_loss`.)
4. (done: TimeTrigger doesn't fire while the boss IsInvulnerable.)
5. (done: GetModifiedDamage, read from the 58.2 disassembly.)
6. (done: healthPercentOfSelf / healthOverride are 0 in every 58.1 boss, so a no-op; MOAB-class curves ported.)
   Elite tiers run the same code from their own bosses.json entries; unchecked until an elite recording.
7. **Family specials**, not ported yet. (a) Dreadbloon's armour needs the Bloon armour layer (AddArmourLayer,
   armour damage in Bloon.Damage), which the clone lacks; decompile it from 58.2. (b) Vortex's
   DestroyProjectilesInRadius decompile drops its radius test (needs the disassembly). No family recording yet.
   Details:
   Vortex `StunTowersInRadiusAction` (@0x1813388f0: towers within radius, not paragon-immune / beast pets, get a
   stun mutator for stunDuration x 60, sub-towers too; needs a tower stun in the clone), `DestroyProjectilesInRadius`,
   `ReflectProjectilesInRadius`, `BuffBloonSpeed`; Dreadbloon `GenerateArmourAction.AddArmour` (@0x18136edc0:
   Bloon.AddArmourLayer with tags, amount, speedMultiplier mutator), `ApplyTowerSetImmunity` (@0x18136a820: Bloon
   +0x190 = the phase's tower-set bits 1/2/4/8, index + 1 per skull), `SpawnBloonsUntilArmourBreaks`,
   `DamageReduction`; Phayze, Blastapopoulos (`OverheatTrigger`, `FireballAction`...), Lych (`LychBossSuperScript`,
   42 methods). Each needs its own recording first (x_boss_<family>).
8. **BossBloonManager.Process**: the penalty timer and `PauseCashAbilities` (cash abilities stop after a round's
   emission ends with the boss out), and the boss time scoring.
9. **Menus**: start a boss game as BTD6 does: BossEventScreen (ui/prefabs/BossEventUI.json) -> play panel
   (BossEventPlayUI.json, Normal / Elite) -> `BossEventScreenPlayPanel.StartNewSinglePlayerGame` ->
   InGameData.SetupBoss(eventId, bossType, ranked, elite, spawnRounds, the event's DailyChallengeModel) -> load.
   The rules screen exists (event_details.rs, home_events::detail gives normalDcm / eliteDcm). Needed: DCM JSON ->
   rrbtd6_coop::Challenge (map, difficulty, mode, towers, start rules) and `game.boss_game` set at load (main.rs
   ~1839, next to `loaded.challenge`).
10. **HUD**: skull markers (AbilityMarkersGroup, ShowSkulls), armour / heat / tail / regrow bars, immunity icons,
    timers and the panel animations.

Long-fight scenarios (this branch): `x_boss_<family>_long` for Vortex, Dreadbloon, Phayze, Blastapopoulos, Lych
(round 40, Dart 2-0-4 + Super 3-0-0, 9000 frames: skulls and timers over a long fight, like the Bloonarius ones).
Scenarios added for the recording queue: `x_boss_bloonarius_leak` (no towers, 9000 frames: leak = defeat),
`x_boss_bloonarius_tier2` (round 60, T5 towers: tier 2 and a death). The 12 `x_boss_*` ones (main checkout,
untracked) cover each family and elite.
58.2 batch (2026-12-09, pending/boss_582 on the Mac): `x_boss_bloonarius_tier2` and `x_boss_bloonarius_leak` MATCH.
The 12 family / elite ones start at round 38 and run 3600 frames of round 38 only: no boss ever spawns (the boss
round is 40, index 39). Now `"round": 40` (as boss_bloonarius_dart_204; committed 2026-12-09), to re-record. They share one
non-boss difference from rt 295 (blastapopoulos rt 940): the SuperMonkey-500 (True Sun God) 9-shot radius-6 ring
at (-109.0, -54.6) is 2.40 degrees off (game base -58.125, clone -60.529); synced draws match there. Open.
The game can give a boss game's first emitted bloon the boss's own Bloon.Id (leak: Bloonarius1 and a MOAB both
393); the replay's path-list check takes same-id B lines in turn.

## 2026-12-09: the 12 x_boss family / elite recordings (58.2, round 40, T5 towers)

| Rule | Source | Switch |
|---|---|---|
| SlowMaimMoab.Collide: class by baseId Contains Moab / Bfb / Zomg / Ddt, else TypedTagsBitmask 0x1000 (Bad) / 0x8000 (Miniboss) -> the BAD mutator ("MaimBad", no BadImmunity tag matches it); a boss (tags Moabs, Boss, Bad) takes it. Its Mutate always adds bloonPerHitDamageAddition (Cripple MOAB +5 a hit); the slow only off Bad / Miniboss, or with overrideBadSlowImmunity on one without 0x4000 (INFERRED: Boss) | VERIFIED-DECOMP 58.2 SlowMaimMoab.Collide @0x181004220, get_badMutator @0x18154b390, Mutator.Mutate @0x181541730; x_boss_* rt 182-183 (every hit +5 after the Sniper's) | `RRBTD6_NO_MAIMBOSS` |
| Vortex BuffBloonSpeed: OnBloonSpawned gives every non-boss bloon made while it is out "BossBloonBuffSpeed" (x speedBoost 2.5, for good); Process on frames % 15 (or % 5 while the boss's TotalSpeedFrames < 0) takes it off a bloon on the boss's path no more than debuffInRadius (40) behind it, or on another path within 40 of it. Process runs in the boss's own Process, after its move and before the bloons listed after it move | VERIFIED-DECOMP 58.1 @0x1813254d0 / @0x181325630; x_boss_vortex rt 31 (MOAB 1.302 a frame), rt 288 (Black loses it against the knocked-back boss) | `RRBTD6_NO_BOSSBUFFSPEED` |
| A boss spawn flying (MoveWithAnimator, offTrackCount) or landed this frame isn't on its path segment lists (Path.Process files them before the bloons move), so seekers don't find it there | x_boss_bloonarius rt 274 (Green 5756 lands; an Archmage bolt within 80 doesn't turn) | `RRBTD6_NO_BOSSLANDSEG` |
| Vortex StunTowersInRadiusAction: each tower (Factory order) within radius but power towers, ignoreStun / cantBeStunned ones and Beast Handler pets (they stun their handler) gets TowerFreezeMutator for (int)(stunDuration x 60) (x paragonStunTimeMultiplier on a paragon), sub-towers too; StunTower sets WeaponModel.isStunned, Weapon.Process doesn't fire | VERIFIED-DECOMP 58.2 @0x181332a10, Mutate @0x1814cd850, StunTower @0x181270ac0, Weapon.Process @0x180f41f80; x_boss_vortex (no throws rt 287-1246) | `RRBTD6_NO_BOSSSTUN` |
| Vortex DestroyProjectilesInRadiusAction: each projectile within radius but PowerProjectiles and DontDestroyOnContinue ones is destroyed | VERIFIED-DECOMP 58.2 @0x18130e260 | `RRBTD6_NO_BOSSDESTROY` |
| Vortex ReflectProjectilesInRadiusAction: until finalTick (roundTime - (int)(lifespan x -60)), in the boss's Process, each CanBeReflected projectile within outerRadius is destroyed inside innerRadius, else turned by a synced draw when it points at the boss (a = ((float)(2r) - 1) x PI / 5 + PI) | VERIFIED-DECOMP 58.2 @0x181376120 / @0x181376170 / @0x181376630, CanBeReflected @0x180fb48b0 | `RRBTD6_NO_BOSSREFLECT` |
| BuffBloonSpeed: a spawn made on a frame the boss's Process already ran gets the radius test at once | x_boss_vortex rt 433 | `RRBTD6_NO_BOSSBUFFSPAWNPROC` |
| A seeker whose kept Target isn't IsValid (the boss invulnerable) looks again | x_boss_vortex rt 292-320 | `RRBTD6_NO_SEEKINVULN` |
| Wind before the DamageModel: MoveWithWind.Attatched draws the distance and pushes the bloon back when the roll passes, before the damage | VERIFIED-DECOMP 58.2 Wind.Collide @0x18101ddd0, MoveWithWind.Attatched @0x18135a3e0; x_boss_vortex rt 1248 | `RRBTD6_NO_WINDFIRSTPUSH` |
| HYPOTHESIS P-LOSTRELEASEALL: a throw released on a later frame than it started keeps the attack's Target, a dead one at its cached spot | x_boss_vortex rt 1249 | `RRBTD6_NO_LOSTRELEASEALL` |
| Retarget by the model's targetType: RetargetOnContact.Retarget -> BloonManager.GetTarget; Close -> GetClosestTarget, any other -> GetTargets' first (no comparer for an unnamed type: path by path, segments entrance first). The Sun Temple's blasts (targetType "", distance 150). A bloon blown back stays on its old segment (replaces P-WINDREFILE) | VERIFIED-DECOMP 58.2 @0x180ffdfe0, @0x18130ada0, @0x18130b070; x_boss_vortex rt 1250, x_boss_vortex_elite rt 1369 | `RRBTD6_NO_RETARGETTYPE` |
| Seekers: GetClosestTarget's off-track grid pass takes carried bloons; TrackTarget.IsBloonValid (no off-track test) keeps a carried Target; both through Projectile.FilterBloon, whose ProjectileFilter has the Tornado's FilterMutatedTarget "Wind" | VERIFIED-DECOMP 58.2 @0x181309fb0, @0x18101a2d0, @0x180fb1f10; x_boss_vortex_elite rt 1370 / 1378; druid_501 rt 145 | `RRBTD6_NO_SEEKGRIDWIND`, `RRBTD6_NO_SEEKKEEPWIND` |
| HYPOTHESIS P-ORDERLATE: Projectile.CollideBloon runs behaviours by (collisionPass, model order), so a SlowModel, RemoveDamageTypeModifier or AddBonusDamagePerHit after the DamageModel goes on after the damage (Ice Monkey's Permafrost, Embrittlement, Super Brittle: on the Red a Zebra became, not depleted with its layers), and on a bloon immune to the hit too (`late` in game.json; only Ice Monkey has any) | Projectile.CollideBloon @0xc8b970 (VERIFIED-DISASM); x_boss_vortex rt 1468 (M add Shards, M deplete 6, M add SuperBrittle / Permafrost / Freeze), ice_420 rt 3057 (Zebra: Shards, no deplete, Embrittlement) | `RRBTD6_NO_ORDERLATE` |
| Boss death: SpawnDeathAnim.LayersExhaused with a deathAnimTrigLabel: at 0 health no pop, no cash; offTrackCount++ (no move), IsInvulnerable, RemoveAllMutators, endDeathAnimTime = now + (int)(deathAnimLength x 60) + 1; Process then destroys it (offTrackCount--, RootObject.Destroy) and the boss is no longer current. BloonDestroyed's victory isn't ported | VERIFIED-DECOMP 58.2 @0x181362dc0 / @0x181363040; x_boss_vortex rt 3211-3391 (Vortex1 at 0 where it was, cash unchanged); x_boss_bloonarius_elite (0 at rt 691, offTrackCount to 871, gone from 872) | `RRBTD6_NO_BOSSDEATH` |
| Dreadbloon armour: GenerateArmourAction (on spawn and each skull) pushes a layer ((int)amount, tags, properties) and the "Armour:WeightIncrease" slow (speedMultiplier). With armour on, ExecuteDamageTask skips the bloon behaviours' GetModifiedDamage (no skull cap), adds the projectile's DamageModifierForTag extra for the layer's tags (CalculateExtraTagDamageForArmour), caps at the armour left (Math.Min) and takes it off the last layer, not health, with no HealthPercentTrigger; at 0 the layer goes, the excess is lost, OnArmourBroken takes the slow off and stops the rock spawns. PreCheckDamageOutcome tests the layer's properties, not the model's (the Dreadbloon's Lead is gone while armoured) | VERIFIED-DECOMP 58.2 AddArmour @0x181368bd0, AddArmourLayer @0x1812ee7a0, ExecuteDamageTask @0x1812f1020, RecieveDamage @0x1812f43d0, GetModifiedBloonDamage @0x1812f1a10 (Math.Min VERIFIED-DISASM), @0x1812ef460, PreCheckDamageOutcome @0x1812f3d20, OnArmourBroken @0x181368d40; x_boss_dreadbloon (7500 held to rt 282, 30% speed, breaks at 283 with 4 of 14 Sun God hits on health) | `RRBTD6_NO_BOSSARMOUR` |
| Tower-set immunity: ApplyTowerSetImmunity gives the boss immunities[0] on spawn and the next per skull (0 past the end). A hit by a projectile whose tower set equals it (damage > 0) is immune and destroys the projectile (PreCheckDamageOutcome's tower-set branch); AddBonusDamagePerHit / RemoveDamageTypeModifier / RemoveBloonTypeModifier / Freeze Collide put nothing on such a bloon. Armour or not | VERIFIED-DECOMP 58.2 @0x181364690 / @0x1813646d0 / @0x181364380, IsImmuneByTowerSet @0x1812f2ab0, VERIFIED-DISASM @0x1812f3f6e, @0x180fa8740 / @0x180ffc3d0 / @0x180fe4020; x_boss_dreadbloon (Super Brittle only at rt 341; rt 293 Ace shot 9377 gone on a rock) | `RRBTD6_NO_BOSSSETIMMUNE` |
| SpawnBloonsUntilArmourBreaks: at a skull, initialSpawnPackSize emissions of bloonType at i x Math.Max(1, 300 / size) frames from the hit's frame, then one at the next Process and every (int)(timeBetweenSpawns x 60) until the armour breaks, through the Spawner; each carries the boss's TowerSetImmunity (Process: only with inheritImmunityFromParent) | VERIFIED-DECOMP 58.2 @0x181377730 / @0x181377950 / @0x181377760 (300.0 at 0x1843efdac); x_boss_dreadbloon rocks at 286, 287, 346... | `RRBTD6_NO_BOSSROCKS` |
| Pop cash per layer is the model's DistributeCashModel.cash (+ additionalCash): 0 for the bosses, their rocks, MiniLychs and Tombstones (game_data `cash`, only when not 1) | VERIFIED-DECOMP GetCashForLayers @0x180fe5ba0; x_boss_dreadbloon rt 298 (two rocks popped, $0) | `RRBTD6_NO_MODELCASH` |
| Bloon height base (Path.DistanceToPointInfoBloon): BloonModel.isBoss 180, else isMoab 120, else 20, the model flags only: "Boss"-tagged minions that aren't isBoss (Dreadbloon rocks, MiniLychs, Tombstones, Diamondback diamonds) sit at 20, so line-of-sight areas can block a seeker's line to them (Map.IsTargetLineClear: an area taller than the target's z) | VERIFIED-DECOMP 58.2 @0x1812ad690, @0x18129bd30; x_boss_dreadbloon (BZ 9226 20; Sub dart 6714 never turns for the rocks, rt 288) | `RRBTD6_NO_BOSSZFLAG` |
| Tower-set immunity for DoT: Bloon.Damage with no projectile, PreCheckDamageOutcome tests the tower's set; equal and damage > 0: immune, nothing dealt | VERIFIED-DECOMP 58.2 @0x1812f3d20; x_boss_dreadbloon rt 543 (Mortar tick on the Magic-immune boss) | `RRBTD6_NO_BOSSSETIMMUNE` |
| A boss action's Spawner emission goes after the round's own due the same frame (AddEmissions appends to the round's list) | VERIFIED-DECOMP 58.2 @0x1812b14c0; x_boss_dreadbloon rt 604 (Black before the rock) | `RRBTD6_NO_BOSSROCKS` |
| DamageReduction: the bloon-behaviour pass takes DamageReductionModel.amount off each hit (in behaviour order, before the HealthPercentTrigger), none with armour on; Dreadbloon tiers 2-5 and elites (1, 2, 3) | VERIFIED-DECOMP 58.2 @0x1813245e0; x_boss_dreadbloon_elite rt 293 (80 + Cripple 5 takes 84). INFERRED: not on a 0 hit (rt 385, Bloon Crush bombs) | `RRBTD6_NO_BOSSDMGREDUCE` |
| Rocks hold no round: IsRoundOver's bloon loop skips TypedTagsBitmask 0x80 (Rock); the Dreadbloon's rocks are emitted with the current round (SpawnBloonsUntilArmourBreaks.Process: AddEmissions(.., GetCurrentRound)) | VERIFIED-DECOMP 58.2 @0x1812b3a30; x_boss_dreadbloon_long rt 3947 (round 40 ends with rocks out) | `RRBTD6_NO_ROUNDROCK` |
| Phayze shield: GenerateShieldAction.OnSpawn (and the CamoShield skull action) is AddArmour: a layer of (int)amount (2375; elite 4750), properties 0, no slow, through AddArmourLayer as the Dreadbloon's | VERIFIED-DECOMP 58.2 @0x18136f440 / @0x18136f230; x_boss_phayze (9500 held under hits to the break at rt 933) | `RRBTD6_NO_PHAYZESHIELD` |
| Phayze speed: PhayzeBehavior.Process's UpdateShieldSpeed puts the model's SpeedMutator (SpeedPercentMutator(shieldSpeedBoost, "ShieldSpeedBoost")) on while armoured and takes it off without | VERIFIED-DECOMP 58.2 Process @0x18135c260, UpdateShieldSpeed @0x181363360, get_SpeedMutator @0x1814c8030; x_boss_phayze (0.021667 a frame from rt 182 = 0.8 x 1.3 / 48; off at 933) | `RRBTD6_NO_PHAYZESHIELD` |
| Phayze camo: Process's first run RestoreCamo (AddCamoMutator: BloonModel.isCamo, Camo tag); PhayzeTimerAction restore (TimerEffectsOff, the 24 s TimeTrigger, immediate) sets isInCamoImmunityPhase + RestoreCamo, the other (12 s later) clears it; RemoveBloonModifiers.GetCleansed on baseId "Phayze" runs RemoveCamo, nothing during the phase. Bloon.camo_mut. Not ported: the Camo tag (tag damage), UpdateCamoDetectionRemoval's tower mutator (x_boss_phayze: Ice and Shimmer still fire at it from rt 182) | VERIFIED-DECOMP 58.2 @0x18135caf0, @0x18135c930, GetCleansed @0x180ffbc10, PhayzeTimerAction 58.1 @0x181319740, AddCamoMutator @0x1814b59b0; x_boss_phayze (Dart / Sniper / Bomb / Sub first throw at 918, the Shimmer's hit after the phase) | `RRBTD6_NO_PHAYZE` |
| Phayze rate debuff: from a skull, every tower gets the RateSupportMutator of powerLevels[skulls - 1] (RefreshTowerRateDebuff / AddSlowDebuff); not yet seen in a matching stretch | VERIFIED-DECOMP 58.2 @0x18135c430 / @0x18135b990, CreateDebuffMutators @0x1814c78c0 | `RRBTD6_NO_PHAYZERATE` |
| Lych timers: LychBossSuperScript.Process: each of drain / regrow / tombstone, while its duration is above 0, loses the frames since the last Process, then (pauseCount < 1, enabled, not ethereal, Bloon.IsInvulnerable false, duration < 1) its Trigger runs: duration += (int)(interval x 60), its actions in behaviour order; the drain also sets regrowEnabled and lifts regrowDuration to (int)(regrowDrainInterval x 60). Initialise: (int)(initial interval x 60) each | VERIFIED-DISASM 58.2 Process @0x1813565c0, Initialise @0x181355e50, Trigger* @0x181356d20 / @0x181356ee0 / @0x181357020; lych_dart_500 (first drain rt 182, heals 361 + 540k, tombstones 601 + 1080k) | `RRBTD6_NO_LYCH` |
| Lych regrow heal: HealSelfAction = (int)((currentSkull x bossSkullIncreasePercent + 1) x healPercent x maxHealth) + healAmount, at most the health missing | VERIFIED-DECOMP 58.2 @0x1813121e0, GetCurrentBossSkull @0x181311d70; lych_tack_050 rt 901 (+210), x_boss_lych_long rt 2490 (+252 after a skull) | `RRBTD6_NO_LYCH` |
| Lych tombstone: LychTombstoneSpawnAction queues now + 1; its Process puts childModel with maxHealth (int)tombstoneHealthOverride at the boss's distance + spawnDistAhead (SetPath), lowestLayer 0. INFERRED: not in the CollisionGrid before its first Bloon.Move (`unplaced`). The tombstone's own behaviours: next row | VERIFIED-DECOMP 58.2 @0x181312480, @0x1813125e0, @0x1813126d0, @0x181312a60; lych_dart_500 rt 601 (189.00008, 1120), lych_ace_500 rt 602 (no hit at 5.9) | `RRBTD6_NO_LYCH`, `RRBTD6_NO_LYCHTOMBUNPLACED` |
| Lych tombstone spawner (game/boss_minions.json, export_bosses.py): TombstoneSpawner.Initialise: spawnInterval (int)(spawnInitialInterval x 60), enabled, tier 0; Process: the interval, while above 0, loses the frames since the last Process; enabled and at most 0: += (int)(spawnInterval x 60), spawnActionIds (RegularSpawn). SpawnTombstoneBloonsAction.PerformAction: childModel = bloonTypePerTombstoneTier[Min(count - 1, tier)], spawn times now + (int)(i x spawnOverTime x 60) + 1; Process: due ones SpawnBloon at the tombstone's distance: health from the Lych model's tombstoneMoab / Bfb / ZomgHealthOverride (by baseId), speed x tombstoneSpawnSpeedModifier + speed (`Bloon.speed_set`), the tombstone's spawn round, lowestLayer 0, `unplaced`. TriggerTombstoneAbility first IncreaseTier-s every "Tombstone"-tagged bloon: at rushTier, disabled, rushActionIds (RushSpawn 3 / 5 six frames apart, DestroySelfAction 38 frames on: no pop) | VERIFIED-DECOMP 58.2 TombstoneSpawner @0x181363bb0 / @0x181363ca0 (VERIFIED-DISASM) / @0x181363e50 / @0x181363a70, SpawnTombstoneBloonsAction @0x181331ca0 / @0x181331ea0 / @0x181331f90 (Attatched / GetBossTier 58.0 @0x181337350 / @0x1813374c0), health overrides MoveNext @0x1814e62c0, LychBossSuperScript @0x181357020, DestroySelfAction @0x18130e840 / @0x18130e8d0; lych_ice_500 rt 782 (UndeadMoab 628 at 189.00008, 100, 0.7333 a frame) | `RRBTD6_NO_LYCHTOMBSPAWNER` |
| Tombstone IncreasePierceConsumption.PreCollision: a valid, not yet collided projectile with a DamageModel and pierce above 0 loses addition (99999), kept at least 1.0: the hit spends the rest. Not modelled: its own IsCollisionValid's FilterWithChance draw | VERIFIED-DECOMP 58.2 @0x181353e30, CollideBloon @0x180fb0f30 (pierce - 1.0, literal @0x1843efc30) | `RRBTD6_NO_LYCHTOMBPIERCE` |
| Lych ethereal: GetModifiedDamage / Damage are a HealthPercentTrigger over etherealHealthPercentageValues (cut Mathf.Max(1, health - (int)(max x v))); EnterEtherealState: "IceParagon" mutators off, etherealActive, enter actions (SpeedDown, RemoveMutators, MiniLych souls), invulnerable; ProcessEthereal: exit due when the MiniLych health sum is below 1 (or 301 frames with no souls), ExitEtherealState 61 frames on: exit actions, durations to drain 30 / regrow 180 / tombstone 120. Not ported: the soul armour layer, Damage's rush branch | VERIFIED-DECOMP 58.2 @0x1813557e0 (tail VERIFIED-DISASM), @0x181354c40, @0x1813551b0, @0x1813560c0, @0x1813554d0; x_boss_lych rt 260 (souls drawn at 260), x_boss_lych_long (tombstone 88 frames before the heal after an exit) | `RRBTD6_NO_LYCH` |
| Boss spawns (SpawnBloonsAction) are placed by Bloon.SetPath, which doesn't hold them at the entrance; their first Bloon.Move does. INFERRED: not in the CollisionGrid before that move | VERIFIED-DECOMP 58.2 SetPath @0x1812f4c10; x_boss_lych rt 261 / 262 (MiniLych1 at 121.46, then 133.6; 7924 unhit at 262) | `RRBTD6_NO_BOSSSPAWNUNHELD`, `RRBTD6_NO_BOSSSPAWNUNPLACED` |
| Emission times are absolute: AddEmissions stores f32((float)Simulation.time.elapsed + time) and Process compares with the clock, so a time just past a whole frame (round 44's 1010.00006) loses the fraction once the clock is in the thousands (all rounds, not only bosses) | VERIFIED-DECOMP 58.2 @0x1812b14c0, @0x1812b3e60; x_boss_dreadbloon_long rt 5600 | `RRBTD6_NO_EMITABS` |

Where each stands (first differences, --one on the Mac):
- gaps_boss (594, 58.2, each boss vs every tier 5 / level-20 hero): 250 match on 2026-12-10 after P-BOSSDESTROYEXPIRE / P-BOSSDESTROYUNMOVED (Phayze 49, Dreadbloon 51, Vortex 44 (was 32), Bloonarius 43, Blastapopoulos 34, Lych 29; none worse; game_data 33 needs build_game_data 8044caf3's boss cash 0). Before: 139 match after P-BOSSROUNDFLUSH (Bloonarius 43, Dreadbloon 51, Vortex 32, Phayze 6, Blastapopoulos 7 (34 after the 2026-12-10 port), Lych 0; 29 after the TombstoneSpawner port, P-LYCHTOMBSPAWNER / P-LYCHTOMBPIERCE). Lych left: scattered (Lych1 / MiniLych health from rt 182, tower-specific pierce and cash), tombstone hits the clone misses or adds (glue_500 rt 616, spike_050 rt 1040, ace_005 rt 1138, quincy_l20 rt 1201; dartling_050 rt 2837: the game never calls CollideBloon for a M.A.D. rocket over Tombstone1 8421, the clone does and spends its pierce), a 1-ulp UndeadMoab-era position at (-50.8, -56.453053) in 6 (tack_500 rt 580...).
- gaps_boss 2026-12-14 (boss vs tower rules, 257 -> 263/594; nothing newly differs over bad lives types_t20/t62 mkt_*):
  P-LYCHCLEANSE (RemoveBloonModifiers.GetCleansed 58.2 @0x180ffbc10: cleanseRegrow on baseId "Lych" calls
  LychBossSuperScript.RemoveRegrow, regrowEnabled 0 till the next drain, model kept; lych_mortar_005 / engineer_050 /
  ice_500 match, lych_druid_050 361 -> 602). P-PREEMPTBOSS (Pre-emptive Strike: OnBloonEnterTrack @0x1810ab230 skips an
  invulnerable bloon and, for a boss, subscribes to SpawnDeathAnim's OnBossSpawnAnimFinished, @0x1810ab620 Launches at
  rt 181; lych / phayze _sub_050 match, dreadbloon / vortex left with a few position frames). P-LINEINVULN (a line's
  initial hit skips invulnerable / nonTargetable bloons, IsCollisionValid @0x180fb2dc0) + P-LINEDUPS (the weapon line
  keeps GetInLine's repeats: the boss hit by both initial and line): *_dartling_500 rt 4 -> 316+, vortex matches.
  P-GYRINVULN (GyrfalconPattern.IsBloonValid 58.2 @0x1810fa9e0: no invulnerable bloon): *_beast_005 rt 67 -> 271.
  2026-12-14 (2) (263 -> 267/594, nothing newly differs over the same sets + sniper heli ace beast): P-DANGERVALID
  (LeakDangerAttackSpeed's bloon is PathManager.targets[First] = Path.FindBestBloon @0x180f8d160 over what Path.Process
  @0x180f8e970 files: not destroyed, offTrackCount 0, not get_IsInvulnerable, not nonTargetable; the boss's
  invulnerable entrance isn't counted): bloonarius / dreadbloon / phayze / vortex _sniper_005 match, blastapopoulos
  rt 1615 (cash +3), lych rt 903 (Lych health). P-SNATCHIMM (VERIFIED-DECOMP, no recording change yet): the two
  GetChild<T> slots are 0x18572ddd8 = BadImmunityModel, 0x1857314f0 = MinibossImmunityModel (type_usage.py); SnatchBloon
  58.2 @0x1810f87c0 only damages such a bloon (or tag 4, or WillDestroyBloon) whatever the main target was.
  OPEN: *_beast_005 rt 271 (bloonarius_beast_005: the game snatches only the leading Ceramic 476 (-> 164.5), hits the
  boss for 90 (19910 -> 19820) and leaves Ceramics 487 / 496 / 505 on the track, undamaged, OT 1 + a Gyrfalcon:-1
  mutator for one frame; the clone snatches all four Ceramics. So the grab loop meets the boss first and stops: its
  SnatchBloon -> DamageBloon(..., 0) return (the value UpdateMovement subtracts, maybe not the pierce cost) ends it.
  Lead: GetTargets' order (Targetting.GetTargets 58.2 @0x181313c00 adds GetGlobalBest's target before the bracket walk;
  BloonManager.GetTargets @0x18130b070 sorts brackets with compareClosePosition) and SnatchBloon's return value.)
  Heli *_050 rt 500: the Special Poperations Marine's first bullet starts 10.8 degrees off (bloonarius: game
  (-106.79, -22.21), clone (-103.33, -21.17); marine at (-92.96, -28.49), boss centre 10.4 away): the game aims
  near the boss's rear circle, the clone at its centre (the segment is in range, so the clone skips CanHitMoab).
  Ace *_050 rt 694: one plane position frame (+0.2 along its path at 694, back at 695) the frame after the Tsar Bomba
  weapon fires (693). dand_l20 now first differs at rt 894-906 (not 108).
  lych_beast_005 rt 208 one extra Lych damage; lych_scrapper_050 heal at 361 (no RemoveBloonModifiers on the
  scrapper: another RemoveRegrow caller). Desperado *_050 rt 893 is fixed by 327c189f (P-MTPGETTARGET, other branch).
- gaps_boss 2026-12-16: P-SOULONTRACK (VERIFIED-DECOMP SpawnBloon 58.2 @0x181330ad0 returns before
  AddAnimatorMutator when the curve id is empty, so a MiniLych soul starts on its track point, never Lerp(boss, point,
  1): one ulp of y at lych_bomb_050 rt 201) was the first diff of 13 lych_* recordings (bomb_050 now matches; the rest
  move on, e.g. ace_005 356 -> 655). Open, grouped by first diff over gaps_boss + more_mk: *_alch_050 (~20: the
  transformed weapon throws one frame early after a recast; the game resets at el 3194 and throws 3195; the same shape as
  the rejected Tonic +1 frame, not taken), *_super_500 (True Sun God seeker pairs turn differently in their first frames),
  benjamin_l20 (Trojan's first heading 34.5 vs 34.95 degrees), pat_l20 (Big Squeeze stun 822: the game hits only the
  MOAB, pierce 40 -> 39; the clone also its children), rosalia pierce +-1, heli_050 Marine (above).
- Bloonarius (+ elite): rt 294 / 288. The Sun God temple ring noted above (a 9-shot 40-degree ring from (-100.4, -48.0),
  base 37.214 game vs 5.067 clone) and from rt 295 one Green spawn's distance (every synced draw matches in value and
  frame; the use order differs). Open.
- Lych (+ elite): LychBossSuperScript ported (drain / regrow / tombstone timers, the heal, the tombstone, the ethereal state and its MiniLych souls). x_boss_lych now first differs at rt 561 (a MiniLych1 soul survives a frame too long), elite at 289 (MiniLychElite1 health), the tombstone's TombstoneSpawner (UndeadMoab spawns, IncreaseTier and the rush, DestroySelfAction) and IncreasePierceConsumption are ported from game/boss_minions.json (export_bosses.py: Tombstone*, Undead*, MiniLych*, DreadRockBloon* models; not yet an extract_all output, so a fresh install lacks it until the bloon_models step lists it). MiniLych souls run their TimeTrigger + SpawnTombstoneBloonsAction too (an UndeadMoab every 9 s); x_boss_lych_long now first differs at rt 3245 (cash, BlueRegrow children). Not ported: TombstoneSpawner.FinalRush (its caller unknown), the per-bloon maxHealth of overridden spawns (health only). AbsorbTowerBuffsAction (58.2 @0x1813048b0) removes buffs and support mutators in range but has no tower freeze in 58.2 (towerFreezeDuration unread; lych_dart_500's dart keeps firing): not ported.
- Blastapopoulos (+ elite): x_boss_blastapopoulos rt 433 (pierce), elite rt 419 (health). Ported 2026-12-10:
  RangeReductionZone (P-BLASTRANGE, P-BLASTZONELATE), AbilityCooldownZone, RemoveAllDot, heat bookkeeping and
  AddHeat (P-BLASTHEAT). gaps_boss blastapopoulos_* 7 -> 34/99 match. Left: overheat's PerformHeatActions
  (OverheatTrigger 58.2: InitialiseZone OverheatMutator @0x1814dede0 AgeModel burnup; StunTower @0x181374150
  240 frames, not IceMonkey / Mermonkey tiers[1] > 1; ability CooldownRemaining + abilityCooldownAddition x 60
  clamped to 2 x cooldown; OnTowerCreated stun), FireballAction (Close / Far / Expensive targets per
  heatPercent step, FireballTower stun 1.5 s, magma pool), CreatePropsOnBloonAction rocks (SpawnPropsInCircle
  @0x1813132c0), CooldownMutator's second loop. Cluster rt 181-199 (mortar_005, sub_050, glue_500, sky_005/500):
  Purple-immune projectiles (WallOfFire immune 8, ignoreImmunityDestroy false) live on in the game when the boss's
  entrance ends; the clone destroys them (DestroysProjectilesIfImmune). Unresolved. Non-family early diffs as the
  other bosses (druid_050 rt 2, dartling_500 4, beast_005 67, dand_l20, druid_005, scrapper_500).
- Vortex: MATCH (all 3600 frames, through its death at rt 3211). Elite: bloon-exact, 95 projectile position frames from
  rt 2471 (was 216 from rt 1386). P-BOSSDESTROYPREV (RRBTD6_NO_BOSSDESTROYPREV): the skull's DestroyProjectilesInRadius,
  reached by a hit in CollisionChecker.Process (the game's stack: Projectile.CollideBloons <- CollisionChecker.Process,
  ahead of every projectile's own Process), measures each shot where it began the frame. The clone's collision pass moves
  each shot just before colliding it, so a shot at or before the pass cursor is taken at `prev`, a later one at `pos`
  (x_boss_vortex_elite rt 1385: blast 9785, 58.19 at the frame start, destroyed; x_boss_vortex rt 1262: blasts 11212 /
  11221, past the cursor, 83.5 away, kept). Left (rt 2471): the same order seen from a seeker. BaseProjectile 12579 turns
  toward Zebra 11948 in the clone; in the game a later shot's hit in that frame's CollisionChecker has already popped the
  Zebra (Target.IsValid 0), so it flies straight. Clone-wide: moving seekers after the whole collision pass.
- Dreadbloon (+ elite): x_boss_dreadbloon_long matches (9000 frames); bloon- and state-exact over all 3600 frames (x_boss_dreadbloon, x_boss_dreadbloon_elite). Left:
  projectile positions from rt 3546 / 3549, the Sun Temple's 18-shot ring (base 1.1996 game vs 1.7724 clone), the same
  open ring as Bloonarius's above. Lead (not verified): the ring's emitter (x_boss_dreadbloon 101946, Super Monkey,
  speed 29.7, heading -56.03 at rt 3543 in both) expires the next step and the rings start from -58.80 (game) / -58.23
  (clone). If the base is the emitter's heading after a last TrackTarget turn, the clone turns it differently, plausibly the
  same order as the Vortex elite rt 2471 seeker (game: every collision before any projectile's Process; clone: per shot).
- Phayze: rt 955 (was 182): shield, ShieldSpeedBoost, camo and the camo-immunity phase ported. Left from the first
  skull (rt 955): the Ace planes' positions that frame, RedirectBloonSpawnAction (rt 967: a Black at the portal, 241.5,
  not at the entrance), DashForwardsAction, the towers' camo-detection removal
  (RemoveCamoDetectionTowerMutator.Mutate @0x1814ca2b0: needs which attacks / projectiles carry an inactive
  FilterInvisible, not in the game data).
  ThrowBloonsAction + MoveToBoss ported 2026-12-10 (P-PHAYZETHROW, bosses.rs boss_throw_bloons / move_to_boss_*;
  58.2 PerformAction @0x181332f60, Attatched @0x1813589e0, Process @0x181358dc0, stop within 3 x speedFrames):
  gaps_boss phayze_* 6 -> 48/99 match. Order hypotheses (P-PHAYZETHROWORDER: bloons newer than the boss are
  thrown from their frame-start spot, the frame's Spawner bloons included; P-MOVETOBOSSLATE: the step after the
  DoT ticks and the seekers' TrackTarget). Copies re-Attatch with their own draw (pop_nested: the final list's).
  Left in phayze_*: ezili_l20 rt 2880 (17 synced draws at rt 1787, a track-point reshuffle the clone does at
  2985), super_500 1501, wizard_005 1622 (a Wizard attack on the boss), engineer_050 2894, earlier non-throw diffs.

## Recording a boss (2026-11-28, WORKS)

Recorded: pending/boss/boss_bloonarius_dart_204 (Bloonarius tier 1 out for all 3600 frames; header `# boss Bloonarius 0 39,59,79,99,119 gameType BossBloon`). The recorder now calls InGameData.CreateNewInstance, SetupBoss with DailyChallengeModel.CreateDefaultEditorModel (map / difficulty / mode from the scenario) and UI.LoadGame(null, null, null, false, true) by reflection, then sets the round as usual. History of the first try below.

SimRecorder's scenario keys `boss` (BossType name) and `boss_elite` set `InGameData.gameType = BossBloon`
and a `BossGameData` (bossBloon, bossEliteMode, spawnRounds = DefaultSpawnRounds) before the mode screen,
and write `# boss ...` in the header. First try (`boss_bloonarius_dart_204`, Tutorial Medium Standard
round 40): the match loads to InGameUi and the Tutorial scene, then stays on the loading screen; the
bridge / Simulation never appear and the log shows no exception. A real boss game is started from the
boss event screen, which likely also sets the event id, the boss's asset bundles and the event's
rules. The real flow (BossEventScreenPlayPanel.StartNewSinglePlayerGame @0x1809be890):
InGameData.CreateNewInstance, then InGameData.SetupBoss(eventId, bossType, ranked, elite,
spawnRounds, DailyChallengeModel, scoringType) (@0x180a9c010: gameType 4, subGameType 0 / 12 / 11 by
scoring type, checkpointRounds = DefaultCheckpointRounds, selectedMap / Mode / Difficulty and
selectedMapDifficulty from the DailyChallengeModel, dcModel = its clone with some flags forced in elite),
then UI.LoadGame. So a boss game needs a DailyChallengeModel (towers, map, mode, difficulty, startRules,
roundSets...): the event's, from the server. Next: build one in the recorder (DailyChallengeModel ctor,
every tower allowed, Tutorial / Medium / Standard, startRules round 40) and call SetupBoss + UI.LoadGame
instead of the mode screen.

## Not known yet

- `BossGameData.DefaultSpawnRounds` looks like `39, 59, 79, 99, 119` (rounds 40 to 120) and
  `DefaultCheckpointRounds` like `18, 38, 58, 78, 98, 118`: found in the game's metadata by shape, next to each
  other, matching the 5-entry array and the server's 6 `checkpointCosts`, not read through the field. A boss
  recording should confirm them. When an event overrides them is unknown; `BossGameData` also has `bossBloon`,
  `bossEliteMode`, `bossRankedMode`, `bossForcePreSpawnBoss` and `bossSpawnDistanceOverride`.
- The penalty timer and `GetBossTime` scoring.
- The exact damage `GetModifiedDamage` returns at a threshold, and the rest of `OverheatTrigger`.
- `BossTierRewardUI` (the scene shown between tiers), not exported yet.

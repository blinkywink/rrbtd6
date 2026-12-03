# Handoff log

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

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

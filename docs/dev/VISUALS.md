# Tower visuals status

What the clone draws for towers compared with the game, and what's left. Audits:
`tools/assets/audit_tier_displays.py` (every upgrade combination has a model folder with mesh,
textures, an idle and an attack clip) and `tools/assets/audit_visuals.py` (projectile displays,
effect names, model behaviours the data builder never reads).

## Done (2026-11-15)

- **Tier models**: every base tower has a model for all 64 upgrade combinations, with mesh, textures
  and clips (heroes: one model per stage). No missing or broken folders.
- **Ability effects**: `CreateEffectOnAbilityModel` (802 in the game data, 96 prefabs, all exported)
  now plays on the tower when an ability is used (ability `fx`, `Game::use_ability_effects` ->
  `place_fx`).
- **Tier upgrade effects**: a tier's own `CreateEffectOnUpgradeModel` effect (Etienne's radar pulse,
  Power towers) instead of the generic one where it differs.
- **Nested projectile displays**: `build_display_plan.py` now plans every display GUID a tower's
  game.json data uses (sub-projectiles, pets, sentries' death blasts), resolved by the catalog's prefab
  name. Newly exported: Skywarden's ice crystal / ice shard / lightning rod / Windlash arrow, Mermonkey's
  songs 2 and 3, the paragon sentry's blast, Magus Perfectus' unpopped phoenix bloon.
- **Extra tower displays** (`TowerModel` DisplayModels besides the body, tier `extras`): Mermonkey's
  bases (all tiers; meshless, played as effects), Ice Monkey Arctic Wind's snow, Druid's Ball Lightning
  base and Superstorm cloud, Tack 5xx's Hot Spot glow, Silas' snow. Exported by
  `export_pending_models.py` (`DisplayModel.display`), drawn by main.rs (mesh: `extra_models` with the
  idle clip; meshless: looping tagged effect).
- **Range-scaled displays** (`LinkDisplayScaleToTowerRangeModel`, tier `range_links`): those extras and
  the Inferno Ring loop are drawn at range / displayRadius (Tack 510 / 520's ring, Arctic Wind with
  more range).
- **Attack animations**: towers whose attack clips aren't named "...Attack" never animated their
  attacks. Now any non-idle "Attack" clip counts, and several of one family alternate per throw:
  Mortar's Artillery Battery (Attack1-3), Dartling's Hydra / MAD / Rocket Storm, Engineer's traps,
  Buccaneer (AttackL / R / Both), Druid's lightning, Beast Handler, Sauda, Pat Fusty, Admiral Brickell,
  Psi, D&D Monke, the Nautic Siege Core...
- **Attack clip by animation state** (2026-11-17): a throw plays the model's
  `MonkeyAnimationController.animationStatesByIndex[n]` (WriteHighQualityAnimationIndices @0x1815272b0:
  animationStates, then placementConfigs, attackIdleConfigs, IdleVariants; states.json,
  `export_anim_states.py`; Scene.PresentModels passes the pending state to UnityDisplayNode.set_AnimationState
  and clears it). n from Weapon.SetAnimation: `weaponModel.animation` (`anim_state`), CycleAnimation's current
  state at the throw's start (`cycle_anim`: + 1 per throw, Loop / Clamp past max, or the synced
  Next(min, max + 1) the clone already drew), or AlternateAnimation's `emissionCount % states + originState + 1`
  (`alt_anim`), a pending state replaced only by one at least as high (Tower.anim_state). Artillery Battery
  cycles 1-3: Attack3, Attack1, Attack2. export_animated.py now also exports every state's clip (role
  "state"; the Animator's clip list can lack them: Tack 204's OverDriveAttack, Druid's DruidSpearIdle /
  DruidSpearAttack, Silas, Desperado, Skywarden; those 72 tier models were re-exported locally; an existing
  install keeps its old folders, since export_tower_tiers skips exported ones). 2755 of 2778 weapon states
  resolve; the other 23 are past the end of their model's list (Village 5-x-x, some Buccaneer and Dartling
  crosspaths) and, as SetState, play nothing. STAND-IN: SetAnimation sets the state on the weapon's attack's
  display (mainAttack's with animateOnMainAttack); vanilla models share one state across the body and attack
  displays. Generated models with independent displays keep separate animation clocks
  and resolve weapon priority within each display (game/attack_display.rs). Pre-emptive Strike's launch sets its animationState
  (state 2, MonkeySub050MissileAttack; `preempt_anim`). Weapon.GetAnimationOverride changes nothing: the game
  data has no AnimationStateOverrideModel. LEFT (heroes only, not in the shop): EmissionClosestOffset
  (Admiral Brickell), SwapProjectile, ChangeProjectilePerEmit, DuplicateProjectilePerEmit; AttackBloonOnEntrance
  has no model in the data.

- **Paragon degree swaps** (`ParagonAssetSwapModel`, `ParagonAssetSwapPerDegreeModel`; paragon `swaps`,
  `per_degree`, `Game::paragon_display`): at its display level a Paragon's extras and shots use the
  swapped art from models/extra: Bomb's add-on and cluster / ISAB missiles, Sniper's platform, Glaive
  Dominus' glaives, Ascended Shadow's shurikens, the Tack Paragon's meteors. The Druid Paragon's cyclone
  levels (RootOfAllNatureCycloneT3-T5, Wrath T4) are exported as effects (export_particles.py; NoiseModule
  unsupported). The cyclone comes from Primordial Wrath's `ToggleEffectWhileAbilityActiveModel` (ability
  `toggle_fx`: the Wrath cyclone while active, the plain one otherwise): the plain one now loops on the
  Paragon, swapped by degree. STAND-IN: Primordial Wrath isn't simulated, so the Wrath cyclone never shows.

- **MOAB Takedown hooks** (`CreateRopeEffectModel`, takedown `rope`): the hooks weren't drawn at all;
  now chain links every 12 from 12 out along the tower-to-hook line and the hook at its end (Buccaneer
  x-4-x MonkeyPirateHook, x-5-x PirateLordHook). STAND-IN: from the tower's centre, not its eject point.

## Done (2026-11-17, animation clips)

- **Idle is state 0**: MonkeyAnimationController.SetState (@0x1815264c0) clamps to 0 and
  SelectIdleHighQuality (@0x181526070) picks between state 0 and the IdleVariants, so `AnimModel::idle_clip`
  now plays states.json[0]. The old "first clip ending in Idle" rule was wrong on 116 models: Druid 3xx /
  4xx bodies idled as Ball Lightning (BallLightningIdle instead of DruidSpearIdle), Desperado 030+ as "Idle"
  instead of IdleRifle / IdleShotgun / IdleRevolver, Chinook air units on their attack clip.
- **Missing state clips re-exported**: 136 models listed states whose clips were never exported (exported
  before export_animated.py added the "state" role, and export_tower_tiers skips existing folders). Now
  re-exported: every Heli air unit (HeliPilotIdle missing: it idled on HeliPilotAttack), Banana Farmer Pro
  (BFPro_Idle / Scoop / Throw: it played the plain Farmer's clips), Desperado (Idle), Druid
  (DruidAttackaLightning), Skywarden (SkywardenAttackAbilityShoot1), the Bomb Paragon, the SMS Pro beacon
  turret, Sheriff. `export_model.load_bundle` loads asset_references_assets_all from _bundle_cache on
  MemoryError (it aborted every batch). Audit: 10 left (Rosalia's weapon extras, Wererabbit, the fan Super
  Monkey's placement, the Heli / Farmer Pro base folders, which only hold the pad / base).
- **Attack restarts** (PlayableAnimator.Play @0x1815296e0): a new state interrupts the playing clip
  by the playing state's interruptibleBehaviour (0: equal or higher priority, 1: only higher, 2: any,
  else queued as the return state and played from its end) and restarts from frame 0. 1531 models'
  attack state is (priority 1, interruptible 0), so every throw restarts the attack clip at once; the
  clone queued it after the clip's end for all. export_anim_states.py writes state_flags.json
  ([priority, interruptibleBehaviour, looping] per state); `AnimModel::state_interrupts`. Scene.PresentModels
  (@0x18150e410) hands the node the frame's state then resets it to 0, and UnityDisplayNode.set_AnimationState
  (@0x181516280) acts only on a change, so a throw is a 0 -> n change. AnimationSpeed stays 1 (no sim
  caller found).
- **Attack displays follow the weapon's state** like the body (Rocket Storm's gun cycles
  RocketSwivelAttack01-04; by name it always played 01).
- LEFT: several models have more than one clip with the same name (Admiral Brickell's three "Idle"
  states); `state_clip` looks clips up by name, so a state naming a duplicate gets the first one.

## Display audits (2026-11-17)

- `python -I tools/assets/audit_displays.py`: every projectile display GUID in game.json vs
  models/projectiles/index.json. 3769 checked: all resolve (4 named differently in the catalog, 3 missing:
  Final Strike's fallout, the Fan Club "projectiles").
- `python -I tools/assets/audit_dropped_displays.py [--tower X]`: every prefab GUID each tower tier's
  model reaches in the game (sub-towers included, other towers and upgrades not) vs what the tier's
  game.json / display plan carries, grouped by the holding behaviour. Note: catalog_prefabs names one
  prefab per GUID and a GUID can have several (the Bomb Shooter's body GUID is listed as BombBlitz), so
  compare GUIDs, not names.
- `tools/.venv/Scripts/python.exe tools/assets/display_sheet.py <dir> [Tower]`: contact sheets of each
  tower's projectile art with game / clone names.
- FIXED: projectile CreateEffectOnExpireModel / CreateEffectOnExhaustedModel holding the effect as their own
  assetId (no effectModel) were dropped by `fx_list`: Monkey Sub 030+'s ExplosionLarge, First Strike,
  Mortar's Shell Shock explosions, Spike Factory mines, Wall of Fire's exit, Buccaneer skulls (152 refs).
  The 29 effects behind them are exported (export_pending_models EFFECT_FIELDS; export_particles loads
  asset_references from _bundle_cache on MemoryError).
- DONE: CreateEffectProjectileAfterTime (`after_fx`, main.rs: Tack Paragon meteors, missile pods, Great
  White thrash splashes; STAND-IN: isBuffedByRate's rate scaling not applied); ScaleProjectileOverTime's
  effect (`scale_fx`: Riptide's aura ahead of the projectile, growing); ability attack displays (Glue Storm's
  hose, build_display_plan `attack: -1`, drawn while a `Tower.temp` attack runs). The Super Monkey arm
  entries in the audit are catalog-name noise (401 / 410 are mapped).
- DONE (display hooks in game.rs, `place_fx` only): LineProjectileEmission effectAtStart / effectAtEnd /
  effectAtCollision on the plain line (emission `line_fx`; Emit @0x180c42910: Desperado's rifle line start /
  end, the Sniper Paragon's muzzle flash, beam hits up to maxCollisionEffects). STAND-IN: a new effect each
  Emit, not the one kept and moved. Bloon Trap's BloonTrapBloonCollect on each eat that doesn't fill it
  (eat `fx`; EatBloon.PlayEffect @0x180cba040 at the trap). STAND-IN: the game skips it while the last plays.
- DONE (2026-11-18): Druid 030+'s Jungle Vines (JungleVineEffect.Collide / Process @0x180cc23b0 /
  @0x180cc3140): game.rs `vine_fx` (display only) at each grab; main.rs plays the back (JungleVineGrow*) and
  front (JungleVineWrap*) displays at the bloon's display height, a stand-in bloon stepping down the game's
  static list (Red, Blue, Green, Yellow, Pink, Black, Zebra, Rainbow, Ceramic; White / Purple as Black, Lead
  as Zebra; INFERRED order: the .cctor decompile shows only Red at 0) every degradeStep frames, then
  animation state 2 (End) on both. STAND-IN: the clip-toggled particle systems (SqueezeEffect, PopEffect) don't
  emit (inactive at load).
- Animator states in effects (export_particles `animator_clip`, particles.rs): every state's clip with
  GameObject active (attr 5) and SpriteRenderer sprite-swap (attr 6) tracks, exit-time transitions (to Exit:
  the Entry state), AnyState jumps on the int parameter (`Particles::set_anim_state`, as
  UnityDisplayNode.set_AnimationState). mecanim_clip: PPtr curves sit after curveCount in the streamed data
  and take no float slot (the old layout shifted every later transform track in clips with sprite swaps).
  Only the vines are re-exported so far. Autotest: `RRBTD6_SPAWNFX=a,b` shows effects mid-map,
  `RRBTD6_FXSTATE=frame:value` sets their state.
- LEFT: Sniper 030+'s BouncingBulletTracer (CreateEffectFromCollisionToCollision @0x180c9ea30: spawned along the
  segment, stretched by length / effectLength): its prefab has no particles, so the streak stand-in stays.
- DONE (2026-11-18): Boomerang hand switch (FlipFollowPath.Flip @0x180c81de0): flipTowerDisplayX mirrors
  the tower's model (`AnimModel::mirror_x`, culled parts swap sides) and effectOnFlip
  (AmbiRangTransformation) plays at the tower on a switch (weapon `flip_fx`; main.rs watches each tower's
  hand). Autotest: `RRBTD6_FLIP=<frame>` switches every tower's hand.
- DONE: Desperado 5xx Blazing Sun muzzle flashes (TheBlazingSun.ProjectilesCreated @0x180c961a0: the
  ejectEffect under stacksToBurn stacks, the overheat one from there; weapon `blazing_fx`).
- DONE: MOAB Takedown hooks' HookHit at the snap (the hook projectile's CreateEffectOnContactModel;
  takedown `hit_fx`, game.rs hooks_step, display only).
- DONE: Dark Shift / Spirit Walk effects (StartDarkshift @0x180e22bd0 disappearEffect at the old spot,
  EndDarkshift @0x180e214a0 reappearEffect at the new one; darkshift `out_fx` / `in_fx`).
- DONE: Turbo Charge / Perma Charge projectiles (TurboMutator.Mutate @0x180e7ac90: each weapon's projectile
  takes projectileDisplay while the ability runs; turbo `display`, main.rs `proj_look` by uid at creation).
  The six ability rang / glaive displays exported (sprites + particle trails; export_particles
  `proj:<prefab>` adds one projectile's particles to proj_index.json).
- DONE: Ice Monkey frozen platforms (FreezeNearbyWater.FilterTower / ZoneEnter / CreateMutator
  @0x180d24fd0 / @0x180d258d0 / @0x180d24dd0: a land tower in a water area inside the zone gets a mutator
  whose DisplayModel is freezeAsset, ShowDisplayForTerrainModel water): `Game::frozen_platform`, tier
  `freeze_fx` (FrozenPlatform, Herald of Everfrost's, Silas'), main.rs keeps it under the tower.
- DONE: Pre-emptive Strike's launch effect (PreEmptiveStrikeLauncherModel.ejectEffectModel at the launch
  point, tier `preempt_fx`); Desperado's Vigilante buff display while the buff runs (buffDisplay,
  `Game::vigilante_active`, tier `vigilante_fx`).
- Re-exported with Animator states: the 58 plain / projectile effects with an Animator (BeastMergeFx, Sun
  Temple / True Sun God transformations, Magus Perfectus' phoenix...) and the tier_* effects of the 12
  towers that have animated ones (Ice Monkey, Mermonkey, Geraldo, Tack, Bomb, Desperado, Sub, Silas, Wizard,
  Ace, Corvus, Druid).
- DONE: ability support zones' displayModel on each tower they buff while they run (support `display`,
  `Game::zone_displays`): Thunder's Decree (ThundersDecreeAbilityOnTowers), Naval Tactics
  (NavalTacticsBuff), Pat Fusty's Rallying Roar (RallyRoarBuffFX, exported).
- Audit entries already drawn: Paragon investment orbs, Acidic Mixture / Berserker Brew bubbles, Sub
  submerge pulses.
- DONE: Legend of the Night's immunity effect (Immunity.SpawnEffects / RemoveImmunity @0x180e36a20 /
  @0x180e36740: effectModel at each Map.GetTrackEndPoints point while leaks are forgiven; ability
  `immunity_fx`). Checked: spawns at both of Enchanted Glade's track ends (under the tree canopy there) and renders
  (purple ring and streams) spawned mid-map.
- DONE: CritRoll / CritRollWithDistance's display (Desperado's CritText, Projectile.ChosenCritDisplay):
  "Crit!" where a rolled crit lands (weapon `crit_roll_text`, display only). STAND-IN: once, at the hit
  that rolls it.
- DONE: Spirit of the Forest's vines (SpiritOfTheForest.AddObjectAtPosition @0x180d92f10): spirit_grow makes
  each object's three draws in ring order (as before, only taken: the same sequence) and keeps the object
  (list by band from the tower: closeRange / middleRange / far; entry (int)(count x d), rotation and scale
  min + d x (max - min)) in `Tower::spirit_objs`; main.rs shows each as its effect (the nine
  SpiritOfTheForestVines* prefabs, exported).
  The Druid Paragon's RootOfAllNatureVines* and the Spike Paragon's carpet (MMMCarpetOfSpikes1-4;
  SpikeParagonDamageZone.AddObjectAtPosition @0x180d8dd10: one list for every band, second draw unused)
  likewise. STAND-IN: the Spike carpet's rotation is its position's own (none in the clone's positions: 0).
- DONE: merged Beast Handler pets' looks (ContributionMutator.Mutate @0x181208b50: the display step with the
  highest percent <= (power - basePower) / (maxPower - basePower) once above 0; pet power `steps`, models
  from models/extra); a merged pet's Great White grab uses the step's projectileDisplay (Tier2 / Tier3
  sharks). Unverified on screen (needs a merge). LEFT: the step projectileDisplay on the pets' other shots.
- DONE: the Great White / Orca / Megalodon's held bloon (GwEffect `kind` at its `pos` while not exited) drawn
  as a bloon, beside the vines' stand-ins; the shark itself (CreateGreatWhiteEffectModel.display, exported
  animated to models/extra by export_pending_models) playing its thrash clip, pitched -90 about x (INFERRED:
  the prefab lies along +y like the projectile prefabs; drawn upright it sat ~200 px off the bloon).
  Its states (GreatWhiteEffect.Initialise @0x18102c170: bitingAnimationState 4 at once; exit 5 when it lets
  go) from the display's own Animator (tools/assets/export_display_states.py: 4 Thrash, 5 Fall): Thrash
  while holding, Fall once from the exit. STAND-IN: Thrash's phase is the sim clock, not createdAt.
- FIXED: the Sun Temple played SunTempleTransformationFx for every tier; each MonkeyTempleModel's own
  effectModel / towerEffectModel now (temple `fx` / `tower_fx`: True Sun God 5xx, 420, 401, 402's
  transformations).
- DONE: particle NoiseModule (export_particles `noise`, particles.rs): per-axis strength (/ frequency with
  damping), octaves, scrollSpeed, positionAmount, as extra velocity. STAND-IN: smoothed value noise, not
  Unity's curl noise. Re-exported: the 117 effects that had it (or a stale SubModule) and the Corvus /
  Geraldo / Psi / Tack tier effects, and the 21 maps' ambient effects with it.
- DONE: Size / Rotation / Color by Speed (`size_speed`, `rot_speed`, `color_speed`: the curve at the speed
  placed in `range`); their 34 effects and 4 maps re-exported.
- DONE: TrailModule (particle mode): each trailed particle (ratio) keeps its points (minVertexDistance apart,
  lifetime x its lifetime), drawn as a camera-facing strip with the renderer's trail material
  (m_Materials[1]: renderer `trail`), widthOverTrail x the particle's size, colorOverTrail x colorOverLifetime
  (x the particle's colour, inheritParticleColor); render mode None systems draw only their trails. 44
  effects, 4 towers' tiers and 10 maps re-exported. STAND-IN: ribbons modes and dieWithParticles false
  (trails fade with the particle) aren't followed. Unverified on screen in detail (small at map scale).
- FIXED: Shader Graph materials keep stale _SrcBlend / _DstBlend (Standard's One / Zero): the blend now
  comes from the shader's own pass (`shader_blend`, parsed form rtBlend0): ParticleGlow is SrcAlpha / One,
  additive. 120 ParticleGlow systems (Geared, Castle Revenge... ambient sparks, tier and projectile
  effects) drew as dark opaque streaks; 96 effects, 6 towers' tiers and 8 maps re-exported.
- Spike Paragon carpet rotation: each piece takes its position's segment heading (Tower `spirit_rot`,
  display only; INFERRED: PathSegment.rotation as atan2 of the game y-up difference to the next point).
- DONE: effect layering: `Particles::set_back` / `draw_back` draw an effect before the bloons. The vines'
  back display (JungleVineGrow*), Spirit of the Forest / Paragon carpets and frozen platforms are there;
  the stand-in bloons draw among the bloons and the vines' front over them (was: every effect over the
  bloons). Other effects still draw after the bloons (no depth test).
- ExternalForces: no ParticleSystemForceField / WindZone in the scenes that use it, so ignoring it is the
  game's look (now in SIMULATED). CustomData: cleared by the re-exports. No exported effect lists an
  unsupported module now.
- FIXED: RiptideAura (the 0-3-x+ aura's main effect, sprites + wake mesh) was never exported (only its
  split); exported, and the aura now shows travelling and growing (screenshot check). Audit: every effect
  name game.json references exists under effects/ or models/extra (scratch fx_audit).
- DONE: Sniper 0-3-x+ bounce tracer (CreateEffectFromCollisionToCollision @0x180c9ea30): the
  BouncingBulletTracer's Tracer sprite (1.11 x effectLength, pivot centre) stretched from the last
  collision to this one, faded by its colour animator over 0.3 s (projectile `bounce_tracer`,
  Projectile `tracer_hits`, display only). FIXED: every instant shot drew a muzzle-to-target streak the
  game doesn't have (its shots show only the muzzle flash); gone. Plain lines without a LineEffectModel keep
  the stand-in streak.
- Gallery sweep (2026-11-19): all 26 monkeys at 000 / 300 / 500 / 030 / 050 / 003 / 005 / 520 / 052 / 205
  (Buccaneer and Sub on Lotus Island) and every hero at level 1 (Brickell on water): every model renders
  (no fallback cubes / spheres), right per tier. Every hero at each level its model changes (one run
  per level): all right. Gallery fixes: hero level keys ("1000" = level 10, was read as 1-0-0) and the
  placed tower, not the pet it makes (Corvus's Spirit took the tiers).
- Firing sweep (2026-11-19): all 26 monkeys maxed down each path (5-0-0 / 0-5-0 / 0-0-5) firing at a
  Ceramic stream for 150 frames, Sub / Buccaneer on Lotus Island: projectiles, hits, explosions, auras and
  ground effects all draw, nothing broken found. (The brown hand in screenshots is the mouse cursor.)
- FIXED (user report, 2026-11-19): Mermonkey 3xx-5xx's eight tentacles (attack displays TentacleBase*)
  stacked unseen: each rests along up turned by its RotateToTargetAttackOffsetModel.startRotation until its
  attack aims (RotateToStartingPoint @0x180ddb3f0: 22.5 + 45 x n, fanned around the tower), and with no
  states.json their idle fell to clip 0 (TentacleRespawn1, underground); idle now also takes a clip
  containing "Idle" (TentacleIdle1). Screenshot check: the ring shows at 3xx / 4xx / 5xx.
- FIXED (user report): Beast Handler birds (Gyrfalcon, Horned Owl, Golden Eagle, Giant Condor, Pouakai)
  idled on their Snatch clip (clip 0, no "Idle" clip) and only a clip named exactly "Snatch" played as the
  attack: idle falls back to a "...Hover" clip, the attack to "...Snatch", and
  tools/assets/export_display_states.py writes their states.json from their own Animators (entry Hover;
  parameter 1 Fly, 3 Snatch, 4 Placement). Screenshot check: Pouakai / Condor wings move between frames.
- Paragon sweep (2026-11-19): all 14 Paragons at degree 1 and 100 fighting a Ceramic stream (Sub /
  Buccaneer on Lotus Island): models, degree swaps (Glaive Dominus, Bomb Paragon add-ons), carpets, orbits
  and shots all draw; nothing broken found.
- FIXED (map sweep, 2026-11-19): Town Centre and Another Brick drew with no ground (black). Their
  terrain is static-batched ("Combined Mesh (root: scene)"): export_model now takes a renderer's
  m_StaticBatchInfo submeshes [firstSubMesh, +subMeshCount) and leaves the shared mesh's vertices
  (already world space) untransformed; it paired submeshes from 0 and transformed them again. Both
  maps' scene models re-exported; screenshot check: ground, coast and track draw.
  A scan of every map scene for static batching found four more (Bazaar 21 renderers, Karts n Darts 4,
  Three Mines Around 6, Tree Stump 3), re-exported: their crates, barrels and logs were missing or
  misplaced (Tree Stump drew one log in the wrong place and stray patches).
- FIXED (map sweep): map parts with a transparent standard material drew opaque (Midnight Mansion's
  LightningStrike window flashes, URP Unlit at 29% alpha, were solid cyan blocks):
  tools/assets/export_map_blend.py writes each map's blend.json (transparent materials: _Surface 1, a
  transparent keyword or queue >= 2500; add when _DstBlend One), and render3d draws those parts alpha /
  additive after the opaque ones (Model::draw_blended; kept out of the static-map batches).
- FIXED: export_model.export_texture falls back to a material's other colour textures (custom shaders:
  Midnight Mansion's portals' _Swirl_Texture; they drew plain white). FIXED after: "Shader Graphs/Swirl"
  joined export_model's TRANSLATED set, so the portals run their own shader (cyan rotating swirl).
- FIXED: map props never moved (map models were static). tools/assets/export_map_motion.py writes each
  map's motion.json: every enabled scene Animator's layer 0 default-state clip (or a
  PlayableAnimatorSimple's own clip, its random start and speed range) as the clip's own cubic
  transform curves on the object's subtree, plus the skinned meshes whose bones are in it (rest
  pose checked against the exported model, max error 8e-06). renderer/src/map_motion.rs moves the
  rigid parts with their node and re-skins the skinned ones each frame (home_world's evaluation);
  those parts (motion_paths.json, Model::dynamic) stream instead of joining the static map
  batches. Covered Garden: the pond fish swims its 30 s path, lily pads drift, trees and bushes
  sway. "unlit/Flag" (the fish's wiggle) joined export_model's TRANSLATED set. Needs a map model
  exported with part paths (meta.json "path"; the older 78 re-exported). The clock is game time
  since the map's load, as the effects' (scaled time: fast forward, paused behind a menu).
  STAND-IN: GameObject-toggle and material curves aren't played; triggered states (removeables'
  R1move...) aren't driven.
- FIXED: Monkey Meadow's broadleaf trees (BunchTree) stood still while its pines swayed. Their skinned
  meshes have one bone per vertex, so Unity stores no BlendWeight channel and export_map_motion.py
  dropped them; it now reads the BlendIndices from the raw vertex data (export_animated.py's
  single_bone_indices) with weight 1. 25 maps gained swaying parts (Monkey Meadow 25 -> 55, In The
  Loop 0 -> 32, Party Parade 0 -> 35, Lotus Island 33 -> 73, Tree Stump 36 -> 67, ...). BTD6 has no
  foliage wind shader: the trees use NinjaKiwi/BTD6/UnlitWithDiffuse, and the sway is each tree's
  PlayableAnimatorSimple clip (2.46 s loop on RootJnt/MidJnt/Branch joints, random start, speed
  0.8-1.2). Setup now runs export_map_motion.py and export_map_blend.py (extract_all map_props step);
  before, only installs where they had been run by hand had motion.json / blend.json.
- FIXED: 157 skinned map parts on 21 maps stayed still because export_map_motion.py's rest-pose check
  rejected them (Candy Falls 44, Tinkerton 43, One Two Tree 14, X Factor 11, Three Mines Around 9,
  High Finance 7, ...). Three causes, all fixed; now no map skips a part (max rest error 1.5e-05):
  1. export_model.py drew one-bone-per-vertex skinned meshes (no BlendWeight channel) by the
     renderer's own transform. Unity skins them with their bones, and the two differ wherever the bones
     were moved after binding: Candy Falls' candy floss trunks and middles stood 120-210 units from their
     tops, Firing Range's flags, Tinkerton's orange trees and helper robots, High Finance's park trees,
     One Two Tree's advent trees, the Polyphemus eye lids and Encrypted's hands (now below ground until
     their easter egg) were off their rigs. Map scenes now skin them (export_model.SKIN_ONE_BONE); 39 map
     models change, only those parts' positions (others by f32 rounding, <= 3.1e-05). Home world pop-ups
     and projectile prefabs keep the old pose for now: LEFT, see below.
  2. Several renderers share one scene path (Cargo's two MerchantYellowFlag, X Factor's BunchTree 1s,
     Firing Range's flags): the exporter paired each with the first part at its path. It now takes the
     unclaimed part that matches, and motion.json names its model part ("slot"; map_motion.rs).
  3. Nested rigs (Trickytracks' 39 grass tufts: an AnimLayer Animator above each Grass@Wave one;
     Kart's flags, Covered Garden's pond bushes, Tinkerton's orange tree, Encrypted's coffins): a mesh was
     skinned by both rigs and the later one won, so the outer motion (the grass's offset sway) was lost.
     Each transform now belongs to its innermost rig, which hangs from the enclosing rig's animated node
     (motion.json "within"); the outer clip's constant channels inside move to the inner rig.
- FIXED: euler rotation channels (attribute 4: 22 maps' clips, the home world's) turned in glam's ZXY
  order (qz qx qy) instead of Unity's (qy qx qz, export_animated.euler_quat): at clip start 20 of 48
  multi-axis euler nodes matched their scene rotation with Unity's order, 3 with the old one.
  home_world::local_pose uses EulerRot::YXZ (y, x, z).
- FIXED: export_model skins one-bone skinned meshes by their bones everywhere (SKIN_ONE_BONE is always
  on), not only in map scenes. The home world's static copy moves only in those parts: Monkey Sub
  830-914 units, Bomb Shooter's cannonball 89, the Boomerang pop-up's face and eyes 16-49, Ninja's eyes
  20, Patch's scroll 51 and face 1.5-3, the quest monkeys' phone / mouth / features 1.4-35 (others
  identical; idx.bin and normals.bin byte-identical). All of these sit under the pop-ups' and quest
  monkeys' subtrees, which home_world hides for their export_animated models (already skinned so), so
  the home world looks the same; the static copy is now Unity's pose too (home 3).
- FIXED: projectile prefabs (export_projectiles -> export_model prefab mode) are posed as their Animators
  leave them, not as the prefab saved them (export_model.settled_pose): from the controller's default
  state along exit-time transitions without conditions, to a looping state's first frame or the last,
  held, frame of a state nothing leaves (a PlayableAnimatorSimple: its clip). Unity never shows the
  saved pose of transforms a playing clip binds. Of 357 mesh projectiles 24 change, all skinned, each
  now equal (max vertex error < 1e-4, mapped by the prefab root's transform that export_model drops) to
  that clip frame of export_animated's bake; before, the nearest frame of any of their clips was (max
  error): Blade Trap V2 / Activate V1 / V2 (Idle / attack loop) 2.0-2.4, Tube of Amazo Glue (Idle) 0
  but of ParagontotemExit, Coffin Drop (CrateLandedIdle) 103 (it hung 77 below ground; skinned without
  the clip, 113 up at the drop's start), Pinata Cash Drop (landed) 0 but at the drop's start 92 up, the
  Sniper Paragon crates (dropped, then opened) 1.9 / 24, Cash Drop's crate 1.1, the Beast Handler's
  Great White / Megalodon / Orca (default Launch, held) and Barracuda / Piranha (LaunchFly, held) 0
  but of other states (NoGrab-Scale, Idle) / 9, Mermonkey's and the Portable Lake's tentacles (the
  attack's end, under water as at its start) 26-33. extended_towers 5 exports projectile meshes with
  skinned parts again (drop_skinned_projectiles).
- FIXED: projectile displays with an Animator were drawn still (their settled pose). Unity plays its
  states from when the display is made, so now (export_projectiles.py, extended_towers 6) every mesh
  projectile is offered to export_animated.py with RRBTD6_ANIM_TIMELINE: the prefab placed as
  export_model's prefab mode places it (root position / rotation dropped, scale kept) and meta
  "timeline" from export_model.state_chain (settled_pose's walk: default state, exit-time
  transitions without a condition, a PlayableAnimatorSimple's own clip): the states before the last,
  crossfades included, baked as one clip "_Timeline", then the last state's clip from its entry at its
  speed, looping or held. Written to models/projectiles/<name>/anim (anim/none when there is no
  such Animator). main.rs draws those as AnimModels at AnimModel::timeline_pose(age). 44 of 303
  mesh projectiles: the Cash Drop / Supply Drop / Sniper Paragon crates and Coffin Drop fall and land,
  Pinata Cash Drop falls, Mermonkey's and the Portable Lake's tentacles attack, Blade Trap places then
  loops, the Great White / Megalodon (speed 2) / Orca, Barracuda and Piranha launch, the Spike-o-pult
  balls and Juggernauts spin, Bloon Traps, Amazo Glue, Camo Trap (its 0.25 s crossfade), MOAB Mine,
  Lightning Rod, Energy Net Trap, Kinetic Charge drone. Checks: the last state's first frame equals the
  still export exactly (Coffin Drop 0.0); away from a state change every "_Timeline" frame equals the
  game's own clip frame baked plainly (export_animated without the timeline, mapped by the root's
  transform) to < 1.2e-6 (Coffin Drop 157 frames, Camo Trap 16, the para crates 58, Blade Trap 59; the
  frame at a hand-over shows the leaving state's end, as Unity at its exit time); every one of the
  44's settled frame equals its still export part for part (< 8e-6). In the client (autotest with
  RRBTD6_PROJ_ANIM_LOG=1: each drawn animated projectile's clip, time and posed height range) against
  the baked frames at that clip time: Elite Sniper's Supply Drops (1345 poses, the crates falling from
  y 150 to the ground by 2.1 s, then held) within 0.005, Mermonkey 4xx / 5xx tentacles (90) within
  0.033 (the log's 4-decimal times on the fast slap), XXXL / Bloon Trap loops (1494) 0.0000.
  STAND-IN: MOAB Mine's randomStartTime phase comes from the projectile's uid, not Unity's Random;
  crossfades blend each transform's position / scale linearly and rotation by nlerp (Mecanim's
  weighted blend; only Camo Trap has one). LEFT: a prefab's second Animator isn't played (Energy Net
  Trap has two on twin "EnergyNetTrapGeo" objects: the first only); a pooled PlayableAnimatorSimple
  with resetOnEnable off (Blade Trap Activate, Piranha) may resume where its last use stopped in the
  game: each display starts at 0 here.
- LEFT: export_model's skinned parts with normals.bin (only Quarry's waterfall top) keep unskinned mesh
  normals.
- FIXED: particle shape rotation (ShapeModule.rotation, 364 systems in 69 effects with 2-3 axes:
  Diamondback, Curse, EmoteConfettiGun / Celebration, AdmiralAerialPlacement, DarkRitualExplosionFx...)
  turned in glam's ZXY order (qz qx qy); it is Euler angles in Unity's Transform order (qy qx qz; the
  editor draws the shape with Quaternion.Euler(rotation)): particles.rs EulerRot::YXZ (y, x, z). With z
  = 0, as in all of them, the old order was qx qy. Checked the rest: startup.rs euler(), particles.rs'
  euler tracks, mesh particles' 3D rotation and RotationCache's Euler(60, 0, -a), export_animated /
  export_model euler_quat and export_home_buttons are Unity's order; orbital velocity turns x, y, z
  separately per frame (dt-small angles, order immaterial to first order); the UI only turns about z.
- Checked, left as is: Geared's dark blobs are its below-map Cloud1 layer (near-black blue by design).
- LEFT, rest: Metamorphosis / Phoenix Rebirth / Primordial Wrath switch effects (mechanics not simulated). Selection-only
  markers (target reticles, patrol points, Beast leash lines) are UI.
- Exporter fixes: export_particles.load_bundle uses _bundle_cache first, dependencies included (UnityPy
  reports a failed decompression as a parse error and loads nothing, so the MemoryError fallback never ran);
  file keys there can be ints (`str(k).lower()`: particle meshes and nine effects failed on it).

## Geraldo items, Powers and placeables (2026-12-08)

Every Geraldo shop item (16), Power (28) and what they put on the map, against the game's data
(game.json `geraldo` / `power_projectiles` / `power_towers`, powers.json, the prefabs) and what the
clone draws. Check with the autotest hook: `RRBTD6_AUTOTEST=<png> RRBTD6_TOWERS=Geraldo
RRBTD6_PLACE=300 RRBTD6_GERALDO_LEVEL=20 RRBTD6_CASH=1e7 RRBTD6_USE="ShootyTurret@n200;power:MoabMine@t550;..."`
(`@x,y`, `@t<track distance>` or `@n<distance>`: the first spot near it that takes it).
Status: **shown** = model + effects as the game; **model** / **FX** / **anim** = that part missing.

| Item / Power | What it places | Model | Effects | Status |
|---|---|---|---|---|
| Shooty Turret (L0 / L13) | sub-tower ShootyTurretLegs + Top / V2Top | subtowers/ | PlacementEffect | shown; placement clip once the model is re-exported (setup extended_towers 10) |
| Stack of Old Nails (L0/13/16) | track pile, pierce sprites OldNailStack / Plus / NailMine | projectiles/ | NailMineExplosion (L16 expire) | shown |
| Creepy Idol (L0/12/18) | sub-tower CreepyIdol | subtowers/ | ExplosionSmall on expire (L0/12) | shown (IdolEnter plays as its first clip) |
| Jar of Pickles | buff on a tower | - | PicklesBuffFX on the tower | shown (43cb9202) |
| Rare Quincy Action Figure | sub-tower | subtowers/ | PlacementEffect, round-end RareQuincyFigureIncreaseFx | shown; turntable + figure spin (CustomRotationSimple, spin.json) after setup gpu_assets 12 |
| See Invisibility Potion | buff | - | SeeInvisibleFX | shown (43cb9202) |
| Tube of Amazo Glue (L0/17) | track projectile TubeOfAmazoGlue | projectiles/ (animated) | - | shown |
| Sharpening Stone | buff | - | SharpeningStoneBuffFx | shown (43cb9202) |
| Worn Hero's Cape | tower becomes a Super Monkey | (the tower's) | WornHerosCapeTransformation (effectAtTowerId, SpawnEffect @0x180fa23b0) | shown after setup particles 6 (was UpgradeEffect) |
| Blade Trap (L0/15) | track projectile BladeTrapV1 / V2 | projectiles/ (animated) | - | shown |
| Bottle of Hot Sauce (L0/16) | GerrysFireSprite orbiting the tower | subtowers/ | MolotovExplosion place / expire, HeatItUpMonkeyBuff | shown |
| Fertilizer | buff | - | FertilizerStinkLines | shown (43cb9202) |
| Pet Rabbit -> Wererabbit | sub-tower GeraldoRabbitPetDisplay; 4 merge into Wererabbit | subtowers/ | effectDuringMergeId while they walk together | **FX + anim**: the clone merges at once (sim: P-RABBITMERGE), no walk, no merge effect |
| Rejuv Potion | lives | - | CreateTextEffect "+<lives>" (RejuvPotionTextUp) at the origin | **FX**: text prefix is a string literal not resolved for this build (tools/il2cpp/literal.py slots are older) |
| Genie Bottle (L0/18) | sub-tower GenieBottle + air unit GenieMonkey | subtowers/, air/ | PlacementEffect | shown (the Placement state plays the idle clip) |
| Paragon Power Totem | sub-tower | subtowers/ | PowerPlacement, SellEffect on expire | shown; its entry clip (default state IdolEnter = ParagonTotemPlacement, then Idle on exit time) plays once re-exported (export_animated.py: a plain Animator's entry clip is the place role) |
| Road Spikes / Glue Trap / MOAB Mine / Camo Trap | track projectiles (HotSpikePile_n, PlaceableItem*) | projectiles/ | PowerPlacement; MOAB Mine ExplosionLarge | shown |
| Cash Drop | crate CashDropCollect | projectiles/ (animated fall) | CashUp text on pick-up | shown |
| Monkey Boost / Thrive / Dart Time / Super Monkey Storm | full-screen effect | - | MonkeyBoostFullScreen (lifespan 15 s), ThriveFullscreen 2 s, PowerFullScreenFlash 10 s, SuperMonkeyStorm 5 s | shown after setup particles 7: the flash fades by its clip's SpriteRenderer m_Color track (now exported, attr 7); Fullscreen Scene displays face the camera (set_Rotation's sprite rotation when isFullscreen) and stay for the EffectModel lifespan (main.rs power_fullscreen, Particles::spawn_fullscreen); OffsetTowardsCamera (500 toward the camera) and FullScreenEffectLayout (corners +-yOffsetDist; its X offset / scale branch is off on PC) are applied. Thrive's mirrored coin burst starts at the top-right corner, under the shop panel, as the clip places it |
| Banana Farmer, Cave Monkey | power towers | models/<name> | PowerPlacement | shown |
| Spooky Creature, Pontoon, Portable Lake, Battle Cat, Energising Totem, Tech Bot, Sword of Power, She-Ra, Skeletor, Super Monkey Beacon, Monkey Boost Pro | power towers | models/<name> | PowerPlacement / their own | placeable (Spooky now; the others after setup game_data 26: decks' newAreaType, abilities' expire_after, the totem's rounds) |
| Tech Bot Prime | power tower | models/<name> exported | TSMThemeTechBotPrime / TechBotAmbushNetwork (Auto / Manual buttons, the ambush bot point) | placeable; AmbushBot sub-towers spawn at the picked point |
| Portable Lake Pro | power tower | models/<name> exported; Hovercraft air unit (PlaceableItemPortableLakeProHoverboat) | PowerPlacement / their own; DoorGunner / Deploy helper texts (HoverduckySelect / DisembarkHoverducky) | placeable; carried tower drawn at the Hovercraft's xy on the ground (its z not lifted); "+cash" texts at round end; the sinking display (MakeshiftAreaTowerDisplay) not drawn |
| Banana Farmer Pro | power tower | models/<name> exported | TSMThemeBananaFarmer (its TSMActionButton picks the regrow farm) | placeable; RegrowBananaSkin / CamoBanana drawn with their own displays (BananaRegrow / BananaCamo, bloon_models 11: build_display_plan walks power_towers); scoops (state 1) and turns to each banana it collects (CollectCashZone.PlayAnimation, P-COLLECTROT); upgrade icons for every Pro Power (game_data 52 / frontend 20). Not drawn: the regrow link's dotted line and the linked farm's marker (TechBotLineMarker / TechBotSelectedTowerMarker, not exported; Tech Bot links too) |
| Dungeon Statue | Dark Dungeons map machine | no display | none | not a player Power (map feature, MAP_FEATURES.md) |
| Health / Stamina Potion | Frontier only | - | Frontier*FullscreenFx | not usable outside Frontier (HealthPotionModel / StaminaPotionModel not built); their effects play as full-screen displays once used |

Left, with reasons: Gentleman Gadgeteer skin variants of the
shop items (Gadgeteer* prefabs) aren't swapped in; the rabbit merge and Rejuv text above; 5 power
towers wait on the sim. Setup re-run needed for the fixes marked above: game_data 26 (decks' area for Pontoon / Lake; buff_fx /
effect_fx), particles 7 (the cape's effect; colour tracks, OffsetTowardsCamera and FullScreenEffectLayout for full-screen effects), extended_towers 10 (Geraldo item models re-exported with
clip roles), gpu_assets 12 (spin.json for sub-towers); then `sh tools/publish_data.sh`
(test_data_pack checks the tools' versions).

## Audit entries that aren't gaps

- `CreateEffectOnExpireModel`: read for projectiles (`expire_fx`) and sub-towers (`expire_fx`); the
  audit's text match misses the long type name.
- `CreateTextEffectModel`: banana and cash pick-up text is drawn (`cash_pops`, CashUp).
- Fan Club "projectiles" SuperMonkey / PlasmaBlasts: the fan monkeys' looks, drawn from `models/fans`.

## Left

- Need mechanics the clone doesn't simulate: D&D Monke's `MagicBarrierDisplayModel` (barrier near the track's
  end), Pat Fusty's `BigSqueezeFortifiedEffectModel` (MetalBandDropFX when a fortified MOAB's band drops),
  the Great White pet's `CreateGreatWhiteEffectModel` (grab / drag / RetreatFx), the Sheriff's
  `ControlledEffectZoneModel`, Silas' `DetonateEffectModel` (Frostbite detonation; damage, not only display).

- `MalevolenceFx` / `MalevolenceSpellCast` (Corvus) exported to effects/, not drawn: the clone doesn't
  simulate the Malevolence spell (its display shows while that attack isn't paused).
- Model transforms: every TowerModel's body DisplayModel has scale 1, no positionOffset and displayScale 1
  (checked 2026-11-17 over all 2508), so a body's size and offset are its prefab's transforms, which the
  export bakes in. Extras use their DisplayModel scale. The FX capture covers particle systems only.

## Done (2026-11-16)

- Projectile emit effects (`ProjectileCreateEffectOnEmitModel`, `emit_fx`): Herald of Everfrost's hailstorm,
  the Sub's airburst muzzle flash.
- Monkey Fan Club (Dart 040 / 050): the transformation cloud on each fan as it turns and as it turns back
  (effectModel, endDisplayModel), the pulse circles on each fan meanwhile (effectId), and the leader's own
  pulse on the tower that used it (effectLeaderId; `Game::fan_leaders`).
- Mermonkey x-x-4 / x-x-5's Trance Totem: as it attacks, its siren spiral plays on the Mermonkey
  (`CreateEffectOnParentOnAttackModel` on the totem's attack, tier `parent_attack_fx`; main.rs watches the
  totem's attack_t restart).
- Skywarden x-5-x's lightning-rod zaps draw its `PointLineEffectModel` line (LightningLarge3, a sprite strip
  tiled every 85.19 along the zap; tier `point_line`, pushed in `rod_zap_line`; the beam loader now takes
  sprite displays too).
- The Rare Quincy Action Figure plays its round-end effect (`CreateEffectOnRoundEndModel`, tier `round_end_fx`).
- Drones (Drone, Drone Swarm, Gyrfalcon) play their `CreateEffectOnAirUnitDestroyModel` effect (SellEffect)
  where the air unit is when they expire (sub-tower `air_destroy_fx`).
- Heli x-3-x+ keeps Downdraft's gust on its helicopter (`CreateEffectOnAirUnitModel`, tier `air_fx`).
- Beast Handler pets now play their tier's BeastUpgradeFx when the handler upgrades (sub-towers' own
  `upgrade_fx`). (`TranceGroundEffect`, Mermonkey x-x-3:
  a weapon's EjectEffectModel, played per shot; now at range / displayRadius too.)

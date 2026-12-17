# Visual parity (placeholders and per-tower status)

Branch claude/visual-parity-f9edbe (2026-12-14). Scenarios for real-game screenshots + fx captures:
`tools/mod/scenarios/visual/vis_<tower>_<tiers>.json` (270; recorded by the main session into
UserData/SimRecorder/vis_*; compare with RRBTD6_AUTOTEST screenshots / RRBTD6_FXDUMP).

## Placeholders removed (render-only)
- Bomb / mortar / cluster explosion discs, Ring of Fire disc, brew-splash disc: gone. The game's own
  effects (contact / expire / fraction fx, the shot's display prefab) already play; FXDUMP shows
  ExplosionSmall (Bomb Shooter), RingOfFire/Flame + HotSpotGlow (Tack 5-x).
- Plain Line-emission tracer (no LineEffectModel) and the particle-only area disc: removed. A 24-tower x
  3-path scan never reached the area disc; the game draws nothing for them.

## Placeholders kept, with reason
- Ice Monkey frost blast disc: gone (bursts are never filled); the real Permafrost effect plays from the
  eject effect (fx_audit IceMonkey 500/050/005 clean; vis_icemonkey_000 has Permafrost).
- Heli height 40 (P-HELIHEIGHT): closed 2026-12-17 (vis_heli_pos: HM z 250; screenshot at rec frame 210 puts the
  heli at its sim ground position, 504 px predicted vs ~480-490 seen). The tilt shift cancels the height, so any
  height shows the same; only draw order depends on it.
- Frozen / glued bloon tints: checked 2026-12-17 against vis_frozen_ice / vis_glued_glue (22 screenshots each): the
  real frozen bloon has the ice cap overlay and the glued one the goo overlay; the clone draws the same overlays
  (the tint is only a fallback when an overlay prefab is missing). Nothing to change.
- Sentries grey copies: 2D debug view only; 3D draws their own displays (checked, Engineer 0-5-x).
- Mortar marker size, others in main.rs: listed with their reasons in the code.

## Per-tower status
Pending the vis_* recordings; Bloonscrapper hover (x-x-3+) in progress (white streaks at vehicle centres).

## Findings 2026-12-15 (tools/mod/fx_audit.py: real vis_* .fx effect roots vs ours)
- EjectEffectModel muzzle flashes were only played for range-linked shots; now Game.muzzle_fx (all aimed
  weapons, turned to the shot; blazing_fx for the Desperado 5-x-x). Sniper / Mortar / Dartling / Desperado flashes appear.
- Effect names the game gives as projectile-display prefabs (FireballExplosionSmall...) resolve to effects/proj_<name>
  (particles::effect_dir); extract_all `particles` 8 also exports every [effect, scale] of *_fx lists (GlueSplatter,
  FireballExplosionSmall...).
- Fixed 2026-12-15 (batch 5): aircraft displays play their air_<display> particles (Ace SkyShredder smoke trails);
  sub-tower displays play sub_<model> (new exporter job `sub:`: Engineer Sentry Paragon turret lightning, Wizard Lord
  Phoenix); exporter picks the Effects-folder prefab of a name with variants (GlueSplatter, IceShards, SuperBrittle,
  CallToArms) and, for a projectile whose own prefab has no particles, the same-named Effects prefab (Druid
  BallLightning); particles: EmissionModule.rateOverDistance implemented (PermaChargeRang's trail emits only while it
  moves). extract_all `particles` is step 11 (rebuild the hosted data pack).
- Fixed 2026-12-15 (batch 6): WallOfFireExit also at a kept wall's lifespan end; fraction effects also fire on the
  pierce used and when the projectile goes (UltraJuggernautCloud, Ace pineapple ExplosionLarge); Mermonkey tentacle
  puddles (attack displays' joint particles) and the 5xx base whirlpool (extra displays, particles step 12); horizontal
  billboards drawn at size/sqrt(2) (BakeMesh quads; affects every flat glow / swirl / shockwave).
- Not missing after all (the 3-tower autotest was the cause; fx_audit now places the one tower where the scenario had
  it): Ray of Doom hit/beam effects, Bomb ExplosionXL, Dartling ExplosionBloontoniumMad.
- Fixed 2026-12-16 (batch 7; game_data 47, particles 13): Spikeageddon / Super Mines ExplosionMedium
  (CreateProjectileOnExhaustPierceModel's own assetId, `cpoep_fx`); Pouakai PouakaiFx (GyrfalconPatternModel
  noGrabEffectModel when a strike leaves nothing held, turned to the bird's heading); Village 5-0-0 Shuriken trail
  (same-named prefabs now get their own effect by display GUID; all-prewarm effects prewarm on spawn); Sub
  SubmergeEffect (SubmergeModel.attackDisplayPath stays on the Sub while under; pulses only SubmergeEffectModel's).
  fx_audit loads the scenario's map.
- Still open:
  - Super 5-x-x TempleArcaneBlast / TempleStormBlast / GoldenPlane: already exported; the capture's Temple has
    every sacrifice although one tower was placed, so the comparison needs a scenario that really sacrifices.
  - Skywarden arrows: proj_Sky* exported and indexed; the real captures have particles on only 9 lines
    (SkyArrow5xx WindTrail), none for the Ice / LightningArc arrows. Nothing to change in the data.
  - (closed) WaterPop: a Trophy Store pop cosmetic the recording account has equipped
    (Assets/Bloons/Graphics/Effects/TrophyStorePops), shown by the clone when enabled there.
  - (fixed 2026-12-16) a projectile's trail no longer lingers after the projectile.
- Common-tower audit (2026-12-16): Dart, Boomerang, Tack, Bomb, Ninja top/signature tiers match but
  for WaterPop (cosmetic) and ability timing. Open: Tack 5-0-0 `InfernoRingLoop` is drawn by the clone
  but absent from the real capture, although CreateEffectWhileAttacking.Process @1810f0990 spawns it
  while the attack is attacking; needs a longer capture to settle. (UltraJuggernautCloud is fine.)
- Ours-only (not in the real capture; mostly timing: abilities / placement variants): StrongerStimulant,
  BananaResearchFacilty, PlacementEffectLarge, Suction-400, MoabAssassin, ClusterExplosion, Embrittlement, IceShards.

## Track arrows (2026-12-16)

- Done: `renderer/src/game/track_arrows.rs` (display only) with `tools/assets/export_track_arrows.py`
  (game_data 48): TrackArrowData timing and colours, the TrackArrow prefab sprite, per-map overrides
  (Spa Pits 400 / 20 arrows, Sunset Gulch's two hidden paths). Rules from TrackArrowManager /
  TrackArrow are in the module's header.
- Size (game_data 49): sprite rect / ppu = 11.11 units; `Scene.PresentModels` overwrites the prefab
  root's 0.6 with the entity scale. Projectile sprites follow the same
  rule (extended_towers 11; 3 of 814 were affected: the Bomb Paragon cluster bombs, glue splatter
  layers). Mesh and particle prefabs with a scaled root are not audited.
- Not handled: MapEvent `trackArrowsOnTrigger` (Erosion, Skulltweak, Spa Pits show them again on a
  map event).
- Not checked against the real game: SimRecorder starts its round at once, so no capture shows the
  arrows. `RRBTD6_NOSTART=1` keeps the autotest before the round.

## Captures 2026-12-17 (tools/mod/scenarios/visual/vis_{arrows_*,frozen_ice,glued_glue,tack500_long,temple_sac*,heli_pos})
- SimRecorder got `pre_shots` (ms after the simulation appears; the round start waits for the last): screenshots
  `<name>_pre_<ms>.png` before the round, for the track arrows.
- Track arrows: real Tutorial / Spa Pits screenshots vs the clone: chevron size relative to the track and the
  spacing match (size fix of game_data 49 confirmed). Nothing more to change.
- Tack 5-0-0 over 1800 frames: real has no InfernoRingLoop / InfernoRingLoopExit at all (InfernoRing/Flame is the
  tower's own display; meteors, HotSpotGlow, LaveBallExplosion match). The clone no longer spawns the loop
  (main.rs); cause in the game unresolved (HasValidTarget @1810d80f0 false for the tack attack?).
- Temple (Super 3-0-0 -> 4 at frame 900 with 7 towers around -> 5 at 1500; also round 30): real plays
  ConsumeMonkeyEffect, SunTempleTransformationFx, TrueSunGodTransformationFx (the clone already plays all three,
  game.rs place_fx). No TempleArcaneBlast / TempleStormBlast / MagicBlast systems appear in either capture
  although the Temple fired projectiles, so those blasts are not shown by the game in these scenarios.

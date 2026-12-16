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
- Ice Monkey frost blast disc (game.rs emit_native, main.rs bursts): real effect not found in the data
  (shot has no effect list); check vis_icemonkey_* captures.
- Heli height 40 (P-HELIHEIGHT): needs vis_helipilot_* screenshots.
- Frozen / glued bloon tints: only when no overlay prefab exists.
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
  - WaterPop: in many captures, referenced by no model in the decoded game data (Unity side); not traced.
  - A projectile's trail lingers ~1 s after the projectile is gone; the game drops it at once (Village capture:
    every trail line full). Global behaviour, left alone.
- Ours-only (not in the real capture; mostly timing: abilities / placement variants): StrongerStimulant,
  BananaResearchFacilty, PlacementEffectLarge, Suction-400, MoabAssassin, ClusterExplosion, Embrittlement, IceShards.

## Track arrows (2026-12-16)

- Done: `renderer/src/game/track_arrows.rs` (display only) with `tools/assets/export_track_arrows.py`
  (game_data 48): TrackArrowData timing and colours, the TrackArrow prefab sprite, per-map overrides
  (Spa Pits 400 / 20 arrows, Sunset Gulch's two hidden paths). Rules from TrackArrowManager /
  TrackArrow are in the module's header.
- Size (game_data 49): sprite rect / ppu = 11.11 units; `Scene.PresentModels` overwrites the prefab
  root's 0.6 with the entity scale. Likely also true of projectile sprites whose prefab root is
  scaled (export_projectiles uses it): check against a capture.
- Not handled: MapEvent `trackArrowsOnTrigger` (Erosion, Skulltweak, Spa Pits show them again on a
  map event).
- Not checked against the real game: SimRecorder starts its round at once, so no capture shows the
  arrows. `RRBTD6_NOSTART=1` keeps the autotest before the round.

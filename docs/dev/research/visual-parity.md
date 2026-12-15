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
- Still real-only after a 24-tower x 3 audit (3000 frames, ability at 600; some are timing noise of the short run):
  Wizard 0-5-0 WallOfFireExit (exhaust_fx of the keep_spent wall; ours never plays it), Mortar 0-0-5 WallOfFireExit,
  Super 5-x-x Temple blasts / GoldenPlane / SpectreBomb (Temple sacrifice: needs other towers in the capture),
  Dartling 5-0-0 RayOfDoomHit / RayofDoomVfx (Ray of Doom ability), Dart 5-0-0 UltraJuggernautCloud, Spike 5-0-0
  ExplosionMedium, Ace 0-5-0 ExplosionLarge, Dartling 0-5-0 ExplosionBloontoniumMad, Beast 0-0-5 PouakaiFx,
  Village 5-0-0 Shuriken (a Ninja-style root: unknown source), Skywarden arrows (SkyArrow5xx, SkyLightningArcArrow,
  SkyIceArrow: the effects spawn but our arrows live too short for any particle to be emitted), Sub 5-0-0
  SubmergeEffect, Mermonkey 5-0-0 (TentacleBase500-n / MermonkeyBase5xx root particle systems: not spawned for the
  extras), WaterPop (real pop effect on water; ours the flipbook, not investigated).
- Ours-only (not in the real capture; mostly timing: abilities / placement variants): StrongerStimulant,
  BananaResearchFacilty, PlacementEffectLarge, Suction-400, MoabAssassin, ClusterExplosion, Embrittlement, IceShards.

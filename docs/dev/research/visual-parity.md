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
- Still real-only (not yet chased): Wizard Lord Phoenix particles + WallOfFireExit, Super 5-x-x Temple blasts / GoldenPlane,
  Druid BallLightning, Ace SkyShredder, Village Shuriken, Engineer SentryParagonTurret, Glue GlueSplatter,
  Boomerang PermaChargeRang, Dartling RayOfDoom, Skywarden arrows, WaterPop (real pop effect, ours the flipbook).

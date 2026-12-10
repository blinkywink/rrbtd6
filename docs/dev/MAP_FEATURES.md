# Map features: game vs clone (audit 2026-12-01)

What every map does beyond its geometry in the game, against what the clone runs. Sources: each map's
`local_extracted/maps/<key>/mechanics.json` (every game script of the scene, tools/assets/export_map_mechanics.py),
the map's `map.json` ("logic", "spawner", path data from the map dumps), the decompiles under
`research/dumps/decomp/` (addresses are the Steam build's, `tools/il2cpp/decompile.py`), and the clone's
`renderer/src/map_logic.rs`, `map_routes.rs` and `game.rs`.

Status: **exact** = ported from the decompile and matched by a recording that exercises it;
**ported** = ported from the decompile, no recording exercises it yet; **partial** = some of it; **missing**
= not in the clone. "Recordings" lists the sets under `research/dumps/recordings/pending/` that have this
map; a mechanic is only *covered* when a recording actually exercises it (said in the row). Regression
after this session's ports: maps 82/82, maptowers 96/96, mk_maps 82/82, mk_maptowers 26/26, t5_maps 24/25,
hero_maps 36/37, hero_maps2 64/65, hero_maps3 9/9, hero_maps4 7/9, hero_maps5 7/9, hero_maps6 8/9,
hero_maps7 6/6, hero_maps8 9/9, hero_maps_bm 13/14, hero_maps_mk 6/6, hero_maps_mk2 8/9, lives 398/400; every
difference is one the HANDOFF already lists as open (same first difference).
Scenarios marked **NEW** are in `tools/mod/scenarios/` and have not been recorded.

## Mechanics shared by many maps

| Mechanic | Game behaviour (decomp) | Clone | Coverage |
|---|---|---|---|
| Paths, quick tables, spawn / leak distances, untilLeak | Path / PathSegment ctor @0x180f6d050 (distanceUntilLeak), Path.spawnDistance / leakDistance | exact (imported from the 83 map dumps; import_paths.py) | every map recording |
| Chained paths (entry / exit Splitter, round-robin) | Splitter.Rout (vtable 8), Spawner.StartRound @0x180f753e0 + PathManager.Reset @0x180f6c840 reset nextPathIndex each round | exact | Balance, Workshop, Sanctuary, Ravine |
| Spawner forward splitters: AlternateRound, MoabOnly, BloonTagOnly, AlternateRoundMultiPath, BloonTag, Rule, AlternateBloon | SpawnRout @0x180f64010 / @0x180f67690 / @0x180f64160 ...; GatherMapBloonPathSpawners takes the first active PathSpawner | exact for AlternateRound, MoabOnly, BloonTagOnly, AlternateRoundMultiPath; ported for BloonTag (SkullTweak), Rule (BloonariusPrime), AlternateBloon (ShipCapture) | Bazaar, Cargo, Quarry, Erosion, BloodyPuddles, ShipCapture, BloonariusPrime, SkullTweak |
| ToggleSplitter (exit) | SpawnRout / Rout @0x180f75a90: isOn ? paths[1] : paths[0]; Map.TogglePathSplitter @0x180f603a0 sets isOn | partial: exits are round-robin over the *active* paths, which gives paths[0] while the portal is untouched (the toggle needs Ancient Portal's RegenRemovable, a player purchase) | AncientPortal (untoggled) |
| Invulnerable track stretches (tunnels) | PointInfo.bloonsInvulnerable / moabsInvulnerable, DistanceToExtraPointInfoBloon @0x180f6dc40 -> Bloon nonTargetable; Projectile.IsCollisionValid @0x180cac350 | exact | KartsNDarts, MidnightMansion, Quad, ShipCapture, DarkDungeons, ProtectTheYacht, GlacialTrail, SkullTweak, SpaPits |
| Hidden / inactive paths in targeting | PathManager.GetPathSegmentsInRange @0x180f6ba10 skips isHidden && !isActive | exact | Workshop spike |
| Areas: placement types, heights, terrain z, blockers / line of sight | Map.CanPlace, GetTerrainHeight, InputManager.QueryPlacementPosition @0x180f83240, Map.IsTargetLineClear | exact | SunkenColumns, Erosion, DarkPath, every map |
| Map.GetAreaAtPoint | @0x180f57ea0: first active area (type != 5) holding the point | exact (water range, Peninsula) | Peninsula mermonkey |
| Removeables (buy an obstacle off) | Map.SellRemoveable @0x180f5e810: cost, Map.DestroyArea of its areas, RemoveableSoldTrigger | exact (cost, areas, events; the sale lands a frame after the click, the bridge queues it); denySellIfStackedTowers, textKey popups and cost formulas not modelled | map_cracked_removeable_tw, map_encrypted_removeables_tw (harness: `# mapbuy removeable`, game model order from `# mapitem`) |
| RegenRemovable + LinearRoundBasedCost | Map.SellRegenRemovable @0x18129dfb0 (active only; cost = LinearRoundBasedCost.CalculateCost @0x1812a5360 x costMultiplier, refused when short; its area off; RegenRemovable.Remove @0x1812b0420: OnRemoved, then inactive with setInactiveOnRemoved); RepeatableTrigger.Init @0x1812cb3e0 fires on its triggeredBy regen's OnRemoved; area link MapLoader.GatherMapAreasAndBlockers @0x18180e920 | exact (sale, cost, area, RegenRemoved events; buy UI with the removeables; RRBTD6_NO_REGENSELL) | map_polyphemus_eyelid_tw; map_ancientportal_portal_tw / map_castlerevenge_engine_tw buys exact, later diffs are their click projectiles |
| RoundRemoveable (Three Mines Around ore) | Removeable subclass shown per round (ShowObjectOnRoundRemoveableStarted) | missing (map.json areas have no ids, so no logic) | - |
| MapEvent + triggers | MapEvent.IsTriggered; AfterRoundTrigger TriggerCond @0x180f7a5b0 / CheckIfTriggered @0x180f79f20 / OnRoundSet @0x180f7a500 (triggerOnceIfRoundMissed); StartMap / OnMapCreated; PreBloonSpawn; RemoveableSold; StartRound; SimTimeElapsed; LivesLowerThan | exact for AfterRound / StartMap / PreBloonSpawn; ported for StartRound, LivesLowerThan, RemoveableSold; partial SimTimeElapsed (STAND-IN: never restarts) | Erosion, Cargo, Quarry, Workshop, CoveredGarden, Geared, OneTwoTree (catch-up) |
| Triggers not modelled | InteractableClick / ClickSequence (player clicks on props), TowerPlaced, TowerInArea, BloonsPopped, OnProjectileHit, OnMapLoadedWithActiveRegenRemovable (P-REGENLOAD below), ReverseMode, Encrypted, DarkDungeonsStatueActive, AdoraSunGodDarkMap | missing | - |
| Actions: PathActive, Create/DestroyArea(s), RemovableActive, SellRemoveable, MapEventActive, TriggerMapActions | Map.ChangePathActiveness @0x180f528b0, Map.CreateArea / DestroyArea @0x180f55750 (sells towers CanPlace refuses) | exact (DestroyArea's tower sell: HYPOTHESIS P-AREASELL, sub-towers only); CreateArea's FindAndDestroyTowersIfInInvalidLocations not modelled | Cargo, Quarry, Erosion, ShipCapture, CoveredGarden ezili |
| SetAreaActiveAction | PerformAction @0x180f8e530: Area.isActive only | exact (the area leaves the area walks, blockers kept) | map_features: map_ancientportal_herozones_r40 (ClickAreaLeft off at the start), map_polyphemus_water_r40, map_polyphemus_eye_r6 |
| OnMapLoadedWithActiveRegenRemovableTrigger | where it fires not found in the decompile | HYPOTHESIS P-REGENLOAD (RRBTD6_NO_REGENLOAD): at a new game's start, after the OnMapCreated events, the events active then run when applyActionsWhenInactiveOnLoad and no RegenRemovable is active (Polyphemus: the eye starts closed, EyeClickArea on over the water) | map_features: map_polyphemus_water_r40, _eye_r6 (exact); Ancient Portal (switches active: not fired) |
| ToggleSplitterAction | PerformAction @0x180f90c00: TogglePathSplitter, ChangePathActiveness on / off, UpdateActivePaths, Tower.UpdateThrowCache for all | **ported this session** (Path actions + throw cache; unreachable without the click-sequence easter eggs) | - |
| Area buffs (AreaModel.buffs) (a tower the recorder forced in has no area) | Tower.set_AreaPlacedOn @0x180c1b740 (mutators by filterInTowerSets, parent's area for a sub-tower, IncludeSubTowers); Damage @0x1810fb3a0, Pierce @0x1810fb890, Rate @0x1810fc100, Range @0x1810fbc20, CamoDetect @0x1810fb0f0, AbilityCooldown @0x1810f9190, DamageType @0x181106000; Price via TowerManager.GetAreaDiscount @0x180c28530 in GetTowerCost / GetTowerUpgradeCost | exact for Rate (map_features/map_onetwotree_areabuffs_r40: a 2-0-5 Dart on LandPlot5, 2629 pops, MATCH; DIFF with RRBTD6_NO_AREABUFFS); the other kinds ported, not yet exercised (HeroXp missing; mutator priority order STAND-IN). At round 40 most One Two Tree plots are still under their blockers (LandPlot13 and the range land refused a Dart) |
| Tower suspension (SuspendTowersOnAreaAction) | PerformAction @0x180f90750: Tower.Suspend / Unsuspend (@0x180c178e0 / @0x180c181f0, ChangeSuspendedState @0x180c0bde0) for towers whose areaPlacedOn is the area | missing (no suspension anywhere in the clone) | NEW map_polyphemus_eye_r6 |
| Tower freeze (ApplyTowerFreeze) | OnTowerCreated @0x180f180a0 (nextFreezeRound = round + stunFrequencyRounds, ignoreList, power towers out), RoundEnd @0x180f18a10 (FreezeTower @0x180f17860: TowerFreezeMutator for stunDurationRounds, StunTower; Sentry-like base destroyed), OnTowerRemoved @0x180f184a0 | missing in the clone, and not seen in the game: map_features/map_glacialtrail_freeze_r1 (towers placed at round index 0) fires through round index 13 with no freeze; the clone matches to rt 23948 (a round-index-12 spawn difference) | map_features: map_glacialtrail_freeze_r1 |
| Moving areas: RotateAreaAction | Initialise @0x180f8d390, PerformAction @0x180f8d600, Process @0x180f8d720, GotoPostAction @0x180f8d190; Map.RotateArea @0x180f5e130 | exact (towers carried; P-GEARHERO, P-THROWCACHEPOS hypotheses; catch-up STAND-IN) | Geared (maps, maptowers, hero_maps) |
| Moving areas: MovingPlatformAction | PerformAction @0x180f88600 (destination = stateTimes[triggerNumToStateNum[n % len]]), Process @0x180f88680 (currentTime steps 1/60 per frame toward it, MoveSimAreas @0x180f88220: x / y / rotation AnimationCurves, Map.RotateAreaAroundPivot + MoveArea, EndTowerMovementOnArea at the end), GotoPreAction / GotoPostAction | missing (and Sanctuary's map.json areas carry no ids, so it has no logic) | NEW map_sanctuary_platforms_r40 |
| CycleAreasAction | PerformAction @0x180f7b680 | exact (INFERRED rotation direction from the recording) | CoveredGarden, MidnightMansion |
| EnablePathTargetZoneAction | EnablePathTargetZone @0x180f7c900 | exact | MushroomGrotto |
| ShipCaptureController | GetLeft/RightShipStatus @0x181131a10 / @0x181131a20, UpdateActivePaths @0x180f8f010 | exact | ShipCapture |
| MapMods.bloonSpeed | Map.mapWideBloonSpeed in Bloon.get_TotalSpeedFrames @0x180fb8c20 | exact | Workshop |
| Interactive map weapons (EmitProjectileAction, CreateTowerAction, DamageModifierForBloonType, ...) | click-driven projectiles / towers (Lotus trees, Scrapyard crusher, Ravine sword, Tinkerton missile, Dark Dungeons fire + statue, Ancient Portal bomb, Castle Revenge engine, Frozen Over cave monkey, Encrypted easter egg) | missing | - |
| Purchasable map machines | WorkshopPowerCore / WorkshopReverseMotor, TrickyTracksTrainController / Sender, DarkDungeonsStatue | missing | - |
| LeakPoint | leak positions for the life-loss effect | not simulation (display) | - |
| Fog / night (FogOfWarInfluence, NightModeSettings, Lightbox) | visual only in the sim's sense (the dark track's targeting is EnablePathTargetZone's) | display | - |

- P-AREASELLMAIN (RRBTD6_NO_AREASELLMAIN, 2026-12-09): Map.DestroyArea (58.2 @0x181295230) also sells *main* towers placed on the destroyed area that CanPlace now refuses (TowerManager.SellTower, even under CHIMPS). It needs the BaseArea's type: map.json `base_type` (export_map.py, from the scene's BaseArea MonoBehaviour, MapLoader.GatherMapBaseArea @0x18180ee00; land when absent; RRBTD6_NO_BASETYPE). It was missing from every map since the export rewrite, so Erosion / Cargo / Peninsula... had land bases. Erosion's round-40 erosion sells the Mortar on LandArea-platform-1 (recordings mortar_0xx-5xx, 36 now match); map_geared / map_infernal engineer_204_r40 match too. 455 recordings A/B: none newly differ.

## Per map

Maps with nothing beyond paths, areas and a plain or ported spawner (AlpineRun, Ascent, Blons, Carved,
Cubism, EndOfTheRoad, FourCircles, Hedge, Infernal, InTheLoop, Logs, LostCrevasse, MiddleOfTheRoad,
MoonLanding, MuddyPuddles, OffTheCoast, ParkPath, PartyParade, ProtectTheYacht, Resort, SpringSpring,
TownCentre, TreeStump, Tutorial, Underground, WinterPark) are exact as far as their recordings go and are
not listed again.

| Map | Mechanic | Game behaviour | Clone | Recordings |
|---|---|---|---|---|
| -Ouch | 1 Removeable; BloonTagOnlySplitter | as above | ported / exact (no dump, no recording) | none |
| AdorasTemple | AlternateRoundMultiPathSplitter; AdoraSunGodDarkMapTrigger event (visual) | | exact routing; event visual only | maps, lives, mk_maps, hero_maps2/3/5/mk |
| AncientPortal | Hero buff zones A-D (CamoDetect+DamageType, Damage+Range, Pierce+Rate, AbilityCooldown+HeroXp; Hero set only) | area buffs | **ported** (HeroXp missing) | maps, lives, mk_maps, hero_maps2/3/5 (none in a zone); NEW map_ancientportal_herozones_r40 |
| AncientPortal | Portals: RegenRemovables, ToggleSplitter exits, click areas turned on / off (SetAreaActive) on load and after a 10 s cooldown; bomb bloon counter (BloonsPoppedTrigger), EmitProjectileAction | | SetAreaActive on load **ported**; portals, bomb missing (player-driven) | as above |
| AnotherBrick | 2 Removeables | | ported | maps, lives, mk_maps, hero_maps* |
| Balance | 13 paths, 22 plain Splitters | Splitter.Rout reset per round | exact | maps, lives, mk_maps, hero_maps* |
| Bazaar | AlternateRoundSplitter (first of two PathSpawners), 4 Removeables (palm trees) | | exact routing; removeables ported (the 8 Standard-mode draws before round start are OPEN, HANDOFF) | 21 |
| BloodyPuddles | AlternateRoundMultiPathSplitter; 3 Removeables whose sale creates / destroys areas | | exact routing; removeables ported | 11 |
| BloonariusPrime | RuleSplitter (RuleBossBloon, RulePrimeNumberRound); paths turned on after round 39 / on MOAB spawn | | exact | maps, lives, mk_maps, hero_maps* |
| CandyFalls | CandyFallsOompaChecker (achievement) | display / achievement | n/a | 10 |
| Cargo | MoabOnlySplitter; PathSpecial on after round 39 or a MOAB spawn; 2 Removeables | | exact | 12 |
| CastleRevenge | 2 PathSpawners with MoabOnlySplitters, 6 exits; engine RegenRemovable (LinearRoundBasedCost), EmitProjectileAction, click area on after 75 s of round time | | routing ported (no dump); click area **ported**; engine missing | none (no dump) |
| Chutes | AlternateRoundSplitter; 2 Removeables destroying 4 areas | | exact / ported | 9 |
| Cornfield | 13 Removeables | | ported | 13 |
| CoveredGarden | CycleAreasAction windows every round | | exact | 15 |
| Cracked | 1 Removeable | | ported | 10 |
| DarkCastle | BloonTagOnlySplitter x2, 7 Splitters, 4 Removeables | | ported (no dump) | none |
| DarkDungeons | MoabOnlySplitter; dark invulnerable track; fire traps (click, EmitProjectile, 60 s cooldown); statue (DarkDungeonsStatue 30000, CreateTowerAction); DamageModifierForBloonType | | routing / invulnerability exact; traps and statue missing | 9 |
| DarkPath | 8 Removeables, 9 events creating / destroying areas | | ported | 12 |
| Downstream | 2 Removeables | | ported | 8 |
| EnchantedGlade | AlternateRoundSplitter; LivesLowerThan events (tree visuals only) | | routing ported (no dump); events have no sim action | none |
| Encrypted | BloonTagOnlySplitter; 4 Removeables, area events; EncryptedTrigger easter egg (CreateTowerAction) | | exact / ported; easter egg missing | 10 |
| Erosion | AlternateRoundSplitter; land eroding by AfterRound (triggerOnceIfRoundMissed) | | exact | 30 |
| FiringRange | 1 Removeable | | ported | 5 |
| FloodedValley | BloonTagOnlySplitter; Removeable revealed by a click sequence | | routing exact; reveal missing (click) | 4 |
| FrozenOver | Cave monkey: OnProjectileHitTrigger x5 then CreateTowerAction (free tower) | | missing | 5 |
| Geared | RotateAreaAction gears each round, towers carried | | exact (P-GEARHERO, P-THROWCACHEPOS) | 13 |
| GlacialTrail | ApplyTowerFreeze: every tower (not IceMonkey / Silas / power towers) frozen 2 rounds every 10 rounds after it is placed | | missing | maps, lives, mk_maps, hero_maps2 (all one round from r40: no freeze due); NEW map_glacialtrail_freeze_r1 |
| Haunted | 2 Removeables | | ported | 26 |
| HighFinance | AlternateRoundSplitter; 15 Removeables (CreateObjectOnRemoveableSold) | | ported | 6 |
| KartsNDarts | tunnel (invulnerable stretch); 2 Removeables destroying areas | | exact / ported | 23 |
| LastResort | AlternateRoundSplitter; Removeable + area events | | ported | 4 |
| LotusIsland | 5 lotus trees (click: EmitProjectile; temple platforms TowerInAreaTrigger change them), SlowModifierForTag | | missing | 17 |
| LuminousCove | AlternateRoundSplitter; cave opened by clicks after three Mermonkey tier-5 placements (TowerPlacedTrigger) | | routing exact; cave missing | 6 |
| Mesa | BloonTagOnlySplitter; 3 Removeables | | ported | 20 |
| MidnightMansion | BloonTagOnlySplitter; CycleAreasAction fire blockers every 2 rounds; invulnerable stretches; 2 Removeables | | exact | 7 |
| MushroomGrotto | dark track (EnablePathTargetZone), mushroom Removeables (custom) lighting zones | | exact (zones); the custom removeable ported as a plain one | 7 |
| OneTwoTree | AfterRound events growing the land plots; area buffs on 29 plots (Damage +1, Pierce +1, Rate x0.85, Range +15 %, Price 10 % off) | | plots exact (catch-up); buffs **ported** | maps, lives, mk_maps, hero_maps2 (none on a plot); NEW map_onetwotree_areabuffs_r40 |
| PatsPond | BloonTagOnlySplitter; 4 Removeables | | ported | 6 |
| Peninsula | 3 Removeables; base area is water | | exact (water) / ported | 10 |
| Polyphemus | Water: CamoDetect + Rate x0.85 + Price 15 % off | area buffs | **ported** | 8 (all on land); NEW map_polyphemus_water_r40 |
| Polyphemus | Eye: EyeClickArea off on load (water placeable), on again after round index 6, 16, ... with the water towers suspended until the RegenRemovable lid is bought (LinearRoundBasedCost) | SetAreaActive, SuspendTowersOnArea, RegenRemovable | exact as far as recorded: the eye starts closed (P-REGENLOAD), so towers placed later are never suspended; the lid purchase and the next suspension are player-driven (missing) | map_features: map_polyphemus_water_r40, map_polyphemus_eye_r6 (MATCH) |
| Polyphemus | 9 tree Removeables | | ported | |
| Quad | BloonTagOnlySplitter; invulnerable entrances / exits; 4 Removeables | | exact | 17 |
| Quarry | MoabOnlySplitter; PathMoab on after round 39 / a MOAB; fossil / waterfall click easter eggs (no sim action) | | exact | 6 |
| QuietStreet | MoabOnlySplitter; 7 Removeables with area events | | ported | 6 |
| Rake | 1 Removeable | | ported | 8 |
| Ravine | AlternateRoundSplitter + AlternateRoundMultiPath; sword (click, EmitProjectile) | | routing exact; sword missing | 6 |
| Sanctuary | 8 MovingPlatformActions on StartRound (platform areas move and turn, towers ride them) | PerformAction @0x180f88600, Process @0x180f88680 (disasm), MoveSimAreas @0x180f88220, GotoPostAction @0x180f87bb0; Map.RotateAreaAroundPivot @0x180f5dca0 / MoveArea @0x180f5ce40; Tower.RotateAroundPivot / PositionTower @0x180c15230 (delta form) / MoveTower @0x180c11a30 | ported behind RRBTD6_PLATFORMS (off by default): authored outlines from the scene (unrounded Transforms), catch-up GotoPostAction with the StartRound count (no GotoPreAction), curves by Unity's cubic segment cache (HYPOTHESIS P-CURVEEVAL), Process before the towers, towers on the base area not carried, tower z fixed. With it: all 9 older Sanctuary recordings MATCH, map_features_new/map_sanctuary_platforms_r40 has every platform outline and the riding Dart bit-exact to rt 3457; OPEN: a 1-ulp turn on PlatformLH1 at rt 3458 and PlatformBodyLH1 at rt 4438 (first projectile difference rt 3554), and a round-44 spawn difference at rt 6175 (as Glacial Trail's at round 13) |
| Scrapyard | crusher (click, EmitProjectile, DamageModifierForBloonType) | | missing | 8 |
| ShipCapture | ShipCaptureController paths by ship state; AlternateBloonSplitter; Removeable | | exact | 6 |
| Skates | penguin clicks (no sim action); Removeable + area events | | ported | 6 |
| SkullTweak | BloonTagSplitter; easter egg (click sequence -> Removeable -> ToggleSplitterAction re-routes the paths) | | routing exact; toggle **ported** but unreachable (click sequence missing) | 6 |
| SpaPits | tar pits switch (click sequence -> Removeable -> ToggleSplitterAction + areas) | | toggle **ported**, unreachable (click sequence missing) | 4 |
| SpiceIslands / Spillway / Streambed | Removeables (Spillway: BloonTagOnlySplitter) | | ported | 6 / 10 / 6 |
| SulfurSprings / TheCabin | click-sequence easter eggs (TheCabin: Removeable) | | missing (click) | 6 / 5 |
| SunkenColumns | BloonTagOnlySplitter; 2 Removeables; raised terrain | | exact | 17 |
| SunsetGulch | MoabOnlySplitter; paths on by AfterRound 39 / MOAB spawn | | exact | 3 |
| ThreeMinesAround | 6 RoundRemoveables (ore mining) | | missing (no ids in map.json) | 5 |
| Tinkerton | missile (click, EmitProjectile); reverse textures | | missing | 8 |
| TrickyTracks | trains (TrickyTracksTrainController: cost 2500 + 2500 per use, 60 s cooldown, a projectile along 3 paths) | | missing (no dump) | none |
| WaterPark | AlternateRoundSplitter; entrance event (visual) | | exact | 3 |
| Workshop | MapMods speed 1.5; chained belts; MoabOnlySplitter; PathActive by AfterRound 39 / MOAB; WorkshopPowerCore (paths extended for 20 s) and WorkshopReverseMotor (global speed) bought by the player | | exact except the power core / motor (missing) | 11 |
| XFactor | AlternateRoundMultiPathSplitter; Removeable | | ported (no dump) | none |

## Scenarios written, not recorded (record only after warning the owner)

- `map_onetwotree_areabuffs_r40`: 2-0-5 Darts on a Damage, Rate, Pierce and Price plot and the right Range land.
- `map_polyphemus_water_r40`: a 2-0-4 Sub on the water (camo detection, rate, 15 % price) and a land Dart.
- `map_polyphemus_eye_r6`: the same towers from round 6 through the eye closing after round 7.
- `map_ancientportal_herozones_r40`: Quincy (level 10) in hero zone B, a Dart in zone A (filtered out).
- `map_glacialtrail_freeze_r1`: a Dart and an Ice Monkey (ignored) from round 1 through the first freeze.
- `map_sanctuary_platforms_r40`: Darts on PlatformLH1 and PlatformRH2 over three round starts.

## Highest-impact missing work, in order

1. Tower suspension / stun (Polyphemus water after round 7, Glacial Trail every 10 rounds; also the bosses'
   tower stuns): Tower.ChangeSuspendedState and TowerFreezeMutator / BehaviorMutator.StunTower, then
   SuspendTowersOnAreaAction and ApplyTowerFreeze.
2. Sanctuary's MovingPlatformAction (needs map.json area ids by name, Unity AnimationCurve.Evaluate, Map.MoveArea /
   RotateAreaAroundPivot / EndTowerMovementOnArea).
3. Player-driven map machines and weapons (RegenRemovable purchases, Workshop power core / motor, Tricky Tracks
   trains, map EmitProjectileActions behind clicks); they need UI and SimRecorder support to record.
</content>
</invoke>

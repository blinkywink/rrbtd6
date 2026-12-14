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
| InteractableClick / ClickSequence triggers | InteractableClickTrigger.OnClick @0x1812c3c10 (name, cooldownDurationFrames vs roundTime, lastFrameActivated from -cooldown), InteractableClickSequenceTrigger.SeqComplete @0x1812c3900; only while the event is active; MapEvent.SetActive @0x1812c6500 runs the triggers' Init: SimTimeElapsedTrigger counts from then (@0x1812cf010) | exact (RRBTD6_NO_MAPCLICK, RRBTD6_NO_EVENT_INIT); tap UI map_clicks.rs (OnClickHandler.OnSceneHit @0x180524a30, InteractableClickSequence @0x181827310; STAND-IN tap radius 14, colliders not exported); co-op MapClick | map_skulltweak_sequence_tw, map_floodedvalley_flood_tw, map_luminouscove_cave_tw match; the crusher / fire / sword / missile / bomb probes now differ only by their projectiles; map_spapits_sequence_tw MATCH (spawn paths in the map's order, not activation order: RRBTD6_NO_PATHORDER) |
| Triggers not modelled | TowerInArea, BloonsPopped, OnProjectileHit, OnMapLoadedWithActiveRegenRemovable (save loads only), ReverseMode, Encrypted, DarkDungeonsStatueActive, AdoraSunGodDarkMap | missing | - |
| Actions: PathActive, Create/DestroyArea(s), RemovableActive, SellRemoveable, MapEventActive, TriggerMapActions | Map.ChangePathActiveness @0x180f528b0, Map.CreateArea / DestroyArea @0x180f55750 (sells towers CanPlace refuses) | exact (DestroyArea's tower sell: HYPOTHESIS P-AREASELL, sub-towers only); CreateArea's FindAndDestroyTowersIfInInvalidLocations not modelled | Cargo, Quarry, Erosion, ShipCapture, CoveredGarden ezili |
| SetAreaActiveAction | PerformAction @0x180f8e530: Area.isActive only | exact (the area leaves the area walks, blockers kept; on again it returns at its height-sorted place, RRBTD6_NO_AREAREINSERT: map_polyphemus_eye_r6 / _water_r40 MATCH) | map_features: map_ancientportal_herozones_r40 (ClickAreaLeft off at the start), map_polyphemus_water_r40, map_polyphemus_eye_r6 |
| OnMapLoadedWithActiveRegenRemovableTrigger | only from SetSaveData (58.2 @0x1812c8220): loading a saved game | never fires in a new game (P-REGENLOAD removed 2026-12-10; the Polyphemus eye at a CHIMPS start is P-ARSPAWNERROUND + P-STARTMAPFIRST) | - |
| ToggleSplitterAction | PerformAction @0x180f90c00: TogglePathSplitter, ChangePathActiveness on / off, UpdateActivePaths, Tower.UpdateThrowCache for all | **ported this session** (Path actions + throw cache; unreachable without the click-sequence easter eggs) | - |
| Area buffs (AreaModel.buffs) (a tower the recorder forced in has no area) | Tower.set_AreaPlacedOn @0x180c1b740 (mutators by filterInTowerSets, parent's area for a sub-tower, IncludeSubTowers); Damage @0x1810fb3a0, Pierce @0x1810fb890, Rate @0x1810fc100, Range @0x1810fbc20, CamoDetect @0x1810fb0f0, AbilityCooldown @0x1810f9190, DamageType @0x181106000; Price via TowerManager.GetAreaDiscount @0x180c28530 in GetTowerCost / GetTowerUpgradeCost | exact for Rate (map_features/map_onetwotree_areabuffs_r40: a 2-0-5 Dart on LandPlot5, 2629 pops, MATCH; DIFF with RRBTD6_NO_AREABUFFS); the other kinds ported, not yet exercised (HeroXp missing; mutator priority order STAND-IN). At round 40 most One Two Tree plots are still under their blockers (LandPlot13 and the range land refused a Dart) |
| Tower suspension (SuspendTowersOnAreaAction) | 58.2: PerformAction @0x1812cfcf0 (towers of GetTowers whose areaPlacedOn is the area: Suspend, or Unsuspend with isUnsuspendAction); Tower.Suspend @0x180d154d0 (a Beast Handler pet or Spirit-Tower is destroyed instead), Unsuspend @0x180d15dd0, ChangeSuspendedState @0x180d09d80 (isSuspended +0xbc; child towers follow, a Geraldo item unsuspended; towers on its created areas follow; UpdateThrowCache). Readers: Weapon.Process @0x180f41f80 returns (VERIFIED-DISASM, ICommonBehaviorProxy.get_IsSuspended slot 7); Tower.OnRoundComplete @0x180d11100 / OnRoundStart @0x180d11330 do nothing; GetZoneDiscount, AddFreeTowerAfterRounds, Trade Empire counts, CashbackZone icon, Vortex's stun skip suspended towers. TransformSellAmount doesn't check it (a suspended tower sells normally) | **ported** (`logic_suspend`, `Tower::suspended`; RRBTD6_NO_SUSPEND; map_mechanics 20 exports the "Suspend" action). Not modelled: the display's scale offset, IsSelectionBlocked, the ability bar (AbilitiesChanged / the Ability flag ChangeSuspendedState sets) | pending/mapmech_polyphemus: suspend_no_lid_r45, suspend_lid_late_r45, suspend_sell_r45 MATCH (were DIFF from rt 4002). Round end: Simulation.RoundEnd @0x180bf7d60 runs Tower.OnRoundComplete before the map's events, so a tower suspended by that round end's action still gets its Merchantman cash (RRBTD6_NO_SUSPENDORDER). HYPOTHESIS P-MAPSALESTEP: a queued removeable / regen sale runs in the next step after the SimTime triggers, before the towers (the lid's unsuspended towers throw in the cash frame; Castle Revenge's engine sale still MATCH; RRBTD6_NO_MAPBUYPRE) |
| Tower freeze (ApplyTowerFreeze) | OnTowerCreated (58.2 @0x18125a710: nextFreezeRound = GetCurrentRound + stunFrequencyRounds; not ignoreList / power towers / cantBeFrozen; sub-towers only via their parent), RoundEnd (58.2 @0x18125b080, an OnEarlyRoundEnd delegate with r the next round: freezes when nextFreezeRound == r + 1, then nextFreezeRound += stunFrequencyRounds), FreezeTower (@0x181259ec0: TowerFreezeMutator with sub-towers, roundsRemaining stunDurationRounds; a Spirit-Tower destroyed instead), Mutable.UpdateRoundMutators (@0x181277950, from Tower.OnRoundComplete, before the round-end events: one round off, gone at 0) | **ported** P-GLACIALFREEZE (RRBTD6_NO_GLACIALFREEZE; logic "tower_freeze", map_mechanics 18). The recorder places start towers before SetRound, at the mode's own start round (Hard index 2, CHIMPS 5): map_glacialtrail_freeze_std_r1 (Hard) freezes the Dart through round indices 11 and 12; map_glacialtrail_freeze_r1 (CHIMPS) has its first freeze due after index 13. Both MATCH. Not modelled: ignoreStun / cantBeFrozen (no tower data has them), the Spirit-Tower case. P-LEAKHEALTHCAP (RRBTD6_NO_LEAKHEALTHCAP): a leak holds health to maxHealth (the `# lives` 1e9 run drops to 1e6 at its first leak) | map_features: map_glacialtrail_freeze_r1, map_glacialtrail_freeze_std_r1 |
| Moving areas: RotateAreaAction | Initialise @0x180f8d390, PerformAction @0x180f8d600, Process @0x180f8d720, GotoPostAction @0x180f8d190; Map.RotateArea @0x180f5e130 | exact (towers carried; P-GEARHERO, P-THROWCACHEPOS hypotheses; catch-up STAND-IN) | Geared (maps, maptowers, hero_maps) |
| Moving areas: MovingPlatformAction | PerformAction @0x180f88600 (destination = stateTimes[triggerNumToStateNum[n % len]]), Process @0x180f88680 (currentTime steps 1/60 per frame toward it, MoveSimAreas @0x180f88220: x / y / rotation AnimationCurves, Map.RotateAreaAroundPivot + MoveArea, EndTowerMovementOnArea at the end), GotoPreAction / GotoPostAction | missing (and Sanctuary's map.json areas carry no ids, so it has no logic) | NEW map_sanctuary_platforms_r40 |
| CycleAreasAction | PerformAction @0x180f7b680 | exact (INFERRED rotation direction from the recording) | CoveredGarden, MidnightMansion |
| EnablePathTargetZoneAction | EnablePathTargetZone @0x180f7c900 | exact | MushroomGrotto |
| ShipCaptureController | GetLeft/RightShipStatus @0x181131a10 / @0x181131a20, UpdateActivePaths @0x180f8f010 | exact | ShipCapture |
| MapMods.bloonSpeed | Map.mapWideBloonSpeed in Bloon.get_TotalSpeedFrames @0x180fb8c20 | exact | Workshop |
| Interactive map weapons (EmitProjectileAction, CreateTowerAction, DamageModifierForBloonType, ...) | click-driven projectiles / towers (Lotus trees, Scrapyard crusher, Ravine sword, Tinkerton missile, Dark Dungeons fire + statue, Ancient Portal bomb, Castle Revenge engine, Frozen Over cave monkey, Encrypted easter egg) | EmitProjectileAction **ported** (map.json logic "Emit", game.json "map_projectiles" from the scene's authoring components' get_Def; PerformAction / Process delay, EmitProjectile direction and GetGlobalBest target; RRBTD6_NO_MAPEMIT); a range under 800 / non-Strong-First-Last target STAND-IN P-MAPEMITTARGET (no map uses one). CreateTowerAction and the gizmos missing. Probes: map_darkdungeons_fire_tw, map_scrapyard_crusher_tw, map_ravine_sword_tw, map_tinkerton_missile_tw match (the harness runs "# mapclicked" before the next F line's frame, RRBTD6_NO_MAPCLICKPOS; behaviours in the scene's m_Component order, mechanics.json nodes' "order") | - |
| Purchasable map machines | UnityToSimulation.OnInteractWithGizmo_Impl @0x1807dfc70 -> MapGizmo.OnInteract @0x1812a6810 / GetActivateCost @0x1812a5780 / IsInteractable @0x1812a61f0; WorkshopPowerCore GetActivateCost @0x1812b8c40 / OnInteract @0x1812b9140 / Activate @0x1812b8910 / Process @0x1812b91e0; WorkshopReverseMotor Activate @0x1812d1480 / Process @0x1812d1bd0; Splitter.UpdateActivePaths @0x180f62ed0 (routes over active paths only) | Workshop exact (map_gizmos.rs, RRBTD6_NO_GIZMOS / NO_GIZMO_CLOCK / NO_ROUTE_ACTIVE); DarkDungeons statue buy + CreateTowerAction exact (DarkDungeonsStatue.OnInteract @0x1812a47e0, CreateTowerActionSimBehavior PerformAction @0x18124ac50 / Process @0x18124b230: DungeonStatue at its marker 48 frames on, rotation rotationY 180, acting from the next frame (HYPOTHESIS P-CREATETOWERLATE, RRBTD6_NO_CREATETOWERLATE)); the DungeonStatue tower and its light **exact** (map_darkdungeons_statue_tw MATCH: SavedSubTowerModel accepted, RRBTD6_NO_STATUETOWER; TrackTargetOrOrbitTower ported, Game::orbit_track_step, RRBTD6_NO_ORBITTRACK; see the DungeonStatue paragraph); its UpgradeableProjectile (50000, UI only) not modelled; non-forced release spots STAND-IN P-CREATETOWERSPOT; TrickyTracks trains (TrickyTracksTrainController SendTrain @0x1812b73d0 / Process @0x1812b7070 / CreateTrain @0x1812b6450 / GetActivateCost @0x1812b6b10, TrickyTracksTrainSender OnInteract @0x1812b7be0 / IsInteractable @0x1812b7b90, FollowPath.SetPath @0x180fe3af0; RRBTD6_NO_TRAINS): see the TrickyTracks row. UI: selecting a gizmo's area opens the TowerSelectionMenu RemoveBtn popup with GetButtonText (Workshop "<key> $cost" / "Time remaining: n", statue "Activate Statue: $30,000"), confirmable per IsConfirmable (cash, interactable, statue: both fires lit within their real-time durations); the buy is queued (co-op Action::Gizmo with the buyer's wallet). Seconds rounding STAND-IN P-GIZMOSECS | Workshop, TrickyTracks, DarkDungeons |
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
| AncientPortal | Portals: RegenRemovables, ToggleSplitter exits, click areas turned on / off (SetAreaActive) on load and after a 10 s cooldown; bomb bloon counter (BloonsPoppedTrigger), EmitProjectileAction | | SetAreaActive on load **ported**; portals exact (map_ancientportal_portal_tw MATCH: a SimTime event turned on by a sale counts from the pre-increment clock, P-INPUTCLOCK / RRBTD6_NO_INPUTCLOCK) | as above |
| AnotherBrick | 2 Removeables | | ported | maps, lives, mk_maps, hero_maps* |
| Balance | 13 paths, 22 plain Splitters | Splitter.Rout reset per round | exact | maps, lives, mk_maps, hero_maps* |
| Bazaar | AlternateRoundSplitter (first of two PathSpawners), 4 Removeables (palm trees) | | exact routing; removeables ported (the 8 Standard-mode draws before round start are OPEN, HANDOFF) | 21 |
| BloodyPuddles | AlternateRoundMultiPathSplitter; 3 Removeables whose sale creates / destroys areas | | exact routing; removeables ported | 11 |
| BloonariusPrime | RuleSplitter (RuleBossBloon, RulePrimeNumberRound); paths turned on after round 39 / on MOAB spawn | | exact | maps, lives, mk_maps, hero_maps* |
| CandyFalls | CandyFallsOompaChecker (achievement) | display / achievement | n/a | 10 |
| Cargo | MoabOnlySplitter; PathSpecial on after round 39 or a MOAB spawn; 2 Removeables | | exact | 12 |
| CastleRevenge | 2 PathSpawners with MoabOnlySplitters, 6 exits (the old `Paths` group with Path1-4, PathMoabTop / Bottom and its spawner is inactive: MapLoader.GatherMapPaths @0x18180ff20 never gathers it, export_map leaves it out, P-PATHHIERARCHY); engine RegenRemovable (LinearRoundBasedCost), EmitProjectileAction, click area on after 75 s of round time | | routing ported (no dump); click area **ported**; engine projectiles ported (EmitProjectile); map_castlerevenge_engine_tw MATCH (a sale's projectile is stamped with the pre-increment clock, P-INPUTCLOCK / RRBTD6_NO_INPUTCLOCK: its RefreshPierce grid starts at the sale's rt 4500) | none (no dump) |
| Chutes | AlternateRoundSplitter; 2 Removeables destroying 4 areas | | exact / ported | 9 |
| Cornfield | 13 Removeables | | ported | 13 |
| CoveredGarden | CycleAreasAction windows every round | | exact | 15 |
| Cracked | 1 Removeable | | ported | 10 |
| DarkCastle | BloonTagOnlySplitter x2, 7 Splitters, 4 Removeables | | ported (no dump) | none |
| DarkDungeons | MoabOnlySplitter; dark invulnerable track; fire traps (click, EmitProjectile, 60 s cooldown); statue (DarkDungeonsStatue 30000, CreateTowerAction); DamageModifierForBloonType | | routing / invulnerability exact; fire traps **exact** (map_darkdungeons_fire_tw); statue **exact** (map_darkdungeons_statue_tw); light upgrade / blockSelling decomp-ported, probes unrecorded | 9 |
| DarkPath | 8 Removeables, 9 events creating / destroying areas | | ported | 12 |
| Downstream | 2 Removeables | | ported | 8 |
| EnchantedGlade | AlternateRoundSplitter; LivesLowerThan events (tree visuals only) | | routing ported (no dump); events have no sim action | none |
| Encrypted | BloonTagOnlySplitter; 4 Removeables, area events; EncryptedTrigger easter egg (CreateTowerAction) | | exact / ported; easter egg missing | 10 |
| Erosion | AlternateRoundSplitter; land eroding by AfterRound (triggerOnceIfRoundMissed) | | exact | 30 |
| FiringRange | 1 Removeable | | ported | 5 |
| FloodedValley | BloonTagOnlySplitter; Removeable revealed by a click sequence | | routing exact; reveal missing (click) | 4 |
| FrozenOver | Cave monkey: OnProjectileHitTrigger x5 then CreateTowerAction (free tower) | | missing | 5 |
| Geared | RotateAreaAction gears each round, towers carried | | exact (P-GEARHERO, P-THROWCACHEPOS) | 13 |
| GlacialTrail | ApplyTowerFreeze: every tower (not IceMonkey / Silas / power towers) frozen 2 rounds every 10 rounds after it is placed | | **ported** | maps, lives, mk_maps, hero_maps2 (all one round from r40: no freeze due); map_glacialtrail_freeze_r1, map_glacialtrail_freeze_std_r1 (both MATCH) |
| Haunted | 2 Removeables | | ported | 26 |
| HighFinance | AlternateRoundSplitter; 15 Removeables (CreateObjectOnRemoveableSold) | | ported | 6 |
| KartsNDarts | tunnel (invulnerable stretch); 2 Removeables destroying areas | | exact / ported | 23 |
| LastResort | AlternateRoundSplitter; Removeable + area events | | ported | 4 |
| LotusIsland | 5 lotus trees (click: EmitProjectile; temple platforms TowerInAreaTrigger change them), SlowModifierForTag | | tree projectiles **ported** (EmitProjectile; no probe); TowerInArea changes missing | 17 |
| LuminousCove | AlternateRoundSplitter; cave: event MapEventCaveReady (all of: TowerPlaced Mermonkey 5-x-x, x-5-x, x-x-5 + a Debris1 click, latched) turns on DoorClick (EnableGameObjectAction); MapEventCaveOpen (DoorClick) destroys BlockMiddleDoor (LOS blocker) and UnplaceableCave | TowerPlacedTrigger.CheckTower @0x1812d0940 (baseId, tiers >= each, mutators), OnTowerCreated/Upgraded/Mutated @0x1812d0e50; EnableGameObjectAction.PerformAction @0x181824100 / SetToOriginalState @0x181824200 | ported (RRBTD6_NO_TOWERPLACEDTRIG; door untappable till ready: HYPOTHESIS P-CLICKGATE, RRBTD6_NO_CLICKGATE); the click chain matches every mapmech_luminouscove recording's active / inactive taps; the 7 recordings still differ on Mermonkey multi-tower play (research/towers/mermonkey.md "Luminous Cove") | 6 + mapmech_luminouscove (7) |
| Mesa | BloonTagOnlySplitter; 3 Removeables | | ported | 20 |
| MidnightMansion | BloonTagOnlySplitter; CycleAreasAction fire blockers every 2 rounds; invulnerable stretches; 2 Removeables | | exact | 7 |
| MushroomGrotto | dark track (EnablePathTargetZone), mushroom Removeables (custom) lighting zones | | exact (zones); the custom removeable ported as a plain one | 7 |
| OneTwoTree | AfterRound events growing the land plots; area buffs on 29 plots (Damage +1, Pierce +1, Rate x0.85, Range +15 %, Price 10 % off) | | plots exact (catch-up); buffs **ported** | maps, lives, mk_maps, hero_maps2 (none on a plot); NEW map_onetwotree_areabuffs_r40 |
| PatsPond | BloonTagOnlySplitter; 4 Removeables | | ported | 6 |
| Peninsula | 3 Removeables; base area is water | | exact (water) / ported | 10 |
| Polyphemus | Water: CamoDetect + Rate x0.85 + Price 15 % off | area buffs | **ported** | 8 (all on land); NEW map_polyphemus_water_r40 |
| Polyphemus | Eye: EyeClickArea off at map start (water placeable), on again when the AfterRound trigger (round 6, every 10) fires, with the water towers suspended until the RegenRemovable lid is bought (LinearRoundBasedCost) | SetAreaActive, SuspendTowersOnArea, RegenRemovable | timing exact: VERIFIED-DECOMP P-ARSPAWNERROUND (TriggerCond tests the 1-based Spawner round: load / round set CheckIfTriggered index or index + 1, round end index + 2) and INFERRED P-STARTMAPFIRST (StartMap before the load catch-up): a CHIMPS start (round 6) opens it, Hard not; it fires as round index 44 ends in suspend_r45. SuspendTowersOnAreaAction **ported** (see Tower suspension): the towers whose areaPlacedOn is the Water area (comp 6108) are suspended when the eye opens, unsuspended when the lid is bought. Tower.Suspend 58.2 @0x180d154d0, ChangeSuspendedState @0x180d09d80, SuspendTowersOnAreaAction.PerformAction @0x1812cfcf0 | map_polyphemus_suspend_r45, mapmech_polyphemus_suspend_*, map_features: map_polyphemus_water_r40, _eye_r6, mp_quarry_sub (MATCH) |
| Polyphemus | 9 tree Removeables | | ported | |
| Quad | BloonTagOnlySplitter; invulnerable entrances / exits; 4 Removeables | | exact | 17 |
| Quarry | MoabOnlySplitter; PathMoab on after round 39 / a MOAB; fossil / waterfall click easter eggs (no sim action) | | exact | 6 |
| QuietStreet | MoabOnlySplitter; 7 Removeables with area events | | ported | 6 |
| Rake | 1 Removeable | | ported | 8 |
| Ravine | AlternateRoundSplitter + AlternateRoundMultiPath; sword (click, EmitProjectile) | | routing exact; sword **exact** (map_ravine_sword_tw) | 6 |
| Sanctuary | 8 MovingPlatformActions on StartRound (platform areas move and turn, towers ride them) | PerformAction @0x180f88600, Process @0x180f88680 (disasm), MoveSimAreas @0x180f88220, GotoPostAction @0x180f87bb0; Map.RotateAreaAroundPivot @0x180f5dca0 / MoveArea @0x180f5ce40; Tower.RotateAroundPivot / PositionTower @0x180c15230 (delta form) / MoveTower @0x180c11a30 | ON by default since 2026-12-10 (RRBTD6_NO_PLATFORMS: off; every Sanctuary recording no worse: 58.2 mp_sanctuary_dart / _mortar / _sub MATCH once the harness keeps a start tower the game recorded on BaseArea at z 0 there, "# placedarea", RRBTD6_NO_PLACEDBASE; open: update58/mp_sanctuary_sub, a Sub on PlatformCentreTopWater1, and the 1-ulp turn below): authored outlines from the scene (unrounded Transforms), catch-up GotoPostAction with the StartRound count (no GotoPreAction), curves by Unity's cubic segment cache (HYPOTHESIS P-CURVEEVAL), Process before the towers, towers on the base area not carried, tower z fixed. With it: all 9 older Sanctuary recordings MATCH, map_features_new/map_sanctuary_platforms_r40 has every platform outline and the riding Dart bit-exact to rt 3457; OPEN: a 1-ulp turn on PlatformLH1 at rt 3458 and PlatformBodyLH1 at rt 4438 (first projectile difference rt 3554), and a round-44 spawn difference at rt 6175 (as Glacial Trail's at round 13) |
| Scrapyard | crusher (click, EmitProjectile, DamageModifierForBloonType) | | crusher **exact** (map_scrapyard_crusher_tw) | 8 |
| ShipCapture | ShipCaptureController paths by ship state; AlternateBloonSplitter; Removeable | | exact | 6 |
| Skates | penguin clicks (no sim action); Removeable + area events | | ported | 6 |
| SkullTweak | BloonTagSplitter; easter egg (click sequence -> Removeable -> ToggleSplitterAction re-routes the paths) | | routing exact; toggle **ported** but unreachable (click sequence missing) | 6 |
| SpaPits | tar pits switch (click sequence -> Removeable -> ToggleSplitterAction + areas) | | toggle **ported**, unreachable (click sequence missing) | 4 |
| SpiceIslands / Spillway / Streambed | Removeables (Spillway: BloonTagOnlySplitter) | | ported | 6 / 10 / 6 |
| SulfurSprings / TheCabin | click-sequence easter eggs (TheCabin: Removeable) | | missing (click) | 6 / 5 |
| SunkenColumns | BloonTagOnlySplitter; 2 Removeables; raised terrain | | exact | 17 |
| SunsetGulch | MoabOnlySplitter; paths on by AfterRound 39 / MOAB spawn | | exact | 3 |
| ThreeMinesAround | 6 RoundRemoveables (ore mining) | | missing (no ids in map.json) | 5 |
| Tinkerton | missile (click, EmitProjectile); reverse textures | | missile **exact** (map_tinkerton_missile_tw) | 8 |
| TrickyTracks | trains (TrickyTracksTrainController: cost 2500 + 2500 per use, 60 s cooldown, a projectile along 3 paths) | | **exact** (map_trickytracks_train_tw MATCH: SendTrain cost / cooldown, the train at the track's first point 61 frames on, FollowPath over the world-space track, its Damage / stun / Ceramic +120). Train projectile from the map's .sharedAssets (Data.Behaviors.Projectiles get_Defs; mechanics.json "shared"), senders' tracks (PolyLineNodes GetPoints) as mechanics.json "track". HYPOTHESIS P-TRAINPROC: the controller's Process runs after the projectiles moved (RRBTD6_TRAIN_EARLY). Not modelled: IsInteractable's Simulation+0x2a8 check (co-op?), birds / signals (view) | map_trickytracks_train_tw |
| WaterPark | AlternateRoundSplitter; entrance event (visual) | | exact | 3 |
| Workshop | MapMods speed 1.5; chained belts; MoabOnlySplitter; PathActive by AfterRound 39 / MOAB; WorkshopPowerCore (paths extended for 20 s) and WorkshopReverseMotor (global speed) bought by the player | | exact (power core / motor: map_workshop_powercore_tw MATCH) | 11 |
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
- DungeonStatue tower (Dark Dungeons statue) DONE 2026-12-09, map_darkdungeons_statue_tw MATCH. Model: AttackModel range
   9999999, fireWithoutTarget, no target supplier; weapon rate 1, eject (0, -9.2, 22.1), LimitProjectileModel (BaseProjectile,
   limit 1, globalForPlayer: the existing limit_global), HasUpgradeableProjectiles ("DungeonStatueLights"); projectile pierce
   9999999, radius 8, Age 9999999, TravelStrait 24, Damage 50 (+50 Moabs), ClearHitBloons 1 s, UpgradeableProjectile 50000,
   TrackTargetOrOrbitTowerModel (maxTargetRange 99999, rotation 9, speeds 70 / 220, acceleration 20, accelerateInAngle 10,
   startDecelerating 25, orbitSpeed 5, orbitDistance 35, orbitTolerance 20, searchDelay 0.1, bloonTagFilter "Purple"); behaviour
   order TravelStrait before the tracker. Ported (decompiles in research/dumps/decomp/TrackTargetOrOrbitTower/ and
   TrackTargetOrOrbitTowerModel/, 58.2): model .ctor @0x18154f030 (searchDelayFrames (int)(x60), *Frames x 1/60,
   tagsToIgnore = Split); Initialise @0x181017780 / OnEmit @0x1810179a0 at emission (lastTargetSearchElapsed = roundTime,
   velocity / maxSpeed = maximumSpeedFrames, the shot's direction, emittedFrom the centre); Process @0x181017bd0, GetProjectileState
   @0x181017110 (Close GetTarget from the weapon's tower, IsBloonValid @0x181017850; the game's tracking-to-orbit point is
   (emittedFrom + diff) x 1 / (|diff| x orbitDistance), kept as is), TrackTowards @0x1810182a0, orbit (state 3: angle +
   orbitSpeed, Vector2.Rotate((-orbitDistance, 0), angle)), FilterCollision @0x181016f80 / FilterOutBloonTarget @0x181017030
   (no Purples), Collide @0x181016eb0 (own Target hit: cleared, last search 0). Game::orbit_track_step after TravelStrait
   (game.json projectile `orbit_track`, game_data 29). Settled by the recording: the search clock is roundTime (rt 414 runs
   twice, next search 420); a newer Target leaking in the frame is still tracked (rt 968, leaked_now); the tower fires its
   first light the frame after CreateTower (P-CREATETOWERLATE); the tower's rotation is the action's rotationY (mechanics
   `rot`, map_mechanics 16). Not exercised by the recording: the orbit (state 3).
   Light upgrade (2026-12-09, VERIFIED-DECOMP, unrecorded): HasUpgradeableProjectiles.OnTsmThemeAction @0x180f9fc20 /
   Upgrade @0x180fa02c0 (live light, upgradeCount + 1 < 3, its UpgradeableProjectile cost 50000 / 100000 paid, count++,
   Tower/Projectile owner = input) then Projectile.UpdatedModel @0x180fb44d0 (vtable +0x278: pierce max(CappedPierce, 1);
   Entity.AddBehaviorsOrUpdateModels keeps behaviours whose model name + type match, so the tracker / ClearHitBloons /
   display stay and the renamed Age / TravelStrait / Damage / Moabs mods are re-made after them: the tracker now runs
   before TravelStrait, OrbitTrack::first); ProjectilesCreated @0x180f9fce0 (a dead light's replacement gets
   projectiles[count]; extra shots destroyed; an upgraded light is no longer "BaseProjectile" for the LimitProjectile).
   Game::upgrade_projectile / queued_themes, game.json weapons' `upgrades`, projectiles' `upgrade_cost` (game_data 30);
   RRBTD6_NO_UPGRADEPROJ. UI: TSMThemeSmallUpgradeable.UpdateFromSimInfo @0x180eec030 / GetTsmThemeInfo @0x180f9f950
   (hud.rs); co-op Action::ThemeUpgrade. Timing of the queued action HYPOTHESIS P-THEMEFRAME (RRBTD6_NO_THEMEFRAME).
   blockSelling: read only by InGame.SellTower @0x180ddea10 (the sell button / key): Game::sell_ui / sell_blocked,
   RRBTD6_NO_BLOCKSELL; the sim's SellTower paths don't check it. doesntRotate: Tower.RotateTower @0x180d13750 skips
   only unforced turns, i.e. RotateAroundPivot (a turning map area): map_logic turn areas move such towers without
   turning them (RRBTD6_NO_DOESNTROTATE); no effect on the statue. Recorded 2026-12-10: map_darkdungeons_statue_upgrade_tw and
   map_darkdungeons_statue_sell_tw MATCH (SimRecorder map_actions kinds "theme" / "sell"). Camo: IsBloonValid @0x181017850 is
   Projectile.FilterBloon (the shot's own filters, none here) + FilterOutBloonTarget + the line test, so the light tracks and
   pops camo although the statue's attack has FilterInvisible (upgrade_tw rt 3928, RainbowCamo 3967): orbit-track shots
   without their own FilterInvisible get pr.camo (RRBTD6_NO_ORBITCAMO). The same reading for every shot is unchecked (463
   non-camo attacks have shots without the filter).
3. Player-driven map machines and weapons (RegenRemovable purchases, Workshop power core / motor, Tricky Tracks
   trains, map EmitProjectileActions behind clicks); they need UI and SimRecorder support to record.
</content>
</invoke>

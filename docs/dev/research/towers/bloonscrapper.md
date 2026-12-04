# Bloonscrapper

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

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
  OPEN druid_420_last (58.0, first diff rt 3492): Ball Lightning 4856 (game (-188.34, 4.92), range 43) fires at
  carried Red 5586/5578 (blown to 173.6, at -142.19 moving -0.52/frame, crossing from grid cell 6 to 5 that frame)
  in the clone's interval_target off-track pass; the game fires nothing until 3494, and then at an on-track Yellow
  (5729, a copy from Zebra 5684's degrade at 3493), so it never takes that Red. P-CELLCIRCLE (cell centre within
  range + radius) puts cell 5 at 46.9 from the ball (in), cell 6 at 55.9 (out). Tried: the lagged cell_pos for the
  query (fires at 3493 instead, still wrong; reverted). Next: what cell the BloonGrid files a MoveWithWind-carried
  bloon in (its track spot? the cell when the carry began?) - add the bloon's grid cell to the recorder's WC line.
  (old) OPEN 400: first position drift rt 81 (a MOAB's first suction step 0.0008 off: its start z / the centre?), bloons
  differ from rt 1606. OPEN 500: shot positions at rt 82 off by ~0.015 (the tower's aim at a MOAB circle?), bloons
  from 177. OPEN 003-005: the hover air unit (HoverMovement), not started.
  RULES 2026-12-02 (credit run, decomp read, no code): MOAB leak (000_r40, rt 1834). moabsBlockBloons is NOT
  unmodelled: it is model +0x80 and is read only in Bloonscrapper.HasRoom @0x181025650 (game.rs scrap_has_room
  matches it: false when held >= capacity; a held bloon itself -> false; a MOAB candidate needs moabLimit (+0x7c) >
  held MOABs; any held MOAB blocks the rest when moabsBlockBloons). ApplyWindToMoab @0x181024eb0 is modelled too
  (WindModel distance = (int)(TotalSpeedFrames x timeShredded x (1 - health factor) x moabDistanceMultiplier) with the
  sign-flip constant, constantSpeed = suctionSpeed). Process @0x181025e50 per held bloon: only while its shred state
  is active (+0xa0 == 1) and shredRate frames since the last hit (+0x90): Collide, hits +0x98 += 1, damage dealt +0x94;
  release when non-MOAB: hits >= shredBloonHits (+0x38) (or zero-hit rule, +0x84 maxShredTimeFrames vs +0x9c); MOAB:
  damage dealt >= maxMoabDamage (+0x40) or hits >= shredBloonHits / time cap; on release remove the held mutator
  and give ejectWindModel (non-MOAB) or ApplyWindToMoab (MOAB). So the rt 1834 leak is not a missing rule here: look at
  the held-MOAB release test (damage dealt vs maxMoabDamage 500) or HasRoom's candidate order, with a scrapper_000_r40
  compare, in a later chunk.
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

## HoverMovement (tiers 003-005) rules, read 2026-12-02
Decompiles: research/dumps/decomp/HoverMovement/Process@181056020.c, ApplyMovement@181054b00.c. Field names/offsets:
field_offsets.json (HoverMovement, HoverMovementModel). Model values from the Bloonscrapper-003/005 dumps: 003 minSpeed 15,
maxSpeed 40, decelerateAngle 90, minTurn 10, maxTurn 90, accel 5, decel 10, maxTilt 25, stayInTowerRange true,
chargeSpeedMult 1.35, chargeSuctionRateMult 3, chargeRadius 25, speedBoost per red .05 / rainbow .01 / bfb .01, boostMax 1,
terrainSpeedModifier 0.8, chargeCooldown 45 s, chargeRefreshAfterLeak 0, maxChargeDuration 45 s, speedBoostDuration 3 s.
005 differs: accel 1, stayInTowerRange false, terrainMod 1.0, chargeCooldown -1, chargeRefreshAfterLeak 45, maxCharge -1.
The air unit also has PatrolPointsSettingModel (pointSwitchDistance 25, lockToInsideTowerRange) and AttackMinimumRange 20.

Process (once per tick, on the tower's HoverMovement):
1. Lazy-bind `scrapper` from the tower; none -> return.
2. speedBoostRemaining > 0: decrement; at 0, speedBoost = 0.
3. pos = hover transform position (xz). area = Map.GetAreaAtPoint(pos). currentTerrainModifier = 1.0 if the area exists and
   (area type == 0 or the tower model IsPlaceableInAreaType(type)); else (no area, or not placeable) model.terrainSpeedModifier.
   scrapper+0x98 = speedBoost + 1.0 (_DAT_1843e8c30 is the 1.0 base, by its use in ApplyMovement).
4. Charge: if model.chargeCooldownFrames > 0: tick currentChargeCooldown down to 0; when not already mutated by ChargeMutator,
   cooldown == 0 and dist^2(tower, hover) < towerRange^2: BloonManager.GetTarget(chargeRadius around the hover position, no
   filter); a bloon found -> Charge() and currentChargeCooldown = chargeCooldownFrames.
5. Destination: patrol mode -> GetPatrolPosition(); else BloonManager.GetTarget (radius = tower range if stayInTowerRange
   else a large const _UNK_1843e910c, around the tower, BloonFilter on `attack`). Invalid target -> the tower position. If
   dest == current position, nudge by const _UNK_1843e8c70. If dest != position -> ApplyMovement(dest, dt = _DAT_1843e8ca0).

ApplyMovement(dest, dt):
- heading = hover rotation Y. mult = (speedBoost + 1) * currentTerrainModifier; ChargeMutator active: *= chargeSpeedMultiplier
  (model+0x54). dt' = dt * mult.
- stayInTowerRange (and display name != ""): if dist^2(tower, hover) >= range^2, dest = tower position.
- target angle = rotation of normalize(dest - pos); delta = DeltaAngle(heading, target).
- turn speed = clamped lerp(minTurn, maxTurn, currentSpeed / maxSpeed); heading = MoveTowardsAngle(heading, target, turn * dt').
- if |delta| > decelerateAngle * const _DAT_1843e8c28: currentSpeed -= deceleration * dt', else += acceleration * dt'.
  Clamp to [minSpeed, maxSpeed].
- pos += forward(heading) * currentSpeed * dt'. If !canMoveOutsideScreen: Map.GetPointWithinMap. Hover y = const _UNK_1843e9164.
- tilt (visual): target = (turn / (maxTurn - minTurn)) * maxTiltAngle, negated when delta < 0; currentTilt moves toward it
  by dt'; display rotation = AngleAxis(heading + const) * AngleAxis(tilt, forward), written to the air unit's display.

OPEN: values of the consts _DAT_1843e8c30 / _DAT_1843e8c28 / _DAT_1843e8ca0 / _UNK_1843e8c70 / _UNK_1843e910c (data section
@1843e8xxx), Charge / GetPatrolPosition / ChargeMutator.Mutate bodies, speedBoost growth on pops (speedBoostPer*Popped,
scrapper side), and whether the garbled Vector2.Rotate of the (0,1) base vector in ApplyMovement matches forward(heading).
Confirm with a recording before porting.

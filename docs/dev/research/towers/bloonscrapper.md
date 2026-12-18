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

## HoverMovement (tiers 003-005) rules, 58.2 read 2026-12-09 (VERIFIED-DECOMP)
58.2 decompiles (research/dumps/decomp/): HoverMovement/Process@18105ced0, ApplyMovement@18105b9b0, Initialise@18105c770
(Ghidra dropped its body: read with `disasm.py 18105c770 x --va --clean`), Charge@18105c1e0, GetPatrolPosition@18105c3f0,
OnBloonDegrade@18105ca00, OnBloonDestroy@18105cbe0, OnBloonLeaked@18105cd10; ChargeMutator/Mutate@18104ec90;
AirUnit/Initialise@18100cf40, Attatched@18100c7d0; FireFromAirUnit/EmitPosition@180f9c9e0, EmitRotation@180f9caf0;
SMath: Vector2/.cctor@181285a00, Rotate@181285890, get_Rotation@181285b20; Math/DeltaAngle@1806b64e0,
MoveTowardsAngle@18125f4d0, Lerp@18125eb70. (The 58.0 files @181054b00/@181056020 are the old build.)
Field offsets: field_offsets.json (HoverMovement, HoverMovementModel). Model values (003 / 005): minSpeed 15, maxSpeed 40,
decelerateAngle 90, minTurn 10, maxTurn 90, accel 5 / 1, decel 10, maxTilt 25, stayInTowerRange true / false,
chargeSpeedMult 1.35, chargeSuctionRateMult 3, chargeRadius 25, speedBoost per red .05 / rainbow .01 / bfb .01, boostMax 1,
terrainSpeedModifier 0.8 / 1.0, chargeCooldown 45 s / -1, chargeRefreshAfterLeak 0 / 45 s, maxChargeDuration 45 s / -1,
speedBoostDuration 3 s. Air unit: PatrolPointsSettingModel (pointSwitchDistance 25, lockToInsideTowerRange),
AttackMinimumRange 20.

Constants (GameAssembly.dll 58.2, read from the file via the PE section table): _DAT_1843efc30 = 1.0 (boost base, Lerp clamp),
_UNK_1843efc28 = 0.5 (decelerate half-angle factor), _UNK_1843efca0 = 1/60 f32 (0x3c888889, the per-tick dt),
_DAT_1843efc70 = -1.0, _UNK_1843f00fc = 99999.0 (search radius without stayInTowerRange), _UNK_1843f0154 = 250.0 (hover
height z), _UNK_1843efc68 = 360.0, _UNK_1843efee4 = 180.0, _DAT_1843efc90 = sign mask, _UNK_1843efd70 = abs mask.

The hover is the air unit's own entity: AirUnit.Initialise adds the AirUnitModel's behaviours (HoverMovement among them)
to the air unit entity; hoverTransformBehavior = that entity's TransformBehavior (position Vector3Boxed +0x58, rotation
Vector3Boxed +0x60, heading = rotation +0x10).
Initialise: hoverTransformBehavior bound; position z = 250; heading = 180.0; currentSpeed 0, speedBoost 0, terrainMod 1.0,
patrolPointsSetting null, canMoveOutsideScreen false, currentChargeCooldown = model.chargeCooldownFrames; subscribes the
three bloon events; attack (+0xb8) = a behaviour looked up on the tower entity. AirUnit.Attatched (runs later) does
TransformBehavior.Set(airUnit transform, the tower's transform), i.e. copies the tower's position AND rotation (a fresh
tower: rotation 0), then z = tower z + a height. So the hover starts at the tower position with heading = tower rotation (0),
not 180 (scrapper_005 below confirms heading 0 at rt 1). HoverMovement.Attatched (@180515a20) only rebinds the model and sets
currentChargeCooldown = -1 when chargeCooldownFrames < 0.

Process (once per tick):
1. Lazy-bind scrapper (Bloonscrapper behaviour of the tower); none -> return.
2. speedBoostRemaining > 0: -= 1; reaching 0 -> speedBoost = 0.
3. hover z = 250. pos = hover xy. area = Map.GetAreaAtPoint(pos). currentTerrainModifier = 1.0 if an area exists and (its type
   == 0 or TowerModel.IsPlaceableInAreaType(type)); else model.terrainSpeedModifier. scrapper.shredSpeedMult (+0x98) =
   speedBoost + 1.0.
4. A check on this+0x58 (FUN_180003dd0 slot 8; likely the tower's paused/stunned state) true -> return (no charge, no move).
5. Charge (only chargeCooldownFrames > 0, i.e. 003/004): currentChargeCooldown > 0 -> -= 1. If the tower is not mutated by
   ChargeMutator, cooldown == 0, dist^2(tower pos, hover pos) < range^2: BloonManager.GetTarget(radius chargeRadius,
   TargetType Close (static +0x48), centre = the owner proxy's position (+0x58: the TOWER, not the hover; recordings
   types_t20/t22/t42 scrapper_004, P-CHARGETOWER 2026-12-15), no filter); found -> Charge(); cooldown = chargeCooldownFrames.
   Charge(): lazily new ChargeMutator (id ChargeMutatorId, +0x70 = chargeSpeedMultiplier, +0x74 = chargeSuctionRateMultiplier);
   tower.AddMutator(mutator, duration = chargeCooldownFrames ticks (model +0x78; not maxChargeDuration), ...).
   ChargeMutator.Mutate(TowerModel): finds two behaviour models by type, multiplies the second's +0x34 by the suction mult
   and sets its +0x80 = true (types unresolved; likely the scrapper's suction model). Speed side: ApplyMovement below.
   OnBloonLeaked: currentChargeCooldown = max(0, currentChargeCooldown - chargeRefreshAfterLeakFrames).
6. Destination: if the tower's TargetType id equals the patrol string (uRam1856cdf20) -> GetPatrolPosition(); else
   BloonManager.GetTarget(radius = tower range if stayInTowerRange else 99999, centre = the tower position, the tower's
   TargetType, BloonFilter(attack)). Target invalid -> dest = tower position. dest == hover xy -> dest += (0, -1).
   dest != hover xy -> ApplyMovement(dest, 1/60).
   GetPatrolPosition: patrolPointsSetting (lazy GetBehavior on the tower), points = its path (vtable +0x9a8);
   p = points[pathIndex]; if dist^2(hover, p) < pointSwitchDistanceSquared: pathIndex += 1 (wrap to 0), p = points[pathIndex].
   Returns (p, 250).

ApplyMovement(dest, dt = 1/60):
- pos = hover xy; heading h = fmod(rotation.y, 360) (C fmod via double: sign kept, no wrap to [0,360)).
- mult = (speedBoost + 1) * currentTerrainModifier, * chargeSpeedMultiplier while ChargeMutator is on the tower; dt' = dt*mult.
- If the tower's TargetType id != the patrol string and stayInTowerRange and dist^2(tower, hover) >= range^2: dest = tower pos.
- fwd = Vector2.forward (0, 1) rotated by the OLD heading h: Rotate(v, deg) uses a = -deg*Deg2Rad,
  x' = cos a*x - sin a*y, y' = cos a*y + sin a*x, so fwd = (sin h, cos h) (f32 sinf/cosf).
- target = Vector2.get_Rotation(dest - pos) = atan2 * Rad2Deg (SMath convention, rotation 0 = +y);
  delta = |DeltaAngle(h, target)| (Unity DeltaAngle: Repeat(t-h, 360), > 180 -> -360).
- turn = Lerp(maxTurn, minTurn, currentSpeed / maxSpeed) (clamped t; fast = slow turning; uses the speed BEFORE this tick's
  change). newHeading = MoveTowardsAngle(h, target, turn * dt') (Unity semantics).
- delta > decelerateAngle * 0.5 -> currentSpeed -= deceleration * dt', else += acceleration * dt'; clamp [minSpeed, maxSpeed].
- newPos = pos + fwd * (currentSpeed * dt'); !canMoveOutsideScreen -> Map.GetPointWithinMap. Position = (newPos, 250);
  rotation.y = newHeading.
- Visual only: targetTilt = (turn / (maxTurn - minTurn)) * maxTilt, negated when the signed DeltaAngle < 0;
  currentTilt = Lerp(currentTilt, targetTilt, dt'); display rotation = AngleAxis(newHeading + 180, up) *
  AngleAxis(currentTilt, forward), written to every display node of the air unit (+0x60/+0x68).
Speed boost (any bloon event, the hover's subscriptions; only if speedBoostDurationFrames != 0 and, with
stayInTowerRange, the bloon within tower range of the tower): OnBloonDestroy: speedBoost += perRedPopped; OnBloonDegrade:
only bloons whose base id is one of two strings (by field use: Rainbow -> perRainbowPopped (+0x64), the other -> perBfbPopped
(+0x68)); then speedBoost = min(speedBoost, speedBoostMax), speedBoostRemaining = speedBoostDurationFrames.
No check on which tower popped the bloon was seen.

Emission: FireFromAirUnit.EmitPosition = the air unit's position (x, y, z=250); EmitRotation = its rotation.y.

Recording check (pending/_canary582/scrapper_005.rec, 58.2, tower at (-112.815414, -30.9), rotation 0):
rt 1: P 456 (Projectile, attack 0 AttackAirUnit) at the tower position, rotation 0, z 0 -> emitted BEFORE the hover moved;
P 466 (MoabDamageProjectile, attack 1 MoabCloseAttackAirUnit) at (-112.815414, -30.65), z 250, rotation 1.5, D = (sin 1.5,
cos 1.5) -> emitted after the hover's first Process: heading 0 (copied from the tower), currentSpeed 0 -> turn rate
Lerp(90,10,0) = 90 deg/s -> heading 0 + 1.5; speed 0 + accel*dt' clamped to minSpeed 15; move fwd(0) * 15/60 = (0, +0.25).
Later pairs (every 15 ticks, e.g. rt 16: 478 at rot 15.5, 488 at rot 16.5, 488 - 478 = 0.25 along 15.5 deg) repeat this:
attack 0 sees the pre-move hover, attack 1 the post-move hover; at speed 15 the turn is Lerp(90,10,15/40) = 60 deg/s = 1/tick.
So on 005's tower the update order per tick is attack 0 -> HoverMovement.Process -> attack 1 (port the behaviour order).
Recorded rotations past 180 read -171.1 etc. (the projectile side normalises; the hover's own heading is the unwrapped
MoveTowardsAngle value, fmod-ed on the next tick).

OPEN: the two degrade strings (uRam18570e100 / 18568ad38) and the patrol TargetType string (uRam1856cdf20) by value; the
this+0x58 early-return check in Process (slot 8); ChargeMutator.Mutate's two behaviour types; why the tower's two attacks
straddle the hover's Process (entity/behaviour order, confirm on 003/004 recordings).

### Clone port (P-HOVER, 2026-12-09)
`hover_process` / `hover_apply` / `hover_bloon_event` in renderer/src/game.rs, data `tier.hover` (build_game_data.py;
existing game.json: `tools/rec/patch_hover.py <local_extracted> <game.json>`). RRBTD6_NO_HOVER turns it all off.
- The hover runs in the tower's attack loop before the first attack at index >= `hover.before` (the attacks listed ahead
  of the AirUnitModel), else after towers_phase. attack_pos, from_air emission rotation (EmitRotation) and z, the
  suction centre (get_SuctionCentre @0x18102b210 uses the AirUnit's position and rotation) and Bloonscrapper's
  shredSpeedMult (speedBoost + 1) follow it.
- The hover's GetTarget filter is the tower's first attack (AttackAirUnit) filter: FilterOutOffscreen matters
  (scrapper_005 rt 31: a bloon at x -176 is not chased).
- HYPOTHESIS P-HOVERZONE (RRBTD6_NO_HOVERZONE): the SlowBloonsZone is centred on the hover (scrapper_005 rt 85: a Ceramic
  37.7 from the tower, ~50 from the hover, unslowed by the radius-40 zone).
- Boost events: one OnBloonDestroy per Bloon object destroyed, the layers a hit pops through raise none (scrapper_005
  rt 91-107: four Ceramics shredded whole, boost 4 x 0.05; the shot pairs' spacing gives speed x mult every 15 ticks).
  HYPOTHESIS P-HOVERDEGRADE: Rainbow / Bfb degrade boost keyed on the model before the pop. Leaks raise no destroy.
- Not modelled: the Process early return (this+0x58 slot 8), ChargeMutator's suction-rate side (two unresolved
  behaviour types), OnBloonLeaked's charge refresh (0 on 003/004 anyway), the patrol TargetType, tilt (display).
- Result: _canary582/scrapper_005 matches (first difference was rt 1).

## Patrol Points (x-x-3+), P-PATROL 2026-12-17
Ported from decomp (details in history/sim-fixes-done.md P-PATROL): two player points, within range on 003/004
(lockToInsideTowerRange), anywhere on 005; default on switching, while unset and locked: tower x -/+ range. The hover
cycles them (switch at 25), no range pull. UI: the theme's TSMActionButton, two clicks. Unrecorded: scenarios
scrapper_00{3,4,5}_patrol.json. OPEN: the TargetType id string ("PatrolPoints" inferred); PatrolPointsSetting's
OnTowerCreated / OnEarlyRoundEnd handlers (not read); dot/line display (Process/StartDraw) not drawn.

## Hover display (x-x-3+), 2026-12-10
- The tower's DisplayModel at x-x-3+ is only the ground base (BloonscrapperBasexx3/4/5: base, fan, paint cans). The monkey
  on its Hoverscrapper is the AirUnitModel's display (`AirUnitModel_Hoverscrapper_`.display: 003-/004-/005-Bloonscrapper,
  and 013/014/023/024/103/104/203/204 for crosspaths; x-x-5 crosspaths reuse 005). The clone drew only the base.
- Now: build_game_data `hover.display` + `maxTiltAngle`; export_tower_assets exports it to models/air/; main.rs draws it
  at HoverState.pos with the heading (flight direction heading - 90 in the clone frame, as FireFromAirUnit.EmitRotation),
  the display-only currentTilt as bank, shadow under it. Its MonkeyAnimationController's states are all VehicleAttack
  (export_anim_states): state 0 loops, an attack restarts it.
- STAND-IN (as P-HELIHEIGHT): drawn at height 40 like the Heli (both AirUnits sit at sim z 250). OPEN, needs a capture:
  the draw height, the tilt sign, and whether the game's "heading + 180" display yaw matches our model-forward
  convention like the Heli's. Scenarios tools/mod/scenarios/scrapper_00{3,4,5}_hover_view.json.

- Screenshots (scrapper_00{3,4,5}_hover_view_<frame>.png, recorded 2026-12-10): the game draws the hover over its
  sim ground position (within a few units; the game's position from the hover's projectile spawns), as ours does with
  the height compensated. Height 40, tilt and yaw sign are not readable from these shots: they stay STAND-IN.
- P-HOVERTAGS (RRBTD6_NO_HOVERTAGS): HoverMovement.Process (VERIFIED-DECOMP 58.2 @0x18105ced0) picks the destination
  with BloonFilter(attack), so the AttackAirUnit's FilterOutTag "Moabs" (0-0-3) counts. scrapper_003_hover_view: the
  game hover circled the tower while a MOAB was in range; the clone chased it from rt 81 (135 frames differ -> match).
  The charge GetTarget passes no filter. OPEN scrapper_004_hover_view: 355 bloon frames differ either way.
## Boss set leads (pending/gaps_boss *_scrapper_*, 2026-12-14, OPEN)

- lych_scrapper_050 (first state diff rt 361): the clone's Lych regrow heal (RegrowHeal, 1.5%) goes at 361
  (13850 -> 14000) as in lych_dart_500, but the game's Lych never heals at 361 / 901 / 1441 / 1981, only at 2521
  (after the scrapper stops hitting it). LychBossSuperScript.ProcessRegrow (@0x1813564c0) needs regrowPauseCount < 1
  and regrowEnabled; RemoveRegrow (@0x180a70a40, a shared stub: regrowEnabled = 0) / PauseRegrow (@0x181356020) have
  no direct callers (interface / virtual). Lead: the scrapper's suction / shred (cleanse-regrow path) calls the boss's
  RemoveRegrow on each hit, so only a drain with no scrapper hit for 180 frames after it heals. Find the caller first.
- lych_scrapper_005 (cash rt 368): the hover's shots drift from rt 226 (0.007) to ~1.0 by 367 (shot 1169 at
  (-87.15, -21.97) vs the clone's (-86.10, -22.91)); the game's shot then reaches Black 1162 at 67.9 (radius 60 + 8).
  HoverMovement destination with the boss on the track (GetTarget with the tower's TargetType) is the place to look.
- lych_scrapper_500 (position rt 93): the held MOAB's suction step 0.0003 off: the known OPEN suction precision (as
  scrapper_500 in the scrapper set).

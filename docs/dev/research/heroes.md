# Heroes

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### HERO LEVELS (2026-11-28, pending/hero_levels: every missing level 1-20 per hero, tools/mod/gen_hero_levels.py)
- STATE at the app restart (2026-11-29 01:25): recorded so far: Rosalia, Corvus, Etienne, Psi, Adora (all),
  Benjamin l01 / l02 / l04 / l05. Next: Benjamin l06-l19, Corvus l02 again (the SM lines), then
  brickell, churchill, dand, ezili, geraldo, gwen, jones, obyn, pat, sauda, silas (scenario names:
  names: tools/mod/scenarios/<hero>_lNN_rRR.json for every level 1-20; skip any .rec already in pending/hero_levels).
  Uncommitted: XRANGEEND (env-gated) in game.rs: Long Arm of Light's range_up ends before its last
  frame's attacks (adora_l14 rt 1000: the game aims at the MOAB's front circle). Build, check
  adora_l14_r60, full regression with XRANGEEND=1, then make it default and commit. Don't record during
  a regression or a build (out-of-memory twice).
- Owner priority: heroes (every level, every ability) and maps before bosses / modes.
- Adora 18/19 new levels (fixed l11 / l12 / l14: boosts and range-ups end before their last frame's
  attacks). OPEN l15 rt 887: the Ball of Light tower (840, weapon every 3 frames, pierce 11) makes
  projectile 4638 at (-93.65, -55.34) whose hits land 90 away, at (-1, -32) (Black 4162, White 4525,
  five Reds: 7 hits, pierce 11 -> 4); the clone's (same spot, same frame) hits 6 other bloons. A beam /
  line projectile: compare the clone's line (its target and reach) with the game's.
  2026-11-29: the clone's line hits the same White target and the same five Reds; it only misses Black
  4162, which the game meets first (no damage, pierce 11 -> 10). The Black (-3.03, -28.17) is 94.1
  along the line to the White (94.9 long) and 9.8 off it; radius 1 + Black 8 = 9, so only the grid's
  bucket walk can take it (CollisionGrid.GetInLine: bloons by bucket, as adora_l20_mk's Yellows).
- Benjamin 17/17, Psi 17/17.
- Brickell 16/17 (2026-11-29). FIXED l07 (HYPOTHESIS P-BLASTINHERIT): a projectile made from Blast
  Chain's mutated model keeps the mutator: made by the tower while it lasts, or by a projectile that
  has it (recording brickell_l07_r40 rt 1306: mine 979 from the SeaMineThrowing 968 thrown at 1284,
  the ability over at 1300, seeks at double speed). Exhaust::blast / Game::emit_blast;
  RRBTD6_NO_BLASTINHERIT. OPEN l11 rt 1951: the mine thrown at 1951 leaves from the throw marker at
  (3.55, 14.97): the game's base turned 0.5 a frame from 1906 (pistol's last throw 1784) to
  -55.688, the direction of that mine, so ChurchillBaseRotation's turret display follows the mine
  attack's aim (AT 204 1, a point) too; the clone's base_rotation_step only looks at the pistol's
  offset_aim and stays at -71.36, so EmissionClosestOffset picks the old marker (-6.2, -4.6).
  More: the mines leave along the base (rot -71.3561 at 1801 = the base then; -55.688 at 1951 = the
  base after its turn); the base reached -71.3561 at 1664, so 1906 is its 240-frame pause ending
  (2026-11-30) TRIED (Mac copy): past ignoreParentRotationFrames the display = base + turret_rel (the turret riding
  the base with its old offset): no effect, the clone's pistol aim at 1784 is -71.3561 (DBGBASE offset_aim), the
  base's own angle, so turret_rel is 0. The -55.688 has to come from the mine attack (AT 204 1, a point target),
  not the pistol: find what sets the turret display's rotation from AttackSeaMine before its 1951 throw.
  (1664 + 240 + 2) and it turns to the turret display's angle then. The pistol's last throw was at
  1784 (ATP (-80.30, 40.20), offset (0, -11.6)): its angle from the tower doesn't come to -55.688
  by atan2(x, y) from (-9, 9) (-66.4) or from the offset origin (-59.0 / -74.6). Where -55.688
  comes from is the open question (the pistol's display after ignoreParentRotationFrames?).
- Rosalia 17/17 (with l03 / l10 / l20 already: 20/20). Fixed: Flight Boost lasts lifespanFrames of
  ROUND time from the activation (`rm_boost` = end round clock): rt 1600 whether or not a frame
  between rounds came in between (l16 vs l10_mk); her level-1 weapon (no SwapProjectile) still
  ejects by the AirUnit rotation (FireFromAirUnit). P-BOOSTENDORDER holds (one more pursuit step).
- Corvus 8/16 (l12 to re-record). Open:
  - l01 rt 1203: on the frame between rounds 20 and 21 the game destroys the Spirit's body projectile
    (472, SyncProjectileMovementToTower, AgeModel rounds 9999999) and its weapon makes a new one (664)
    at rt 1204 at the Spirit's exact spot; the Spirit also moves on that frame. The clone keeps 472
    and holds the Spirit. l03_r20 keeps one body all run. What removes it at round end?
    2026-11-29: corvus_l02_r20 does the same at rt 2792 (round 20 -> 21, body 484 -> 1263); l05 / l09
    never. Tried P-SPIRITBODY (drop the body and refire on a hero level-up): no effect, the clone's
    Corvus levels at different frames (DBGXP: l01 210 xp at rt 1203, level 2 only at 2793; l02 no
    level-up by 2793) and the game's replacements don't line up with that XP either way (per-level vs
    cumulative thresholds 257 / 656 / 1425). Reverted.
    FIXED (2026-11-29): the clone split each round's XP over Corvus AND his Spirit (a sub-tower with
    his def; the co-op DistributeXpToHeroes change): HX lines (l01 rt 1202: +420, level-up, 0 -> 163;
    l02 rt 2792: +460 -> level-up) say all of it goes to Corvus. Sub-towers are no longer counted.
    The bodies are replaced on those level-up frames; dropping the body and refiring the Spirit's
    weapon on a level-up (P-SPIRITBODY) still leaves a clone body at rt 1203 and moved l01's first
    bloon difference to 1263: reverted, open.
  - l02 (1240 bloon frames), l09 (1438, the l10 Spirit re-hit family), l14 / l15 (620+), l06-l08
    (~50 bloon frames from rt ~3542).
  - l02 rt 2224: the idle Spirit (no target, no draws) near the map's bottom edge (y 111.4-111.9)
    turns harder in the game ((-17.769, 111.398) vs the clone's (-17.817, 111.49)); exact to 2223.
    Re-recorded with SM lines (SimRecorder: dir, state, speed, accelerating, nextIdle, lastSearch,
    lastBloonValid, paused) and DBGSPIRIT in the clone: at rt 2219 the clone drops its Bloon target
    (Green 950, 0.79 away in 2D, tolerance 1.41) as reached and turns to a point; the game keeps the
    bloon valid until rt 2223 (SM lastBloonValid frame 2241 = rt 2223, when 950 crosses y 116 off the
    map). Dropping the reached test altogether breaks every other Corvus recording, so the game's
    'reached' measures differently: try 3D (Spirit z vs bloon z), the bloon's position before its move,
    or the destination point the Spirit steers to rather than the bloon.
    UpdateTargetingState (@0x180d97cb0, decomp read): a Bloon target stays while not destroyed (+0x21),
    camo-visible (tower +0x196 / model +0x8a), model +0x8f clear, Map.IsPointOnMap(bloon), and
    tolerance^2 <= DistanceSquared(tower Position (behaviour +0x60), Target.Position) - the clone's rule.
    Every alignment of the positions at rt 2218 / 2219 still says reached (0.65-1.40 < 1.41), so check
    first that the game's target is the clone's Bloon(125): it may be another bloon (log the
    currentTarget's bloon id in the SM line).
  - The Spirit-body family (l07 rt 3550, l10 rt 2161): the game's body hits a bloon one frame
    before the clone's, and at 3550 only positions after both moved put the Black in reach (15.9 vs
    16.8). TRIED and reverted: colliding sync_tower projectiles after their sync (instant_pass,
    after-move) instead of in the frame-start pass: l07's first difference moved to rt 1954, worse.
    Next idea: the body's own radius / the Spirit's offset from the tower, or the body's collision
    using the Spirit tower's position this frame rather than the truncated sync position.
  - FIXED l04 rt 401: one Haunt explosion per hit (a bloon popped through in one hit makes no layer
    objects, so OnBloonDegrade runs once; the clone's virtual layers each looked like the last).

- Etienne 0/17 new levels exact, but bloon-exact at l01-l09, l16, l17, l19 (drone positions only).
  l11-l15 (1312 bloon frames from rt 2288) and l18 follow from drone drift: etienne_l11 rt 1798, swarm
  drone 906 lands home (within 14) and is removed; drones 850 / 878 / 934's velocities are off by
  ~0.04 with the clone's heli_ghosts for it (same residual as etienne_l03 rt 1510). The exact
  repulsion of a drone removed that frame: FIXED (P-GHOSTORIGIN) - the destroyed drone stays in the
  others' lists that frame with its AirUnit position read as (0, 0): etienne_l03_r20 exact,
  hero_new 2/4, mk_hero 46/52.
- P-ETIENNEBUFF (2026-11-29): darts mapped to their drone (nearest HM at creation): pets' darts 32
  frames at l01-l07, 29 from l08; swarm drones' 32 at l03-l09, 29 from l10. The clone now keeps
  Etienne's own support on pets to level 7 and on swarm drones to level 9: etienne_l04-l09 exact,
  l16 / l17 better, nothing worse. The game mechanism (DroneSupport.SyncMutators vs the support's
  re-application per upgrade) is still to be read in the decomp.
  (2026-12-15) Explained by P-UAVRESYNC (HYPOTHESIS, RRBTD6_NO_UAVRESYNC): the cut is the UAV (level 8) / UCAV
  (level 10 ability) arriving. Its global camo support lands on Etienne, his model is mutated, DroneSupport.UpdatedModel
  (58.2 @0x18104c640) sets spawnAndUpdateDrones, and the next Process (@0x18104b1f0) runs SyncMutators (@0x18104bbf0),
  which strips the drones' mutators he lacks (his own Range:Etienne). A drone spawned before such an arrival keeps
  66 / 32-frame darts until it: pets placed at l10 (UAV made rt 2, ATR 66 rt 1-3, 60 from 4); the l10 swarm cast
  with the UCAV (made 399: 66 at 400, 60 from 401); the swarm of 1807 after the UCAV of 1783 keeps 66 until the
  UAV is made again at 2863 (60 from 2864). `# herolevel` drones count as spawned at the new level (sync_from 0).
  The lv <= 7 / <= 9 caps stay for drones spawned after the UAV is out (a pet a mid-game level-up adds: unverified).
- P-DRONEKEEP (2026-11-29): HeliGroupOffset (Update @0x18102e330) refills idsOfHelisUsingOffset /
  availableOffsets only when needsUpdate is set, which a drone's creation does and its removal
  doesn't: the 7 slots made with the swarm at rt 401 stay after the swarm dies (etienne_l11_r60
  rt 2254: drone 509 is back on slot 2's (12.99, 7.5); the HM line's 8th / 9th columns are the
  drone's lastGroupOffset). Game::drone_offset_ids. l16-l18 exact.
- P-ENTRYSEG (2026-11-29): a bloon Bloon.Move clamps to 1.25 x radius behind the entrance is on
  its new path segment at once (the segment lists otherwise trail a move behind, seg_dist):
  etienne_l11_r60 rt 2263, a Pink clamped 160.14 -> 173.6 was still on segment 22 for the Last
  drone. l12-l14 exact. RRBTD6_NO_ENTRYSEG turns it off.
- OPEN etienne_l11_r60 rt 2264 (drone 481, 7e-4), etienne_l15_r60 rt 1380 (three drones),
  etienne_l19_r80 rt 1975: drones 452 / 484 / 512 / 540 all fire at 1975 at Bfb 593 (AT ... 593 1)
  and the game snaps each to face it (RotateToTargetAirUnit; HM rotation 540: 19.54 -> -73.88), so
  shot 9813 leaves 540 at (-30.38, -25.93). The clone snaps 452 / 484 / 512 (105.56 / 142.91 /
  -121.47, exact) but not 540 (21.41), whose shot leaves at (-17.12, -19.40); 540's rotation is
  already off at 1974 (clone -39.52, game 19.54) though its position is exact. Look at why
  air_rotate_to gets no target for drone 540 (game_rot vs hm_rot, its hm_target / `best`).
- OPEN etienne_l01_r20 rt 3498 / etienne_l02_r20 rt 3501 (3 position frames each): pet darts live
  29 frames in rounds 19 and 21 but 32 in round 20 (l01: made at 1-471 -> 29, 1091-2657 -> 32,
  3468 -> 29); the clone's dart 1425 (made 3468) lives past 29. Lead: Etienne's own Range support
  reaches his pets from a level-up (round 20) until the next round start re-syncs them
  (DroneSupport.SyncMutators); compare with P-ETIENNEBUFF's level <= 7 rule.
  (2026-11-29) Levels in l01 (DBGXP): 1 to rt 1085, 2 from 1085 (the round-21 start), 3 from 3467 (round 22). So
  the pets' darts are buffed (32) only while he is level 2: placed at 1 -> 29, levelled to 2 -> 32, to 3 -> 29.
  Neither P-ETIENNEBUFF's level <= 7 nor a plain round-start re-sync gives that; check what the 1 -> 2 and
  2 -> 3 upgrades do to the pets (remade or only synced: sig(1) vs sig(2) vs sig(3) in P-DRONESYNC).
  FIXED (0.710, HYPOTHESIS P-SYNCFROM, diagnosis by the co-op session from the decomp): DroneSupport's
  spawnAndUpdateDrones runs SyncMutators once per upgrade, stripping the parent's own support (Etienne's support
  doesn't buff himself); Support has no Process, so its mutator goes back on only when it is new or its model
  changed. DroneState.sync_from (0 at spawn, else the previous sync level): keep_own needs the support's signature
  to differ between sync_from and sync_level, under P-ETIENNEBUFF's cap (the support is identical 2-15, so the
  l8 cut stays empirical). etienne_l01 / l02 MATCH; hero_levels 271 -> 273, no losses. RRBTD6_NO_SYNCFROM.
- OPEN corvus_l06 / l07 / l08 (from rt 3542 / 3551): the Spirit body (547, damage 3) takes Black
  1306 to Blue in the game (deplete 4: Haunt's +1, Haunt.GetModifiedDamage) and to Green in the
  clone: the game's Haunt went on 1306 at rt 3481 (Projectile 1735, PO and its only hit that frame,
  no W update on Corvus or the Spirit; 1306 at (40.8, -18.09), 801.7 along), the clone's on a Zebra
  at (-0.46, -36.92) (DBGDMG rt 3482). Earlier Haunts: 1959, 2139, 2319, 2521, 2821 (the previous
  haunted bloon 1196 gone at 3429). The clone casts at the same frames (RRBTD6_DBGHAUNT: 1960 ...
  3482, its +1) but picks Zebra 514, 112 from Corvus and 77 from the Spirit; the game's 1306 is 35.5
  from the Spirit at (75.86, -22.72) (1289, 35.1 away, not taken; all Blacks). Corvus's Haunt
  attack (AT 392 1, Strong) holds Green 1720 at that time, so the cast doesn't use it.
  Re-recorded with SM lines (pending/hero_rerec/corvus_l07_r40, 2026-11-29): the Haunt does NOT go to
  the Spirit's target (SM's last field: 570 at 1959 matches, then -1 / 729 / 770 / 941 / 1237 vs
  haunted 654 / 770 / 941 / 1196 / 1306); AT 392 1 holds the previously haunted bloon until the next
  cast (770 at 2520, 941 at 2820). At 3481 Explosion 1728 is made the same frame at (73.27, -34.72)
  (it then hits 1281 / Green 1720 / 1289); 1306 is 36.8 from it.
  The cast is AttackModel_Haunt_'s weapon (rate 3 s, LimitByHauntSpell.CanFire: only while no Haunt is
  active; TargetStrongModel, range 50 from Corvus, who stands at (0, 0) here; AttackFilter: not
  Moabs / Golden, not camo). Its Projectile (pierce 1, AgeModel 0.05) hits 1306 the frame it's made.
  Within 50 of Corvus at 3481: Zebras 1637 (36.9, 341.4 along) / 1645 (29.4) and Blacks (1306 44.3,
  801.7 along; others nearer the start); the game takes Black 1306 though Zebra's danger (7) beats
  Black's (6); the clone's strong_target_from takes Zebra 1637 (its clone id 514). So this Strong is
  not "highest danger": 1306 is the furthest-along bloon in range. TargetStrong.GetTarget
  (decomp/TargetStrong/GetTarget@180def490.c) does rank Attack.GetVisibleTargets by BloonModel +0xac
  (danger, field_offsets), strictly greater keeps the first; so in the game Zebras 1637 / 1645 were
  not among the Haunt attack's visible targets at 3481 (map Tutorial: no tunnels; its ATP has been
  near (-0.4, -41) at other times). AT 392 1 at 3480 / 3481 is Green 1720 (valid 0). Next: what
  GetVisibleTargets returns for this attack then (its range from Corvus at (0, 0), the shared
  grid, framesBeforeRetarget 0), or whether the Haunt projectile's bloon isn't the attack's target.
  (2026-11-29) Every cast in pending/hero_rerec/corvus_l07_r40 (Corvus at (0, 0), Spirit 547; data: Haunt
  is Strong, range 50, not MOABs; BloonModel +0xac is danger: Black / White 6, Zebra / Lead 7):
    cast  haunted        from Corvus  from Spirit  SM target  AT 392 1 (held)
    1959  570 Green      52.7         10.0         570        -1
    2139  654 Black      27.0         17.2         -1         0
    2319  770 Black      51.0         51.8         729        923
    2521  941 Black      43.5         90.5         770        770
    2821  1196 Black     38.8         132.0        941        941
    3481  1306 Black     44.3         35.6         1237       1720
  Strong within 50 of Corvus explains 2139 / 2521 / 2821 (the haunted one is among the best); 3481 fits
  Strong within 50 of the SPIRIT (only Blacks 1306 / 1289 / 1281 / 1340 there, 1306 picked; from
  Corvus the Zebras 1637 / 1645 would win); 1959 is the Spirit's own target; 1959 and 2319 are just
  past 50 from Corvus at the frame before. So the cast's target isn't one plain search: check
  LimitByHauntSpell / the Haunt weapon's emission for a target source other than the Attack (the
  Spirit's target when it has one? a search from the Spirit otherwise?), with the bloons' spots at
  the cast's own process time (not the frame before).
  At 2821 and 3481 an Explosion is made the same frame just before the Haunt projectile (1313 / 1728;
  1728 at (73.27, -34.72) by the attack's held target Green 1720, ATP (66.4, -40.2)); Strong within 50
  of that ATP fits 2139 / 3481 but not 2319 / 2521 / 2821. No single origin (Corvus, Spirit, attack
  target) explains all six: likely needs the Haunt weapon's emission / LimitByHauntSpell.CanFire
  (@0x180c7c330) / Haunt.EmitProjectile (@0x180ff6030) read, or a probe recording that logs the
  cast's candidate list.
  Haunt.EmitProjectile (decomp @0x180ff6030) emits the hauntModel's Explosion at the HAUNTED bloon's Position:
  so 1313 / 1728 are the old Haunt ending (its bloon's explosion), and the weapon (free again, LimitByHauntSpell)
  casts the same frame. That fixes the cast timing; the target pick is still the open part.
  (2026-11-29) map_cracked_corvus_l10_r40 is the same open part: the cast at rt 2737 (Projectile 803, AT 126 1 = 502)
  haunts Blue 502 (488.9 along, at (-19.31, -16.69); Corvus at (12, -6)); the clone haunts a Black 51 behind (its
  id 92, 438). Nothing differs until the Spirit's body (307) pops 502 through at 2761 (Haunt +1) and its Explosion
  821 comes at 502's spot (first position difference 2762). Not a leak (tried P-HAUNTLEAK: no leak there).
  SOLVED (2026-11-29, HYPOTHESIS P-HAUNTFIRST): the cast goes to the First bloon in the Haunt attack's range, not
  the Strong one its model lists: cracked / cornfield / corvus_l10 MATCH, chutes 1281 -> 694, coveredgarden 1952 ->
  13, erosion 1509 -> 413; hero_levels 264 -> 268, hero_maps2 54 -> 56, hero_new 2 -> 3, mk_hero 47 -> 48, no
  losses. (Whether it is First or the tower's selected mode is untested: every recording keeps First.)
  RRBTD6_NO_HAUNTFIRST.
- FIXED 0.746 (P-SPIRITLEAD, RRBTD6_NO_SPIRITLEAD): the Spirit's First is the frame-start path leader when
  IsBloonValid passes it, else the segment brackets (distanceUntilLeak order, a segment's bloons in list order).
  +6: map_coveredgarden / chutes / erosion _corvus_l10_r40, corvus_l03_mk, corvus_l14_r60, corvus_l15_r60; no
  losses. (The earlier "bracket First" try had no leader step.) Was:
- OPEN map_coveredgarden_corvus rt 3462 (13 bloon frames from 3482) and likely map_chutes_corvus rt 2502: the Spirit's
  new target (SM last field) is Green 2032 at x 142.4, on a row of Greens heading off the map's right edge (x 150);
  the clone's spirit_target takes the Green ~3 ahead of it (clone id 960; on the map, 2.3 from the Spirit at
  (150, -27.2)), so it drops it a few frames earlier (off the map at 3467 vs 2032 at 3472) and the Spirit's x is
  0.1 off at 3472. SpiritTowerMovement.GetTarget (decomp @0x180d964c0) is BloonManager.GetTarget from the parent's
  position with the parent's TargetType and a BloonFilter of the Spirit (GetTargets + a sort for one special type).
  Tried and reverted: bracket First (segments by distanceUntilLeak; every Corvus recording much worse), segment
  centre on the map with the no_target flags (worse from 1213). Next: what in the BloonFilter / GetTarget leaves
  the front Green out (its segment, its filing, the filter's on-map test with the bloon's radius?).
  Also tried (reverted): the Spirit's filter needing the bloon's segment centre on the map (prev_dist filing):
  corvus_l02 1240 -> 1078, l14 203 -> 194, but coveredgarden 13 -> 2111, erosion 413 -> 2334.
  (2026-11-30, decomp) SpiritTowerMovement.IsBloonValid @0x180d96e00: not destroyed (+0x21); camo needs the tower's
  camo (+0x196) else BloonModel +0x8a false; BloonModel +0x8f isInvulnerable false;
  then Map.IsPointOnMap(the bloon's Position via vtable +0x828 -> ToVector2, border 0), which is worldXMin/Max and
  the Z pair (Map.IsPointOnMap @0x180f5c2b0). The clone's spirit_target ok() is b.hp > 0, camo, on_map(b.pos, 0)
  with WORLD_X 150 and bloon_nontarget. The game drops the front Green (x ~147-150, on the map by 150), so either
  its Position isn't b.pos there (the +0x828 getter: display / after-move spot) or worldXMax isn't 150 here
  (the "150 + 28 under a runtime flag" note at the Rosalia lead). Next:
  print the front Green's b.pos / prev against x 150 at rt 3462.
  (2026-11-29) map_erosion_corvus rt 1950 is the same kind: the Spirit at (116.56, 114.82) (by the top edge) retargets
  and its next step (7.1 deg turn, then accelerating) points at Blue 915 (444.12 along, 7.2 away, -113.6 deg); the
  clone's First takes Blue 1238 (449.27, 2.9 away, -80.3 deg). Tried and reverted: leaving out bloons within 4 / 6 / 8
  of the Spirit, and bloons its body projectile has in collidedWith: every Corvus recording much worse.
- hero_levels status 2026-11-29: 159/181 exact (open: adora_l15, brickell_l07/l11, churchill
  l11-l15/l17, corvus l01/l02/l06-l09/l14/l15, etienne l01/l02/l11/l15/l19).
- (older) NEXT Etienne lead: Etienne's Range:Etienne support (+10%, range_life: TravelStrait lifespan x 1.1)
  reaches his pets in the game at l04 / l05 / l07 (darts living 32 frames, data 28.8: rt 31 / 60)
  but the clone doesn't buff them; at l16 (rt 90) it's the other way round (the clone's darts outlive
  the game's). Which drones a support reaches (their tower position vs the air unit, when the game
  re-checks TowerInRange) is the question; the clone checks the sub-tower's pos against the support's
  radius every frame (supports_for).
  Data so far (most common lifetime of 4.17-a-frame darts per recording, frames): l01-l07 32,
  l08 / l09 both 29 and 32, l10-l20 29. The drone weapon's lifespan is 0.48 s (28.8) at every level
  and Range:Etienne only comes at level 2, yet l01 shows 32: so 32 isn't (only) the range buff -
  first map each dart to the tower that fired it (W lastEmission + the P line's start) before
  changing P-DRONESYNC (`sync_level` / `sig`, which the l03 / l10 / l20 recordings fit).

### ETIENNE (pending/hero_new, 2026-11-28)
- A drone's First / Last (PursuitSettingCustom.GetTargets -> Targetting.GetTargets): GetGlobalBest's
  leader (frame-start distance, list order on ties, camo the filter refuses left out) first when its
  segment is in range and the filter passes, then the brackets. etienne_l03 rt 1410 (swarm drone
  5's Last keeps Yellow 951 behind Blue 941 on the same segment); etienne_l10's bloon frame gone.
- DroneSwarm.Process / StartMovingBack (VERIFIED-DECOMP @0x180e2c420 / @0x180e2d470): at activatedAt +
  durationFrames (1110; the ability's frame, one before the drones' born) the swarm drones get a
  custom movement to Etienne (ignoreTargeting, dontStrafe; canEndCustomMovement off) and each is
  removed once within droneEndRadius 14 of him (checked that frame too). SubTower::back.
- A drone removed this frame still repels the others (its spot stays in heliPositionsInRepulseRange
  till their next check): Game::heli_ghosts. etienne_l03 position frames 721 -> 130.
- OPEN etienne_l03 rt 1510: swarm drone 648's velocity 0.11 off (pet 442's 5e-4) with 732's ghost
  in its list (near [35, 2, 33]); 676 / 704 exact. DBGHELI prints HELI / HELIT / HELIR lines.
- OPEN etienne_l10 rt 1720 (positions), etienne_l20 rt 1308 (positions) / 1481 (bloons).

### CHURCHILL levels (pending/hero_levels, 2026-11-29)
- 11/17 exact. FIXED l05 / l06: Armor Piercing Shells' MutateCreateProjectileOnExhaustPierceOnAbility
  (countIncrease 2 on CreateProjectileOnExhaustPierceModel_MainProjectileCPOEP for 600 frames) is now
  exported (boost `cpoep`, contact `cpoep_name`) and raises max_count on shells fired while it runs
  (rt 809: a shell keeps flying after its third explosion).
- OPEN l11 rt 1525 (l12 rt 1665, l13 rt 1519 look alike): Explosion 5149 (the game's, born 1518)
  on its last frame (X expire in block 1524) re-collides only with bloons it already hit; it doesn't
  meet Zebra 4506's three Green copies (M copy in block 1523, made by a MachineGun pop) though they
  are within 18 + 8. The clone's Explosion (uid 250) pops them. Tried: leaving bloons on their first
  move (newer than the projectile) out of its candidates - l11 unchanged, l12 / l13 worse; reverted.
  Look at how a MachineGun (InstantDamage) pop's copies enter the CollisionGrid.
- OPEN l14 / l15 rt 1118 (one projectile 0.2 off), l17 rt 2398 (a projectile 0.5 off).

### HERO MAPS (pending/hero_maps, 2026-11-29): 29/37
- FIXED map_middleoftheroad_obyn (Wall of Trees' Damage overrides the distribution blocker).
- FIXED map_geared_churchill (HYPOTHESIS P-GEARHERO): Geared's RotateArea doesn't carry a hero;
  Churchill on the big gear (area 1186, inside its polygon at every turn) stays at (-36, -58) all
  run in the game while the darts / druids / sentries placed on it turn. One recording: it could
  also be Churchill's footprint. RRBTD6_NO_GEARHERO turns it off.
- FIXED (P-PUSHSEG, below) map_blons_dand rt 1620: the level-10 Macaque's Stomp (plain Single from the eject point at
  this level; at_tower only through level 9) leaves at (-105.86, -65.08) in the game with the tower's
  W rotation -108.04 (it turns only at throws: -164.02 at 1500, -109.92 at 1560, -108.04 at 1620)
  and direction (-0.951, -0.310) (-161.96 deg) at Target 1535; the clone's tower turns to -158.48
  for that throw. Find what the game's turret takes at an alternate's throw.
  (2026-11-29) Same lead in map_darkdungeons_dand rt 3146 (StompProjectile 3469, made 3145): its D (0.8504,
  -0.5262) is exactly (sin, cos) of the tower's W rotation at the throw (121.74677): the Stomp flies along
  the tower's rotation (as blons: -108.04 -> (-0.951, -0.310)). That rotation is NOT the angle to the
  target (Black 3243 at (-28.89, 2.40) from DanD (-48, 20): atan2(dx, dy) 132.6; blons: Yellow 1535
  -121.4 vs -108.04). In Dark Dungeons the rotation points at about (-19.6, 2.4), 9.3 ahead of the Black
  along its path (its 0.9375 a frame x 10); blons' Yellow is held (still), and the turn is 13.4 deg off
  too. Next: the Macaque's RotateToTarget / turret model for an alternate (a lead along the path by the
  projectile's travel time? the target's PathMovement prediction?), from the decomp.
  SOLVED the angle (2026-11-29): the rotation is atan2(dx, dy) from the tower's spot raised by 5.8 in y (10 /
  tan 60 = DISPLAY_TOWER_HEIGHT's lift, aim_origin_y): blons -107.98 vs -108.04, dark dungeons 121.69 vs 121.75
  (target at its spot one frame before the throw); no lead. The clone's turn-toward-target block already lifts
  the origin, but DanD's Macaque throws don't pass through it (DBGROT never printed for tower 0), and the
  throw-start `tw.aim = atan2(p - pos)` isn't it either (lifting it changed nothing). Next: find where the
  morphed Macaque's alternate Stomp gets its game_rot / emission angle, and lift that origin.
  FIXED map_darkdungeons_dand (2026-11-29, HYPOTHESIS P-PUSHSEG): the angle was right; the TARGET differed.
  The previous Stomp (3469, made 3145) knocks the leading Red from 282.0 to 242.0 in rt 3146's collision pass,
  and the Macaque's throw that frame goes to Zebra 3243 (274.3): the knockback's Bloon.Move files the bloon on
  its new segment at once, so Path.Process's leader and First's brackets see it there. The clone kept the
  frame-start prev_dist / seg_dist, so the Red still led. Now set at the PushBack site (not wind).
  RRBTD6_NO_PUSHSEG. (Setting the position there as well, P-PUSHPOS, isn't it: the Red stays in range.)
  map_blons_dand MATCH with it too (rt 1620: a Stomp knocks Zebra 1687 back 20 on the throw's frame).
- OPEN map_cargo_silas (the Silas freeze / Rime lead above), map_erosion_corvus rt 1142 (Haunt,
  mana +12 missing at 1142), map_fourcircles_etienne / map_resort_etienne (drone positions),
  map_blons_dand rt 1620, map_quad_dand rt 2685, map_luminouscove_adora
  rt 3587 (see ADORA homing).

### HERO MAPS 2 (pending/hero_maps2, 2026-11-29: tools/mod/gen_hero_maps.py, 68 scenarios)
- HYPOTHESIS P-ROUTCELL: a bloon a route jumps to another path (Ancient Portal's portal, more than 10
  moved) is met by a line (GetInLine) at its new spot for a frame; not by the CollisionChecker
  (map_bloonariusprime_dart_205: a Black routed to a path start isn't hit there). Bloon::jumped.
  map_ancientportal_adora first difference 623 -> 2889.
- (2026-11-29) HYPOTHESIS P-LINEMOVED: the line of a tower made by an ability (Adora's Ball of Light)
  meets bloons in the CollisionGrid cell of their moved spot, not last frame's; bloons made this
  frame keep the parent's cell (adora_l20_r80 rt 1070). map_ascent_adora rt 644 (Green 1473 is in
  the line's cell only by its new spot) and map_alpinerun_adora rt 623 (six bloons, not eight) now
  MATCH; hero_maps 30/37, hero_maps2 48/65. Placed towers' lines (desperado / sniper) keep last
  frame's cells. Why is open: the game made the Ball of Light (244, rt 400) before those bloons, so
  process order doesn't explain it. RRBTD6_NO_LINEMOVED.
  (2026-11-29) Bloons made this frame too (P-LINENEW): at their own spot, without the BloonGrid slot
  test (which holds the parent's cell). mk_hero/adora_l20_mk rt 998: Yellow copies 5490 / 5498 / 5506
  of 3876, made in block 997 off the line, aren't met by line 5514; adora_l20_r80 rt 1070 still
  matches (that case had failed only through ggrid.visits). Every Adora recording matches except
  adora_l15 (its retarget lead). RRBTD6_NO_LINENEW.
- map_adorastemple_adora now MATCHES too (P-LINEMOVED).
- OPEN adora_l15_r60 rt 1070 (first bloon diff 887 -> 1120 with P-LINEMOVED): bolt 6007 (AdoraTrackTarget)
  hits MOAB 5816 in block 1069 and takes a new Target: the game's is Zebra 6125 (the parent, at
  173.6 / 174.54), the clone's (DBGADORA) is the newest copy (game 6160) at 154.51 (-179.09), 13.4
  away against 19.8, so it turns 7.67 deg, the game the full 9. The copies were made by a deplete
  (Projectile 6133) in block 1069. TRIED P-SEEKNEW (seek_pick skips bloons made this frame): fixes
  1070 but breaks rt 1078, where the game's bolt 5205 does take copy 6195 (made 1077, at 167.86).
  So it's not when the copy was made but where it is: 154.5 is on Tutorial's first segment
  (one straight line from (-333.6) to (-19.2), no no_target flags), past the screen edge, while
  167.86 (x -165.74) is nearer. Next: what GetClosestTarget / Path.IsSegmentInRange does with a
  bloon held behind the entrance (dist below the 1.25 x radius clamp), or the segment's on-map test.
  (2026-11-29) Tried (reverted): no seek candidates past x +-178 (worldXMin / Max + 28): adora_l15 0 bloon frames (34
  position), but ace 26 -> 24, combo 17 -> 13, mk_combo 15 -> 12, wizard 36 -> 34, ninja / mermonkey / adora /
  rosalia -1: other seekers do take bloons out there. So the rule is narrower than x alone (only this copy's state:
  made this frame by a deplete, behind the spawn clamp?).
  Narrower, also reverted: only bloons made this frame past +-178: adora_l15 still 0 bloon frames, but ace_205,
  ace_205_village_r102, combo7_ninja_paragon and wizard_250 lose position frames (their seekers take such new
  bloons). So it's AdoraTrackTarget's own pick, or the copy's spot against the spawn clamp (154.51 left out, 167.86
  taken; Tutorial spawn 183.6).
  (2026-12-01) It is process order: AdoraTrackTarget.GetNewTarget (@0x180c84980) is BloonManager.GetTarget with
  TargetType Close (static +0x48), range 99999, BloonFilter(IsBloonValid: FilterBloon + IsTargetLineClear), run in
  the bolt's own Process. rt 1070 (frame 1089): bolt 6007 hits MOAB 5816 and retargets; copy 6160 is made later that
  frame by Projectile 6133's deplete of 6125, so the bolt can't see it and takes 6125. rt 1078 (frame 1097): copy
  6195 is made by bolt 5229's hit, and 5229 is listed before 5205 in PL (5237 5229 5197 5205 ...: pooled objects keep
  their list place), so 5205 sees it. TRIED (Mac only): P-SEEKMADEBY, seek_pick skips bloons made this step by the
  hit of a projectile later in the clone's `projectiles` Vec: adora_l15 first diff 1070 -> 1135 (bloon frames 40 ->
  11), but the full regression drops 2342 -> 2298 (ace, adora_l08 / l10_mk / l13, maps adora, obyn, wizard, ninja
  close / last, heli). By uid order instead: rt 1078 breaks. So the clone's Vec order isn't the game's process
  order for these seekers. Next: model the process list's pooled order (PL lines) or find what else differs in
  those recordings' same-frame copies (made by the seeker itself? by towers?).
- OPEN map_erosion_etienne rt 152 (9 bloon frames; plane positions from 152): drone 197 idles at
  (139.18, 109) next to Etienne (143, 109) and IdleMoves at 152. The clone's three tries: (128.37,
  130.28) off the map, (121.89, 92.5) taken, (129.44, 111.74) taken (last passing wins). The game's
  drone heads for the second try (its first step (-5.94, -5.03), towards (121.89, 92.5)). Checked against
  DroneIdle.IdleMove (decomp): IsPointOnMap margin 0, neighbour test DistanceSquared < the drone's
  TowerModel RadiusSquared (EntityModel +0x44, 36 here) against each DroneSupport drone's
  CustomMovement.position while isActive, else its Position; all as the clone. Tried "first passing
  try wins" (the decomp's goto after SetCustomMovement): breaks every Etienne level; the last one
  is right. So the game's third try must fail: off the map only if worldZMax < 111.74, which
  Rosalia's on-map pursuit points (y 115.84) rule out; or its third spot differs (draws, or the
  parent's Position). Next: an RNG probe of the three draws at 152, or the game's Etienne Position.
- OPEN map_fourcircles_etienne rt 950 (first position diff; bloons from 1001): drone 379 (clone tower 7, Last) matches
  to 949; at 950 both velocities are capped at 45 but the game's turns less: back-solved with the clone's own
  acceleration (3.818 a frame), the game's pre-cap pull is at 123.88 deg, the clone's dest (-67.42, -82.67) at
  125.32. That frame the clone's pursuit target goes 16 -> 34 (HELIT) with the dest kept from 949; the
  repulsion (near [11, 9, 5, 10], sum (16.52, -40.11)) also feeds the pull. Next: which of the two differs
  Re-derived from the HM lines (range 30, force 15): the game's velocity is reproduced to 2e-6 (dest pull 121.6)
  with neighbours 323 / 351 at their rt 950 spots (moved already this frame) and 150 / 295 at their 949 spots;
  the clone takes all four at 950. So the repulsion positions aren't the neighbours' live positions for every
  heli: either the drones' process order differs (379 after 323 / 351, before 150 / 295) or the stored
  heliPositionsInRepulseRange entries are refreshed only for some (HeliEnter / Exit timing, P-HELIREPULSE).
  Next: the process order of Etienne's drones (sub-towers by creation? by drone slot?) against more frames.
- (2026-11-29) HYPOTHESIS P-IDLESTART: a drone's DroneIdle counts from the frame after it is made
  (map_endoftheroad_etienne: the two pets' R r 120 300 draws 151 / 201 at rt 1, their first idle moves
  at 153 / 203; the clone's were one frame early, and on Erosion the late IdleMove draws other
  numbers, so its spot differed too). Position frames: endoftheroad 1526 -> 1043 (first 152 -> 688),
  erosion 1191 -> 563 (first 754), resort 1103 -> 736, firingrange 2844 -> 2119. RRBTD6_NO_IDLESTART.
  (The erosion note above about IdleMove's third try was this one-frame shift.)
- OPEN map_endoftheroad_etienne rt 688: all six drones (pets 100 / 132, swarm 221 / 249 / 277 / 305,
  pursuing) differ: the First ones (pet 132, swarm 277) still match; the Strong ones (pet
  100, swarm 221 / 249) and the Last one (305) don't. HM velocities: pet 100 (16.09, -28.90) at 687 ->
  (9.40, -17.05) at 688 -> (13.08, -19.59) at 689 (221 / 249 the same shape): a one-frame near-halving,
  ~x0.584 / x0.590 per axis (not a pure scale), then speeding up again. The clone's (DBGHELI) eases
  to (15.47, -25.22) heading for (103.15, -6.05) as its Strong pick moves 7 -> 14 (687) -> 18 (688);
  the AT lines (attack targets) stay 185. Likely the game's pursuit had no target for that frame
  (noTargetSlowdownDistance / noTargetVelocityScale near lastDestination) or a destination right by
  the drone. Next: read HeliMovement's pursuit (PursuitSettingCustom.GetTarget for Strong) for when
  it returns none, and back-solve the 688 destination.
- (2026-11-29) HYPOTHESIS P-PRELEAKCD (harness only): SimRecorder's forced `# ability` activation starts an
  activateOnPreLeak ability's cooldown (Magic Barrier forced at 399, its pre-leak casts at 1129 / 1902 / 2681 /
  3432; the clone's cooldown from placement made it fire at 1016 on a Black the game lets leak; the 399
  barriers end at 633, so it isn't IsActive). Not for Bomb Blitz (activateOnLivesLost too, once a round:
  bomb 35 -> 32 with it). map_darkdungeons_dand 1847 -> 152 bloon frames, first diff 1027 -> 3448 (a
  projectile 2 off at 3146). RRBTD6_NO_PRELEAKCD.
- (2026-11-29) HYPOTHESIS P-SPAWNPATHS, replaces P-PATHSBLOONS: TargetTrack.pathsWithBloonsThisRound is
  Spawner.GetAllPathsForRound (GeneratePoints @0x180e07b10 -> Spawner @0x180f73320 -> the junction's
  PossibleRoutsForRound: the base Splitter's is its Paths, same code as get_Paths @0x18055dee0;
  AlternateRoundSplitter / the multi-path one that round's, INFERRED as their SpawnRout), not the paths of
  the bloons out now (SpawnRoute::paths_for_round). map_spillway_silas (Ice Wall every 600 frames from rt 1)
  MATCHES; Ravine's Totem still never throws after rt 1 (it sees only split paths). hero_maps2 52/65.
  RRBTD6_NO_SPAWNPATHS.
  The gate still only applies while bloons are out: applying it at rt 1 too (no bloons yet) stops
  Muddy Puddles' extra rt-1 Totem (the clone throws one the game doesn't) but breaks Ravine, where the game
  does throw at rt 1. Both are AlternateRoundSplitter maps: likely the list is made for another round at
  rt 1 (GeneratePoints before the round is set). map_muddypuddles_obyn's bloons (from 1105) are the Totem
  zone lead, unchanged.
  DONE (2026-12-01, HYPOTHESIS P-TRACKPATHS, replaces the bloons-out gate): TargetTrack.GetTargets
  (<GetTargets>d__8.MoveNext @0x180e0b7d0) walks the points from the cursor once, passing over (cursor + 1)
  each point whose segment's path isn't in pathsWithBloonsThisRound; no bloons need be out. The list is
  Spawner.GetAllPathsForRound: the spawn paths plus GetAllExitPathsForRound's exits on down (Ravine: round
  39's Path1 splits are in the Totem's range, round 40's Path2 splits aren't). It takes the new round only at
  the next FactoryFactory.Flush (every 60 frames), not at the round start: Muddy Puddles round 40 from rt 660,
  first Totem at sim frame 720 in both recordings (hero_maps2 rt 704, hero_maps_bm rt 701, 3 frames apart),
  right after the FF 0 line (`Game::track_round`; INFERRED, the mechanism isn't found). Both
  map_muddypuddles_obyn MATCH, Ravine still MATCH; full Mac regression 2411 -> 2413, nothing lost.
  RRBTD6_NO_TRACKPATHS.
- (2026-11-29) HYPOTHESIS P-AREATRACK: on a map whose logic cycles areas after every round (Midnight Mansion's
  doors: AfterRound nth 1 + CycleAreas), the round end also remakes the TargetTrackOrDefault ability lists,
  twice each as when made, before the onlyTargetPathsWithBloons ones (map_midnightmansion_obyn rt 1101: three
  40-point shuffles, Brambles, Brambles, Totem; on the Tutorial only the Totem's). Applied everywhere it broke
  obyn l04-l10 / middleoftheroad / mushroomgrotto. map_midnightmansion_obyn MATCHES; hero_maps2 51/65.
  RRBTD6_NO_AREATRACK. (Muddy Puddles also improved under the unconditional version: 2479 -> 1960.)
- OPEN map_firingrange_etienne rt 930 (bloons from 2577): swarm drone 668 (HELI t 7, group offset (-14.27, 4.64))
  matches through 929, where its pursuit destination jumps (-86.25 -> -94.95, the pursuit point p from
  (-71.98, 34) to (-80.68, 34): a new target). At 930 the clone's destination is (-94.85, -29.36) (p +0.10,
  its target moving) and its velocity (23.236, -35.809) vs the game's HM (23.288, -35.781): the game's
  destination moved differently that frame (its new target's spot before / after the move, or seg_dist).
- Batch (65 recorded, 3 failed to record): 39 exact: Benjamin 2/4, Churchill 2/3, DanD 3/4, Ezili
  4/4, Geraldo 4/4, Gwen 4/4, Jones 4/4, Obyn 1/3, Pat 3/3, Psi 2/4, Quincy 3/3, Rosalia 2/4, Sauda
  4/4, Silas 3/4. Corvus 0/4 (the Haunt lead), Etienne 0/4 (drone drift), Adora 0/4 (lines / bolts).
- FIXED map_bloodypuddles_benjamin (HYPOTHESIS P-RANDTLEAK): RandomTarget's candidates go by each
  segment's distance to its own path's exit, nearest first (Bloody Puddles' shorter path 5's
  segments before path 0's: the Trojan's 3rd of 14 is Black 560). map_balance_benjamin now to
  rt 3142. RRBTD6_RANDT_SEG brings back the segment-index order; DBGRANDT prints the list.
  FIXED map_balance_benjamin (HYPOTHESIS P-ROUTESEG): a bloon a splitter routes onto its next path
  is filed on that path's segment for the frame (prev_dist / seg_dist = its new distance): a Black
  routed onto PathLHEnd at 0.6 was the game's 35th Trojan candidate, the clone's segment index came
  from the old path (95 of 17). RRBTD6_NO_ROUTESEG. hero_maps2 43/65.
- (2026-11-29) HYPOTHESIS P-INSTANTCOPY: an instant shot's pop marks a copy's own layers unplaced too
  (parent_unplaced, as P-DOTCHILD): map_candyfalls_churchill 81 -> 3 bloon frames (one Black at 488
  left). Tried with P-INSTANTPASS (every InstantDamage hit as instant): mortar / sniper / wizard /
  mk_ab / mk_t5 / mk_up worse; dropped. RRBTD6_NO_INSTANTCOPY.
- (2026-11-29) P-INSTANTCOPY also on the virtual copies: a virtual copy's own first virtual child
  keeps its parent's unplaced (vunplaced = in_instant && (!first || parent_unplaced)). The deplete
  cascade's second level dropped it, so one copy (game 1300, clone 222: processed false, cell = pos)
  was in the grid a frame early and the lingering Explosion met it in block 487. map_candyfalls_churchill
  and map_cargo_churchill now MATCH. RRBTD6_NO_INSTANTCOPY turns both off.
- FIXED (P-TRACKPATHS above) map_muddypuddles_obyn rt 1105: Pinks slow to x0.6 from ~423.4 along Path3 (track speeds all
  1.0 there): Nature's Ward Totem's zone (radius 32, x0.6 non-MOAB). The game's totem is projectile
  135, thrown at rt 399, at (39.58, 97.21) (gone 1098); its other throws 703 / 1783 / 2863. The
  clone's totems go at rt 4 and 1084, both to (-32.81, 105.43). On Tutorial / Mushroom Grotto /
  Midnight Mansion the game throws one before rt 1, then 399 / 1080 (as the clone): on Muddy
  Puddles (Obyn at (2, 108), the paths come in from y ~281) the game's TotemAttack (range 43,
  track_only_bloons) has nothing at the start; find what the clone's attack 1 takes at rt 4.
  Tried P-PATHSONMAP (only on-map bloons count for P-PATHSBLOONS): no change, the clone's rt-4 throw
  isn't decided there (the fresh-placement refresh / an empty bloon list lets it through). Reverted.
- DONE (2026-12-01, P-ROSAHEADWRAP, shipped in 0.751): past the path's end (Path.IsInBoundsOfPath false)
  GetPursuitDestination's heading point that leaves the map goes to WrapLineAroundMapEdge with the bloon's position as
  both ends, so it never wraps and she keeps lastDestination (RM velocities at rt 596-612 all point at (62.17, 115.84)).
  map_sanctuary_rosalia (hero_maps2 and hero_maps_bm) MATCH; full Mac regression 2337 -> 2338, nothing lost. Old notes:
- OPEN map_sanctuary_rosalia (and map_ravine_rosalia rt 743 likely): RosaliaMovement (RM lines, not
  compared by the harness) drifts from rt 598, where she flies past the map's top edge (y 123.55,
  then 124.3 / 125.0; the clone 0.03 / 0.07 behind and growing); by 794 she sees a Black the game's
  doesn't (game throws at 662 and 816, the clone at 794). Look at her pursuit destination / clamp
  off the map edge (DBGROSA prints the clone's spot one frame ahead of the RM line).
  DBGROSA's ROSAD line (target, dest, velocity): the clone's velocity matches the RM line's to rt
  596 and is 0.02 off from 597, the frame its destination reaches the map edge (dest y 115.84 ->
  116.0 from WrapLineAroundMapEdge; its x 61.9 then 60.61 / 60.09). Tried: no clamp (no change: the
  116 is the wrap's) and no wrap (the off-map path point: worse, from much earlier). So the game's
  wrapped point differs near the corner: compare wrap_line_around_map_edge with the decomp
  (Map.WrapLineAroundMapEdge) for a line leaving through the top edge.
  (2026-11-29) Compared: the clone's wrap is the decomp's (WrapLineAroundMapEdge @0x180f61540: edges
  bottom (worldZMin -116), right, top (worldZMax), left; directions (1, 0) / (-1, 0) and (0, -1) /
  (0, 1); WrapLineAroundMapEdgeIntersect @0x180f613f0: hit + way x (Distance(from, to) -
  Distance(from, hit)), way by signed AngleBetween), and GetPursuitDestination / UpdateMovement
  match (GetPointWithinMap margin 0, then TruncateVector2(2)). worldXMin/Max are 150 + 28 under a
  runtime flag (Constants @0x18149c290 / c250); worldZMax's value is set at runtime (unread).
  Back-solved from the RM velocities (direction of the change, uncapped): the game's destination
  is on y = 116 at x 62.00 (597), 62.03 (598), 62.06 (599). The clone's pre-wrap points are
  (62.42, 116.31) / (62.25, 116.99) / (62.49, 117.45) from bloon (39.30, 73.67) / (39.55, 74.13),
  crossing y 116 at x 62.25 / 61.73 with leftovers 0.35 / 1.12, wrapped left to 61.91 / 60.61 /
  60.09. The game's x is neither the crossing nor crossing +/- leftover, so its pre-wrap point or
  origin differs (Bloon Position via vtable +0x828 vs the path point; Path.DistanceToPoint near
  the edge). Tried and reverted: edges at 178 / 144 (WRAPX / WRAPZ), the nearer direction
  (WRAPNEAR): all worse or no better.
- FIXED silas_l12 / l13 / l15 (2026-11-29, HYPOTHESIS P-MOABFREEZEDUP): Silas's Freeze (moabs true) put again on a
  MOAB-class bloon that has it is a second timed mutator behind the first, which keeps its time (rt 611 "before 51
  after 51"; the BFB slowed to 671). Frostbite (DetonateEffect) at 658 takes the first, 5 left, 1 damage; the clone
  had refreshed it to 60 (14 left, 3 damage, and the slow gone). Levels 12-15 only because the Rime explosion's 5
  damage shows it. hero_levels 268 -> 271, no losses. RRBTD6_NO_MOABFREEZEDUP.
- (2026-11-29) HYPOTHESIS P-PERCROUTE: Bloon.PercThroughMap's MaxDistUntilSpawn / MaxDistUntilLeak count the routed
  paths before (the longest way in) and after (maximumDistanceUntilLeak) (map_ravine_rosalia rt 670: Rosalia keeps
  Black 1217, routed onto path 5 at 0.1, over a bloon 53 along the 71-long entry path 3; her velocity change fits only
  1217's pursuit point (72.44, -65.99)). Ravine first diff 738 -> 798 (2638 -> 2540 bloon frames), nothing else
  changes. Tried first: her First by distanceUntilLeak brackets (P-ROSABRACKET): ravine fine, rosalia 3 -> 1,
  hero_levels 264 -> 256.
- FIXED map_ravine_rosalia (2026-11-29, HYPOTHESIS P-ROSAUNTIL): her pursuit First goes by the distance until leak
  (leak_dist through exit routers - dist), not PercThroughMap: rt 744 (Red 1413 just destroyed) she takes Black 1266
  on path 5 (299.8 to go, perc 0.167; its pursuit point (40.24, -57.97) fits the velocity change at -82.4 deg) over
  1236 on path 4 (327.8, perc 0.192). One path alone orders them the same; rosalia 3/3, hero_maps2 54/65.
  RRBTD6_NO_ROSAUNTIL. (Other First users on routed maps may want the same; untested.)
- (2026-11-29) HYPOTHESIS P-ELITEPATH: Elite's equal keys go path by path in PathManager order, then
  segment (map_patspond_psi rt 2861: past 50% every key is 1000000.125 in f32; the global leader, a
  White past BottomPath's leak, isn't a candidate, so Attack2 takes TopPath's Yellow 2920 (seg 81) over
  BottomPath's Black 2584 (seg 85)). map_patspond_psi MATCHES; hero_maps2 49/65. RRBTD6_NO_ELITEPATH.
- RESOLVED 2026-11-30, game-side, not a clone rule: re-recorded with the same seed (pending/hero_maps_bm/,
  recorder with F lives + BM mutator lines), the game's own run parts from the old one at rt 2802 (the White
  copy walks on, as in the clone) and the clone MATCHes it. The old run's held copy was that launch's pool
  state; don't model it. Old notes kept below. map_peninsula_psi rt 2802 (map_patspond_psi was a different case, see P-ELITEPATH): Psi's
  DestructiveResonance 2894 pops Zebra 2187 at 2800; its copy White 2903 (8.6 behind, 475.8025)
  never moves again in the game until destroyed at 2855, and 2894's Target becomes 2903 (PT 2894
  2903 0 from 2801): the copy takes over the psychic hold. The clone's copy walks on.
  (2026-11-29) Mechanism, from the recording: held White 2801 runs out at 2799 (its OnDestroy emits
  2894 with 2801 as Target, Psi damage destroys it whole, so its object goes straight back to the
  pool, as P-POOLBACK). At 2800 2894's first hit is "HP 2894 0 0 White": on that dead pooled
  object (id 0). DestructiveResonance has no psi spec, so the hold 2903 carries isn't 2894's: Psi's
  splash 2861 (BaseProjectileSplash, psi [1, 0.15, 0, 900]) hits 2801 at 2797, 2798 and 2799, each
  a PsiEffect.Collide (RemoveAllMutators, then a new PsiBloonMutator; Mutate @0x1811f6910 mutates
  the model). A White's hold is total 6 x 0.15 x 60 = 54 frames: on at 2800, out at 2854, and its
  OnDestroy resonance 2959 pops 2903 at 2855 (HP 2959 2903), as recorded. So the 2799 / 2800
  mutator landed on 2801's object after 2801 was destroyed (its old hold's OnDestroy damage, or
  RemoveAllMutators firing it), and the next bloon made on that object, copy 2903, took it with
  the model. Open: the exact order (why the 2797 / 2798 hits don't kill it). To model: a bloon
  destroyed whole by its Psi damage gives its object back at once (P-POOLBACK past fresh /
  childless); a Psi hold put on in the same pass after that stays with the object; fact_create's
  next bloon on it takes b.psi / psi_destroy. RemoveAllMutators: PsiEffect.Collide @0x180cd3850.

### PAT / SAUDA / SILAS levels (pending/hero_levels, 2026-11-29)
- Pat 17/17, Sauda 17/17 exact on the first compare. Silas 18/18 since 0.705 (P-MOABFREEZEDUP, below). Was OPEN l12 / l13 / l15 rt 658: BFB
  513's step (base 0.1875) is 0.0938 to rt 602 (Ice:Regular:Freeze from 573 + Silas:Rime stacks), -0.24
  at 603-607 and 612 (pushed back), then 0.06 from 608 on through 668 in the game, though Silas's
  own Silas:Regular:Freeze (added 602, 60 frames; again at 611, not refreshed) is over by 662. The
  clone's BFB returns to 0.0937 when its Silas freeze goes (rt 658, right after the Ice freeze's
  refresh at 657). Find what holds the game's BFB at 0.32x after 608 (Rime's slow per stack on a
  MOAB? the Ice freeze's own slow for MOAB-class?).
  Simpler case, hero_maps/map_cargo_silas_l10_r40 rt 480-481: MOAB 374 has Silas:Regular:Freeze
  (added 448, again 452; 100 frames left in the clone at 480) when Rime re-applies
  Ice:Regular:Freeze at 480. The game keeps Silas's freeze (step 0.0792 on) and its Silas shot 428
  takes the MOAB 136 -> 110 that frame (26; the clone's: 1, spec damage 0 + Rime's 1); the clone's
  Silas freeze is gone at 481 (not removed by silas_rime_hit, which only drops the Ice freeze id).
  Find which clone path drops it (a layer depletion on the MOAB's hit?) and where the game's 26
  comes from (a frozen-bloon bonus).
  Later: the 26 is Frostbite's DetonateEffect (dps x 100 frames left / 60; it then removes the freeze),
  so the freeze going is right. The difference is the MOAB's speed after: the game's step stays
  0.0792 (as since well before 448: not the Silas freeze), the clone's jumps to ~0.49 at 481 (more
  than a plain MOAB's 0.4167). Look at frozen_speed / speed_mult for a MOAB with Rime stacks and
  the Ice freeze's x1 slow once the Silas freeze is detonated. (Base step on Cargo: 0.4948; Silas's
  ability freeze from 400, 180 frames, holds it at 0.0792 = freeze speed 5 x 0.95.) Tried P-DETONATEMOAB
  (a MOAB keeps the detonated freeze): silas l11-l19 broke, reverted.
  FIXED (2026-12-01, HYPOTHESIS P-RIMEKIDKEEP, RRBTD6_NO_RIMEKIDKEEP; full Mac regression 2433 -> 2435, nothing lost):
  both map_cargo_silas recordings exact. SilasApplyRime's freeze cascades to the hit's copies, but a copy that already has
  the freeze (taken from its frozen parent as it was made) keeps its time; only the hit bloon is refreshed (rt 3194:
  Zebra 2528 "Freeze before 66 after 150", copy 2795 moves on at 3261).

### JONES / OBYN levels (pending/hero_levels, 2026-11-29)
- Jones 17/17 on the first compare. Obyn 17/17: FIXED l11-l15, WallOfTrees.FilterCollision
  (VERIFIED-DECOMP @0x180cf7890): a MOAB-class bloon whose total leak damage takes the wall's
  rbeCollected past rbeCapacity (2500) is refused; Collide adds GetModifiedTotalLeakDamage
  (Proj::wall_cap, Projectile::wall_rbe; rt 401, a BFB walks through the wall).

### GERALDO / GWEN levels (pending/hero_levels, 2026-11-29)
- Geraldo 17/17 exact on the first compare. Gwen 14/14: FIXED l15, DamageOverTimeForTagModel (her
  Cocktail of Fire's GwendolinCocktailMoabDot, 5 a second on MOAB-class) is now exported as a dot
  with its tag (it was a plain mark: the BFB at rt 1207 had 64 health left in the clone, 4 in the game).

### EZILI levels (pending/hero_levels, 2026-11-29)
- l01-l09, l11-l18 exact. FIXED (HYPOTHESIS P-PIERCEALL): PierceSupport's mutator reaches every
  ProjectileModel of the tower, sub-projectiles too, as SubCommanderSupport's does: Sacrificial
  Totem's +1 on Ezili's Splat (recording ezili_l11_r60 rt 901: the Splat at 6, data 5).
  RRBTD6_NO_PIERCEALL turns it off; the full regression is unchanged.
- 2026-12-16 (types sets): HYPOTHESIS P-IGNMUTATOR: IgnoreDmgImmunity.PreCollision (VERIFIED-DECOMP
  @0x180ff8120) on a bloon whose mutators carry an IgnoreDmgImmunityModel (Heartstopper's
  HeartstopperBreakPurple, removeBloonProperties 72 = Purple | Frozen) adds a RemoveBloonProperty
  mutator at the first collision, so Purples marked by the Heartstopper take Splat / Projectile damage
  (types_t62/ezili_l10_t62: Purple 934 marked rt 400, RemoveBloonProperty from 402, 918 splatted at 414).
  Data: mark effects' `ign` (build_game_data, game_data 45, tools/rec/patch_ign_mutator.py).
  RRBTD6_NO_IGNMUTATOR. ezili_l10_t44 matches.
- HYPOTHESIS P-HEXJUMP: Hex.PostDegrade (VERIFIED-DECOMP 58.2 @0x181352fb0) with its tower alive passes
  ticksLeft - (now - firstTick) to HexManager.JumpHexToNextTarget (@0x18105b860); HexManager.Process
  (@0x18105b880), after the tower's attacks: seconds = ticks / 60 (0 under 60), under 2 waits, else the
  first target of the ability attack named "hex"/"Hex" (MOAB Hex: MOAB-class, not Bad / Boss / hexed,
  range 9999999) gets EziliHex for seconds x 60 frames, 999999 layers (ezili_l10_t62 rt 719: hexed MOAB
  570 popped, "M add 909 EziliHex time 1140"). The clone takes the target with typed_target_from in the
  tower's TargetMode. RRBTD6_NO_HEXJUMP. ezili_l10_t62 / l20_t62: no bloon or state differences left,
  only position (rt 1006 / 2200) and list order frames.
- OPEN: ezili_l10_t22 / t46 rt 3586 Heartstopper pierce 10000000 vs 9999999; ezili_l10_t60 / t93 /
  l20_t60 list order only (t60 rt 1675: ZebraRegrow 5275 is listed 25th in the game, last in the clone,
  same frame it appears there: a list re-insert); ezili_l20_t93 now list order from rt 776 (DdtCamo
  1091, listed last, goes to the front when BfbFortified 487 at index 0 is removed: a swap-remove?) and
  a BfbFortified health frame at rt 812 (534 vs 623, likely the same order).
- FIXED (2026-12-16) VERIFIED-DECOMP P-CLEANSEMORE (RRBTD6_NO_CLEANSEMORE): Ezili levels 16-20's
  BaseProjectile and Splat carry a second RemoveBloonModifiersModel (RemoveDdtCamo /
  SplatRemoveDdtCamo: cleanseCamo, cleanseOnlyIfDamaged, explicit ["Ddt"]) after the first (exclude
  Moabs); each is its own Collide in behaviour order. build_game_data exports the later ones as
  `cleanse_more` (game_data 46, tools/rec/patch_cleanse_more.py); the clone's cleanse block loops over
  them and P-DECAMOFIRST counts them (ezili_l20_t93 rt 796: DdtCamo 1054 loses camo; no bloon frames left).

### DANDMONKE levels (pending/hero_levels, 2026-11-29)
- FIXED l04: DestroyWhenCollidingWithModel (collisionCount 4) counts the bloons in the
  trap's hit list (ClearHitBloons empties it every 0.1 s), not hits; the raw pierce 9999999 stays
  (rt 145: Black 499 re-hit every 6 frames from 64; the trap goes when a 4th bloon joins three in
  one window). Proj::destroy_count, P-DESTROYCOUNT.
- FIXED l02: HYPOTHESIS P-ALTRESET, a single AlternateProjectile counts from 0 under a new model
  (rt 2748: level 3 reached mid-round, the first Distraction is the 4th throw after it; the clone
  counted from placement and threw it at 2688). WeaponState::alt_from. RRBTD6_NO_ALTRESET.
- FIXED l08 rt 2997: the Macaque's Stomp alternate emits with SingleEmissionAtTowerModel, at the
  tower itself at z 0, not the weapon's eject point; now exported as Emission::at_tower. All 17
  recorded levels exact.

### ADORA homing and leaks (2026-11-28)
- The process list runs in creation order, so a bloon made after an AdoraTrackTarget projectile
  moves (and leaks) after its Process: the projectile still turns for it, at the bloon's spot
  before the move, and its Target stays that bloon that frame (no new search). Game::leaked_now.
  map_luminouscove_adora_l10_r40 49 -> 13 position frames.
- (2026-11-29) HYPOTHESIS P-SEEKLEAKED: a new-target search (seek_pick, GetClosestTarget) also sees a
  bloon newer than the projectile that leaked this step (Game::leaked_snap, the bloon as it left;
  it is still on its segment when the older projectile processes), turning for it at its spot
  before the move. map_ancientportal_adora rt 2873 (bolt 5452 takes Yellow 5478 as it leaks off
  PathRight at 202.5) and map_luminouscove_adora rt 3587 (Pink 6713) now MATCH. RRBTD6_NO_SEEKLEAKED.

### ETIENNE DRONE TARGETING (2026-12-01): 38/38 Etienne recordings exact (was 22/38)
- PursuitSettingCustom.GetTargets (VERIFIED-DECOMP @0x180dd0b40): Close -> BloonManager.GetTargets from the parent;
  Strong -> BloonManager.GetTargets with TargetType.first (static +0x18) then Enumerable.OrderByDescending by
  TargetSupplier.OrderByStrong (danger; usage slots 0x184fb1650 = method def 14215, 0x184fc1a30 =
  OrderByDescending<Target, float>, resolved with tools/il2cpp/type_usage.py), a stable sort; everything else
  GetTargets of its own type. GetTargets' brackets: PathManager.GetPathSegmentsInRange (paths in order, segments
  ascending) List.Sort by CompareBracketFirst / Last (distanceUntilLeak), each segment's bloons in list order.
- HYPOTHESIS P-DRONEFIRSTBRACKET (RRBTD6_NO_DRONEFIRSTBRACKET): a First drone uses that (leader, then brackets read
  at the frame's start, prev_dist) instead of plain furthest-along: map_cracked_etienne rt 2215, pet 215 takes Blue
  7842 (listed first on segment 109) over Blue 7850 1.15 ahead. map_cracked / map_resort MATCH.
- HYPOTHESIS P-DRONESTRONGFIRST (RRBTD6_NO_DRONESTRONGFIRST): Strong = the most dangerous bloon first in that First
  order (Game::drone_first_order); etienne_l11 rt 2264 (Pink 9992 over Pink 10002 0.94 ahead on segment 25), l15 MATCH.
- HYPOTHESIS P-LASTSEGNOW (RRBTD6_NO_LASTSEGNOW): Last reads the segments at the frame's start too (not seg_dist):
  map_fourcircles_etienne rt 950, pet 379 keeps Blue 15 (listed first) as Blue 33 reaches its segment 88. l19,
  fourcircles, endoftheroad, firingrange MATCH (the HANDOFF's "process order" / idle-RNG leads were this).
- HYPOTHESIS P-DRONESUPPLIERORDER (RRBTD6_NO_DRONESUPPLIERORDER): a First / Last / Strong drone's attack takes the first
  bloon of that supplier list its own checks pass (Game::drone_supplier_order); P-DRONEBRACKETSORT
  (RRBTD6_NO_DRONEBRACKETSORT): the brackets in dotnet_sort (IntroSort) order (Game::drone_bracket_rank). erosion 9
  bloon frames -> 0.
- FIXED map_encrypted_etienne (both sets): BloonManager.GetTargets calls PathManager.GetPathSegmentsInRange with its
  sixth argument true (VERIFIED-DISASM @0x180fcaee7, byte [rsp+28h] = 1), and Path.IsSegmentInRange (VERIFIED-DECOMP
  @0x180f6fa50) then skips a segment whose bloon list is empty: the IntroSort runs over the segments holding bloons
  only (Game::drone_bracket_rank). With that, rt 2442's tie between equal-length paths comes out path 1 first.
  36/38 Etienne recordings exact.
- Confirmed from the decomp (labels changed): P-DRONESTRONGFIRST (GetTargets as First + OrderByDescending(danger)),
  P-DRONESUPPLIERORDER (Attack.FindTarget @0x180dcb970 asks activeTargetSupplier; TargetSupplier.GetTarget
  @0x180df0d30 is the first of GetTargets), P-DRONEBRACKETSORT. Still HYPOTHESIS: only the segment timing in
  P-DRONEFIRSTBRACKET / P-LASTSEGNOW (bloons filed by their frame-start distance, as every Attack's targeting).
- FIXED map_erosion_etienne (both sets) rt 761: UCAV missile 1992's Black 2120 leaks at 760; the missile is older, so
  its TrackTarget runs before 2120's Bloon.Process moves (and leaks) it and still turns for it at its spot before the
  move (D (0.0997, 0.995)); the clone had already removed it. TrackTarget now uses `leaked_now` as AdoraTrackTarget
  does (between looks; RRBTD6_NO_SEEKLEAKEDPOS). All 38 Etienne recordings exact.
  (TRIED, reverted: any bloon removed this step as a Target: broke 20+ recordings; it is the leak, not pops.)

### OPEN corvus_l01_r20 / l02 (2026-11-29): the Spirit across Corvus's level-up
- Corvus reaches level 2 at the round start of 1203 (DBGXP). The game removes Spirit projectile 472
  (XO 1203, at (-17.9, 55.8)) and makes 664 (PO 1203), which carries on the chase from there:
  (-17.981, 56.522) at 1204, (-17.9, 56.8), (-17.7, 57.1). The clone's sync_pets remakes the Spirit
  with a fresh SpiritState (Initialise: state 3, dir (0, 1)) and it idles off to (-124.7, -32.8).
  TRIED: keeping the old air.sp and spot on the remade pet (as drones keep air): corvus_l01 position
  frames 2397 -> 2320, bloons unchanged (first 1263 -> 1282), nothing else changes; the clone's kept
  Spirit still steps once more in the doubled round-start frame ((-18.0, 56.1) at 1203). Next: what
  the game's SpiritTowerMovement keeps on UpdatedModel (state, target, direction, speed) and when
  the new projectile moves first; then keep that state (reverted for now).
- (2026-11-29) HYPOTHESIS P-SPIRITKEEP, done in sync_pets: the remade Spirit keeps air.sp and its spot,
  and the old body (speed 0, lifespan 9999999, emitted by the Spirit) goes so the new tier's attack
  makes one with the new model (level 2: radius 8, pierce 6; the game's 664 hits Yellow 678 at 1281).
  The path then matches the game's to the 0.1 (1204 (-17.981, 56.522), 1205 (-17.907, 56.843)).
  corvus_l01 2310 -> 2167 bloon frames (first 1263 -> 1324); the body still differs at 1203 (the
  game lists the old one that frame). RRBTD6_NO_SPIRITKEEP / RRBTD6_NO_SPIRITBODY2.
  (2026-11-29) The first bloon diff (1324) is the new body's RefreshPierce (60 frames): the game's 664 refreshes at
  1324 / 1384 / 1444 (H lines: 678 hit again with pierce 5 at 1324), the clone's at its rt 1324, one frame earlier
  than its other hits' offset (game 1281 / 1284 / 1317 = clone 1282 / 1285 / 1318). So the new body's lastRefresh
  (creation sim time) is one frame early in the clone: the level-up is at a round start (round time held, sim
  time on), so look at which of the two frames the new body is made in. Tried (reverted): old body kept one more
  frame and the body weapon ready a round-clock frame later: no change to the hits.
- (2026-12-01) HYPOTHESIS P-SPIRITBODYLATE: the old body stays listed for two more steps after the level-up and
  goes as the second one starts (corvus_l02 rt 2812: body 484 listed at that frame's end, "X destroy" in 2813). corvus_l01 /
  l02 now have 0 bloon frames (1 position frame each); corvus_l01 still has a state diff (cash 186 vs 184 at rt 1203).
  Full Mac regression 2336 -> 2337 matching, nothing lost. RRBTD6_NO_SPIRITBODYLATE.
- (2026-12-01) DONE the cash diff: HYPOTHESIS P-PETCASHKEEP, sync_pets' remade pet keeps the old one's staged_cash
  (the game's pet is the same Tower; the old body's last two Reds at rt 1203 staged +2 on it). corvus_l01 state
  frames 2398 -> 0; left: one position frame at 1203 (the kept Spirit steps once more in the doubled round-start
  frame). RRBTD6_NO_PETCASHKEEP.
- (2026-12-01) DONE: HYPOTHESIS P-SPIRITBODYEND, the old body's removal at the end of the step after the level-up's
  (after that frame's collisions), not the start of the one after: the doubled round-start frame's second half lists no
  body in the game (l01 rt 1203, l02 rt 2792). corvus_l01_r20 and corvus_l02_r20 MATCH; full Mac regression 2340 -> 2342.
  RRBTD6_NO_SPIRITBODYEND.

### OPEN corvus_l02_r20 (2026-11-29): first diff rt 2224 (Spirit 484), bloons 2232
- (2026-11-30, after P-SPIRITLEAD: bloons 1240 -> 686, first position diff now rt 2792) Round 2792 ends that frame
  ("X 2792 460") and the round change doubles the frame: the clone's Spirit steps twice at rt 2792 (DBGSPIRIT
  now 2793 / 2794: (-21.863, 98.423) then (-22.108, 98.643)). The game's body 484 is P (-22.1, 98.6) at rt 2792,
  the second-step spot (SyncProjectileMovementToTower, TruncateVector3), then "X destroy 484 2792" (gone at the
  round end, pierce 4). The clone has no projectile there in that frame. Check which of the doubled frame's two
  dumps the harness compares, where the clone's body is in each, and whether the round end destroys the body
  (the game does, the clone?). Same doubled-frame family as corvus_l01 (the level-up at 1203).
  (later) The game's P line for 484 under F2812 is its end-of-2812 state and "X destroy 484" comes during 2813, so the
  game destroys it a frame after the round end. TRIED P-ROUNDCLEARNEXT (the round end's projectile clear at the start
  of the next step): corvus_l02's 2792 diff goes (next: rt 2912, the new body 1263 (PO frame 2813) refreshes its
  pierce a frame early: game 5 at 2912, clone 6), but 785 other recordings break: the general clear's timing is
  right. TRIED P-SYNCCLEARNEXT (only sync_tower projectiles deferred): no change, so the body leaves the clone some
  other way that frame (the Spirit remade at the round change taking its synced body, "gone with the tower"?).
  Next: print when the clone's body goes at 2792 and why; then the new body's refresh_t / sim_now in the doubled
  frame.
- The Spirit's path matches to 2223 (clone DBGSPIRIT now = block + 2). Its body's hits match too (pierce
  spent on Red 907 2210-2220, refreshed at 2221). At the search of block 2223 the clone takes
  Bloon(125) = Green 950 again (at the top, y ~115.5 before its move, 116.4 after) and steps (-0.31,
  -0.10); the game's steps (-0.2, -0.2), (-0.1, -0.3): it turns down-left for another target.
  IsBloonValid (decomp @0x180d96e00): not destroyed, camo, +0x8f (invulnerable), IsPointOnMap(Position,
  0), as the clone. So the difference is GetTarget (Corvus's First from his spot, BloonManager
  GetTarget): check which bloon the game's First gives then (950 vs 841 / 959 near y 100-110).
  SM lines (this recording has them): the game's target stays valid 2216-2221 (field 10) and ends as Red
  907 pops at 2221, so its search at 2215 took Red 907 (1071.7 along), not Green 950 (1074.1, which the
  Spirit reaches by 2218); both are on segment 153, 907 listed first. TRIED: GetTarget's bracket order
  (segment, then list order, as MoabShoveZone): breaks corvus l03 / l04 / l05 / tinkerton / winterpark
  (all exact before), so no. Something else rules 950 out at 2215 (it is newer than the Spirit; the
  ok filter: camo, on the map, nonTargetable).

### OPEN corvus_l03_mk (mk_hero, 2026-11-29): first diff rt 3419 (Spirit 548), bloons 3475
- The Spirit chases Red 1407 (clone 284) up off the top edge: the Red crosses y 116 at 3411 (116.504),
  the clone drops it then (DBGSPIRIT: Point(-16.58, 116.504), last_search = now 3414), searches again
  6 frames on (now 3420) and takes Bloon 300, speed 0.33 -> 0.5 -> 0.67. The game's Spirit speeds up
  about a frame earlier (P steps 0.28 / 0.36 / 0.36 / 0.5 / 0.64 from 3414; (-19.6, 111.3) at 3419
  vs the clone's (-19.5, 111.4)). Its projectile also hits the off-map Red at 3414 (HP 548 1407,
  pierce 1 -> 0). Next: whether that hit (or IsBloonValid's on-map test on the bloon's spot before
  its move) makes the game search a frame earlier.
  TRIED (reverted): last_search = now - 1 when the bloon is lost (any reason, or only off the map):
  breaks most Corvus recordings, so the clock itself is right.

### HERO MAPS MK (2026-12-01, pending/hero_maps_mk: *_mk copies of six hero_maps3 scenarios, Standard, all knowledge)
- 6/6 on the first compare (Corvus, Psi, Rosalia, two maps each).
- hero_maps_mk2 (nine more heroes, one map each, all knowledge): 8/9. OPEN map_balance_adora_l10_r40_mk rt 2703
  (10 position frames, bloons / state exact): AdoraTrackTarget bolt 5854 on Pink 5817 keeps its 1.5 step in the game
  as it turns in (D -0.237,-0.971 -> -0.172,-0.985), the clone's slows to 1.17 that frame: the accelerate /
  decelerate angle test (accel_in / decel_gt) or the target spot (prev vs pos) on that frame.

### HERO MAPS 7 / 8 (2026-12-01, pending/hero_maps7: Rosalia / Corvus / Psi, 2 maps each; hero_maps8: nine heroes)
- hero_maps7 6/6 on the first compare. hero_maps8 8/9: OPEN map_cracked_etienne (positions only, 1385 frames: drones;
  the Etienne drone work's area).

### HERO MAPS 6 (2026-12-01, pending/hero_maps6: batch 4, nine heroes one map each): first compare 7/9
- FIXED map_coveredgarden_ezili (HYPOTHESIS P-AREASELL, RRBTD6_NO_AREASELL): Map.DestroyArea (VERIFIED-DECOMP
  @0x180f55750) checks every tower on the area with Map.CanPlace and sells one that can't stay. The round-40
  CycleAreas takes WindowLowerLeft away from over Ezili's Sacrificial Totem, which stands on the Track, so it is sold
  at rt 539 (and its x1.2 range support with it: the clone's Ezili kept 51.6 range and threw at 665). Done for
  sub-towers only (land-only, on a Track area, overlapping a tower, or failing land_clear). Full Mac regression +1.
- (was) OPEN map_coveredgarden_ezili rt 665: Ezili (-18, 48), range 43, has no target in the game from 662 to 680 (AT 602 0
  -1); the clone throws at 665 (its 7th, game 680) to Black 909's spot (-69.03, 64.18), 52.6 away. No range areas or
  invulnerable points on Covered Garden; find what the clone's attack 0 took (DBGVIS only prints in the visibility
  harness path).
- FIXED (2026-12-01, HYPOTHESIS P-IGNLAYERS, RRBTD6_NO_IGNLAYERS; full Mac regression 2432 -> 2433, nothing lost): the
  IgnoreDmgImmunity Unarmor (RemoveBloonProperty) stays through degrades onto the copies, and a freeze holds a bloon whose
  immune property such a mutator took off (holding_freeze). The export was already there (Silas ignore_zone [4, 0.5]). Was:
  map_darkpath_silas rt 3461: a White 0.52 apart (game 490.17, clone 490.69; 139 bloon frames, state none).
  White 3732 is the copy of Zebra 3003's pop (M copy at 3459), made frozen (BM "Ice:Regular:Freeze:150 Silas:Rime
  Silas:Rime WhiteResist RemoveBloonProperty") and never moving in the game; the clone's takes one step (0.52) first.
  The game's Zebra and copy carry a "RemoveBloonProperty" mutator (Silas's, taking the White / freeze immunity off)
  that no clone export has (no "unarmor" effect anywhere under Silas in game.json), so the clone's White copy
  isn't held on its first move. Next: find Silas's RemoveBloonPropertyModel (which projectile / behaviour) and export
  it as an unarmor effect.

### HERO MAPS 11 (2026-12-01, pending/hero_maps11: nine more, one new map each): first compare 7/9
- OPEN map_cubism_silas rt 460 (MOAB 141 health 127 game, 106 clone): Silas's shot 184 (BaseProjectile, fired 410, Frostbite
  active 400-880: detonate Freeze, 15 dps) hits after the Rime puts Ice:Regular:Freeze on; the game deals 10 and no
  detonation, the clone 10 + 21 (DetonateEffect on a Freeze-keyed mutator with 84 frames left). The game's MOAB had
  Silas:Regular:Freeze from Frozen Burial's Ice Walls (H 225 / 285, "time 60 layers 10 before 56 after 56", then
  "before 40 after 40": re-adds that don't refresh, the MOAB time_mult 1/3). Next: which Freeze-keyed timed mutator
  GetTimedMutatorByKey finds at 460 (the Ice freeze the Rime just added replacing the key's slot? a MOAB's Ice freeze
  not timed?) and why the clone's Silas freeze has 84 frames left.
- FIXED map_coveredgarden_psi and map_blons_psi (HYPOTHESIS P-PSINEWCOPY, RRBTD6_NO_PSINEWCOPY; full Mac regression
  2832 -> 2834, nothing lost): a bloon made this frame (a Resonance's copy) held by Psi the same frame is held one frame
  longer (copy 2770 made at 2919, held by splash 2753, goes at 2965 not 2964).

### HERO MAPS 10 (2026-12-01, pending/hero_maps10: nine more heroes, one new map each): first compare 7/9, now 8/9
- FIXED map_bazaar_pat (HYPOTHESIS P-ONESHOTLIFE, RRBTD6_NO_ONESHOTLIFE; full Mac regression 2453 -> 2454, nothing lost):
  ActivateAttack.Process (VERIFIED-DECOMP @0x180e03360) removes the attacks once roundTime - createdAt reaches
  lifespanFrames, one-shot too: no 1 s grace for a one-shot with a lifespan (Big Squeeze, 0.05 s, used at 400 with no
  MOAB in range never fires; the clone's grabbed a MOAB at 455). One-shots with lifespan 0 keep the old rule.
- FIXED (HYPOTHESIS P-STARTIDLE, RRBTD6_NO_STARTIDLE; full Mac regression 2454 -> 2456, nothing lost): map_ancientportal_ezili
  and map_ancientportal_gwen exact. The start point is PathBoss segment 14 (125.258, 73.044): PathManager.GetPathSegmentsInRange
  (@0x180f6ba10) has every path not (hidden and inactive), so the inactive boss path's segments count (`idle_segs`). Was:
  OPEN map_ancientportal_ezili rt 401 (2 position frames) = the map_ancientportal_gwen lead: both towers at (114, 88),
  both point_start_track attacks (Ezili's TotemSpawner, Gwen's Wall), and the game puts both points at (125.258, 73.044),
  PathRight distance 170.71 (cache table), where the clone takes segment 24's centre (171.5: (125.98, 73.37)).
  PathSegment.ctor (VERIFIED-DECOMP @0x180f6d050) is DistanceToPointInfo(centre) as the clone, and Path.Init
  (@0x180f6f240) lays segments from 0. TRIED: the true closest track point inside the segment (122.94, 71.88, 18.43
  off): wrong, the game's is 18.72 off. So the game's point is 0.79 back along the path from what the imported quick
  table gives at 171.5. Not stale data: the fresh AncientPortal.map dump's own "seg 24" line has centre 171.5 and point
  (125.98, 73.37), and its q table matches the import (170.70 -> (125.25, 73.05)). So the attack doesn't use the segment's
  point: find what point_start_track / TargetSelectedPoint.Process reads (GetVisibleInRangePathSegment then something
  0.79 back along the path: a min / max point, a bloon-offset lookup, or a different distance).

### HERO MAPS 9 (2026-12-01, pending/hero_maps9: nine heroes, one new map each): first compare 7/9, now 8/9
- FIXED map_bloonariusprime_dand (full Mac regression 2444 -> 2445, nothing lost), three Stomp (WindModel) rules:
  P-WINDKIDSD: a blown copy is clamped against its own path's spawnDist, not the hit bloon's (the parent routed back
  onto PathPrime1, copy 1446 stays on PathPrime2 at 10.99); P-WINDSPAWNONLY: IsBloonValidForPushback (VERIFIED-DECOMP
  @0x180fb4240) makes its spawnDist and first-on-map-segment tests only on a path with a spawnDist (Black 1399 at 12.48
  on PathPrime2 blown back at 2419); P-WINDPATHZ: MoveWithWind aims at the path point's z + 20 / 120 / 180 (paths at
  12.3 here: 7.2916 a frame flat). RRBTD6_NO_WINDKIDSD / NO_WINDSPAWNONLY / NO_WINDPATHZ.
- OPEN map_blons_adora rt 400 (6 bloon frames from 405): at the ability a few of Adora's bolts are a fraction off
  ((-114.05, -114.62) game vs (-114.53, -115.31)); the Adora bolt / line lead.
  (later) Process order: at 400 Adora's Ball of Light (sub-tower 396, made by the ability, newer than the bolts in
  flight) fires projectile 420 that destroys Green 297, the bolts' Target. In the game the bolts (226-344) process first
  and still see 297 (bolt 328 turns and decelerates, 4.0 -> 3.67 a frame; PT 297 then invalid). The clone runs the towers
  phase (the Ball's beam) before the projectiles, so its bolts have no Target and accelerate (4.33). Next: let
  adora_step treat a Target destroyed this frame by a tower / projectile newer than the bolt as still there (its
  frame-start spot), like `leaked_now` does for leaks.
  PARTLY DONE (HYPOTHESIS P-LATEKILL, RRBTD6_NO_LATEKILL; full Mac regression 2457 both ways, nothing lost): a bolt keeps a
  Target a newer tower destroyed in the towers phase (`destroyed_late`, the tower's `turn_cseq`), at its death spot:
  blons_adora 6 -> 0 bloon frames; bolts 234 / 242 (older than Green 297) still 0.04 off at 400 (its frame-start spot
  instead changed nothing).

### HERO MAPS 5 (2026-12-01, pending/hero_maps5: nine more heroes, one new map each): first compare 6/9
- FIXED map_balance_pat (HYPOTHESIS P-KNOCKROUTE, RRBTD6_NO_KNOCKROUTE): a bloon knocked back past its path's start goes
  on to the path its entry router gives it, as push_back does (Black 2336, 1.43 - 2.81 -> 121.82 at rt 3111); full Mac
  regression +1, no losses.
- OPEN map_ancientportal_gwen rt 419 (positions only): her lobbed Projectile 806 (ArriveAtTarget to (125.26, 73.04), a
  point ~5 off MOAB 777's centre: a collision circle) leaves 2 deg off in the clone: another circle / family rotation.
  (2026-12-01) 806 is the Wall attack's (AttackModel_Wall_, W 695 1: fired 400, its 2nd field 419: a delayed emission), not
  a plain MOAB-circle aim: the point (125.26, 73.04) is 4.78 from MOAB 777's centre at 418 at 46.5 deg, neither circle
  (6.3 / -11) along the MOAB's heading (~104 deg). Next: the Wall's target at 400 (MOAB 777 then at (122.7, 65.5)) and
  how the delayed emission keeps / offsets it.
  (later) The point is right: the Wall attack is TargetSelectedPoint with startWithClosestTrackPoint, and the game's
  tower rotation at 400 (129.20) points at the clone's pick, PathRight segment 24 (125.98, 73.37; 129.31). No synced
  draws at 399-402. What differs is the lob: 806 (made 418, moving from 419) heads 1.85 deg off that point, along
  (0.6013, -0.7990) toward ~(125.26, 73.04), the clone's straight at it. Next: ArriveAtTarget's start / target for a
  delayed (animation offset 0.3 s) emission: its Target after 18 frames, or the throw from an eject / offset point.
- FIXED (2026-12-01, HYPOTHESIS P-JUMPCLOSEST, RRBTD6_NO_JUMPCLOSEST; full Mac regression 2436 -> 2437, nothing lost):
  map_bloonariusprime_silas exact. In the collision pass of the frame after a route jump, GetClosestTarget doesn't see the
  jumped bloon (rt 2115: shot 1363 bounces off 1346 and finds no target, Black 1355 routed at 2114 28 away). Was:
  map_bloonariusprime_silas rt 465: MOAB 462 under Silas:Regular:Freeze (from rt 400) moves 0.0833 a frame in the
  game (0.5208 x 0.16); the clone's ends up 0.42 behind by 465 (~0.0065 a frame less): its frozen-MOAB speed on this map
  (track / map speed multiplier with the freeze's) differs.
  (later) Not the speed: the clone's MOAB is hit at 464 by its tenth placed projectile (uid 12, damage 0, a second
  Freeze and a Knockback, step -0.333), which the game never places there. From rt 430 Silas places one pierce-15
  projectile every 4 frames (495, 510, 525, ... 615 at 462: (21.46, -62.29), (22.82, -61.81), (-17.59, -66.07), ...
  (43.97, -95.03)), apparently at chosen bloons (no synced draws in 401-466); the clone's tenth goes to (-37.91,
  -21.45). Next: which attack places them and its target pick at 462.
  (later) PARTLY FIXED (HYPOTHESIS P-BURIALALL, RRBTD6_NO_BURIALALL): they are Frozen Burial's Ice Walls, and
  GeneratePositions walks every map path, inactive and hidden ones too (615 is on inactive PathPrime2, 495 on PathBoss);
  first bloon diff 465 -> 2119, weapons same; full Mac regression unchanged (2371), no losses. Now rt 2119: Black 1355
  routes from PathStandard onto PathPrime2 at 2114 (181.84 -> 0.29 at (45.92, -101.57)); the clone's Silas Rime slow
  lands on it a frame early (clone 2119, game 2120): the collision grid's filing of a bloon the frame after a route
  jump (the `jumped` rule).

### HERO MAPS 4 (2026-12-01, pending/hero_maps4: Corvus / Psi / Rosalia, 3 more maps each): first compare 4/9
- FIXED (P-PSINEWCOPY, see HERO MAPS 11) map_blons_psi rt 3251 (1 frame): Zebra 4255 is split by Resonance 4315 into Black 4255 + copy White 4323 (block
  3197); Psi's shot 4331 hits the White the same block; next block its splash 4343 hits the White AND the Black; both
  stay put 54 frames and release together at 3252. The clone holds the White at sim 3217 (from 4331) and the Black at
  3218 (splash), so the White releases a frame early: its splash doesn't reach / refresh the held White (held bloons
  are non-targetable from the hold on). TRIED: non-targetable only once psi_active (much worse, rt 394); no hold on a
  copy made this frame (the White then leaks: the clone's splash never touches it). Next: why the game's splash meets
  the held White (its collision path vs bloon_nontarget) and whether that hit refreshes the hold.
  (later) TRIED: Psi's own hold projectiles (spec.psi) colliding with Psi-held bloons (refreshing the hold): much
  worse (rt 342, a pierce). So only this splash / this copy case meets a held bloon.
- FIXED (2026-12-01, HYPOTHESIS P-KCATTACHHIT, RRBTD6_NO_KCATTACHHIT; full Mac regression 2429 -> 2430, nothing lost): the attach's
  CollideBloon puts the bloon in the charge's collidedWith, so the touch test doesn't take it again a frame later. Was:
  map_bloonariusprime_rosalia rt 483 (state only): Kinetic Charge 460 hits MOAB 443 once (9999999 -> 9999998); the
  clone's ends at 9999997 and shows a pierce-1 projectile at the MOAB a frame before the game's ScatterExplosion
  (PO 531 at 483). Its hits don't go through the collide macro's DBGDMG print.
- OPEN map_balance_corvus (first bloon diff 1924): Haunt (attack 1, Strong, range 50, rate 3 s) first fires at rt 1739 in
  the game at Black 719, 50.52 from Corvus (30, 6) by centre at 1738, so it's in by another rule (its path segment
  within range + 2, or range + radius); the clone's first Haunt is at 1761. Next: which in-range test the clone's
  Strong pick uses for Haunt vs the segment rule (BloonManager.GetTargets brackets).
  (2026-12-01) Narrowed: the clone's Black (id 15 there) has seg_dist 41.75 (k 5, point (73.997, 21.898), 52.10 from
  Corvus) at the start of rt 1739 and k 6 (point 45.45 away) only from 1740's; Haunt excludes Moabs, so the reach is
  range 50 with no + 2, and k 5 is out. The game fires at 1739, so it sees the bloon on k 6 (its distance 42.68 at
  the end of 1738) or by its own position (50.52 < 50 + radius 8). Either Corvus's attacks run after the bloons'
  Process that frame (the segment updated before the move), or Haunt's Strong pick doesn't go by segments. Test
  one of those on all four corvus map recordings (all 0/4 on this lead) plus a full regression.
  FIXED (2026-12-01, HYPOTHESIS P-AREAFIRST, RRBTD6_NO_AREAFIRST): not the targeting. The clone's Corvus had gone to
  (0, 0) at rt 416 (Spirit Walk), the game's stays at (30, 6). Map.CanPlace (@0x180f513d0), when the 0.75 x radius
  circle crosses its own area's edge, walks the other areas in scene order (base land last): the first active one
  within -5..=5 of its height that holds the point refuses if its type isn't placeable (IsPlaceableInAreaType), one
  the circle crosses is passed over. At (0, 0) LandMedium's edge is crossed and NonPlace (height 0) comes before the
  base land: refused. Balance now to rt 2426 (the Spirit's MainProjectile 0.2 off: the Spirit lead); tinkerton /
  cornfield still MATCH; full Mac regression 2427 both ways, nothing lost.
- FIXED (2026-12-01) map_balance_corvus (from rt 2426) and map_ascent_corvus (rt 3172): the Spirit's First leader across
  paths. PathManager.FindGlobalBest (VERIFIED-DECOMP @0x180f6a7d0) takes each path's Path.FindBestBloon (@0x180f8d160,
  the furthest distanceTraveled, Bloon +0x21c) and compares them with Path's <Init>b__27_0 (@0x180f78eb0): the
  proxies' PathSegment.distanceUntilLeak (+0x38), smaller first, an equal one keeping the earlier path. So the
  segment's distance until leak, not the bloon's exact one (P-SPIRITUNTIL's key coarsened). balance rt 2423: Red 978
  (path 10, segment 45: 366.60) over Blue 986 (path 4, segment 44: 367.94; exactly 0.88 nearer). Game::spirit_target,
  RRBTD6_NO_SPIRITLEADSEG. All 46 Corvus recordings MATCH (corvus_l10 in hero_new already did).
  (Note: typed_target_from_ex's drone leader still takes the largest prev_dist over all paths; the same per-path +
  segment rule likely applies there and to the attacks' GetGlobalBest on multi-path maps; untested.)
- FIXED (2026-12-01) sky_320 rt 2541, HYPOTHESIS P-HOLDNOTCHILD (RRBTD6_NO_HOLDNOTCHILD): Blue 1067, blown back by
  Windlash and popped to Red at 2540 by Explosion 1840, is met by the next collision pass on its track spot
  (-94.19, 15.24), not the carried spot (coll_hold) its parent had: arrow 1857 (2.24 from the carried spot) passes
  it, 1878 takes it. The degraded child no longer inherits coll_hold. Ruled out: a shared hit list (Windlash.EmitArrows,
  VERIFIED-DECOMP @0x180cf87d0, gives the arrows a fresh collidedWith holding only the source bloon's layerId,
  Bloon +0x170). All 39 sky recordings and every other Skywarden recording unchanged or MATCH.
- (2026-12-01) The per-path leader + segment rule: `path_leads` (attacks) already did it; its comparer is now
  VERIFIED-DECOMP (Path's <Init>b__27_0 / _1). The drones' leader (Game::drone_global_lead, used by
  typed_target_from_ex, drone_first_order and drone_supplier_order's Last) now does the same: each path's
  FindBestBloon, then the least (First) / most (Last) segment distance until leak, an equal one keeping the earlier
  path (RRBTD6_NO_DRONEGLOBALLEAD). Full regression: nothing lost.
- FIXED map_bloodypuddles_psi (HYPOTHESIS P-ELITEBRACKET, RRBTD6_NO_ELITEBRACKET): after the leader, equal Elite
  keys keep GetTargets' brackets in First's order, segments by distance until leak (seg_until_leak), not path by path:
  636 (31.7 from the leak) over 644 (48.6); patspond rt 3283's 821 (47.01) over 704 (47.28) agrees. Full Mac regression
  +1, no losses. (NOTE: env_flag! counts an empty value as set; use 1 / unset, never FLAG= for "off".)
- (was) OPEN map_bloodypuddles_psi rt 1171: Psi's Attack2 (Elite, elite_perc 0.5) holds Black 636 (Path5, perc 0.878) in the
  game, the clone's takes 644 (Path1, perc 0.804). Past 50% both keys are 1000000.125 in f32, so the tie decides: the
  clone's tie is (its path's leader, lower path index, ...), and neither is its path's leader (Path1's leader 61 is
  Psi-held, Path5's 62 is past the leak / off screen, 138 at 349 on Path1 is further), so Path1 wins. The game took
  636: by the global First leader among the bloons the attack's filter takes (offscreen 2, cant_hit 8, held ones out)
  636 would be first; but "no leader when the global best fails the filter, then path order" would give 644, and
  P-ELITEPATH (patspond) shows path order otherwise. Next: decompile Targetting.GetGlobalBest / GetTargets' leader
  rule with a filter (does it fall back to the next best passing the filter?).
  (later) GetGlobalBest (@0x180fdb5f0) reads PathManager.targets by key + camo / MOAB offsets and returns nothing if
  that bloon fails the filter. TRIED (Mac copy): Elite's tie led by the global leader by perc among on-map,
  targetable bloons: bloodypuddles MATCH but patspond (MATCH now) breaks at 1629; also excluding bloons past their
  path's leak: both break (1688 / 1629). So the cached leader's own rule (Path.FindBestBloon's skips) is the gap.

### HERO MAPS 3 (2026-12-01, pending/hero_maps3: Corvus / Psi / Rosalia on 3 more maps each, gen_hero_maps.py --per 3)
- First compare 6/9. FIXED map_blons_rosalia (HYPOTHESIS P-BIRABILITY, RRBTD6_NO_BIRABILITY): an ability's activation
  works the BloonsInRangeAttackSpeed weapons' rates out again with the bloons in range now (W 27 0 rate 60 -> 59 at
  Flight Boost, rt 399; the next shot 342 + 59 = 401); full Mac regression +1, no losses.
- DONE (P-SPIRITUNTIL, RRBTD6_NO_SPIRITUNTIL: the leader by distance until leak; MATCH, full Mac regression +1, no losses) map_ancientportal_corvus rt 1868: the Spirit searches at 1869 both sides but heads for another bloon (game
  dir (-0.534, 0.844) toward 1198, clone (-0.247, 0.968)); Ancient Portal's paths differ in length, and
  P-SPIRITLEAD's leader is the largest prev_dist. Next: the leader by distance until leak (as P-ROSAUNTIL), draft
  RRBTD6_SPIRITUNTIL.
- DONE (P-TICKORDER, see the Psi section) map_balance_psi rt 2119 (state only): DestructiveResonance 1120 (clone uid 34) makes the same three hits at
  2118 (two Blacks to Pinks, a Yellow to Green), then the clone's also hits the two Pink COPIES those Black splits
  made (122 / 124; the game's 1135 / 1144, "M copy ... from 884 / 855"), which the game's never touches: the copies
  should carry the hit (lineage). Next: print uid 34's hit list and the copies' lineage at 2119. (H / HP field 3 is
  the bloon's health: hits on 0-health bloons cost nothing.)

### OPEN corvus_l10_r40 (pending/hero_new, 2026-11-28): first diff rt 2162
- The Spirit-Tower's MainProjectile (game 573, pierce 6, ClearHitBloons 1 s, CollisionChecker) hits
  695 / 794 / 659 / 719 / 811 at rt 2161 (frame 2178) in the game; the clone's hits come at rt 2162. The
  clone clears its hit list at frame 2178 after that frame's collisions (clear_t from creation frame 18;
  ClearHitBloons order per recording boomerang_003). Starting clear_t one frame earlier makes it worse
  (first diff rt 1981: the frame-1998 re-hits fit the current base), so the 2178 re-hits come from
  something else: the game re-hits bloons at irregular gaps (4, 9, 13, 16, 34 frames), so also look
  at the hit list's removals (a bloon leaving the projectile, degrade / child ids, Haunt) around
  frames 2165-2178 for 794 and 659.

### Next tower: Quincy (hero; 2026-11-15)
Every buyable tower and paragon is exact; Quincy is the shop's one hero. Scenarios tools/mod/scenarios/quincy_*.json
(SimRecorder now places a hero at a level: tower "level": N -> Hero.UpgradeToLevel after placing, written as
`# herolevel k N model xp`, which the compare harness applies; HX lines log Hero.AddXp with heroXpMultiplier
and endOfRoundHeroXpScale). Recordings in pending/quincy: quincy_r04, r30 (level 1, levels up at round end),
l05_r30, l07_r40, l10_r40 (Storm of Arrows), l14_r50, l20_r60: 7/7 MATCH (`sh tools/rec/compare.sh quincy`).
Ported for them:
- A delay-0 RetargetOnContact in the collision pass turns the shot before its TravelStrait moves it (this
  frame's move redone from the frame-start spot).
- BloonManager.GetClosestTarget (@0x180fc9bf0): during the collision pass (Path.Process runs after the
  CollisionChecker) a bloon is on the segment of its distance before its latest move (`seg_dist`; a first
  child keeps its parent's), a copy made in this pass isn't filed, a bloon not yet moved isn't, and the
  path lists are in their pre-flush order (`plist_rank_pre`); later in the frame, the frame-start distance.
- FilterWithChance (@0x180c408a0): filterChance > syncedRandom.NextDouble(), one draw per bloon asked.
- DestroyWhenHitImmuneModel.getsDestroyed false: Projectile.CanBeDepleted false, so Bloon.Damage's
  immune Deplete doesn't end it (`immune_keep`).
2026-11-15: 7 more recorded (l03_r20, l12_r60, l17_r70, l19_r80 with abilities; l10_r40_last / strong /
close): quincy 14/14 MATCH. DONE: CollisionGroupData.precalculatedOffset (MOAB-class circles) lives on the shared
BloonModel; Bloon.SetRotation (@0x180fb6750, from UpdatePositionAlongTrack and SetPath) rewrites it for the whole
model, so Targetting.CanHitMoab, the collision pass and the line checks measure every MOAB with the offsets of
the model's LAST SetRotation (`kind_rot`, `mrot`): probe pending/quincy_probe/quincy_l12_r60_cm.rec (scenario with
"canhitmoab": true -> CM lines with each circle's precalculatedOffset, SR lines with each SetRotation; seed
811805639 replays quincy_l12_r60): at rt 3033 MOAB 463 (rotation 180) is measured with MOAB 2380's -128.13.
A new bloon's SetPath sets it too (quincy_l19_r80 rt 2893: a BFB's MOABs).
NEW COVERAGE (2026-11-15): pending/moab (scenarios moab_*.json, seed 777123, rounds 60-78 single towers):
5/5 MATCH. CAUTION: a Harmony patch on Targetting.CanHitMoab (its by-ref Vector3 offset) perturbs the game:
with it installed the game aims at the MOAB's centre (the first moab_* recordings and the *_cm probes were made
so and were wrong; the patch is removed and the set re-recorded). Probes that only read (SetRotation,
RotateToTarget.ApplyRotation: SR / RT lines) are fine. DONE moab_dart_502_r60 rt 2732: a Juggernaut ball crossing two overlapping tree areas bounces off the
first in Map.areas order (ProjectileBlockerCollisionRebound.Process), and the clone's map areas were in the
asset file's object order. SimRecorder now writes "# area index name active blocker height" header lines;
Map.areas is the scene hierarchy in REVERSE (depth first by sibling index): tools/assets/export_map.py sorts
areas so. The local Tutorial / Logs map.json had only their areas reordered (export_map.py alone writes the raw bezier
path; the installed files' path (682 points with dists / speeds) comes from export_map_pair.py's later step, as
extract_all runs it: no issue). All 89 local maps' areas were then
reordered the same way, by name (plus first point for duplicate names) against a fresh export.
MORE MAPS (2026-11-15): pending/maps (scenarios map_<key>_dart_205_r40.json, land spots picked 16-22 from the
track): run tools/mod/import_paths.py <recording dir>/<Map>.map <key> first for a newly recorded map (the game's own
path points / quick table / area outlines; it now also puts the areas in the dump's order). Cubism, InTheLoop MATCH.
DONE map_treestump_dart_205_r40 (maps 3/3): the per-frame targeting uses the segment list InitTargetPathSegments keeps, from Attack.GetPathSegmentsInRange (@0x180dad8f0, not the Fast one): a segment clear from the tower is checked again from the tower plus CheckFromOffset (@0x180dac780: the first WeaponModel ejectX / ejectY) turned by RotateToTarget additionalRotation + Vector2.get_Rotation(point - tower) (= atan2 - 90). Probe scenario tools/mod/scenarios/map_treestump_dart_205_r40_seg.json (segprobe: SG / SGR lines with each PathSegmentInRange flag, AI lines for Area.Intersects hits; lines from before the .rec opens are buffered) in pending/maps_probe: segment 66 clear from (5, 22), blocked by TreeStumpBlocker from (1.40, 18.45). `seg_line_clear` in game.rs. DONE (2026-11-15): CheckFromOffset returns zero when the attack has a CheckTargetsWithoutOffsetsModel (0x184f67028 is GetDescendant<that>; 85 attack models): exported as attack "los_no_offset", Los::of. No recording exercises it on a blocker map yet. visible_segments (TargetTrack / necro / acid pool lists, the same cached list) now uses the same check (`Los`, `los_clear`); full regression unchanged.
FIXED (2026-11-15): import_paths.py keyed dumped areas by name, so maps with repeated area names (Cornfield's thirteen CornfieldBlocking1, Quad, MoonLanding, Haunted and 14 more) had every duplicate on ONE outline. patch_areas now matches each by name + nearest first point; tools/mod/repair_dup_areas.py restored the 18 affected local maps (fresh export_map.py outlines matched by each area's untouched `blockers`, ids kept, then the dump's outlines and order). Also: every path's Path.bloonsList is the one Bloon factory list (PathManager.Init), and First / Last take one global leader across paths (PathManager.FindGlobalBest; comparer INFERRED as distance until leak). maps 11/12 (Quad, Cornfield, MoonLanding, FourCircles new). DONE map_haunted (maps 12/12): the BloonGrid's buckets follow the shared factory list's order on multi-path maps too (the grid key was creation order there), and distance until leak counts to each path's leakDist, not its length (rt 813: First takes 963, 392.2 from Path's 729.59 leak, over 971, 410.1 from Path (1)'s 798.19). Cornfield's extra dump area is BaseArea, the game's runtime default (every map).
MAP TOWERS 16/16 (2026-11-15): map_quad_ace_204_r40 MATCH (moved to pending/maptowers). DONE: the cross-path First/Last leader comparison (PathManager.FindGlobalBest @0x180f6a7d0 with CompareBracketFirst @0x180dacb90 / CompareBracketLast) compares the bracket's PathSegment +0x38 = distanceUntilLeak (VERIFIED-DISASM), not each bloon's own distance until leak: rt 2534 Red 14259 on BottomtoTop segment 29 (288.74) leads Yellow 13949 on TopToBottom segment 34 (289.63). Next: more map-tower coverage (other towers on Quad / chained-path maps) or the next tower.
MAP TOWERS 34/34 (2026-11-16): + map_quad_ninja_paragon_r40 MATCH (moved to pending/maptowers; maptowers_open now holds only map_kartsndarts_druid_052_r40). DONE: RotateToTarget.Process (VERIFIED-DECOMP @0x180dd80d0) with onlyRotateDuringThrow and rotateOnlyOnThrow off calls ApplyRotation (@0x180dd7930) every frame, weapons ready or not; with Attack.HasValidTarget (@0x180daeee0: frameTarget (+0xb0, a Target struct kept until the next FindTarget) not destroyed, same setBloonId) it turns the tower to that Target where it is now. rt 182: the Paragon's reloading Sticky Bomb attack (rotate_always, a new Attack, after the MOAB's move) turns it to -3.965 while Attack 0's shurikens leave along -4.52 (the earlier note's 'aims at its rt-182 spot' was this turn, not the throw); the Sabotage zone remade at 241 uses that rotation. Tower.rot_held (id + aim offset from the bloon; INFERRED offset kept as found), applied in the all-weapons-cooling skip. Not modelled: HasValidTarget's vfunc 0x778 test.
MAP TOWERS 33/33 (2026-11-16): + map_sunkencolumns_dart_paragon_r40 MATCH (moved to pending/maptowers). DONE: ProjectileBlockerCollisionRebound.Process (VERIFIED-DECOMP @0x180cd1110) skips an area that isn't isBlocker (AreaModel +0x68) or whose height (+0x40) is below lastPosition.z (Vector3 at +0x70; SetStartPosition sets it, each Process ends by setting it to the position): rt 586, the Ultra-Juggernaut shards at z 72 (the paragon stands on SunkenColumns' raised land) fly over BlockingRight (height 50); the clone tested height >= 0 (`z_last` in collide_pass).
MAP TOWERS 42/42 (2026-11-16): + map_bazaar_wizard_502_r40, map_kartsndarts_glue_502_r40, map_mesa_ice_520_r40, map_lotusisland_sub_paragon_040_r40 (Final Strike) MATCH. map_erosion_mortar_502_r40 MATCH (maptowers 43/43). DONE (2026-11-16): the CollisionGrid query is CollisionState.Initialize @0x1824b3ed0 / MoveNext @0x1824b4110 (addresses from the SimRecorder collisionstate_method probe). Its bucket "inside" box test (all bloons of the bucket count, no distance) compares Bucket.centre, which is grid-local ((i + 0.5) x 10, (j + 0.5) x 10; the map dumps' blocker buckets show it), with the world-space query box (extent sqrt(200)), so a big query takes whole cells shifted by (-202, -168). rt 1114: Shockwave 802 at (122.08, 113.62) takes Blacks 137 / 154 away in cells (21, 19) / (20, 18), not 562 in (22, 21) at 120; 618 in (18, 17) is past the walk (rank 996 of count 961). grid_hit now does this; P-CELLCIRCLE retired. First difference now rt 3035: the clone pops Black 2671 with Shockwave 3005, which the game skips through DamageInRingRadius: 48.4 away in 2D, the bloon at z 28.2 and the blast at Position.z 8.9 (the shell lands at RandomTargetSpread's Target z, Map.GetTerrainHeight at the point; P lines: 10 / 8.9 on Erosion), 3D 52.1 < 55.5. The clone keeps the shell at 41.5 and takes the blast at 0 (the aim_z STAND-IN in the target_spread branch, and the ring test). DONE: a RandomTargetSpread Target is at Map.GetTerrainHeight there, and the instant shell takes that z (8.9 / 10 on Erosion, 0 on Tutorial); DamageInRingRadius measures z from the blast's own z (inherited from the shell). MAP TOWERS 47/47 (2026-11-16): + map_sunkencolumns_mortar_204_r40, map_mesa_mortar_052_r40, map_erosion_bomb_204_r40 MATCH first time; map_erosion_engineer_204_r40 MATCH after two fixes. (1) RandomPosition.CheckPositions (@0x180dd27f0) keeps each point with Map.GetTerrainHeight as its z, so the Sentry's ArriveAtTarget eases in over the 3D distance to 10-high land (rt 2). (2) Map.CanPlace (@0x180f513d0; constants from the DLL: -5, 5, 0.75, 250, 0.5): when the 0.75 x radius circle crosses the edge of the area holding the point, the point must also be inside another active placeable area within -5..=5 of its height whose edge the circle doesn't cross (land_clear; rt 301: (102, 101.42), 0.6 inside LandArea (2), is refused). The SimRecorder map dump now writes areaflags lines (prohibitTrackPlacement, ignoreZAxisTowerCollision, renderHeightOffset); prohibitTrackPlacement is False on every Erosion area. Still open in CanPlace: the footprint AABB terms, IsPlaceableInAreaType beyond land, and the 250 height cap. MAP TOWERS 51/51 (2026-11-16): + map_erosion_tack_204_r40, map_mesa_wizard_204_r40 MATCH first time; map_sunkencolumns_engineer_204_r40 MATCH after: land_clear takes the game's GetAreaAtPoint (the first scene area, the base last), not the clone's base first (a Sentry spot on 50-high LandRight over WaterRight at 1); Map.BlockedByBlockerZone (@0x180f4fd80) only has scene BlockerZone components (UnityToSimulation.AddBlockerZone @0x181580b50, inverse), not areas' blockerCircles, so those no longer refuse placement (STAND-IN: scene BlockerZones not exported); the BaseArea's type comes from the map dumps (map.json base_type via import_paths.py: water on Cargo / Erosion / FloodedValley / LotusIsland / Peninsula / Polyphemus / SpiceIslands, unplaceable on Geared / Infernal / MushroomGrotto / OneTwoTree / Sanctuary / SkullTweak / SulfurSprings / SunkenColumns). map_erosion_druid_204_r40 MATCH after: the attack's Target (and so RotateToTarget) is the latest throw's, ties to the lower weapon index (rt 2411: the thorns' throw turns the tower off the lightning's two frames older one). Unit tests 239 pass. MAP TOWERS 55/55 (2026-11-16): + map_polyphemus_engineer_204_r40, map_infernal_alch_204_r40 MATCH first time; map_infernal_engineer_204_r40 MATCH after: land_clear's 0..=5-above unplaceable check is Area.Intersects (@0x180f494b0 -> Polygon.Intersects @0x180f233e0), edges only, so an area holding the whole circle (Infernal / Geared's unplaceable BaseArea) doesn't refuse. map_geared_engineer_204_r40 MATCH after: Map.RotateArea (@0x180f5e130) turns every tower in Map.areaTowers for the area, Sentries included (map_logic.rs); EatBloon.EmitCash (@0x180cb98d0) replaces a full trap by its EatBloonModel.projectile (Full, AgeModel 5 s: build_game_data eat.full_lifespan), so the trap goes 300 frames after it fills (rt 2169 -> 2470). EmitCash (@0x180cb98d0) emits the Full projectile (CashModel + PickupModel collectRadius 100, AgeModel 5 s; build_game_data eat.full_cash) with min = max = (rbeCashMultiplier - 1) x cashCollected (K = 1.0 read from the DLL); uncollected, its cash goes with it. INFERRED: the clone pays no pop cash for eaten bloons, so its trap value is RBE x rbeCashMultiplier (the game pops them through Bloon.Damage and counts layers x the round's income multiplier). Note EatBloon.Collide adds GetModifiedTotalLeakDamage, not RBE, to rbeCollected (the clone uses RBE; same for these bloons). MAP TOWERS 58/58 (2026-11-16): + map_infernal_boomerang_204_r40, map_polyphemus_sniper_204_r40, map_geared_druid_204_r40 MATCH first time. Ported (decomp, not yet proven by a recording): RotateAreaAction.Process (@0x180f8d720) passes updateThrowCache on the latest spin's last frame ((frame - its start) + 1 == durationFrames) -> Tower.UpdateThrowCache -> TrackTargetSupplier.ThrowCacheUpdated (@0x180e09ec0, generatePoints) -> the next Process (@0x180e09e90) remakes and reshuffles the points (map_logic.rs logic_throw_cache). map_geared_spike_204_r40 MATCH (maptowers 59/59) after: (1) Attack.useOnTheMoveTargetting (+0xa4; Tower.PositionTower @0x180c15230 and MoveTower set it to !updateThrowCache, Map.EndTowerMovementOnArea clears it): while set, TrackTargetSupplier's GetTargets (@0x180e0b7d0) calls GeneratePoints first at every pick, and the points come from Attack.visiblePathSegmentsUnordered (path order, no Close sort). SimRecorder OM lines (new probe) show it on from rt 1 for a tower on Geared's gear (never on Tutorial): the game places the tower and the start's catch-up (GotoPostAction, Map.RotateArea with updateThrowCache off) then moves it; the clone, which catches up before placing, marks towers placed that step on a caught-up area (logic_placed_on_caught_area, STAND-IN for the order); their first points (made at placement) are Close-ordered. Spin frames set it, the spin's last frame clears it and remakes the points (logic_throw_cache). (2) RotateAreaAction.Process runs after the towers: every throw during a turn ejects from the tower's previous-frame spot (logic_spin moved after towers_phase). Next: more map towers.
MAP TOWERS 32/32 (2026-11-16, paragons): + map_kartsndarts_tack_paragon_r40 MATCH. DONE: Bloon.nonTargetable timing in the collision pass (bloon_nontarget_now): Bloon.Process clears and re-sets it on the track (Bloon.processed, cell_kind / cell_dist at the grid fill; off-track: not set), a degrade's first child (the same object) keeps it, and a bloon made since (a pop's copies: their first Process is next frame's, after that frame's collision pass) has what Bloon.SetPath (@0x180fd5050) gave it at its placed distance (its distance now; INFERRED: one held at the spawn point was placed further on); Bloon.PreCheckDamageOutcome (@0x180fd4160) gives a nonTargetable bloon no damage even when an ignoreNonTargetable projectile meets it (map_quad_ace_204_r40 rt 1627: a Spectre bomb blast spends pierce on a Red copy in Quad's entrance stretch, map_quad_ninja_paragon_r40 rt 183 / 184: a MOAB popped at 221 is still hit as its Ceramic, its copies held at 158.52 are hit, map_quad_tack_502_r40 rt 146: copies placed at 182-196 aren't). OPEN (pending/maptowers_open): map_quad_ninja_paragon_r40 (bloons exact; rt 182 the Paragon's weapon-0 throw at MOAB 260 aims at its rt-182 spot, the clone at its 181 one, so the tower's rotation (-3.965 vs -4.522) and the Sabotage zone remade at 241 differ: the game's MOAB (spawned rt 30) moves before the Paragon's attack (bought at frame 60, new objects?), but treating the Paragon's attacks as new breaks ninja / ice / sub paragons at rt 182 (tried: clearing attack_born, re-stamping it, and only for process_bloons_before)); map_sunkencolumns_dart_paragon_r40 DONE (see MAP TOWERS 33/33).
MAP TOWERS 31/31 (2026-11-16, eighth batch, tier 5s): + map_haunted_sniper_250_r40, map_mesa_bomb_052_r40 MATCH; map_quad_tack_502_r40 MATCH after: TrackTarget.IsBloonValid (@0x180d12ff0, keeping its current Target) has no nonTargetable test (FilterBloon, the angle, IsTargetLineClear unless ignoreBlockers); only a new Target (BloonManager) can't be nonTargetable (rt 635: the Inferno Ring fireball keeps a Black gone into Quad's exit stretch). Also DONE: Track::length is the game's own point distance (3D: totalPathLength) when imported, not the 2D sum of the points (KartsNDarts' tunnel dips to z -42: 35 short, 5 segments fewer); SpiritOfTheForest.GeneratePositions skips bloonsInvulnerable segments (track_seg_inv). map_kartsndarts_druid_052_r40 MATCH (moved to pending/maptowers). DONE (2026-11-16): (1) rt 481's thorn pairs are the CollisionGrid own-cell rule (every thorn in the MOAB's cell (22,19) pairs, even 11.6 away; those in (22,20) don't); the pairs on the destroyed MOAB leave pierce and health alone (H lines are health-after / pierce-after), so 481 already matched. (2) DamageOverTime.DealDamage (VERIFIED-DECOMP @0x180fe51a0) calls Bloon.Damage with ignoreNonTargetable false: PreCheckDamageOutcome (@0x180fb5650: destroyed, or IsInvulnerable without ignoreInvulnerable, or +0x218 nonTargetable without ignoreNonTargetable -> nothing) refuses ticks on nonTargetable bloons (the Spirit's zones on the MOAB's Ceramics in the tunnel, rt 482). (3) The path point of a distance is the quick table's: entry (uint)(distance / 0.01) (Path.DistanceToPointInfo @0x180f6e0d0), so the last point at or before that entry's distance (`quick_point`, used by bloon_nontarget_at / _kind and path_seg_inv): a Green at 344.80695 is on point 141 (point 142 is at 344.80457), still nonTargetable (rt 500 / 501). (4) A refused or immune DoT tick now restores the bloon's later behaviours' lastTick like an ordinary non-degrading tick (they ticked again next frame). (5) The Spirit zones run (BloonEnter) in the tower's turn after the collision pass: copies a pop made in that pass enter the zones the same frame (rt 481: the MOAB's Ceramics have Medium at -999999999 by the frame's end; the clone's zone pass runs before collisions, so those copies now enter right after the pass). DONE rt 542 / 2743 -> MATCH (2026-11-16, maptowers 35/35, pending/maptowers_open empty): (6) DamageOverTime.OnDestroy (VERIFIED-DECOMP @0x180fe5480) runs CheckTick when its mutator goes (lastTick -999999999 first only with damageOnDestroy, exported as zone `on_destroy`, false for the Spirit zones): a zone exit deals a due tick then, in the tower's turn before the bloon moves (`Game::exit_ticks`; rt 542 the Yellow takes Far + Medium, 3 layers, and its Red steps 0.52). (7) The Spirit's Zoned.Run (enter / exit) now runs right after the collision pass (it ran before it): a bloon popped in the pass never enters (rt 2743: a Zebra that came into the Far zone with its last move is popped first, its Blues carry no DoT), and a pass's copies enter that frame (replaces (5)'s copies-only pass). DONE part: Bloon.nonTargetable is set in Bloon.Process, so a degrade's first child (the same object) keeps the parent model's flag until it moves (Bloon.cell_kind; bloon_nontarget_kind in the collision check): a MOAB's Ceramic in the tunnel (bloonsInvulnerable, not moabsInvulnerable) is still hit that frame. Probe (SimRecorder "bloonscale": BS lines, trackScale / baseScale / globalBloonScale / Radius per bloon; map dump p lines now end with moabScale): pending/maptowers_probe/map_kartsndarts_druid_052_r40_bs.rec, all scales 1, MOAB Radius 21. STILL OPEN rt 481: of the 8 thorns (BaseProjectile, radius 0) near MOAB 130, the first pops it; then the game collides (HP lines) 285, 293, 301, 309, 325 with 130 as a Ceramic / Black (309, 325 after it is destroyed: the pair still forms) at 8.65-9.45 / 7.35 from its centre, and never pairs 277 / 317 at 10.44 / 10.83: an effective reach about 10 that neither the Ceramic's radius 8 (clone: 2 hits) nor the MOAB's shape kept until the next Process (clone: 4, wrongly with 277) gives; a +2 projectile radius breaks every druid recording.
MAP TOWERS 28/28 (2026-11-16, seventh batch): + map_mesa_farm_204_r40 (farm + 2-0-5 dart), map_erosion_ace_024_r40, map_sunkencolumns_ice_204_r40 MATCH; map_kartsndarts_quincy_l10_r40 MATCH after: closest_target (BloonManager.GetClosestTarget @0x180fc9bf0, RetargetOnContact's bounce) skips nonTargetable bloons (rt 1069: Quincy's arrows find no bounce in the tunnel and fly on).
MAP TOWERS 24/24 (2026-11-16, sixth batch): + map_lotusisland_sub_204_r40, map_downstream_bucc_204_r40 (water spots: area type 1 by the first holding area plus 8 footprint points, 16-22 from the track), map_quad_sky_204_r40 MATCH; map_mesa_sky_024_r40 MATCH after: a bloon's Position.z is the path's quick-table point.z plus 20 (120 MOAB-class) (Path.DistanceToPointInfoBloon @0x180f6e030; the clone had a flat 20 / 120): an arc at a Black on Mesa's 49.3 track aims at z 69.3, which sets ArriveAtTarget's 3D timeToTake (rt 1784). import_paths.py writes map.json path "quick_z" (30 local maps have non-zero heights, put on from their mapdump dumps); Game::track_qz / track_height (Bloon.Move and spawn). STAND-IN: reverse mode drops quick_z (the forward table doesn't fit).
MAP TOWERS 20/20 (2026-11-15, fifth batch): + map_bloodypuddles_mermonkey_204_r40 MATCH; map_rake_heli_204_r40, map_candyfalls_dartling_204_r40 (Locked point on the nearest segment) MATCH after: (1) MoabShoveZone acts in its heli's turn: the shove step now also runs (once a frame) before process_bloons_before moves bloons early for a newer attack (the 2-0-4's Comanche helis made the MOAB move before the shove was given: 29 shoved frames for the game's 30, rt 875); (2) ComancheDefence's Process argument is Simulation.time (RootObject.ProcessRootObject passes it; the old note "elapsed 1, never retreat" was wrong): every activation (25 / 50 / 75%, the flags cleared each round by OnRoundStarted) restamps activationTime even with all helis out, and at activationTime + durationFrames (900) the helis retreat; made 50 past the edge they're there already and are destroyed at once (rt 2308); (3) a pass-1 AddBehaviorToBloon (e.g. Laser Shock) is never added to a copy the hit made (no M add on a copy in its pop frame in the whole recording): a copy keeps the mutator it copied with its timer (rt 1720: 42 frames left, gone by 1774, so the Black isn't popped 2 extra layers); INFERRED: a copy without it still gets it (removing that broke rt 1720). Only for DamageOverTime effects: a copied emitter (Super Glue's splat) is initialised again on the copy and the re-add stands in for that (glue_005 / glue_025 lost a splat otherwise). Exported AddBehaviorToBloon after-damage effects carry "kids" (cascadeMutators). DONE map_cornfield_beast_204_r40 (maptowers 20/20): (a) the 2-0-4's Condor (a grapple pet whose tier has an AirUnit with no pattern) logs PM lines: the harness now compares its bird (Tower.air.pos, the pet's spot during its first frame) as a plane; (b) keepPickingUpBloons' TargetCheck (@0x180dc7a30: bloon distanceTraveled >= the destination segment's max, then within range of the AirUnit) measures to a bloon newer than the bird at its frame-start spot (gyr_at; rt 2873, a Black 31.4 away after its move, 32.4 before, isn't taken at keep range 32). Tried and wrong: limiting GetDestinationPathSegment to visible / targetable segments (rt 689 broke).
MAP TOWERS 16/16 (2026-11-15, fourth batch): + map_encrypted_tack_204_r40, map_sunkencolumns_super_204_r40, map_haunted_desperado_204_r40 MATCH. DONE (quad ace, Neva-Miss): TrackTarget's new targets skip nonTargetable bloons (Targetting.GetTargets / GetGlobalBest / BloonManager.GetClosestTarget all test Bloon +0x218 and IsInvulnerable), judged as Bloon.Process left the flag: a bloon newer than the projectile at its frame-start distance (bloon_nontarget_at; rt 432, a Black at 212.885 just out of TopToBottom's stretch was still in it). The flag is set by Bloon.Process, SetPath and UpdatePositionAlongTrack; WillDamageBloon refuses a nonTargetable bloon too (not ported: no case yet). The point index is the quick table's pointIndex at (int)(distance / 0.01), the same as the last point at or before it. DONE map_quad_ace_204_r40 (maptowers 16/16): the cross-path leader (PathManager.FindGlobalBest) compares the paths' bests by their PathSegment.distanceUntilLeak (the segment each is filed on), as BloonManager.GetTargets' First bracket comparer does: rt 2534, Red 14252 popped in that frame's collision pass (Path.Process runs after the CollisionChecker), so Red 14259 on BottomtoTop segment 29 (288.74) leads Yellow 13949 on TopToBottom segment 34 (289.63) although the Yellow's own distance until leak is less. BloonManager.GetTargets (@0x180fcacc0) sorts its brackets with a comparer for First / Last / Close (TargetType statics +0x18 / +0x30 / +0x48), unsorted otherwise.
MAP TOWERS 12/12 (2026-11-15, third batch): + map_cubism_sniper_204_r40, map_highfinance_mortar_204_r40 (point on the nearest targetable segment), map_quad_druid_204_r40, map_bazaar_alch_204_r40. DONE (quad druid, Heart of Thunder bolts on a map with invulnerable entrance and exit stretches): (1) the bounce search (BloonManager.GetTargets) skips nonTargetable bloons and lists only targetable segments; (2) its brackets are unsorted, path by path in PathManager order, each path's segments entrance first (the clone sorted by distance until leak across paths; on one path both agree); (3) PathSegment.GatherPathInfoData (@0x180f6ce20) takes a segment's bloonsInvulnerable / moabsInvulnerable from DistanceToExtraPointInfoBloon at its centre, and Path.IsSegmentInRange (@0x180f6fa50) never lists a segment with both, nor a bloon-invulnerable one for cantTargetMoab (or a MOAB-invulnerable one for onlyTargetsMoab; not ported: no attack here sets it): Game::path_seg_inv, track_seg_inv, folded into path_seg_ok; (4) a bolt whose Target is nonTargetable sits on it and starts its delay (Lightning.Process sets hitTarget off after CollideBloons whatever happened), like the refused hit.
MAP TOWERS (2026-11-15, set pending/maptowers): other towers on maps with mechanics, at the dart scenarios' spots: map_kartsndarts_bomb_204_r40 (tunnel), map_workshop_boomerang_204_r40 (belts, chained paths), map_sunkencolumns_wizard_024_r40 (tower on raised terrain), map_bazaar_ninja_204_r40 (two spawners). Recorded back to back: maptowers 4/4 MATCH. Second batch: map_workshop_spike_204_r40, map_cargo_ice_204_r40, map_erosion_glue_204_r40 MATCH (maptowers 7/7). DONE (workshop spike): PathManager.GetPathSegmentsInRange (@0x180f6ba10) skips a path only when Path.isHidden (+0x21) and not isActive (+0x20), so a TrackTargetSupplier / TargetTrackOrDefault also lists an inactive path's segments (the Spike Factory's piles land on P3-Extra; pops 0, weak coverage). import_paths.py now writes map.json path "hidden" (put on the 6 local maps with hidden paths from their mapdump dumps); Game::idle_segs / visible_points (the bloon targeting's own segment lists still have only active paths: no bloons on the others). DONE map_kartsndarts_engineer_204_r40 (maptowers 8/8): the First / Last leader (Path.Process's best, PathManager.FindGlobalBest) is worked out from the bloons' frame-start distances (path_leads uses prev_dist): Path.Process runs near the top of Simulation.process. SimRecorder probe "proclist_from" / "proclist_to" (recorded frames) writes PR lines (Simulation.process in order: index, type, id, destroyed); pending/maptowers_probe/map_kartsndarts_engineer_204_r40_pr.rec shows CollisionChecker, Removeables, PathManager, Spawner, ..., then towers / weapons / bloons / projectiles in creation order (Sentry 2606 after Black 2259), so at rt 2833 the Sentry acts after 2259 moved past Green 2015 and still takes 2015, the leader as the frame began. DONE (sunkencolumns wizard_024): NecromancerZone.OnBloonDegrade (@0x180d4c220) skips a degrade only when the graveyard manager's last (bloon Id +0x14, layerId +0x170) is the same, so a bloon degraded twice in one frame gathers twice (rt 1599: Yellow 1038 to Green to Red; Game::grave_last); the first child stays subscribed (the object's delegate). This replaces HYPOTHESIS P-GRAVESUB (a heard degrade used the subscription up). Note: SimRecorder logs BufferedRandom.Next(max) as R m lines (the graveyard pick, the undead's path draw): scratchpad rngx-style aligners must include them.
MAPS 56/56 (2026-11-15): + CoveredGarden, GlacialTrail, LastResort, LostCrevasse. DONE CoveredGarden: CycleAreasAction ported (PerformAction @0x180f7b680; index = GetCurrentRound / roundsPerRotate; with invert area (k - index) % n for k = 0 destroyed, the rest made: INFERRED order from the recording, round 40 without WindowUpperLeft, round 41 without WindowLowerLeft; at a round's end GetCurrentRound is already the next round's index). AfterRoundTrigger.OnRoundSet (@0x180f7a500) now re-checks TriggerCond(1) when the round is set (logic_round_set: the compare harness and set_round; RotateArea turns at once there, Geared). Map.GetTerrainHeight counts unplaceable areas for the tower's z (probe RT lines: z 200 in WindowLowerLeft, 0 once it's destroyed). CoveredGarden's map.json got area ids (two BushesUnplaceable told apart by position). DONE KartsNDarts (pending/maps/map_kartsndarts_dart_205_r40 MATCH; probe maps_probe/*_seg): the tunnel's points 276.6-345.8 have PointInfo.bloonsInvulnerable (map.json path invuln / moab_invuln, 9 maps; Game::track_inv). Bloon.Process sets nonTargetable (Bloon +0x218) from DistanceToExtraPointInfoBloon @0x180f6dc40: point i AND point i+1 flagged (bloon_nontarget), MOAB-class from moabsInvulnerable. A nonTargetable bloon is skipped by targeting (the 2-0-5 drops its Ceramic at rt 428, retargets at 437) and by Projectile.IsCollisionValid (@0x180cac350) unless ProjectileModel.ignoreNonTargetable (+0x78, exported as ignore_nontarget): darts touching a Ceramic in the tunnel do no damage and spend no pierce (rt 438).
MAPS 51/52 (2026-11-15): + AnotherBrick, Balance, Cracked, Ravine, Blons, BloodyPuddles, Carved, Infernal, CandyFalls, FiringRange, FrozenOver (recorded back to back: the owner wants no pauses). DONE Balance: Spawner.StartRound (@0x180f753e0) resets the spawn junction and PathManager.Reset (@0x180f6c840) every path's entry / exit Splitter.nextPathIndex to 0 each round (Game::routs cleared in start_round). OPEN CoveredGarden: 60 projectile position frames differ (bloons exact).
MAP TOWERS 88/88 (2026-11-17): + map_lotusisland_bucc_052, map_cracked_desperado_420, map_spillway_boomerang_420 (_r40) MATCH first time; map_haunted_beast_240_r40 MATCH after: (1) RandomPosition's water spots use Map.CanPlace's area rules as land does (`area_clear(p, r, kind)`: the point's area a placeable type, unplaceable areas 0..5 above not crossing the 0.75 x radius circle, an edge crossing needing another placeable area): the Piranha's spawner skipped (14.46, 6.61); (2) SingleEmmisionTowardsTarget aims at Target.Position = the bloon's Position + the Target's circle offset (`emit_target_off`); (3) ArriveAtTarget.Process (VERIFIED-DECOMP @0x180c870f0) keepUpdatingTargetPos (targetPos = Target.Position each Process while valid), rotateToTarget (RotateToTarget @0x180c87720: AngleBetween within maxTurnAngle), positionAboveMoabTypes (z 181 boss / 121 MOAB): exported (`arrive.keep_update / rotate / max_turn / above_moab`, bloon `isBoss`); a shot following a bloon older than itself is placed (and arrives / expires) after the bloons move (`Game::arrive_follow`, `follow_expire`), as the process list has it; (4) CreateProjectileOnExhaustFraction collideOnSubProjectile (CheckFraction @0x180ca3500): each new projectile CollideBloon's the shot's still-valid Target at once (`Exhaust.collide_sub`: line_hits + instant pass with pop_after_move). MAP TOWERS 83/83 (2026-11-17): + map_kartsndarts_village_230_r40 (Village buffing a 2-0-5 Dart) MATCH first time; map_darkpath_super_302_r40 MATCH after: a map blocker circle outside the 40 x 33 collision grid is in no bucket (the clone clamped it into the edge row: CliffNonPlace2's r 31.95 circle at row 34 killed a shot at rt 956 that the game's flies on until its age ends it at rt 972). DONE (2026-11-17): map_coveredgarden_quincy_l15_r40 MATCH (re-recorded; maptowers 84/84). It was a recorder artifact, not a game rule: the game's InputManager.CreateTowerAt refuses Quincy at (-18, 48) (log: 'placed Quincy at -18,48: False'), so SimRecorder forced it with TowerManager.CreateTower at (x, y, 0): Position.z 0, areaPlacedOn -1 (probe pending/maptowers_probe/map_coveredgarden_quincy_l01_r40_az with the new read-only `areaprobe` flag: AC / AZ / ACP lines for Map.CreateArea, FindAndDestroyTowersIfInInvalidLocations and Map.CanPlace with a tower). SimRecorder now writes `# forced k` and the harness gives that tower `Tower.z_fixed` 0 (`Game::stand_z` for a tower's height). Recordings made before 2026-11-17 08:00 lack the marker: a forced tower on raised ground needs re-recording. Still not modelled (no recording needs it yet): Map.FindAndDestroyTowersIfInInvalidLocations / Map.CanPlace when areas are made mid-game (sells towers CanPlace refuses unless TowerModel.ignoreAreaChanges; else a new area sets areaPlacedOn and Position.z = height + renderHeightOffset). MAP TOWERS 81/81 (2026-11-17): + map_peninsula_bucc_420_r40 MATCH first time (2703 pops), map_workshop_village_420_r40 MATCH (weak: the 4-2-0's ballista never finds a target at (100, 62); a Village buffing a neighbour still wants a map recording). MAP TOWERS 79/79 (2026-11-17): map_peninsula_mermonkey_204_r40 MATCH (moved to pending/maptowers; maptowers_open is empty). Last fix: a nested pop's final list (two layers at once) makes the game's new objects at their final distances, so a tranced copy there takes originalBloonPos from its final spot (rt 3375: a tranced Zebra's three Pink copies). History, oldest first: MAP TOWERS 77/77 (2026-11-17): + map_quietstreet_farm_204, map_scrapyard_desperado_204 MATCH. Then map_peninsula_mermonkey_204_r40, first difference went 487 -> 1705 -> 1740 -> 1905 -> 1935 -> 3139 -> 3375 -> MATCH after: water_at is Map.GetAreaAtPoint's area (Peninsula's BaseArea is water: no water range on land); the Trance Totem goes on the Mermonkey's spot with no placement test; a Trance outlasts its layer count on children; tranced children are made at the parent's orbit spot, a collision-pass copy holding its first step (TranceState.new), and the final spacing pass leaves them there; a tranced bloon's first trance step clears unplaced / fresh. DONE (2026-11-17, rt 1704 -> 1740): Path.Process (VERIFIED-DECOMP @0x180f6fe60) files a bloon on a segment only while offTrackCount (+0x224) is 0, else sets hasOfftrackBloons; GetClosestTarget (@0x180fc9bf0), when no segment gives one and the map has off-track bloons, walks BloonGrid.GetInRange(q, distance, margin 40) for the first off-track, live, targetable one passing the filter with Map.IsTargetLineClear (closest_target and the seeker's twin skip tranced bloons in the segment pass, then that grid pass). DONE (rt 1740 -> 1905): RefreshPierce.Process (VERIFIED-DECOMP @0x180cd54b0) refreshes once lastRefresh (creation time, then the refresh time) + intervalFrames <= now; intervalFrames = Math.Round(interval x 60) (ctor @0x1811f93d0), x Tower.GetTotalRateModifier (@0x180c0ef90: first WeaponModel rate mutated / GameModel's) truncated when isBuffedByRate (exported `refresh_pierce_rate`: Druid, Mermonkey). The 2-0-4 totem's 0.234 s is 14 frames, the clone waited 15 (a float counter to 14.04). DONE (rt 1905 -> 1935): Projectile.IsCollisionValid (VERIFIED-DECOMP @0x180c8d840) with canCollisionBeBlockedByMapLos calls Map.IsTargetLineClear from the projectile's Vector3 Position, so only blockers taller than its z count (a TridentAOE made at z 51 on a tranced Black hits past the 40-high Blocking area); the clone passed z 0. DONE (rt 1935 -> 2223): MermonkeyTrance.Initialise (VERIFIED-DISASM @0x180fbecb0; the decompiler drops it as unreachable, the stores are at @0x180fbedf5) sets elapsed 0, offTrackCount + 1, enteredOrbit 0, isInSequence 1, sequenceEndedAt 0, rotation 0, towerToOrbit null and originalBloonPos = Path.DistanceToPointInfoBloon(the bloon's own distance).point; PostDegrade copies the parent's state except originalBloonPos, so a copy returns to its own track point (Blue 608, made at 322.0525, stops within a step of it; the clone gave copies the parent's `orig`). DONE (rt 2223 -> 3139 / 3385): the trance step cleared a copy's first-step hold (unplaced / fresh) even with the Trance only cooling down (back on the track): now only in sequence (Yellow 1511, a copy of a cooling-down Black, holds its first frame as every copy does). DONE (rt 3139 -> 3375): an attack's off-track pick among tranced bloons in one grid cell goes by Path.bloonsList order (the grid fill's), not creation order (rt 3133: tranced Zebras 2472 / 2307 in cell (2, 1) from the Mermonkey, the newer 2472 is ahead in the list and taken). Tested and rejected: the fill's cell (cell_pos) for tranced bloons breaks mermonkey_003 rt 969 (its rt 963 pick needs the cell at the pre-move position). DONE (rt 3375 -> MATCH): see the line's start. SimRecorder has an `SG path segment id:dist,...` probe (frames proclist_from..proclist_to; not recorded yet). Earlier, rt 1704: the trident's RetargetOnContact (BloonManager.GetClosestTarget @0x180fc9bf0: path segments within reach, nearest first, their bloons) takes tranced Black 495 (dist 326.0, seg 46, 66.5 from the trident) over Blue 463 (seg 47, 59.5); so the game files a tranced bloon on a segment other than (int)(distance / 7): probe which (Path.AddBloon / Path.Process for off-track bloons). map_winterpark_beast_204_r40 MATCH (maptowers 78/78; the _gy probe re-recording in pending/maptowers_probe matches too) after: the Condor's idle move waits a frame within snapDistance of its hovered tower (UpdateMovement checks against the Target(hoveredTower)'s position); bird_dest_segment takes targetable segments only (no line of sight); and the snatch's distance test reads the bloon as the bird's Process sees it: PR lines (proclist_from / proclist_to) show the pet tower made after that frame's Spawner emissions (beast_001: Bloon 428, then Tower 436, GyrfalconPattern 451; WinterPark: GyrfalconPattern 573 before Bloon 588), so a bloon listed after the bird hasn't moved yet (prev_dist), one before it has (Tower.cseq, set as fly_birds first initialises the pet).
MAP TOWERS 75/75 (2026-11-17): + map_tinkerton_super_204, map_thecabin_ninja_204, map_underground_glue_204, map_patspond_bomb_204 (_r40) MATCH first time.
MAP TOWERS 71/71 (2026-11-17): + map_ascent_dartling_204_r40 (re-recorded with a Locked point: a Dartling scenario without one follows the real mouse, IN lines), map_winterpark_ace_204_r40, map_streambed_druid_204_r40 MATCH first time; map_skulltweak_heli_204_r40 MATCH after: ComancheDefence.Process (@0x180d0bdf0) retreats the helis once activationTime + durationFrames <= time whatever the activated flags (round 41's start cleared them; the heli made at rt 726 goes at 1625), and its re-arm on activationTime + cooldownFrames is sandbox only (Simulation +0x2d0 is sandbox; recording map_rake_heli_204_r40 has none at 2909).
MAP TOWERS 67/67 (2026-11-17): + map_shipcapture_engineer_204, map_mushroomgrotto_spike_204, map_midnightmansion_sniper_204, map_darkdungeons_tack_204, map_sanctuary_ice_204, map_sulfursprings_bomb_204, map_tinkerton_wizard_204 (all _r40) MATCH first time; map_threeminesaround_alch_204_r40 MATCH after: Bloon.Move sets the whole Position, so a bloon's z (height) is the track height at its new distance, set in move_bloon_track where its position is (the update at the start of the move had it one frame stale: rt 449, a MOAB at 217.7077 on z 121.842, not 121.897; the potion's ArriveAtTarget eased over the 3D distance to it). A wind carry or a trance keeps its own z (they return before the track move).
TIER-5 MAPS (2026-11-28, pending/t5_maps: each tower at 5-0-0 on another map, CHIMPS r40): 24/25 on the first compare. OPEN: map_infernal_super_500_r40 rt 974, positions only (18 frames): the True Sun God's main attack aims at Black 2750's spot after that frame's move ((-133.83, -87.37) game) where the clone takes its spot before it ((-134.28, -88.19)); its sub-towers 721 / 746 at 973 aimed at the earlier one in both: the tower's process place relative to that bloon.
KNOWLEDGE MAP TOWERS (2026-11-28, pending/mk_maptowers: one maptowers scenario per tower with all knowledge): 22/26 first compare. map_rake_heli_204_mk 3052 -> 599 bloon frames: ComancheDefence minis now take the parent's target type (P-MINIMODE; a Lock parent leaves them locked at their made-at spot), Retreat locks them at their made-at spot with canMoveOutsideScreen and HasRetreated destroys them within 5 (VERIFIED-DECOMP). OPEN there: rt 2253, the first retreat step: the game's mini held at the edge keeps its velocity (-49.36 in y) and steps from it, the clone's is larger (its stored velocity while clamped). Open too: map_bazaar_alch_204_mk / map_bazaar_ninja_204_mk (a projectile from rt 1 / 6: on Bazaar in Standard mode the game makes 8 synced draws before the first logged one (the clone's draw sequence fits the game's first shuffle from index 8; pending/_test/map_bazaar_ninja_204_std, Standard without knowledge, the same; CHIMPS none, Tutorial Standard none). SimRecorder logs draws only once InGame's Simulation exists, so these are during map setup; suspect Bazaar's four Palm Trees removables (2 each?) in Standard (Removeable.Initialise @0x180f70fa0 draws nothing; look at Map.Initialise / SetActiveRemovables / the props), or log BufferedRandom draws from Simulation creation on), map_geared_spike_204_mk (rt 1199, a pile 0.04 off).
HERO MAPS (2026-11-28, pending/hero_maps: each hero at level 10 on another map, ability at 400; gen_map_scenarios.py --tower --level --radius 10 --tag): 10/17 after the Bloon Trojan fix (map_encrypted_benjamin: random-target candidates by segment across paths). OPEN: map_cargo_silas (rt 481: Frostbite's DetonateEffect on the MOAB takes Silas:Regular:Freeze in the clone (MOAB back to full speed), the game keeps it slowed: which "Freeze"-keyed mutator Detonate picks (Ice:Regular:Freeze is there too) or what the game slows it by after; 2026-11-28: DetonateEffect.Collide (VERIFIED-DECOMP @0x180cb8d70) is Mutable.GetTimedMutatorByKey(tag) per tag, Damage(dps x timeLeft / 60), RemoveMutator; HP after (110) matches, so both sides took the 100-frame Silas:Regular:Freeze: the game's MOAB is then frozen again by something applied after the detonation that hit (collision order of the freeze vs the detonate), the clone's isn't); map_blons_dand (rt 1620: the transformed DanD's First throw (the 20th, the alternate StompProjectile, radius 34.5, pushes bloons back 20) goes to Yellow 1535 at 117.20 in the game; the clone's First takes Zebra 1687 at 136.89 (-99.86, -79.72 game), in its visible segments (0, 15..21), as the game's own B lines place it there at 1619: why the game's First passes it over (camo? its segment?) is open); map_winterpark_corvus (rt 2249: the Spirit, MainProjectile hovering at the map's bottom edge (9.0 / 9.2, -116), heads right in the game, left in the clone: the Spirit target family); map_middleoftheroad_obyn (rt 1269: shot 239 kills MOAB 231 (H health 126), then the Wall of Trees (Collidable, damage 9999999, distribute, pierce 9999999) hits it at health 0 and its four Ceramics never show; the clone keeps them whole (MOAB distributeDamageToChildren false cuts the overflow): read Bloon.Damage / RecieveDamage for a bloon already at 0 health this frame; 2026-11-28: Bloon.Damage (@0x180fb10e0) queues into pendingDamageTasks (+0x238) while isDamaging (+0x240), run by ExecuteDamageTask later; PreCheckDamageOutcome (@0x180fb5650) refuses only a destroyed bloon (+0x21), so a MOAB at 0 health not yet destroyed still takes the Wall's 9999999: the clone has no pendingDamageTasks queue; model that order next); map_ravine_obyn FIXED 2026-11-28 (Brambles takes the next point of its own twice-shuffled TrackTargetSupplier list, not the segment nearest the leak; the Totem's onlyTargetPathsWithBloons: no throw while bloons are out but none on a path it sees, P-PATHSBLOONS); map_alpinerun_adora (rt 623, 12 bloon frames: Adora's shot 1311 (made 622, pierce 7) hits 926, 991, 88, 744, 983, 975 in the game; the clone's takes Black 753 (512.68, not hit in the game) among them: a collision candidate / order difference), map_erosion_corvus (rt 1142, the corvus_l10 family: Corvus at (0, 0) after Spirit Walk, a Haunt pick), map_fourcircles_etienne (the drone family), map_geared_churchill (#5 802 vs 862; 2026-11-28: the clone's Churchill turns with GearArea 1186 (to (-11.9, -65.2) game frame by rt 801) while the game's W lines keep him at (-36, -58) all run and the recording has no OM lines; he is inside that gear both as caught up and unturned, so why the game's Map.RotateArea leaves him (areaTowers / AreaPlacedOn for a hero or his footprint?) is open; the 4-unit 'offset' noted before was a misreading of the table, the clone's bloon spots are the game's; Tower areas are now registered at creation (Game::area_of, Map.areaTowers), no change in maptowers / maps / engineer), map_quad_dand 2318 -> 4 bloon frames (2026-11-28: SingleEmissionAtTrackExit on Map.GetTrackEndPoints' paths (no PathBoss), and CreateProjectileOnAbilityActivate.IsActive while its projectiles live, so a pre-leak Magic Barrier waits for the forced one's barriers; left: rt 2685, a Red the 2122 barrier pushes 13.9 less in the clone) not looked at further.
MAPS 82/82 (2026-11-16): every map with a dump has a 2-0-5 Dart scenario (Logs has its own set): + SkullTweak, SpiceIslands, Streambed, SulfurSprings, TheCabin, ThreeMinesAround, Tinkerton, Underground, WaterPark, WinterPark, all MATCH first time. AncientPortal and MuddyPuddles re-spotted with gen_map_scenarios.py --near (their first recordings' bloon positions; old ones in pending/maps_old): both MATCH with real hits now. Next: other towers on the newer maps (maptowers), starting with maps with mechanics (ShipCapture, MidnightMansion, MushroomGrotto, DarkDungeons, Sanctuary).
MAPS 72/72 (2026-11-16): + PartyParade, PatsPond, Peninsula, ProtectTheYacht, QuietStreet, Sanctuary, Scrapyard MATCH first time; ShipCapture MATCH after: ShipCaptureController ported (map.json logic.ship_capture from export_map_mechanics.py: each side's paths; ShipCaptureControllerModel.GetLeft/RightShipStatus @0x181131a10 / @0x181131a20 by round index; OnRoundSet / OnRoundStart -> UpdateActivePaths @0x180f8f010: a side's paths active iff its ship is docked, on a state change), with path deactivation (Action Path active=false: LogicState.inactive, the spawn route and spawn tracks skip them; bloons on them carry on); and Game::leak_dist uses maximumDistanceUntilLeak (until_leak) only for a path with an exit router (PathSegment ctor @0x180f6d050), else leakDist (ShipCapture's untilLeak is float.MaxValue: First tied every path). Remaining maps without scenarios: SkullTweak SpiceIslands Streambed SulfurSprings TheCabin ThreeMinesAround Tinkerton Underground WaterPark WinterPark.
MAPS 64/64 (2026-11-16): + AncientPortal (pops nothing: weak), Ascent, DarkDungeons, LuminousCove, MuddyPuddles (pops nothing: weak), OffTheCoast MATCH first time; MidnightMansion MATCH after: Path.speed_mult takes its segment from the quick table (quick_point), so just past a point t runs over 1 (rt 81: a MOAB 0.0026 past the 10x -> 1x point steps at x 0.999825), and its map.json logic was stale (re-exported: the CycleAreasAction event that swaps the magic-fire blocker pairs every 2 rounds; SimRecorder AA lines, a new per-frame area-change probe, show the swap at the round change, rt 819). MushroomGrotto MATCH after: EnablePathTargetZoneAction (EnablePathTargetZone @0x180f7c900) ported: the dark track (PointInfo.disablePathTargeting everywhere) is targetable on the segments within an enabled zone's range of its object; enableOnInit zones at the start (map.json logic.target_zones, action EnableTargetZone; export_map_mechanics.py). A scratch re-export of every map's mechanics changed no other events. Remaining maps without scenarios (21): OffTheCoast done; PartyParade PatsPond Peninsula ProtectTheYacht QuietStreet Sanctuary Scrapyard ShipCapture SkullTweak SpiceIslands Streambed SulfurSprings TheCabin ThreeMinesAround Tinkerton Underground WaterPark WinterPark (each: import_paths.py, gen_map_scenarios.py, record).
MAPS 40/40 (2026-11-15): Erosion DONE. RotateToTarget.ApplyRotation (@0x180dd7930) aims from the tower's Position through Vector3.ToDisplaySpace (display y + 10, or the throw-marker height), then ToSimulationSpace: in f32, y' = (y + z / tan60) - (z + 10) / tan60, which rounds differently from y - 10 / tan60 once z isn't 0 (aim_origin_y; probe pending/maps_probe/map_erosion_dart_205_r40_sr: RT lines show the tower at z 10, target (51.395832, 56.187622, 128.2) -> -115.85982). Used at the main aim sites, the ability turn and rotate_always; GetOrigin (offset_rot) sites unchanged. Next: more maps (about one batch of 4 an hour), the 7 maps without dumps, other towers on raised maps.
MAPS 39/40 (2026-11-15): + FloodedValley (pops nothing: weak), SunkenColumns. DONE SunkenColumns: a tower's Position.z is Map.GetTerrainHeight where it stands (InputManager.QueryPlacementPosition @0x180f83240: the first active area holding it, unplaceable / type 5 skipped, height + renderHeightOffset); lines of sight start at that z (Attack.GetPathSegmentsInRange @0x180dad8f0; Map.IsTargetLineClear skips areas no taller) and so do its shots (tower_height). Game::terrain_z, Area.render_offset. STAND-IN: the origin's entity height term (vtable 0x228) taken as 0; z from where the tower is now. OPEN Erosion (new spot (134, 102), pops 2015; old recording pending/maps_old/map_erosion_dart_205_r40_spot2.rec): rt 582 a projectile's y is 95.56948 for the game's 95.56949 (1 ulp; bloons stay exact), 51 position frames. The tower's rotation is already an ulp off (-115.85983 for -115.85982) aiming at MOAB 131 (z 128.2 on Erosion's raised path); the same 1 ulp before the terrain-z change. Ruled out: adding the tower's terrain z (10) to the aim lift (DISPLAY_TOWER_HEIGHT) throws everything off, so the lift stays 10. Next suspect: the MOAB circle offset (kind_rot / mrot) on a path with z, or the target point CanHitMoab picks.
MAPS 38/38 (2026-11-15): Geared DONE (back in pending/maps). RotateAreaAction ported (map_logic.rs Action::RotateArea, logic_spin / logic_turn_area): Initialise rotationPerFrame = rotation / duration x 1/60 (the model's radians run the other way), durationFrames = duration x 60; PerformAction queues the next frame; Process turns the area by (spins running) x rotationPerFrame until durationFrames pass; Map.RotateArea turns the outline / holes about AreaModel.pivotPoint and each tower on it (Vector2.RotateAroundPoint by -angle, f32 sin / cos; RotateTower adds the angle to its rotation). Exported by export_map_mechanics.py (RotateArea with the pivotPoint object's world position, world_pos); Geared's map.json got its area ids by name so its logic exports. STAND-IN: the start-round catch-up (GotoPostAction with the trigger count) turns the areas only; the game's round-40 start state disagrees with a plain count (tower +90 deg, outline 225 deg), so the compare harness places a tower where the game's first W line has it on maps whose logic turns areas (logic_turns_areas). Not modelled: pets / grounded air units / tower-made areas turning.
MAPS 37/37 (2026-11-15, Geared moved to pending/maps_open): + MiddleOfTheRoad, Encrypted. CAUTION: the real game froze during FloodedValley (the ~19th launch in ~70 min, batches of 4 with 90 s pauses): batch stopped, game closed. Not yet recorded: FloodedValley, SunkenColumns (scenarios exist). Keep to about one batch of 4 per hour. Stopping a batch's background task leaves record.sh running (it relaunches the game): kill it too.
MAPS 35/36 (2026-11-15): + SpaPits, Chutes, AdorasTemple. OPEN Geared (pending/maps_open/map_geared_dart_205_r40, out of the maps set): MapEvent 1199 (AfterRound 1, everyNthRound 1, repeating) runs RotateAreaAction 1197 (area 1186, 45 deg over 4 s) and 1200 (area 1204, 108 deg); a tower on a gear turns with it (the game's W position moves from rt 803: (86.75, 10.75) on; the scenario asked for (-8, -68), so the start-round catch-up / StartMap already moved it). The clone has no Geared logic at all (map.json has no "logic": export_map_mechanics.py's areas didn't line up) and no area / tower rotation. Needs: RotateAreaAction (decompile), the catch-up rotations, towers on rotating areas, then re-check. Use a different map for coverage meanwhile. Decompiles in research/dumps/decomp/RotateAreaAction/: PerformAction @0x180f8d600 (pushes round+1 onto spinList, adds the Process once), Process @0x180f8d720 (per frame; a spin ends after durationFrames), RotateAreaBy @0x180f8db70, GotoPostAction @0x180f8d190 (catch-up: Map.RotateArea(area, n x rotation - currRotation) then the models); still to read: Map.RotateArea / RotateAreaAroundPivot (towers, paths, blockers on the area).
MAPS 32/32 (2026-11-15): Workshop DONE: First across chained paths counts from Path.maximumDistanceUntilLeak (the exit path's leakDist, else totalPathLength + the exit router's paths'; PathSegment ctor @0x180f6d050 sets distanceUntilLeak = it - the centre). Imported from the dump as map.json path "until_leak" (import_paths.py; all 83 maps patched), Game::track_until; leak_dist and seg_until_leak (was HYPOTHESIS P-SEGLEAK: length - centre) use it. Next: more maps in batches of 4 (left without a recording: run gen_map_scenarios.py on the remaining mapdump maps), and the 7 maps without dumps.
MAPS 31/32 (2026-11-15): + Spillway, SunsetGulch, BloonariusPrime. DONE BloonariusPrime: import_paths.py matched dumped paths by nearest first point and swapped PathStandard / PathBoss (same start; also SpaPits' PathBeginner / PathE): it now matches by name first (dump names can hold spaces: Quarry's "PathStandard 1"; read up to "active="); both maps re-imported. DONE (part) Workshop: MapMods.bloonSpeed 1.5 -> Map.mapWideBloonSpeed (+0xc0), a factor of Bloon.get_TotalSpeedFrames (@0x180fb8c20; the clone had 1): map.json "bloon_speed" (export_map_mechanics.py; only Workshop has MapMods), Game::map_speed in the move, knockback redo, pop children's first step and bird release. And every path's Path.spawnDistance / leakDistance now come from the dump (import_paths.py "spawn" / "leak", -1 = none; all 83 local maps patched; MapPath.spawn / leak; dropped in reverse mode): Workshop's PathStart crossing gave 71.06 for the game's 71.07. OPEN Workshop rt 1727-1728: the game's 2-0-5 fires at rt 1727 aiming down-right (projectiles at (101.5, 54.4) / (104.1, 56.0) at 1728), the clone fires at 1728 at Zebra 1524 (440, x 57.97); all the Zebras are on the belts at y = -1. Check which bloon / path segment the game targets (First across Workshop's 15 chained paths: untilLeak per path?).
MAPS 29/29 (2026-11-15): + Erosion re-recorded at (102, -48) (still pops nothing: round 40's bloons don't pass it; weak coverage), OneTwoTree, Cargo, Quarry. DONE Cargo / Quarry: a path the map logic turns on (Path action: Cargo's PathSpecial, Quarry's PathMoab, by AfterRound 39 or PreBloonSpawn Moabs) got only its Track; track_ends / track_segs / track_rot / track_seg_ok now get its entries too (Game::path_ends / path_seg_ok), so its bloons are held at its spawnDistance - radius x 1.25 like any path's (the MOAB at 106.24 = 132.49 - 26.25). gen_map_scenarios.py also falls back to 30-40 from the track (Spillway's wide channel). Next batch recording: Spillway, BloonariusPrime, SunsetGulch, Workshop.
MAPS 25/25 (2026-11-15): + Tutorial, Hedge, EndOfTheRoad, TownCentre (one batch of 4, 90 s apart: no NK trouble). DONE Erosion's refusal: AfterRoundTrigger.triggerOnceIfRoundMissed (TriggerCond @0x180f7a5b0, CheckIfTriggered @0x180f79f20: TriggerCond(0) || TriggerCond(1) at the start, then the trigger count; with the flag, a round index past `round` fires once and sets hasTriggeredFromRoundSkip, after which a count of 0 always fires). The clone's catch-up only fired on the exact round, so a round-40 start kept Erosion's round-18 / 36 land (LandArea 4067 under the refused (-44, 78)). Exported as AfterRound "missed" (export_map_mechanics.py; the 8 local maps with such triggers patched from mechanics.json: erosion, onetwotree, cargo, quarry, polyphemus, bloonariusprime, sunsetgulch, workshop). gen_map_scenarios.py applies AfterRound area actions fired by the start round before picking a spot (Erosion now (102, -48) on LandArea (4); old recording in pending/maps_old). Next batch recording: Erosion, OneTwoTree, Cargo, Quarry.
MAPS 21/21 (2026-11-15): + DarkPath, Downstream, Polyphemus, LotusIsland, Erosion. gen_map_scenarios.py now judges a spot by the FIRST area holding it (Map.areas order; BaseArea last is the fallback, water on Polyphemus) and 8 footprint points, widening to 12-30 from the track when 16-22 finds nothing. OPEN Erosion: the first spot (-44, 78) on a LandArea the game refused (no W lines; INFERRED: that land has eroded by round 40 via map logic), the clone placed it anyway; the scenario now uses (144, -48) on LandArea (5), which pops nothing (weak coverage). Model the erosion events / placement validity, then re-record a spot in range.
MAPS 16/16 (2026-11-15): + Mesa, HighFinance, Rake, Bazaar. Bazaar has two PathSpawners on one object; GetComponentInChildren takes the first (AlternateRoundSplitter: round 40 on Path2, 41 on Path1), export_map_mechanics.py took the last (fixed; only Bazaar has two). That exporter also wiped map.json "logic" when areas weren't in scene order (they are now in Map.areas order): it now accepts areas whose ids match (Bazaar's logic restored). CAUTION: re-running export_map_mechanics.py on other maps was safe only after that fix.
MAP COVERAGE (2026-11-15): tools/mod/gen_map_scenarios.py <mapdump dir> <Map> ... writes map_<key>_dart_205_r40.json (a land spot 16-22 from the track, 6 clear of track / water / unplaceable areas, nearest the path's middle). ParkPath, AlpineRun, Resort, Skates recorded: maps 7/7 MATCH. Spillway: no spot found (check its area types). Next: more maps in batches of 4-5 (each launch logs in to NK), then other towers on maps.
DONE (2026-11-15): 83 maps have the game's own paths / quick tables / area outlines and order imported
(tools/mod/scenarios/mapdump/mapdump_<key>.json, 60-frame runs, dumps in research/dumps/recordings/pending/mapdump;
then import_paths.py <Map>.map <key> for each). LEFT (their dump runs failed: no mode screen): -ouch (its map id
isn't the key; try "#ouch"), castlerevenge, darkcastle, enchantedglade, springspring, trickytracks, xfactor
(probably locked / special maps in this profile). A failed run leaves the game waiting on the menu: close it.
CAUTION: that ~85-launch batch left the real game stuck on its title screen (each launch logs in to NK): record in
small batches with pauses, no retry loops.
Next: the next hero / tower if the shop gains one; otherwise more crosspath coverage (e.g. Quincy with
other towers' MOAB-class targets on curves, where this shared offset matters most).

## 58.0 hero_levels open items (2026-12-02)

- OPEN dand_l01_r20 (58.0, hero_levels; bloons and positions exact, 280 state frames): DanD placed at level 1 shoots
  pierce 4; after the XP level-up to 2 (HX 874: +420, 0 -> 163, levelsGainedThisRound 1, at the round-19 end) every
  shot is pierce 6 (first 645 at frame 911) to the end. Level 2's data is 5 (only change from level 1: 4 -> 5), and
  dand_l02_r20 (placed at 2) shoots 5, also after its XP level-up to 3 (HX 2642) - level 3 is 5 too. So an XP 1 -> 2
  level-up gives one more than the level's model; looks like the level's pierce delta counted twice (2 -> 3: delta 0).
  No knowledge, no M/mutator line, no other hero's l01 shows it. Next: decompile Hero.UpgradeToLevel / Tower.UpgradeTo
  in 58 for DanD's path (ApplyModModel "DanDMonkeUpgrades"?) or record dand_l01 to level 3 to see 6 -> 5 or 6.
- OPEN etienne_l15..l19 (58.0): position-only diff on a zero-lifespan UAVSpawner "Projectile" left at a stale spot
  (z -3.6, the ability-1 UCAV eject) and tower id 392 vs 393 - probably a pooled-object / recorder artefact; check
  the XO/PO pool lines for that projectile before changing the sim.
- OPEN brickell_l11_r60 (58.0; first position diff rt 1951, MOAB health 2772): the SeaMineThrowing at 1950
  leaves from the turret's eject rotated by the game's -55.69 (clone: still -71.36). The game's base
  (ChurchillBaseRotation), paused at -71.36 since rt 1664, turns at 1906 (pause 240 over) to the pistol
  throw's aim -55.69 from rt 1784, though that throw's 2 s ignoreParentRotation window ended at 1904. The
  clone reads the base's own angle past the window (P-ROT comment, brickell_l03 rt 1107). Mine targets
  are a fixed 9-spot cycle and the synced draws (RandomRate) match exactly - only the eject rotation
  differs. Decomp: RotateToTargetAttackOffset.Process @0x180ddb390 only clears ignoreParentRotation past
  stopIgnoringRotationAt; TransformBehavior.UpdatePositionFromParent @0x181371d20 sets rotation =
  parent + parentRotationOffset. FAILED P-STALEAIM (keep the aim until the base moves after the window):
  brickell set 3/3 -> 1/3, 13 Brickell hero_levels recordings newly differ, l11 still differs; reverted.
  Next: when UpdatePositionFromParent actually runs (who calls it; per frame or on parent change), and
  where parentRotationOffset is set for the pistol's transform.
- READ 2026-12-04 brickell_l11_r60 rt 1951 (58.0 recordings only; decompile 58.0 @0x1810366f0 / 0x181110d20 /
  0x181371d20 / 0x18137ef90 / 0x181028fe0): what feeds the base and who turns the pistol transform.
  1. ChurchillBaseRotation.display (+0x80, set in Attatched @0x1810363c0) is the DisplayBehavior of the LAST attack
     of the tower whose attackModel name matches the two literals "AttackModel_Attack_" / "Attack_"
     (tools/il2cpp/literal.py). Brickell's attacks are "AttackModel_Attack_" (pistol) and
     "AttackModel_AttackSeaMine_" (mines): only the pistol matches, so the base never follows the mine attack
     (the "mine attack's aim" in the l11 note near line 33 above is wrong; it is the pistol throw's aim, as the clone has it).
  2. The base reads display.node.rotation (+0x60 -> +0x58 -> float). DisplayBehavior.UpdatedModel (@0x181028fe0
     lines 54-71) sets node.rotation = transformBehavior.rotation (the SAME Float object, +0x60) and node.position =
     transform.position, so the base reads the pistol attack's own TransformBehavior.rotation directly; Tower.Rotation is
     tower.Transform.rotation (FUN_182acde70 / 182ace060: +0xa0 -> +0x60 -> +0x10). DisplayBehavior.Process only copies the position.
  3. TransformBehavior.UpdatePositionFromParent (@0x181371d20) is a per-frame process (SetParent @0x18137ef90:
     add_process(updatePositionFromParent, +0x88) when parentTransform != null; it is also called once in SetParent).
     Each run: if !ignoreParentRotation (+0x90): rotation = parent.rotation + parentRotationOffset (+0x84); the
     position is parent position + offset rotated by (parent rotation + parentRotationOffset) unless ignoreParentRotationalPosition (+0x91).
  4. RotateToTargetAttackOffset (58.0 model: ignoreParentRotationFrames int +0x44, startRotation +0x48, alwaysIgnore +0x4c):
     SetRotation(throw) sets transform.ignoreParentRotation = true, stopIgnoringRotationAt = Simulation.time + frames,
     and writes transform.rotation = aim + additionalRotation (dontRotateTower only gates Tower.Rotation).
     Process (@0x181110d20): returns while time <= stopIgnoringRotationAt; past it clears ignoreParentRotation each frame.
  5. Timeline from the 58.0 recordings (sim time = the F line's 2nd number; the clone's `now` is the 1st, 15 ahead): l11 pistol
     throw T = 1784, base paused from 1664 (still from 1665), unpaused (that frame returns, no read) at 1905 = pause end 1904 + 1,
     reads the display at 1906 = T+122 and turns at once to -55.688 (the stale throw aim); the window (120 frames) ended at T+120.
     Other 58.0 reads of the display after a pause (scratch tools/_scratch/base4.py): l04 T+131, l05/l06 T+165, l12-l15
     T+139 / T+167 / T+144: all see the base's own angle (no turn; throw aim differs from base, l04 aim 15.28 vs base 27.72).
     l11 is the only read at T+121..T+130, so the stale boundary is known only as: stale at T+122, fresh by T+131.
  6. PORT PLAN (HYPOTHESIS P-BASESTALE, flag RRBTD6_NO_BASESTALE), game.rs base_rotation_step ~23662: replace
     `Some(a) if now <= tw.offset_aim_until` by `now <= tw.offset_aim_until + 2` (read stale through T+frames+2). Reason (order
     inference, not decompiled): per frame the base Process runs before the attack transform's UpdatePositionFromParent, which
     runs before the pistol's RotateToTargetAttackOffset.Process; the clear happens in frame T+121, the transform follows the parent in
     T+122 after the base has already read, so the read at T+122 is stale and T+123 fresh. (If the Simulation process order for
     tower behaviour vs attack transform vs attack behaviour can be found in the decompile, the +2 is proven.) Must NOT be a
     P-STALEAIM-style "keep until the base moves" (that dropped 13 recordings). Verify: brickell_l11_r60 MATCH,
     `sh tools/rec/compare.sh brickell hero_levels` and `--root brickell` (58.0) no drop; churchill and brickell_l10_mk unchanged.

### BLOONARIUS PRIME heroes on 58.2 (2026-12-09, hero_maps2/4/5/6/7/9/11): 5/7, f7e2ae7a
- FIXED (VERIFIED-DECOMP PathSegment..ctor @0x180f6d050, RRBTD6_NO_ACTIVEUNTIL) benjamin / churchill / corvus / rosalia / psi:
  a path the map logic turns on (PathPrime1 / PathPrime2 at AfterRound 2) got its own `until_leak` (none) in
  `logic_activate_path`, so PathPrime1's segments had distanceUntilLeak ~ its length (4..39) and came first in the First
  list (RandomTarget's candidates: Benjamin's Trojan at rt 1789 took the 5th of 11 = Black 573, the game's 597).
  distanceUntilLeak = Path +0x60 - centre, +0x60 = leakDist without an exit router, else the router path's plus this
  path's length; now worked out over the map's paths, on or off, after each activation.
- OPEN map_bloonariusprime_silas rt 489: Frozen Burial's Ice Wall 706 (made 487 at (-38.26, 20.51), the walls' order and
  spots all match) is 9.7 from frozen MOAB 463 (rot 11.3, rear circle (0, -11) r 13.18 over it); the clone's wall hits it
  (Knockback + Freeze 59, the MOAB goes back 0.333 a frame), the game's never does (no Knockback on 463 all run). Walls do
  hit Blacks (1313 at 1638, double-frozen 1418 at 1809), and the 58.2 cant_moab rule (build_game_data.py: inclusive
  ["Bad"] -> margin 40, _canary582/silas_l20_r80 rt 617) says MOAB-class can be hit. Unexplained: a bloon already under a
  wall when it is made? Needs the CollisionChecker / ArriveAtTarget (filterCollisionWhileMoving) decompile.
  2026-12-09 follow-up (same in hero_maps cargo rt 449, frozenover rt 461, spillway rt 592, cubism: every 58.2 l10
  Silas map recording, first difference = a clone wall knocking back a MOAB the game's wall never touches; the game's
  wall keeps pierce 15 (P field 4), so it never collides). Ruled out with 58.2 decompiles: CollideExtraPierceReduction
  (raw model "Moabs" 29, destroyProjectileIfPierceNotEnough true -> FilterCollision @0x180fc5dc0 passes; Collide would
  spend 29 and exhaust the wall); FilterWithTags.FilterBloon @0x180f32800 (its extra case is tag "Grow" + bloon "Lych");
  CantTargetMoab @0x180f326b0 (= build_game_data's 58.2 rule, margin 40, the MOAB's cell (16,19) is visited from the
  wall's (16,18)); the circles (463's own rotation 11.3, rear circle 1.7 from the wall); usePointCollision (off);
  lineage (FrozenBurial.Process @0x180e33d60 emits each wall with a new collidedWith list). Common factor: each missed
  MOAB carries the Frozen Burial explosion's "Silas:Regular:Freeze" (463: from rt 401, the 9999999-pierce projectile
  472, 180 frames). Still unread: Projectile.IsCollisionValid @0x180fb6170's bloon vtable +0x778 test (first, before
  nonTargetable), CollisionState.MoveNext. The l20 canary wall (pierce 60, per-type tags) does hit a ZOMG.
  2026-12-09 second pass (is the freeze a collision flag? no): IsCollisionValid @0x180fb6170 = isDestroyed (+0x21),
  vtable +0x778 Bloon.get_IsInvulnerable @0x180fb8bc0 (isInvunerable +0x241, written only by Bloon.Initialise, or
  BloonModel +0x8f), nonTargetable (+0x218, path-set, already ported) unless ProjectileModel.ignoreNonTargetable
  (+0x80), Projectile.FilterBloon @0x180fb52b0 (HaveAlreadyCollidedWithBloonInLineage @0x180fb2840: bloon lineage
  +0x180 vs the projectile's collidedWith +0x160; FrozenBurial.Process @0x180e33d60 news a list per wall), then each
  behaviour's FilterCollision (only CollideExtraPierceReduction on the wall: destroy flag +0x44 true -> passes), then
  canCollisionBeBlockedByMapLos (+0x4e). Bloon.PreCollision @0x180fb59f0 is void. Freeze / Knockback / FreezeModifier
  have no FilterCollision. Nothing there reads a freeze. Left: CollisionState.MoveNext / the CollisionChecker grid
  for a frozen (not moving) bloon, and ArriveAtTarget filterCollisionWhileMoving (the wall's arrive, filter_moving
  true): is the wall still "moving" when the clone hits?
  2026-12-09 third pass: NOT the freeze. Walls DO hit frozen MOAB-class: map_spiceislands_silas_l10_r40 rt 436
  (wall 214 made 434 hits MOAB 155, BM Silas:Regular:Freeze + Rime, pierce 15 -> -15, CollideExtraPierceReduction),
  silas_l12_r60 rt 432 (wall 587 made 430 hits BFB 514, Ice:Regular:Freeze). Both hit 2 frames after the wall is
  made. Missed: map_cargo rt 447-452+ MOAB 375 (Silas + Ice freeze, Rime x2) sits 5.0 from wall 500 (made 446) the
  whole time (MOAB circles r 14.7 / 13.2 at (0, 6.3) / (0, -11): any rotation overlaps); the clone hits at 449
  (made + 3). In map_cargo NO wall of that cast (440..620) ever has an H line. FilterWithTags.FilterBloon
  @0x180f4c060 reads only BloonModel tags (no mutators). Wall model: radius 3, checkCollisionInterval 0,
  dontUseCollisionChecker false, canCollideWithBloons true. Next: compare a hit and a missed wall's frames
  (made+1 / made+2: ArriveAtTarget arrival with time 0 and 20 samples; the CollisionChecker cell the wall is filed
  in on its first frames), not the bloon.
  2026-12-10 fourth pass: NOT arrival. canCollideWithBloons (Projectile +0x1a4) is cleared only by
  ArriveAtTarget.SetTarget @0x180fa6f60 (filterCollisionWhileMoving +0x48, not arrived) and set again by
  ArriveAtTarget.Process @0x180fa6580 once perc >= 1. With time 0 and alt speed (+0x4c) 0, timeToTake is 0, so perc is 1
  on the first Process: time-based, with no position test. Its other writers (SilasTrackTarget, Brickell mines,
  LineProjectileEmission, KineticCharge, TrackTargetAfterDelay, SyncProjectileMovementToTower) aren't on the wall.
  NOT height either: the Cargo wall is at z 8.6 over a MOAB at BZ 126.6 (the same 118 gap as Spice Islands' 2 / 120),
  and Frozen Over's walls (z 2) also miss. Cargo rt 446-452: MOAB 375 is the only bloon and nothing hits it.
  Left: CollisionChecker.Process's per-projectile skip conditions in 58.2 and CollisionState.MoveNext, for
  a wall made in the Frozen Burial ability's Process (made+2 hits on Spice Islands / l12, never on Cargo / Frozen Over /
  Spillway).
- FIXED (VERIFIED-DECOMP Path.DistanceToPath @0x180f6df20, RRBTD6_NO_ENTRYFIRST) map_bloonariusprime_dand rt 3292: the
  backward loop reads the CALLED path's entryRouter every pass, so the copy (PathPrime2 0, back 190.68) gets PathPrime1's
  182.488 added twice (-8.19 -> 174.299); `push_back` kept the current path's (none: 0, clamped 126.53). Was: Stomp 2705 hits Zebra 2574 (PathPrime2 dist 5.917) -> Black 2574 + copy White
  2724. Draws 0.0620, 0.2841, 0.0189 (before HP), 0.5423 (after M copy) match the clone's. Game: Black clamped at
  PathPrime1 126.53 (spawnDist - r x 1.25), White at PathPrime1 174.299, carried from PathPrime2's point 0 (46.1, -101.80).
  Clone: White also clamped at 126.53. 174.299 = 182.488 (PathPrime1 flat length) - 8.19, which no draw x (200 - 1) + 1
  from 5.917 gives (0.0620 -> 175.07): the copy's start distance or its draw is different (P-WINDKIDSD area).
- FIXED (VERIFIED-DECOMP, RRBTD6_NO_FORCEDNOAREA; replaces HYPOTHESIS P-GEARHERO) Geared: which towers the gear carries.
  Map.RotateArea @0x180f5e130 turns Map.areaTowers[area id] (Tower.RotateAroundPivot: RotateTower, whose early-out on
  TowerModel +0xd8 (doesntRotate) only skips the turn, then PositionTower). areaTowers is filled only by
  Map.TowerAreaChanged @0x180f605d0, the OnAreaChanged handler TowerManager.CreateTower @0x180e3b390 hooks on every
  tower before Tower.set_AreaPlacedOn(areaPlacedOn), with no hero / farm condition. The recorder's forced
  CreateTower ("# forced k") passes -1, so that tower is on no area and never carried: map_geared_farm_200_r40
  (BananaFarm forced, # placedarea 4294967295) and hero_maps/map_geared_churchill / ezili (forced heroes) alike; the
  Darts placed through CreateTowerAt are on GearArea 3 and turn. The harness now keeps area_of = -1 for a forced
  tower (was: removed, so the geometric fallback put it on the gear). All 14 Geared recordings MATCH; map / hero_maps
  / maptowers / map_features sets: maptowers 92 -> 93, nothing lost.

### hero_levels on 58.2 (2026-12-09): 279/285; open leads
- churchill_l14_r60 / l15_r60 (rt 1118) and l17_r80 (rt 2398): the main shell (pierce 9999999) leaves the turret ~1 deg
  off (game rot -74.96, eject offset (-12.02, -3.63) from the tower; clone offset angle 0.8 deg further round). The
  ChurchillBaseRotation base turns frame for frame with the game's (DBGBASE: clone now = rt + 22; -48.83 at rt 1114,
  -49.3555 reached at 1116, as the W lines' field 6). The turret's angle on the base (turret_rel = aim - base) is set
  in the clone at now 1126 = rt 1104 (game_rot jumps to -70.43 with base -43.83); the game's attack time (W field 4) is
  1106, and its shot's rel is -25.6 vs the clone's -26.6, i.e. the aim taken ~2 frames later. Look at when
  RotateToTarget.ApplyRotation sets parentRotationOffset for the shell (attack start vs release, game.rs ~28280-28430).
  FIXED 2026-12-10 (P-BASECHECKNEXT, RRBTD6_NO_BASECHECKNEXT): ChurchillBaseRotation.Process steps, then pauses if
  GetGlobalBest finds nothing; CollisionChecker is first in Simulation.Simulate's list. For Churchill's frame-ahead
  clone turn, the no-bloon check of turn N is taken at turn N+1, after the clone's next collision pass, and that
  turn then doesn't step; elapsedPaused is turn N's frame. A bloon popped in the towers' turn by a shot made in it
  still counts (churchill_l07_r40 rt 631: a MachineGunProjectile made and popping in one frame, so the base steps
  once more). Newly match: churchill_l10_mk, l10_t20, l14_r60, l15_r60, l17_r80, mp_castlerevenge_mortar; none newly
  differ (all hero/paragon/types/mk/bad/combo/update58 sets, plus --root churchill/dart). History:
  ROOT CAUSE FOUND (2026-12-09): the aim timing is right; the base is 0.5 behind. DBGBASE now prints rc (round
  clock): the clone's pre-turn angle at rc N equals W(N) until rt 765. The explosion 2024 (PO 763) pops all 13 bloons
  in its first collision (H 764); the game's base stops at 5.6705 (W 765 = W 766, paused). The clone's frame-end turn
  at rc 764 still sees those 13 alive (hp 1; they die in its rc 765), so ChurchillBaseRotation.Process's GetGlobalBest
  (@0x180d07d20, after the MoveTowardsAngle) finds a bloon. It steps once more at rc 765 to 6.1705 before pausing, and
  both resume at rc 1006, the clone one step behind. That gives rel -26.6 vs -25.6 at the rt-1106 throw. The fix
  needs the clone's turn at rc N to see the bloons a new projectile's first collision (game frame N's) has popped.
  Check where the clone runs a just-made Explosion's first collision against this frame-end turn (game.rs ~37740);
  it affects every Churchill and dart_paragon base recording (P-BASESEEN).
  l14/l15 later differ by a Purple at rt 3287 (cash +2.2), likely the same shot.
- jones_l05_r40 (rt 3049): Black Resistance is AddBehaviorToBloonInZone (mutationId "BlackResist", zone 9999999, no
  filters; Attatched @0x180ce3260 registers a Zoned<Bloon>, zoneEnter = TestBehavior @0x180ce36d0 adds the mutator).
  In the game every bloon of the run gets BlackResist the frame it appears EXCEPT Black 1771 (a round spawn at rt 2980,
  dist 173.6): it never has it, so its IgnoreDmgImmunity never rolls and the blast at rt 3048 can't pop it; the clone
  treats every bloon as in the zone. Unexplained: Zoned base Process (58.1 @0x1828be8d0) queues new bloons (+0x60),
  skips destroyed ones, adds to tracked (+0x58, keyed by Id +0x14) and calls BehaviorCreated. Ideas: a tracked-Id
  collision in that dictionary (a stale entry with the same Id), or the round spawn's direct BehaviorCreated path.
  Need the 58.2 Zoned<Bloon>.BehaviorCreated / IsInZone and who fills the +0x60 queue.
- rosalia_l18_r80 rt 1456 FIXED (HYPOTHESIS P-PUSHSEGPASS, RRBTD6_NO_PUSHSEGPASS): Palm Blast 3202 knocks MOAB 1076
  back 5 at rt 1455, then in the same collision pass Grenade 3215's bounce (Retarget Close, 52.5) takes 1076 at its
  unmoved spot (-51.54) over 2924 (-51.67, same segment 40, list rank 7 vs 2). P-PUSHSEG's immediate refiling now
  starts after this collision pass (GetClosestTarget in the pass reads the pre-push seg_dist); First's brackets
  later in the frame keep it. rt 1910 (58.2 re-recording) FIXED (HYPOTHESIS P-ROSALEADMOAB,
  RRBTD6_NO_ROSALEADMOAB): the shot's start was off because the jetpack's heading drifted from rt 1881. Her mover's
  First (GetBloonTarget) keeps MOAB 2942, the global leader, whose frame-start segment 61 is out of range (50)
  while a collision circle reaches it; the clone fell to the brackets and took MOAB 2961 (listed before 2942
  on that segment). The leader now also counts when its segment is within the brackets' reach (range + 40)
  and a circle reaches the range. Without the reach limit, rosalia_l16 rt 2062 kept a ZOMG 87 away; the game
  went home. Not decompiled: the 58.2 GetBloonTarget leader test for MOAB-class bloons is still to check.
- brickell_l11_r60 rt 1951 FIXED (HYPOTHESIS P-OFFSETLAG, RRBTD6_NO_OFFSETLAG): the base still reads the throw's rotation 2
  frames past the window (l11 unpauses 1 frame after it and turns to -55.688; l02 rt 1107, 57 frames after, stays
  still; holding it always, or base + offset, breaks 14-20 Brickells). rt 2772 FIXED, MATCHES (P-INSTANTZ,
  RRBTD6_NO_INSTANTZ): InstantDamageEmission.Emit (VERIFIED-DECOMP @0x180c61020) puts the shot at Target.Position, a
  Vector3, so its z is the bloon's height. The BaseProjectileAOE made on exhaust keeps it (game P lines: z 120 on
  MOAB-class bloons, 20 on others). At 11.44, the Logs map's line-of-sight blocker refused its three MOABs at rt 2771.
  Old notes: the sea mine (SeaMineThrowing) starts at the boat's side emitter ([12,-7] /
  [-12,-7], `closest`) turned by Tower.Rotation. The game's ChurchillBaseRotation base, paused at rt 1664, unpauses
  at 1905 (240 frames) and turns from 1906 to -55.688347, the pistol's rt-1784 throw rotation, though that throw's
  ignoreParentRotationFrames (120) ended at 1904; the clone reads the base's own angle there (`base_rotation_step`,
  offset_aim past offset_aim_until) and stays at -71.3561. Holding the throw's rotation always (tried) breaks 16
  Brickell recordings (l01-l20): it is not that. RotateToTargetAttackOffset.Process @0x181110d20 past
  stopIgnoringRotationAt: alwaysIgnoreParentRotation (+0x4c) -> SetRotation(start dir rotated by startRotation)
  else only transform.ignoreParentRotation = 0. Next: what ChurchillBaseRotation.Process reads from that transform
  once it follows the base again (world = base + stored local?), and why brickell_l03_r20 rt 1107 stays still.
  Recorded 2026-12-02 (58.0). brickell_l11 / rosalia_l18 recorded 2026-12-02 (58.0).

### Type-set heroes (pending/types_t17..t60, claimed 2026-12-10)
- FIXED (VERIFIED-RECORDING, process order; RRBTD6_NO_PRESPAWN) P-PRESPAWN: the clone makes the next frame's Spawner
  emissions at the end of the current step (`frame_spawns` -> `emit_frame_spawn`); the game's Spawner makes them
  inside the next frame, before the towers. Input between frames (SimRecorder's Activate(true) at `ability`,
  ability_auto's Activate(false)) can't see them yet, so ActivateAttack.CanUseAbility (cancelIfNoTargets) skips
  bloons with id >= the frame-end emission's first id while not in a step. Example: types_t17/corvus_l10_t17. After
  F rt 398 the game's forced Soul Harvest is cancelled (PO 779 Dark Ritual only), and Green 772 first shows in rt
  399's lines. The clone saw it at -160.0, 173.6 and cast, so mana read 300 instead of 100. Also explains ezili's
  "Heartstopper one frame early".
  Newly match (none newly differ across types_t*, hero_levels, hero_maps*, mk_hero, bad, lives, paragon and 23
  tower sets): corvus_l10_t17, corvus_l10/l20_t44, ezili_l10/l20_t17, ezili_l10/l20_t28, jones_l10_t22/t33/t42,
  jones_l20_t17/t20/t22/t28/t33/t42/t44/t46.
- Note: ~/rrbtd6-powers/local_extracted on the Mac pointed at a stale Dec 9 data copy (rrbtd6-tower2-data, no
  cancel_no_targets); it now links to ~/rrbtd6-regress/local_extracted.
- FIXED (VERIFIED-DECOMP SyphonFunding.Process 58.2 @0x1811929c0, RRBTD6_NO_SYPHONCLOCK) P-SYPHONCLOCK: Syphon Funding stays
  active while roundTime - lastActive <= lifespanFrames (the round clock, which holds at a round's end). The clone
  used to count down every step. types_t17/benjamin_l10_t17: forced after rt 398, the game's spawn at 1000 still
  comes as a Blue; the clone's countdown had ended a frame earlier. Newly matches benjamin_l10_t17; none newly
  differ (types_t*, hero sets, mk_hero, bad, lives, paragon).
- FIXED (2026-12-16) P-SYPHONACTIVE (VERIFIED-DECOMP SyphonFunding.IsActive 58.2 @0x1808d70e0, RRBTD6_NO_SYPHONACTIVE): the
  ability isn't ready while its Syphon Funding is active (active +0x74 until Process clears it). types_t22/benjamin_l20_t22:
  the forced cast at 400 (20 s) runs to 1600; ability_auto's next goes off after 1600, the clone's went at 1287.
  P-SYPHONHOLD (Syphon.OnBloonCreate VERIFIED-DECOMP @0x180d9f650 swaps the model after SetPath; the spawn frame's
  unclamped spot is HYPOTHESIS; RRBTD6_NO_SYPHONHOLD): a downgraded bloon sits at the original model's entrance
  (spawnDist - 1.25 x its radius) in its spawn frame, its own from the next (benjamin_l20_t93 rt 534: MoabFortified
  from a BFB at 146.1, then 157.35). Newly match benjamin_l20_t22 / t28 / t33 / t46.
  OPEN: benjamin_l20_t44 rt 2302, t62 rt 377, t93 rt 948 (bloons all match now): his shot's flight a little off
  (t62: shot 836 made 375 at Purple 740, game step (3.33, 0.077), clone ~0.04 lower in y at 377); lives follow.
- FIXED P-LIMITDESTROY (FilterEmission VERIFIED-DECOMP 58.2 @0x180fa15f0; the destroy is HYPOTHESIS; RRBTD6_NO_LIMITDESTROY):
  with LimitProjectileModel.limitByDestroyedPriorProjectile (+0x40), FilterEmission passes, and IsEmissionLimitedByTime
  never limits. The prior projectile goes as the new one is made. types_t17/obyn_l10_t17 rt 1782: Wall of Trees 699
  "X expire / exhausted / destroy", then PO 1412. The clone used to hold the throw. Only Obyn's Wall of Trees has the
  flag. Which game method does the destroy is not read yet. Newly match obyn_l10_t17, obyn_l10_t60, obyn_l20_t17 /
  t20 / t22 / t28 / t44 and obyn_l20_bad; none newly differ.
  - (2026-12-15) The destroy is LimitProjectile.IsCounted (VERIFIED-DECOMP 58.2 @0x180fa1c70): with the flag a
    WallOfTrees projectile isn't counted and WallOfTrees.EmitCash runs on it (an EatBloon one: EatBloon.EmitCash).
- FIXED (2026-12-15) VERIFIED-DECOMP P-WALLCASH (RRBTD6_NO_WALLCASH; data game_data 42 `wall_cash`,
  tools/rec/patch_wall_cash.py): WallOfTrees.EmitCash (58.2 @0x18101d160): with cashCollected (+0x7c, the eaten
  bloons' GetModifiedTotalLayers) >= 10 (f32 @0x1843efc40), WallOfTreesModel.emission (RandomEmission 10 x 360)
  makes its projectile ("Full": CashModel + PickupModel 50, FollowPath, AgeModel 60 s) at the wall's position
  and rotation, each worth (rbeCashMultiplier - 1) x cashCollected / the count; then vfunc 0x808 (Expire).
  Called from IsCounted (above: types_t22/obyn_l10_t22 rt 1782, ten "Full" PO lines with 2 + 1 draws each
  before X expire 787) and from WallOfTrees.Collide (58.2 @0x18101d040) once rbeCollected >= rbeCapacity
  (types_t62/obyn_l10_t62 rt 1046: HP on a Purple, the ten Fulls, X expire, then the H line; the Fulls
  first move the next frame). The clone makes them before the hit's damage and spends the wall after it.
  Newly match obyn_l10_t20 / t22 / t28 / t42 / t44 / t46, obyn_l20_t42 / t46 / t60 / a1_early / mkhalf0-2 /
  mkhero, gaps_boss bloonarius_obyn_l20 / dreadbloon_obyn_l20; none newly differ (28 sets + every other Obyn
  recording). obyn_l10_t62 is down to 20 position frames (no bloon / state frames).
  - OPEN obyn_l10_t93 rt 904: a Nature's Ward Totem's last frame (TowerExpire.Process 58.2 @0x1810e38d0
    destroys it at lifespanFrames <= roundTime - createdAt). Totem 499 (rt 4 to 903): BfbFortified 484 (first
    in the bloon list) still steps 0.8x in 904 while 536 / 561 (also Totem-Slow at 903) step at full speed;
    t22 rt 1984 / t62 rt 1983: every bloon at full speed in the expiring frame (the clone's rule,
    ZONE_EXPIRE_AHEAD). Letting the expiring zone slow that frame's move fixes 484 but breaks the others
    (tried, reverted). Next: SlowBloonsZone.DestroyZone (58.2 @0x1810c1090,
    decompiled) runs the zone entity's destroy callbacks in reverse; read Zone's BloonExit order / what
    keeps 484's mutator for its move.
- FIXED (2026-12-10) three Adora rules; together they newly match 19 recordings: adora_l10 t17/t20/t22/t62/t93; adora_l20 t17/t20/t22/t28/t33/t42/t44/t60/t62; adora_l20_a0_early/_moab/_sold; adora_l20_bad; map_blons_adora_l10_r40. None newly differ across the type sets, the hero sets, gaps_abil and 25 tower sets.
  - HYPOTHESIS P-LATEKILLSEEK (RRBTD6_NO_LATEKILLSEEK): a bloon that a tower later in the process list destroyed this frame is still on its segment for a new TrackTarget search (seek_pick), and the turn uses its spot. Extends P-LATEKILL, which covered only a kept Target. Recording types_t17/adora_l10_t17 rt 415: Adora's new bolt 882 pops Green 875, then the older bolt 823 takes 875.
  - P-BLOODSACNONE (RRBTD6_NO_BLOODSACNONE): BloodSacrifice.CanUseAbility (VERIFIED-DECOMP 58.2 @0x18114b650) needs a tower that IsBanned (@0x18114bd50) doesn't refuse. It refuses heroes, paragons and sub-towers. Its other refusals are not modelled yet: another player's tower, Tower +0xbc, the banned list, behaviours. Blood Sacrifice's effect itself is still not implemented in the clone.
  - P-LONGARMACTIVE (RRBTD6_NO_LONGARMACTIVE): LongArmOfLight.IsActive (VERIFIED-DECOMP 58.2 @0x18116f9d0) is true while the tower carries the "LongArmOfLight" mutator (10 s). The recorder's forced activation at 400 blocks ability_auto until 998. The clone used to stack a second x2 pierce at 892.

- (2026-12-10) gaps_abil hero rules (forced casts at frame 1 / 900 / round start, sold 60 frames later):
  - HYPOTHESIS P-KCPENDREST (RRBTD6_NO_KCPENDREST): a resting or deploying KineticChargeProjectile's touch is the next frame's CollisionChecker against where this frame's Bloon.Move left the bloons, so it goes through `pend` like a flying one. A charge made between frames keeps the immediate check on its first frame (KcState.pended; rosalia_l11_r60 rt 401). Recording gaps_abil/rosalia_l20_a0_early rt 477: Black 672 reaches the resting charge 580 at 9.94, and the game's pierce is 9999998 only from 478. Both rosalia_l20_a0_early and _a1_moab match.
  - P-BURIALELAPSED (RRBTD6_NO_BURIALELAPSED): FrozenBurial.Activate (VERIFIED-DECOMP @0x180e33420) sets startedAt from Simulation +0x30 +0x10, the elapsed frame count, not roundTime (+0x38). Process compares against the same clock. silas_l20_a1_moab: walls every 4 frames go on through the round change (elapsed 457/461/465), and the first diff moved 458 -> 842.
  - OPEN Silas rt 842 (all silas_l20 gaps_abil): the round-41 OnRoundSet reshuffle of the Ice Wall's 12 points takes the game's draws only if the clone makes no extra synced draw first. The clone's extra draw is Frostbite's DetonateEffect.Collide (@0x180cb8d70) on Ceramic 612. It reads Mutable.GetTimedMutatorByKey("Freeze") (@0x181276760): the FIRST mutator in Mutable.mutators whose id contains the key. In the game that is Silas:Regular:Freeze (162 frames left, 50 x 162 / 60 = 135 exactly, no draw); the clone's effects list has FrozenCascade:Regular:Freeze first (488 left, fractional, a draw). Game order (BM lines): a later Silas freeze goes in FRONT of the older cascade one, and Knockback goes after both but before RemoveBloonProperty / WhiteResist. That fits a SortedListLite insert by BehaviorMutator.priority (highest first, ties at the probed middle) with freezes above RemoveBloonProperty / WhiteResist / Knockback. The clone's `mutator_slot` takes every mutator as priority 1. Fix: per-mutator priority in the effect insert (FreezeModel's Mutator priority not yet read: methods-acs addresses are from another build).
  - P-SWARMACTIVE (RRBTD6_NO_SWARMACTIVE): DroneSwarm.IsActive (VERIFIED-DECOMP 58.2 @0x1808d70e0, isActive +0x74) and CanUseAbility (@0x1811609e0, !IsActive). Activate sets it; Process (@0x181161350) clears it once the moving-back drones are all removed. etienne_l20_a0_moab: the forced cast at 900 adds nothing while the 400 swarm is out (now matches).
  - P-SWARMSELL (RRBTD6_NO_SWARMSELL): DroneSupport.OnDestroy (VERIFIED-DECOMP 58.2 @0x18104aa60) DestroyTowers every drone in its drones list, the swarm's included. etienne_l20_a0_sold rt 960.
  - OPEN etienne_l20_a0_sold rt 401: UCAV missiles 0.01-0.02 off. That game run started one elapsed frame later than _a0_moab's (F 5 1 vs F 4 1), and the clone matches _a0_moab, so something in UCAV missile flight reads the elapsed frame.
  - OPEN psi_l20 (all 8): psi_l20_a0_moab, a MOAB hit at rt 81 gets a PsiBloonMutator count of 179 (180-frame hold); the clone computes 245 from GetFramesUntilBloonCompletelyPopped (total 218, dpt 4, tick 0.075). The decompiles (GetCurrentTotalHealthPrecise @0x1813075b0, AddCustomStep @0x181306f00, PsiEffect.Collide @0x180ff96f0) match the clone's formula, so the cause is unknown.
- (2026-12-10) HYPOTHESIS P-BLOODSAC (RRBTD6_NO_BLOODSAC), Adora's Blood Sacrifice ported (no recording yet; scenarios tools/mod/scenarios/adora_sac):
  - IsBanned (VERIFIED-DECOMP 58.2 @0x18114bd50) refuses another owner's tower, a sub-tower (but RareQuincyActionFigure), TowerModel.isParagon, a hero, and a baseId in towerBanList (.cctor @0x18114c370: "Adora").
  - Activate (@0x18114aea0): value = Tower.worth (RareQuincyActionFigure: SaleValue); Hero.AddXp(value x xpMultiplier 4); TowerManager.TowerSacrificed and DestroyTower (the clone's sell path without the sale cash, sound or SellEffect).
  - Then on Adora, AddMutator(GetMutator((int)(value / bonusSacrificeAmount 100)), buffDurationFrames 600 / 3600). GetMutator (@0x1815d4940) clamps to maxBonusCount (15 / 40) and builds a "BloodSacrificeBuff" with priority = bonusCount.
  - The same mutator goes on each SuperMonkey with tiers[0] >= 3 in TowerManager.GetTowersInRange(Adora, her range) (AddMutatorIncludeSubTowers).
  - BloodSacrificeMutator.Mutate (@0x1815d5030): bonus = bonusCount x 0.01; every weapon's rate x (1 - (bonus + 0.1)); TowerModel.range and each non-fixedRange attack's range + (bonus + 0.1) x the base model's range.
  - A spec tower placed already upgraded has worth 0 (the recorder's CreateTowerAt), so the scenarios buy their upgrades in game.
  - Not modelled (OPEN): IsBanned's Tower +0xbc flag and its IceMonkey behaviour check, TowerSacrificed's listeners, and the MK game_mk*.json variants (no blood_sac field until re-extracted).
  - game.json: build_game_data.py emits `blood_sac`; the local game.json was patched with just that field (the worktree builder lags master).
  - (2026-12-10, adora_sac recorded: 11/16 matched) P-BLOODSACLEVEL (RRBTD6_NO_BLOODSACLEVEL): Hero.AddXp levels Adora before the buff is made, and the level's model update gives BloodSacrifice the new model; the buff uses its maxBonusCount / buffDurationFrames. adora_sac_l07_super500 (HX 2697840 at 660) and l16_wizard025 go to level 20: rate 21, range 88.5 from 661.
  - P-BLOODSACANY (RRBTD6_NO_BLOODSACANY): Activate (VERIFIED-DECOMP 58.2 @0x18114aea0) sacrifices the selectedTowerId's tower (GetTowerById, unless destroyed) without IsBanned. IsBanned only feeds CanUseAbility (@0x18114b650: some tower it doesn't refuse) and the UI list. adora_sac_l20_self_refused / l12_refused_then_ok: input on Adora herself (tabilityat_ui valid 0) fires and destroys her (her cooldown not counted down after: 1800 at 661). OPEN: after a self-sacrifice the clone skips the SuperMonkey buff in her range; the game still runs GetTowersInRange on the destroyed Adora.
  - OPEN adora_sac_l07_super500_placed: one position frame differs. At rt 659, the frame before the sacrifice lands, the game has two "plane" objects (the placed 5-0-0's TruePlaneSpawner planes, at -136.3,-24.8 and -216.6,-24.8) that the clone lacks.
- (2026-12-10) DanD gaps_abil (dand_l20, all 8 differed at rt 134; dand_l20_a1_early matches):
  - P-ALTOVERTIME (RRBTD6_NO_ALTOVERTIME; merged 2026-12-10 to master's VERIFIED-DECOMP version, AlternateProjectile.GetEmission @0x180c69170): each AlternateProjectile's EmissionOverTime is its own object (key: weapon + alternate). Recording dand_l20_a0_moab: the 2-shot volley thrown at 103 starts at 104 and the 3-shot one at 133 starts at 134 (each alternate's first use); their next volleys, at 162 and 219, start at once.
  - HYPOTHESIS P-BLOWBACKZONE (RRBTD6_NO_BLOWBACKZONE): level 15+ has a BuffBlowbackZoneModel (multiplier 1.4, range 9999999, mutationId wind_buff). Text: "All Monkey distraction and wind effects blow Bloons back even more". TowerEnter (VERIFIED-DECOMP 58.2 @0x18102e500) puts its mutator on every tower in the zone; the mutator's Mutate is unread. The clone scales the WindModel distanceMin / distanceMax of the owner's projectiles. Recording dand_l20_a0_moab rt 192: Distraction on MOAB 501 moves it 241.20334 -> 227.5675 = (0.94798 x 100 + 100) x 0.05 x 1.4. game.json: tier `blowback` [mult, range]; the local data was patched with it.
  - HYPOTHESIS P-INTVPREMOVE (RRBTD6_NO_INTVPREMOVE): CreateProjectileOnInterval's MOAB circle check sees a bloon newer than the projectile at its pre-move spot (Bloon.prev), because the process list runs in creation order. Recording dand_l20_a0_early: the Macaque's LightningSpawner (made at rt 1) takes MOAB 508 (made at 30) at 48, not 47.
  - P-CARRYBLOON (RRBTD6_NO_CARRYBLOON), the Masqued Macaque's MoabSmack CarryBloonModel (bloonTags Moab, damageToBloonOnCollide 20, bloonToDamageTags Moabs, carrySpeed 200), all VERIFIED-DECOMP 58.2:
    - FilterCollision (@0x180fbe9e0): until the TrackedBloon IsSet (@0x18131cb70, which stays set once the target dies), only bloons with a bloonTags tag.
    - Collide (@0x180fbe820): the first hit sets the target; later hits on a Moabs bloon do Bloon.Damage(20) to the live target.
    - Process (@0x180fbeb30): the target's distance -200/60 a frame, clamped at the entrance.
    - Where the clone applies it is a HYPOTHESIS: after the frame's collisions (rt 183: 237.04 - 12 push - 3.33 = 221.70).
    - The degraded Ceramic stays the target, so the smack's next ClearHitBloons window pops all four Ceramics at 201.
  - P-TRAVELTARGET (RRBTD6_NO_TRAVELTARGET): TravelAlongPath.SetTarget (VERIFIED-DECOMP 58.2 @0x18101bb00): a shot emitted at a target takes its bloon's path and distance. Limited to carry shots for now.
  - Next: dand_l20_a0_early rt 403 (a Black 183.91 the game pops); a0_moab / a0_sold rt 961-993 and a1 rt 902 (after the 900 casts).
- (2026-12-10) P-MUTPRIO (RRBTD6_NO_MUTPRIO; before/after on gaps_abil + t17 sets: silas_l20 6 of 8 and ace_00{1..4}_t17 newly match, none newly differ; silas a0_early / a0_moab still differ): Mutable.mutators SortedListLite.Add (VERIFIED-DECOMP 58.2 @0x1825c0700) uses a recursive binary search (@0x180181fa0) over [0, len): mid = lo + (hi - lo) / 2; equal priority -> mid; the probed one higher -> right half (hi when no half is left); lower -> left half (lo). With all priorities equal that is len / 2, the old `mutator_slot`. Priorities: FreezeModel.get_mutator (@0x181534d90) 5; KnockbackMutator, RemoveBloonPropertyMutator, SlowMutator and AddBonusDamagePerHit 1. The clone now gives Freeze 5 and everything else 1 (other kinds' priorities unread). For Silas rt 842 (Detonate's GetTimedMutatorByKey("Freeze") takes the first freeze).
- (2026-12-10) psi_l20 MOAB hold, still OPEN: Blacks (6 frames) and Zebras (7) fit (total / (dpt / tick) x 60). The MOAB (hp 200) is held 180 frames, which needs a total of 160 where the clone has 218. GetTotalHealthForBloonModel (VERIFIED-DECOMP 58.2 @0x1813081a0) is maxHealth (+0xb8) plus each SpawnChildren's first-child total, so it can't be below 200. GetCurrentTotalHealthPrecise (@0x1813075b0) = health (+0x158) - step.maxHealth (+0x20) + step.totalHealth (+0x24), so the step for Moab must hold different numbers. Next: read BloonDegradeStepper.Initialise (@0x181308380) for how a step's maxHealth / totalHealth are made (round or difficulty scaling?). No matching recording holds a MOAB (psi_l20_r80 has none).
- (2026-12-10) P-MORPHLINKCD (RRBTD6_NO_MORPHLINKCD), DanD's Transform: MorphTowerModel.UpdateMutatorAndSaveAbilityData (VERIFIED-DECOMP 58.2 @0x1815e43f0, from MorphTower.FinishActivation @0x181174510) saves every ability's CooldownRemaining (plus +0x7c / +0x98) by AbilityModel name before the mutator, then each new ability whose name is in LinkedAbilityCooldowns (model +0xa8) takes its linked one's. Data (all Transform / TransformingTonic models): Teleport<->LeapingSmash, Battlecry<->Warcry. EndMorph does the same the other way. Evidence: dand_l20 Warcry at 891 = Battlecry's opening 2700 x 0.33 (the clone used both at the 577 morph). game.json morph_self.links. The +0x7c / +0x98 fields are unread; the clone carries ability_round.
- (2026-12-15) DanD types_t* (recording types_t17/dand_l10_t17, first diff rt 610 -> 1190; SimRecorder's AB lines come before their frame's F line, so an AB under "F n" went off after frame n + 1):
  - P-MORPHLINKPRE (HYPOTHESIS, RRBTD6_NO_MORPHLINKPRE): on the morph's frame only the morphing ability (Transform) counts its cooldown down; the others keep their uncounted value, which is also what the links copy (LeapingSmash after rt 595 = Teleport's 594 + 1, Warcry after 1189, Magic Barrier 238 -> 959 = 721 frames, Transform 397 -> 1597 = 1200).
  - P-LEAKCDRLAST (VERIFIED-DECOMP, RRBTD6_NO_LEAKCDRLAST): AbilityReduceCooldownOnLivesLost.OnPreLivesLost (58.2 @0x181123250) cuts only while cooldownOnLastUse - CooldownRemaining >= delaySeconds x 60, then CooldownRemaining = min(it - reductionSeconds x 60, cooldownFrames) = cooldownOnLastUse; Initialise (@0x181123170) sets 0, Activate (@0x181123110) cooldownFrames (+ delay with startDelayed, false in all models). So no cut before the first use; morph-made abilities start at 0 again.
  - P-DARKSHIFTFINISH (VERIFIED-DECOMP, RRBTD6_NO_DARKSHIFTFINISH): EndDarkshift (@0x1811594f0) emits createProjectileOnFinish (LeapingSmash's Explosion: 100 damage, pierce 35, leaping_smash_stun) at the new spot. Data: darkshift.finish.
  - P-DARKSHIFTHIDE (VERIFIED-DECOMP, RRBTD6_NO_DARKSHIFTHIDE; frame of the show HYPOTHESIS): delaySpawnUntilEffectIsFinished (LeapingSmash only): StartDarkshift (@0x18115ac60) HideTower (@0x181159ce0, attacks paused) and forceSpawnDelayEndAt = frame + maxSpawnDelay x 60 (0x1843f02a4 = -60); Process (@0x18115a680) shows the tower once the reappear effect (1 s) is destroyed or that frame comes; IsActive (@0x18115a4a0) meanwhile. Data: darkshift.hide [maxSpawnDelay, effect lifespan].
  - P-PRELEAKUSED (RRBTD6_NO_PRELEAKUSED): P-PRELEAKCD's forced cooldown only for a pre-leak ability the forcing used (Magic Barrier from rt 238 is refused at 400, IsReady(true) @0x181126900).
  - Next: Warcry (open-issues "DanD in types_t*").

- FIXED P-SAUDALV19 (2026-12-15): SaudaAfflictionDamageModifierModel's lv19 part. GetDamageAdditive
  (VERIFIED-DECOMP 58.2 @0x180ffe880): after the lv7 (mutator id contains a lv7 tag, "Stun") and lv11
  (affliction mutators but lv11ExcludeTags "Stun, SaudaBleed", mutator +0x91) bonuses, the first
  lv19BloonTags ("Grow, Fortified, Camo") tag HasAfflictionTag (@0x180ffeeb0: Moabs isMoab, Camo isCamo
  +0x92, Fortified +0x95, Grow +0x94, a Lych via LychBehavior, else HasTag) adds lv19NonMoabBonus (2) /
  lv19MoabBonus (10). Exported as a tag modifier with `moab_add` (game_data 43; tools/rec/patch_sauda_lv19.py
  patches older game.json) on projectiles and DoTs. Recording types_t42/sauda_l20_t42 rt 17: 4 + 2 takes a
  RainbowRegrow to BlueRegrow. RRBTD6_NO_SAUDALV19. Newly match sauda_l20 t28/t42/t44/t46/t60/mkhalf0-2/
  mkhero, gaps_boss bloonarius_sauda_l20. OPEN: lv7 / lv11 mutator bonuses not ported (Sauda 7 / 11+
  recordings that still differ: sauda_l10_t62, sauda_l20_t62 / t93 / bad / a1_early, hr_sauda_l10/l15_team).
- PORTED P-SAUDALV7 (2026-12-15, VERIFIED-DECOMP GetDamageAdditive 58.2 @0x180ffe880; RRBTD6_NO_SAUDALV7; data
  game_data 44 tag_mods `sauda`, tools/rec/patch_sauda_affl.py): the lv7 / lv11 parts. Mutator classes from the
  TypeInfo slots (tools/il2cpp/type_usage.py): 0x1856b45c8 SlowModel.SlowMutator (+0x91 didMutatorAffectBloon,
  +0x78 mutationId), 0x1856b4480 SlowMaimMoabModel.Mutator, 0x185696058 FreezeModel.Mutator (+0x80 mutationId),
  0x1856ee298 AddBehaviorToBloonModel.Mutator (behaviors[0] a DamageOverTimeModel 0x18573d188; +0x80 mutationId).
  lv7 [non-MOAB, MOAB]: going down bloon.mutators, a SlowMutator that affected the bloon with an id containing a
  lv7Tags tag ("Stun"), or a SlowMaimMoab mutator on a MOAB without TypedTags 0x1000 / 0x8000; lv11: the first
  slow / freeze / DoT mutator whose id holds no lv11ExcludeTags tag ("Stun", "SaudaBleed": her own bleed never
  counts). On projectiles (collide pass) and DoT ticks (dot_damage with the bloon's mutator snapshot, AfflSnap).
  Not modelled: a Freeze mutator kept on a MOAB as a x1 slow (clone Slow) doesn't count for lv11.
  - P-SAUDAPAUSE (2026-12-16, RRBTD6_NO_SAUDAPAUSE): a boss's "PauseMovement" is a PauseMovementMutator
    (: BehaviorMutator), not a SlowModel.SlowMutator, so it counts for neither lv7 nor lv11 (the clone keeps it as a
    x0 Slow). gaps_boss/bloonarius_sauda_l20 rt 2052 (+11 on Bloonarius in the clone) newly differed after
    P-SAUDALV7; matches again.
  The Sauda-only recordings named under P-SAUDALV19's OPEN weren't this (no other tower to afflict); they were
  Sword Charge's hit list, P-FORGETGRID below.
- HYPOTHESIS P-FORGETGRID (2026-12-15, RRBTD6_NO_FORGETGRID): ClearHitBloonsWhenNoLongerColliding.Process (58.2
  @0x180fc1d90) builds currentCollisionList from a CollisionGrid query (GetInRange @0x182abfc50 at the projectile's
  x / y and radius +0x150, radius override -1.0) and drops collidedWithLayerIds no listed bloon carries. The clone
  now tests each bloon as the frame's Fill filed it (cell_pos, cell_kind: radius and, for MOAB-class, the collision
  circles), bloons made since not at all. Recordings: bad/sauda_l20_bad rt 1269-1271 (Sword Charge leaves the BAD's
  circles though within 22.5 + 40 of its centre and hits it again at 1271), gaps_abil/sauda_l20_a1_early rt 132
  (the MOAB it popped at 131 is still filed as the MOAB, so its four Ceramics 33 away keep its layer and take no
  damage: the game's HP / H lines with health unchanged). OPEN, against it: types_t62/sauda_l10_t62 rt 1022 (game
  frame label 1021): MOAB 1438 is re-hit at a centre distance of 39.7 where its circles still reach the 22.5
  charge by ~2 (kept at 33.4 the frame before); a radius-only rule with a ~12.5 query fits t62 and the BAD but not
  a1_early. Read CollisionState / MoveNext (0x182ac0880) for the exact test before going further.
  Still differ: sauda_l10_t62 (above), sauda_l20_t62 rt 1035 (the charge hits a Black / White the game spawns a
  frame later at the entrance), sauda_l20_t93 (now rt 982, was 967).

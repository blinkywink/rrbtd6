# Druid

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Druid 34/34 (2026-11-09, Druid DONE)

- SOLVED druid_420_strong rt 3457 (MATCHES): CollisionGrid MoveNext (current build @0x1824b4110,
  shared generic code; GetInRange @0x1824b34e0, Initialize @0x1824b3ed0) takes every bloon in the
  query's own bucket (i == 0) with no distance test; other buckets: inside the query box, else
  distance <= (withRadiusOverride if >= 0, else the bloon's radius) + the query's radius, then
  AdditionalCollisions. Thorn 5718 at (-100.69, 21.04 clone frame) shares cell (10, 14) with Red
  5620 filed at its frame-start spot -92.74 (9.8 apart now). The Red is the Yellow a lightning
  bolt degraded after its move at rt 3456: the same object, so the grid still has it where it was
  filed. Clone: Bloon.cell_next, set on the first child of a pop made after the parent moved
  (pos != prev), the parent's prev (or its own cell_next through a chain of degrades: Yellow ->
  Green -> Blue -> Red is three pops); the next frame's re-file takes it instead of prev.
  (Setting it for every pop broke 30 recordings in other towers: stale on fresh children / CC pops.)
- SOLVED druid_502_strong rt 2018 / 2112 (MATCHES): RandomEmission.Emit (@0x180c4a7a0) from a
  projectile (CreateProjectileOnInterval) bases its angle on Vector3Boxed.get_Rotation of that
  projectile's Direction (+0xc0: atan2(x, y) x Rad2Deg), not its velocity. The clone's
  Projectile.dir is that Direction in the GAME frame (y up; vel is clone frame); MapBorderRebound
  now updates it too (normalized reflection, as the D lines show: -0.9337585 -> 0.933759).

## Druid 23/34 (2026-11-08)

- SOLVED druid_052 rt 285 (druid_052 MATCHES): JungleVineLimitProjectile. FilterEmission
  (@0x180c7b880) lets the vine weapon shoot only while one of its `limit` slots (UpdateLimits:
  made at -999999999) is at or before Simulation.roundTime. JungleVineEffect.Collide
  (@0x180cc23b0), not on MOAB-class: duration = (sqrt(GetTotalLeakDamage) + 1, +5 with the Lead
  tag, +10 with Ceramic) x 0.125; AddLimiter (@0x180c7b790) on the emitting weapon fills the
  first free slot with roundTime + delayInFrames + ageingDestroyModel.timeFrames + (int)(duration
  x 60). timeFrames = (int)(time x 60) (AgeingDestroyModel.set_Time). The 0-5-x vine's
  destroyAfterPopTime is 0.3 (18 frames, not 84): the Ceramic grabbed at 143 holds the vine to
  143 + 18 + 158 = 319. Exported as projectile vine_frames and weapon vine_limit.
- DONE: Ball Lightning's CreateProjectileOnInterval (Process @0x180ca55e0): BloonManager.GetTarget
  filters with Projectile.FilterBloon (@0x180c8c980), which skips bloons whose lineage the ball has
  already hit (druid_500 rt 97-196: ball 491 among the carried MOAB and Ceramics it touches never
  fires; the clone bolted them at 96 and 138). With onlyIfHasTarget and none it returns before
  createNextProjAt moves, so it tries again each frame. druid_500 / 502 / 520 now go to rt 138,
  druid_400 to rt 967.
- DONE: MoveWithWind.Process (@0x180ffeeb0) steps in 3D: from Position (z included) to the path
  point at its distance, whose z Path.DistanceToPointInfoBloon (@0x180f6e030) makes 180 for
  isBoss, 120 for isMoab, else 20. Step = normalised 3D direction x BloonModel.speedFrames x
  speedMultiplier; the wind ends within 3 x speedFrames (3D). A carried bloon runs no Bloon.Move,
  so it keeps its z (Bloon.height no longer reset while carried): a MOAB's first Ceramic child
  keeps the MOAB object's 120 and goes 0.945 a frame across where the other Ceramics go 2.604
  (druid_500 Ceramic 443). druid_5xx bloons now match to rt 448-469.
- DONE: MoveWithWind is a mutator keyed "Wind" (WindModel.get_mutator @0x181203f00), so
  FilterMutatedTarget "Wind" (the Tornado's) passes over carried bloons (druid_500 rt 141: the
  game's Tornado keeps pierce 60 and turns for Ceramic 443). druid_5xx positions match to 440-448.
- DONE (druid_500 / 520: bloons and weapons match all 3600 frames; 87 projectile-position frames
  left from rt 1546):
  - A carried bloon's pop: BloonDegradeStepper settles what the damage leaves before children are
    made, so a new object the same hit destroys gets no MoveWithWind and no distance draw (rt 316:
    the Superstorm's 100 popping carried Blacks outright draws nothing). The draws now wait to the
    end of the top-level damage, for the children still there.
  - CreateProjectileOnInterval: OnEmit sets createNextProjAt = roundTime + intervalFrames as it is
    made, so the creation frame doesn't count (ball made at 448 bolts at 469; a Superstorm from 316
    spawns its ball at 496). Its target (onlyIfHasTarget) is BloonManager.GetTarget: TargetType
    Random goes through GetTargets unsorted (no PathManager global best), so it is the first bloon
    in segment order (GetPathSegmentsInRange: range + 40 unless it can't hit MOABs, paths in order,
    segments ascending; Path.bloonsList order; plain within range + 2, else MOAB circles), then the
    carried ones (no range) in BloonGrid order; no draw. With range > 0 the emit point moves by
    Vector3.RandomOffsetFromRadius (@0x180f47ff0): r = (float)NextDouble x range, angle Deg2Rad x
    -(NextDouble x 360), x + cos x r, y + sin x r (two draws per bolt). The bolt sits at that point
    on its first frame, then Instant puts it on its Target. Without a target the emission turns from
    the emitting projectile's heading (the Superstorm's 57.56 degrees + the RandomEmission's spread).
- DONE (druid_500 / druid_520 MATCH): Lightning.Process, TrackTarget and CreateProjectileOnInterval
  run in process-list (creation, uid) order when bolts are out: Game::lightning_phase(bound) runs
  the bolts made before each seeker / interval projectile first (a bolt that has hit or bounced
  isn't due again in the frame, so the later full pass is safe). druid_500 rt 1546: Tornado 2205
  loses Zebra 2148 to the earlier Lightning 2195 and flies straight; druid_400 rt 2073: Ball 778
  looks before Lightning 1242 pops the Black beside it and finds nothing.
- DONE (druid_400 to rt 2369): a freeze sets a non-MOAB model's speed to its own (0), and
  MoveWithWind steps by BloonModel.speedFrames, so a frozen carried bloon holds still (rt 2220). A
  carried copy made in a Process (a lightning pop, after the moves) steps on the next frame; only
  collision-pass copies wait a frame (rt 2250). Such a copy is `unplaced` (not in the grid until
  its next fill); a carried bloon clears that at its MoveWithWind Process, not only at a track
  move (rt 2267: thorns hit both frozen Greens).
- DONE (Druid 27/34, druid_502 matches): interval shots run in uid (process-list) order even
  with no bolts out (rt 1569: Superstorm 1205's ball spawn draws before Ball 2252's bolt). The
  interval target sees the frame-start filing: a bloon blown off this frame (wind_since this
  frame) is still on its segment and not on the off-track list; off-track ones only within range
  + their radius (the BloonGrid query; druid_400 rt 2369). A spawn without a target turns from the
  emitter's direction as atan2(x, y) of its velocity in the game's frame (rt 1629: one float step).
- DONE (druid_upgrades_r30 matches, Druid 28/34): an attack lists its weapons in creation order
  (Attack.UpdatedModel keeps those it had and adds new ones after; WeaponState.seq), which is how
  the W lines number them. HYPOTHESIS P-ROTLIST: RotateToTarget.Process (@0x180dd80d0) turns the
  tower while a weapon in its cached list is in its throw, and a weapon an upgrade added isn't in
  that list, so its throw turns the tower only as it starts (rt 2547-2549: the 5-1-0 Superstorm's
  throw holds its facing). WeaponState.initial marks the placement weapons. Every tower's upgrade
  recording still matches.
- DONE (Druid 29/34): each lightning shot does its bounce search or its hit in its own Process,
  in creation order (Game::lightning_phase runs lightning_phase_one per uid; the pass is
  idempotent). druid_400 rt 2625: bolt 2577 pops a Black before bolt 2587's search picks the Green
  it became, so 2587's family holds the Green's layer and 2587 can take the Black's copy at 2629.
- DONE (Druid 30/34, druid_420_last matches; druid_502_strong bloons + weapons exact):
  - Bloons and projectiles share a creation count (cseq): a lightning Target with the shot's own
    born stamp but made after it (a copy its first hit made) is hit where it stood (420_last rt 2766).
  - A frozen Target newer than the shot is moved after the hit too: if the hit thaws it
    (SpawnChildren.CreatedChildren depletes charges by DamageResult.changeInLayers, Yellow -> Red
    = 3) it steps that frame (420_last rt 3028).
  - CreateProjectileOnInterval's off-track candidates: any carried bloon in a grid cell of the
    square range around the shooter, no distance of its own (502_strong rt 1903: one 52 away taken
    at range 43; druid_400 rt 2369: one 62 away in a cell outside left).
- DONE: HYPOTHESIS P-OFFCELL: the interval target's carried candidates, within one grid cell, the
  later-filed first (502_strong rt 1903: Greens 2845 / 2854, ranks 1 / 2, 2854 taken; bloons and
  weapons exact there now). A lightning bounce skips bloons not yet moved (`unplaced`: Bloon.Move
  sets the path Path.Process files by) unless carried (420_strong rt 2625: a pop's copy behind the
  entrance left; 420_strong to rt 3121, 420_close to rt 3357).
- OPEN: 502_strong rt 2112, a Superstorm ball one float step off after 95 frames: its spawn base
  rotation from atan2 of the storm's velocity; atan2 of velocity / speedFrames fixes it but breaks
  502 / 502_last the same way, so neither is the game's (find the storm's own direction).
- DONE (Druid 31/34, druid_400 matches):
  - A lightning bounce's carried candidates, within one grid cell, in the bucket's fill order
    (ggrid slot): 420_strong rt 3180 (4361 slot 0 over 4245 slot 2), druid_400 rt 2252.
  - HYPOTHESIS P-OFFSTRONG: a Strong attack's off-track walk takes the strongest (danger), grid
    order among equals (420_strong rt 3121: carried Yellows over the Reds beside them).
  - Removed "blown off this frame stays on its segment": 420_strong rt 3419, a Red a Tornado blew
    that frame is a Ball Lightning's off-track target (druid_400 rt 2369 is the grid-cell square).
- DONE (Druid 32/34, druid_420_close matches): a lightning bounce's carried candidate is ranked by
  the grid cell of where it is at the bolt's turn in the process list: moved if its MoveWithWind
  (wind_since) comes before the bolt, else at its frame-start spot (prev). 420_close rt 3435: a
  Yellow picked up after the bolt was made, moved out of the bolt's cell, is still taken first;
  druid_320 rt 3113 (the older carried Blues, moved) still fits. (The ggrid cell alone broke 320.)
- NEXT: 420_strong rt 3456/3457: the game's thorn 5718 (radius 0, pierce 1, at -100.69, -21.04
  after its move) destroys Red 5620 (at -91.07, -22.9, radius 8: 9.8 apart) in the collision pass,
  so bolt 5650's bounce finds nothing; the clone's thorn misses it (grid_hit false), and the bolt
  takes the Red. Work out what puts them in reach (the bloon's spot at the pass, a swept test, the
  grid's shared-cell rule) before changing anything. LEAD (2026-11-09): the thorn (speed 340, 5.67 a
  frame along D 0.6837 / 0.7298) does pop it (H health is after the hit, HB "True" = destroyed).
  Endpoints: 9.8 from the Red's spot then (-91.07), 8.16 from its frame-start spot (-92.74); the
  thorn's next step swept against -92.74 comes within 7.07 (< 8). Check Projectile.CollideBloons /
  CollisionChecker for a swept or look-ahead test before porting. 420_close rt 3436. DBGE=1: "DBGAIM throw / interval /
  offtrack / hit / bounce" (bounce prints each candidate's segment-point distance and the range).

## Druid 22/34 (2026-11-08)

- SOLVED druid_320 rt 3394 (druid_320 MATCHES). SimRecorder now logs wind-carried bloons: "WC id
  offTrackCount x y distance" as each frame starts, "WM bloon model speedFrames x y" after every
  MoveWithWind.Process, "BO id offTrackCount" in the frame's bloon dump (a Harmony patch on
  Bloon.Degrade broke the game: its trampoline throws, so degrades never happen; don't patch it).
  Fresh probe recording pending/druid_probe/druid_320w (matches).
  - A carried bloon steps in its MoveWithWind behaviour's Process, whose place in the process list
    is its pickup (WM lines interleave with the bolts' CB hits, old bloons stepping after newer
    bolts). A lightning Target picked up after the bolt was made is hit at its frame-start spot and
    steps after at what it has become (rt 3394: two Yellows turned Blue step 0.729); one picked up
    before steps first (probe rt 3394: Green 5240 steps as a Green, then turns Red; rt 2838). No
    degrade redoes a step that is done. Bloon.wind_since = pickup time x 4 + phase (the first child
    keeps it, other children of a carried pop get theirs at the pop).
  - The lightning's carried candidates go in collisionChecker.BloonGrid query order from the bolt:
    cell rank of where each one is now (moved this frame), same cell by creation (INFERRED). Probe
    druid_320w rt 3113 (2810, 3161, 3152 in cells (7, 3), (8, 3), (8, 4)) and druid_300 probe b rt 875
    (Red 875 a cell nearer than 790; same start-of-frame cell) both fit; factory-list, pickup-order and
    object-number orders each fail one of them.

## Druid 21/34 (2026-11-08)

- Re-recorded with seeds into research/dumps/recordings/pending/druid (old unseeded ones in
  pending/druid_old). The full regression now includes `druid`.
- DONE: OffsetModel (thorns, range 45): Offset.ProjectilesCreated (@0x180c7fa10). After the
  RandomEmission has made all five (three NextDouble each: offset direction, radius, rotation),
  each thorn in turn gets angle = Next(0, 1000) x range / 1000 - range / 2 + angleOffset. Its
  direction is turned by it (Vector3Boxed.Rotate) and its rotation + it. 000 / 000_* / 001 / 010
  / 020 / 100 match.
- DONE: LifeBasedAttackSpeed.GetRate (@0x180c7bfb0): rate / (baseRateIncrease + 1) at or above
  calculateFrom (Attatched @0x180c7bf20: the lives then, clamped to 0..Simulation.startingHealth),
  under it / (min(lost, lifeCap) x ratePerLife + 1 + baseRateIncrease) (002: 66 -> 60 frames).
- DONE: DamageBasedAttackSpeed (OnBloonDamaged @0x180d19ee0, Process @0x180d1a0a0, UpdateRate
  @0x180d1a160): currentDamage accumulates, stacks = (int)(currentDamage / threshold) clamped to
  maxStacks (nothing taken off per stack); idleFrames after the last damage it is re-rated and
  zeroed; each stack's mutator is a rate / (1 + stacks x increase). HYPOTHESIS P-OWNDAMAGE: a
  hit counts its damage at most the health down the hit bloon's own line, not what the copies
  took (005 rt 931-963). 002 003 004 005 match.
- DONE (030 032 040 match): the Jungle Vine attack's filters. FilterOutOffscreen
  (@0x180c3f5c0): Map.IsPointOnMap of the bloon, with its radius as border when
  includeBloonRadius (0-3-0 has both, so its centre must be on; 0-3-2 has only the radius one).
  FilterWithTagsModel (the list form, inclusive Moabs / Frontier: no MOAB-class) exported like
  FilterWithTagModel.
- Open: tornado 3xx+, 05x (Spirit of the Forest: 050 bloon-exact to rt 157), 4xx/5xx.
- Spirit of the Forest PORTED (2026-11-08):
  - SpiritOfTheForest.Initialise (@0x180d93d40) / GeneratePositions (@0x180d93560): every second
    path segment (0, 2, 4...), not bloonsInvulnerable, gets two NextDouble draws (x, y: point +
    d x offsetMax - offsetMax x 0.5), kept when on the map. The Tutorial has 184 segments: 184
    synced draws at placement (before the recorder opens its file, so unlogged; the clone's
    draw 185 is the recording's first).
  - Process (@0x180d94c20) / Update (@0x180d95240): currentRadius starts at the model range, +=
    round frames x amountPerFrame (0.05) to circleRadius (360); while it is over
    currentGeneratedRadius by more than generateRadius (6), the kept positions in the next ring
    (over gen^2, under (gen + 6)^2 from the tower) each AddObjectAtPosition (@0x180d92f10: three
    NextDouble: object, rotation, scale), gen += 6. Rings every 120 frames (rt 180, 300, 420...).
  - DamageOverTimeZones (Far, Middle, Close, in that order): ranges currentGeneratedRadius, min(100,
    gen), min(50, gen) (GetRangeMiddle / Close @0x180d93c90 / @0x180d93c60). Zoned<Bloon> runs
    before the round's bloons move: a centre within range (off the map too) gets the mutator, a
    DamageOverTimeCustom (triggerImmediate, distributeToChildren; damage + additive on its tags);
    out of range, BloonExit takes it off. Mutators go in at Mutable.AddMutator's count / 2 slot,
    and pass to children through MOAB pops (rt 153 / 154).
  - Bloon.Process after a DamageOverTime degrades the bloon goes on down the (kept) behaviour list:
    a later DoT that is due ticks the same frame (rt 153: Middle pops the MOAB, Close hits the
    Ceramic it became).
  - Zoned.Run keeps inZone: BloonEnter only for a bloon newly in, BloonExit only for one it had in,
    so a copy born outside keeps the mutators it copied (rt 158). BehaviorCreated: a spawned bloon
    enters at once (rt 156 / 157).
  - A DoT continuing after a degrade goes in behaviour (seq) order, not mutator order (rt 157).
  - Within one Damage every copy copies the bloon first hit ("copy ... from 6701" for all four of a
    RainbowRegrow's): a copy made in the same Damage keeps its source's (already copied) order
    (rt 2933); across frames a copy's copies are copy_order'd again (rt 2935).
  - ActivateAttack.Activate (@0x180e01df0) with isOneShot / processOnActivate runs its weapons once
    at the activation; lifespanFrames 0, it then RemoveProcess: Vine Crush used with only a MOAB
    about never fires (the old 1 s grace stays for other one-shots).
  - druid_050 MATCHES.
  - SimRecorder now logs "BD id index lastTick model" for every DamageOverTime behaviour and lists
    Spirit mutators in the "S" line (ground truth for the rules below; druid_052 re-recorded with
    them, extra probe recordings in pending/druid_probe).
  - A zone's mutator id is mutatorId, or the zone model's name when that is "" (0-x-2 / 2-x-0's Middle:
    "DamageOverTimeZoneModel_MediumSpiritOfTheForest", not in BloonManager's keep list, so a MOAB pop
    strips it: druid_052 rt 142).
  - PostDegrade for every copy of one Damage uses the first-hit bloon's DoTs (its last one's
    lastTick), not an intermediate copy's (druid_250 rt 154). A DoT continuation skips behaviours made
    this frame (druid_052 rt 143).
  - Open: druid_052 rt 285, the Jungle Vine fires in the clone at a DoT-popped Blue (1543) the game
    never takes, though it later takes 1570 with the same history; 1543 stays in the path's
    bloonsList after it is destroyed at 309. The two Blues' state (position, BD, S) is identical
    at 299 and 318; rateFrames stays 142 and the thorn W0 keeps its 60. Not explained yet.
  - Lightning bounces search in process-list (creation) order, not the projectile factory list's
    (which a swap-remove reorders): probe druid_200 rt 2026 MATCHES with it.
  - SimRecorder probes: "LG proj hitTarget currentDelayFrames shared:.. collided:.." per lightning,
    "BL bloon layerId lineage". Probe recordings: pending/druid_probe (druid_200 matches; druid_300 /
    druid_300b with LG, 300b also BL).
  - The search rule from the decompile (BloonManager.GetTargets @0x180fcacc0 -> Targetting.GetTargets
    @0x180fdbe70): (1) Targetting.GetGlobalBest (@0x180fdb5f0): the path's cached best for the type,
    if on a fetched segment and passing the BloonFilter, goes first (AddTemporaryTarget); (2) the
    brackets of the path segments within range + 40 (constant 0x183e4ff98), sorted by the type's
    comparer, each bloon taken with NO distance check unless MOAB-class (CanHitMoab); (3) then the
    off-track (wind-carried) bloons (pathManager +0x69 / list at +0x120). Tried in the clone: range
    + 40 segments without the global best breaks druid_200 at 306; "range + 2" by position fixes
    300b rt 319 (Green 719 at 87.19 taken) but not probe 200 rt 2716 (Green 2163 at 87.9 left by
    2442, taken by 2454: likely 2442's own collidedWith through the lineage; check with BL).
  - PORTED: each fetched segment's bracket is flagged PathSegment.IsInRange (@0x180f6ced0: segment
    point within range + 2); a bloon of a flagged segment is taken whatever its own distance, a
    MOAB-class one of another through its circles; wind-carried (off-track) bloons come after the
    brackets, by position within range + 2. targetLast off (+0xa8) matches none of First / Last /
    Close in GetTargets, so the brackets stay in fetch order (entrance first). The global best is
    not ported (no cache entry for that type, INFERRED). druid_300 probes now to rt 497 / 651 / 725.
  - Next, druid_300 (probe b) rt 494: the thorn attack starts its throw (W0 anim 509) with the tower
    turned from 61.14 to -2.73 in the game, 33.6 in the clone, then turning about -3.8 a frame
    (clone about -3.0). The candidates are wind-carried Greens circling the tower 8-21 away (distance
    173.6). The RNG stays aligned to the end, so it is the thorn attack's target / turn against
    carried bloons (Targetting's off-track list for tower attacks?), not a draw.
    Solved the aim: the game's rotation is exactly atan2 from (tower + 10 / tan60) to Green 1056's
    previous-frame position (the clone's RotateToTarget formula), so only the target choice
    differs. The four carried Greens tie at distance 173.6 (the Lead is sharp-immune); the
    tie-break is likely their wind_seg / path rank.
  - FIXED: a tower attack's off-track pass takes the newest carried bloon by creation (id), not by
    reused factory slot (P-OFFTRACKORDER's obj): rt 494, the thorns take Green 1056. ninja stays
    34/34.
  - FIXED: the lightning bounce takes carried bloons after the brackets within range + their radius
    (rt 875: a Red 93.5 away at range 86), newest factory object first (obj; by id breaks rt 737).
  - REPLACED the id order: Targetting.GetTargets walks the off-track bloons through
    collisionChecker.BloonGrid's query (sim + 0x120 -> +0x60), so a tower attack's off-track pass now
    uses CollisionGrid query order from the tower (`grid_query_key`, the instant-hit sort): probe
    druid_300 rt 648 (oldest of four carried Pinks) and probe b rt 494 (newest of four Greens) both
    fit. The lightning's carried candidates keep factory-object order (grid order breaks probe b rt
    879).
  - A bloon whose wind ended this frame is in neither list for the lightning (Bloon.wind_end; probe b
    rt 3046).
  - Probe druid_300 MATCHES; probe b is bloon-exact, positions to rt 3489 (a thorn 0.07 off).
  - One RotateToTarget per attack, at the attack's Target: the first of the attack's weapons in its
    throw (counted from the frame its throw starts) turns the tower, and a later weapon releasing
    during that throw shoots from that facing at that weapon's target (druid_300 rt 724-726: the
    lightning lands on the thorns' Pink; druid_205 rt 172: the thorns keep their own target under
    the lightning's later throw). druid_300 MATCHES.
  - Lightning hits go one shot at a time in creation order (each its own instant pass): druid_320
    rt 2148, two lightning pops' copies listed in their shots' order.
  - TrackTarget's validity includes the projectile's FilterBloonIfDamageTypeModel (cant_hit):
    druid_320 rt 3060, the tornado (can't hit White) seeks a Blue past a nearer White.
  - druid_320 now to rt 3394. There a carried Yellow (5004, also 5087) popped to a Blue by a
    lightning split (5633, newer than the bloon, so hitting in its Process after the bloon moved)
    moves that frame at Blue speed in the game (0.73) and Yellow speed in the clone (1.66). The
    tornado 5369 also touches it that frame (H lines, no pierce change). Next: re-record 3-2-0 with
    the probes and log MoveWithWind state (offTrackCount, the wind's speed) per carried bloon to see
    whether the degrade re-attaches or re-runs the move.
    Tried (reverted, uncommitted): MoveWithWind has only its model (field_offsets), so the step is the
    bloon's model speed when it moves. (a) Moving a carried lightning Target after the hit (as a newer
    Target) fixes rt 3394 (bloons exact to 3570) but breaks rt 2838, where a carried Blue the bolt
    destroys was hit at its moved spot (the bolt sits at -85.578, the moved position). (b) Redoing
    the move for a carried Target the hit degrades: the clone's `prev` already equals the moved spot
    for carried bloons, so the redo must start from the frame's start (cell_pos is a candidate,
    untested). Both cases fit "move first, and a degrade by a later bolt redoes the step at the new
    speed", or a degrade that resets the position to the frame start; a probe recording should settle
    it.
  - druid_300 (probe b) was exact in positions to rt 3046 before these (weapons same). Still open: the pending
    druid_300 (rt 725), probe druid_300 (rt 651), 3-2-0 (497 bloon frames), 4xx / 5xx.
  - Open, druid_300 rt 319 (3-0-0's lightning with the tornado): the bounce search of bolt 817 at
    -149.07 takes wind-carried Blue 590 / Red 599 (distance 173.6, blown back since before 296);
    the clone's search skips carried bloons (`b.wind.is_none()`) and finds none. Allowing them
    breaks rt 315, where the game's search from -90.11 takes Lead 810 and Pink 801 and leaves 599
    (34 away, least far along) out. Neither the wind state nor the lineage differs between 315 and
    319: look at the segment GetTargets files a carried bloon on (wind_seg) against the search's
    segment range next.
  - BloonEnter adds the mutator even when the bloon has one with that id (a copy entering): a second
    entry at count / 2 that only shapes the mutator order (behaviours are one per id, the old one keeps
    its lastTick). druid_250 rt 154 (S lines [Far, Medium, Close, Far, Close]). druid_250 MATCHES.
- Lightning PORTED 2026-11-08 (druid_200 exact to rt 1680, weapons same). Game::step_native's
  lightning block after the bloons move:
  - It stays at the eject point when made and isn't Instant-followed.
  - Its hit is in a pass of its own after the move (children start where the bloon is, not
    `fresh`). A Target newer than the shot is put back to its start-of-frame spot for the hit,
    then moved as what it became.
  - It sits where it hit. delayFrames later it looks within splitRange (First / Last order,
    off-map too, past its group's sharedCollidedWith = all hit / picked layers of the shot and
    its splits): the first is its Target, further ones (up to `splits`) are split copies there,
    all hitting next frame; none, it goes. A shot that has hit nothing goes when its Target is
    gone.
  - The P-LIGHTNING retarget export is gone (`lightning_split`).
  - The bounce search order: targetLast off takes the TargetType static at +0xa8, which behaves
    as Last (INFERRED, rt 1679: the two least far along in range).
  - sharedCollidedWith is one list per family, appended by every bounce search's picks (not the
    first Target). A search excludes its own collidedWith plus that list; splits start with an
    empty collidedWith (rt 306 / 310 / 1683).
  druid_200 MATCHES.
- Lightning, from the decompile of Lightning.Process (@0x180cc84d0):
  - LightningModel: delay 0.05 s (delayFrames at +0x48), splitRange (+0x30), splits,
    targetLast (+0x4c: TargetType First or Last).
  - Process, while not hitTarget: currentDelayFrames -= 1, and nothing until it is <= 0. Then
    BloonManager.GetTargets from the projectile's position, splitRange, BloonFilter. The first
    target is the projectile's Target (its layerId into sharedCollidedWith); each further one
    gets a CreateSplit (also into sharedCollidedWith). A valid Target: currentDelayFrames =
    delayFrames, hitTarget = 1, projectile.SetTarget (vtable 0x7e8). None: the projectile goes
    (0x808).
  - With hitTarget: the projectile's Target (0x7d8); invalid, it goes.
  - Recording druid_200 rt 22-23: lightning 466 is made at the eject point at 22 (P line). It
    hits Black 419 on frame 23 after the Black has moved at Black speed (Yellows at 194.22 /
    185.62), so the damage is in its Process (after the older bloons move), not the collision
    pass. The clone hits in the collision pass, before the move (194.95 / 184.69).

## Boss set (pending/gaps_boss *_druid_*, 2026-12-14)

- P-BOUNTYUSE (VERIFIED-DECOMP CashPerTowerInRange.Activate @0x180e1d820): Ability.Activate runs
  every AbilityBehavior's Activate, so Jungle's Bounty pays its cash (and BonusLivesOnAbility its
  lives) whenever it is used, not only at round end. Spirit of the Forest's PassiveAbility has
  cooldown 0, so ability_auto uses it every frame: +120 per frame (*_druid_050, rt 2 on).
  Activate(false) also stops at CashPerTowerInRange.CanUseAbility (P-BOUNTYCANUSE).
  Harness: the first F line's cash already holds the first frame's AB use, so the clone takes
  that cash after its own first frame (RRBTD6_NO_FIRSTCASHAFTER).
- P-WRATHBOSS (VERIFIED-DECOMP BloonManager.UpdateBloonCounts @0x18130bbf0,
  GetTotalRbeOfActiveBloons @0x18130b8f0, DamageModifierWrath.GetDamageAdditive @0x180fdb900):
  Avatar of Wrath counts bosses (GetTotalRbeOfActiveBloons(true)); a boss adds its model's
  maxHealth (+0xb8), other bloons GetTotalLeakDamage. *_druid_005 rt 84: bolts deal 9 (4 + Lych's
  14000 / 3000) to the MOAB. Note the decomp adds the model value only (no damage taken off), so
  P-ACTIVERBE's "less the damage taken" for ordinary bloons is still a HYPOTHESIS against it.
- P-INTVINVULN: CreateProjectileOnInterval's GetTarget (Targetting.GetTargets) skips invulnerable
  bloons; the spawning boss (Invulnerable mutator) is never a Superstorm ball target
  (*_druid_500: the clone's Superstorm threw at Lych at 102, the game's none until much later).
- Result: gaps_boss 250 -> 257/594 (newly match lych / phayze / vortex / bloonarius _druid_005, lych / vortex /
  dreadbloon _druid_500); nothing newly differs over gaps_boss bad lives types_t20 types_t62 mkt_magic scrapper druid
  druid_probe _scrapper_582, root druid 38/46. *_druid_050 now first differ at rt 183-1037 (Lych / Blastapopoulos health,
  Phayze / Dreadbloon pierce 9999999 vs 9999998 at (-157.9, -22.9) rt 1037: next leads).
- DONE 2026-12-15 Vine Crush (0-4-x / 0-5-x ability; every types_t* druid_040 matches): MultiInstantEmission
  (amount 10 / 20) emits one instant vine per target of the attack's First supplier (P-MULTIINSTANT),
  each grab's limiter on the ability weapon's own JungleVineLimitProjectile (P-VINEOWNWEAPON), the
  vines (cantTargetMoab, radius 4) meet only bloons in their own grid cell (P-INSTANTGRIDMARGIN), and
  ability_auto waits for a target its filters pass (offscreen, Lead immunity: P-CANCELFILTERS).
  Details in history/sim-fixes-done.md.

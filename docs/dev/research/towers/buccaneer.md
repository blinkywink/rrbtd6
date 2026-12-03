# Buccaneer

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Buccaneer 34/34 (2026-11-08)

- The 34 seeded recordings are in research/dumps/recordings/pending/bucc (old unseeded ones in pending/bucc_old).
  All 34 match.
- Done: broadside. RotateToTarget turns the tower to the target's rotation + additionalRotation
  (-90) in game degrees; the eject point turns with the tower; EmissionRotationOffTowerDirection
  (@0xc3c3c0) sends the shot at the tower's rotation + offsetRotation.
- Open, the secondary gun (FireWhenAlternateWeaponIsReady + FilterTargetAngleFilter). From the
  decompile (FilterEmission @0x180c76350):
  - shareFilterTargets: the result is re-evaluated only when clock - timeOfLastTargetUpdate >
    minTimeBetweenFilterTargetsFrames (56), else the cached lastFireResult; it is shared by the
    tower's filters.
  - It walks Attack.GetTargets: a target passes if Vector3.AngleBetween(bloon - tower, Rotate(up,
    display rotation + baseTowerRotationOffset)) is strictly inside +-fieldOfView/2.
  - FireWhenAlternateWeaponIsReady: set_FireWeapon (@0xc77eb0) lasts until clock + 1; Process
    clears it after that; EmissionStarted clears it; its FilterEmission comes first in the list.
  - Unresolved, recording bucc_001: at rt 2170 the game holds the secondary off with a Yellow 70.4
    away at -43.6 flat (it passes in 2D); at rt 538 it fires with a Yellow 70.5 away at -44.5 flat
    (it fails in 3D with z 20). So it's neither plain 2D nor 3D with the bloon at 20. Check what
    Attack.GetTargets holds (which bloons and positions) and the display rotation (+0x70 display
    behaviour).
  - DONE 2026-11-07 (bucc 10/34): the filter goes over Attack.GetTargets. With no target
    supplier list that is GetVisibleTargets (the clone's visible_spot: track segments in range + 2),
    with a flat angle; 3D with the bloon's height loses recordings. The 56-frame cache didn't change
    any recording.
- DONE (040/050/052/250 match): MOAB Takedown is a real hook (Game::hooks_step, after the bloons
  move: LinearTravel out in 3D, kill at the snap, back at 2.5/frame, gone within 6), the round end
  waits for it, and it counts as the ability weapon's throw. Grape Shot's
  EmissionArcRotationOffTowerDirection: the arc is built round the tower and each shot turns by the
  offset after (read back from its direction). The angle filters share one result for 56 frames
  (shareFilterTargets).
- DONE: DamageModifierForCashAmount, one per stackId (the last whose threshold is met), applied
  after the tag modifiers (004 / 005 match).
- Open: 010 020 032 320 (the secondary gun's rotation, below), upgrades_r30, and the Aircraft
  Carrier family 400 420_* 500 502* 520. Recording bucc_400: the planes are sub-towers flying
  FighterPilotPattern* paths (towers 1 and 2 throw 72 / 85 times in the game, 184 / 180 in the
  clone, from rt 31); the ship's own darts (weapon 0) never fire in the clone. A port of its own.
  Findings (bucc_400):
  - The ship's dart attack fires from rt 427 at rotation 0. The carrier doesn't turn; in the clone
    the planes kill everything first.
  - Each plane is a sub-tower (W ids 249 / 440 / 766) with three weapons: rate frames 13, 72 and
    180. W's position stays at the spawn spot (-2.8, -1.04).
  - Weapon 1 (72) first fires at rt 3: an 8-way radial burst (rotations 180, -135 ... 135) from
    (-2.8, 8.958549) at z 257, each dart 1.667 a frame outward (P 300-349, rt 28).
  - The clone's planes throw 184 / 180 times vs 72 / 85: rates or weapons are wrong. Start from the
    BuccaneerPlane TowerModel's weapons and the FighterPilotPattern* paths (P-FIGHTER is a stand-in).
  - BuccaneerPlane (create_tower from the "Plane Spawner" attack, max 3): air speed 50, accel 105;
    air_modes exported empty, so the FighterPilotPattern{First,Close,Last,Strong} paths aren't
    exported. Attacks: twin darts (0.21 s, markers +-2.5, no target types: fired by a filter like
    FilterBloonsToWithinAngle; the game throws 72 times vs the clone's 184), Radial 8-way arc
    (1.2 s), Anti-MOAB missile (3 s, targets First...). Port the pattern movement and the dart
    filter first.
  - The plane's dart attack has FighterPilotPattern{First,Close,Last,Strong} (offsetDistance 25) as its
    target suppliers (Initialise @0x180db72b0, GetTarget @0x180db7180, GetTargets @0x180db7230,
    GetPursuitDestination @0x180db7030, SearchForTarget @0x180db73f0, IsBloonValidAndCamo).
    Its AirUnitModel has FighterMovementModel (maxSpeed 50, turningSpeed 0.035,
    minDistanceToTargetBeforeFlyover 40, distanceOfFlyover 75, bank 70 / 0.025, roll 2.3 s /
    run-up 100 / every >= 12 s / chance 0.02 a second, loop 4.6 s / run-up 100 / >= 20 s / 0.015 a
    second / radius 36.6). FighterMovement.Process @0x180d23c90 (it inlines ApplyMovement
    @0x180d22930): Quaternion.AngleAxis turns, Math.LerpAngle, Math.TruncateVector3, flyover state,
    and barrel-roll / loop checks (lastTimeCheckedForABarrelRoll: check whether those draw synced
    randoms; R lines in the recording). Init @0x180d233a0.
  - The radial attack has fireWithoutTarget; the missile attack targets with *AirUnit suppliers
    and an attack offset (-199.1, 743.1).
  - PORT SPEC (decompiled 2026-11-07):
    - FighterMovement.Process each frame:
      - timer += 1; outside a flyover, every updatePathTime frames (Init) take currPath =
        supplier.GetPath() = [GetPursuitDestination()]: SearchForTarget's attackTarget position,
        else the parent tower's position. It keeps a valid target for 15 frames, then searches
        again: BloonManager.GetTarget from the parent tower's position, infinite range, the
        pattern's mode (First / Close / Last / Strong), the attack's filter.
      - target = currPath[0], or flyoverTarget while flyoverEngaged; TruncateVector3(target, 3).
      - dir = target - pos.
      - newRot = Math.LerpAngle(transform rotation, get_Rotation(dir), turningSpeed 0.035):
        d = (b - a) - floor((b - a) / 360) x 360, clamped to [0, 360], minus 360 if over 180;
        a + clamp01(t) x d.
      - rotation = Rotate((0, 1), newRot); pos = Truncate3(pos + rotation x (maxSpeed x 1/60));
        transform rotation = get_Rotation(Truncate3(rotation)).
      - If Distance(old pos, target) <= 40 (minDistanceToTargetBeforeFlyover): when not in a
        flyover, start one with flyoverTarget = pos + Rotate((0, 1), rotation) x 75 x
        (_UNK_183e4fc3c); otherwise the flyover ends.
      - Barrel rolls are deterministic and display only.
    - TruncateVector3(v, n): (float)(Math.Truncate((double)(v x 10^n)) / 10^n) per component.
    - Darts: AttackFilter FilterTargetAngleModel (fov 90, offset 0, the plane's rotation) +
      FilterInvisible; target = the pattern's attackTarget when Attack.FilterTarget passes.
  - PORTED (2026-11-07):
    - Game::fighter_step / fighter_search; the plane doesn't move on the frame it is made; no
      on_map filter in the search (the MOAB entering counts).
    - The plane's shots fire along its rotation (FireFromAirUnit), no seek-launch.
    - Twin darts: shot k from marker k.
    - Accelerate comes after the move and grows speedFrames / turnRatePerFrame for tracking shots.
    - bucc_400 is exact to rt 147.
  - bucc_upgrades_r30 progress (2026-11-07):
    - P-NEWWEAPONS: weapons an upgrade adds to a kept Attack get their own place in the process
      list (Tower.weapon_born): they aim after the bloons have moved (the 1-1-0's Grape Shot at
      rt 547).
    - RotateToDefaultPositionTower.OnUpgraded (@0x180d86c70): reaching tier 4 / 5 turns the
      tower to 0 by RotateTower((0 - rot) x Deg2Rad), leaving 3.8146973e-06.
    - Aircraft Carrier (RotateToTarget rotateTower off, EmissionRotationOffDisplay): the parallel
      darts are laid out on the tower's rotation and sent at the display's rotation + 90; the angle
      filter reads the display's rotation (Tower.disp_rot).
    - Carrier display (RotateToTarget.ApplyRotation @0x180dd7930, rotateTower off): the attack's
      transform turns to tower + ((additionalRotation + target rotation) - tower). The shots go at
      display - offsetRotation (main -151.11, secondary 28.889 for a display at -61.11). The main
      darts are laid out on the tower's rotation; the angle filter's facing is display + base.
      bucc_upgrades_r30 is exact to rt 1364 (then a plane shot one float step off, like bucc_400 rt
      147).
    - Lead for the plane drift: the path point is the target bloon's position when the plane reads
      it. In the game, a bloon older than the plane has already moved by then and a newer one hasn't;
      the clone reads every bloon before the move (move_air runs before the bloons move, and must
      stay before the plane's attacks). TRIED (2026-11-07): running fighter_step in the towers phase at the plane's
      place after process_bloons_before(its earliest attack stamp), once a frame before its position
      is read. It is worse (bucc_400 rt 110, upgrades rt 1312), so not that.
    - SOLVED with the FM probe. SimRecorder now writes "FM tower x y rotX rotY targetX targetY timer
      flyover" for each FighterMovement every frame; bucc_400 was re-recorded with it.
      - The plane moves after the towers' attacks each frame (from the frame after it is made),
        before the bloons move.
      - Its path point reads a bloon newer than the plane where it was at the frame's start (prev
        if the towers phase already moved it); an older bloon where it is now.
      - The radial ArcEmission (no useAirUnitRotation) goes from 0, its eject point still turned
        with the plane.
      - Planes 1 and 2 now match the game's FM lines every frame.
    - DONE: SubTowerFilter.FilterEmission counts live createdProjectiles + createdSubTowers.
      (P-SPAWNPROJ, "counts for 90 frames", is gone: 2026-11-08 below.)
    - DONE: the plane tower's own Rotation stays 0 (W lines); only the air unit turns.
      - The eject point turns with the plane (FireFromAirUnit.EmitPosition).
      - The FighterPilotPattern darts leave along the plane's heading.
      - The missile and the radial leave from 0.
    - DONE: TrackTarget validity uses the projectile's tag filters (the missile lets go of a MOAB
      that became a Ceramic, rt 311).
    - Next, bucc_400:
      - DONE (default): the carrier's darts go at display + offset, laid out normally. bucc_400 is
        now exact to rt 452 (positions), while bucc_upgrades_r30 drops back to rt 1306 (its first shot
        after the upgrade went the other way; RRBTD6_CARRIER_FIRST=1 brings back the old rule:
        display - offset, laid out on the tower). Find what makes that first shot differ.
      - Was rt 427: the carrier's first dart pair. The game sends it at -21.56, laid out along -21.56,
        i.e. display + 90 for display = target - 90. In bucc_upgrades_r30 rt 1306 the same 4-x-0
        weapon went at display - 90, laid out on 0. The two disagree under one rule; maybe the
        display rotation's state matters (it rotates every frame, onlyRotateDuringThrow off, and the
        4-1-0's was new at the upgrade). Add a probe of the attack display's rotation (Attack's
        transform +0x84 / world) per frame, like the FM line.
      - DONE 2026-11-08, bucc_400 MATCHES (all 3600 frames):
        - SearchForTarget's BloonManager.GetTarget is GetTargets(count 1). For First / Last it
          takes the path's leading bloon (Path.bestFirst, furthest along) before the segment
          order. Plane 2 at rt 452 took the Pink furthest along of four on one segment.
        - The twin darts are made in marker order on every throw: the first at marker 0 (+2.5).
          The collision pass takes them in that order (rt 416 / 466).
        - Note: the H / M / X lines after a frame's dump belong to the next frame.
      - DONE 2026-11-08, bucc_500 MATCHES (re-recorded with FM lines, as were 420_* 502* 520
        upgrades_r30):
        - EmissionWithOffsets.rotateProjectileWithTower (Emit @0x180c3d170) is off on the 5-x-x
          planes: each dart goes along the flat line from the plane to its Target (exported as
          Emission.with_tower).
        - SubTowerFilter.createdProjectiles holds pooled Projectile objects. FilterEmission (only
          as the weapon is ready) drops those whose RootObject.isDestroyed is set. A flushed object
          taken by a newer projectile (Factory: the last flushed first) counts again while that one
          lives. The third plane comes 91 / 101 frames after the second (a radial dart's object).
          Game::proj_obj / proj_pool; a projectile the clone's projectile phase ended this frame
          still holds its object at the tower's turn (proj_objs_start).
      - DONE 2026-11-08 (bucc 27/34; 502 502_close 502_last 502_strong 520 420_last match):
        - The planes' FighterPilotPattern follows the carrier's targeting (the plane tower's own is
          Pursuit), and uses its attack's camo filter (the 5-0-2's planes see camo).
        - Close is GetClosestTarget: the nearest track segment from the carrier that holds a
          bloon, its first in list order (as TrackTarget's seek_pick).
        - ArcEmission.useAirUnitRotation (4-2-0 / 5-2-0 planes' grape arc): round the plane's
          rotation, not 0 (exported as Emission.air_rot).
      - DONE: track_targets runs after the bloons' DoT damage (an older bloon's DamageOverTime ticks
        before a newer dart's TrackTarget; 420_close rt 1750, a dart whose Green burned up flies
        straight). bucc 28/34.
      - DONE (bucc 29/34): Strong for the planes is Targetting.GetTargets' Path.FindBestBloon (per
        path in list order, highest danger, ties to the one strictly further along), on the
        distances as the frame began (Path.Process files them then; 420_strong rt 400: a White 0.5
        ahead of a Black listed first). The carrier's Secondary (no EmissionRotationOffDisplay) is
        laid out on the tower's rotation and sent at display - 90; the RRBTD6_CARRIER_FIRST flag is
        gone (upgrades_r30 now exact to rt 1423).
      - DONE 2026-11-08 (bucc 31/34; 010 020 match): FilterTargetAngleFilter's shared result is
        per filter: each looks again once more than its own minTimeBetweenFilterTargetsFrames after
        its timeOfLastTargetUpdate. A look hands its time and result to the filters made before it
        (filterTargetAngleFilterBehaviors), not later ones (WeaponState.fov_last). SimRecorder now
        writes "FA tower weapon displayRotation towerZ timeOfLastTargetUpdate lastFireResult" each
        frame, and "BZ id z" for a bloon whose Position.z isn't 0 (on Logs every bloon is at 20, the
        tower at 0; the Buccaneer's filter has no display, so it uses the tower's rotation).
      - DONE (bucc 33/34; 032 320 match):
        - Dot:Buccaneer stacks as many copies (isUnique, inserted mid-list); only the first copy
          with its id drives the bloon's DamageOverTime. When copies run out together, the first
          one's lastTick goes on to the next live copy. Before, the second expiring copy
          overwrote it (bucc_320 rt 831: the MOAB's next tick at 853, not 832).
        - HYPOTHESIS P-DOTCHILD: the new objects a DamageOverTime pop makes in Bloon.Process are
          `unplaced` (not in the CollisionGrid until they move), and so are the further layers of
          one made in the same pop (bucc_320 rt 1141: a burnt Black's second Pink, on to a Yellow,
          isn't hit until 1143).
      - DONE 2026-11-08, upgrades_r30 MATCHES (bucc 34/34; re-recorded with FA lines):
        - An upgraded tower's angle filters share their look both ways (UpdatedModel regathers
          every filter; Initialise only the ones made before it): `Tower.upgraded`.
        - The carrier plane's dart rotation is the air unit's as it is. The projectile-made
          sub-tower's b + (g - b) cost an ulp at 78.049355 (rt 1423).
        - Upgrading to a tier whose plane model differs (AircraftCarrierPlane ->
          CarrierFlagshipPlane) removes the old planes (STAND-IN: told by the air display).
        - FighterMovement behaviours are pooled: a gone plane's goes back at the next 60-frame
          flush, and the next plane made takes the last flushed. It keeps that one's timer (11:
          no search on its first move) and its path point is (0, 0): it turns from 0 toward the
          origin and flies over at once (rt 1862). A fresh one has timer 15 (`fm_pool`).
        - FireWhenAlternateWeaponIsReady's set_FireWeapon lasts until clock + 1: a secondary whose
          filter fails as its main fires goes the frame after if the shared look turns true (rt
          1892; `Tower.alt_at`).
  - Open, rt 147: plane 1's radial burst x -12.256329 vs -12.255328: the plane's x truncates to
    -5.741 vs the game's -5.740, a float-step difference in the turn or step math built up since
    rt 75. Check Vector2.Rotate / get_Rotation (atan2f) against the clone's game_dir / crt_atan2,
    and the bloon position the path point takes.
  - 010 rt 665: the dart secondary fails in the game with a Black 27 away at 35.5 degrees flat, using
    the post-turn rotation (62.35). It would fail with the pre-turn rotation (-196.75), or 3D with
    z >= 15.5. But 000 rt 932 needs the post-turn rotation, and 001 rt 538 needs z <= 9.3 in 3D. The
    filter reads the display's rotation (FilterTargetAngleFilter +0x70, FindDisplay): probe when the
    display node's rotation is updated, e.g. a SimRecorder line with the display rotation vs
    Tower.Rotation at each secondary check.
- Was: 040/050/052/250 (Monkey Pirates' MOAB Takedown, scenario "ability 120"): the clone's
  P-TAKEDOWN destroys the MOAB at once; the game hooks it. Recording bucc_040: the hook projectile
  (LinearTravel, speed 2000, forceCollisionOnSnap) leaves at rt 121 (~26/frame), meets the MOAB at
  ~127-129, then the MOAB is dragged toward the ship at 150 (2.5/frame; TravelTowardsEmitTower,
  delayedActivation, lifespan 6.67) until within destroyBloonRadius 6 (MoabTakedown: x2 worth).
  Methods: LinearTravel.Process @0x180ccb620; MoabTakedown Collide @0x180cccc50 / Process
  @0x180ccd6b0 / DestroyIfReachedTarget @0x180ccd450; TravelTowardsEmitTower.Process @0x180cf6e10.
  The ability's attack: GrappleEmission with EmissionRotationOffTowerDirection(90),
  RotateToTarget(-90), weapon eject (0, 2, 3.5), TargetGrapplable hooks 1.
  LinearTravel.Process (decompiled): while age < lifespanFrames and the Target is alive:
  - d = Target.Position - Position (Vector3, so the MOAB's z 120 counts).
  - If speed^2 < |d.xy|^2 - (model +0x2a float x the same): Position += Normalized(d) x speed
    (model +0x38), 3D, so the flat step is under speed (recording: ~26/frame flat for 33.3).
  - Else: Position = Target.Position; with forceCollisionOnSnap and not yet forced,
    Projectile.CollideBloon(target, 1) and forcedCollision = true.
  MoabTakedown.Collide (@0xcccc50), first contact only (startPullingBloonTowardsTower): the bloon must
  carry tag 0x2000. Bloon.Damage with a huge amount (the bloon is destroyed at contact, worth through
  bloonWorthMutator x2). A display effect (bloonEffect) and the rope follow the projectile.
  Spawner.BlockRoundEnding until it's done. MoabTakedown.Process / TravelTowardsEmitTower (150) then
  bring the projectile back to the ship; DestroyIfReachedTarget ends it (destroyBloonRadius 6).
  To port: make the hook a real projectile (its P positions are compared): its first frame one
  LinearTravel step from the eject point (rt 121 at (-24.44,-13.78) for a ship at (-2.8,3)), the kill
  at the snap, then 2.5/frame back to the tower. Replace P-TAKEDOWN's instant kill.

### DONE (2026-11-21): Gwendolin exact (gwen 5/5) — heroes started
SimRecorder places any hero by id and level (the account owning only Quincy doesn't matter).
Recordings pending/gwen: gwen_l01_r20, l05_dart_r40 (a Dart Monkey in Heat It Up's reach),
l07_r40, l12_r60, l20_r80 (Cocktail of Fire at 400): 5/5 MATCH. Ported:
- BonusProjectileAfterInterval (ProjectilesCreated @0x180c6baf0): count + 1 each emission; at
  interval (40) and cooldownFrames (90) of round time since the last, count 0 and the bonus
  projectile from the tower's position with the shot's Target (Heat It Up).
- PierceUpTowers / HeatItUpDamageBuff.Expired (@0x180cd0960 / @0x180cc07e0): towers within the
  projectile's radius of the tower (not itself, sub-towers too) get a timed mutator for
  lifespanFrames: PierceUpMutator (+increase pierce on every projectile, `pierce_all`),
  HeatItUpDamageMutator (DamageModels lose immunity bits 0x11, `immune`). `Tower::timed_muts`.
- A point-targeted ArriveAtTarget throw with ejectZ 0 starts at its target's height (Cocktail of
  Fire at z 2; INFERRED).
NEXT: 24 scenarios written for Striker Jones, Obyn, Ezili, Pat, Churchill, Adora, Sauda (Tutorial)
and Brickell (Logs water): <hero>_l03_r20 / l10_r40 / l20_r80 (ability at 400) — record, compare,
fix; then the remaining heroes (Benjamin, Etienne, Psi, Geraldo, Corvus, Rosalia, Silas, DanDMonke).

### DONE (2026-11-21): Striker Jones exact (jones 3/3)
Recordings pending/jones: jones_l03_r20, l10_r40, l20_r80: 3/3 MATCH. Ported Black Resistance
(level 9): AddBehaviorToBloonInZoneModel with an IgnoreDmgImmunityModel gives every bloon
IgnoreDmgImmunity. Its PreCollision (@0x180ff8120) runs at CollideBloon's start, before the hit
filters: once per projectile per bloon object, chance >= 1 or syncedRandom NextDouble <= chance
adds a permanent mutator removing removeBloonProperties (Black); a failed roll remembers the
projectile. Only the first child of a pop keeps the object (and so its roll state); the others roll
again. `Bloon::ign_checked` / `ign_added`, `Game::ignore_zone`.
Also recorded (pending/hero_open): ezili, obyn, pat, churchill, adora, sauda, brickell x3.
MATCH already: ezili_l03, obyn_l03, pat_l03, pat_l20, sauda_l03, sauda_l10.
Open: churchill_l03 (1 ulp eject y rt 203), pat_l10 (ProjectileSlap pushes a MOAB back at rt 237;
the clone has no knockback on it), adora, ezili_l10/l20 (Sacrificial Totem at the track point),
obyn_l10/l20 (Brambles), sauda_l20 (Sword Charge's next wave 1 frame early), brickell (sea mine
RandomPositionModel areaType "water" lowercase: the exporter missed it).

### DONE (2026-11-21): Sauda exact (sauda 3/3); Brickell / Pat / Adora progress
Every hero recording is "# forced 0" (the account owns only Quincy): no areaPlacedOn, so
FilterTowerByPlaceableAreaModel (Naval Tactics) never passes for the hero (`tower_on_area`).
Ported (all VERIFIED-DECOMP):
- SwordCharge: a projectile ended by TravelAlongPath is still listed in that frame's Process
  (`charge_late`); ClearHitBloonsWhenNoLongerColliding keeps hits by LAYER id (it compared
  layer ids to bloon ids, so every hit was forgotten each frame).
- RandomPositionModel areaType goes through ToLower ("water").
- EmissionClosestOffset (Brickell mines): the throw marker closest to the Target, turned by
  Tower.Rotation, no display height.
- ChurchillBaseRotation for RotateToTargetAttackOffset towers (Brickell): turns before the
  attacks, target = the pistol attack's rotation at its last throw (`offset_aim`).
- BrickellFreezeOtherMines (freeze 24 frames on a mine's collide; a new mine collides only from
  2 frames after it is made) and Blast Chain's BrickellFreezeMinesMutator (freeze x0.2, seeker
  speed x2) replacing the old turbo STAND-IN. PlaceProjectileAt (Mega Mine): emitted delayFrames
  after Activate at the last location ((0,0) for Activate(true)).
- CreateProjectileOnContact: dontCreateAtBloon spawns at the shot's z; passOnDirectionToContact
  gives a 3D Direction (`dz`, TravelStrait climbs). TrackTarget listed before TravelStrait turns
  first (`before_travel`: the move is redone from prev along the new heading).
- BloonSlap (Pat 10+): knockback x4 for lifespan, counted against pierce (`slap`).
- Adora's bolt has no TravelStrait: speed 0, AdoraTrackTarget moves it alone.
Open (pending/hero_open):
- brickell_l10 rt 673 / l03 rt 505: the base's turn target is off (clone -99.63 vs game
  -91.27669 = the pistol shot's EjectRotation at 327). RotateToTargetAttackOffset.GetOrigin
  (@0x180ddaf70) is the attack's own Position (tower + offset, maybe turned by the base) raised
  10 in display space; the clone's origin formula doesn't give -91.28 here. DBGOFF prints it.
- pat_l10 rt 401: Big Squeeze (not ported; the clone's export has only the 9999999-damage
  Strong-MOAB shot with its 6 s stun, so the MOAB pops at once). Decoded so far:
  - DelayBloonChildrenSpawning.Collide (@0x180cb75e0): BehaviorMutator(model id) for lifespanFrames
    (+0x44, 228) over 999999999 layers, then a PatsBigSqueezeWind mutator (+0x74/+0x7c from the
    projectile's +0x188/+0x190: its position; +0x70 = lifespanFrames) for 1 layer. Model fields:
    createWindEffectOnChildBloons +0x30, ejectLocation +0x34, lifespan +0x40, lifespanFrames +0x44.
  - PatsBigSqueezeWind.Initialise (@0x1810019d0): framesAtStart = roundTime, distanceTraveledToReturnTo
    = distanceTraveled, returnToLocation = Position, then Position = model startLocation (+0x28/+0x2c).
  - Process (@0x181001b80): waits until framesAtStart + framesToWait (+0x34); then the track point
    at its distance (Path.DistanceToPointInfoBloon) minus Position: within _UNK_183e50318 ->
    RemoveMutatorsById(model mutatorId +0x38); else Position += normalized x _UNK_183e5030c (WIND_SPEED).
  - Constants: WIND_SPEED 3.5 (_UNK_183e5030c, a 3D step), arrival 110.25 = 10.5^2 (sqrMagnitude).
  - Recording pat_l10_r40 (M lines): at rt 400 the shot hits MOAB 462: Stun:BigSqueeze added
    (360, all layers), the MOAB depletes into 4 Ceramics (462 + copies 657/666/675 at their own
    distances), then the delay mutator (228, layers 999999999) and PatsBigSqueezeWind (1 layer) go on
    462. All four sit at Pat's spot (-112.815, -30.9) with unchanged hp until rt 628 (no hits); at 629
    462 starts back (2D step ~0.356: the 3.5 step is mostly height, so the start z matters), 657
    reappears at its track spot at 630, 462 is a Green on the track at 631 (hit at 630).
  - Still to do: how the copies follow the parent while delayed (Bloon.Degrade / SpawnChildren with
    the delay mutator), the start location's z, BigSqueezeFortifiedEffect.Collide (@0x180c87eb0).
    A recording with bloon heights (or a probe line for PatsBigSqueezeWind) would settle the z.
- adora_l03 rt 183, adora_l10/l20; ezili_l10/l20 (less DoT damage by rt 463); obyn_l10/l20
  (weapon order); churchill x3.
- (2026-11-21) Obyn Brambles: TargetTrackOrDefault without forceTargetTrack (`track_fallback`):
  bloon targets as positions (bloon height kept, the Instant shot doesn't follow), else the visible
  in-range segment with the least distanceUntilLeak. obyn_l03 MATCH; obyn_l10 now to rt 1081 and
  obyn_l20 to rt 721: the second Nature's Ward Totem throw (TargetTrack, supplier list) aims
  elsewhere (game throw rotation -50.14, clone at (-106.1, -18.9)). Counting blocking sub-towers
  in RandomPosition didn't change it (the totem isn't RandomPosition). Next: the supplier state at 721.
- (2026-11-21) Obyn: obyn_l03 and obyn_l20 MATCH; obyn_l10 to rt 1995. Ported: abilities process in
  their behaviour place (`Ability::attack_pos`: ability point lists made before the tower's later
  attacks; the recorder's weapon slots in that order when an ability sits between attacks), the
  non-forced TargetTrackOrDefault list shuffled twice at start (INFERRED: the game's three 12-point
  shuffles, the Totem's list the third), an instant create-at-target throw's tower on its point
  (`point_target`), a projectile-made sub-tower's slow zone from its second frame and gone in
  the frame its TowerExpire comes due. Open: obyn_l10 rt 1995, Wall of Trees (Collidable 567 at
  (-113.1, -18.9), radius 4) eats a Blue at x -124.3 in the game, its first hit since rt 400.
- (2026-11-21) Obyn exact (obyn 3/3): Wall of Trees eats bloons (WallOfTreesModel: Collide's
  huge Bloon.Damage; STAND-IN: rbeCapacity cash payout / MOAB filter past it not ported); a
  TargetTrack with onlyTargetPathsWithBloons remakes its points at round end (OnEarlyRoundEnd,
  cursor kept); the track fallback's Target takes its two offset draws.
- (2026-11-21) Ezili exact (ezili 3/3): MOAB Hex (HexManagerModel's HexModel, `Tier::hex`):
  Hex.Process ticks MOAB-class bloons every (int)(interval x 60) frames for (int)(maxHealth x
  damagePercentOfMax) + 1; Hex.ModifyDamageResult: a pop of a hexed bloon goes through every layer
  (the clone drops the children). STAND-IN: HexManager's jump to a new target and the tower
  damage credit aren't ported.
- (2026-11-21) Adora open (adora_l03 rt 183): bolt 505 thrown at 182 at the weapon's Target 496
  (a Black another bolt pops at 183) turns 9 degrees LEFT and slows on its first move (toward the
  new Pink 513), the clone flies straight. AdoraTrackTarget.IsBloonValid (@0x180c84d00) is
  FilterBloon + line of sight only (no collidedWith check); at rt 8 bolt 444 hits its own Target
  and doesn't turn that frame. Next: read AdoraTrackTarget.Process (@0x180c84eb0) for when a lost
  Target is replaced at once (GetNewTarget @0x180c84980) vs the 4-frame search clock.
- (2026-11-22) Adora: adora_l03 MATCH; adora_l10 to rt 402 (abilities), adora_l20 to rt 105 (1 ulp).
  AdoraTrackTarget.Collide's reset (lastTargetSearchElapsed 0 on hitting its Target) now holds when
  it comes before the behaviour's first Process (`adora_reset`); the tracker aims at Target.Position
  with the collision circle offset (`seek_off`); AdoraEmissionModel exported as an Arc of
  (count - 1) x angleBetween (INFERRED, GetDirection @0x180c36770 not read through).
- (2026-11-22) Adora l10: Long Arm of Light's mutator also scales every AdoraTrackTargetModel
  (rotation, speeds, acceleration, lifespan x multiplier: `ProjBoost::adora_mult`). adora_l10 now
  to rt 402 on Ball of Light's sub-tower projectile only (not ported).
- (2026-11-22) Adora l20 / l10 progress: LineProjectileEmission with useTargetAsEndPoint and no
  useLengthSpeed (+0x30 alone, VERIFIED-DECOMP @0x180c42910) is the plain line with length
  |Target - start| (Ball of Light: hits the frame it fires, rt 401); LongArmOfLightMutator.Mutate
  (@0x181287d60) also multiplies every ProjectileModel's pierce (+0x3c) by `multiplier`
  (`ProjBoost::pierce_mult`; the bolts' 22 at rt 1027). adora_l20 now to rt 1700 (weapons same),
  adora_l10 to rt 653. Open (l20 rt 1236): the Ball's line meets BFB 5306, spawned by the Spawner
  at 1235, before the BFB's first move; the clone's `unplaced` rule (P-SPAWNGRID, ice_050) keeps
  it out. Moving Spawner bloons before every tower (tried) breaks boomerang (83/100): the rule is
  narrower, maybe GetInLine's grid vs the CollisionChecker's. `DBGE` prints DBGLINE per plain line.
- (2026-11-22) Adora l03 + l10 exact (pending/adora 2/2; l20 open in hero_open):
  - HYPOTHESIS P-LINESPAWN: a plain line's GetInLine sees a bloon the Spawner emitted on an
    earlier frame though it hasn't moved (`Bloon::spawner`; l20 rt 1236, l10 rt 653).
  - Long Arm also scales the bolt's own lifespan when it has no TravelStrait (180 frames).
  - A plain line's exact distance ties go in grid-slot order (l10 rt 604, two Blacks at one point).
  - Open: adora_l20 rt 2652 (two long-flying bolts hit a Ceramic 6304 at 2651 in the game); the
    bolts' second move is 1 ulp off from rt 105 (bolts 552/560/568 of the rt-103 throw).
    `DBGADORA=1` prints each turn (pos, target, dir, angle). Velocity, frames constants,
    Vector2.Rotate / AngleBetween and the move match the decomp; check Target.Position's circle
    offset next.
- (2026-11-22) Churchill: MutateProjectileOnAbilityModel (Armor Piercing Shells, Frostbite) only
  mutates the ProjectileModels named like its projectileModel (ProjectileMutator.Mutate @0x181291870,
  String.Equals on the model name; `ProjBoost::proj_id`, matched by `pid`): the cannon's Explosion,
  not the machine gun. churchill_l10 now to rt 506. Next: MOAB Barrage (P-BARRAGE stand-in), read:
  MoabBarrage.Activate (@0x180e3c730) = factory bloons Where(isMoab && !virtual +0x778)
  OrderByDescending(danger) ThenByDescending((distanceTraveled + MaxDistUntilSpawn) /
  (MaxDistUntilSpawn + MaxDistUntilLeak)) Take(10), AddMutatorForNumLayers(durationFrames);
  MoabBarrageBloonBehavior: Initialise lastMissileTick = now - interval + initialDelay + synced
  Next(randomDelayMaxFrames), lastExplosionTick = now + initialDelay + same draw; Process: missile
  tick (display), explosion tick every intervalFrames up to numOfMissiles: Bloon.Damage(damage,
  immuneBloonProperties). `tools/il2cpp/type_usage.py` now names MethodDef slots (lambdas).
- (2026-11-22) MOAB Barrage ported (VERIFIED-DECOMP, replaces P-BARRAGE): `BarrageState` on the
  bloon, `barrage_tick` beside the Hex tick; plus MutateDamageOnAbilityModel (DamageMutator.Mutate
  @0x181282950: +damageIncrease on DamageModels whose name EndsWith targetDamageId, here the
  Explosion's +3 for 480 frames). churchill_l20 now to rt 765. Next (edited, not built): the
  ChurchillBaseRotation turn comes before the attacks when its model precedes the first
  AttackModel (Churchill / Brickell; the Dart Paragon turns at frame end): churchill_l10 turns
  one frame early from rt 73. TRIED, REVERTED: the Dart Paragon also lists it before its attacks
  and its frame-end turn is verified (dart 68/72 with the change); the model fields don't tell them
  apart either. The difference is elsewhere (when Churchill's turret takes its target angle).
- (2026-11-22) HYPOTHESIS P-LOSTRELEASE (base-rotation turrets only): a throw released on a later
  frame than it started keeps the attack's old Target, its cached spot once the bloon is gone, not
  this frame's best. churchill_l20 to rt 819. churchill_l10 rt 497 still off: the shell follows the
  turret, which in the clone swings to the machine gun's newer targets (73.42 -> 67.0 by rt 497)
  while the game's stays on the cannon's lost target (~73.27).
- (2026-11-22) Churchill l20 bloons exact, l10 to 2 frames (rt 2588): HYPOTHESIS P-INSTANTTHROW on
  ChurchillBaseRotation turrets: a weapon released the frame its throw starts (animationOffset 0,
  the machine gun) doesn't turn the turret at release (its broadside aim offset path), and a lost
  Target keeps the turret's facing (as sky_052 for turnBody). Open: churchill_l10 rt 2588 (corrected,
  game blocks: hits listed after "F n" happen in frame n+1): the shell 6168 hits Zebra 6145 in frame
  2587 and its CreateProjectileOnExhaustPierce Explosion 6177 (gap 3, max 5; Collide @0xca4050 only
  Emits) exists from 2587 in both. In frame 2587 the machine gun pops the Zebra into 6145 + copies
  6193/6201/6209. In frame 2588 the game's Explosion hits only 6145; the copies at 2589. The clone's
  hits all three at 2588: the copies made in 2587's collision pass are already in its grid at 2588's
  pass (their first move comes first), the game's aren't. Projectile positions 1 ulp off from rt
  203/230 (l03/l10).
- (2026-11-22) Brickell l20 exact (pending/brickell), l10 bloons exact: RotateToTargetAttackOffset.GetOrigin
  is the attack transform (ATE recorder line: tower + offsetX/offsetY turned by the tower's rotation on a
  ChurchillBaseRotation tower, offsetZ / tan60 down, `offset_z` exported) raised 10 in display space;
  mermonkey (no base rotation) keeps the unturned offset. Pat l03 + l20 exact (pending/pat). Open:
  brickell_l03 rt 1107: after the base's no-bloon pause (from 866) the clone resumes toward the pistol's
  rt-929 aim (44.86); the game waits for the next throw (1112). SetRotation (@0x180ddb500) makes the
  transform ignore its parent's rotation for ignoreParentRotationFrames (Brickell 2 s) after a throw;
  Process (@0x180ddb390) then clears it (or, alwaysIgnoreParentRotation, RotateToStartingPoint each
  frame): the turret's angle the base reads is probably the local one riding the base again. `DBGBASE`.
- (2026-11-22) Brickell l03 exact (brickell 2/2): ChurchillBaseRotation.Process (@0x180d07d20) pauses with
  rotateToTarget cleared and, unpaused (GetGlobalBest within 99999), reads the turret display's rotation;
  the pistol's aim counts only for ignoreParentRotationFrames after its throw (`offset_aim_until`, exported
  `offset_ignore`), then the turret reads the base's own angle. Open: brickell_l10 rt 1009, a sea mine's
  start x 1 ulp off (-15.368752 vs game -15.3687525): plain f32 c*x - s*y with correctly rounded sin / cos
  gives the game's value, so the clone's sin or cos of 32.46 deg is an ulp off here (or its angle input).
- (2026-11-23) brickell_l10 exact (brickell 3/3): not trig. The tower's rotation itself was an ulp off
  (-32.457542 vs -32.45754) from the pistol aim at rt 680. RotateToTargetAttackOffset.GetOrigin reads
  the attack's TransformBehavior position, which UpdatePositionFromParent (VERIFIED-DECOMP @0x18103ae90)
  builds as (parent y - offsetZ / tan60, Vector3.AdjustHeightInCameraSpace) + the turned offset, then
  raises 10 in display space. `offset_origin` does it in that order (the old single (offsetZ + 10) /
  tan60 add was a float step off).
- (2026-11-23) Churchill l03 + l20 exact (pending/churchill 2/2), l10 to 2 frames (rt 2588, the
  copies-in-grid question above):
  - A ChurchillBaseRotation turret's angle is always the base's plus (aim - base): ApplyRotation
    (VERIFIED-DECOMP @0x180dd7930) stores parentRotationOffset = aim - the tower's rotation, then
    UpdatePositionFromParent makes the rotation parent + offset. Now composed at every turret write
    (rotate-always tracking both sites, the throw start, the broadside release, and the release
    grot even with a broadside): churchill_l03 rt 203, eject and direction along 60.21595 from the
    aim 60.215946.
  - CreateProjectileOnExhaustPierce.Collide (VERIFIED-DECOMP @0x180ca4050): with destroyProjectile
    (+0x4c) the shot Expires (vtable slot 109) once creationCount reaches count (exported
    `destroy_at_count`; 41 contacts have it). Churchill's shell is gone with its third explosion
    (l03 rt 393).

- (2026-11-23) Adora l20 exact (adora 3/3): AdoraEmission.GetDirection (VERIFIED-DISASM @0x180c36770)
  is (k x angleBetween + (0 - (count - 1) x (angleBetween x 0.5))) + rotation (`Emission::adora_between`;
  the plain-arc arithmetic was a float step off from rt 103), and a target the bolt finds itself
  (GetTarget Close) carries no collision-circle offset (`seek_off` cleared; rt 1390, a bolt behind a
  BFB turned the wrong way round at -179.8 vs the centre's +179).
- (2026-11-23) New hero recordings (pending/hero_new, 24: benjamin, etienne, psi, geraldo, corvus,
  rosalia, silas, dand x l03_r20 / l10_r40 / l20_r80, Tutorial, ability at 400): 5/24 MATCH as
  recorded. Benjamin's Bloon Trojan has a RandomRateModel (RandomRate.ProjectilesCreated
  VERIFIED-DECOMP @0x180c901a0: lastEmission += (int)(offsetRateFrames x syncedRandom.NextDouble()),
  offsetRateFrames at +0x2c = 120): ported as `Weapon::random_rate`. Benjamin exact (benjamin 3/3) and
  Geraldo exact as recorded (geraldo 3/3) after: RandomTarget.GetTarget (VERIFIED-DECOMP @0x180dd3fb0,
  `Attack::random_target`): with the weapon about to fire, RandomExtensions' pick (@0x1818bc470,
  reservoir sampling: item i taken when syncedRandom Next(i) is 0, the last such) over
  Attack.GetVisibleTargets with the attack's filters (a StripChildren-marked bloon is out), in segment
  order from the exit back, list order within one (rt 2208: Next(1)..Next(18); rt 2873: the 29th of 48).
  Removed the `seek_launch` rule (a seeking shot without RotateToTarget launched at its target): TrackTarget
  sets no launch direction; tack_500's meteor leaves at its MOAB through SingleEmmisionTowardsTarget, and
  the Trojan leaves along the tower's 0 and turns on its first look (rt 2520).
  Corvus is barely built: the game runs three attacks (AT 392 0/1/2) and his Spirit sub-tower (tower
  477, two weapons, from rt 1), the export has two attacks and no Spirit.
  Psi (not ported; psi_l03 rt 126: Black 467 held at distance 232.66 from its hit to its pop, BZ z 20):
  - PsiEffect.Collide (VERIFIED-DECOMP @0x180cd3850): frames = PsiEffectModel.
    GetFramesUntilBloonCompletelyPopped (@0x1811f6d70) = min(maxDurationFrames, (int)(BloonDegradeStepper.
    GetCurrentTotalHealthPrecise / ((1 / tickRate) x (damagePerTick - superCeramicPenalty if the bloon has
    tag 0x20000)) x 60.0)); the weapon's PsiLimitProjectile.SetCanFireAt(roundTime + frames (+ a value
    from projectile+0x60 -> +0x1e0 +0xa0 unless its +0x21 flag)), only ever raised; FilterEmission
    (@0x180c8fb70) lets the weapon fire only once canFireAt <= roundTime. Then Bloon.RemoveAllMutators and
    the PsiBloonMutator (GetMutatorForTower @0x1811f6e80, cached per tower id) for `frames`.
  - PsiBloonMutator.Mutate (@0x1811f6910): adds PsiBloonBehaviorModel to the bloon model, sets
    isInvulnerable (+0x8f), calls a model setter (0x181152f40(model, 0, 0): probably speed 0), overlay.
  - PsiBloonBehavior (Initialise @0x181004ed0, addedAt = roundTime; OnBloonDamaged hook; Process /
    UpdateTremble @0x181005920 / 0x181005930: display tremble; OnBloonDegrade @0x1810050b0) - where the
    damagePerTick every tickRate is dealt is still to find (not in Process).
  - Model (level 3): damagePerTick 1, tickRate 0.15 (0.2 on level 1), maxDuration 15, tremble 24 /
    0.4-1.6 / 300-900 frames.
  - (2026-11-23) PORTED (`Proj::psi`, `Weapon::psi_limit`, `Bloon::psi`, per-weapon
    `WeaponState::psi_can_fire`, `Projectile::weapon_slot`): total health = health - maxHealth +
    BloonDegradeStepper.GetTotalHealthForBloonModel (VERIFIED-DECOMP @0x180fc7ee0: maxHealth + per
    SpawnChildren its FIRST child's total, once: Black 6, Yellow 4); frames = (int)(total / ((1 /
    tickRate) x damagePerTick) x 60) capped; canFireAt = roundTime + Weapon.rateFrames (Projectile
    +0x1e0 is its Weapon, +0xa0 rateFrames) + frames; the bloon held (speed 0), invulnerable, its
    mutators removed, and PsiBloonBehavior.OnDestroy (@0x181005390) at frames - 1 after the hit
    (STAND-IN offset, fits every hold in psi_l03) does Bloon.Damage(ceil(total)) distributed: every layer
    pops (+11 cash for a Black). psi_l03 throws match to rt 696, where the gate is one frame earlier
    than the formula after the held Black had been stunned by Psychic Blast (OPEN). psi_l10: its second
    attack (Attack2, TargetEliteTargetting) has its own PsiLimitProjectile (now per weapon). psi_l20 rt
    490: a ZOMG one step off in distance (some slow, not looked at).
    Also ported: a held bloon is invulnerable for targeting and collisions (Bloon.get_IsInvulnerable
    @0x180fb8bc0, vtable slot 100, checked by Targetting.GetTargets / Target.IsValid /
    Projectile.IsCollisionValid): psi_l10's second attack waits (rt 1869); the hold stops the bloon
    from the frame after the hit (it moves once more: psi_l03 rt 126, psi_l10 rt 1956); Psi 10+'s
    projectileOnBloonDestroy (DestructiveResonance) emitted at the bloon before the end-of-hold Damage.
    psi_l10 now to rt 1956 (OPEN: the BaseProjectileSplash made on contact with held Pink 565 at 1954
    "hits" 565 each frame for no pierce and takes copy 588 only at 1956, the clone at 1955, though 588 is
    within 6 + 8 both frames).
  DanDMonke: exact to rt 400 (dand_l03), where the Transform ability's CreateProjectileOnAbilityActivate
  (LightningSpawner: AgeModel 3 s + CreateProjectileOnInterval 30 frames, range 30, onlyIfHasTarget)
  wasn't exported: the exporter kept only chance >= 1. Activate (VERIFIED-DECOMP @0x180e1f640): chance > 0
  draws syncedRandom.NextDouble() and fires only when it is >= 1 - chance; chance 0 fires with no draw
  (so chance 1 still draws). Now exported with `act_chance` / `follow_tower` (Process @0x180e1fbb0 keeps
  the spawned projectiles on the tower when followTower; not ported, the hero doesn't move).
  Still open for DanDMonke (dand_l03 rt 403): the same ability has a MorphTowerModel (mutateSelf,
  towerModel "MasquedMacaque 3", morphDelay 3 s, lifespan -1, saveMutator) the export skips (only
  mutateAll is exported). MorphTower.Activate (@0x180e3e900) PauseTower()s and sets morphDelayStartTime;
  Process (@0x180e412e0) calls FinishActivation (@0x180e3f240) once morphDelayFrames (+0xb4) have passed
  (the self morph: a mutator with towerModel for lifespan +0xac). The game's DanD doesn't fire from rt 400
  (weapon 0 next at 1376); the clone fires at 403.
  (2026-11-23) PORTED (`Ability::morph_self`, `Tower::morph_wait`): the tower's attacks paused from
  Activate, FinishActivation after this frame's attacks once morphDelayFrames have passed (first throw
  at 581 in dand_l20), the morph for good (lifespan -1), AlternateProjectile counts restarting (new
  behaviour objects; rt 1436). dand_l03 weapons now all match; first difference rt 1498: the morphed
  sword's 4th-throw BasePlusLightning (CreateProjectileOnExhaustFraction fraction 0: Lightning + sword
  on its first Process) makes a LightningProj with no Target. Lightning.Process (@0x180cc84d0) starts
  with hitTarget off and currentDelayFrames 0, so its first Process searches (now ported: a Target-less
  lightning searches instead of being dropped). OPEN: the game takes only Blue 758 (240.99, LG "1 3"),
  the clone's search takes 3 and the least progressed first (215.27): the TargetType static the search
  uses without targetLast (+0xa8: random by the struct layout?) and whether this first search hits in
  the same frame (LG and H both in the rt-1497 block) need the decompile of the GetTargets call.
  TargetType's statics (field_offsets.json): none 0, first 0x18, last 0x30, close 0x48, far 0x60,
  strong 0x78, strongExceptMoab 0x90, random 0xa8, any 0xc0. So Lightning.Process passes Random
  without targetLast and Last with it (the clone's lightning comments call both Last; druid matches
  with that, so Random's GetTargets order must coincide there). The game's search here skipped a Yellow
  16.3 away (215.27) and took only Blue 758: check BloonManager.GetTargets for Random (and the
  Lightning BloonFilter / HaveAlreadyCollidedWithBloonInLineage @0x180cc80a0) before porting.
  Silas (not ported): EmitFromSharedTowersModel emission, SilasTrackTargetModel (rotation 9, speeds
  20-600, acceleration 10, lifespan 2.5, spawnMarker, projectileWaitTime 0.5: silas_l03 shows a shot
  sitting on its bloon, hitting it every frame), SilasApplyRimeModel (Rime slow x0.5 for all layers,
  x0.95 on MOABs; a Rimed bloon hit again freezes for freezeLayers 3, 150 frames, plus an Explosion).
  (2026-11-23) SilasTrackTarget decoded (VERIFIED-DECOMP; silas_l03 shot 457 made at rt 10):
  - OnEmit (@0x180cdc750): movingToStartingPosition, movementDirection = the shot's Direction,
    currentVelocity = model +0x38 (minimumSpeed / 60), accelerating.
  - Process (@0x180cdc970) 1st: endWaitingAt = roundTime + (int)(projectileWaitTime x 60) (0.5 s: the
    shot sits at its eject (spawnMarker) from 11 to 42), waitingToAttack, movementDirection =
    Normalized2D(Target.Position - Position) (z 0). Waiting: until roundTime >= endWaitingAt, then
    Projectile +0x1a4 = true (collisions on from then: none while waiting) and accelerating; return.
    After: Target bloon destroyed, Projectile.FilterBloon false (e.g. already collided) or (model +0x44
    off) Map.IsTargetLineClear false -> Target cleared; first time a random sound (display); then
    UpdateVelocity (@0x180cdd060): velocity +- acceleration (+0x48 frames) clamped to [+0x38, +0x40];
    UpdateRotation (@0x180cdcd40): Target valid -> movementDirection = Normalize3D(Target.Position -
    Position) (bloons at z 20 on Tutorial: D (-0.311, 0.541, 0.782) at rt 43), Direction set, rotation =
    Vector2.get_Rotation; Position += movementDirection x velocity; Expire once lifespanFrames (+0x50)
    <= roundTime - Projectile +0xb4 (creation time). Steps 0.5, 0.667, ... (20/60 + 10/60 per frame).
  - After its first hit the bloon is in collidedWith, so FilterBloon clears the Target and the shot
    flies on along its last direction (D constant from rt 44).
  - SilasApplyRime.Collide (@0x180cdb8c0, collisionPass 1): reads the bloon's rime mutator
    (rimeMutationId) / a freeze by key; no Rime yet -> AddMutatorForNumLayers(rime mutator, all
    layers); Rimed -> freeze lifespan (model getter @0x1811fccf0, freezeModifierForTagsModels scale it
    per tag) and AddMutatorForNumLayers(freeze mutator, freezeLayers); then the explosion
    (+0xb8 explosionProjectileModel) through its emission. To port next.
  (2026-11-23, later) Silas PORTED (Game::silas_step, silas_rime_hit, effect_type_bonus): silas_l03_r20
  now matches to rt 468 (was rt 96); l10 / l20 not looked at yet. Verified:
  - Collide order (decomp): not rimed -> Rime only; rimed, not frozen -> freeze (+ Rime again); rimed
    and frozen ("Freeze" keyed mutator) -> the explosion first, then the freeze. Runs after the damage
    on what the hit bloon is now (one the damage destroyed: only a Rime, rt 463); the freeze cascades to
    the copies the hit made (rt 95's 487, no M add of its own). "Rimed" is from before the hit.
  - Rime's IncreaseDamageFromType (GetModifiedDamage @0x180ff8630): + amount (1 at levels 1-17, 5 from
    18) when the hit's immuneBloonPropertiesOriginal (useOriginalType) is a listed type's
    (Cold 5 / Frigid 12 / Shatter 1 / Glacier 4); Silas's shot is Frigid, so its 0 damage pops a rimed
    bloon. One per mutator id (a re-added slow is a 2nd TimedMutator; only the first applies). Proj
    keeps `immune_orig` when a buff's mask strips `immune`. Armour not modelled.
  - H lines with unchanged pierce are not collisions (lineage already hit).
  - Homing: Target.Position by creation order (a newer bloon's frame-start spot, an older one's moved
    spot), FilterBloon = hit_by (lineage; not ids against layer ids); ...Frames = speed x (1/60f) in
    f32 (600 -> 10.000001; rt 287 one ulp).
  DONE: silas_l03_r20 MATCHES. Its rt 468 / 473 was Frostbite (the ability at frame 400):
  MutateProjectileOnAbility adds DetonateEffectModel (effectMutationIds "Freeze",
  damagePerSecondRemaining 10) to BaseProjectile for 480 frames; DetonateEffect.Collide (@0x180cb8d70,
  pass 0 after the DamageModel): a "Freeze" timed mutator's frames left / 60 x 10 through Bloon.Damage,
  then the mutator removed. Bloon.ExecuteDamageTask (@0x180fb29a0) rounds a fraction with a synced
  NextDouble (+1 when draw <= fraction; any fraction > float.Epsilon draws): `Game::round_damage`
  (found with the recorder's "rstack" on a re-recording, pending/hero_new/../silas_l03_rstack).
  OPEN P-DMGROUND: the main hit still uses .round(); round_damage there drops druid to 32/35 and
  mermonkey to 34/35 (the clone's damage has fractions the game's doesn't there): find those.
  DONE (2026-11-23): silas_l10_r40 MATCHES. Fixes: ArriveAtTarget with timeToTake and altSpeed 0
  arrives on its first Process (the Ice Wall; was skipped); a TargetTrack with
  onlyTargetPathsWithBloons on a setup-placed tower shuffles twice before frame 1 (Initialise
  subscribes OnRoundSet -> GeneratePoints; towers with Obyn's ability "twice" rule exempt, INFERRED
  the same thing); SlowBloonsZoneModel's inclusive FilterWithTagsModel excludes its tags (Silas's
  SlowAura skips White / Moabs / Zebra); Rime slow per MOAB class (mult_by_class); Silas shots'
  Target.Position adds the aimed collision circle (seek_off); SilasApplyRime freezes MOABs too (no
  canFreezeMoabs test in Collide; without it the mutator holds nothing: a x1 slow under the freeze
  id), the freeze's copies get it never depleted (u32::MAX layers); FrozenCascade ported (Activate
  @0x180e34270: the tower itself then IceMonkey / Skywarden by baseId, by distance, max 10;
  Process @0x180e348b0 the frame after: radius = frames x timeScale); FrozenBurial ported
  (GeneratePositions @0x180e33470: every (spacing % 7)-th segment, farthest first; Process
  @0x180e33d60: a wall every timePerIcewall + 1 frames from activation + delay + 1, nearest first).
  silas_l20_r80 MATCHES as well: Silas 3/3 DONE.
  (2026-11-23) dand_l20_r80 (bloons already exact; positions): now weapons-exact and positions to
  rt 650 (was 400). SingleEmissionAtTrackExitModel ported (Emit @0x180c4c320: one shot per position,
  each path's leakDist - distanceFromEdge along it; Magic Barrier / Quick Thinking at 1068.22 on
  Tutorial); ability support zones with oneShotInRange (Battlecry's rate) mutate in Activate like
  Call to Arms (`instant`: the x1.2 lands with the Transform turbo, one Net Trap reshuffle);
  HYPOTHESIS P-MORPHONESHOT: such one-shot supports are dropped when MorphTower finishes (the
  Macaque's weapon at 34 frames = 45 x 0.75, not 41); trace MorphTower.FinishActivation
  (@0x180e3f240; it RemoveMutator's at line ~155 and calls MorphTowerModel.UpdateMutatorAndSaveAbilityData)
  to verify. The OnRoundSet double shuffle only for lists made in frame 1 (the morph's are made
  later). Then: several AlternateProjectileModels on one weapon (26 DanD weapons; `alternates`):
  GetAnimation (@0x180c690c0) counts each, wrapping past interval; GetProjectile (@0x180c69510) in
  behaviour order gives its own at its interval unless another at its interval has a higher priority
  (then its count steps back one); canCollideWithBloons false exported as no_hit; a projectile with
  neither TravelStrait nor AgeModel and only fraction-0 exhausts lives for good (the Macaque's
  BasePlusLightning, every 3rd throw, from rt 648 to the end). dand_l20 positions now differ in 348
  frames, first rt 651 (a game shot at (-144.6, -22.9)).

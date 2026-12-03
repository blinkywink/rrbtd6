# Tower parity

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### Tower parity (the main goal)
0. **Desperado 19/34 (2026-11-04): SOLVED the rate mystery below with SimRecorder's new Q lines**
   (`Q <behaviour> <rate in> <rate out>`, every weapon GetRate in call order; tools/mod/SimRecorder,
   recordings with them in `pending/_desperado_q/`). Desperado 5-x-x has **TheBlazingSun** (a weapon
   behaviour the export didn't carry): GetRate (@0x180c95dd0) = rate / (currentStacks x
   attackSpeedPerStack + 1) (attackSpeedPerStack -0.01, maxStacks 75, so it SLOWS); EmissionStarted
   (@0x180c95d90) +1 per regular shot (not the missed-frame extras), lastEmissionAt = roundTime;
   Process (@0x180c96150) resets to 0 after debuffExpiresAfterFrames (53) without one;
   OnBloonDestroy (@0x180c96080) -1 when the tower's hit destroys its bloon's own object (a degrade
   keeps the object: a MOAB popping into Ceramics is no destroy). Also: a burst's ProjectilesCreated
   runs once per SpawnDart, so missed-frame extra shots don't count as burst shots. NOT built yet:
   from stacksToBurn (50) the shots set bloons on fire (ProjectilesCreated, burnBehaviorModel /
   burnBehaviorArea / the overheat eject effect). The notes below were the hunt; their
   "distance" theories were wrong (the distance is the clone's).
0. **Desperado 13/34 (2026-11-04, superseded above).** desperado_502 (5-0-2, burst 12 x 3 frames) first differs at
   throw 3: game lastEmission 77, clone 78. The clone's rateFrames after the throw at 79 is 4 (game
   5). From the recording's missedRate deltas (x = rateFrames / (1 + delta)), the product
   vagrant x standoff x distance factor the game used per throw is 4.386, 4.293, 4.396, 4.302,
   4.210, 4.120, 4.030, 3.941, 3.854 (rt 73, 76, .., 97); only one bloon is in range (closest 42.3
   at rt 72 falling ~0.51 a frame). With Vagrant 1.45 x 1.02 and Standoff 2.2 the implied distance
   is 34.8, 31.9, 35.1, 32.2, 29.4, ..: it falls ~2.9 per throw and resets after two, so
   BloonDistanceRateBonus (@0xc6b080) or VagrantWeaponBehavior.GetRate (@0xcb69e0) reads something
   other than the closest bloon's distance at the clone's moment (a projectile? the eject point?
   the burst?). BloonDistanceRateBonus.GetRate (@0x180c6b080) re-read: rate / (max x per x
   (min(d, max) / max) + 1), d = Vector2.Distance(Target.Position of Attack.GetVisibleTarget(<static
   TargetType>), the attack entity's position): as the clone. The game is slower than the clone by
   a factor growing ~1% a throw (1.010, 1.020, 1.031, 1.042, 1.052 at rt 73..85), so look for
   something per shot (502 also has `vigilante`).
   desperado_500 (no Vagrant, rate > 0.1 so no missedRate): throws at 70, 73, 76, 79, 82, 85, **87**,
   90, 93, 96, 98, 106 while the recorded rateFrames is 6 until rt 88 and 7 from rt 91. The 85 -> 87
   gap is 2 with a 3-frame burst: the clone's `last = now + intervalFrames - rateFrames` (with the
   rateFrames just calculated) gives 88. Read BurstWeaponBehavior.ProjectilesCreated (@0xc75760)
   and Weapon.SpawnDart / CalcRateFrames order again: lastEmission may use the rateFrames from
   before this throw's recalculation, or Weapon.Process may compare against a rateFrames that
   changed in between.
   Ruled out (2026-11-04): lastEmission from the rateFrames before the recalculation (13 -> 7/34).
   Read (2026-11-04): Weapon.SpawnDart (@0x180c51420) = Emit, CalcRateFrames, UpdateMissedFrames
   (+ missed shots), then each weapon behaviour's ProjectilesCreated (vtable 0x908), so
   BurstWeaponBehavior.ProjectilesCreated (@0x180c6c5d0) sets lastEmission = clock + intervalFrames
   - the NEW rateFrames, clock = sim +0x38 if weaponModel +0x59 is 0 else +0x30. Weapon.Process
   (@0x180c50670) fires when rateFrames + lastEmission <= its clock (same choice). With one
   rateFrames between the two, the next burst shot is always 3 later; the game's 85 -> 87 means the
   two clocks differ at that moment (+0x30 vs +0x38: which is round time, which elapsed?) or 87
   is another weapon's / an extra shot. Checked: +0x59 is WeaponModel.fireBetweenRounds and the
   clocks are Simulation.time (+0x30) / roundTime (+0x38), as the clone's `clock`; so not the clocks.
   CORRECTION: the W line's lastEmission isn't the throw time; a burst throw at rt t writes
   t + 3 - rateFrames (desperado_500: throws every 3 frames, 73..106). The real difference is the
   rate: at rt 91 the game's rateFrames is 7, the clone's 6 (same in 502: the game is slower).
   desperado_500 is clean (one MOAB alone on the map until rt ~101, no Vagrant): with Standoff 2.2
   (one target) the game's rateFrames 6 / 7 / 8 at rt 73-88 / 91-100 / 103 need
   BloonDistanceRateBonus's distance to be the tower -> MOAB centre distance minus c, c in
   [7.33, 8.05) (MOAB radius is 21, so not the radius). Ruled out: a second Standoff target (no
   other bloon exists), y-flipped Vector2.ToUnity (gives rateFrames 5), an AttackModel offset
   (Desperado's is 0). Candidates: Target.Position isn't the bloon centre (a lead / predicted
   point ~15 frames ahead at MOAB speed?), or the measuring entity isn't the tower. Next: read
   Target.get_Position and what Attack.GetVisibleTarget(Close) stores in it.
   Read: Target.GetPosition (@0x180c08bd0) = bloon position + the Target's stored offset;
   BloonManager.GetClosestTarget (@0x180fc9bf0) builds Target(bloon, offset) for bloons whose model
   +0x88 flag is set (MOAB class) with Targetting.CanHitMoab's (@0x180fdb200) offset: the first
   collision circle within range + its radius, its precalculatedOffset (MOAB circle 0: 6.3
   forward, r 14.7). Ceramics get no offset (fits rt 103). Tried in visible_close (MOAB: always
   the first in-range circle, env EXP_MOABOFF, reverted): desperado_502's first difference moves
   from throw 2 to throw 9, desperado_500 unchanged (with same-frame positions it needs an offset
   of 6.79..8.31 towards the tower, circle 0 gives ~6.3: one frame of MOAB travel short), and the
   set drops 13 -> 9. So the offset is real but something else (which frame's bloon position, or
   which circle / range CanHitMoab gets from GetClosestTarget) is still off; check the callers'
   range argument (param_4) and when Attack.GetVisibleTarget's brackets were built.
   Then (2026-11-04): Attack.GetVisibleTarget (@0x180dae830) -> Targetting.GetTarget
   (@0x180fdbba0) -> GetTargets (@0x180fdbe70), which first asks GetGlobalBest (@0x180fdb5f0):
   it returns a plain Target (centre) only when the bracket entry's struct (+8) has byte 0 AND
   byte 2 set (uVar6 there; the entry's high int is a segment index); otherwise a MOAB-class bloon
   (model +0x88) gets CanHitMoab's offset with range = the attack range (param_6). GetTargets'
   per-segment loop does the same for MOABs. The clone's visible_spot returns the centre whenever
   the segment point is within range + 2, so those two flags are the thing to identify (likely
   "segment fully in range" / "...") to know when a MOAB near the tower still gets its offset.
   Those flags are the ones the clone already has (GetPathSegmentsInRangeFast: point within range
   + 2, and line clear; game.rs towers_phase notes), and for desperado_500's MOAB both hold, so
   GetGlobalBest should give its centre: that contradicts the ~7 shortfall. BLOCKED on a
   recording: next needs SimRecorder to log BloonDistanceRateBonus.GetRate's Target (bloon,
   offset, position) and the measuring position per call (tools/mod), then a re-record of
   desperado_500 / 502 in the real game (needs the owner's go-ahead: no launching the game
   unasked).
0. **Engineer 30/34 (re-recorded with seeds 2026-11-03)**, next to work on. Done: RandomTargetSpread exact
   (Vector3.RandomOffsetFromRadius on syncedRandom), ArriveAtTarget with timeToTake 0 (3D distance from the eject
   point to the ground target / altSpeed, then its curve), SlowOnPopModel (Pin: a Slow only when
   Bloon.WillPopBloon). HYPOTHESIS P-SLOWONPOPUNIQUE: a SlowOnPop re-applied over its own stun keeps the time
   left (only layer charges reset); Super Glue's "Stun" (same isUnique / no cascade) does refresh, so find what
   tells them apart in Mutable.AddMutator / Slow.Collide (isExclusiveInMutationList and AddMutatorForNumLayers'
   cascade-as-refresh switch were the leads). Sentries (2026-11-03): RandomPosition (Land) is now the game's
   algorithm (VERIFIED-DISASM: rings, syncedRandom shuffle, CheckPositions' four lists, GetTargets' index + 1),
   so engineer_100's first Sentry lands at the game's (-82.31, -40.56); a sub-tower turret aimed at a bloon
   ejects along its aim (HYPOTHESIS P-SUBEJECT). Targeting files bloons on the path segment of the distance
   they had when the frame began (prev_dist), in both the target index and the per-bloon segment test: a
   tower processed after the bloons (a Sentry) fires the frame after one comes in range, aimed at where it
   is now (by recording: all six Sentries of engineer_100). engineer_100 now first differs at rt 601 (a
   projectile). A projectile-made Sentry's turret angle is stored relative to its rotation (the projectile's,
   e.g. 97.260574), so its shot rotation is base + (aim - base) in f32 (engineer_200 rt 17: -55.11087); expired
   RandomPosition blocking ignores sub-towers. Sub-towers leave the process list by ordered RemoveAt
   (RootObject.Destroy -> @0x1d996a0), so towers process in creation order; the W lines' order is the factory
   list, which swap-removes the dead tower ~30 frames later (don't mistake it for the process order).
   CreateTowerModel.positionAtTarget puts the Sentry on the projectile's Target point. TowerExpire counts
   round time ((int)(lifespan x 60) <= roundTime - made at). Sentry Champion sentries (SentryParagon) fire
   CreateProjectileOnTowerDestroyModel's BeforeExplosion at their base rotation on expiry; the explosion's
   radius is the sentry's range (LinkProjectileRadiusToTowerRange). useParentTargetPriority gives the Sentry
   the Engineer's target type. The First/Last/Strong keys and Close's rank use the frame-start (filed)
   segment too. A projectile's active FilterInvisible passes no camo (025). 025/100/200/250/300/320/500/502*/520 match.
   Sentry Expert: CreateTypedTower.CalculateTowerModel ported (type chosen when fired). Freeze skips bloons
   its DamageModel is immune to (400 matches). Sentries are selectable/sellable/retargetable
   (ignoreTowerForSelection); TODO: a selected Sentry's panel still shows the Engineer's name and paths, not
   the game's Sentry panel. Typed sentries always take the Engineer's target type (420_* match). CloseTargetTrack (Bloon Trap) and
   LimitProjectile's delayInFrames ported (004/005); RemoveBloonModifiers cleanses lead / regrow / fortified (030).
   Left: 032/052 (Pin re-stun, see above), upgrades_r30, 205: the game makes 200 syncedRandom draws before the
   trap's two at placement, the clone 102 (one RandomPosition shuffle of 102 points). The spawner and trap
   attacks each have a behaviour model plus an identical targetProvider model (two instances); a second
   shuffle (204) is wrong too, and breaks 250 (whose first logged draw follows exactly one 239-point shuffle).
   Find the other 98 draws (RandomPosition.Initialise / Shuffle per instance?).
   OPEN (032 / 052, Cleansing Foam): PathSegment's point has pointHeight = PointInfo z + 2 (VERIFIED-DISASM
   ctor @0xf6d050, literal 2.0 at 0x183e4fc3c), and ArriveAtTarget.SetTarget times altSpeed shots by the 3D
   |targetPos - origPos| (@0xc87ad0). engineer_032's foam to (-113.1, -18.9) eases in as if the target is at z 2
   (0.662 / 0.974 of the way). Making start_track_point targets z 2 fixed 032 to rt 1990 but broke 040 / 050 / 250,
   whose foam gets a RandomTargetSpread offset and is timed as if z 0, although RandomTargetSpread.Emit
   (@0xc4b720) passes Target.Position's z on to RandomOffsetFromRadius (z + 0). Find what drops the z there
   SOLVED: RandomTargetSpread.Emit makes the new Target at Map.GetTerrainHeight (committed, 032/052 to rt 2116).
   Layers-0 slows now survive pops (AddMutatorForNumLayers adds no charge for 0).
   Engineer 32/34 (2026-11-04): 205 and upgrades_r30 solved: RandomPosition's shuffle buffer starts at 200 (R m lines:
   Next(102) x 200, then Next(239) x 239), runs when the tower gets the model and again only when the model's
   fields change; CloseTargetTrack's draws come ahead of the Spawner's shot. Left: 032 / 052 (next line).
   P-SLOWONPOPUNIQUE table ($TEMP corr.py idea: per stun, later pop, dur): stops 2056 (988, 1064, 1089) refresh at the
   pop 2099 (dur 101), 2014 (1028) and 2098 (1163) don't; all pass under the foam. Tried and wrong: any other
   mutator on the bloon, the stun first in the list. Same nail model, damage 1, layers 2, isUnique.
   OPEN P-SLOWONPOPUNIQUE: engineer_032 rt 2099 contradicts it. Green 1064 was pinned at 2057 (Pin: Stun:Weak,
   1 s, layers 2, isUnique) and popped again at 2099; the game keeps it pinned to 2158 (a full refresh), while
   engineer_002 keeps the old time. Refreshing for all drops 002/003/004 (Engineer 19). AddMutatorForNumLayers
   (@0xfb01f0): with the model's +0x4e flag it resets the existing charge entry (ResetMutatorChargeCountForId),
   else it appends a new one; the time refresh is in Mutable.AddMutator (vtable +0x2a8). Find what differs
   between the two cases (charges left? which bloon the stun is added to, before or after Degrade?).
   (2026-11-04) Mutable.AddMutator (@0x180f34f20, live build) read in full: an isUnique mutator
   (+0x30) whose id the bloon already has makes it RETURN at once (no time refresh, no new entry);
   otherwise with updateDuration it finds the entry by id and, if its time left < the new time,
   sets it to that entry's own original time (+0x28); else appends. So engineer_032's re-pin at
   2099 can only be a NEW stun after the old one was removed: Green 1064's old stun must have run
   out of layer charges (2 layers) before the nail's SlowOnPop at 2099, e.g. the pin's own pop at
   2057 or another hit used one, while in engineer_002 a charge was left. Next: per hit at
   2057 / 2099 on 1064 and its children, which projectile (P lines) popped it and in what order
   (H lines: projectile bloon ...), and whether the stun was added to the parent before Degrade
   (its child then starts with layers - 1, game.rs 7564).
   Recording facts (engineer_032): 1064 Pink -> Yellow at 2057 by nail 1192 (pinned), only foam
   (1020 / 946, no pops) touches it until nail 1232 hits at 2098; Green at 2099, pinned to 2158.
   Ruled out: a unique re-add leaving the layer charges alone (game.rs "Some(x) if unique": no
   reset) drops Engineer 32 -> 25 and moves 032's first difference to rt 1862.
   Bloon.AddMutatorForNumLayers (@0x180fb01f0, live) read: it calls AddMutator (vtable +0x2a8),
   then, unless its updateDuration-like flag (param_7) is set, APPENDS a charge entry (count,
   count, the mutator INSTANCE) even when AddMutator returned for a unique duplicate; with the
   flag it resets the existing entry. Ruled out: "an old stun with 1 charge left is replaced by a
   fresh one" (EXP, reverted): 032's first difference moves to 1911 and engineer_002 breaks at rt
   74 (a 1-charge case there keeps its time). Next: Bloon.Degrade (@0x180fb1ad0), how the charge
   entries decrement and which mutator instances the child gets (and with what time).
   Read (2026-11-04): Bloon.DepleteMutatorsForNumLayers (@0x180fb2420): every chargedMutators entry
   count -= the layers popped; at <= 0 Mutable.RemoveMutator(that entry's INSTANCE) (a never-added
   duplicate's instance removes nothing). Bloon.CopyMutatorsFromBloon (@0x180fb0f40): the child
   copies all charge entries, then Mutable.CopyMutatorsFrom (the mutators actually on it).
   Ruled out as an emulation (EXP, reverted): "unique re-add: if the old has <= 1 charge, a fresh
   stun with layers + 1, else unchanged" -> Engineer 22/34. The clone's `layers` (one number per
   effect, filtered `layers > 1` at each degrade) can't hold two entries per id; model
   chargedMutators as a list of (count, effect instance) per bloon, deplete by layers popped and
   copy to children, before trying the order again.
   BETTER LEAD (2026-11-04): SlowOnPop.Collide (@0x180cde190) = Bloon.WillPopBloon then
   Slow.Collide (@0x180cde360), which calls AddMutatorForNumLayers(bloon, mutator, time, layers
   (+ damage if SlowModel.matchLayersWithDamage), updateDuration 1, applyMutation 1,
   SlowModel.cascadeMutators, ...): the append-vs-reset choice is cascadeMutators, and AddMutator
   runs with updateDuration: an existing id whose time left < the new time is set back to its own
   original time. engineer_032 fits that alone (the 2057 pin had 19 frames left at 2098 < 60 -> 60
   again, pinned to 2158). So engineer_002's kept time must come from the NEW time: AddMutator
   scales it by the smallest multiplier from the list the bloon's vtable +0x298 call fills
   (entries (float, enabled); "Stun:Weak"?). Also check that the BehaviorMutator's own isUnique
   (+0x30, the early return) is really set for Pin's stun. Next: name vtable +0x298 on Bloon and
   find which multiplier 002's bloon has. Bloon.FilterMutation (vtable slot 22, @0x180fb2fa0) only asks
   each bloon behaviour (IBloonBehavior.FilterMutation); plain Pinks / Yellows have none, so no
   multiplier there. Tried the plain refresh (EXP, reverted): Engineer 25/34, 002 off at rt 74.
   The two cases side by side: engineer_002 bloon 414 Black -> Pink pinned at rt 15, Pink ->
   Yellow by a nail at 57 (17 frames of stun left), moves again at 74 = the ORIGINAL end (no
   refresh, and not removed by charges); engineer_032 bloon 1064 Pink -> Yellow pinned at 2057,
   Yellow -> Green by a nail at 2098 (19 left), pinned to 2158 (refreshed). Same gap, opposite
   result: look for what differs (032 is 0-3-2 with Cleansing Foam hitting the bloon every
   frame; which tower / nail model made each hit; whether 032's 2098 hit came with a second hit
   that frame).
   RECORDED (2026-11-04, SimRecorder "M" lines: AddMutatorForNumLayers with the mutator's removeAt
   before/after via GetMutatorById, DepleteMutatorsForNumLayers, CopyMutatorsFromBloon; new
   recordings in pending/_engineer_m/, the clone MATCHES their 002 and diverges in 032 at 2116 as
   before). engineer_002 bloon 414: stun at 14 (60), deplete 1; at 56 re-add "before 18 after 60"
   (GetMutatorById's removeAt refreshed), deplete 1; yet it moves at 74 = the ORIGINAL end.
   engineer_032 bloon 1064: stun at 2056 (60); at 2098 re-add "before 18 after 18" (not
   refreshed), deplete 1; yet it stays pinned to ~2158 = the NEW end. So the TimedMutator that
   GetMutatorById returns isn't what holds the bloon in one of the two (two instances with the id,
   the first one returned). Next: log Mutable.RemoveMutator and every TimedMutator on the bloon
   (id, removeAt) each frame for those bloons, and the Bloon speed / stun state.
   SOLVED the re-pin rule (2026-11-05, SimRecorder per-frame "S bloon id:removeAt ..." lines = the
   bloon's whole Mutable.mutators list in order): a repeat Pin adds a SECOND Stun:Weak TimedMutator
   at the binary-search slot (`mutator_slot`, len / 2); this pop's depletion empties the old
   charge entry and RemoveMutator takes the FIRST TimedMutator with that shared mutator: new one in
   front -> the old time stays (002), behind -> a fresh 60 (032). Built (game.rs, the `unique`
   SlowOnPop branch). Left for 032 / 052: the clone's effect list must hold the game's DUPLICATE
   instances too: Cleansing Foam's Slow (unique, refresh in the export) is added as a second
   TimedMutator by each puddle (032 bloon 967 at 1958: [Slow, Stun, Slow]), which moves the stun's
   slot; the clone merges them ([Stun, Slow]) and keeps a stun the game drops (032 now first
   differs at 2032). Model duplicate instances (only the first per id applied: ApplyMutation) in
   `Bloon::effects` before going on. DONE (2026-11-05): a slow put on again without cascadeMutators
   (AddMutator @0x180f34f20 refreshes the one it has only with cascade) is a second instance at
   `mutator_slot`; the glue level still rises on the first (highestGlueLevel). Engineer 34/34. Then the 003 / 032 / 052 / 250 / 300 / 320 / 400 / 420_* / 500 / 502_* / 520 /
   upgrades_r30 groups.
0. **Sub 32/32 EXACT (2026-11-04)**. Learned (VERIFIED-DISASM unless noted): Emission.BaseEmit raises the emit point to
   Target z less the bloon model's height (a MOAB just popped into a Ceramic: 120 - 20 = 100); CollisionChecker: a
   blocker hit is CollideMap + RootObject.Destroy, no Expire; Weapon.Process does nothing between rounds, a throw in
   progress waits too; CreateEffectProjectileAfterTime useTargetPosition (Ballistic Missile, 18 frames) gives the shot
   a new Position at GetPositionOfTarget for that frame; Target.GetPosition: destroyed bloon = the cached spot (where
   it was when the throw started; readers hold copies of the struct), a REUSED factory object = the new bloon's
   position (PT lines show it), so a blast can land on a new bloon, the frame's spawn included; a throw whose target
   died: an instant shot sits on the eject point after its first frame and keeps the Target; Submerge.Attatched sets
   target type Submerge on the upgrade that adds it. P-POOLBACK (from recordings): a bloon made and fully popped in
   the same frame frees its object at once.
0. **Sub, older notes**: sub_005 / sub_025 (Sub Commander) first
   differ at rt 675: the main dart (TrackTargetModel, pierce 1, recorded at z 8.7, P line's emittedFrom z and
   Position z) expires one frame after it's made and CreateProjectileOnExpire.Expired (@0xca4a00) emits the
   Airburst splits at the projectile's vtable-0x828 position, which the recording shows at z 100 (85 such
   lines, only in the x-x-5 recordings); the clone keeps 8.7, so a split meets a tree blocker the game's flies
   over. Find what puts the dart at z 100 (TrackTarget? the Commander buff?).
   Earlier notes: Airburst's split angles are k x step + (rotation +
   startingOffset), the sum grouped (002 / 004 / 502_* match). Open groups:
   - 040 / 050 / 052 / 250 fire their first shot one frame early (clone 476, game 477, the same aim
     -27.256102): the bloon is in range from 474, so it's the line-of-sight test (map Logs). The only data
     difference from 030 (which fires right) is the eject point (y 25 vs 19.5): check whether
     Map.IsTargetLineClear runs from the eject point, or the tower position plus something.
   - SubCommanderSupport (VERIFIED-DISASM @0x180d910d0) now exact: DamageModels not named FirstStrike x damageScale
     + damageIncrease, every DamageModifierForTag / ForBloonType additive x damageScale, +pierceIncrease on every
     ProjectileModel (sub-projectiles too). 005 / 025 are bloon-exact; open: five Airburst splits at rt 664
     start at z 100 in the game (CreateProjectileOnExhaustFraction emits at the parent's 3D position, so the
     parent dart was at z 100 when its pierce ran out on the MOAB, though recorded at 8.7): a low split then
     meets a height-100 log in the clone. 205 still diverges (look from its first difference).
   - 030: instant shots made this frame no longer age in the instant pass (Ballistic Missile's 0.6 s = 36
     frames). Now first differs at rt 955: an Instant missile whose target went at 946 holds still, then at 955
     jumps back to its first target point (Target.Position falls back to the stored point some frames after
     the bloon goes: find what marks the bloon destroyed then).
   - 040 / 050 / 052 / 250: the first shot is a frame early with the same aim (game 477, clone 476). Not line
     of sight (no blocker near the line) and not range (in range from 474). All four used First Strike
     (a one-shot processOnActivate ActivateAttack) at 120: check whether that reorders the tower's attack and
     weapon processing (weapon reading the attack's target from the frame before).
   - 001 / upgrades_r30: bloon-exact, projectile positions only.
0. **Tack 21/25 (2026-11-03)**, re-recorded with seeds. Spin (VERIFIED-DISASM @0x180c92af0 / b30): every
   SpinModel weapon of the tier (ability attacks' too) has an angle from when the tower has the model,
   + rotationPerSecond x 1/60 per frame, wrapped only at >= 360; a shot reads it before that frame's step and
   is turned by it (Vector3Boxed.Rotate) with rotation + angle (Blade Maelstrom at -810.00006). Ability
   attacks' lifespan counts round-clock frames (a held clock frame isn't counted) and an activation between
   frames doesn't count the others again. Open: tack_500/502, the Inferno Ring meteor's y is 1 ulp off at
   rt 522 (TrackTarget / TravelStrait / Vector3Boxed.Rotate all match the decompile: look at AngleBetween's
   atan2f and the target point); tack_520; tack_upgrades_r30.
   SOLVED 500 / 502 / upgrades_r30 (2026-11-05) with SimRecorder's new D lines (each projectile's
   Direction every frame): the meteor's LAUNCH direction was already 1 ulp off, it is the line to
   the target divided by its f32 length, not rebuilt from the atan2 angle (game.rs `seek_launch`).
   tack_520 SOLVED too: the meteor has TravelStrait 99999 s and AgeModel 20 s; the export kept only
   the first as `lifespan`; each ends the shot on its own, so the shorter wins. Tack 25/25.
0. **Ice 25/25 (done 2026-11-03)**, all re-recorded with seeds. What it took, all VERIFIED-DISASM:
   AddBehaviorToBloon.Collide draws syncedRandom for chance > 0 (Icicles 25%) after its filters, also on a
   hit immune to the damage (Projectile.CollideBloon's passes before the DamageModel run regardless:
   `pre_damage_effects`); Slow.Collide skips immune bloons only for "Permafrost" ids; FilterMutatedTarget
   (projectiles, `skip_mutated`) with Mutable.IsMutatedBy's id / idMajor / idMajorMinor match (icicles ignore
   bloons carrying Ice:*); copies made by a degrade get their mutators with the parent's time left as their
   total (a refresh restores that), their own CarryProjectile icicles (collidedWith = the popped bloon's
   layerId), and EmitOnPop re-armed only on copies; RemoveMutatorsById destroys carried projectiles at once.
   OPEN (INFERRED): CopyMutatorsFrom passes the source TimedMutator's removeAt (0x18) as the copy's duration,
   so a copy's totalDuration should be the parent's time left; ice_025 needs that for freezes, but glue_005 /
   glue_025 need copied glue mutators to keep the full lifespan on refresh. Applied to freezes only; find what
   differs (removeAt may be absolute, or Slow / AddBehaviorToBloon refresh another way).
0. **Glue 34/34 (done 2026-11-02)**: the last recording (glue_upgrades_r30) needed the game's mutator and
   behaviour order, now modelled from the disassembly: Mutable.AddMutator's SortedListLite insert (@0x181ffcdb0,
   binary search @0x18014ca90, Mutable.SortMutators by priority; Slow and AddBehaviorToBloon mutators are all
   priority 1) puts a new mutator at index count / 2; CopyMutatorsFrom (@0x180f35ac0) re-adds the parent's in order
   on each new child; a bloon keeps its behaviours when its model changes and adds new ones last (`Effect::seq`);
   DamageOverTime.PostDegrade (@0x180fe54d0) gives each child's first DamageOverTime the parent's last lastTick
   (only the first mutator with an id is applied). New children's DoTs start over (Initialise). The fitted
   P-DOTDEGRADE hypotheses are gone. Every other set is unchanged.
1. **Bomb (33/34, done but bomb_032's 1-ulp frags)**: re-record its scenarios with `# seed` first (ground rule), then
   work through the first differences (open: 003/005/025/205 throws, 004/032 positions).
   Re-recording (2026-11-02): bomb_000 re-recorded with its seed (no R lines: a 0-0-0 makes no synced
   draws) and MATCHES; all 34 now re-recorded with seeds: still 28/34. DIFF: 003 (throw #12), 005 / 205 (first
   throw game 132, clone 127), 025 (throw #38), 004 (801 position frames only), 032 (9 position frames).
   bomb_005 (0-0-5): SOLVED rt 78: the Cluster fragments' ProjectileModel has dontUseCollisionChecker
   (CollisionChecker.Process @0x180f31590 skips it; `Proj::no_checker`, not in the instant pass), so they
   never hit the MOAB they're made in. SOLVED rt 87: RandomRangeTravelStrait.Initialise (@0x180cd46c0)
   draws lifespanFrames = (int)(((max - min) x synced NextDouble + min) / speed x 60 + 0.5) per fragment
   (`random_range`; the clone's draws now equal the R lines). NEXT: throw #1 (the second throw) is at 132 in
   the game, 127 in the clone (first position difference rt 88, empty lists: a count difference).
   (Fixed too: compare.sh --one dropped RNG lines, a missing `|` in its filter.)
   SOLVED rt 88: the formula fits once read with Bomb Blitz's own range (20..30, not another model's
   22..40): expiry = made + lifespanFrames; the fragment was cut short by a tree, but CollisionChecker
   skips map blockers too for dontUseCollisionChecker. SOLVED rt 120: AbilityDamageAll.Activate
   (@0x180df6800) for the scenario's ability (Bomb Storm). 003 and 004 now MATCH. NEXT (005 / 025 / 205, rt
   1190) SOLVED: AbilityModel.activateOnPreLeak (Ability.OnPreLivesLost @0x180dfa8e0 -> Activate -> IsReady):
   the Bomb Storm goes off when a bloon is about to leak and pops it too; abilities start at cooldownFrames x
   0.33 (Ability.Initialise; none with startOffCooldown, all with resetCooldownOnTierUpgrade; P-ABILITYINIT:
   set on the first tick); maxActivationsPerRound counted (reset at round start); the harness's scenario
   ability is Activate(true), which keeps the cooldown; this frame's Spawner bloons exist for the storm
   (`frame_spawns`). 005 / 025 / 205 MATCH. bomb_032 (left, bloons and weapons exact): at rt 1738 four of a
   0-3-2 blast's 8 frags (rotations -100.13512, -55.135117, 79.86488, 124.86489) are 1 ulp off in position
   because one direction component is (velocity 5 x dir, so sin/cos of the angle): the same open 1-ulp
   Vector2.Rotate question as the Lord Phoenix drift (Wizard notes). Left for the sin/cos investigation.
   (2026-11-04) Frags move start + 5 x (sin r, cos r) in the recording's frame. The P line's
   rotation isn't the emission angle: ArcEmission's (r - 180) + k x 45 from the bomb's 34.864876
   gives 79.864876 for k = 5, the recording says 79.86488 (and 34.864883 for k = 4), so the
   recorded rotation is derived back from the direction; fitting sin/cos against it is misleading
   (with it, correctly rounded double sin/cos match 14 of 16 coordinates, a cumulative 45-degree
   Vector2 rotation 8). Next: compare the clone's direction vector per frag (game_dir of the
   emission angle) to the recorded displacement / 5 directly. Done: with exact sin of the clone's angles
   ((34.864876 - 180) + k x 45), frags 1 and 5 (|sin| ~ 0.984) need |dx| 1-2 ulp larger, i.e. the
   game's angles are slightly larger (towards +90 / -90 from 79.86 / -100.14), as the recorded
   34.864883 for k = 4 suggests: the emission's base rotation may be 1-2 ulp above the bomb's own
   34.864876 (Weapon / emit rotation computed separately, e.g. from the eject direction).
   (2026-11-05) The P line's rotation field IS EjectRotation, so the frags' 79.86488 etc. are their
   emission angles: ArcEmission ran from a base of 34.864883, while the explosion projectile 2564
   made the same frame carries EjectRotation 34.864876 (the bomb's). Not the base: atan2 or
   Vector2.Angle of the bomb's rotation-made direction (both give back 34.864876), nor the hit
   bloon 2409's direction. CreateProjectileOnContact.Collide (@0x180ca2a60) passes Emission.Emit
   (vtable +0x298) the projectile MODEL, spawnPosition, a Target(bloon), sim time, EmittedBy and
   the projectile's +0x1e0: no rotation, so the arc's rotation comes from inside Emit (ArcEmission's
   own field, or +0x1e0). Next: decompile ArcEmission.Emit for where `rotation` comes from, or log
   it with SimRecorder (a postfix on ArcEmission.Emit / GetDirection).
   SOLVED (2026-11-05): ArcEmission.GetDirection (@0x180c37590) takes the rotation from the OWNER
   TOWER (FUN_1824b5050 on param_7), then its emission behaviours (vtable 0x818), then (rot -
   angle/2 + offset) + k x slice. The tower had turned on to 34.864883 since throwing the bomb.
   Built for CreateProjectileOnContact Arc emissions without a direction-offset behaviour (not
   EmitOnDamage, which Sniper's fans use). Bomb 34/34.
2. **NOW: Sniper 19/34** (see Sniper notes): all 34 re-recorded with seeds (2026-11-02, still 19). sniper_040
   (Supply Drop): toggled-off abilities can't activate (ToggleableAbilityBehavior via CanUseAbility; AmmoSwap
   starts off: `toggled_off`, P-TOGGLE); RandomPositionBasic.GetTargets exact (MoveNext @0x180dd9e70: r =
   d1 x (max - min) + min, angle = (float)(d2 x 2 pi) in double, redrawn until Map.IsPointOnMap(p,
   -mapBorder)); an Instant shot follows a newer bloon at its previous spot (the TrackTarget born rule).
   First difference 121 -> 1902: Bouncing Bullet 1541 (pierce 4 -> 1, bounces used up) is gone in the game at
   1902 (Retarget doesn't expire it: Collide just returns at currentBounceCount 0); the clone keeps it.
   Find what ends it (the Instant's target, the frags' EmitOnDamage, or pierce). Its RetargetOnContact: distance
   40, maxBounces 9999999, delay 0.1, expireIfNoTargetFound; Collide (@0xcf6ae0) spends a bounce and destroys
   it when GetTarget finds nothing (no pierce check); pierce is 1 on both sides at 1901.
   NOTE: H lines are written BEFORE their frame's F line (they belong to the next F, SimRecorder.cs
   CollideBloonPatch). Read that way, sniper_205 (and its _close / _last / _strong, 10 position frames each)
   rt 954-955: shot 2643 leaves bloon 2626 at 0 hp at 954; shot 2633, made at 954 aimed at it, collides with
   it at 955 (pierce stays 1) and is removed that frame (PL x2633); the clone's shot outlives its target by
   5 frames. sniper_040's bullet also goes in the frame of its rt 1902 collision. Likely one rule: an Instant
   shot is removed after it collides with its Target (or with a Target that died); confirm in InstantModel /
   Projectile.CollideBloon before coding it. Checked: Instant.Process (@0x180cc1b30) doesn't: with an
   invalid Target it destroys only with destroyIfInvalid (+0x30); when the Target's bloon id changes
   (lastBloonId +0x70) it becomes a position Target at lastBloonPosition (+0x74). So look at the emission
   (InstantDamageEmission) and the projectile's AgeModel next: in sniper_205 the clone's shot had 6 frames
   of life left at 954. Also checked: InstantDamageEmission.Process (@0x180c421e0) collides its proj
   with its target once, the frame after Emit, whatever the bloon's state; Projectile.CollideBloon
   (@0x180c8b970) returns at IsCollisionValid false without using pierce (so the H line of a dead
   target shows pierce unchanged); InstantDamageEmission.OnDestroy only clears fields. destroyIfInvalid is
   false for the 2-0-5 shot (lifespan 0.1 s). Projectile.IsCollisionValid (@0x180c8d840) has no destroy either. Still open: what removes it at 955 (
   @? and its callers, Exhausted, PL list handling in SimRecorder).
   sniper_005 (5 position frames, first rt 457) is the same pattern: shot 3838 (the missed-frame second shot)
   targets 3801, which shot 3848 pops at 456; at 457 its H lines are with dead 3801 and with Yellow 3819 (an old
   bloon, not a child) and it's gone that frame. KEY: SimRecorder logs H on every Projectile.CollideBloon CALL,
   valid or not (hp / pierce unchanged = refused). FilterAllExceptTarget.FilterBloon (@0x180c1d3c0): valid
   Target -> ObjectId.op_Equality(target, bloon); invalid Target -> false, so 3819 was refused. So in all three
   recordings (040, 205_x, 005) the game removes an Instant shot whose Target is dead / done at its next
   collision step, without any valid hit. Still to find in the decompile: what does it (candidates: the
   CollisionChecker's handling of a refused CollideBloon, Age). Live Projectile.CollideBloons @0x180c8bd70 (grid)
   calls IsCollisionValid first and only then CollideBloon(force=1), so a refused bloon there makes no H line;
   the H with Yellow 3819 must come from the other overload @0x180c8bce0 (FUN_1824b4110 loop) or another
   caller: find which, then what destroys the shot.
   Lifetimes in sniper_205 (P lines): 7 shots live the full 6 frames (lifespan 0.1) though their Target is dead and
   their H lines are refused too (e.g. 4727 at 3206: target 4649 already dead when made) - the clone gets these
   right. The 3 that live 1 frame (1893 at 198, 2633 at 954, 3363 at 1869) had a target alive when made and killed
   that same frame by the sibling shot of a missed-frame double (2633 made before 2643, which pops 2626). So the
   rule is about that order (Instant lastBloonId set at creation, then the bloon dies; or the emission's once
   collide), not a dead target as such.
   (2026-11-02, later) This one rule is what 9 of the 15 failing recordings show (005, 020, 025, 205 x4,
   420_close, 520: bloons and weapons exact, only position frames). Ruled out in the decompile, none
   destroys or ages the shot: CollisionChecker.Process (@0x180f31590: grid query -> Projectile.CollideBloons
   list overload @0x180c8bce0, the source of the refused H lines; its only Destroy is a map-blocker hit),
   Projectile.CollideBloon (@0x180c8b970: Bloon.PreCollision first, a refused one returns 1),
   Bloon.PreCollision (@0x180fb59f0: bloon behaviours only), ProjectileFilter.FilterCollision
   (@0x180cd1f90), FilterAllExceptTarget.FilterBloon (@0x180c1d3c0), InstantDamageEmission.Emit / Process,
   Emission.BaseEmit (@0x180c3dce0: the double-shot flag isn't passed on; slot 105 is set_EmittedBy),
   Weapon.SpawnDart (@0x180c51420: the missed shot is Emit(..., doubleShot=1)). Age.Process (@0x180c862d0)
   expires at lifespanFrames <= now - the projectile's creation time (an interface call, slot 0xf); its
   only caller of SetToExpire is CreateProjectileOnTowerDestroy.CreateProjectile (@0x180d14910: unrelated). Note InstantDamageEmission keeps ONE `proj`:
   a double's second Emit overwrites the first, so the first never gets the once-collide. Next:
   check where a Projectile's creation time is set (could a double shot's be backdated
   by the missed frame?), and the map-blocker branch (an instant shot at its dead target's
   lastBloonPosition, z?). The game also draws
   `R r 0 1000` at 119 (Supply Drop) that the clone doesn't (no later draws, so no desync yet). Then Tack 17/25, Sub 16/32, Beast Handler 9/34, Engineer 7/34,
   Desperado 6/34, then the 0/x towers.
3. Powers still to build (item 5 above has the list): the tower Powers that need TowerExpire on a
   parentless tower (spawn_sub needs a parent), abilities on Power towers, makeshift water, Energising
   Totem, Pro Powers; their effects / sounds / placement drag.

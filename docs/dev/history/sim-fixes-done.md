# Sim fixes done

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### DONE Psi DestructiveResonance pierce (2026-12-01, HYPOTHESIS P-TICKORDER, RRBTD6_NO_TICKORDER): Bloon.Process (the
  mutator timers, Psi's hold ending, DoTs) runs in the bloons' creation order (`order`), not the bloon list's. Two holds
  ending in one frame make their DestructiveResonances in that order, and the first one's hit on a Black makes the split's
  copy carry its hit (map_balance_psi rt 2117: 818's Resonance before 1052's). map_balance_psi, map_patspond_psi and
  map_polyphemus_psi MATCH; full Mac regression 2357 -> 2360, no losses. Old notes:
  (was) OPEN Psi DestructiveResonance pierce (2026-12-01): map_patspond_psi rt 2257, map_polyphemus_psi rt 2663
- The only differences left in both (bloons, positions and weapons match): a DestructiveResonance projectile's pierce
  (patspond: 2345 at (-154.42, -4.42), game 8, clone 7; polyphemus: 1928 at (-108.90, 6.41), game 1, clone 2).
- The recording logs HP / H lines even for collisions that do nothing: hits on a bloon already in the projectile's
  hit list, or on a child that inherited it (distribute; patspond 2256: 2345 "hits" Pink 2360, split off White 2337 by
  2345's own pop at 2255, and it stays Pink with pierce unchanged), and every hit in a projectile's expiring frame
  (2327 at 2256, 2345 / 2352 at 2257: no damage, no pierce). Only hits whose HB line shows a change cost pierce.
- polyphemus rt 2661: 1892 hits Red 1356 (HP field 1) with no pop and no pierce, then pops it at 2662 as HP field 0.
  The HP / H third field (0 / 1) isn't decoded yet (0 = the projectile's PT target?).
- Next: a clone per-hit trace (projectile uid, bloon id, layers popped, pierce before / after) for rt 2255-2257 and
  2660-2663, mapped to the game's ids by spot, to find which collision the clone charges that the game doesn't.

### DONE An Instant shot follows a newer bloon that leaks this frame (2026-12-09)
P-INSTANTLEAKED: the shot's Instant.Process runs before that bloon's Process, which leaks it (Bloon.Leaked
@0x1812f2f80 -> RootObject.Destroy @0x181280ca0, invalid only from then), so the shot takes its spot before the
move (Game.leaked_now). Recording sniper_040_mk58 rt 3255 MATCH. RRBTD6_NO_INSTANTLEAKED.

### DONE Retaliation: a running Turbo blocks activation; counted on round time (2026-12-09)
P-TURBOBLOCK (VERIFIED-DECOMP 58.2 Turbo.IsActive @0x1811a16b0, Ability.IsReady @0x181126900): unless
dontBlockActivation (DanD's Transform only; data `dont_block`), a running Turbo makes its ability active, so a
forced Activate(true) leaves it. P-TURBOROUNDTIME (HYPOTHESIS): its timed mutator counts on roundTime (a frame the
round clock holds isn't counted). Recording sniper_015 (Retaliation 392 -> 812, forced activation at 400, clock held
at F 485) MATCH. RRBTD6_NO_TURBOBLOCK, RRBTD6_NO_TURBOROUNDTIME.

### MERGED INTO P-ROUNDSETTRACK: Spike Storm lists shuffled at the round set (2026-12-09)
P-ABILROUNDSET (b8a69106) modelled TargetTrack.OnRoundSet's shuffle for onlyTargetPathsWithBloons ability lists
(spike_042, spike_052); master's P-ROUNDSETTRACK (d5535eb2) is the same rule for every such list (own attacks
and abilities, tower order at the start of frame 1, TrackSet.gen_pending), so the branch's code was dropped in
the merge and spike_042 / 052 are checked under it.

### DONE A Buccaneer main gun's first throw arms no secondary (2026-12-09)
P-ALTLINK, `WeaponState.alt_linked`: FireAlternateWeapon.EmissionStarted (VERIFIED-DECOMP 58.2 @0x180f9c600) sets
the secondary's fireWeapon / frameOfValidFire = time + 1 only when its `behavior` link is set; with it null
(Initialise @0x180f9c880 and UpdatedModel leave it) the emission only looks the FireWhenAlternateWeaponIsReady up
(matching weaponId) and keeps it. Recording bucc_140 FA lines: the Cannon fires at 488 / 546 / 604 / 662 / 720 /
778, the secondary looks at 546, 662, 778 (68-frame shared cache); the clone looked at 488 and so ran a throw
early. Root bucc 53 -> 55/67 (bucc_140, bucc_240). RRBTD6_NO_ALTLINK.

### DONE Segment line of sight from a Buccaneer's side (2026-12-09)
P-LOSOFFSIGN, `los_clear`: Attack.GetPathSegmentsInRange (VERIFIED-DECOMP 58.2 @0x1810cfba0) checks the second
line from tower + Vector2.Rotate(CheckFromOffset, additionalRotation + get_Rotation(point - tower)); Rotate is
clockwise, so additionalRotation goes in with the minus sign in the clone's counter-clockwise frame. Only the
Buccaneer (-90) has both. Recording bucc_101 rt 211: the clone checked from (-119.74, -22.35), behind LogBlocksL,
took the MOAB's front circle; the game aims at the centre. Root bucc 45 -> 53/67. RRBTD6_NO_LOSOFFSIGN.

### DONE Absolute Zero pulse radius (2026-12-09): P-PULSELINK (secondary at the linked primary's radius) fitted the Dec 2
  ice_050/052/250 and was removed: the 58.2 re-records and _complex/ability_ice_050, late_ice_050_r98 match only with the
  GlobalProjectile at its own 9999999 radius (MultiEmission.Emit @0x180f378f0 emits the model as is; OnRangeChanged
  @0x181062fa0 re-radii a secondary only with the linked model's _name). Details: research/sim/58-leads.md 6d.

### DONE (2026-11-20): MOAB Takedown order (was HYPOTHESIS P-TAKEDOWN), shared collision circles by family, angle filters regathered by supports
- MOAB Takedown target order:
  - TargetGrapplable.GetTargets (VERIFIED-DECOMP @0x180de4610): BloonManager.GetTargets First
    within the ability attack's range (exported `takedown.range`; 9999999 on every Buccaneer),
    with FilterBloon (@0x180de4010: Attack.FilterTarget, MOAB-class tag 0x2000, not grappled).
  - Then OrderByDescending(BloonModel.danger), stable. The clone had sorted by RBE; DDT danger
    13 is above ZOMG 12.
  - GrappleEmission.Emit (@0x180c41090) walks that list, skipping what it can't afford.
  - GetHooksRequired (@0x180de40f0): Zomg (0x400) zomgHooksRequired; Bad (0x1000) or Miniboss
    (0x8000) badHooksRequired; else 1. The tag bits are in BloonModel/Tag order (Camo 1 ... Moabs
    0x2000, Boss 0x4000, Miniboss 0x8000).
- CollisionGroupData sharing: probe cg_probe (scenario flag `cgprobe`: "# cg model groupModel
  array data0" lines).
  - Every BloonModel of a baseId shares its CollisionGroupData objects (Fortified, Camo, Glued,
    Shielded); each boss tier has its own.
  - So `kind_rot` (precalculatedOffset = the family's last SetRotation) is keyed by
    `coll_group`.
  - Recording bucc_050_danger_r102 rt 794: a Zomg's frags meet it by the ZomgFortified's 90, not
    its own 37.4.
  - `visible_spot` (GetVisibleTargets' CanHitMoab) now uses `mrot` too (rt 941).
- FilterTargetAngleFilter (Initialise @0x180c76d80, FilterEmission @0x180c76350): a look pushes
  its time / result into the filters on its list.
  - Initialise lists the shareFilterTargets filters already there; UpdatedModel regathers,
    appending.
  - So once any support's mutator has changed the tower (a Radar Scanner village), the lists hold
    each other both ways, for good. New recorder line "FG tower weapon names..." shows the lists.
  - `Buff::touched` sets `Tower.upgraded`.
- DONE: recording bucc_050_danger_r102 (pending/bucc) MATCHES; the rt 1149 DDT hit was the
  spawn order below.

### DONE (2026-11-20): round-102 village batch 4 (3 of 6 fixed to MATCH)
- mortar_205 MATCH (mortar 27):
  - RemoveBloonModifiers.Collide (@0x180cd5820): bloonTagExcludeList / bloonTagExplicitList
    (export `cleanse_exclude` / `cleanse_require`). Shattering Shells leave Zomgs and Bads
    fortified.
  - With no DamageModel, cleanseOnlyIfDamaged's WillDamageBloon test is skipped (the
    StripExplosion).
  - Bloon.UpdatedModel (@0x180fb7b40): a new maxHealth scales health:
    (int)((float)health / old x new).
- desperado_502 MATCH (desperado 35): TheBlazingSun.ProjectilesCreated (@0x180c961a0), at
  stacksToBurn stacks, puts burnBehaviorModel straight on each shot's Target bloon and emits
  burnBehaviorArea at Target.Position through its emission (`blazing_created`; export
  `blazing_burn` / `blazing_area` / `blazing_emission`). This was missing entirely before.
- dartling_502 MATCH (dartling 27): the weapon path's Ray of Doom scan skips `unplaced` bloons,
  like `exhaust_line`. The line walked again after the initial hit doesn't take the new MOABs of
  the BFB it popped.
- DONE (2026-11-20): combo set (pending/combo, round 102, 1800 frames): two villages + Ninja
  2-0-5, Alchemist 4-0-0 + village + Dart 2-0-5, Super 0-4-0 + Village 0-3-0 + Alchemist 4-0-1
  with abilities at 120, Tack 2-0-5 + Village 2-2-0 + Alchemist 4-0-0 + Ice 0-3-0 + Sniper 0-2-3.
  Three matched as recorded; combo_abilities (rt 287) fixed: a brew gone with its last shot is
  off at once, so the tower's later weapons that frame run at the plain rate (the Tech Terror's
  first arm doubled at the brewed rate, its second didn't: `brew_rate` in the weapon loop).
- DONE (2026-11-20): combo batch 2: combo2_two_alch MATCH as recorded; combo2_abilities MATCH
  after (a) RangeMutatorClass's name pairing: the lifespan add comes from the first attack of the
  same name in the unmutated model (Blade Maelstrom's attack is named like the main one: 2 s +
  0.342 x 0.1 = 122 frames) and (b) Turbo Charge off for the weapons in its last frame (as brews).
- DONE (2026-11-20): combo batch 3 (Mortar 2-0-4 + Heli 2-0-3 + Village 2-2-0 + Alchemist 4-0-0;
  Druid 2-0-4 + Spike 2-0-4 + Village 0-2-0 + Farm 2-0-3, abilities; Engineer 2-0-4 + Sniper 2-0-4
  + Village 0-3-0 + Alchemist 4-0-1 + Bomb 2-0-4, abilities), all MATCH after:
  (a) a banana's RandomPosition point is drawn the frame it goes, in the farm's turn (after the
  Spike Factory's reshuffle that frame; farm_004 alone can't tell);
  (b) BeserkerBrewMutator.Mutate (@0x1811bf5d0): set_Rate(rate - rate x rateUp), not rate x
  (1 - rateUp) (a 1.5 s Bomb at 76 frames, not 77): `Buff::brew_up` / `WeaponState::brew_up`;
  (c) MoabShoveMutator.Mutate (@0x18121ff50): Zomg and Ddt take zomgPushSpeedScaleCap even with
  the zone's Zomg filter (`MoabShove::zomg_cap`; a 2-0-3's DDT at x0.75);
  (d) compare: the ability throw pass keyed towers without weapons (a village) too.
- combo batch 4 (pending/combo_open, round 102): fixes so far, all sets still full:
  (a) RateBasedAnimationOffset from the MUTATED model rate, redone as it changes (Dartling 0-0-4's
  guns leave 15 / 26 / 39 frames on under a Jungle Drums village and a brew landing mid-wait);
  (b) a brewed tower's projectile models are run-time copies (TravelStraitSlowdown maxDistance =
  lifespanFrames x speedFrames: a 0-0-4 pellet under a village goes 199.3, not 182).
  OPEN combo4_dartling_sky rt 921 (4 frames): EmitIceShrapnel (count 2, range 300) skips a camo
  DDT at (-100, 40) 52 from the bolt for two Bfbs ~60 away (both shards at -90), yet at rt 1494
  targets another camo DDT; not camo, not path-segment order, not segment distance, not LOS.
  GetTargets(range = model +0x5c, count = +0x60, segments from the BloonManager static at
  +0x48..0x58, camo flag false). Chilled.BloonFilter (@0x180c99ba0): not tag bits 0x1000/0x8000,
  not BloonModel.isImmuneToSlow (+0x93).
  (2026-11-21) Not a plain camo filter: with `!b.camo()` rt 921 matches but rt 1494 breaks.
  There the shards (from ZomgFortified 3854 at (-61.89, -22.9)) go to Bfb 4700 (24.35) and camo
  DDT 7772 (34.85, never decamoed), skipping Bfbs 4847 (24.56) and 4769 (27.72) on the same
  segment as 4700 (all three under IceShardFreeze since 1441). At 920 (from Zomg 627) they go to
  4700 (76.28) and 3854 (78.27), skipping DDT 4631 (72.08). So the pick is not by bloon distance:
  look at BloonManager.GetTargets (@0x180fcacc0: PathManager.GetPathSegmentsInRange(pos, range
  + 40 unless param_7, ...), then the brackets) for the order it hands out (segment point
  distance? one bracket per segment?).
  combo4_quincy: rt 214 FIXED, a hero counts in VagrantWeaponBehavior's tower zone (Quincy +
  village + Alchemist: 3 towers, 22 frames); the first shot is rate-timed (no target: the Zomg's
  circle is behind the entrance trees). rt 1032 FIXED: at the Vigilante recompute a
  non-fixedRange Vagrant weapon counts the bloons of the tower-range attack's zone (the
  shotgun's 36 zone held 1, the 60 one 5: 38 frames as the game's), a fixedRange one and an
  attack at the tower's range keep their own (desperado_032 / 052). Bloons now match all 1800
  frames; OPEN rt 1230: Quincy's L15 LongProjectile arrows (6940 / 6952, made 1218; seek 360
  deg/s, RetargetOnContact distance 54) hit DDT 6477 at 1229 and the game's snap 82.97 -> 95.73
  (12.8 deg in one frame, so a retarget, not the 6 deg/frame seek) toward +x; every bloon within
  54 is already in their hit list (3259, 4284, 4358, 4403, 584 at 1218, 6764 at 1219, 6477 at
  1229), so the clone finds none and keeps 82.97. Find what Retarget aims at then (GetClosestTarget
  ignoring collidedWith? the seek target's circle?): the heading fits neither 6477's centre
  (-2.8 deg) nor its back circle (-4.4 deg) from the shot.
  FIXED 2026-11-21: the retarget is DDT 5322, 74 off; GetClosestTarget's CanHitMoab turns the
  circles by the family's shared rotation (`mrot`), not the bloon's own, so its front circle
  (10.4 ahead, r 19.85) is within 54. rt 1480 FIXED: a berserker brew's pierce goes on every
  projectile (the exploding arrow's Explosion 10 + 3 = 13). combo4_quincy MATCHES (moved to
  pending/combo). OLD NOTES rt 214: Desperado 2-0-4 placed after Quincy / Village 2-2-0 / Alchemist
  4-0-0. (1) Its placement rates 18 / 29 are VagrantWeaponBehavior with 0 towers: 1.2 x 0.85 /
  1.45 / dist 1.5 / standoff 1.6 = 17.6 frames (the clone counts the 2 towers already standing:
  20 / 33), so the zone starts empty; 22 / 33 later. (2) The first throw: game 214, clone 216,
  both weapons; the only bloon is a Zomg 87.5 away, so it is the moment its collision circle
  reaches the 66 range (0.3 apart): the Zomg family's shared rotation (kind_rot) or the circle
  reach, not the rate (an empty-zone start changed nothing).
  DONE combo4_beast_mermonkey MATCH: a TranceBloon projectile takes its attack's FilterOutTag
  tags (a 2-0-4 totem passes a Zomg with pierce unspent and trances the DDT; the 2-0-5 has no
  filter, so its Zomg trances stay); a MermonkeyTrance made after a seeking shot moves its bloon
  after the shot's look (the trident aims at the DDT's spot before that frame's orbit step).
- OPEN combo batch 5 (pending/combo_open):
  combo5_water (Logs: Bucc 2-0-4, Sub 2-0-4, Mermonkey 0-2-4, Village 2-2-0): FIXED rt 739
  (PlacementAreaTypeRangeBuff's RangeMutator @0x181245af0 multiplies range on water: `Buff::
  range_m`, no lifespan stretch; was P-WATERRANGE additive) and rt 958
  (CollideExtraPierceReduction.FilterCollision @0x180c9ca40: without
  destroyProjectileIfPierceNotEnough a tagged bloon is met only while pierce >= extra + 1:
  `pierce_tags_need`; the totem's 2-pierce trance passes a DDT). OPEN rt 769: the Buccaneer
  2-0-4's secondary (FireWhenAlternateWeaponIsReady, fov [90, -90, 19]) fires 2 frames after its
  main's 767 shots; set_FireWeapon (@0x180c77eb0) sets frameOfValidFire = clock + 1 and Process
  (@0x180c77da0) clears it once that is < its frame, so it should lapse at 769. A sim-vs-round
  clock lag would fit here but breaks 6 bucc recordings. The recording's FA lines: the
  secondary's filter looked at 749 (false; 729 before), its next look at 769 (true), and it fired
  then: the main's 767 arming still counted at 769 here, while bucc_010 (main ~846, look true at
  848) shows no fire then (game 1105).
  FIXED 2026-11-21: the arming lasts through main + 2 (Process clears it only once
  frameOfValidFire = time + 1 is below the clock, after the fire check); bucc 36/36 still, and
  combo5_water now MATCHES (moved to pending/combo).
  combo5_status (Ice 2-0-5, Glue 0-2-5, Village 2-2-0, Sniper 0-2-5): DDT 6686 (37 hp) is
  popped at 854 in the game by its MoabDamageOnHit DoT; the game's re-adds at 683 / 734 / 785
  reset the mutator to 57 frames (M add before 6 after 57) but the one at 836 doesn't (before 6
  after 6); the clone refreshes it at 836 (40 left at 853). Mutable.AddMutator (@0x180f34f20):
  with its duration-modifier flag (param 4) the time is (int)(time x the smallest modifier the
  bloon's vtable +0x298 returns, entries with their flag set), at least 1; an existing mutator of
  that id (refresh path, param 8) is reset to ITS OWN initial time (+0x28) only when its time
  left is under that scaled time. So at 836 some modifier on the DDT cut 57 to <= 6: find which
  bloon behaviour / mutator reports duration modifiers (the DDT had Glue, SuperGlue,
  GlueDegradeSplat, then CryoIce / Permafrost; Ice 2-0-5's or Glue 0-2-5's?).
  (2026-11-21) The refreshes per id (M add before / after): Glue 810 is reset at 684 / 735 (759,
  708 left) but not at 786 / 837 (759, 708 kept); GlueDegradeSplat 405 is never reset (354 /
  303 / 252 / 201 kept) while GlueDegradeSplatEffect 405 always is; MoabDamageOnHit 57 is reset at
  684 / 735 / 786, not 837. So the scaling is per mutator, not one bloon-wide factor. The DDT's
  model has no BadImmunity / MinibossImmunity / MutationImunity (the only FilterMutation
  implementers besides Tower's), so look at a mutator-side rule instead (AddMutator's refresh
  path: the existing mutator's own fields, e.g. its initial time +0x28 and a 'dontRefresh' /
  stacking flag on the model) before chasing bloon behaviours.
- combo batch 7 (pending/combo_open): combo7_ninja_paragon rt 332 FIXED (an emitOnDestroy
  explosion off a popped bloon has that bloon in its collidedWith, as the timed splash: the
  Zomg's sticky bomb blast passes its four Bfbs, pierce unspent); OPEN rt 380 (two Ceramics only
  in the game after a long chain of blast / sticky hits at 378). 2026-11-21: the first position diff was
  rt 282 (FIXED: CreateProjectileOnContact.Collide @0x180cc1570 sets its emission's Target to the
  hit bloon, so the Ascended Shadow's seeking Shurikens start on the Zomg they came off, though
  it's in their collidedWith, and turn 1 / 3.48 of the way to it each frame: `contact_seek`).
  Now rt 380: Ceramics 2288 / 2316 at the entrance clamp take 32 (1609) and 27 (1700, M deplete
  5: DepleteMutatorsForNumLayers, down to a 1-hp Yellow), the Explosion 1713 and Shurikens 1724
  then hit the Yellows for nothing, and at the frame's end the recording has them as Ceramics
  with 60 hp at 174.65 (1.05 past the clamp); the clone destroys them. Find what turns a 1-hp
  Yellow back into a full Ceramic (the Ninja paragon? a regrow-like behaviour?). Not reused
  objects: both keep their lineage (2294,1986,1534,581 / 2322,2005,1543,581) through 381, and
  they move 1.05 that frame (a Ceramic's speed), so the bloon really is a 60-hp Ceramic again.
  CORRECTION 2026-11-21: a frame's event lines (HP / H / M / X / R) are written BEFORE its F
  line, its state lines (B / P / W) after: the "380" hits above are frame 381's. So in frame 380
  the game destroys 2270 / 2279 / 2298 / 2307 (three shuriken hits each) and nothing touches
  2288 / 2316; the clone's Shurikens 103 (pierce 4, radius 12) hit them (its 209 / 210). The
  game's Shurikens (1724 / 1768 / 1812 / 1900, from FlashBomb contacts on BFB 575) only ever log
  contacts with 575 (no damage: it's in their collidedWith), never with the Ceramics ~12 away.
  CollideBloon adds one id (the bloon's layer, +0x170) and HaveAlreadyCollidedWithBloonInLineage
  is a plain intersection with the bloon's lineage, so collidedWith doesn't explain it: check
  the clone's Shurikens' positions (103 at (-148.59, 17.50) has no game twin) and the collision
  candidates (grid cells?) next. DONE meanwhile: passOnCollidedWith copies the shot's whole
  collidedWith (CreateProjectileOnContact.Collide @0x180ca2a60: UnionWith on +0x160).
  NARROWED 2026-11-21: ids map by creation order (per FlashBomb: Explosion, then three Shurikens),
  so the clone's Shurikens 103 is the game's 1878, and their hits agree at 377 (BFBs 1528 /
  1537), 378 (three Moabs), 379 (2008); the game's 1878 then hits 2288 / 2316 in frame 381, the
  clone's 103 in frame 380, one frame early. Those two are non-first children made at 378 at dist
  119.5 (BFB 1986's pop) whose first move (379) snapped them to the entrance clamp (173.6): in the
  game they aren't collision candidates in frame 380 (their BloonGrid cell still the pre-snap
  one?) but are in 381 after a normal move. Check how the clone files a bloon whose first move is
  the clamp snap (cell_pos / cell_next at rt 380, grid_hit) against BloonGrid's update in
  Bloon.Move.
  FIXED 2026-11-21 (INFERRED from the recording): the collision grid's bucket index is
  y x width + x with x unclamped, so a bloon filed left of the grid (its spawn spot at -214, the
  grid from -202) sits in the previous row's last cell: the paragon's global Sabotage still
  reaches it, shurikens beside the entrance don't. Now rt 574: ZomgFortified 2971, spawned at
  573, gets Sabotage (M add) that frame in the game and moves at half speed; the clone's
  Sabotage misses it (0.152 vs 0.076 a frame). The paragon's SabotageAttack (rate 1 s, fireWithoutTarget,
  lifespan 1 s of round time) throws match (481 / 541 in the round gap too); its projectile 2957
  (made 541) logs its HP on 2971 in frame 573, the frame 2971 first appears (at its spawn
  distance 133.6, not yet moved). The clone makes the Zomg after that frame's collision pass and
  it is unplaced (no grid cell) in 574's, so its first Sabotage is 575. Find whether the radius
  999 Sabotage collides outside the CollisionChecker grid pass (its own Process, after the
  Spawner) and reaches unplaced bloons, or whether the Spawner runs before the collision pass.
  (2026-11-21) CollisionChecker.Process (@0x180f31590) has no large-radius special case. In this
  recording all 25 round-spawned bloons (all MOAB-class, at their spawn distance 146.1 / 133.6)
  take their first Sabotage hit in the frame they first appear in the B / L lines; popped
  children (390) a frame later. Making the frame's spawns before the collision pass (and
  collidable then) takes this recording to rt 739, but in general it breaks nearly every set
  (boomerang 5/100, ninja 15/35...), so the clone's spawn frame is right for everything else.
  Likely model: the Spawner makes the bloon at the end of frame N-1; the path list (L) and the
  B lines only show it from frame N (Path.Process files it on its first Process), but frame N's
  CollisionGrid.Fill already has it at its spawn spot. Only global projectiles (radius 999)
  can reach bloons behind the entrance, so implement just that: in frame N's collision pass,
  let projectiles with a huge radius meet the bloons the Spawner is about to make this frame
  (or run a small extra pass for them right after emit_frame_spawn), effects and
  DamagePercentOfMax included (Sabotage: 12000 -> 9000 on 2971, slow x0.5).
  FIXED 2026-11-21: it's DamagePercentOfMax.OnBloonSpawned (@0x180cb5d40): a bloon the round
  spawns with the model's tags is collided at once by each projectile with an offscreen-only
  DamagePercentOfMax (offscreenDamageOverride on: + (uint)(maxHealth x 0.25)); `spawn_global_pass`
  runs that collision right after the frame's spawns (`pct_max` exported). Now matches to rt 1202.
  Then FIXED: a carried (wind) bloon moves at its slowed model speed (SlowMutator sets
  BloonModel speed; rt 1203), and an altSpeed ArriveAtTarget shot retimed by OnBloonDestroyEvent
  also re-derives its arrival / expiry frame (rt 1543: 31 frames, not 30). Bloons now exact all
  1800 frames. OPEN rt 1774 (11 position frames): Alchemist potion 13253 released at 1773 for a
  throw begun at 1768 at Ceramic 12361, which left the B lines after 1768 (destroyed during the
  windup; its id stays in the L list); the game's potion expires at age 1 on its start spot
  (XS through ArriveAtTarget.SetTarget @0x180c87ad0: isInitialTargetValid = Target.IsValid
  (@0x180b9bb90: false for a destroyed bloon or one whose object id no longer matches), false ->
  perc = 1, so it arrives / expires at once) and the AcidSplash is made there. The clone flies it to
  the spot (`lost`, recording sky_052 rt 502). Find what differs from sky_052 (that bolt's Target
  replaced by a point when the Black died? the bloon object reused?). Not object reuse: in the clone the dead
  Ceramic's object (130) is still unclaimed at the release. Both cases have the same
  ArriveAtTarget model (altSpeed, expireOnArrival, no keepUpdating) and the attack's Target still
  names the dead bloon (AT lines); the difference seen so far: sky_052's Black died in the frame
  the throw began (its Target made on an already-destroyed bloon), combo7's Ceramic during the
  windup. Next: decompile Weapon.SpawnDart / Emission (what Target the projectile gets when the
  attack's bloon is gone) and Target..ctor(bloon) (what it stores when the bloon is already dead).
  FIXED 2026-11-21: Weapon.Emit (@0x180c4ea20) swaps an invalid Target for storedTargetPosition,
  which Weapon.Process stores at the throw's start only with WeaponModel.storeTargetOnAnimationStart
  (the Skywarden's ArcWeapon alone); any other ArriveAtTarget shot gets an invalid Target, perc 1,
  and expires where it starts (`store_target`). combo7_ninja_paragon MATCHES (pending/combo). combo7_lotus (Lotus Island):
  the Sniper 2-0-5's LeakDangerAttackSpeed (GetRate @0x180c7bd00: rate / (PercThroughMap x
  leakDanger + 1) of the FIRST bloon of a map-level list, map +0x98 -> +0x60) halves its rate at
  120 in the game (4 -> 2 frames) and quarters it at 501; the clone goes 4 -> 1 at 121
  The cause is the danger at Retaliation's activation (scenario ability at 120; Retaliation is
  TurboModel x0.25 for 7 s, ends at 540 in both): game 2 frames = 0.0649 x 0.25 / (perc + 1)
  with perc ~ -0.5 until 501 (then ~0: 1 frame); the clone recomputes then with st.danger 0 (it
  only refreshes danger on shots) and the only listed bloon, Zomg 315 at 25.7 on path 0 (spawn
  58.11, leak 1049.01), gives -0.033 by Path.get_MaxDistUntilSpawn / Leak (@0x180f70c20 /
  0x180f70b10, no routers on Lotus). So the game's PathManager.targets[0] (Process @0x180f6c720,
  FindGlobalBest @0x180f6a7d0 per path, the Path.targets comparers) is another bloon, likely an
  off-map / unlisted one near dist -437: probe it (log targets[0] and its PercThroughMap).
  Also refresh st.danger whenever a leakDanger weapon's rate is recomputed (GetRate reads it
  live), once the right bloon is known.
  UPDATE 2026-11-21: rt 120 FIXED (probe combo7_lotus_pm PMT lines: targets[0] is Zomg 315 at
  -0.0325, the same as the clone; 0.0649 x 0.25 / 0.9675 = 1.007 frames rounds UP to 2 since the
  rate is under 0.1 s; st.danger is now refreshed whenever a leakDanger weapon's rate is
  recomputed). rt 634 FIXED: support reach is the tower's position within the support radius
  (Support.IsInZone @0x180d9e020, distance^2 <= radius^2), no footprint: the Sniper 44.94 from
  the Radar Scanner village (40) has no camo, so it never sees DDT 599. rt 861 FIXED: an acid
  brew's mutator ending is a model change, the Caltrops' TrackTargetSupplier points are remade
  (acid flag + tag mods in the signature). rt 1410 FIXED: AbilityModel.activateOnLivesLost
  (Retaliation): Ability.OnLivesLost (@0x180dfa4b0) activates it when not active (Activate needs
  IsReady): the Sniper goes to 1 frame as a camo Ceramic leaks. rt 753 FIXED: an acid brew's
  DamageModifierForTag models also reach the tower's DamageOverTime models and its effects'
  projectiles (the Master Bomber's sticky tick 3001 on a Zomg, its splash 601 on a
  ZomgFortified); a berserker brew's +1 damage reaches neither (`Buff::acid_mods`). rt 1251
  FIXED: a shot in the frame a brew lands doesn't count against it (the Sniper's acid lasts ten
  shots after rt 1221). combo7_lotus now MATCHES (moved to pending/combo).
- OPEN pending/combo_open/combo2_big rt 200: Ninja 0-2-4's second Caltrops: game at -105.51
  (list made rt 1, first point -102.55 matches), clone at -124.84 (its list remade at rt 2 as the
  later-placed Village 2-2-0's +10% range arrives; without any remake the clone's second point is
  -110.69, also wrong). The game also puts two Caltrops at -125.08 at rt 230. Find when the game
  regenerates the TrackTargetSupplier points (UpdatedModel on a support mutator? the range used)
  and the exact range of the rt 2 list.
  FIXED 2026-11-21 (after combo7_lotus's acid-remake fix the early lists match): rt 407, the
  Ninja's shuriken takes its acid brew's last shot and the Caltrops attack, processed after it
  in that frame, remakes its points then (combo7_lotus: the Caltrops' own last shot, remade the
  next frame). A brew dropped mid-turn refreshes the tower's buffs and its TrackTargetSupplier
  lists before the tower's next attack (`buffs_stale`). combo2_big MATCHES (moved to
  pending/combo).
- OPEN (recordings in research/dumps/recordings, not in sets):
  - sky_205_village_r102: rt 601 FIXED. TravelStraitSlowdownModel.Clone (@0x181202bd0) sets
    maxDistance = lifespanFrames x speedFrames; the village's RangeMutatorClass (@0x18122cb10)
    raises the lifespan 0.19333 -> x1.1 (set_Lifespan: 13 frames), so 97.5, not 90 (slowdown
    now exports the model's lifespan as its 4th value). Only for run-time model copies (paragon /
    DamageBasedAttackSpeed towers, as slow_frames): a village Dartling's pellets keep 130
    (dartling_205_village_r102 rt 33). rt 1054 FIXED: StatePoppedBasedPierce
    (x-x-2+; OnBloonDamaged @0x180d990e0, Process @0x180d99210, PierceMutator.Mutate
    @0x180d92b80): a hit on a bloon with a mutator id containing "Freeze" (IceShardFreeze; not
    the x-x-2 freeze's empty id: sky_025) puts pierce x1.5 on every projectile model of the
    tower (the Chilled shards and FrozenRemains too) for (int)(1 s x 60) round frames; and
    DamageImmunityBypassModel (Damage.Collide @0x180cd5660: the property comes off
    immuneBloonProperties; the bolts' Frozen) so a bolt isn't spent on a frozen bloon. OPEN at
    rt 1240: the game's EmitIceShrapnel comes off the 4th bloon of the bolt's hits (Bfb 616),
    the clone's off the first (607, stage 3 in the clone). Chilled.Collide (@0x180c99c50)
    reads the stage from the ChilledBehavior on the bloon (behaviours +0x768); with the
    mutator but no behaviour it restarts at stage 1. NOT the freeze (tried: 607 frozen from
    the 1178 shards, no change). Look at what 607's two damaging shard hits at 1178 do to its
    ChilledBehavior (the shards' own Chilled? a re-add making a fresh behaviour?).
  - DONE mermonkey_205_village_r102 MATCHES (mermonkey 35): (rt 474) a tranced bloon walking
    back keeps the orbit's z (tower z + 45; MermonkeyTrance.MoveTowardsTarget @0x180fbf090 sets
    x / y only), so move_bloon_track leaves an off-track bloon's height: the Zomg at 45 is behind
    the entrance trees (100) for TrackTarget.IsBloonValid's line test (@0x180cf44e0); (rt 624)
    FilterTowerParentModel (FilterTower @0x180c216a0) keeps the Trance Totem's Conch +3 pierce
    off its own Mermonkey (`Support.not_parent`): tridents of 2, as in every recording.
  - beast_205_village_r102: rt 632 FIXED. The Gyrfalcon's grab (`bird_grab`, Targetting.
    GetTargets) also takes a MOAB-class bloon through CanHitMoab circles within radius + 40: a
    ZomgFortified 68 away. rt 1435 FIXED, now MATCHES (moved to beast): UpdateMovement
    (@0x180dc8130) tests each extra bloon against GetPierceUsage of the TARGET's model (the
    stack copy taken before the loop), then takes off the snatched one's own cost: after three
    Bfbs and a DDT a Zomg is still taken though less is left than its own cost.

### DONE (2026-11-20): round-102 village batch 3 (7 of 8 MATCH)
- MATCH first time: wizard_205, ace_205, spike_502, boomerang_502, dart_205.
- Fixed to MATCH:
  - super_250 (rt 614): the Anti-Bloon faces the middle of its arms' Target.Positions,
    including a MOAB circle's offset (`face_offs`).
  - heli_205, Comanche Commander + village:
    - FollowTouchSetting.Process (@0x180db8c70) calls HeliGroupOffset.Update only while the
      cursor is active and on the map. Before that GetAvailableOffset (@0x18102df90) gives
      (0, 0), so with no cursor the minis stay on the Heli (`touch_group`).
    - MoabShoveZone counts the tower's camo buff.
    - Its GetTarget First takes a segment's bloons in list order, not by how far along
      (`typed_target_from_ex` bracket; INFERRED for GetTarget, Pursuit's GetTargets is
      unchanged).
    - A bloon made the frame it's shoved moves shoved 31 frames' worth (30 moves from the next
      frame).
- New counts: wizard 36, ace 26, spike 29, super 35, heli 27, boomerang 100, dart 72.
- engineer_502_village_r102 (pending/engineer_open):
  - rt 642 FIXED. Tower.AddMutatorIncludeSubTowers (VERIFIED-DECOMP @0x180c0a1c0): a support's
    mutator on a tower also goes on its child towers (TowerManager.GetChildTowers), wherever
    they stand. A sentry 48 from a 0-2-0 village, its Engineer inside, sees and shoots a camo
    DDT (probe engineer_502_rotprobe RP lines: ApplyRotation's target is the DDT's moved spot,
    106.08). Clone: `compute_buffs` merges the parent's supports by id.
  - rt 1256 FIXED: the Engineer aims at DDT 5631's front circle by the family's rotation,
    which ends each frame on the newest mover's (DDT 20, 160.43) in process-list creation order.
    The clone's bloon list is swap-removed, so its last mover was DDT 19 (263.3). A move now
    sets the family's `kind_rot` only if no newer bloon (create_seq) set it this step
    (`kind_rot_cseq`). Probe engineer_502_rotprobe_1258 (RP lines).
  - rt 1602 FIXED (MATCHES now, engineer_open 1/1): Bloon.Process (VERIFIED-DECOMP @0x180fb5be0)
    sends a bloon past leakDistance (distance - radius) or at Path.IsEndOfMap straight to Leaked,
    without SetRotation. DDT 6899 (older than Sentry 7404) leaked at 1602 before the sentry looked,
    so the family's shared circle offsets kept DDT 11834's +x rotation: the throw's Target is the
    back circle (-9.6, 0) at 9227's frame-start spot, aimed from 10 / tan 60 down (heading 24.79).
    The clone set `kind_rot` before its leak test (offset (0.07, -9.6), heading 14.4). Now
    `move_bloon` skips the rotation for a leaking move.
    - Eject geometry, for reference: a Sentry Champion shot appears at tower + (0, -9.89 / tan 60)
      + 8.74 x D in the game's frame (eject (0, 8.74, 9.89)); fits every shot of 7404 exactly.

### DONE (2026-11-20): round-102 village batch 2 (tack 502, alch 502 MATCH; glue fixes)
- New sets: tack 26, alch 35. Glue Gunner 2-0-5 fixes (VERIFIED-DECOMP):
  - SlowForBloon.Collide (@0x180cdd420) has its own Collide: no SlowModifierForTag lifespan
    override, removeMutatorIfNotMatching, chance or Permafrost test (export `for_bloon`).
    Super Glue on a ZOMG 60 frames, not 13.5 s.
  - It tests BloonModel.baseId (+0x30): baseId.Contains(bloonId), or one of bloonIds
    Contains(baseId). Super Glue's Moab / Ddt variant holds a DdtCamo.
  - AddBehaviorToBloon.Collide (@0x180c81390): lifespanFrames x each
    AddBehaviorModifierForTagModel whose tag the bloon has and whose mutatorId equals the
    mutationId (export `ab_mods`, effect `abtb`). Corrosive Glue's dot / splat on MOABs:
    1080 x 0.375 = 405 frames.
  - (BloonModel +0x93 isImmuneToSlow: SlowForBloon.Collide returns at once. The clone has no
    isImmuneToSlow check anywhere yet. OPEN.)
- OPEN pending/glue_open/glue_205_village_r102: bloons and positions match all 1800 frames.
  - From rt 1677 the path list order differs: DDTs 899 and 978 both pop to their CorrosiveDot
    tick, and the game's 899 children come first.
  - The DoT ticks go in DoT-behaviour creation order. Check how the copies' seq is set (game M
    lines: the first copy by id keeps "45" left on every re-add after 1376).
- DONE druid_250_village_r102 MATCHES (druid 35). Lightning bounces (`lightning_phase_one`):
  - Candidates on a segment within range + 40 and MOAB-class go through the real
    Targetting.CanHitMoab circle test: each circle at the family's precalculatedOffset (`mrot`)
    under range + its radius. It was the centre within range + the largest radius. rt 1349:
    Bfbs 107.6 away by their back circles.
  - The bolt's own new Target is the bloon's centre. A split on a MOAB whose segment isn't in
    range carries the reaching circle's offset (rt 652 / 790).
- ninja_502_village_r102 (still pending/ninja_open), fixed so far:
  - TrackTarget's Target is the bloon's centre, never a circle (rt 576: a Seeking Shuriken's
    turn 135.4 / 3.48 to a ZomgFortified's centre).
  - TargetCamo.prioritiseCamo (+0x68; Initialise @0x180dde240 copies the tower's toggle, off
    until the player turns it on): camo priority is `prio_camo && camo_prio`, not `||`
    (rt 620: First takes a Zomg over a camo DDT).
  - `circle_off` turns by the family rotation (`mrot`), like every other CanHitMoab user.
  - rt 1465: the Spawner runs before the towers. Its bloon's SetRotation is what the towers'
    targeting reads that frame: the Grandmaster aims at DDT 5691's back circle by the new DDT's
    90.
    - The projectiles' collisions don't see it: the CollisionChecker comes before the Spawner
      (bucc_050_danger rt 1148).
    - Clone: `spawn_rot`, set where the frame's spawns are queued, read only by `mrot_target`
      in the towers' segment / circle targeting, cleared after `towers_phase`.
  - MATCHES now (ninja 35).
- ice_205_village_r102 MATCHES after these fixes (ice 26).

### DONE (2026-11-20): round-102 village stress batch (5 new recordings, all MATCH)
- New recordings: bomb_502, dartling_205 (Locked), sniper_250 and sub_052 (Logs), each with a
  0-2-0 village at round 102, plus bucc_050_danger. Sets: bomb 35, dartling 26, sniper 35,
  sub 35, bucc 36. Fixes:
  - RangeSupport's MutatorTower stretches the attack's GetDescendant<TravelStraitModel>
    (VERIFIED-DECOMP @0x180d795b0: FUN_1818cec20, depth first).
    - With an instant Sniper bullet, that's the Shrapnel (`sub_life_stretch` in `emit`):
      sniper_250 rt 242, fragments 13 frames.
    - The first weapon's own shot is still stretched where it's fired.
  - The Spawner's bloon is made before the frame's moves. Its SetPath -> SetRotation (Bloon.
    SetRotation @0x180fb6750 always rewrites the shared precalculatedOffset) is overwritten by
    the family's moves that frame.
    - The clone makes spawns after the moves, so `emit_frame_spawn` keeps a family rotation set
      by this step's moves (`kind_rot_moved`).
    - Probe sub_052_village_sr SR lines; sub_052 rt 1696 (Ballistic Missile at DDT 2616's
      front circle by ~0); bucc_050_danger rt 1149.
  - Tried and wrong: keeping the Attack's old bloonTargetOffset while it holds the same bloon
    (sub_052 broke at rt 1455).

### NOTE (2026-11-20): P-HELIREPULSE source found; P-COMANCHE5 comment was stale
- HeliMovement.Attatched (@0x180d2a160) puts a `Zoned<HeliMovement>` behaviour on the heli's
  transform entity (FUN_18195c330 = Entity.AddBehavior<T> then Init @0x18239f1a0).
  - Its arguments: GetRangeDelegate (HeliMovement.GetRange @0x180d2b260), zoneEnter = HeliEnter
    (@0x180d2b600: adds the other heli to heliPositionsInRepulseRange unless it's itself),
    zoneExit = HeliExit (@0x180d2b6b0).
  - The Zoned`1 fields: transform, getRange, zoneEnter, zoneExit, filter, range, inZone, outZone.
  - Its generic Process isn't in methods_live.tsv (a shared instantiation). To finish it, find
    the Zoned<HeliMovement> vtable's Process and port the enter / exit order.
  - The clone's INFERRED rule (each heli checks after its own move, the list used from its next
    move) reproduces heli_005 exactly.
- STAND-IN P-COMANCHE5 in `comanche_defence` was stale: Comanche Commander is ported (heli_005 /
  025 / 205 exact). Comment fixed.

### DONE (2026-11-20): Mark / Trojan cash order (was STAND-IN P-THRIVEORDER)
- DesperadoMark.PreDegrade (VERIFIED-DECOMP @0x180fe5ff0) multiplies the hit's DamageResult cash
  (+0x34, every layer the hit pops) by popCashMultiplier (+0x34), once.
- IncreaseBloonWorthWithTier.Collide (@0x180cc1520) puts a BloonWorthMutator (Mutate
  @0x1811d1d60) on the bloon for one layer. It adds layerNumber x cashPerTier to the bloon
  model's DistributeCashModel.additive (+0x30); a bloon with tag bit 0x20000 also gets
  additionalCash (+0x34) = 0.
- DistributeCash.PostDegrade (@0x180fea0e0) pays ((cash x income) x multiplier + additive) x
  Thrive.
- The clone took both from every popped layer carrying them and added the worth after the
  multiplier. It now reads both from the hit bloon (`damage`, `hit_mark`) and pays
  ((raw x mark x income) x multiplier + (additive + worth)) x Thrive.
- INFERRED: the mark's PreDegrade runs before GiveCashOnPop's (the gold reads the marked cash).
- NOT MODELLED: the 0x20000-tag additionalCash = 0.

### DONE (2026-11-20): Mortar's starting point (was STAND-IN P-CLOSETRACK in init_point); dead P-ACEPATH removed
- TargetSelectedPoint.Initialise (VERIFIED-DECOMP @0x180dec5d0), without startWithClosestTrackPoint:
  only a tower whose baseId is "MortarMonkey" gets a point, Map.GetTrackStartPoint(40)
  (@0x180f5b3a0). That point is on the first path that isn't hidden-and-inactive and has no entry
  router, at spawnDist + 40 via Path.DistanceToPath / DistanceToPoint.
- Every other point tower (Dartling's Locked) has no point until one is set. The clone gave both
  the nearest track point.
- Recording mortar_000_nopoint (pending/mortar, set now 26) MATCHES: a Mortar placed with no point.
- Removed: `closest_track_point` (no callers left) and `pattern_point` (STAND-IN P-ACEPATH, dead
  code).

### DONE (2026-11-20): Paragon power from damage dealt and cash earned (was STAND-IN P-PARAGONPOWER)
- ParagonTower.GetTowerInvestment (VERIFIED-DECOMP @0x180d519f0), per sacrificed tower:
  - [0] = (float)Tower.damageDealt (long, +0x160) / popsOverX + cashEarnedContributionModifier
    (+0x5c, 4) x Tower.cashEarned (float, +0x170) / popsOverX.
  - Below tier 5: [2] = tier sum x nonTier5TowersMultByX, [1] = worth / (paragon cost /
    moneySpentOverX).
  - A tier 5 from the fourth on: [3] = tier5TowersMultByX.
  - The clone used the pop count with no cash; it now uses `damage` and `cash_earned`
    (export: cashEarnedContributionModifier).
- SimRecorder writes `TD tower damageDealt cashEarned` each frame. The harness prints the
  clone's numbers with RRBTD6_REC_TD=1. Recording dart_paragon_dmg_r40 (pending/paragon_dmg):
  the game's 417 / 25 / 1225 at rt 1799 equal the clone's exactly. The degree is 1 either way
  (9 power), so this recording can't show the degree change.
- INFERRED: the tier 5s are counted in placement order.
- DONE P-AIMULP (2026-11-20): a Dart Paragon bought from a 5-0-0 that had turned keeps that
  Tower.Rotation as its ChurchillBaseRotation base. The upgrade keeps the Tower; the clone had
  started the base at 0. The aim origin and target were already right (RP / ATP / ATE recorder
  lines).
  - RotateToTarget.ApplyRotation (@0x180dd7930) stores the aim relative to the tower's rotation,
    and the throw reads tower + (aim - tower). With the base at -44.741474 that's 61.14343, one
    float step off the bare aim.
  - Now `paragon_buy` starts base_rot at the tower's facing with turret_rel 0.
  - Recording dart_paragon_dmg_r40 MATCHES (moved into the dart set: 71).
  - New recorder probe: scenario flag `rotprobe` gives RP / RQ lines, read-only before / after
    ApplyRotation.

### DONE (2026-11-20): placement overlap ported (was STAND-IN P-SUBBLOCK)
Map.CanPlace (@0x180f513d0) checks every tower entity, sub-towers included, skipping one whose footprint
model has doesntBlockTowerPlacement (FootprintModel +0x28; +0x29 ignoresPlacementCheck, +0x2a
ignoresTowerOverlap). Map.OverlapsOtherEntity (@0x180f5d590): the entity's radius (TowerModel +0x40) <= 0 never
blocks; an entity at z >= _DAT_183e4fed8 never blocks; a RectangleFootprintModel (xWidth / yWidth, +0x30 / +0x34)
is an AABB about the entity's position tested against the placing circle; otherwise circle-circle, strict <.
The constant is 250.0. Ported: `foot` (rect, no_block, ignore_overlap) on shop towers and sub-towers
(`place_radius` = TowerModel.radius) and the four circle / AABB cases in `can_place`; so Comanche helis,
Marines, totems and Geraldo's items now block, sentries / drones / planes don't, and Banana Farm (30 x 30),
Heli Pilot (27 x 27), Monkey Ace (28 x 18), Rosalia and Pontoon block as rectangles (test
rectangle_footprint_blocks_its_corners). NOT ported yet: CanPlace's area-height check (area flag +0x6b) and
AirUnitModel.blocksPlacement / blockingRadius (+0x44 / +0x48): an air unit blocks placement within
blockingRadius + the placed radius (<=) of where it flies; only Rosalia's has it (6), and her
RosaliaMovementModel flight isn't modelled yet (hero work); a footprint per upgrade
tier (the base tower's is used). The AABB-circle edge is taken strict as the circles are (INFERRED).

Not worth a stand-in note any more: P-CASHROLL (no CashModel with minimum != maximum exists), P-COMANCHE5
(heli_005, Comanche Commander, MATCHes with the helis compared).

### DONE (2026-11-20): Submerged Sub 5-0-0 exact (was STAND-IN P-SUBMERGE) + ability cooldown speed
New SimRecorder scenario flag `ability_auto` (every frame Activate(false) on each ready ability, `AB` lines;
the harness does the same through `activate_ability`). Recording pending/sub/sub_500_cd (Logs: Sub 5-0-0 set to
Submerge, Boomerang 0-4-0 near and far, abilities auto) MATCH; sub 34/34. What it took:
- Submerge.OnChangeTargetPriority (VERIFIED-DECOMP @0x180d9a610): the "Submerge" target submerges the Sub, any
  other surfaces it: `Game::set_target` (harness, UI, co-op).
- LinkProjectileRadiusToTowerRange.OnRangeChanged (@0x180d34730): the TOWER model's range + offset, not the
  attack's (the submerged attack's range is 2000).
- ProjectileModel.usePointCollisionWithBloons (only the Sub's pulses): the bloon's centre within the radius
  (`point_collision`).
- AddTagToBloon.Collide (@0x180c842c0) + FilterOutTag (@0x180c3f810, BloonModel.HasTag): the reactor pulse tags
  a bloon ReactorDamage for (int)(lifespan x 60) = 16 frames, all layers, and skips tagged bloons
  (`add_tags`, EffectKind::Tag). The exporter reads the lifespan under the `_mutator` key (fields one off).
- Ability cooldown speed: AbilityCooldownScaleSupport's mutator (CooldownMutator.Mutate @0x181171710) adds
  (scale - 1) to AbilityModel.cooldownSpeedScale; Ability.Process takes 1 / (1 - it) a frame. Turbo Charge
  every 2160 frames under Submerge's 1.2 (was 2250). Monkey Village's Primary Mentoring uses the same rule now.
- INFERRED: a tower in range of both Submerge supports gets one (both Boomerangs at 1.25).

### DONE (2026-11-20): Spike Factory Close / Smart / Automatic targeting (were STAND-IN P-CLOSETRACK / P-SMARTTRACK) and the Flagship buff (was STAND-IN P-FLAGSHIP)
New seeded recordings (all MATCH): pending/spike/spike_002_close, spike_002_smart, spike_005_auto (spike 28/28),
pending/bucc/bucc_500_flag (Logs: Flagship, Monkey Ace and Dart Monkey on land, Mermonkey on water; bucc 35/35).
- The attack's TrackTargetSupplier exists whatever target type is selected: its point list is made and shuffled
  (12 Next draws) before the selected supplier's first throw (`track_supply_touch`); that was the whole first diff.
- Close = CloseTargetTrack: the verified track_closest branch (Attack.GetVisibleInRangePathSegment point,
  two jitter draws at throw time).
- Smart = SmartTargetTrack (GeneratePoints @0x180ddcda0, <GetTargets>d__10.MoveNext @0x180df1360, FilterBloon
  @0x180ddcc50, FindSegAlongPath @0x180ddccb0): `smart_track_point`.
- Automatic = AutoTargetTrack (GeneratePoints @0x180db19a0, MoveNext @0x180dbda40, FindSegmentWithFirstBloon
  @0x180db17d0, FindFutureIntersectingSegmentOfFirstBloon @0x180db1470, ConvertToTargetWithRandomOffset
  @0x180db1290): `auto_track_point`. TargetType statics: First +0x18, Last +0x30, Close +0x48, Strong +0x78.
- INFERRED in both: Spawner.GetAllPathsForRound (@0x180f73320: the spawn junction's paths for the round plus
  what follows them) taken as the active paths; only single-path Tutorial recorded. To do: a multi-path map.
- FlagshipAttackSpeedIncrease.CanBuff (@0x180c77f00): amphibious models (areaTypes water + land) only on a water
  area (or with areaType 6); else water-based models (areaTypes has water) or baseId "MonkeyAce" (literal
  0x184f7ad80); nothing else. The old "any tower on water" rule fails bucc_500_flag (the Ace's 45 throws vs 36).
- Still STAND-IN P-CLOSETRACK: `closest_track_point` for the tower's starting `point` (a different use).

### DONE (2026-11-20): Advanced Intel's SharedTowerGrid is stateful (was STAND-IN P-SHARED)
Recording pending/sub/sub_200_sentry (Logs: Sub 2-0-0 on water, Engineer 1-0-0 on land; sub 33/33) MATCH.
- Sub-towers' attacks are in the grid too (no tower filter in Attack.InitTargetPathSegments @0x180daeef0 or
  SharedTowerGrid.TowerPathSegmentsChanged @0x180f28f70; sentries have addsToSharedGrid): the Sub fires at
  rt 2051 at a bloon only a sentry reaches.
- Entries are {segment record (segment, inRange, canSeeCamo, line of sight), tower model name}. A changed list
  first removes EVERY entry on the old list's segments with an equal record and the same name, then adds;
  Attack.OnDestroy (@0x180daf600) -> TowerPathSegmentsRemoved (@0x180f295a0) removes the same way. So an
  expiring sentry erases its same-named siblings' entries on its segments (rt 3540: the Sub takes Pink 1125,
  not the Black on a segment only an older sentry still covered). `shared_grid_update` keeps the grid
  (lists recomputed when an attack's position / range / camo / model change).

### DONE (2026-11-20): Necromancer undead start through Path.DistanceToPath (was STAND-IN P-NECROPATH); P-TRACKTRAVEL verified
- NecromancerEmission.Emit (VERIFIED-DECOMP @0x180c66360): `path` (+0xb0) is the target segment's path at the
  start of each Emit; each undead's distance (the segment centre, less Next(maxPathRandomRange) + half when the
  player didn't choose the segment) goes through Path.DistanceToPath on it, the returned path REPLACING the
  emission's (kept for the next undead in that Emit), then Path.DistanceToPointSTL there. The clone clamped to
  the one path. The router chain is now one function, `distance_to_path` (shared with TravelAlongPath.Process).
- TravelAlongPathModel.ctor (VERIFIED-DECOMP @0x181202680): speedFrames = speed x 0.016666668f (literal
  0x183e4fca0), lifespanFrames = (int)(lifespan x 60f) (`TrackTravel::speed_frames` / `lifespan_frames`).
- Full regression: every set full. Not exercised by a recording yet: undead past a path's end on a multi-path map.

### DONE (2026-11-19): Sauda's Sword Charge from the decomp (was OPEN P-SWORDCHARGE) + TravelAlongPath path chain
VERIFIED-DECOMP. The clone sent one track projectile per track at once from its end, with no active state.
- SwordCharge (Initialise @0x180e5b720, Activate = StartCharge @0x180e5a0c0 / @0x180e5c2c0, Process
  @0x180e5bcc0, CreateBaseProjectiles @0x180e5a300, CreateProjectile @0x180e5a790, HideTower @0x180e5b130,
  Finish @0x180e5ab90, OnProjectilePathChanged @0x180e5b950, CanUseAbility @0x180e5a0d0, IsActive
  @0x180e5b930). StartCharge: rounds not active -> isPendingStart; else isActive, HideTower (shares
  `leap_paused`: the two abilities refuse each other), initialDelayFrames (30) -> initialDelayEndsAt.
  Process (`charge_step`, after `leap_step`): pending starts once rounds are active; at initialDelayEndsAt
  CreateBaseProjectiles; with every listed projectile gone ++currentIteration, below `iterations`
  (1 / 2 at Sauda 14+ / 3 at 20) another round, else abilityEndsAt = now + endDelayFrames (30) -> Finish
  (attacks back, currentIteration 0). Destroyed projectiles leave the list at the end of Process.
- CreateBaseProjectiles: every PathManager.GetValidExitPaths path (MoveNext @0x180f78680: isActive and
  leakDist != -1) gets one projectile at its leakDist (the clone started at the track's end point).
- OnProjectilePathChanged (the projectile's TravelAlongPath.OnPathChangedCallback): if the OLD path has an
  entry router, each of that router's paths (Splitter.get_Paths, slot 10) other than old / new gets a
  projectile at its totalPathLength (`charge_events`, run right after the projectile's Process).
- TravelAlongPath.Process (@0x180cf57c0), every track projectile (Necromancer undead too): distance
  +- speedFrames, Path.DistanceToPath (@0x180f6df20: chained through the ORIGINAL path's exit / entry
  router with Splitter.Rout, slot 8, the bloons' round-robin `routs`; clamped without one), then
  IsStartOfMap / IsEndOfMap (@0x180f6fb70 / @0x180f6f8d0, inclusive false per the disasm: no router on
  the new path and the distance EXACTLY 0 / totalPathLength / spawnDist / leakDist) -> destroyed where it
  is (no last move); else Position = the path point. P-TRACKTRAVEL since VERIFIED (2026-11-20, below).
- Exporter `track_charge` = {projectile, initial, end, iterations}. Test sauda_abilities checks the delay,
  leakDist start, end delay, Finish and the mutual refusal.
- No Sauda recording yet: a hero set (Sauda 3 / 14 / 20 with Sword Charge at a fixed frame) would confirm
  the frame timing; multi-path maps (Haunted, Spillway) would exercise the router branch.

### DONE (2026-11-19): Sauda's Leaping Sword from the decomp (was STAND-IN P-LEAP)
VERIFIED-DECOMP (LeapingSword: Activate @0x180e37bb0, CanUseAbility @0x180e37c60, GetTarget @0x180e38600,
StartJumpTo @0x180e39ff0, HideTower @0x180e38a00, Process @0x180e39a10, Land @0x180e39230, Finish @0x180e38070,
IsActive @0x180e39210). The clone dropped one impact on the furthest bloon after landDelay. Now:
- GetTarget: BloonFilter <GetTarget>b__14_0 (position inside worldX/Y min..max). TargetType other than Strong:
  BloonManager.GetTarget(the tower's targetType, range 99999 (literal 0x47c34f80), from the tower). Strong
  (TargetType static +0x78): GetTargets(First, 99999, 999999999) then MaxOrDefaultBy(bloonModel.danger)
  (@0x1818ba140: replaced only on a strictly greater key). INFERRED: the First order as typed_target_from
  ranks it (carried bloons last). CanUseAbility: not pending, finishAt -1, a target, and no ability whose
  name holds "SwordCharge" active (SwordCharge.IsActive, since ported).
- Activate: tower rotation 0 (CommonBehaviorProxy.set_Rotation), StartJumpTo(bloon position, bloon): put off
  while rounds aren't active (isPendingStart); else landAt = now + landDelayFrames (30), finishAt = now +
  timeUntilFinishFrames (90), HideTower (every Attack's pauseCount + 1, displays scaled to 0: `leap_paused`,
  main.rs hides the tower).
- Process (`leap_step`, after the towers with the other ability behaviours): the spot follows the bloon while
  it lives; at landAt Land emits impactProjectileModel then dotProjectileModel through the
  singleEmissionModel's emission at the spot, rotation 0; at finishAt Finish (pauseCount - 1, displays back).
- Exporter `leap` = {projectile, dot, land, finish} (frames as LeapingSwordModel's ctor: (int)(x * 60f)).
  Test sauda_abilities checks landAt / finishAt and the pause. Display only, not drawn yet: the landing
  effect (effectAtTarget / impactEffectModel) and finishingEffectModel at createFinishingEffectAt.
- No Sauda recording yet: a hero recording set (Sauda 10 / 20 with the ability at a fixed frame) would
  confirm the landing frame against the game's projectiles.
- P-SWORDCHARGE DONE (above).

### DONE (2026-11-19): CollectCashZone exact (Banana Farm x-x-5, Banana Farmer; was HYPOTHESIS P-COLLECT)
VERIFIED-DECOMP. The clone collected a landed banana within the zone's radius at the start of the frame.
CollectCashZone.Process (@0x180d09440) runs in its tower's turn (towers_phase, `collect_zone_step`):
- collectPoint = the tower's Position; over the Pickup factory (CheckDestroyedEnumerable): skip unless
  PickupModel.isCamoPickup == onlyAttractsCamo; with minEmitWaitTimeFrames >= 1, skip while made under that
  many frames ago; skip another owner's (co-op), foundPoint (cursor) or farmerPickup ones; skip while
  (float)(frame - made) < PickupModel.delayFrames (a float, (float)(int)(delay x 60), ctor @0x1811e9fa0:
  crates 60 / 30); skip one emitted by a tower whose baseId equals towerFilter (always "").
- offset = collectPoint - Position (2D): |offset| < collectRange (10) -> PlayAnimation, Projectile.Pickup
  (@0x180c8dd20, the sum of its behaviours' Pickup; Cash.Pickup @0x180c99510 pays and returns RollAmount)
  added to the ZONE tower's cashEarned too (the farm's own share as before); BananaPeelLimitProjectile
  counts (no zone tower has one). Else within the attract radius (TowerModel.range with useTowerRange: all
  16 models; attractRange otherwise): Pickup.StartFarmerPickup (farmerPickup = 1, @0x180ccf830), its
  FollowPath / ArriveAtTarget (arrivedAtTarget) / ScaleProjectile completed and paused, Position =
  Vector3.Lerp(Position, collectPoint, lerpMultiplier). In-flight bananas are pulled in too.
- Pickup.Process (@0x180ccf400) clears farmerPickup in the projectile's own Process (a banana pulled on
  the frame it was made skips the next frame's zones: its first Process comes after them).
- Exporter: tier `collect_zone` is now {attract, collect, lerp, use_range, camo, wait, filter}; cash
  `pickup_delay`, `pickup_camo`. Projectile `farmer_pickup`, `made_at`. Test
  wall_street_pulls_bananas_in_and_collects_them. No recording has a zone tower (CHIMPS has no bananas);
  a Standard-mode farm_std recording with a 0-0-5 beside a farm would confirm the frame timing.
- P-TEMPLESTAT closed (comment only): ReloadTimeTowerMutator's Mutate (@0x180c225f0) walks every WeaponModel
  descendant (GetDescendants) with rate - rate x multiplier; Sun Temple 4xx / 5xx models have no ability or
  sub-tower, so that is the clone's attack-weapon loop.
- Still STAND-IN: ScaleProjectileModel's pop-in scale (visual, not modelled), and the cursor pickup
  (`collect_cash`: instant within a quarter of collectRadius). NEXT (read, not ported: needs main.rs,
  which the visuals session was editing): Pickup.Process (@0x180ccf400), in the projectile's Process, only
  with an InputManager: when InputManager.cursorActive (+0x78; main.rs sets `Game.cursor` exactly then),
  UpdateInputCursorLocation(cursorLocation +0x70) (@0x180ccf840): not for isCamoPickup; not while
  (float)(frame - CreatedAt) < delayFrames; if |cursor - Position| (2D) < collectRadius: collectPoint =
  cursor (z 0), foundPoint = true (sticky). Then farmerPickup = false; if foundPoint: ++currentCollectFrames;
  |collectPoint - Position| < innerCollectRadius (10.0, ctor @0x180ccfa90) or currentCollectFrames >=
  maxCollectFrames (120) -> ICommonBehaviorProxy.Pickup(null) (Cash.Pickup pays, destroys); else Position
  = Vector3.Lerp(Position, collectPoint, 0.25) (literal 0x183e4fd18). So the banana flies to the cursor
  spot over a few frames. Port: run it in the projectile pass from `Game.cursor`, drop main.rs's direct
  `collect_cash(mouse_world)`; co-op's Action::Collect and the RRBTD6_COLLECT autotest still need a path.
- Note: compact_json.py over local_extracted compacted 6984 other files too (values unchanged).

### DONE (2026-11-19): Total Transformation, Fan Club and Biohack tower selection from the disasm (was HYPOTHESIS P-MORPH, STAND-IN P-BIOHACK)
VERIFIED-DISASM. The clone took Total Transformation's towers within the Alchemist's range, and Fan Club's
from every tower on the map with an unstable List.Sort. Both call TowerManager.GetClosestTowers/4
(@0x180c28d60; Total Transformation through the 3-argument overload @0x180c29140) with range 99999.0
(literal 0x183e4fe00), which it squares only when below 99999: so DistanceSquared (f32) < 99999, about 316
units, inserted after every equal or smaller distance (stable, tower order).
- MorphTower.FinishActivation (@0x180e3f240, mutateAll): skips the Alchemist itself, destroyed towers, a Hero,
  TowerModel.tier > maxTier (paragons are tier 6), worth > maxCost (9999999 everywhere; exported as
  `max_cost`, serde default), IsSuspended, ignoreTowerForSelection, IsMutatedBy an ignoreWithMutators id
  (<FinishActivation>b__0 @0x180e43ee0 -> Mutable.IsMutatedBy; "MonkeyFanClub" / "MonkeyFanClubPlasma",
  MonkeyFanClub.Initialise @0x180e3dd50 names a fan's mutator Plasma iff immuneBloonProperties & 8), then
  takes it iff affectList.Contains(baseId) (String.Contains on the whole comma list) until maxTowers.
  No sub-tower / hero / power TowerModel has a baseId inside any affectList (checked over every model).
- HYPOTHESIS P-MORPHAGAIN (narrow): a still-transformed tower (TransformedBaseMonkey: baseId Alchemist, tier 0)
  would be picked again; the clone skips it. Unreachable in normal play (cooldown 40 s > lifespan 20 s, one
  x-5-x Alchemist); the double TimedMutator that AddMutator would leave isn't traced.
- MonkeyFanClub.Activate (@0x180e3d400; same code as the old build's @0xe5bf10): the GetClosestTowers list,
  then Enumerable.OrderBy (stable) on <Activate>b__11_0 (@0x180e3e5e0): a Plasma club keys 2 for a tower
  with "MonkeyFanClubPlasma", else 1 with "MonkeyFanClub", else 0; the plain club 1 with "MonkeyFanClub",
  else 0 (towers not yet fans first). ignoreWithMutators is "morph_mutator" (a transformed tower's baseId is
  Alchemist, so the baseId test already drops it).
- Biohack.Activate (@0x180e16da0): GetClosestTowers(position, affectedCount, FilterTower) (same reach, the
  filter before the distance, list cut to affectedCount). Biohack.FilterTower (@0x180e17400): not the hero
  itself, not isSubTower / isParagon / a power tower, not IsMutatedBy its DamageMutator or BehaviorMutator
  (`Tower::biohacked`, the longer of lifespan and lifespan + GetShutOffFrames), and no baseId on filterTowers
  (BananaFarm, MonkeyAcademy, MonkeyVillage, NaturesWardTotem, BananaFarmer, Pontoon, PortableLake, Benjamin,
  TechBot, EnergisingTotem) except "MonkeyVillage" with a top path of 5. Other heroes are NOT refused (the
  clone refused every hero). Both mutators go through AddMutatorIncludeSubTowers (child towers too). Exporter
  biohack `filter`, `shutoff` (GetShutOffFrames @0x1812721d0: the first DelayedShutoffModel's
  shutoffTimeFrames, 120; None without behaviors). STAND-IN P-BIOHACK left (narrowed): the shut-off itself,
  DelayedShutoff.Process (@0x180d1c1d0: after delayFrames from Attatched's startedAt, AddMutatorIncludeSubTowers
  of ShutoffMutator for shutoffTimeFrames; Mutate -> BehaviorMutator.StunTower @0x180f30510, which rewrites the
  tower model) isn't modelled: needs the tower stun ported (no clone support yet; candidate next item).
- Local game.json regenerated with build_game_data.py and re-compacted (only the new fields differ).
- Tests: total_transformation_morphs_nearby_towers (Alchemist in a corner: a Dart 290..315 away is taken, one over 318 isn't); hero_barrage_and_biohack (a Banana Farm is filtered out).

### DONE (2026-11-19): Monkey City free Dart Monkeys exact (was HYPOTHESIS P-FREEDART) + crit text spot (P-CRITTEXT)
VERIFIED-DECOMP. The clone gave one free Dart a round (unused ones lost) at cost x MonkeyCityModel.multiplier.
- MonkeyCity.OnRoundPassed (@0x180d3dc70, OnEarlyRoundEnd delegate): ++roundCount (+0x70); from
  roundsTillMultiplier (1) on, unless IsSuspended: TowerInventory.AddFreeTowers(towerId, 1, "") (@0x180fa8fc0:
  freeTowers list, an entry with the same towerId / upgrades / flag gets += count, else appended; game mode 13
  goes to the Rogue insta inventory instead). OnDestroy resets roundCount; the free towers stay.
- TowerManager.GetTowerCost (@0x180c2a420): IsFreeTowerAvailable (GetFreeTowerCount @0x180fa9ce0: sum of
  matching counts) -> UseFreeTowerCharge (@0x180fac840: first matching entry with count >= 1, -1) and cost 0.
  TowerInventory.GetTowerCost (@0x180faa0a0, the shown price) returns 0 too. multiplier is read by nothing.
- Clone: Game::free_towers, Tower::city_rounds, monkey_city_round_end (after Bank.PayInterest), place_cost 0
  while free_tower_count > 0, place spends one. Exporter free_tower `rounds`. Test monkey_city_free_darts_accumulate.
- P-CRITTEXT VERIFIED: ShowTextOnHit.Collide (@0x180cdb530) shows nothing while text is "" (all 50 models);
  CritMultiplier.GetProjectile (@0x180c71010) sets every ShowTextOnHitModel.text to "Crit" on a crit only.
  The text sits at the projectile's Position (useTowerPosition false everywhere): the clone used the bloon's.
- NEXT candidates (remaining HYPOTHESIS / STAND-IN tags): `grep -n "HYPOTHESIS\|STAND-IN" renderer/src/game.rs`
  (169 at this point); e.g. P-THRIVEORDER, P-BIOHACK's shut-off (P-SWORDCHARGE, P-COLLECT, P-TEMPLESTAT, P-LEAP done, above).
- P-COLLECT first read (since PORTED, see the DONE entry above; game.rs collect_zones collects a landed banana at once): CollectCashZone.Process
  (@0x180d09440, ~370 lines): skipped while the tower IsSuspended; collectPoint = the tower's position; per cash
  projectile of the same owner (onlyAttractsCamo +0x44 must equal the projectile model's +0x3c; minEmitWaitTimeFrames
  +0x4c against the projectile's creation frame +0xb4; towerFilter +0x38 against its emitting tower's baseId):
  offset = collectPoint - position (2D); attract radius = useTowerRange (+0x40) ? TowerModel.range : attractRange
  (+0x28); within collectRange (+0x2c, 10): PlayAnimation, the projectile's collect vfunc (0x848) -> tower
  cashEarned (+0x170) += and a count; else within attract radius: FollowPath / ScaleProjectile completed and the
  position = Vector3.Lerp(position, collectPoint, lerpMultiplier +0x30) each frame. Models: 20 (attractRange
  60..9999999, lerp 0.25..0.4, camo ones 0.03 with minEmitWaitTime 0.6). A Standard-mode farm recording with a
  Marketplace / Banana Central would check the timing (farm_std is the set).

### DONE (2026-11-19): Sun Temple sacrifice selection exact (was HYPOTHESIS P-TEMPLE / P-TEMPLEWIND)
VERIFIED-DECOMP. The clone skipped every other Super Monkey, every sub-tower and every deck tower, counted
the edge of the range in, and applied every set whose worth reached a cost. The game:
- MonkeyTemple.StartSacrifice (@0x180d43510): TowerManager.GetTowersInRange(position, TowerModel.range;
  a TowerRadius behaviour's range would replace it, none on a temple) = `<GetTowersInRange>d__31` (dist^2 <
  range^2, strict, tower order). Skipped: the temple itself; a Hero (only lifted by heroOverlapYAdjustment,
  display); isSubTower with _name containing "Phoenix" or an AirUnit in its dependants; isPowerTower
  (powerName != null), isParagon, ignoreTowerForSelection, isGeraldoItem (geraldoItemName != null); a Beast
  Handler pet; Tower.isBeingRedeployed (+0x197) / IsSuspended (+0xbc, CommonBehaviorProxy order after
  PlayerOwnerId +0xb8); a tower whose createdAreas hold the temple's areaPlacedOn (the Flagship it stands on);
  baseId "TranceTotem" (literal 0x184f884c0). Everything else goes, other Super Monkeys and sub-towers
  (Sentries, Marines, mini Sun Avatars, totems) included.
- worth[GameModel.GetTowerFromId(baseId).towerSet (else the model's)] += Tower.worth (f32 Dictionary,
  first-seen order); selectedTowers = OrderByDescending(value) (stable), the first
  MonkeyTempleModel.towerGroupCount (+0x28: Sun Temple 3, True Sun God 4). Destroyed (SortTowersForSacrifice,
  TowerSacrificed, Simulation.DestroyTower), then ActOnSacrifice (@0x180d3e140): a group applies iff its set is
  in selectedTowers and GetTowerSetWorth >= (float)cost; CheckTempleUnderLevel.Evaluate (@0x180c1ce10):
  templeType == the temple's templeId (true for all 215 in the data), ContainsTowerSet, worth < (float)cost.
  checkForThereCanOnlyBeOne (+0x70, the Vengeful / SacrificeBatmanAndRoboCop branch) is false in all 10 models.
- WindChanceTowerMutator.Mutator.Mutate (@0x180c223c0, token 0x600212d; nested-type tokens follow the outer
  type's): GetDescendants<WindModel> chance += windChance, unclamped (the clone clamped at 1; the roll is
  `<= chance`, so the same result).
- Exporter: tier `no_sacrifice` (the model flags), temple `group_count`; local game.json regenerated (content
  identical apart from the two new fields; re-compacted). Test sun_temple_keeps_three_richest_sets.
- P-TEMPLESTAT left as is (mutatorsToApply shows no id dedupe; super recordings cover the stacking).
- Not changed (still as before, unverified): a sacrificed tower's sub-towers out of range are removed with it
  (DestroyTower -> Tower.OnExpire; per-behaviour expiry not traced). Not reached by any recording (CHIMPS
  super set unchanged 34/34): a Sun Temple recording with 4 sets in range would show the top-3 cut.

### DONE (2026-11-19): Trade Empire exact (was HYPOTHESIS / STAND-IN P-TRADEEMPIRE)
VERIFIED-DECOMP / DISASM. The clone paid one lump at round end (per other merchant ship x 10 + Favored Trades x
20, one Trade Empire only) and gave every merchant ship the damage buffs. The game (Game::trade_empire_mutators):
- TradeEmpireBuff.Process (@0x180da8e70) redoes UpdateMutators when the counts of non-suspended Trade Empires,
  Merchantmen (MerchantShip, TowerModel.tiers[2] == 3) or Favored Trades (== 4) change. The lambdas are
  `<>c` methods named by token (current build: b__8_0..2 @0x180dc01a0.., b__9_0..3 @0x180dc0310..; the
  methods-*.jsonl VAs are from an older build: list nested types by token next to the outer type's).
  type_usage.py names the generic MethodRefs: FactoryFactory.GetUncast<MerchantShip>, Where,
  OrderByDescending (key tiers[2]), Take, Count.
- UpdateMutators (@0x180da9760): remove its mutatorId from every MerchantShip and TradeEmpireBuff tower;
  n = GetMatchingTradeEmpireCount (same mutatorId, not suspended); taken = MerchantShips not suspended,
  OrderByDescending(tiers[2]).Take(maxMerchantmanCapBonus x n); cashBonus = (taken with tier 3) x
  cashPerRoundPerMechantship + (tier 4) x cashPerRoundPerFavouredTrades (f32); each taken ship gets
  TradeEmpireBuffMutator(cashBonus, damage, ceramic, moab, indicator, stacks = taken count; priority 1,
  unique). Mutate (@0x180dbacf0): PerRoundCashBonusTowerModel.cashPerRound += cashBonus (EVERY taken ship
  gets the whole bonus), DamageModel.damage += damageBuff, each ProjectileModel gets DamageModifierForTag
  Ceramic / Moabs (x1 + buff). The Trade Empire itself isn't a MerchantShip (its own 800 only).
  mutatorId "TradeEmpire" vs the Paragon's "TradeEmpireParagon": separate groups that stack.
- PerRoundCashBonusTower.OnRoundComplete (@0x180d5a0a0): (round + 1) x cashRoundBonusMultiplier (0 in every
  model) + cashPerRound, f32. CHIMPS (@0x1811189b0) zeroes cashPerRound and cashRoundBonusMultiplier and
  TradeEmpire's per-Merchantman cash ONLY: a CHIMPS Favored Trades taken by a Trade Empire pays 20 x
  (Favored Trades taken) a round. MonkeyCityIncomeSupport's incomeModifier is 0 in CHIMPS (`income_n`).
- HYPOTHESIS P-TECITY: on a ship that also has Monkey City's mutator (both priority 1), the clone applies
  Trade Empire's first ((cashPerRound + bonus) x multiplier). Mutable.ApplyMutation runs the list from index
  0; the real order is the ship's SortedInsert history (not modelled for towers). INFERRED: Factory order is
  tower order (only matters for equal tiers past the cap). Not reached by any recording (CHIMPS Favored
  Trades + Trade Empire would show it: a candidate for a bucc recording). Test buccaneer_trade (230 / 530 /
  800, icon stacks 2). Exporter: trade_empire id, icon, buff_name, buff_max (local game.json patched).

### DONE (2026-11-19): GiveCashOnPop exact (Lead to Gold, Rubber to Gold; was HYPOTHESIS P-LEADGOLD)
VERIFIED-DECOMP. The clone paid Lead to Gold's flat 50 when a projectile carrying it popped a Lead, and
Rubber to Gold as a x2 pop-cash multiplier on a "mark" effect (which also shadowed a Desperado mark's
damage multiplier when both were on a bloon). The game:
- AddBehaviorToBloonModel (collisionPass -1, before the damage) puts GiveCashOnPopModel on the bloon:
  Lead to Gold through `filters` (FilterWithTag Lead), lifespan -1 (stays), layers 1, isUnique; Rubber to
  Gold no filter, 14 s, layers 9999999. Exported as bloon effect kind "gold" (mult = flatCashAmount,
  damage = cashMultiplier, fx = text effect + lifespan, tags); clone EffectKind::Gold.
- Bloon.Degrade (@0x180fb1ad0; RecieveDamage calls it only when the damage reaches the health) runs every
  behaviour's PreDegrade (IBloonBehavior slot 5) before OnBloonDegrade / SpawnChildren, then PostDegrade
  (DistributeCash). GiveCashOnPop.PreDegrade (@0x180ff00e0): return when DamageResult.cash (+0x34) and
  flatCashAmount are both 0; GetTower (@0x1811511d0: the factory's tower with the tracked id, else return:
  a sold tower pays nothing); Simulation.AddCash((float)nonRegrowLayers (+0x30) x
  GetIncomeMultiplierForRound(spawnRound) x cashMultiplier + flat) at once (not staged); a "${0}" text
  effect of AddCash's result (@0x180b43190: 0 when the amount isn't > 0) when assetId is set.
- nonRegrowLayers (GetNonRegrowLayersForLayers @0x180fc7ab0): 1 + layerCountOffset per popped layer with
  layerNumber <= lowestLayerNumber or alwaysRecordsDamage (only boss minions). Clone `hit_layers`
  (held bloons' unmade children counted by the same lowest != 0 rule as their cash, `tree_layers`).
- Clone: Game::damage (top hit) collects the bloon's Gold effects before the hit and calls
  give_cash_on_pop before pay_hit; `earn` returns what it added. Test give_cash_on_pop_pays_in_pre_degrade.
- INFERRED: the tracked tower id is the projectile's owner. CHIMPS zeroes both amounts (adds 0, shows
  "$0"): every regression recording unchanged, alch cash-exact. No non-CHIMPS recording reaches it.

### DONE (2026-11-19): sale value exact (was STAND-IN P-CASHBACK)
Every regression set is full and maps_open / maptowers_open are empty, so this run took stand-ins the
recordings can't reach (CHIMPS has DisableSellTowerModModel and no Monkey Knowledge). PORTED, VERIFIED-DISASM:
- Tower.get_SaleValue (@0x180c1b520): f = TransformSellAmount + GetTotalSaleTransforms (vtable slot 119; only
  TowerSell behaviours, from the FlatPackBuildings / BetterSellDeals TowerSellModModels = Knowledge, 0 here);
  unless TowerModel.ignoreMaxSellPercent (+0x12d): min(min(f, 0.95f) x worth, worth), else worth x f; +
  GetAdditionalSaleAmounts (slot 120, no override: 0); x GameModel.sellValueMultiplier (+0xdc); min 1e7; then
  `(float)(int)Math.Ceiling((double)v)` (0x18048b9d0 -> roundsd mode 0x0A). The clone FLOORED an f64:
  a $215 Dart now sells for 151 (0.7f x 215 = 150.5f), not 150.
- TowerManager.TransformSellAmount (@0x180c2d860, Ghidra drops the loops; read from the disasm): SellIncreaseZone
  groups (max per group, summed) and a sell-reduction sum come first (no tower in the data has either);
  CashbackZones unless the tower isParagon (+0x12c) or GameModel.gameMode is "Clicks": EVERY zone in the
  Simulation's list (no identity test: Favored Trades counts its own ship, the clone excluded it) whose
  baseIdsArray (+0x60) is empty or holds the tower's baseId and whose tower's TowerModel.range (+0x5c) reaches
  (DistanceSquared <= range^2): per groupName (sum, count) += cashbackZoneMultiplier while maxStacks <= 0 or
  count < maxStacks (the zone's own maxStacks), groupMax = least cashbackMaxPercent. Share = sum of group sums +
  GameModel.sellMultiplier (+0x3c) + TowerModel.sellbackModifierAdd (+0x140: Banana Farm x-x-2+ 0.1, never
  exported before), capped at the greatest groupMax when any group exists; a share of 0 returns sellMultiplier.
  The IncreaseTowerWorthOverRounds branch (Rare Quincy Action Figure, Geraldo stock item count) isn't ported
  (no such tower in the clone).
- Exporter: tier `sellback`, `ignore_max_sell`; cashback `group`, `bases`. Clone: Game::sell_fraction (f32),
  Game::sale_value; hud.rs sell button / stats and coop test use sale_value. Test sale_value_ceiling_and_sellback.
- INFERRED (no recording): the zone list order is the order towers gained their CashbackZone; the clone walks
  towers in list order, the same wherever it matters (only the Buccaneer Paragon's 0.12 x 1-stack zone differs
  from the 0.04 x 3 ones, and buying it sacrifices every other Buccaneer).
- Bank deposits are Monkey Knowledge, not a tower feature: KnowledgeModel "BankDeposits" -> ModModel ->
  BankDepositsModModel (depositPercent 0.5, towerSelectionMenuThemeId "BananaFarmDeposit"), whose Mutate
  (@0x18129eb20) sets the bank tower's TSM theme and adds BankDepositsModel. OnTsmThemeAction (@0x180cfa510):
  amount = GetDepositAmount (@0x180cfa2e0: room = capacity - cash; (float)(int)(room x depositPercent) unless
  that int is 0; min with the player's cash; 0 below 1.0), Simulation.RemoveCash(amount, type 6),
  Bank.DepositCash, a "$n" text effect (displayPath, displayLifetime). Port with Knowledge effects
  (NOT_BUILT.md); the "IMF loan" ApplyModModel (mod BankDeposits) is referenced by nothing in the dump.
- Not testable by recording: CHIMPS can't sell, and Standard recordings carry the owner's Knowledge (Better
  Sell Deals adds a TowerSell 0.05). A recording that sells would need Knowledge applied first.

### DONE (VERIFIED 2026-11-18, set `farm_std`): Monkey Bank exact (was HYPOTHESIS P-BANK; 2026-11-18)
VERIFIED: farm_bank_std recorded into pending/farm_std: sim MATCH and cash-exact on every frame (the sold bank's
collect, interest, the 0-3-2 bank that never fills). coop_cash::* pass. Cash sweep 2026-11-18 of alch_003,
desperado_300, every engineer, merge, beast_030, map_haunted_beast_402_r60, spike_paragon_r40, quincy_l17_r70:
all 57 cash-exact (the "Remaining" list in the cash section below is stale). record.sh now resolves a bare
scenario name to tools/mod/scenarios/<name>.json and refuses an unknown one before launching (a bare name used
to launch the game with no scenario.json: record_one runs under `||`, where set -e is off).
CODED from the research below: Tower.bank is Bank.cash in f32 plus `bank_from` (calculateInterestFrom);
SendToBank pays (bonus + (Monkey City mult - 1) + 1) x maximum in f32 with set_Cash's cap; round end runs
PayInterest (from x interest + cash, cap, from = cash) and auto-collects only a FULL bank; collect_bank is
Bank.Collect (unfloored, cashEarned +=, through earn_for); a sold bank collects after the sell refund
(SellTower: AddCash then DestroyTower -> OnDestroy -> Collect). Bananas' Cash.RollAmount: the fixed case in
f32 with no draw (the clone's unsynced rand() call there is gone); the ranged case stays STAND-IN
P-CASHROLL (unreachable: belongs at Pickup on syncedRandom). Regression full (every set), cash sweep of
farm / village / village_std unchanged. NOT VERIFIED by a recording yet: scenario
tools/mod/scenarios/farm_bank_std.json (Standard Hard round 30, a 0-3-0 bank sold at frame 3000 after the
round-30 end at ~2550, a 0-3-2 auto-collect bank that never fills, a Dart) is written but not recorded
(another session was building). Record it into pending/farm_std, then `sh tools/rec/cash_sweep.sh
'pending/farm_std/*.rec'`. Unit tests coop_cash::* panicked loading game.json while the other session
was regenerating it: re-run `cargo test -p btd6-game --release coop_cash`. Deposits (BankDeposits /
MonkeyBanker) still NOT DONE.
Research:
Every recording set is full and maps_open / maptowers_open are empty; the scheduled prompt's Super Monkey
items are long done. The bank is the clearest remaining non-exact sim rule (no CHIMPS recording can show it:
ChimpsModModel zeroes the CashModel, so deposits are 0). The 2026-11-18 scheduled run stopped before coding
because another session was building (tools/build_exe.sh at 22:19) with uncommitted game.rs changes.
VERIFIED-DECOMP (research/dumps/decomp/Bank/, SendToBank/, Cash/):
- Bank fields (f32): cash +0x80, depositedCash +0x84, calculateInterestFrom +0x88; Initialise sets all 0.
  BankModel: capacity +0x28, interest +0x2c, autoCollect +0x44.
- SendToBank.Emit (@0x180c4bd30): returns if Tower +0xbc (the suspended flag: ChangeSuspendedState
  @0x180c0bde0 writes it). amount = (CashModel.bonusMultiplier + 1) x CashModel.maximum (+0x34), f32, no
  draw (Monkey City adds (mult - 1) to bonusMultiplier, as for bananas); Bank.set_Cash(cash + amount)
  (@0x180cee130: cash = it, but = capacity when it is >= capacity); calculateInterestFrom += amount
  (unclamped); a "$n" text effect. The clone uses cash_value (min..max x unsynced rand) in f64.
- PayInterest (@0x180cede50) is an OnEarlyRoundEnd delegate (Attatched @0x180ced510 adds it, OnDestroy
  removes it): returns if the tower is suspended; cash = calculateInterestFrom x interest + cash (f32);
  if capacity <= cash: cash = capacity (DisplayFull); calculateInterestFrom = cash; then ONLY when
  cash >= capacity and autoCollect: Collect. The clone compounds the whole balance in f64 and auto-collects
  every round (0-3-2 / 0-4-2 / 0-5-2 have autoCollect).
- Collect (@0x180ced5a0): nothing when cash == 0; Tower.cashEarned (+0x170) += cash - deposited;
  Simulation.AddCash(deposited, type 6) then AddCash(cash - deposited, type 1) (AddCash @0x180b43190 runs
  the simulation behaviours, e.g. loan collection, then returns at <= 0); text effect; cash = 0,
  depositedCash = calculateInterestFrom = 0. NO floor: the clone floors in collect_bank and on sell.
- OnDestroy (@0x180ceddb0) calls Collect, so selling pays the bank through AddCash (debt repayment applies);
  the clone adds tw.bank.floor() straight to cash.
- DepositCash (@0x180ceda40): cash += v (capped, DisplayFull), depositedCash += what actually went in; not
  calculateInterestFrom. Callers: BankDeposits.OnTsmThemeAction and MonkeyBanker.Deposit / Process. The
  clone hides the TSM BankDeposit button (hud.rs) and has no deposits: a separate feature to port.
- Cash.RollAmount (@0x180c999b0, CLOSES P-CASHROLL's question): min != max draws Simulation +0x2a8 =
  syncedRandom (field_offsets: syncedRandom 680, unsyncedRandom 688). No CashModel in game.json has
  min != max, so it is unreachable; port it with synced_double anyway when touching cash_value.
Plan: Tower.bank -> f32 + bank_from (calculateInterestFrom); the to_bank weapon path (game.rs ~19500), the
round-end block (~25690), collect_bank (~13388), sell_native (~14401: collect before the refund?
Tower.Sell order unread: TowerManager methods_of hit a MemoryError, RAM was full), hud.rs 1129 sum (as
f64), coop_cash.rs test (expects the floored 123.0). Then a Standard (not CHIMPS) recording to verify:
e.g. a 0-3-0 / 0-3-2 Farm through rounds 1-30 with a scenario collect (SimRecorder needs a collect input;
check tools/mod/scenarios for one) and the F-line cash.

### DONE: cash parity (2026-11-18; every sim matches and every regression recording is cash-exact)
Cash was never part of the match. Check: `sh tools/rec/cash_sweep.sh 'pending/<set>/*.rec' ...` (paths or
quoted globs under research/dumps/recordings; per recording MATCH/DIFF and its first cash difference,
tools/rec/cashcmp.py, tolerance 1e-5). The harness starts the clone at the recording's own cash (first F line)
and places scripted towers free, as SimRecorder's CreateTowerAt does. DONE this session (109 -> 20):
- Simulation.GetIncomeMultiplierForRound (VERIFIED-DECOMP @0x180b47310): DefaultIncomeSet (game.json
  `income_set`: round index < 50 x1, < 60 x0.5, < 85 x0.2, < 100 x0.1, < 120 x0.05, < 140 x0.04, else 0.02) on
  the bloon's spawnRound (Bloon +0x178; children copy it in SpawnChildren.CreatedChildren @0x181008930), in f32
  in DistributeCash.PostDegrade.
- CHIMPS (Game::chimps, ChimpsModModel list in the Village item below), at each pay site: CashModel 0
  (bananas, SendToBank deposits), PerRoundCashBonusTower 0 (Merchantman), TradeEmpire per ship 0,
  CashPerTowerInRange nothing (Jungle's Bounty), DesperadoMark x1, MoabTakedown plain worth (Monkey Pirates),
  ImfLoan none, Monkeyopolis cashFromCrate 0, EatBloon x1, CashIncrease (Monkey Town) x1.
  NOT DONE (no recording reaches them yet): SkimBloons, DepletionToCash, IncreaseBloonWorth(+WithTier),
  WallOfTrees, Syphon, BonusCashZone, Vigilante, MonkeyCityIncomeSupport (incomeModifier 0).
  DONE: GiveCashOnPop (Lead to Gold) flatCashAmount and cashMultiplier 0 (8 bytes at +0x30): pays $0 in
  CHIMPS (alch_003). Its PreDegrade (@0x180ff00e0) pays n x income x cashMultiplier + flat (n = DamageResult
  +0x30, nonRegrowLayers). DONE (2026-11-19): ported exactly, see Now (was P-LEADGOLD).
- Held bloons (blockSpawnChildrenCount): the children a hit doesn't make still pay their whole worth
  (cash_in x the income multiplier) in that hit (beast_001..205, merge, maptowers beast now cash-exact; left:
  beast_030 rt 2477 (+4 in the clone), map_haunted_beast_402_r60 rt 2678 (+0.2 in the clone)).
- EatBloon (Bloon Trap / XXXL Trap; Collide @0x180cb96c0, EmitCash @0x180cb98d0, VERIFIED-DECOMP): an eaten
  bloon pays its whole worth at once (the trap's Bloon.Damage; clone: cash_in x income mult x Monkey Town),
  cashCollected += income mult x total layers (clone: pops_in, INFERRED equal to GetModifiedTotalLayers), the
  full trap is worth (rbeCashMultiplier - 1) x cashCollected (0 in CHIMPS). engineer_004 and every maptowers
  Engineer now cash-exact; engineer_005 / 025 / 205 first off at rt ~3300 (+1..3). OPEN: the trap still removes
  the bloon instead of Bloon.Damage (other pop effects), and Collide's tag-bitmask 0x80 skip isn't checked.
- Bloon.lowestLayerNumber (`Bloon.lowest`): Initialise = model layerNumber, UpdatedModel (VERIFIED-DECOMP
  @0x180fb7b40) min with each new model's, CreatedChildren gives the extra children of a regrown parent 0, and
  GetCashForLayers (@0x180fe5ba0) pays a layer only when its layerNumber <= it: regrown layers pay nothing
  (dart_002 rt 2601). Fixed dart_002, ace_030, alch_030 / 300 / upgrades, glue_300, heli_003, ninja_300,
  sub_030, tack_052, mortar_upgrades_r30, beast_030, engineer_004 / 025.
- MorphBloon (Bloon Master Alchemist): lowest = min(it, 1) first; its Damage pays nothing (INFERRED from
  alch_005 / 025 / 205 rt 65; the Damage call's flags aren't named yet).
- STAGED CASH (VERIFIED-DECOMP / DISASM, 2026-11-18): DistributeCash.PostDegrade (@0x180fea0e0) runs once
  per Bloon.Damage on its DamageResult cash: GetCashForLayers' sum of the paid layers' raw cash, x the income
  multiplier, x the model multiplier + additive, x Thrive, all f32 (clone `pay_hit`, `hit_acc`). With a tower
  that isn't destroyed it goes to Tower.appliedCash (AddPoppedCash @0x180c0ac90, f32 +=); Simulation.Simulate
  calls UpdateStagedCash (@0x180b50f80) after every root object's Process: the non-destroyed towers'
  GetAppliedCash (@0x180c0dbd0: value, reset, x max(1, CashIncrease.increase)) summed in double, one
  AddSharedCash (clone `pay_staged_cash` at the end of step_native). A destroyed tower's staged cash is lost
  (spike_paragon_r40 rt 61: the sacrificed 0-0-5's pops pay nothing). This fixed every f32-drift recording
  (boomerang_paragon_r78/r90/r98, beast_merge_h400/h500, map_haunted_beast_502_r80, moab_sniper_024_r78,
  quincy_l20). A Bloon.Damage in another (the destroy ticks after a degrade) is a hit of its own: the outer
  hit pays first (boomerang_paragon_r98 rt 3318).
- The hit's whole cascade pays against the hit bloon's lowestLayerNumber (`hit_lowest`): CreatedChildren's
  lowest 0 for a regrown layer's extra children only matters for later hits (quincy_l17_r70 rt 421,
  map_haunted_beast_402_r60, desperado_300 rt 3122).
- The clone's cash log (RRBTD6_REC_CASH) now prints full precision (it was 3 decimals, which hid sub-0.001
  differences). That showed village_004_std / 005_std rt 3 (clone +0.000001): a Banana Farm beside Monkey
  City pays base x income_mult in double, 24.00000095; the game pays 24 (f32). MonkeyCityIncomeSupport's
  MutatorTower.Mutate (@0x180d45eb0) multiplies several model floats in f32 (+0x28/+0x2c, +0x30 and an int
  array at +0x38, ...); which branch is the CashModel isn't mapped yet (CashModel.minimum is +0x30). OPEN.
- Debug: RRBTD6_REC_POPS also logs HIT (each hit's pay), STAGED (the frame's flush), NOPAY (unpaid layers).
- POP CASH GOES ON Projectile.EmittedBy (VERIFIED-DECOMP, 2026-11-18): Damage.Collide (@0x180cb6b50) passes
  get_EmittedBy (Projectile vtable slot 104) to Bloon.Damage, which DistributeCash.PostDegrade stages the cash
  on; a CreditPopsToParentTower sentry is its own EmittedBy (the pop credit still goes to the Engineer), and
  CreateProjectileOnContact.Collide (@0x180ca2a60) emits children with the parent's EmittedBy. Clone:
  `Projectile.emitted_by` (set from `emit_by`: (owner, emitter) while a credit-parent sentry fires,
  `emit_as` / the contacts and exhausted tuples' (owner, emitted_by) for children). So a sentry's hit in
  the frame the sentry expires is staged on it and lost; a hit after it is gone pays at once
  (engineer_502_last rt 1510: projectile 2380's pop of 2406 pays $0, its next pays $3). Fixed
  engineer_420_close / 420_last / 500 / 502_last / 502_strong. (The earlier "hit-target difference" note
  was wrong: H lines are written before their frame's F line, so the game's hits were the clone's.)
- EatBloon pays through GetCashForLayers against the eaten bloon's lowestLayerNumber (`cash_in_paid`):
  engineer_005 rt 3482, a regrown Green eaten pays its Blue and Red only. Fixed engineer_005.
- Monkey City (VERIFIED-DECOMP): MonkeyCityIncomeSupport's MutatorTower.Mutate (@0x180d45eb0) adds
  (multiplier - 1) to each CashModel's bonusMultiplier (+0x38, f32; fVar3 is 1.0) and scales
  PerRoundCashBonusTowerModel cashPerRound / cashRoundBonusMultiplier x multiplier (f32); Cash.RollAmount
  (@0x180c999b0) pays (bonusMultiplier + 1) x maximum in f32 when minimum == maximum, else
  NextDouble x ((b+1) max - (b+1) min) + (b+1) min in double. village_004_std / 005_std rt 3 now pay exactly 24
  (1.2f x 20 is a tie that rounds to 24.0). STAND-IN P-CASHROLL: a min != max CashModel still draws the
  clone's own unsynced rand (`cash_value`), not the synced BufferedRandom; no recording reaches one yet.
Remaining (cash sweep over the whole regression, 2026-11-18): none.
  Not in the regression: dart_paragon_fx / fxp / rot3d (rt 208, -1) and dart_paragon_hand_lvl2 (rt 6) also
  differ in the sim; left alone.
OPEN from the same rule, not reached by a recording: the held-bloon path (beast) still pays each unmade
  child's whole cash_in when its lowest != 0, not GetCashForLayers against the hit's lowest.

NOTE for the owner (not changed): website/public/hero/*.webp (7 images, commit 18e44a2 of 2026-11-09) are
tracked and have been in the public repo since then, though the rules say hero/ stays uncommitted. Removing
them from the public history is the owner's call.

### DONE: Monkey Village money effects, cash-exact (2026-11-18, set `village_std`)
New set pending/village_std (scenarios village_00{2,3,4,5}_std: Standard Hard, not CHIMPS, round 30): Commerce
discount on four Dart upgrades, Monkey Town pops, Monkey City with a Marketplace (BananaFarm-003) beside, and a
0-0-4 -> 0-0-5 upgrade absorbing the farm. All four match and their CASH matches the F lines every frame
(check: `RRBTD6_REC_CASH=1 sh tools/rec/compare.sh --one <rec>`, then set the `DBGAIM CASH rt cash` lines against
the F lines' 3rd (roundTime) and 5th (cash) fields, as deltas from the first frame; the harness now charges
scripted upgrades' cost). Fixed, VERIFIED-DECOMP:
- Upgrade prices: GlobalCostModModel.Mutate (@0x181121130) stores an UpgradeModel's cost as the int
  cost + (int)((mult - 1) x cost) (f32, truncated); TowerManager.GetTowerUpgradeCost (@0x180c2acc0) rounds
  (1 - discounts) x that int. `upgrade_cost` (upgrades, Paragons); towers keep `game_cost` (float cost).
  Hard Long Range Darts with Business + Commerce: 90 -> 97 -> 80 (was 85).
- MonkeyopolisUpgradeCost's farms x 5000 replaces the scaled cost: no difficulty multiplier (5000, was 5400).
- Monkey Town: CashIncrease.OnBloonDamaged's BloonWorthMutator does raise the pop's cash (DistributeCash
  multiplier + 0.5): $1.5 a pop in Standard (`hit_cash_for`, set around the damage calls). The old "gone before
  PostDegrade" note was wrong: ChimpsModModel.Mutate (@0x1811189b0) sets every CashIncreaseModel to increase 0,
  multiplier 1, which is why CHIMPS village_003 pays $1. ChimpsModModel's full list (type_usage.py now names
  MethodRef slots, GetDescendants<T>): CashPerTowerInRange, PerRoundCashBonusTower, TradeEmpireBuff, CashModel,
  DepletionToCash, SkimBloons, ImfLoan, CashIncrease, IncreaseBloonWorth(+WithTier), Monkeyopolis, EatBloon,
  WallOfTrees, MoabTakedown, Syphon, MonkeyCityIncomeSupport, BonusCashZone, VigilanteTowerBehavior,
  DesperadoMark, GiveCashOnPop. OPEN: only CashIncrease is applied per mode in the clone; the others matter only
  for CHIMPS towers that earn (Benjamin's skims, Wall of Trees, Merchantman...), check each with a recording.
- CHIMPS keeps the round bonus ($100 + round): the clone's data had none (village_003 / upgrades_r30 cash now
  exact). build_game_data.py fixed; local_extracted/game/game.json patched the same way.

### DONE: Beast Handler merges (BeastHandlerLeash.Contribute; 2026-11-18, set `merge`)
New regression set `merge` (research/dumps/recordings/pending/merge, scenarios beast_merge_*): SimRecorder's
per-tower `"merges": [{"frame", "into", "slot"}]` calls the target leash's Contribute(this leash,
towerModel / towerModelSecond) as ApplyCustomInputData's Merge branch does (@0x180cfa7d0); `# merge src into slot
frame` lines; the harness calls Game::merge_beast (towers counted among non-sub towers). PORTED (VERIFIED-DECOMP):
Contribute (@0x180cfadf0), GetTotalPowerForBeast (@0x180cfc560: basePower + each contributor's total, capped at
maxPower), IsTowerValidForMerge (@0x180cfdc70, `merge_ok`), ProcessLeashedTower (@0x180cffd80: a lost beast's pet
destroyed in the handler's turn; `leash_step` at the start of the towers phase), UpdatePowerMutator /
ContributionMutator.Mutate (@0x181208b50, `pet_power_spec`; floats checked in the disasm: 1 - r x
destroyTimeScaleRangePiranha, maxMoabDamagePercentPerSecond = (1 - (1 - s x it)) + it, set_Rate / set_Lifespan
(int)(x * 60)), OnDestroy / RemoveContribution (a sold target gives its contributors their beasts back). Birds:
IsBloonValidAndInsideTowerRange (@0x180dc52a0) also takes bloons in a contributing handler's TowerModel.range
(beast_merge_003_max: the max-power eagle's MOAB); IsBloonValid (@0x180dc5620) skips another bird's currentTarget
(beast_merge_002: two Horned Owls) and has no grab-cost test (the clone's old `grab_cost <= amount` filter is gone,
beast / maptowers unchanged); a bird destroyed by a merge lets go of its bloons after the frame's moves, where it is
(beast_merge_002 rt 301). Data: pets' `power` (BeastHandlerPetModel), tiers' `leash_power` (piranhaPetModel /
microraptorPetModel / gyrfalconPetModel), Grapple `extra` (extraGrabAmount) / `rot_speed`, StateMod `state`, Ability
`speed_scale` (cooldownSpeedScale: Ability.Process takes 1 / (1 - it) a frame). Tutorial has no water: the Piranha
merges are recorded on Haunted (beast_merge_h*). Piranhas: a lost pet's latched follow goes with it
(LatchToBloon.Process @0x180cc7200: emittedByTower destroyed) and its slow comes off after the frame's moves;
each latch has its own slow, so another latch on the bloon keeps it slowed (h300_max rt 452: the clone's one
"LatchToBloon" effect id was being dropped by any latch's end); CreateProjectileOnInterval.OnEmit (@0x180ca5400)
isBuffedByRate makes the follow's thrash interval (int)(Tower.GetTotalRateModifier x 36), GetTotalRateModifier
(@0x180c0ef90) = the model's first weapon rate / the unmutated pet model's (`model_rate_mod`; h300 rt 390: 33
frames); the pulled GreatWhiteEffect's thrash rate takes it too. merge 14/14. MERGE UI (2026-11-18, coded, NOT checked on screen): the InfoPanel's
Upgrade_N/MergeBtnContainer (UpgradeObject.UpdateSpecialButtons @0x180b9e6d0: active when
BeastHandlerToSimulation.CanBeastHandlerMergeBeast @0x18157dc50 for beastTowerTypeByPath[path] (.cctor
@0x1811f40b0: Piranha, Microraptor, Gyrfalcon): beast alive, its pet model tier <= 4, some tower
IsTowerValidForMerge; Game::can_merge_button / merge_slot); MergeButton (TowerSelectionMenu.BeastHandlerMergeButton
@0x180b801e0) primes BeastHandlerMergeInput with the MergeCIData (GetTowerBehaviorCustomInputData @0x180cfc930:
validMergeTargetObjectPath = BeastHandlerSelectedTowerMarker, the valid tower ids, helper
SelectBeastHandlerToMergeInto, invalid CannotMergeToTower); main.rs `merge_pick`: Enter/ExitCustomMode like
Overclock, the marker on each listed tower, CursorUp (@0x180a3e520): nearest listed tower within 20 (d^2 <= 400,
ties to the later) gets the merge, else with an unlisted one there the CannotMergeToTower message. Contribute's
presentation: mergeSound (SoundModel_UIMerged), CreateTextEffect(mergedTextDisplayPrefab, 2 s, "Merged") and
(powerTextDisplayPrefab, 2 s, N0 of min(maxPower, total power)) over the target's pet (a Gyrfalcon: its air unit,
text_fx now has a height). game.json tier fields merge_fx / merged_fx / power_fx / merge_sound: data rebuilt
2026-11-18 (BeastHandlerSelectedTowerMarker / BeastMergeTextFloat / BeastMergeFx, sound UIMerged; the three
effects exported with export_particles.py, one per process with OPENBLAS_NUM_THREADS=1 after an OpenBLAS
allocation failure; extract_all picks *_fx keys up). BTD6.exe rebuilt; not published (UI not seen on screen yet). OPEN: co-op merge
action; the contribution dot lines (contributedTo/FromLineDisplayPath, dot offset / spacing / speed);
buffedTextDisplayPrefab and dontShowBuffedText.

### DONE: Gyrfalcon enableAdjacentHover (GetTowerTarget; 2026-11-18)
PORTED (VERIFIED-DECOMP): GyrfalconPattern.GetTowerTarget (@0x180dc4800): without enableAdjacentHover (game.json
grapple `adjacent`; true on the x-x-3+ birds) the parent handler; with it, the parent, replaced by each handler in
the parent leash's contributingHandlersByBeast["Gyrfalcon"] (a HashSet: `Game::leash_sets` keeps its entry slots and
LIFO free list, so a merge after a removal takes the freed slot) that is strictly nearer (Vector2.DistanceSquared)
to GetDestinationPathSegment's point; with no destination segment, the last of them. IsValidForHovering
(@0x180dc5f40): the parent's own leash or one in that set (`hover_ok`). UpdateTargeting (@0x180dc93c0): no bloon
and nothing hovered -> Target(GetTowerTarget); hovering over a handler no longer valid -> the same; a Tower target
(or an idle move, whose Target is the hovered tower) re-asks GetTowerTarget each frame and switches (idle point
dropped) when it differs. `GyrState.hov` = hoveredTower: the idle move goes round it within its range; HoverOverTower
(@0x180dc4bd0) sets it, and with no idle point turns that handler to the bird (rotation = Vector2.Rotation(bird -
handler)) with handlerHoverAnimationState; finding a bloon turns the hovered handler to it (handlerSendAnimationState).
UpdateMovement lets hoveredTower go whenever it gets past its early returns (cooldown, or no target while hovering),
snapped or not; Process drops a destroyed one; a bloon target clears the idle point (+300). Verified: merge 14/14 and
beast 34/34 unchanged; with the distance test reversed beast_merge_003 diverges at rt 332 (the merged Golden Eagle
then flies to the contributor), so the rule is exercised and the game kept the parent there. RECORDED
beast_merge_003_adj (contributor at (-128.8, -30.9), nearer the destination segment (-169.1, -18.9) than the parent):
the game's merged bird hovers over the contributor (GY hoveredTower 428, 1360 frames); MATCH first time (merge 15/15).
RECORDED (2026-11-18) with SimRecorder's new tower `"sell_frame": N` (UnityToSimulation.SellTower after recorded
frame N, the k-th placed non-sub tower at that time; `# sell k N` header, `# sold ...` log line; the harness
calls Game::sell): beast_merge_003_sold (the contributor the merged bird hovers over, sold at 1450: Process
drops hoveredTower, UpdateTargeting targets the parent, UpdateMovement skips the snap test with no hovered
tower, so the bird takes one step toward its idle point, then hovers over the parent) and
beast_merge_003_readd (contributors merged at 300 / 600, the first sold at 1200, a third merges at 1500 into the
freed HashSet slot): both MATCH first time once the harness's sell skips the clone's CHIMPS no_sell gate
(TowerManager.SellTower @0x180c2d0f0 has no mode test; DisableSellTowerModModel.Mutate @0x18111d160 only clears
GameModel.towerSellEnabled (+0x60), the sell button's flag). merge 17/17. Scenario note: a sale shifts the
indices of later-created towers for later merges / sells, so list a tower that is sold after the ones that
still act.

### DONE: map_haunted_beast_402_r60 MATCH (2026-11-17; moved to pending/maptowers, maptowers 91/91)
Fixed, each from the recording (SimRecorder's new read-only "AA projectile targetPos.x targetPos.y arrived"
line for ArriveAtTarget showed targetPos lags one frame while 498 is carried, but not on the snatch frame):
(1) the carrying runs after projectiles made before the snatch: Bloon.held_at (set at the first snatch or
carry, kept through a degrade's first child, cleared on release) and held_prev (its spot as the frame
began); ArriveAtTarget's follow (pr.born < held_at) and the Great White grab's createdAtPosition (its
Explosion's source bite, Projectile.src_born) take held_prev; (2) Knockback.Collide (VERIFIED-DECOMP
@0x180cc6bd0) returns for offTrackCount > 0 (a carried bloon, wind, a trance): rt 2506, the dropped
PinkRegrows move on at full speed; (3) instant_pass keeps the collision grid on only while it still
matches the bloon list (it is the last collision pass's; a grab's chained pops in a bite's
collideOnSubProjectile hit at rt 3135 corrupted it). The no-pull branch still never happens here.
(Earlier notes, kept:)
Scenario tools/mod/scenarios/map_haunted_beast_402_r60.json (round 60, same spot). The no-pull branch
never happens in it (no BloonFollowProjectile). First difference rt 1894: Piranha bite 848 (made ~1874,
keepUpdatingTargetPos) follows ZebraRegrow 498, which the Gyrfalcon snatches at 1893 (degraded to PinkRegrow,
distanceTraveled 487.5 -> 389.5, offTrackCount 1). The game's bite at 1894 still heads for 498's 1893 spot
(-4.46, 45.02) (solved from its position: e 0.6597 on both axes), while the clone, whose birds now run before
the follow (needed by map_spillway_beast_302_r40 rt 1919, where a bite at a bloon carried since before it was
made uses the bloon's current-frame spot), uses 498's 1894 spot. Find what differs: the Target's validity
for a just-snatched bloon (TrackTarget / ArriveAtTarget Target.IsValid, its cached position) or the air unit's
place in the process list relative to the projectile. READ (2026-11-17): ArriveAtTarget.Process
(@0x180c870f0) with keepUpdatingTargetPosition sets targetPos = Target.Position whenever Target.IsValid
(@0x180c09350: the bloon not destroyed, its Id == setBloonId, not IsInvulnerable (Bloon vtable slot 100));
Target.GetPosition reads the bloon's Position (lastBloonPosition only once it is destroyed). So neither
explains a frame-old spot: next, add a SimRecorder probe line for ArriveAtTarget.targetPos (+0x7c) per
frame and re-record, to see whether targetPos itself lags or the curve differs. First bloon difference rt 2506 (PinkRegrows), likely
downstream. LatchToBloon (the no-pull branch) read: Process @0x180cc7200 (position = bloon + offset rotated
by the bloon's rotation change, z + the MOAB height offset), SetTarget @0x180cc7670, OnDestroy @0x180cc7110
(SetBeastHandlerIntoCooldown: limitUntil = (int)(postBloonDestroyTime / (1/60)) + time, the slow mutator
removed); needs a recording where a ZOMG+ reaches the pet.

### DONE: Megalodon (Beast Handler 5-x-x) grab (2026-11-18)
map_haunted_beast_502_r80 MATCH (scenario of the same name; pending/maptowers). SetGrabbedBloon's percent
branch (maxMoabDamagePercentPerSecond 0.25 at tier 5: min(maxHealth x percent, health / 5000)) is capped by
GreatWhiteEffectModel +0x6c, maxMoabGrabTimeMegalodon (6), not maxMoabGrabTime (0 at tier 5), unless Tag
Bad (game.json great_white `max_moab_time_mega`). The ZOMG (layer 12 <= 13) is pulled.
Also MATCH as recorded (no change needed): map_haunted_beast_050_r80 (T-Rex on round 80's ZOMG) and
map_haunted_beast_005_r80 (Giant Condor; pops nothing there, weak coverage). maptowers 95/95.

### DONE: Great White no-pull branch (LatchToBloon; 2026-11-17)
map_haunted_beast_402_r80 MATCH (scenario of the same name, round 80's ZOMG; pending/maptowers, maptowers 92/92).
A bloon CanPullBloon refuses gets bloonFollowProjectileModel (game.json great_white `follow`, projectile
`latch`) emitted from the Explosion at it and set as the limiter's attachedProjectile (blocking the weapon).
LatchToBloon.SetTarget (VERIFIED-DECOMP @0x180cc7670; Game::latch_set): offsetFromBloon = the nearest of the
bloon's Position and its collision circles, less the Position; starting rotations; layerId; the slow mutator
(bloonSpeedMultiplier 0.6) on the bloon. Process (@0x180cc7200; Game::latch_step, after the bloons move):
Position + offset turned by the bloon's rotation since (rotateWithBloon), else lost: a Piranha's ends at once.
Its CreateProjectileOnInterval (thrash every 36) is listed before LatchToBloon, so it fires from the spot
before that frame's latch move. Its Age (3 s, roundTime) ends it in its own Process after the towers' turn,
the bloons' moves and that frame's thrash (the clone ends it at the frame's end). OnDestroy (@0x180cc7110;
Game::latch_release): SetBeastHandlerIntoCooldown (limitUntil = (int)(postBloonDestroyTime / (1/60)) + time,
66) and the slow removed (rt 2058: next bite at 2124). NOT MODELLED: a non-Piranha emitter's
postBloonDestroyTimeFrames delay (none exists), the animation states.

### DONE: Beast Handler Great White grab (2026-11-17; no-pull branch since done, above)
PORTED (game.json projectile `great_white`, weapon `gw_limit`; Game::great_white_hit / gw_step / gw_limiter,
GwEffect, WeaponState gw_*): GreatWhiteLimitProjectile.FilterEmission (no current effect, Simulation.time >=
limitUntil, no live bite in flight or attached projectile; OnRoundEnd limitUntil = time);
CreateGreatWhiteEffect.Collide (UpdateParent: a pet's shots carry the handler's id, so the limiter is found
on its pet) with CanPullBloon, SetGrabbedBloon's grab time (constants read: Lead +2.0, x 0.25, clamp [1, 30],
frames (int)(f x 60) - 4; GreatWhiteEffectModel frames (int)(s x 60): postDrag 66, exit 360, retreat 12,
thrash 36), SetCooldown, then Bloon.Damage(GetTotalBloonHealth, distributed, blocker overridden) before the
Explosion's knockback; createdAtPosition the bloon's Position (a MOAB's centre); the Explosion lives one
frame (CreateGreatWhiteEffect.Process ends it); GreatWhiteEffect.Process: drag (UpdatePosition), thrashing
projectile every thrashingProjectileRateFrames (x rate modifier) by roundTime until the exit plays,
BlockRoundEnding until createdAt + total, destroyed at createdAt + total + postDrag - 4.
ALSO FIXED on the way: GyrfalconPattern.timeOfNextIdleMove is on Simulation.time (was roundTime: one frame
late after a round boundary); a bloon in a Gyrfalcon's claws isn't put back on the track by Bloon.Move;
the birds (fly_birds / hold_bird_bloons) now run before the projectiles' ArriveAtTarget follow and
arrival (a bite at a carried bloon follows and explodes where the bird has it this frame).
map_spillway_beast_302_r40 MATCH (moved to pending/maptowers). STAND-IN: the no-pull branch
(bloonFollowProjectileModel latched to a ZOMG+ / boss: LatchToBloon, interval thrashing) does nothing.
map_haunted_beast_402_r40 MATCH (moved to pending/maptowers; maptowers 90/90) after Path.IsEndOfMap
(VERIFIED-DECOMP @0x180f6f8d0): after its move, a bloon on a path with no exit router also ends when its
distance equals totalPathLength or exactly equals leakDist (four Pinks landing on Path (1)'s 798.19 at
rt 1967 / 2657 / 3105 / 3271; others leave at 798.19 + radius). B lines' distance is distanceTraveled.
(Earlier notes, kept:)
OPEN (pending/maptowers_open): map_haunted_beast_402_r40 (first difference rt 339) and map_spillway_beast_302_r40 (rt 1411). The 3xx / 4xx water pet's bite expires into a ProjectileModel_Explosion (collideOnSubProjectile) whose CreateGreatWhiteEffectModel grabs its Target: rt 338 the Explosion's immediate CollideBloon takes MOAB 348 (HP 200 -> 0, HB 'True') and the MOAB is gone from rt 339; the clone has no Great White at all (not exported; the beast set's 3xx / 4xx recordings never grabbed). Model fields: maxGrabBloonName Bfb, maxPullRbe, maxMoabGrabTime 6, moabDamagePerSecond 120, maxMoabDamagePercentPerSecond, postDragTime 1.1, bloonPopTimeScale 0.2, thrashingProjectileRate 0.6, exit / biting / ready / noGrab animation states and times, playRetreatAnimationAt. To port (VERIFIED-DECOMP addresses via methods_of): CreateGreatWhiteEffect (Collide @0x180ca0a30: not destroyed, DamageModel WillDamage / not WillDestroy checks, UpdateParent, the weapon's GreatWhiteLimitProjectile free (no attached projectile), CanPullBloon @0x180ca0890, then a new Entity with a TransformModel at the bloon, rotation from the parent tower, GreatWhiteEffect behaviour; Exhausted @0x180ca1430, Process @0x180ca1880, UpdateParent @0x180ca18c0), GreatWhiteEffect (Simulation.Behaviors: Initialise, Process, SetGrabbedBloon, UpdatePosition, UpdateThrashingProjectile, FinishPoppingBloon, HasEnded, OnRoundEnd, OnLost) and GreatWhiteLimitProjectile (Weapons.Behaviors: FilterEmission, ProjectilesCreated, cooldown, attached projectile). Record a probe if the grabbed bloon's state needs reading (SimRecorder has no Great White lines yet).
SPEC READ FROM THE DECOMP (2026-11-17, all VERIFIED-DECOMP; port next):
- BloonTag enum `Tag` (Assembly-CSharp interop, read with a System.Reflection.Metadata dumper): None 0, Camo 1, Lead 2, Golden 4, Ceramic 8, Fortified 16, Purple 32, Rainbow 64, Rock 128, Moab 256, Bfb 512, Zomg 1024, Ddt 2048, Bad 4096, Moabs 8192, Boss 16384, Miniboss 32768, LychSoul 65536, Super 131072, Tombstone 262144, Test 524288. Bloon.HasTag(ulong) = BloonModel.TypedTagsBitmask (its `tags` strings Enum.TryParse'd, ignoreCase) & bits.
- GreatWhiteLimitProjectile (weapon behaviour; fields currentEffect +0x70, travelingProjectile +0x78, attachedProjectile +0x80, limitUntil +0x88): FilterEmission lets the weapon fire only when no currentEffect, Simulation.time >= limitUntil, and no live travelingProjectile / attachedProjectile (destroyed ones are cleared first). ProjectilesCreated: travelingProjectile = the new shot. SetCooldown(s): limitUntil = (int)(s / (1/60)) + time. OnRoundEnd: limitUntil = time. So one bite in flight at a time (map_haunted_beast_402_r40: 22 game throws vs the clone's 44).
- CreateGreatWhiteEffect.Collide (@0x180ca0a30) on the Explosion's bloon: return if destroyed; a DamageModel with CappedDamage > 0 must WillDamage and not WillDestroy; UpdateParent (parentTower = the emitting tower, limitProjectile = its first GreatWhiteLimitProjectile); return if the limit has a currentEffect or an attached projectile. CanPullBloon (@0x180ca0890): false for isBoss, legendsType 1, (TowerModel.tier < 5 and Tag Rock), Tag Tombstone, degrade-step effective health >= maxPullRbe; true if maxGrabBloonName is empty, else layerNumber <= that model's layerNumber (Bfb 11). PULL: a new Entity (TransformModel at the bloon, rotation = Vector2.get_Rotation(bloon - tower)) with GreatWhiteEffect; SetGrabbedBloon(tower, bloon, limit); limit.currentEffect = it; then Bloon.Damage the bloon for BloonDegradeStepper.GetTotalBloonHealth (gone at once: HP 200 -> 0; read the Damage args from the disasm). NO PULL: emit bloonFollowProjectileModel (+0x98) by the model's emission from the Explosion at Target(bloon); limit.SetAttachedProjectile(first made).
- GreatWhiteEffect.SetGrabbedBloon (@0x18102cbd0): non-MOAB f = (sqrt(GetTotalLeakDamage) + 1 (+ a constant with Tag Lead)) x constant x bloonPopTimeScale; MOAB: with maxMoabDamagePercentPerSecond > 0, min(maxHealth x percent, health / moabDamagePerSecond), capped by maxMoabGrabTime unless Tag Moab(256)... else min(health / moabDamagePerSecond, maxMoabGrabTime); f clamped to [1, max constant]; totalFramesToPopBloon = (int)(f x 60) - 4; createdAtPosition = the bloon's, dragToPosition = the tower's; Spawner.BlockRoundEnding(the bloon's round); limit.SetCooldown(postDragTimeFrames / 60 + f); thrashingProjectileRateFrames = (int)(Tower.GetTotalRateModifier x thrashingProjectileRateFrames). Constants at 0x183e4fc3c / 0x183e4fd18 / 0x183e4fc4c: read with literal.py.
- GreatWhiteEffect.Process (@0x18102c8a0): tower gone -> Destroy; no rounds active -> stop; at createdAt + total + postDragFrames - 4 -> destroyed (code at 0x18102cb89); from createdAt + total: the bloon display goes, round ending unblocked; UpdatePosition (@0x18102d1c0: position = created + (drag - created) x min(1, (time - createdAt) / max(total, postDragFrames - playRetreatAnimationAtFrames))); thrashing (@0x18102d5f0) when no thrashingEffect...: every thrashingProjectileRateFrames emit thrashingProjectileModel (+0x88) by its emission at the effect's position, owner the tower, until the exit animation has played.

### DONE: Navarch Final Strike ability (FinalStrike; 2026-11-16)
EXACT: pending/maptowers/map_lotusisland_sub_paragon_040_r40 (3600 frames). Ported (Ability `final_strike`, Tower `fstrike`, Game::final_strike_step after the Comanche step): Activate sets countingFrom = Simulation.time, index -1; while it runs the tower's Attacks and its PreEmptiveStrikeLauncher are paused; after countdownFrames, a missile when none yet or launchRateFrames since the last: Strong, First, Close over the map (IsBloonValid: alive, on the map; STAND-IN: BloonModel.isInvulnerable not exported, and the Strong pick's LINQ steps taken as the Strong target type), from the tower + throwOffset turned by its rotation (as Pre-Emptive Strike), at the bloon; after the third it ends. CreateProjectilesOnTrackOnExpireModel exported (`track_expire`: projectile, emission, count, range, useRotation) and ported (Game::track_expire_emit, VERIFIED-DECOMP Expired @0x180caa930: targetable segments within range of the shot in path order, count x syncedRandom.Next(0, n - 1) picks taken out, the projectile at each segment's point): the Aftershock's 5 Fallouts at rt 1643. STAND-IN: useRotation (false on the Fallout) not applied; the ability's cooldown starts at activation, not at EndCountdown (the 240 s cooldown never comes up in a recording).
Notes from the first read (kept):
The Navarch (MonkeySub-Paragon) has AbilityModel "FinalStrikeAbility" with FinalStrikeModel (countdown 15.05 s, launchRate 0.2 s, FinalStrikeProjectile: AgeModel 0.6, Instant, CreateProjectileOnExpire -> 0.05 s -> SlowModel 15 s + DamageModel + CreateProjectilesOnTrackOnExpire (a 36 s track projectile with DamageModifierForTag, RefreshPierce, ClearHitBloons, DestroyProjectileIfTowerDestroyed)). The export gives the paragon `abilities: []`, so the clone has none. Recording pending/maptowers_open/map_lotusisland_sub_paragon_040_r40 (scenario of that name: Navarch + a 0-4-0 Sub placed at frame 120, `ability` 700 activates every ability, so the Final Strike too): bloons exact until rt 787; the game's Navarch launches no Pre-Emptive Strike from rt 700 to 1627 (its PreEmptiveStrikeLauncher behaviour paused: OnBloonEnterTrack @0x180d5e670 returns while RootObject.IsPaused @0x180f42060, while the tower IsStunned (Tower vtable slot 102), and for a Paragon while its TargetType id is "Submerge"), the clone launches at every entry. Code read so far (VERIFIED-DECOMP, research/dumps/decomp/FinalStrike/): Activate (@0x180e2f340) / StartCountdown (@0x180e30520): countingFrom (+0x70) = Simulation.time, currentMissileIndex (+0x74) = -1; for every behaviour of the tower of some type (TypeInfo 0x184f71978) bump a pause counter (get @0x180f42080 / set @0x180f422f0) and SubmergeEffect.TowerSuspendedStateChanged, the same on the behaviour of type 0x184f63f60 (likely the PreEmptiveStrikeLauncher); then by the tower's TargetType ("Submerge" or not) the model's +0x78 / +0x7c counts. EndCountdown (@0x180e2f3f0): countingFrom = -1, lastMissileFiredAt (+0x78) = -1, Ability cooldown set, the pause counters decremented, the countdown effect destroyed. Process (@0x180e30120): only while active (vtable +0x8f8); while the tower is stunned or flag +0xbc, the countdown start moves on a frame (+0x70 += 1); else cooldown 0 and UpdateMissileLaunching (@0x180e30c60, NOT read), plus the per-second countdown text. Also to read: LaunchMissile (@0x180e2fa80), IsBloonValid (@0x180e2f9f0), CanUseAbility (@0x180e2f380). READ (2026-11-16): UpdateMissileLaunching (@0x180e30c60): while Simulation.time - countingFrom < model +0x2c (countdown frames): only spawns the countdown effect once (+0x90 slot, model +0x60 effect at the tower) and returns. After it: a launch when lastMissileFiredAt (+0x78) < 0 or time - lastMissileFiredAt >= model +0x34 (launch frames), and the ability is active (vtable +0x8f8). currentMissileIndex (+0x74) -1 / 0 / 1 picks a TargetType static: TargetType's statics are 0x18-byte structs in declaration order (None 0x00, First 0x18, Last 0x30, Close 0x48, Far 0x60, Strong 0x78, StrongExceptMoab 0x90, ...; Assets.Scripts.Models.Towers.TargetType in research/dumps/Assembly-CSharp.txt), so the three missiles target Strong, then First, then Close; any other index returns. If that TargetType's intID equals Strong's (static +0x84), i.e. the first missile: BloonManager.GetTargets(range 999999999 from the tower, BloonFilter(IsBloonValid)) then two LINQ steps (OrderBy-style with cached delegates, FUN_1818460b0 / FUN_181852500) and the first; else BloonManager.GetTarget(same). No bloon: no launch. The first launch (index -1) spawns the launch effect (model +0x68) at the tower. IsBloonValid (@0x180e2f9f0): not destroyed (+0x21), BloonModel +0x8f off (likely isBoss / untargetable flag; check), its position on the map (Map.IsPointOnMap). LaunchMissile (@0x180e2fa80): Target(bloon); start = model offset (+0x50,+0x54,+0x58) turned by the tower's rotation (Vector2.Rotate), AddDisplaySpaceHeight, plus the tower position; Emission.BaseEmit(emission +0x80, model +0x40 projectile, start, target, the tower's ...); an effect (model +0x70) at the start; the bloon id into targettedBloons (+0x88); currentMissileIndex += 1, lastMissileFiredAt = time; after the third (index > 1) EndCountdown. So: three missiles, launchRate apart, after the 15.05 s countdown. The First Strike (0-4-0) part of the recording can only be checked once this is ported (the FirstStrike damage skip of the support is still unverified by a recording).

### DONE: Sub Paragon support (MonkeySubParagonSupport; 2026-11-16)
EXACT: pending/maptowers/map_lotusisland_sub_paragon_quincy_r40 (Navarch at (-112, 66), Quincy L1 at (-74, 58); scenario tools/mod/scenarios/map_lotusisland_sub_paragon_quincy_r40.json) matches all 3600 frames (bloons, positions, weapons; maptowers 36/36).
- MutatorTower.Mutate (VERIFIED-DISASM @0x180d45640, token 0x6002ef4): only for baseId MonkeySub or IsHero (@0x1811b40c0). Every ProjectileModel (sub-projectiles too): its DamageModel, unless named FirstStrike, damage += damage x (hero ? heroBonusDamage 5 : subBonusDamage 6) (DamageModifierForTag additives untouched); pierce += pierce x (hero ? 2 : 2); hasDamageModifiers = true. A HeroModel tower also gets xpScale x heroXpMultiplier (5) and every weapon SetRate(rate x heroRateMultiplier 1.3); Subs no rate. Export: support kinds `subparagon` (mult = damage bonus, add = pierce bonus; clone `Buff.sub_paragon`), `rate` (hero), `hero_xp` (hero; `add_hero_xp` multiplies xpScale by it). HX at rt 904 (1220 x 5 -> L5) now matches.
- Shared range: TargetSupplierSharedRange.PressTheGridsTogether (VERIFIED-DECOMP @0x180df0320) walks the attack's own towerFullSightPathSegments (+0x70); per segment with grid entries (the SharedTowerGrid dictionary): kept only if some entry passes the specificTowerType filters (empty passes); canSeeCamo = some entry inRange && camo && LOS; inRange = some entry inRange (else skipped); lineOfSight = (shareLineOfSight (+0x6b) || the own entry's LOS) && some entry inRange && LOS. SimRecorder SP lines (segprobe; probe recording in a scratch dir, not kept) confirmed: the Navarch can't see segments 63 / 64 from its spot, so its first shot is on 65 (rt 844). Clone: `shared_in` needs `attack.shared_los || seg_clear` (export `shared_los`).
- Sub in range EXACT (2026-11-16): pending/maptowers/map_lotusisland_sub_paragon_subs_r40 (scenario of the same name: + a 2-0-0 and a 0-2-2 Sub placed at recorded frame 120, after the purchase) matches all 3600 frames (maptowers 37/37). SimRecorder: TowerSpec `place_frame` (CreateTowerAt between recorded frames; list such towers last), written `# place k frame`; the harness (compare_one `late`) places them before that frame's step.
- Targetting.GetTargets (VERIFIED-DECOMP @0x180fdbe70) per visible segment entry: a camo bloon needs the entry's canSeeCamo; inRange && LOS -> plain target; otherwise a MOAB-class bloon goes through CanHitMoab (@0x180fdb200): per collision circle, unless usingSharedRange the circle within range + its radius, then the entry's LOS or Map.IsTargetLineClear(tower -> circle). So a shared-range attack hits a MOAB on a pressed segment it can't see when the line to a circle is clear, at any distance (the 2-0-0 Sub fires at rt 853, 90 from the MOAB). Clone: `g_in` / `g_los` (pressed flags, grid entries within range + 2 = PathSegment.IsInRange, the tower's own addsToSharedGrid attacks included) and the circle path without the distance test. TargetSupplierSharedRange presses only when sharedTowerGridChanged; towerFullSightPathSegments is made once (GenerateTowerFullSightGrid / first GetTargets) and on ThrowCacheUpdated.
- Shared camo EXACT (2026-11-16): pending/maptowers/map_lotusisland_sub_200_quincy_camo_r33 (2-0-0 Sub + Quincy L1, round 33's camo Reds / Yellows): the game's Sub never fires. Every Sub attack has FilterInvisibleSubIntelModel (isActive): CantTargetCamo = isActive (@0x180c1f8c0, shared with FilterInvisible), FilterBloon always true (@0x1804ee640). Attack.CalcCantTargetCamo (@0x180dac510): any attack behaviour's CantTargetCamo (vtable +0x8a8). GetPathSegmentsInRange (@0x180dad8f0) sets each entry's canSeeCamo = !cantTargetCamo, so Subs' own entries never see camo; PressTheGridsTogether's canSeeCamo = some entry inRange && camo && LOS; GetTargets lets a camo bloon through only on an entry with canSeeCamo (QuickTargetCheck @0x180fdc9d0 skips its camo test with usingSharedRange). Export: Sub attacks `camo` false, `intel_camo` true; clone: grid entries carry `a.camo || buff camo`, shared attacks need `g_camo`.
- NOT DONE: Silas's shared-range attacks have shareLineOfSight true and specificTowerType "IceMonkey" (only Ice Monkeys' grid entries count): the type filter isn't exported yet (Silas is unported).
- P-INTVGRID (2026-12-09, VERIFIED-DECOMP 58.2 @0x18131ac50 / @0x182abfc50 / @0x182ac0880): CreateProjectileOnInterval's carried-bloon targets use the real CollisionGrid query test (grid_hit: own cell, box inside, or within range + radius) instead of P-CELLCIRCLE. druid_410 / druid_420_strong match; druid_401 2406 -> 3392. RRBTD6_NO_INTVGRID.
- P-BOUNTYCANUSE (2026-12-10, VERIFIED-DECOMP 58.2 CashPerTowerInRange.CanUseAbility @0x181155bd0, Ability.Activate @0x1811248c0, Ability.OnRoundEndSim @0x1811276f0): CanUseAbility is false when baseCash and every extraCashPerTier are 0 (ChimpsModModel zeroes them), so in CHIMPS Jungle's Bounty neither auto-casts nor goes off at round end (no BonusLivesOnAbility life). druid_040 / 041 / 042 / 140 / 240 match; nothing newly differs (pending druid bad lives mk_t4 mk_t5 combo mk_combo, root druid bananafarm). RRBTD6_NO_BOUNTYCANUSE.
- P-PTRHOLDTURN (2026-12-10, VERIFIED-DECOMP 58.2 RotateToPointer.Process @0x18110b270): with the cursor inactive/ignored and no positionOverride the tower-turning Dartling holds its rotation (0 if never turned) instead of drifting to its forward point; gaps_abil dartling_040_a0_* / dartling_050_a0_* (10) match. RRBTD6_NO_PTRHOLDTURN.
- P-PIRANHAWATER (2026-12-10, VERIFIED-DECOMP 58.2 BeastHandlerUpgradeLock.IsUpgradeBlocked @0x181029ea0): on the Piranha path above tier 1, a handler with no Piranha beast and none lost through contribution needs water in range again (gaps_midact/beast_300_up2: a 3-0-0 on Tutorial never upgrades). OPEN in the same method: a lost beast caps the tier at the lost model's; requiredCount (3 at tiers 4 / 5) contributions at tier - 1. RRBTD6_NO_PIRANHAWATER.
- P-SCRAPSELLPROJ (2026-12-10, VERIFIED-DECOMP 58.2 Bloonscrapper.OnDestroy @0x18102c480): selling a Bloonscrapper destroys its standing shredHitProjectile on the sale frame (gaps_midact/scrapper_030_sold; scrapper_040/050 _sold in gaps_abil). RRBTD6_NO_SCRAPSELLPROJ.
- P-ARRIVENOW (2026-12-10, VERIFIED-DECOMP 58.2 Simulation.Simulate @0x180bf99d0, ArriveAtTarget.OnBloonDestroyEvent @0x180facb50 / SetTarget @0x180fad7e0 / Process @0x180face00): an expiring ArriveAtTarget shot already moved in the collision pass and retimed onto a bloon the pass destroyed, with perc >= 1, expires (and makes its AcidSplash) that frame, not the next (gaps_stack/wizardmonkey_stimulant rt 172; the t20 "potion splashes a frame late" note). RRBTD6_NO_ARRIVENOW.
- P-SPEEDDESC (2026-12-10, VERIFIED-DECOMP 58.2 ProjectileSpeedSupportMutator.Mutate @0x1810ad450): the projectile-speed support (Primary Training) scales every TravelStrait/FollowPath/LinearTravel model among the tower's descendants, child projectiles included; the clone now scales its children's TravelStrait speeds too. gaps_stack/bombshooter_training matches (frags 6.25/frame, not 5). Nothing newly differs in gaps_*, types_t*, bad, lives, village, combo, mk_*, maptowers. RRBTD6_NO_SPEEDDESC.
- P-INSTANTLASTPOS (2026-12-14, VERIFIED-DECOMP 58.2 Instant.SetTarget @0x180fe8060 / Instant.Process @0x180fe79d0): SetTarget on a valid Target sets lastBloonPosition = Target.Position and every valid Process refreshes it; a Target gone by the next Process puts the shot on lastBloonPosition, not its eject point (types_t17/rosalia_l20_t17 rt 3593: Scatter Missile's OriginProjectile on Black 7200's emit-frame spot, the bloon popped in the collision pass). A shot a CreateEffectProjectileAfterTime moved that frame (effect_back) keeps the effect's spot (sub_030). types_t17 364 -> 365; bad / hero_levels / lives / types_t* nothing newly differs. RRBTD6_NO_INSTANTLASTPOS.
- P-KCFIRSTPREV (2026-12-14, HYPOTHESIS, follows P-KCPENDREST): a Kinetic Charge cast between frames has its first touch check in that frame's CollisionChecker, before Bloon.Move, so against the bloons' `prev` spots (types_t20/rosalia_l20_t20 rt 1188: Pink 3447 8.88 away at its rt 1187 spot, H 3532 3447; 9.81 at the moved spot misses). rosalia_l20_t20 state frames 840 -> 0 (its last 3 frames still differ, open-issues); rosalia / gaps_abil / hero_maps* / mk_hero / bad / hero_levels / lives / types_t* nothing newly differs. RRBTD6_NO_KCFIRSTPREV.
- P-CLEANSETOWER (2026-12-14, VERIFIED-DECOMP 58.2 RemoveBloonModifiers.Collide @0x180ffb6a0, Damage.Collide @0x180fdca20): a cleanseLead hit (Cleansing Foam) calls Bloon.Damage with the projectile's tower (vcall +0x7b8), so the Lead's cash is staged on that tower and paid with the frame's other pops in one AddCash (the clone paid it at once: f64 rounding off by ~1e-8). more_mk/engineer_040/050 x4 each, mkt_support engineer_040/050 (mk_off, ThickerFoams). RRBTD6_NO_CLEANSETOWER.
- P-SENTRYSPAWNS (2026-12-14, VERIFIED-DECOMP 58.2 BloonManager.UpdateBloonCounts @0x18130bbf0, CreateTypedTower.CalculateTowerModel @0x180fd65e0 via CreateTypedTowerCurrentIndex.ProjectilesCreated @0x180f95ed0): the typed sentry's bloon shares count the factory list, which already holds this frame's Spawner emissions (Spawner before the towers); the clone counted only placed bloons, so a sentry thrown on round 63's first frame was Crushing (no bloons) where the game's is Boom (lead 1/1). more_mk/engineer_400 x4. RRBTD6_NO_SENTRYSPAWNS.
- P-AGEROUNDCLOCK (2026-12-15, VERIFIED-DECOMP Age.get_OwnerAge 58.0 @0x180c86600, Age.Process 58.2 @0x180fac0c0): a useRoundTime Age is Simulation.roundTime - createdAt, so its lifespan runs on every frame roundTime advances (round active or bloons out); the clone counted only round_active frames and lost one at a boss round's end (round 40's bloons gone, the boss out). Pop and Awe / Grand Saboteur / Gwen's projectiles outlived the game's by a frame (gaps_boss *_mortar_050 rt 1668, extra boss hit). gaps_boss 267 -> 280/594 (mortar_050 x5, ninja_050 x4, gwen_l20 x3, sky_050 x1); nothing newly differs over bad, types_t62, more_mk, update58. `RRBTD6_NO_AGEROUNDCLOCK`.
- P-BLASTACTIVE (2026-12-15, VERIFIED-DECOMP 58.2 BrickellFreezeMinesAbilityBuff.IsActive @0x18114cbd0, Ability.IsReady @0x181126900): Blast Chain is active while the tower's mutator list holds its BrickellFreezeMinesMutator, so IsReady refuses until the 15 s mutator ends (gaps_boss *_brickell_l20: the recorder's forced cast at 400, the cooldown ready at 892, ability_auto's next cast at 1300, not 892). `RRBTD6_NO_BLASTACTIVE`.
- P-BLASTFLYING (2026-12-15, VERIFIED-DECOMP 58.2 BrickellFreezeMinesMutator.Mutate @0x1815d5e80, Mutable.AddMutator @0x181275420 applies it at once): the cast's mutator on a SeaMineSeeking already in flight multiplies its TravelStrait speed (x2 from the next frame: gaps_boss *_brickell_l20 Seeking 1107 moves 9.22, 9.22, 18.44 after the cast at 1300); a mine made from the tower's mutated model (blast_until i64::MAX, P-BLASTINHERIT) and given the mutator again in flight throws seekers at x2 twice (mine 470, made at 611, Seeking 1541 at 1646 18.44 a frame). With P-BLASTACTIVE: gaps_boss 280 -> 283 (blastapopoulos/dreadbloon/phayze_brickell_l20), bad 83 -> 84 (brickell_l20_bad), types_t62 216 -> 217 (brickell_l10_t62), more_mk 537 -> 541 (brickell_l20_mk*); nothing newly differs; bloonarius_brickell_l20 first differs at rt 2641 (was 1301). Open: lych_brickell_l20 rt 1697, MegaMineSeeking (Mega Mine made at 990 under the mutator) moves x2 in the game; Mutate's second branch (a model class not resolved, its own TravelStrait x speed multiplier, no name check) may be it. `RRBTD6_NO_BLASTFLYING`.
- P-ABTBGLUE (2026-12-15, VERIFIED-DECOMP 58.2 Mutable.ApplyMutation @0x1812758b0, AddBehaviorToBloonModel.GetMutatorForTower @0x1811ba000, FilterGlueLevel.FilterBloon @0x180f2fb40): a non-slow mutator's glueLevel (AddBehaviorToBloonModel, e.g. the Glue 500 SolverDot, glueLevel 6) raises Mutable.highestGlueLevel, so FilterGlueLevel skips the boss for later glue shots (gaps_boss *_glue_500 rt 189: BM shows no Glue, shot 520 keeps pierce 1; the clone counted only slows). Data: game_data step 37 extracts `glue` on abtb effects. gaps_boss 285 -> 289 (bloonarius/dreadbloon/lych/vortex_glue_500), bad 84 -> 85 (glue_500_bad); nothing newly differs over types_t62, more_mk, update58. `RRBTD6_NO_ABTBGLUE`.
- P-WARCRY (2026-12-15, VERIFIED-DECOMP 58.2 Warcry.Activate @0x181256e80, Process @0x181258240, ProcessAttack @0x181257c90, CanUseAbility @0x181256f80, IsActive @0x180f9a970): DanD's Warcry (WarcryModel, data step 37) hides the tower and every attackIntervalFrames throws a WarcryProjectile through the target (First/Last/Strong/Close, unlimited range) from (target - n x travel x 0.5), n the normalised step from the last end point, for maxDurationFrames. With the morph-frame cooldown rule (P-MORPHCDTICK, merged 2026-12-15 into the recorder session's P-MORPHLINKPRE as one rule: abilities and their behaviours are RootObjects processed in creation order (RootObject.Create @0x181279bf0, add_process @0x181281750), so MorphTowerModel.UpdateMutatorAndSaveAbilityData @0x1815e43f0 saves an ability later than the morph's before its Ability.Process tick @0x181127a00 and a new linked ability first runs next frame; Warcry's AB at 892) and P-PRELEAKUSED (VERIFIED-DECOMP Ability.Activate @0x1811248c0 needs IsReady @0x181126900, which refuses a forced activation while IsActive: the harness's forcing re-arms only abilities it used; Magic Barrier at 957): gaps_boss bloonarius_dand_l20 first differs at rt 1188 (was 894), Magic Barrier pierce 40 vs 30 after Quick Thinking at 1187. No set changes. Open: Quick Thinking's pierce buff on live barriers; BlockAbilityDuringAbilityModel (Warcry <-> Transform/LeapingSmash) not modelled. `RRBTD6_NO_WARCRY`, `RRBTD6_NO_MORPHCDTICK`, `RRBTD6_NO_PRELEAKUSED`.
- P-BLOCKDURING (2026-12-15, VERIFIED-DECOMP 58.2 BlockAbilityDuringAbility.CanUseAbility @0x18114ab50): an ability with BlockAbilityDuringAbilityModel can't be used while an ability of the same tower whose displayName is in abilityNames IsActive (DanD's morphed tier: Transform and LeapingSmash wait out Warcry, Warcry waits out LeapingSmash; gaps_boss *_dand_l20 both at 1613 as Warcry ends). Data: game_data step 38 extracts `block_during`. No set changes yet (dand_l20 first differs earlier, rt 1188). `RRBTD6_NO_BLOCKDURING`.
- P-BOSSTIMERINV (2026-12-15, VERIFIED-DECOMP 58.2 SpawnDeathAnim.Process @0x181363040, OnSpawn @0x181362f30): the entrance's isInvunerable clears in SpawnDeathAnim.Process once endSpawnAnimTime is reached, and SpawnDeathAnim (behaviour 5) comes before the TimeTriggers (17 on Blastapopoulos) in the boss's behaviours, so a TimeTrigger sees it cleared that frame, one before the projectiles' collision check does. Blastapopoulos's 2 s RemoveAllDot runs at 181, 301, ... (gaps_boss blastapopoulos_glue_500: the boss's SolverDot gone at 301, the Glue 500's next shot at 302). gaps_boss 289 -> 290; nothing newly differs over bad, types_t62, more_mk, update58. `RRBTD6_NO_BOSSTIMERINV`.
- P-BLASTMEGA (2026-12-15, VERIFIED-DECOMP 58.2 BrickellFreezeMinesMutator.Mutate @0x1815d5e80, TypeInfo slots resolved with tools/il2cpp/type_usage.py): on a TowerModel the mutator scales BrickellFreezeOtherMines and the TravelStrait of every ProjectileModel descendant named "SeaMineSeeking"; on a ProjectileModel (a projectile in flight at the cast) GetDescendant<BrickellFreezeOtherMinesModel> and GetDescendant<TravelStraitModel>, the model's first TravelStrait whatever its name: its own, else a child's (a SeaMine's SeaMineSeeking, the Mega Mine's MegaMineSeeking). The clone applied the in-flight case only to pids named SeaMineSeeking. No set changes yet (lych_brickell_l20 still differs). `RRBTD6_NO_BLASTMEGA`.
- P-BOSSROUNDTRACK (2026-12-15, VERIFIED-DECOMP 58.2 TargetTrack.Initialise @0x1811325b0: with onlyTargetPathsWithBloons it registers OnRoundSet (-> GeneratePoints) on BridgeMessaging<OnRoundStart> via MessagingBase.Register; the delegate type slot 0x185714d60 and the Register / Unregister MethodSpecs 0x18568bfa0 / 0x18568c0e8 resolved with tools/il2cpp/type_usage.py; the 58.0 decompile's "OnEarlyRoundEnd" ctor name was a folded symbol): the list is remade as each round starts, a boss out or not. The round-end remake of those TargetTrack lists (the clone's normal round-end branch already did it) also runs when the round ends with a boss out (the boss branch: boss_round_ending / finish_round). gaps_boss *_silas_l20 rt 458: the Ice Wall's 12 points reshuffled as round 40 comes with the boss out ("R r 0..11 12"); the clone kept its frame-1 list and sent the second wall (rt 842) to the wrong point. The remake moved into `round_end_track_lists`, called from both branches. bloonarius / dreadbloon / vortex_silas_l20 now match; blastapopoulos / lych / phayze_silas_l20 first differ later (454 / 793 / 1441). `RRBTD6_NO_BOSSROUNDTRACK`.
- P-SNATCHSIB (2026-12-15, VERIFIED-DECOMP Bloon.AddMutator @0x180fb0520, Bloon.Degrade @0x180fb1ad0, GyrfalconPattern.SnatchBloon @0x180dc7620 / IsBloonValid @0x180dc5620, MoveWithAirUnit Attatched 58.2 @0x1813591d0 / Process @0x180ffdbe0, GyrfalconPatternModel.get_mutator 58.2 @0x1815c59f0): Degrade clears the parent object's childrenCreatedOut and CreatedChildren fills it with the children made (the parent object, the first child, among them); it stays until that object degrades again or a projectile collides with it: Bloon.ClearCreatedChildren is code-folded with Bloon.BeginCollision / EndCollision (58.2 @0x1812ef400, all three clear childrenCreatedOut +0x1a8), and Projectile.CollideBloon (58.2 @0x180fb0f30) calls the bloon's BeginCollision (vslot 0x8e8) before its behaviour passes and EndCollision (0x8f8) after the pierce, so a pop inside a projectile collision leaves no list (update58 beast_011/013/014/024/042: siblings of a dart-popped bloon are snatched normally) while the bird's own pop (GyrfalconPattern.DamageBloon, no collision) leaves one. Bloon.AddMutator adds the mutator on to every other bloon in that list (recursively). So a Pouakai snatch of a MOAB's in-place Ceramic puts the Gyrfalcon mutator (a BehaviorMutator adding MoveWithAirUnit) on its three sibling Ceramics too: offTrackCount + 1, no air unit, invalid for the bird (IsMutatedBy), no move until their MoveWithAirUnit's Process (from the next frame, after the bloon's own Process) takes it off. gaps_boss *_beast_005 rt 271: the siblings show Gyrfalcon:-1, stand still at 271-272, untaken, unhurt (the clone snatched all four, cash 193 vs 49). Clone: `Bloon.created_out` (set at the end of spawn_children outside the collision pass, the latest degrade serial wins; cleared by a damage inside it, `in_proj_collide`), `Bloon.gyr_sib`, `snatch_siblings`; a sibling listed after the bird has its clone move of that frame undone. Other mutators: not modelled. Bloon.AddMutator (58.2 @0x1812eec30) cascades every mutator, and DamageOverTimeZone.BloonEnter (58.2 @0x18102dba0) adds through it (vslot 0x2a8), but cascading the Spirit of the Forest zones' BloonEnter over the clone's `created_out` broke update58 druid_051 / druid_150 (rt 2956, an extra YellowRegrow pop; the game's Pinks there show doubled Far / Medium entries the clone already makes by its BloonEnter duplicate rule), so the clone's list lifetime or that rule is still off: open. `RRBTD6_NO_SNATCHSIB`.
- P-MINEFIRSTOPEN (2026-12-15, VERIFIED-DECOMP BrickellFreezeOtherMines.Process @0x180c88e60 / Collide @0x180c88a10): a mine's first Process (after the collisions of the frame after it is made) turns canCollideWithBloons on, takes the startCollidingAtFrame of the first other mine of its tower still off, then returns while the clock is below its own start: with no frozen mine found it stays on even when a Collide that frame froze it (types_t42/brickell_l10_t42: mine 584 made at 345 meets Blue 318 at 347 though 355's hit at 346 froze every mine, 355 itself destroyed). The search now runs after the main collision pass (`mine_first_process`). `RRBTD6_NO_MINEFIRSTOPEN`.
- P-BLASTFREEZETWICE (2026-12-15, VERIFIED-DECOMP 58.2 BrickellFreezeMinesMutator.Mutate @0x1815d5e80 calls BrickellFreezeOtherMinesModel.set_FreezeDuration with x multiplier): a mine with the mutator twice (P-BLASTFLYING) freezes the others (int)(0.4 x 0.2 x 0.2 x 60) = 0 frames, in Collide and at the cast (types_t33/brickell_l10_t33: mines 757, 905, 550, 1038 meet Yellow 1143 on 1935-1938). `RRBTD6_NO_BLASTFREEZETWICE`.
- P-PLACESIMTIME (2026-12-15, VERIFIED-DECOMP PlaceProjectileAt.Activate @0x180e4d340 / Process @0x180e4dfb0 read Simulation +0x30, not roundTime +0x38): the Mega Mine's emitProjectileAt is on Simulation.time (`sim_elapsed`), which counts the frame between rounds (types_t22/brickell_l10_t22: the mine at rt 1544, a round started at 1490). `RRBTD6_NO_PLACESIMTIME`.
- P-BLASTANYTRAVEL (2026-12-15, HYPOTHESIS) dropped in the merge with P-BLASTMEGA, which covers the same Mega Mine case (types_t60/brickell_l20_t60 rt 1757) from the decomp: Mutate's in-flight branch takes the model's first TravelStrait descendant.
- P-GZPMSWITCH (2026-12-15, HYPOTHESIS on GroundZeroBombBuff.Activate 58.2 @0x181169890, which adds its mutator to the tower via Tower vcall +0x2a8, and PathMovement.FindCurrSupplier @0x1810a4fd0): after a Ground Zero / Tsar Bomba cast the plane re-picks its path supplier at its next Process (off its path one frame, catching up 1.2 x speed, position / heading truncated to 3 places), as the clone already did after the boss stun / Glacial freeze mutators (pm_switch). The call under Tower.UpdatedModel that clears the supplier is not read. types_t*/ace_040_t17 rt 694 / 2794. Data: game_data step 40 `gz_buff` (tools/rec/patch_gz_buff.py for existing game.json). All 11 types_t* ace_040, 6 ace_050 + ace_050_bad, chinook ch_t_ability_ace newly match, and of the other 56 Ace 0-4-x / 0-5-x recordings (gaps_abil, gaps_boss, mkt_military, more_mk, more_modes...) 28 more (13 -> 41/56); nothing newly differs over types_t*, bad, lives, hero_levels, chinook, desperado, rosalia. `RRBTD6_NO_GZPMSWITCH`.
- P-BOSSROUNDTRACK (2026-12-15, HYPOTHESIS from recordings; TargetTrack.Initialise @0x180e07c50 subscribes OnRoundSet @0x180db23b0 -> GeneratePoints for onlyTargetPathsWithBloons): the round-end remake of those TargetTrack lists (the clone's normal round-end branch already did it) also runs when the round ends with a boss out (the boss branch: boss_round_ending / finish_round). gaps_boss *_silas_l20 rt 458: the Ice Wall's 12 points reshuffled as round 40 comes with the boss out ("R r 0..11 12"); the clone kept its frame-1 list and sent the second wall (rt 842) to the wrong point. The remake moved into `round_end_track_lists`, called from both branches. bloonarius / dreadbloon / vortex_silas_l20 now match; blastapopoulos / lych / phayze_silas_l20 first differ later (454 / 793 / 1441). `RRBTD6_NO_BOSSROUNDTRACK`.
- P-SNATCHSIB (2026-12-15, VERIFIED-DECOMP Bloon.AddMutator @0x180fb0520, Bloon.Degrade @0x180fb1ad0, GyrfalconPattern.SnatchBloon @0x180dc7620 / IsBloonValid @0x180dc5620, MoveWithAirUnit Attatched 58.2 @0x1813591d0 / Process @0x180ffdbe0, GyrfalconPatternModel.get_mutator 58.2 @0x1815c59f0): Degrade clears the parent object's childrenCreatedOut and CreatedChildren fills it with the children made (the parent object, the first child, among them); it stays until that object degrades again or a projectile collides with it: Bloon.ClearCreatedChildren is code-folded with Bloon.BeginCollision / EndCollision (58.2 @0x1812ef400, all three clear childrenCreatedOut +0x1a8), so a pop inside a projectile collision leaves no list (update58 beast_011/013/014/024/042: siblings of a dart-popped bloon are snatched normally) while the bird's own pop (GyrfalconPattern.DamageBloon, no collision) leaves one. Bloon.AddMutator adds the mutator on to every other bloon in that list (recursively). So a Pouakai snatch of a MOAB's in-place Ceramic puts the Gyrfalcon mutator (a BehaviorMutator adding MoveWithAirUnit) on its three sibling Ceramics too: offTrackCount + 1, no air unit, invalid for the bird (IsMutatedBy), no move until their MoveWithAirUnit's Process (from the next frame, after the bloon's own Process) takes it off. gaps_boss *_beast_005 rt 271: the siblings show Gyrfalcon:-1, stand still at 271-272, untaken, unhurt (the clone snatched all four, cash 193 vs 49). Clone: `Bloon.created_out` (set at the end of spawn_children outside the collision pass, the latest degrade serial wins; cleared by a damage inside it, `in_proj_collide`), `Bloon.gyr_sib`, `snatch_siblings`; a sibling listed after the bird has its clone move of that frame undone. Only the snatch mutator cascades so far (other mutators' AddMutator cascade is not modelled). `RRBTD6_NO_SNATCHSIB`.
- P-PIERCEDESC (2026-12-15, VERIFIED-DECOMP 58.2 PierceSupport MutatorTower.Mutate @0x1810a2fc0: TowerModel.GetDescendants<ProjectileModel> (FUN_181b94270), each pierce + PierceSupportModel.pierce): the support's pierce also reaches projectiles an ability or projectile behaviour holds, which `Buff::projectile` never touched: Leaping Sword's impact / DoT, CreateProjectileOnAbilityActivate, Frozen Cascade, PsiBloonModel's projectileOnBloonDestroy, Silas's rime explosion (`desc_pierce`, the owner's `pierce_all` at emission). update58 hr_*_team (True Sun God's TrueTemplePierce +3 on the hero): hr_sauda_l5_team rt 624 Impact 33 (data 30), hr_psi_l10_team rt 439 DestructiveResonance 13, hr_dandmonke_l5_team rt 238 MagicBarrierProjectile 33, hr_silas_l10_team rt 1190 Explosion 48 now agree (first differences later; they still differ from the open frame-1 support lead in open-issues.md "UPDATE58 hr_*_team"). No set changed: update58 894/1179, types_t17 371/387, types_t62 219/288, bad 86/113, gaps_boss 296/594, more_mk 541/708, none newly differ. `RRBTD6_NO_PIERCEDESC`.
- P-CANCELFILTERS (2026-12-15, VERIFIED-DECOMP extension of P-CANCELNOTARGET, ActivateAttack.CanUseAbility 58.2 @0x181129f80 -> the supplier's GetTarget, which runs the attack's filters): a cancelIfNoTargets ability's target test also applies the attack's own bloon filters the shots' targeting uses (FilterOutOffscreen, cant_hit, glue / frozen / mutator filters; `attack_filters_ok`). types_t17/druid_040_t17 (Vine Crush not cast at rt 609 with only Green 945 off the map), types_t28/druid_040_t28 (none at 594 with only Leads). `RRBTD6_NO_CANCELFILTERS`.
- P-MULTIINSTANT (2026-12-15, VERIFIED-DECOMP MultiInstantEmission.Emit 58.2 @0x180f37bf0; data game_data 41 `emission.kind "MultiInstant"`, existing game.json patched with tools/rec/patch_multi_instant.py): Vine Crush's weapon emits one instant vine per target of the attack's activeTargetSupplier, up to `amount` (10 / 20). Order = BloonManager.GetTargets First (`supplier_first_order`: GetGlobalBest's leader, the non-MOAB one for a cantTargetMoab attack per Path.FindBestBloon @0x1812a6ce0, then the brackets, list order inside a segment). HYPOTHESIS: the supplier is First. types_t22 / t62 druid_040. `RRBTD6_NO_MULTIINSTANT` (one shot).
- P-VINEOWNWEAPON (2026-12-15, VERIFIED-DECOMP JungleVineEffect.Collide @0x180cc23b0 reads projectile +0x1e0, the Weapon Emission.BaseEmit @0x180f2dd80 stores): a vine's grab limiter goes on its own weapon's JungleVineLimitProjectile, so Vine Crush leaves the main Jungle Vine free (types_t22/druid_040_t22 rt 160). `RRBTD6_NO_VINEOWNWEAPON`.
- P-INSTANTGRIDMARGIN (2026-12-15, VERIFIED-DECOMP CollisionChecker.Process 58.1 @0x181276b00 margin rule, as P-CANTHITMOAB): an instant shot that can't hit MOABs (only Druid's vines in the data) queries the collision grid with margin 0 too, so a vine still on its eject point meets nothing a cell away (types_t42/druid_040_t42 rt 121, t20 595, t44, t46). `RRBTD6_NO_INSTANTGRIDMARGIN`.
- P-CIRCLESTART (2026-12-15, VERIFIED-DECOMP AbilityCreateTower.Activate 58.2 @0x181121710, SetCircleStartPosition @0x1810a4b40, OnCreatedTowerDestroyed @0x181122470, PathMovementFromScreenCenter.Process @0x180d578d0): a Summon Phoenix tower starts at the path index the last expired Phoenix of that wizard had (the handler saves createdTower's pathIndex when it is destroyed; only the latest created one counts), not the closest point (`phx_track` / `phx_last`). types_t60/wizard_040_t60 rt 3593: third Phoenix heads for point 91 (Phoenix 4618's index when 480 expired at 1319). HYPOTHESIS: target type never changes in between. +14 newly match (wizard_040_t22/t33/t44/t60/t62/t93, wizard_040_mk*, 3 combos, lg_08), none newly differ. `RRBTD6_NO_CIRCLESTART`.
- P-SUBBETWEEN (2026-12-15, HYPOTHESIS from recordings): a sub-tower made between frames by an ability from input (not inside a step) gets its attacks stamped after everything that frame simulated, bloons included, so its first target sees bloons after their move (types_t28/wizard_040_t28 rt 121, the Phoenix's first shot at Lead 720). RRBTD6_NO_SUBBETWEEN. Newly match: wizard_040_t28/t42/a0_twin, etienne_l20_t44/t62/a0_rstart/a0_sold/a1_rstart/a1_sold, adora_l20_t93, cmb0328_sniper_wizard_sauda; nothing newly differs over 28 sets.
- P-CREATEDACTS (2026-12-16, HYPOTHESIS, TowerCreateTower.Process 58.2 @0x1810e22c0; RRBTD6_NO_CREATEDACTS): the Wizard 0-5-0 Phoenix attacks in the frame it first moves instead of being held a frame by the leashed-pet rule (types_t42/wizard_050_t42, more_mk/wizard_050_mkown; all wizard_050 type runs).
- P-MORPHAGAIN (2026-12-16, HYPOTHESIS; RRBTD6_NO_MORPHAGAIN): a recast on a tower that is still transformed transforms it again with fresh weapons (alch_050_t42 / t44).
- P-LASTTHROWKEEP (2026-12-16, harness only; RRBTD6_NO_LASTTHROWKEEP): an ability attack's throw in its last frame is still counted (alch_050_t46).
- P-RECASTSAME (2026-12-16, VERIFIED-DECOMP ActivateAttack.Activate @0x1811293d0; RRBTD6_NO_RECASTSAME): a recast replaces the earlier activation's attacks (spike_050_t46 closer, 181 -> 153 bloon frames). Together +48 newly match over 76 sets, none newly differ.

### DONE MiniLych souls start on the track, combo harness start spots, past-endRound victory (2026-12-16)
- P-SOULONTRACK (VERIFIED-DECOMP, bosses.rs): SpawnBloon 58.2 @0x181330ad0 returns before AddAnimatorMutator when the
  curve id is empty, so Bloon.SetPath @0x1812f4c10 leaves the soul at its track point (gaps_boss/lych_bomb_050 rt 201:
  y -56.453053 game, -56.453056 = Lerp(boss, point, 1) clone). 13 lych_* first diffs. RRBTD6_NO_SOULONTRACK.
- P-STARTWID (harness, game.rs compare_recording): with a refused start tower or one without a W line, the first W lines
  are matched to towers by `# placedarea k id` instead of by index; a tower placed on Geared's gear
  (AreaModel_GearArea) always takes its W spot (whole catch-up turns leave float error). more_combo Geared
  (cmb1641_spike_alch_boomerang_obyn, cmb0130_desperado_dart_spike_mortar_quincy, cmb3530_ninja_spike_village_heli_gwen
  match). Left: cmb1954 / 0602 / 2898 rt 4 (a gear tower's rotation, float). RRBTD6_NO_STARTWID.
- P-PASTENDWIN (HYPOTHESIS, game.rs round end + harness flag): a recording set past the mode's endRound (Medium 60,
  Hard 80) is won when that round ends; the game's frame count stops for the rest of the recording
  (more_combo1/cmb0752_farm_tack: Medium round 71 ends at frame 1904, frozen to 3600). Only the harness sets
  Game.past_end_win (start round > end_round); normal play is unchanged. RRBTD6_NO_PASTENDWIN.
- P-AUTOONCE (harness): ability_auto (and the forced Activate(true) pass) uses each tower's ability at most once a
  frame. Jungle's Bounty is a PassiveAbility with cooldown 0, still ready after its use, so "the first ready tower" took
  the same Druid once per tower in the game (more_combo5/cmb2874_beast_druid: game +120 a frame and one AB line, clone
  +360 with three towers). cmb1204_druid_dart matches; cmb2874 / cmb3797 move from rt 2 to 1763 / 2612.
  RRBTD6_NO_AUTOONCE.
- P-CTAEND (HYPOTHESIS on VERIFIED-DECOMP CallToArms.Process 58.2 @0x18114d720: lifespan -= 1, the mutators removed in
  the frame it reaches 0; Activate @0x180e19600 adds them at once): Call to Arms / Homeland Defense ends on the 1200th
  frame after the use, a frame before the clone had it (its temp_supports countdown was still 1 in step A + 1201).
  more_combo cmb0720_dartling_village / cmb1985_dart_village / cmb3422_village_dartling (HD by ability_auto at rt 891,
  the other tower's x2 rate gone at 2091) match. +5 newly match (also cmb1116, gaps_stack/supermonkey_homeland), none
  newly differ over the 76 sets. RRBTD6_NO_CTAEND.
- P-REVSPAWNPOINT (VERIFIED-DECOMP ReverseModel.Mutate @0x18112d0c0 swaps each PathModel's spawnPoint / leakPoint;
  Path.CalcPointInfo @0x1812b2060 sets spawnDist / leakDist to the running length at the point equal to them, so
  InitEntryExits @0x1812b3af0 skips its on-map scan): a reversed path's spawnDist is the running length at the
  forward LeakPoint (export_map.py "leak_at"), and its leakDist comes from the scan (the forward one no longer applies).
  Midnight Mansion, Dark Dungeons and Dark Castle in Reverse: more_combo0/cmb0353 (a Zebra at 2.38, not 0) now first
  differs at rt 12, cmb2228 has every bloon frame matching. RRBTD6_NO_REVSPAWNPOINT.
- P-FANEND (HYPOTHESIS, as P-CTAEND: MonkeyFanClub.Activate @0x180e3d400 adds the fans' mutator with lifespanFrames,
  removed before the tower's attacks in the frame its countdown reaches 0): the Fan Club's boost is gone in the frame
  whose countdown ends it. more_combo1/cmb0518_dart_heli_sauda: used in frame 991, the Dart's rate 2 through 1890 and
  29 from 1891; the clone's buffs (made before the countdown) still had it at 1891 and threw again. RRBTD6_NO_FANEND.
- P-FANROUNDTIME (HYPOTHESIS, as P-TURBOROUNDTIME): the fans' countdown counts on roundTime; a frame the round clock
  holds isn't counted. types_t42/dart_040_t42 (Fan Club at rt 990 like cmb0518, the clock held at rt 1492, the last
  boosted throw at 1890): with P-FANEND alone the clone ended it a frame early there. RRBTD6_NO_FANROUNDTIME.
- P-STARTWROTAFTER (harness): a tower on Geared's gear gets its first W line's rotation after the clone's first frame,
  not before it: that W line is the rotation after the game's first frame, which has already turned it (cmb1205: the
  Dartling at -89.582275 at rt 1, the clone turned it on to -89.1602). cmb0602 / cmb1954 match; none newly differ
  over the 71 Geared recordings. RRBTD6_NO_STARTWROTAFTER.
- P-BOUNCEKEEPOFF (HYPOTHESIS): an instant shot's bounce (RetargetOnContact.Retarget -> Instant.SetTarget) keeps its
  offset from its Target; only the bloon changes. cmb3115 rt 191-193: the 0-3-0's bullet sits 12.3 ahead of BFB 465,
  and after the bounce 12.3 ahead of BFB 474 (the clone put it on 474). +8 over the 283 x-3-x+ Sniper recordings
  (cmb0664 / 1492 / 1795 / 2283 / 2442 / 3115, sniper_030_t93 / 040_t93), none newly differ. RRBTD6_NO_BOUNCEKEEPOFF.
- P-LINEMAGF32 (from the recording's exact values): LineProjectileEmission's targetMagnitude is Vector2.magnitude,
  the f32 sqrt of the f32 sum of squares, not a hypot in f64. more_combo3/cmb1507_ace_dartling rt 52: the 4-0-0's
  ProjectileAtEnd at (11.520002, -3.4568005) = start + dir x 33.98249 (the hypot gave 33.982487 and 11.520006).
  RRBTD6_NO_LINEMAGF32.
- P-REVSPLITTER (2026-12-16, VERIFIED-DECOMP ReverseModel.Mutate @0x18112d0c0 swaps the spawner's forward / reverse
  splitters; RRBTD6_NO_REVSPLITTER): Reverse mode spawns through PathSpawner.reverseSplitter in its own paths order
  (plain Splitters too: the base SpawnRout, map_routes Plain). Balance's lists PathLHEnd before PathRHEnd, the side the
  game's first reversed Green takes. Exported as map.json "reverse_spawner" (export_map_mechanics.py write_spawner,
  map_mechanics 22, game_data 47; tools/rec/patch_reverse_spawner.py adds it to extracted maps from mechanics.json).
  Over the 426 Reverse recordings: 254 -> 277 match, none newly differ.
- P-HOVERTURN (2026-12-17, VERIFIED-DECOMP order: AirUnit.Initialise 58.2 @0x18100cf40 puts HoverMovement on the AirUnit entity via
  Entity.AddBehaviorFromModels @0x181273270 as the tower is made; the process list runs roots in creation order, 58.0
  RootObject.Create @0x181279bf0 / add_process @0x18127a790; RRBTD6_NO_HOVERTURN; landed in 5a0e1ed1's game.rs): a Bloonscrapper hover with no
  attack after its AirUnitModel moved (none listed after it, or paused / skipped) moves in its tower's turn, not after
  all towers: its AirUnit entity is older than the bloons a later tower's newer attack moves early. more_combo1/cmb0809
  rt 9 (0-0-3): the held Green's first suction step aims at the hover's rt 9 spot (step (1.5415, 1.3338)), not rt 8's.
- P-SCRAPTURN (2026-12-17, HYPOTHESIS; RRBTD6_NO_SCRAPTURN): a bloon the Bloonscrapper took stays its throw's Target
  (FilterOfftrack does not drop it) until its first suction Move. types_t62/scrapper_500_t62 W / AT lines: Purple 446
  taken at rt 11 turns the 5-0-0 to its held spot at rt 12 (-66.42551), AT kept at 12-13, dropped at 14; scrapper_500
  rt 76-79 the same for a MOAB. The suction centre hangs on that rotation (cmb3019, cmb0052, cmb3369).
  DECOMP CONTRADICTS the mechanism (2026-12-17): Attack.HasValidTarget (58.2 @0x1810d80f0) checks only destroyed / same
  Id / vtable+0x778, no filter; the Target is replaced only when Weapon.Process (@0x180f41f80), its weapon ready
  (lastEmission + rateFrames <= now, after rounds-active and FilterEmission), calls Attack.ClearTarget(false)
  (@0x1810d5a80, framesBeforeRetarget 0) + FindTarget (@0x1810d6030), where FilterOfftrack (@0x180f40cc0,
  offTrackCount == 0) drops the held bloon (ScrapperBloonBehavior.Attatched @0x1812f8b30 raises offTrackCount at
  once). 5-0-0 rate 3 frames: throw 11, ready 14 = the recorded drop.
- P-FILTERDMGMUT (2026-12-19, VERIFIED-DECOMP; RRBTD6_NO_FILTERDMGMUT): the acid dip
  (AddAcidicMixtureToProjectileMutator.Mutate 58.2 @0x181504640) clears the Lead bit (+0x44 & ~1) on every
  GetDescendants<DamageModel> of the tower model, and FilterBloonIfDamageTypeModel's ctor (@0x1815125f0) adds its
  damageModel (+0x38) as a child, so the attack filter's immunities (P-CANTHITDMG) lose Lead too.
  types_buff_t28/scrapper_000_a200_t28 rt 38: an acid-dipped 0-0-0's damage-less Base / Suction shots take Lead 465
  (first diff rt 39 -> 205). 79 sets 14015 -> 14015, nothing newly differs. NOT the immune-buff (DamageTypeSupport
  @0x18104cbc0) side: the same clear there newly differed about 190 (hero / mortar / wizard), so those buffs reach
  the filter by another route; open.
- P-SCRAPPASS (2026-12-18, VERIFIED-DECOMP; RRBTD6_NO_SCRAPPASS): AddToScrapperModel's collisionPass is -1 (all 59 in
  the 58.2 data; DamageModel 0), so AddToScrapper.Collide's isScrapMode branch (58.2 @0x180fa9490) runs before the shot's
  damage: camo / regrow strip (P-SCRAPSTRIP), then for an id containing "Lead" (BloonType.IsLead @0x1814b9930,
  IndexOfOrdinal) Bloon.Damage(health +0x158, projectile, tower, no immunity, canDestroyProjectile) (call @0x180fa989e;
  args from the disassembly), then AddScrap; the DamageModel then hits what the Lead became.
  types_t28/scrapper_030_t28 rt 25: the 0-3-0 suction leaves Lead 430 a Pink. 79 sets 13986 -> 14015/17018, nothing
  newly differs; newly match scrapper_030_* / 040_* / 050_mk* / 052_t28 / 250_t28 and six cmb recordings.
- P-TURNBEFORECLEAR + P-RELEASECLEARED (2026-12-18, VERIFIED-DECOMP; RRBTD6_NO_TURNBEFORECLEAR,
  RRBTD6_NO_RELEASECLEARED): when the tower turns, in RotateToTarget terms. Process order: RotateToTarget.Process (58.2
  @0x18110d630; per frame ApplyRotation, slot 124, @0x18110ce60, unless rotateOnlyOnThrow, only in a throw with
  onlyRotateDuringThrow) runs before Weapon.Process: both ctors (@0x18110dbe0, @0x180f44040) register their process and
  append to Simulation.process (+0x138) when made, and Attack.Initialise (@0x1810d8430) makes AttackModel.behaviors
  (+0x38) before weapons (+0x30). Weapon.Process (@0x180f41f80) also turns through Attack.SetUpAttack (@0x1810d8c00,
  throw start) and Attack.OnAnimationReadyForFire (@0x1810d8730, release), both RotateToTarget @0x18110abf0 ->
  ApplyRotation, which returns unless Attack.HasValidTarget. So: on the frame a ready weapon clears its Target and finds
  none, the tower still turns to the old one first (TURNBEFORECLEAR; a throw starting then turns to its new one), and a
  release after that clear does not turn (RELEASECLEARED). get_SuctionCentre (@0x18102b210 -> @0x182ac17c0) reads that
  sim rotation (TransformBehavior.rotation), so the Bloonscrapper's held bloons follow it. 79 sets: 13960 -> 13986/17018,
  nothing newly differs; newly match scrapper_500_t42/t44/t46, scrapper_502_* / scrapper_520_* (t17-t46), scrapper_501,
  scrapper_510, scrapper_002_t20, scrapper_500_mk*, cmb0419, cmb0434, cmb1964, cmb3019.
- P-RETARGETCLEAR (2026-12-17, VERIFIED-DECOMP, supersedes P-SCRAPTURN; RRBTD6_NO_RETARGETCLEAR falls back to it):
  a weapon keeps its Target with no filter (Attack.HasValidTarget @0x1810d80f0) until it is ready; then the Target is
  cleared (per-weapon tgt_cleared, Weapon.Process @0x180f41f80 -> ClearTarget @0x1810d5a80 + FindTarget @0x1810d6030)
  and FilterOfftrack applies only in that FindTarget. Same results as P-SCRAPTURN on all 76 check sets (nothing newly
  differs or matches), so it keeps cmb0052's +1 with the decomp mechanism.
- P-BLASTSLOWLIFE (2026-12-17, HYPOTHESIS with decomp facts): the Blastapopoulos RangeReductionZone's RangeMutator
  (RangeReductionZoneModel.RangeMutator.Mutate 58.2 @0x1814e1290) changes only the first TravelStraitModel's lifespan
  through set_Lifespan (@0x1815502e0: lifespan and lifespanFrames, not virtual); a TravelStraitSlowdownModel's
  maxDistance is set only in its Clone (@0x181550320), so the clone no longer shortens a slowdown shot's maxDistance by
  the boss's rangeMultiplier (-0.08). gaps_boss/blastapopoulos_sky_500 (rt 199: the 5-0-0's shot 557 flies past 82.5)
  now matches; gaps_boss 332 -> 333/594, nothing newly differs over the 76 check sets. Open: why the village's range
  mutator does reach maxDistance (sky_205_village_r102). `RRBTD6_NO_BLASTSLOWLIFE`.
- P-GROWBLOCKKEPT (2026-12-17, VERIFIED-DECOMP + recording; RRBTD6_NO_GROWBLOCKKEPT): a Grow Blocker's GrowBlock is a
  mutator (AddBehaviorToBloonInZone.TestBehavior @0x180ce36d0 -> Bloon.AddMutator, time -1). SpawnChildren.CreatedChildren
  (@0x181027440) gives every NEW child the parent's mutators (Bloon.CopyMutatorsFromBloon), and the zone adds its own
  too; on leaving, the zone removes only its own, so the copied one blocks growth for good. The first child is the
  parent object (its mutators as they were). types_buff_t62/ace_000_v020_t62: Rainbow 5589 degrades in the zone, its
  new Zebra 5737 shows two GrowBlocks, one after leaving (rt 2593), never regrows; 5589 itself loses its one and
  regrows at 2762. Re-cluster 2026-12-17: 87 types_buff_t62 recordings first diverge at rt 2700-2799. Gain: types_buff_t62
  112 -> 198/258, types_t42 +2, types_t62 +2; nothing newly differs (76 check sets + village_old).
- P-RECNOPROJ (2026-12-17, harness; RRBTD6_NO_RECNOPROJ): a recording with no "# seed" header (an old recorder:
  _complex/ability_heli_040 has only F/L/B lines while its cash rises from pops) compares no projectile positions when
  it has no P line and no throws when it has no W line. The seed gate keeps current recordings (a Village: no W/P)
  strict. Gain: _complex 48 -> 54/159, _place 13 -> 27/30 (+20: farms, place_*); nothing newly differs (the 76 check
  sets; only heli_old/spike_old there lack the seed). The other no-P recordings now show their real first difference.
- P-PATROLDEFAULT (2026-12-17, VERIFIED-DECOMP 58.2; RRBTD6_NO_PATROLDEFAULT): PatrolPointsSetting.SetDefaultPath
  @0x181100a60 without lockToInsideTowerRange (Bloonscrapper x-x-4/5) sets (worldXMin + worldWidth / 3, 0) and
  (worldXMax - worldWidth / 3, 0) (constant @0x1843efd90 = 3.0, read from GameAssembly): (-50, 0) / (50, 0); the
  clone left (0, 0). Gain: scrapper_005_patrol matches (_patrol 0 -> 1/3); scrapper_004_patrol's first difference
  moves rt 25 -> 789 (bloon positions, as plain scrapper_004 at rt 546); scrapper_003_patrol differs at rt 3071 like
  plain scrapper_003 (both the Bloonscrapper cluster, not patrol). Nothing newly differs (scrapper, _scrapper_582).
- Lead ruled out for now (2026-12-17, 45 min): Alchemist pool throws in combos (22 recordings, pierce game 5 clone 15).
  more_combo3/cmb1700_alch_ice (only the 0-1-4 placed, at 112,-2): the potion to a track point (86.03,-31.64) from
  (106.50,-14.81) lands at rt 13 in the game, 14 in the clone (eased fractions .281/.516/.705/.847/.943/.992 vs
  .255/.472/.652/.795/.900/.968/.998), so timeToTake is ~11% longer in the clone; the pierce diff is the pool forming a
  frame later. alch_004 (same throw kind) matches. Not z (dz 5 is 2%). Next: the throw's ArriveAtTarget time/altSpeed
  for this tier and what makes it 7 frames.
- P-PATROL (2026-12-17, VERIFIED-DECOMP 58.2; RRBTD6_NO_PATROL): Bloonscrapper x-x-3+ "Patrol Points" target type
  (PatrolPointsSettingModel in the main attack, between Close and Strong). Two points (patrolPoints Vector2[2], (0, 0)
  until set). SelectMultiPointInput.IsPositionValid @0x180e0e7f0 with GetTargetTypeCustomInputData @0x181100370: each
  point within the tower model's range when lockToInsideTowerRange (003/004), anywhere on 005 (radius -1);
  ApplyTargetTypeData @0x1810fff30 sets both, needsTargets = false. OnSwitchedTo @0x1811006f0 -> SetDefaultPath
  @0x181100a60: while needsTargets and locked, (x - range, y) / (x + range, y), GetPointWithinMap. HoverMovement:
  Process @0x18105ced0 takes GetPatrolPosition @0x18105c3f0 (pathIndex +0xb0, switch within pointSwitchDistance,
  2D Vector3Boxed.DistanceSquared @0x181285ee0), ApplyMovement skips the stayInTowerRange pull. The attacks take
  First (PathSupplier.GetTargets, as the Ace patterns). Data: hover.patrol (build_game_data.py / patch_hover.py).
  No recording yet: tools/mod/scenarios/scrapper_00{3,4,5}_patrol.json (target id "PatrolPoints" INFERRED).
- P-SLOWMUTATETAGS (2026-12-18, VERIFIED-DECOMP SlowMutator.Mutate 58.0 @0x18154c560: BloonModel.HasTag on the model
  being mutated, param_3; Mutable.ApplyMutation re-runs it on each model the mutator goes on): a slow's
  SlowModifierForTagModels (prevent / reset / multiplier) are tested against each bloon model the mutator sits on, not
  only the bloon hit. The clone fixed the multiplier at Collide on the hit bloon, so a Mortar 4-2-0 Shockwave
  (prevent for Black / Zebra) that popped a Black left its Pinks with a x1 "Stun:Shockwave" (update58
  mp_quad_mortar rt 880: the in-place Pink moved 1.823 on, the game's stays at 205.39). Clone: `EffectKind::Slow.tm`
  (SlowTagMods: base multiplier, id, modifiers; only plain slows without mult_by_class / by_class / MaimBad) and
  `slow_tag_mult` in child_effects. update58 905 -> 926/1179 (21 mp_*_mortar + lg_45), none newly differ; mortar 25/27,
  glue 34/34, ice 26/26, bad 91/113, types_t17 377/387, types_t62 235/288, gaps_boss 333/594 unchanged.
  `RRBTD6_NO_SLOWMUTATETAGS`.
- P-AIRATTACH / P-PMONTHEMOVE (2026-12-18). P-PMONTHEMOVE VERIFIED-DECOMP PathMovement.TowerRepositioned 58.2
  @0x1810a69e0 (Tower.towerRepositioned, fired by MoveTower / PositionTower with !updateThrowCache): going on the
  move it stores the moved tower position as beforeOnTheMovePos; coming off, onPath and onTheMove go false;
  PathMovement.Process @0x1810a57a0 lays the path from beforeOnTheMovePos while on the move. HYPOTHESIS P-AIRATTACH
  (the copy is decomp: AirUnit.Attatched @0x18100c7d0 -> TransformBehavior.Set @0x181378d10 copies position and
  rotation; Map.MoveArea / RotateArea move only towers and grounded air units, TryToGroundAirUnit is save-load /
  Rosalia only): a PathMovement plane not yet moved (or made this frame) takes its tower's spot / rotation when an
  area carries the tower, i.e. its Attatched copy comes after the first-frame platform move. Recording
  update58/rt_0026 (Ace on Sanctuary's platform, 20 -> 19.97561): radial darts at rt 1 and the plane at rt 2
  (19.981697) now match, first diff rt 4 (another tower); rt_0030 rt 1 -> 2. map_logic.rs air_follow_unattached /
  pm_tower_repositioned, AirUnit.pm_otm / pm_otm_pos. Counts unchanged (update58 926/1179, ace 26/26, _place 27/30,
  chinook 199/217, more_combo0-7, mkt_military 234/256, more_mk 587/708, _complex 54/159), none newly differ.
  Open: lg_29 / rt_0017 / rt_0044 rt 1 (a Heli / non-pattern air unit on a moved area, HeliMovement not covered).
- P-FALLTERRAIN (2026-12-18). VERIFIED-DECOMP FallToGround.SetStartPosition 58.2 @0x180fe2d00: groundHeight =
  Map.GetTerrainHeight(start, true, false) (@0x18129aa70 -> GetAreaAtPoint @0x18129cc90: first active area holding the
  point, type 5 skipped, isInputBlocking skipped with the true) + groundOffset + 2; speed = (z - (offset + 2)) /
  timeToTake (no terrain). FallToGround.Process @0x180fe2c20: z - speed/60 <= groundHeight -> Expire (expireOnContact)
  or land there. The clone used 0 for the terrain, so an Ace Exploding Pineapple over a raised area burst at its 2 s
  Age instead of on the area: update58 rt_0015 (area 24 / 25, game bursts at z 26.80 / 28.87), lg_91 (50: 53.67),
  lg_93 (8: 10.27), rt_0016 (34.65: 37.13); the recorder's Expire-from-ProcessRootObject stack was this, not the Age.
  Only MonkeyAce models use FallToGround. rt_0015 first diff rt 399 -> 836 (Bucc grapple), lg_91 265 -> 302.
  Counts unchanged (update58 926/1179, ace 26/26), none newly differ. Area.is_input_blocking added (data.rs).
  game.rs fall setup / terrain_height. `RRBTD6_NO_FALLTERRAIN`.
  `RRBTD6_NO_AIRATTACH`, `RRBTD6_NO_PMONTHEMOVE`.
- P-OCAIRRESET (2026-12-18; VERIFIED-DECOMP up to the model update, the re-pick from recordings): the expiry
  (Mutable.ProcessMute @0x181276ef0, below) and AddMutator both end in Mutable.ApplyMutation (@0x1812758b0), which
  calls UpdatedModel (vtable +0x278, slot 20) -> Tower.UpdatedModel (@0x180d17cb0) -> AirUnit.UpdatedModel
  (@0x18100d5b0: Entity.AddBehaviorsOrUpdateModels; PathMovement.UpdatedModel @0x1810a6a90 only stores the
  model). That the plane then re-picks its supplier (PathMovement.Process @0x1810a57a0 -> SetupPathSuppliers
  @0x1810a6570 -> FindCurrSupplier) with a catch-up step is the upgrade rule (recording ace_upgrades_r30 rt 201),
  confirmed here by oc_ace_000 rt 2760 (on) and 6359 (off). RRBTD6_NO_OCAIRRESET.
- P-OCROUNDTIME (2026-12-18, VERIFIED-DECOMP): Overclock.Activate (@0x18117e390) adds its mutator through the
  virtual AddMutator with useRoundTime = 1 (Mutable.AddMutator @0x181275420 stores it at TimedMutator +0x1d).
  Mutable.ProcessMute (@0x181276ef0, RemoveExpiredMutators inlined) counts such a mutator down only while
  roundTime > lastRoundTimeElapsed (+0x78), so frames the round clock holds aren't counted (oc_ace_000 /
  oc_ace_500: 3599 / 1799 roundTime frames, F 2764 -> 6367 / 4566). RRBTD6_NO_OCROUNDTIME.
- P-OCLASTTICK (2026-12-18, VERIFIED-DECOMP order): Mutable's ctor (@0x181277a80) makes a ProcessDelegate from
  ProcessMute (MethodInfo slot _DAT_185718508; ProcessMute(int) is Mutable's only method with ProcessDelegate's
  (int elapsed) signature) and adds it to the object's own processInternal first (base ctor). RootObject.Create
  (@0x181280bb0) / add_process (@0x181281750) append each RootObject once (processAdded) to Simulation.process,
  a LockList, and Simulation.Simulate (@0x180bf99d0) runs ProcessRootObject (@0x181280dc0) over it in that
  order. So a tower's mutator comes off in its own entry, before anything made after it (its weapons, its
  projectiles) acts that frame (oc_dartling_500: W rateFrames 7 -> 12 at rt 4559, no throw at lastEmission
  4552 + 7; druid W 40 -> 66 at 6359). The clone takes buffs at the frame's start, so they drop the boost on its
  last tick (1 left). RRBTD6_NO_OCLASTTICK.
  With the three: oc_ace_000/500, ub_ace_000/005, oc_sub_ace_flying, oc_dartling_000, ub_dartling_000/005,
  oc_boomerang_500, oc_sub_dartling_aim, ub_sniper_005 newly MATCH.
- P-OCREFRESHTICK (2026-12-18, VERIFIED-DECOMP order, as P-OCLASTTICK: the tower's RootObject, with ProcessMute,
  runs before its later-made projectiles'): the clone's projectiles act before the towers' countdown, so on the
  tick an Overclock comes off (Mutable.ProcessMute @0x181276ef0 -> ApplyMutation) RefreshPierce's GetTotalRateModifier factor (@0x180c0ef90)
  leaves the boost out (oc_sub_druid_vines: the 0-3-0 vine's 0.3 s refresh, 10 frames boosted, comes 6349 ->
  6367, unboosted at rt 6359; DBGVINE trace: the clone's check at 6359 ran with 1 frame of boost left).
  oc_sub_druid_vines MATCH again. RRBTD6_NO_OCREFRESHTICK.
- **Pro Powers batch (2026-12-19), powers_pro 12/23 -> 16/23 (pro_lakepro_path0 now bloons / state / weapons equal, OPEN a last-bit dart position at rt 1364, 54.241985 vs 54.24199):**
  P-KEPTABILORDER (RRBTD6_NO_KEPTABILORDER): Tower.UpdatedModel keeps behaviours by model name and appends
  new ones, so an ability kept through an upgrade lists its ActivateAttack weapons before an Attack the upgrade
  adds (Tower.abil_order; pro_beacon_path1: Beacon of Legends' dart Attack is weapon 1). P-ABILNEWWEAPON
  (RRBTD6_NO_ABILNEWWEAPON; bookkeeping): an ability's ActivateAttack Attacks exist from Initialise
  (@0x18112a410), so a start-cooldown weapon an upgrade adds shows lastEmission = the upgrade's roundTime
  (pro_beacon_path0 1399 / 2799); the harness also lists towers with only such marks. P-ZONEBEFOREMOVE
  (RRBTD6_NO_ZONEBEFOREMOVE): a CollectCashZone tower older than a flying banana acts on it before the
  banana's Process moves it (bfp_zones_overlap rt 3; fixes bfp_farmer_tw / bfp_pro_edges). P-AREARANGELIFE
  (RRBTD6_NO_AREARANGELIFE): MakeshiftArea range Mutate (@0x18107af30) also scales the first TravelStrait
  lifespan (pro_lakepro_*: pool Dart Monkeys' darts 12 frames, not 15).
  Follow-up: P-RANDBASIC100 (RRBTD6_NO_RANDBASIC100): RandomPositionBasic.<GetTargets>d__4.MoveNext (58.2
  @0x18111e710) tries 100 points, not 1000 (bfp_zones_overlap MATCH: the 0-0-5's 200 draws a frame).
  P-BANANAANYWEAPON (RRBTD6_NO_BANANAANYWEAPON): every per-round weapon of the attack coming due draws its
  own random point (Weapon.Process @0x180f52080 -> Attack.FindTarget), the first weapon's kept point only
  for its own banana (bfp_pro_camo MATCH: the CamoBananaWeapon at 1 + 315 / 2 = 159). P-PEELNOFIND
  (RRBTD6_NO_PEELNOFIND): Weapon.Process returns before FindTarget while a weapon behaviour's filter refuses
  (BananaPeelLimitProjectile), so a held peel attack draws no track point; its point list is still made
  (bfp_pro_top: the 23-point shuffle at the upgrade, no draws 36-45).
  OPEN: bfp_pro_top from rt 2404 (Robo Farmer upgrade at 2400, a projectile 0.76 off near the Pro);
  bfp_pro_bureau from rt 485 (a stationary projectile made at a different spot near the Pro, cash -20 at 548);
  pro_lakepro_path0/1/2 only a last-bit dart spawn x at rt 1364 (54.241985 vs 54.24199, eject offset rounding).

# Ninja

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Ninja notes (2026-11-01)

All 34 ninja recordings re-recorded with `# seed` (pending/ninja). Committed:
- TargetTrack (Caltrops; Spike Factory's plain Track mode): `supplied_track_point` = visible
  in-range segment points sorted by squared distance from the tower (stable), forward
  Fisher-Yates with syncedRandom (Next(i, n)), then each throw takes the next point plus a
  two-draw offset (VERIFIED by recording ninja_002: the game's -134.1, -99.1, -113.1, -92.1,
  -106.1 sequence and offsets match exactly).
- TrackTarget's look clock starts when the shot is made; a shot thrown with a target doesn't
  look on its first frame (ninja_002: a shuriken keeps a Black behind the entrance trees).
Committed: Sabotage's SlowMinusAbilityDurationModel exported as a
slow (`minus_age`: lifespan less the projectile's age); ninja_040 first bloon diff 121 -> 2504.
Committed: Wind (Distraction) chance and distance now use the
synced RNG (Wind.Collide @0xcf7fd0, MoveWithWind.Attatched @0xffec70). ninja_040 2504 -> 2682,
ninja_010 240 -> 402. Still to port (decompiled, see those addresses): Wind.Collide skips (no
draw) a bloon already in wind (Bloon +0x224 windCount, held by MoveWithWind until it reaches its
new track spot; MoveWithWind.Process @0xffeeb0 moves its position toward it at the bloon's
speedFrames x a constant x speedMultiplier), not IsBloonValidForPushback (@0xfb4240: on the map,
not behind spawnDist - radius x k), with tagFilter / Moab / boss tags; the clone teleports.
ninja_010 rt 402: the game rolls no wind on a Yellow the clone pushes back.
Uncommitted until the regression passes: MoveWithWind carry ported (Bloon::wind: no track move
while carried, straight at its track spot at speedFrames x speedMultiplier, ends within 3 x
speedFrames), Wind.Collide's skips (already carried, not valid for pushback, tagFilter), the
bloon looked up by id after the hit. OPEN (ninja_010): the clone's wind rolls are the seed's raw
NextDouble sequence from draw 0 (draw 13 = 0.0919 gives a wind at rt 402), but the game's first
wind is at rt 927 and draws 13 and 14 are both <= 0.15, so the game makes extra synced draws
(or skips rolls) before rt 402 that the clone doesn't. Find what else uses syncedRandom for a
0-1-0 Ninja (decompile Wind.Collide's caller order, other projectile behaviours).
Distraction wind DONE (ninja_010 MATCHES; regression held: ninja 7, others unchanged): carry with
`wind` / `wind_new` (holds still the frame it's attached, the first child inherits it with the
parent's place), validity = alive (hp > 0), not carried, on the map, not behind spawnDist - r x
1.25, not within 10 past the first on-map segment's centre, tagFilter; Wind runs after the
DamageModel. SimRecorder now logs every syncedRandom draw as `R d <value>` lines (before the
frame's F line): compare with the clone's draws to find RNG mismatches in minutes. Only
ninja_010 has R lines so far; re-record a tower (with the new recorder, installed) to get them.
ninja_002 MATCHES: Seeking Shuriken is TrackTargetWithinTimeModel (timeInFrames 3.48): the
clamped turn / (timeInFrames / elapsed), clamped again (@0xcf3560); caltrops (ArriveAtTarget,
filterCollisionWhileMoving) set canCollideWithBloons in the Process that arrives, after that
frame's collisions, so they hit from the next frame. Ninja 9/34. Re-recording (with R lines) was
paused: the PC ran out of commit memory (Ghidra/java can't start, one game launch crashed); only
ninja_000_close and ninja_010 are new. Also done: Shinobi Tactics' pierce (MutatorTower.Mutate
@0xd92090: + (1 - multiplier) x the original pierce per stack, `Buff.pierce_pct`); CollideBloon
exhausts once pierce < 1 (a 0.16 rest is spent); RandomAngleOffset (@0xc8fe40) turns each shot by
a synced draw after the eject point. Ninja 12/34. OPEN: with Shinobi, about 1 shot in 6 is made
with +1 pierce (3.16, ninja_030/040: irregular, not the target, not Wind.Initialise): likely a
synced roll; needs a recording with R lines. ("weapon 1 first throw 120 vs 134" in 040/050/250
is only units: the game's frame count, rt + 14.) TrackTarget's new-target pick takes, on the
nearest segment, the valid bloon first in Path.bloonsList order (path_rank), not storage order:
ninja_502/502_close MATCH, wizard 21 -> 26, sub 14 -> 16.
Wind, more (ninja_020 MATCHES, R lines now in pending ninja_020/030/040): no roll after an immune
hit (Leads); the hit's other children take the MoveWithWind mutator, each with its own distance
draw (a third synced draw that frame), clamped the same; a carried bloon stays filed on the
segment it was blown from (`wind_seg`: towers in range still target it); a carried child's
first-Process `fresh` is used up. RRBTD6_RNG_LOG=1 with `--one` prints the clone's draws;
compare them to the R lines (scratch script: pair R lines by the next F's rt, find the first
draw whose rt differs). Ninja 16/34.
OPEN, Shinobi +1 pierce (030/040): some throws are made with 3.16 instead of 2.16, every 6-8
throws in a run (030: rt 223, 427, 631, 869, 2649, 2853 ...), no synced draw at the throw, not
the target, eject point, rotation, missed frames (W rate 34, missed 0) or pooled leftovers.
AlternateProjectile counts per weapon (GetAnimation @0xc690c0: count + 1, back to 1 past interval,
alternate at count == interval): Flash Bomb every 2nd throw of that weapon. Slow.Collide (@0xcde360) with
matchLayersWithDamage: layers + (int) the projectile's damage (Flash Bomb's stun 1 + 3 = 4).
Grow (@0xff1b70): on its first Process on a model with overrideChildWithColor (White, Purple:
Pink; Lead: Black) the bloon keeps (child colour, parent colour) and every child copies them; a
bloon whose base has the child colour grows into growToId with its colour swapped (a White's
Pinks grow back into Whites). A White a hit passes straight through never sets them (dart_400).
ninja_003 MATCHES. Then ninja_004/005 MATCH: EmitOnTime (Sticky Bomb splash) waits a frame
like a new DoT, fires from where its bloon is after the move, with that bloon in its
collidedWith; bloon states match mutators whose id contains the state (GetMutatorsByKey
@0xf36040: "StickyBomb" = StickyBombSplash); P-LIFEFRAMES mutator lifespans truncated to whole
frames. TrackTarget's seek-angle and line checks take a bloon newer than the projectile at its
previous spot (ninja_502_last/strong). Ninja 22/34.
Wind, more (320/420_* re-recorded with R lines; 420_strong MATCHES): MoveWithWind.Attatched
(@0xffec70) adds offTrackCount and takes the distance off distanceTraveled at once (clamped);
OnDestroy (@0xffee80) takes the count off. A carried bloon is rolled for again only when the hit
pops it into more children (its behaviours are remade); every child of a carried bloon copies the
wind (no draw) from the parent's spot and distance; IsBloonValidForPushback's behind test is
strict (<). OPEN (ninja_320 rt 3150 / 3176, 420_close 3286, 420_last 3019): the game rolls for a
carried White at distanceTraveled 173.6, which the clone's "entering" rule (first on-map segment
centre + 10 = 195.5) rejects; that rule came from ninja_010 rt 15 (no roll on a Black at 186.7,
x -146), which the game's Map.IsPointOnMap may explain instead: decompile it and compare with
`on_map`. Ninja 23/34.
Shinobi + Caltrops (032/052/025/050/250/520 re-recorded with R lines; the scratch draw compare must
read every R kind: `R r lo hi res` is Next(lo,hi) = (int)(d x (hi - lo)) + lo): Shinobi's pierce
share comes from the first projectile in the tower with the same id (the caltrops get 8% of the
shuriken's 2: `shinobi_base`); support mutators reach a tower from the frame after it is placed
(its rt 1 Caltrops 6 pierce); a model change (support set) remakes the TrackTargetSupplier points
on the attack's next Process, firing or not, and the cursor carries on (P-TRACKCURSOR).
The +1 pierce SOLVED: Weapon.fractionalPierce (as EmitOnDamage.Collide @0xcbb8c0) adds up each
shot's pierce - (int)pierce; at 1 that shot gets +1 (Shinobi's 0.16: every 6-7 throws). Between-
rounds weapons (Sabotage) keep lastEmission on sim_elapsed (P-SIMTIME). Ninja 27/34. An ability's
temp support reaches towers from the frame after activation and leaves a frame after it expires;
the TrackTargetSupplier points use the tower's range at the time (ninja_052). Ninja 28/34. Left:
Wind model SOLVED (supersedes the guesses above): a bloon the wind carries (offTrackCount, from
Attatched at once) is never rolled for; the success's hit children take the mutator, each with its
own Attatched draw; and every NEW object a carried bloon's pop makes copies the mutator
(CopyMutatorsFromBloon @0xfb0f40 -> Mutable.CopyMutatorsFrom @0xf35ac0: AddMutator, ApplyMutation),
so it gets its own Attatched: a distance draw and push from the parent's spot and distance (the
first child, the parent object, keeps its wind, no draw). The entering rule stands. ninja_320 and
420_close MATCH. Ninja 30/34. A carried bloon that degrades is filed on its path again at its
distanceTraveled then (no longer targeted from the segment it was blown off: 420_last MATCHES).
Ninja 31/34. The success's child draws go once per object (a child taken further is listed again);
P-SEEKOFFTRACK: TrackTarget doesn't take a carried bloon as a new target (032 MATCHES). Ninja 32/34.
NINJA DONE, 34/34: Path.Process (@0xf6fe60) files on its segments only the bloons with
offTrackCount 0, so a carried bloon is on no segment; Targetting.GetTargets (@0xffa980) takes the
off-track ones after the segments' targets (P-OFFTRACKRANGE: within range + radius;
P-OFFTRACKORDER: newest factory object first). (The wind_seg filing above now only matters for
seek / closest, which skip carried bloons anyway.)

### FIXED map_geared_spike_204_mk (0.714, HYPOTHESIS P-THROWCACHEPOS; not a platform split)
- At a gear turn's end (logic_throw_cache) the supplier's centre is the tower's spot now (its stored args.0 was
  from the last on-the-move pick, rt 1096, 18 units back: 3 points instead of 8), and GeneratePoints runs at once
  as well as at the next Process (the game's two 8-point shuffles, 1158 and 1159). MATCH; full Mac set +1, no
  losses. RRBTD6_NO_THROWCACHEPOS. The analysis that led there:
- Spike 290 thrown at 1198 lands elsewhere because the synced stream is shifted, not because of the aim maths. The
  game's TrackTargetSupplier shuffles (R r lines) come at 1070 (Next(1)), 1095 (3), 1099 (3), 1158 (8 x Next(8)) and
  1159 (8 more). The clone (RNG log; its round_clock labels run one later) shuffles 1, 3, 3 at 1071 / 1096 / 1100,
  then only its 3 points again at 1160, and DBGSUP shows its list stuck at 3 points (around (-110, -15)) from 1096 on.
  So the clone misses the game's 1158 regeneration and has 3 points where the game has 8. The factory sits on gear
  area 0 (ATE moves every frame, OM 0 throughout); gear area 2 ends a turn at 1159 (its first point reaches x 0).
  TRIED: refreshing every tower's points at any spin's end (not only towers on that area): no change. Next: the
  clone's tower spot on the gear at 1158 vs ATE (-86.70, 27.32), its in-range segments there, and what remakes the
  points at 1158 (the non-MK recording reshuffles 10 points every 26 frames from rt 26; this one has none before 1070:
  mode Standard vs Clicks, and the factory's MK rate 1.6975).
- FIXED (0.718, HYPOTHESIS P-RETREATQUIET: a ComancheDefence mini on its Retreat takes no repulsion and doesn't
  attack; full Mac set +2: map_rake_heli_204_mk, lives/helipilot_004_mk, no losses). Was: OPEN
  map_rake_heli_204_mk (mk_maptowers): first diff 2253 (planes). That frame the game's off-map heli 3914
  (at (200, 43.39), a BallisticMissile attack) is gone, the Comanches 645 / 1658 drop their group offsets (+-15 -> 0)
  and start moving (645: velocity (-5.738, 4.386)). The clone's 645 (DBGHELI index 1) gets repulsion from "near
  [1, 232]" (total 380, sum (0.002, 33.66)), y velocity 7.557: a heli at index 232 the game doesn't have then (made
  or removed a frame apart). Caveat: this run's cursor is active and MOVES (IN lines rt 2-1026, 3293-3336), so the
  user may have touched it; the clone replays IN lines, so it stays comparable.
  SAME KIND: lives/helipilot_004_mk rt 2483 (cursor active and still at (71.43, 1.48) all run). The Comanches 655 /
  1029, held at the Heli 420's +-15 group offsets, drop them to 0 and start moving. Their velocities differ from the
  game's by exactly the clone's repulsion from 420 (DBGHELI HELIR: near [420], sum (0.009, +-15.0), total 216.6; game y
  -6.238 / +1.022, clone -2.628 / -2.589): in the game 420 is NOT in their heliPositionsInRepulseRange then. Their
  lists date from their last moves (into formation, 15 from 420). TRIED (Mac copy): symmetric HeliEnter / HeliExit
  (a heli's move also updates the others' lists): no change here, rake_heli worse from rt 599. Next: what the game's
  list holds for a heli that sat in a group offset (cleared while grouped? range 15 exactly?).
  (2026-11-30) Range is 30 (otherHeliRepulsionRange, every model), so 15 is well inside. 655 is made at rt 511 198
  away, enters 420's range at 636 by its own move, stays inside till 2526; 420 never moves (the cursor is still). So
  under the clone's rule (a heli's check after its own move lists the others inside) 655 lists 420 from 636, and
  the game evidently doesn't. TRIED: the swapped rule (a mover adds itself to the others' lists): no fix, heli
  27 -> 24. Next idea: membership cleared while a heli follows the touch with a group offset (FollowTouchSetting /
  HeliGroupOffset.Update), i.e. grouped helis don't repel; check heli_005's Comanches (grouped, yet listing the Heli).
  Also: at 2483 the clone's destinations for the two Comanches jump far off the map ((-35.0, -166) and (-200, 25.3),
  DBGHELI HELI), so they're likely LEAVING (Comanche Defense's mini-Comanches timing out, flying off to despawn by
  2526+). A leaving heli may skip repulsion (or be dropped from / drop its lists): find Comanche Defense's leave
  behaviour (the sub's model, its HeliMovement custom target on expiry) before changing the repulsion rule.
- FIXED (0.716, HYPOTHESIS P-PSIENDHOLD: the bloon stays put the frame its hold ends, one frame only, so the queued
  OnDestroy damage lands first; full Mac set +1, no losses) map_protecttheyacht_psi_l10_r40 (cash 5 short from 2056). A Pink (game 1844,
  clone 257) held by Psi at dist 473.6, at the exit, health 1. Its hold ends in frame 2056 in both. In the game
  PsiBloonBehavior.OnDestroy's Bloon.Damage pops it (HB 1844 destroyed, +5 cash) and Destructive Resonance hits it at
  health 0. In the clone the end only queues that damage (`dots`, "Psi"), the released Pink moves and LEAKS
  (removed through the leak path, no cash), and the dot finds no bloon. Fix direction: apply the Psi OnDestroy damage
  inside tick_bloon_effects, before the move. TRIED (reverted): keeping the bloon held to the end of that frame
  (psi = now + 1): a bloon survives from rt 1153, much worse. Also patspond_psi rt 2257 / polyphemus_psi rt 2663 are
  the 0-health re-hit pierce family (handed to the co-op session).
- FIXED (0.717, HYPOTHESIS P-POPKEEPROT; the SR probe pending/probe_sr/etienne_l18_r80_sr showed it): the first
  child of a pop is the parent object and keeps the parent's rotation (Zomg 565 284.48 -> its Bfb 285.06 -> 285.60);
  the clone set it to the path heading (291.7), so the family offsets (kind_rot) were off. Full Mac set: etienne_l18
  MATCH, no losses; the ordering theories below (P-POPROT / P-FRESHROT / AOE) were red herrings. Was: OPEN
  etienne_l18_r80 (hero_levels, one state frame): projectile 9694 (pierce 9, z 254, heading -175 deg) hits Bfbs
  565 and 9711 in frame 3087 in the game (565 first). The clone hits 9711 (clone 17) at 3086, from (-42.10, 54.40)
  against its pre-move spot (-31.45, 74.1), 22.3 away, then 565 at 3087. So the clone's Bfb circles reach about 3
  further that frame. Suspect the shared CollisionGroupData offset (mrot / kind_rot): 565 is on the corner (y -72.9,
  turning), 9711 / 9720 straight on y -74.1. CONFIRMED (DBGKR, Mac copy): the Zomg 565 pops during 3085 into 565 +
  9702 / 9711 / 9720; at 3085 only 565 (turning) moves and writes kind_rot (291.72); the three children are `fresh`
  (no move, no SetRotation) until 3086, so the 3086 collision uses 291.72 and reaches 9711 early. TRIED: a MOAB-class
  pop child writing kind_rot (its path rot, cseq) as it is made (P-POPROT, all children or only n > 0): etienne_l18
  MATCH, but brickell_l16-l20, churchill_l20, quincy_l19, ace_205 / super_250_village_r102 lose one Bfb-hit frame
  (brickell_l16 rt 3439: a Bfb at 682 in the clone, 700 in the game). So children do set the family offsets
  sometimes; next: where in the frame each pop happens (collision pass before the moves, or towers after) and
  whether a child's SetRotation takes the parent's rotation or the path's.
  Also TRIED (Mac copy): fresh MOAB-class bloons made this step writing kind_rot in the move loop (their process-list
  turn, no move; P-FRESHROT): etienne_l18 MATCH, brickell_l16 still loses. brickell_l16 is the same shape (Zomg 308
  pops at frame 3438 into 308 / 1720 on the corner and 1729 / 1738 straight), yet at 3439 the game's
  BaseProjectileAOE 1754 (z 120, (-14.80, 65.86)) hits 308 and 1720 but NOT 1729: the game's offsets there are not the
  straight 270. etienne_l18's hitter is a plain BaseProjectile (z 254). Next: whether explosion / AOE collisions read
  the shared offsets differently from plain projectiles (Targetting.CanHitMoab vs CollisionChecker), before any rule.
  TRIED (Mac copy): P-FRESHROT plus explosions (pid with "AOE" / "Explosion") reading a move-only kind_rot: etienne_l18 and
  brickell_l16 both MATCH, but ace_205 / super_250_village_r102, churchill_l20, quincy_l19 lose a MOAB-hit frame with
  plain projectiles (quincy_l19 rt 2895 BaseProjectile 11465, super_250_village rt 1285 Projectile 12725). So the
  projectile type isn't the split either. Parked; a SimRecorder probe of CollisionGroupData's precalculatedOffset per
  frame (or the SR lines: SetRotation on MOAB-class, already recorded in newer recordings) would settle the order. Other open etienne_l11 (rt 2264) / l15 (1380) / l19 (1975) are drone
  (plane) / projectile spot drifts, the known pet movement family.
- OPEN hero_maps2/map_patspond_psi_l10_r40 (1 state frame, pierce 8 vs 7 at rt 2257) and map_polyphemus_psi_l10_r40
  (4 state frames, pierce 1 vs 2 at rt 2663): Psi's DestructiveResonance. The game's first H is on its dead Target (health
  0, pierce unchanged: CollideBloon on a popped bloon costs nothing); then per frame it re-touches bloons with no damage
  and no pierce (H health unchanged, e.g. 2337 / 2360 at 2257: same lineage, collidedWith), paying 1 only for new
  lineages (2337 at 2256, 2370 at 2257) -> 8. The clone pays 415 (2256), 423 and 425 (2257, layers 422 / 424) -> 7: it
  treats one of those as a new lineage where the game's 2360 is not (check 2360's parent and the clone's layer ids
  for children made by the pop that spawned the Resonance; DBGE "DBGAIM hit" on the Mac).
- OPEN hero_levels/churchill_l14_r60 / l15 (positions from rt 1118, a Purple at 3287) and likely l17_r80: the base
  (ChurchillBaseRotation) turns at 0.5/frame; by frame (sim, = F) the clone's pre-move base_rot equals the game's W
  rotation exactly from 256 to 783. At 784 the game stops at 5.6704636 (rests there to 1025) while the clone, latched on
  target 78.62 (base_state.3), takes one more step to 6.17, so every later turn is 0.5 off and the shell's eject point
  ~0.1-0.2 off (rt 1118). Bloons are present at 783/784 (BL lines), so not !any_bloon (TRIED P-BASENOBLOON: it stops
  the clone at 784 but the restart is then a frame late, 1026 vs 1025). Likely: the game re-reads the turret display
  rotation each frame (the turret's AT 1 lost its target around 782), so the turn ends when the display stops leading,
  not at the latched target. Check ChurchillBaseRotation.Process @0x180d07d20 for when it latches / re-reads.
  (later) Process @0x180d07d20 latches rotationTargetAngle (rotateToTarget) and pauses after its step when it reaches
  the target OR BloonManager.GetGlobalBest(pos, 99999, First-ish static TargetType) is null. GetGlobalBest
  (@0x180fca710) is a TryGetValue on a cached best per TargetType key, null when not cached or the cached bloon is
  destroyed (+0x21). So frame 783's pause is a null GetGlobalBest with bloons out. TRIED P-BASEBEST (null when the
  frame-start leader by prev_dist was popped this frame): far worse (l14 bloons from rt 693, l17 from 1148), so the
  cache is refreshed after pops. Next: find who fills that dictionary (BloonManager field +0x18 -> +0x2a0 -> +0x98 ->
  +0x60) and when it is cleared; at 783 maybe nothing was filed for that key (e.g. filled only by towers that asked
  this frame, and the turret stopped asking when its target went).
  (2026-12-01) The cache: PathManager.targets (Map +0x98 -> +0x60), cleared and refilled once a frame by
  PathManager.Process (@0x180f6c720: Path.Process per path, then FindGlobalBest @0x180f6a7d0 merges each path's
  per-key best with the key's comparer); the base's key is TargetType.First (TargetType static +0x18, from the
  .cctor @0x1811b0f80; key = its int + 0 for camo / 0 for the other flag), range 99999 capped to 2000. Process
  turns first and then pauses on a null GetGlobalBest (same order as the clone). In l14 the clone's pre-move angle
  matches the game's W line to frame 784, where the clone's bloon list is already empty but it still turns once
  (5.67 -> 6.17); the game's last turn is frame 783 (5.17 -> 5.67), with 13 Blues still listed (dist 413-426) and its
  leader 1788 popped at 782. TRIED (Mac only, not committed) RRBTD6_BASEBEST2: the frame-start First leader (dist,
  path_rank) cached by id or by factory object `obj`, null when it's gone at the base's step: same as P-BASEBEST
  (l14 693, l17 1148): it pauses at frames 610 / 628 / 636 / 652 where the game's base keeps turning every frame
  (W -68.33 at 636 ... -30.33 at 712). So the cached First isn't the clone's leader there, or the base runs where
  pops this frame don't count yet. Next: find where in Simulation.Simulate PathManager.Process and the towers'
  Process run (which side of the bloons' moves and the collisions), and which bloon Path.Process files as First.
  (later) Simulation.Simulate (@0x180b4e390) runs RootObject.ProcessRootObject over the process list in order, then
  UpdateStagedCash: so PathManager.Process runs where the Map's root object sits in that list (likely first, before
  the bloons move), and the base in Churchill's tower Process (after older bloons' moves, before newer projectiles'
  collisions). Check the Map's place and whether PathManager.Process is called from Map.Process.
- FIXED 0.725 (P-TAKEDOWNWORTH, RRBTD6_NO_TAKEDOWNWORTH) mk_ab/monkeybuccaneer_040_ab_mk (cash 381 vs 762 at rt 404,
  Standard): MoabTakedownModel.increaseMoabBloonWorth is false on some models (the 0-4-0's), true on others (0-5-0); the
  exporter now carries it as takedown.increase and the hook pays cash x mult + add only with it (and not in CHIMPS).
- FIXED 0.726 (P-BREWATTACK, RRBTD6_NO_BREWATTACK) combo_abilities / combo_abilities_mk (ZOMG health 2759 vs 2758 at rt
  243): towers_phase copied the tower's buffs once per turn (`buff`), so after a brew went on one attack's shot the
  refresh (buffs_stale) reached self.buffs but not the later attacks' shots. The acid's last shot is the 0-4-0 Super
  Monkey's main attack (774, 3 damage); its off-hand attack's 786 that frame has 2. `buff` is now re-read at the refresh.
- FIXED 0.727 (P-EFFECTBUFF, RRBTD6_NO_EFFECTBUFF) combo7_lotus / combo7_lotus_mk: an EmitOnTime effect's projectile
  (Master Bomber's StickyBombExplosion, the bomb stuck long before) takes the tower's buffs as it is made: pierce_all
  (rt 1047: 13 = 10 + the berserker brew's 3), damage (rt 1429: 601 on a DDT under berserk alone) and tag mods (acid,
  rt 753), and no longer the throw's acid. +2; combo2_big / _mk first difference 410 -> 1197 / 1213 (DdtFortified
  health 1196 vs 1192 next).
- OPEN mk_combo/combo5_status_mk (ZOMG 538 health 3884 vs 3934 at rt 952): Glue 0-2-5's MoabDamageOnHit DoT. The glob
  ("Projectile", DoT 30 / 60 frames, lifespan 0.95 s) re-applies it every 45 frames ("M add ... before 12 after 57") and
  the beat stays (ticks 880, 940). At 951 its on-contact "Splat" (same id, DoT 50) puts it on ("before 13 after 57") and
  the DoT ticks at 952 (BD lastTick 940 -> 952, TD of tower 449 +50): a fresh DoT ticking at once (triggerImmediate),
  not the old beat. The clone's same-id, different-model path (`Some(x) if Dot`, from boomerang_paragon_r98, where a
  paragon's burn over a 0-0-5 burn KEEPS the old beat) inserts the new one behind / keeps the tick. Find what differs
  (mutator priority slot? the old one replaced vs both kept; Mutable.AddMutator @0x180f34f20) before changing it.
- FIXED 0.728 (P-DECAMOFIRST, RRBTD6_NO_DECAMOFIRST) combo2_big / combo2_big_mk (DdtFortified health 1196 vs 1192 at rt
  1197): a shot that strips camo (RemoveBloonModifiers, decamo) does it before its damage, so its own +Camo
  DamageModifierForTag doesn't count: the 0-2-4 Ninja's flash bomb Explosion (3, +1 village, +4 Camo) takes 4 off a
  DdtFortifiedCamo, a DdtFortified from then. +2, no losses.
- FIXED 0.729 (P-BOUNTYSUB, RRBTD6_NO_BOUNTYSUB) mk_up/druid_paragon_mk (+100 at the round change, rt 2838): the
  paragon's CashPerTowerInRange (base 240, extraCashPerTier for BananaFarm / DruidParagonTree) counts its trees, but the
  clone's trees are sub-towers under the parent's def ("Druid"); they now match by the sub-tower's TowerModel.baseId
  (sub.spec.id). Five tier-0 trees x 20 = 100. +1, no losses.
- DONE (2026-12-01, P-ATENDPIERCE, RRBTD6_NO_ATENDPIERCE): the line's end projectile takes the pierce the line's own
  hits spent (ray 639 hits MOAB 592, 50 -> 49, and its end projectile 648 starts at 49; 667, from a ray that hit
  nothing, at 50); the clone takes it off after the line's instant pass. dartling_400_400_mk MATCH; full Mac
  regression 2343 -> 2344. NOTE: combo_alch_*_dart give different results run to run with the same build (6 or 12
  position frames, sometimes MATCH): something in the clone is nondeterministic there (hash order?).
  (2026-12-01) FOUND: 486 of 3126 pending recordings have no `# seed` line (made before SimRecorder wrote one), and
  the harness left freeplay_seed on Game::new's clock seed, so their synced draws (the Acidic Mixture dip's tower
  pick at rt 1 in combo_alch_*_dart) changed every run. The harness now seeds those with 1: every run is the same
  (full Mac regression 2347 both ways, same DIFF list). Their real seed is unknown, so a seedless recording whose
  result depends on synced draws needs a re-record with a seed to be matched.
- (was) OPEN mk_up/dartling_400_400_mk (state, pierce 49 vs 50 at rt 52): Ray of Doom's ProjectileAtEnd (pierce 50, 4 frames,
  remade every ~11 frames at the ray's end). Tower 1's 648 (PO in the rt-51 block) shows pierce 49 on its FIRST P line
  (rt 52, written before that frame's hits), with no H line before it; its first H (rt 52, Moab 592 166 -> 153) leaves
  48. Tower 2's 658 / 667 start at 50, as did tower 1's earlier 609 (P 50, H -> 49 at rt 40). The clone's starts at 50
  and first hits at rt 53. So one pierce goes in 648's creation frame without a CollideBloon (a collision the H hook
  misses, or a model with 49?). Check which collisions cost pierce without CollideBloon (CollideMap / props), or
  whether the end projectile is made from the ray's Projectile with its spent pierce.
- PARTLY FIXED 0.736 / 0.737 (P-GRAPPLEHOOK, RRBTD6_NO_GRAPPLEHOOK; RRBTD6_NO_GRAPPLEFRESH) mk_up/bucc_paragon_mk: the
  Navarch's Grapple attacks (export `grapple` on the attack) throw a MOAB Takedown Hook from the weapon's eject point
  instead of a projectile, skip a bloon already hooked (visible_spot and the two typed-target filters), and a hook made
  in the towers' phase first moves next frame (MOAB 501 last seen 185, 381 at 186). 1689 -> 642 bloon frames, first
  bloon diff 186 -> 262; bucc_paragon_r40 still matches; no losses. MultiHookManager's hook booking isn't ported (only
  one MOAB-class bloon is out here). Next: the paragon's sub-towers: the game's 935 appears at 183 at (-9, -3.02),
  1014 at 256, 1197 at 345, and the first fires only at 356; the clone's tower 4 is at (-9, 6.98) and fires from 184.
  The sub-towers are BuccaneerParagonPlane, made by attack 6 "Plane Spawner" (rate 1.2125 s, ~73 frames: 183 -> 256;
  345 later, P-PARAGONRATE hold?) whose shot (speed 0, lifespan 0) is a CreateTower projectile from eject
  (0, -10, 3.5). The game's plane stands at y 9 - 12.02 = 10 (ejectY) + 3.5 / tan 60; the clone's at 9 - 2.02, so
  the -10 eject y is lost for this spawner (check the weapon's eject path for a CreateTower shot, the paragon's
  rotation applied to it, or the AirUnit spawn resetting the position). Second: the game's first plane only fires
  from 356 (173 frames after it appears), the clone's from 184 (initial weapon cooldown / AirUnit take-off for a
  BuccaneerParagonPlane).
  CORRECTION (2026-11-30 later, DBGPLANE on a Mac copy): the position is right. The clone's Paragon spawner shots at rt
  182 / 255 / 336 come out at clone (-9, 3.02) = game (-9, -3.02), the game's 935 spot; the 5-0-0's planes made at
  rt 1 / 59 go at the purchase (buy_paragon removes the upgraded tower's subs), as the game's do (only 232 has W
  lines from rt 62). The difference is in which sub-tower fires when: compare's "tower 4: 0 vs 149 throws (clone
  from 184)", "tower 5: game first 242 / clone 257", "tower 6: game 257 / clone 356", "tower 7: game 356 / clone
  none". The game's plane 935 (made 183) targets 983 from 242. So the game has one more sub-tower with a weapon
  that never fires, listed before the planes, and its planes each fire a frame or more after they're made; the
  clone's first plane fires at once (184). Next: list the game's TD / W tower ids in creation order around rt
  180-260 and map them to the clone's towers (what is the game's tower 4?), then the first-shot delay.
  (later) ANSWERED the mapping: game towers in first-seen order are 232 (Paragon), 281, 342 (sacrificed), 386 (the
  5-0-0's plane from rt 2), 600 (its plane from the rt-59 spawner shot: TD only at rt 60, gone with the sacrifice),
  935 (183), 1014 (256), 1197 (345). The clone makes its 600 too (DBGSUB: rt 60 sim 74, before the purchase) but the
  purchase removes it before the frame's dump, so it never shows and every later index is one lower. Aligned: 1014
  and 1197 fire a frame after they're made in both (257 / 356); the real difference is the first plane: the
  game's 935 fires first at 242 (AT target -1 until 242, then 983), the clone's at 184, while the only bloon out is
  MOAB 501 being reeled in (grappled 180, gone 185). Likely the plane doesn't target a grappled bloon
  (GrappleTagMutator). TRIED: skipping hooked bloons in visible_spot / the typed filters for every attack: no
  change, so the plane's targeting goes another way (find the AirUnit / fighter target function for
  BuccaneerParagonPlane). Also the clone's third plane comes at 337, the game's 1197 at 345.

  FIXED 0.742 (P-FPGRAPPLE, RRBTD6_NO_FPGRAPPLE): a grappled bloon (a hook on it) is no one's target, fighter_search's
  pick and every attack's filter alike. bucc_paragon_mk / bucc_paragon_pop: 0 bloon, position and state frames
  differ. Left: compare's weapon line only. The game's plane 600 (rt 60, gone with the purchase) has a tower slot,
  so the game's towers are one index further on (tower 4: 0 throws; 5 = 935, first 242). The clone's own rt-60
  plane is made in step 60 and removed by buy_paragon before step 61, but its index doesn't line up. Check how the
  harness collects clone_ids (towers seen at the frame dump) against the game's W/TD lines for a tower that lives
  one frame.
- FIXED 0.740 (P-POP, RRBTD6_NO_POP) Monkey Knowledge ParagonOfPower: a Paragon's rate x rateMultiplier (0.8333) while
  no non-paragon tower of its base id (any owner) is tier 5 (CheckBuffs @0x180e73ed0, from the co-op session's find).
  mk_sub ace / bomb / boomerang _paragon_pop MATCH (bomb's tier-5 Bomb at 1500 takes it off). Harness: every
  knowledge recording now loads local_extracted/game/mk/<masks>.json (tools/rec/mk_subset.py build <masks>), the
  owner's "full" set ffffffff,3fffffff,3fffff,1fffff,1fff,7fff too: it lacks ParagonOfPower, which game_mk_all.json
  has, so with P-POP 15 *_paragon_mk recordings broke on game_mk_all. RRBTD6_MK_ALL=1 restores the old path.
  Rebuild those files with --force after an exporter change (they are what the harness reads now).
- OPEN mk_rr/desperado_004_mks5 (compare: weapon 0 throw #35 "game 2090 / clone 2091"; first state diff 2131): those
  are lastEmission values, on the weapon's own clock (Weapon.Process reads Simulation +0x38 or +0x30 by the model's
  +0x59 flag), not round time: at rt 2082 lastEmission 2082, and it only shows 2090 at rt 2131. So the game's shot is
  at rt 2131 = 2082 + 49, the rateFrames it recalculated the frame after the 2082 shot (W: 29 at 2082, 49 from 2083;
  the leakDanger rate, P-DANGERLIVE); Weapon.Process fires when lastEmission + rateFrames <= that clock (VERIFIED-
  DECOMP @0x180c50670). The clone (DBGRATE) works the rate out only at a shot (29 at 2082, base 1.2) and fires at
  rt 2132, a frame late: its between-shots rate is 50, or its clock is a frame behind. Next: print the clone's
  rate_frames each frame 2082-2132 (and what recalculates it between shots: CalcRateFrames on danger / model
  change), against the game's 49.
  (later, DBGRF on a Mac copy) The clone's weapon 0 ("Weapon", 1): rate_frames 29 to rt 2083, then 50 from 2084 (the
  buff_rate 0.6 -> 1 change, br at 2083, recalculated at 2084), danger -0.00175 (unchanged since 2049); the game shows
  49 from 2083. So the clone's between-shots recalculation is a frame late (2084 vs 2083) and 1 frame longer. TRIED
  P-DANGERLIVE2 (compute_danger before that recalculation): no change, so not the danger. Next: what ends the 0.6
  buff at 2082/2083 (a knowledge item absent from mks5: QuickHands / BionicAugmentation / DoorGunner?) and
  st.rate()'s other factors at that frame (r for 49 is in (0.800, 0.8167], for 50 in (0.8167, 0.8333]).
  (later) It is Vagrant, not danger: this weapon has leak_danger 0 and vagrant [0.45, 0.09, 0.02, 0.5]; with no
  other tower, 0 bloons in its zone give 50 frames, 1 gives 49 (f32 worked out). DBGVG: at 2080-2082 one bloon is
  in range (39.6-41.4 away, the tower's zone (0, 1)); at 2083 it is gone (popped by the 2082 shot). The buff ends at
  2083 and the clone recalculates with the weapon's own zone_in (st.vagrant_n.1 = zone_in.len()), which is already
  empty; the game counts the zone as last kept, the popped bloon still in it ("bloons destroyed since included",
  recording desperado_002 rt 1570). TRIED P-ZONEFIRST (refresh an attack's zone right after it, before the next
  attack's instant_pass): no change, so the bloon leaves zone_in some other way at 2082. Next: print st.zone_in on
  the 2082 / 2083 frames and find the code that drops a popped bloon from it (or the refresh at 27703 runs after
  the hit), against Zoned<Bloon>.Process keeping destroyed bloons until its next Process.
  (later, DBGZI) The weapon's zone_in is [607] at the 2080 / 2081 refreshes and [] at 2082's (the refresh after the
  weapons, 27703, runs after the 2082 shot has popped 607), so the 2083 recalculation reads 0. TRIED P-ZONEPRE (the
  refresh before the weapons, after the recalculation; the post one off): desperado_004_mks5's throw #35 then
  matches (next diff #36 at 2137), but the desperado set falls to 28/35, so the general order is right as it is.
  Narrower idea: a bloon a shot pops in the tower's own turn stays in its zone until the next refresh (keep ids of
  bloons destroyed after the turn began; the game's list holds destroyed bloons until Zoned.Process runs again).
  TRIED P-ZONEKEEP (the after-weapons refresh also keeps bloons that were in range as the turn began and are gone
  now): desperado_004_mks5's #35 matches (next #36 at 2137), desperado 35/35, mk_t4 74/74, but lives/desperado_003
  breaks (weapon 1 throw #31 a frame late, 2929 vs 2928). Only childless ones: back to the old #35 diff, 003 still
  broken. So 003's frame-2928 case keeps a destroyed bloon out while mks5's keeps one in: compare the two (what
  destroyed it, the shot of which weapon, a pop vs a leak / a child of a popped bloon) before a rule.
- OPEN lives/helipilot_040_mk (2 bloon frames from 3208): projectile 6815 (made in frame 3204, z 256.8, from the
  still Heli 420 at (71.43, 1.48), cursor active there all run) starts ~0.25 deg off the game's. The Heli's rotation
  drifts ~0.0006 a frame (-85.4016 at 3203), then jumps to -85.832 at 3204, the frame it throws (likely a new target
  via RotateToTargetAirUnit). So the eject offset is turned by the rotation before vs after that jump in one of the
  two; thousands of earlier throws match, so it's specific to a turning throw. Check the clone's heli rot at 3203-3204
  and which one Weapon.Emit uses.
  (later) Not the rotation timing: a different TARGET. At 3204 the game's Heli takes Blue 6234 (dist 647.13, carried by
  Downdraft, at (29.16, 4.56), 41.7 from the Heli); the clone takes Black 4776 (dist 664.5, also carried, aim at its
  pre-move (27.29, 4.89), 44.3 away; range 42, so in only by range + radius, P-OFFTRACKRANGE). The off-track pick is the
  first valid one in the grid walk from the shooter, where 6234 (nearer) should come before 4776, so check whether the
  clone's 6234 is off_track / passes the filters at that frame (DBGHR HRF prints only 4776). TRIED: off-track range
  without the radius for wind bloons: no change here.
  FOUND (DBGOFF, Mac copy): both are in the same grid cell from the Heli's query (grid_query_key rank 52; cell_pos
  28.22 / 30.61, the frame-before spots), and the tie goes by place in the cell's list: the clone has 4776 at 0,
  6234 at 1; the game takes 6234, so its bucket list has 6234 first. Both carried by Downdraft (wind), moving -x
  0.73 a frame, 6234 entering that cell more recently. So it is the bucket's insertion / removal order for carried
  bloons (CollisionGrid add / remove as a bloon changes cell). Next: the game's bucket list update rule (append vs
  insert, swap-remove on leaving), e.g. from a BF-style probe of the bucket lists, or the CollisionGrid decomp.
  (later) The clone refills the grid every frame (CollisionGrid.Fill) in the bloon factory's list order (`obj`), so a
  cell's order IS the factory order: the game has 6234's object before 4776's (a pooled slot reused), the clone not.
  That's the Factory<Bloon> pool family (RRBTD6_BFLOG vs BF lines); this recording has no BF lines, so a re-record
  with BF on (or a factory probe) would show where the objects' slots part.
  (probe) pending/probe_bf/helipilot_040_mk_bf (same cursor (71.43, 1.48), BF lines, same rt-3204 DIFF): the game's
  Factory<Bloon> list at 3203 has 4776 at index 2 and 6234 at 18, the clone's (RRBTD6_BFLOG) 79 at 2 and 354 at 18:
  the SAME order, so not the pool. Then the cell: the clone files 4776 by cell_pos 28.22 (its 3202 spot) in 6234's
  cell; a filing by the 3203 spot (27.29) would put 4776 in the next cell out and 6234 first (the game's pick).
  TRIED: wind-carried bloons filed by their current spot (b.pos): much worse (heli 27 -> 23, druid 34 -> 32). So the
  cell boundary near x 28 and these two bloons' filing spots are the open question (grid_cell's offset? the wind
  move's phase for these two?).
- FIXED (0.720, HYPOTHESIS P-MAPNOW: CreateProjectileOnContact.CollideMap's projectile is made in the pass, in the
  shot's turn, not queued to after the pass; full Mac set +3: wizard_040, wizardmonkey_040_mk, wizardmonkey_050_mk, no
  losses; RRBTD6_NO_MAPNOW). The two Explosions were from different Fireballs (1874 meets the map, 1886 the Black).
  Was: OPEN mk_t5/wizardmonkey_050_mk (state only, pierce 14 vs 15 at rt 239): Fireball's on-contact Explosion 1968 (radius
  14, pierce 15, made in frame 238 at (-152.52, -34.91)) hits Pink 1960 in frame 239 in the game (HB 1960 destroyed;
  1960 a copy made in frame 238 from Black 1945, at (-167.67, -22.9), 19.33 from the blast). The clone's twin misses
  it. Either Pink's collision reach is bigger than the clone's (needs >= 5.33 with radius 14), or the game measures
  the copy where its parent was (1945 at (-159.07, -22.9), 13.7 away), as it is filed until the next Fill.
  (later) Pink radius is 8 (14 + 8 = 22 > 19.33), so by distance the clone would hit: it's filtered before that.
  TRIED: meeting a bloon made last frame at its cell_pos: no change. 1945 was popped by Mortar's DoT (M add Dot:Mortar),
  i.e. in its own Process after the move; the copy is probably `unplaced` (out of the grid till it moves:
  desperado_040's rule for a line-shot pop) in the clone, while the game's grid at 239 has it. Check unplaced /
  grid build for children of a DoT pop (popped after the moves).
  CORRECTION (DBGDMG): the clone DOES meet the Pink at 239, with ANOTHER Explosion (clone uid 87, at the Black's spot
  (-159.07, -22.9)), which destroys it first. The game made two Explosions together (PO 1968 emission index 0, at
  Fireball 1874's spot (-152.52, -34.91), z 7; PO 1976 index 1, at the Black, z 20); 1968 goes first and takes the
  Pink (1976 keeps 15). The clone's pair is made / processed the other way round. Find which shot makes 1976 (index 1
  of the same emission, at the bloon, z 20: the Fireball's contact emission with two, or a second on-contact) and
  emit the pair in index order.
  (DBGX trace, Mac copy) In the clone the Fireball (uid 79) in frame 238 both hits the Black (its on-contact
  Explosion, uid 87, at the bloon, made in the collision pass) and goes through the CollideMap path (line ~7408:
  `$contacts`, an Explosion at its prev spot, emitted after the pass: uid 88). So 87 is made and processed before 88;
  the game has the shot-spot one first (1968, index 0) and the bloon one second (1976, index 1). In frame 239, 87
  destroys Pink 430 and 88's candidate list is empty. Fix direction: the map-contact emission for a shot that also
  hit a bloon that frame comes first (or both from one emission, shot spot index 0).
  CollisionChecker.Process (@0x180f31590): per shot CollideBloons, then (if not destroyed, +0x21) CollideCollideables,
  then the MapBlockerGrid query -> CollideMap -> RootObject.Destroy. So the game's Fireball was still alive after its
  Black hit, and the bloon-spot Explosion (index 1) is made AFTER CollideMap's (index 0): i.e. at the shot's
  Destroy / expire, not in the bloon pass. Next: which behaviour makes the bloon-spot Explosion (the clone's P-CONTACT
  `after_damage` contact, line ~7219) and move it to the shot's destroy when it also meets the map that frame.
  PINNED (DBGX XE, Mac copy): the clone's bloon-spot Explosion (uid 87) comes from `spawn_exhausted` (the Fireball's
  exhaust list), the map one (uid 88) from `$contacts`; after the pass `spawn_exhausted` runs before the contacts loop
  (step_native ~33681 vs ~33699), so the exhaust one is first. The game has the map one first (index 0). Tried and
  dropped: reordering the shot's bloon-hit contacts within `$contacts` and an after-damage-kids rule (neither path
  makes it). Fix to try next: for a shot that both exhausted and met the map this pass, emit its map contact before
  its exhaust spawn (or the contacts loop before spawn_exhausted, with a full regression: it reorders every pair).
  TRIED: the whole contacts loop before spawn_exhausted (CONTACTFIRST): no change, so uid 87 isn't made in either
  post-pass batch either. Note the two Explosions come from DIFFERENT Fireballs (clone uid 79 meets the map, uid 80 hits
  the Black; game 1874 / 1886). PARKED: next, log every Explosion creation in frame 238 with a backtrace
  (RRBTD6_RNG_BT-style) to find the clone path that makes 87, then order the two by their shots' process order.
- FIXED 0.721 (P-EXPIREORDER, RRBTD6_NO_EXPIREORDER: lifespan-expiry exhaust spawns from the collision pass wait in expire_queue and are made in towers_phase before the first tower whose oldest attack is newer than the projectile; the rest after the towers as before; no other change) mk_t5/engineermonkey_500_mk (state only, pierce 5 vs 4 at rt 3510): Sentry Champion. A sentry's on-destroy
  BeforeExplosion expires into ExplosionOnDestroy 8428 (pierce 50, at (-95.72, -3.84)) in frame 3507, made BEFORE shot
  8435 (same frame, PO order 8428 < 8435); in frame 3510 8428 kills Yellow 8349 first and 8435 meets Yellow 8443 only
  in 3511. The clone makes its blast (uid 608) AFTER the shot (uid 607), so 607 takes 8349 (clone 2113) at 3510. Cause:
  the game runs towers and projectiles interleaved in creation order (the older fuse expires before the newer shooter
  fires); the clone runs the towers phase, then projectile expiry. Also the game's blast first touches 8349 for no
  damage (3508 block) and kills it the next frame. Fix needs the fuse's expire placed in creation order relative to the
  tower that fires (as drones / process_bloons_before do).
- FIXED 0.724 (P-EFFECTPOOL, RRBTD6_NO_EFFECTPOOL: the CreateEffectProjectileAfterTime move whose Target object has no holder yet is redone after the collision pass, where White 3358 holds 3302's pooled object; no other change) mk_t5/monkeysub_050_mk (1 position frame, nothing else): stationary Projectile 3328 (pierce 1, z 11.2 / 20)
  takes Target 3358 at rt 2205 and sits on it for that frame ((-81.36, -67.37)), then back at (-26.91, -63.89) at 2206.
  The clone moves it to (-26.93, -49.31) that frame: a different Target (or offset). Low value; find which behaviour
  moves a projectile onto its new Target for one frame (Instant-style) and which bloon the clone picks.
- FIXED 0.721, GENERALISED 0.725 (P-SALVAGE, RRBTD6_NO_SALVAGE replaces P-POWERCRATE: CashModel.salvage (0 / 0.5 / 0.85 / 1) x the cash of an uncollected pickup is paid as it expires (VERIFIED-DECOMP Cash.Exhausted @0x180c98ee0: not cashedIn and salvage > 0 -> RollAmount x salvage, split by emittedByCashEarnedMultiplier, AddCash / AddSharedCash); the Cash Drop crate has salvage 1, Banana Farm bananas 0.85 (mk_up/bananafarm_022_mk rt 1802: a 26 banana pays 22.1, f32); Mac set +4: bananafarm_022_mk, bananafarm_202_mk, power_cashdrop, sniper_paragon_mk, no losses) powers/power_cashdrop (state only, cash +2500 at rt 1020): the Cash Drop crate (power projectile "Collectable",
  CashDrop, lifespan 15 s, PickupModel) dropped at frame 120 expires uncollected at age 900 (X expire 429 900) and the
  game pays its 2500 then; the clone removes an uncollected pickup without paying (game.rs ~5711, right for bananas:
  farm sets match under the strict compare). Cursor active far away (65.1, 104.6), not a round end. Not
  AddCashOnProjectileExpireModel (that one is cashToAdd 150), not CashModel.isPowerCash (the four are 80s). Find what
  pays a Collectable on expire (Projectile.Expire -> Cash / Pickup path for power projectiles) before adding a rule.
  (later) The crate model is ProjectileModel_Collectable 229662 (via CashDropModel 354125); the decoded behaviour list
  isn't directly readable. Sniper Supply Drop Collectables match under the strict cash compare, so plain pickups
  don't pay on expiry: the likely rule is a Power's crate paying its cash on expire (HYPOTHESIS, one recording).
  Needs an exporter flag on power_projectiles' cash (e.g. cash.power = true) and the clone's pickup-expiry branch
  (game.rs ~5711) to collect_projectile_cash for it. Do it when data.rs / the exporter / game.rs are free.
- map_infernal_super_500_r40 (t5_maps, 18 position frames, no bloon difference): at 975 one projectile's direction
  is ~2.4 degrees off (game 2907 along (-0.979, 0.205) from (-77.71, -99.79) at Black 2750; the clone aims its weapons
  at (-134.28, -88.19), which gives nearly the game's direction for weapon 0, so a weapon's angle offset differs).

## P-SABOTAGERT (2026-12-15, HYPOTHESIS)
SlowMinusAbilityDuration.GetLifespanFrames (VERIFIED-DECOMP 58.2 @0x1810045e0) is lifespanFrames +
(int)Ability.lastActivatedAt (+0x88) - Simulation roundTime; the clone used lifespan - the projectile's
age, which drifts over a round change (types_t17/ninja_040_t17: Sabotage auto-cast at rt 1188, round
change at 1399, the game slows through 2086's move, the clone stopped at 2084). The clone keeps
Tower.ability_rt (round clock at each use) and takes the owner's latest (which ability's model id
matches isn't modelled; every user has one). RRBTD6_NO_SABOTAGERT. With P-SAUDALV19: +33 newly match
(ninja_040 t22/t44/t46/t93/mkhalf0-2/mkown, ninja_050_abr, 2 gaps_boss ninja_050, 2 combos, lg_94),
none newly differ. Left: ninja_040_t17 / t42 / t62 (other causes, not looked at).

## P-SABOTAGEFRAMES / P-WINDGROWCOPY (2026-12-16, HYPOTHESIS)
- P-SABOTAGEFRAMES: GetLifespanFrames is an int frame count; the clone stored it as n / 60 seconds and
  P-LIFEFRAMES truncated (n / 60) x 60 to n - 1 for some n (types_t17/ninja_040_t17: Greens hit at rt
  1834 / 1961 lost Sabotage at 2085, game 2086). The lifespan is now (n + 0.5) / 60. RRBTD6_NO_SABOTAGEFRAMES.
  Fixes ninja_040_t17 and t62.
- P-WINDGROWCOPY: a copy made by a hit (CopyMutatorsFrom after its Grow) takes its WindMutator's move
  after its own Grow, as P-WINDGROW's late-wind case: child.wind_seq >= child.cseq + 1
  (types_t42/ninja_040_t42 rt 1017: PinkRegrow 1354, copied from 636 at 996, grows to Black and steps
  0.46875). RRBTD6_NO_WINDGROWCOPY. Fixes ninja_040_t42.

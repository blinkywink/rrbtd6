# Mermonkey

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Mermonkey 34/34 (2026-11-10, DONE; re-recorded with seeds, old ones in pending/mermonkey_old)

- DONE: SupportStackingRange (MutatorTower.Mutate @0x180d91c50): per Mermonkey x-x-2+ (global, max 10)
  range, attack ranges and the first TravelStrait lifespan x 1.075 (set_Lifespan rounds half up).
- DONE: Trance. TranceBloon.Collide @0x180cf4b30 adds the mutator (999 layers) and SetOrbitTower;
  MermonkeyTrance.Process @0x180fbf560: 3 a frame to tower + Rotate((0, 30), angle), circle 3 deg a
  frame at z +45, back to its track spot, then cooldown; Bloon.Process comes first (the frame the walk
  ends it still holds). The ring sits on its tower (TranceBloon.Process). Tranced bloons are off
  track; in a tower's off-track search they count in their current cell (P-TRANCECELL), in the
  CollisionChecker a frame behind. PauseOtherAttacks @0x180c802d0. LinkProjectileRadiusToTowerRange
  matches weapons by projectile id (the trident gets the ring's radius).
- DONE: 3xx-5xx: FilterTargetAngle @0x180c402b0 (flat, <= fov/2), RotateToTargetAttackOffset
  (SetRotation @0x180ddb500 from the offset spot raised 10; lost target: RotateToStartingPoint; the
  tower rotation untouched), plain-emission Instant shots start at the eject point, ignoreTargetZ,
  a placed dontFollowTarget shot outlives its target.
- DONE (030 / 040 match): ScaleProjectileOverTime (Process @0x180cdaa20: radius = scale x model,
  scale = t/60 x sps + base, <= 0 expires; CreateBonusProjectile @0x180cd9bb0 once on expire / exhaust /
  map hit, map hit vsBlockerRadius x 3 back, the bonus's baseScale = min(parent scale a Process back,
  max); ArcEmission.useProjectileRotation). RotateToTarget every frame (P-ROTALWAYS, target a frame
  back). A freeze doesn't hold a bloon its damageModel is immune to (P-FREEZEIMMUNE). processOnActivate
  attacks act lifespan + 1 frames (P-ACTIVATEFRAME). AddHeatToBloon only acts on OverheatTrigger bloons.
- DONE (050/052/250): a DamageModifierForBloonState counts the shot's own pre-damage effects
  (Snowstorm slow 'Freeze:...' makes its hit +70); MapBorderRebound.clearCollidedWith; useProjectileRotation
  follows a turned Direction (dir_rot); a TravelStrait-expired bonus starts where its parent was.
- DONE (004/005/025/205): TranceTotem as a pet, made the frame after (spawner Process), on the
  Mermonkey's spot, with its range mutators (SyncMutators); TrackTarget keeps tranced targets;
  IsTargetLineClear from the bloon's height (a MOAB at 120 over a log).

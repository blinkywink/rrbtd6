# Mortar

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Mortar 25/25 (2026-11-08)

- Seeded recordings are in research/dumps/recordings/pending/mortar. All 25 match.
- Done:
  - RotateToPointer rotateOnlyOnEmit: one SmoothDampAngle step per throw start.
  - Target spread: sin/cos x (d x radius).
  - applyOnlyIfDamaged refuses immune bloons.
  - P-INSTANTFRESH: an instant shot doesn't meet objects popped out earlier in the same collision pass.
  - DamageInRingRadius: 3D distance, bloon at its Position.z (`height`: 20 / MOAB 120; new
    unmoved objects 20, P-RINGZ), blast at 0.
  - (P-CELLCIRCLE retired 2026-11-16: CollisionState.MoveNext @0x1824b4110 tests the bucket's
    grid-local centre against the world-space query box; see grid_hit.)
  - DoT intervalFrames = (int)(interval x 60), truncated.
  - Projectile FilterWithTagModel (MoabBurn).
  - P-ABSMARKER: Mortar 0-4-x+ shells start at the weapon's ThrowMarkerOffset markers, cycled by
    the throw count (a missed-frame double takes the next without advancing), turned and raised
    from (0,0). Not traced in code: no behaviour overrides EmitPosition, so whatever supplies the
    eject point here skips the tower position.
- Open:
  - 050 rt 178: two blasts made the same frame (rate 4.05 frames) live 2 and 3 frames in the game
    (1549 and 1535), the other way round in the clone. Look at the creation phase of the second
    (double) shell's exhaust.
  - 052 rt 1198 and 250 rt 673: one bloon each. In 250, blast 5331 destroys a Black (H health 0) at
    rt 671 and again hits its new Green child 5346 at rt 673 (pierce 44 -> 43, health 0); the clone's
    child inherits the blast's hit (lineage) and is spared. The child sat behind the entrance (166.9)
    and is snapped to 173.6 that frame. When does a child not inherit collidedWith?
    Checked 2026-11-08: SpawnChildren.CreatedChildren (@0x181008930) copies the parent's list at
    +0x180 onto every child it makes (copies too), then Bloon.UpdateLayerId on the parent. Here the
    parent 5298 itself was destroyed (H health 0; Degrade's RootObject.Destroy path), leaving only
    the copy 5346. Next: read Projectile.CollideBloon to see which id the blast records (the parent's
    id before or after UpdateLayerId) and whether +0x180 holds the parent's own current id.
    (Now: 025 first differs at rt 853, 052 at rt 1198 and 250 at rt 673, all on a bloon at the
    173.6 entrance snap.)
  - DONE 2026-11-08 (025 matches, mortar 22/25):
    - An instant shot's candidates are always put in grid order, even with pierce for all of them:
      the order sets the order their children are listed in (rt 945).
    - A bloon in the grid ranks by the bucket it was filed in (cell_pos), then its slot in that
      bucket (path-list order at the fill), not its current position / creation order (rt 2329: a
      White listed before an older Black in their cell is hit first).
    - HYPOTHESIS P-DEADCOPIES: when a projectile's hit destroys the bloon's own object (no first
      child carrying it on), the copies that pop made don't carry the layers up to the hit one, so
      the same projectile can hit them again (250 rt 633 / 652 / 672 / 843 re-hits). Not for DoT
      damage (glue_205's Ceramics stay protected). Not traced in code: SpawnChildren
      .CreatedChildren copies the parent's lineage (+0x180) to every child and UpdateLayerId lists
      each new id. Treating spawned or copied bloons' first ids as unlisted broke every MOAB.
  - DONE 2026-11-08 (050 052 250 match, mortar 25/25): Projectile.Process runs in creation
    order (the process list), not the factory list's order after a flush. Exhaust / expire
    projectiles are made in the creation order of the shots they came from (Exhaust.src; 250 rt
    670: shell 5086 expires before 5098, listed after it, so its blast takes the Black first).

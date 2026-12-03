# Banana farm

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Banana Farm 25/25 (2026-11-10, DONE; re-recorded with seeds, old ones in pending/farm_old)

- CHIMPS refuses a Banana Farm in InputManager.CreateTowerAt; SimRecorder now makes such a tower
  with TowerManager.CreateTower (Scenario.forcePlace, default on), as the clone's harness does.
- EmissionsPerRoundFilter: RoundStart @0x180c76150 (roundTime + 1, RoundData.roundDuration = the
  latest emission time, Spawner.AddEmissions @0x180f71bf0), Process @0x180c75cb0 every frame:
  banana i due at (int)(i x duration / (count - 1) + start), FilterEmission first so it goes the
  next frame. RandomPositionBasic draws its point the frame before the weapon is ready, once per
  banana. Weapons made after the round began get its entry.

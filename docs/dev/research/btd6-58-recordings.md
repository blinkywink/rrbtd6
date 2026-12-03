# Btd6 58 recordings

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### 58.0 RE-RECORDING PLAN (2026-12-02, the user: "make new ones first, then discard the specific outdated ones")
- Real 58.0 changes (game.json 57.4 vs 58.0, value changes only): Dart x4x (rate 0.239 -> 0.477), Glue (lifespan 11 -> 9, all
  tiers), Sniper x4x (pierce), Village xx3+ (support mult 1.5 -> 0.5), Desperado (MOAB knockback), Dartling x5x (ability),
  Skywarden (pierce 4 -> 3, stance range), Sub x5x / 4xx, Buccaneer x1x+ (lifespans), Mermonkey (water range 1.35 -> 1.3),
  Super 4xx / 5xx (temple), Bomb 032, heroes Pat 7+, Brickell 4+, Etienne 8+, Rosalia (range 60 -> 50, lvl 1 laser), DanD 2+;
  the 58.0 MoveWithWind (druid / sky). Not changed: bloons, rounds (only a new stamp field), MK, Ice (upgrade effect only),
  Beast Handler, Silas.
- Queued 2026-12-02: re-record the 363 recordings using a changed tower / hero level (seeds pinned from the old recordings),
  then 147 new scenarios (changed tiers with no recording, and _mk58 MK checks). Logs: $TEMP/rerec58.log, $TEMP/new58.log.
- Then: python tools/rec/rec_diff.py --sort research/dumps/recordings/pending research/dumps/recordings (keeps an old
  recording the game played the same, moves an outdated one to recordings/pending_574/<set>/ and puts the new one in its
  place). The druid / sky sets were moved to pending_574 before this check: run rec_diff old vs new for them and restore any
  SAME ones. New scenarios' recordings go to pending/update58/.

### BTD6 58.0 (2026-12-01 14:42): Steam updated the game (buildid 27023642, globalgamemanagers '58.0'; GameAssembly.dll,
UnityPlayer.dll, BloonsTD6.exe new; version.dll (MelonLoader) still there). The project targets 57.4 (BTD6_VERSION). Since
then record.sh can't record: the game never writes MelonLoader/Latest.log (two tries of map_alpinerun_benjamin_l10_r40,
16:19-16:26; batch hero_maps12 stopped, nothing recorded). Recording is blocked until either the game is rolled back to
57.4 or SimRecorder / the addresses (tools/il2cpp) are brought to 58.0 (the user's call). Existing recordings still compare.

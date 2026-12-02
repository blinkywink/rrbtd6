# BTD6 update day (v58 and later)

What to do, in order, when a BTD6 update comes out. Goal: a RustTD6 release on the new version
within the week, with everything that was exact still exact.

## Before it lands

- Snapshot the current game data: `python tools/version_diff.py --snapshot 57.4`
  (research/snapshots/57.4, git-ignored). Done for 57.4 on 2026-11-28.
- Snapshot the game code our sim cites (Steam keeps no old build, so this is the only "before"):
  `python -I tools/update/code_snapshot.py snapshot "<BTD6 folder>" <version>`
  (research/dumps/update/code-<version>.json; 58.0 taken 2026-12-02, 57.4 from the kept
  GameAssembly_57.4_steam.dll + research/dumps/methods-all.jsonl). Also copy GameAssembly.dll and
  global-metadata.dat somewhere outside Steam.
- Keep the canary list current: `python tools/update/canary.py` (tools/update/canary.txt: one
  matching recording per tower and hero, seeds pinned).
- Players' Steam updates BTD6 by itself. The launcher's version gate (launcher/src/compatibility.rs,
  BTD6_VERSION) lets a newer BTD6 through with a note, so their next setup reads the new version:
  setup must not stop on new data (warnings, not failures, where an item can be left out).

## Dry run (2026-11-28, before v58)

- `tools/version_diff.py research/snapshots/57.4 local_extracted/game` runs (no changes yet).
- The launcher's version gate tests pass (`cargo test -p rrbtd6-launcher compat`).
- Setup's own steps warn instead of stopping on unknown effects, Trophy item types and emotes
  (extract_all, export_trophy_changes). The strict spots left are the ones below.

## The day it lands

1. Update BTD6 in Steam here, then a fresh setup into a test folder (or `tools/extract_all.py
   --force`). Read setup.log / local_extracted/.extract.log for `WARNING`, `Traceback`, `FAIL`,
   `not found`.
   - Known strict spots (dry run 2026-11-28): tools/assets/build_game_data.py stops on game data it
     doesn't know, and every player's setup fails there until it's handled, so check these first:
     - `raise SystemExit("GiveCashOnPop: unhandled filter ...")` and `"... several tag filters ..."`
       (Lead to Gold style AddBehaviorToBloonModel filters): a new filter type or a second tag.
     - `assert len(owners) == 1` in MutateDamageOnAbilityModel (MOAB Barrage's +3): a new ability
       whose targetDamageId matches no projectile, or several.
     - `assert gm["type"] == "GameModel"`: the decoded model's root changed (a big update).
     The fix for a release: print a WARNING naming the item and leave that one effect out, then
     match it properly; the file is the tower-matching session's, so do it with them.
   - The IL2CPP metadata version (tools/il2cpp/type_dump.py): a Unity upgrade changes it; the
     launcher then tells players "This BTD6 version isn't supported yet".
2. `python tools/version_diff.py research/snapshots/57.4 local_extracted/game`: new towers, heroes,
   bloons, Powers, bosses, Trophy items, emotes; every existing tower whose data changed (which
   tiers, how many values).
3. Re-run the native-address dependent tools: addresses move every build
   (tools/il2cpp/decompile.py rebuilds its method map and Ghidra project by itself).
4. Towers whose data changed: the tower-matching workflow again (docs/dev/HANDOFF.md), recordings
   with the new build.
5. New content:
   - New towers (v58: the Bloonscrapper): new simulation behaviours, decompile and record before
     calling them exact; until then leave them out of the shop or mark them work in progress
     (docs/DEVIATIONS.md).
   - New maps, Trophy items, emotes, avatars, Monkey Knowledge: data driven where their behaviours
     already exist; check the diff and the game.
   With the tools (2026-12-02), in this order:
   - `python tools/update/model_types.py OLD_extracted NEW_extracted`: model types new / gone /
     spreading; a NEW type build_game_data doesn't read is a behaviour to decompile, a GONE type it
     reads means a rework (58.0: BloonsInRangeAttackSpeedModel left Rosalia's laser).
   - `python -I tools/update/code_snapshot.py snapshot "<BTD6 folder>" <new>` then
     `... diff <old> <new>`: the cited game methods that changed, compared without registers and
     field offsets (58.0 moved most model fields by +8). GONE and CALLS first: those are logic
     changes; re-read them and the code citing them (each line is listed). 58.0's list:
     research/dumps/update/code-diff-57.4-58.0.txt.
   - `python tools/update/update_report.py OLD_extracted NEW_extracted [--write]`: changed tiers and
     hero levels, the recordings they make outdated (per set), the changed tiers no recording
     covers, and UI health (unresolved sprites "?<id>", prefabs gone, catalogs shrinking: 58.0's
     moved bundles broke the heroes screen this way). --write pins the old recordings' seeds into
     their scenarios and writes gap scenarios plus research/dumps/update/rerecord.txt / gaps.txt.
   - Record the canaries first (`sh tools/mod/record.sh $(cat tools/update/canary.txt)`, warn the
     user, the game is muted by SimRecorder), compare, then rerecord.txt and gaps.txt.
   - Sort: `python tools/rec/rec_diff.py --sort research/dumps/recordings/pending
     research/dumps/recordings` keeps an old recording when the game played it the same and moves
     the outdated one to recordings/pending_<old>/ (record new ones FIRST, never delete before).
   - Compare everything on the clone with the new data; fix what fails, one tower at a time.
   - Check the installed app's own update too: setup runs in the staged tree, which has no
     research/dumps (58.0's update stopped at 76.7% on export_game_version.py: fixed 0.832 / 0.833).
     Read %LOCALAPPDATA%/RustTD6/setup.log after the release.
6. Raise BTD6_VERSION to the new version once matched, bump VERSION, publish (the release builds
   Windows, macOS and Linux).
7. Re-run a Mac setup bench (`~/bench.sh`, docs: memory reference) to catch speed regressions.

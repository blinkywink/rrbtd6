# BTD6 update day (v58 and later)

What to do, in order, when a BTD6 update comes out. Goal: a RustTD6 release on the new version
within the week, with everything that was exact still exact.

## Before it lands

- Snapshot the current game data: `python tools/version_diff.py --snapshot 57.4`
  (research/snapshots/57.4, git-ignored). Done for 57.4 on 2026-11-28.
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
6. Raise BTD6_VERSION to the new version once matched, bump VERSION, publish (the release builds
   Windows, macOS and Linux).
7. Re-run a Mac setup bench (`~/bench.sh`, docs: memory reference) to catch speed regressions.

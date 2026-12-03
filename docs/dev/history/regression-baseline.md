# Regression baseline

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Regression baseline (must not drop)

Current (2026-11-23): every set full, plus churchill 2 and brickell 3 (merge 17; spike 28, sub 35, mortar 26, bomb 35, dartling 26, sniper 35, bucc 36, dart 71, tack 26, alch 35, druid 35, ninja 35, ice 26, wizard 36, ace 26, spike 29, super 35, heli 27, boomerang 100, dart 72, mortar 27, desperado 35, dartling 27 after the 2026-11-20 additions). Run all of: `sh tools/rec/compare.sh ninja wizard alch bomb glue ice
sniper tack sub beast engineer desperado dartling mortar bucc druid super ace heli spike farm mermonkey village
paragon sky quincy gwen jones sauda obyn ezili adora brickell pat churchill combo moab logs maps maptowers merge village_std farm_std` and `sh tools/rec/compare.sh --root dart boomerang` (maps 82, maptowers 95, village_std 4, farm_std 1, sky 39, quincy 14, moab 5,
logs 3, dart 72, boomerang 100, paragon 12, adora 2, brickell 2, pat 2).

Last full run (2026-11-07): dart 70/70, boomerang 99/99, wizard 35/35, ninja 34/34, bomb 34/34,
glue 34/34, ice 25/25, sniper 34/34, tack 25/25, sub 32/32, beast 34/34, engineer 34/34, desperado 34/34
(+ pending/_desperado_g 5/5), and 0 for ace, alch, bucc, dartling, druid, farm, heli, mermonkey, mortar,
spike, super, village. Alchemist 34/34. Druid 34/34 (2026-11-09). Mermonkey 34/34, Banana Farm 25/25, Monkey Village 25/25, Spike Factory 24/25, Super Monkey 28/34 (2026-11-10; heli / ace / super re-recorded, old ones in pending/<set>_old). Full run 2026-11-10: every set above at full count (mortar 25/25, bucc 34/34). Monkey Ace 25/25 (2026-11-10): add `ace` to the regression run.
Unit tests (`cargo test -p btd6-game --release`, 2026-11-16): all 237 pass. Fixed the 5 that failed: paragon_degree_and_upgrade / round_bench (sacrificed towers stay until the end of the next step: tests step, the bench calls Game::remove_sacrificed), sub_commander (supports reach towers from the frame after their tower's first; Sub Commander's pierce is `pierce_all`), necromancer_graveyard (a new Necromancer attack has no track points until a round event: the test uses set_round), targeted_darkshift (co-op Darkshift now waits ds.delay through Tower.shift like single player; it teleported at once).
compare.sh now builds once and runs recordings in parallel (RRBTD6_JOBS, default 12): the whole
regression takes ~1.5 min. Run `sh tools/rec/compare.sh --root dart boomerang` and the sets you touched before each
checkpoint that changes `renderer/src/game.rs`.


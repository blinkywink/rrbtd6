# Recording rules: how many recordings, and when to stop

Set 2026-12-02 (owner: "set some rules about how many recordings each thing should have"). Recordings
cost PC time and, more, the usage spent comparing and investigating them. A new recording has to
earn its place: it tests something no existing recording tests.

## Per tower: every legal upgrade state (owner, 2026-12-02)
- A tower has 64 legal states: base (1) + one path alone at 1-5 (15) + two paths, one at 3-5 and
  the other at 1-2 (36) + two paths both at 1-2 (12). A tower with a paragon has 65 (the paragon).
  Each state gets one recording, no more.
- With 58.0's data (game.json `paragon`): 14 towers have a paragon (Dart, Tack, Bomb, Sniper,
  Boomerang, Ice, Ninja, Wizard, Spike, Druid, Engineer, Ace, Sub, Buccaneer): 65 each; 13 don't
  (Glue, Super, Farm, Village, Alchemist, Desperado, Mortar, Dartling, Heli, Beast Handler,
  Skywarden, Mermonkey, Bloonscrapper): 64 each. Total 14 x 65 + 13 x 64 = 1742 tower recordings.
- **Abilities (owner):** every ability is tested at every tier it exists at. In 58.0's data 295
  path tiers (26 towers) carry an ability. Each such tier's state recording must trigger the
  ability (at least twice, so the cooldown is covered); where an existing recording doesn't, add a
  variant of that state, not a new state. An ability another path changes (a crosspath) is one
  of the 36 / 12 crosspath states already.
- Monkey Knowledge and maps for towers: see the sections below, outside the 64 / 65.
- Extra recordings beyond the 64 / 65: only to isolate a failure, at most 3 per failing behaviour,
  deleted once it is fixed and the set passes without them.
- Missing states are recorded in phases after the current batch (the old sets hold about 35 per
  tower, so roughly 800 more); each tower's set is complete when all of its states have a
  recording, then compared. Never record a state twice.

## Per hero: by complexity (owner: "geraldo or corvus might need a lot more than quincy")
- Base: 30 recordings for a simple hero (Quincy, Gwendolin, Jones, Obyn, Churchill, Benjamin, Pat,
  Adora, Sauda, Psi, Silas): levels 1-20 (`hero_levels`, run length by level: r20 / r40 / r60 /
  r80) plus abilities at each level that changes them, a few on maps, Monkey Knowledge cases.
- About 45 for a medium one (Ezili, Brickell, Etienne, Rosalia, DanD): more levels where a
  second mechanic (drones, mines, spirits, doubles) changes, and more situations.
- About 60 for a complex one (Corvus, Geraldo): the spell / shop systems and their interactions
  need their own recordings. Count by what a hero does, not by an even number.
- Proposed totals, to be adjusted by the owner: 11 x 30 + 5 x 45 + 2 x 60 = 675 (Corvus's and
  Geraldo's lists are written first in `research/heroes.md`, with what each recording isolates).
- Hero sets don't also get tower-style crosspath sets.

## Monkey Knowledge (owner: with only that knowledge on and off, and stacked)
- Only knowledge that changes the sim counts (not cosmetic or economy-display ones).
- For each such node: one recording with only that node on, compared with the same scenario with
  it off. "Off" is the existing plain recording of that tower, so it is not recorded again.
- Stacked: one recording per knowledge category with every sim-changing node of that category on
  (they interact: additive vs multiplicative stacking), plus one with all of them on.
- Count: (sim-changing nodes) + (categories) + 1. The nodes are listed from `game_mk_all.json` into
  `research/modes-and-knowledge.md` before recording; the tower used is the one the node
  affects most.

## Maps (owner: "hard to calculate what's good; make it play basically identical")
- A map only changes the sim through its track (points, length, bends), the areas towers can
  stand in (land / water / terrain) and its round start position. So every map gets the same
  fixed scenario, to make results comparable: three towers - a ground-track projectile tower
  (Dart), a water tower (Sub or Buccaneer) and an area / MOAB one (Mortar or Wizard) - same seed,
  same rounds. 89 maps x 3 = 267 recordings (the existing `maps` / `mapdump` / `maptowers` sets
  are most of it).
- Heroes on maps: level 10 on a few maps with different shapes (water, curves, tunnels), not all.
- Co-op: determinism checks as needed; they replace, not add to, tower recordings.

## Every recording
- Seed pinned (copy from the old recording), shortest `frames` that still exercises the behaviour,
  fixed placement. A recording with no distinct purpose is not recorded.
- Scenario towers go in through InputManager.CreateTowerAt with the placement check off: no hero
  limit (151 rt_* place two heroes and the game keeps both; the clone follows, P-HERO2UNCHK).
- Names follow the set: `<tower>_<tier>` / `<hero>_l<level>_r<round>` / `_mk` / `_sr` as now.

## Retiring old recordings
- After a game update: record new ones first, `tools/rec/rec_diff.py --sort pending recordings` keeps old
  recordings the game plays the same and moves outdated ones to `pending_574/<set>/`.
- Delete a moved-aside set only after a full regression with the new recordings is run and the
  count has not dropped for a reason other than the outdated recordings.
- `*_old` sets are history: delete them with their `pending_574` copies once the replacements pass,
  not before.
- Recordings a hard-to-fix mismatch needs stay (they are the evidence); duplicate or
  never-compared captures (fx, rot3d, hand_lvl, menu) are not part of the count.

## Stopping rule
A set is done when every recording in it matches, or each mismatch is written in its topic file
as a one-session "parked" entry. Don't add recordings to a parked set.

## Paragons (owner: "need more than 1 recording, different abilities and states")
- Base (`<tower>_paragon_r40`), `_mk` and `_pop` exist for each of the 14 paragon towers.
- Per paragon tower, added by `tools/rec/gen_paragon_scenarios.py`: six investment levels (`_inv1..6`,
  low to very high degree), the ability fired automatically at the default and at the highest
  investment (`_auto`, `_auto_hi`), and Geraldo's Paragon Totems 0 / 1 / 2 (`_totem0..2`). 151 in all.
- The degree each `_inv` run reaches is in the recording's log ("paragon investment X degree D"):
  note it per tower in `research/towers/<tower>.md` and add a recording for any degree range
  (damage / pierce / rate step in `paragon_degree`) that no run covers.

## Coverage gaps (2026-12-08; update as they close)
Recorded or queued tonight: 58.1 re-records of every 57.x recording, 690 missing tower states, 141 x_ extras,
606 map/hero/mode scenarios, 79 x_int_* interaction scenarios (catalogue: research/interactions.md).
Still missing, to add:
- Paragon states (the 65th per paragon tower) are hand-made: check each of the 14 has a 58.1 recording.
- FIXED on branch claude/recorder-features-592163 (2026-12-08): the rt_* / lg_* / x_int_* "error:
  System.NullReferenceException" was a 0-0-0 tower id ("DartMonkey-000"): GetTowerFromId wants the base name
  ("DartMonkey") and returned null, so CreateTowerAt(null) threw. 196 scenarios place one at the start (none ever
  recorded); 12 recorded ones place one late and the game silently skipped it, so they lack towers and must be
  re-recorded: x_int_h_rosalia5/6, x_int_h_silas12/13, x_int_k_village, x_int_v_disc001-004, x_int_v_expert,
  x_int_v_mentor, x_int_v_stack_disc. The recorder now maps "X-000" to "X" (Recorder.ModelFor), keeps going when
  one tower fails to place ("# placeerr k type", "# refused k"), and writes an error's stack to <name>.err. The
  harness skips a "# upgrade" whose tower is missing instead of panicking. rt_* (~600) record fine; rt_0064 "no result" is clone-side.
- Recorder features added on branch claude/recorder-features-592163 (not installed until the main session does;
  see "Recorder fields" below): per-tower abilities, round-timed place / upgrade / sell, spec-index sells, mk_nodes,
  freeplay through the victory. Still missing: a water map with room for 3+ water receivers (Logs pond too small).
  Fortified rounds (> 3600 frames): no cap in the recorder or record.sh; gen_interaction_scenarios.py allows > 3600
  on an entry marked "long": True.
- Effects not in game.json yet, so no deliberate recording: Energizer, Gwendolin Heat It Up, Ezili Sacrificial
  Totem, Corvus spells (catalogued by buff icon only).
- Every ability tier must fire its ability twice in its state recording: audit the new state recordings.
- Heroes by complexity (above): Geraldo/Corvus ~60 each, check counts after this batch.
- Co-op / two-player inputs, Monkey Knowledge per tree, more maps per tower, bosses (normal+elite) per tower family:
  not yet planned as scenario families.
- Performance comparison suite (owner, 2026-12-08, later): real-BTD6 stress recordings (late freeplay, many
  tier 5s/paragons, big bloon counts) plus a few normal games, each logging frame time / FPS / 1% lows, CPU
  and RAM in the real game (SimRecorder `perf` mode already writes per-frame ms, bloons, private MB to
  <name>.perf: extend with CPU and 1%/0.1% lows; perf_bad40 / perf_bad500 / perf_r200 exist, unrecorded), then the
  same scenarios replayed in RustTD6 with the same metrics (the perf overlay's counters), and a report
  per scenario: "RustTD6 is X% faster / uses Y% less RAM". Run at normal speed, one per launch (not batch/speed).
  Real-game side done 2026-12-08 (branch claude/recorder-features-592163): perf v2 file below; scenarios from
  tools/rec/gen_perf_scenarios.py: perf_normal_r1_40, perf_fp_r150, perf_fp_r300, perf_t5_paragons,
  perf_ceramic3000 (+ the older perf_bad40 / perf_bad500 / perf_r200). Unrecorded.

### Perf file format (<name>.perf, SimRecorder `perf`, v2)
Text, UTF-8, space-separated, numbers with '.' and 3 decimals. Measuring starts once `perf_after` simulated
frames are recorded (the recorder's patches then come off, except the OnVictory / Lose blocks; no frame cap, no
vsync; game speed as the scenario sets it: `fast` = the game's fast forward, never the recorder's speed.txt).
- `# SimRecorder perf v2 <name>`
- `# meta game=BTD6 version=<app version> map= difficulty= mode= round=<round shown at start> towers=<n>
  spawn=<BloonModel>x<count>|none screen=<w>x<h> cpus=<logical cores> os= cpu= gpu= ram_mb=` (spaces in values
  replaced by '_')
- `# f ...` / `# s ...`: column legends.
- `f <frame> <ms> <bloons> <round>` every rendered frame from 1: Time.unscaledDeltaTime in ms, live bloons
  (the simulation's Bloon factory list), round shown (GetCurrentRound() + 1).
- `s <seconds> <frame> <cpu_pct> <working_set_mb> <private_mb> <bloons>` about once a real second: seconds since
  measuring began; cpu_pct = process CPU time over that interval / wall time / logical cores x 100 (percent of
  the whole machine; x cpus for "percent of one core"); working set and private bytes in MiB (2^20).
- `# summary frames= seconds= fps_avg= fps_low1= fps_low01= ms_avg= ms_max= cpu_avg= cpu_max= ws_avg_mb=
  ws_max_mb= private_avg_mb= private_max_mb= bloons_max=` once at the end. fps_avg = frames / sum of ms x 1000.
  fps_low1 / fps_low01 = 1000 / mean ms of the slowest ceil(1%) / ceil(0.1%) of frames (at least one frame).
  cpu/ws/private avg and max over the `s` samples.
- `# end <why>`: "ok: all popped" (60 frames after a perf_spawn is all gone), "ok: frames" (perf_frames),
  "ok: round N" (perf_until_round), or an error. A file without `# summary` was cut short.
The old v1 lines ("<frame> <ms> <bloons> <private MB or -1>", no prefix) are no longer written.

RustTD6 side (renderer/src/bench.rs, 2026-12-08): `BTD6.exe --bench perf_bad40 --out perf_bad40.perf` (a scenario
name from tools/mod/scenarios, or a path) plays the scenario in the real renderer and writes exactly the v2 format
above (game=RustTD6 in `# meta`; cpu_pct = percent of the whole machine; ws/private from the perf overlay's counters,
private = Windows PrivateUsage). Like the real perf mode: no frame cap, no vsync, `fast` = speed 3, the scenario's
difficulty, auto-start on, lives topped up when under half, measuring from perf_after sim frames, perf_spawn at
perf_spawn_frame, ends "ok: all popped" / "ok: frames" / "ok: round N" (perf_until_round, round shown), `freeplay`
scenarios (and any start round past the mode's end) in freeplay, `seed` sets the freeplay seed, `ability_auto` uses
every ready ability each frame. Differences: upgrades and the Paragon (degree from paragon_investment) are bought at
setup, not at their frames. Compare: `python tools/perf_compare.py <real dir> <our dir>` -> "RustTD6 X% faster / Y% less
RAM" per scenario (average FPS; average private MB) plus lows, CPU, working set and a note when the runs' setup differs.

## Recorder fields (SimRecorder, 2026-12-08; doc comments in tools/mod/SimRecorder/SimRecorder.cs)
All optional; left out, a scenario records as before. Test scenarios: tools/mod/scenarios/test_*.json.
- `TowerSpec.abilities`: [{frame | round, index | name, force}] this tower's own ability after a frame or at a
  round's start (round = the number the game shows, F-line round + 1). force (default) = Activate(true), else only
  when ready. Writes "AB id model" and "# tability <non-sub index> <model> <frame> <force> <ok>"; the harness
  (game.rs) activates the clone ability whose name (spaces removed) is in that model name. test_tower_ability.
- `AbilitySpec.target` / `AbilitySpec.point` (2026-12-09): a targeted use, e.g. Portable Lake Pro's
  Hovercraft (DoorGunner picks up `target`, Deploy drops at `point`):
  `"abilities": [{"frame": 100, "name": "DoorGunner", "target": 0}, {"frame": 200, "name": "Deploy", "point": [10, -20]}]`.
  `target` is another spec tower (its index in `towers`), `point` is [x, y] in game coordinates. They go into a
  CustomInputData (objectIdValue = the target's Tower.Id, vector2Value = the point), which is sent through
  UnityToSimulation.ApplyAbilityCustomInputData, the input-data action. Its _Impl (@0x1807d3930) finds the
  ability by id, calls Ability.ApplyCustomInputData (DoorGunner/Deploy store it in rData) and then
  ActivateAbility. DoorGunner.Activate takes the tower to pick up from rData.objectIdValue; Deploy.Activate drops
  at rData.vector2Value. `force` is not used. The run writes
  "# tabilityat <non-sub index> <model> <frame> <target's non-sub index, -1 none> <x> <y> -". ActivateAbility is
  a queued bridge action, so the result is read at the next recorded frame and written then:
  "# tabilityat_result <index> <model> <frame> <ok> uses U0 U1 cooldown C0 C1 at <frame read>", with ok =
  Ability.activationsThisGame went up, plus "AB id model" when it fired, and a log line with IsActive.
  (Recordings before 2026-12-09 evening wrote ok inside "# tabilityat", read too early: always 0, no AB line;
  power_lakepro_hover_tw did pick up its Dart. The harness never used ok.) A target tower that doesn't exist writes "# tability_missing k frame
  target t" (the harness skips that line). The harness (game.rs) reads it anywhere, like tability. After frame `frame` it calls the
  clone ability whose name is in the model: with a target, Game::ability_tower_on(t, name, target); otherwise
  Game::ability_at_tower(t, name, [x, -y]).
- `AbilitySpec.ui` (2026-12-10): with `target` / `point`, the game UI's own checks first; refused, nothing is
  sent ("# tabilityat_refused k model frame"), as a player's click there does nothing. Always written at a
  targeted use: "# tabilityat_ui k model frame valid <1/0/-> place <1/0/-> list <valid towers' non-sub indices,
  idN for a non-main tower, or ->". valid: the target is in the ability's CIData validTowerIds
  (Ability.GetCustomInputData: Redeploy / Overclock / DoorGunner / BloodSacrifice / TechBot / BeastHandler CIData;
  RedeployInput.CursorDown @0x180e0b1c0 selects only a listed tower). place (a target and a point: Support
  Chinook's Redeploy): RedeployInput.Update (@0x180e0b860) enters placement mode with a duplicate of the picked
  tower's model, AreaType ice (4) and waterMermonkey (6) removed (the ArrayExt Remove @0x181aad5e0) and
  isPrimedForRedeploy set, ignoring the tower's own Id; InputManager.TryPlace (@0x180dbe8f0) ->
  UnityToSimulation.CanPlaceTowerAt -> RedeployInput.TowerPlacementSuccess (@0x180e0b730) ->
  AbilityToSimulation.ApplyCustomInputData(objectId = the tower, vector2 = the point), one input for pick-up
  and drop (Redeploy.ApplyCustomInputData stores it, Activate -> StartRedeploy). Not reproduced: before the
  duplicate, RedeployInput.Update removes the area's mutators from the picked tower (IsMutatedBy ->
  RemoveMutatorIncludeSubTowers) and adds them back after, a sim-side change while the player aims; and
  TryPlace's lastValidPosition snap (cursor drags). Scenarios: tools/mod/make_targeted_scenarios.py ->
  scenarios/chinook (Redeploy: every tower type 000 / 500, sub-tower tiers, heroes L1 / L20, paragons, land /
  water / track / off-map / on-a-tower / same-spot drops with and without the UI checks, mid-attack / mid-ability
  / sold / upgraded mid-flight, two Chinooks, 0-5-0, ChargedChinooks on and off, censuses) and
  scenarios/overclock (Overclock / Ultraboost on every type 000 / 500 / 005, sub-tower tiers, heroes, paragons,
  Ultraboost stacks, LongerBoosts on and off, censuses; Take Aim, Blood Sacrifice, Darkshift points), Blons.
- `TowerSpec.checked` (2026-12-09): the tower is placed through the game's own placement check:
  InputManager.CreateTowerAt with ignorePlacementChecks false (param_7 = 0, so CanPlaceTowerAt(.., isTryPlacing
  1) runs first, @0x1812c6880), at the start, at place_frame or at place_round. (Every placement, checked or
  not, is refused when cash < cost.) Writes "# checked k frame ok cash C" (frame -1 = the start; header lines
  for the start, body lines otherwise). A refusal writes "# refused k" and is never forced (forcePlace ignores
  it). The harness leaves a refused tower out: at the start (as before), and now for "# place k frame" too.
  Indices of later towers count only the towers that exist, in the game and in the clone alike.
- `Scenario.map_actions` (2026-12-09): `[{"frame": 300, "kind": "click" | "buy", "name": "...", "index": 0}]`, after
  that frame, by the player's own path. With any map action, the start writes one header line per candidate:
  "# mapitem click <GameObject> clicks C locked L" (OnClickHandler), "# mapitem seq <GameObject> n sync S"
  (InteractableClickSequence), "# mapitem removeable i <name> cost C x y active A", "# mapitem regen i <name> x y
  active A", "# mapitem gizmo i <name> area <areaName> cost C". In names, spaces become `_`, and so do the names
  in the specs' lines (give `name` with spaces in the JSON). A buy's `name` matches the listed model name
  ("RemoveableModel_CrackedRemovableRock"), that name without its "<Type>Model_" prefix ("CrackedRemovableRock",
  "PowerCore"), or a gizmo's area name ("PowerCoreArea"). These names are the game's model names, not the scene
  GameObject names (Cracked's GameObject is RemoveableRock; the clone's map.json says Rock). Click names are
  GameObject names. Click handlers are listed inactive ones too ("active 0"). Clicking an inactive one writes
  "# mapclick_inactive name index frame": Scrapyard's CarCrusherClickActions is off until
  MapEventCrusherCooldown (SimTimeElapsed 60 s of round time, useRoundTime) turns it and MapEventCrusherClick on.
  A buy of a removeable / regen clicks at `point` [x, y] if given, else at its model position brought to the
  ground (x, y - z / tan 60). Cracked's rock model (-22.2, 58.9, 100) gives (-22.2, 1.2), its area's centroid.
  Map.GetDistanceFromRemovable (@0x181298cb0) tests the linked areas (AreaModel.IsPointInside), so any point inside
  the area selects it.
  A buy's `name` can also be "gizmo#i" / "removeable#i" / "regen#i": index i in the "# mapitem" order (Map.gizmos /
  MapModel.removeables / regenRemovables), for names unknown before a run. A click resolves through the scene's
  InteractableClick components first ("# mapitem iclick <its GameObject> handler <handler's GameObject> ..."):
  `name` may be either GameObject, and the handler it's wired to fires. A GameObject can carry several handlers
  (Ravine's InteractableSword: 1 and 23 clicks; only the wired one reaches the simulation). Gizmo results add
  "cost C0 C1 interactable I0 I1 disabled D0 D1", with ok = any of those or cash changed. Workshop's
  firstUseCost is 0 (WorkshopPowerCore roundCost 100 / costPerTimesUsed 150, WorkshopReverseMotor 50 / 50), so
  the first use takes no cash.
  Removeable / regen buys without a `point` click inside the linked areas (Map.GetAreasLinkedToRemovable
  @0x181297c90: RemoveableModel.ids / RegenRemovableModel.areaId = Area.areaModel.id; vertex mean, bounds centre,
  vertices pulled inward, each checked with AreaModel.IsPointInside), then the grounded model position; regens and
  scene-made removeables have position 0,0. A target that isn't selectable and active yet is retried every frame
  for up to 7200 frames ("# mapbuy_wait kind name index f selects X" once; the "# mapbuy" line then carries the
  frame it was bought), so the harness applies it at that frame. Removeable / regen results add "active A0 A1";
  ok = cash or active changed (Ancient Portal switches and SpaPits' popup are free).
  - click: the `index`-th OnClickHandler on a GameObject named `name` gets OnActivate(inputId). The player's tap
    (OnSceneHit, cursor-dependent) calls it once the handler's click count and lock allow; @0x1805244a0 only
    fires onActivated(inputId, gameObject). InteractableClick.OnClick (@0x181827c00) runs its Unity effects and
    then UnityToSimulation.InteractableClicked(inputId, gameObject.name) -> Map.InteractableClicked ->
    InteractableClickTrigger. A `name` that is an InteractableClickSequence's GameObject activates every handler
    of its `sequence` in order (@0x181827310: the completed sequence sends its GameObject name). Locked handlers
    are skipped. Writes "# mapclick name index frame activated/handlers", then at the next recorded frame
    "# mapclick_result name index frame cash before after at F" (the bridge action is queued). Every name the
    simulation receives is written as "# mapclicked <name> <frame>" (a Map.InteractableClicked postfix).
  - buy: a gizmo whose MapGizmoModel.name is `name` (Map.gizmos: Workshop power core / reverse motor, Tricky
    Tracks train controller / sender, Dark Dungeons statue) -> UnityToSimulation.OnInteractWithGizmo(inputId,
    gizmo). Otherwise the `index`-th RemoveableModel / RegenRemovableModel of that name in the map model is
    clicked at its position: Simulation.GetSelection(position, 20). The radius is InputManager.CursorUp's
    (@0x180db73c0, float 20 at 0x1843efc48). The selection must be that removeable; then
    UnityToSimulation.SellRemoveable / SellRegenRemovable(inputId, it) runs, which is the sell button's queued
    action, so the sim's own checks run. Writes "# mapbuy <gizmo|removeable|regen> name index frame - ..." at
    once and, at the next recorded frame, "# mapbuy_result <kind> name index frame ok cash before after at F"
    (ok = cash changed). A click that selects something else writes "# mapbuy_missing ... selects
    <type>". The log shows cost, IsInteractable/IsDisabled (gizmos) and isActive before/after.
  - Harness (game.rs): "# mapbuy removeable ... model i" sells map.json's i-th removeable (MapModel.removeables
    index i) via Game::sell_removeable after that frame. Whether the two orders match is unverified; check it on
    the first recording (verbose prints the clone's name for it). Regen buys go by name ("# mapitem regen"),
    "# mapclicked" calls Game::map_click. A gizmo buy ("# mapbuy gizmo <name> ...") is queued after frame - 1 and
    bought as the step to `frame` starts (Game::queued_gizmos, like a Geraldo item), with the roundTime before
    that frame's increment (map_workshop_powercore_tw MATCH).
  - Kinds "theme" / "sell" (2026-12-09, unrecorded): `name` is a TowerModel.baseId, `index` the n-th live tower
    of it (factory order). "theme" sends the tower's TSM theme button as TSMThemeSmallUpgradeable.OnButtonPress
    does: UnityToSimulation.PerformTsmThemeAction(inputId, towerId, "Upgrade", TSMInfoModel{int1 = inputId})
    (queued; _Impl needs Tower.owner == inputId). Writes "# maptheme <name> <index> <frame> - owner o input i
    count n active 0/1" and next frame "# maptheme_result <name> <index> <frame> <ok> cash c0 c1 count n0 n1
    model <light id> at F". "sell" presses its sell button, InGame.SellTower (blockSelling: nothing), writing
    "# mapsell <name> <index> <frame> - block 0/1" and "# mapsell_result ... <sold> cash c0 c1 at F". Harness:
    "# maptheme" queues Game::queued_themes like a gizmo buy (HYPOTHESIS P-THEMEFRAME, RRBTD6_NO_THEMEFRAME:
    after the frame instead), "# mapsell" calls Game::sell_ui after the frame as "# sell" does. Probes
    map_darkdungeons_statue_upgrade_tw (themes at 900 / 1800 / 2700: the third is past max) and
    map_darkdungeons_statue_sell_tw (the statue refused, then the Dart sold) settle both timings.
- `UpgradeSpec.round`, `TowerSpec.place_round`, `TowerSpec.sell_round`: at a round's start instead of a frame, on
  the spec's own tower; the body gets "# upgrade / # place / # sell" with the frame it happened after (the harness
  reads those lines anywhere, no change). test_round_actions.
- `Scenario.spec_index`: frame-timed upgrades and sell_frame act on the spec's own tower; written to the body as
  "# upgrade / # sell <non-sub index at that time> ..." (no header lines). Several sells per scenario. test_multi_sell.
- `Scenario.mk_nodes`: KnowledgeModel names; masks built from GameModel.allKnowledge (category, idx), used as
  mk_masks (implies mk); unknown name ends the run. Names: local_extracted/game/mk_items.json. test_mk_nodes.
- `Scenario.freeplay` now does what the Freeplay button does (EnterFreeplay_Impl: StartFreePlay, blockAutoPlay on,
  matchJustWon off) and presses a VictoryScreen's FreeplayClick if one opens; "# freeplay frame" in the body.
  test_freeplay (Easy 40 -> 41+). 58.2 batch (speed 10): the first version, StartFreePlay called inside the
  blocked OnVictory (i.e. inside Simulation.Simulate), stopped the simulation stepping right after StartRound (log
  silent, window responsive). Now the sequence runs on the next OnUpdate and TimeManager.gamePaused is cleared
  if set. Owner: the real game waits on a "continue to freeplay" click; for 20 s after entering freeplay the
  recorder presses any visible button labelled OK / Continue / *freeplay* (log line + "# pressed label frame").
  Unverified in the game until test_freeplay is re-recorded; a "# stuck" line lists the visible buttons.
- Watchdog: in a recording, no new simulated frame for 60 real seconds -> "# stuck <time/sim/screen state>" and
  "# end error: stuck" (the same state in the log), and a batch goes on to the next scenario. A hung main thread
  can't run it; record.sh's STALL (90 s) still kills the game then.
- Long runs: test_long_fortified (Hard 44, 9000 frames).
- `Scenario.custom_map` (2026-12-09): "<CODE>" with "map": "CustomMap" plays a community map as the Content
  Browser's Play does (MapEditorScreen.StartNewGame @0x180e9c070): the game's own
  PlayerContentManager.DownloadContentData(code, Map, false) (one CDN request, appdocs/11/es/maps/<code>, its
  DecompressAndDeserialise + CleanupMapModel), InGameData.CreateNewInstance, SetupMapEditorPlayMode(model, mode,
  difficulty, challengeType 0, null) (@0x180e00f20), UI.LoadGame(null, null, null, false, false). Header line gets
  " custom_map=<CODE>"; the map dump is UserData/SimRecorder/CustomMap_<CODE>.map. Scenarios
  custommap_zmywrov_* (branch claude/custom-maps-09cec7). Unrecorded.
  Placement on a custom map waits for 3 s of one simulation (real time: at an unlimited frame rate
  180 frames were 0.4 s and bomb_040's towers went into a simulation that was then replaced) and
  1 s past PropManager.CreateProps (props' areas sell towers CanPlace refuses: zfuydad_dart_bomb_020,
  zfgtgvp_sub_dart_020 lost a tower at frame 0). A placed tower missing at the first recorded frame
  ends the run "# end error: placed towers gone before recording: <k,...>".
  After MapEditorSceneController.Bake (@0x180e8bc70; TakeSnapshot @0x180e8f830) the baked
  terrain/areas/paths/stamps texture (snapShot) is saved as UserData/SimRecorder/CustomMap_<CODE>_bake.png
  (ReadPixels at the bake, EncodeToPNG when the scenario ends; upright: PNG top row = texture top;
  2048x1267 ARGB32 in 58.2); while a scenario sets up or records, MenuManager.OpenPauseMenu is
  blocked (logged with its caller) and a paused game is unpaused before the round start (the bake
  frame once left all 6 custom maps paused at frame 0). The log line "bake N: <type> WxH
  format F ... uvStartsAtTop B" gives its size. record.sh's copy_out copies it.
- Bosses (x_boss_*): while a scenario is loaded SimRecorder skips the boss profile/UI side
  (InGame.BossDefeated and the boss tier/score checks, Btd6Player boss record methods;
  HasDefeatedBossTier returns false) and InGame.EndTrackAnalytics, run by the batch's QuitToMainMenu
  (its RetrieveTopScoreAndPostAnalytics reads the missing boss event record). None of it reaches the
  sim. A throw from the batch's QuitToMainMenu is logged as "batch: QuitToMainMenu threw ...", never
  as a second scenario result.

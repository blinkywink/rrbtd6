# Saved games (BTD6-style map saves)

Status 2026-12-17: wired. Saving after the round-ending step (sim_thread::run_steps ->
saved_games::after_step); removed on loss / victory (no freeplay) / Restart / a new game on the
map. Front end: the map's Continue marker and the difficulty screen's ContinueSavedGame show own
saves; a new game on a saved map asks "Overwrite save heading" / "Overwrite save details"
(CommonPopup), as ModeButton.ButtonClicked @0x180c07510 (HasSavedMap: one save per map, keyed by
InGameData.Editable's map) -> PopupScreen.ShowPopup -> OverrideSavedGame @0x180c07af0
(RemoveSavedMap). Continue refuses a save whose fingerprint differs (note popup).

## Decompile (BTD6 58.2 build; decompiles in research/dumps/decomp)
- Trigger: `InGame.RoundEnd` @0x180dddb60 -> `InGame.CreateMapSave` @0x180dcd270 after every round
  ending with the match not lost; skipped for the match-winning round (matchWon, index 99).
- Removed by `InGame.OnVictory` @0x180a81730, `InGame.Lose` @0x180a801f0, `InGame.Restart`
  @0x180abf410 (`RemoveCurrentMapSave` / `ProfileModel.RemoveSavedMap`, keyed by
  `InGame.MapDataSaveId`).
- `MapSaveLoader.CreateMapSaveData` @0x1807b1170 -> MapSaveDataModel (field list in
  research/dumps/field_offsets.json): round, health, shield, extraShield, players' cash, loans,
  freeplayRoundSeed, map/difficulty/mode names, placedTowers, bloons, placedProjectiles,
  mutators, gizmo/map-event data, tower history, mods.
- `Tower.GetSaveData` @0x180d0bed0 / `SetSaveData` @0x180d14270: TowerSaveDataModel (position,
  tiers, targetType, worth, damageDealt, cashEarned, pops, livesGained, heroXpInCurrentLevel,
  flags) + each behaviour's metaData. `Ability.GetSaveMetaData` @0x181125f50 / `SetSaveMetaData`
  @0x181127d80: cooldownTimeRemaining, currentAdditionalCharges, frameAdded.
- `MapSaveLoader.LoadMapSaveData` @0x1807b46a0: SetRound, SetHealth, SetShieldIgnoreMax, SetCash,
  CreateTower + SetSaveData per tower, Bloon/Projectile SetSaveData, loans, mutators.

## RustTD6
Saved: round, health, shield, cash, debt, freeplay flag/seed, per tower id/kind/position/tiers/
target/worth/damage/cash earned/pops/lives gained/hero XP in level/ability cooldowns. Towers are
rebuilt by place + upgrade (cash restored after). Account Monkey XP is not match state.
Files: `<profile root>/saved-games/<map key>.json`, written through `save_file::write` (temp file,
flushed, renamed over the old save: a crash or full disk mid-save keeps the previous one).
Invalidation: `fingerprint` (game.json, Monkey Knowledge). Not the RustTD6 version: since format 2
the save names its build in `version`, and a newer build loads an older one's saves.

Format: `format` (saved_games::FORMAT, now 2). A save of an older format is converted on load
(`upgrade`, one step per format; 1 -> 2 drops the old fingerprint, which mixed the build in, so a
format 1 save loads and `restore` still refuses towers or bloons the game data lacks). A file that
can't be read (damaged, or a newer format) shows its Continue anyway; Continue says "This save
couldn't be loaded (it may be from a different version or damaged)" and offers Start Fresh, which
moves it to `<map key>.damaged.json` (a new game over it does the same). Tests: saved_games.rs.

Mods: the save keeps the mod setup (settings "mods", "mod_switches", "mod_settings") and
`mod_history` (first round, setup) for each stretch of the match. The fingerprint holds only
game.json and Monkey Knowledge; a different mod setup opens the choice popup on the
map screen's Continue only (`mod_choice`, tests in saved_games.rs): the save's mods (missing ones
downloaded from the catalogue index, greyed out if not listed) or the current ones. The defeat
screen never asks.

Also saved per tower: Bank cash, selected point, camo priority, hand and second target,
submerged, focus stance, timed mutators (MutatorSaveDataModel: their effects are read from the
list), patrol points, Bloonscrapper hover deploy point, Banana Farmer regrow link, Tech Bot
trigger / spawn point. A hero's level is restored through add_hero_xp (the level-ups' unlocks,
abilities, pets), then its in-level XP (test `a_hero_s_level_and_xp_are_restored`). Mod towers
save by their registered tower id. Bloons on screen (BloonSaveDataModel: modelId, hp, pathId,
distanceTraveled; camo and regrow state) are spawned again at their distance
(`spawn_on_unheld`).

The save's mods are for that match only: settings "mods_restore" keeps the player's setup while
switched; MenuAction::Home and the next start put it back (`restore_own_mods`, main.rs).

## Defeat screen
DefeatScreen.RunContinue @0x180b73400 and RunRestart @0x180b73440 go through the bridge
(ContinueAction: in-simulation, game/continue_game.rs, VERIFIED UnityToSimulation.ContinueAction_Impl
@0x181582d90; Restart: a new match, InGame.Restart removes the save). Neither loads the map save;
InGame.Lose has already removed it, and the next won round saves again. RetryForMMClicked
@0x180b72e00 is the race / event retry (CanRaceAgain, startMethod), and only BossDefeatScreen /
CTDefeatScreen have RestoreMapSaves (bosses / Contested Territory, not modelled here).
RRBTD6_SAVEDUMP=<file> appends a JSON line (event saved / loaded / defeat-continue, sim_elapsed,
the snapshot) for comparison with recordings.

## Open
- Projectiles (ProjectileSaveDataModel: pierce, baseId, position, rotation, owner, emittedBy,
  metaData): bananas / crates on the ground, spikes, mines, traps are lost. RustTD6 has no
  projectile constructor outside emission; a restore needs the spec found from the owner
  tower's tier by pid (Weapon.projectile) plus the emission-time modifiers.
- Bloons: effects (status mutators: slow, freeze, DoT, stun...), children / layer state,
  emissionIndex and the Spawner's progress when the next round was already sent (that round's
  remaining spawns are lost; the round is not running after load).
- Sub-towers (SavedSubTower: sentries, Tech Bots' bots, Spirit / pets beyond sync_pets), Paragon
  towers (isParagon, degree), Sun Temple sacrifices, totems, Geraldo items, the ~140 other
  behaviours' metaData (Ability charges / frameAdded, Overclock, Ultraboost, Monkeyopolis, ...).
- extraShield, gizmos / map events, regen removeables, tower history and max-placed counts.
  (Sold removeables are restored before the towers, untested on a map that has them.)

## Ground-truth recordings (SimRecorder, 2026-12-17)
Scenario fields (tools/mod/SimRecorder/SimRecorder.cs, Scenario): `save_exit` (frame) or `save_exit_round`
(+ `save_exit_delay` frames) leave as the pause menu's Home does (PauseScreen.QuitToMenu @0x180901ff0 ->
Game.CheckMapDataAndSave @0x1816e5cb0: the round end's mapSaveFile -> ProfileModel.SetSavedMap, SaveNow; NOT
InGame.QuitToMainMenu @0x180dda0c0, which runs RemoveCurrentMapSave(true) and drops the save: the first 16
recordings, 2026-12-17, all ended "no save"; `# save_menu has_save` is checked on the menu); `save_continue` (default true) re-enters as
ContinueGamePanel.ContinueClicked @0x180f783d0 (Editable difficulty/mode/gameType from the save, UI.LoadGame
with the MapSaveDataModel); `save_start_round` (default true) starts the next round after the loaded snapshot;
`defeat_action` continue / restart lets InGame.Lose run and calls DefeatScreen.RunContinue / RunRestart (the
Monkey Money popup of ContinueClick is skipped: nothing is spent). Header lines: `# save_exit`, `# save_found`,
`# save_continue`, `# save_loaded` (+ `_tower` / `_ability` lines), `# defeat`, `# defeat_<action>`,
`# defeat_after`; each snapshot line ends with has_save (ProfileModel.GetSavedMap for the map). Frame
numbers keep counting across the exit. Scenarios: tools/mod/scenarios/save_*.json, defeat_*.json; the
name list is docs/dev/research/saved-games-recordings.txt. Mid-round variants exit 300 frames after the
round-20 end; between-round ones at the first frame after it (rounds start on their own in recordings).

## Custom Match save (RustTD6, 2026-12-17)

Single-player Custom Match (frontend.rs `SoloCustom`, main.rs `solo_custom`; DEVIATIONS.md). It plays
as a solo challenge (`FrontAction::PlayCustom`) but, unlike challenges, saves: `Meta.custom` is its
`CustomSetup` (rules, game.json mode, map key incl. `custommap:<code>`, mod ids) and
`saved_games::saves_now_as(g, true)` allows the challenge. The one slot is `CUSTOM_KEY`
(`saved-games/_custom_match.json`, `Save.custom` set); map saves are untouched. Continue
(`FrontAction::ContinueCustom`, main.rs) reads the setup from the save: rules, map and mods are
reapplied, the player's own mods are not used, no mod-choice popup. A new one over a saved one asks
through the overwrite popup (`custom_saved`). Tests: saved_games.rs `the_custom_match_has_one_slot...`.

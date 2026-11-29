# Named Monkeys (Trophy Store item `GameUIUpgradesDisplayNamedMonkeys`)

Not built yet. Everything is owned here, so this is a feature every player has. What the game does
(decompiled, Steam build, 2026-11-28):

## Behaviour

- One name per Monkey Tower **type**, stored in the profile. In each game the **first placed** monkey
  of a type is the named one and records its own lifetime stats (localisation
  `GameUIUpgradesDisplayNamedMonkeysDescription`).
- `TSMThemeDefault.UpdateName(name, canName)` (@0x180b90300): the theme's `namedMonkeyInput`
  (`TSMNamedMonkeysInput`) is active when the tower has a name and shows it; `namedMonkeyButton`
  (`EditButton`) is active when the tower can be named. `TowerNameText` otherwise shows the tower's
  localised name (as `hud.rs` does now).
- `InGame.SetNamedMonkeyName(towerId, key)` (@0x180a87ea0): stores `selectedNamedMonkeyKey` and
  opens `PopupScreen.ShowSetNamePopup(title, body, callback, currentName)` with
  `MonkeyNameHeader` ("Edit Monkey Name") and `MonkeyNameInstruction` (20 characters, 2 lines,
  Space separates lines); the current name from `UnityToSimulation.GetMonkeyName`.
- `InappropriateNamedMonkeyName` is shown for a rejected name (the game's profanity filter).
- The sim side: `Tower.namedMonkeyKey`, `UnityToSimulation.TryGetNamedMonkeyName`; co-op goes
  through `NetworkedUnityToSimulation.GetNamedMonkeyName` (each player's own names).
- Stats: `AnalyticsTrackerSim.AddNamedMonkey` / `TryGetNamedMonkeyStats`, `NamedMonkeyStats`
  (`SetName`, `Combine`); the profile screen's Named Monkeys menu (`PlayerStatsScreen
  .PopulateNamedMonkeyStats`, `OnSelectNamedMonkey`, `OnSetNamedMonkeyName`) lists them
  (`account_preview::bind_named_monkeys` already lays the menu out).

## Still to find before building

- Which towers `Selected` passes `canName` for (heroes? Paragons? sub-towers?) and how "first placed
  of a type" is decided (the caller of `TowerSelectionMenuThemeManager.UpdateName`).
- The `SetNamePopup` prefab (`PopupScreen.setNamePopup`): extract it as `SetValuePopup` is
  (`core_menus` in `tools/extract_all.py`); text entry as `sandbox.rs` does for Set Cash.
- `NamedMonkeyStats` fields, for the profile screen and what to record per game.

## Pieces

1. Profile: names and stats by tower type (`local_profile.rs`).
2. In game: the first placed tower of each type, its name on the tower panel, the Edit button and
   the popup (`hud.rs`, renderer-side state keyed by tower id; `game.rs` is the tower-matching
   session's).
3. Co-op: a `coop` action carrying the name, so other players see it.
4. The profile screen's Named Monkeys stats.

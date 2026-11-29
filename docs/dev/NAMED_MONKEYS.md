# Named Monkeys (Trophy Store item `GameUIUpgradesDisplayNamedMonkeys`)

Built (renderer/src/named_monkeys.rs, DEVIATIONS.md "Named Monkeys"). Everything is owned here, so
every player has it. What the game does (decompiled, Steam build, 2026-11-28):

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

## Keys (TowerManager.CreateTower, VERIFIED-DISASM @0x180c27b54)

- A hero: its skin's English name (LocalizationManager.GetTextEnglish of the skin's name).
- Any other tower that isn't a sub-tower, Power or Geraldo item: its base id followed by its owner's
  TowerInventory count of that base id after it was counted (TowerInventory.CreatedTower adds one,
  DestroyedTower takes one away): "DartMonkey1" while it's the owner's only Dart Monkey.
- ProfileModel.ValidateNamedMonkeys gives every base tower (GameModel's list) "<id>1" with its
  localised name and NamedMonkeyStats.Default, and every hero skin its English name; SetMonkeyName
  only changes a key it already has, and not to an empty name. So only "<id>1" towers have a name
  to show and edit.
- Names are changed only in game (the profile only lists them; PlayerStatsScreen.OnSelectNamedMonkey
  has a rename branch, but the player doesn't see one there). The banner lies exactly over
  TowerNameText, so it replaces the tower name while shown.

## Not done

- Which towers the theme passes `canName` for wasn't found in the code (TSMThemeDefault.UpdateName's
  caller is a virtual call); here: the named monkey's owner (a base tower; heroes keep their name).
- Stats per bloon type, abilities used, times sacrificed, boss damage (need the towers to count them).
- The profanity check (PlayerStatsScreen.CheckForProfanity).

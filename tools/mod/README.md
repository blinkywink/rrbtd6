# SimRecorder

A MelonLoader mod that plays one scripted scenario in the real BTD6 and records the simulation
every frame, so the clone can be checked against it.

- Build and install: `sh tools/mod/build.sh` (Visual Studio's `csc` against the .NET 6 runtime,
  MelonLoader and the game's interop assemblies; no .NET SDK needed). Writes
  `<game>/Mods/SimRecorder.dll`.
- Scenario: `<game>/UserData/SimRecorder/scenario.json`, for example
  `{"name": "dart_r1", "map": "Tutorial", "difficulty": "Hard", "mode": "Clicks", "round": 1,
  "frames": 3600, "towers": [{"id": "DartMonkey", "x": -112.8, "y": -30.9}], "quit": true}`.
  Coordinates are the game's: the clone's y is the game's -y. CHIMPS ("Clicks") turns off
  Monkey Knowledge, which the clone doesn't have.
- Run: launch the game through Steam. The mod presses Play and Continue on the start-up screens,
  opens the mode screen for the map, picks the mode, places the towers, starts the round and
  quits when done. Output: `<name>.rec` (per frame: `F time roundTime round cash`, `B` bloons,
  `W` weapons, `P` projectiles) and `<map>.map` (world bounds and the simulation's paths).
- Compare: copy the `.rec` to `research/dumps/recordings/` and run
  `CARGO_TARGET_DIR=target/game cargo test --profile game -p btd6-game compare_recording -- --ignored --nocapture`
  (`RRBTD6_REC` picks another file).

- Effects: `"fx": true` (with `"fast": false`) writes `<name>.fx`, every rendered frame between
  recorded frames `fx_from` and `fx_to`: the camera, and each active particle system (its
  particles' raw fields: position, start size and colour, rotation, lifetimes, seed, velocity),
  sprite and TextMeshPro text whose hierarchy path contains one of `fx_filter`. `"shots": [frames]`
  saves screenshots `<name>_<frame>.png`. record.sh copies both. `NO_INSTALL=1 sh
  tools/mod/build.sh` builds without touching the game's Mods folder (while the game runs).
- BTD6 Mod Maker mods: `"btd6_mods": ["<CODE>"]` (one content code, case as published) downloads
  the mod as the game does (PlayerContentManager.DownloadContentData, ContentType Mod) and puts its
  package in InGameData.modPackage before UI.LoadGame, so the game plays exactly that mod
  (RuntimeModService.ResolveRunMods -> Whole), not the Mod Manager's enabled list. The Mod Manager
  must be switched on in the game (an owner setting; the mod never changes it); boss and custom
  map games refuse it. The header gets ` btd6_mods=<CODE>`. The clone's replay compiles the game
  data with the RustTD6 import of that code: `python -I tools/assets/official_mods.py import
  local_extracted --source <dir>/<CODE>.json` (the download as the Community tab saves it), found
  in `<repo>/mods` (`RRBTD6_BTD6_MODS` overrides) by its `.btd6_official.json` source.

Each run starts a new game on the scenario's map, which replaces a saved game on that map.

## InfiniteGeraldo

A separate gameplay mod: Geraldo's shop has infinite stock (items still cost cash; no stock is
used up and no per-game purchase caps apply), and tower buffs (Hot Sauce, Pickles, Sharpening
Stone, Fertilizer, See Invisibility) stack any number of times on one tower. Build with `MOD=InfiniteGeraldo sh tools/mod/build.sh`
(installs `<game>/Mods/InfiniteGeraldo.dll`). Remove it from `Mods` before recording with
SimRecorder, or Geraldo recordings won't match the real game.

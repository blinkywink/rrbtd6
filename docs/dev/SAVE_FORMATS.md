# Save formats

Every file RustTD6 writes and reads back, how its version is marked, and what an older one turns
into. One fixture per version is in `renderer/fixtures/saves/` (hand-written, no game data), and
`renderer/src/save_compat_tests.rs` loads each one and checks that what this version writes reads
back the same. A format change adds a fixture there; older fixtures are never rewritten.

| File | Version mark | Versions read | Fixtures |
|---|---|---|---|
| In-game save, `saves/<map>.json` and the Custom match save (`saved_games.rs`) | `format` | 1 (two shapes: the earliest without mods or bloons, and with them), 2 | `game-format-1-early.json`, `game-format-1.json`, `game-format-2.json` |
| Profile, `local-profile.json` (`local_profile.rs`) | a flag per migration: `money_migrated`, `starter_money`, `ranks_migrated` | trophy era (no flags), before ranks, current | `profile-trophies.json`, `profile-before-ranks.json`, with `profile-ranks.json` as stand-in rank data |
| Custom match presets, `custom_presets.json` (`presets.rs`) | the shape | 0 (a bare list), 1 (`list`, no mods), 2 (`mods`, `selected`), 3 (`map`) | `presets-0.json` to `presets-3.json` |
| Co-op rejoin ticket, `coop-rejoin.json` (`coop/src/lib.rs` `Ticket`) | the fields | 1 (`invite`, `slot`, `key`), 2 (`secret`), 3 (`hosts`) | `coop-rejoin-1.json` to `coop-rejoin-3.json` |
| Mod choices in `settings.json`: `mods`, `mod_switches`, `mod_settings` (`modding.rs`) | none: each key read on its own | current | `settings-mods.json` |
| The bundled RustTD6 Utility mod, `mods/rusttd6-utility/mod.json` (`modding::install_bundled`) | the manifest's `version` | any older version (replaced by this client's), this version (kept, even edited) | `utility-1.0.0.json` |
| The rest of `settings.json`, `advanced` (`settings_migrations.rs`) | none | one fixture per version of the `Advanced` struct in git history | `renderer/src/settings_fixtures.json` (tools/settings_fixtures.py) |

What each upgrade does:

- In-game save, format 1 to 2: the fingerprint and version are cleared (format 1 hashed the
  build's version into the fingerprint, so it can't be compared); the save counts as made with
  this game data, and restoring still refuses towers or bloons the data doesn't have. A save
  from a newer format is refused with a message, never read half-way.
- Profile: trophies become Monkey Money at 7.5 each (once); the starting gift is given once;
  rank, veteran rank and knowledge points are set from the XP once, when rank data is present.
- Presets: missing `map` (leave the map) and `mods` (none) default; a preset that doesn't read
  is dropped and the file is copied to its `.damaged` name.
- Rejoin ticket: a missing `secret` means a new network identity; missing `hosts` means no host
  takeover address list.
- RustTD6 Utility: an installed copy with another version is replaced by the bundled one, so
  new switches appear; the player's switch choices in `settings.json` stay and apply to the
  switches the mod still offers.

Known gap: `mod_switches` and `mod_settings` are read whole, so one value of the wrong type in
either (a hand edit) makes the game ignore every saved choice in that key until it is saved again.

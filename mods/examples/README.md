# Hand-written example mods

Each folder is a complete mod: copy it into your game's `mods/` folder and enable it in Mods.
`renderer/src/mod_json_examples_tests.rs` loads each one as the game does.

- `sharp-darts`: a tower variant. A copy of the Dart Monkey at $260 with pierce 3, in the shop
  right after the Dart Monkey, with its own display name.
- `short-rounds`: a custom round set. The standard rounds copied, round 1 replaced with 25 Blue
  bloons, and a Short mode (Medium's settings) that plays them to round 20.
- `limits-off`: things that already stack in the game, without their caps: Ultraboost, Alchemist brews (they add
  up and stay), Beast Handler merging, the Necromancer's graveyard and Village buffs. A switch each (1 on, 0 off).
- `night-theme`: a look-and-feel mod (`api_version: 2`). A purple accent and a night tint shader on
  the map and sprites; it changes no game data.

Every field and content operation is described in `mods/README.md`; `mods/mod.schema.json` checks a
mod.json in an editor, and `python -I tools/mod_check.py mods/examples/sharp-darts/mod.json` checks
one from the command line.

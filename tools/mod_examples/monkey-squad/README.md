# Monkey Squad

A survivors mode on an island of its own. You walk one monkey, bloons come from every side, and each
level up is a choice of three cards. No merging: the squad grows by new teammates and by real upgrades.

It needs an engine with roaming matches (`swarm`, `move_tower` and the rest: `mods/README.md`,
"Roaming matches"). Nothing in it comes from the game: `map/make_map.py` draws the island and the props,
and the towers' names, descriptions and pictures are filled in from the player's own game.

## Playing

Pick the **Monkey Squad** map and, in its difficulty's modes, **Squad**. (Any other mode on this map
has that mode's own rounds on top.) Then pick any of the 26 towers to start with.

| | |
|---|---|
| Walk | W A S D, the arrow keys, the controller's left stick, or hold the right mouse button where to go |
| Pick a card | click it, 1 2 3, or stick / D-pad and A |
| Three other cards | R or the button; costs cash, a bit more each time |

- **Cards.** A new teammate (six at most), or the next tier for one that's there, with the game's own
  upgrades and crosspath rules. Three tier 5s of one kind can become its Paragon. When
  nobody can get any better, a level up gives a few lives and doesn't stop the game.
- **Waves.** 18 of 45 seconds, the first with Reds, a MOAB every few minutes, BFBs near the end, then the boss.
  Beat it and the match is won.
- **Lives.** A bloon that touches a monkey leaks: the cube root of what it costs on a track, 10 at most,
  and nothing for 0.4 seconds after. MOABs ram and bounce off. The number of lives is a setting.
- **Crates.** Every MOAB leaves one: walk over it for a free card.
- **Moving.** Nobody has a walk animation, so towers hop: up, over, down flat, a puff of dust. Heavy ones
  hop low, Aces and Helis fly, Villages and Farms shuffle along, boats and subs ride a cart (so nobody
  needs water). Abilities go off by themselves. Mortars, Dartlings and Helis aim at what's nearest.

## Files

- `mod.py`: the map, the mode, its rounds (one bell a round: they only keep the time) and the boss.
- `map/make_map.py`: the island, about 1520 x 1120 units, five and a half screens across, in five regions.
  `--rust` also writes `src/island.rs`, the coast and what's solid, for the script.
- `src/kinds.rs`: the towers, how each moves, and the waves. Change these to balance it.
- `src/lib.rs` the match, `src/walk.rs` moving, `src/cards.rs` what's offered, `src/hud.rs` the screens.

## Building

On Windows, from the repository's folder:

```powershell
rustup target add wasm32-unknown-unknown
powershell -ExecutionPolicy Bypass -File tools\mod_examples\build_all.ps1 monkey-squad
New-Item -ItemType Directory -Force mods\monkey-squad | Out-Null
Copy-Item -Recurse -Force tools\mod_examples\monkey-squad\out\* mods\monkey-squad\
```

Elsewhere `sh tools/mod_examples/build_all.sh monkey-squad`, then copy `out/` to `mods/monkey-squad/`.
Turn it on in Mods and start the game again.

## What isn't known yet

It was tuned with a bot on made-up towers and bloons (`renderer/src/game/mod_squad_tests.rs`), so the
balance with the game's own numbers is a guess. Left out: heroes, co-op (it runs, but there's one squad), saving a match.

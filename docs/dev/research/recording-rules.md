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

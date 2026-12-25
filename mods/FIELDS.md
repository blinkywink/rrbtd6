<!-- Generated from renderer/src/mod_schema.rs; don't edit. -->
# Mod fields

Read with `num(id)` in a hook (api 1 for ids below 100), `get(r, name)` / `entity::get` on an
entity reference (api 2). `rw` fields can be written with `set`; values outside the range are refused.

## Bloon

| Id | Name | | api | |
|---|---|---|---|---|
| 10 | `bloon.id` | r | 1 | Id (stable while it lives; children get new ones). |
| 11 | `bloon.layer` | r | 1 | Layer id; a write with a layer lands only on that layer. |
| 12 | `bloon.hp` | rw | 1 | Health of the current layer: integer 1 to 1e9. |
| 13 | `bloon.x` | rw | 1 | Position: -2000 to 2000. |
| 14 | `bloon.y` | rw | 1 | Position: -2000 to 2000. |
| 15 | `bloon.distance` | rw | 1 | Distance along its track: 0 to 1e6. |
| 16 | `bloon.path` | rw | 1 | Track index: integer 0 to 255. |
| 17 | `bloon.is_moab` | r | 1 | 1 for a MOAB-class bloon. |
| 101 | `bloon.hold` | rw | 2 | 1 holds it in place: 0 or 1. |
| 102 | `bloon.camo` | rw | 2 | 1 while camo; write 0 to remove it (children too). |
| 103 | `bloon.fortified` | r | 2 | 1 if fortified. |
| 104 | `bloon.regrow` | r | 2 | 1 if regrow. |
| 105 | `bloon.ref` | r | 2 | Its reference. |
| 106 | `bloon.properties` | r | 2 | Immunity bits: 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified, 128 regrow, 256 MOAB. |
| 107 | `bloon.lead` | r | 2 | 1 if lead. |
| 108 | `bloon.black` | r | 2 | 1 if black. |
| 109 | `bloon.white` | r | 2 | 1 if white. |
| 110 | `bloon.zebra` | r | 2 | 1 if black and white. |
| 111 | `bloon.purple` | r | 2 | 1 if purple. |
| 112 | `bloon.frozen` | r | 2 | 1 while frozen. |

## Tower

| Id | Name | | api | |
|---|---|---|---|---|
| 120 | `tower.id` | r | 2 | Id. |
| 121 | `tower.x` | r | 2 | Position. |
| 122 | `tower.y` | r | 2 | Position. |
| 123 | `tower.target` | rw | 2 | 0 First, 1 Last, 2 Close, 3 Strong, 4 Point; -1 another mode. |
| 124 | `tower.point.x` | rw | 2 | Its target point (its position if none): -1000 to 1000. |
| 125 | `tower.point.y` | rw | 2 | Its target point (its position if none): -1000 to 1000. |
| 126 | `tower.tier.top` | r | 2 | Upgrade tier (a hero's level). |
| 127 | `tower.tier.middle` | r | 2 | Upgrade tier. |
| 128 | `tower.tier.bottom` | r | 2 | Upgrade tier. |
| 129 | `tower.pops` | r | 2 | Pop count. |
| 130 | `tower.hero.xp` | r | 2 | A hero's xp toward its next level (its level is `tower.tier.top`); 0 for other towers. |
| 131 | `tower.hero.next_xp` | r | 2 | The xp its next level costs; 0 at its last level or not a hero. |
| 132 | `tower.hero.max_level` | r | 2 | Its last level; 0 for other towers. |
| 133 | `tower.hero.xp_scale` | r | 2 | Its hero's xp scale (xp gained x this, before `tower.hero.xp_rate`); 0 for other towers. |
| 134 | `tower.hero.xp_rate` | rw | 2 | A mod's multiplier on the xp a hero gains: 0 to 100 (1 normally; other towers keep it but gain none). |
| 136 | `tower.crosspath.paths` | rw | 2 | Its crosspath rule: paths it may use, 1 to 3 (the game's: 2). A combination also needs a state (`crosspath` content edit). |
| 137 | `tower.crosspath.high` | rw | 2 | Its crosspath rule: paths that may go above `tower.crosspath.above`, 0 to 3 (the game's: 1). |
| 138 | `tower.crosspath.above` | rw | 2 | Its crosspath rule: the tier `tower.crosspath.high` counts paths above, 0 to 5 (the game's: 2). |
| 135 | `tower.abilities` | r | 2 | How many abilities it has now (`ability` helper: index 0 up). |
| 191 | `tower.player` | r | 2 | Owner's co-op slot. |

## Projectile

| Id | Name | | api | |
|---|---|---|---|---|
| 140 | `projectile.id` | r | 2 | Id. |
| 141 | `projectile.owner` | r | 2 | The tower's id. |
| 142 | `projectile.x` | r | 2 | Position. |
| 143 | `projectile.y` | r | 2 | Position. |
| 144 | `projectile.velocity.x` | rw | 2 | Velocity: -1e5 to 1e5. |
| 145 | `projectile.velocity.y` | rw | 2 | Velocity: -1e5 to 1e5. |
| 146 | `projectile.damage` | rw | 2 | Damage: 0 to 1e9. |
| 147 | `projectile.pierce` | rw | 2 | Pierce left: 0 to 1e9. |
| 148 | `projectile.remaining` | rw | 2 | Seconds left: 0 to 3600. |

## Match, event and source

| Id | Name | | api | |
|---|---|---|---|---|
| 0 | `cash` | r | 1 | The acting player's cash. |
| 1 | `lives` | r | 1 | Lives. |
| 2 | `round` | r | 1 | Round. |
| 3 | `tick` | r | 1 | Simulation steps so far. |
| 4 | `popped` | r | 1 | Bloons popped. |
| 5 | `tower_count` | r | 1 | Towers placed. |
| 6 | `bloon_count` | r | 1 | Bloons on the map. |
| 7 | `sandbox` | r | 1 | 1 in sandbox. |
| 20 | `event.damage` | r | 1 | before_damage / before_fire: damage. |
| 21 | `event.owner` | r | 1 | before_fire: the tower's id. |
| 22 | `event.x` | r | 1 | before_fire: where it fires from. |
| 23 | `event.y` | r | 1 | before_fire: where it fires from. |
| 24 | `event.direction` | r | 1 | before_fire: direction. |
| 25 | `event.count` | r | 1 | before_fire: projectiles. |
| 26 | `event.speed` | r | 1 | before_fire: speed. |
| 27 | `event.pierce` | r | 1 | before_fire: pierce. |
| 100 | `event.ref` | r | 2 | The event's bloon reference (before_fire: its target). |
| 160 | `source.cause` | r | 2 | 0 attack, 1 ability, 2 damage over time, 3 status, 4 mod. |
| 161 | `source.attacker` | r | 2 | Reference. |
| 162 | `source.tower` | r | 2 | Reference. |
| 163 | `source.projectile` | r | 2 | Reference. |
| 164 | `source.tier.top` | r | 2 | Tier. |
| 165 | `source.tier.middle` | r | 2 | Tier. |
| 166 | `source.tier.bottom` | r | 2 | Tier. |
| 167 | `source.paragon` | r | 2 | 1 for a paragon. |
| 170 | `event.status_only` | r | 2 | on_hit: effects without damage. |
| 171 | `event.lives` | r | 2 | before_leak: lives it costs. |
| 172 | `event.reason` | r | 2 | on_bloon_gone / on_projectile_end: reason. |
| 173 | `event.player` | r | 2 | Input: the player. |
| 174 | `event.action` | r | 2 | Input: action. |
| 175 | `event.code` | r | 2 | on_key: key code. |
| 176 | `event.mods` | r | 2 | Input: modifier bits. |
| 177 | `event.button` | r | 2 | on_mouse: button. |
| 178 | `event.screen_x` | r | 2 | on_mouse: screen position. |
| 179 | `event.screen_y` | r | 2 | on_mouse: screen position. |
| 180 | `event.over_map` | r | 2 | on_mouse: 1 over the map. |
| 181 | `event.wheel_x` | r | 2 | on_mouse: wheel. |
| 182 | `event.wheel_y` | r | 2 | on_mouse: wheel. |
| 183 | `event.dropped` | r | 2 | Input: dropped events. |
| 184 | `event.look_yaw` | r | 2 | Pointer lock: yaw. |
| 185 | `event.look_pitch` | r | 2 | Pointer lock: pitch. |
| 186 | `event.dx` | r | 2 | Pointer lock: x movement. |
| 187 | `event.dy` | r | 2 | Pointer lock: y movement. |
| 188 | `source.player` | r | 2 | The source's co-op slot (-1 none). |
| 189 | `event.path` | r | 2 | The event bloon's track (-1 none). |
| 190 | `player` | r | 2 | The acting player (-1 the step's own work). |
| 192 | `event.stacks` | r | 2 | Status events: its stacks. |
| 193 | `event.paragon` | r | 2 | Upgrade hooks: 1 for a paragon. |
| 194 | `event.cost` | r | 2 | Placing / upgrading: the cost. |
| 195 | `event.round` | r | 2 | Round hooks: the round. |
| 196 | `event.id` | r | 2 | The event's entity id (bloon, projectile, tower). |
| 197 | `event.layer` | r | 2 | Bloon events: the layer. |
| 210 | `event.looks.0.yaw` | r | 2 | `on_tick`: player 0's look (look mode). |
| 211 | `event.looks.0.pitch` | r | 2 |  |
| 212 | `event.looks.1.yaw` | r | 2 | Player 1's. |
| 213 | `event.looks.1.pitch` | r | 2 |  |
| 214 | `event.looks.2.yaw` | r | 2 | Player 2's. |
| 215 | `event.looks.2.pitch` | r | 2 |  |
| 216 | `event.looks.3.yaw` | r | 2 | Player 3's. |
| 217 | `event.looks.3.pitch` | r | 2 |  |

## Event text (`event_text`)

| Id | Name | | api | |
|---|---|---|---|---|
| 200 | `event.bloon` | r | 2 | The bloon type's name. |
| 201 | `event.tower` | r | 2 | The tower type's name. |
| 202 | `event.key` | r | 2 | The key's name. |
| 203 | `event.name` | r | 2 | The name (an ability's, a widget action's). |
| 204 | `event.reason_name` | r | 2 | Why it happened (`on_bloon_gone`, `on_projectile_end`). |
| 205 | `event.status` | r | 2 | The status. |
| 206 | `event.ability` | r | 2 | The ability. |
| 207 | `event.tag` | r | 2 | The tag (a pick's, a query's, an ability's). |

## Decisions (`decide`)

| Id | Name | | api | |
|---|---|---|---|---|
| 0 | `cancel` | r | 1 | Non-zero cancels. |
| 1 | `unsubscribe` | r | 1 | Non-zero stops this hook. |
| 2 | `damage` | r | 1 | Damage. |
| 3 | `count` | r | 1 | Projectiles: integer 1 to 256. |
| 4 | `speed` | r | 1 | Speed. |
| 5 | `pierce` | r | 1 | Pierce. |
| 6 | `direction` | r | 1 | Direction. |
| 7 | `lives` | r | 2 | before_leak: lives it costs. |
| 8 | `skip` | r | 2 | before_fire: non-zero skips this shot. |
| 9 | `target` | r | 2 | before_fire: bloon reference to aim at. |

## Read helpers (Wasm)

`rtd6_mod::helpers::closest_point(x, y)`: numbers in, numbers out, by id (Rhai has the same helpers by name).

| Id | Helper | Returns | |
|---|---|---|---|
| 1 | `players()` | mask | The co-op slots in the match, as bits (bit n: slot n; 1 in single player). |
| 2 | `cash_of(slot: u8)` | cash | Player `slot`'s cash (the acting player's as it is now); none for a slot not in the match. |
| 3 | `track_count()` | count | How many tracks the map has. |
| 4 | `track_info(path: usize)` | length, spawn_dist, leak_dist | A track's length and where bloons come on and leave. |
| 5 | `point_at(path: usize, distance: f32)` | x, y, heading | The point `distance` along a track, and its heading. |
| 6 | `closest_point(x: f32, y: f32)` | path, distance, x, y, heading, dist_to_track | The track point nearest (`x`, `y`): its track, distance along it, position, heading and how far away it is. |
| 7 | `ability(tower: u64, index: usize)` | cooldown_left, cooldown, ready, uses | Tower `tower`'s ability `index` (0 up to `tower.abilities`): seconds of cooldown left, its full cooldown, 1 if it can be used now, and its uses this round. |
| 8 | `hero_level_xp(tower: u64, level: u8)` | xp | The xp hero `tower` needs for `level` (2 up); none for a level it doesn't have. |
| 9 | `next_upgrade(tower: u64, path: usize)` | cost | What tower `tower`'s next upgrade on `path` costs the acting player now (a hero: its next level); none if it has none or the crosspath rule doesn't allow it. |

## Specs (`query`, `visual_show`)

Sent by number as commands are; Rhai passes a map.

| Id | Spec | Fields (id name: type) | |
|---|---|---|---|
| 1 | `query` | 1 `kind`: String<br>2 `circle`: Option<[f64;3]> (optional)<br>3 `path`: Option<[f64;3]> (optional)<br>4 `has`: Option<u64> (optional)<br>5 `lacks`: Option<u64> (optional)<br>6 `name`: Option<String> (optional)<br>7 `tag`: Option<String> (optional)<br>8 `status`: Option<String> (optional)<br>9 `exclude`: Option<i64> (optional)<br>10 `limit`: Option<u64> (optional) | An entity query (`query`, `query_rows`; Rhai `query(#{...})`). `kind`: "bloon", "tower" or "projectile"; `circle` [x, y, radius]; `path` [track, from, to] (bloons); `has` / `lacks` `bloon.properties` bits; `limit` 1-256. |
| 2 | `look` | 1 `tint`: Option<String> (optional)<br>2 `color`: Option<String> (optional)<br>3 `icon`: Option<String> (optional)<br>4 `bar`: Option<f64> (optional)<br>5 `effect`: Option<String> (optional)<br>6 `seconds`: Option<f64> (optional)<br>7 `slot`: Option<u64> (optional)<br>20 `lift`: Option<f64> (optional)<br>21 `squash`: Option<f64> (optional) | A look on an entity (`visual_show`; Rhai `show(r, #{...})`): colours "#rrggbb", `bar` 0-1, `effect` "ring" / "sparkle", `seconds` 0-3600 (0: until hidden), `slot` 0-4095. Towers only, for hops: `lift` 0-60 units off the ground, `squash` 0.4-1.6 times as tall (and narrower or wider to match). |

## Commands

Rhai: a map, `#{op: "cash", amount: 25}`. Rust: `cmd::cash(25.0).player(1).send()`, sent by number. Optional
fields can be left out (each has a default).

| Id | Command | Fields (id name: type) | |
|---|---|---|---|
| 1 | `listen` | 1 `event`: String<br>2 `enabled`: bool | Turns one of this script's hooks on or off. |
| 2 | `inspect` | 1 `query`: Query | Asks for a page of entities (the answer comes to `on_query`). |
| 3 | `entity_patch` | 1 `patch`: Patch | Changes one entity (`kind`, `id`, `fields`). |
| 4 | `damage_bloon` | 1 `id`: u64<br>2 `layer`: Option<u64> (optional)<br>3 `amount`: i32<br>4 `tower`: Option<u64> (optional) | Damages a bloon (`tower`: whose pop it is). |
| 5 | `transform_bloon` | 1 `id`: u64<br>2 `layer`: Option<u64> (optional)<br>3 `bloon`: String | Turns a bloon into another type. |
| 6 | `prop` | 1 `id`: String<br>2 `asset`: String<br>3 `pos`: [f32;3]<br>4 `rot`: f32 (optional)<br>5 `scale`: f32 (optional)<br>6 `anim`: String (optional)<br>7 `visible`: bool (optional) | Places or moves a 3D prop. |
| 7 | `remove_prop` | 1 `id`: String |  |
| 8 | `pick_map` | 1 `tag`: String<br>2 `prompt`: String (optional)<br>3 `player`: Option<u8> (optional) | Asks a player to pick a spot on the map (the answer comes to `on_map_pick`). |
| 9 | `cancel_pick` | 1 `player`: Option<u8> (optional) |  |
| 10 | `spawn_effect` | 1 `pos`: [f32;2]<br>2 `fx`: String<br>3 `scale`: f32 (optional) |  |
| 11 | `cash` | 1 `amount`: f64<br>2 `player`: Option<u8> (optional) | Adds cash (negative subtracts); `player`: whose wallet. |
| 12 | `lives` | 1 `value`: f64 | Sets lives. |
| 13 | `spawn` | 1 `name`: String<br>2 `count`: u32<br>3 `spacing`: f32<br>4 `path`: Option<u8> (optional)<br>5 `camo`: bool (optional)<br>6 `regrow`: bool (optional)<br>7 `fortified`: bool (optional) | Sends bloons; `path`: a track. |
| 14 | `place_tower` | 1 `tower`: String<br>2 `pos`: [f32;2]<br>3 `player`: Option<u8> (optional) | Buys and places a tower as the player would; `player`: bought by and owned by that player. |
| 15 | `end_match` | 1 `winner`: Option<u8> (optional)<br>2 `winners`: Option<Vec<u8>> (optional)<br>3 `losers`: Option<Vec<u8>> (optional) | Ends the match: `winner` / `winners` win, or `losers` lose (one of them; none: everyone loses). |
| 16 | `clear_bloons` |  |  |
| 17 | `reset_cooldowns` |  |  |
| 18 | `ui` | 1 `widget`: Widget | Shows a widget (`player`: to one player). |
| 19 | `remove_ui` | 1 `id`: String |  |
| 20 | `popup` | 1 `title`: String<br>2 `body`: String<br>3 `player`: Option<u8> (optional) |  |
| 21 | `camera` | 1 `eye`: [f32;3]<br>2 `yaw`: Option<f32> (optional)<br>3 `pitch`: Option<f32> (optional)<br>4 `fov`: f32 (optional)<br>5 `near`: f32 (optional)<br>6 `far`: f32 (optional)<br>7 `player`: Option<u8> (optional)<br>8 `blend_ticks`: u32 (optional)<br>9 `mode`: Mode (optional)<br>10 `sensitivity`: f32 (optional)<br>11 `pitch_min`: f32 (optional)<br>12 `pitch_max`: f32 (optional) | Sets the world camera (Unity coordinates, degrees). |
| 22 | `camera_reset` | 1 `player`: Option<u8> (optional) |  |
| 23 | `pointer_lock` | 1 `on`: bool<br>2 `player`: Option<u8> (optional) |  |
| 24 | `hero_xp` | 1 `tower`: u64<br>2 `amount`: f32 | Gives a hero xp as the game does (its xp scale and Monkey Knowledge bonus apply), levelling it up. |
| 40 | `fuse_towers` | 1 `base`: u64<br>2 `absorb`: u64<br>3 `player`: Option<u8> (optional) | Fuses tower `absorb` into tower `base` (needs a `fusion` content edit; `fusion_preview` says whether they can be); `player`: only that player's own towers. |
| 25 | `upgrade_tower` | 1 `tower`: u64<br>2 `path`: u8<br>3 `player`: Option<u8> (optional) | Buys a tower's next upgrade on `path` (0 top, 1 middle, 2 bottom; a hero's level: 0) as the player would; `player`: from that player's cash, their own tower only. |
| 50 | `swarm` | 1 `towers`: Vec<u64> (optional)<br>2 `on`: bool (optional)<br>3 `touch`: f32 (optional)<br>4 `speed`: f32 (optional)<br>5 `spacing`: f32 (optional)<br>6 `push`: f32 (optional)<br>7 `wrap`: f32 (optional)<br>8 `slowest`: f32 (optional)<br>9 `fastest`: f32 (optional) | Bloons leave the track and walk to the nearest of `towers` (ids, the leader first), keeping apart; the screen in play and the stock camera follow the leader. A bloon that touches a tower leaks (`before_leak`); a MOAB-class one rams: it costs what `before_leak` says, bounces `push` back and stays. `touch` is added to the radii, `speed` and `spacing` multiply theirs (then at least `slowest` and at most `fastest` units a second, before slows; 0: no limit), and one further than `wrap` from the leader comes in again on the other side (0: never). `on: false` ends it. |
| 51 | `spawn_at` | 1 `name`: String<br>2 `pos`: [f32;2]<br>3 `camo`: bool (optional)<br>4 `regrow`: bool (optional)<br>5 `fortified`: bool (optional) | Sends one bloon at a map point, now. It doesn't keep the round from ending. |
| 52 | `summon` | 1 `tower`: String<br>2 `pos`: [f32;2]<br>3 `player`: Option<u8> (optional) | Puts a tower down for nothing, wherever that is (water, another tower, past the map's edge); nothing if the game has no such tower. |
| 53 | `move_tower` | 1 `tower`: u64<br>2 `pos`: [f32;2]<br>3 `face`: bool (optional) | Moves a tower: at once, so a little each step makes it walk. `face`: it turns the way it goes, unless it attacked in the last half second. |
| 54 | `freeze` | 1 `on`: bool | Stops everything in the match (`on`), or lets it go on. Scripts still get buttons, keys and map picks, but no `on_tick`: whatever froze it has to end it from one of those. |
| 55 | `use_abilities` | 1 `tower`: u64 | Uses every ability of a tower that is ready and needs no target picked. |
| 56 | `start_round` |  | Starts the next round as the play button does (`before_round_start` isn't asked of the mod itself); nothing while one is on. |

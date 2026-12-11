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
| 126 | `tower.tier.top` | r | 2 | Upgrade tier. |
| 127 | `tower.tier.middle` | r | 2 | Upgrade tier. |
| 128 | `tower.tier.bottom` | r | 2 | Upgrade tier. |
| 129 | `tower.pops` | r | 2 | Pop count. |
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

## Decisions (`decide`)

| Id | Name | | api | |
|---|---|---|---|---|
| 0 | `cancel` | r | 2 | Non-zero cancels. |
| 1 | `unsubscribe` | r | 2 | Non-zero stops this hook. |
| 2 | `damage` | r | 2 | Damage. |
| 3 | `count` | r | 2 | Projectiles: integer 1 to 256. |
| 4 | `speed` | r | 2 | Speed. |
| 5 | `pierce` | r | 2 | Pierce. |
| 6 | `direction` | r | 2 | Direction. |
| 7 | `lives` | r | 2 | before_leak: lives it costs. |
| 8 | `skip` | r | 2 | before_fire: non-zero skips this shot. |
| 9 | `target` | r | 2 | before_fire: bloon reference to aim at. |

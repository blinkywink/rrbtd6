// Generated from renderer/src/mod_schema.rs by its `generated_files_are_current` test
// (RRBTD6_BLESS=1 rewrites it). Don't edit.

/// Field ids (`num`, `entity::get` / `set`).
pub mod id {
    /// Id (stable while it lives; children get new ones).
    pub const BLOON_ID: u32 = 10;
    /// Layer id; a write with a layer lands only on that layer.
    pub const BLOON_LAYER: u32 = 11;
    /// Health of the current layer: integer 1 to 1e9.
    pub const BLOON_HP: u32 = 12;
    /// Position: -2000 to 2000.
    pub const BLOON_X: u32 = 13;
    /// Position: -2000 to 2000.
    pub const BLOON_Y: u32 = 14;
    /// Distance along its track: 0 to 1e6.
    pub const BLOON_DISTANCE: u32 = 15;
    /// Track index: integer 0 to 255.
    pub const BLOON_PATH: u32 = 16;
    /// 1 for a MOAB-class bloon.
    pub const BLOON_IS_MOAB: u32 = 17;
    /// 1 holds it in place: 0 or 1.
    pub const BLOON_HOLD: u32 = 101;
    /// 1 while camo; write 0 to remove it (children too).
    pub const BLOON_CAMO: u32 = 102;
    /// 1 if fortified.
    pub const BLOON_FORTIFIED: u32 = 103;
    /// 1 if regrow.
    pub const BLOON_REGROW: u32 = 104;
    /// Its reference.
    pub const BLOON_REF: u32 = 105;
    /// Immunity bits: 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified, 128 regrow, 256 MOAB.
    pub const BLOON_PROPERTIES: u32 = 106;
    /// 1 if lead.
    pub const BLOON_LEAD: u32 = 107;
    /// 1 if black.
    pub const BLOON_BLACK: u32 = 108;
    /// 1 if white.
    pub const BLOON_WHITE: u32 = 109;
    /// 1 if black and white.
    pub const BLOON_ZEBRA: u32 = 110;
    /// 1 if purple.
    pub const BLOON_PURPLE: u32 = 111;
    /// 1 while frozen.
    pub const BLOON_FROZEN: u32 = 112;
    /// Id.
    pub const TOWER_ID: u32 = 120;
    /// Position.
    pub const TOWER_X: u32 = 121;
    /// Position.
    pub const TOWER_Y: u32 = 122;
    /// 0 First, 1 Last, 2 Close, 3 Strong, 4 Point; -1 another mode.
    pub const TOWER_TARGET: u32 = 123;
    /// Its target point (its position if none): -1000 to 1000.
    pub const TOWER_POINT_X: u32 = 124;
    /// Its target point (its position if none): -1000 to 1000.
    pub const TOWER_POINT_Y: u32 = 125;
    /// Upgrade tier (a hero's level).
    pub const TOWER_TIER_TOP: u32 = 126;
    /// Upgrade tier.
    pub const TOWER_TIER_MIDDLE: u32 = 127;
    /// Upgrade tier.
    pub const TOWER_TIER_BOTTOM: u32 = 128;
    /// Pop count.
    pub const TOWER_POPS: u32 = 129;
    /// A hero's xp toward its next level (its level is `tower.tier.top`); 0 for other towers.
    pub const TOWER_HERO_XP: u32 = 130;
    /// The xp its next level costs; 0 at its last level or not a hero.
    pub const TOWER_HERO_NEXT_XP: u32 = 131;
    /// Its last level; 0 for other towers.
    pub const TOWER_HERO_MAX_LEVEL: u32 = 132;
    /// Its hero's xp scale (xp gained x this, before `tower.hero.xp_rate`); 0 for other towers.
    pub const TOWER_HERO_XP_SCALE: u32 = 133;
    /// A mod's multiplier on the xp a hero gains: 0 to 100 (1 normally; other towers keep it but gain none).
    pub const TOWER_HERO_XP_RATE: u32 = 134;
    /// Its crosspath rule: paths it may use, 1 to 3 (the game's: 2). A combination also needs a state (`crosspath` content edit).
    pub const TOWER_CROSSPATH_PATHS: u32 = 136;
    /// Its crosspath rule: paths that may go above `tower.crosspath.above`, 0 to 3 (the game's: 1).
    pub const TOWER_CROSSPATH_HIGH: u32 = 137;
    /// Its crosspath rule: the tier `tower.crosspath.high` counts paths above, 0 to 5 (the game's: 2).
    pub const TOWER_CROSSPATH_ABOVE: u32 = 138;
    /// How many abilities it has now (`ability` helper: index 0 up).
    pub const TOWER_ABILITIES: u32 = 135;
    /// Owner's co-op slot.
    pub const TOWER_PLAYER: u32 = 191;
    /// Id.
    pub const PROJECTILE_ID: u32 = 140;
    /// The tower's id.
    pub const PROJECTILE_OWNER: u32 = 141;
    /// Position.
    pub const PROJECTILE_X: u32 = 142;
    /// Position.
    pub const PROJECTILE_Y: u32 = 143;
    /// Velocity: -1e5 to 1e5.
    pub const PROJECTILE_VELOCITY_X: u32 = 144;
    /// Velocity: -1e5 to 1e5.
    pub const PROJECTILE_VELOCITY_Y: u32 = 145;
    /// Damage: 0 to 1e9.
    pub const PROJECTILE_DAMAGE: u32 = 146;
    /// Pierce left: 0 to 1e9.
    pub const PROJECTILE_PIERCE: u32 = 147;
    /// Seconds left: 0 to 3600.
    pub const PROJECTILE_REMAINING: u32 = 148;
    /// The acting player's cash.
    pub const CASH: u32 = 0;
    /// Lives.
    pub const LIVES: u32 = 1;
    /// Round.
    pub const ROUND: u32 = 2;
    /// Simulation steps so far.
    pub const TICK: u32 = 3;
    /// Bloons popped.
    pub const POPPED: u32 = 4;
    /// Towers placed.
    pub const TOWER_COUNT: u32 = 5;
    /// Bloons on the map.
    pub const BLOON_COUNT: u32 = 6;
    /// 1 in sandbox.
    pub const SANDBOX: u32 = 7;
    /// before_damage / before_fire: damage.
    pub const EVENT_DAMAGE: u32 = 20;
    /// before_fire: the tower's id.
    pub const EVENT_OWNER: u32 = 21;
    /// before_fire: where it fires from.
    pub const EVENT_X: u32 = 22;
    /// before_fire: where it fires from.
    pub const EVENT_Y: u32 = 23;
    /// before_fire: direction.
    pub const EVENT_DIRECTION: u32 = 24;
    /// before_fire: projectiles.
    pub const EVENT_COUNT: u32 = 25;
    /// before_fire: speed.
    pub const EVENT_SPEED: u32 = 26;
    /// before_fire: pierce.
    pub const EVENT_PIERCE: u32 = 27;
    /// The event's bloon reference (before_fire: its target).
    pub const EVENT_REF: u32 = 100;
    /// 0 attack, 1 ability, 2 damage over time, 3 status, 4 mod.
    pub const SOURCE_CAUSE: u32 = 160;
    /// Reference.
    pub const SOURCE_ATTACKER: u32 = 161;
    /// Reference.
    pub const SOURCE_TOWER: u32 = 162;
    /// Reference.
    pub const SOURCE_PROJECTILE: u32 = 163;
    /// Tier.
    pub const SOURCE_TIER_TOP: u32 = 164;
    /// Tier.
    pub const SOURCE_TIER_MIDDLE: u32 = 165;
    /// Tier.
    pub const SOURCE_TIER_BOTTOM: u32 = 166;
    /// 1 for a paragon.
    pub const SOURCE_PARAGON: u32 = 167;
    /// on_hit: effects without damage.
    pub const EVENT_STATUS_ONLY: u32 = 170;
    /// before_leak: lives it costs.
    pub const EVENT_LIVES: u32 = 171;
    /// on_bloon_gone / on_projectile_end: reason.
    pub const EVENT_REASON: u32 = 172;
    /// Input: the player.
    pub const EVENT_PLAYER: u32 = 173;
    /// Input: action.
    pub const EVENT_ACTION: u32 = 174;
    /// on_key: key code.
    pub const EVENT_CODE: u32 = 175;
    /// Input: modifier bits.
    pub const EVENT_MODS: u32 = 176;
    /// on_mouse: button.
    pub const EVENT_BUTTON: u32 = 177;
    /// on_mouse: screen position.
    pub const EVENT_SCREEN_X: u32 = 178;
    /// on_mouse: screen position.
    pub const EVENT_SCREEN_Y: u32 = 179;
    /// on_mouse: 1 over the map.
    pub const EVENT_OVER_MAP: u32 = 180;
    /// on_mouse: wheel.
    pub const EVENT_WHEEL_X: u32 = 181;
    /// on_mouse: wheel.
    pub const EVENT_WHEEL_Y: u32 = 182;
    /// Input: dropped events.
    pub const EVENT_DROPPED: u32 = 183;
    /// Pointer lock: yaw.
    pub const EVENT_LOOK_YAW: u32 = 184;
    /// Pointer lock: pitch.
    pub const EVENT_LOOK_PITCH: u32 = 185;
    /// Pointer lock: x movement.
    pub const EVENT_DX: u32 = 186;
    /// Pointer lock: y movement.
    pub const EVENT_DY: u32 = 187;
    /// The source's co-op slot (-1 none).
    pub const SOURCE_PLAYER: u32 = 188;
    /// The event bloon's track (-1 none).
    pub const EVENT_PATH: u32 = 189;
    /// The acting player (-1 the step's own work).
    pub const PLAYER: u32 = 190;
    /// Status events: its stacks.
    pub const EVENT_STACKS: u32 = 192;
    /// Upgrade hooks: 1 for a paragon.
    pub const EVENT_PARAGON: u32 = 193;
    /// Placing / upgrading: the cost.
    pub const EVENT_COST: u32 = 194;
    /// Round hooks: the round.
    pub const EVENT_ROUND: u32 = 195;
    /// The event's entity id (bloon, projectile, tower).
    pub const EVENT_ID: u32 = 196;
    /// Bloon events: the layer.
    pub const EVENT_LAYER: u32 = 197;
    /// `on_tick`: player 0's look (look mode).
    pub const EVENT_LOOKS_0_YAW: u32 = 210;
    /// 
    pub const EVENT_LOOKS_0_PITCH: u32 = 211;
    /// Player 1's.
    pub const EVENT_LOOKS_1_YAW: u32 = 212;
    /// 
    pub const EVENT_LOOKS_1_PITCH: u32 = 213;
    /// Player 2's.
    pub const EVENT_LOOKS_2_YAW: u32 = 214;
    /// 
    pub const EVENT_LOOKS_2_PITCH: u32 = 215;
    /// Player 3's.
    pub const EVENT_LOOKS_3_YAW: u32 = 216;
    /// 
    pub const EVENT_LOOKS_3_PITCH: u32 = 217;
    /// The bloon type's name.
    pub const EVENT_BLOON: u32 = 200;
    /// The tower type's name.
    pub const EVENT_TOWER: u32 = 201;
    /// The key's name.
    pub const EVENT_KEY: u32 = 202;
    /// The name (an ability's, a widget action's).
    pub const EVENT_NAME: u32 = 203;
    /// Why it happened (`on_bloon_gone`, `on_projectile_end`).
    pub const EVENT_REASON_NAME: u32 = 204;
    /// The status.
    pub const EVENT_STATUS: u32 = 205;
    /// The ability.
    pub const EVENT_ABILITY: u32 = 206;
    /// The tag (a pick's, a query's, an ability's).
    pub const EVENT_TAG: u32 = 207;
}
/// `decide` ids.
pub mod decide_id {
    /// Non-zero cancels.
    pub const CANCEL: u32 = 0;
    /// Non-zero stops this hook.
    pub const UNSUBSCRIBE: u32 = 1;
    /// Damage.
    pub const DAMAGE: u32 = 2;
    /// Projectiles: integer 1 to 256.
    pub const COUNT: u32 = 3;
    /// Speed.
    pub const SPEED: u32 = 4;
    /// Pierce.
    pub const PIERCE: u32 = 5;
    /// Direction.
    pub const DIRECTION: u32 = 6;
    /// before_leak: lives it costs.
    pub const LIVES: u32 = 7;
    /// before_fire: non-zero skips this shot.
    pub const SKIP: u32 = 8;
    /// before_fire: bloon reference to aim at.
    pub const TARGET: u32 = 9;
}
/// A bloon's fields by reference: None once it is gone. Writes are queued (`entity::set`).
pub mod bloon_ref {
    use crate::entity::{get, set, Ref};
    /// Id (stable while it lives; children get new ones).
    pub fn id(r: Ref) -> Option<f64> { get(r, super::id::BLOON_ID) }
    /// Layer id; a write with a layer lands only on that layer.
    pub fn layer(r: Ref) -> Option<f64> { get(r, super::id::BLOON_LAYER) }
    /// Health of the current layer: integer 1 to 1e9.
    pub fn hp(r: Ref) -> Option<f64> { get(r, super::id::BLOON_HP) }
    /// Writes `hp` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_hp(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_HP, v) }
    /// Position: -2000 to 2000.
    pub fn x(r: Ref) -> Option<f64> { get(r, super::id::BLOON_X) }
    /// Writes `x` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_x(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_X, v) }
    /// Position: -2000 to 2000.
    pub fn y(r: Ref) -> Option<f64> { get(r, super::id::BLOON_Y) }
    /// Writes `y` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_y(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_Y, v) }
    /// Distance along its track: 0 to 1e6.
    pub fn distance(r: Ref) -> Option<f64> { get(r, super::id::BLOON_DISTANCE) }
    /// Writes `distance` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_distance(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_DISTANCE, v) }
    /// Track index: integer 0 to 255.
    pub fn path(r: Ref) -> Option<f64> { get(r, super::id::BLOON_PATH) }
    /// Writes `path` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_path(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_PATH, v) }
    /// 1 for a MOAB-class bloon.
    pub fn is_moab(r: Ref) -> Option<f64> { get(r, super::id::BLOON_IS_MOAB) }
    /// 1 holds it in place: 0 or 1.
    pub fn hold(r: Ref) -> Option<f64> { get(r, super::id::BLOON_HOLD) }
    /// Writes `hold` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_hold(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_HOLD, v) }
    /// 1 while camo; write 0 to remove it (children too).
    pub fn camo(r: Ref) -> Option<f64> { get(r, super::id::BLOON_CAMO) }
    /// Writes `camo` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_camo(r: Ref, v: f64) -> u32 { set(r, super::id::BLOON_CAMO, v) }
    /// 1 if fortified.
    pub fn fortified(r: Ref) -> Option<f64> { get(r, super::id::BLOON_FORTIFIED) }
    /// 1 if regrow.
    pub fn regrow(r: Ref) -> Option<f64> { get(r, super::id::BLOON_REGROW) }
    /// Its reference.
    pub fn r#ref(r: Ref) -> Option<f64> { get(r, super::id::BLOON_REF) }
    /// Immunity bits: 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified, 128 regrow, 256 MOAB.
    pub fn properties(r: Ref) -> Option<f64> { get(r, super::id::BLOON_PROPERTIES) }
    /// 1 if lead.
    pub fn lead(r: Ref) -> Option<f64> { get(r, super::id::BLOON_LEAD) }
    /// 1 if black.
    pub fn black(r: Ref) -> Option<f64> { get(r, super::id::BLOON_BLACK) }
    /// 1 if white.
    pub fn white(r: Ref) -> Option<f64> { get(r, super::id::BLOON_WHITE) }
    /// 1 if black and white.
    pub fn zebra(r: Ref) -> Option<f64> { get(r, super::id::BLOON_ZEBRA) }
    /// 1 if purple.
    pub fn purple(r: Ref) -> Option<f64> { get(r, super::id::BLOON_PURPLE) }
    /// 1 while frozen.
    pub fn frozen(r: Ref) -> Option<f64> { get(r, super::id::BLOON_FROZEN) }
}
/// A tower's fields by reference: None once it is gone. Writes are queued (`entity::set`).
pub mod tower_ref {
    use crate::entity::{get, set, Ref};
    /// Id.
    pub fn id(r: Ref) -> Option<f64> { get(r, super::id::TOWER_ID) }
    /// Position.
    pub fn x(r: Ref) -> Option<f64> { get(r, super::id::TOWER_X) }
    /// Position.
    pub fn y(r: Ref) -> Option<f64> { get(r, super::id::TOWER_Y) }
    /// 0 First, 1 Last, 2 Close, 3 Strong, 4 Point; -1 another mode.
    pub fn target(r: Ref) -> Option<f64> { get(r, super::id::TOWER_TARGET) }
    /// Writes `target` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_target(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_TARGET, v) }
    /// Its target point (its position if none): -1000 to 1000.
    pub fn point_x(r: Ref) -> Option<f64> { get(r, super::id::TOWER_POINT_X) }
    /// Writes `point_x` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_point_x(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_POINT_X, v) }
    /// Its target point (its position if none): -1000 to 1000.
    pub fn point_y(r: Ref) -> Option<f64> { get(r, super::id::TOWER_POINT_Y) }
    /// Writes `point_y` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_point_y(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_POINT_Y, v) }
    /// Upgrade tier (a hero's level).
    pub fn tier_top(r: Ref) -> Option<f64> { get(r, super::id::TOWER_TIER_TOP) }
    /// Upgrade tier.
    pub fn tier_middle(r: Ref) -> Option<f64> { get(r, super::id::TOWER_TIER_MIDDLE) }
    /// Upgrade tier.
    pub fn tier_bottom(r: Ref) -> Option<f64> { get(r, super::id::TOWER_TIER_BOTTOM) }
    /// Pop count.
    pub fn pops(r: Ref) -> Option<f64> { get(r, super::id::TOWER_POPS) }
    /// A hero's xp toward its next level (its level is `tower.tier.top`); 0 for other towers.
    pub fn hero_xp(r: Ref) -> Option<f64> { get(r, super::id::TOWER_HERO_XP) }
    /// The xp its next level costs; 0 at its last level or not a hero.
    pub fn hero_next_xp(r: Ref) -> Option<f64> { get(r, super::id::TOWER_HERO_NEXT_XP) }
    /// Its last level; 0 for other towers.
    pub fn hero_max_level(r: Ref) -> Option<f64> { get(r, super::id::TOWER_HERO_MAX_LEVEL) }
    /// Its hero's xp scale (xp gained x this, before `tower.hero.xp_rate`); 0 for other towers.
    pub fn hero_xp_scale(r: Ref) -> Option<f64> { get(r, super::id::TOWER_HERO_XP_SCALE) }
    /// A mod's multiplier on the xp a hero gains: 0 to 100 (1 normally; other towers keep it but gain none).
    pub fn hero_xp_rate(r: Ref) -> Option<f64> { get(r, super::id::TOWER_HERO_XP_RATE) }
    /// Writes `hero_xp_rate` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_hero_xp_rate(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_HERO_XP_RATE, v) }
    /// Its crosspath rule: paths it may use, 1 to 3 (the game's: 2). A combination also needs a state (`crosspath` content edit).
    pub fn crosspath_paths(r: Ref) -> Option<f64> { get(r, super::id::TOWER_CROSSPATH_PATHS) }
    /// Writes `crosspath_paths` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_crosspath_paths(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_CROSSPATH_PATHS, v) }
    /// Its crosspath rule: paths that may go above `tower.crosspath.above`, 0 to 3 (the game's: 1).
    pub fn crosspath_high(r: Ref) -> Option<f64> { get(r, super::id::TOWER_CROSSPATH_HIGH) }
    /// Writes `crosspath_high` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_crosspath_high(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_CROSSPATH_HIGH, v) }
    /// Its crosspath rule: the tier `tower.crosspath.high` counts paths above, 0 to 5 (the game's: 2).
    pub fn crosspath_above(r: Ref) -> Option<f64> { get(r, super::id::TOWER_CROSSPATH_ABOVE) }
    /// Writes `crosspath_above` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_crosspath_above(r: Ref, v: f64) -> u32 { set(r, super::id::TOWER_CROSSPATH_ABOVE, v) }
    /// How many abilities it has now (`ability` helper: index 0 up).
    pub fn abilities(r: Ref) -> Option<f64> { get(r, super::id::TOWER_ABILITIES) }
    /// Owner's co-op slot.
    pub fn player(r: Ref) -> Option<f64> { get(r, super::id::TOWER_PLAYER) }
}
/// A projectile's fields by reference: None once it is gone. Writes are queued (`entity::set`).
pub mod projectile_ref {
    use crate::entity::{get, set, Ref};
    /// Id.
    pub fn id(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_ID) }
    /// The tower's id.
    pub fn owner(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_OWNER) }
    /// Position.
    pub fn x(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_X) }
    /// Position.
    pub fn y(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_Y) }
    /// Velocity: -1e5 to 1e5.
    pub fn velocity_x(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_VELOCITY_X) }
    /// Writes `velocity_x` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_velocity_x(r: Ref, v: f64) -> u32 { set(r, super::id::PROJECTILE_VELOCITY_X, v) }
    /// Velocity: -1e5 to 1e5.
    pub fn velocity_y(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_VELOCITY_Y) }
    /// Writes `velocity_y` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_velocity_y(r: Ref, v: f64) -> u32 { set(r, super::id::PROJECTILE_VELOCITY_Y, v) }
    /// Damage: 0 to 1e9.
    pub fn damage(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_DAMAGE) }
    /// Writes `damage` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_damage(r: Ref, v: f64) -> u32 { set(r, super::id::PROJECTILE_DAMAGE, v) }
    /// Pierce left: 0 to 1e9.
    pub fn pierce(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_PIERCE) }
    /// Writes `pierce` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_pierce(r: Ref, v: f64) -> u32 { set(r, super::id::PROJECTILE_PIERCE, v) }
    /// Seconds left: 0 to 3600.
    pub fn remaining(r: Ref) -> Option<f64> { get(r, super::id::PROJECTILE_REMAINING) }
    /// Writes `remaining` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.
    pub fn set_remaining(r: Ref, v: f64) -> u32 { set(r, super::id::PROJECTILE_REMAINING, v) }
}

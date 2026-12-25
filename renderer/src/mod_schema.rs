//! The mod field schema: one declared row per field a script can read (and maybe write). Rows
//! generate the name table, each entity kind's getter, write check and write effect, and the
//! files outside the engine that list fields (the Rust SDK's accessors, the field reference
//! page). A test (`generated_files_are_current`) fails when those files are stale; run it with
//! `RRBTD6_BLESS=1` to rewrite them. Design: `docs/dev/research/mod-schema.md`.
//!
//! Ids only grow: a mod built against an older SDK keeps reading the same fields after the
//! engine adds new ones, so it never needs rebuilding for that. (Ids also feed the co-op digest,
//! through queued writes.) `mod_schema.lock` records every id; the test refuses a changed or
//! missing line, and `RRBTD6_BLESS=1` adds new ones. Retiring a field is a deliberate lock edit.
//!
//! Three kinds of row:
//! - entity fields (`bloon.*`, `tower.*`, `projectile.*`): getter and optional write, generated
//!   here; `entity_get` / `entity_set`, Rhai `get` / `set`, `entity_rows`, and `num` for a hook's
//!   bloon.
//! - context fields (the match, the event, its source): metadata only; their values depend on
//!   the hook's payload and stay in `mod_runtime::GameView::num`.
//! - decisions (`decide`'s ids): metadata only; a separate id space.
use crate::data::BloonDef;
use crate::game::{Bloon, Game, Projectile, Tower};
use crate::mod_entities::Fields;
use crate::mod_refs::{make, BLACK, BLOON, FROZEN, LEAD, PROJECTILE, PURPLE, TOWER, WHITE};

/// What a write does once the boundary applies it.
pub enum Apply { Patch(Fields), RemoveCamo }
fn patch(f: impl FnOnce(&mut Fields)) -> Apply { let mut x = Fields::default(); f(&mut x); Apply::Patch(x) }
fn int(v: f64) -> bool { v.fract() == 0.0 }
fn bits(b: &Bloon, d: &BloonDef) -> u32 { crate::mod_refs::bloon_bits_of(b, d) }
fn b01(v: bool) -> f64 { v as u8 as f64 }
fn hero<'a>(g: &'a Game, t: &Tower) -> Option<&'a crate::data::HeroDef> { g.hero_def(t.def) }
fn rule(g: &Game, t: &Tower) -> crate::data::Crosspath {
    t.mod_crosspath.or_else(|| g.tower_tiers[t.def].as_ref().and_then(|tt| tt.crosspath)).unwrap_or(crate::data::Crosspath::GAME)
}
// (Closures through generic functions, so a row's `|(g, b, d)|` needs no types written.)
fn read<C>(c: C, f: impl FnOnce(C) -> f64) -> f64 { f(c) }
fn check(v: f64, f: impl FnOnce(f64) -> bool) -> bool { f(v) }
fn write<C>(c: C, x: f64, f: impl FnOnce(C, f64) -> Apply) -> Apply { f(c, x) }

#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope { Bloon, Tower, Projectile, Match, Event, Source, Decide, Text }
impl Scope {
    #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
    pub fn label(self) -> &'static str {
        ["bloon", "tower", "projectile", "match", "event", "source", "decide", "text"][self as usize]
    }
    pub fn entity_kind(self) -> Option<u8> {
        match self { Self::Bloon => Some(BLOON), Self::Tower => Some(TOWER), Self::Projectile => Some(PROJECTILE), _ => None }
    }
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `paths`: where a value lives in an event's payload (JSON pointers, first found wins), for the
/// rows `num` / `event_text` read from it generically.
pub struct FieldInfo { pub id: u32, pub name: &'static str, pub scope: Scope, pub settable: bool, pub doc: &'static str, pub paths: &'static [&'static str] }
impl FieldInfo {
    #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
    /// The manifest `api_version` a script needs to read it with `num` (ids below 100 are api 1's).
    /// (`decide`: 0-6 are api 1's, `lives` / `skip` / `target` api 2's.)
    pub fn api(&self) -> u32 {
        let first_api2 = if self.scope == Scope::Decide { 7 } else { crate::mod_refs::EVENT_REF };
        if self.id < first_api2 { 1 } else { 2 }
    }
}

/// One entity kind's rows. `$ctx` builds what a getter sees from (game, index); `$cur` what a
/// write needs of the entity's current state (the other coordinate of a pair).
macro_rules! entity_fields {
    ($m:ident, $scope:ident, ctx |$cg:ident, $ci:ident| $ctx:expr, cur |$ug:ident, $ui:ident| $cur:expr;
     $( $id:literal $name:literal $doc:literal => get $get:expr $(, set $ok:expr => $apply:expr)? ;)*) => {
        pub mod $m {
            use super::*;
            pub const FIELDS: &[FieldInfo] = &[$(FieldInfo { id: $id, name: $name, scope: Scope::$scope, settable: entity_fields!(@has $($ok)?), doc: $doc, paths: &[] }),*];
            pub fn get(g: &Game, i: usize, field: u32) -> Option<f64> {
                let ($cg, $ci) = (g, i);
                match field { $($id => Some(read($ctx, $get)),)* _ => None }
            }
            /// Whether `v` may be written (checked when queued; the entity again when applied).
            pub fn settable(field: u32, v: f64) -> bool {
                v.is_finite() && match field { $($( $id => check(v, $ok), )?)* _ => false }
            }
            /// The write's effect on the entity at `i`; None for a field that can't be written.
            #[allow(unused_variables)]
            pub fn apply(g: &Game, i: usize, field: u32, value: f64) -> Option<Apply> {
                let ($ug, $ui) = (g, i);
                match field { $($( $id => Some(write($cur, value, $apply)), )?)* _ => None }
            }
        }
    };
    (@has $ok:expr) => { true };
    (@has) => { false };
}

entity_fields! { bloon, Bloon, ctx |g, i| (g, &g.bloons[i], &g.defs[g.bloons[i].kind]), cur |g, i| g.bloons[i].pos;
    10 "bloon.id" "Id (stable while it lives; children get new ones)." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.id as f64;
    11 "bloon.layer" "Layer id; a write with a layer lands only on that layer." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.layer as f64;
    12 "bloon.hp" "Health of the current layer: integer 1 to 1e9." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.hp as f64,
        set |v| int(v) && (1.0..=1e9).contains(&v) => |_, x| patch(|f| f.hp = Some(x as i32));
    13 "bloon.x" "Position: -2000 to 2000." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.pos[0] as f64,
        set |v| v.abs() <= 2000.0 => |pos: [f32; 2], x| patch(|f| f.position = Some([x as f32, pos[1]]));
    14 "bloon.y" "Position: -2000 to 2000." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.pos[1] as f64,
        set |v| v.abs() <= 2000.0 => |pos: [f32; 2], x| patch(|f| f.position = Some([pos[0], x as f32]));
    15 "bloon.distance" "Distance along its track: 0 to 1e6." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.dist as f64,
        set |v| (0.0..=1e6).contains(&v) => |_, x| patch(|f| f.distance = Some(x as f32));
    16 "bloon.path" "Track index: integer 0 to 255." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b.path as f64,
        set |v| int(v) && (0.0..=255.0).contains(&v) => |_, x| patch(|f| f.path = Some(x as u8));
    17 "bloon.is_moab" "1 for a MOAB-class bloon." => get |(_, _, d): (&Game, &Bloon, &BloonDef)| b01(d.is_moab);
    101 "bloon.hold" "1 holds it in place: 0 or 1." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| b01(b.mod_hold.is_some()),
        set |v| v == 0.0 || v == 1.0 => |_, x| patch(|f| f.hold = Some(x != 0.0));
    // Camo can be removed (as RemoveBloonModifiers does), not added.
    102 "bloon.camo" "1 while camo; write 0 to remove it (children too)." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(b.camo(d)),
        set |v| v == 0.0 => |_, _| Apply::RemoveCamo;
    103 "bloon.fortified" "1 if fortified." => get |(_, _, d): (&Game, &Bloon, &BloonDef)| b01(d.tags.iter().any(|t| t == "Fortified"));
    104 "bloon.regrow" "1 if regrow." => get |(_, _, d): (&Game, &Bloon, &BloonDef)| b01(d.grow.is_some());
    105 "bloon.ref" "Its reference." => get |(_, b, _): (&Game, &Bloon, &BloonDef)| make(BLOON, b.id) as f64;
    106 "bloon.properties" "Immunity bits: 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified, 128 regrow, 256 MOAB." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| bits(b, d) as f64;
    107 "bloon.lead" "1 if lead." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & LEAD != 0);
    108 "bloon.black" "1 if black." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & BLACK != 0);
    109 "bloon.white" "1 if white." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & WHITE != 0);
    110 "bloon.zebra" "1 if black and white." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & 6 == 6);
    111 "bloon.purple" "1 if purple." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & PURPLE != 0);
    112 "bloon.frozen" "1 while frozen." => get |(_, b, d): (&Game, &Bloon, &BloonDef)| b01(bits(b, d) & FROZEN != 0);
}

/// `tower.target`'s numbers.
pub const TARGETS: [crate::game::TargetMode; 5] = {
    use crate::game::TargetMode::*;
    [First, Last, Close, Strong, Point]
};
entity_fields! { tower, Tower, ctx |g, i| (g, &g.towers[i]), cur |g, i| { let t = &g.towers[i]; t.point.unwrap_or(t.pos) };
    120 "tower.id" "Id." => get |(_, t): (&Game, &Tower)| t.id as f64;
    121 "tower.x" "Position." => get |(_, t): (&Game, &Tower)| t.pos[0] as f64;
    122 "tower.y" "Position." => get |(_, t): (&Game, &Tower)| t.pos[1] as f64;
    123 "tower.target" "0 First, 1 Last, 2 Close, 3 Strong, 4 Point; -1 another mode." => get |(_, t): (&Game, &Tower)| TARGETS.iter().position(|m| *m == t.target).map_or(-1.0, |i| i as f64),
        set |v| int(v) && (0.0..TARGETS.len() as f64).contains(&v) => |_, x| patch(|f| f.target = Some(crate::mod_refs::target_label(x).to_owned()));
    124 "tower.point.x" "Its target point (its position if none): -1000 to 1000." => get |(_, t): (&Game, &Tower)| t.point.map_or(t.pos[0], |p| p[0]) as f64,
        set |v| v.abs() <= 1000.0 => |p: [f32; 2], x| patch(|f| f.point = Some([x as f32, p[1]]));
    125 "tower.point.y" "Its target point (its position if none): -1000 to 1000." => get |(_, t): (&Game, &Tower)| t.point.map_or(t.pos[1], |p| p[1]) as f64,
        set |v| v.abs() <= 1000.0 => |p: [f32; 2], x| patch(|f| f.point = Some([p[0], x as f32]));
    126 "tower.tier.top" "Upgrade tier (a hero's level)." => get |(_, t): (&Game, &Tower)| t.tiers[0] as f64;
    127 "tower.tier.middle" "Upgrade tier." => get |(_, t): (&Game, &Tower)| t.tiers[1] as f64;
    128 "tower.tier.bottom" "Upgrade tier." => get |(_, t): (&Game, &Tower)| t.tiers[2] as f64;
    129 "tower.pops" "Pop count." => get |(_, t): (&Game, &Tower)| t.pops as f64;
    130 "tower.hero.xp" "A hero's xp toward its next level (its level is `tower.tier.top`); 0 for other towers." => get |(_, t): (&Game, &Tower)| t.xp as f64;
    131 "tower.hero.next_xp" "The xp its next level costs; 0 at its last level or not a hero." => get |(g, t): (&Game, &Tower)| hero(g, t).and_then(|h| h.levels.iter().find(|l| l.level == t.tiers[0] + 1)).map_or(0.0, |l| l.xp as f64);
    132 "tower.hero.max_level" "Its last level; 0 for other towers." => get |(g, t): (&Game, &Tower)| hero(g, t).map_or(0.0, |h| h.levels.iter().map(|l| l.level).max().unwrap_or(1) as f64);
    133 "tower.hero.xp_scale" "Its hero's xp scale (xp gained x this, before `tower.hero.xp_rate`); 0 for other towers." => get |(g, t): (&Game, &Tower)| hero(g, t).map_or(0.0, |h| h.xp_scale as f64);
    134 "tower.hero.xp_rate" "A mod's multiplier on the xp a hero gains: 0 to 100 (1 normally; other towers keep it but gain none)." => get |(_, t): (&Game, &Tower)| t.mod_xp_rate as f64,
        set |v| (0.0..=100.0).contains(&v) => |_, x| patch(|f| f.xp_rate = Some(x as f32));
    136 "tower.crosspath.paths" "Its crosspath rule: paths it may use, 1 to 3 (the game's: 2). A combination also needs a state (`crosspath` content edit)." => get |(g, t): (&Game, &Tower)| rule(g, t).paths as f64,
        set |v| int(v) && (1.0..=3.0).contains(&v) => |_, x| patch(|f| f.crosspath_paths = Some(x as u8));
    137 "tower.crosspath.high" "Its crosspath rule: paths that may go above `tower.crosspath.above`, 0 to 3 (the game's: 1)." => get |(g, t): (&Game, &Tower)| rule(g, t).high as f64,
        set |v| int(v) && (0.0..=3.0).contains(&v) => |_, x| patch(|f| f.crosspath_high = Some(x as u8));
    138 "tower.crosspath.above" "Its crosspath rule: the tier `tower.crosspath.high` counts paths above, 0 to 5 (the game's: 2)." => get |(g, t): (&Game, &Tower)| rule(g, t).above as f64,
        set |v| int(v) && (0.0..=5.0).contains(&v) => |_, x| patch(|f| f.crosspath_above = Some(x as u8));
    135 "tower.abilities" "How many abilities it has now (`ability` helper: index 0 up)." => get |(g, t): (&Game, &Tower)| g.tier_of(t).map_or(0.0, |tr| tr.abilities.len() as f64);
    191 "tower.player" "Owner's co-op slot." => get |(g, t): (&Game, &Tower)| g.mod_tower_player(t.id) as f64;
}

entity_fields! { projectile, Projectile, ctx |g, i| (g, &g.projectiles[i]), cur |g, i| g.projectiles[i].vel;
    140 "projectile.id" "Id." => get |(_, p): (&Game, &Projectile)| p.uid as f64;
    141 "projectile.owner" "The tower's id." => get |(_, p): (&Game, &Projectile)| p.owner as f64;
    142 "projectile.x" "Position." => get |(_, p): (&Game, &Projectile)| p.pos[0] as f64;
    143 "projectile.y" "Position." => get |(_, p): (&Game, &Projectile)| p.pos[1] as f64;
    144 "projectile.velocity.x" "Velocity: -1e5 to 1e5." => get |(_, p): (&Game, &Projectile)| p.vel[0] as f64,
        set |v| v.abs() <= 1e5 => |vel: [f32; 2], x| patch(|f| f.velocity = Some([x as f32, vel[1]]));
    145 "projectile.velocity.y" "Velocity: -1e5 to 1e5." => get |(_, p): (&Game, &Projectile)| p.vel[1] as f64,
        set |v| v.abs() <= 1e5 => |vel: [f32; 2], x| patch(|f| f.velocity = Some([vel[0], x as f32]));
    146 "projectile.damage" "Damage: 0 to 1e9." => get |(_, p): (&Game, &Projectile)| p.spec.damage as f64,
        set |v| (0.0..=1e9).contains(&v) => |_, x| patch(|f| f.damage = Some(x as f32));
    147 "projectile.pierce" "Pierce left: 0 to 1e9." => get |(_, p): (&Game, &Projectile)| p.pierce as f64,
        set |v| (0.0..=1e9).contains(&v) => |_, x| patch(|f| f.pierce = Some(x as f32));
    148 "projectile.remaining" "Seconds left: 0 to 3600." => get |(_, p): (&Game, &Projectile)| p.frames_left as f64 / 60.0,
        set |v| (0.0..=3600.0).contains(&v) => |_, x| patch(|f| f.remaining = Some(x as f32));
}

macro_rules! info_rows {
    ($table:ident: $( $id:literal $scope:ident $name:literal $doc:literal $([$($p:literal),*])?; )*) => {
        #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
        pub const $table: &[FieldInfo] = &[$(FieldInfo { id: $id, name: $name, scope: Scope::$scope, settable: false, doc: $doc, paths: &[$($($p),*)?] }),*];
    };
}
// Values: `mod_runtime::GameView::num` (they depend on the hook).
info_rows! { CONTEXT:
    0 Match "cash" "The acting player's cash."; 1 Match "lives" "Lives."; 2 Match "round" "Round.";
    3 Match "tick" "Simulation steps so far."; 4 Match "popped" "Bloons popped."; 5 Match "tower_count" "Towers placed.";
    6 Match "bloon_count" "Bloons on the map."; 7 Match "sandbox" "1 in sandbox.";
    20 Event "event.damage" "before_damage / before_fire: damage."; 21 Event "event.owner" "before_fire: the tower's id.";
    22 Event "event.x" "before_fire: where it fires from."; 23 Event "event.y" "before_fire: where it fires from.";
    24 Event "event.direction" "before_fire: direction."; 25 Event "event.count" "before_fire: projectiles.";
    26 Event "event.speed" "before_fire: speed."; 27 Event "event.pierce" "before_fire: pierce.";
    100 Event "event.ref" "The event's bloon reference (before_fire: its target).";
    160 Source "source.cause" "0 attack, 1 ability, 2 damage over time, 3 status, 4 mod.";
    161 Source "source.attacker" "Reference."; 162 Source "source.tower" "Reference."; 163 Source "source.projectile" "Reference.";
    164 Source "source.tier.top" "Tier."; 165 Source "source.tier.middle" "Tier."; 166 Source "source.tier.bottom" "Tier.";
    167 Source "source.paragon" "1 for a paragon.";
    170 Event "event.status_only" "on_hit: effects without damage."; 171 Event "event.lives" "before_leak: lives it costs.";
    172 Event "event.reason" "on_bloon_gone / on_projectile_end: reason."; 173 Event "event.player" "Input: the player.";
    174 Event "event.action" "Input: action."; 175 Event "event.code" "on_key: key code."; 176 Event "event.mods" "Input: modifier bits.";
    177 Event "event.button" "on_mouse: button."; 178 Event "event.screen_x" "on_mouse: screen position."; 179 Event "event.screen_y" "on_mouse: screen position.";
    180 Event "event.over_map" "on_mouse: 1 over the map."; 181 Event "event.wheel_x" "on_mouse: wheel."; 182 Event "event.wheel_y" "on_mouse: wheel.";
    183 Event "event.dropped" "Input: dropped events."; 184 Event "event.look_yaw" "Pointer lock: yaw."; 185 Event "event.look_pitch" "Pointer lock: pitch.";
    186 Event "event.dx" "Pointer lock: x movement."; 187 Event "event.dy" "Pointer lock: y movement.";
    188 Source "source.player" "The source's co-op slot (-1 none)."; 189 Event "event.path" "The event bloon's track (-1 none).";
    190 Match "player" "The acting player (-1 the step's own work).";
    // (Read from the event's payload: `paths`.)
    192 Event "event.stacks" "Status events: its stacks." ["/stacks"];
    193 Event "event.paragon" "Upgrade hooks: 1 for a paragon." ["/paragon"];
    194 Event "event.cost" "Placing / upgrading: the cost." ["/cost"];
    195 Event "event.round" "Round hooks: the round." ["/round"];
    196 Event "event.id" "The event's entity id (bloon, projectile, tower)." ["/id", "/tower/id"];
    197 Event "event.layer" "Bloon events: the layer." ["/layer"];
    210 Event "event.looks.0.yaw" "`on_tick`: player 0's look (look mode)." ["/looks/0/0"]; 211 Event "event.looks.0.pitch" "" ["/looks/0/1"];
    212 Event "event.looks.1.yaw" "Player 1's." ["/looks/1/0"]; 213 Event "event.looks.1.pitch" "" ["/looks/1/1"];
    214 Event "event.looks.2.yaw" "Player 2's." ["/looks/2/0"]; 215 Event "event.looks.2.pitch" "" ["/looks/2/1"];
    216 Event "event.looks.3.yaw" "Player 3's." ["/looks/3/0"]; 217 Event "event.looks.3.pitch" "" ["/looks/3/1"];
}
// Text in an event (`event_text`): from the payload, or the hook's bloon's name.
info_rows! { TEXT:
    200 Text "event.bloon" "The bloon type's name." ["/bloon/bloon", "/bloon"];
    201 Text "event.tower" "The tower type's name." ["/tower/tower", "/tower"];
    202 Text "event.key" "The key's name." ["/key"];
    203 Text "event.name" "The name (an ability's, a widget action's)." ["/name"];
    204 Text "event.reason_name" "Why it happened (`on_bloon_gone`, `on_projectile_end`)." ["/reason"];
    205 Text "event.status" "The status." ["/status"];
    206 Text "event.ability" "The ability." ["/ability"];
    207 Text "event.tag" "The tag (a pick's, a query's, an ability's)." ["/tag"];
}
// `decide(id, value)`: what a `before_*` hook changes (`mod_wasm` "decide").
info_rows! { DECIDE:
    0 Decide "cancel" "Non-zero cancels."; 1 Decide "unsubscribe" "Non-zero stops this hook.";
    2 Decide "damage" "Damage."; 3 Decide "count" "Projectiles: integer 1 to 256."; 4 Decide "speed" "Speed.";
    5 Decide "pierce" "Pierce."; 6 Decide "direction" "Direction."; 7 Decide "lives" "before_leak: lives it costs.";
    8 Decide "skip" "before_fire: non-zero skips this shot."; 9 Decide "target" "before_fire: bloon reference to aim at.";
}

/// A field's id by name, at compile time (`const X: u32 = id("event.cost")`): a name that isn't a
/// row fails the build. For the engine's own event code (`mod_events::ev`).
pub const fn id(name: &str) -> u32 {
    const fn eq(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() { return false; }
        let mut i = 0;
        while i < a.len() { if a[i] != b[i] { return false; } i += 1; }
        true
    }
    let tables: [&[FieldInfo]; 5] = [bloon::FIELDS, tower::FIELDS, projectile::FIELDS, CONTEXT, TEXT];
    let mut t = 0;
    while t < tables.len() {
        let mut i = 0;
        while i < tables[t].len() { if eq(tables[t][i].name, name) { return tables[t][i].id; } i += 1; }
        t += 1;
    }
    panic!("no such mod field")
}
/// Every `num` / entity field (one id space; `DECIDE` is another).
pub fn all() -> impl Iterator<Item = &'static FieldInfo> {
    bloon::FIELDS.iter().chain(tower::FIELDS).chain(projectile::FIELDS).chain(CONTEXT).chain(TEXT)
}
/// A field's id by name (`field("bloon.hp")`, Rhai `get(r, "bloon.hp")`).
pub fn field_id(name: &str) -> Option<u32> {
    // (A generated `match` would be a jump table; ~70 names, resolved once a load for Wasm.)
    all().find(|f| f.name == name).map(|f| f.id)
}
pub fn info(id: u32) -> Option<&'static FieldInfo> { all().find(|f| f.id == id) }
/// The entity kind an entity field belongs to.
pub fn field_kind(id: u32) -> Option<u8> { info(id).and_then(|f| f.scope.entity_kind()) }
pub fn get(g: &Game, kind: u8, i: usize, field: u32) -> Option<f64> {
    match kind { BLOON => bloon::get(g, i, field), TOWER => tower::get(g, i, field), _ => projectile::get(g, i, field) }
}
pub fn settable(field: u32, v: f64) -> bool {
    match field_kind(field) { Some(BLOON) => bloon::settable(field, v), Some(TOWER) => tower::settable(field, v), Some(_) => projectile::settable(field, v), None => false }
}

// ---- Generated files ----

#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
fn ident(name: &str) -> String { name.replace('.', "_") }
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `mod_schema.lock`: every id ever given out, one line each.
pub fn lock() -> String {
    let mut out = String::from("# Generated from renderer/src/mod_schema.rs; ids are permanent (see its header).\n");
    for f in all().chain(DECIDE) { out += &format!("{} {} {} {}\n", f.scope.label(), f.id, f.name, if f.settable { "rw" } else { "r" }); }
    for h in crate::mod_helpers::HELPERS {
        let args: Vec<String> = h.args.iter().map(|(n, t)| format!("{n}:{t}")).collect();
        out += &format!("helper {} {}({}) -> {}\n", h.id, h.name, args.join(","), h.outputs.join(","));
    }
    for c in crate::mod_commands::SPECS {
        out += &format!("spec {} {}\n", c.id, c.op());
        for f in c.fields { out += &format!("spec {}.{} {}.{} {}\n", c.id, f.id, c.op(), f.name, f.ty.replace(' ', "")); }
    }
    for c in crate::mod_commands::COMMANDS {
        out += &format!("command {} {}\n", c.id, c.op());
        for f in c.fields { out += &format!("command {}.{} {}.{} {}\n", c.id, f.id, c.op(), f.name, f.ty.replace(' ', "")); }
    }
    out
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `tools/modsdk-rs/src/schema_gen.rs`: ids and typed entity accessors.
pub fn sdk_rust() -> String {
    let mut out = String::from("// Generated from renderer/src/mod_schema.rs by its `generated_files_are_current` test\n// (RRBTD6_BLESS=1 rewrites it). Don't edit.\n\n/// Field ids (`num`, `entity::get` / `set`).\npub mod id {\n");
    for f in all() { out += &format!("    /// {}\n    pub const {}: u32 = {};\n", f.doc, ident(f.name).to_uppercase(), f.id); }
    out += "}\n/// `decide` ids.\npub mod decide_id {\n";
    for f in DECIDE { out += &format!("    /// {}\n    pub const {}: u32 = {};\n", f.doc, f.name.to_uppercase(), f.id); }
    out += "}\n";
    for (m, rows) in [("bloon", bloon::FIELDS), ("tower", tower::FIELDS), ("projectile", projectile::FIELDS)] {
        out += &format!("/// A {m}'s fields by reference: None once it is gone. Writes are queued (`entity::set`).\npub mod {m}_ref {{\n    use crate::entity::{{get, set, Ref}};\n");
        for f in rows {
            let mut short = ident(f.name.split_once('.').unwrap().1);
            if ["ref", "type", "move", "match", "loop", "self", "use", "mod", "fn", "impl", "where", "in", "as"].contains(&short.as_str()) { short.insert_str(0, "r#"); }
            let k = ident(f.name).to_uppercase();
            out += &format!("    /// {}\n    pub fn {short}(r: Ref) -> Option<f64> {{ get(r, super::id::{k}) }}\n", f.doc);
            if f.settable { out += &format!("    /// Writes `{short}` (queued, like `entity::set`): `entity::OK`, `GONE` or `INVALID`.\n    pub fn set_{short}(r: Ref, v: f64) -> u32 {{ set(r, super::id::{k}, v) }}\n"); }
        }
        out += "}\n";
    }
    out
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// A command field's type in the SDK's builders: the argument type and the `Op` call writing it
/// (`v` is the value, `{id}` the field id). Anything else is a nested value built in a closure.
fn sdk_arg(ty: &str) -> (String, String) {
    let t = ty.replace(' ', "");
    let t = t.strip_prefix("Option<").and_then(|t| t.strip_suffix('>')).unwrap_or(&t).to_string();
    let (arg, call) = match t.as_str() {
        "f64" | "f32" => ("f64", "num({id}, {v})"),
        "u8" | "u16" | "u32" | "u64" | "i32" | "i64" => (t.as_str(), "int({id}, {v} as i64)"),
        "bool" => ("bool", "bool({id}, {v})"),
        "String" | "Mode" => ("&str", "str({id}, {v})"),
        "[f32;2]" => ("[f64; 2]", "nums({id}, &{v})"),
        "[f32;3]" => ("[f64; 3]", "nums({id}, &{v})"),
        "Vec<u8>" => ("&[u8]", "u8s({id}, {v})"),
        "Vec<u64>" => ("&[u64]", "ids({id}, {v})"),
        _ => ("impl FnOnce(Value) -> Value", "value({id}, {v})"),
    };
    (arg.to_string(), call.to_string())
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
fn rust_name(name: &str) -> String {
    if ["ref", "type", "move", "match", "loop", "self", "use", "mod", "fn", "impl", "where", "in", "as"].contains(&name) { format!("r#{name}") } else { name.to_string() }
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `tools/modsdk-rs/src/commands_gen.rs`: a typed builder per command, writing ids, not names.
pub fn sdk_commands() -> String {
    let mut out = String::from("// Generated from renderer/src/mod_commands.rs by mod_schema's `generated_files_are_current` test\n// (RRBTD6_BLESS=1 rewrites it). Don't edit.\n\nuse crate::{Op, Value};\n");
    for c in crate::mod_commands::COMMANDS {
        let (op, v) = (c.op(), c.variant);
        let required: Vec<_> = c.fields.iter().filter(|f| f.required).collect();
        let args: Vec<String> = required.iter().map(|f| format!("{}: {}", rust_name(f.name), sdk_arg(f.ty).0)).collect();
        let mut body = format!("Op::new({})", c.id);
        for f in &required { body += &format!(".{}", sdk_arg(f.ty).1.replace("{id}", &f.id.to_string()).replace("{v}", &rust_name(f.name))); }
        if !c.doc.is_empty() { for l in c.doc.trim().lines() { out += &format!("\n///{l}"); } } else { out += &format!("\n/// The `{op}` command."); }
        out += &format!("\npub fn {}({}) -> {v} {{ {v}({body}) }}\n", rust_name(&op), args.join(", "));
        out += &format!("/// The `{op}` command (id {}); `send` it.\n#[must_use]\npub struct {v}(Op);\nimpl {v} {{\n", c.id);
        for f in c.fields.iter().filter(|f| !f.required) {
            let (arg, call) = sdk_arg(f.ty);
            let doc: Vec<&str> = f.doc.trim().lines().filter(|l| !l.is_empty()).collect();
            if doc.is_empty() { out += &format!("    /// Sets `{}` (optional; it has a default).\n", f.name); }
            for l in doc { out += &format!("    ///{l}\n"); }
            out += &format!("    pub fn {}(self, v: {arg}) -> Self {{ {v}(self.0.{}) }}\n", rust_name(f.name), call.replace("{id}", &f.id.to_string()).replace("{v}", "v"));
        }
        out += "    /// Queues it; false (nothing queued) if the command buffer is full.\n    pub fn send(self) -> bool { self.0.send() }\n}\n";
    }
    out += "\n/// Spec ids (`query`, `visual_show`): the record's, then each field's.\npub mod spec {\n";
    for c in crate::mod_commands::SPECS {
        out += &format!("    /// The `{0}` spec's id.\n    pub const {1}: u16 = {2};\n    /// The `{0}` spec's field ids.\n    pub mod {0} {{\n", c.op(), c.op().to_uppercase(), c.id);
        for f in c.fields { out += &format!("        /// `{}`.\n        pub const {}: u16 = {};\n", f.name, f.name.to_uppercase(), f.id); }
        out += "    }\n";
    }
    out += "}\n";
    out
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `tools/modsdk-rs/src/helpers_gen.rs`: a typed function per read helper.
pub fn sdk_helpers() -> String {
    let mut out = String::from("// Generated from renderer/src/mod_helpers.rs by mod_schema's `generated_files_are_current` test\n// (RRBTD6_BLESS=1 rewrites it). Don't edit.\n\nuse crate::abi::host_helper;\nfn run<const N: usize>(id: u32, args: &[f64]) -> Option<[f64; N]> {\n    let mut out = [0.0; N];\n    let k = unsafe { host_helper(id, args.as_ptr(), args.len(), out.as_mut_ptr(), N) };\n    (k == N as i32).then_some(out)\n}\n");
    for h in crate::mod_helpers::HELPERS {
        let ty = |t: &str| match t { "u8" => "u8", "usize" => "u32", _ => "f64" };
        let args: Vec<String> = h.args.iter().map(|(n, t)| format!("{n}: {}", ty(t))).collect();
        let pass: Vec<String> = h.args.iter().map(|(n, _)| format!("{n} as f64")).collect();
        let n = h.outputs.len();
        out += "\n";
        for l in h.doc.trim().lines() { out += &format!("///{l}\n"); }
        if n == 1 {
            out += &format!("pub fn {}({}) -> Option<f64> {{ run::<1>({}, &[{}]).map(|o| o[0]) }}\n", h.name, args.join(", "), h.id, pass.join(", "));
        } else {
            let st: String = h.name.split('_').map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_ascii_uppercase().to_string() + c.as_str()) }).collect();
            let fields: Vec<String> = h.outputs.iter().map(|o| format!("\n    /// `{o}`.\n    pub {o}: f64,")).collect();
            let fill: Vec<String> = h.outputs.iter().enumerate().map(|(i, o)| format!("{o}: o[{i}]")).collect();
            out += &format!("pub fn {}({}) -> Option<{st}> {{ run::<{n}>({}, &[{}]).map(|o| {st} {{ {} }}) }}\n", h.name, args.join(", "), h.id, pass.join(", "), fill.join(", "));
            out += &format!("/// `{}`'s answer.\n#[derive(Clone, Copy, Debug, PartialEq)]\npub struct {st} {{{}\n}}\n", h.name, fields.concat());
        }
    }
    out
}
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
/// `mods/FIELDS.md`: the field reference.
pub fn reference() -> String {
    let mut out = String::from("<!-- Generated from renderer/src/mod_schema.rs; don't edit. -->\n# Mod fields\n\nRead with `num(id)` in a hook (api 1 for ids below 100), `get(r, name)` / `entity::get` on an\nentity reference (api 2). `rw` fields can be written with `set`; values outside the range are refused.\n");
    for (title, rows) in [("Bloon", bloon::FIELDS), ("Tower", tower::FIELDS), ("Projectile", projectile::FIELDS), ("Match, event and source", CONTEXT), ("Event text (`event_text`)", TEXT), ("Decisions (`decide`)", DECIDE)] {
        out += &format!("\n## {title}\n\n| Id | Name | | api | |\n|---|---|---|---|---|\n");
        for f in rows { out += &format!("| {} | `{}` | {} | {} | {} |\n", f.id, f.name, if f.settable { "rw" } else { "r" }, f.api(), f.doc); }
    }
    out += "\n## Read helpers (Wasm)\n\n`rtd6_mod::helpers::closest_point(x, y)`: numbers in, numbers out, by id (Rhai has the same helpers by name).\n\n| Id | Helper | Returns | |\n|---|---|---|---|\n";
    for h in crate::mod_helpers::HELPERS {
        let args: Vec<String> = h.args.iter().map(|(n, t)| format!("{n}: {t}")).collect();
        out += &format!("| {} | `{}({})` | {} | {} |\n", h.id, h.name, args.join(", "), h.outputs.join(", "), h.doc.trim());
    }
    out += "\n## Specs (`query`, `visual_show`)\n\nSent by number as commands are; Rhai passes a map.\n\n| Id | Spec | Fields (id name: type) | |\n|---|---|---|---|\n";
    for c in crate::mod_commands::SPECS {
        let fields: Vec<String> = c.fields.iter().map(|f| format!("{} `{}`: {}{}", f.id, f.name, f.ty.replace(' ', ""), if f.required { "" } else { " (optional)" })).collect();
        out += &format!("| {} | `{}` | {} | {} |\n", c.id, c.op(), fields.join("<br>"), c.doc.trim().replace('\n', " "));
    }
    out += "\n## Commands\n\nRhai: a map, `#{op: \"cash\", amount: 25}`. Rust: `cmd::cash(25.0).player(1).send()`, sent by number. Optional\nfields can be left out (each has a default).\n\n| Id | Command | Fields (id name: type) | |\n|---|---|---|---|\n";
    for c in crate::mod_commands::COMMANDS {
        let fields: Vec<String> = c.fields.iter().map(|f| format!("{} `{}`: {}{}", f.id, f.name, f.ty.replace(' ', ""), if f.required { "" } else { " (optional)" })).collect();
        out += &format!("| {} | `{}` | {} | {} |\n", c.id, c.op(), fields.join("<br>"), c.doc.trim());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests_support::game;
    use crate::mod_refs as m;
    use std::path::Path;

    /// The generated files, against the rows; `RRBTD6_BLESS=1` rewrites them. The lock never
    /// loses or changes a line.
    #[test]
    fn mod_schema_generated_files_are_current() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let bless = std::env::var_os("RRBTD6_BLESS").is_some();
        let lock_path = root.join("renderer/src/mod_schema.lock");
        let old = std::fs::read_to_string(&lock_path).unwrap_or_default();
        let new = lock();
        for line in old.lines().filter(|l| !l.starts_with('#')) {
            assert!(new.lines().any(|l| l == line), "mod_schema.lock line changed or removed: {line:?} (field ids are permanent)");
        }
        let mut stale = vec![];
        for (path, text) in [(lock_path, new), (root.join("tools/modsdk-rs/src/schema_gen.rs"), sdk_rust()), (root.join("tools/modsdk-rs/src/commands_gen.rs"), sdk_commands()), (root.join("tools/modsdk-rs/src/helpers_gen.rs"), sdk_helpers()), (root.join("mods/FIELDS.md"), reference())] {
            // Windows Git checkouts may use CRLF for generated text files.
            if std::fs::read_to_string(&path).is_ok_and(|s| s.replace("\r\n", "\n") == text) { continue; }
            if bless { std::fs::write(&path, text).unwrap() } else { stale.push(path.display().to_string()) }
        }
        assert!(stale.is_empty(), "stale generated files (run this test with RRBTD6_BLESS=1): {stale:?}");
    }

    #[test]
    fn mod_schema_ids_and_names_are_unique() {
        let mut ids: Vec<u32> = all().map(|f| f.id).collect();
        let mut names: Vec<&str> = all().map(|f| f.name).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        names.sort();
        names.dedup();
        assert_eq!((ids.len(), names.len()), (n, n));
        assert!(DECIDE.iter().enumerate().all(|(i, f)| f.id == i as u32));
        for f in all() { assert_eq!(field_id(f.name), Some(f.id)); }
        assert!(m::make(BLOON, 1) > 0);
    }

    /// Every writable row of every kind, through the real queue: the value reads back (as the
    /// getter rounds it) and a pair's other coordinate is untouched. New `rw` rows are covered
    /// without editing this.
    #[test]
    #[ignore = "requires locally extracted game data"]
    fn mod_schema_every_write_reads_back() {
        let mut g = game();
        let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
        g.cash = 1e12;
        for name in ["Red", "Zebra", "Lead", "Ceramic", "Moab", "Purple"] { assert!(g.debug_spawn(name, 3, 30.0), "{name}"); }
        for _ in 0..120 { g.step(); }
        let at = g.bloons[0].pos;
        let mut n = 0;
        'place: for dy in (-60..60).step_by(6) { for dx in (-60..60).step_by(6) { if g.place(dart, [at[0] + dx as f32, at[1] + dy as f32]) { n += 1; if n == 4 { break 'place; } } } }
        for _ in 0..600 { if !g.projectiles.is_empty() { break; } g.step(); }
        assert!(!g.towers.is_empty() && !g.projectiles.is_empty(), "need a tower and a projectile");
        let mut checked = 0;
        for (kind, rows) in [(BLOON, bloon::FIELDS), (TOWER, tower::FIELDS), (PROJECTILE, projectile::FIELDS)] {
            let r = match kind { BLOON => make(BLOON, g.bloons[0].id), TOWER => make(TOWER, g.towers[0].id), _ => make(PROJECTILE, g.projectiles[0].uid) };
            for f in rows.iter().filter(|f| f.settable) {
                let now = get(&g, kind, 0, f.id).unwrap();
                // An in-range value that changes it (else one that is allowed: camo only takes 0).
                // (A path must also be one of the map's tracks: the game's rule, past the row's.)
                let ok = |v: f64| settable(f.id, v) && (f.name != "bloon.path" || (v as usize) < g.tracks.len());
                let v = [1.0, 0.0, 2.0, 3.0, 120.5, 1.5].into_iter().filter(|&v| ok(v))
                    .find(|&v| v != now).or_else(|| [0.0, 1.0].into_iter().find(|&v| settable(f.id, v))).unwrap();
                let partner = f.name.strip_suffix(".x").map(|p| format!("{p}.y")).or_else(|| f.name.strip_suffix(".y").map(|p| format!("{p}.x")))
                    .and_then(|n| field_id(&n));
                let before = partner.map(|p| get(&g, kind, 0, p).unwrap());
                let mut w = g.clone();
                w.mod_runtime.writes.push(m::Write::Set { r, field: f.id, value: v, layer: 0 });
                w.mod_apply_writes();
                let got = get(&w, kind, 0, f.id).unwrap();
                // (A target point lands only on a tower that aims at points, `mod_entities`
                // `Patch::apply`; refused, the game must be untouched.)
                if f.name.starts_with("tower.point.") && !w.uses_point(0) && !w.has_point_attack(0) {
                    assert_eq!(w.coop_digest(), g.coop_digest(), "{} refused but changed the game", f.name);
                    checked += 1;
                    continue;
                }
                assert!((got - v).abs() <= 1e-4 * v.abs().max(1.0), "{} = {v}: reads {got}", f.name);
                if let (Some(p), Some(b)) = (partner, before) { assert_eq!(get(&w, kind, 0, p).unwrap().to_bits(), b.to_bits(), "{} moved {p}", f.name); }
                checked += 1;
            }
        }
        assert_eq!(checked, all().filter(|f| f.settable).count());
    }

    #[test]
    #[ignore = "requires locally extracted game data"]
    fn mod_schema_writes_leave_the_same_game_as_the_queue() {
        let mut g = game();
        for name in ["Red", "Zebra", "Lead", "Ceramic", "Moab", "Purple"] { assert!(g.debug_spawn(name, 3, 30.0), "{name}"); }
        for _ in 0..30 { g.step(); }
        assert!(g.bloons.len() >= 10);
        let writes = [(12, 3.0), (13, 120.5), (14, -40.0), (15, 300.0), (16, 0.0), (101, 1.0), (101, 0.0), (102, 0.0)];
        for i in [0, g.bloons.len() / 2, g.bloons.len() - 1] {
            for (field, value) in writes {
                let (id, layer) = (g.bloons[i].id, g.bloons[i].layer);
                let mut queued = g.clone();
                queued.mod_runtime.writes.push(m::Write::Set { r: make(BLOON, id), field, value, layer: 0 });
                queued.mod_apply_writes();
                let mut direct = g.clone();
                match bloon::apply(&direct, i, field, value).unwrap() {
                    Apply::Patch(f) => direct.mod_patch_bloon(id, Some(layer), &f),
                    Apply::RemoveCamo => direct.mod_remove_camo(i),
                }
                assert_eq!(queued.coop_digest(), direct.coop_digest(), "bloon {i} field {field} = {value}");
            }
        }
    }
}

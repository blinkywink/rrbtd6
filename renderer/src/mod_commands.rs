//! Script commands: one declaration per command (`commands!` below) gives it, and each of its
//! fields, a fixed number, a type and a default, and generates
//! - `Command`, the engine's type (`mod_runtime` validates and applies it);
//! - `build`, which makes a `Command` from (field id, value) pairs: from a Wasm module's command
//!   buffer (`mod_wire`, ids on the wire) or from a Rhai map (`from_json`, names turned into ids);
//! - `COMMANDS`, the table the generated files come from (the SDK's typed builders, the docs'
//!   table, the id lock: `mod_schema`).
//!
//! Ids are permanent once in `mod_schema.lock`: built mods name commands and fields by number.
//! A field's value is read with serde (`Source::value`), so a free-form one (a widget tree, an
//! entity query) is a nested value with its own keys, and every plain type needs no code here.
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::mod_entities::{Patch, Query};
use crate::mod_runtime::Widget;
use crate::mod_camera::{self as cam, Mode};

#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
pub struct CommandField { pub id: u16, pub name: &'static str, pub ty: &'static str, pub required: bool, pub doc: &'static str }
#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
pub struct CommandInfo { pub id: u16, pub variant: &'static str, pub doc: &'static str, pub fields: &'static [CommandField] }
impl CommandInfo {
    /// The name scripts use (`"place_tower"`).
    pub fn op(&self) -> String { snake(self.variant) }
}
pub fn snake(camel: &str) -> String {
    let mut out = String::new();
    for (i, c) in camel.chars().enumerate() {
        if c.is_ascii_uppercase() { if i > 0 { out.push('_'); } out.push(c.to_ascii_lowercase()); } else { out.push(c); }
    }
    out
}

/// Where a command's fields come from: its field ids in order, each followed by its value.
pub trait Source {
    fn key(&mut self) -> Result<Option<u16>, String>;
    fn value<T: DeserializeOwned>(&mut self) -> Result<T, String>;
}

macro_rules! records {
    ($E:ident, $TABLE:ident, $build:ident; $( $(#[doc = $doc:literal])* $id:literal $V:ident {
        $( $(#[doc = $fdoc:literal])* $fid:literal $f:ident : $t:ty $(= $def:expr)? ),* $(,)?
    } )*) => {
        #[derive(Clone, Debug)]
        pub enum $E { $( $(#[doc = $doc])* $V { $( $f: $t ),* }, )* }
        pub const $TABLE: &[CommandInfo] = &[$(CommandInfo {
            id: $id, variant: stringify!($V), doc: concat!($($doc),*),
            fields: &[$(CommandField { id: $fid, name: stringify!($f), ty: stringify!($t), required: records!(@required $($def)?), doc: concat!($($fdoc),*) }),*],
        }),*];
        /// Command `op` from `s`'s fields: every required one once, no unknown or repeated one.
        #[allow(unused_mut, unreachable_code)]
        pub fn $build<S: Source>(op: u16, s: &mut S) -> Result<$E, String> {
            match op {
                $($id => {
                    $( let mut $f: Option<$t> = None; )*
                    while let Some(key) = s.key()? {
                        match key {
                            $($fid => {
                                if $f.is_some() { return Err(format!("{}: {} given twice", snake(stringify!($V)), stringify!($f))); }
                                $f = Some(s.value::<$t>().map_err(|e| format!("{}.{}: {e}", snake(stringify!($V)), stringify!($f)))?);
                            })*
                            k => return Err(format!("{}: no field {k}", snake(stringify!($V)))),
                        }
                    }
                    Ok($E::$V { $( $f: match $f { Some(v) => v, None => records!(@default $V $f $($def)?) } ),* })
                })*
                _ => Err(format!("No {} {op}", snake(stringify!($E)))),
            }
        }
    };
    (@required $def:expr) => { false };
    (@required) => { true };
    (@default $V:ident $f:ident $def:expr) => { $def };
    (@default $V:ident $f:ident) => { return Err(format!("{}: {} is missing", snake(stringify!($V)), stringify!($f))) };
}

records! { Command, COMMANDS, build;
    /// Turns one of this script's hooks on or off.
    1 Listen { 1 event: String, 2 enabled: bool }
    /// Asks for a page of entities (the answer comes to `on_query`).
    2 Inspect { 1 query: Query }
    /// Changes one entity (`kind`, `id`, `fields`).
    3 EntityPatch { 1 patch: Patch }
    /// Damages a bloon (`tower`: whose pop it is).
    4 DamageBloon { 1 id: u64, 2 layer: Option<u64> = None, 3 amount: i32, 4 tower: Option<u64> = None }
    /// Turns a bloon into another type.
    5 TransformBloon { 1 id: u64, 2 layer: Option<u64> = None, 3 bloon: String }
    /// Places or moves a 3D prop.
    6 Prop { 1 id: String, 2 asset: String, 3 pos: [f32; 3], 4 rot: f32 = 0.0, 5 scale: f32 = 1.0, 6 anim: String = String::new(), 7 visible: bool = true }
    7 RemoveProp { 1 id: String }
    /// Asks a player to pick a spot on the map (the answer comes to `on_map_pick`).
    8 PickMap { 1 tag: String, 2 prompt: String = String::new(), 3 player: Option<u8> = None }
    9 CancelPick { 1 player: Option<u8> = None }
    10 SpawnEffect { 1 pos: [f32; 2], 2 fx: String, 3 scale: f32 = 1.0 }
    /// Adds cash (negative subtracts); `player`: whose wallet.
    11 Cash { 1 amount: f64, 2 player: Option<u8> = None }
    /// Sets lives.
    12 Lives { 1 value: f64 }
    /// Sends bloons; `path`: a track.
    13 Spawn { 1 name: String, 2 count: u32, 3 spacing: f32, 4 path: Option<u8> = None, 5 camo: bool = false, 6 regrow: bool = false, 7 fortified: bool = false }
    /// Buys and places a tower as the player would; `player`: bought by and owned by that player.
    14 PlaceTower { 1 tower: String, 2 pos: [f32; 2], 3 player: Option<u8> = None }
    /// Ends the match: `winner` / `winners` win, or `losers` lose (one of them; none: everyone loses).
    15 EndMatch { 1 winner: Option<u8> = None, 2 winners: Option<Vec<u8>> = None, 3 losers: Option<Vec<u8>> = None }
    16 ClearBloons {}
    17 ResetCooldowns {}
    /// Shows a widget (`player`: to one player).
    18 Ui { 1 widget: Widget }
    19 RemoveUi { 1 id: String }
    20 Popup { 1 title: String, 2 body: String, 3 player: Option<u8> = None }
    /// Sets the world camera (Unity coordinates, degrees).
    21 Camera { 1 eye: [f32; 3], 2 yaw: Option<f32> = None, 3 pitch: Option<f32> = None, 4 fov: f32 = cam::FOV, 5 near: f32 = cam::NEAR,
        6 far: f32 = cam::FAR, 7 player: Option<u8> = None, 8 blend_ticks: u32 = cam::BLEND, 9 mode: Mode = Mode::Fixed,
        10 sensitivity: f32 = cam::SENSITIVITY, 11 pitch_min: f32 = -cam::PITCH_LIMIT, 12 pitch_max: f32 = cam::PITCH_LIMIT }
    22 CameraReset { 1 player: Option<u8> = None }
    23 PointerLock { 1 on: bool, 2 player: Option<u8> = None }
    /// Gives a hero xp as the game does (its xp scale and Monkey Knowledge bonus apply), levelling it up.
    24 HeroXp { 1 tower: u64, 2 amount: f32 }
    /// Buys a tower's next upgrade on `path` (0 top, 1 middle, 2 bottom; a hero's level: 0) as the
    /// player would; `player`: from that player's cash, their own tower only.
    25 UpgradeTower { 1 tower: u64, 2 path: u8, 3 player: Option<u8> = None }
    /// Fuses tower `absorb` into tower `base` (needs a `fusion` content edit; `fusion_preview` says
    /// whether they can be); `player`: only that player's own towers.
    40 FuseTowers { 1 base: u64, 2 absorb: u64, 3 player: Option<u8> = None }
    /// Bloons leave the track and walk to the nearest of `towers` (ids, the leader first), keeping apart; the
    /// screen in play and the stock camera follow the leader. A bloon that touches a tower leaks
    /// (`before_leak`); a MOAB-class one rams: it costs what `before_leak` says, bounces `push` back and
    /// stays. `touch` is added to the radii, `speed` and `spacing` multiply theirs (then at least `slowest` and at most
    /// `fastest` units a second, before slows; 0: no limit), and one further than
    /// `wrap` from the leader comes in again on the other side (0: never). `on: false` ends it.
    50 Swarm { 1 towers: Vec<u64> = Vec::new(), 2 on: bool = true, 3 touch: f32 = 0.0, 4 speed: f32 = 1.0, 5 spacing: f32 = 1.0,
        6 push: f32 = 30.0, 7 wrap: f32 = 0.0, 8 slowest: f32 = 0.0, 9 fastest: f32 = 0.0 }
    /// Sends one bloon at a map point, now. It doesn't keep the round from ending.
    51 SpawnAt { 1 name: String, 2 pos: [f32; 2], 3 camo: bool = false, 4 regrow: bool = false, 5 fortified: bool = false }
    /// Puts a tower down for nothing, wherever that is (water, another tower, past the map's edge);
    /// nothing if the game has no such tower.
    52 Summon { 1 tower: String, 2 pos: [f32; 2], 3 player: Option<u8> = None }
    /// Moves a tower: at once, so a little each step makes it walk. `face`: it turns the way it goes, unless it
    /// attacked in the last half second.
    53 MoveTower { 1 tower: u64, 2 pos: [f32; 2], 3 face: bool = false }
    /// Stops everything in the match (`on`), or lets it go on. Scripts still get buttons, keys and map
    /// picks, but no `on_tick`: whatever froze it has to end it from one of those.
    54 Freeze { 1 on: bool }
    /// Uses every ability of a tower that is ready and needs no target picked.
    55 UseAbilities { 1 tower: u64 }
    /// Starts the next round as the play button does (`before_round_start` isn't asked of the mod itself); nothing
    /// while one is on.
    56 StartRound {}
}

records! { Spec, SPECS, build_spec;
    /// An entity query (`query`, `query_rows`; Rhai `query(#{...})`). `kind`: "bloon", "tower" or
    /// "projectile"; `circle` [x, y, radius]; `path` [track, from, to] (bloons); `has` / `lacks`
    /// `bloon.properties` bits; `limit` 1-256.
    1 Query { 1 kind: String, 2 circle: Option<[f64; 3]> = None, 3 path: Option<[f64; 3]> = None, 4 has: Option<u64> = None,
        5 lacks: Option<u64> = None, 6 name: Option<String> = None, 7 tag: Option<String> = None, 8 status: Option<String> = None,
        9 exclude: Option<i64> = None, 10 limit: Option<u64> = None }
    /// A look on an entity (`visual_show`; Rhai `show(r, #{...})`): colours "#rrggbb", `bar` 0-1,
    /// `effect` "ring" / "sparkle", `seconds` 0-3600 (0: until hidden), `slot` 0-4095. Towers only, for
    /// hops: `lift` 0-60 units off the ground, `squash` 0.4-1.6 times as tall (and narrower or wider to match).
    2 Look { 1 tint: Option<String> = None, 2 color: Option<String> = None, 3 icon: Option<String> = None, 4 bar: Option<f64> = None,
        5 effect: Option<String> = None, 6 seconds: Option<f64> = None, 7 slot: Option<u64> = None, 20 lift: Option<f64> = None, 21 squash: Option<f64> = None }
}
pub const QUERY: u16 = 1;
pub const LOOK: u16 = 2;
/// A Rhai map as spec `id` (`QUERY`, `LOOK`): names turned into ids, then `build_spec`.
pub fn spec_from_json(id: u16, v: &Value) -> Result<Spec, String> {
    let map = v.as_object().ok_or("A spec is a map")?;
    let c = SPECS.iter().find(|c| c.id == id).ok_or("No such spec")?;
    build_spec(id, &mut Json { c, it: map.iter(), cur: None })
}

impl Command {
    /// A `camera` command's request (`mod_camera`).
    pub fn camera_request(&self) -> Option<cam::Request> {
        let Command::Camera { eye, yaw, pitch, fov, near, far, player, blend_ticks, mode, sensitivity, pitch_min, pitch_max } = self.clone() else { return None };
        Some(cam::Request { eye, yaw, pitch, fov, near, far, player, blend_ticks, mode, sensitivity, pitch_min, pitch_max })
    }
}

#[allow(dead_code)] // from the fork; nothing reads it yet
pub fn info(op: u16) -> Option<&'static CommandInfo> { COMMANDS.iter().find(|c| c.id == op) }
#[allow(dead_code)] // from the fork; nothing reads it yet
pub fn spec_info(id: u16) -> Option<&'static CommandInfo> { SPECS.iter().find(|c| c.id == id) }

/// A Rhai callback's command (its map, as JSON): names turned into ids, then `build`.
pub fn from_json(v: &Value) -> Result<Command, String> {
    let map = v.as_object().ok_or("A command is a map")?;
    let op = map.get("op").and_then(Value::as_str).ok_or("A command needs an op")?;
    let c = COMMANDS.iter().find(|c| c.op() == op).ok_or_else(|| format!("No command {op}"))?;
    let mut s = Json { c, it: map.iter(), cur: None };
    build(c.id, &mut s)
}
struct Json<'a> { c: &'static CommandInfo, it: serde_json::map::Iter<'a>, cur: Option<&'a Value> }
impl Source for Json<'_> {
    fn key(&mut self) -> Result<Option<u16>, String> {
        for (k, v) in self.it.by_ref() {
            if k == "op" { continue; }
            let f = self.c.fields.iter().find(|f| f.name == k).ok_or_else(|| format!("{}: no field {k}", self.c.op()))?;
            self.cur = Some(v);
            return Ok(Some(f.id));
        }
        Ok(None)
    }
    fn value<T: DeserializeOwned>(&mut self) -> Result<T, String> {
        T::deserialize(self.cur.take().ok_or("no value")?).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn mod_commands_ids_are_unique_and_rhai_maps_build() {
        assert!(matches!(spec_from_json(QUERY, &json!({"kind": "bloon", "limit": 4, "circle": [1, 2, 3]})), Ok(Spec::Query { limit: Some(4), circle: Some(c), .. }) if c == [1.0, 2.0, 3.0]));
        assert!(spec_from_json(LOOK, &json!({"tint": "#ff0000", "zoom": 2})).unwrap_err().contains("no field zoom"));
        let mut ids: Vec<u16> = COMMANDS.iter().map(|c| c.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len());
        for c in COMMANDS {
            let mut f: Vec<u16> = c.fields.iter().map(|f| f.id).collect();
            f.sort();
            f.dedup();
            assert_eq!(f.len(), c.fields.len(), "{}", c.op());
        }
        assert!(matches!(from_json(&json!({"op": "cash", "amount": 5})), Ok(Command::Cash { amount, player: None }) if amount == 5.0));
        assert!(matches!(from_json(&json!({"op": "prop", "id": "a", "asset": "mod:x/y", "pos": [1, 2, 3]})),
            Ok(Command::Prop { scale, visible: true, .. }) if scale == 1.0), "defaults");
        assert!(from_json(&json!({"op": "cash"})).unwrap_err().contains("amount is missing"));
        assert!(from_json(&json!({"op": "cash", "amount": 1, "nope": 2})).unwrap_err().contains("no field nope"));
        assert!(from_json(&json!({"op": "teleport"})).is_err());
        assert!(matches!(from_json(&json!({"op": "camera", "eye": [0, 1, 2], "mode": "look"})), Ok(Command::Camera { mode: Mode::Look, fov, .. }) if fov == 60.0));
        assert!(matches!(from_json(&json!({"op": "clear_bloons"})), Ok(Command::ClearBloons {})));
    }
}

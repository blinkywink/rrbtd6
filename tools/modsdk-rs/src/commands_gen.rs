// Generated from renderer/src/mod_commands.rs by mod_schema's `generated_files_are_current` test
// (RRBTD6_BLESS=1 rewrites it). Don't edit.

use crate::{Op, Value};

///Turns one of this script's hooks on or off.
pub fn listen(event: &str, enabled: bool) -> Listen { Listen(Op::new(1).str(1, event).bool(2, enabled)) }
/// The `listen` command (id 1); `send` it.
#[must_use]
pub struct Listen(Op);
impl Listen {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Asks for a page of entities (the answer comes to `on_query`).
pub fn inspect(query: impl FnOnce(Value) -> Value) -> Inspect { Inspect(Op::new(2).value(1, query)) }
/// The `inspect` command (id 2); `send` it.
#[must_use]
pub struct Inspect(Op);
impl Inspect {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Changes one entity (`kind`, `id`, `fields`).
pub fn entity_patch(patch: impl FnOnce(Value) -> Value) -> EntityPatch { EntityPatch(Op::new(3).value(1, patch)) }
/// The `entity_patch` command (id 3); `send` it.
#[must_use]
pub struct EntityPatch(Op);
impl EntityPatch {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Damages a bloon (`tower`: whose pop it is).
pub fn damage_bloon(id: u64, amount: i32) -> DamageBloon { DamageBloon(Op::new(4).int(1, id as i64).int(3, amount as i64)) }
/// The `damage_bloon` command (id 4); `send` it.
#[must_use]
pub struct DamageBloon(Op);
impl DamageBloon {
    /// Sets `layer` (optional; it has a default).
    pub fn layer(self, v: u64) -> Self { DamageBloon(self.0.int(2, v as i64)) }
    /// Sets `tower` (optional; it has a default).
    pub fn tower(self, v: u64) -> Self { DamageBloon(self.0.int(4, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Turns a bloon into another type.
pub fn transform_bloon(id: u64, bloon: &str) -> TransformBloon { TransformBloon(Op::new(5).int(1, id as i64).str(3, bloon)) }
/// The `transform_bloon` command (id 5); `send` it.
#[must_use]
pub struct TransformBloon(Op);
impl TransformBloon {
    /// Sets `layer` (optional; it has a default).
    pub fn layer(self, v: u64) -> Self { TransformBloon(self.0.int(2, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Places or moves a 3D prop.
pub fn prop(id: &str, asset: &str, pos: [f64; 3]) -> Prop { Prop(Op::new(6).str(1, id).str(2, asset).nums(3, &pos)) }
/// The `prop` command (id 6); `send` it.
#[must_use]
pub struct Prop(Op);
impl Prop {
    /// Sets `rot` (optional; it has a default).
    pub fn rot(self, v: f64) -> Self { Prop(self.0.num(4, v)) }
    /// Sets `scale` (optional; it has a default).
    pub fn scale(self, v: f64) -> Self { Prop(self.0.num(5, v)) }
    /// Sets `anim` (optional; it has a default).
    pub fn anim(self, v: &str) -> Self { Prop(self.0.str(6, v)) }
    /// Sets `visible` (optional; it has a default).
    pub fn visible(self, v: bool) -> Self { Prop(self.0.bool(7, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `remove_prop` command.
pub fn remove_prop(id: &str) -> RemoveProp { RemoveProp(Op::new(7).str(1, id)) }
/// The `remove_prop` command (id 7); `send` it.
#[must_use]
pub struct RemoveProp(Op);
impl RemoveProp {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Asks a player to pick a spot on the map (the answer comes to `on_map_pick`).
pub fn pick_map(tag: &str) -> PickMap { PickMap(Op::new(8).str(1, tag)) }
/// The `pick_map` command (id 8); `send` it.
#[must_use]
pub struct PickMap(Op);
impl PickMap {
    /// Sets `prompt` (optional; it has a default).
    pub fn prompt(self, v: &str) -> Self { PickMap(self.0.str(2, v)) }
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { PickMap(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `cancel_pick` command.
pub fn cancel_pick() -> CancelPick { CancelPick(Op::new(9)) }
/// The `cancel_pick` command (id 9); `send` it.
#[must_use]
pub struct CancelPick(Op);
impl CancelPick {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { CancelPick(self.0.int(1, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `spawn_effect` command.
pub fn spawn_effect(pos: [f64; 2], fx: &str) -> SpawnEffect { SpawnEffect(Op::new(10).nums(1, &pos).str(2, fx)) }
/// The `spawn_effect` command (id 10); `send` it.
#[must_use]
pub struct SpawnEffect(Op);
impl SpawnEffect {
    /// Sets `scale` (optional; it has a default).
    pub fn scale(self, v: f64) -> Self { SpawnEffect(self.0.num(3, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Adds cash (negative subtracts); `player`: whose wallet.
pub fn cash(amount: f64) -> Cash { Cash(Op::new(11).num(1, amount)) }
/// The `cash` command (id 11); `send` it.
#[must_use]
pub struct Cash(Op);
impl Cash {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { Cash(self.0.int(2, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Sets lives.
pub fn lives(value: f64) -> Lives { Lives(Op::new(12).num(1, value)) }
/// The `lives` command (id 12); `send` it.
#[must_use]
pub struct Lives(Op);
impl Lives {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Sends bloons; `path`: a track.
pub fn spawn(name: &str, count: u32, spacing: f64) -> Spawn { Spawn(Op::new(13).str(1, name).int(2, count as i64).num(3, spacing)) }
/// The `spawn` command (id 13); `send` it.
#[must_use]
pub struct Spawn(Op);
impl Spawn {
    /// Sets `path` (optional; it has a default).
    pub fn path(self, v: u8) -> Self { Spawn(self.0.int(4, v as i64)) }
    /// Sets `camo` (optional; it has a default).
    pub fn camo(self, v: bool) -> Self { Spawn(self.0.bool(5, v)) }
    /// Sets `regrow` (optional; it has a default).
    pub fn regrow(self, v: bool) -> Self { Spawn(self.0.bool(6, v)) }
    /// Sets `fortified` (optional; it has a default).
    pub fn fortified(self, v: bool) -> Self { Spawn(self.0.bool(7, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Buys and places a tower as the player would; `player`: bought by and owned by that player.
pub fn place_tower(tower: &str, pos: [f64; 2]) -> PlaceTower { PlaceTower(Op::new(14).str(1, tower).nums(2, &pos)) }
/// The `place_tower` command (id 14); `send` it.
#[must_use]
pub struct PlaceTower(Op);
impl PlaceTower {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { PlaceTower(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Ends the match: `winner` / `winners` win, or `losers` lose (one of them; none: everyone loses).
pub fn end_match() -> EndMatch { EndMatch(Op::new(15)) }
/// The `end_match` command (id 15); `send` it.
#[must_use]
pub struct EndMatch(Op);
impl EndMatch {
    /// Sets `winner` (optional; it has a default).
    pub fn winner(self, v: u8) -> Self { EndMatch(self.0.int(1, v as i64)) }
    /// Sets `winners` (optional; it has a default).
    pub fn winners(self, v: &[u8]) -> Self { EndMatch(self.0.u8s(2, v)) }
    /// Sets `losers` (optional; it has a default).
    pub fn losers(self, v: &[u8]) -> Self { EndMatch(self.0.u8s(3, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `clear_bloons` command.
pub fn clear_bloons() -> ClearBloons { ClearBloons(Op::new(16)) }
/// The `clear_bloons` command (id 16); `send` it.
#[must_use]
pub struct ClearBloons(Op);
impl ClearBloons {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `reset_cooldowns` command.
pub fn reset_cooldowns() -> ResetCooldowns { ResetCooldowns(Op::new(17)) }
/// The `reset_cooldowns` command (id 17); `send` it.
#[must_use]
pub struct ResetCooldowns(Op);
impl ResetCooldowns {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Shows a widget (`player`: to one player).
pub fn ui(widget: impl FnOnce(Value) -> Value) -> Ui { Ui(Op::new(18).value(1, widget)) }
/// The `ui` command (id 18); `send` it.
#[must_use]
pub struct Ui(Op);
impl Ui {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `remove_ui` command.
pub fn remove_ui(id: &str) -> RemoveUi { RemoveUi(Op::new(19).str(1, id)) }
/// The `remove_ui` command (id 19); `send` it.
#[must_use]
pub struct RemoveUi(Op);
impl RemoveUi {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `popup` command.
pub fn popup(title: &str, body: &str) -> Popup { Popup(Op::new(20).str(1, title).str(2, body)) }
/// The `popup` command (id 20); `send` it.
#[must_use]
pub struct Popup(Op);
impl Popup {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { Popup(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Sets the world camera (Unity coordinates, degrees).
pub fn camera(eye: [f64; 3]) -> Camera { Camera(Op::new(21).nums(1, &eye)) }
/// The `camera` command (id 21); `send` it.
#[must_use]
pub struct Camera(Op);
impl Camera {
    /// Sets `yaw` (optional; it has a default).
    pub fn yaw(self, v: f64) -> Self { Camera(self.0.num(2, v)) }
    /// Sets `pitch` (optional; it has a default).
    pub fn pitch(self, v: f64) -> Self { Camera(self.0.num(3, v)) }
    /// Sets `fov` (optional; it has a default).
    pub fn fov(self, v: f64) -> Self { Camera(self.0.num(4, v)) }
    /// Sets `near` (optional; it has a default).
    pub fn near(self, v: f64) -> Self { Camera(self.0.num(5, v)) }
    /// Sets `far` (optional; it has a default).
    pub fn far(self, v: f64) -> Self { Camera(self.0.num(6, v)) }
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { Camera(self.0.int(7, v as i64)) }
    /// Sets `blend_ticks` (optional; it has a default).
    pub fn blend_ticks(self, v: u32) -> Self { Camera(self.0.int(8, v as i64)) }
    /// Sets `mode` (optional; it has a default).
    pub fn mode(self, v: &str) -> Self { Camera(self.0.str(9, v)) }
    /// Sets `sensitivity` (optional; it has a default).
    pub fn sensitivity(self, v: f64) -> Self { Camera(self.0.num(10, v)) }
    /// Sets `pitch_min` (optional; it has a default).
    pub fn pitch_min(self, v: f64) -> Self { Camera(self.0.num(11, v)) }
    /// Sets `pitch_max` (optional; it has a default).
    pub fn pitch_max(self, v: f64) -> Self { Camera(self.0.num(12, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `camera_reset` command.
pub fn camera_reset() -> CameraReset { CameraReset(Op::new(22)) }
/// The `camera_reset` command (id 22); `send` it.
#[must_use]
pub struct CameraReset(Op);
impl CameraReset {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { CameraReset(self.0.int(1, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// The `pointer_lock` command.
pub fn pointer_lock(on: bool) -> PointerLock { PointerLock(Op::new(23).bool(1, on)) }
/// The `pointer_lock` command (id 23); `send` it.
#[must_use]
pub struct PointerLock(Op);
impl PointerLock {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { PointerLock(self.0.int(2, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Gives a hero xp as the game does (its xp scale and Monkey Knowledge bonus apply), levelling it up.
pub fn hero_xp(tower: u64, amount: f64) -> HeroXp { HeroXp(Op::new(24).int(1, tower as i64).num(2, amount)) }
/// The `hero_xp` command (id 24); `send` it.
#[must_use]
pub struct HeroXp(Op);
impl HeroXp {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Buys a tower's next upgrade on `path` (0 top, 1 middle, 2 bottom; a hero's level: 0) as the player would; `player`: from that player's cash, their own tower only.
pub fn upgrade_tower(tower: u64, path: u8) -> UpgradeTower { UpgradeTower(Op::new(25).int(1, tower as i64).int(2, path as i64)) }
/// The `upgrade_tower` command (id 25); `send` it.
#[must_use]
pub struct UpgradeTower(Op);
impl UpgradeTower {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { UpgradeTower(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Fuses tower `absorb` into tower `base` (needs a `fusion` content edit; `fusion_preview` says whether they can be); `player`: only that player's own towers.
pub fn fuse_towers(base: u64, absorb: u64) -> FuseTowers { FuseTowers(Op::new(40).int(1, base as i64).int(2, absorb as i64)) }
/// The `fuse_towers` command (id 40); `send` it.
#[must_use]
pub struct FuseTowers(Op);
impl FuseTowers {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { FuseTowers(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Bloons leave the track and walk to the nearest of `towers` (ids, the leader first), keeping apart; the screen in play and the stock camera follow the leader. A bloon that touches a tower leaks (`before_leak`); a MOAB-class one rams: it costs what `before_leak` says, bounces `push` back and stays. `touch` is added to the radii, `speed` and `spacing` multiply theirs (then at least `slowest` and at most `fastest` units a second, before slows; 0: no limit), and one further than `wrap` from the leader comes in again on the other side (0: never). `on: false` ends it.
pub fn swarm() -> Swarm { Swarm(Op::new(50)) }
/// The `swarm` command (id 50); `send` it.
#[must_use]
pub struct Swarm(Op);
impl Swarm {
    /// Sets `towers` (optional; it has a default).
    pub fn towers(self, v: &[u64]) -> Self { Swarm(self.0.ids(1, v)) }
    /// Sets `on` (optional; it has a default).
    pub fn on(self, v: bool) -> Self { Swarm(self.0.bool(2, v)) }
    /// Sets `touch` (optional; it has a default).
    pub fn touch(self, v: f64) -> Self { Swarm(self.0.num(3, v)) }
    /// Sets `speed` (optional; it has a default).
    pub fn speed(self, v: f64) -> Self { Swarm(self.0.num(4, v)) }
    /// Sets `spacing` (optional; it has a default).
    pub fn spacing(self, v: f64) -> Self { Swarm(self.0.num(5, v)) }
    /// Sets `push` (optional; it has a default).
    pub fn push(self, v: f64) -> Self { Swarm(self.0.num(6, v)) }
    /// Sets `wrap` (optional; it has a default).
    pub fn wrap(self, v: f64) -> Self { Swarm(self.0.num(7, v)) }
    /// Sets `slowest` (optional; it has a default).
    pub fn slowest(self, v: f64) -> Self { Swarm(self.0.num(8, v)) }
    /// Sets `fastest` (optional; it has a default).
    pub fn fastest(self, v: f64) -> Self { Swarm(self.0.num(9, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Sends one bloon at a map point, now. It doesn't keep the round from ending.
pub fn spawn_at(name: &str, pos: [f64; 2]) -> SpawnAt { SpawnAt(Op::new(51).str(1, name).nums(2, &pos)) }
/// The `spawn_at` command (id 51); `send` it.
#[must_use]
pub struct SpawnAt(Op);
impl SpawnAt {
    /// Sets `camo` (optional; it has a default).
    pub fn camo(self, v: bool) -> Self { SpawnAt(self.0.bool(3, v)) }
    /// Sets `regrow` (optional; it has a default).
    pub fn regrow(self, v: bool) -> Self { SpawnAt(self.0.bool(4, v)) }
    /// Sets `fortified` (optional; it has a default).
    pub fn fortified(self, v: bool) -> Self { SpawnAt(self.0.bool(5, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Puts a tower down for nothing, wherever that is (water, another tower, past the map's edge); nothing if the game has no such tower.
pub fn summon(tower: &str, pos: [f64; 2]) -> Summon { Summon(Op::new(52).str(1, tower).nums(2, &pos)) }
/// The `summon` command (id 52); `send` it.
#[must_use]
pub struct Summon(Op);
impl Summon {
    /// Sets `player` (optional; it has a default).
    pub fn player(self, v: u8) -> Self { Summon(self.0.int(3, v as i64)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Moves a tower: at once, so a little each step makes it walk. `face`: it turns the way it goes, unless it attacked in the last half second.
pub fn move_tower(tower: u64, pos: [f64; 2]) -> MoveTower { MoveTower(Op::new(53).int(1, tower as i64).nums(2, &pos)) }
/// The `move_tower` command (id 53); `send` it.
#[must_use]
pub struct MoveTower(Op);
impl MoveTower {
    /// Sets `face` (optional; it has a default).
    pub fn face(self, v: bool) -> Self { MoveTower(self.0.bool(3, v)) }
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Stops everything in the match (`on`), or lets it go on. Scripts still get buttons, keys and map picks, but no `on_tick`: whatever froze it has to end it from one of those.
pub fn freeze(on: bool) -> Freeze { Freeze(Op::new(54).bool(1, on)) }
/// The `freeze` command (id 54); `send` it.
#[must_use]
pub struct Freeze(Op);
impl Freeze {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Uses every ability of a tower that is ready and needs no target picked.
pub fn use_abilities(tower: u64) -> UseAbilities { UseAbilities(Op::new(55).int(1, tower as i64)) }
/// The `use_abilities` command (id 55); `send` it.
#[must_use]
pub struct UseAbilities(Op);
impl UseAbilities {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

///Starts the next round as the play button does (`before_round_start` isn't asked of the mod itself); nothing while one is on.
pub fn start_round() -> StartRound { StartRound(Op::new(56)) }
/// The `start_round` command (id 56); `send` it.
#[must_use]
pub struct StartRound(Op);
impl StartRound {
    /// Queues it; false (nothing queued) if the command buffer is full.
    pub fn send(self) -> bool { self.0.send() }
}

/// Spec ids (`query`, `visual_show`): the record's, then each field's.
pub mod spec {
    /// The `query` spec's id.
    pub const QUERY: u16 = 1;
    /// The `query` spec's field ids.
    pub mod query {
        /// `kind`.
        pub const KIND: u16 = 1;
        /// `circle`.
        pub const CIRCLE: u16 = 2;
        /// `path`.
        pub const PATH: u16 = 3;
        /// `has`.
        pub const HAS: u16 = 4;
        /// `lacks`.
        pub const LACKS: u16 = 5;
        /// `name`.
        pub const NAME: u16 = 6;
        /// `tag`.
        pub const TAG: u16 = 7;
        /// `status`.
        pub const STATUS: u16 = 8;
        /// `exclude`.
        pub const EXCLUDE: u16 = 9;
        /// `limit`.
        pub const LIMIT: u16 = 10;
    }
    /// The `look` spec's id.
    pub const LOOK: u16 = 2;
    /// The `look` spec's field ids.
    pub mod look {
        /// `tint`.
        pub const TINT: u16 = 1;
        /// `color`.
        pub const COLOR: u16 = 2;
        /// `icon`.
        pub const ICON: u16 = 3;
        /// `bar`.
        pub const BAR: u16 = 4;
        /// `effect`.
        pub const EFFECT: u16 = 5;
        /// `seconds`.
        pub const SECONDS: u16 = 6;
        /// `slot`.
        pub const SLOT: u16 = 7;
        /// `lift`.
        pub const LIFT: u16 = 20;
        /// `squash`.
        pub const SQUASH: u16 = 21;
    }
}

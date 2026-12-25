//! Guest side of RustTD6's WebAssembly mods (host: `renderer/src/mod_wasm.rs`). A hook is an
//! exported `extern "C" fn()` named like the Rhai callback. Keep state in statics.
#![no_std]
// Every public item needs a doc comment: a new SDK function without one fails the build (CI builds
// this crate in the tools job), and the website's SDK reference is generated from these comments.
#![deny(missing_docs)]

mod abi;
/// Every field id, and typed entity accessors: generated from the engine's schema
/// (`renderer/src/mod_schema.rs`), so a new engine field appears here without hand edits.
#[path = "schema_gen.rs"] pub mod fields;
use abi::*;

// Panics. A panic traps (`unreachable`), which ends the hook and turns the script off for the rest
// of the match. With the `panic-message` feature (on by default) the message and its file:line are
// left in a small buffer the host reads after the trap and shows the player, so a mod author sees
// "panicked: index out of bounds (src/lib.rs:41)" and not just "unreachable". It costs a few KiB of
// formatting code; a mod that wants the smallest module turns the feature off.
#[cfg(feature = "panic-message")]
mod panic_message {
    pub const BYTES: usize = 256;
    #[repr(C)]
    pub struct Header { pub ptr: u32, pub len: u32 }
    pub static mut HEADER: Header = Header { ptr: 0, len: 0 };
    pub static mut BUFFER: [u8; BYTES] = [0; BYTES];
    /// The panic message's header, for the host (called once at load).
    #[unsafe(no_mangle)]
    pub extern "C" fn rtd6_panic() -> u32 {
        // SAFETY: a Wasm module runs one call at a time; the host only reads between calls.
        unsafe {
            HEADER.ptr = (&raw const BUFFER) as usize as u32;
            (&raw const HEADER) as usize as u32
        }
    }
    /// Writes into the buffer, dropping what doesn't fit (whole characters only).
    pub struct Text { pub at: usize }
    impl core::fmt::Write for Text {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let mut n = s.len().min(BYTES - self.at);
            while !s.is_char_boundary(n) { n -= 1; }
            // SAFETY: `at..at + n` is inside the buffer; one call at a time.
            unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), ((&raw mut BUFFER) as *mut u8).add(self.at), n); }
            self.at += n;
            Ok(())
        }
    }
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn record(info: &core::panic::PanicInfo) {
        use core::fmt::Write as _;
        let mut text = Text { at: 0 };
        let _ = write!(text, "{}", info.message());
        if let Some(l) = info.location() { let _ = write!(text, " ({}:{})", l.file(), l.line()); }
        // SAFETY: as above. (`len` last: the host reads the message only once it is whole.)
        unsafe { HEADER.len = text.at as u32; }
    }
}
#[cfg(all(test, feature = "panic-message"))]
mod panic_message_tests {
    use super::panic_message::*;
    use core::fmt::Write as _;
    #[test]
    fn a_long_message_is_cut_at_a_whole_character() {
        let mut t = Text { at: 0 };
        for _ in 0..100 { t.write_str("h\u{e9}llo ").unwrap(); }
        assert!(t.at <= BYTES && t.at > BYTES - 4);
        let written = unsafe { core::slice::from_raw_parts((&raw const BUFFER) as *const u8, t.at) };
        assert!(core::str::from_utf8(written).is_ok());
        // Full: more is dropped, not written past the end.
        t.write_str("more").unwrap();
        assert!(t.at <= BYTES);
    }
}
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    #[cfg(feature = "panic-message")]
    panic_message::record(_info);
    core::arch::wasm32::unreachable()
}

macro_rules! numbers {
    ($($(#[$doc:meta])* $name:ident = $field:expr),* $(,)?) => { $($(#[$doc])* pub fn $name() -> f64 { unsafe { host_num($field) } })* };
}
/// `api_version: 2` only: the id of a field by name ("cash", "bloon.hp", "event.damage"), for
/// `num` and `entity::get` / `set`. An unknown name gives `u32::MAX`, which reads 0 (NaN in
/// `get`). Look names up once (`fields!`), not in every call.
pub fn field(name: &str) -> u32 { unsafe { host_field(name.as_ptr(), name.len()) } }
/// The square root (no_std has none): Newton's method from the halved exponent. Within 1 ulp of
/// the exact root (checked over 1e-320..1e308), and the same bits on every player.
pub fn sqrt(v: f64) -> f64 {
    if !(v > 0.0) || v == f64::INFINITY { return if v == 0.0 || v == f64::INFINITY { v } else { f64::NAN }; }
    // Subnormals: scale up first (sqrt(v * 2^108) = sqrt(v) * 2^54).
    if v < f64::MIN_POSITIVE { return sqrt(v * f64::from_bits((1023 + 108) << 52)) / f64::from_bits((1023 + 54) << 52); }
    let mut x = f64::from_bits((v.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..8 { x = 0.5 * (x + v / x); }
    // Newton ends a step either side; take the closer.
    let up = f64::from_bits(x.to_bits() + 1);
    if (up * up - v).abs() < (x * x - v).abs() { up } else { x }
}
/// `fields! { HP = "bloon.hp", ... }`: a function per field that looks its id up on first use.
#[macro_export]
macro_rules! fields {
    ($($name:ident = $text:literal),* $(,)?) => {$(
        #[allow(non_snake_case)]
        pub fn $name() -> u32 {
            static ID: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(u32::MAX - 1);
            let id = ID.load(core::sync::atomic::Ordering::Relaxed);
            if id != u32::MAX - 1 { return id; }
            let id = $crate::field($text);
            ID.store(id, core::sync::atomic::Ordering::Relaxed);
            id
        }
    )*};
}
/// The number in a field, in the hooks that have it.
pub fn num(field: u32) -> f64 { unsafe { host_num(field) } }

/// The match, in any hook.
pub mod ctx { use super::{host_num, abi::*}; numbers!(
    /// The acting player's cash.
    cash = CTX_CASH,
    /// Lives left.
    lives = CTX_LIVES,
    /// The round number.
    round = CTX_ROUND,
    /// Simulation steps so far.
    tick = CTX_TICK,
    /// Bloons popped.
    popped = CTX_POPPED,
    /// Towers placed.
    tower_count = CTX_TOWER_COUNT,
    /// Bloons on the map.
    bloon_count = CTX_BLOON_COUNT,
    /// 1 in sandbox mode, else 0.
    sandbox = CTX_SANDBOX);
    /// api_version 2: the player whose action is running, -1 for the step's own work in co-op
    /// (always 0 in single player).
    pub fn player() -> i32 { unsafe { host_num(CTX_PLAYER) as i32 } }
}
/// The hit bloon, in `before_damage`.
pub mod bloon { use super::{host_num, abi::*}; numbers!(
    /// Its id (`entity::bloon(id)` makes its reference).
    id = BLOON_ID,
    /// Its layer id (a write with a layer lands only on that layer).
    layer = BLOON_LAYER,
    /// Health of its current layer.
    hp = BLOON_HP,
    /// Its map x.
    x = BLOON_X,
    /// Its map y.
    y = BLOON_Y,
    /// How far along its track it is.
    distance = BLOON_DISTANCE,
    /// Its track.
    path = BLOON_PATH,
    /// 1 for a MOAB-class bloon, else 0.
    is_moab = BLOON_IS_MOAB); }
/// `before_damage` has `damage`; `before_fire` has all of these.
pub mod event { use super::{host_num, abi::*}; numbers!(
    /// The damage about to be dealt (`before_damage`).
    damage = EVENT_DAMAGE,
    /// The firing tower's id.
    owner = EVENT_OWNER,
    /// Where the emission starts: map x.
    x = EVENT_X,
    /// Where the emission starts: map y.
    y = EVENT_Y,
    /// The emission's direction (radians).
    direction = EVENT_DIRECTION,
    /// How many projectiles it makes.
    count = EVENT_COUNT,
    /// The projectiles' speed.
    speed = EVENT_SPEED,
    /// The projectiles' pierce.
    pierce = EVENT_PIERCE); }

/// `before_damage`: is the hit bloon this definition (e.g. "Red")?
pub fn bloon_is(name: &str) -> bool { unsafe { host_is_name(name.as_ptr(), name.len()) != 0 } }
/// `before_damage`: does the hit bloon have this tag (native or mod-added)?
pub fn bloon_has_tag(tag: &str) -> bool { unsafe { host_has_tag(tag.as_ptr(), tag.len()) != 0 } }
// Values cross as bytes: a tag (0 unit, 1 false, 2 true, 3 i64, 4 f64, 5 string, 6 array,
// 7 map), little-endian numbers, u32 lengths, map keys as untagged strings in sorted order.


/// Co-op players (api_version 2; `README.md` "Players and versus"): a player is a co-op slot
/// (0-3), always 0 in single player. `ctx::player()` and `events::player()` say who acted.
pub mod players {
    /// The filled slots as bits (bit n: slot n is in the match).
    pub fn mask() -> u8 { super::helpers::players().map_or(0, |m| m as u8) }
    /// How many players are in the match.
    pub fn count() -> u32 { mask().count_ones() }
    /// Player `slot`'s cash (the acting player's as it is now); `None` for a slot not in the match.
    pub fn cash_of(slot: u8) -> Option<f64> { super::helpers::cash_of(slot) }
    /// Ends the match (`end_match`): the players in `winners` (bits, as `mask`) win, every other
    /// one loses; 0: everyone loses. Only the first end counts.
    pub fn end_match(winners: u8) -> bool {
        let mut list = [0u8; 4];
        let mut n = 0;
        for s in 0..4u8 { if winners & (1 << s) != 0 { list[n] = s; n += 1; } }
        super::cmd::end_match().winners(&list[..n]).send()
    }
}

/// The map's tracks (`track_count`, `closest_point`; api_version 2).
pub mod track {
    /// How many tracks the map has.
    pub fn count() -> u32 { super::helpers::track_count().map_or(0, |n| n as u32) }
    /// The track point nearest a map position.
    #[derive(Clone, Copy, Debug)]
    pub struct Closest {
        /// The track (path) it is on.
        pub path: i32,
        /// How far along that track it is.
        pub distance: f64,
        /// The point's map x.
        pub x: f64,
        /// The point's map y.
        pub y: f64,
        /// The track's direction there (radians, as `before_fire`'s).
        pub heading: f64,
        /// How far the point is from the position asked about.
        pub dist_to_track: f64,
    }
    /// The track point nearest (`x`, `y`): its track, distance along it, position, heading and
    /// how far it is from (`x`, `y`). `None` on a map without tracks.
    pub fn closest(x: f64, y: f64) -> Option<Closest> {
        let c = super::helpers::closest_point(x, y)?;
        Some(Closest { path: c.path as i32, distance: c.distance, x: c.x, y: c.y, heading: c.heading, dist_to_track: c.dist_to_track })
    }
}

/// Event text field `field` (`fields::id::EVENT_BLOON`, `EVENT_TOWER`, ...) in this hook, read
/// into `buf`; `None` if the hook has none or it doesn't fit.
pub fn event_text<'a>(field: u32, buf: &'a mut [u8]) -> Option<&'a str> {
    let n = unsafe { host_event_text(field, buf.as_mut_ptr(), buf.len()) };
    if n < 0 || n as usize > buf.len() { return None; }
    core::str::from_utf8(&buf[..n as usize]).ok()
}
#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;
    /// Encoded values as JSON text, keys in written order (tests' own reader).
    fn show(b: &mut &[u8]) -> std::string::String {
        use std::format;
        fn take<'a>(b: &mut &'a [u8], n: usize) -> &'a [u8] { let (a, r) = b.split_at(n); *b = r; a }
        fn len(b: &mut &[u8]) -> usize { u32::from_le_bytes(take(b, 4).try_into().unwrap()) as usize }
        fn text(b: &mut &[u8]) -> std::string::String { let n = len(b); std::string::String::from_utf8(take(b, n).to_vec()).unwrap() }
        match take(b, 1)[0] {
            0 => "null".into(), 1 => "false".into(), 2 => "true".into(),
            3 => format!("{}", i64::from_le_bytes(take(b, 8).try_into().unwrap())),
            4 => format!("{:?}", f64::from_le_bytes(take(b, 8).try_into().unwrap())),
            5 => format!("{:?}", text(b)),
            6 => { let n = len(b); let v: Vec<_> = (0..n).map(|_| show(b)).collect(); format!("[{}]", v.join(",")) }
            7 => { let n = len(b); let v: Vec<_> = (0..n).map(|_| { let k = text(b); format!("{k:?}:{}", show(b)) }).collect(); format!("{{{}}}", v.join(",")) }
            t => panic!("tag {t}"),
        }
    }
    /// Every command the SDK builds, through the one buffer (one test: the buffer is shared).
    /// Commands show as `#id {field id: value}`.
    #[test]
    fn commands_in_the_buffer() {
        let _one_at_a_time = super::unit_tests::BUFFER.lock().unwrap_or_else(|p| p.into_inner());
        use std::format;
        let all = |from: usize| {
            let mut b = super::queued(from);
            let mut out = Vec::new();
            while !b.is_empty() {
                assert_eq!(b[0], 8);
                let (op, n) = (u16::from_le_bytes([b[1], b[2]]), u16::from_le_bytes([b[3], b[4]]));
                b = &b[5..];
                let fields: Vec<_> = (0..n).map(|_| { let id = u16::from_le_bytes([b[0], b[1]]); b = &b[2..]; format!("{id}:{}", show(&mut b)) }).collect();
                out.push(format!("#{op} {{{}}}", fields.join(",")));
            }
            out.join("\n")
        };
        unsafe { super::COMMAND_HEADER.len = 0; }
        assert!(super::cmd::cash(12.5).player(1).send());
        assert!(super::players::end_match(0b101));
        assert!(super::cmd::ui(|w| w.str("id", "p").list("children").map("").str("kind", "button").end().map("").bool("on", true).end().end()).send());
        assert!(super::camera::Camera::new([1.5, 20.0, -3.0]).yaw(90.0).player(1).blend_ticks(0).look(0.2, -60.0, 70.0).send());
        assert!(super::camera::pointer_lock(true, None));
        assert!(super::cmd::clear_bloons().send());
        assert_eq!(all(0), [
            "#11 {1:12.5,2:1}",
            "#15 {2:[0,2]}",
            r#"#18 {1:{"id":"p","children":[{"kind":"button"},{"on":true}]}}"#,
            "#21 {1:[1.5,20.0,-3.0],4:60.0,5:1.0,6:5000.0,8:0,2:90.0,7:1,9:\"look\",10:0.2,11:-60.0,12:70.0}",
            "#23 {1:true}",
            "#16 {}",
        ].join("\n"));
        // Deep nesting (a widget tree: `versus-lanes` goes 9 deep) is fine.
        unsafe { super::COMMAND_HEADER.len = 0; }
        assert!(super::cmd::ui(|w| (0..10).fold(w, |w, _| w.map("c")).num("x", 1.0)).send() == false, "unclosed");
        assert!(super::cmd::ui(|w| { let w = (0..10).fold(w, |w, _| w.map("c")); (0..10).fold(w, |w, _| w.end()) }).send(), "10 deep");
        // An unclosed nested value or too big: nothing is queued.
        let len = unsafe { super::COMMAND_HEADER.len };
        assert!(!super::cmd::ui(|w| w.map("tree")).send());
        let long = "x".repeat(super::COMMAND_BYTES);
        assert!(!super::cmd::popup("t", &long).send());
        assert_eq!(unsafe { super::COMMAND_HEADER.len }, len);
        // The host resets `len`; the next command starts at the front again.
        unsafe { super::COMMAND_HEADER.len = 0; }
        assert!(super::Op::new(17).send());
        assert_eq!(all(0), "#17 {}");
        assert_eq!(super::rtd6_commands() as usize, (&raw const super::COMMAND_HEADER) as usize as u32 as usize);
    }
}

/// Native unit tests of the parts that don't call the game: maths, text, references, encodings.
#[cfg(test)]
#[path = "unit_tests.rs"]
mod unit_tests;

/// Answers for the hook that is running (`before_damage`, `before_fire`, `before_leak`): what the game does with the event. The last call of each wins.
pub mod decide {
    use super::{host_decide, abi::*};
    fn set(field: u32, value: f64) { unsafe { host_decide(field, value) } }
    /// Cancels the event (no damage, no emission, no leak).
    pub fn cancel() { set(DECIDE_CANCEL, 1.0) }
    /// Stops this hook being called for the rest of the match.
    pub fn unsubscribe() { set(DECIDE_UNSUBSCRIBE, 1.0) }
    /// `before_damage`: the damage dealt instead.
    pub fn damage(v: f64) { set(DECIDE_DAMAGE, v) }
    /// `before_fire`: how many projectiles this emission makes.
    pub fn count(v: u32) { set(DECIDE_COUNT, v as f64) }
    /// `before_fire`: the projectiles' speed.
    pub fn speed(v: f64) { set(DECIDE_SPEED, v) }
    /// `before_fire`: the projectiles' pierce.
    pub fn pierce(v: f64) { set(DECIDE_PIERCE, v) }
    /// `before_fire`: the emission's direction (radians).
    pub fn direction(v: f64) { set(DECIDE_DIRECTION, v) }
    /// `before_leak` (api_version 2): the lives this leak costs (0 or more).
    pub fn lives(v: f64) { set(DECIDE_LIVES, v) }
    /// `before_fire` (api_version 2): pass over the aimed bloon (`entity::event_ref()`, its track
    /// `events::path()`): the tower takes its next candidate, its cooldown given back.
    pub fn skip() { set(DECIDE_SKIP, 1.0) }
    /// `before_fire` (api_version 2): aim this emission at bloon `r` instead.
    pub fn target(r: super::entity::Ref) { set(DECIDE_TARGET, r as f64) }
}

/// api_version 2's events (`mods/README.md`, "Mod API 2", "Events"). Export `on_hit`,
/// `on_bloon_spawn`, `on_bloon_layer`, `before_leak`, `on_bloon_gone`, `on_projectile_spawn`,
/// `on_projectile_end`, `on_status_tick` or `on_status_end` (`status`) to receive one;
/// `entity::event_ref()` is the bloon, projectile or (statuses) tower.
pub mod events {
    use super::{host_num, abi::*};
    /// `source.cause`.
    pub const ATTACK: u32 = 0;
    /// `cause()`: a tower ability.
    pub const ABILITY: u32 = 1;
    /// `cause()`: damage over time (burn, poison and the like).
    pub const DAMAGE_OVER_TIME: u32 = 2;
    /// `cause()`: a status's tick damage.
    pub const STATUS: u32 = 3;
    /// `cause()`: a mod's `entity::damage`.
    pub const MOD: u32 = 4;
    /// `reason`: `on_bloon_gone` (popped, leaked, removed) and `on_projectile_end` (pierce,
    /// expired, removed).
    pub const POPPED: u32 = 0;
    /// `on_bloon_gone`: it leaked.
    pub const LEAKED: u32 = 1;
    /// `on_projectile_end`: its pierce ran out.
    pub const PIERCE: u32 = 0;
    /// `on_projectile_end`: its lifetime ran out.
    pub const EXPIRED: u32 = 1;
    /// `on_bloon_gone` / `on_projectile_end`: removed by the game or a mod.
    pub const REMOVED: u32 = 2;
    fn n(field: u32) -> f64 { unsafe { host_num(field) } }
    /// The hit's or the popped bloon's source (`on_hit`, `before_damage`, `on_bloon_gone`,
    /// `on_projectile_spawn`): references are 0 when unknown.
    pub fn cause() -> u32 { n(EVENT_CAUSE) as u32 }
    /// The source's attacking entity reference (0 when unknown).
    pub fn attacker() -> i64 { n(EVENT_ATTACKER) as i64 }
    /// The source tower's reference (0 when unknown).
    pub fn tower() -> i64 { n(EVENT_TOWER) as i64 }
    /// The source projectile's reference (0 when unknown).
    pub fn projectile() -> i64 { n(EVENT_PROJECTILE) as i64 }
    /// The source tower's upgrade tiers (top, middle, bottom path).
    pub fn tiers() -> [u8; 3] { [n(EVENT_TIER_TOP) as u8, n(EVENT_TIER_MIDDLE) as u8, n(EVENT_TIER_BOTTOM) as u8] }
    /// The source tower is a paragon.
    pub fn paragon() -> bool { n(EVENT_PARAGON) != 0.0 }
    /// `on_hit`: an attack's effects without damage.
    pub fn status_only() -> bool { n(EVENT_STATUS_ONLY) != 0.0 }
    /// `before_leak`: the lives it costs (after earlier scripts' decisions).
    pub fn lives() -> f64 { n(EVENT_LIVES) }
    /// `on_bloon_gone` / `on_projectile_end`: the reason's number (above).
    pub fn reason() -> u32 { n(EVENT_REASON) as u32 }
    /// The source tower's owner (a co-op slot, 0 in single player, -1 without a tower).
    pub fn source_player() -> i32 { n(SOURCE_PLAYER) as i32 }
    /// The event's player (`event.player`): the acting player of a player action, the owner of a
    /// tower event (`before_fire`, statuses), the leaver (`on_player_left`); -1 for none.
    pub fn player() -> i32 { n(EVENT_PLAYER) as i32 }
    /// The bloon's track (`before_leak`, `on_hit`, `before_damage`, `on_bloon_*`, `before_fire`'s
    /// target); -1 without one.
    pub fn path() -> i32 { n(EVENT_PATH) as i32 }
}

/// Key and mouse events (api_version 2; `mods/README.md`, "Input"). Export `on_key` and / or
/// `on_mouse`; the manifest's `input` claims keys or buttons (the game then leaves them alone) and
/// turns on moves. Events reach every player's copy of the script at a step boundary, stamped with
/// the player who made them.
pub mod input {
    use super::{host_num, abi::{self, *}};
    fn n(field: u32) -> f64 { unsafe { host_num(field) } }
    /// Actions.
    pub const DOWN: u32 = INPUT_DOWN;
    /// A key or button let go.
    pub const UP: u32 = INPUT_UP;
    /// A held key repeating.
    pub const REPEAT: u32 = INPUT_REPEAT;
    /// The mouse moved (the manifest's `input` must turn moves on).
    pub const MOVE: u32 = INPUT_MOVE;
    /// The mouse wheel turned.
    pub const WHEEL: u32 = INPUT_WHEEL;
    /// Buttons.
    pub const LEFT: u32 = MOUSE_LEFT;
    /// The right mouse button.
    pub const RIGHT: u32 = MOUSE_RIGHT;
    /// The middle mouse button.
    pub const MIDDLE: u32 = MOUSE_MIDDLE;
    /// Modifier bits (`mods()`).
    pub const SHIFT: u32 = MOD_SHIFT;
    /// Control held.
    pub const CTRL: u32 = MOD_CTRL;
    /// Alt (Option on a Mac) held.
    pub const ALT: u32 = MOD_ALT;
    /// The Windows / Command key held.
    pub const META: u32 = MOD_META;
    /// The player (co-op slot, 0 in single player) whose input this is.
    pub fn player() -> u32 { n(EVENT_PLAYER) as u32 }
    /// `DOWN`, `UP`, `REPEAT` (keys), `MOVE`, `WHEEL` (mouse).
    pub fn action() -> u32 { n(EVENT_ACTION) as u32 }
    /// `on_key`: the key's code (`KEY_*`); `event_text(fields::id::EVENT_KEY, ..)` gives its name.
    pub fn key() -> u32 { n(EVENT_CODE) as u32 }
    /// The modifier keys held (`SHIFT | CTRL | ALT | META` bits).
    pub fn mods() -> u32 { n(EVENT_MODS) as u32 }
    /// Shift was held.
    pub fn shift() -> bool { mods() & SHIFT != 0 }
    /// Control was held.
    pub fn ctrl() -> bool { mods() & CTRL != 0 }
    /// Alt was held.
    pub fn alt() -> bool { mods() & ALT != 0 }
    /// The Windows / Command key was held.
    pub fn meta() -> bool { mods() & META != 0 }
    /// `on_mouse` down / up: `LEFT`, `RIGHT` or `MIDDLE`; `None` for moves and the wheel.
    pub fn button() -> Option<u32> { let b = n(EVENT_BUTTON); (b >= 0.0).then_some(b as u32) }
    /// `on_mouse`: the map position (0, 0 when not over the map).
    pub fn mouse_x() -> f64 { n(EVENT_X) }
    /// `on_mouse`: the map position's y (0 when not over the map).
    pub fn mouse_y() -> f64 { n(EVENT_Y) }
    /// `on_mouse`: the window position, in pixels.
    pub fn screen_x() -> f64 { n(EVENT_SCREEN_X) }
    /// `on_mouse`: the window position's y, in pixels.
    pub fn screen_y() -> f64 { n(EVENT_SCREEN_Y) }
    /// `on_mouse`: over the map, not the game's HUD.
    pub fn over_map() -> bool { n(EVENT_OVER_MAP) != 0.0 }
    /// `on_mouse` `WHEEL`: the batch's scroll, summed.
    pub fn wheel_x() -> f64 { n(EVENT_WHEEL_X) }
    /// `on_mouse` `WHEEL`: the batch's vertical scroll, summed.
    pub fn wheel_y() -> f64 { n(EVENT_WHEEL_Y) }
    /// Events of this player's batch dropped past the per-batch caps.
    pub fn dropped() -> u32 { n(EVENT_DROPPED) as u32 }
    /// `on_mouse` move: the pointer's movement since the last move, logical pixels (raw while the
    /// pointer is locked: `camera::pointer_lock`).
    pub fn dx() -> f64 { n(EVENT_DX) }
    /// `on_mouse` move: the pointer's vertical movement (see `dx`).
    pub fn dy() -> f64 { n(EVENT_DY) }
    /// The mod-camera look (degrees; `camera::Camera::look`): `on_key` / `on_mouse` the event's
    /// player's, `on_tick` slot 0's (single player: the player). 0 without one.
    pub fn look_yaw() -> f64 { n(EVENT_LOOK_YAW) }
    /// The mod-camera look's pitch (degrees; see `look_yaw`).
    pub fn look_pitch() -> f64 { n(EVENT_LOOK_PITCH) }
    /// `on_tick`: co-op slot `player`'s look (yaw, pitch), (0, 0) without one.
    pub fn look(player: u32) -> (f64, f64) {
        if player > 3 { return (0.0, 0.0); }
        let yaw = crate::fields::id::EVENT_LOOKS_0_YAW + 2 * player;
        (n(yaw), n(yaw + 1))
    }
    /// Key codes.
    /// The A key.
    pub const KEY_A: u32 = abi::KEY_A;
    /// The B key.
    pub const KEY_B: u32 = abi::KEY_B;
    /// The C key.
    pub const KEY_C: u32 = abi::KEY_C;
    /// The D key.
    pub const KEY_D: u32 = abi::KEY_D;
    /// The E key.
    pub const KEY_E: u32 = abi::KEY_E;
    /// The F key.
    pub const KEY_F: u32 = abi::KEY_F;
    /// The G key.
    pub const KEY_G: u32 = abi::KEY_G;
    /// The H key.
    pub const KEY_H: u32 = abi::KEY_H;
    /// The I key.
    pub const KEY_I: u32 = abi::KEY_I;
    /// The J key.
    pub const KEY_J: u32 = abi::KEY_J;
    /// The K key.
    pub const KEY_K: u32 = abi::KEY_K;
    /// The L key.
    pub const KEY_L: u32 = abi::KEY_L;
    /// The M key.
    pub const KEY_M: u32 = abi::KEY_M;
    /// The N key.
    pub const KEY_N: u32 = abi::KEY_N;
    /// The O key.
    pub const KEY_O: u32 = abi::KEY_O;
    /// The P key.
    pub const KEY_P: u32 = abi::KEY_P;
    /// The Q key.
    pub const KEY_Q: u32 = abi::KEY_Q;
    /// The R key.
    pub const KEY_R: u32 = abi::KEY_R;
    /// The S key.
    pub const KEY_S: u32 = abi::KEY_S;
    /// The T key.
    pub const KEY_T: u32 = abi::KEY_T;
    /// The U key.
    pub const KEY_U: u32 = abi::KEY_U;
    /// The V key.
    pub const KEY_V: u32 = abi::KEY_V;
    /// The W key.
    pub const KEY_W: u32 = abi::KEY_W;
    /// The X key.
    pub const KEY_X: u32 = abi::KEY_X;
    /// The Y key.
    pub const KEY_Y: u32 = abi::KEY_Y;
    /// The Z key.
    pub const KEY_Z: u32 = abi::KEY_Z;
    /// The 0 key.
    pub const KEY_0: u32 = abi::KEY_0;
    /// The 1 key.
    pub const KEY_1: u32 = abi::KEY_1;
    /// The 2 key.
    pub const KEY_2: u32 = abi::KEY_2;
    /// The 3 key.
    pub const KEY_3: u32 = abi::KEY_3;
    /// The 4 key.
    pub const KEY_4: u32 = abi::KEY_4;
    /// The 5 key.
    pub const KEY_5: u32 = abi::KEY_5;
    /// The 6 key.
    pub const KEY_6: u32 = abi::KEY_6;
    /// The 7 key.
    pub const KEY_7: u32 = abi::KEY_7;
    /// The 8 key.
    pub const KEY_8: u32 = abi::KEY_8;
    /// The 9 key.
    pub const KEY_9: u32 = abi::KEY_9;
    /// The F1 key.
    pub const KEY_F1: u32 = abi::KEY_F1;
    /// The F2 key.
    pub const KEY_F2: u32 = abi::KEY_F2;
    /// The F3 key.
    pub const KEY_F3: u32 = abi::KEY_F3;
    /// The F4 key.
    pub const KEY_F4: u32 = abi::KEY_F4;
    /// The F5 key.
    pub const KEY_F5: u32 = abi::KEY_F5;
    /// The F6 key.
    pub const KEY_F6: u32 = abi::KEY_F6;
    /// The F7 key.
    pub const KEY_F7: u32 = abi::KEY_F7;
    /// The F8 key.
    pub const KEY_F8: u32 = abi::KEY_F8;
    /// The F9 key.
    pub const KEY_F9: u32 = abi::KEY_F9;
    /// The F10 key.
    pub const KEY_F10: u32 = abi::KEY_F10;
    /// The F11 key.
    pub const KEY_F11: u32 = abi::KEY_F11;
    /// The F12 key.
    pub const KEY_F12: u32 = abi::KEY_F12;
    /// The Space key.
    pub const KEY_SPACE: u32 = abi::KEY_SPACE;
    /// The Enter key.
    pub const KEY_ENTER: u32 = abi::KEY_ENTER;
    /// The Tab key.
    pub const KEY_TAB: u32 = abi::KEY_TAB;
    /// The Backspace key.
    pub const KEY_BACKSPACE: u32 = abi::KEY_BACKSPACE;
    /// The Escape key.
    pub const KEY_ESCAPE: u32 = abi::KEY_ESCAPE;
    /// The Insert key.
    pub const KEY_INSERT: u32 = abi::KEY_INSERT;
    /// The Delete key.
    pub const KEY_DELETE: u32 = abi::KEY_DELETE;
    /// The Home key.
    pub const KEY_HOME: u32 = abi::KEY_HOME;
    /// The End key.
    pub const KEY_END: u32 = abi::KEY_END;
    /// The Page Up key.
    pub const KEY_PAGE_UP: u32 = abi::KEY_PAGE_UP;
    /// The Page Down key.
    pub const KEY_PAGE_DOWN: u32 = abi::KEY_PAGE_DOWN;
    /// The Up key.
    pub const KEY_UP: u32 = abi::KEY_UP;
    /// The Down key.
    pub const KEY_DOWN: u32 = abi::KEY_DOWN;
    /// The Left key.
    pub const KEY_LEFT: u32 = abi::KEY_LEFT;
    /// The Right key.
    pub const KEY_RIGHT: u32 = abi::KEY_RIGHT;
    /// The Minus key.
    pub const KEY_MINUS: u32 = abi::KEY_MINUS;
    /// The Equal key.
    pub const KEY_EQUAL: u32 = abi::KEY_EQUAL;
    /// The Comma key.
    pub const KEY_COMMA: u32 = abi::KEY_COMMA;
    /// The Period key.
    pub const KEY_PERIOD: u32 = abi::KEY_PERIOD;
    /// The Slash key.
    pub const KEY_SLASH: u32 = abi::KEY_SLASH;
    /// The Semicolon key.
    pub const KEY_SEMICOLON: u32 = abi::KEY_SEMICOLON;
    /// The Apostrophe key.
    pub const KEY_APOSTROPHE: u32 = abi::KEY_APOSTROPHE;
    /// The left Bracket key.
    pub const KEY_LEFT_BRACKET: u32 = abi::KEY_LEFT_BRACKET;
    /// The right Bracket key.
    pub const KEY_RIGHT_BRACKET: u32 = abi::KEY_RIGHT_BRACKET;
    /// The Backslash key.
    pub const KEY_BACKSLASH: u32 = abi::KEY_BACKSLASH;
    /// The Grave key.
    pub const KEY_GRAVE: u32 = abi::KEY_GRAVE;
    /// The keypad 0 key.
    pub const KEY_NUM0: u32 = abi::KEY_NUM0;
    /// The keypad 1 key.
    pub const KEY_NUM1: u32 = abi::KEY_NUM1;
    /// The keypad 2 key.
    pub const KEY_NUM2: u32 = abi::KEY_NUM2;
    /// The keypad 3 key.
    pub const KEY_NUM3: u32 = abi::KEY_NUM3;
    /// The keypad 4 key.
    pub const KEY_NUM4: u32 = abi::KEY_NUM4;
    /// The keypad 5 key.
    pub const KEY_NUM5: u32 = abi::KEY_NUM5;
    /// The keypad 6 key.
    pub const KEY_NUM6: u32 = abi::KEY_NUM6;
    /// The keypad 7 key.
    pub const KEY_NUM7: u32 = abi::KEY_NUM7;
    /// The keypad 8 key.
    pub const KEY_NUM8: u32 = abi::KEY_NUM8;
    /// The keypad 9 key.
    pub const KEY_NUM9: u32 = abi::KEY_NUM9;
    /// The keypad Enter key.
    pub const KEY_NUM_ENTER: u32 = abi::KEY_NUM_ENTER;
    /// The left Shift key.
    pub const KEY_LEFT_SHIFT: u32 = abi::KEY_LEFT_SHIFT;
    /// The right Shift key.
    pub const KEY_RIGHT_SHIFT: u32 = abi::KEY_RIGHT_SHIFT;
    /// The left Ctrl key.
    pub const KEY_LEFT_CTRL: u32 = abi::KEY_LEFT_CTRL;
    /// The right Ctrl key.
    pub const KEY_RIGHT_CTRL: u32 = abi::KEY_RIGHT_CTRL;
    /// The left Alt key.
    pub const KEY_LEFT_ALT: u32 = abi::KEY_LEFT_ALT;
    /// The right Alt key.
    pub const KEY_RIGHT_ALT: u32 = abi::KEY_RIGHT_ALT;
    /// The left Meta key.
    pub const KEY_LEFT_META: u32 = abi::KEY_LEFT_META;
    /// The right Meta key.
    pub const KEY_RIGHT_META: u32 = abi::KEY_RIGHT_META;
}

/// Projectiles from the manifest's `projectiles` templates (api_version 2; `mods/README.md`,
/// "Projectiles"). Not from hit hooks (`before_damage`, `on_hit`, `before_fire`, `before_leak`).
pub mod projectile {
    use super::entity::Ref;
    /// This mod's template `name` at (x, y), facing `dir` radians, credited to no one. Its
    /// reference (made right after this hook; `set`, data, timers and visuals on it work at once,
    /// `get` answers its id, owner and position until then), or 0 if refused.
    pub fn spawn(name: &str, x: f64, y: f64, dir: f64) -> Ref { spawn_for(name, x, y, dir, 0) }
    /// The same, its pops credited to tower `owner` (a reference).
    pub fn spawn_for(name: &str, x: f64, y: f64, dir: f64, owner: Ref) -> Ref {
        unsafe { super::host_spawn_projectile(name.as_ptr(), name.len(), x, y, dir, owner) }
    }
}

/// Commands (`mods/README.md`), built in place in this module's own command buffer, which the
/// host reads after the hook returns (`abi.rs`, "Commands"). No host call, no JSON, no names:
/// a command and its fields go by number. Use the typed builders in `cmd`:
///
/// ```ignore
/// cmd::cash(25.0).player(1).send();
/// cmd::ui(|w| w.str("id", "panel").map("tree").str("name", "Panel").end()).send();
/// ```
/// Not from `before_*` hooks. Build one command at a time.
pub const COMMAND_BYTES: usize = 64 << 10;
/// Text formatted into an `N`-byte stack buffer that is never zeroed (wasmi charges fuel per
/// byte zeroed), for a command's strings: `text::<32>(format_args!("send{p}"))`. Integers format
/// cheaply; each formatted f64 costs thousands of instructions, so pass numbers as numbers.
pub struct Text<const N: usize> { bytes: core::mem::MaybeUninit<[u8; N]>, len: usize, cut: bool }
impl<const N: usize> Text<N> {
    /// The text (cut short at a character boundary if it didn't fit).
    pub fn as_str(&self) -> &str {
        // SAFETY: the first `len` bytes were written by `write_str`, whole `str`s.
        unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(self.bytes.as_ptr() as *const u8, self.len)) }
    }
    /// Whether it was cut short.
    pub fn cut(&self) -> bool { self.cut }
}
impl<const N: usize> core::fmt::Write for Text<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let mut take = s.len().min(N - self.len);
        while !s.is_char_boundary(take) { take -= 1; }
        // SAFETY: `len..len + take` is inside the N-byte buffer.
        unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), (self.bytes.as_mut_ptr() as *mut u8).add(self.len), take); }
        self.len += take;
        if take < s.len() { self.cut = true; return Err(core::fmt::Error); }
        Ok(())
    }
}
/// A debug line for you, the mod's author (sim modules; a presentation module has
/// `present::frame::log`). The game prints it as `Mod log <mod id>: <text>` (see the docs' Wasm
/// page for where) and never reads it back, so it changes nothing in a match. At most 1 KiB (cut
/// at a character boundary); 1 fuel a byte. The game keeps at most 60 lines a second.
/// `log(text::<64>(format_args!("round {}", ctx::round() as i64)).as_str())`.
pub fn log(line: &str) { let line = log_cut(line); unsafe { host_log(line.as_ptr(), line.len()); } }
pub(crate) fn log_cut(line: &str) -> &str {
    let mut n = line.len().min(1024);
    while !line.is_char_boundary(n) { n -= 1; }
    &line[..n]
}
/// `format_args!` into a `Text`.
pub fn text<const N: usize>(args: core::fmt::Arguments<'_>) -> Text<N> {
    let mut t = Text { bytes: core::mem::MaybeUninit::uninit(), len: 0, cut: false };
    let _ = core::fmt::Write::write_fmt(&mut t, args);
    t
}
#[repr(C)]
struct CommandHeader { ptr: u32, len: u32 }
static mut COMMAND_HEADER: CommandHeader = CommandHeader { ptr: 0, len: 0 };
static mut COMMAND_BUFFER: [u8; COMMAND_BYTES] = [0; COMMAND_BYTES];
/// The command buffer's header, for the host (called once at load).
#[unsafe(no_mangle)]
pub extern "C" fn rtd6_commands() -> u32 {
    // SAFETY: a Wasm module runs one call at a time; the host only reads between calls.
    unsafe {
        COMMAND_HEADER.ptr = (&raw const COMMAND_BUFFER) as usize as u32;
        (&raw const COMMAND_HEADER) as usize as u32
    }
}
/// Where the next byte goes; `bad` once something didn't fit.
#[derive(Clone, Copy)]
struct Cursor { at: usize, bad: bool }
impl Cursor {
    fn raw(&mut self, bytes: &[u8]) {
        if self.bad || self.at + bytes.len() > COMMAND_BYTES { self.bad = true; return; }
        // SAFETY: `at..at + len` is inside the buffer.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ((&raw mut COMMAND_BUFFER) as *mut u8).add(self.at), bytes.len()); }
        self.at += bytes.len();
    }
    fn patch(&self, at: usize, bytes: &[u8]) {
        if self.bad { return; }
        // SAFETY: `at..at + len` was written before.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ((&raw mut COMMAND_BUFFER) as *mut u8).add(at), bytes.len()); }
    }
}
/// One command by number, its fields by number (`cmd` wraps this with names and types; use it
/// directly for a command your SDK doesn't know yet: the ids are in `mods/FIELDS.md`).
pub struct Op { c: Cursor, count_at: usize, count: u16 }
impl Op {
    /// Starts command `id` (`mods/FIELDS.md`); add fields, then `send` it.
    pub fn new(id: u16) -> Op {
        // SAFETY: as `rtd6_commands`.
        let mut c = Cursor { at: unsafe { COMMAND_HEADER.len } as usize, bad: false };
        c.raw(&[8]);
        c.raw(&id.to_le_bytes());
        let count_at = c.at;
        c.raw(&[0, 0]);
        Op { c, count_at, count: 0 }
    }
    fn key(&mut self, id: u16) { self.count += 1; self.c.raw(&id.to_le_bytes()); }
    /// Field `id`: a number.
    pub fn num(mut self, id: u16, v: f64) -> Self { self.key(id); self.c.raw(&[4]); self.c.raw(&v.to_le_bytes()); self }
    /// Field `id`: an integer.
    pub fn int(mut self, id: u16, v: i64) -> Self { self.key(id); self.c.raw(&[3]); self.c.raw(&v.to_le_bytes()); self }
    /// Field `id`: true or false.
    pub fn bool(mut self, id: u16, v: bool) -> Self { self.key(id); self.c.raw(&[1 + v as u8]); self }
    /// Field `id`: text.
    pub fn str(mut self, id: u16, v: &str) -> Self { self.key(id); self.c.raw(&[5]); self.c.raw(&(v.len() as u32).to_le_bytes()); self.c.raw(v.as_bytes()); self }
    /// Field `id`: a list of numbers.
    pub fn nums(mut self, id: u16, v: &[f64]) -> Self {
        self.key(id);
        self.c.raw(&[6]);
        self.c.raw(&(v.len() as u32).to_le_bytes());
        for x in v { self.c.raw(&[4]); self.c.raw(&x.to_le_bytes()); }
        self
    }
    /// Field `id`: a list of small integers (bytes).
    pub fn u8s(mut self, id: u16, v: &[u8]) -> Self {
        self.key(id);
        self.c.raw(&[6]);
        self.c.raw(&(v.len() as u32).to_le_bytes());
        for &x in v { self.c.raw(&[3]); self.c.raw(&(x as i64).to_le_bytes()); }
        self
    }
    /// Field `id`: a list of entity ids.
    pub(crate) fn ids(mut self, id: u16, v: &[u64]) -> Self {
        self.key(id);
        self.c.raw(&[6]);
        self.c.raw(&(v.len() as u32).to_le_bytes());
        for &x in v { self.c.raw(&[3]); self.c.raw(&(x as i64).to_le_bytes()); }
        self
    }
    /// A nested value (a widget, an entity query): a map built in `f`, with its own keys.
    pub fn value(mut self, id: u16, f: impl FnOnce(Value) -> Value) -> Self {
        self.key(id);
        let mut v = Value { c: self.c, open: [(0, 0, false); DEPTH], depth: 0 };
        v.c.raw(&[7]);
        v.open_count(true);
        let mut v = f(v);
        if v.depth != 1 { v.c.bad = true; } else { v.close(); }
        self.c = v.c;
        self
    }
    /// Queues it; false (nothing queued) if the buffer is full.
    pub fn send(self) -> bool {
        self.c.patch(self.count_at, &self.count.to_le_bytes());
        if self.c.bad { return false; }
        // SAFETY: as `rtd6_commands`.
        unsafe { COMMAND_HEADER.len = self.c.at as u32; }
        true
    }
}
/// How deep nested values go (the engine reads 32: `mod_wire`).
const DEPTH: usize = 32;
/// A nested value: a map whose keys are names (`map` / `list` open more, `end` closes one; in a
/// list, keys are ignored: pass `""`).
pub struct Value { c: Cursor, open: [(u32, u32, bool); DEPTH], depth: usize }
impl Value {
    fn item(&mut self, k: &str, tag: u8) {
        let Some(top) = self.depth.checked_sub(1) else { self.c.bad = true; return };
        self.open[top].1 += 1;
        if self.open[top].2 { self.c.raw(&(k.len() as u32).to_le_bytes()); self.c.raw(k.as_bytes()); }
        self.c.raw(&[tag]);
    }
    fn open_count(&mut self, map: bool) {
        if self.depth == DEPTH { self.c.bad = true; return; }
        self.open[self.depth] = (self.c.at as u32, 0, map);
        self.c.raw(&[0; 4]);
        self.depth += 1;
    }
    fn close(&mut self) {
        self.depth -= 1;
        let (at, n, _) = self.open[self.depth];
        self.c.patch(at as usize, &n.to_le_bytes());
    }
    /// Item `k` (empty in a list): a number.
    pub fn num(mut self, k: &str, v: f64) -> Self { self.item(k, 4); self.c.raw(&v.to_le_bytes()); self }
    /// Item `k` (empty in a list): an integer.
    pub fn int(mut self, k: &str, v: i64) -> Self { self.item(k, 3); self.c.raw(&v.to_le_bytes()); self }
    /// Item `k` (empty in a list): true or false.
    pub fn bool(mut self, k: &str, v: bool) -> Self { self.item(k, 1 + v as u8); self }
    /// Item `k` (empty in a list): text.
    pub fn str(mut self, k: &str, v: &str) -> Self { self.item(k, 5); self.c.raw(&(v.len() as u32).to_le_bytes()); self.c.raw(v.as_bytes()); self }
    /// A list of numbers.
    pub fn nums(self, k: &str, v: &[f64]) -> Self { v.iter().fold(self.list(k), |c, &x| c.num("", x)).end() }
    /// A list of integers.
    pub fn ints(self, k: &str, v: &[i64]) -> Self { v.iter().fold(self.list(k), |c, &x| c.int("", x)).end() }
    /// Opens a map under `k`; close it with `end`.
    pub fn map(mut self, k: &str) -> Self { self.item(k, 7); self.open_count(true); self }
    /// Opens a list under `k`; close it with `end`.
    pub fn list(mut self, k: &str) -> Self { self.item(k, 6); self.open_count(false); self }
    /// Closes the innermost `map` or `list`.
    pub fn end(mut self) -> Self {
        if self.depth <= 1 { self.c.bad = true; return self; }
        self.close();
        self
    }
}
/// A spec (an entity query, a look): a typed record by number, as commands are, in its own
/// 256-byte buffer (so a builder can be cloned and kept). Ids: `cmd::spec`.
#[derive(Clone)]
pub struct Spec { buf: [u8; 256], len: usize, count: u16, bad: bool }
impl Spec {
    /// Starts spec `id` (`cmd::spec`); add fields, then read `bytes`.
    pub fn new(id: u16) -> Self {
        let mut s = Spec { buf: [0; 256], len: 0, count: 0, bad: false };
        s.put(&[8]);
        s.put(&id.to_le_bytes());
        s.put(&[0, 0]);
        s
    }
    fn put(&mut self, b: &[u8]) { match self.buf.get_mut(self.len..self.len + b.len()) { Some(d) => { d.copy_from_slice(b); self.len += b.len(); } None => self.bad = true } }
    fn key(&mut self, id: u16, tag: u8) { self.count += 1; self.put(&id.to_le_bytes()); self.put(&[tag]); }
    /// Field `id`: a number.
    pub fn num(mut self, id: u16, v: f64) -> Self { self.key(id, 4); self.put(&v.to_le_bytes()); self }
    /// Field `id`: an integer.
    pub fn int(mut self, id: u16, v: i64) -> Self { self.key(id, 3); self.put(&v.to_le_bytes()); self }
    /// Field `id`: text.
    pub fn str(mut self, id: u16, v: &str) -> Self { self.key(id, 5); self.put(&(v.len() as u32).to_le_bytes()); self.put(v.as_bytes()); self }
    /// Field `id`: a list of numbers.
    pub fn nums(mut self, id: u16, v: &[f64]) -> Self {
        self.key(id, 6);
        self.put(&(v.len() as u32).to_le_bytes());
        for x in v { self.put(&[4]); self.put(&x.to_le_bytes()); }
        self
    }
    /// Its bytes, or None if it didn't fit.
    pub fn bytes(&mut self) -> Option<&[u8]> {
        if self.bad { return None; }
        let n = self.count.to_le_bytes();
        self.buf[3..5].copy_from_slice(&n);
        Some(&self.buf[..self.len])
    }
}
/// A typed builder per command (generated from the engine's `mod_commands`).
#[path = "commands_gen.rs"] pub mod cmd;
/// Read helpers by number (generated from the engine's `mod_helpers`).
#[path = "helpers_gen.rs"] pub mod helpers;
/// The bytes of the commands queued since `from` (tests).
#[cfg(test)]
fn queued(from: usize) -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(((&raw const COMMAND_BUFFER) as *const u8).add(from), COMMAND_HEADER.len as usize - from) }
}

/// `api_version: 2`: the world camera, mouse look and pointer lock (`mods/README.md`, "Camera").
/// Unity coordinates: `eye` = [map x, height, map y]; degrees; yaw 0 looks toward +z (up the
/// screen in the stock view), 90 toward +x; pitch positive looks up. Presentation only: the
/// camera isn't part of the game state; in look mode the look comes back as input
/// (`input::look_yaw` / `look_pitch` / `look`).
pub mod camera {
    use super::cmd;
    /// A `camera` command; `send` it. Unset fields keep the host's defaults (yaw / pitch: the
    /// view's current ones; fov 60, near 1, far 5000, blend 1 step, every player).
    #[derive(Clone, Copy, Debug)]
    pub struct Camera { eye: [f64; 3], yaw: Option<f64>, pitch: Option<f64>, fov: f64, near: f64, far: f64, player: Option<u32>, blend_ticks: u32, look: Option<(f64, f64, f64)> }
    impl Camera {
        /// A camera with its eye at `eye` ([map x, height, map y]).
        pub fn new(eye: [f64; 3]) -> Self { Camera { eye, yaw: None, pitch: None, fov: 60.0, near: 1.0, far: 5000.0, player: None, blend_ticks: 1, look: None } }
        /// Turns the view to `degrees` (0 toward +z, 90 toward +x).
        pub fn yaw(mut self, degrees: f64) -> Self { self.yaw = Some(degrees); self }
        /// Tilts the view to `degrees` (positive looks up).
        pub fn pitch(mut self, degrees: f64) -> Self { self.pitch = Some(degrees); self }
        /// Vertical field of view, 20-120 degrees.
        pub fn fov(mut self, degrees: f64) -> Self { self.fov = degrees; self }
        /// The near clip distance (default 1).
        pub fn near(mut self, near: f64) -> Self { self.near = near; self }
        /// The far clip distance (default 5000).
        pub fn far(mut self, far: f64) -> Self { self.far = far; self }
        /// Only this co-op slot's view (default: every player's).
        pub fn player(mut self, slot: u32) -> Self { self.player = Some(slot); self }
        /// Steps to blend from the current view to this one (0 snaps; 1, the default, makes one
        /// command a tick smooth).
        pub fn blend_ticks(mut self, ticks: u32) -> Self { self.blend_ticks = ticks; self }
        /// Look mode: the mouse turns the view every frame (`sensitivity` degrees a pixel, pitch
        /// within `pitch_min`..`pitch_max`); set yaw / pitch only to snap the look.
        pub fn look(mut self, sensitivity: f64, pitch_min: f64, pitch_max: f64) -> Self { self.look = Some((sensitivity, pitch_min, pitch_max)); self }
        /// Queues the `camera` command: false if the command buffer is full.
        pub fn send(&self) -> bool {
            let mut c = cmd::camera(self.eye).fov(self.fov).near(self.near).far(self.far).blend_ticks(self.blend_ticks);
            if let Some(v) = self.yaw { c = c.yaw(v); }
            if let Some(v) = self.pitch { c = c.pitch(v); }
            if let Some(p) = self.player { c = c.player(p as u8); }
            if let Some((s, lo, hi)) = self.look { c = c.mode("look").sensitivity(s).pitch_min(lo).pitch_max(hi); }
            c.send()
        }
    }
    /// Back to the stock camera (`None`: every player's).
    pub fn reset(player: Option<u32>) -> bool {
        let c = cmd::camera_reset();
        match player { Some(p) => c.player(p as u8), None => c }.send()
    }
    /// Grab and hide the pointer (released by menus, focus loss and Escape; `on` again re-takes it
    /// after Escape). While locked, `on_mouse` moves carry raw `input::dx` / `dy` and clicks land at
    /// the map view's centre.
    pub fn pointer_lock(on: bool, player: Option<u32>) -> bool {
        let c = cmd::pointer_lock(on);
        match player { Some(p) => c.player(p as u8), None => c }.send()
    }
}

/// `api_version: 2`: bloons, towers and projectiles by reference (`mods/README.md`, "Mod API 2").
/// Reads are immediate; `set` and `damage` are queued in call order for the next simulation
/// boundary; `data` and `timer` are immediate. A mod sees only its own data and timers.
pub mod entity {
    use super::*;
    /// Kind in bits 48-50, id below; 0 is none. Exact as an f64 (`num(field("event.ref"))`).
    pub type Ref = i64;
    /// `kind`: a bloon.
    pub const BLOON: u8 = 1;
    /// `kind`: a tower.
    pub const TOWER: u8 = 2;
    /// `kind`: a projectile.
    pub const PROJECTILE: u8 = 3;
    /// A reference from a kind and an id (0 for id 0 or one past 48 bits).
    pub fn make(kind: u8, id: u64) -> Ref { if id == 0 || id >= 1 << 48 { 0 } else { ((kind as i64) << 48) | id as i64 } }
    /// A bloon's reference from its id.
    pub fn bloon(id: u64) -> Ref { make(BLOON, id) }
    /// A tower's reference from its id.
    pub fn tower(id: u64) -> Ref { make(TOWER, id) }
    /// A projectile's reference from its id.
    pub fn projectile(id: u64) -> Ref { make(PROJECTILE, id) }
    /// The entity an event is about (`on_timer`'s, `before_damage`'s bloon).
    pub fn event_ref() -> Ref { num(field("event.ref")) as Ref }
    /// A reference's kind (`BLOON`, `TOWER`, `PROJECTILE`; 0 for none).
    pub fn kind(r: Ref) -> u8 { (r >> 48) as u8 }
    /// A reference's id.
    pub fn id(r: Ref) -> u64 { r as u64 & ((1 << 48) - 1) }
    /// Statuses: done (or queued), the entity is gone, the arguments are refused.
    pub const OK: u32 = 0;
    /// The entity is gone.
    pub const GONE: u32 = 1;
    /// The arguments are refused.
    pub const INVALID: u32 = 2;
    /// `query` and `bloon.properties` bits: native BloonProperties (a Zebra is BLACK | WHITE), then
    /// these.
    pub const LEAD: u32 = 1;
    /// Black bloon property (immune to explosions).
    pub const BLACK: u32 = 2;
    /// White bloon property (immune to freezing).
    pub const WHITE: u32 = 4;
    /// Purple bloon property (immune to energy, fire and plasma).
    pub const PURPLE: u32 = 8;
    /// Frozen bloon property.
    pub const FROZEN: u32 = 16;
    /// Camo: only towers that see camo can target it.
    pub const CAMO: u32 = 32;
    /// Fortified.
    pub const FORTIFIED: u32 = 64;
    /// Regrow.
    pub const REGROW: u32 = 128;
    /// A MOAB-class bloon.
    pub const MOAB: u32 = 256;

    /// A native field (`field("bloon.hp")`); None if the entity is gone or has no such field.
    pub fn get(r: Ref, field: u32) -> Option<f64> { let v = unsafe { host_entity_get(r, field) }; (!v.is_nan()).then_some(v) }
    /// Writes a native field (queued for the next simulation boundary): `OK`, `GONE` or `INVALID`.
    pub fn set(r: Ref, field: u32, value: f64) -> u32 { unsafe { host_entity_set(r, field, value, 0) } }
    /// A bloon's property bits now (`bloon.properties`: what native immunity checks, plus CAMO,
    /// FORTIFIED, REGROW, MOAB); None if it is gone. `properties(r)? & LEAD != 0`.
    pub fn properties(r: Ref) -> Option<u32> { get(r, field("bloon.properties")).map(|v| v as u32) }
    /// `set` that is refused if the bloon is no longer on this layer.
    pub fn set_on_layer(r: Ref, field: u32, value: f64, layer: u64) -> u32 { unsafe { host_entity_set(r, field, value, layer as i64) } }
    /// This mod's bytes on `r` into `out`: their length (all of them are there only if it fits),
    /// or None if `r` is gone. At most 512.
    pub fn data(r: Ref, out: &mut [u8]) -> Option<usize> { let n = unsafe { host_data(r, out.as_mut_ptr(), out.len()) }; (n >= 0).then_some(n as usize) }
    /// Replaces this mod's bytes on `r` (at most 512): `OK`, `GONE` or `INVALID`.
    pub fn set_data(r: Ref, bytes: &[u8]) -> u32 { unsafe { host_set_data(r, bytes.as_ptr(), bytes.len()) } }
    /// Calls `on_timer` `ticks` simulation steps from now; 0 cancels. Up to 8 names per entity.
    pub fn timer(r: Ref, name: &str, ticks: u32) -> u32 { unsafe { host_timer(r, name.as_ptr(), name.len(), ticks as i64) } }
    /// Damages a bloon (queued). `tag` reaches `before_damage` as `event.tag`; `credit` is a tower
    /// reference (or 0) that gets the pops.
    pub fn damage(r: Ref, amount: u32, tag: &str, credit: Ref) -> u32 { unsafe { host_damage(r, amount as i64, tag.as_ptr(), tag.len(), credit, 0) } }
    /// `damage` that is refused if the bloon is no longer on `layer`.
    pub fn damage_on_layer(r: Ref, amount: u32, tag: &str, credit: Ref, layer: u64) -> u32 {
        unsafe { host_damage(r, amount as i64, tag.as_ptr(), tag.len(), credit, layer as i64) }
    }

    /// A query: `Query::bloons().circle(x, y, 40.0).lacks(CAMO).run(&mut out)`. Nearest first for
    /// a circle; otherwise bloons furthest along the track first, towers and projectiles by id.
    /// Written by number (`cmd::spec::query`).
    #[derive(Clone)]
    pub struct Query { s: crate::Spec, limit: bool }
    impl Query {
        fn new(kind: &str) -> Self { Query { s: crate::Spec::new(crate::cmd::spec::QUERY).str(q::KIND, kind), limit: false } }
        /// A query for bloons.
        pub fn bloons() -> Self { Self::new("bloon") }
        /// A query for towers.
        pub fn towers() -> Self { Self::new("tower") }
        /// A query for projectiles.
        pub fn projectiles() -> Self { Self::new("projectile") }
        fn with(self, f: impl FnOnce(crate::Spec) -> crate::Spec) -> Self { Query { s: f(self.s), ..self } }
        /// Only entities within `radius` of (`x`, `y`), nearest first.
        pub fn circle(self, x: f64, y: f64, radius: f64) -> Self { self.with(|s| s.nums(q::CIRCLE, &[x, y, radius])) }
        /// Bloons on `path` from `from` to `to` along it.
        pub fn path(self, path: u32, from: f64, to: f64) -> Self { self.with(|s| s.nums(q::PATH, &[path as f64, from, to])) }
        /// Only bloons with all of these property bits.
        pub fn has(self, bits: u32) -> Self { self.with(|s| s.int(q::HAS, bits as i64)) }
        /// Only bloons with none of these property bits.
        pub fn lacks(self, bits: u32) -> Self { self.with(|s| s.int(q::LACKS, bits as i64)) }
        /// A bloon's (e.g. "Red") or tower's (e.g. "DartMonkey") definition.
        pub fn name(self, name: &str) -> Self { self.with(|s| s.str(q::NAME, name)) }
        /// A bloon's native or mod tag.
        pub fn tag(self, tag: &str) -> Self { self.with(|s| s.str(q::TAG, tag)) }
        /// Bloons or towers with this status (this mod's id, or `mod:id` another's).
        pub fn status(self, id: &str) -> Self { self.with(|s| s.str(q::STATUS, id)) }
        /// Leaves `r` out.
        pub fn exclude(self, r: Ref) -> Self { self.with(|s| s.int(q::EXCLUDE, r)) }
        /// At most this many (1-256); `run` uses `out`'s length otherwise.
        pub fn limit(self, n: u32) -> Self { Query { s: self.s.int(q::LIMIT, n as i64), limit: true } }
        fn spec(&self, limit: usize) -> crate::Spec {
            if self.limit { self.s.clone() } else { self.s.clone().int(q::LIMIT, limit.clamp(1, 256) as i64) }
        }
        /// The encoded query for `limit` matches (the presentation module's `frame::query`).
        pub(crate) fn encoded(&self, limit: usize) -> Option<crate::Spec> { let mut s = self.spec(limit); s.bytes()?; Some(s) }
        /// Fills `out` and returns how many matched (out holds the first `out.len()`), or None if
        /// the query was refused.
        pub fn run(&self, out: &mut [Ref]) -> Option<usize> {
            let mut spec = self.spec(out.len());
            let b = spec.bytes()?;
            let n = unsafe { host_query(b.as_ptr(), b.len(), out.as_mut_ptr(), out.len()) };
            (n >= 0).then_some(n as usize)
        }
        /// The matches as rows: per match its reference, then each of `fields` (field ids of this
        /// kind, `fields::id`, at most 16), in `out` (whole rows that fit). Returns how many matched.
        pub fn rows(&self, fields: &[u32], out: &mut [f64]) -> Option<usize> {
            let mut spec = self.spec(out.len() / (1 + fields.len()));
            let b = spec.bytes()?;
            let n = unsafe { host_query_rows(b.as_ptr(), b.len(), fields.as_ptr(), fields.len(), out.as_mut_ptr() as *mut u8, out.len() * 8) };
            (n >= 0).then_some(n as usize)
        }
    }
    use crate::cmd::spec::query as q;
}

/// What the mod shows on bloons and towers, and projectiles' tint (api_version 2).
/// Presentation only: it never affects the game. Colours are `0xrrggbb`; icons are the manifest's
/// (`Mod.icon_file` in tools/modsdk.py). A projectile takes only `tint` and `seconds`.
pub mod visual {
    use super::entity::Ref;
    use super::*;
    /// A look to show: `Look::new().tint(0x80ff80).bar(0.5).seconds(2.0).show(r)`.
    use crate::cmd::spec::{look as f, LOOK};
    /// A look to show on an entity (see the line above).
    pub struct Look(Spec);
    impl Look {
        /// An empty look.
        pub fn new() -> Self { Look(Spec::new(LOOK)) }
        fn rgb(self, k: u16, rgb: u32) -> Self {
            let mut s = *b"#000000";
            for (i, c) in s[1..].iter_mut().enumerate() { *c = b"0123456789abcdef"[(rgb >> (20 - 4 * i) & 15) as usize]; }
            Look(self.0.str(k, core::str::from_utf8(&s).unwrap_or("")))
        }
        /// Tints the entity.
        pub fn tint(self, rgb: u32) -> Self { self.rgb(f::TINT, rgb) }
        /// The bar's and effect's colour.
        pub fn color(self, rgb: u32) -> Self { self.rgb(f::COLOR, rgb) }
        /// An icon over the entity (a path the manifest's icons hold).
        pub fn icon(self, path: &str) -> Self { Look(self.0.str(f::ICON, path)) }
        /// A bar filled this far (0-1).
        pub fn bar(self, fill: f64) -> Self { Look(self.0.num(f::BAR, fill)) }
        /// "ring" or "sparkle".
        pub fn effect(self, name: &str) -> Self { Look(self.0.str(f::EFFECT, name)) }
        /// How long (0: until `hide`).
        pub fn seconds(self, secs: f64) -> Self { Look(self.0.num(f::SECONDS, secs)) }
        /// The entity's texel in this mod's shader data (0-4095): the `sprites` hook reads it as
        /// `rtd6_slot` (e.g. `glow_slot(rtd6_slot)`). Presentation only.
        pub fn slot(self, n: u16) -> Self { Look(self.0.int(f::SLOT, n as i64)) }
        /// Towers: `lift` 0-60 units off the ground, `squash` 0.4-1.6 times as tall.
        pub fn hop(self, lift: f64, squash: f64) -> Self { Look(self.0.num(f::LIFT, lift).num(f::SQUASH, squash)) }
        /// Replaces this mod's look on `r`: 0 done, 1 gone, 2 refused.
        pub fn show(mut self, r: Ref) -> u32 {
            let Some(b) = self.0.bytes() else { return 2 };
            unsafe { host_visual_show(r, b.as_ptr(), b.len()) }
        }
        /// The same, from a presentation module (`present::frame::show`).
        pub(crate) fn show_present(mut self, r: Ref) -> u32 {
            let Some(b) = self.0.bytes() else { return 2 };
            crate::present::command_show(r, b)
        }
    }
    /// Removes this mod's look from `r`: 0 done, 1 gone.
    pub fn hide(r: Ref) -> u32 { unsafe { host_visual_hide(r) } }
    /// Text rising from `r` (at most 48 characters).
    pub fn float_text(r: Ref, text: &str, rgb: u32) -> u32 { unsafe { host_float_text(r, text.as_ptr(), text.len(), rgb) } }
}

/// Shader data (api_version 2): the manifest's `shaders.data` textures and `shaders.uniforms`,
/// read by the mod's GLSL hooks. Written only by a script's presentation module (the sim module has
/// no shader calls, so a texture never lags a lockstep batch): build the module with these.
pub mod shader {
    use super::abi::*;
    /// A data texture mirrored in a buffer of N bytes (4 per texel, row-major), with its own dirty
    /// range: write texels (in place: the host copies from this buffer's address), then `flush` marks
    /// the changed range for the host to upload after the frame. Keep it in a `static` (or anywhere
    /// that does not move between `flush` calls).
    pub struct Data<const N: usize> { bytes: [u8; N], lo: usize, hi: usize, id: u32 }
    impl<const N: usize> Data<N> {
        /// An empty buffer, nothing dirty.
        pub const fn new() -> Self { Data { bytes: [0; N], lo: usize::MAX, hi: 0, id: u32::MAX - 1 } }
        /// Texel `i`'s RGBA; widens the dirty range.
        pub fn texel(&mut self, i: usize, rgba: [u8; 4]) {
            let Some(t) = self.bytes.get_mut(i * 4..i * 4 + 4) else { return };
            t.copy_from_slice(&rgba);
            self.lo = self.lo.min(i * 4);
            self.hi = self.hi.max(i * 4 + 4);
        }
        /// The whole buffer, all of it marked dirty.
        pub fn bytes_mut(&mut self) -> &mut [u8; N] { self.lo = 0; self.hi = N; &mut self.bytes }
        /// Marks the dirty range in the block (its address and the texel range: about ten stores); the
        /// host copies it after the frame. `name` is looked up once, on the first flush with something to
        /// show. 0 done (or nothing to do), 2 refused (not a data texture of this mod).
        pub fn flush(&mut self, name: &str) -> u32 {
            if self.lo >= self.hi { return 0; }
            if self.id == u32::MAX - 1 { self.id = unsafe { present_shader_id(name.as_ptr(), name.len()) }; }
            if self.id >= 4 { return 2; }
            let b = crate::present::block();
            let i = self.id as usize;
            let (lo, hi) = ((self.lo / 4) as u32, self.hi.div_ceil(4) as u32);
            b.tex_ptr[i] = self.bytes.as_ptr() as usize as u32;
            (b.tex_lo[i], b.tex_hi[i]) = if b.tex_hi[i] > b.tex_lo[i] { (b.tex_lo[i].min(lo), b.tex_hi[i].max(hi)) } else { (lo, hi) };
            self.lo = usize::MAX;
            self.hi = 0;
            0
        }
    }
    /// Sets uniform `name` (a `#define` in the hooks): four stores and a mask bit in the block. The name is
    /// looked up on its first use (names are remembered by their address, so pass literals). 0 done, 2 refused.
    pub fn uniform(name: &str, v: [f32; 4]) -> u32 {
        static mut SEEN: [(usize, usize, u32); 8] = [(0, 0, 0); 8];
        static mut COUNT: usize = 0;
        // SAFETY: one call at a time.
        let (seen, count) = unsafe { (&mut *(&raw mut SEEN), &mut *(&raw mut COUNT)) };
        let key = (name.as_ptr() as usize, name.len());
        let id = match seen[..*count].iter().find(|e| (e.0, e.1) == key) {
            Some(e) => e.2,
            None => {
                let id = unsafe { present_shader_id(name.as_ptr(), name.len()) };
                if *count < seen.len() { seen[*count] = (key.0, key.1, id); *count += 1; }
                id
            }
        };
        let k = id.wrapping_sub(16) as usize;
        if k >= 8 { return 2; }
        let b = crate::present::block();
        b.uniforms[k] = v;
        b.uniform_mask |= 1 << k;
        0
    }
    /// Little-endian bytes for `rtd6_u16` / `rtd6_unorm16` in the hook.
    pub fn pack_u16(v: u16) -> [u8; 2] { v.to_le_bytes() }
    /// `v` (0-1) as little-endian bytes for `rtd6_unorm16` in the hook.
    pub fn pack_unorm16(v: f32) -> [u8; 2] { ((v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16).to_le_bytes() }
}

/// Engine-tracked statuses (api_version 2), declared in the manifest (`Mod.status` in
/// tools/modsdk.py). `id` is this mod's status, or `mod:id` another mod's (read only). All
/// immediate; the game counts them down, deals their tick damage and calls `on_status_tick` /
/// `on_status_end` (`event.status`, `event.stacks`, `event.reason`, `event.ref`).
pub mod status {
    use super::entity::Ref;
    use super::*;
    /// `apply`'s further results: the bloon is immune, the entity has 16 of this mod's statuses.
    pub const IMMUNE: u32 = 3;
    /// `apply`: the entity already has 16 of this mod's statuses.
    pub const FULL: u32 = 4;
    /// Applies `stacks` for `secs` seconds (0: the declared duration), credited to tower `source`
    /// (or 0); a status already on follows its `reapply` rule.
    pub fn apply(r: Ref, id: &str, stacks: u32, secs: f64, source: Ref) -> u32 {
        unsafe { host_status_apply(r, id.as_ptr(), id.len(), stacks as i64, secs, source) }
    }
    /// Removes it (`on_status_end` with reason "removed" at the next step boundary).
    pub fn remove(r: Ref, id: &str) -> u32 { unsafe { host_status_remove(r, id.as_ptr(), id.len()) } }
    fn get(r: Ref, id: &str, what: u32) -> Option<f64> { let v = unsafe { host_status_get(r, id.as_ptr(), id.len(), what) }; (!v.is_nan()).then_some(v) }
    /// Its stacks, None if `r` is gone or hasn't it.
    pub fn stacks(r: Ref, id: &str) -> Option<u32> { get(r, id, 0).map(|v| v as u32) }
    /// Seconds left.
    pub fn time_left(r: Ref, id: &str) -> Option<f64> { get(r, id, 1) }
    /// The tower it is credited to (0: none).
    pub fn source(r: Ref, id: &str) -> Option<Ref> { get(r, id, 2).map(|v| v as Ref) }
    /// `on_status_tick` / `on_status_end`: the status's stacks.
    pub fn event_stacks() -> u32 { num(crate::fields::id::EVENT_STACKS) as u32 }
    /// `on_status_end`: a script removed it (else it expired).
    pub fn event_removed() -> bool { let mut b = [0u8; 8]; crate::event_text(crate::fields::id::EVENT_REASON_NAME, &mut b) == Some("removed") }
    /// Whether the event's status is `id` (this mod's ids, without the mod).
    pub fn event_is(id: &str) -> bool { let mut b = [0u8; 32]; crate::event_text(crate::fields::id::EVENT_STATUS, &mut b) == Some(id) }
}

/// SPIKE: the presentation layer (`docs/dev/research/mod-presentation-layer.md`).
///
/// A script may have a separate presentation module (modsdk.py `wasm_script(..., present=...)`):
/// another crate that exports `#[unsafe(no_mangle)] pub extern "C" fn on_frame(dt: f64)` and runs on
/// each player's machine every rendered frame, outside the lockstep. It may import only the reads
/// in `present::frame` (anything else fails when the mod loads). Everything else goes through a
/// block in the module's own memory (`rtd6_present`, exported by this crate): the host writes the
/// frame, the keys, the published buffer and the sim's messages there before `on_frame`, and takes
/// what the module wrote there (messages for the sim, screen text, looks, the camera, shader texels)
/// after it. So `frame::dt()`, `key_held`, `send`, `overlay_text`, `camera` and a shader texel are a
/// few loads and stores each, with no host call; only reading the game (`entity_get`, `query`...)
/// is a call. Share the code both sides must agree on (movement, say) in a plain crate both depend on.
pub mod present {
    use super::abi::*;
    /// Sim: hand `bytes` (at most 16 KiB) to the presentation module. 0 done.
    pub fn publish(bytes: &[u8]) -> u32 { unsafe { host_publish(bytes.as_ptr(), bytes.len()) } }
    /// Sim, in `on_message`: the message into `out`: its size (Some even when it did not fit:
    /// then nothing was written); None outside `on_message`. Untrusted bytes: check everything.
    pub fn message(out: &mut [u8]) -> Option<usize> { let n = unsafe { host_message(out.as_mut_ptr(), out.len()) }; (n >= 0).then_some(n as usize) }
    /// Sim: queue `bytes` (at most 1 KiB, 16 a call) for the presentation module's inbox
    /// (`frame::recv` / `frame::messages`). It reads them on a frame after this step, never inside it.
    /// 0 done, 2 too long, 3 full.
    pub fn to_present(bytes: &[u8]) -> u32 { unsafe { host_to_present(bytes.as_ptr(), bytes.len()) } }

    /// Bytes of each buffer the module registers in its block (the host fills the inbox and published
    /// buffer, takes the outbox and commands).
    pub const PUBLISHED_BYTES: usize = 16 << 10;
    /// Bytes of the inbox (`frame::messages`).
    pub const INBOX_BYTES: usize = 8 << 10;
    /// 16 messages of 256 bytes, with their lengths.
    pub const OUTBOX_BYTES: usize = 16 * (256 + 4);
    /// Bytes of the command array (looks, text, props).
    pub const COMMAND_ARRAY_BYTES: usize = 16 << 10;
    static mut BLOCK: PresentBlock = PresentBlock::new();
    static mut PUBLISHED: [u8; PUBLISHED_BYTES] = [0; PUBLISHED_BYTES];
    static mut INBOX: [u8; INBOX_BYTES] = [0; INBOX_BYTES];
    static mut OUTBOX: [u8; OUTBOX_BYTES] = [0; OUTBOX_BYTES];
    static mut COMMANDS: [u8; COMMAND_ARRAY_BYTES] = [0; COMMAND_ARRAY_BYTES];
    /// The presentation block's address, for the host (called once at load): it registers the buffers.
    #[unsafe(no_mangle)]
    pub extern "C" fn rtd6_present() -> u32 {
        // SAFETY: a Wasm module runs one call at a time; the host only reads between calls.
        unsafe {
            let b = &mut *(&raw mut BLOCK);
            b.published_ptr = (&raw const PUBLISHED) as usize as u32;
            b.published_cap = PUBLISHED_BYTES as u32;
            b.inbox_ptr = (&raw const INBOX) as usize as u32;
            b.inbox_cap = INBOX_BYTES as u32;
            b.outbox_ptr = (&raw const OUTBOX) as usize as u32;
            b.outbox_cap = OUTBOX_BYTES as u32;
            b.cmd_ptr = (&raw const COMMANDS) as usize as u32;
            b.cmd_cap = COMMAND_ARRAY_BYTES as u32;
            (&raw const BLOCK) as usize as u32
        }
    }
    pub(crate) fn block() -> &'static mut PresentBlock {
        // SAFETY: as `rtd6_present`: one call at a time, and the host touches the block only between calls.
        unsafe { &mut *(&raw mut BLOCK) }
    }
    /// Appends a command record (`[op, 0, payload length u16][payload]`, the payload in parts); FULL if it does not fit.
    fn command(op: u8, parts: &[&[u8]]) -> u32 {
        let b = block();
        let n: usize = parts.iter().map(|p| p.len()).sum();
        let at = b.cmd_len as usize;
        if at + 4 + n > COMMAND_ARRAY_BYTES || n > u16::MAX as usize { return frame::FULL; }
        // SAFETY: `at..at + 4 + n` is inside COMMANDS.
        let out = unsafe { core::slice::from_raw_parts_mut((&raw mut COMMANDS) as *mut u8, COMMAND_ARRAY_BYTES) };
        out[at] = op;
        out[at + 1] = 0;
        out[at + 2..at + 4].copy_from_slice(&(n as u16).to_le_bytes());
        let mut at = at + 4;
        for p in parts { out[at..at + p.len()].copy_from_slice(p); at += p.len(); }
        b.cmd_len = at as u32;
        frame::OK
    }
    pub(crate) fn command_show(r: crate::entity::Ref, spec: &[u8]) -> u32 { command(CMD_SHOW, &[&r.to_le_bytes(), spec]) }

    /// The presentation module's side (only there).
    pub mod frame {
        use super::*;
        /// Done, refused, full.
        pub const OK: u32 = 0;
        /// Refused.
        pub const INVALID: u32 = 2;
        /// Full.
        pub const FULL: u32 = 3;
        /// A debug line for the mod's author, as the sim's `log` (this machine only).
        pub fn log(line: &str) { let line = crate::log_cut(line); unsafe { present_log(line.as_ptr(), line.len()); } }
        /// Seconds since the last frame.
        pub fn dt() -> f64 { block().nums[FRAME_DT as usize] }
        /// Seconds since the match started, on this machine.
        pub fn time() -> f64 { block().nums[FRAME_TIME as usize] }
        /// The local look (degrees), None without look mode.
        pub fn look() -> Option<(f64, f64)> { let n = &block().nums; let (y, p) = (n[FRAME_YAW as usize], n[FRAME_PITCH as usize]); (!y.is_nan()).then_some((y, p)) }
        /// This machine's co-op slot (0 in single player).
        pub fn slot() -> u32 { block().nums[FRAME_SLOT as usize] as u32 }
        /// The step the published buffer is from, None before the first.
        pub fn published_tick() -> Option<u64> { let t = block().nums[FRAME_PUBLISHED_TICK as usize]; (!t.is_nan()).then_some(t as u64) }
        /// How many simulation steps a second the game runs now.
        pub fn steps_per_second() -> f64 { block().nums[FRAME_STEPS_PER_SECOND as usize] }
        /// The window's logical size, for `overlay_text`.
        pub fn screen() -> (f64, f64) { let n = &block().nums; (n[FRAME_SCREEN_W as usize], n[FRAME_SCREEN_H as usize]) }
        /// Key `code` (`input::KEY_*`) is held on this machine.
        pub fn key_held(code: u32) -> bool { code < 128 && block().keys[(code >> 6) as usize] >> (code & 63) & 1 != 0 }
        /// The last buffer the sim published, in place (no copy): None if nothing was published yet, or it
        /// is bigger than `PUBLISHED_BYTES` (then `published_len` says how big).
        pub fn published_bytes() -> Option<&'static [u8]> {
            let b = block();
            let n = b.published_len as usize;
            // SAFETY: `n` is at most the buffer's size.
            (b.published_len != u32::MAX && n <= PUBLISHED_BYTES).then(|| unsafe { core::slice::from_raw_parts((&raw const PUBLISHED) as *const u8, n) })
        }
        /// Its size, None if nothing was published yet.
        pub fn published_len() -> Option<usize> { let n = block().published_len; (n != u32::MAX).then_some(n as usize) }
        /// The last buffer the sim published, into `out`: its size (Some even when it did not fit:
        /// then nothing was written), None if nothing was published yet.
        pub fn published(out: &mut [u8]) -> Option<usize> {
            let n = published_len()?;
            if let Some(b) = published_bytes() { if n <= out.len() { out[..n].copy_from_slice(b); } }
            Some(n)
        }
        /// Messages of the sim module (`to_present`) since the last frame, in order, in place. Each frame's
        /// messages are there once: take them in this frame (an unread message is not kept for the next).
        pub fn messages() -> Messages {
            let b = block();
            // SAFETY: the host wrote `inbox_len` bytes of whole records into INBOX.
            Messages { rest: unsafe { core::slice::from_raw_parts((&raw const INBOX) as *const u8, (b.inbox_len as usize).min(INBOX_BYTES)) } }
        }
        /// The sim's messages this frame (`messages()`): each item is one message's bytes.
        pub struct Messages { rest: &'static [u8] }
        impl Iterator for Messages {
            type Item = &'static [u8];
            fn next(&mut self) -> Option<&'static [u8]> {
                let n = u32::from_le_bytes(self.rest.get(..4)?.try_into().ok()?) as usize;
                let m = self.rest.get(4..4 + n)?;
                self.rest = &self.rest[4 + n..];
                Some(m)
            }
        }
        /// The next message the sim module sent with `to_present`, into `out`: its size (Some even when it
        /// did not fit: then nothing was copied, and it is gone: read `messages()` for them in place), None if none is left.
        pub fn recv(out: &mut [u8]) -> Option<usize> {
            static mut SEEN: (u32, usize) = (0, 0);
            let b = block();
            // SAFETY: one call at a time.
            let seen = unsafe { &mut *(&raw mut SEEN) };
            if seen.0 != b.frame_no { *seen = (b.frame_no, 0); }
            let mut it = Messages { rest: &messages().rest[seen.1.min(b.inbox_len as usize)..] };
            let m = it.next()?;
            seen.1 += 4 + m.len();
            if m.len() <= out.len() { out[..m.len()].copy_from_slice(m); }
            Some(m.len())
        }
        /// `bytes` (at most 256) for the sim script's `on_message`, with this player's next input
        /// batch. OK, INVALID (too long) or FULL (16 already wait for this frame).
        pub fn send(bytes: &[u8]) -> u32 { send_with(bytes.len(), |m| m.copy_from_slice(bytes)) }
        /// The same, writing the message in place: `fill` gets its `n` bytes (no second copy).
        pub fn send_with(n: usize, fill: impl FnOnce(&mut [u8])) -> u32 {
            let b = block();
            let at = b.outbox_len as usize;
            if n > 256 { return INVALID; }
            if b.outbox_count >= 16 || at + 4 + n > OUTBOX_BYTES { return FULL; }
            // SAFETY: `at..at + 4 + n` is inside OUTBOX.
            let out = unsafe { core::slice::from_raw_parts_mut((&raw mut OUTBOX) as *mut u8, OUTBOX_BYTES) };
            out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
            fill(&mut out[at + 4..at + 4 + n]);
            b.outbox_len = (at + 4 + n) as u32;
            b.outbox_count += 1;
            OK
        }
        /// How many of the last frame's messages did not fit the batch (the host dropped them).
        pub fn dropped() -> u32 { block().dropped }
        /// This frame's camera eye (look mode keeps the local look). The last call wins.
        pub fn eye(x: f64, y: f64, z: f64) -> u32 {
            let b = block();
            b.eye = [x, y, z];
            b.flags |= FLAG_EYE;
            OK
        }
        /// Screen text this frame (logical pixels, 0xRRGGBB, 4-200 pixels high, at most 128 bytes, 64 a frame).
        pub fn overlay_text(x: f64, y: f64, text: &str, rgb: u32, size: f64) -> u32 {
            if text.len() > 128 { return INVALID; }
            command(CMD_TEXT, &[&(x as f32).to_le_bytes(), &(y as f32).to_le_bytes(), &rgb.to_le_bytes(), &(size as f32).to_le_bytes(), text.as_bytes()])
        }
        /// What reads the game, from here (the sim module's calls of these names, read only: the
        /// game as this machine has it between steps; the sim never agrees on what is read here).
        pub fn field(name: &str) -> u32 { unsafe { present_field(name.as_ptr(), name.len()) } }
        /// Native field `field` of `r` (as `entity::get`), None if it is gone or has no such field.
        pub fn entity_get(r: crate::entity::Ref, field: u32) -> Option<f64> { let v = unsafe { present_entity_get(r, field) }; (!v.is_nan()).then_some(v) }
        /// Status `id` on `r`: its stacks, None if gone or absent.
        pub fn status_stacks(r: crate::entity::Ref, id: &str) -> Option<u32> { let v = unsafe { present_status_get(r, id.as_ptr(), id.len(), 0) }; (!v.is_nan()).then_some(v as u32) }
        /// Seconds left of status `id` on `r`.
        pub fn status_time_left(r: crate::entity::Ref, id: &str) -> Option<f64> { let v = unsafe { present_status_get(r, id.as_ptr(), id.len(), 1) }; (!v.is_nan()).then_some(v) }
        /// Fills `out` with the query's matches (as `Query::run`): how many matched, None if refused.
        pub fn query(q: &crate::entity::Query, out: &mut [crate::entity::Ref]) -> Option<usize> {
            let mut s = q.encoded(out.len())?;
            let b = s.bytes()?;
            let n = unsafe { present_query(b.as_ptr(), b.len(), out.as_mut_ptr(), out.len()) };
            (n >= 0).then_some(n as usize)
        }
        /// The query's matches as rows (as `Query::rows`): per match its reference, then each of `fields`.
        pub fn query_rows(q: &crate::entity::Query, fields: &[u32], out: &mut [f64]) -> Option<usize> {
            let mut s = q.encoded(out.len() / (1 + fields.len()))?;
            let b = s.bytes()?;
            let n = unsafe { present_query_rows(b.as_ptr(), b.len(), fields.as_ptr(), fields.len(), out.as_mut_ptr() as *mut u8, out.len() * 8) };
            (n >= 0).then_some(n as usize)
        }
        /// Read helper `id` with `args`; how many outputs it wrote into `out`, None if refused.
        pub fn helper(id: u32, args: &[f64], out: &mut [f64]) -> Option<usize> {
            let n = unsafe { present_helper(id, args.as_ptr(), args.len(), out.as_mut_ptr(), out.len()) };
            (n >= 0).then_some(n as usize)
        }
        /// What shows something, from here, in the block's command array (nothing is returned about the
        /// entity: a look on one that is gone does nothing): a look on `r`, floating text, hide. 0 queued,
        /// 2 refused (a look too big), 3 the array is full (16 KiB a frame).
        pub fn show(r: crate::entity::Ref, look: crate::visual::Look) -> u32 { look.show_present(r) }
        /// Removes this module's look from `r`.
        pub fn hide(r: crate::entity::Ref) -> u32 { command(CMD_HIDE, &[&r.to_le_bytes()]) }
        /// Text rising from `r`, colour 0xRRGGBB. The block takes up to 128 bytes, but the host drops text of
        /// more than 48 characters, or empty or with control characters, without a result.
        pub fn float_text(r: crate::entity::Ref, text: &str, rgb: u32) -> u32 {
            if text.len() > 128 { return INVALID; }
            command(CMD_FLOAT, &[&r.to_le_bytes(), &rgb.to_le_bytes(), text.as_bytes()])
        }
        /// A native particle effect (`fx`, a name the game has) at ground position `pos`, on this machine
        /// only (the sim's `spawn_effect` plays on every machine and is in the game's state; this is not).
        /// `scale` 0.01-20, `fx` 1-96 bytes. 0 queued, 2 refused, 3 the array is full.
        pub fn spawn_effect(pos: [f64; 2], fx: &str, scale: f64) -> u32 {
            if !(0.01..=20.0).contains(&scale) || fx.is_empty() || fx.len() > 96 || !pos.iter().all(|v| v.is_finite() && v.abs() <= 2000.0) { return INVALID; }
            command(CMD_SPAWN_EFFECT, &[&(pos[0] as f32).to_le_bytes(), &(pos[1] as f32).to_le_bytes(), &(scale as f32).to_le_bytes(), fx.as_bytes()])
        }
        /// Places or moves this module's own 3D prop `id` (1-64 bytes of letters, digits and `._-:`; separate
        /// from the sim's props, so it never collides with one) showing the mod asset `asset` (`mod:<mod>/<model>`),
        /// on this machine only. Add `.rot` (degrees), `.scale` (0-50), `.anim`, `.visible`, then `.send()`.
        /// Sim and presentation props together are capped at 256; a new one past it is dropped.
        pub fn prop<'a>(id: &'a str, asset: &'a str, pos: [f64; 3]) -> Prop<'a> { Prop { id, asset, pos, rot: 0.0, scale: 1.0, anim: "", visible: true } }
        /// The `prop` call being built.
        #[must_use]
        pub struct Prop<'a> { id: &'a str, asset: &'a str, pos: [f64; 3], rot: f64, scale: f64, anim: &'a str, visible: bool }
        impl<'a> Prop<'a> {
            /// Turns it (degrees).
            pub fn rot(mut self, v: f64) -> Self { self.rot = v; self }
            /// Scales it (0-50).
            pub fn scale(mut self, v: f64) -> Self { self.scale = v; self }
            /// Plays this animation of the model.
            pub fn anim(mut self, v: &'a str) -> Self { self.anim = v; self }
            /// Shows or hides it.
            pub fn visible(mut self, v: bool) -> Self { self.visible = v; self }
            /// Queues it: 0, 2 refused (bad id, asset, number or an animation name over 64 bytes), 3 the array is full.
            pub fn send(self) -> u32 {
                if !(1..=64).contains(&self.id.len()) || self.asset.len() > 133 || self.anim.len() > 64 || !self.pos.iter().all(|v| v.is_finite()) { return INVALID; }
                let f = |v: f64| (v as f32).to_le_bytes();
                let (i, a, n) = ((self.id.len() as u16).to_le_bytes(), (self.asset.len() as u16).to_le_bytes(), (self.anim.len() as u16).to_le_bytes());
                let lens = [i[0], i[1], a[0], a[1], n[0], n[1], 0, 0];
                command(CMD_PROP, &[&f(self.pos[0]), &f(self.pos[1]), &f(self.pos[2]), &f(self.rot), &f(self.scale), &(self.visible as u32).to_le_bytes(), &lens,
                    self.id.as_bytes(), self.asset.as_bytes(), self.anim.as_bytes()])
            }
        }
        /// Removes this module's prop `id`.
        pub fn remove_prop(id: &str) -> u32 { if id.is_empty() || id.len() > 64 { return INVALID; } command(CMD_REMOVE_PROP, &[id.as_bytes()]) }
        /// This machine's mod camera now (degrees), the slot the host reads after the frame: the last call wins.
        /// `yaw` / `pitch` None keep the current ones; `mouse_look` makes the mouse turn them (read them back
        /// with `look()`). Supersedes the sim module's camera until `camera_reset`.
        pub fn camera(eye: [f64; 3], yaw: Option<f64>, pitch: Option<f64>, fov: f64, mouse_look: bool) -> u32 {
            let b = block();
            b.camera = [eye[0], eye[1], eye[2], yaw.unwrap_or(f64::NAN), pitch.unwrap_or(f64::NAN), fov];
            b.flags = b.flags & !FLAG_LOOK | FLAG_CAMERA | if mouse_look { FLAG_LOOK } else { 0 };
            OK
        }
        /// Ends this module's camera (a `camera` call earlier in the frame is dropped).
        pub fn camera_reset() -> u32 { block().flags &= !(FLAG_CAMERA | FLAG_LOOK); command(CMD_CAMERA_RESET, &[]) }
        /// Grabs the pointer for mouse look (Escape frees it).
        pub fn pointer_lock(on: bool) -> u32 { command(CMD_POINTER_LOCK, &[&[on as u8]]) }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use core::mem::{offset_of, size_of};
        /// The block's layout is what the host reads (`mod_present::blk`, checked against these constants there).
        #[test] fn block_layout_is_the_documented_offsets() {
            let want = [("NUMS", offset_of!(PresentBlock, nums), PB_NUMS), ("KEYS", offset_of!(PresentBlock, keys), PB_KEYS),
                ("PUBLISHED_LEN", offset_of!(PresentBlock, published_len), PB_PUBLISHED_LEN), ("INBOX_LEN", offset_of!(PresentBlock, inbox_len), PB_INBOX_LEN),
                ("INBOX_COUNT", offset_of!(PresentBlock, inbox_count), PB_INBOX_COUNT), ("DROPPED", offset_of!(PresentBlock, dropped), PB_DROPPED),
                ("PUBLISHED_PTR", offset_of!(PresentBlock, published_ptr), PB_PUBLISHED_PTR), ("PUBLISHED_CAP", offset_of!(PresentBlock, published_cap), PB_PUBLISHED_CAP),
                ("INBOX_PTR", offset_of!(PresentBlock, inbox_ptr), PB_INBOX_PTR), ("INBOX_CAP", offset_of!(PresentBlock, inbox_cap), PB_INBOX_CAP),
                ("OUTBOX_PTR", offset_of!(PresentBlock, outbox_ptr), PB_OUTBOX_PTR), ("OUTBOX_CAP", offset_of!(PresentBlock, outbox_cap), PB_OUTBOX_CAP),
                ("CMD_PTR", offset_of!(PresentBlock, cmd_ptr), PB_CMD_PTR), ("CMD_CAP", offset_of!(PresentBlock, cmd_cap), PB_CMD_CAP),
                ("OUTBOX_LEN", offset_of!(PresentBlock, outbox_len), PB_OUTBOX_LEN), ("OUTBOX_COUNT", offset_of!(PresentBlock, outbox_count), PB_OUTBOX_COUNT),
                ("CMD_LEN", offset_of!(PresentBlock, cmd_len), PB_CMD_LEN), ("FLAGS", offset_of!(PresentBlock, flags), PB_FLAGS),
                ("CAMERA", offset_of!(PresentBlock, camera), PB_CAMERA), ("EYE", offset_of!(PresentBlock, eye), PB_EYE),
                ("TEX_PTR", offset_of!(PresentBlock, tex_ptr), PB_TEX_PTR), ("TEX_LO", offset_of!(PresentBlock, tex_lo), PB_TEX_LO), ("TEX_HI", offset_of!(PresentBlock, tex_hi), PB_TEX_HI),
                ("UNIFORM_MASK", offset_of!(PresentBlock, uniform_mask), PB_UNIFORM_MASK), ("FRAME_NO", offset_of!(PresentBlock, frame_no), PB_FRAME_NO),
                ("UNIFORMS", offset_of!(PresentBlock, uniforms), PB_UNIFORMS)];
            for (name, got, doc) in want { assert_eq!(got, doc, "{name}"); }
            assert_eq!(size_of::<PresentBlock>(), PB_BYTES);
        }
        fn commands(b: &PresentBlock) -> &'static [u8] {
            // SAFETY: `cmd_len` bytes of COMMANDS were written by `command`.
            unsafe { core::slice::from_raw_parts((&raw const COMMANDS) as *const u8, b.cmd_len as usize) }
        }
        /// The module's side of a frame, against the block as the host leaves it (one test: the block is a static).
        #[test] fn frame_calls_read_and_write_the_block() {
            let b = block();
            // What the host writes.
            b.nums[FRAME_DT as usize] = 0.5;
            b.nums[FRAME_YAW as usize] = f64::NAN;
            b.keys = [0, 1 << 6];
            b.published_len = u32::MAX;
            assert_eq!((frame::dt(), frame::look(), frame::key_held(70), frame::key_held(5), frame::key_held(200)), (0.5, None, true, false, false));
            assert_eq!((frame::published_len(), frame::published_bytes()), (None, None));
            b.published_len = 3;
            // SAFETY: the test is the only user of the statics.
            unsafe { (&mut *(&raw mut PUBLISHED))[..3].copy_from_slice(&[1, 2, 3]); }
            let mut out = [0u8; 8];
            assert_eq!(frame::published(&mut out), Some(3));
            assert_eq!(&out[..3], [1, 2, 3]);
            out = [0; 8];
            assert_eq!(frame::published(&mut out[..2]), Some(3), "too small: its size, nothing written");
            assert_eq!(out[0], 0);
            // Messages to the sim: in place, length-prefixed, 256 bytes and 16 at most.
            b.outbox_len = 0;
            b.outbox_count = 0;
            assert_eq!(frame::send(&[9, 8, 7]), frame::OK);
            assert_eq!(frame::send_with(2, |m| m.copy_from_slice(&[5, 6])), frame::OK);
            assert_eq!(frame::send(&[0; 257]), frame::INVALID);
            assert_eq!((b.outbox_len, b.outbox_count), (4 + 3 + 4 + 2, 2));
            // SAFETY: as above.
            assert_eq!(unsafe { &(&*(&raw const OUTBOX))[..13] }, [3, 0, 0, 0, 9, 8, 7, 2, 0, 0, 0, 5, 6]);
            for _ in 0..14 { assert_eq!(frame::send(&[1]), frame::OK); }
            assert_eq!(frame::send(&[1]), frame::FULL, "the 17th");
            // The commands: text, hide, floating text; then the camera.
            b.cmd_len = 0;
            assert_eq!(frame::overlay_text(8.0, 9.5, "hi", 0xff0000, 16.0), frame::OK);
            assert_eq!(frame::overlay_text(0.0, 0.0, &"x".repeat(129), 0, 16.0), frame::INVALID);
            assert_eq!(frame::hide(7), frame::OK);
            assert_eq!(frame::float_text(7, "up", 0x00ff00), frame::OK);
            assert_eq!(b.cmd_len as usize, (4 + 16 + 2) + (4 + 8) + (4 + 12 + 2));
            // Effect and props: the records the host decodes (renderer/src/mod_present.rs).
            b.cmd_len = 0;
            assert_eq!(frame::spawn_effect([1.0, 2.0], "Fx", 1.5), frame::OK);
            assert_eq!(frame::spawn_effect([1.0, 2.0], "", 1.0), frame::INVALID);
            assert_eq!(frame::prop("p", "mod:m/a", [1.0, 2.0, 3.0]).rot(90.0).scale(2.0).anim("Idle").visible(false).send(), frame::OK);
            assert_eq!(frame::prop("", "mod:m/a", [0.0; 3]).send(), frame::INVALID);
            assert_eq!(frame::remove_prop("p"), frame::OK);
            let c = commands(b);
            assert_eq!(&c[..4], [CMD_SPAWN_EFFECT, 0, 14, 0]);
            assert_eq!(&c[18..22], [CMD_PROP, 0, (32 + 1 + 7 + 4) as u8, 0]);
            assert_eq!(u32::from_le_bytes(c[22 + 20..22 + 24].try_into().unwrap()), 0, "hidden");
            assert_eq!(&c[22 + 24..22 + 30], [1, 0, 7, 0, 4, 0]);
            assert_eq!(&c[22 + 32..22 + 44], b"pmod:m/aIdle");
            assert_eq!(&c[c.len() - 5..], [CMD_REMOVE_PROP, 0, 1, 0, b'p']);
            b.cmd_len = 0;
            assert_eq!(frame::overlay_text(8.0, 9.5, "hi", 0xff0000, 16.0), frame::OK);
            assert_eq!(frame::hide(7), frame::OK);
            assert_eq!(frame::float_text(7, "up", 0x00ff00), frame::OK);
            let cmds = commands(b);
            assert_eq!(&cmds[..4], [CMD_TEXT, 0, 18, 0]);
            assert_eq!(f32::from_le_bytes(cmds[4..8].try_into().unwrap()), 8.0);
            assert_eq!(&cmds[20..22], b"hi");
            assert_eq!(&cmds[22..26], [CMD_HIDE, 0, 8, 0]);
            b.flags = 0;
            frame::camera([1.0, 2.0, 3.0], None, Some(-30.0), 60.0, true);
            assert_eq!(b.flags, FLAG_CAMERA | FLAG_LOOK);
            assert!(b.camera[3].is_nan() && b.camera[4] == -30.0 && b.camera[5] == 60.0);
            frame::camera([1.0, 2.0, 3.0], None, None, 60.0, false);
            assert_eq!(b.flags, FLAG_CAMERA, "latest wins, the look flag follows it");
            frame::eye(1.0, 2.0, 3.0);
            frame::camera_reset();
            assert_eq!(b.flags, FLAG_EYE, "a reset drops the camera set before it");
            assert_eq!(&commands(b)[commands(b).len() - 4..], [CMD_CAMERA_RESET, 0, 0, 0]);
            frame::pointer_lock(true);
            assert_eq!(&commands(b)[commands(b).len() - 5..], [CMD_POINTER_LOCK, 0, 1, 0, 1]);
            // A full command array refuses more.
            b.cmd_len = (COMMAND_ARRAY_BYTES - 3) as u32;
            assert_eq!(frame::hide(1), frame::FULL);
            b.cmd_len = 0;
            // The sim's messages in the inbox: in place, and `recv` one at a time within a frame.
            let inbox = [3u32.to_le_bytes().as_slice(), &[1, 2, 3], 1u32.to_le_bytes().as_slice(), &[4]].concat();
            // SAFETY: as above.
            unsafe { (&mut *(&raw mut INBOX))[..inbox.len()].copy_from_slice(&inbox); }
            b.inbox_len = inbox.len() as u32;
            b.frame_no += 1;
            assert_eq!(frame::messages().count(), 2);
            let mut it = frame::messages();
            assert_eq!((it.next(), it.next(), it.next()), (Some(&[1u8, 2, 3][..]), Some(&[4u8][..]), None));
            let mut small = [0u8; 2];
            assert_eq!(frame::recv(&mut small), Some(3), "too big for 2 bytes: its size, and it is taken");
            assert_eq!(frame::recv(&mut out), Some(1));
            assert_eq!((out[0], frame::recv(&mut out)), (4, None));
            b.frame_no += 1;
            assert_eq!(frame::recv(&mut out), Some(3), "a new frame starts again");
        }
    }
}

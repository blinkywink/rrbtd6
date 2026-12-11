//! Guest side of RustTD6's WebAssembly mods (host: `renderer/src/mod_wasm.rs`). A hook is an
//! exported `extern "C" fn()` named like the Rhai callback. Keep state in statics.
#![no_std]
use core::fmt::Write;

mod abi;
/// Every field id, and typed entity accessors: generated from the engine's schema
/// (`renderer/src/mod_schema.rs`), so a new engine field appears here without hand edits.
#[path = "schema_gen.rs"] pub mod fields;
use abi::*;

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { core::arch::wasm32::unreachable() }

macro_rules! numbers {
    ($($name:ident = $field:expr),*) => { $(pub fn $name() -> f64 { unsafe { host_num($field) } })* };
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
pub mod ctx { use super::{host_num, abi::*}; numbers!(cash = CTX_CASH, lives = CTX_LIVES, round = CTX_ROUND, tick = CTX_TICK, popped = CTX_POPPED, tower_count = CTX_TOWER_COUNT, bloon_count = CTX_BLOON_COUNT, sandbox = CTX_SANDBOX);
    /// api_version 2: the player whose action is running, -1 for the step's own work in co-op
    /// (always 0 in single player).
    pub fn player() -> i32 { unsafe { host_num(CTX_PLAYER) as i32 } }
}
/// The hit bloon, in `before_damage`.
pub mod bloon { use super::{host_num, abi::*}; numbers!(id = BLOON_ID, layer = BLOON_LAYER, hp = BLOON_HP, x = BLOON_X, y = BLOON_Y, distance = BLOON_DISTANCE, path = BLOON_PATH, is_moab = BLOON_IS_MOAB); }
/// `before_damage` has `damage`; `before_fire` has all of these.
pub mod event { use super::{host_num, abi::*}; numbers!(damage = EVENT_DAMAGE, owner = EVENT_OWNER, x = EVENT_X, y = EVENT_Y, direction = EVENT_DIRECTION, count = EVENT_COUNT, speed = EVENT_SPEED, pierce = EVENT_PIERCE); }

/// `before_damage`: is the hit bloon this definition (e.g. "Red")?
pub fn bloon_is(name: &str) -> bool { unsafe { host_is_name(name.as_ptr(), name.len()) != 0 } }
/// `before_damage`: does the hit bloon have this tag (native or mod-added)?
pub fn bloon_has_tag(tag: &str) -> bool { unsafe { host_has_tag(tag.as_ptr(), tag.len()) != 0 } }
// Values cross as bytes: a tag (0 unit, 1 false, 2 true, 3 i64, 4 f64, 5 string, 6 array,
// 7 map), little-endian numbers, u32 lengths, map keys as untagged strings in sorted order.

/// Reads the value at a dotted path of the Rhai `ctx`, e.g. "event.tower" or "event.items.0.id".
/// Returns the size it needs; `out` holds it only if that fits.
pub fn get_raw(path: &str, out: &mut [u8]) -> usize {
    unsafe { host_get(path.as_ptr(), path.len(), out.as_mut_ptr(), out.len()) as usize }
}
/// A read helper (`query_bloons_near`, `track_info`...); `args` is an encoded array.
pub fn call_raw(name: &str, args: &[u8], out: &mut [u8]) -> usize {
    unsafe { host_call(name.as_ptr(), name.len(), args.as_ptr(), args.len(), out.as_mut_ptr(), out.len()) as usize }
}

/// Co-op players (api_version 2; `README.md` "Players and versus"): a player is a co-op slot
/// (0-3), always 0 in single player. `ctx::player()` and `events::player()` say who acted.
pub mod players {
    use super::{call_raw, number};
    /// The filled slots as bits (bit n: slot n is in the match).
    pub fn mask() -> u8 {
        let mut out = [0u8; 41];
        let n = call_raw("players", &[6, 0, 0, 0, 0], &mut out);
        if n > out.len() || out[0] != 6 { return 0; }
        out[5..n].chunks(9).filter_map(number).fold(0, |m, s| m | 1u8.checked_shl(s as u32).unwrap_or(0))
    }
    /// How many players are in the match.
    pub fn count() -> u32 { mask().count_ones() }
    /// Player `slot`'s cash (the acting player's as it is now); `None` for a slot not in the match.
    pub fn cash_of(slot: u8) -> Option<f64> {
        let mut args = [6, 1, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0];
        args[6] = slot;
        let mut out = [0u8; 9];
        let n = call_raw("cash_of", &args, &mut out);
        if n > out.len() { return None; }
        number(&out)
    }
    /// Ends the match (`end_match`): the players in `winners` (bits, as `mask`) win, every other
    /// one loses; 0: everyone loses. Only the first end counts.
    pub fn end_match(winners: u8) -> bool {
        let mut list = [0u8; 8];
        let mut n = 0;
        for s in 0..4u8 { if winners & (1 << s) != 0 { list[n] = b'0' + s; list[n + 1] = b','; n += 2; } }
        let list = core::str::from_utf8(&list[..n.saturating_sub(1)]).unwrap_or("");
        super::try_command_fmt::<64>(format_args!("{{\"op\":\"end_match\",\"winners\":[{list}]}}"))
    }
}

/// A tagged number (3 i64, 4 f64) at the start of `b`.
fn number(b: &[u8]) -> Option<f64> {
    let n = b.get(1..9)?.try_into().ok()?;
    match b.first()? { 3 => Some(i64::from_le_bytes(n) as f64), 4 => Some(f64::from_le_bytes(n)), _ => None }
}
/// The number under `key` in an encoded map of plain values (a helper's `#{...}` result).
fn map_number(b: &[u8], key: &str) -> Option<f64> {
    let int = |at: usize| -> Option<usize> { Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize) };
    if *b.first()? != 7 { return None; }
    let mut at = 5;
    for _ in 0..int(1)? {
        let k = int(at)?;
        let name = b.get(at + 4..at + 4 + k)?;
        at += 4 + k;
        let size = match *b.get(at)? { 0..=2 => 1, 3 | 4 => 9, 5 => 5 + int(at + 1)?, _ => return None };
        if name == key.as_bytes() { return number(b.get(at..at + size)?); }
        at += size;
    }
    None
}

/// The map's tracks (`track_count`, `closest_point`; api_version 2).
pub mod track {
    use super::{call_raw, map_number, number};
    /// How many tracks the map has.
    pub fn count() -> u32 {
        let mut out = [0u8; 9];
        if call_raw("track_count", &[6, 0, 0, 0, 0], &mut out) > out.len() { return 0; }
        number(&out).map_or(0, |n| n as u32)
    }
    /// The track point nearest a map position.
    #[derive(Clone, Copy, Debug)]
    pub struct Closest { pub path: i32, pub distance: f64, pub x: f64, pub y: f64, pub heading: f64, pub dist_to_track: f64 }
    /// The track point nearest (`x`, `y`): its track, distance along it, position, heading and
    /// how far it is from (`x`, `y`). `None` on a map without tracks.
    pub fn closest(x: f64, y: f64) -> Option<Closest> {
        let mut args = [0u8; 23];
        args[0] = 6; args[1] = 2; args[5] = 4; args[14] = 4;
        args[6..14].copy_from_slice(&x.to_le_bytes());
        args[15..23].copy_from_slice(&y.to_le_bytes());
        let mut out = [0u8; 192];
        let n = call_raw("closest_point", &args, &mut out);
        let b = out.get(..n)?;
        let get = |k| map_number(b, k);
        Some(Closest { path: get("path")? as i32, distance: get("distance")?, x: get("x")?, y: get("y")?, heading: get("heading")?, dist_to_track: get("dist_to_track")? })
    }
}

fn scalar(path: &str) -> Option<[u8; 9]> {
    let mut b = [0; 9];
    (get_raw(path, &mut b) <= b.len()).then_some(b)
}
/// A number or boolean at `path`.
pub fn get_number(path: &str) -> Option<f64> {
    let b = scalar(path)?;
    let n = || b[1..].try_into().ok();
    match b[0] { 1 => Some(0.0), 2 => Some(1.0), 3 => n().map(|n| i64::from_le_bytes(n) as f64), 4 => n().map(f64::from_le_bytes), _ => None }
}
/// A string at `path`, read into `buffer` (text length + 5 bytes; `get_str_buf_len` gives the size).
pub fn get_str<'a>(path: &str, buffer: &'a mut [u8]) -> Option<&'a str> {
    let n = get_raw(path, buffer);
    if n > buffer.len() || buffer.first() != Some(&5) { return None; }
    core::str::from_utf8(buffer.get(5..n)?).ok()
}

/// The buffer size `get_str` needs for the string at `path`: its UTF-8 length + 5 (one tag byte
/// and a u32 length). `None` if the path is missing or holds a number, boolean or unit.
/// One probe with an empty buffer reads the size without copying (the host charges fuel for the
/// full size, as for any read). A value of 9 bytes or fewer is then read to check its tag. Larger
/// values cannot be checked without a buffer that big, so an array or map that large also gives
/// `Some(size)`; `get_str` on it still returns `None`.
pub fn get_str_buf_len(path: &str) -> Option<usize> {
    let n = get_raw(path, &mut []);
    let mut head = [0u8; 9];
    let tag = if n <= head.len() { get_raw(path, &mut head); Some(head[0]) } else { None };
    str_buf_len(n, tag)
}
/// `size`: what the host reported; `tag`: the first byte, known only for values of 9 bytes or fewer.
fn str_buf_len(size: usize, tag: Option<u8>) -> Option<usize> {
    (size >= 5 && tag.is_none_or(|t| t == 5)).then_some(size)
}
#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;
    use super::str_buf_len;
    /// A helper's map as the host encodes it (`mod_wasm::encode`: sorted keys, tagged values).
    #[test]
    fn map_numbers() {
        let mut b: Vec<u8> = std::vec![7, 3, 0, 0, 0];
        let key = |b: &mut Vec<u8>, k: &str| { b.extend((k.len() as u32).to_le_bytes()); b.extend(k.as_bytes()); };
        key(&mut b, "a"); b.push(5); b.extend(2u32.to_le_bytes()); b.extend(b"hi");
        key(&mut b, "path"); b.push(3); b.extend(1i64.to_le_bytes());
        key(&mut b, "x"); b.push(4); b.extend(2.5f64.to_le_bytes());
        assert_eq!(super::map_number(&b, "path"), Some(1.0));
        assert_eq!(super::map_number(&b, "x"), Some(2.5));
        assert_eq!(super::map_number(&b, "a"), None);
        assert_eq!(super::map_number(&b, "y"), None);
    }
    #[test]
    fn long_formats() {
        let long = "x".repeat(1500);
        assert!(super::format_in::<4096>(format_args!(r#"{{"op":"popup","body":"{long}"}}"#)).is_some());
        assert!(super::format_in::<256>(format_args!("{long}")).is_none());
    }
    /// SPIKE: `Cmd`'s bytes; the host's `command_bin_reads_the_sdk_bytes` reads the same ones.
    #[test]
    fn cmd_bytes() {
        let mut c = super::Cmd::<64>::new("cash").num("amount", 12.5);
        let keys = c.keys.to_le_bytes();
        unsafe { core::ptr::copy_nonoverlapping(keys.as_ptr(), (c.b.bytes.as_mut_ptr() as *mut u8).add(1), 4); }
        let mut want = vec![7, 2, 0, 0, 0, 2, 0, 0, 0, b'o', b'p', 5, 4, 0, 0, 0, b'c', b'a', b's', b'h', 6, 0, 0, 0];
        want.extend(b"amount");
        want.push(4);
        want.extend(12.5f64.to_le_bytes());
        assert_eq!(c.b.text(), &want[..]);
    }
    /// The camera command's text (the host parses the same text: `mod_camera` tests).
    #[test]
    fn camera_json() {
        let c = super::camera::Camera::new([1.5, 20.0, -3.0]).yaw(90.0).player(1).blend_ticks(0).look(0.2, -60.0, 70.0);
        let b = super::format_in::<512>(format_args!("{c}")).unwrap();
        assert_eq!(core::str::from_utf8(b.text()).unwrap(),
            r#"{"op":"camera","eye":[1.5,20,-3],"fov":60,"near":1,"far":5000,"blend_ticks":0,"yaw":90,"player":1,"mode":"look","sensitivity":0.2,"pitch_min":-60,"pitch_max":70}"#);
    }
    #[test]
    fn buf_len() {
        assert_eq!(str_buf_len(5, Some(5)), Some(5)); // ""
        assert_eq!(str_buf_len(9, Some(5)), Some(9)); // "abcd"
        assert_eq!(str_buf_len(9, Some(4)), None); // f64
        assert_eq!(str_buf_len(1, Some(0)), None); // missing
        assert_eq!(str_buf_len(1, Some(2)), None); // true
        assert_eq!(str_buf_len(40, None), Some(40));
    }
}

pub mod decide {
    use super::{host_decide, abi::*};
    fn set(field: u32, value: f64) { unsafe { host_decide(field, value) } }
    pub fn cancel() { set(DECIDE_CANCEL, 1.0) }
    pub fn unsubscribe() { set(DECIDE_UNSUBSCRIBE, 1.0) }
    pub fn damage(v: f64) { set(DECIDE_DAMAGE, v) }
    pub fn count(v: u32) { set(DECIDE_COUNT, v as f64) }
    pub fn speed(v: f64) { set(DECIDE_SPEED, v) }
    pub fn pierce(v: f64) { set(DECIDE_PIERCE, v) }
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
    pub const ABILITY: u32 = 1;
    pub const DAMAGE_OVER_TIME: u32 = 2;
    pub const STATUS: u32 = 3;
    pub const MOD: u32 = 4;
    /// `reason`: `on_bloon_gone` (popped, leaked, removed) and `on_projectile_end` (pierce,
    /// expired, removed).
    pub const POPPED: u32 = 0;
    pub const LEAKED: u32 = 1;
    pub const PIERCE: u32 = 0;
    pub const EXPIRED: u32 = 1;
    pub const REMOVED: u32 = 2;
    fn n(field: u32) -> f64 { unsafe { host_num(field) } }
    /// The hit's or the popped bloon's source (`on_hit`, `before_damage`, `on_bloon_gone`,
    /// `on_projectile_spawn`): references are 0 when unknown.
    pub fn cause() -> u32 { n(EVENT_CAUSE) as u32 }
    pub fn attacker() -> i64 { n(EVENT_ATTACKER) as i64 }
    pub fn tower() -> i64 { n(EVENT_TOWER) as i64 }
    pub fn projectile() -> i64 { n(EVENT_PROJECTILE) as i64 }
    pub fn tiers() -> [u8; 3] { [n(EVENT_TIER_TOP) as u8, n(EVENT_TIER_MIDDLE) as u8, n(EVENT_TIER_BOTTOM) as u8] }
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
    pub const UP: u32 = INPUT_UP;
    pub const REPEAT: u32 = INPUT_REPEAT;
    pub const MOVE: u32 = INPUT_MOVE;
    pub const WHEEL: u32 = INPUT_WHEEL;
    /// Buttons.
    pub const LEFT: u32 = MOUSE_LEFT;
    pub const RIGHT: u32 = MOUSE_RIGHT;
    pub const MIDDLE: u32 = MOUSE_MIDDLE;
    /// Modifier bits (`mods()`).
    pub const SHIFT: u32 = MOD_SHIFT;
    pub const CTRL: u32 = MOD_CTRL;
    pub const ALT: u32 = MOD_ALT;
    pub const META: u32 = MOD_META;
    /// The player (co-op slot, 0 in single player) whose input this is.
    pub fn player() -> u32 { n(EVENT_PLAYER) as u32 }
    /// `DOWN`, `UP`, `REPEAT` (keys), `MOVE`, `WHEEL` (mouse).
    pub fn action() -> u32 { n(EVENT_ACTION) as u32 }
    /// `on_key`: the key's code (`KEY_*`); `get_str("event.key", ..)` gives its name.
    pub fn key() -> u32 { n(EVENT_CODE) as u32 }
    pub fn mods() -> u32 { n(EVENT_MODS) as u32 }
    pub fn shift() -> bool { mods() & SHIFT != 0 }
    pub fn ctrl() -> bool { mods() & CTRL != 0 }
    pub fn alt() -> bool { mods() & ALT != 0 }
    pub fn meta() -> bool { mods() & META != 0 }
    /// `on_mouse` down / up: `LEFT`, `RIGHT` or `MIDDLE`; `None` for moves and the wheel.
    pub fn button() -> Option<u32> { let b = n(EVENT_BUTTON); (b >= 0.0).then_some(b as u32) }
    /// `on_mouse`: the map position (0, 0 when not over the map).
    pub fn mouse_x() -> f64 { n(EVENT_X) }
    pub fn mouse_y() -> f64 { n(EVENT_Y) }
    /// `on_mouse`: the window position, in pixels.
    pub fn screen_x() -> f64 { n(EVENT_SCREEN_X) }
    pub fn screen_y() -> f64 { n(EVENT_SCREEN_Y) }
    /// `on_mouse`: over the map, not the game's HUD.
    pub fn over_map() -> bool { n(EVENT_OVER_MAP) != 0.0 }
    /// `on_mouse` `WHEEL`: the batch's scroll, summed.
    pub fn wheel_x() -> f64 { n(EVENT_WHEEL_X) }
    pub fn wheel_y() -> f64 { n(EVENT_WHEEL_Y) }
    /// Events of this player's batch dropped past the per-batch caps.
    pub fn dropped() -> u32 { n(EVENT_DROPPED) as u32 }
    /// `on_mouse` move: the pointer's movement since the last move, logical pixels (raw while the
    /// pointer is locked: `camera::pointer_lock`).
    pub fn dx() -> f64 { n(EVENT_DX) }
    pub fn dy() -> f64 { n(EVENT_DY) }
    /// The mod-camera look (degrees; `camera::Camera::look`): `on_key` / `on_mouse` the event's
    /// player's, `on_tick` slot 0's (single player: the player). 0 without one.
    pub fn look_yaw() -> f64 { n(EVENT_LOOK_YAW) }
    pub fn look_pitch() -> f64 { n(EVENT_LOOK_PITCH) }
    /// `on_tick`: co-op slot `player`'s look (yaw, pitch), (0, 0) without one.
    pub fn look(player: u32) -> (f64, f64) {
        let mut path = [0u8; 16];
        let at = |k: u8, path: &mut [u8; 16]| -> f64 {
            // "event.looks.P.K"
            let head = b"event.looks.";
            path[..12].copy_from_slice(head);
            path[12] = b'0' + (player.min(9) as u8);
            path[13] = b'.';
            path[14] = b'0' + k;
            core::str::from_utf8(&path[..15]).ok().and_then(super::get_number).unwrap_or(0.0)
        };
        (at(0, &mut path), at(1, &mut path))
    }
    /// Key codes.
    pub const KEY_A: u32 = abi::KEY_A;
    pub const KEY_B: u32 = abi::KEY_B;
    pub const KEY_C: u32 = abi::KEY_C;
    pub const KEY_D: u32 = abi::KEY_D;
    pub const KEY_E: u32 = abi::KEY_E;
    pub const KEY_F: u32 = abi::KEY_F;
    pub const KEY_G: u32 = abi::KEY_G;
    pub const KEY_H: u32 = abi::KEY_H;
    pub const KEY_I: u32 = abi::KEY_I;
    pub const KEY_J: u32 = abi::KEY_J;
    pub const KEY_K: u32 = abi::KEY_K;
    pub const KEY_L: u32 = abi::KEY_L;
    pub const KEY_M: u32 = abi::KEY_M;
    pub const KEY_N: u32 = abi::KEY_N;
    pub const KEY_O: u32 = abi::KEY_O;
    pub const KEY_P: u32 = abi::KEY_P;
    pub const KEY_Q: u32 = abi::KEY_Q;
    pub const KEY_R: u32 = abi::KEY_R;
    pub const KEY_S: u32 = abi::KEY_S;
    pub const KEY_T: u32 = abi::KEY_T;
    pub const KEY_U: u32 = abi::KEY_U;
    pub const KEY_V: u32 = abi::KEY_V;
    pub const KEY_W: u32 = abi::KEY_W;
    pub const KEY_X: u32 = abi::KEY_X;
    pub const KEY_Y: u32 = abi::KEY_Y;
    pub const KEY_Z: u32 = abi::KEY_Z;
    pub const KEY_0: u32 = abi::KEY_0;
    pub const KEY_1: u32 = abi::KEY_1;
    pub const KEY_2: u32 = abi::KEY_2;
    pub const KEY_3: u32 = abi::KEY_3;
    pub const KEY_4: u32 = abi::KEY_4;
    pub const KEY_5: u32 = abi::KEY_5;
    pub const KEY_6: u32 = abi::KEY_6;
    pub const KEY_7: u32 = abi::KEY_7;
    pub const KEY_8: u32 = abi::KEY_8;
    pub const KEY_9: u32 = abi::KEY_9;
    pub const KEY_F1: u32 = abi::KEY_F1;
    pub const KEY_F2: u32 = abi::KEY_F2;
    pub const KEY_F3: u32 = abi::KEY_F3;
    pub const KEY_F4: u32 = abi::KEY_F4;
    pub const KEY_F5: u32 = abi::KEY_F5;
    pub const KEY_F6: u32 = abi::KEY_F6;
    pub const KEY_F7: u32 = abi::KEY_F7;
    pub const KEY_F8: u32 = abi::KEY_F8;
    pub const KEY_F9: u32 = abi::KEY_F9;
    pub const KEY_F10: u32 = abi::KEY_F10;
    pub const KEY_F11: u32 = abi::KEY_F11;
    pub const KEY_F12: u32 = abi::KEY_F12;
    pub const KEY_SPACE: u32 = abi::KEY_SPACE;
    pub const KEY_ENTER: u32 = abi::KEY_ENTER;
    pub const KEY_TAB: u32 = abi::KEY_TAB;
    pub const KEY_BACKSPACE: u32 = abi::KEY_BACKSPACE;
    pub const KEY_ESCAPE: u32 = abi::KEY_ESCAPE;
    pub const KEY_INSERT: u32 = abi::KEY_INSERT;
    pub const KEY_DELETE: u32 = abi::KEY_DELETE;
    pub const KEY_HOME: u32 = abi::KEY_HOME;
    pub const KEY_END: u32 = abi::KEY_END;
    pub const KEY_PAGE_UP: u32 = abi::KEY_PAGE_UP;
    pub const KEY_PAGE_DOWN: u32 = abi::KEY_PAGE_DOWN;
    pub const KEY_UP: u32 = abi::KEY_UP;
    pub const KEY_DOWN: u32 = abi::KEY_DOWN;
    pub const KEY_LEFT: u32 = abi::KEY_LEFT;
    pub const KEY_RIGHT: u32 = abi::KEY_RIGHT;
    pub const KEY_MINUS: u32 = abi::KEY_MINUS;
    pub const KEY_EQUAL: u32 = abi::KEY_EQUAL;
    pub const KEY_COMMA: u32 = abi::KEY_COMMA;
    pub const KEY_PERIOD: u32 = abi::KEY_PERIOD;
    pub const KEY_SLASH: u32 = abi::KEY_SLASH;
    pub const KEY_SEMICOLON: u32 = abi::KEY_SEMICOLON;
    pub const KEY_APOSTROPHE: u32 = abi::KEY_APOSTROPHE;
    pub const KEY_LEFT_BRACKET: u32 = abi::KEY_LEFT_BRACKET;
    pub const KEY_RIGHT_BRACKET: u32 = abi::KEY_RIGHT_BRACKET;
    pub const KEY_BACKSLASH: u32 = abi::KEY_BACKSLASH;
    pub const KEY_GRAVE: u32 = abi::KEY_GRAVE;
    pub const KEY_NUM0: u32 = abi::KEY_NUM0;
    pub const KEY_NUM1: u32 = abi::KEY_NUM1;
    pub const KEY_NUM2: u32 = abi::KEY_NUM2;
    pub const KEY_NUM3: u32 = abi::KEY_NUM3;
    pub const KEY_NUM4: u32 = abi::KEY_NUM4;
    pub const KEY_NUM5: u32 = abi::KEY_NUM5;
    pub const KEY_NUM6: u32 = abi::KEY_NUM6;
    pub const KEY_NUM7: u32 = abi::KEY_NUM7;
    pub const KEY_NUM8: u32 = abi::KEY_NUM8;
    pub const KEY_NUM9: u32 = abi::KEY_NUM9;
    pub const KEY_NUM_ENTER: u32 = abi::KEY_NUM_ENTER;
    pub const KEY_LEFT_SHIFT: u32 = abi::KEY_LEFT_SHIFT;
    pub const KEY_RIGHT_SHIFT: u32 = abi::KEY_RIGHT_SHIFT;
    pub const KEY_LEFT_CTRL: u32 = abi::KEY_LEFT_CTRL;
    pub const KEY_RIGHT_CTRL: u32 = abi::KEY_RIGHT_CTRL;
    pub const KEY_LEFT_ALT: u32 = abi::KEY_LEFT_ALT;
    pub const KEY_RIGHT_ALT: u32 = abi::KEY_RIGHT_ALT;
    pub const KEY_LEFT_META: u32 = abi::KEY_LEFT_META;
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

/// Any command from `mods/README.md`, as JSON. Not usable from `before_*` hooks. Up to 256 KiB
/// (all of a callback's commands share that), 512 commands per callback.
pub fn command(json: &str) { unsafe { host_command(json.as_ptr(), json.len()); } }

/// A formatting buffer that is never zeroed: wasmi charges fuel per byte for zeroing, so a
/// zeroed 4 KiB buffer per command used up a call's fuel after a few dozen commands.
struct Buffer<const N: usize> { bytes: core::mem::MaybeUninit<[u8; N]>, len: usize }
impl<const N: usize> Buffer<N> {
    fn text(&self) -> &[u8] {
        // SAFETY: the first `len` bytes were written by `write_str`.
        unsafe { core::slice::from_raw_parts(self.bytes.as_ptr() as *const u8, self.len) }
    }
}
impl<const N: usize> Write for Buffer<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len.checked_add(s.len()).filter(|&e| e <= N).ok_or(core::fmt::Error)?;
        // SAFETY: `len..end` is inside the N-byte buffer.
        unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), (self.bytes.as_mut_ptr() as *mut u8).add(self.len), s.len()); }
        self.len = end;
        Ok(())
    }
}
/// Formats into an `N`-byte stack buffer; `None` if the text doesn't fit.
fn format_in<const N: usize>(args: core::fmt::Arguments<'_>) -> Option<Buffer<N>> {
    let mut b = Buffer { bytes: core::mem::MaybeUninit::uninit(), len: 0 };
    b.write_fmt(args).ok()?;
    Some(b)
}
/// `command` with formatting, for commands up to 4 KiB (a UI tree of a few widgets); a longer
/// one is dropped. Use `try_command_fmt` to know, or `command` with a `&'static str` (the host
/// takes up to 256 KiB).
pub fn command_fmt(args: core::fmt::Arguments<'_>) { try_command_fmt::<4096>(args); }
/// `command_fmt` with an `N`-byte stack buffer (the stack is 1 MiB; the host's limit is 256 KiB
/// of commands per callback). Returns `false`, sending nothing, if the text doesn't fit in `N`
/// bytes or the host refused the command. Fuel: each formatted `f64` costs thousands of
/// instructions; format whole numbers as integers (`x as i64`).
pub fn try_command_fmt<const N: usize>(args: core::fmt::Arguments<'_>) -> bool {
    let Some(b) = format_in::<N>(args) else { return false };
    core::str::from_utf8(b.text()).is_ok_and(|s| unsafe { host_command(s.as_ptr(), s.len()) } != 0)
}

/// SPIKE: any command as an encoded map (`command_bin`): numbers go as raw f64 / i64 bytes, so no
/// float formatting and no JSON. `Cmd::<256>::new("cash").num("amount", 12.5).send()`. Nested
/// values (a widget tree) aren't covered yet: use `command` for those.
pub struct Cmd<const N: usize> { b: Buffer<N>, keys: u32, bad: bool }
impl<const N: usize> Cmd<N> {
    pub fn new(op: &str) -> Self {
        let mut c = Cmd { b: Buffer { bytes: core::mem::MaybeUninit::uninit(), len: 0 }, keys: 0, bad: false };
        c.raw(&[7, 0, 0, 0, 0]);
        c.str("op", op)
    }
    fn raw(&mut self, bytes: &[u8]) {
        if self.bad || self.b.len + bytes.len() > N { self.bad = true; return; }
        // SAFETY: `len..len + bytes.len()` is inside the N-byte buffer.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), (self.b.bytes.as_mut_ptr() as *mut u8).add(self.b.len), bytes.len()); }
        self.b.len += bytes.len();
    }
    fn key(&mut self, k: &str, tag: u8) { self.keys += 1; self.raw(&(k.len() as u32).to_le_bytes()); self.raw(k.as_bytes()); self.raw(&[tag]); }
    pub fn num(mut self, k: &str, v: f64) -> Self { self.key(k, 4); self.raw(&v.to_le_bytes()); self }
    pub fn int(mut self, k: &str, v: i64) -> Self { self.key(k, 3); self.raw(&v.to_le_bytes()); self }
    pub fn bool(mut self, k: &str, v: bool) -> Self { self.key(k, 1 + v as u8); self }
    pub fn str(mut self, k: &str, v: &str) -> Self { self.key(k, 5); self.raw(&(v.len() as u32).to_le_bytes()); self.raw(v.as_bytes()); self }
    /// `[x, y]`-style number lists (`pos`).
    pub fn nums(mut self, k: &str, v: &[f64]) -> Self {
        self.key(k, 6);
        self.raw(&(v.len() as u32).to_le_bytes());
        for x in v { self.raw(&[4]); self.raw(&x.to_le_bytes()); }
        self
    }
    /// Sends it; false if it didn't fit in `N` bytes or the host refused it.
    pub fn send(mut self) -> bool {
        if self.bad { return false; }
        let keys = self.keys.to_le_bytes();
        // SAFETY: bytes 1..5 were written by `new`.
        unsafe { core::ptr::copy_nonoverlapping(keys.as_ptr(), (self.b.bytes.as_mut_ptr() as *mut u8).add(1), 4); }
        let t = self.b.text();
        unsafe { host_command_bin(t.as_ptr(), t.len()) != 0 }
    }
}

/// `api_version: 2`: the world camera, mouse look and pointer lock (`mods/README.md`, "Camera").
/// Unity coordinates: `eye` = [map x, height, map y]; degrees; yaw 0 looks toward +z (up the
/// screen in the stock view), 90 toward +x; pitch positive looks up. Presentation only: the
/// camera isn't part of the game state; in look mode the look comes back as input
/// (`input::look_yaw` / `look_pitch` / `look`).
pub mod camera {
    use core::fmt;
    /// A `camera` command; `send` it. Unset fields keep the host's defaults (yaw / pitch: the
    /// view's current ones; fov 60, near 1, far 5000, blend 1 step, every player).
    #[derive(Clone, Copy, Debug)]
    pub struct Camera { eye: [f64; 3], yaw: Option<f64>, pitch: Option<f64>, fov: f64, near: f64, far: f64, player: Option<u32>, blend_ticks: u32, look: Option<(f64, f64, f64)> }
    impl Camera {
        pub fn new(eye: [f64; 3]) -> Self { Camera { eye, yaw: None, pitch: None, fov: 60.0, near: 1.0, far: 5000.0, player: None, blend_ticks: 1, look: None } }
        pub fn yaw(mut self, degrees: f64) -> Self { self.yaw = Some(degrees); self }
        pub fn pitch(mut self, degrees: f64) -> Self { self.pitch = Some(degrees); self }
        /// Vertical field of view, 20-120 degrees.
        pub fn fov(mut self, degrees: f64) -> Self { self.fov = degrees; self }
        pub fn near(mut self, near: f64) -> Self { self.near = near; self }
        pub fn far(mut self, far: f64) -> Self { self.far = far; self }
        /// Only this co-op slot's view (default: every player's).
        pub fn player(mut self, slot: u32) -> Self { self.player = Some(slot); self }
        /// Steps to blend from the current view to this one (0 snaps; 1, the default, makes one
        /// command a tick smooth).
        pub fn blend_ticks(mut self, ticks: u32) -> Self { self.blend_ticks = ticks; self }
        /// Look mode: the mouse turns the view every frame (`sensitivity` degrees a pixel, pitch
        /// within `pitch_min`..`pitch_max`); set yaw / pitch only to snap the look.
        pub fn look(mut self, sensitivity: f64, pitch_min: f64, pitch_max: f64) -> Self { self.look = Some((sensitivity, pitch_min, pitch_max)); self }
        pub fn send(&self) -> bool { super::try_command_fmt::<512>(format_args!("{self}")) }
    }
    impl fmt::Display for Camera {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let [x, y, z] = self.eye;
            write!(f, "{{\"op\":\"camera\",\"eye\":[{x},{y},{z}],\"fov\":{},\"near\":{},\"far\":{},\"blend_ticks\":{}", self.fov, self.near, self.far, self.blend_ticks)?;
            if let Some(v) = self.yaw { write!(f, ",\"yaw\":{v}")?; }
            if let Some(v) = self.pitch { write!(f, ",\"pitch\":{v}")?; }
            if let Some(p) = self.player { write!(f, ",\"player\":{p}")?; }
            if let Some((s, lo, hi)) = self.look { write!(f, ",\"mode\":\"look\",\"sensitivity\":{s},\"pitch_min\":{lo},\"pitch_max\":{hi}")?; }
            f.write_str("}")
        }
    }
    /// Back to the stock camera (`None`: every player's).
    pub fn reset(player: Option<u32>) -> bool {
        match player { Some(p) => super::try_command_fmt::<64>(format_args!("{{\"op\":\"camera_reset\",\"player\":{p}}}")), None => super::try_command_fmt::<64>(format_args!("{{\"op\":\"camera_reset\"}}")) }
    }
    /// Grab and hide the pointer (released by menus, focus loss and Escape; `on` again re-takes it
    /// after Escape). While locked, `on_mouse` moves carry raw `input::dx` / `dy` and clicks land at
    /// the map view's centre.
    pub fn pointer_lock(on: bool, player: Option<u32>) -> bool {
        match player { Some(p) => super::try_command_fmt::<96>(format_args!("{{\"op\":\"pointer_lock\",\"on\":{on},\"player\":{p}}}")), None => super::try_command_fmt::<96>(format_args!("{{\"op\":\"pointer_lock\",\"on\":{on}}}")) }
    }
}

/// `api_version: 2`: bloons, towers and projectiles by reference (`mods/README.md`, "Mod API 2").
/// Reads are immediate; `set` and `damage` are queued in call order for the next simulation
/// boundary; `data` and `timer` are immediate. A mod sees only its own data and timers.
pub mod entity {
    use super::*;
    /// Kind in bits 48-50, id below; 0 is none. Exact as an f64 (`num(field("event.ref"))`).
    pub type Ref = i64;
    pub const BLOON: u8 = 1;
    pub const TOWER: u8 = 2;
    pub const PROJECTILE: u8 = 3;
    pub fn make(kind: u8, id: u64) -> Ref { if id == 0 || id >= 1 << 48 { 0 } else { ((kind as i64) << 48) | id as i64 } }
    pub fn bloon(id: u64) -> Ref { make(BLOON, id) }
    pub fn tower(id: u64) -> Ref { make(TOWER, id) }
    pub fn projectile(id: u64) -> Ref { make(PROJECTILE, id) }
    /// The entity an event is about (`on_timer`'s, `before_damage`'s bloon).
    pub fn event_ref() -> Ref { num(field("event.ref")) as Ref }
    pub fn kind(r: Ref) -> u8 { (r >> 48) as u8 }
    pub fn id(r: Ref) -> u64 { r as u64 & ((1 << 48) - 1) }
    /// Statuses: done (or queued), the entity is gone, the arguments are refused.
    pub const OK: u32 = 0;
    pub const GONE: u32 = 1;
    pub const INVALID: u32 = 2;
    /// `query` and `bloon.properties` bits: native BloonProperties (a Zebra is BLACK | WHITE), then
    /// these.
    pub const LEAD: u32 = 1;
    pub const BLACK: u32 = 2;
    pub const WHITE: u32 = 4;
    pub const PURPLE: u32 = 8;
    pub const FROZEN: u32 = 16;
    pub const CAMO: u32 = 32;
    pub const FORTIFIED: u32 = 64;
    pub const REGROW: u32 = 128;
    pub const MOAB: u32 = 256;

    /// A native field (`field("bloon.hp")`); None if the entity is gone or has no such field.
    pub fn get(r: Ref, field: u32) -> Option<f64> { let v = unsafe { host_entity_get(r, field) }; (!v.is_nan()).then_some(v) }
    pub fn set(r: Ref, field: u32, value: f64) -> u32 { unsafe { host_entity_set(r, field, value, 0) } }
    /// A bloon's property bits now (`bloon.properties`: what native immunity checks, plus CAMO,
    /// FORTIFIED, REGROW, MOAB); None if it is gone. `properties(r)? & LEAD != 0`.
    pub fn properties(r: Ref) -> Option<u32> { get(r, field("bloon.properties")).map(|v| v as u32) }
    /// `set` that is refused if the bloon is no longer on this layer.
    pub fn set_on_layer(r: Ref, field: u32, value: f64, layer: u64) -> u32 { unsafe { host_entity_set(r, field, value, layer as i64) } }
    /// This mod's bytes on `r` into `out`: their length (all of them are there only if it fits),
    /// or None if `r` is gone. At most 512.
    pub fn data(r: Ref, out: &mut [u8]) -> Option<usize> { let n = unsafe { host_data(r, out.as_mut_ptr(), out.len()) }; (n >= 0).then_some(n as usize) }
    pub fn set_data(r: Ref, bytes: &[u8]) -> u32 { unsafe { host_set_data(r, bytes.as_ptr(), bytes.len()) } }
    /// Calls `on_timer` `ticks` simulation steps from now; 0 cancels. Up to 8 names per entity.
    pub fn timer(r: Ref, name: &str, ticks: u32) -> u32 { unsafe { host_timer(r, name.as_ptr(), name.len(), ticks as i64) } }
    /// Damages a bloon (queued). `tag` reaches `before_damage` as `event.tag`; `credit` is a tower
    /// reference (or 0) that gets the pops.
    pub fn damage(r: Ref, amount: u32, tag: &str, credit: Ref) -> u32 { unsafe { host_damage(r, amount as i64, tag.as_ptr(), tag.len(), credit, 0) } }
    pub fn damage_on_layer(r: Ref, amount: u32, tag: &str, credit: Ref, layer: u64) -> u32 {
        unsafe { host_damage(r, amount as i64, tag.as_ptr(), tag.len(), credit, layer as i64) }
    }

    /// A query: `Query::bloons().circle(x, y, 40.0).lacks(CAMO).run(&mut out)`. Nearest first for
    /// a circle; otherwise bloons furthest along the track first, towers and projectiles by id.
    #[derive(Clone)]
    pub struct Query { buf: [u8; 192], len: usize, keys: u32, limit: bool, bad: bool }
    impl Query {
        fn new(kind: &str) -> Self { Query { buf: [0; 192], len: 5, keys: 0, limit: false, bad: false }.text_key("kind", kind) }
        pub fn bloons() -> Self { Self::new("bloon") }
        pub fn towers() -> Self { Self::new("tower") }
        pub fn projectiles() -> Self { Self::new("projectile") }
        fn put(&mut self, b: &[u8]) { match self.buf.get_mut(self.len..self.len + b.len()) { Some(d) => { d.copy_from_slice(b); self.len += b.len(); } None => self.bad = true } }
        fn key(&mut self, k: &str) { self.keys += 1; self.put(&(k.len() as u32).to_le_bytes()); self.put(k.as_bytes()); }
        fn int_key(mut self, k: &str, v: i64) -> Self { self.key(k); self.put(&[3]); self.put(&v.to_le_bytes()); self }
        fn text_key(mut self, k: &str, v: &str) -> Self { self.key(k); self.put(&[5]); self.put(&(v.len() as u32).to_le_bytes()); self.put(v.as_bytes()); self }
        fn floats(mut self, k: &str, v: [f64; 3]) -> Self {
            self.key(k); self.put(&[6]); self.put(&3u32.to_le_bytes());
            for x in v { self.put(&[4]); self.put(&x.to_le_bytes()); }
            self
        }
        pub fn circle(self, x: f64, y: f64, radius: f64) -> Self { self.floats("circle", [x, y, radius]) }
        /// Bloons on `path` from `from` to `to` along it.
        pub fn path(self, path: u32, from: f64, to: f64) -> Self {
            let mut q = self; q.key("path"); q.put(&[6]); q.put(&3u32.to_le_bytes());
            q.put(&[3]); q.put(&(path as i64).to_le_bytes());
            for x in [from, to] { q.put(&[4]); q.put(&x.to_le_bytes()); }
            q
        }
        pub fn has(self, bits: u32) -> Self { self.int_key("has", bits as i64) }
        pub fn lacks(self, bits: u32) -> Self { self.int_key("lacks", bits as i64) }
        /// A bloon's (e.g. "Red") or tower's (e.g. "DartMonkey") definition.
        pub fn name(self, name: &str) -> Self { self.text_key("name", name) }
        /// A bloon's native or mod tag.
        pub fn tag(self, tag: &str) -> Self { self.text_key("tag", tag) }
        /// Bloons or towers with this status (this mod's id, or `mod:id` another's).
        pub fn status(self, id: &str) -> Self { self.text_key("status", id) }
        pub fn exclude(self, r: Ref) -> Self { self.int_key("exclude", r) }
        /// At most this many (1-256); `run` uses `out`'s length otherwise.
        pub fn limit(self, n: u32) -> Self { let mut q = self.int_key("limit", n as i64); q.limit = true; q }
        /// Fills `out` and returns how many matched (out holds the first `out.len()`), or None if
        /// the query was refused.
        pub fn run(&self, out: &mut [Ref]) -> Option<usize> {
            let mut q = self.clone();
            if !q.limit { q = q.int_key("limit", out.len().clamp(1, 256) as i64); }
            if q.bad { return None; }
            q.buf[0] = 7;
            q.buf[1..5].copy_from_slice(&q.keys.to_le_bytes());
            let n = unsafe { host_query(q.buf.as_ptr(), q.len, out.as_mut_ptr(), out.len()) };
            (n >= 0).then_some(n as usize)
        }
    }
}

/// What the mod shows on bloons and towers, and projectiles' tint (api_version 2).
/// Presentation only: it never affects the game. Colours are `0xrrggbb`; icons are the manifest's
/// (`Mod.icon_file` in tools/modsdk.py). A projectile takes only `tint` and `seconds`.
pub mod visual {
    use super::entity::Ref;
    use super::*;
    /// A look to show: `Look::new().tint(0x80ff80).bar(0.5).seconds(2.0).show(r)`.
    pub struct Look { buf: [u8; 192], len: usize, keys: u32, bad: bool }
    impl Look {
        pub fn new() -> Self { Look { buf: [0; 192], len: 5, keys: 0, bad: false } }
        fn put(&mut self, b: &[u8]) { match self.buf.get_mut(self.len..self.len + b.len()) { Some(d) => { d.copy_from_slice(b); self.len += b.len(); } None => self.bad = true } }
        fn key(&mut self, k: &str) { self.keys += 1; self.put(&(k.len() as u32).to_le_bytes()); self.put(k.as_bytes()); }
        fn text_key(mut self, k: &str, v: &str) -> Self { self.key(k); self.put(&[5]); self.put(&(v.len() as u32).to_le_bytes()); self.put(v.as_bytes()); self }
        fn number(mut self, k: &str, v: f64) -> Self { self.key(k); self.put(&[4]); self.put(&v.to_le_bytes()); self }
        fn rgb(self, k: &str, rgb: u32) -> Self {
            let mut s = *b"#000000";
            for (i, c) in s[1..].iter_mut().enumerate() { *c = b"0123456789abcdef"[(rgb >> (20 - 4 * i) & 15) as usize]; }
            self.text_key(k, core::str::from_utf8(&s).unwrap_or(""))
        }
        pub fn tint(self, rgb: u32) -> Self { self.rgb("tint", rgb) }
        /// The bar's and effect's colour.
        pub fn color(self, rgb: u32) -> Self { self.rgb("color", rgb) }
        pub fn icon(self, path: &str) -> Self { self.text_key("icon", path) }
        /// A bar filled this far (0-1).
        pub fn bar(self, fill: f64) -> Self { self.number("bar", fill) }
        /// "ring" or "sparkle".
        pub fn effect(self, name: &str) -> Self { self.text_key("effect", name) }
        /// How long (0: until `hide`).
        pub fn seconds(self, secs: f64) -> Self { self.number("seconds", secs) }
        /// The entity's texel in this mod's shader data (0-4095): the `sprites` hook reads it as
        /// `rtd6_slot` (e.g. `glow_slot(rtd6_slot)`). Presentation only.
        pub fn slot(mut self, n: u16) -> Self { self.key("slot"); self.put(&[3]); self.put(&(n as i64).to_le_bytes()); self }
        /// Replaces this mod's look on `r`: 0 done, 1 gone, 2 refused.
        pub fn show(mut self, r: Ref) -> u32 {
            if self.bad { return 2; }
            self.buf[0] = 7;
            self.buf[1..5].copy_from_slice(&self.keys.to_le_bytes());
            unsafe { host_visual_show(r, self.buf.as_ptr(), self.len) }
        }
    }
    pub fn hide(r: Ref) -> u32 { unsafe { host_visual_hide(r) } }
    /// Text rising from `r` (at most 48 characters).
    pub fn float_text(r: Ref, text: &str, rgb: u32) -> u32 { unsafe { host_float_text(r, text.as_ptr(), text.len(), rgb) } }
}

/// Shader data (api_version 2): the manifest's `shaders.data` textures and `shaders.uniforms`,
/// read by the mod's GLSL hooks. Presentation only: nothing here changes the game.
pub mod shader {
    use super::abi::*;
    /// A data texture mirrored in a buffer of N bytes (4 per texel, row-major), with its own dirty
    /// range: write texels, then `flush` copies the changed bytes and marks them for upload.
    pub struct Data<const N: usize> { bytes: [u8; N], lo: usize, hi: usize }
    impl<const N: usize> Data<N> {
        pub const fn new() -> Self { Data { bytes: [0; N], lo: usize::MAX, hi: 0 } }
        /// Texel `i`'s RGBA; widens the dirty range.
        pub fn texel(&mut self, i: usize, rgba: [u8; 4]) {
            let Some(t) = self.bytes.get_mut(i * 4..i * 4 + 4) else { return };
            t.copy_from_slice(&rgba);
            self.lo = self.lo.min(i * 4);
            self.hi = self.hi.max(i * 4 + 4);
        }
        /// The whole buffer, all of it marked dirty.
        pub fn bytes_mut(&mut self) -> &mut [u8; N] { self.lo = 0; self.hi = N; &mut self.bytes }
        /// `shader_write` of the dirty bytes, then `shader_dirty` of the same texels; clears the
        /// range. 0 done (or nothing to do), 2 refused.
        pub fn flush(&mut self, name: &str) -> u32 {
            if self.lo >= self.hi { return 0; }
            let id = unsafe { host_shader_id(name.as_ptr(), name.len()) };
            let (lo, hi) = (self.lo, self.hi);
            self.lo = usize::MAX;
            self.hi = 0;
            let w = unsafe { host_shader_write(id, lo as u32, self.bytes[lo..hi].as_ptr(), hi - lo) };
            if w != 0 { return w; }
            unsafe { host_shader_dirty(id, (lo / 4) as u32, ((hi - lo + 3) / 4) as u32) }
        }
    }
    /// Sets uniform `name` (a `#define` in the hooks). 0 done, 2 refused.
    pub fn uniform(name: &str, v: [f32; 4]) -> u32 {
        let id = unsafe { host_shader_id(name.as_ptr(), name.len()) };
        unsafe { host_shader_uniform(id, v[0] as f64, v[1] as f64, v[2] as f64, v[3] as f64) }
    }
    /// Little-endian bytes for `rtd6_u16` / `rtd6_unorm16` in the hook.
    pub fn pack_u16(v: u16) -> [u8; 2] { v.to_le_bytes() }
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
    pub fn event_stacks() -> u32 { get_number("event.stacks").unwrap_or(0.0) as u32 }
    /// `on_status_end`: a script removed it (else it expired).
    pub fn event_removed() -> bool { let mut b = [0u8; 8]; get_str("event.reason", &mut b) == Some("removed") }
    /// Whether the event's status is `id` (this mod's ids, without the mod).
    pub fn event_is(id: &str) -> bool { let mut b = [0u8; 32]; get_str("event.status", &mut b) == Some(id) }
}

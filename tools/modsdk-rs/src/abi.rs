//! The RustTD6 mod Wasm ABI: a standalone "header" for any guest language. Host side:
//! `renderer/src/mod_wasm.rs` (a test there checks this file against the host's imports).
//!
//! Every import lives in the module `"rtd6"`. Wasm types: `u32`/`usize`/pointers are `i32`, `i64`
//! and `f64` as written. Pointers point into the guest's exported `memory`. Strings are UTF-8
//! (ptr, len). The guest exports hooks as `() -> ()` functions named like the Rhai callbacks
//! (`before_damage`, `on_pop`, ...). Each import's `Needs api_version N` is the manifest's
//! `api_version`; a module that imports one the manifest's version lacks is refused at load.
//!
//! Encoded values (`get`, `call`, `query`, `visual_show`): a tag byte (0 unit, 1 false, 2 true,
//! 3 i64, 4 f64, 5 string, 6 array, 7 map), little-endian numbers, u32 lengths, map keys as
//! untagged strings in sorted order. A string is the tag 5, a u32 byte length, then the text (text
//! + 5 bytes; a missing path is the unit value, 1 byte). Output buffers: `get` and `call` return the
//! full encoded size even when the buffer is too small, and write nothing then. A probe with a
//! zero-length buffer therefore reads the size; the host charges fuel for the full size on every
//! call, probes included.
//!
//! Commands (`mods/README.md`) need no import. The module exports `rtd6_commands() -> u32`,
//! returning the address of a header of two little-endian u32s: `ptr`, `len`. During a hook the
//! guest appends commands to its own memory at `ptr..ptr + len`, each one encoded map (the format
//! above), and raises `len`. After the hook returns (or traps) the host reads them and sets `len`
//! to 0; `ptr` is the guest's to keep. A callback's commands are at most 256 KiB and 512 of them;
//! `before_*` hooks send none. The host calls `rtd6_commands` once at load and refuses a module
//! without it. A whole-number f64 reads as an integer, so integer fields take any number.
//!
//! Panics. A module may export `rtd6_panic() -> u32`, returning the address of a header of two
//! little-endian u32s: `ptr`, `len`. Before it traps, the guest writes a message (UTF-8, at most
//! 256 bytes) at `ptr` and then sets `len`. After a trapped hook (or `on_frame`) the host reads it,
//! shows it with the error that turns the script off, and sets `len` to 0. The host calls
//! `rtd6_panic` once at load; a module without it only reports "unreachable". The SDK's panic
//! handler does this (feature `panic-message`, on by default).
//!
//! Keep one import per line in the form `#[link_name = "x"] pub(crate) fn host_x(a: T, ...) -> R;`
//! preceded by a `/// Needs api_version N` line: the host test parses exactly that.

#![allow(dead_code)]

/// The import module name.
pub(crate) const MODULE: &str = "rtd6";
/// The lowest and highest manifest `api_version` this ABI describes.
pub(crate) const API_VERSION_MIN: u32 = 2;
pub(crate) const API_VERSION_MAX: u32 = 2;

// `num` field ids (what `host_num` takes). Ids not listed read 0 (api 1) or come from `field`.
/// Any hook: the match.
pub(crate) const CTX_CASH: u32 = 0;
pub(crate) const CTX_LIVES: u32 = 1;
pub(crate) const CTX_ROUND: u32 = 2;
pub(crate) const CTX_TICK: u32 = 3;
pub(crate) const CTX_POPPED: u32 = 4;
pub(crate) const CTX_TOWER_COUNT: u32 = 5;
pub(crate) const CTX_BLOON_COUNT: u32 = 6;
pub(crate) const CTX_SANDBOX: u32 = 7;
/// `before_damage`: the hit bloon.
pub(crate) const BLOON_ID: u32 = 10;
pub(crate) const BLOON_LAYER: u32 = 11;
pub(crate) const BLOON_HP: u32 = 12;
pub(crate) const BLOON_X: u32 = 13;
pub(crate) const BLOON_Y: u32 = 14;
pub(crate) const BLOON_DISTANCE: u32 = 15;
pub(crate) const BLOON_PATH: u32 = 16;
pub(crate) const BLOON_IS_MOAB: u32 = 17;
/// `before_damage` has `damage`; `before_fire` has all of these.
pub(crate) const EVENT_DAMAGE: u32 = 20;
pub(crate) const EVENT_OWNER: u32 = 21;
pub(crate) const EVENT_X: u32 = 22;
pub(crate) const EVENT_Y: u32 = 23;
pub(crate) const EVENT_DIRECTION: u32 = 24;
pub(crate) const EVENT_COUNT: u32 = 25;
pub(crate) const EVENT_SPEED: u32 = 26;
pub(crate) const EVENT_PIERCE: u32 = 27;
// Needs api_version 2 (events with a source, `README.md` "Mod API 2"): `source.cause` is one of
// 0 attack, 1 ability, 2 damage over time, 3 status, 4 mod. References are 0 when unknown.
pub(crate) const EVENT_CAUSE: u32 = 160;
pub(crate) const EVENT_ATTACKER: u32 = 161;
pub(crate) const EVENT_TOWER: u32 = 162;
pub(crate) const EVENT_PROJECTILE: u32 = 163;
pub(crate) const EVENT_TIER_TOP: u32 = 164;
pub(crate) const EVENT_TIER_MIDDLE: u32 = 165;
pub(crate) const EVENT_TIER_BOTTOM: u32 = 166;
pub(crate) const EVENT_PARAGON: u32 = 167;
/// `on_hit`: an attack's effects without damage.
pub(crate) const EVENT_STATUS_ONLY: u32 = 170;
/// `before_leak`: the lives it costs (after earlier scripts' decisions).
pub(crate) const EVENT_LIVES: u32 = 171;
/// `on_bloon_gone` / `on_projectile_end`: the reason number.
pub(crate) const EVENT_REASON: u32 = 172;

// Needs api_version 2: input events (`on_key`, `on_mouse`; `README.md` "Input"). `num` ids:
pub(crate) const EVENT_PLAYER: u32 = 173;
/// `INPUT_*` below.
pub(crate) const EVENT_ACTION: u32 = 174;
/// `on_key`: `KEY_*` below.
pub(crate) const EVENT_CODE: u32 = 175;
/// `MOD_*` bits.
pub(crate) const EVENT_MODS: u32 = 176;
/// `on_mouse` down / up: `MOUSE_*` below; -1 for moves and the wheel.
pub(crate) const EVENT_BUTTON: u32 = 177;
pub(crate) const EVENT_SCREEN_X: u32 = 178;
pub(crate) const EVENT_SCREEN_Y: u32 = 179;
/// 1 over the map (`EVENT_X` / `EVENT_Y` are the map position then, else 0).
pub(crate) const EVENT_OVER_MAP: u32 = 180;
pub(crate) const EVENT_WHEEL_X: u32 = 181;
pub(crate) const EVENT_WHEEL_Y: u32 = 182;
/// Events of this player's batch dropped past the caps.
pub(crate) const EVENT_DROPPED: u32 = 183;
/// The player's mod-camera look in degrees (`on_key` / `on_mouse`: the event's player's; `on_tick`:
/// slot 0's, see `get("event.looks")` for each slot); 0 without one.
pub(crate) const EVENT_LOOK_YAW: u32 = 184;
pub(crate) const EVENT_LOOK_PITCH: u32 = 185;
/// `on_mouse` move: the pointer's movement since the batch's last move, logical pixels (raw while
/// the pointer is locked).
pub(crate) const EVENT_DX: u32 = 186;
pub(crate) const EVENT_DY: u32 = 187;
// Needs api_version 2: players (`README.md` "Players and versus"). A player is a co-op slot (0-3),
// always 0 in single player, -1 for none.
/// The hit's source tower's owner (`before_damage`, `on_hit`, `on_bloon_gone`, `on_projectile_spawn`).
pub(crate) const SOURCE_PLAYER: u32 = 188;
/// The bloon's track (`before_leak`, `on_hit`, `before_damage`, `on_bloon_*`, `before_fire`'s target).
pub(crate) const EVENT_PATH: u32 = 189;
/// `ctx.player`: the player whose action is running (place, upgrade, sell, a widget button, a map
/// pick, a round start, input), -1 for the step's own work in co-op.
pub(crate) const CTX_PLAYER: u32 = 190;
/// `entity_get` only: a tower's owner.
pub(crate) const TOWER_PLAYER: u32 = 191;
/// Actions (`EVENT_ACTION`).
pub(crate) const INPUT_DOWN: u32 = 0;
pub(crate) const INPUT_UP: u32 = 1;
pub(crate) const INPUT_REPEAT: u32 = 2;
pub(crate) const INPUT_MOVE: u32 = 3;
pub(crate) const INPUT_WHEEL: u32 = 4;
/// Modifier bits (`EVENT_MODS`).
pub(crate) const MOD_SHIFT: u32 = 1;
pub(crate) const MOD_CTRL: u32 = 2;
pub(crate) const MOD_ALT: u32 = 4;
pub(crate) const MOD_META: u32 = 8;
/// Buttons (`EVENT_BUTTON`).
pub(crate) const MOUSE_LEFT: u32 = 0;
pub(crate) const MOUSE_RIGHT: u32 = 1;
pub(crate) const MOUSE_MIDDLE: u32 = 2;
/// Key codes (`EVENT_CODE`): physical keys, named for a US layout (`get_str("event.key")` gives
/// the name: "A", "0", "F1", "Space", "PageUp", "Num0", "LeftShift"...).
pub(crate) const KEY_A: u32 = 1;
pub(crate) const KEY_B: u32 = 2;
pub(crate) const KEY_C: u32 = 3;
pub(crate) const KEY_D: u32 = 4;
pub(crate) const KEY_E: u32 = 5;
pub(crate) const KEY_F: u32 = 6;
pub(crate) const KEY_G: u32 = 7;
pub(crate) const KEY_H: u32 = 8;
pub(crate) const KEY_I: u32 = 9;
pub(crate) const KEY_J: u32 = 10;
pub(crate) const KEY_K: u32 = 11;
pub(crate) const KEY_L: u32 = 12;
pub(crate) const KEY_M: u32 = 13;
pub(crate) const KEY_N: u32 = 14;
pub(crate) const KEY_O: u32 = 15;
pub(crate) const KEY_P: u32 = 16;
pub(crate) const KEY_Q: u32 = 17;
pub(crate) const KEY_R: u32 = 18;
pub(crate) const KEY_S: u32 = 19;
pub(crate) const KEY_T: u32 = 20;
pub(crate) const KEY_U: u32 = 21;
pub(crate) const KEY_V: u32 = 22;
pub(crate) const KEY_W: u32 = 23;
pub(crate) const KEY_X: u32 = 24;
pub(crate) const KEY_Y: u32 = 25;
pub(crate) const KEY_Z: u32 = 26;
pub(crate) const KEY_0: u32 = 30;
pub(crate) const KEY_1: u32 = 31;
pub(crate) const KEY_2: u32 = 32;
pub(crate) const KEY_3: u32 = 33;
pub(crate) const KEY_4: u32 = 34;
pub(crate) const KEY_5: u32 = 35;
pub(crate) const KEY_6: u32 = 36;
pub(crate) const KEY_7: u32 = 37;
pub(crate) const KEY_8: u32 = 38;
pub(crate) const KEY_9: u32 = 39;
pub(crate) const KEY_F1: u32 = 41;
pub(crate) const KEY_F2: u32 = 42;
pub(crate) const KEY_F3: u32 = 43;
pub(crate) const KEY_F4: u32 = 44;
pub(crate) const KEY_F5: u32 = 45;
pub(crate) const KEY_F6: u32 = 46;
pub(crate) const KEY_F7: u32 = 47;
pub(crate) const KEY_F8: u32 = 48;
pub(crate) const KEY_F9: u32 = 49;
pub(crate) const KEY_F10: u32 = 50;
pub(crate) const KEY_F11: u32 = 51;
pub(crate) const KEY_F12: u32 = 52;
pub(crate) const KEY_SPACE: u32 = 60;
pub(crate) const KEY_ENTER: u32 = 61;
pub(crate) const KEY_TAB: u32 = 62;
pub(crate) const KEY_BACKSPACE: u32 = 63;
pub(crate) const KEY_ESCAPE: u32 = 64;
pub(crate) const KEY_INSERT: u32 = 65;
pub(crate) const KEY_DELETE: u32 = 66;
pub(crate) const KEY_HOME: u32 = 67;
pub(crate) const KEY_END: u32 = 68;
pub(crate) const KEY_PAGE_UP: u32 = 69;
pub(crate) const KEY_PAGE_DOWN: u32 = 70;
pub(crate) const KEY_UP: u32 = 71;
pub(crate) const KEY_DOWN: u32 = 72;
pub(crate) const KEY_LEFT: u32 = 73;
pub(crate) const KEY_RIGHT: u32 = 74;
pub(crate) const KEY_MINUS: u32 = 80;
pub(crate) const KEY_EQUAL: u32 = 81;
pub(crate) const KEY_COMMA: u32 = 82;
pub(crate) const KEY_PERIOD: u32 = 83;
pub(crate) const KEY_SLASH: u32 = 84;
pub(crate) const KEY_SEMICOLON: u32 = 85;
pub(crate) const KEY_APOSTROPHE: u32 = 86;
pub(crate) const KEY_LEFT_BRACKET: u32 = 87;
pub(crate) const KEY_RIGHT_BRACKET: u32 = 88;
pub(crate) const KEY_BACKSLASH: u32 = 89;
pub(crate) const KEY_GRAVE: u32 = 90;
pub(crate) const KEY_NUM0: u32 = 100;
pub(crate) const KEY_NUM1: u32 = 101;
pub(crate) const KEY_NUM2: u32 = 102;
pub(crate) const KEY_NUM3: u32 = 103;
pub(crate) const KEY_NUM4: u32 = 104;
pub(crate) const KEY_NUM5: u32 = 105;
pub(crate) const KEY_NUM6: u32 = 106;
pub(crate) const KEY_NUM7: u32 = 107;
pub(crate) const KEY_NUM8: u32 = 108;
pub(crate) const KEY_NUM9: u32 = 109;
pub(crate) const KEY_NUM_ENTER: u32 = 110;
pub(crate) const KEY_LEFT_SHIFT: u32 = 120;
pub(crate) const KEY_RIGHT_SHIFT: u32 = 121;
pub(crate) const KEY_LEFT_CTRL: u32 = 122;
pub(crate) const KEY_RIGHT_CTRL: u32 = 123;
pub(crate) const KEY_LEFT_ALT: u32 = 124;
pub(crate) const KEY_RIGHT_ALT: u32 = 125;
pub(crate) const KEY_LEFT_META: u32 = 126;
pub(crate) const KEY_RIGHT_META: u32 = 127;

// `decide` field ids (what `host_decide` takes): value 1.0 for the two flags.
pub(crate) const DECIDE_CANCEL: u32 = 0;
pub(crate) const DECIDE_UNSUBSCRIBE: u32 = 1;
pub(crate) const DECIDE_DAMAGE: u32 = 2;
pub(crate) const DECIDE_COUNT: u32 = 3;
pub(crate) const DECIDE_SPEED: u32 = 4;
pub(crate) const DECIDE_PIERCE: u32 = 5;
pub(crate) const DECIDE_DIRECTION: u32 = 6;
/// Needs api_version 2: `before_leak`'s lives (0 or more).
pub(crate) const DECIDE_LIVES: u32 = 7;
/// `before_fire` (api_version 2): pass over the aimed bloon (any value but 0); aim at this bloon
/// reference instead. The aimed bloon is `num(EVENT_REF)`, its track `num(EVENT_PATH)`.
pub(crate) const DECIDE_SKIP: u32 = 8;
pub(crate) const DECIDE_TARGET: u32 = 9;

// Every result below is 0 done / 1 entity gone / 2 refused unless said otherwise.
#[link(wasm_import_module = "rtd6")]
unsafe extern "C" {
    /// Needs api_version 2. The number in field `field` (ids above), in the hooks that have it;
    /// else 0. Never a non-canonical NaN.
    #[link_name = "num"] pub(crate) fn host_num(field: u32) -> f64;
    /// Needs api_version 2. The `num` id of a field name ("cash", "bloon.hp", "event.damage");
    /// `u32::MAX` if unknown (it reads 0). Look names up once.
    #[link_name = "field"] pub(crate) fn host_field(name: *const u8, len: usize) -> u32;
    /// Needs api_version 2. `before_damage`: 1 if the hit bloon is this definition (e.g. "Red").
    #[link_name = "is_name"] pub(crate) fn host_is_name(ptr: *const u8, len: usize) -> u32;
    /// Needs api_version 2. `before_damage`: 1 if the hit bloon has this tag (native or mod).
    #[link_name = "has_tag"] pub(crate) fn host_has_tag(ptr: *const u8, len: usize) -> u32;
    /// Needs api_version 2. Sets decision `field` (`DECIDE_*`) to `value` for the hook; no result.
    #[link_name = "decide"] pub(crate) fn host_decide(field: u32, value: f64);
    /// Needs api_version 2. Native field `field` (a `field` id) of entity reference `r`; NaN if
    /// the entity is gone or lacks it.
    #[link_name = "entity_get"] pub(crate) fn host_entity_get(r: i64, field: u32) -> f64;
    /// Needs api_version 2. Queues setting a field of `r`; `layer` (0: any) refuses it if the
    /// bloon is no longer on that layer. Returns a status.
    #[link_name = "entity_set"] pub(crate) fn host_entity_set(r: i64, field: u32, value: f64, layer: i64) -> u32;
    /// Needs api_version 2. This mod's bytes on `r` (at most 512) into `out`; returns their
    /// length, or -1 if `r` is gone.
    #[link_name = "data"] pub(crate) fn host_data(r: i64, out: *mut u8, cap: usize) -> i32;
    /// Needs api_version 2. Replaces this mod's bytes on `r`. Returns a status.
    #[link_name = "set_data"] pub(crate) fn host_set_data(r: i64, ptr: *const u8, len: usize) -> u32;
    /// Needs api_version 2. Calls `on_timer` `ticks` steps from now (0 cancels); up to 8 names
    /// per entity. Returns a status.
    #[link_name = "timer"] pub(crate) fn host_timer(r: i64, name: *const u8, len: usize, ticks: i64) -> u32;
    /// Needs api_version 2. Queues `amount` damage to bloon `r` (tag reaches `before_damage` as
    /// `event.tag`; `credit` is a tower reference or 0; `layer` 0 for any). Returns a status.
    #[link_name = "damage"] pub(crate) fn host_damage(r: i64, amount: i64, tag: *const u8, len: usize, credit: i64, layer: i64) -> u32;
    /// Needs api_version 2. Runs an encoded query map (`kind`, `circle`, `has`, `limit`...);
    /// writes up to `cap` i64 references into `out`; returns how many matched, or -1 if refused.
    #[link_name = "query"] pub(crate) fn host_query(spec: *const u8, len: usize, out: *mut i64, cap: usize) -> i32;
    /// Needs api_version 2. Applies status `id` with `stacks` for `secs` (0: declared duration)
    /// credited to tower `source`. Returns a status; 3 immune, 4 entity full.
    #[link_name = "status_apply"] pub(crate) fn host_status_apply(r: i64, id: *const u8, len: usize, stacks: i64, secs: f64, source: i64) -> u32;
    /// Needs api_version 2. Removes status `id` from `r`. Returns a status.
    #[link_name = "status_remove"] pub(crate) fn host_status_remove(r: i64, id: *const u8, len: usize) -> u32;
    /// Needs api_version 2. Status `id` on `r`: `what` 0 stacks, 1 seconds left, 2 source tower;
    /// NaN if gone or absent.
    #[link_name = "status_get"] pub(crate) fn host_status_get(r: i64, id: *const u8, len: usize, what: u32) -> f64;
    /// Needs api_version 2. Shows an encoded look map (tint, color, icon, bar, effect, seconds)
    /// on `r`. Presentation only. Returns a status.
    #[link_name = "visual_show"] pub(crate) fn host_visual_show(r: i64, spec: *const u8, len: usize) -> u32;
    /// Needs api_version 2. Removes this mod's look on `r`. Returns a status.
    #[link_name = "visual_hide"] pub(crate) fn host_visual_hide(r: i64) -> u32;
    /// Needs api_version 2. Text (at most 48 characters) rising from `r`, colour `0xrrggbb`.
    /// Returns a status.
    #[link_name = "float_text"] pub(crate) fn host_float_text(r: i64, text: *const u8, len: usize, rgb: u32) -> u32;
    /// Needs api_version 2. An entity query's matches as rows: `spec` as for `query`, `fields` `n`
    /// u32 field ids of the query's kind (at most 16); writes whole rows (reference, then each
    /// field) of f64 to `out` (`cap` bytes). Returns how many matched, -1 if refused.
    #[link_name = "query_rows"] pub(crate) fn host_query_rows(spec: *const u8, len: usize, fields: *const u32, n: usize, out: *mut u8, cap: usize) -> i32;
    /// Needs api_version 2. Event text field `field` (`fields::id::EVENT_BLOON`, ...): writes its
    /// UTF-8 to `out` if it fits in `cap`; returns its length, -1 if the hook has none.
    #[link_name = "event_text"] pub(crate) fn host_event_text(field: u32, out: *mut u8, cap: usize) -> i32;
    /// Needs api_version 2. Read helper `id` (`helpers`, `mods/FIELDS.md`): `n` f64 arguments;
    /// writes up to `cap` f64 outputs. Returns how many it has, -1 if refused or nothing there.
    #[link_name = "helper"] pub(crate) fn host_helper(id: u32, args: *const f64, n: usize, out: *mut f64, cap: usize) -> i32;
    /// Needs api_version 2. Spawns manifest projectile template `name` at (x, y) facing `dir`
    /// radians, pops credited to tower `owner` (0: none). Returns its reference, 0 if refused.
    #[link_name = "spawn_projectile"] pub(crate) fn host_spawn_projectile(name: *const u8, len: usize, x: f64, y: f64, dir: f64, owner: i64) -> i64;
    /// Needs api_version 2. A debug line for the mod's author (UTF-8, at most 1 KiB; 1 fuel a
    /// byte): the game prints it as `Mod log <mod id>: <text>` and never reads it back. Returns 0,
    /// 2 too long.
    #[link_name = "log"] pub(crate) fn host_log(text: *const u8, len: usize) -> u32;
    // SPIKE presentation layer (docs/dev/research/mod-presentation-layer.md): a script may have a
    // separate presentation module (manifest `present`, the block below), run on each player's
    // machine every rendered frame, outside the lockstep.
    /// Needs api_version 2. Hands `len` bytes (at most 16 KiB; 1 fuel a byte) to this script's
    /// presentation module (the last call of a step wins). Returns 0, 2 too long.
    #[link_name = "publish"] pub(crate) fn host_publish(ptr: *const u8, len: usize) -> u32;
    /// Needs api_version 2. In `on_message`: the message's bytes (from a player's presentation
    /// module: untrusted), their size (written if it fits); -1 elsewhere. The sender: `input::player()`.
    #[link_name = "message"] pub(crate) fn host_message(out: *mut u8, cap: usize) -> i32;
    /// Needs api_version 2. Queues `len` bytes (at most 1 KiB; 1 fuel a byte; at most 16 a call) for
    /// this script's presentation module, which reads them with `recv` on a frame after this step.
    /// Returns 0, 2 too long, 3 the call already sent 16.
    #[link_name = "to_present"] pub(crate) fn host_to_present(ptr: *const u8, len: usize) -> u32;
}

// The presentation module's imports: it may import only these (anything else, `rtd6` included,
// is refused when it loads), and the sim module none of them. They are the reads (and `shader_id`,
// for a module's setup): everything else the module gives the host or takes from it goes through
// `PresentBlock` below, in its own memory, with no call.
#[link(wasm_import_module = "rtd6_present")]
unsafe extern "C" {
    /// Presentation. A shader data texture's index (0-3, manifest order; its slot in the block) or
    /// 16 + a uniform's index; u32::MAX if the mod declares no such name. For setup, not per frame.
    #[link_name = "shader_id"] pub(crate) fn present_shader_id(name: *const u8, len: usize) -> u32;
    // What reads the game without changing it: the sim module's calls of these names, read only
    // (what the game is now on this machine, between steps; never what the sim must agree on).
    /// Presentation. A `num` / entity field id by name; u32::MAX for an unknown one.
    #[link_name = "field"] pub(crate) fn present_field(name: *const u8, len: usize) -> u32;
    /// Presentation. A native field of entity `r`; NaN if it is gone or has no such field.
    #[link_name = "entity_get"] pub(crate) fn present_entity_get(r: i64, field: u32) -> f64;
    /// Presentation. Status `id` on `r`: `what` 0 stacks, 1 seconds left, 2 source tower; NaN if none.
    #[link_name = "status_get"] pub(crate) fn present_status_get(r: i64, id: *const u8, len: usize, what: u32) -> f64;
    /// Presentation. An entity query (`entity::Query`): writes up to `cap` references; returns how many matched, -1 refused.
    #[link_name = "query"] pub(crate) fn present_query(spec: *const u8, len: usize, out: *mut i64, cap: usize) -> i32;
    /// Presentation. A query's matches as rows of f64 (reference, then `n` field ids' values).
    #[link_name = "query_rows"] pub(crate) fn present_query_rows(spec: *const u8, len: usize, fields: *const u32, n: usize, out: *mut u8, cap: usize) -> i32;
    /// Presentation. Read helper `id` (`helpers`, `mods/FIELDS.md`): `n` f64 arguments; up to `cap` f64 outputs.
    #[link_name = "helper"] pub(crate) fn present_helper(id: u32, args: *const f64, n: usize, out: *mut f64, cap: usize) -> i32;
    /// Presentation. A debug line for the mod's author, as the sim's `log`. Returns 0, 2 too long.
    #[link_name = "log"] pub(crate) fn present_log(text: *const u8, len: usize) -> u32;
}

/// The block a presentation module shares with the host (`rtd6_present()` returns its address; the
/// host: `mod_present::blk`). Only u32 and f64 fields, so it is laid out the same on wasm32 and
/// natively (the `PB_*` offsets below are checked against the struct and the host).
/// The host writes `nums` .. `dropped` before `on_frame`; the module registers its buffers once
/// (`*_ptr`, `*_cap`), appends to the outbox and command array, sets the slots and marks texel
/// ranges dirty, and the host reads and zeroes those after the frame.
#[repr(C)]
pub(crate) struct PresentBlock {
    /// FRAME_* numbers of this frame.
    pub nums: [f64; 9],
    /// The keys held (bit = key code), low then high.
    pub keys: [u64; 2],
    /// The sim's published buffer: its length (u32::MAX none; past `published_cap` not written: new buffers only).
    pub published_len: u32,
    /// Bytes and messages in the inbox this frame (u32 length + bytes each).
    pub inbox_len: u32,
    pub inbox_count: u32,
    /// Messages of the last frame the batch had no room for.
    pub dropped: u32,
    pub published_ptr: u32, pub published_cap: u32,
    pub inbox_ptr: u32, pub inbox_cap: u32,
    pub outbox_ptr: u32, pub outbox_cap: u32,
    pub cmd_ptr: u32, pub cmd_cap: u32,
    /// The module's: outbox bytes and messages (u32 length + bytes each), command bytes, FLAG_* slots set.
    pub outbox_len: u32, pub outbox_count: u32, pub cmd_len: u32, pub flags: u32,
    /// x, y, z, yaw, pitch, fov (yaw / pitch NaN: keep the current).
    pub camera: [f64; 6],
    pub eye: [f64; 3],
    /// Data texture `i`: where its texels are (4 bytes each) and the dirty range `[lo, hi)` in texels.
    pub tex_ptr: [u32; 4], pub tex_lo: [u32; 4], pub tex_hi: [u32; 4],
    /// Uniform `k` is set (bit k), its value in `uniforms[k]`.
    pub uniform_mask: u32,
    /// Counts frames.
    pub frame_no: u32,
    pub uniforms: [[f32; 4]; 8],
}
impl PresentBlock {
    pub(crate) const fn new() -> Self {
        PresentBlock { nums: [0.0; 9], keys: [0; 2], published_len: u32::MAX, inbox_len: 0, inbox_count: 0, dropped: 0, published_ptr: 0, published_cap: 0, inbox_ptr: 0, inbox_cap: 0,
            outbox_ptr: 0, outbox_cap: 0, cmd_ptr: 0, cmd_cap: 0, outbox_len: 0, outbox_count: 0, cmd_len: 0, flags: 0, camera: [0.0; 6], eye: [0.0; 3],
            tex_ptr: [0; 4], tex_lo: [0; 4], tex_hi: [0; 4], uniform_mask: 0, frame_no: 0, uniforms: [[0.0; 4]; 8] }
    }
}
// Byte offsets of its fields (the host's `mod_present::blk`), and the slot flags and command ops.
pub(crate) const PB_NUMS: usize = 0;
pub(crate) const PB_KEYS: usize = 72;
pub(crate) const PB_PUBLISHED_LEN: usize = 88;
pub(crate) const PB_INBOX_LEN: usize = 92;
pub(crate) const PB_INBOX_COUNT: usize = 96;
pub(crate) const PB_DROPPED: usize = 100;
pub(crate) const PB_PUBLISHED_PTR: usize = 104;
pub(crate) const PB_PUBLISHED_CAP: usize = 108;
pub(crate) const PB_INBOX_PTR: usize = 112;
pub(crate) const PB_INBOX_CAP: usize = 116;
pub(crate) const PB_OUTBOX_PTR: usize = 120;
pub(crate) const PB_OUTBOX_CAP: usize = 124;
pub(crate) const PB_CMD_PTR: usize = 128;
pub(crate) const PB_CMD_CAP: usize = 132;
pub(crate) const PB_OUTBOX_LEN: usize = 136;
pub(crate) const PB_OUTBOX_COUNT: usize = 140;
pub(crate) const PB_CMD_LEN: usize = 144;
pub(crate) const PB_FLAGS: usize = 148;
pub(crate) const PB_CAMERA: usize = 152;
pub(crate) const PB_EYE: usize = 200;
pub(crate) const PB_TEX_PTR: usize = 224;
pub(crate) const PB_TEX_LO: usize = 240;
pub(crate) const PB_TEX_HI: usize = 256;
pub(crate) const PB_UNIFORM_MASK: usize = 272;
pub(crate) const PB_FRAME_NO: usize = 276;
pub(crate) const PB_UNIFORMS: usize = 280;
pub(crate) const PB_BYTES: usize = 408;
pub(crate) const FLAG_CAMERA: u32 = 1;
pub(crate) const FLAG_LOOK: u32 = 2;
pub(crate) const FLAG_EYE: u32 = 4;
pub(crate) const CMD_TEXT: u8 = 1;
pub(crate) const CMD_SHOW: u8 = 2;
pub(crate) const CMD_HIDE: u8 = 3;
pub(crate) const CMD_FLOAT: u8 = 4;
pub(crate) const CMD_CAMERA_RESET: u8 = 5;
pub(crate) const CMD_POINTER_LOCK: u8 = 6;
pub(crate) const CMD_SPAWN_EFFECT: u8 = 7;
pub(crate) const CMD_PROP: u8 = 8;
pub(crate) const CMD_REMOVE_PROP: u8 = 9;

/// `frame` fields: the frame's seconds, this machine's clock (seconds), the look (degrees; NaN
/// without look mode), this player's co-op slot (0 alone), the step the published buffer is
/// from (NaN: none yet), sim steps per second (60 x game speed alone), the window's logical size.
pub(crate) const FRAME_DT: u32 = 0;
pub(crate) const FRAME_TIME: u32 = 1;
pub(crate) const FRAME_YAW: u32 = 2;
pub(crate) const FRAME_PITCH: u32 = 3;
pub(crate) const FRAME_SLOT: u32 = 4;
pub(crate) const FRAME_PUBLISHED_TICK: u32 = 5;
pub(crate) const FRAME_STEPS_PER_SECOND: u32 = 6;
pub(crate) const FRAME_SCREEN_W: u32 = 7;
pub(crate) const FRAME_SCREEN_H: u32 = 8;

//! Mod API 2: key and mouse events for scripts (`on_key`, `on_mouse`; design in
//! `docs/dev/research/mod-api-v2.md`, "Input events"; user docs `mods/README.md`, "Input").
//!
//! - A fixed table of physical keys with our own stable codes (`KEYS`); keys outside it are not
//!   delivered. Mouse: left, right, middle (miniquad reports no extra buttons), moves, the wheel.
//! - A player's events since their last send are one `Batch` (`rrbtd6_coop::Action::ModInput`):
//!   keys and buttons in order (at most `InputEvent::MAX_KEYS` / `MAX_BUTTONS`, the rest dropped
//!   and counted), then one move (the last position), then one wheel (deltas summed). It is
//!   applied at a step boundary by `Game::mod_input`, the same in single player and co-op.
//! - Claims (the manifest's `input`): a claimed key or button (mouse: over the map) is not handled
//!   by the game during a match, and its events go only to the claiming mod. The first mod in load
//!   order that claims one has it.
//! - Capture (`Capture`) runs only while a script listens.
use rrbtd6_coop::{InputEvent, Spot};
use macroquad::miniquad;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Actions: keys down / up / repeat, buttons down / up; `on_mouse` also has move and wheel.
pub const DOWN: u8 = 0;
pub const UP: u8 = 1;
pub const REPEAT: u8 = 2;
pub const MOVE: u8 = 3;
pub const WHEEL: u8 = 4;
const ACTIONS: [&str; 5] = ["down", "up", "repeat", "move", "wheel"];
/// Modifier bits.
pub const SHIFT: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;
pub const META: u8 = 8;
/// Buttons, by code.
pub const BUTTONS: [&str; 3] = ["left", "right", "middle"];

/// The keys mods get: (code, name). Codes are stable (`tools/modsdk-rs/src/abi.rs` KEY_*).
pub const KEYS: [(u8, &str); 93] = [
    (1, "A"), (2, "B"), (3, "C"), (4, "D"), (5, "E"), (6, "F"), (7, "G"), (8, "H"), (9, "I"), (10, "J"),
    (11, "K"), (12, "L"), (13, "M"), (14, "N"), (15, "O"), (16, "P"), (17, "Q"), (18, "R"), (19, "S"),
    (20, "T"), (21, "U"), (22, "V"), (23, "W"), (24, "X"), (25, "Y"), (26, "Z"),
    (30, "0"), (31, "1"), (32, "2"), (33, "3"), (34, "4"), (35, "5"), (36, "6"), (37, "7"), (38, "8"), (39, "9"),
    (41, "F1"), (42, "F2"), (43, "F3"), (44, "F4"), (45, "F5"), (46, "F6"), (47, "F7"), (48, "F8"),
    (49, "F9"), (50, "F10"), (51, "F11"), (52, "F12"),
    (60, "Space"), (61, "Enter"), (62, "Tab"), (63, "Backspace"), (64, "Escape"), (65, "Insert"),
    (66, "Delete"), (67, "Home"), (68, "End"), (69, "PageUp"), (70, "PageDown"),
    (71, "Up"), (72, "Down"), (73, "Left"), (74, "Right"),
    (80, "Minus"), (81, "Equal"), (82, "Comma"), (83, "Period"), (84, "Slash"), (85, "Semicolon"),
    (86, "Apostrophe"), (87, "LeftBracket"), (88, "RightBracket"), (89, "Backslash"), (90, "Grave"),
    (100, "Num0"), (101, "Num1"), (102, "Num2"), (103, "Num3"), (104, "Num4"), (105, "Num5"),
    (106, "Num6"), (107, "Num7"), (108, "Num8"), (109, "Num9"), (110, "NumEnter"),
    (120, "LeftShift"), (121, "RightShift"), (122, "LeftCtrl"), (123, "RightCtrl"),
    (124, "LeftAlt"), (125, "RightAlt"), (126, "LeftMeta"), (127, "RightMeta"),
];
/// Never claimable: what `main.rs` checks directly (Escape: cancel / pause; Enter and Num
/// Enter: confirm; F1-F6 view and dev keys; F11 full screen) and the modifiers.
pub const RESERVED_KEYS: [&str; 18] = ["Escape", "Enter", "NumEnter", "F1", "F2", "F3", "F4", "F5", "F6", "F11",
    "LeftShift", "RightShift", "LeftCtrl", "RightCtrl", "LeftAlt", "RightAlt", "LeftMeta", "RightMeta"];
/// Left mouse places and selects towers: never claimable.
pub const RESERVED_BUTTONS: [&str; 1] = ["left"];

pub fn key_code(name: &str) -> Option<u8> { KEYS.iter().find(|k| k.1 == name).map(|k| k.0) }
pub fn key_name(code: u8) -> &'static str { KEYS.iter().find(|k| k.0 == code).map_or("", |k| k.1) }

/// The manifest's `input` (api 2).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Decl {
    /// Keys (`KEYS` names) the game doesn't handle in a match; their events go to this mod only.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub claim_keys: Vec<String>,
    /// Buttons ("right", "middle") the game doesn't handle over the map; likewise.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub claim_mouse: Vec<String>,
    /// `on_mouse` also gets moves.
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub mouse_move: bool,
    /// Four of `claim_keys`, up, left, down and right, that a controller's left stick holds in a match.
    #[serde(skip_serializing_if = "Option::is_none")] pub stick_keys: Option<[String; 4]>,
}
pub const MAX_CLAIMS: usize = 16;
/// A mod's `input` in the game JSON (`mod_input`, load order), so co-op players agree.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Owned { pub owner: String, pub input: Decl }
pub fn validate(d: Option<&Decl>, api: u32) -> Result<(), String> {
    let Some(d) = d else { return Ok(()) };
    if api < 2 { return Err("input needs api_version 2".into()); }
    if d.claim_keys.len() > MAX_CLAIMS { return Err(format!("A mod claims at most {MAX_CLAIMS} keys")); }
    for (k, key) in d.claim_keys.iter().enumerate() {
        if key_code(key).is_none() { return Err(format!("Unknown key {key:?} in input.claim_keys (see mods/README.md, \"Input\")")); }
        if RESERVED_KEYS.contains(&key.as_str()) { return Err(format!("{key} is the game's own key; it can't be claimed")); }
        if d.claim_keys[..k].contains(key) { return Err(format!("{key} is claimed twice")); }
    }
    if let Some(s) = &d.stick_keys {
        if let Some(k) = s.iter().find(|k| !d.claim_keys.contains(k)) { return Err(format!("input.stick_keys has {k:?}, which isn't in claim_keys")); }
    }
    for (k, b) in d.claim_mouse.iter().enumerate() {
        if !BUTTONS.contains(&b.as_str()) { return Err(format!("Unknown button {b:?} in input.claim_mouse (right or middle)")); }
        if RESERVED_BUTTONS.contains(&b.as_str()) { return Err(format!("The {b} button is the game's own; it can't be claimed")); }
        if d.claim_mouse[..k].contains(b) { return Err(format!("{b} is claimed twice")); }
    }
    Ok(())
}

/// Who has each claim, and which mods want moves, from the scripts' `input` in load order.
#[derive(Clone, Debug, Default)]
pub struct Claims {
    keys: Vec<(u8, String)>,
    buttons: Vec<(u8, String)>,
    pub moves: Vec<String>,
    /// The first mod's `stick_keys` that has all four.
    stick: Option<[u8; 4]>,
}
impl Claims {
    /// (mod id, its `input`) in load order; a mod may be listed once per script.
    pub fn new<'a>(decls: impl IntoIterator<Item = (&'a str, &'a Decl)>) -> Self {
        let mut c = Self::default();
        for (owner, d) in decls {
            for k in d.claim_keys.iter().filter_map(|k| key_code(k)) {
                if !c.keys.iter().any(|x| x.0 == k) { c.keys.push((k, owner.into())); }
            }
            if let (None, Some(s)) = (c.stick, &d.stick_keys) {
                let keys = [0, 1, 2, 3].map(|i| key_code(&s[i]).unwrap_or(0));
                if keys.iter().all(|k| c.key(*k) == Some(owner)) { c.stick = Some(keys); }
            }
            for b in d.claim_mouse.iter().filter_map(|b| BUTTONS.iter().position(|n| n == b)) {
                if !c.buttons.iter().any(|x| x.0 == b as u8) { c.buttons.push((b as u8, owner.into())); }
            }
            if d.mouse_move && !c.moves.iter().any(|m| m == owner) { c.moves.push(owner.into()); }
        }
        c
    }
    pub fn key(&self, code: u8) -> Option<&str> { self.keys.iter().find(|x| x.0 == code).map(|x| x.1.as_str()) }
    pub fn button(&self, b: u8) -> Option<&str> { self.buttons.iter().find(|x| x.0 == b).map(|x| x.1.as_str()) }
    /// The keys the left stick holds: up, left, down, right.
    pub fn stick(&self) -> Option<[u8; 4]> { self.stick }
    pub fn claimed_keys(&self) -> impl Iterator<Item = u8> + '_ { self.keys.iter().map(|x| x.0) }
    pub fn is_empty(&self) -> bool { self.keys.is_empty() && self.buttons.is_empty() }
    /// The mod the event goes to alone, if claimed (a button only over the map).
    pub fn owner(&self, e: &InputEvent) -> Option<&str> {
        match e {
            InputEvent::Key { code, .. } => self.key(*code),
            InputEvent::Button { button, spot, .. } if spot.over_map => self.button(*button),
            _ => None,
        }
    }
}
/// Claims a mod loses to an earlier one in load order: (mod, message), for its Mods card.
pub fn conflicts<'a>(mods: impl IntoIterator<Item = (&'a str, &'a str, &'a Decl)>) -> Vec<(String, String)> {
    let mut seen: Vec<(String, &str)> = Vec::new();
    let mut out = Vec::new();
    for (id, name, d) in mods {
        for c in d.claim_keys.iter().map(|k| format!("key {k}")).chain(d.claim_mouse.iter().map(|b| format!("{b} mouse button"))) {
            match seen.iter().find(|s| s.0 == c) {
                Some((_, first)) => out.push((id.to_owned(), format!("Input: the {c} is claimed by {first}, earlier in the load order; this mod doesn't get it"))),
                None => seen.push((c, name)),
            }
        }
    }
    out
}

/// One player's events since their last send.
#[derive(Default)]
pub struct Batch {
    events: Vec<InputEvent>,
    keys: usize,
    buttons: usize,
    last: Option<Spot>,
    /// The moves' summed deltas (`InputEvent::Move::delta`).
    delta: [f32; 2],
    wheel: Option<(f32, f32, u8, Spot)>,
    pub dropped: u16,
    /// The player's mod-camera look (yaw, pitch) to send, if it changed (`mod_camera`).
    pub look: Option<[f32; 2]>,
}
impl Batch {
    pub fn key(&mut self, code: u8, action: u8, mods: u8) {
        if self.keys >= InputEvent::MAX_KEYS { self.dropped = self.dropped.saturating_add(1); return; }
        self.keys += 1;
        self.events.push(InputEvent::Key { code, action, mods });
    }
    pub fn button(&mut self, button: u8, action: u8, mods: u8, spot: Spot) {
        if self.buttons >= InputEvent::MAX_BUTTONS { self.dropped = self.dropped.saturating_add(1); return; }
        self.buttons += 1;
        self.events.push(InputEvent::Button { button, action, mods, spot });
    }
    pub fn moved(&mut self, spot: Spot, delta: [f32; 2]) {
        self.last = Some(spot);
        for k in 0..2 { self.delta[k] = (self.delta[k] + delta[k]).clamp(-100000.0, 100000.0); }
    }
    pub fn wheel(&mut self, x: f32, y: f32, mods: u8, spot: Spot) {
        let w = self.wheel.get_or_insert((0.0, 0.0, mods, spot));
        w.0 = (w.0 + x).clamp(-10000.0, 10000.0);
        w.1 = (w.1 + y).clamp(-10000.0, 10000.0);
        w.2 = mods;
        w.3 = spot;
    }
    pub fn is_empty(&self) -> bool { self.events.is_empty() && self.last.is_none() && self.wheel.is_none() && self.dropped == 0 && self.look.is_none() }
    /// The batch to send (keys and buttons in order, then the move, then the wheel; the look), if
    /// any.
    pub fn take(&mut self) -> Option<(Vec<InputEvent>, u16, Option<[f32; 2]>)> {
        if self.is_empty() { return None; }
        let mut b = std::mem::take(self);
        if let Some(spot) = b.last { b.events.push(InputEvent::Move { spot, delta: b.delta }); }
        if let Some((x, y, mods, spot)) = b.wheel { b.events.push(InputEvent::Wheel { x, y, mods, spot }); }
        Some((b.events, b.dropped, b.look))
    }
}

/// The hook and its `ctx.event` for one event of player `player`'s batch; `look`: that player's
/// mod-camera look (yaw, pitch), [0, 0] without one.
pub fn payload(player: u8, e: &InputEvent, dropped: u16, look: [f32; 2], rhai: &dyn Fn(&str) -> bool) -> (&'static str, crate::mod_runtime::EventData) {
    // (Every field on every event, false / 0 / "" when it doesn't apply: a Rhai `if ctx.event.shift`
    // never meets a missing field.)
    let none = Spot::default();
    let (hook, key, button, action, m, s, wheel, delta) = match e {
        InputEvent::Key { code, action, mods } => ("on_key", Some(*code), None, *action, *mods, &none, [0.0, 0.0], [0.0, 0.0]),
        InputEvent::Button { button, action, mods, spot } => ("on_mouse", None, Some(*button), *action, *mods, spot, [0.0, 0.0], [0.0, 0.0]),
        InputEvent::Move { spot, delta } => ("on_mouse", None, None, MOVE, 0, spot, [0.0, 0.0], *delta),
        InputEvent::Wheel { x, y, mods, spot } => ("on_mouse", None, None, WHEEL, *mods, spot, [*x, *y], [0.0, 0.0]),
    };
    let key_text = key.map_or("", key_name);
    // (`num` 173-187, `field` below, and the position.)
    let nums = [(173, player as f64), (174, action as f64), (175, key.unwrap_or(0) as f64), (176, m as f64), (177, button.map_or(-1, i32::from) as f64),
        (178, s.screen[0] as f64), (179, s.screen[1] as f64), (180, s.over_map as u8 as f64), (181, wheel[0] as f64), (182, wheel[1] as f64),
        (183, dropped as f64), (184, look[0] as f64), (185, look[1] as f64), (186, delta[0] as f64), (187, delta[1] as f64),
        (crate::mod_events::ev::X, s.at[0] as f64), (crate::mod_events::ev::Y, s.at[1] as f64)];
    let data = crate::mod_runtime::EventData::new().nums(&nums).t(crate::mod_events::ev::KEY, key_text).rhai(rhai(hook), || json!({
        "player": player, "dropped": dropped, "action": ACTIONS[action as usize], "action_code": action,
        "key": key_text, "code": key.unwrap_or(0),
        "button": button.map_or("", |b| BUTTONS[b as usize]), "button_code": button.map_or(-1, i32::from),
        "mods": m, "shift": m & SHIFT != 0, "ctrl": m & CTRL != 0, "alt": m & ALT != 0, "meta": m & META != 0,
        "x": s.at[0], "y": s.at[1], "position": s.at, "screen_x": s.screen[0], "screen_y": s.screen[1], "over_map": s.over_map,
        "wheel_x": wheel[0], "wheel_y": wheel[1], "dx": delta[0], "dy": delta[1],
        "look_yaw": look[0], "look_pitch": look[1],
    }));
    (hook, data)
}
/// `num` ids 173-187 (`mod_refs::FIELDS`) from an input payload (184 / 185 also `on_tick`'s).
pub fn field(v: &Value, field: u32) -> f64 {
    let key = match field {
        173 => "player", 174 => "action_code", 175 => "code", 176 => "mods", 177 => "button_code", 178 => "screen_x",
        179 => "screen_y", 180 => "over_map", 181 => "wheel_x", 182 => "wheel_y", 183 => "dropped",
        184 => "look_yaw", 185 => "look_pitch", 186 => "dx", 187 => "dy", _ => return 0.0,
    };
    match &v[key] { Value::Bool(b) => *b as u8 as f64, x => x.as_f64().unwrap_or(0.0) }
}

/// miniquad's key codes in `KEYS` (others aren't delivered).
fn from_keycode(k: macroquad::prelude::KeyCode) -> Option<u8> {
    use macroquad::prelude::KeyCode as K;
    const MAP: [(K, u8); 93] = [
        (K::A, 1), (K::B, 2), (K::C, 3), (K::D, 4), (K::E, 5), (K::F, 6), (K::G, 7), (K::H, 8), (K::I, 9), (K::J, 10),
        (K::K, 11), (K::L, 12), (K::M, 13), (K::N, 14), (K::O, 15), (K::P, 16), (K::Q, 17), (K::R, 18), (K::S, 19),
        (K::T, 20), (K::U, 21), (K::V, 22), (K::W, 23), (K::X, 24), (K::Y, 25), (K::Z, 26),
        (K::Key0, 30), (K::Key1, 31), (K::Key2, 32), (K::Key3, 33), (K::Key4, 34), (K::Key5, 35), (K::Key6, 36),
        (K::Key7, 37), (K::Key8, 38), (K::Key9, 39),
        (K::F1, 41), (K::F2, 42), (K::F3, 43), (K::F4, 44), (K::F5, 45), (K::F6, 46), (K::F7, 47), (K::F8, 48),
        (K::F9, 49), (K::F10, 50), (K::F11, 51), (K::F12, 52),
        (K::Space, 60), (K::Enter, 61), (K::Tab, 62), (K::Backspace, 63), (K::Escape, 64), (K::Insert, 65),
        (K::Delete, 66), (K::Home, 67), (K::End, 68), (K::PageUp, 69), (K::PageDown, 70),
        (K::Up, 71), (K::Down, 72), (K::Left, 73), (K::Right, 74),
        (K::Minus, 80), (K::Equal, 81), (K::Comma, 82), (K::Period, 83), (K::Slash, 84), (K::Semicolon, 85),
        (K::Apostrophe, 86), (K::LeftBracket, 87), (K::RightBracket, 88), (K::Backslash, 89), (K::GraveAccent, 90),
        (K::Kp0, 100), (K::Kp1, 101), (K::Kp2, 102), (K::Kp3, 103), (K::Kp4, 104), (K::Kp5, 105),
        (K::Kp6, 106), (K::Kp7, 107), (K::Kp8, 108), (K::Kp9, 109), (K::KpEnter, 110),
        (K::LeftShift, 120), (K::RightShift, 121), (K::LeftControl, 122), (K::RightControl, 123),
        (K::LeftAlt, 124), (K::RightAlt, 125), (K::LeftSuper, 126), (K::RightSuper, 127),
    ];
    MAP.iter().find(|m| m.0 == k).map(|m| m.1)
}
/// The `KeyCode` of a key code (for `Binds`' claimed keys).
pub fn to_keycode(code: u8) -> Option<macroquad::prelude::KeyCode> {
    use macroquad::prelude::KeyCode as K;
    [K::A, K::B, K::C, K::D, K::E, K::F, K::G, K::H, K::I, K::J, K::K, K::L, K::M, K::N, K::O, K::P, K::Q, K::R, K::S,
        K::T, K::U, K::V, K::W, K::X, K::Y, K::Z, K::Key0, K::Key1, K::Key2, K::Key3, K::Key4, K::Key5, K::Key6, K::Key7,
        K::Key8, K::Key9, K::F7, K::F8, K::F9, K::F10, K::F12, K::Space, K::Tab, K::Backspace, K::Insert, K::Delete,
        K::Home, K::End, K::PageUp, K::PageDown, K::Up, K::Down, K::Left, K::Right, K::Minus, K::Equal, K::Comma,
        K::Period, K::Slash, K::Semicolon, K::Apostrophe, K::LeftBracket, K::RightBracket, K::Backslash, K::GraveAccent,
        K::Kp0, K::Kp1, K::Kp2, K::Kp3, K::Kp4, K::Kp5, K::Kp6, K::Kp7, K::Kp8, K::Kp9]
        .into_iter().find(|k| from_keycode(*k) == Some(code))
}
fn mods_of(m: miniquad::KeyMods) -> u8 {
    ((m.shift as u8) * SHIFT) | ((m.ctrl as u8) * CTRL) | ((m.alt as u8) * ALT) | ((m.logo as u8) * META)
}

/// The window's key and mouse events for mods (macroquad's input subscriber, registered the first
/// time a match has a listener; afterwards drained every frame in a match, and anything that piled
/// up while not in one thrown away).
#[derive(Default)]
pub struct Capture {
    subscriber: Option<usize>,
    /// Main-loop iterations (`tick`), and the one this last drained in.
    now: u64,
    last_frame: u64,
    pub batch: Batch,
    /// The modifier keys held (wheel and button events carry them).
    mods: u8,
    /// When the batch was last sent (co-op: at most every 0.1 s).
    pub sent_at: f64,
    /// Keys (true) and buttons down in the events delivered, so capture stopping (focus lost, a
    /// menu or text field opened) still sends their `up`.
    held: Vec<(bool, u8)>,
    /// The last pointer position seen (physical pixels; macroquad's, which adds the raw movement
    /// while the cursor is grabbed), for moves' deltas.
    last_xy: Option<(f32, f32)>,
    /// Where a mod's pointer lock pinned the pointer last frame (physical pixels): this frame's
    /// moves are raw movement added to it (`mod_camera`), so their deltas count from there.
    pub pin: Option<(f32, f32)>,
}
/// A move's delta (logical pixels) from the last position seen, which it becomes.
fn motion_delta(last: &mut Option<(f32, f32)>, x: f32, y: f32, k: f32) -> [f32; 2] {
    let d = last.map_or([0.0, 0.0], |(lx, ly)| [(x - lx) / k, (y - ly) / k]);
    *last = Some((x, y));
    d
}
struct Sink<'a, F: FnMut(f32, f32) -> Spot> { batch: &'a mut Batch, mods: &'a mut u8, held: Option<&'a mut Vec<(bool, u8)>>, last_xy: &'a mut Option<(f32, f32)>, keys: bool, mouse: bool, moves: bool, locate: F }
impl<F: FnMut(f32, f32) -> Spot> miniquad::EventHandler for Sink<'_, F> {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn key_down_event(&mut self, k: miniquad::KeyCode, m: miniquad::KeyMods, repeat: bool) {
        *self.mods = mods_of(m);
        if let (true, Some(code)) = (self.keys, from_keycode(k)) { self.batch.key(code, if repeat { REPEAT } else { DOWN }, *self.mods); self.hold(true, code, true); }
    }
    fn key_up_event(&mut self, k: miniquad::KeyCode, m: miniquad::KeyMods) {
        *self.mods = mods_of(m);
        if let (true, Some(code)) = (self.keys, from_keycode(k)) { self.batch.key(code, UP, *self.mods); self.hold(true, code, false); }
    }
    fn mouse_button_down_event(&mut self, b: miniquad::MouseButton, x: f32, y: f32) { self.button(b, DOWN, x, y); }
    fn mouse_button_up_event(&mut self, b: miniquad::MouseButton, x: f32, y: f32) { self.button(b, UP, x, y); }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        // (Event positions are physical pixels; spots and deltas logical.)
        let k = miniquad::window::dpi_scale().max(0.01);
        let delta = motion_delta(self.last_xy, x, y, k);
        if self.moves { let s = (self.locate)(x / k, y / k); self.batch.moved(s, delta); }
    }
    fn mouse_wheel_event(&mut self, x: f32, y: f32) {
        if self.mouse { let (s, m) = ((self.locate)(macroquad::prelude::mouse_position().0, macroquad::prelude::mouse_position().1), *self.mods); self.batch.wheel(x, y, m, s); }
    }
}
impl<F: FnMut(f32, f32) -> Spot> Sink<'_, F> {
    fn button(&mut self, b: miniquad::MouseButton, action: u8, x: f32, y: f32) {
        let code = match b { miniquad::MouseButton::Left => 0, miniquad::MouseButton::Right => 1, miniquad::MouseButton::Middle => 2, _ => return };
        let k = miniquad::window::dpi_scale().max(0.01);
        if self.mouse { let s = (self.locate)(x / k, y / k); self.batch.button(code, action, *self.mods, s); self.hold(false, code, action == DOWN); }
    }
    fn hold(&mut self, key: bool, code: u8, down: bool) {
        let Some(held) = self.held.as_deref_mut() else { return };
        held.retain(|h| *h != (key, code));
        if down { held.push((key, code)); }
    }
}
impl Capture {
    /// Every main-loop iteration, menus included (so frames that never drained show as a gap).
    pub fn tick(&mut self) { self.now += 1; }
    /// This frame's events into `batch`. `active`: a match with a listener, focused, no menu or
    /// text field open. `keys` / `mouse` / `moves`: what scripts listen to. `locate`: a screen
    /// position's spot.
    pub fn frame(&mut self, active: bool, keys: bool, mouse: bool, moves: bool, locate: impl FnMut(f32, f32) -> Spot) {
        if !active && self.subscriber.is_none() { return; }
        let id = *self.subscriber.get_or_insert_with(macroquad::input::utils::register_input_subscriber);
        if let Some(p) = self.pin.take() { self.last_xy = Some(p); }
        // (A gap: frames not in a match, whose events are stale.)
        let fresh = active && self.last_frame + 1 == self.now;
        self.last_frame = self.now;
        let mut throwaway = Batch::default();
        if !fresh { self.release(); }
        let (batch, held) = if fresh { (&mut self.batch, Some(&mut self.held)) } else { (&mut throwaway, None) };
        let mut sink = Sink { batch, mods: &mut self.mods, held, last_xy: &mut self.last_xy, keys, mouse, moves, locate };
        macroquad::input::utils::repeat_all_miniquad_input(&mut sink, id);
    }
    /// An `up` for everything still held (capture stopped or had a gap).
    fn release(&mut self) {
        for (key, code) in std::mem::take(&mut self.held) {
            if key { self.batch.key(code, UP, 0); } else { self.batch.button(code, UP, 0, Spot::default()); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The Rhai form (these tests check what Rhai's `ctx.event` gets).
    fn payload(player: u8, e: &InputEvent, dropped: u16, look: [f32; 2]) -> (&'static str, Value) {
        let (hook, data) = super::payload(player, e, dropped, look, &|_| true);
        (hook, data.json.unwrap())
    }
    fn spot(x: f32) -> Spot { Spot { at: [x, 0.0], screen: [x + 100.0, 5.0], over_map: true } }
    #[test]
    fn mod_input_batches_coalesce_moves_sum_wheels_and_cap_keys() {
        let mut b = Batch::default();
        assert!(b.take().is_none());
        b.moved(spot(1.0), [1.0, -2.0]);
        for k in 0..20 { b.key(2, if k % 2 == 0 { DOWN } else { UP }, 0); }
        b.wheel(0.0, 1.5, 0, spot(2.0));
        b.button(1, DOWN, SHIFT, spot(3.0));
        b.moved(spot(4.0), [0.5, 0.5]);
        b.wheel(0.0, -0.5, CTRL, spot(5.0));
        let (events, dropped, look) = b.take().unwrap();
        assert_eq!(look, None);
        assert_eq!(dropped, 4);
        assert_eq!(events.len(), 16 + 1 + 2);
        assert!(matches!(events[16], InputEvent::Button { button: 1, action: DOWN, mods: SHIFT, .. }));
        assert_eq!(events[17], InputEvent::Move { spot: spot(4.0), delta: [1.5, -1.5] });
        assert_eq!(events[18], InputEvent::Wheel { x: 0.0, y: 1.0, mods: CTRL, spot: spot(5.0) });
        assert!(InputEvent::batch_valid(&events));
        assert!(b.take().is_none(), "taken");
        for _ in 0..20 { b.button(2, UP, 0, spot(0.0)); }
        let (events, dropped, _) = b.take().unwrap();
        assert_eq!((events.len(), dropped), (InputEvent::MAX_BUTTONS, 4));
        // A look alone is a batch (no events).
        b.look = Some([10.0, -5.0]);
        assert_eq!(b.take(), Some((Vec::new(), 0, Some([10.0, -5.0]))));
        assert!(b.take().is_none());
        // Invalid ones are refused on the wire.
        assert!(!InputEvent::batch_valid(&[InputEvent::Key { code: 1, action: 3, mods: 0 }]));
        assert!(!InputEvent::batch_valid(&[InputEvent::Move { spot: Spot { at: [5000.0, 0.0], screen: [0.0, 0.0], over_map: true }, delta: [0.0; 2] }]));
        assert!(!InputEvent::batch_valid(&[InputEvent::Move { spot: Spot { at: [5.0, 0.0], screen: [0.0, 0.0], over_map: false }, delta: [0.0; 2] }]));
        assert!(!InputEvent::batch_valid(&[InputEvent::Move { spot: spot(0.0), delta: [f32::NAN, 0.0] }]));
        assert!(!InputEvent::batch_valid(&[InputEvent::Wheel { x: f32::NAN, y: 0.0, mods: 0, spot: spot(0.0) }]));
        assert!(!InputEvent::batch_valid(&vec![InputEvent::Move { spot: spot(0.0), delta: [0.0; 2] }; 2]));
    }
    /// Moves' deltas: from the last event, or (pointer locked) from where the lock pinned the
    /// pointer last frame, since the grab adds raw movement to that.
    #[test]
    fn mod_input_move_deltas_count_from_the_pin() {
        let mut last = Some((100.0, 50.0));
        assert_eq!(motion_delta(&mut last, 105.0, 48.0, 1.0), [5.0, -2.0]);
        // Locked: last frame pinned at (500, 300); the grab's events are 500 + raw movement.
        let mut c = Capture { last_xy: last, pin: Some((500.0, 300.0)), ..Capture::default() };
        if let Some(p) = c.pin.take() { c.last_xy = Some(p); }
        let d: Vec<_> = [(503.0, 300.0), (507.0, 296.0)].iter().map(|&(x, y)| motion_delta(&mut c.last_xy, x, y, 2.0)).collect();
        assert_eq!(d, vec![[1.5, 0.0], [2.0, -2.0]], "physical pixels / dpi 2");
        assert_eq!(motion_delta(&mut None, 1.0, 1.0, 1.0), [0.0, 0.0]);
    }
    #[test]
    fn mod_input_capture_releases_what_is_held_when_it_stops() {
        let mut c = Capture::default();
        c.held = vec![(true, 2), (false, 1)];
        c.release();
        let (events, _, _) = c.batch.take().unwrap();
        assert_eq!(events, vec![InputEvent::Key { code: 2, action: UP, mods: 0 }, InputEvent::Button { button: 1, action: UP, mods: 0, spot: Spot::default() }]);
        assert!(InputEvent::batch_valid(&events) && c.held.is_empty());
    }
    #[test]
    fn mod_input_claims_validate_and_resolve_by_load_order() {
        let d = |keys: &[&str], mouse: &[&str]| Decl { claim_keys: keys.iter().map(|s| s.to_string()).collect(), claim_mouse: mouse.iter().map(|s| s.to_string()).collect(), mouse_move: false, stick_keys: None };
        assert!(validate(Some(&d(&["B", "Space", "Num5"], &["right", "middle"])), 2).is_ok());
        assert!(validate(Some(&d(&["B"], &[])), 1).unwrap_err().contains("api_version 2"));
        assert!(validate(Some(&d(&["b"], &[])), 2).unwrap_err().contains("Unknown key"));
        assert!(validate(Some(&d(&["Escape"], &[])), 2).unwrap_err().contains("can't be claimed"));
        assert!(validate(Some(&d(&["LeftShift"], &[])), 2).unwrap_err().contains("can't be claimed"));
        assert!(validate(Some(&d(&[], &["left"])), 2).unwrap_err().contains("can't be claimed"));
        assert!(validate(Some(&d(&["B", "B"], &[])), 2).unwrap_err().contains("twice"));
        let names: Vec<String> = KEYS.iter().filter(|k| !RESERVED_KEYS.contains(&k.1)).take(17).map(|k| k.1.to_string()).collect();
        assert!(validate(Some(&Decl { claim_keys: names, ..Decl::default() }), 2).unwrap_err().contains("at most"));
        let (a, b) = (d(&["B", "Q"], &["right"]), d(&["B"], &["right", "middle"]));
        let c = Claims::new([("a", &a), ("b", &b)]);
        assert_eq!((c.key(2), c.key(17), c.button(1), c.button(2)), (Some("a"), Some("a"), Some("a"), Some("b")));
        let off = InputEvent::Button { button: 1, action: DOWN, mods: 0, spot: Spot { over_map: false, ..Spot::default() } };
        assert_eq!(c.owner(&off), None, "a mouse claim holds over the map only");
        let w = conflicts([("a", "Mod A", &a), ("b", "Mod B", &b)]);
        assert_eq!(w.len(), 2);
        assert!(w.iter().all(|(id, m)| id == "b" && m.contains("Mod A")));
        // Every table key maps back to a miniquad key (and its code is the table's).
        for (code, name) in KEYS { assert_eq!(key_code(name), Some(code)); if !RESERVED_KEYS.contains(&name) { assert_eq!(to_keycode(code).and_then(from_keycode), Some(code), "{name}"); } }
    }
    /// The SDK header's KEY_* / INPUT_* / MOUSE_* / EVENT_* input constants are the host's.
    #[test]
    fn mod_input_abi_constants_match_the_host() {
        const ABI: &str = include_str!("../../tools/modsdk-rs/src/abi.rs");
        let consts: Vec<(&str, u32)> = ABI.lines().filter_map(|l| {
            let (name, v) = l.strip_prefix("pub(crate) const ")?.split_once(": u32 = ")?;
            Some((name, v.trim_end_matches(';').parse().ok()?))
        }).collect();
        let get = |n: &str| consts.iter().find(|c| c.0 == n).map(|c| c.1);
        let keys: Vec<_> = consts.iter().filter(|c| c.0.starts_with("KEY_")).collect();
        assert_eq!(keys.len(), KEYS.len());
        for (name, code) in keys {
            let want = KEYS.iter().find(|k| name[4..].replace('_', "").eq_ignore_ascii_case(k.1)).map(|k| k.0 as u32);
            assert_eq!(want, Some(*code), "{name}");
        }
        assert_eq!([get("INPUT_DOWN"), get("INPUT_UP"), get("INPUT_REPEAT"), get("INPUT_MOVE"), get("INPUT_WHEEL")], [DOWN, UP, REPEAT, MOVE, WHEEL].map(|v| Some(v as u32)));
        assert_eq!([get("MOUSE_LEFT"), get("MOUSE_RIGHT"), get("MOUSE_MIDDLE")], [Some(0), Some(1), Some(2)]);
        assert_eq!([get("MOD_SHIFT"), get("MOD_CTRL"), get("MOD_ALT"), get("MOD_META")], [SHIFT, CTRL, ALT, META].map(|v| Some(v as u32)));
        for (c, name) in [("EVENT_PLAYER", "event.player"), ("EVENT_ACTION", "event.action"), ("EVENT_CODE", "event.code"), ("EVENT_MODS", "event.mods"),
            ("EVENT_BUTTON", "event.button"), ("EVENT_SCREEN_X", "event.screen_x"), ("EVENT_SCREEN_Y", "event.screen_y"), ("EVENT_OVER_MAP", "event.over_map"),
            ("EVENT_WHEEL_X", "event.wheel_x"), ("EVENT_WHEEL_Y", "event.wheel_y"), ("EVENT_DROPPED", "event.dropped"),
            ("EVENT_LOOK_YAW", "event.look_yaw"), ("EVENT_LOOK_PITCH", "event.look_pitch"), ("EVENT_DX", "event.dx"), ("EVENT_DY", "event.dy")] {
            assert_eq!(get(c), crate::mod_schema::field_id(name), "{c}");
        }
    }
    #[test]
    fn mod_input_payloads_have_the_documented_fields() {
        let (hook, v) = payload(1, &InputEvent::Key { code: 2, action: REPEAT, mods: SHIFT | META }, 3, [30.0, -10.0]);
        assert_eq!(hook, "on_key");
        assert_eq!((v["key"].as_str(), v["action"].as_str(), v["player"].as_u64(), v["shift"].as_bool(), v["meta"].as_bool(), v["dropped"].as_u64()),
            (Some("B"), Some("repeat"), Some(1), Some(true), Some(true), Some(3)));
        assert_eq!((field(&v, 173), field(&v, 174), field(&v, 175), field(&v, 176)), (1.0, 2.0, 2.0, 9.0));
        assert_eq!((field(&v, 184), field(&v, 185), field(&v, 186)), (30.0, -10.0, 0.0));
        let fields = |v: &Value| { let mut k: Vec<_> = v.as_object().unwrap().keys().cloned().collect(); k.sort(); k };
        let all = fields(&v);
        for e in [InputEvent::Move { spot: spot(1.0), delta: [0.0; 2] }, InputEvent::Button { button: 2, action: UP, mods: 0, spot: spot(1.0) }, InputEvent::Wheel { x: 1.0, y: 0.0, mods: 0, spot: spot(1.0) }] {
            assert_eq!(fields(&payload(0, &e, 0, [0.0; 2]).1), all, "every field on every event");
        }
        let (hook, v) = payload(0, &InputEvent::Wheel { x: 0.0, y: -2.0, mods: 0, spot: spot(7.0) }, 0, [0.0; 2]);
        assert_eq!(hook, "on_mouse");
        assert_eq!((v["x"].as_f64(), v["screen_x"].as_f64(), v["wheel_y"].as_f64(), field(&v, 180), field(&v, 177)), (Some(7.0), Some(107.0), Some(-2.0), 1.0, -1.0));
        let (_, v) = payload(0, &InputEvent::Move { spot: spot(1.0), delta: [3.0, -4.0] }, 0, [0.0; 2]);
        assert_eq!((field(&v, 186), field(&v, 187)), (3.0, -4.0));
    }
}

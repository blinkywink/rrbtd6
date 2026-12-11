//! Mod API 2 example: a two-player versus (the Rhai twin is `lanes.rhai`; the same rules).
//! Play it on Infernal in a private co-op room: track 0 is the top lane, track 1 the bottom one.
//! - Native rounds never start (`before_round_start` cancels them): a wave goes down every lane
//!   every 20 seconds, harder each time.
//! - Each player gets income every 6 seconds (their "eco"); sending bloons to the other lanes
//!   costs cash and raises it. The send panel is each player's own (widget `player`).
//! - Lives are the mod's: a leak costs that lane's player (`before_leak` cancels the shared
//!   loss). At 0 the match ends (`end_match`); a player leaving hands the others the win.
//! - Towers shoot only at their own lane (`before_fire` skip) and go only on their own side
//!   (`before_place`).
#![no_std]
use rtd6_mod::{ctx, decide, entity, events, players, text, track, Cmd};

const START_LIVES: i32 = 100;
const START_ECO: i32 = 60;
/// on_tick calls (tick_interval 60: one a second).
const ECO_EVERY: u32 = 6;
const WAVE_EVERY: u32 = 20;
/// What a player can send: button, bloon, count, cost, eco gained.
const SENDS: [(&str, &str, u32, i32, i32); 3] = [("Red", "Red", 8, 25, 1), ("Green", "Green", 6, 60, 3), ("Pink", "Pink", 6, 150, 7)];
const WAVES: [(&str, u32); 12] = [("Red", 12), ("Blue", 12), ("Green", 14), ("Yellow", 12), ("Pink", 14), ("Black", 10),
    ("White", 10), ("Zebra", 10), ("Lead", 8), ("Rainbow", 10), ("Ceramic", 8), ("Moab", 1)];

struct State { players: u8, lane: [i32; 4], lives: [i32; 4], eco: [i32; 4], ticks: u32, wave: u32, over: bool }
static mut STATE: State = State { players: 0, lane: [-1; 4], lives: [0; 4], eco: [0; 4], ticks: 0, wave: 0, over: false };
fn st() -> &'static mut State {
    // SAFETY: a mod runs on one thread, one hook at a time.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}
fn slots(mask: u8) -> impl Iterator<Item = usize> { (0..4).filter(move |s| mask & (1 << s) != 0) }

// ---- The send panel (the widget tree format of `mods/README.md`, "Custom UI") ----
fn rect(c: Cmd, x: f64, y: f64, w: f64, h: f64, anchor: f64) -> Cmd {
    c.map("rect").nums("anchor_min", &[anchor, 0.5]).nums("anchor_max", &[anchor, 0.5]).nums("pos", &[x, y])
        .nums("size", &[w, h]).nums("pivot", &[0.5, 0.5]).nums("scale", &[1.0, 1.0]).num("rot_z", 0.0).end()
}
fn label(c: Cmd, name: &str, text: &str, y: f64, anchor: f64) -> Cmd {
    let c = rect(c.map("").str("name", name).bool("active", true), 0.0, y, 640.0, 90.0, anchor);
    c.list("comps").map("").str("type", "TextMeshProUGUI").bool("enabled", true).str("m_text", text).num("m_fontSize", 52.0)
        .nums("color", &[1.0; 4]).end().end().list("children").end().end()
}
fn button(c: Cmd, i: usize, y: f64) -> Cmd {
    let (name, bloon, count, cost, _) = SENDS[i];
    let c = rect(c.map("").str("name", name).bool("active", true), 0.0, y, 600.0, 130.0, 0.5);
    let c = c.list("comps").map("").str("type", "Image").bool("enabled", true).str("sprite", "GreenBtnLong").int("m_Type", 1)
        .nums("color", &[1.0; 4]).end().map("").str("type", "Button").bool("enabled", true).end().end();
    label(c.list("children"), "Caption", text::<48>(format_args!("{count} {bloon}: ${cost}")).as_str(), 0.0, 0.5).end().end()
}
fn panel(p: usize) {
    let s = st();
    let mut foes = text::<48>(format_args!("Lives: {}  Foe:", s.lives[p]));
    for q in slots(s.players).filter(|&q| q != p) { let _ = core::fmt::Write::write_fmt(&mut foes, format_args!(" {}", s.lives[q])); }
    let c = Cmd::new("ui").map("widget").str("id", text::<8>(format_args!("send{p}")).as_str()).int("player", p as i64)
        .map("tree").str("name", "Send").bool("active", true);
    let c = rect(c, 380.0, 0.0, 700.0, 900.0, 0.0)
        .list("comps").map("").str("type", "Image").bool("enabled", true).str("sprite", "MainBGPanelBlue").int("m_Type", 1).nums("color", &[1.0; 4]).end().end()
        .list("children");
    let c = label(c, "Eco", text::<48>(format_args!("Eco: ${} every 6 s", s.eco[p])).as_str(), 300.0, 0.5);
    let c = label(c, "Lives", foes.as_str(), 210.0, 0.5);
    let c = button(button(button(c, 0, 80.0), 1, -70.0), 2, -220.0);
    c.end().end().map("actions").str("Red", "send_red").str("Green", "send_green").str("Pink", "send_pink").end().end().send();
}
fn panels() { for p in slots(st().players) { panel(p); } }

fn spawn(name: &str, count: u32, spacing: f64, path: i32) {
    Cmd::new("spawn").str("name", name).int("count", count as i64).num("spacing", spacing).int("path", path as i64).send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_match_start() {
    let s = st();
    s.players = players::mask();
    let tracks = track::count().max(1) as i32;
    for (i, p) in slots(s.players).enumerate() {
        s.lane[p] = i as i32 % tracks;
        s.lives[p] = START_LIVES;
        s.eco[p] = START_ECO;
    }
    panels();
}

/// Native rounds never start: the waves are this mod's.
#[unsafe(no_mangle)]
pub extern "C" fn before_round_start() { decide::cancel(); }

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let s = st();
    if s.over { return; }
    s.ticks += 1;
    if s.ticks % ECO_EVERY == 0 {
        for p in slots(s.players) { Cmd::new("cash").int("amount", s.eco[p] as i64).int("player", p as i64).send(); }
        panels();
    }
    if s.ticks % WAVE_EVERY == 0 {
        let k = s.wave as usize;
        let (name, count) = WAVES.get(k).copied().unwrap_or(("Ceramic", 8 + 4 * (k - WAVES.len()) as u32));
        s.wave += 1;
        for p in slots(s.players) { spawn(name, count, 0.4, s.lane[p]); }
    }
    // Lives at 0 (before_leak can't send commands): those players lose.
    let losers = slots(s.players).filter(|&p| s.lives[p] <= 0).fold(0u8, |m, p| m | 1 << p);
    if losers != 0 {
        s.over = true;
        players::end_match(s.players & !losers);
    }
}

fn send(i: usize) {
    let s = st();
    let p = ctx::player();
    let (_, bloon, count, cost, eco) = SENDS[i];
    if s.over || !(0..4).contains(&p) || players::cash_of(p as u8).is_none_or(|c| c < cost as f64) { return; }
    let p = p as usize;
    s.eco[p] += eco;
    Cmd::new("cash").int("amount", -cost as i64).int("player", p as i64).send();
    for q in slots(s.players).filter(|&q| q != p) { spawn(bloon, count, 0.25, s.lane[q]); }
    panel(p);
}
#[unsafe(no_mangle)]
pub extern "C" fn send_red() { send(0); }
#[unsafe(no_mangle)]
pub extern "C" fn send_green() { send(1); }
#[unsafe(no_mangle)]
pub extern "C" fn send_pink() { send(2); }

/// A leak costs the lane's player.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let s = st();
    let path = events::path();
    for p in slots(s.players).filter(|&p| s.lane[p] == path) { s.lives[p] -= events::lives() as i32; }
    decide::cancel();
}

/// Towers shoot at their own lane only.
#[unsafe(no_mangle)]
pub extern "C" fn before_fire() {
    let p = events::player();
    if entity::event_ref() != 0 && (0..4).contains(&p) && events::path() != st().lane[p as usize] { decide::skip(); }
}

/// Towers go on their player's side: nearer their own lane than any other.
#[unsafe(no_mangle)]
pub extern "C" fn before_place() {
    let p = events::player();
    let (Some(x), Some(y)) = (rtd6_mod::get_number("event.position.0"), rtd6_mod::get_number("event.position.1")) else { return };
    let mine = (0..4).contains(&p) && track::closest(x, y).is_some_and(|c| c.path == st().lane[p as usize]);
    if !mine { decide::cancel(); }
}

/// The one left wins.
#[unsafe(no_mangle)]
pub extern "C" fn on_player_left() {
    let s = st();
    s.players = players::mask();
    if s.over { return; }
    s.over = true;
    players::end_match(s.players);
}

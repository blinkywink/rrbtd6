//! Mod API 2 example: a two-player versus (the Rhai twin is `lanes.rhai`; the same rules).
//! Party Parade splits left/right. Twin Lanes and Infernal split top/bottom.
//! - Native rounds never start (`before_round_start` cancels them): a wave goes down every lane
//!   every 20 seconds, harder each time (`wave_of`), with a regrow and a camo wave on the way.
//! - Each player gets income every 6 seconds; sending bloons to the other lanes costs cash and
//!   raises it. Cheap sends pay back best, dear ones hurt most; the bigger ones (camo, regrow
//!   and fortified ones among them) unlock as the waves go by (`SENDS`). The send panel is each
//!   player's own (widget `player`): their lane, lives, income, what they sent and leaked, the
//!   next wave and its countdown, the sends, and a line for what just happened (bloons coming
//!   their way, a bonus, a refused placement).
//! - A wave with no leak pays a bonus when the next one starts. Lives can be bought back, ten at
//!   a time, dearer each time.
//! - Lives are the mod's: a leak costs that lane's player (`before_leak` cancels the shared
//!   loss). At 0 the match ends (`end_match`); if everyone falls in the same second the one
//!   with the most lives left wins. A player leaving hands the others the win. The panel stays
//!   up with the result.
//! - Towers shoot only at their own lane (`before_fire` skip) and go only on their own side
//!   (`before_place`; the panel says so when a placement is refused).
#![no_std]
use rtd6_mod::{cmd, ctx, decide, entity, events, players, text, track, Value};

const START_LIVES: i32 = 100;
const START_INCOME: i32 = 60;
/// on_tick calls (tick_interval 60: one a second).
const INCOME_EVERY: u32 = 6;
const WAVE_EVERY: u32 = 20;
/// How long the panel's last line keeps what just happened (seconds).
const WARN_FOR: u8 = 4;
/// Buying lives: how many, the first price, and how much dearer each purchase is.
const LIVES_PACK: i32 = 10;
const LIVES_COST: i32 = 400;
const LIVES_COST_STEP: i32 = 200;
/// A wave with no leak pays this when the next one starts (`wave`: how many have gone).
fn clean_bonus(wave: u32) -> i32 { (20 + 10 * wave as i32).min(300) }

/// What a player can send: the button's node, the bloon, what the panel calls it, how many, the
/// cost, the income gained, how many waves must have gone first, and its variant.
struct Send { node: &'static str, bloon: &'static str, label: &'static str, count: u32, cost: i32, income: i32, after: u32, camo: bool, regrow: bool, fortified: bool }
const fn s(bloon: &'static str, label: &'static str, count: u32, cost: i32, income: i32, after: u32) -> Send {
    Send { node: bloon, bloon, label, count, cost, income, after, camo: false, regrow: false, fortified: false }
}
const SENDS: [Send; 12] = [
    s("Red", "Red", 8, 25, 1, 0), s("Blue", "Blue", 6, 40, 2, 0), s("Green", "Green", 6, 60, 3, 1),
    s("Yellow", "Yellow", 6, 100, 5, 2), s("Pink", "Pink", 6, 150, 7, 3),
    Send { node: "CamoGreen", camo: true, ..s("Green", "Camo Green", 6, 130, 4, 4) },
    s("Lead", "Lead", 4, 220, 8, 5),
    Send { node: "RegrowYellow", regrow: true, ..s("Yellow", "Regrow Yellow", 8, 240, 7, 6) },
    s("Rainbow", "Rainbow", 5, 450, 12, 7), s("Ceramic", "Ceramic", 4, 900, 15, 9), s("Moab", "MOAB", 1, 1500, 0, 11),
    Send { node: "FortMoab", fortified: true, ..s("Moab", "Fort. MOAB", 1, 2800, 0, 14) },
];
/// The buttons' events, in `SENDS` order.
const EVENTS: [&str; 12] = ["send_red", "send_blue", "send_green", "send_yellow", "send_pink", "send_camo_green", "send_lead",
    "send_regrow_yellow", "send_rainbow", "send_ceramic", "send_moab", "send_fort_moab"];

/// One wave: the bloon, what the panel calls it, how many, and its variant.
#[derive(Clone, Copy)]
struct Wave { bloon: &'static str, label: &'static str, count: u32, camo: bool, regrow: bool, fortified: bool }
const fn w(bloon: &'static str, count: u32) -> Wave { Wave { bloon, label: bloon, count, camo: false, regrow: false, fortified: false } }
const fn moabs(count: u32) -> Wave { Wave { label: "MOAB", ..w("Moab", count) } }
const WAVES: [Wave; 16] = [
    w("Red", 12), w("Blue", 12), w("Green", 14), w("Yellow", 12), w("Pink", 14), w("Black", 10), w("White", 10), w("Zebra", 10),
    w("Lead", 8), w("Rainbow", 10), w("Ceramic", 8), moabs(1),
    Wave { regrow: true, ..w("Rainbow", 16) }, Wave { camo: true, ..w("Pink", 10) }, w("Ceramic", 14), moabs(2),
];
/// Wave `k` (from 0). Past the list: Ceramics and MOABs in turn, more each time, fortified from
/// the fifth pair on.
fn wave_of(k: u32) -> Wave {
    if let Some(wave) = WAVES.get(k as usize) { return *wave; }
    let n = k - WAVES.len() as u32;
    let wave = if n % 2 == 0 { w("Ceramic", (16 + 2 * n).min(120)) } else { moabs((3 + n / 2).min(30)) };
    Wave { fortified: n >= 8, ..wave }
}

/// What the panel's last line says for a few seconds.
#[derive(Clone, Copy, PartialEq)]
enum Note { None, WrongSide, Incoming(u8), Bonus(i32), Lives }

struct State {
    split_x: bool, players: u8, lane: [i32; 4], lives: [i32; 4], income: [i32; 4], ticks: u32, wave: u32, over: bool, winners: u8,
    /// Bloons sent, lives lost, lives packs bought, and whether this wave has leaked yet.
    sent: [u32; 4], leaked: [i32; 4], bought: [i32; 4], clean: [bool; 4],
    note: [Note; 4], warn: [u8; 4],
}
static mut STATE: State = State { split_x: false, players: 0, lane: [-1; 4], lives: [0; 4], income: [0; 4], ticks: 0, wave: 0, over: false, winners: 0,
    sent: [0; 4], leaked: [0; 4], bought: [0; 4], clean: [true; 4], note: [Note::None; 4], warn: [0; 4] };
fn st() -> &'static mut State {
    // SAFETY: a mod runs on one thread, one hook at a time.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}
fn slots(mask: u8) -> impl Iterator<Item = usize> { (0..4).filter(move |s| mask & (1 << s) != 0) }

// ---- The send panel (the widget tree format of `mods/README.md`, "Custom UI") ----
// Two columns keep the center of the map clear.
type Line = rtd6_mod::Text<64>;
const WHITE: [f64; 4] = [1.0; 4];
const DIM: [f64; 4] = [0.55, 0.55, 0.55, 0.9];
fn rect(c: Value, x: f64, y: f64, w: f64, h: f64, anchor: f64) -> Value {
    c.map("rect").nums("anchor_min", &[anchor, 0.5]).nums("anchor_max", &[anchor, 0.5]).nums("pos", &[x, y])
        .nums("size", &[w, h]).nums("pivot", &[0.5, 0.5]).nums("scale", &[1.0, 1.0]).num("rot_z", 0.0).end()
}
fn label(c: Value, name: &str, text: &str, y: f64, w: f64, size: f64) -> Value {
    caption(c, name, text, 0.0, y, w, size)
}
fn caption(c: Value, name: &str, text: &str, x: f64, y: f64, w: f64, size: f64) -> Value {
    let c = rect(c.map("").str("name", name).bool("active", true), x, y, w, size + 14.0, 0.5);
    c.list("comps").map("").str("type", "TextMeshProUGUI").bool("enabled", true).str("m_text", text).num("m_fontSize", size)
        .bool("m_enableAutoSizing", true).num("m_fontSizeMin", 22.0).num("m_fontSizeMax", size)
        .nums("color", &WHITE).end().end().list("children").end().end()
}
/// A button: its node, caption, and whether it can be pressed (dimmed when not).
fn button(c: Value, node: &str, caption: &str, open: bool, x: f64, y: f64, w: f64) -> Value {
    let c = rect(c.map("").str("name", node).bool("active", true), x, y, w, 100.0, 0.5);
    let c = c.list("comps").map("").str("type", "Image").bool("enabled", true).str("sprite", "GreenBtnLong").int("m_Type", 1)
        .nums("color", if open { &WHITE } else { &DIM }).end().map("").str("type", "Button").bool("enabled", open).end().end();
    label(c.list("children"), "Caption", caption, 0.0, w - 20.0, 36.0).end().end()
}
const ICONS: [&str; 12] = [
    "Bloons/Red", "Bloons/Blue", "Bloons/Green", "Bloons/Yellow", "Bloons/Pink",
    "Bloons/GreenCamo", "Bloons/Lead", "Bloons/YellowRegrow", "Bloons/Rainbow",
    "Bloons/Ceramic", "UiBloonIcons/MoabIcon", "UiBloonIcons/MoabFortifiedIcon",
];
fn send_button(c: Value, i: usize, x: f64, y: f64, wave: u32, over: bool) -> Value {
    let send = &SENDS[i];
    let open = wave >= send.after && !over;
    let c = rect(c.map("").str("name", send.node).bool("active", true), x, y, 156.0, 162.0, 0.5);
    let c = c.list("comps").map("").str("type", "Image").bool("enabled", true)
        .str("sprite", if open { "GreenBtnSquare" } else { "BlueBtnSquare" }).int("m_Type", 1)
        .nums("color", if open { &WHITE } else { &DIM }).end().map("").str("type", "Button")
        .bool("enabled", open).end().end().list("children");
    let c = rect(c.map("").str("name", "Bloon").bool("active", true), -12.0, 21.0, 132.0, 132.0, 0.5)
        .list("comps").map("").str("type", "Image").bool("enabled", true).bool("m_PreserveAspect", true)
        .str("sprite", ICONS[i]).nums("color", &WHITE).end().end().list("children").end().end();
    let count = text::<12>(format_args!("x{}", send.count));
    let price = text::<16>(format_args!("${}", send.cost));
    let c = caption(c, "Count", count.as_str(), 33.0, 30.0, 72.0, 41.0);
    let unlock = text::<16>(format_args!("W{}", send.after));
    let (name, value) = if open || over { ("Cost", price.as_str()) } else { ("Unlock", unlock.as_str()) };
    caption(c, name, value, 0.0, -39.0, 118.0, 40.0).end().end()
}
fn lives_cost(p: usize) -> i32 { LIVES_COST + LIVES_COST_STEP * st().bought[p] }
fn lane_name(lane: i32, split_x: bool) -> Line {
    if split_x && lane < 2 { return text(format_args!("{}", if lane == 0 { "Left lane" } else { "Right lane" })); }
    match lane { 0 => text(format_args!("Top lane")), 1 => text(format_args!("Bottom lane")), n => text(format_args!("Lane {}", n + 1)) }
}
// Both layers share the native tray as their parent.
fn tray(c: Value) -> Value {
    c.bool("bloon_tray",true).map("tree").str("name","Send").bool("active",true)
        .map("rect").nums("anchor_min",&[0.5,0.5]).nums("anchor_max",&[0.5,0.5])
        .nums("pos",&[0.0,0.0]).nums("size",&[358.0,820.0]).nums("pivot",&[0.5,0.5])
        .nums("scale",&[1.55,1.55]).end().list("children")
}
fn panel(p: usize) {
    let s = st();
    let income: Line = if s.over {
        text(format_args!("{}", if s.winners & (1 << p) != 0 { "You win!" } else if s.winners == 0 { "A draw" } else { "You lose" }))
    } else { text(format_args!("+${} / {}s", s.income[p], INCOME_EVERY)) };
    let note: Line = match if s.warn[p] > 0 { s.note[p] } else { Note::None } {
        Note::WrongSide => text(format_args!("Build on your own side of the map")),
        Note::Incoming(i) => text(format_args!("Incoming: {} {}", SENDS[i as usize].count, SENDS[i as usize].label)),
        Note::Bonus(cash) => text(format_args!("No leaks last wave: +${cash}")),
        Note::Lives => text(format_args!("+{LIVES_PACK} lives")),
        Note::None if !s.over => text(format_args!("")),
        Note::None => text(format_args!("Sent {}   Leaked {}", s.sent[p], s.leaked[p])),
    };
    let lives: Line = text(format_args!("+{} lives ${}", LIVES_PACK, lives_cost(p)));
    let id = text::<8>(format_args!("send{p}"));
    cmd::ui(|w| {
        let w = tray(w.str("id",id.as_str()).int("player",p as i64));
        let w = label(w,"Title","Send bloons",355.0,330.0,46.0);
        let w = button(w,"BuyLives",lives.as_str(),!s.over,0.0,-327.0,322.0);
        w.end().end().map("actions").str("BuyLives","buy_lives").end()
    }).send();
    // Status and incoming warnings must remain visible with the tray closed.
    let status = text::<8>(format_args!("info{p}"));
    cmd::ui(|w| {
        let w=w.str("id",status.as_str()).int("player",p as i64)
            .map("tree").str("name","Status").bool("active",true)
            .map("rect").nums("anchor_min",&[0.0,1.0]).nums("anchor_max",&[0.0,1.0])
            .nums("pos",&[336.0,-209.0]).nums("size",&[0.0,0.0]).nums("scale",&[1.0,1.0]).end().list("children");
        let bar=rect(w.map("").str("name","Earnings").bool("active",true),0.0,0.0,362.0,83.0,0.5)
            .list("comps").map("").str("type","Image").bool("enabled",true).str("sprite","SmallSquareWhiteRound").int("m_Type",1)
            .nums("color",&[0.035,0.09,0.19,0.88]).end().end().list("children");
        let w=label(bar,"Income",income.as_str(),0.0,330.0,48.0).end().end();
        let w = if note.as_str().is_empty() { w } else {
            let bar = rect(w.map("").str("name","Notice").bool("active",true),0.0,-96.0,540.0,78.0,0.5)
                .list("comps").map("").str("type","Image").bool("enabled",true).str("sprite","SmallSquareWhiteRound").int("m_Type",1)
                .nums("color",&[0.035,0.09,0.19,0.94]).end().end().list("children");
            label(bar,"Note",note.as_str(),0.0,510.0,38.0).end().end()
        };
        w.end().end()
    }).send();
}
// Both players have the same send buttons. Only rebuild them when an unlock changes.
fn first_send(wave: u32) -> usize {
    SENDS.iter().take_while(|s| s.after <= wave).count().saturating_sub(4).min(SENDS.len() - 6)
}
fn send_grid(wave: u32, over: bool) {
    let first = first_send(wave);
    cmd::ui(|w| {
        let mut w = tray(w.str("id","sends"));
        for i in 0..6 {
            let x = if i % 2 == 0 { -83.0 } else { 83.0 };
            w = send_button(w, first + i, x, 184.0 - 172.0 * (i / 2) as f64, wave, over);
        }
        let mut w = w.end().end().map("actions");
        for (send, event) in SENDS.iter().zip(EVENTS).skip(first).take(6) { w = w.str(send.node, event); }
        w.end()
    }).send();
}
fn note(p: usize, note: Note) { st().note[p] = note; st().warn[p] = WARN_FOR; }
fn scoreboard() {
    let s = st();
    let next = wave_of(s.wave);
    let wave: Line = if s.over {
        text(format_args!("Match over"))
    } else {
        text(format_args!("Wave {} in {} s: {} {}{}{}{}", s.wave + 1, WAVE_EVERY - s.ticks % WAVE_EVERY, next.count,
            if next.camo { "Camo " } else { "" }, if next.regrow { "Regrow " } else { "" }, if next.fortified { "Fortified " } else { "" }, next.label))
    };
    let count = s.players.count_ones() as f64;
    cmd::ui(|w| {
        let w = w.str("id", "score").bool("hide_lives", true).bool("hide_round", true)
            .map("tree").str("name", "Score").bool("active", true)
            .map("rect").nums("anchor_min", &[0.5,1.0]).nums("anchor_max", &[0.5,1.0])
            .nums("size", &[0.0,0.0]).nums("pos",&[-315.0,-105.0]).nums("scale",&[1.0,1.0]).end();
        let mut kids = w.list("children");
        for (i,p) in slots(s.players).enumerate() {
            let name = text::<12>(format_args!("Player{p}"));
            let side: Line = text(format_args!("P{}  {}",p+1,lane_name(s.lane[p],s.split_x).as_str()));
            let hp: Line = text(format_args!("Lives {}",s.lives[p].max(0)));
            let x = (i as f64 - (count-1.0)*0.5) * if count > 2.0 { 420.0 } else { 920.0 };
            let card = rect(kids.map("").str("name",name.as_str()).bool("active",true),x,0.0,350.0,136.0,0.5)
                .list("comps").map("").str("type","Image").bool("enabled",true).str("sprite","SmallSquareWhiteRound").int("m_Type",1)
                .nums("color",if i%2==0 { &[0.03,0.30,0.65,0.94] } else { &[0.75,0.16,0.08,0.94] }).end().end().list("children");
            let card = label(card,"Lane",side.as_str(),31.0,326.0,38.0);
            kids = label(card,"Lives",hp.as_str(),-22.0,326.0,57.0).end().end();
        }
        let y = if count > 2.0 { -151.0 } else { 0.0 };
        let wave_card = rect(kids.map("").str("name","Next").bool("active",true),0.0,y,540.0,114.0,0.5)
            .list("comps").map("").str("type","Image").bool("enabled",true).str("sprite","SmallSquareWhiteRound").int("m_Type",1)
            .nums("color",&[0.035,0.09,0.19,0.91]).end().end().list("children");
        label(wave_card,"Wave",wave.as_str(),0.0,506.0,44.0).end().end().end().end()
    }).send();
}
fn panels() { scoreboard(); for p in slots(st().players) { panel(p); } }

fn spawn(wave: Wave, spacing: f64, path: i32) {
    cmd::spawn(wave.bloon, wave.count, spacing).path(path as u8).camo(wave.camo).regrow(wave.regrow).fortified(wave.fortified).send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_match_start() {
    let s = st();
    s.players = players::mask();
    // Party Parade has opposing entrances and an overlapping boss route. Use the
    // center line for placement so that the boss route cannot claim either half.
    s.split_x = matches!((rtd6_mod::helpers::point_at(0, 0.0), rtd6_mod::helpers::point_at(1, 0.0)),
        (Some(a), Some(b)) if a.x < 0.0 && b.x > 0.0 && a.y * b.y < 0.0);
    let tracks = track::count().max(1) as i32;
    for (i, p) in slots(s.players).enumerate() {
        s.lane[p] = i as i32 % tracks;
        s.lives[p] = START_LIVES;
        s.income[p] = START_INCOME;
        (s.sent[p], s.leaked[p], s.bought[p], s.clean[p], s.note[p], s.warn[p]) = (0, 0, 0, true, Note::None, 0);
    }
    (s.ticks, s.wave, s.over, s.winners) = (0, 0, false, 0);
    send_grid(0, false);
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
    if s.ticks % INCOME_EVERY == 0 {
        for p in slots(s.players) { cmd::cash(s.income[p] as f64).player(p as u8).send(); }
    }
    for p in slots(s.players) { s.warn[p] = s.warn[p].saturating_sub(1); }
    if s.ticks % WAVE_EVERY == 0 {
        // The wave before went by without a leak: a bonus.
        if s.wave > 0 {
            for p in slots(s.players).filter(|&p| s.clean[p]) {
                let bonus = clean_bonus(s.wave);
                cmd::cash(bonus as f64).player(p as u8).send();
                note(p, Note::Bonus(bonus));
            }
        }
        let wave = wave_of(s.wave);
        s.wave += 1;
        for p in slots(s.players) { s.clean[p] = true; spawn(wave, 0.4, s.lane[p]); }
    }
    // Lives at 0 (before_leak can't send commands): those players lose. Everyone at once: the
    // most lives left wins (a tie: no one does).
    let mut losers = slots(s.players).filter(|&p| s.lives[p] <= 0).fold(0u8, |m, p| m | 1 << p);
    if losers != 0 {
        if losers == s.players {
            let best = slots(s.players).map(|p| s.lives[p]).max().unwrap_or(0);
            let top = slots(s.players).filter(|&p| s.lives[p] == best).fold(0u8, |m, p| m | 1 << p);
            if top != s.players { losers &= !top; }
        }
        s.over = true;
        s.winners = s.players & !losers;
    }
    if s.over || (s.ticks % WAVE_EVERY == 0 && SENDS.iter().any(|send| send.after == s.wave)) {
        send_grid(s.wave, s.over);
    }
    // (The countdown, the lives, the unlocked sends, the result: the panels follow every second.)
    panels();
    if s.over { players::end_match(s.winners); }
}

fn send(i: usize) {
    let s = st();
    let p = ctx::player();
    let send = &SENDS[i];
    if s.over || !(0..4).contains(&p) || i < first_send(s.wave) || s.wave < send.after || players::cash_of(p as u8).is_none_or(|c| c < send.cost as f64) { return; }
    let p = p as usize;
    s.income[p] += send.income;
    s.sent[p] += send.count;
    cmd::cash(-send.cost as f64).player(p as u8).send();
    for q in slots(s.players).filter(|&q| q != p) {
        spawn(Wave { camo: send.camo, regrow: send.regrow, fortified: send.fortified, ..w(send.bloon, send.count) }, 0.25, s.lane[q]);
        note(q, Note::Incoming(i as u8));
        panel(q);
    }
    panel(p);
}
/// Ten lives back, dearer each time.
#[unsafe(no_mangle)]
pub extern "C" fn buy_lives() {
    let s = st();
    let p = ctx::player();
    if s.over || !(0..4).contains(&p) { return; }
    let cost = lives_cost(p as usize);
    if s.lives[p as usize] <= 0 || players::cash_of(p as u8).is_none_or(|c| c < cost as f64) { return; }
    let p = p as usize;
    s.lives[p] += LIVES_PACK;
    s.bought[p] += 1;
    cmd::cash(-cost as f64).player(p as u8).send();
    note(p, Note::Lives);
    panels();
}
#[unsafe(no_mangle)]
pub extern "C" fn send_red() { send(0); }
#[unsafe(no_mangle)]
pub extern "C" fn send_blue() { send(1); }
#[unsafe(no_mangle)]
pub extern "C" fn send_green() { send(2); }
#[unsafe(no_mangle)]
pub extern "C" fn send_yellow() { send(3); }
#[unsafe(no_mangle)]
pub extern "C" fn send_pink() { send(4); }
#[unsafe(no_mangle)]
pub extern "C" fn send_camo_green() { send(5); }
#[unsafe(no_mangle)]
pub extern "C" fn send_lead() { send(6); }
#[unsafe(no_mangle)]
pub extern "C" fn send_regrow_yellow() { send(7); }
#[unsafe(no_mangle)]
pub extern "C" fn send_rainbow() { send(8); }
#[unsafe(no_mangle)]
pub extern "C" fn send_ceramic() { send(9); }
#[unsafe(no_mangle)]
pub extern "C" fn send_moab() { send(10); }
#[unsafe(no_mangle)]
pub extern "C" fn send_fort_moab() { send(11); }

/// A leak costs the lane's player.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let s = st();
    let path = events::path();
    for p in slots(s.players).filter(|&p| s.lane[p] == path) {
        let lost = events::lives() as i32;
        s.lives[p] -= lost;
        s.leaked[p] += lost;
        if lost > 0 { s.clean[p] = false; }
    }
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
    let (x, y) = (rtd6_mod::event::x(), rtd6_mod::event::y());
    let side = if st().split_x { Some(i32::from(x >= 0.0)) }
        else { track::closest(x, y).map(|c| c.path) };
    let mine = (0..4).contains(&p) && side == Some(st().lane[p as usize]);
    if !mine {
        if (0..4).contains(&p) { note(p as usize, Note::WrongSide); }
        decide::cancel();
    }
}

/// The one left wins.
#[unsafe(no_mangle)]
pub extern "C" fn on_player_left() {
    let s = st();
    s.players = players::mask();
    // Party Parade has opposing entrances and an overlapping boss route. Use the
    // center line for placement so that the boss route cannot claim either half.
    s.split_x = matches!((rtd6_mod::helpers::point_at(0, 0.0), rtd6_mod::helpers::point_at(1, 0.0)),
        (Some(a), Some(b)) if a.x < 0.0 && b.x > 0.0 && a.y * b.y < 0.0);
    if s.over { return; }
    s.over = true;
    send_grid(s.wave, true);
    s.winners = s.players;
    panels();
    players::end_match(s.winners);
}

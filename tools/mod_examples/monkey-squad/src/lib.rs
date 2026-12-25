//! Monkey Squad: a survivors mode. You walk one tower about a big island, bloons come from every
//! side, and each level up is a choice of three cards: a new tower that joins and follows, or the
//! next tier for one of yours. (Rules and numbers: README.md; the engine's part: `mods/README.md`,
//! "Roaming matches".)
#![no_std]
use rtd6_mod::{cmd, ctx, decide, entity::{self, Query}, event_text, events, helpers, input, visual::Look};

mod cards;
mod hud;
#[rustfmt::skip]
mod island;
mod kinds;
mod walk;
use cards::Card;
use kinds::{Bloon, Gait, KINDS, WAVES};

pub const TEAM: usize = 6;
pub const CARDS: usize = 3;
/// As in mod.py.
const BOSS: &str = "monkey-squad-boss";
const BELL: &str = "monkey-squad-bell";
pub const BOSS_HP: f64 = 9000.0;
const FPS: u32 = 60;
/// Units a second.
const SPEED: f64 = 46.0;
/// Where bloons come in: just off the screen, which is 300 x 232.
const SIDE: [f64; 2] = [162.0, 128.0];
const WRAP: f64 = 238.0;
const CRATES: usize = 8;

rtd6_mod::fields! { X = "tower.x", TARGET = "tower.target", POINT_X = "tower.point.x", POINT_Y = "tower.point.y",
    TOP = "tower.tier.top", MIDDLE = "tower.tier.middle", BOTTOM = "tower.tier.bottom", BX = "bloon.x", BY = "bloon.y", HP = "bloon.hp" }

#[derive(Clone, Copy)]
pub struct Member {
    pub id: u64, pub kind: u8, pub tiers: [u8; 3], pub paragon: bool,
    at: [f64; 2],
    /// How far through its hop, 0 to 1, and whether it's on its way.
    hop: f64, going: bool,
    /// Steps since it last landed (its dust).
    dust: u8, landed: [f64; 2],
}
const NOBODY: Member = Member { id: 0, kind: 0, tiers: [0; 3], paragon: false, at: [0.0; 2], hop: 0.0, going: false, dust: 255, landed: [0.0; 2] };

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Another map: nothing of this runs.
    Off,
    Choose, Play, Cards,
}
struct State {
    phase: Phase,
    team: [Member; TEAM], n: usize,
    /// Kinds that have been sent for and aren't there yet, and since when.
    coming: Option<(u8, [f64; 2], u32)>,
    held: [u8; 4], toward: Option<[f64; 2]>, v: [f64; 2],
    seed: u64,
    ticks: u32, xp: f64, level: u32, seen: f64, owed: u32, rerolls: u32,
    cards: [Card; CARDS],
    wave: usize, since: u32, due: [f64; 3], big_sent: u8,
    note: &'static str, note_until: u32,
    crates: [Option<[f64; 2]>; CRATES],
    mercy: u32, lives: f64, boss: bool, shown: (u32, u32, u32, usize),
}
const FRESH: State = State { phase: Phase::Off, team: [NOBODY; TEAM], n: 0, coming: None, held: [0; 4], toward: None, v: [0.0; 2], seed: 0x9E37_79B9_7F4A_7C15,
    ticks: 0, xp: 0.0, level: 1, seen: 0.0, owed: 0, rerolls: 0, cards: [Card::None; CARDS], wave: usize::MAX, since: 0, due: [0.0; 3], big_sent: 0,
    note: "", note_until: 0, crates: [None; CRATES], mercy: 0, lives: 0.0, boss: false, shown: (0, 0, 0, 0) };
static mut STATE: State = FRESH;
fn st() -> &'static mut State {
    // SAFETY: a mod runs on one thread, one hook at a time.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}
/// The match's own dice (xorshift): the same on every player. What the players do before the start stirs them.
fn random() -> u64 {
    let s = &mut st().seed;
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
}
fn stir(v: u64) { st().seed = (st().seed ^ v.wrapping_mul(0xD6E8_FEB8_6659_FD93)).rotate_left(23) | 1; }
/// 0 to 1.
fn chance() -> f64 { (random() % 65536) as f64 / 65536.0 }

/// Pops from one level to the next.
fn need(level: u32) -> f64 { let l = level as f64; 4.0 + 2.2 * l + 0.15 * l * l + 0.005 * l * l * l }

// ---- starting ----

#[unsafe(no_mangle)]
pub extern "C" fn on_match_start() {
    *st() = FRESH;
    // (Our island's track comes in from far outside; no other map's does. So this is where it runs.)
    if helpers::point_at(0, 0.0).is_none_or(|p| (p.x + 460.0).abs() > 1.0) { return; }
    st().phase = Phase::Choose;
    hud::choose();
    cmd::freeze(true).send();
}

macro_rules! picks {
    ($($name:ident $i:literal),*) => {
        /// The buttons' events, in `KINDS` order.
        pub const PICKS: [&str; KINDS.len()] = [$(stringify!($name)),*];
        $(#[unsafe(no_mangle)] pub extern "C" fn $name() { pick($i); })*
    };
}
picks!(pick_0 0, pick_1 1, pick_2 2, pick_3 3, pick_4 4, pick_5 5, pick_6 6, pick_7 7, pick_8 8, pick_9 9, pick_10 10, pick_11 11, pick_12 12,
    pick_13 13, pick_14 14, pick_15 15, pick_16 16, pick_17 17, pick_18 18, pick_19 19, pick_20 20, pick_21 21, pick_22 22, pick_23 23, pick_24 24, pick_25 25);
fn pick(kind: u8) {
    let s = st();
    if s.phase != Phase::Choose || s.coming.is_some() { return; }
    stir(kind as u64 + 77);
    hud::close("choose");
    s.phase = Phase::Play;
    join(kind, [0.0, 0.0]);
    s.seen = ctx::popped();
    s.lives = ctx::lives();
    note(WAVES[0].note);
    cmd::freeze(false).send();
}
/// Sends for a tower: it's there with `on_tower_placed`, right after this.
fn join(kind: u8, at: [f64; 2]) {
    st().coming = Some((kind, at, st().ticks));
    cmd::summon(KINDS[kind as usize].id, at).send();
}
#[unsafe(no_mangle)]
pub extern "C" fn on_tower_placed() {
    let s = st();
    let Some((kind, at, _)) = s.coming else { return };
    if s.phase == Phase::Off || s.n == TEAM { return; }
    s.coming = None;
    let id = entity_id();
    s.team[s.n] = Member { id, kind, at, dust: 0, landed: at, ..NOBODY };
    s.n += 1;
    // (Close: the nearest bloon is the one that's about to touch someone.)
    let _ = entity::set(entity::tower(id), TARGET(), if KINDS[kind as usize].aim { 4.0 } else { 2.0 });
    team_changed();
}
fn entity_id() -> u64 { rtd6_mod::num(rtd6_mod::fields::id::EVENT_ID) as u64 }
fn team_changed() {
    let s = st();
    let mut ids = [0; TEAM];
    for (id, m) in ids.iter_mut().zip(&s.team[..s.n]) { *id = m.id; }
    cmd::swarm().towers(&ids[..s.n]).touch(1.0).speed(0.4).slowest(13.0).fastest(25.0).spacing(0.9).push(48.0).wrap(WRAP).send();
    hud::squad(&s.team, s.n);
}
fn note(words: &'static str) { if !words.is_empty() { st().note = words; st().note_until = st().ticks + 4 * FPS; } }

// ---- each step ----

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let s = st();
    if s.phase != Phase::Play { return; }
    s.ticks += 1;
    if let Some((kind, _, since)) = s.coming && s.ticks > since + 5 {
        // (This game doesn't have that one.)
        s.coming = None;
        if s.n == 0 { s.phase = Phase::Choose; hud::choose(); cmd::freeze(true).send(); return; }
        let _ = kind;
    }
    gone();
    if s.n == 0 { return; }
    walk_on();
    if s.ticks % 6 == 0 { aim(); }
    if s.ticks % 30 == 0 {
        abilities();
        // The bell has rung: that round is over, and the next one starts. (Nothing while one is on.)
        let mut bell = [0; 2];
        let n = Query::bloons().name(BELL).limit(2).run(&mut bell).unwrap_or(0).min(2);
        for r in &bell[..n] { cmd::damage_bloon(entity::id(*r), 1000).send(); }
        cmd::start_round().send();
    }
    waves();
    // Experience: a pop, a point.
    let popped = ctx::popped();
    s.xp += (popped - s.seen).max(0.0);
    s.seen = popped;
    while s.xp >= need(s.level) { s.xp -= need(s.level); s.level += 1; s.owed += 1; }
    crates();
    bars();
    if s.owed > 0 && s.coming.is_none() { s.owed -= 1; offer(); }
}

/// Members the game took away (into a Paragon, or by some ability).
fn gone() {
    let s = st();
    let before = s.n;
    let mut i = 0;
    while i < s.n {
        if entity::get(entity::tower(s.team[i].id), X()).is_some() { i += 1; continue; }
        s.team.copy_within(i + 1..s.n, i);
        s.n -= 1;
        s.team[s.n] = NOBODY;
    }
    if s.n != before {
        for i in s.n..before { remove_props(i); }
        if s.n > 0 { team_changed(); }
    }
}

const UP: u8 = 1;
const LEFT: u8 = 2;
const DOWN: u8 = 4;
const RIGHT: u8 = 8;
/// Which way the leader is told to go: at most 1 long.
fn told() -> [f64; 2] {
    let s = st();
    let k = s.held.iter().fold(0, |a, b| a | b);
    let axis = |a: u8, b: u8| (k & a != 0) as i32 as f64 - (k & b != 0) as i32 as f64;
    let mut v = [axis(RIGHT, LEFT), axis(UP, DOWN)];
    if v == [0.0; 2] && let Some(to) = s.toward && walk::len(to) > 9.0 { v = to; }
    let l = walk::len(v);
    if l > 1e-6 { [v[0] / l, v[1] / l] } else { v }
}
fn walk_on() {
    let s = st();
    let way = told();
    let slow = if matches!(KINDS[s.team[0].kind as usize].gait, Gait::Heavy) { 0.86 } else { 1.0 };
    for k in 0..2 { s.v[k] += (way[k] * SPEED * slow - s.v[k]) * 0.22; }
    let lead = s.team[0].at;
    let to = [lead[0] + s.v[0] / FPS as f64, lead[1] + s.v[1] / FPS as f64];
    step(0, to, way != [0.0; 2]);
    // The others keep their places around it, and catch up if they've fallen behind.
    let (lead, followers) = (s.team[0].at, s.n - 1);
    for i in 1..s.n {
        let (off, m) = (walk::place(i - 1, followers), &s.team[i]);
        let d = [lead[0] + off[0] - m.at[0], lead[1] + off[1] - m.at[1]];
        let l = walk::len(d);
        let go = l > if m.going { 1.2 } else { 5.0 };
        let v = if go { (3.2 * l).min(SPEED * 2.4).max(14.0).min(l * FPS as f64) / FPS as f64 / l.max(1e-6) } else { 0.0 };
        step(i, [m.at[0] + d[0] * v, m.at[1] + d[1] * v], go);
    }
}
/// Member `i` moves to `to`, as its kind does.
fn step(i: usize, to: [f64; 2], going: bool) {
    let m = &mut st().team[i];
    let to = walk::clear(to);
    let gait = KINDS[m.kind as usize].gait;
    let moved = (to[0] - m.at[0]).abs() + (to[1] - m.at[1]).abs() > 1e-4;
    m.going = going;
    m.at = to;
    if moved { cmd::move_tower(m.id, to).face(true).send(); }
    // (Whoever stops comes down first.)
    let airborne = m.hop > 0.0;
    if going || airborne {
        m.hop += if gait == Gait::Heavy { 1.7 } else { 2.5 + 0.12 * (i % 3) as f64 } / FPS as f64;
        if m.hop >= 1.0 { m.hop = if going { m.hop - 1.0 } else { 0.0 }; (m.dust, m.landed) = (0, to); }
    }
    let (up, tall) = if m.hop > 0.0 { walk::hop(m.hop) } else { (0.0, 1.0) };
    let look = match gait {
        Gait::Hop => (7.5 * up, tall),
        Gait::Heavy => (2.4 * up, 1.0 + (tall - 1.0) * 0.4),
        Gait::Glide => (0.0, 1.0),
        Gait::Cart => (5.4 + 0.7 * up, 1.0),
    };
    if m.hop > 0.0 || gait == Gait::Cart || (going || airborne) { Look::new().hop(look.0, look.1).seconds(0.05).show(entity::tower(m.id)); }
    if gait == Gait::Cart && (moved || m.dust == 0) { cmd::prop(CARTS[i], "mod:monkey-squad/cart", [to[0], 0.0, to[1]]).send(); }
    if matches!(gait, Gait::Hop | Gait::Heavy) && m.dust < 14 {
        // Its dust: out and gone in a quarter of a second.
        let t = m.dust as f64 / 13.0;
        cmd::prop(PUFFS[i], "mod:monkey-squad/puff", [m.landed[0], 1.0, m.landed[1]]).scale((1.1 + 1.1 * t) * (1.0 - t * t)).visible(m.dust < 13).send();
        m.dust += 1;
    }
}
const CARTS: [&str; TEAM] = ["cart0", "cart1", "cart2", "cart3", "cart4", "cart5"];
const PUFFS: [&str; TEAM] = ["puff0", "puff1", "puff2", "puff3", "puff4", "puff5"];
/// (Members move up when one goes: their props are theirs by place.)
fn remove_props(_: usize) {
    for id in CARTS { cmd::remove_prop(id).send(); }
    for m in &mut st().team { m.dust = 0; }
}

/// Mortars, Dartlings and Helis: at the bloons nearest the squad, a MOAB first.
fn aim() {
    let s = st();
    if !s.team[..s.n].iter().any(|m| KINDS[m.kind as usize].aim) { return; }
    let c = s.team[0].at;
    // (A row: which bloon, x, y.)
    let mut rows = [0.0; 3 * 48];
    let near = |tag: Option<&str>, rows: &mut [f64; 3 * 48]| {
        let q = Query::bloons().circle(c[0], c[1], 150.0).limit(48);
        let n = match tag { Some(t) => q.tag(t), None => q }.rows(&[BX(), BY()], rows).unwrap_or(0).min(48);
        rows[..3 * n].chunks_exact(3).map(|r| [r[1], r[2]]).min_by(|a, b| {
            let d = |p: &[f64; 2]| (p[0] - c[0]) * (p[0] - c[0]) + (p[1] - c[1]) * (p[1] - c[1]);
            d(a).total_cmp(&d(b))
        })
    };
    let Some(at) = near(Some("Moabs"), &mut rows).or_else(|| near(None, &mut rows)) else { return };
    for m in s.team[..s.n].iter().filter(|m| KINDS[m.kind as usize].aim) {
        let t = entity::tower(m.id);
        let _ = entity::set(t, TARGET(), 4.0);
        let _ = entity::set(t, POINT_X(), at[0]);
        let _ = entity::set(t, POINT_Y(), at[1]);
    }
}
/// Abilities go off by themselves when there's enough to use them on.
fn abilities() {
    let s = st();
    let c = s.team[0].at;
    let mut out = [0; 16];
    let crowd = Query::bloons().circle(c[0], c[1], 105.0).limit(16).run(&mut out).unwrap_or(0) >= 14;
    let moab = Query::bloons().circle(c[0], c[1], 130.0).tag("Moabs").limit(1).run(&mut out).unwrap_or(0) > 0;
    if crowd || moab { for m in &s.team[..s.n] { cmd::use_abilities(m.id).send(); } }
}

// ---- the bloons ----

fn send(b: Bloon, at: [f64; 2]) { cmd::spawn_at(b.name, at).camo(b.camo).regrow(b.regrow).fortified(b.fortified).send(); }
/// Somewhere just off the screen; a little more often ahead of the squad.
fn edge() -> [f64; 2] {
    let s = st();
    let c = s.team[0].at;
    let (w, h) = (SIDE[0], SIDE[1]);
    let spot = |t: f64| {
        let t = t * (2.0 * w + 2.0 * h) * 2.0;
        if t < 2.0 * w { [t - w, h] } else if t < 2.0 * w + 2.0 * h { [w, t - 2.0 * w - h] } else if t < 4.0 * w + 2.0 * h { [t - 3.0 * w - 2.0 * h, -h] } else { [-w, t - 4.0 * w - 3.0 * h] }
    };
    let (a, b) = (spot(chance()), spot(chance()));
    let ahead = |p: &[f64; 2]| p[0] * s.v[0] + p[1] * s.v[1];
    let p = if random() % 3 == 0 && ahead(&b) > ahead(&a) { b } else { a };
    [c[0] + p[0], c[1] + p[1]]
}
fn waves() {
    let s = st();
    let now = (ctx::round() as usize).min(WAVES.len() - 1);
    if now != s.wave {
        (s.wave, s.since, s.due, s.big_sent) = (now, 0, [0.0; 3], 0);
        note(WAVES[now].note);
    }
    s.since += 1;
    let wave = &WAVES[now];
    let room = ctx::bloon_count() < kinds::most(now);
    for (due, (bloon, a_minute)) in s.due.iter_mut().zip(wave.stream) {
        // (Fewer in a round's first seconds, more later on.)
        *due += *a_minute as f64 / (60 * FPS) as f64 * (0.6 + 0.8 * (s.since as f64 / (45 * FPS) as f64).min(1.0));
        if *due >= 1.0 {
            *due = if room { *due - 1.0 } else { 1.0 };
            if room { send(*bloon, edge()); }
        }
    }
    if let Some((bloon, n)) = wave.ring && s.since == 8 * FPS {
        let c = s.team[0].at;
        let from = chance();
        for i in 0..n {
            let a = (from + i as f64 / n as f64) * 2.0 * core::f64::consts::PI;
            send(bloon, [c[0] + 196.0 * walk::cos(a), c[1] + 196.0 * walk::sin(a)]);
        }
    }
    if let Some((bloon, n)) = wave.big && s.big_sent < n && s.since >= (6 + s.big_sent as u32 * 28 / n as u32) * FPS {
        s.big_sent += 1;
        send(bloon, edge());
    }
}
/// What one costs that gets to the squad: the cube root of what it costs at a track's end (a Ceramic 4, a MOAB 8), 10 at most.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let s = st();
    if s.phase == Phase::Off { return; }
    // (A moment's mercy after each, or a crowd would be the end at once.)
    if s.ticks < s.mercy { decide::lives(0.0); return; }
    s.mercy = s.ticks + 24;
    let whole = events::lives();
    decide::lives((2..=10).take_while(|n| (n * n * n) as f64 <= whole).last().unwrap_or(1) as f64);
}
/// A MOAB leaves a crate: another card, if someone walks over it.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    let s = st();
    if s.phase == Phase::Off || events::reason() != events::POPPED { return; }
    let mut name = [0u8; 48];
    let Some(name) = event_text(rtd6_mod::fields::id::EVENT_BLOON, &mut name) else { return };
    let extra = if name.starts_with("Moab") { 20.0 } else if name.starts_with("monkey-squad-bfb") { 60.0 } else { return };
    s.xp += extra;
    let at = [rtd6_mod::event::x(), rtd6_mod::event::y()];
    if let Some(i) = s.crates.iter().position(Option::is_none) { s.crates[i] = Some(walk::clear(at)); }
}
const CRATE: [&str; CRATES] = ["crate0", "crate1", "crate2", "crate3", "crate4", "crate5", "crate6", "crate7"];
fn crates() {
    let s = st();
    for i in 0..CRATES {
        let Some(at) = s.crates[i] else { continue };
        if s.team[..s.n].iter().any(|m| walk::len([m.at[0] - at[0], m.at[1] - at[1]]) < 15.0) {
            s.crates[i] = None;
            s.owed += 1;
            cmd::remove_prop(CRATE[i]).send();
        } else {
            let t = s.ticks as f64 / FPS as f64 * 2.6 + i as f64;
            cmd::prop(CRATE[i], "mod:monkey-squad/crate", [at[0], 1.4 + 1.2 * walk::sin(t), at[1]]).rot(8.0 * walk::sin(t * 0.6)).send();
        }
    }
}

// ---- the cards ----

fn reroll_cost() -> f64 { 150.0 + 100.0 * st().rerolls as f64 }
fn offer() {
    let s = st();
    // (A level is a breather too.)
    if ctx::lives() < s.lives { cmd::lives((ctx::lives() + 3.0).min(s.lives)).send(); }
    s.cards = cards::deal(&s.team, s.n, ctx::lives());
    // (Everyone has everything: nothing worth stopping the game for.)
    if !s.cards.iter().any(|c| matches!(c, Card::Join(_) | Card::Up { .. } | Card::Paragon { .. })) {
        if ctx::lives() < s.lives { cmd::lives((ctx::lives() + 12.0).min(s.lives)).send(); }
        note("Nothing left to learn: a breather instead");
        return;
    }
    s.phase = Phase::Cards;
    show_cards();
    cmd::freeze(true).send();
}
fn show_cards() {
    let s = st();
    let title = rtd6_mod::text::<24>(format_args!("Level {}!", s.level - s.owed.min(s.level - 1)));
    hud::cards(&s.cards, &s.team, title.as_str(), reroll_cost(), ctx::cash() >= reroll_cost());
}
fn take(i: usize) {
    let s = st();
    if s.phase != Phase::Cards || i >= CARDS { return; }
    stir(i as u64 + s.ticks as u64);
    match s.cards[i] {
        Card::Join(kind) => {
            let (lead, off) = (s.team[0].at, walk::place(s.n - 1, s.n));
            join(kind, walk::clear([lead[0] + off[0], lead[1] + off[1]]));
        }
        Card::Up { who, path, .. } | Card::Paragon { who, path } => {
            let m = s.team[who as usize];
            if let Some(cost) = helpers::next_upgrade(m.id as f64, path as u32) {
                cmd::cash(cost).send();
                // (A Super Monkey's temple takes in every tower near it: it's bought out of their reach.)
                let temple = KINDS[m.kind as usize].id == "SuperMonkey" && path == 0;
                if temple { cmd::move_tower(m.id, [m.at[0], m.at[1] + 900.0]).send(); }
                cmd::upgrade_tower(m.id, path).send();
                if temple { cmd::move_tower(m.id, m.at).send(); }
            }
        }
        Card::Lives(n) => { cmd::lives(ctx::lives() + n as f64).send(); }
        Card::Cash(n) => { cmd::cash(n as f64).send(); }
        Card::None => {}
    }
    s.phase = Phase::Play;
    hud::close("cards");
    cmd::freeze(false).send();
}
#[unsafe(no_mangle)]
pub extern "C" fn card_0() { take(0); }
#[unsafe(no_mangle)]
pub extern "C" fn card_1() { take(1); }
#[unsafe(no_mangle)]
pub extern "C" fn card_2() { take(2); }
#[unsafe(no_mangle)]
pub extern "C" fn reroll() {
    let s = st();
    if s.phase != Phase::Cards || ctx::cash() < reroll_cost() { return; }
    cmd::cash(-reroll_cost()).send();
    s.rerolls += 1;
    let old = s.cards;
    s.cards = cards::deal(&s.team, s.n, ctx::lives());
    if s.cards == old { s.cards = cards::deal(&s.team, s.n, ctx::lives()); }
    // (The cash goes when this returns: what's left is this.)
    let title = rtd6_mod::text::<24>(format_args!("Level {}!", s.level - s.owed.min(s.level - 1)));
    hud::cards(&s.cards, &s.team, title.as_str(), reroll_cost(), ctx::cash() - (reroll_cost() - 100.0) >= reroll_cost());
}
#[unsafe(no_mangle)]
pub extern "C" fn on_tower_upgraded() {
    let s = st();
    if s.phase == Phase::Off { return; }
    let id = entity_id();
    let Some(m) = s.team[..s.n].iter_mut().find(|m| m.id == id) else { return };
    m.tiers = events::tiers();
    m.paragon = events::paragon();
    (m.dust, m.landed) = (0, m.at);
    hud::squad(&s.team, s.n);
}

// ---- the players ----

#[unsafe(no_mangle)]
pub extern "C" fn on_key() {
    let s = st();
    if s.phase == Phase::Off || input::action() == input::REPEAT { return; }
    let down = input::action() == input::DOWN;
    let bit = match input::key() {
        input::KEY_W | input::KEY_UP => UP, input::KEY_A | input::KEY_LEFT => LEFT,
        input::KEY_S | input::KEY_DOWN => DOWN, input::KEY_D | input::KEY_RIGHT => RIGHT, _ => 0,
    };
    let held = &mut s.held[input::player() as usize % 4];
    if bit != 0 { if down { *held |= bit; } else { *held &= !bit; } }
    if s.phase == Phase::Choose { stir(input::key() as u64 + 1000 * down as u64); }
    if !down { return; }
    match input::key() { input::KEY_1 => take(0), input::KEY_2 => take(1), input::KEY_3 => take(2), input::KEY_R => reroll(), _ => {} }
}
/// The right button held: the leader goes after the pointer.
#[unsafe(no_mangle)]
pub extern "C" fn on_mouse() {
    let s = st();
    if s.phase == Phase::Off { return; }
    if s.phase == Phase::Choose { stir(input::screen_x().to_bits() ^ input::screen_y().to_bits().rotate_left(17)); }
    if s.n == 0 { return; }
    let off = [input::mouse_x() - s.team[0].at[0], input::mouse_y() - s.team[0].at[1]];
    let right = input::button() == Some(input::RIGHT);
    match input::action() {
        input::DOWN if right && input::over_map() => s.toward = Some(off),
        input::UP if right => s.toward = None,
        input::MOVE if s.toward.is_some() && input::over_map() => s.toward = Some(off),
        _ => {}
    }
}
/// The squad comes from the cards alone.
#[unsafe(no_mangle)]
pub extern "C" fn before_place() {
    if st().phase == Phase::Off { return; }
    note("New monkeys come with the cards");
    decide::cancel();
}
#[unsafe(no_mangle)]
pub extern "C" fn before_upgrade() { if st().phase != Phase::Off { decide::cancel(); } }
#[unsafe(no_mangle)]
pub extern "C" fn before_sell() { if st().phase != Phase::Off { decide::cancel(); } }

/// The bars, when something in them has changed: at most six times a second.
fn bars() {
    let s = st();
    if s.ticks % 10 != 0 { return; }
    let fill = s.xp / need(s.level);
    let talking = s.ticks < s.note_until;
    let now = ((fill * 150.0) as u32 + 1000 * s.level, s.ticks / FPS, talking as u32, s.wave);
    if now != s.shown {
        s.shown = now;
        hud::top(s.level, fill, s.ticks / FPS, s.wave.min(WAVES.len() - 1), WAVES.len(), if talking { s.note } else { "" });
    }
    if s.wave == WAVES.len() - 1 && s.ticks % 20 == 0 {
        let mut row = [0.0; 2];
        let there = Query::bloons().name(BOSS).limit(1).rows(&[HP()], &mut row).unwrap_or(0) > 0;
        if there { hud::boss(row[1]); s.boss = true; } else if s.boss { hud::close("boss"); s.boss = false; }
    }
}

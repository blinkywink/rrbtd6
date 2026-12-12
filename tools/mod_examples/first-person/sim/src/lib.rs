//! First Person's sim module (lockstep, hashed): the game state of the Minecraft-style mod.
//!
//! - **Players**: feet at (x, y, z), moved only by the move messages their presentation module
//!   sends (`on_message`, untrusted: malformed, old or repeated ones are ignored, and the ticks a
//!   player may walk are capped by a budget the sim refills each step). The same `step` the
//!   presentation module predicts with (`first_person_shared`), so confirming never moves the eye.
//!   One body (prop `player_N`) per co-op player who plays.
//! - **Blocks**: a grid of props (`assets/block_<name>`, made by blocks/make.py), placed with a
//!   right click and mined with the left or middle button (the clicks are the sim's input events:
//!   a presentation module cannot see them), against the player's cash.
//! - **Road spikes**: a block on the ground pops a layer off each bloon (not lead) that passes
//!   through it, up to its value in bloons, cracking as it goes; then it breaks. Mining a block
//!   gives back what is left of it.
//! - **Camera**: the sim sends each playing co-op player's camera (field of view, near plane,
//!   look mode), the fallback; each machine's presentation module moves the eye to its own
//!   predicted position every frame, shows the hotbar and the glass shader's view, and locks the
//!   pointer.
//!
//! Every step it publishes the world (`shared`: the players and the grid) and tells a
//! presentation module what its player's click did (`to_present`).
#![no_std]
use first_person_shared::{self as fp, Body, Header, Segment, GRID_AT, GRID_BYTES, GW, GH, MAX_SEGMENTS, PLAYERS, PUBLISHED, VALUE};
use rtd6_mod::{camera::Camera, cmd, ctx, entity, fields::projectile_ref, input, players, present, projectile, text};

/// Walking ticks banked at most (a co-op sim stalls while the local clock goes on: the bank covers
/// that), and what a player starts with.
const BANK: f64 = 120.0;
// The mod's id in a prop's asset path ("mod:<id>/<model>"): the Rhai twin (tools/mod_examples/first-person-rhai)
// builds this same module with `--features twin`, and has its own copy of the models under its own id.
#[cfg(not(feature = "twin"))]
macro_rules! asset { ($model:literal) => { concat!("mod:first-person/", $model) }; }
#[cfg(feature = "twin")]
macro_rules! asset { ($model:literal) => { concat!("mod:first-person-rhai/", $model) }; }
const ASSETS: [&str; 8] = [asset!("block_grass"), asset!("block_dirt"), asset!("block_stone"), asset!("block_planks"),
    asset!("block_log"), asset!("block_brick"), asset!("block_glass"), asset!("block_gold")];
const CRACKS: [&str; 2] = [asset!("crack_1"), asset!("crack_2")];
const BODIES: [&str; 4] = [asset!("player_0"), asset!("player_1"), asset!("player_2"), asset!("player_3")];

#[derive(Clone, Copy)]
struct Player {
    body: Body,
    /// Degrees (the camera's), from the last segment applied.
    yaw: f64, pitch: f64,
    seq: u32,
    /// Walking ticks left to spend.
    budget: f64,
    mode: u8,
    slot: u8,
    /// Their presentation module has sent a move (the body shows, clicks count).
    active: bool,
    /// The camera next snaps to the look (the start, and back from a mode).
    snap: bool,
    /// Where their model was last put (x, y, z, yaw).
    shown: [f64; 4],
}
const PLAYER: Player = Player { body: Body { x: 0.0, y: 0.0, z: 0.0, vy: 0.0, ground: true }, yaw: 0.0, pitch: fp::START_PITCH, seq: 0, budget: 60.0, mode: 0,
    slot: 0, active: false, snap: true, shown: [1e9; 4] };
struct State {
    /// The published world: the players, then the grid (`first_person_shared`).
    world: [u8; PUBLISHED],
    /// Per column: its ground block's road spikes (a projectile reference, 0 none) and the crack
    /// stage drawn on it (0 none).
    spikes: [i64; GW * GH],
    cracks: [u8; GW * GH],
    /// Props in use (blocks and cracks; the bodies have their own four).
    props: u32,
    players: [Player; PLAYERS],
    started: bool,
    dirty: bool,
}
static mut STATE: State = State { world: [0; PUBLISHED], spikes: [0; GW * GH], cracks: [0; GW * GH], props: 0, players: [PLAYER; PLAYERS], started: false, dirty: true };
fn state() -> &'static mut State {
    // SAFETY: a Wasm script is single threaded and hooks don't re-enter.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}
fn grid(s: &State) -> &[u8] { &s.world[GRID_AT..GRID_AT + GRID_BYTES] }
fn grid_mut(s: &mut State) -> &mut [u8] { &mut s.world[GRID_AT..GRID_AT + GRID_BYTES] }

/// Tells player `p`'s presentation module something (every machine gets it; it checks the player).
fn tell(kind: u8, p: usize, code: u8) { present::to_present(&[kind, p as u8, code]); }

// ---- blocks -----------------------------------------------------------------------------------

/// Puts a block of type `t` in a cell, or takes it out; false if there is no room for another prop.
fn set_block(s: &mut State, c: usize, r: usize, l: i32, block: Option<u8>) -> bool {
    let i = r * GW + c;
    let had = fp::mask(grid(s), i) & (1 << l) != 0;
    match block {
        Some(t) => {
            if !had && s.props >= fp::PROP_BUDGET { return false; }
            if !had { s.props += 1; present::to_present(&[fp::TO_BLOCK, 1, c as u8, r as u8, l as u8]); }
            fp::put(grid_mut(s), i, l, Some(t));
            if l == 0 && !had {
                // Spikes that stay till they're used up (power spikes would expire).
                let (x, z) = fp::center(c, r);
                let spike = projectile::spawn("spikes", x, z, 0.0);
                if spike != 0 {
                    projectile_ref::set_remaining(spike, 1.0e6);
                    projectile_ref::set_pierce(spike, VALUE[t as usize]);
                }
                s.spikes[i] = spike;
                fp::set_left(grid_mut(s), i, VALUE[t as usize] as u8);
            }
            let (x, z) = fp::center(c, r);
            let id = text::<24>(format_args!("b{c}_{r}_{l}"));
            // (rot 90: a prop's rot is a map heading, so 90 leaves the model unturned and its normals as
            // made: the gold shine needs them. Whole numbers: they are the cheapest to send.)
            cmd::prop(id.as_str(), ASSETS[t as usize], [x as i64 as f64, (l * 8) as f64, z as i64 as f64]).rot(90.0).send();
        }
        None => {
            if !had { return true; }
            s.props -= 1;
            present::to_present(&[fp::TO_BLOCK, 0, c as u8, r as u8, l as u8]);
            fp::put(grid_mut(s), i, l, None);
            if l == 0 {
                // Its spikes go with it.
                if s.spikes[i] != 0 { entity::set(s.spikes[i], rtd6_mod::fields::id::PROJECTILE_REMAINING, 0.0); }
                s.spikes[i] = 0;
                fp::set_left(grid_mut(s), i, 0);
                show_crack(s, c, r, 0);
            }
            cmd::remove_prop(text::<24>(format_args!("b{c}_{r}_{l}")).as_str()).send();
        }
    }
    s.dirty = true;
    true
}
/// A crack overlay on column (c, r)'s ground block (assets/crack_<stage>: a slightly bigger cube,
/// clear but for its cracks); stage 0 takes it off. (Skipped when the props are used up.)
fn show_crack(s: &mut State, c: usize, r: usize, stage: u8) {
    let i = r * GW + c;
    let id = text::<24>(format_args!("k{c}_{r}"));
    if stage == 0 {
        if s.cracks[i] != 0 { s.props -= 1; s.cracks[i] = 0; cmd::remove_prop(id.as_str()).send(); }
        return;
    }
    if s.cracks[i] == 0 {
        if s.props >= fp::PROP_BUDGET { return; }
        s.props += 1;
    }
    s.cracks[i] = stage;
    let (x, z) = fp::center(c, r);
    cmd::prop(id.as_str(), CRACKS[stage as usize - 1], [x as i64 as f64, 0.0, z as i64 as f64]).rot(90.0).scale(1.01).send();
}
/// Road spikes: each ground block's crack stage follows its spikes' pierce left; when they're used
/// up (gone), the block breaks.
fn spikes(s: &mut State) {
    for i in 0..GW * GH {
        let spike = s.spikes[i];
        if spike == 0 || fp::mask(grid(s), i) & 1 == 0 { continue; }
        let (c, r) = (i % GW, i / GW);
        // (Gone: no id. A spike made this tick has an id but no pierce yet.)
        if projectile_ref::id(spike).is_none() { set_block(s, c, r, 0, None); continue; }
        if let Some(left) = projectile_ref::pierce(spike) {
            let total = VALUE[fp::block_type(grid(s), i, 0) as usize];
            let st = fp::stage((total - left).max(0.0), total);
            if st != s.cracks[i] { show_crack(s, c, r, st); }
            let l8 = left.clamp(0.0, 255.0) as u8;
            if l8 != fp::left(grid(s), i) { fp::set_left(grid_mut(s), i, l8); s.dirty = true; }
        }
    }
}

// ---- hands ------------------------------------------------------------------------------------

fn place(s: &mut State, p: usize, yaw: f64, pitch: f64) {
    let item = s.players[p].slot as usize;
    let Some((c, r, lv)) = fp::place_target(grid(s), &s.players[p].body, yaw, pitch) else { return tell(fp::TO_FEEDBACK, p, fp::NO_TARGET) };
    if fp::solid(grid(s), c, r, lv) { return; }
    // Not inside a player.
    let inside = s.players.iter().filter(|m| m.active).any(|m| fp::blocked(grid(s), m.body.x, m.body.y, m.body.z, Some((c, r, lv))));
    if inside { return tell(fp::TO_FEEDBACK, p, fp::NO_ROOM); }
    // The cost comes from the placing player (`ctx::cash` and `cash` are theirs in co-op).
    let cost = VALUE[item];
    if ctx::cash() < cost { return tell(fp::TO_FEEDBACK, p, fp::NO_CASH); }
    if set_block(s, c, r, lv, Some(item as u8)) { cmd::cash(-cost).send(); } else { tell(fp::TO_FEEDBACK, p, fp::NO_PROPS); }
}
/// Player `p` mines the block they look at and gets back what's left of its value: all of it
/// above the ground, the pops its spikes have left on the ground (so used spikes aren't refunded).
fn mine(s: &mut State, p: usize, yaw: f64, pitch: f64) {
    let Some(((c, r, lv), _)) = fp::sight(grid(s), &s.players[p].body, yaw, pitch).block else { return tell(fp::TO_FEEDBACK, p, fp::NO_TARGET) };
    let i = r * GW + c;
    let value = VALUE[fp::block_type(grid(s), i, lv) as usize];
    let left = if lv == 0 && s.spikes[i] != 0 {
        // (Spikes made this tick have no pierce to read yet: all of it.)
        projectile_ref::pierce(s.spikes[i]).map_or(value, |v| fp::floor(v.clamp(0.0, value)))
    } else { value };
    set_block(s, c, r, lv, None);
    if left > 0.0 { cmd::cash(left).send(); }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_mouse() {
    let s = state();
    let p = input::player() as usize;
    if p >= PLAYERS || !s.players[p].active { return; }
    match (input::action(), input::button()) {
        (input::DOWN, Some(b)) if s.players[p].mode == 0 => {
            // Take the pointer again (Escape frees it); clicks land on the crosshair. (Freed with
            // E, clicks are the game's until E.) This event's look: the player's input up to the
            // click; before they have one, their last walk's.
            tell(fp::TO_RELOCK, p, 0);
            let (yaw, pitch) = (input::look_yaw(), input::look_pitch());
            let (yaw, pitch) = if yaw != 0.0 || pitch != 0.0 { (yaw, pitch) } else { (s.players[p].yaw, s.players[p].pitch) };
            match b { input::RIGHT => place(s, p, yaw, pitch), input::LEFT | input::MIDDLE => mine(s, p, yaw, pitch), _ => {} }
        }
        (input::WHEEL, _) if s.players[p].mode & fp::STOCK == 0 => {
            let (w, slot) = (input::wheel_y(), s.players[p].slot as usize);
            if w > 0.0 { s.players[p].slot = ((slot + fp::SLOTS - 1) % fp::SLOTS) as u8; s.dirty = true; }
            else if w < 0.0 { s.players[p].slot = ((slot + 1) % fp::SLOTS) as u8; s.dirty = true; }
        }
        _ => {}
    }
}

// ---- the presentation module's messages -------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn on_message() {
    let mut buf = [0u8; fp::MESSAGE];
    let Some(n) = present::message(&mut buf) else { return };
    let p = input::player() as usize;
    if n > buf.len() || p >= PLAYERS { return; }
    let mut segments = [Segment::default(); MAX_SEGMENTS];
    let Some((Header { seq, mode, pick }, count)) = fp::decode(&buf[..n], &mut segments) else { return };
    let s = state();
    let m = &mut s.players[p];
    // (Old or repeated: ignored. A rejoined presentation module continues after `seq`.)
    if seq <= m.seq { return; }
    if !m.active { m.active = true; m.snap = true; }
    if mode != m.mode { m.mode = mode; m.snap = true; }
    if pick > 0 { m.slot = pick - 1; }
    for seg in &segments[..count] {
        let ticks = fp::floor(m.budget.min(seg.ticks as f64)) as u32;
        m.budget -= ticks as f64;
        let held = if m.mode & fp::STOCK != 0 { 0 } else { seg.held };
        for _ in 0..ticks { fp::step(&s.world[GRID_AT..GRID_AT + GRID_BYTES], &mut m.body, held, seg.yaw as f64); }
        (m.yaw, m.pitch) = (seg.yaw as f64, seg.pitch as f64);
    }
    m.seq = seq;
    s.dirty = true;
}

// ---- each tick --------------------------------------------------------------------------------

/// Puts player `p`'s model (`assets/player_<p>`, made by player/make.py) where they stand, facing
/// where they look, if it moved. (A prop's `rot` is a map heading: degrees from +x toward +z, so
/// yaw (from +z toward +x) is 90 - rot.)
fn show_body(m: &mut Player, p: usize) {
    let now = [m.body.x, m.body.y, m.body.z, m.yaw];
    if (0..4).all(|k| (now[k] - m.shown[k]).abs() < 0.01) { return; }
    m.shown = now;
    cmd::prop(text::<16>(format_args!("player{p}")).as_str(), BODIES[p], [m.body.x, m.body.y, m.body.z]).rot(90.0 - m.yaw).send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let s = state();
    if !s.started {
        s.started = true;
        for (p, m) in s.players.iter_mut().enumerate() { m.body = fp::start(p); }
    }
    spikes(s);
    for p in 0..PLAYERS {
        let m = &mut s.players[p];
        m.budget = (m.budget + 1.0).min(BANK);
        if !m.active { continue; }
        show_body(m, p);
        // The camera (a fallback and the view's settings): in the game's own view (F) there is none.
        if m.mode & fp::STOCK == 0 {
            let mut c = Camera::new([m.body.x, m.body.y + fp::EYE, m.body.z]).fov(fp::FOV).near(fp::NEAR).player(p as u32)
                // (No blending between ticks: the eye stays with the body, which is drawn where it is
                // this tick; blended, the eye trails and the body walks into view.)
                .blend_ticks(0);
            // E holds the view still: the pointer is free, so the mouse must not turn it.
            if m.snap || m.mode & fp::FREE != 0 { c = c.yaw(m.yaw).pitch(m.pitch); }
            if m.mode & fp::FREE == 0 { c = c.look(fp::SENSITIVITY, -89.0, 89.0); }
            m.snap = false;
            c.send();
        }
        // Their record in the published world.
        let r = fp::Rec { body: m.body, yaw: m.yaw as f32, pitch: m.pitch as f32, seq: m.seq,
            cash: players::cash_of(p as u8).unwrap_or(0.0) as f32, mode: m.mode, slot: m.slot, active: true };
        let at = p * fp::PLAYER_BYTES;
        let mut mine = [0u8; fp::PLAYER_BYTES];
        fp::set_rec(&mut mine, 0, &r);
        if s.world[at..at + fp::PLAYER_BYTES] != mine { s.world[at..at + fp::PLAYER_BYTES].copy_from_slice(&mine); s.dirty = true; }
    }
    if s.dirty {
        s.dirty = false;
        let blocks = fp::count(grid(s)) as u16;
        s.world[fp::COUNTS_AT..fp::COUNTS_AT + 2].copy_from_slice(&blocks.to_le_bytes());
        present::publish(&s.world);
    }
}

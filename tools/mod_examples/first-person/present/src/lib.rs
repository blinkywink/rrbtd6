//! First Person's presentation module (this machine only, every rendered frame, never hashed).
//! Everything that does not change the game:
//!
//! - **The walk**: each frame's keys and look become ticks of the same keys (segments), sent to the
//!   sim module as `move` messages about every 4 ticks. The eye is the body this module steps
//!   itself with the sim's own `step` (`first_person_shared`), so walking starts at once, whatever
//!   the input delay; when the sim has applied a message, the body the sim reached must be the one
//!   this module had after it. If not (a block changed under it, the sim cut a flood), the eye is
//!   rebuilt from the confirmed body by replaying the messages the sim has not applied.
//! - **The view**: `eye` moves the sim module's look-mode camera to the predicted body; E frees the
//!   pointer (the view holds still, for the game's shop), F switches to the game's own camera; the
//!   pointer is locked here.
//! - **Screen text**: the hotbar, the crosshair, what it is on (cost, spikes left, the refund) and
//!   why a click did nothing.
//! - **Selection outline and break / place effects** (presentation calls `prop` and `spawn_effect`,
//!   this machine only): the block the crosshair is on gets a white frame (a prop `sel`, the model
//!   `assets/select`), and a block the sim places or takes out (its `TO_BLOCK` message, which
//!   every machine gets) plays a dust or crate-break effect where it was. Cosmetic: the sim's
//!   props are the blocks themselves.
//! - **The bodies** (props `player0`..`player3`, `assets/player_N`, this machine only): the other players',
//!   from the world the sim published, and this player's own only in the game's own camera (F). In first
//!   person the eye walks ahead of the sim, so a body the sim drew at the confirmed place would sit in
//!   front of the eye when walking backward, filling the view.
//! - **Shader**: the glass shader's `Look` uniform is this machine's own view, so gold shines right
//!   for every player.
#![no_std]
use first_person_shared::{self as fp, Body, Header, Segment, EYE, MAX_SEGMENTS, MAX_SEGMENT_TICKS, PLAYERS, PUBLISHED};
use rtd6_mod::{input, present::frame, shader, text};

/// Messages sent and not yet confirmed, oldest first (the newest the sim has applied stays as the
/// check), and the walking ticks the module may be ahead of the sim by.
const PENDING: usize = 48;
const MAX_AHEAD_TICKS: u32 = 90;
/// A message goes about every this many ticks (15 a second), at most.
const SEND_TICKS: u32 = 4;
const FEEDBACK_SECONDS: f64 = 1.5;
/// The selection frame (a bit larger than a block; `y` is lowered by half the growth) and the
/// native particle effects of a placed and a mined block (names in the game's effects).
const SELECT: &str = "mod:first-person/select";
const SELECT_SCALE: f64 = 1.04;
const BODIES: [&str; PLAYERS] = ["mod:first-person/player_0", "mod:first-person/player_1", "mod:first-person/player_2", "mod:first-person/player_3"];
const BODY_NAMES: [&str; PLAYERS] = ["player0", "player1", "player2", "player3"];
const PLACE_FX: &str = "DustPlacement";
const BREAK_FX: &str = "CrateBreak";

#[derive(Clone, Copy)]
struct Sent { seq: u32, segments: [Segment; MAX_SEGMENTS], n: usize, ticks: u32, after: Body }
const NONE: Sent = Sent { seq: 0, segments: [Segment { ticks: 0, held: 0, yaw: 0.0, pitch: 0.0 }; MAX_SEGMENTS], n: 0, ticks: 0, after: Body { x: 0.0, y: 0.0, z: 0.0, vy: 0.0, ground: true } };
struct State {
    started: bool,
    body: Body,
    yaw: f64, pitch: f64,
    next: u32,
    log: [Sent; PENDING],
    log_len: usize,
    unsent: [Segment; MAX_SEGMENTS],
    unsent_n: usize,
    unsent_ticks: u32,
    /// Ticks owed (fractions of a tick carry to the next frame).
    acc: f64,
    mode: u8,
    /// A mode change or a hotbar pick the next message must carry.
    announce: bool,
    pick: u8,
    /// The slot a pick chose, shown until the sim confirms it (the seq of the message that
    /// carried it; `u32::MAX` while it has not gone).
    want: Option<(u8, u32)>,
    keys: u16,
    feedback: (u8, f64),
    /// The block the selection frame is on.
    outline: Option<(usize, usize, i32)>,
    /// Each body prop as last sent (x, y, z, yaw), and whether it is shown.
    shown: [[f64; 4]; PLAYERS],
    shown_on: [bool; PLAYERS],
}
static mut STATE: State = State { started: false, body: NONE.after, yaw: 0.0, pitch: fp::START_PITCH, next: 1, log: [NONE; PENDING], log_len: 0,
    unsent: [Segment { ticks: 0, held: 0, yaw: 0.0, pitch: 0.0 }; MAX_SEGMENTS], unsent_n: 0, unsent_ticks: 0, acc: 0.0, mode: 0, announce: false, pick: 0,
    want: None, keys: 0, feedback: (0, 0.0), outline: None, shown: [[0.0; 4]; PLAYERS], shown_on: [false; PLAYERS] };

const E: u16 = 1;
const F: u16 = 2;

fn same(a: &Body, b: &Body) -> bool {
    a.ground == b.ground && (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6 && (a.vy - b.vy).abs() < 1e-6
}
/// The keys held now, as a segment's bits.
fn held() -> u8 {
    let key = |k: u32, bit: u8| if frame::key_held(k) { bit } else { 0 };
    key(input::KEY_W, fp::W) | key(input::KEY_A, fp::A) | key(input::KEY_S, fp::S) | key(input::KEY_D, fp::D) | key(input::KEY_SPACE, fp::JUMP_KEY)
        | key(input::KEY_LEFT_CTRL, fp::SPRINT_KEY) | key(input::KEY_RIGHT_CTRL, fp::SPRINT_KEY)
}
/// The keys pressed this frame (E, F and 1-8 as bits).
fn pressed(st: &mut State) -> u16 {
    let mut now = 0u16;
    if frame::key_held(input::KEY_E) { now |= E; }
    if frame::key_held(input::KEY_F) { now |= F; }
    for i in 0..8u32 { if frame::key_held(input::KEY_1 + i) { now |= 1 << (2 + i); } }
    let down = now & !st.keys;
    st.keys = now;
    down
}
fn replay(grid: &[u8], body: &mut Body, segments: &[Segment]) {
    for s in segments { for _ in 0..s.ticks { fp::step(grid, body, s.held, s.yaw as f64); } }
}
/// Sends the unsent walk (and a pending mode or pick); false if the batch is full (tried again next frame).
fn flush(st: &mut State) -> bool {
    if st.log_len >= PENDING { return false; }
    let mut msg = [0u8; fp::MESSAGE];
    let n = fp::encode(Header { seq: st.next, mode: st.mode, pick: st.pick }, &st.unsent[..st.unsent_n], &mut msg);
    if frame::send(&msg[..n]) != frame::OK { return false; }
    st.log[st.log_len] = Sent { seq: st.next, segments: st.unsent, n: st.unsent_n, ticks: st.unsent_ticks, after: st.body };
    st.log_len += 1;
    if let Some((slot, u32::MAX)) = st.want { st.want = Some((slot, st.next)); }
    st.next += 1;
    (st.unsent_n, st.unsent_ticks, st.pick, st.announce) = (0, 0, 0, false);
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(dt: f64) {
    // SAFETY: a Wasm module runs one call at a time.
    let st = unsafe { &mut *core::ptr::addr_of_mut!(STATE) };
    let Some(world) = frame::published_bytes() else { return };
    if world.len() != PUBLISHED { return; }
    let slot = frame::slot() as usize % PLAYERS;
    let (rec, grid) = (fp::rec(world, slot), fp::grid(world));
    let now = frame::time();

    if !st.started {
        // (The first frame, or a rejoin: continue where the sim has this player.)
        st.started = true;
        st.body = if rec.active { rec.body } else { fp::start(slot) };
        (st.yaw, st.pitch) = if rec.active { (rec.yaw as f64, rec.pitch as f64) } else { (0.0, fp::START_PITCH) };
        st.next = rec.seq + 1;
        st.mode = rec.mode;
        frame::pointer_lock(st.mode == 0);
    }

    // What the sim tells this player: a click took the pointer back; why a click did nothing.
    for m in frame::messages() {
        if m.len() == 5 && m[0] == fp::TO_BLOCK { block_effect(m); continue; }
        if m.len() < 3 || m[1] as usize != slot { continue; }
        match m[0] {
            fp::TO_RELOCK if st.mode == 0 => { frame::pointer_lock(true); }
            fp::TO_FEEDBACK => st.feedback = (m[2], now + FEEDBACK_SECONDS),
            _ => {}
        }
    }

    // The messages the sim has applied leave the log; its body must be the one expected after the last.
    if rec.active {
        let keep = st.log[..st.log_len].iter().position(|e| e.seq >= rec.seq).unwrap_or(st.log_len);
        st.log.copy_within(keep..st.log_len, 0);
        st.log_len -= keep;
        if st.log_len > 0 && st.log[0].seq == rec.seq && !same(&st.log[0].after, &rec.body) {
            let mut b = rec.body;
            for k in 1..st.log_len {
                replay(grid, &mut b, &st.log[k].segments[..st.log[k].n]);
                st.log[k].after = b;
            }
            replay(grid, &mut b, &st.unsent[..st.unsent_n]);
            st.log[0].after = rec.body;
            st.body = b;
        }
        if st.want.is_some_and(|(_, seq)| seq != u32::MAX && rec.seq >= seq) { st.want = None; }
    }

    // E frees the pointer for the game's shop (the view holds still); F is the game's own camera.
    let down = pressed(st);
    if down & E != 0 && st.mode & fp::STOCK == 0 {
        st.mode ^= fp::FREE;
        st.announce = true;
        frame::pointer_lock(st.mode == 0);
    }
    if down & F != 0 {
        st.mode = if st.mode & fp::STOCK != 0 { 0 } else { fp::STOCK };
        st.announce = true;
        frame::pointer_lock(st.mode == 0);
    }
    for i in 0..8u8 { if down & (1 << (2 + i)) != 0 && st.mode & fp::STOCK == 0 { st.pick = i + 1; st.want = Some((i, u32::MAX)); st.announce = true; } }

    // This frame's walk: whole ticks of the keys held and the look now (the look is the view's own).
    let look = if st.mode & fp::STOCK == 0 { frame::look() } else { None };
    if let Some((y, p)) = look { (st.yaw, st.pitch) = (y, p.clamp(-89.0, 89.0)); }
    let (yaw, pitch) = (st.yaw as f32, st.pitch as f32);
    let keys = if st.mode & fp::STOCK != 0 { 0 } else { held() };
    let ahead = st.unsent_ticks + st.log[..st.log_len].iter().filter(|e| e.seq > rec.seq).map(|e| e.ticks).sum::<u32>();
    // (`steps_per_second` is the game's speed: 0 paused. Too far ahead of the sim: wait for it.)
    st.acc = if ahead >= MAX_AHEAD_TICKS { 0.0 } else { (st.acc + dt.clamp(0.0, 0.1) * frame::steps_per_second()).min(8.0) };
    let mut owed = fp::floor(st.acc) as u32;
    st.acc -= owed as f64;
    while owed > 0 {
        let extend = st.unsent_n > 0 && { let s = &st.unsent[st.unsent_n - 1]; s.held == keys && s.yaw == yaw && s.pitch == pitch && s.ticks < MAX_SEGMENT_TICKS };
        if extend { st.unsent[st.unsent_n - 1].ticks += 1; }
        else {
            if st.unsent_n == MAX_SEGMENTS && !flush(st) { st.acc += owed as f64; break; }
            st.unsent[st.unsent_n] = Segment { ticks: 1, held: keys, yaw, pitch };
            st.unsent_n += 1;
        }
        fp::step(grid, &mut st.body, keys, yaw as f64);
        st.unsent_ticks += 1;
        owed -= 1;
    }
    if st.unsent_ticks >= SEND_TICKS || st.announce { flush(st); }

    bodies(st, world, slot);

    // The view: the sim module's camera, with the eye where this machine's body is.
    if st.mode & fp::STOCK != 0 { frame::camera_reset(); } else { frame::eye(st.body.x, st.body.y + EYE, st.body.z); }
    let (ly, lp) = frame::look().unwrap_or((st.yaw, st.pitch));
    shader::uniform("Look", [fp::rad(ly) as f32, fp::rad(lp) as f32, fp::TAN_HALF_FOV as f32, 0.0]);

    hud(st, &rec, grid, now);
}

/// The players' models, as props of this machine: the other players where the sim has them (facing where they
/// look), and this player's own only in the game's own camera, where their predicted body is. A prop's `rot` is a
/// map heading (degrees from +x toward +z), so yaw (from +z toward +x) is 90 - rot. Sent only when one moved.
fn bodies(st: &mut State, world: &[u8], slot: usize) {
    for p in 0..PLAYERS {
        let (on, b, yaw) = if p == slot { (st.mode & fp::STOCK != 0, st.body, st.yaw) } else { let r = fp::rec(world, p); (r.active, r.body, r.yaw as f64) };
        if !on {
            if st.shown_on[p] { st.shown_on[p] = false; frame::remove_prop(BODY_NAMES[p]); }
            continue;
        }
        let now = [b.x, b.y, b.z, yaw];
        if st.shown_on[p] && (0..4).all(|k| (now[k] - st.shown[p][k]).abs() < 0.01) { continue; }
        st.shown[p] = now;
        st.shown_on[p] = true;
        frame::prop(BODY_NAMES[p], BODIES[p], [b.x, b.y, b.z]).rot(90.0 - yaw).send();
    }
}

/// A block placed or taken out (the sim's `TO_BLOCK`, which every machine gets): dust or a crate
/// break where it was. (Scanning the published grid for changes costs more than a frame's fuel.)
fn block_effect(m: &[u8]) {
    let (c, r) = (m[2] as usize, m[3] as usize);
    if c >= fp::GW || r >= fp::GH { return; }
    let (x, z) = fp::center(c, r);
    frame::spawn_effect([x, z], if m[1] != 0 { PLACE_FX } else { BREAK_FX }, 1.0);
}

/// Puts the selection frame on the block in sight, or takes it off (the prop stays until changed).
fn select(st: &mut State, block: Option<(usize, usize, i32)>) {
    if st.outline == block { return; }
    st.outline = block;
    match block {
        Some((c, r, l)) => {
            let (x, z) = fp::center(c, r);
            frame::prop("sel", SELECT, [x, (l * 8) as f64 - 4.0 * (SELECT_SCALE - 1.0), z]).rot(90.0).scale(SELECT_SCALE).send();
        }
        None => { frame::remove_prop("sel"); }
    }
}

fn hud(st: &mut State, rec: &fp::Rec, grid: &[u8], now: f64) {
    let (sw, sh) = frame::screen();
    // The map view is the left 84.4% of the window (the shop takes the rest); a locked pointer clicks at its middle.
    let (cx, cy) = (sw * 0.84375 * 0.5, sh * 0.5);
    let size = (sh / 1080.0 * 28.0).clamp(14.0, 48.0);
    let centered = |y: f64, t: &str, rgb: u32, size: f64| { frame::overlay_text(cx - t.len() as f64 * size * 0.26, y, t, rgb, size); };
    if st.mode & fp::STOCK != 0 { select(st, None); centered(sh - size, "F: first person", 0xFFFFFF, size); return; }
    // The hotbar: the picked block yellow (a pick shows at once).
    let picked = match st.want { Some((slot, _)) => slot, None => rec.slot } as usize;
    let step = sw * 0.84375 / 8.0;
    for i in 0..fp::SLOTS {
        let label = text::<48>(format_args!("{} {} ${}", i + 1, fp::NAMES[i], fp::VALUE[i] as u32));
        frame::overlay_text(step * (i as f64 + 0.5) - label.as_str().len() as f64 * size * 0.26, sh - size * 0.8, label.as_str(), if i == picked { 0xFFE633 } else { 0xFFFFFF }, size);
    }
    if st.mode & fp::FREE != 0 { select(st, None); centered(sh - size * 2.2, "Mouse free: E takes it back", 0xFFFFFF, size); return; }
    // The crosshair, and what it is on.
    centered(cy + size * 0.35, "+", 0xFFFFFF, size * 1.6);
    let aim = fp::sight_to(grid, &st.body, st.yaw as f32 as f64, st.pitch as f32 as f64, fp::BLOCK_REACH);
    select(st, aim.block.map(|(k, _)| k));
    let line = match aim.block {
        Some(((c, r, l), _)) => {
            let i = r * fp::GW + c;
            let t = fp::block_type(grid, i, l) as usize;
            let refund = if l == 0 && fp::left(grid, i) > 0 { fp::left(grid, i) as u32 } else { fp::VALUE[t] as u32 };
            if l == 0 { text::<96>(format_args!("{}: spikes {} of {} left. Mine: +${}", fp::NAMES[t], fp::left(grid, i), fp::VALUE[t] as u32, refund)) }
            else { text::<96>(format_args!("{}. Mine: +${}", fp::NAMES[t], refund)) }
        }
        None if fp::place_from(&aim).is_some() => {
            let cost = fp::VALUE[picked];
            text::<96>(format_args!("Place {} (${}){}", fp::NAMES[picked], cost as u32, if (rec.cash as f64) < cost { ": not enough cash" } else { "" }))
        }
        None => text::<96>(format_args!("")),
    };
    centered(cy + size * 2.4, line.as_str(), 0xFFFFFF, size * 0.8);
    if now < st.feedback.1 { centered(cy + size * 3.6, fp::feedback_text(st.feedback.0), 0xFF6060, size * 0.8); }
}

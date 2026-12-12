//! First Person's rules that the sim module and the presentation module must agree on bit for
//! bit: the block grid, the player's physics and sight, the cost of a block, and the two wire
//! formats (the presentation's move messages, the sim's published world). Pure functions, no
//! host calls, so either module (and a native test) can link it.
//!
//! - **Grid**: 8 units on a side on a 44 x 34 column grid from (-176, -136), 8 levels high. A
//!   column is 5 bytes: the level mask, the type of each level (3 bits a level, 3 bytes), and
//!   how many pops its ground block's road spikes have left.
//! - **Player**: feet at (x, y, z) (Unity units: x, z on the map, y up), 1.8 blocks tall, eye at
//!   1.62 blocks. Walking, sprinting, jumping, gravity and bumping into blocks are `step`, one
//!   sim tick (1/60 s of game time).
//! - **Messages**: a presentation module's `move` message is its player's walk as segments (some
//!   ticks of the same keys and look), in order; the sim runs exactly those steps (within a
//!   per-player tick budget), so confirming never moves the eye.
#![cfg_attr(not(test), no_std)]

/// Grid: columns, rows, levels, block size, where column 0 / row 0 start.
pub const GW: usize = 44;
pub const GH: usize = 34;
pub const LEVELS: i32 = 8;
pub const B: f64 = 8.0;
pub const X0: f64 = -176.0;
pub const Z0: f64 = -136.0;
/// A script has at most 256 props: blocks and their cracks share what the four bodies leave.
pub const PROP_BUDGET: u32 = 252;
pub const PLAYERS: usize = 4;
/// Each block type's value, left to right on the hotbar: what it costs to place (the placing
/// player's cash) and, as a ground block (level 0), how many bloons its road spikes pop (the
/// game's own: template "spikes" in mod.py, the RoadSpikes power's projectile, its pierce set to
/// this). Cost equals pops, so blocks are no cheaper than towers.
pub const VALUE: [f64; 8] = [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0];
pub const NAMES: [&str; 8] = ["Grass", "Dirt", "Stone", "Planks", "Log", "Brick", "Glass", "Gold"];
pub const SLOTS: usize = 8;

/// Player box (half width, height), eye height; walk and sprint speed (units a tick), jump speed,
/// gravity (units a tick, a tick); reach for blocks and towers; mouse look (degrees a pixel).
pub const HALF: f64 = 2.4;
pub const TALL: f64 = 14.4;
pub const EYE: f64 = 13.0;
pub const WALK: f64 = 0.57;
pub const SPRINT: f64 = 0.75;
pub const JUMP: f64 = 1.2;
pub const GRAVITY: f64 = 0.071;
pub const BLOCK_REACH: f64 = 40.0;
pub const TOWER_REACH: f64 = 140.0;
pub const SENSITIVITY: f64 = 0.15;
pub const FOV: f64 = 70.0;
/// tan(FOV / 2).
pub const TAN_HALF_FOV: f64 = 0.7002075;
/// The camera's near plane: past the player model's head (which is around the eye), so a
/// player's own head never covers their view (props show on every screen).
pub const NEAR: f64 = 2.35;

/// Held keys of a segment.
pub const W: u8 = 1;
pub const A: u8 = 2;
pub const S: u8 = 4;
pub const D: u8 = 8;
pub const JUMP_KEY: u8 = 16;
pub const SPRINT_KEY: u8 = 32;
/// A player's mode: E freed the pointer (the view holds still, clicks are the game's); F switched
/// them to the game's own camera (no walking, placing or mining).
pub const FREE: u8 = 1;
pub const STOCK: u8 = 2;

// ---- trig and floor (the same instructions in both modules) -----------------------------------

pub fn sin(x: f64) -> f64 {
    use core::f64::consts::{PI, TAU};
    let mut x = x % TAU;
    if x > PI { x -= TAU; }
    if x < -PI { x += TAU; }
    if x > PI / 2.0 { x = PI - x; }
    if x < -PI / 2.0 { x = -PI - x; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))))
}
pub fn cos(x: f64) -> f64 { sin(x + core::f64::consts::FRAC_PI_2) }
pub fn rad(d: f64) -> f64 { d * core::f64::consts::PI / 180.0 }
pub fn floor(v: f64) -> f64 { let t = v as i64 as f64; if t > v { t - 1.0 } else { t } }

// ---- the grid ---------------------------------------------------------------------------------

pub const COLUMN_BYTES: usize = 5;
pub const GRID_BYTES: usize = GW * GH * COLUMN_BYTES;
/// A grid of no blocks.
pub const EMPTY_GRID: [u8; GRID_BYTES] = [0; GRID_BYTES];

/// The cell holding a point, if on the grid: (column, row, level).
pub fn cell(x: f64, y: f64, z: f64) -> Option<(usize, usize, i32)> {
    let (c, r, l) = (floor((x - X0) / B), floor((z - Z0) / B), floor(y / B));
    (c >= 0.0 && r >= 0.0 && l >= 0.0 && (c as usize) < GW && (r as usize) < GH && (l as i32) < LEVELS).then(|| (c as usize, r as usize, l as i32))
}
/// The middle of a cell's footprint (x, z), and the height of its floor.
pub fn center(c: usize, r: usize) -> (f64, f64) { (X0 + (c as f64 + 0.5) * B, Z0 + (r as f64 + 0.5) * B) }
pub fn mask(grid: &[u8], i: usize) -> u8 { grid[i * COLUMN_BYTES] }
pub fn solid(grid: &[u8], c: usize, r: usize, l: i32) -> bool { mask(grid, r * GW + c) & (1 << l) != 0 }
fn types(grid: &[u8], i: usize) -> u32 {
    let at = i * COLUMN_BYTES + 1;
    grid[at] as u32 | (grid[at + 1] as u32) << 8 | (grid[at + 2] as u32) << 16
}
/// The type (0-7) of the block at level `l` of column `i` (meaningful where the mask has it).
pub fn block_type(grid: &[u8], i: usize, l: i32) -> u8 { ((types(grid, i) >> (3 * l)) & 7) as u8 }
/// Pops its ground block's road spikes have left (0 when none).
pub fn left(grid: &[u8], i: usize) -> u8 { grid[i * COLUMN_BYTES + 4] }
pub fn set_left(grid: &mut [u8], i: usize, v: u8) { grid[i * COLUMN_BYTES + 4] = v; }
/// Puts a block of type `t` at level `l` of column `i`, or takes it out (`None`).
pub fn put(grid: &mut [u8], i: usize, l: i32, block: Option<u8>) {
    let at = i * COLUMN_BYTES;
    let mut ty = types(grid, i);
    match block {
        Some(t) => { grid[at] |= 1 << l; ty = (ty & !(7 << (3 * l))) | ((t as u32 & 7) << (3 * l)); }
        None => { grid[at] &= !(1 << l); ty &= !(7 << (3 * l)); }
    }
    grid[at + 1] = ty as u8;
    grid[at + 2] = (ty >> 8) as u8;
    grid[at + 3] = (ty >> 16) as u8;
}
/// How many blocks stand.
pub fn count(grid: &[u8]) -> u32 { (0..GW * GH).map(|i| mask(grid, i).count_ones()).sum() }

/// Crack stage for `used` of `total` pops: none, light (up to half), heavy (more).
pub fn stage(used: f64, total: f64) -> u8 { if used < 0.5 { 0 } else if used <= total * 0.5 { 1 } else { 2 } }

// ---- the player ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body { pub x: f64, pub y: f64, pub z: f64, pub vy: f64, pub ground: bool }
/// Where player `p` starts: side by side, a block apart.
pub fn start(p: usize) -> Body { Body { x: (p as f64 - 1.5) * 2.0 * B, y: 0.0, z: -90.0, vy: 0.0, ground: true } }
pub const START_PITCH: f64 = -12.0;

/// Whether the player's box at feet (x, y, z) overlaps a block (`extra`: a cell counted as solid).
pub fn blocked(grid: &[u8], x: f64, y: f64, z: f64, extra: Option<(usize, usize, i32)>) -> bool {
    let (c0, c1) = (floor((x - HALF - X0) / B), floor((x + HALF - 0.001 - X0) / B));
    let (r0, r1) = (floor((z - HALF - Z0) / B), floor((z + HALF - 0.001 - Z0) / B));
    let (l0, l1) = (floor(y / B), floor((y + TALL - 0.001) / B));
    let mut c = c0;
    while c <= c1 {
        let mut r = r0;
        while r <= r1 {
            let mut l = l0;
            while l <= l1 {
                if c >= 0.0 && r >= 0.0 && l >= 0.0 && (c as usize) < GW && (r as usize) < GH && (l as i32) < LEVELS {
                    let k = (c as usize, r as usize, l as i32);
                    if solid(grid, k.0, k.1, k.2) || extra == Some(k) { return true; }
                }
                l += 1.0;
            }
            r += 1.0;
        }
        c += 1.0;
    }
    false
}

/// One tick of walking, jumping and falling with `held` keys facing `yaw` (degrees).
pub fn step(grid: &[u8], m: &mut Body, held: u8, yaw: f64) {
    let key = |b: u8| (held & b != 0) as i32 as f64;
    // Walk: forward (sin yaw, cos yaw), right (cos yaw, -sin yaw); diagonals no faster.
    let yaw = rad(yaw);
    let (f, r) = (key(W) - key(S), key(D) - key(A));
    let len = if f != 0.0 && r != 0.0 { core::f64::consts::SQRT_2 } else { 1.0 };
    let speed = if held & SPRINT_KEY != 0 && f > 0.0 { SPRINT } else { WALK };
    let (dx, dz) = ((sin(yaw) * f + cos(yaw) * r) / len * speed, (cos(yaw) * f - sin(yaw) * r) / len * speed);
    let nx = (m.x + dx).clamp(-175.0, 175.0);
    if !blocked(grid, nx, m.y, m.z, None) { m.x = nx; }
    let nz = (m.z + dz).clamp(-135.0, 135.0);
    if !blocked(grid, m.x, m.y, nz, None) { m.z = nz; }
    if held & JUMP_KEY != 0 && m.ground { m.vy = JUMP; m.ground = false; }
    m.vy -= GRAVITY;
    let ny = m.y + m.vy;
    if ny <= 0.0 { m.y = 0.0; m.vy = 0.0; m.ground = true; }
    else if blocked(grid, m.x, ny, m.z, None) {
        // Landed on a block (stand on its top), or bumped one overhead.
        if m.vy < 0.0 { m.y = floor(ny / B + 1.0) * B; m.ground = true; }
        m.vy = 0.0;
    } else { m.y = ny; m.ground = false; }
}

/// What the crosshair is on: the first block within reach (its cell and the empty cell before
/// it), and where it meets open ground (none if a block is in the way), with the distance.
pub struct Sight { pub block: Option<((usize, usize, i32), Option<(usize, usize, i32)>)>, pub ground: Option<(f64, f64, f64)> }
pub fn sight(grid: &[u8], feet: &Body, yaw: f64, pitch: f64) -> Sight { sight_to(grid, feet, yaw, pitch, TOWER_REACH) }
/// `sight` that looks no farther than `reach` (a block is only ever in reach within `BLOCK_REACH`, so
/// the HUD and `place_target` need no more than that: it costs a quarter of the full ray each frame).
pub fn sight_to(grid: &[u8], feet: &Body, yaw: f64, pitch: f64, reach: f64) -> Sight {
    let (yaw, pitch) = (rad(yaw), rad(pitch));
    let d = (sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch));
    let e = (feet.x, feet.y + EYE, feet.z);
    let mut prev = cell(e.0, e.1, e.2);
    let mut t = 0.0;
    while t < reach {
        t += 0.25;
        let p = (e.0 + d.0 * t, e.1 + d.1 * t, e.2 + d.2 * t);
        if p.1 <= 0.0 { return Sight { block: None, ground: Some((p.0, p.2, t)) }; }
        match cell(p.0, p.1, p.2) {
            Some(k) if solid(grid, k.0, k.1, k.2) => return Sight { block: (t <= BLOCK_REACH).then_some((k, prev.filter(|q| *q != k))), ground: None },
            k => prev = k,
        }
    }
    Sight { block: None, ground: None }
}
/// The cell a placed block would take: the empty cell before the block in sight, or the ground
/// cell under the crosshair.
pub fn place_target(grid: &[u8], feet: &Body, yaw: f64, pitch: f64) -> Option<(usize, usize, i32)> {
    place_from(&sight_to(grid, feet, yaw, pitch, BLOCK_REACH))
}
/// `place_target` of a sight already cast (one ray a frame is all the HUD needs).
pub fn place_from(l: &Sight) -> Option<(usize, usize, i32)> {
    match l.block {
        Some((_, before)) => before,
        None => l.ground.filter(|g| g.2 <= BLOCK_REACH).and_then(|(x, z, _)| cell(x, 0.5, z)),
    }
}

// ---- presentation to sim: a move message ------------------------------------------------------

pub const MSG_MOVE: u8 = 1;
/// Some ticks of the same keys and look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Segment { pub ticks: u8, pub held: u8, pub yaw: f32, pub pitch: f32 }
pub const HEADER: usize = 7;
pub const SEGMENT: usize = 10;
pub const MAX_SEGMENTS: usize = 24;
pub const MESSAGE: usize = HEADER + SEGMENT * MAX_SEGMENTS;
/// The most ticks a segment may hold, and what one message's whole walk adds up to at most.
pub const MAX_SEGMENT_TICKS: u8 = 60;
/// A message: kind, seq (u32), the player's mode, a hotbar pick (0 none, 1-8 the key pressed),
/// then up to MAX_SEGMENTS segments (ticks, held, yaw f32, pitch f32).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header { pub seq: u32, pub mode: u8, pub pick: u8 }

pub fn encode(h: Header, segments: &[Segment], out: &mut [u8; MESSAGE]) -> usize {
    out[0] = MSG_MOVE;
    out[1..5].copy_from_slice(&h.seq.to_le_bytes());
    out[5] = h.mode;
    out[6] = h.pick;
    let n = segments.len().min(MAX_SEGMENTS);
    for (k, s) in segments.iter().take(n).enumerate() {
        let at = HEADER + k * SEGMENT;
        out[at] = s.ticks;
        out[at + 1] = s.held;
        out[at + 2..at + 6].copy_from_slice(&s.yaw.to_le_bytes());
        out[at + 6..at + 10].copy_from_slice(&s.pitch.to_le_bytes());
    }
    HEADER + n * SEGMENT
}
/// A segment the sim accepts.
pub fn valid(s: &Segment) -> bool {
    s.ticks >= 1 && s.ticks <= MAX_SEGMENT_TICKS && s.held < 64 && s.yaw.is_finite() && s.pitch.is_finite() && s.pitch.abs() <= 90.0
}
/// A message's header and segments (into `out`, how many); None if malformed (any length, kind,
/// mode, pick or segment the sim refuses).
pub fn decode(b: &[u8], out: &mut [Segment; MAX_SEGMENTS]) -> Option<(Header, usize)> {
    if b.len() < HEADER || (b.len() - HEADER) % SEGMENT != 0 || b.len() > MESSAGE || b[0] != MSG_MOVE { return None; }
    let h = Header { seq: u32::from_le_bytes([b[1], b[2], b[3], b[4]]), mode: b[5], pick: b[6] };
    if h.mode > FREE | STOCK || h.pick > SLOTS as u8 { return None; }
    let n = (b.len() - HEADER) / SEGMENT;
    for (k, s) in out.iter_mut().take(n).enumerate() {
        let at = HEADER + k * SEGMENT;
        let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        *s = Segment { ticks: b[at], held: b[at + 1], yaw: f(at + 2), pitch: f(at + 6) };
        if !valid(s) { return None; }
    }
    Some((h, n))
}

// ---- sim to presentation: what is published, and the messages --------------------------------

/// A player's record in the published world: x, y, z, vy (f64), yaw, pitch (f32), the last seq
/// applied (u32), cash (f32), then ground, mode, hotbar slot, active (one byte each).
pub const PLAYER_BYTES: usize = 56;
pub const GRID_AT: usize = PLAYERS * PLAYER_BYTES + 8;
pub const PUBLISHED: usize = GRID_AT + GRID_BYTES;
/// The published grid's block count (u16 at PLAYERS * PLAYER_BYTES) and props in use (u16).
pub const COUNTS_AT: usize = PLAYERS * PLAYER_BYTES;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rec { pub body: Body, pub yaw: f32, pub pitch: f32, pub seq: u32, pub cash: f32, pub mode: u8, pub slot: u8, pub active: bool }
pub fn rec(b: &[u8], p: usize) -> Rec {
    let at = p * PLAYER_BYTES;
    let f = |i: usize| { let mut x = [0u8; 8]; x.copy_from_slice(&b[at + i..at + i + 8]); f64::from_le_bytes(x) };
    let g = |i: usize| f32::from_le_bytes([b[at + i], b[at + i + 1], b[at + i + 2], b[at + i + 3]]);
    Rec { body: Body { x: f(0), y: f(8), z: f(16), vy: f(24), ground: b[at + 48] != 0 }, yaw: g(32), pitch: g(36),
        seq: u32::from_le_bytes([b[at + 40], b[at + 41], b[at + 42], b[at + 43]]), cash: g(44), mode: b[at + 49], slot: b[at + 50], active: b[at + 51] != 0 }
}
pub fn set_rec(b: &mut [u8], p: usize, r: &Rec) {
    let at = p * PLAYER_BYTES;
    for (i, v) in [r.body.x, r.body.y, r.body.z, r.body.vy].into_iter().enumerate() { b[at + i * 8..at + i * 8 + 8].copy_from_slice(&v.to_le_bytes()); }
    b[at + 32..at + 36].copy_from_slice(&r.yaw.to_le_bytes());
    b[at + 36..at + 40].copy_from_slice(&r.pitch.to_le_bytes());
    b[at + 40..at + 44].copy_from_slice(&r.seq.to_le_bytes());
    b[at + 44..at + 48].copy_from_slice(&r.cash.to_le_bytes());
    b[at + 48] = r.body.ground as u8;
    b[at + 49] = r.mode;
    b[at + 50] = r.slot;
    b[at + 51] = r.active as u8;
}
/// The grid inside a published buffer.
pub fn grid(b: &[u8]) -> &[u8] { &b[GRID_AT..GRID_AT + GRID_BYTES] }

/// The sim's `to_present` messages: kind, player, code.
pub const TO_RELOCK: u8 = 1;
pub const TO_FEEDBACK: u8 = 2;
/// A block was placed or taken out, for every machine's effect (not about one player): kind, 1 placed or 0 gone,
/// column, row, level.
pub const TO_BLOCK: u8 = 3;
/// Feedback codes: what a click did not do.
pub const NO_CASH: u8 = 1;
pub const NO_ROOM: u8 = 2;
pub const NO_PROPS: u8 = 3;
pub const NO_TARGET: u8 = 4;
pub fn feedback_text(code: u8) -> &'static str {
    match code { NO_CASH => "Not enough cash", NO_ROOM => "No room there", NO_PROPS => "Too many blocks", NO_TARGET => "Nothing in reach", _ => "" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_with(blocks: &[(usize, usize, i32, u8)]) -> [u8; GRID_BYTES] {
        let mut g = EMPTY_GRID;
        for &(c, r, l, t) in blocks { put(&mut g, r * GW + c, l, Some(t)); }
        g
    }

    #[test]
    fn grid_columns_hold_levels_types_and_counts() {
        let mut g = grid_with(&[(3, 4, 0, 7), (3, 4, 1, 2), (3, 4, 7, 5), (43, 33, 0, 1)]);
        let i = 4 * GW + 3;
        assert_eq!((mask(&g, i), block_type(&g, i, 0), block_type(&g, i, 1), block_type(&g, i, 7)), (0b1000_0011, 7, 2, 5));
        assert!(solid(&g, 3, 4, 7) && !solid(&g, 3, 4, 2) && solid(&g, 43, 33, 0));
        assert_eq!(count(&g), 4);
        put(&mut g, i, 1, None);
        assert_eq!((mask(&g, i), block_type(&g, i, 0), block_type(&g, i, 7), count(&g)), (0b1000_0001, 7, 5, 3));
        // The neighbours are untouched.
        assert_eq!(mask(&g, i + 1), 0);
        set_left(&mut g, i, 200);
        assert_eq!((left(&g, i), block_type(&g, i, 0)), (200, 7));
    }

    #[test]
    fn cells_follow_the_grid_edges() {
        assert_eq!(cell(X0 + 0.1, 0.0, Z0 + 0.1), Some((0, 0, 0)));
        assert_eq!(cell(X0 - 0.1, 0.0, Z0), None);
        assert_eq!(cell(X0 + GW as f64 * B - 0.01, 63.9, Z0 + GH as f64 * B - 0.01), Some((GW - 1, GH - 1, 7)));
        assert_eq!(cell(0.0, 64.0, 0.0), None);
        assert_eq!(cell(0.0, -0.1, 0.0), None);
        let (x, z) = center(22, 17);
        assert_eq!(cell(x, 1.0, z), Some((22, 17, 0)));
    }

    #[test]
    fn spike_value_is_the_price_and_the_crack_follows_the_pops_used() {
        assert_eq!(VALUE, [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0]);
        // Grass (1 pop): fresh, then (its only pop used) heavy: the block breaks as its spikes are gone.
        assert_eq!((stage(0.0, 1.0), stage(1.0, 1.0)), (0, 2));
        // Gold (200): light up to half used, heavy after.
        assert_eq!((stage(0.0, 200.0), stage(1.0, 200.0), stage(100.0, 200.0), stage(101.0, 200.0), stage(199.0, 200.0)), (0, 1, 1, 2, 2));
    }

    #[test]
    fn walking_is_a_tick_of_speed_along_the_look_and_sprinting_is_faster() {
        let g = EMPTY_GRID;
        let mut m = start(1);
        let z0 = m.z;
        step(&g, &mut m, W, 0.0);
        assert!((m.z - (z0 + WALK)).abs() < 1e-4 && (m.x - start(1).x).abs() < 1e-9, "{m:?}");
        // Facing +x (yaw 90), forward goes along +x.
        let mut m = start(1);
        step(&g, &mut m, W, 90.0);
        assert!((m.x - (start(1).x + WALK)).abs() < 1e-4 && (m.z - z0).abs() < 1e-4, "{m:?}");
        let mut s = start(1);
        step(&g, &mut s, W | SPRINT_KEY, 0.0);
        assert!((s.z - (z0 + SPRINT)).abs() < 1e-4);
        // Diagonals are no faster.
        let mut d = start(1);
        step(&g, &mut d, W | D, 0.0);
        assert!(((d.x - start(1).x).hypot(d.z - z0) - WALK).abs() < 1e-4);
        // Walking forever stops at the edge.
        let mut e = start(1);
        for _ in 0..2000 { step(&g, &mut e, W, 0.0); }
        assert_eq!(e.z, 135.0);
    }

    #[test]
    fn jumping_lands_where_it_started_and_a_block_stops_a_walker() {
        let g = EMPTY_GRID;
        let mut m = start(0);
        step(&g, &mut m, JUMP_KEY, 0.0);
        assert!(m.y > 0.0 && !m.ground);
        let mut peak = 0.0f64;
        for _ in 0..200 { step(&g, &mut m, 0, 0.0); peak = peak.max(m.y); }
        assert!(m.ground && m.y == 0.0 && peak > 8.0 && peak < 12.0, "{peak}");
        // A wall two high across the way blocks walking; one high is jumped onto and stood on.
        let (cx, _) = (cell(m.x, 0.0, m.z).unwrap().0, 0);
        let row = cell(m.x, 0.0, m.z + 20.0).unwrap().1;
        let wall = grid_with(&[(cx, row, 0, 2), (cx, row, 1, 2), (cx + 1, row, 0, 2), (cx + 1, row, 1, 2), (cx - 1, row, 0, 2), (cx - 1, row, 1, 2)]);
        let mut w = m;
        for _ in 0..300 { step(&wall, &mut w, W, 0.0); }
        assert!(w.z < Z0 + row as f64 * B, "the wall stopped them: {w:?}");
        let slab: Vec<_> = (row..row + 5).flat_map(|r| [cx - 1, cx, cx + 1].map(|c| (c, r, 0, 2))).collect();
        let low = grid_with(&slab);
        let mut j = m;
        let mut stood = false;
        for _ in 0..80 { step(&low, &mut j, W | JUMP_KEY, 0.0); stood |= j.y == B && j.ground; }
        assert!(stood, "jumped onto a one-high block: {j:?}");
    }

    #[test]
    fn a_block_overhead_stops_a_jump_and_a_block_removed_underfoot_drops_the_player() {
        let c = cell(0.0, 0.0, -90.0).unwrap();
        let mut g = grid_with(&[(c.0, c.1, 0, 1)]);
        // Standing on the block (blocked at 0 so put them on top), then mine it: they fall.
        let mut m = Body { x: 0.0, y: B, z: -90.0, vy: 0.0, ground: true };
        step(&g, &mut m, 0, 0.0);
        assert!(m.y == B && m.ground);
        put(&mut g, c.1 * GW + c.0, 0, None);
        for _ in 0..40 { step(&g, &mut m, 0, 0.0); }
        assert!(m.y == 0.0 && m.ground);
        // A ceiling at level 2 (16 up) is higher than a head (14.4) at rest, lower than a jump's top.
        let ceil = grid_with(&[(c.0, c.1, 1, 3), (c.0 - 1, c.1, 1, 3), (c.0 + 1, c.1, 1, 3), (c.0, c.1 + 1, 1, 3), (c.0, c.1 - 1, 1, 3)]);
        let mut j = Body { x: 0.0, y: 0.0, z: -90.0, vy: 0.0, ground: true };
        step(&ceil, &mut j, JUMP_KEY, 0.0);
        for _ in 0..60 { step(&ceil, &mut j, 0, 0.0); assert!(j.y + TALL <= B + 8.0 + 1e-9, "{j:?}"); }
    }

    #[test]
    fn sight_finds_the_block_before_it_and_the_ground_beyond() {
        let g = grid_with(&[(20, 12, 0, 2)]);
        let (x, z) = center(20, 9);
        // Standing three cells south of the block and looking down a little at the block's side.
        let feet = Body { x, y: 0.0, z, vy: 0.0, ground: true };
        let s = sight(&g, &feet, 0.0, -24.0);
        let (k, before) = s.block.expect("a block in reach");
        assert_eq!(k, (20, 12, 0));
        assert_eq!(before, Some((20, 11, 0)));
        assert_eq!(place_target(&g, &feet, 0.0, -24.0), Some((20, 11, 0)));
        // Looking steeply down puts the block on open ground.
        let s = sight(&g, &feet, 0.0, -60.0);
        assert!(s.block.is_none() && s.ground.is_some());
        assert_eq!(place_target(&g, &feet, 0.0, -60.0), cell(s.ground.unwrap().0, 0.5, s.ground.unwrap().1));
        // Straight up: nothing.
        assert!(sight(&g, &feet, 0.0, 80.0).block.is_none() && place_target(&g, &feet, 0.0, 80.0).is_none());
        // Out of reach of blocks (40 units): a block ten cells away is not in sight.
        let far = grid_with(&[(20, 18, 0, 2)]);
        assert!(sight(&far, &feet, 0.0, -1.0).block.is_none());
    }

    #[test]
    fn a_player_cannot_stand_where_a_placed_block_would_be() {
        let c = cell(0.0, 0.0, -90.0).unwrap();
        let g = EMPTY_GRID;
        assert!(blocked(&g, 0.0, 0.0, -90.0, Some((c.0, c.1, 0))));
        assert!(!blocked(&g, 0.0, 0.0, -90.0, Some((c.0 + 5, c.1, 0))));
        // Standing on the block's cell one level up is no clash.
        assert!(!blocked(&g, 0.0, B * 2.0, -90.0, Some((c.0, c.1, 0))));
    }

    #[test]
    fn a_move_message_round_trips_and_malformed_ones_are_refused() {
        let segs = [Segment { ticks: 3, held: W | SPRINT_KEY, yaw: 12.5, pitch: -30.0 }, Segment { ticks: 60, held: 0, yaw: -179.0, pitch: 89.0 }];
        let mut buf = [0u8; MESSAGE];
        let n = encode(Header { seq: 77, mode: FREE, pick: 5 }, &segs, &mut buf);
        assert_eq!(n, HEADER + 2 * SEGMENT);
        let mut out = [Segment::default(); MAX_SEGMENTS];
        let (h, k) = decode(&buf[..n], &mut out).unwrap();
        assert_eq!((h, k, out[0], out[1]), (Header { seq: 77, mode: FREE, pick: 5 }, 2, segs[0], segs[1]));
        // A message of no segments is fine (a pick or a mode change).
        let n = encode(Header { seq: 1, mode: 0, pick: 0 }, &[], &mut buf);
        assert_eq!(decode(&buf[..n], &mut out).map(|(_, k)| k), Some(0));
        // Full: 24 segments fit a 256-byte message.
        let many = [segs[0]; MAX_SEGMENTS];
        let n = encode(Header { seq: 2, mode: 0, pick: 0 }, &many, &mut buf);
        assert!(n <= 256 && decode(&buf[..n], &mut out).map(|(_, k)| k) == Some(MAX_SEGMENTS));
        let good = { let n = encode(Header { seq: 9, mode: 0, pick: 0 }, &segs[..1], &mut buf); buf[..n].to_vec() };
        let mut bad = |f: &dyn Fn(&mut Vec<u8>)| { let mut b = good.clone(); f(&mut b); decode(&b, &mut out).is_none() };
        assert!(bad(&|b| { b.pop(); }), "a cut segment");
        assert!(bad(&|b| b[0] = 9), "an unknown kind");
        assert!(bad(&|b| b[5] = 4), "an unknown mode");
        assert!(bad(&|b| b[6] = 9), "a pick past the hotbar");
        assert!(bad(&|b| b[HEADER] = 0), "a segment of no ticks");
        assert!(bad(&|b| b[HEADER] = 61), "a segment past a second");
        assert!(bad(&|b| b[HEADER + 1] = 64), "keys past the six");
        assert!(bad(&|b| b[HEADER + 2..HEADER + 6].copy_from_slice(&f32::NAN.to_le_bytes())), "a NaN yaw");
        assert!(bad(&|b| b[HEADER + 6..HEADER + 10].copy_from_slice(&91.0f32.to_le_bytes())), "a pitch past straight up");
        assert!(bad(&|b| b.extend([0u8; SEGMENT * MAX_SEGMENTS])), "too long");
        assert!(decode(&[], &mut out).is_none());
    }

    #[test]
    fn the_published_world_round_trips_players_and_grid() {
        let mut b = [0u8; PUBLISHED];
        let r = Rec { body: Body { x: -12.5, y: 8.0, z: 99.25, vy: -0.071, ground: true }, yaw: 33.0, pitch: -12.0, seq: 4242, cash: 650.0, mode: STOCK, slot: 6, active: true };
        set_rec(&mut b, 2, &r);
        assert_eq!(rec(&b, 2), r);
        assert_eq!(rec(&b, 1).seq, 0);
        assert!(!rec(&b, 3).active);
        let g = grid_with(&[(1, 2, 0, 6)]);
        b[GRID_AT..GRID_AT + GRID_BYTES].copy_from_slice(&g);
        assert!(solid(grid(&b), 1, 2, 0) && block_type(grid(&b), 2 * GW + 1, 0) == 6);
        assert_eq!(PUBLISHED, 7712);
        assert!(PUBLISHED <= 16 << 10 && MESSAGE <= 256);
    }
}

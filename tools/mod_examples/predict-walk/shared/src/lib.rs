//! predict-walk's code that the sim module and the presentation module must agree on bit for
//! bit: the movement, the message format and the published format. Pure functions, no host
//! calls, so either module can link it.
#![no_std]

pub const PLAYERS: usize = 4;
/// Units a second, the eye's height, where everyone starts.
pub const SPEED: f64 = 60.0;
pub const EYE: f64 = 12.0;
pub const START: [f64; 2] = [0.0, -140.0];
pub const W: u8 = 1;
pub const A: u8 = 2;
pub const S: u8 = 4;
pub const D: u8 = 8;
/// A segment's longest time (seconds); the presentation never sends longer, the sim refuses longer.
pub const MAX_DT: f32 = 0.1;
/// The sim's walking-time budget per player: refilled 1/60 s a step, at most this much banked
/// (a co-op sim stalls while the local clock goes on: the bank covers that), spent only walking.
pub const BUDGET: f64 = 1.0;
/// A message: seq (u32) then up to MAX_SEGMENTS segments of SEGMENT bytes.
pub const SEGMENT: usize = 9;
pub const MAX_SEGMENTS: usize = 28;
pub const MESSAGE: usize = 4 + SEGMENT * MAX_SEGMENTS;
/// Published: per player x, z (f64) and the last applied seq (u32, then 4 bytes of padding).
pub const PLAYER_BYTES: usize = 24;
pub const PUBLISHED: usize = PLAYERS * PLAYER_BYTES;

/// Some time walked with the same keys and yaw (degrees; 0 looks toward +z, 90 toward +x).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Segment { pub dt: f32, pub held: u8, pub yaw: f32 }

fn sin(x: f64) -> f64 {
    // Range-reduced Taylor series: the same instructions in both modules.
    let tau = 2.0 * core::f64::consts::PI;
    let mut x = x - tau * ((x / tau) as i64 as f64);
    if x > core::f64::consts::PI { x -= tau; } else if x < -core::f64::consts::PI { x += tau; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))))
}
fn cos(x: f64) -> f64 { sin(x + core::f64::consts::FRAC_PI_2) }

/// Units a second for held keys and a yaw.
pub fn velocity(held: u8, yaw: f64) -> [f64; 2] {
    let f = ((held & W != 0) as i32 - (held & S != 0) as i32) as f64;
    let r = ((held & D != 0) as i32 - (held & A != 0) as i32) as f64;
    let k = if f != 0.0 && r != 0.0 { core::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
    let y = yaw * core::f64::consts::PI / 180.0;
    let (s, c) = (sin(y), cos(y));
    [(f * s + r * c) * SPEED * k, (f * c - r * s) * SPEED * k]
}
/// `pos` after walking `s` for `dt` seconds (the segment's own, unless the sim's budget cut it).
pub fn advance(pos: [f64; 2], s: &Segment, dt: f64) -> [f64; 2] {
    let v = velocity(s.held, s.yaw as f64);
    [pos[0] + v[0] * dt, pos[1] + v[1] * dt]
}
/// Whether held keys move at all (standing still is never sent, nor charged).
pub fn moves(held: u8) -> bool { (held & W != 0) != (held & S != 0) || (held & A != 0) != (held & D != 0) }
/// A segment the sim accepts.
pub fn valid(s: &Segment) -> bool { s.dt.is_finite() && s.dt >= 0.0 && s.dt <= MAX_DT && s.yaw.is_finite() && s.held < 16 }

pub fn encode(seq: u32, segments: &[Segment], out: &mut [u8; MESSAGE]) -> usize {
    out[..4].copy_from_slice(&seq.to_le_bytes());
    for (k, s) in segments.iter().take(MAX_SEGMENTS).enumerate() {
        let at = 4 + k * SEGMENT;
        out[at..at + 4].copy_from_slice(&s.dt.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&s.yaw.to_le_bytes());
        out[at + 8] = s.held;
    }
    4 + segments.len().min(MAX_SEGMENTS) * SEGMENT
}
/// A message's seq and segments; None if malformed (any length or segment the sim refuses).
pub fn decode(b: &[u8], out: &mut [Segment; MAX_SEGMENTS]) -> Option<(u32, usize)> {
    if b.len() < 4 + SEGMENT || (b.len() - 4) % SEGMENT != 0 || b.len() > MESSAGE { return None; }
    let n = (b.len() - 4) / SEGMENT;
    for (k, s) in out.iter_mut().take(n).enumerate() {
        let at = 4 + k * SEGMENT;
        let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        *s = Segment { dt: f(at), yaw: f(at + 4), held: b[at + 8] };
        if !valid(s) { return None; }
    }
    Some((u32::from_le_bytes([b[0], b[1], b[2], b[3]]), n))
}
/// Player `p`'s position and last applied seq in a published buffer.
pub fn player(b: &[u8; PUBLISHED], p: usize) -> ([f64; 2], u32) {
    let at = p * PLAYER_BYTES;
    let f = |i: usize| { let mut x = [0u8; 8]; x.copy_from_slice(&b[i..i + 8]); f64::from_le_bytes(x) };
    ([f(at), f(at + 8)], u32::from_le_bytes([b[at + 16], b[at + 17], b[at + 18], b[at + 19]]))
}
pub fn set_player(b: &mut [u8; PUBLISHED], p: usize, pos: [f64; 2], seq: u32) {
    let at = p * PLAYER_BYTES;
    b[at..at + 8].copy_from_slice(&pos[0].to_le_bytes());
    b[at + 8..at + 16].copy_from_slice(&pos[1].to_le_bytes());
    b[at + 16..at + 20].copy_from_slice(&seq.to_le_bytes());
}

//! Where the squad can go, and how it looks doing it.
use crate::island::{COAST, SOLID};
use rtd6_mod::sqrt;

const PI: f64 = core::f64::consts::PI;
/// A sine (no_std has none), the same bits on every player.
pub fn sin(x: f64) -> f64 {
    let mut x = x - 2.0 * PI * ((x / (2.0 * PI)) as i64 as f64);
    if x > PI { x -= 2.0 * PI; } else if x < -PI { x += 2.0 * PI; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))))
}
pub fn cos(x: f64) -> f64 { sin(x + PI / 2.0) }
pub fn len(v: [f64; 2]) -> f64 { sqrt(v[0] * v[0] + v[1] * v[1]) }

/// How far round `v` points, 0 to 1 from the right and up first. Good to a thousandth.
fn turn(v: [f64; 2]) -> f64 {
    let (x, y) = (v[0].abs(), v[1].abs());
    if x + y < 1e-9 { return 0.0; }
    let q = if x > y { y / x } else { x / y };
    let a = q * (0.125 + 0.04345 * (1.0 - q));
    let a = if x > y { a } else { 0.25 - a };
    let a = if v[0] < 0.0 { 0.5 - a } else { a };
    if v[1] < 0.0 { 1.0 - a } else { a }
}
/// How far from the middle anyone may go this way: the beach, not the water.
fn beach(v: [f64; 2]) -> f64 {
    let t = turn(v) * COAST.len() as f64;
    let i = t as usize % COAST.len();
    let (a, b) = (COAST[i] as f64, COAST[(i + 1) % COAST.len()] as f64);
    0.93 * (a + (b - a) * (t - t as usize as f64))
}
/// `at`, or the nearest spot to it that isn't in a tree or in the sea.
pub fn clear(mut at: [f64; 2]) -> [f64; 2] {
    const REACH: f64 = 14.0;
    let x = at[0];
    let from = SOLID.partition_point(|s| (s[0] as f64) < x - REACH);
    for s in SOLID[from..].iter().take_while(|s| (s[0] as f64) < x + REACH) {
        let (d, r) = ([at[0] - s[0] as f64, at[1] - s[1] as f64], s[2] as f64 + 4.0);
        let l = len(d);
        if l < r { at = if l < 1e-6 { [at[0] + r, at[1]] } else { [s[0] as f64 + d[0] / l * r, s[1] as f64 + d[1] / l * r] }; }
    }
    let (far, most) = (len(at), beach(at));
    if far > most { [at[0] * most / far, at[1] * most / far] } else { at }
}

/// A hop at `t`, 0 to 1: how high (0 to 1) and how tall. It lands flat, stretches as it takes off,
/// and squashes again.
pub fn hop(t: f64) -> (f64, f64) {
    let ground = 0.22;
    if t < ground {
        let k = sin(t / ground * PI);
        return (0.0, 1.0 - 0.24 * k);
    }
    let u = (t - ground) / (1.0 - ground);
    (4.0 * u * (1.0 - u), 1.0 + 0.16 * sin(u * PI) * if u < 0.5 { 1.0 } else { 0.7 })
}
/// Where the `i`th of `n` that follow stays, from the leader.
pub fn place(i: usize, n: usize) -> [f64; 2] {
    let r = if n > 4 { 23.0 } else { 20.0 };
    // (Two: left and right behind. From the bottom round, so nobody stands in front of a new leader.)
    let a = PI * (1.5 + (2.0 * i as f64 + if n % 2 == 0 { 1.0 } else { 0.0 }) / n as f64);
    [r * cos(a), r * sin(a) * 0.86]
}

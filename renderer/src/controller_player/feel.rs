//! The stick's speed, curve and rim against others: the same thumb steers the hand to the same places with each.
use super::{Pace, Player, Setting, WINDOWS, World, settings};
use crate::controller::pad::Axis;
use crate::controller::tests::Desk;
use crate::controller::{FEEL, Place};
use macroquad::math::vec2;

/// Nothing but a pointer over an empty map.
struct Empty;
impl World for Empty { fn frame(&mut self, d: &mut Desk) { d.show(Place::Match); d.frame(); } }

/// Seconds to each of a few places, near and far, small and large (a tower's middle, a gap), and the share missed.
fn times(feel: (f32, f32, f32), count: usize, only: impl Fn(&Setting) -> bool) -> (Vec<f64>, f32) {
    FEEL.set(feel);
    let (mut all, mut missed) = (Vec::new(), 0);
    for set in settings(count).into_iter().filter(|s| only(s)) {
        let mut p = Player::new(set, Place::Match);
        let pace = Pace::learn(set, |_| {});
        for _ in 0..4 {
            let tall = set.size.y;
            let (to, near) = (set.size / 2.0 + vec2(p.dice.between(-0.8, 0.8), p.dice.between(-0.45, 0.45)) * tall, p.dice.between(0.006, 0.03) * tall);
            let start = p.now();
            if p.steer(&mut Empty, &pace, to, near) { all.push(p.now() - start); } else { missed += 1; }
        }
    }
    all.sort_by(f64::total_cmp);
    let n = all.len() + missed;
    (all, missed as f32 / n as f32)
}

fn line(name: &str, (t, missed): &(Vec<f64>, f32)) -> f64 {
    let (mid, late, mean) = (t[t.len() / 2], t[t.len() * 95 / 100], t.iter().sum::<f64>() / t.len() as f64);
    println!("| {name} | {mean:.2} s | {mid:.2} s | {late:.2} s | {:.1}% |", missed * 100.0);
    mean
}

/// `RRBTD6_CONTROLLER_REPORT=1` tries more often, and other speeds too (a player has a setting for that).
fn report() -> bool { std::env::var_os("RRBTD6_CONTROLLER_REPORT").is_some() }

#[test]
fn no_other_curve_is_quicker() {
    let (many, ours) = (if report() { 420 } else { 100 }, FEEL.get());
    let best = line("as it is", &times(ours, many, |_| true));
    for power in [1.0, 1.5, 2.5, 3.0] {
        let other = line(&format!("power {power}"), &times((ours.0, power, ours.2), many, |_| true));
        assert!(other > best * 0.95, "power {power}: {other} s, ours {best} s");
    }
    if report() { for speed in [0.7, 1.1, 1.4] { line(&format!("{speed} widths a second"), &times((speed, ours.1, ours.2), many, |_| true)); } }
}

#[test]
fn a_worn_stick_and_a_wide_window_are_as_quick() {
    let (many, ours) = (if report() { 840 } else { 420 }, FEEL.get());
    let both = |name: [&str; 2], only: fn(&Setting) -> bool, more: f64| {
        let (usual, other) = (line(name[0], &times(ours, many, |s| !only(s))), line(name[1], &times(ours, many, only)));
        assert!((other / usual - 1.0).abs() < more, "{name:?}: {usual} s, {other} s");
    };
    both(["sticks that reach the edge", "worn sticks"], |s| s.worn, 0.05);
    both(["16:9 and 16:10", "21:9"], |s| s.size.x > s.size.y * 2.0, 0.05);
    both(["even frames", "stutters"], |s| s.stutter, 0.1);
}

#[test]
fn full_tilt_is_as_fast_in_every_window() {
    // In heights of the window, which is what towers and buttons grow with.
    let fast = |size, tilt| { let mut d = Desk::new(Place::Match); (d.size, d.pointer) = (size, size / 2.0); d.axis(Axis::LeftX, tilt).frames(20); (d.pointer.x - size.x / 2.0) / size.y };
    let usual = fast(vec2(1920.0, 1080.0), 1.0);
    for size in WINDOWS.into_iter().filter(|s| s.x >= s.y * 16.0 / 9.0) { assert!((fast(size, 1.0) / usual - 1.0).abs() < 0.01, "{size}: {} {usual}", fast(size, 1.0)); }
    assert_eq!(fast(WINDOWS[2], 0.9), usual, "a stick that gets nine tenths of the way is all the way out");
}

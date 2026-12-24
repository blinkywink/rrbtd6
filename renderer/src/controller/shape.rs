//! What a stick's numbers become: dead zone, curve, repeat.
use macroquad::math::Vec2;

/// Widths of a 16:9 window a second at full tilt, at the default speed; how much finer the middle of the stick is; and
/// how far out counts as the rim, since worn sticks don't reach 1. Tried against others: controller_player/feel.rs.
const SPEED: f32 = 0.9;
pub const CURVE: f32 = 2.0;
const RIM: f32 = 0.9;
#[cfg(not(test))]
pub fn feel() -> (f32, f32, f32) { (SPEED, CURVE, RIM) }
#[cfg(test)]
thread_local! { pub static FEEL: std::cell::Cell<(f32, f32, f32)> = const { std::cell::Cell::new((SPEED, CURVE, RIM)) }; }
#[cfg(test)]
pub fn feel() -> (f32, f32, f32) { FEEL.get() }

/// Scaled radial dead zone: nothing inside `dead`, then from 0 at its edge to 1 at the rim, the
/// direction kept (no pull toward the axes).
pub fn dead_zone(stick: Vec2, dead: f32) -> Vec2 {
    let m = stick.length();
    if !m.is_finite() || m <= dead { return Vec2::ZERO; }
    let out = ((m - dead) / (feel().2 - dead).max(0.05)).min(1.0);
    stick * (out / m)
}

/// Fine near the centre, full speed at the rim.
pub fn curve(stick: Vec2, power: f32) -> Vec2 {
    let m = stick.length();
    if m <= 0.0 { Vec2::ZERO } else { stick * m.min(1.0).powf(power - 1.0) }
}

/// Seconds a direction is held before it repeats, and between repeats.
pub const REPEAT_DELAY: f64 = 0.35;
pub const REPEAT_EVERY: f64 = 0.09;

/// A held button as key repeat makes it: once at once, then again and again.
#[derive(Clone, Copy, Debug, Default)]
pub struct Repeat { next: Option<f64> }

impl Repeat {
    /// True on the frames the button counts.
    pub fn tick(&mut self, held: bool, now: f64) -> bool { self.every(REPEAT_EVERY, held, now) }
    /// The same with a pace of its own.
    pub fn every(&mut self, pace: f64, held: bool, now: f64) -> bool {
        if !held { self.next = None; return false; }
        match self.next {
            None => { self.next = Some(now + REPEAT_DELAY); true }
            Some(at) if now >= at => {
                // (From now, not from `at`: a frame that took a second is one repeat, not eleven.)
                self.next = Some(now + pace);
                true
            }
            Some(_) => false,
        }
    }
}

//! A mod's `stick_keys` (mod_input.rs): in its match the left stick holds up to two of four keys,
//! up, left, down and right, as a player on the keyboard would. The hand stays where it is
//! meanwhile. In a menu, a popup or a mod's own dialog the stick is the hand's again.
use super::core::{Core, Out};
use macroquad::prelude::*;

/// Pushed this far, a direction counts; it lasts until the stick is back below the second.
const ON: f32 = 0.38;
const OFF: f32 = 0.28;

#[derive(Default)]
pub struct Steer {
    keys: Option<[KeyCode; 4]>,
    down: [bool; 4],
}

impl Core {
    /// The stick steers with `keys` this frame (None: it doesn't).
    pub(super) fn steer(&mut self, keys: Option<[KeyCode; 4]>, out: &mut impl Out) {
        if keys != self.steers.keys { self.let_stick_go(out); }
        self.steers.keys = keys;
        self.pads.steers = keys.is_some();
        let Some(keys) = keys else { return };
        // (y up, as the pads have it.)
        let s = self.pads.stick();
        for (i, part) in [s.y, -s.x, -s.y, s.x].into_iter().enumerate() {
            let down = part > if self.steers.down[i] { OFF } else { ON };
            if std::mem::replace(&mut self.steers.down[i], down) != down { out.key(keys[i], down); }
        }
    }
    /// Its keys come up.
    pub(super) fn let_stick_go(&mut self, out: &mut impl Out) {
        self.pads.steers = false;
        let Some(keys) = self.steers.keys.take() else { return };
        for (key, down) in keys.into_iter().zip(std::mem::take(&mut self.steers.down)) { if down { out.key(key, false); } }
    }
}

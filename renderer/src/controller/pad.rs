//! Controllers as the rest of this module sees them: sixteen buttons, two sticks, two triggers.
//! Every connected pad is merged into one (`Pads`), so any of them can be picked up, and a press
//! that arrives twice (Steam's virtual pad beside the real one) is one press.
use macroquad::math::{Vec2, vec2};

/// Buttons by place, not by letter: `South` is A on an Xbox pad, Cross on a PlayStation one and B
/// on a Nintendo one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Button { South, East, West, North, L1, R1, L2, R2, Select, Start, L3, R3, Up, Right, Down, Left }

impl Button {
    fn bit(self) -> u16 { 1 << self as u16 }
    /// Its name on screen, as on an Xbox pad.
    pub fn label(self) -> &'static str {
        ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "L3", "R3", "Up", "Right", "Down", "Left"][self as usize]
    }
}

/// A set of buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Buttons(u16);

impl Buttons {
    pub fn has(self, b: Button) -> bool { self.0 & b.bit() != 0 }
    pub fn set(&mut self, b: Button, on: bool) { if on { self.0 |= b.bit() } else { self.0 &= !b.bit() } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis { LeftX, LeftY, RightX, RightY, L2, R2 }

/// What a pad reports, in the order it happened. Sticks run -1 to 1 with y up, triggers 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Connected { pad: usize },
    Disconnected { pad: usize },
    Button { pad: usize, button: Button, down: bool },
    Axis { pad: usize, axis: Axis, value: f32 },
}

/// A trigger counts as pressed from this far, and until it is back under the lower one, so a
/// finger resting near the point doesn't press it again and again.
const TRIGGER_ON: f32 = 0.35;
const TRIGGER_OFF: f32 = 0.25;

#[derive(Clone, Debug, Default)]
struct Pad { id: usize, buttons: Buttons, left: Vec2, right: Vec2, triggers: [f32; 2] }

/// Every connected pad as one: its state now, and what went down since the last `end_frame`
/// (a button tapped between two slow frames is still a press).
#[derive(Clone, Debug, Default)]
pub struct Pads {
    pads: Vec<Pad>,
    pub held: Buttons,
    pub pressed: Buttons,
    /// Any button, stick or trigger was used this frame.
    pub used: bool,
    /// The last pad went away this frame.
    pub lost: bool,
}

impl Pads {
    pub fn connected(&self) -> bool { !self.pads.is_empty() }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Connected { pad } => {
                self.pads.retain(|p| p.id != pad);
                self.pads.push(Pad { id: pad, ..Pad::default() });
                self.lost = false;
            }
            Event::Disconnected { pad } => {
                let had = self.connected();
                self.pads.retain(|p| p.id != pad);
                self.lost |= had && !self.connected();
            }
            Event::Button { pad, button, down } => {
                let Some(p) = self.pads.iter_mut().find(|p| p.id == pad) else { return };
                // (A trigger's own press point is its axis's; pads whose triggers are plain
                // buttons send the axis as 0 or 1 as well.)
                if matches!(button, Button::L2 | Button::R2) { return; }
                p.buttons.set(button, down);
                self.used |= down;
            }
            Event::Axis { pad, axis, value } => {
                let Some(p) = self.pads.iter_mut().find(|p| p.id == pad) else { return };
                let value = if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 };
                match axis {
                    Axis::LeftX => p.left.x = value,
                    Axis::LeftY => p.left.y = value,
                    Axis::RightX => p.right.x = value,
                    Axis::RightY => p.right.y = value,
                    Axis::L2 | Axis::R2 => {
                        let (i, button) = if axis == Axis::L2 { (0, Button::L2) } else { (1, Button::R2) };
                        p.triggers[i] = value.max(0.0);
                        let limit = if p.buttons.has(button) { TRIGGER_OFF } else { TRIGGER_ON };
                        p.buttons.set(button, value > limit);
                    }
                }
                self.used |= value.abs() > 0.5;
            }
        }
        self.merge();
    }

    fn merge(&mut self) {
        let held = Buttons(self.pads.iter().fold(0, |all, p| all | p.buttons.0));
        self.pressed.0 |= held.0 & !self.held.0;
        self.held = held;
    }

    /// Everything let go, as if no pad had been touched (the window lost the keyboard).
    pub fn release(&mut self) {
        for p in &mut self.pads { *p = Pad { id: p.id, ..Pad::default() }; }
        self.held = Buttons::default();
        self.pressed = Buttons::default();
        self.used = false;
    }

    pub fn end_frame(&mut self) {
        self.pressed = Buttons::default();
        self.used = false;
        self.lost = false;
    }

    /// The stick pushed furthest over all pads, y up.
    pub fn left(&self) -> Vec2 { self.furthest(|p| p.left) }
    pub fn right(&self) -> Vec2 { self.furthest(|p| p.right) }
    fn furthest(&self, stick: impl Fn(&Pad) -> Vec2) -> Vec2 {
        self.pads.iter().map(stick).fold(vec2(0.0, 0.0), |a, b| if b.length_squared() > a.length_squared() { b } else { a })
    }
    pub fn l2(&self) -> f32 { self.pads.iter().map(|p| p.triggers[0]).fold(0.0, f32::max) }
}

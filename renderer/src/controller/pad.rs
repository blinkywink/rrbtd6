//! Controllers as the rest of this module sees them: sixteen buttons, two sticks, two triggers.
//! Every connected pad is merged into one (`Pads`), so any of them can be picked up, and a press
//! that arrives twice (Steam's virtual pad beside the real one) is one press.
use macroquad::math::{Vec2, vec2};
use std::collections::VecDeque;

/// Buttons by place, not by letter: `South` is A on an Xbox pad, Cross on a PlayStation one and B
/// on a Nintendo one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Button { South, East, West, North, L1, R1, L2, R2, Select, Start, L3, R3, Up, Right, Down, Left }

impl Button {
    fn bit(self) -> u16 { 1 << self as u16 }
}

/// A set of buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Buttons(u16);

impl Buttons {
    pub fn has(self, b: Button) -> bool { self.0 & b.bit() != 0 }
    pub fn first(self) -> Option<Button> {
        use Button::*;
        [South, East, West, North, L1, R1, L2, R2, Select, Start, L3, R3, Up, Right, Down, Left].into_iter().find(|b| self.has(*b))
    }
    pub fn set(&mut self, b: Button, on: bool) { if on { self.0 |= b.bit() } else { self.0 &= !b.bit() } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis { LeftX, LeftY, RightX, RightY, L2, R2 }

impl Axis {
    /// Whether an axis there is pushed (which way) or back, or in between, where it counts as what it was.
    pub fn side(self, value: f32) -> Option<i8> {
        let (on, off) = if matches!(self, Axis::L2 | Axis::R2) { (TRIGGER_ON, TRIGGER_OFF) } else { (OUT, BACK) };
        if value.abs() > on { Some(value.signum() as i8) } else if value.abs() < off { Some(0) } else { None }
    }
    /// One place after the other is the same push, or the same rest.
    pub fn same(self, a: f32, b: f32) -> bool { self.side(a) == self.side(b) }
}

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
/// The same for a stick's axis, when it's a push and when it's back.
const OUT: f32 = 0.5;
const BACK: f32 = 0.3;

#[derive(Clone, Debug, Default)]
struct Pad { id: usize, buttons: Buttons, left: Vec2, right: Vec2, triggers: [f32; 2] }

impl Pad {
    fn axis(&self, axis: Axis) -> f32 {
        match axis { Axis::LeftX => self.left.x, Axis::LeftY => self.left.y, Axis::RightX => self.right.x, Axis::RightY => self.right.y, Axis::L2 => self.triggers[0], Axis::R2 => self.triggers[1] }
    }
}

/// Every connected pad as one: its state now, and what went down since the last `end_frame`
/// (a button tapped between two slow frames is still a press).
#[derive(Clone, Debug, Default)]
pub struct Pads {
    pads: Vec<Pad>,
    /// Buttons that count as another one, in menus as in a match (settings.rs).
    swaps: &'static [(Button, Button)],
    pub held: Buttons,
    pub pressed: Buttons,
    /// Any button, stick or trigger was used this frame.
    pub used: bool,
    /// The last pad went away this frame.
    pub lost: bool,
    /// The left stick is a mod's this frame (steer.rs).
    pub steers: bool,
    /// What has arrived and waits for a frame of its own, in order.
    waiting: VecDeque<Event>,
    /// Down in the last frame: a button has to be seen up before it's pressed again.
    was: Buttons,
    last: Buttons,
    /// Axes that have been pushed or let go in this frame.
    turned: Vec<(usize, Axis)>,
}

impl Pads {
    /// Buttons that count as others from now on. What's down stays down and is no new press.
    pub fn swap(&mut self, swaps: &'static [(Button, Button)]) {
        if self.swaps == swaps { return; }
        self.swaps = swaps;
        let pressed = self.pressed;
        self.merge();
        self.pressed = pressed;
        self.last = Buttons(self.last.0 | self.held.0);
    }

    pub fn arrive(&mut self, event: Event) { self.waiting.push_back(event); }
    pub fn waits(&self) -> bool { !self.waiting.is_empty() }

    #[cfg(test)]
    pub fn arrived(&self) -> usize { self.waiting.len() + self.turned.len() + self.pads.len() }

    /// This frame's events: as many as one frame can tell apart. After a long frame several presses may have
    /// arrived; each gets a frame of its own, in the order they were made, so none is lost and none overtakes
    /// another. `busy`: the last one's click is still under way. `more`: the same frame, a little later.
    pub fn intake(&mut self, busy: bool, more: bool) {
        if !more { self.was = self.last; self.turned.clear(); }
        while let Some(event) = self.waiting.front().copied() {
            if !self.fits(event, busy) { break; }
            self.waiting.pop_front();
            self.apply(event);
        }
        self.last = Buttons(self.held.0 | self.pressed.0);
    }

    /// The button this one counts as.
    fn means(&self, button: Button) -> Button { self.swaps.iter().find(|(from, _)| *from == button).map_or(button, |(_, to)| *to) }

    fn fits(&mut self, event: Event, busy: bool) -> bool {
        let press = |b: Button| { let b = self.means(b); if self.held.has(b) { true } else { !busy && self.pressed.first().is_none() && !self.was.has(b) } };
        match event {
            Event::Button { button: Button::L2 | Button::R2, .. } => true,
            Event::Button { button, down, .. } => !down || press(button),
            Event::Axis { pad, axis, value } => {
                let Some(now) = self.pads.iter().find(|p| p.id == pad).map(|p| p.axis(axis)) else { return true };
                let trigger = match axis { Axis::L2 => Some(Button::L2), Axis::R2 => Some(Button::R2), _ => None };
                if let Some(b) = trigger { return value <= TRIGGER_ON || press(b); }
                // (A stick that went out in this frame stays there for it, as far as it went, and one that came back stays back.)
                let (side, was) = (axis.side(value), axis.side(now));
                let turns = side.is_some() && side != was;
                let stays = side == was && (side == Some(0) || value.abs() >= now.abs());
                let ok = stays || !self.turned.contains(&(pad, axis));
                if ok && turns { self.turned.push((pad, axis)); }
                ok
            }
            _ => true,
        }
    }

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
        let all = Buttons(self.pads.iter().fold(0, |all, p| all | p.buttons.0));
        let mut held = all;
        for (from, _) in self.swaps { held.set(*from, false); }
        for (_, to) in self.swaps.iter().filter(|(from, _)| all.has(*from)) { held.set(*to, true); }
        self.pressed.0 |= held.0 & !self.held.0;
        self.held = held;
    }

    /// Everything let go, as if no pad had been touched (the window lost the keyboard).
    pub fn release(&mut self) {
        for p in &mut self.pads { *p = Pad { id: p.id, ..Pad::default() }; }
        self.held = Buttons::default();
        self.pressed = Buttons::default();
        self.used = false;
        // (What's still to come was meant for what's gone. Pads that came or went since are told, all the same.)
        self.waiting.retain(|e| matches!(e, Event::Connected { .. } | Event::Disconnected { .. }));
    }

    pub fn end_frame(&mut self) {
        self.pressed = Buttons::default();
        self.used = false;
        self.lost = false;
    }

    /// The stick pushed furthest over all pads, y up.
    pub fn left(&self) -> Vec2 { if self.steers { Vec2::ZERO } else { self.stick() } }
    /// The left stick, a mod's or not.
    pub fn stick(&self) -> Vec2 { self.furthest(|p| p.left) }
    pub fn right(&self) -> Vec2 { self.furthest(|p| p.right) }
    fn furthest(&self, stick: impl Fn(&Pad) -> Vec2) -> Vec2 {
        self.pads.iter().map(stick).fold(vec2(0.0, 0.0), |a, b| if b.length_squared() > a.length_squared() { b } else { a })
    }
    pub fn l2(&self) -> f32 { if self.means(Button::L2) != Button::L2 { 0.0 } else { self.pads.iter().map(|p| p.triggers[0]).fold(0.0, f32::max) } }
}

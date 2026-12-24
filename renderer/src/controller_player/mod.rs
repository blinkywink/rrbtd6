//! A pretend player, for tests only: two thumbs on a pad, and eyes that see the screen a moment
//! late. It knows what a player sees (which button it wants and where it is) and the button sheet,
//! nothing else. Everything it does goes through the same events a real pad sends, at the times a thumb
//! would send them, whatever the frame rate is doing. Seeded: the same run every time.
//!
//! `screens`: made-up menus in the shape of the game's. `rounds`: matches on the determinism
//! fixture, with the game's own rules for what fits where. `report`: the table in docs/dev/CONTROLLER.md
//! (`RRBTD6_CONTROLLER_REPORT=1 cargo test -p btd6-game controller_player -- --nocapture`).
mod feel;
mod report;
mod rounds;
mod screens;

use crate::controller::Place;
use crate::controller::pad::{Axis, Button, Event};
use crate::controller::tests::Desk;
use macroquad::math::{Vec2, vec2};
use std::collections::VecDeque;

/// xorshift, and a normal distribution from it.
pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Self { let mut d = Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1); for _ in 0..4 { d.next(); } d }
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() >> 20) as usize % n.max(1) }
    /// 0 to 1.
    pub fn unit(&mut self) -> f32 { self.below(1 << 20) as f32 / (1 << 20) as f32 }
    pub fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
    /// Most within one `sd` of 0, none past three.
    pub fn normal(&mut self, sd: f32) -> f32 { let s: f32 = (0..12).map(|_| self.unit()).sum::<f32>() - 6.0; s.clamp(-3.0, 3.0) * sd }
}

/// Where and how it's played.
#[derive(Clone, Copy, Debug)]
pub struct Setting { pub fps: f32, pub size: Vec2, pub stutter: bool, pub worn: bool, pub seed: u64 }

pub const RATES: [f32; 4] = [30.0, 60.0, 144.0, 240.0];
/// Small, a Steam Deck, the usual, ultrawide, 4K.
pub const WINDOWS: [Vec2; 5] = [vec2(1024.0, 576.0), vec2(1280.0, 800.0), vec2(1920.0, 1080.0), vec2(2560.0, 1080.0), vec2(3840.0, 2160.0)];

/// The settings one after the other: every frame rate in every window, with and without stutters (a third), with sticks
/// that reach the edge and worn ones that don't (two in seven). No two of these go together: 420 in all.
pub fn settings(count: usize) -> impl Iterator<Item = Setting> {
    (0..count).map(|i| Setting { fps: RATES[i % 4], size: WINDOWS[(i / 4) % 5], stutter: i % 3 == 2, worn: i % 7 > 4, seed: 1 + i as u64 })
}

/// The screen or the match it plays on: what's shown before a frame, and what a frame does.
pub trait World {
    fn frame(&mut self, desk: &mut Desk);
}

/// How far a thumb is off the way it means (radians, most of the time).
const AIM: f32 = 0.21;

pub struct Player {
    pub desk: Desk,
    pub dice: Dice,
    pub setting: Setting,
    /// From seeing something to the thumb moving.
    pub react: f32,
    /// What the pad will send, and when.
    plan: VecDeque<(f64, Event)>,
    /// Where the sticks lie when nobody touches them, and how far out they get.
    rest: [Vec2; 2],
    reach: f32,
    /// Pushes and presses so far.
    pub presses: usize,
    /// Where the hand was, for eyes that see it late.
    seen: VecDeque<(f64, Vec2)>,
}

impl Player {
    pub fn new(setting: Setting, place: Place) -> Self {
        let mut dice = Dice::new(setting.seed);
        let mut desk = Desk::new(place);
        desk.size = setting.size;
        desk.pointer = setting.size / 2.0;
        let mut off = || Vec2::from_angle(dice.between(0.0, 6.28)) * dice.between(0.0, 0.1);
        let rest = [off(), off()];
        let (react, reach) = (dice.between(0.19, 0.28), if setting.worn { 0.9 } else { 1.0 });
        let mut me = Self { desk, dice, setting, react, plan: VecDeque::new(), rest, reach, presses: 0, seen: VecDeque::new() };
        for stick in 0..2 { me.lay(stick, me.desk.time, rest[stick]); }
        me
    }
    pub fn now(&self) -> f64 { self.desk.time }

    fn lay(&mut self, stick: usize, at: f64, to: Vec2) {
        let axes = [[Axis::LeftX, Axis::LeftY], [Axis::RightX, Axis::RightY]][stick];
        for (axis, value) in axes.into_iter().zip([to.x, to.y]) { self.send(at, Event::Axis { pad: 0, axis, value }); }
    }
    fn send(&mut self, at: f64, event: Event) {
        let i = self.plan.iter().rposition(|(t, _)| *t <= at).map_or(0, |i| i + 1);
        self.plan.insert(i, (at, event));
    }

    /// A stick goes out this way (y up, as long as it's meant), stays, and springs back a little past
    /// its middle. When it's back.
    pub fn push(&mut self, stick: usize, way: Vec2, at: f64, hold: f64) -> f64 {
        self.presses += 1;
        let off = self.dice.normal(AIM);
        let to = Vec2::from_angle(off).rotate(way) * (self.reach * self.dice.between(0.88, 1.0));
        let rest = self.rest[stick];
        for k in 1..=5 { self.lay(stick, at + 0.007 * k as f64, rest.lerp(to, k as f32 / 5.0)); }
        let back = at + 0.035 + hold;
        for k in 1..=4 { self.lay(stick, back + 0.007 * k as f64, to.lerp(-0.14 * to, k as f32 / 4.0)); }
        self.lay(stick, back + 0.05, rest);
        back + 0.05
    }
    /// The stick is laid there and stays until it's told something else.
    pub fn tilt(&mut self, stick: usize, to: Vec2) { let at = self.now(); self.lay(stick, at, if to == Vec2::ZERO { self.rest[stick] } else { to * self.reach }); }
    /// A button, pressed as long as a thumb takes. When it's up.
    pub fn press_at(&mut self, button: Button, at: f64) -> f64 {
        let up = at + self.dice.between(0.05, 0.11) as f64;
        self.hold(button, at, up);
        up
    }
    pub fn hold(&mut self, button: Button, at: f64, up: f64) {
        self.presses += 1;
        for (t, down) in [(at, true), (up, false)] {
            // (Triggers are axes.)
            let event = match button {
                Button::L2 | Button::R2 => Event::Axis { pad: 0, axis: if button == Button::L2 { Axis::L2 } else { Axis::R2 }, value: down as u8 as f32 },
                _ => Event::Button { pad: 0, button, down },
            };
            self.send(t, event);
        }
    }

    /// One frame, at the rate that's set, with a hitch now and then.
    pub fn frame(&mut self, world: &mut impl World) {
        let mut dt = 1.0 / self.setting.fps;
        if self.setting.stutter && self.dice.unit() < 0.35 * dt { dt = self.dice.between(0.1, 0.3); }
        self.desk.dt = dt;
        let end = self.desk.time + dt as f64;
        let mut inbox = Vec::new();
        while self.plan.front().is_some_and(|(t, _)| *t <= end) { let (_, e) = self.plan.pop_front().unwrap(); crate::controller::arrive(&mut inbox, e); }
        for e in inbox { self.desk.core.pads.arrive(e); }
        let busy = self.desk.core.match_play.busy();
        self.desk.core.pads.intake(busy, false);
        world.frame(&mut self.desk);
        self.seen.push_back((self.desk.time, self.desk.pointer));
        if self.seen.len() > 400 { self.seen.pop_front(); }
    }
    pub fn wait(&mut self, world: &mut impl World, seconds: f64) {
        let until = self.now() + seconds;
        while self.now() < until { self.frame(world); }
    }
    /// Until what's planned is done, and then long enough to see what came of it.
    pub fn look(&mut self, world: &mut impl World) {
        while !self.plan.is_empty() { self.frame(world); }
        let react = self.react as f64 * self.dice.between(0.85, 1.25) as f64;
        self.wait(world, react);
    }
    pub fn press(&mut self, world: &mut impl World, button: Button) {
        self.press_at(button, self.now());
        self.look(world);
    }

    /// Where the hand is, as the eyes have it: a tenth of a second old.
    fn eyes(&self) -> Vec2 {
        let then = self.now() - 0.1;
        self.seen.iter().rev().find(|(t, _)| *t <= then).map_or(self.desk.pointer, |(_, p)| *p)
    }

    /// Steers the hand with a stick to a point, within `near` pixels, as thumbs do: a big push that's a little
    /// off, corrections ten times a second from what's seen a tenth late, let go when it looks right.
    /// `pace`: pixels a second at a tilt, which a player has learned. False: not there in six seconds.
    pub fn steer(&mut self, world: &mut impl World, pace: &Pace, to: Vec2, near: f32) -> bool {
        self.presses += 1;
        let start = self.now();
        let (mut speed, mut off) = (Vec2::ZERO, self.dice.normal(AIM));
        while self.now() - start < 6.0 {
            // (It knows which way the hand is going, and sees where it was.)
            let here = self.eyes() + speed * 0.1;
            let left = to - here;
            if left.length() < near * 0.7 {
                self.tilt(0, Vec2::ZERO);
                speed = Vec2::ZERO;
                self.look(world);
                if self.desk.pointer.distance(to) <= near { return true; }
                self.presses += 1;
                off = self.dice.normal(AIM);
                continue;
            }
            let fast = (left.length() / 0.22).min(pace.top());
            let tilt = pace.tilt(fast) * (1.0 + self.dice.normal(0.1));
            let way = Vec2::from_angle(off).rotate(left.normalize());
            speed = way * pace.at(tilt.min(1.0));
            self.tilt(0, vec2(way.x, -way.y) * tilt.min(1.0));
            // (What's seen puts the direction right, bit by bit.)
            off = off * 0.5 + self.dice.normal(0.07);
            self.wait(world, 0.1);
        }
        self.tilt(0, Vec2::ZERO);
        self.look(world);
        self.desk.pointer.distance(to) <= near
    }
}

/// How fast the hand goes at a tilt (pixels a second), from trying it.
pub struct Pace([f32; 21]);
impl Pace {
    pub fn learn(setting: Setting, tune: impl Fn(&mut Desk)) -> Self {
        Self(std::array::from_fn(|i| {
            let mut d = Desk::new(Place::Match);
            d.size = setting.size;
            tune(&mut d);
            d.pointer = vec2(0.0, setting.size.y / 2.0);
            d.axis(Axis::LeftX, i as f32 / 20.0 * if setting.worn { 0.9 } else { 1.0 }).frames(20); // (its own stick, as it knows it)
            d.pointer.x * 3.0
        }))
    }
    fn top(&self) -> f32 { self.0[20] }
    fn at(&self, tilt: f32) -> f32 { let t = tilt.clamp(0.0, 1.0) * 20.0; let i = (t as usize).min(19); self.0[i] + (self.0[i + 1] - self.0[i]) * (t - i as f32) }
    fn tilt(&self, speed: f32) -> f32 { (0..=100).map(|i| i as f32 / 100.0).find(|t| self.at(*t) >= speed).unwrap_or(1.0) }
}

/// What came of doing one thing many times.
#[derive(Clone, Debug, Default)]
pub struct Score { pub tries: usize, pub done: usize, pub wrong: usize, pub stuck: usize, pub presses: Vec<f32>, pub seconds: Vec<f32>, pub notes: Vec<String> }

/// One try: done, wrong presses, dead ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Try { pub done: bool, pub wrong: usize, pub stuck: usize }

impl Score {
    pub fn add(&mut self, t: Try, presses: usize, seconds: f64, note: impl FnOnce() -> String) {
        self.tries += 1;
        self.done += t.done as usize;
        self.wrong += t.wrong;
        self.stuck += t.stuck;
        self.presses.push(presses as f32);
        self.seconds.push(seconds as f32);
        if (!t.done || t.wrong + t.stuck > 0) && self.notes.len() < 6 { self.notes.push(note()); }
    }
    fn part(v: &[f32], p: f32) -> f32 {
        let mut v = v.to_vec();
        v.sort_by(f32::total_cmp);
        v.get(((v.len() as f32 - 1.0) * p).round() as usize).copied().unwrap_or(0.0)
    }
    pub fn line(&self, name: &str) -> String {
        format!("| {name} | {:.1}% | {:.0} | {:.1} s | {:.1} s | {} | {} |", 100.0 * self.done as f32 / self.tries.max(1) as f32,
            Self::part(&self.presses, 0.5), Self::part(&self.seconds, 0.5), Self::part(&self.seconds, 0.95), self.wrong, self.stuck)
    }
}

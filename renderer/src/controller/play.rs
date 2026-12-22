//! The controls of a match: hopping between towers, the tower wheel, the ability layer, selling by
//! holding, small steps and the pull to a spot that fits. Still only pointer, clicks and the
//! hotkeys' names; what's on the map comes from `Field`, which can look but not touch.
use super::core::{Core, DIRECTIONS, MatchView, Now, Out};
use super::pad::Button;
use super::settings::Settings;
use super::shape::{self, Repeat};
use macroquad::math::Vec2;
use macroquad::prelude::KeyCode;

/// A tower that can be selected: where to click for it (screen), and whether part of the HUD lies
/// over that spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower { pub id: u64, pub at: Vec2, pub covered: bool }

/// A tower in the shop. `group`: 0 primary, 1 military, 2 magic, 3 support.
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub id: String, pub icon: Option<String>, pub cost: f64, pub group: usize, pub hero: bool, pub can_buy: bool }

/// The match as the controller sees it. Everything is a question; only `towers` and `shop` cost
/// anything, and they're asked on the frames that need them.
pub trait Field {
    fn state(&self, pointer: Vec2) -> MatchView;
    fn towers(&self) -> Vec<Tower>;
    fn shop(&self) -> Vec<Item>;
    /// Whether the tower in hand could stand at this point of the screen.
    fn fits(&self, at: Vec2) -> bool;
}

/// Radians the right stick may be off a tower's direction and still mean it.
const HOP_CONE: f32 = 1.05;
const HOP_PUSH: f32 = 0.6;
const HOP_REST: f32 = 0.35;
/// A shorter press on the wheel's button takes the last tower again.
const TAP: f64 = 0.2;
/// Y held this long sells; let go before `TAP_SPECIAL` it's the tower's special; between, nothing.
pub const SELL_HOLD: f64 = 0.5;
pub const TAP_SPECIAL: f64 = 0.25;
/// The pull looks this far (map units) for a spot that fits, in rings this far apart.
const PULL: f32 = 12.0;
const PULL_RING: f32 = 0.75;
/// The right stick's share of the cursor's speed with something in hand.
const FINE: f32 = 0.25;
pub const SLOTS: usize = 8;

/// The tower wheel while it's open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel { pub group: usize, pub page: usize, pub pick: Option<usize>, opened: f64, used: bool }

impl Wheel {
    /// The wheel shows once the button has been held a moment, or at once when it's used.
    pub fn shown(&self, time: f64) -> bool { self.used || time - self.opened >= TAP }
    /// The slot's item on the page that's open.
    pub fn slot<'a>(&self, shop: &'a [Item], slot: usize) -> Option<&'a Item> {
        shop.iter().filter(|i| !i.hero && i.group == self.group).nth(self.page * SLOTS + slot)
    }
    pub fn pages(&self, shop: &[Item]) -> usize { shop.iter().filter(|i| !i.hero && i.group == self.group).count().div_ceil(SLOTS).max(1) }
}

/// A click that's still to come, one step a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act { To(Vec2), Down, Up }

impl Play {
    /// Nothing goes on by itself: an open wheel, a hold or a click half done.
    pub fn stop(&mut self, out: &mut impl Out) {
        // (The button is down when its Up is what's left.)
        if self.acts.front() == Some(&Act::Up) { out.drop_button(); }
        *self = Self { group: self.group, last_tower: self.last_tower.take(), ..Self::default() };
    }
}

#[derive(Default)]
pub struct Play {
    pub wheel: Option<Wheel>,
    /// The shop as the wheel last saw it, to draw.
    pub items: Vec<Item>,
    /// The wheel's button is down but the wheel is done with.
    wheel_spent: bool,
    group: usize,
    /// The last tower taken in hand, by any device.
    last_tower: Option<String>,
    /// The right stick has been back at its centre since the wheel (or the last hop) had it.
    right_free: bool,
    hop_repeat: Repeat,
    /// On the way to selecting this tower: since when, and whether what's over it was closed.
    hop: Option<(u64, f64, bool)>,
    /// LB: outward from here, past these, until the cursor moves or a while passes.
    walk: Option<(Vec2, Vec<u64>, f64)>,
    acts: std::collections::VecDeque<Act>,
    /// Y went down on this tower at this time.
    pub sell: Option<(u64, f64)>,
    steering: bool,
    glide: Option<Vec2>,
}

/// The best tower in a direction: near ahead before far to the side. `way` has y down.
pub fn towards(towers: &[Tower], from: Vec2, skip: Option<u64>, way: Vec2) -> Option<&Tower> {
    let way = way.normalize_or_zero();
    let cost = |t: &Tower| {
        let d = t.at - from;
        let (ahead, aside) = (d.dot(way), d.perp_dot(way).abs());
        (d.length() > 1.0 && ahead > 0.0 && aside <= ahead * HOP_CONE.tan()).then_some(ahead + aside * 2.0)
    };
    towers.iter().filter(|t| Some(t.id) != skip).filter_map(|t| Some((t, cost(t)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(t, _)| t)
}

/// The nearest point to `at` where it fits, looking outward ring by ring, then back toward `at` as
/// far as it still fits.
fn nearest_fit(field: &dyn Field, at: Vec2, unit: f32) -> Option<Vec2> {
    let rings = (PULL / PULL_RING) as usize;
    for ring in 1..=rings {
        let r = ring as f32 * PULL_RING * unit;
        let n = 8 + ring * 2;
        for k in 0..n {
            let way = Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU);
            if !field.fits(at + way * r) { continue; }
            let (mut inside, mut outside) = (r - PULL_RING * unit, r);
            for _ in 0..5 {
                let mid = (inside + outside) / 2.0;
                if field.fits(at + way * mid) { outside = mid } else { inside = mid }
            }
            return Some(at + way * outside);
        }
    }
    None
}

/// A tower in hand over the map at a point where it can't stand.
fn misfit(field: &dyn Field, game: &MatchView, at: Vec2) -> bool { game.placing.is_some() && !field.state(at).over_hud && !field.fits(at) }

impl Core {
    /// One frame of a match.
    pub fn play(&mut self, field: &dyn Field, now: Now, settings: &Settings, out: &mut impl Out) {
        let game = field.state(now.pointer);
        if self.unplugged(!game.coop && !game.modal, out) { return; }
        // A popup or a text field: as in a menu.
        if game.modal {
            self.match_play.wheel = None;
            self.match_play.sell = None;
            self.step(super::core::Place::Match, &game, now, settings, out);
            return;
        }
        // (Dragged to where it doesn't fit: the game would leave the tower lying there, out of hand.)
        if self.clicking() && !self.pads.held.has(Button::South) && misfit(field, &game, now.pointer) {
            self.unpress(out);
            self.match_play.glide = nearest_fit(field, now.pointer, game.unit);
        }
        self.lift(now, out);
        if let Some(id) = &game.placing && self.match_play.last_tower.as_ref() != Some(id) { self.match_play.last_tower = Some(id.clone()); }
        // (A click that's under way keeps its place: the stick waits for it.)
        let busy = !self.match_play.acts.is_empty();
        self.acts(out);

        let right = shape::dead_zone(self.pads.right(), settings.right_dead);
        if right.length() < HOP_REST { self.match_play.right_free = true; }
        let wheel = self.wheel(field, &game, right, now, out);
        let layer = !wheel && self.pads.held.has(Button::R2);
        let steering = !busy && self.steer(&game, wheel, layer, right, now, settings, out);
        if wheel { self.pads.end_frame(); return; }

        if layer { self.abilities(&game, now, out); } else { self.buttons(field, &game, now, out); }
        self.hop(field, &game, now, settings, out);
        if !steering && self.match_play.steering && game.placing.is_some() && settings.pull {
            // Let go on a spot that doesn't fit.
            let at = self.here;
            if !field.fits(at) { self.match_play.glide = nearest_fit(field, at, game.unit); }
        }
        self.match_play.steering = steering;
        if self.pads.pressed.has(Button::Start) { out.pause(); }
        self.pads.end_frame();
    }

    /// The cursor: left stick, the right one finely with something in hand, the D-pad in steps then.
    #[allow(clippy::too_many_arguments)]
    fn steer(&mut self, game: &MatchView, wheel: bool, layer: bool, right: Vec2, now: Now, settings: &Settings, out: &mut impl Out) -> bool {
        let fine = if game.in_hand() && !wheel && self.match_play.right_free { right * FINE } else { Vec2::ZERO };
        let steps = game.in_hand() && !wheel && !layer;
        // (Slower over a tower, so it's easier to stop on one. Not while looking for a place.)
        let drag = if game.on_tower && !game.in_hand() { 0.6 } else { 1.0 };
        let moved = self.point(now, settings, fine, steps, drag, out);
        if moved {
            self.match_play.glide = None;
            self.match_play.walk = None;
            self.match_play.hop = None;
        } else if let Some(to) = self.match_play.glide {
            let next = self.here + (to - self.here) * (1.0 - (-now.dt.max(0.0) * 30.0).exp());
            let there = (to - next).length() < 0.5;
            self.go(if there { to } else { next }, out);
            if there || !game.in_hand() { self.match_play.glide = None; }
        }
        moved && shape::dead_zone(self.pads.left(), settings.left_dead) != Vec2::ZERO
    }

    /// Clicks that take more than one frame.
    fn acts(&mut self, out: &mut impl Out) {
        while let Some(act) = self.match_play.acts.pop_front() {
            match act {
                Act::To(at) => self.go(at, out),
                Act::Down => { out.button(true); return; }
                Act::Up => { out.button(false); return; }
            }
        }
    }

    /// RB. True while the wheel has the right stick, the D-pad and the face buttons.
    fn wheel(&mut self, field: &dyn Field, game: &MatchView, right: Vec2, now: Now, out: &mut impl Out) -> bool {
        let (held, pressed) = (self.pads.held.has(Button::R1), self.pads.pressed.has(Button::R1));
        let play = &mut self.match_play;
        if !held && !pressed { play.wheel_spent = false; }
        // (With RT held, RB is an ability.)
        if pressed && play.wheel.is_none() && !play.wheel_spent && !self.pads.held.has(Button::R2) {
            play.wheel = Some(Wheel { group: play.group, page: 0, pick: None, opened: now.time, used: false });
            play.right_free = false;
        }
        let Some(mut wheel) = play.wheel else { return false };
        let shop = field.shop();
        let hit = |b: Button| self.pads.pressed.has(b);
        for (group, button) in [Button::Up, Button::Right, Button::Down, Button::Left].into_iter().enumerate() {
            if !hit(button) { continue; }
            wheel.page = if wheel.group == group { (wheel.page + 1) % wheel.pages(&shop) } else { 0 };
            (wheel.group, wheel.pick, wheel.used) = (group, None, true);
        }
        if right.length() >= HOP_PUSH {
            // Slot 0 straight up, then clockwise. The last one aimed at stays when the stick is let go.
            let turn = right.x.atan2(right.y).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
            let slot = (turn * SLOTS as f32).round() as usize % SLOTS;
            wheel.pick = wheel.slot(&shop, slot).map(|_| slot);
            wheel.used = true;
        }
        let mut take: Option<&Item> = None;
        let mut close = false;
        if hit(Button::L1) {
            take = shop.iter().find(|i| i.hero);
            close = true;
        } else if hit(Button::East) || hit(Button::Start) {
            close = true;
        } else if !held || hit(Button::South) {
            close = !held || wheel.pick.is_some();
            take = match wheel.pick {
                Some(slot) => wheel.slot(&shop, slot),
                None if !held && !wheel.shown(now.time) => shop.iter().find(|i| Some(&i.id) == play.last_tower.as_ref()),
                None => None,
            };
        }
        play.group = wheel.group;
        play.wheel = (!close).then_some(wheel);
        let take = take.filter(|i| close && i.can_buy).map(|i| i.id.clone());
        play.items = shop;
        if close {
            play.wheel_spent = held;
            if let Some(id) = take {
                out.take(&id);
                play.last_tower = Some(id);
                (play.glide, play.hop, play.walk) = (None, None, None);
                // In hand over the map, not over the HUD.
                if game.over_hud { self.go(game.centre, out); }
            }
        }
        true
    }

    /// RT held: every other button is an ability, in the order of the bar.
    fn abilities(&mut self, game: &MatchView, now: Now, out: &mut impl Out) {
        for (i, button) in LAYER.into_iter().enumerate() {
            if !self.pads.pressed.has(button) { continue; }
            // (An ability waiting for its target: A puts it down, RT still held or not.)
            if button == Button::South && game.in_hand() { self.press(now.time, out); } else { out.ask(&format!("ability{}", i + 1)); }
        }
        self.match_play.sell = None;
    }

    fn buttons(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        let pressed = self.pads.pressed;
        if pressed.has(Button::South) && self.match_play.acts.is_empty() {
            if let Some(to) = self.match_play.glide.take() { self.go(to, out); }
            let at = self.here;
            match game.confirm {
                // Where it doesn't fit, a click would only leave the tower lying there: it moves to
                // where it does.
                _ if misfit(field, game, at) => self.match_play.glide = nearest_fit(field, at, game.unit),
                // Lock & Drop: a click puts the tower down, one on the tick keeps it. Both at once here.
                Some(tick) if game.placing.is_some() && !field.state(at).over_hud => {
                    self.match_play.acts.extend([Act::Down, Act::Up, Act::To(tick), Act::Down, Act::Up, Act::To(at)]);
                    self.acts(out);
                }
                _ => self.press(now.time, out),
            }
        }
        if (pressed.has(Button::East) || pressed.has(Button::L1) && game.in_hand()) && game.can_cancel { self.tap(KeyCode::Escape, out); }
        if pressed.has(Button::West) { out.ask("play"); }
        self.special_or_sell(game, now, out);
        if game.in_hand() { return; }

        if pressed.has(Button::L1) {
            let towers = field.towers();
            let from = self.here;
            let walk = self.match_play.walk.take().filter(|w| now.time - w.2 < 3.0);
            let (from, mut seen, _) = walk.unwrap_or_else(|| (from, game.selected.into_iter().collect(), 0.0));
            let next = |seen: &[u64]| towers.iter().filter(|t| !seen.contains(&t.id))
                .min_by(|a, b| a.at.distance_squared(from).total_cmp(&b.at.distance_squared(from))).map(|t| t.id);
            // (All of them seen: from the start again.)
            let id = next(&seen).or_else(|| { seen.clear(); next(&seen) });
            if let Some(id) = id {
                seen.push(id);
                self.match_play.walk = Some((from, seen, now.time));
                self.match_play.hop = Some((id, now.time, false));
            }
        }
        match game.selected {
            Some(_) => {
                for (button, action) in [(Button::Up, "upgrade1"), (Button::Right, "upgrade2"), (Button::Down, "upgrade3")] {
                    if pressed.has(button) { out.ask(action); }
                }
                if pressed.has(Button::Left) {
                    if self.pads.held.has(Button::L2) { out.ask("reverse_targeting"); }
                    out.ask("targeting");
                }
            }
            // Nothing selected: the cursor goes to the next tower that way, and selects nothing, so
            // pressing twice can't buy anything.
            None => for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
                if self.repeat[i].tick(self.pads.held.has(button) || pressed.has(button), now.time)
                    && let Some(t) = towards(&field.towers(), self.here, None, way) { self.go(t.at, out); }
            },
        }
    }

    /// Y: a tap is the tower's special, holding it sells. Changing the tower starts over.
    fn special_or_sell(&mut self, game: &MatchView, now: Now, out: &mut impl Out) {
        let Some(id) = game.selected else { self.match_play.sell = None; return };
        if self.pads.pressed.has(Button::North) { self.match_play.sell = Some((id, now.time)); }
        let Some((on, since)) = self.match_play.sell else { return };
        let long = now.time - since;
        if on != id { self.match_play.sell = None; }
        else if long >= SELL_HOLD { self.match_play.sell = None; out.ask("sell"); }
        else if !self.pads.held.has(Button::North) {
            self.match_play.sell = None;
            if long < TAP_SPECIAL { out.ask("special"); }
        }
    }

    /// The right stick hops from tower to tower; over the HUD it scrolls.
    fn hop(&mut self, field: &dyn Field, game: &MatchView, now: Now, settings: &Settings, out: &mut impl Out) {
        if !game.in_hand() && self.match_play.right_free {
            let stick = self.pads.right();
            if game.over_hud && self.match_play.hop.is_none() {
                self.scroll(now, settings, out);
            } else if self.match_play.hop_repeat.tick(stick.length() >= HOP_PUSH, now.time) {
                let towers = field.towers();
                let from = towers.iter().find(|t| Some(t.id) == game.selected).map_or(self.here, |t| t.at);
                let next = towards(&towers, from, game.selected, Vec2::new(stick.x, -stick.y)).map(|t| t.id);
                if let Some(id) = next { self.match_play.hop = Some((id, now.time, false)); }
                self.match_play.walk = None;
            }
        }
        let Some((id, since, closed)) = self.match_play.hop else { return };
        if !self.match_play.acts.is_empty() || self.clicking() { return; }
        let tower = field.towers().into_iter().find(|t| t.id == id);
        match tower {
            // (Selected already: a click would let go of it.)
            Some(t) if game.selected == Some(id) => { self.go(t.at, out); self.match_play.hop = None; }
            Some(t) if !t.covered => {
                self.go(t.at, out);
                self.match_play.acts.push_back(Act::Up);
                out.button(true);
                self.match_play.hop = None;
            }
            // The panel of the tower that's selected lies over it: that closes first, and the click
            // waits until the way is clear. A click now could land on Sell.
            Some(_) if now.time - since < 0.4 => {
                if !closed && game.selected.is_some() { self.tap(KeyCode::Escape, out); self.match_play.hop = Some((id, since, true)); }
                else if !closed { self.match_play.hop = None; }
            }
            _ => self.match_play.hop = None,
        }
    }
}

/// Abilities 1 to 12 while RT is held.
pub const LAYER: [Button; 12] = [Button::South, Button::East, Button::West, Button::North, Button::Up, Button::Right, Button::Down, Button::Left,
    Button::L1, Button::R1, Button::L3, Button::R3];

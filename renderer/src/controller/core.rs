//! What the controller does, as pointer and key events (`Out`): no drawing, no devices and no way
//! to the simulation, so all of it runs in tests with made-up pads.
use super::binds::Hands;
use super::pad::{Button, Pads};
use super::play::Play;
use super::settings::Settings;
use super::shape;
use super::targets::{self, Target};
use macroquad::math::{Vec2, vec2};
use macroquad::prelude::KeyCode;

/// Which screen is in front (main.rs says so as each frame starts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The title screens.
    Title,
    /// The main menu, where Escape quits the game at once.
    Home,
    /// Any other menu screen.
    Front,
    /// A menu over the match that Escape closes: pause, upgrades, Paragon, level up.
    Menu { pause: bool },
    /// Victory and defeat: nothing is chosen for the player.
    End,
    Match,
    /// A popup or a text field over the match.
    Popup,
}

impl Place {
    pub fn now(title: bool, front: Option<crate::frontend::Screen>, menu: Option<crate::menus::Menu>) -> Self {
        use crate::{frontend::Screen, menus::Menu};
        match (front, menu) {
            _ if title => Place::Title,
            (Some(Screen::Main), _) => Place::Home,
            (Some(_), _) => Place::Front,
            (None, Some(Menu::Pause)) => Place::Menu { pause: true },
            (None, Some(Menu::Upgrades | Menu::Paragon | Menu::LevelUp)) => Place::Menu { pause: false },
            (None, Some(_)) => Place::End,
            (None, None) => Place::Match,
        }
    }
}

/// The match right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchView {
    /// Something is open, selected or in hand, so Escape closes that and not the match.
    pub can_cancel: bool,
    /// A popup or text field owns the keys.
    pub modal: bool,
    pub coop: bool,
    /// The selected tower's id.
    pub selected: Option<u64>,
    /// The tower in hand, by its shop id.
    pub placing: Option<String>,
    /// The next click on the map aims something else: an ability, a target point, a Power.
    pub aiming: bool,
    /// The pointer is over a tower, or over the HUD.
    pub on_tower: bool,
    pub over_hud: bool,
    /// The middle of the map, and one map unit, on the screen.
    pub centre: Vec2,
    pub unit: f32,
    /// Powers, Geraldo's shop or the bloon menu is open and the hand is at it.
    pub in_menu: bool,
    /// The pointer is over a list of the HUD that scrolls.
    pub over_list: bool,
    /// Buttons of the HUD while they show: Lock & Drop's tick, the tower panel's Sell, Powers (in
    /// sandbox the bloon menu).
    pub confirm: Option<Vec2>,
    pub sell: Option<Vec2>,
    pub powers: Option<Vec2>,
}

impl MatchView {
    pub fn in_hand(&self) -> bool { self.placing.is_some() || self.aiming }
}

/// This frame: seconds since the last one, the clock, the window's size and where the pointer is.
#[derive(Clone, Copy, Debug)]
pub struct Now { pub dt: f32, pub time: f64, pub size: Vec2, pub pointer: Vec2 }

/// What the game has words for when a click gets nowhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    /// The tower in hand doesn't fit there.
    Place,
    /// There's no tower in the shop that can be bought.
    Cash,
}

/// Where the events go: the game's own input (`super::GameInput`), or a list in tests.
pub trait Out {
    fn pointer(&mut self, at: Vec2);
    /// The left mouse button.
    fn button(&mut self, down: bool);
    /// Lets the held button go without it counting as a click.
    fn drop_button(&mut self);
    fn wheel(&mut self, notches: f32);
    fn key(&mut self, key: KeyCode, down: bool);
    /// Opens the pause menu, as the gear button does.
    fn pause(&mut self);
    /// The hotkey of this action (keybinds.rs) counts as pressed this frame.
    fn ask(&mut self, action: &str);
    /// The game says why nothing happened.
    fn refuse(&mut self, why: Refused);
    /// Takes a tower of the shop in hand, as its hotkey does.
    fn take(&mut self, tower: &str);
    /// The shop marks this tile, shows its name and scrolls to it.
    fn mark(&mut self, tile: usize);
}

/// The left trigger, all the way in, leaves this much of the speed.
const SLOWEST: f32 = 0.2;
/// One D-pad step while something is held: this part of the window's height.
const STEP: f32 = 1.0 / 90.0;
/// The pointer's speed over a tower or a small button: what counts as small, of the window's height.
pub(super) const STICKY: f32 = 0.6;
const SMALL: f32 = 0.12;
/// A pressed this near a button's edge, of the window's height, presses the button.
const BESIDE: f32 = 0.012;
/// Wheel notches for a D-pad press with no button that way.
pub(super) const SCROLL_STEP: f32 = 2.0;
/// Wheel notches a second at full tilt.
const SCROLL: f32 = 12.0;
/// Pressing A pushes the thumb and the stick with it: the pointer holds still this long unless the
/// stick is pushed on purpose.
const STEADY: f64 = 0.12;
const STEADY_LIMIT: f32 = 0.8;

/// Victory or defeat comes when it comes: A pressed for the match this soon after mustn't choose there.
const END_WAIT: f64 = 0.5;

/// The drawn hand catches up with a jump this quickly (a third of the way is left after 1 / this).
const TRAIL: f32 = 28.0;

/// The D-pad, with y down as the screen has it.
pub const DIRECTIONS: [(Button, Vec2); 4] = [(Button::Up, vec2(0.0, -1.0)), (Button::Right, vec2(1.0, 0.0)), (Button::Down, vec2(0.0, 1.0)), (Button::Left, vec2(-1.0, 0.0))];

#[derive(Default)]
pub struct Core {
    pub pads: Pads,
    /// The mouse or the keyboard was used since the controller was.
    pub mouse_last: bool,
    /// The mouse button came up this frame: the pointer stays where it is until the next one, or the
    /// game would see it let go somewhere else. What was pressed meanwhile waits that frame.
    pub(super) came_up: bool,
    /// This frame's buttons in a match, as bound.
    pub(super) hands: Hands,
    /// The left mouse button is down because of us.
    clicking: bool,
    /// No Holding (settings.rs), and that A holds a slider though it's up again.
    pub(super) no_hold: bool,
    kept: bool,
    steady_until: f64,
    /// The screen in front, and since when.
    pub(super) screen: Option<(Place, f64)>,
    /// The D-pad's repeat, in the order of `DIRECTIONS`.
    pub(super) repeat: [shape::Repeat; 4],
    /// How far the last jumps have left the drawn hand behind, and when.
    trail: (Vec2, f64),
    time: f64,
    /// The pointer, this frame's moves included.
    pub(super) here: Vec2,
    pub match_play: Play,
    /// The left stick as a mod's keys (steer.rs).
    pub(super) steers: super::steer::Steer,
    /// The buttons on the screen.
    pub targets: Vec<Target>,
    /// More of them, out of sight in a list.
    pub away: Vec<Target>,
    /// The hand in a menu.
    pub(super) menu: super::menu::Menu,
    /// Shift is down because of us.
    shift: bool,
    /// Keys that go up as the next frame starts.
    tapped: Vec<KeyCode>,
}

impl Core {
    /// Another window has the keyboard, or the last pad is gone: nothing stays held, and nothing
    /// that was held counts as done (a tower in hand stays in hand).
    pub fn let_go(&mut self, out: &mut impl Out) {
        self.pads.release();
        self.let_stick_go(out);
        self.unpress(out);
        self.match_play.stop(out);
        for key in self.tapped.drain(..) { out.key(key, false); }
        self.shift(false, out);
    }

    /// Shift, for what a mouse needs it for: a tower's path limits in the challenge editor.
    pub(super) fn shift(&mut self, down: bool, out: &mut impl Out) {
        if std::mem::replace(&mut self.shift, down) != down { out.key(KeyCode::LeftShift, down); }
    }

    /// The last pad went away: true, and everything is let go.
    pub(super) fn unplugged(&mut self, pause: bool, out: &mut impl Out) -> bool {
        if !self.pads.lost { return false; }
        self.let_go(out);
        // (A pad that lies there and switches itself off doesn't stop a game played with the mouse.)
        if pause && !self.mouse_last { out.pause(); }
        self.pads.end_frame();
        true
    }

    /// What was pressed for a moment comes up again: a frame or more after it went down, however
    /// quick the tap was.
    pub(super) fn lift(&mut self, now: Now, out: &mut impl Out) {
        self.here = now.pointer;
        self.time = now.time;
        self.menu.moved_by_mouse(now.pointer);
        self.came_up = false;
        for key in self.tapped.drain(..) { out.key(key, false); }
        // (No Holding: a slider is let go with a second press.)
        let again = self.pads.pressed.has(Button::South) || self.pads.pressed.has(Button::East);
        if self.clicking && !self.pads.held.has(Button::South) && !self.kept || self.kept && again {
            // (That press does nothing else.)
            if self.kept { for b in [Button::South, Button::East] { self.pads.pressed.set(b, false); } }
            (self.clicking, self.kept) = (false, false);
            self.came_up = true;
            out.button(false);
        }
    }

    /// The pointer moves to `to` at once. What's drawn follows in a moment (`behind`), so the eye does.
    pub(super) fn go(&mut self, to: Vec2, out: &mut impl Out) {
        self.trail = (self.behind(self.time) + self.here - to, self.time);
        self.slide(to, out);
    }
    /// The pointer moves a little on its way.
    pub(super) fn slide(&mut self, to: Vec2, out: &mut impl Out) {
        self.here = to;
        self.menu.put(to);
        out.pointer(to);
    }
    /// The drawn hand stays where it is for this frame.
    pub(super) fn hold_trail(&mut self) { self.trail.1 = self.time; }
    /// How far the hand that's drawn is still behind the pointer.
    pub fn behind(&self, time: f64) -> Vec2 {
        let left = self.trail.0 * (-(time - self.trail.1).max(0.0) as f32 * TRAIL).exp();
        if left.length() < 1.0 || self.mouse_last { Vec2::ZERO } else { left }
    }

    /// The left mouse button, down for as long as A is.
    pub(super) fn press(&mut self, time: f64, out: &mut impl Out) {
        if self.clicking { return; }
        self.clicking = true;
        self.kept = self.no_hold && self.targets.iter().any(|t| t.slider && t.rect.contains(self.here));
        self.steady_until = time + STEADY;
        out.button(true);
    }
    pub(super) fn clicking(&self) -> bool { self.clicking }
    /// The held button goes up and nothing comes of it.
    pub(super) fn unpress(&mut self, out: &mut impl Out) {
        self.kept = false;
        if std::mem::take(&mut self.clicking) { out.drop_button(); }
    }

    /// Tests: how much it remembers from one frame to the next.
    #[cfg(test)]
    pub fn kept_in_mind(&self) -> usize { self.tapped.len() + self.pads.arrived() + self.menu.remembers() }

    /// One frame of a menu, or of a popup in a match.
    pub fn step(&mut self, place: Place, game: &MatchView, now: Now, settings: &Settings, out: &mut impl Out) {
        if self.unplugged(false, out) { return; }
        self.no_hold = settings.no_hold;
        if self.screen.is_none_or(|(p, _)| p != place) {
            if self.kept { self.unpress(out); }
            self.screen = Some((place, now.time));
            self.forget_menu();
            // (What was held in the match isn't a click here.)
            if place == Place::End { self.unpress(out); self.match_play.stop(out); }
        }
        let too_soon = place == Place::End && self.screen.is_some_and(|(_, since)| now.time - since < END_WAIT) || self.just_bought(now);
        self.lift(now, out);
        self.shift(place == Place::Front && self.pads.held.has(Button::North), out);
        let busy = self.match_play.busy();
        self.acts(out);
        if self.came_up { return; }
        // From button to button, unless there are none or A holds something (a slider, a drag).
        let glides = self.has_buttons(place) && !self.clicking;
        if glides {
            if !busy { self.menu(place, now, settings, out); }
        } else if !self.tapping(place, now) {
            if !busy && self.point(now, settings, self.pads.l2(), self.friction(now), out) { self.dragged(); }
            self.walk(now, out);
        }
        let pressed = self.pads.pressed;
        // (One click at a time.)
        let busy = self.match_play.busy();
        if pressed.has(Button::South) && !busy && !too_soon && !(glides && self.press_goal(now, out)) {
            // (Just beside a button is meant for it.)
            if targets::on(&self.targets, self.here).is_none() && let Some((off, at)) = targets::nearest(&self.targets, self.here) && off <= BESIDE * now.size.y { self.go(at, out); }
            self.press(now.time, out);
        }
        if pressed.has(Button::East) {
            if self.escape_is_safe(place, game) { self.tap(KeyCode::Escape, out); }
            // (A popup over the main menu has a button of its own to close it.)
            else if !busy && !self.clicking && let Some(close) = self.targets.iter().find(|t| t.close).copied() {
                self.go(close.rect.center(), out);
                self.match_play.click_here(out);
            }
        }
        // The pages, which the game turns with the arrow keys.
        if !matches!(place, Place::Match | Place::Popup) {
            if pressed.has(Button::L1) { self.tap(KeyCode::Left, out); }
            if pressed.has(Button::R1) { self.tap(KeyCode::Right, out); }
        }
        if pressed.has(Button::Start) && place == (Place::Menu { pause: true }) { self.tap(KeyCode::Escape, out); }
        self.scroll(now, settings, out);
        self.pads.end_frame();
    }

    /// A frame of waiting for any button: the one that went down, which does nothing else.
    pub fn listen(&mut self, now: Now, out: &mut impl Out) -> Option<Button> {
        if self.unplugged(false, out) { return None; }
        self.lift(now, out);
        // (Still held when the wait is over, the D-pad doesn't start walking.)
        for (i, (button, _)) in DIRECTIONS.into_iter().enumerate() { self.repeat[i].tick(self.pads.held.has(button), now.time); }
        let pressed = self.pads.pressed.first();
        self.pads.end_frame();
        pressed
    }

    /// The D-pad: to the next button that way. With none there it scrolls. While A holds something
    /// (a slider) it moves that in steps.
    pub(super) fn walk(&mut self, now: Now, out: &mut impl Out) {
        for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
            let held = self.pads.held.has(button) || self.pads.pressed.has(button);
            if !self.repeat[i].tick(held, now.time) { continue; }
            if self.clicking || self.targets.is_empty() {
                let to = (self.here + way * (STEP * now.size.y)).clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
                self.slide(to, out);
            } else if let Some(at) = targets::next(&self.targets, self.here, way) {
                self.go(at, out);
            } else if targets::on(&self.targets, self.here).is_none() && let Some((_, at)) = targets::nearest(&self.targets, self.here) {
                // (The hand is nowhere, as when a screen has just opened: any way leads to a button.)
                self.go(at, out);
            } else if way.y != 0.0 {
                out.wheel(-way.y * SCROLL_STEP);
            }
        }
    }

    /// The stick that moves the hand and the other one, each past its own dead zone.
    pub(super) fn sticks(&self, settings: &Settings) -> (Vec2, Vec2) {
        let (left, right) = (shape::dead_zone(self.pads.left(), settings.left_dead), shape::dead_zone(self.pads.right(), settings.right_dead));
        if settings.swap_sticks { (right, left) } else { (left, right) }
    }

    pub(super) fn scroll(&mut self, now: Now, settings: &Settings, out: &mut impl Out) {
        let y = shape::curve(self.sticks(settings).1, shape::CURVE).y;
        if y != 0.0 { out.wheel(y * SCROLL * now.dt); }
    }

    /// The left stick moves the pointer, the left trigger slows it. By time, not by frame, and a
    /// frame that took long doesn't throw the pointer across the screen. `slow`: how
    /// far the trigger is in; `drag`: slower by this. True when it was moved.
    pub(super) fn point(&mut self, now: Now, settings: &Settings, slow: f32, drag: f32, out: &mut impl Out) -> bool {
        let slow = 1.0 - (1.0 - SLOWEST) * slow.clamp(0.0, 1.0);
        let mut to = self.here;
        let mut stick = self.sticks(settings).0;
        if now.time < self.steady_until && stick.length() < STEADY_LIMIT { stick = Vec2::ZERO; }
        let (fast, power, ..) = shape::feel();
        let push = shape::curve(stick, power);
        if push != Vec2::ZERO {
            // (The game's screens grow with the height; a window wider than 16:9 only shows more at the sides.)
            let wide = now.size.x.min(now.size.y * 16.0 / 9.0);
            let step = push * (fast * settings.speed() * slow * drag * wide * now.dt.clamp(0.0, 0.1));
            to += vec2(step.x, -step.y);
        }
        let to = to.clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
        let moved = to != self.here;
        if moved { self.slide(to, out); }
        moved
    }

    /// Slower over a small button, so it's easier to stop on one.
    pub(super) fn friction(&self, now: Now) -> f32 {
        if targets::on(&self.targets, self.here).is_some_and(|r| r.w.min(r.h) < SMALL * now.size.y) { STICKY } else { 1.0 }
    }

    /// Whether Escape means "back" here. On the main menu it quits, and in a match with nothing
    /// open it pauses: B does neither.
    fn escape_is_safe(&self, place: Place, game: &MatchView) -> bool {
        match place {
            Place::Title | Place::Home | Place::End => false,
            Place::Front | Place::Menu { .. } => true,
            Place::Popup => true,
            Place::Match => game.can_cancel,
        }
    }

    pub(super) fn tap(&mut self, key: KeyCode, out: &mut impl Out) {
        if self.tapped.contains(&key) { return; }
        self.tapped.push(key);
        out.key(key, true);
    }
}

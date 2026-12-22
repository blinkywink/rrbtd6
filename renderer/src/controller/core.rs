//! What the controller does, as pointer and key events (`Out`): no drawing, no devices and no way
//! to the simulation, so all of it runs in tests with made-up pads.
use super::pad::{Button, Pads};
use super::settings::Settings;
use super::shape;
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

/// The match as its last frame left it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MatchView {
    /// Something is open, selected or in hand, so Escape closes that and not the match.
    pub can_cancel: bool,
    /// A popup or text field owns the keys.
    pub modal: bool,
    pub coop: bool,
}

/// This frame: seconds since the last one, the clock, the window's size and where the pointer is.
#[derive(Clone, Copy, Debug)]
pub struct Now { pub dt: f32, pub time: f64, pub size: Vec2, pub pointer: Vec2 }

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
}

/// Window widths a second at full tilt, at the default speed.
const SPEED: f32 = 0.9;
/// The left trigger, all the way in, leaves this much of the speed.
const SLOWEST: f32 = 0.2;
/// How much finer the middle of the stick is.
const CURVE: f32 = 2.0;
/// One D-pad step: this part of the window's height (about half a unit of the map).
const STEP: f32 = 1.0 / 450.0;
/// Wheel notches a second at full tilt.
const SCROLL: f32 = 12.0;
/// Pressing A pushes the thumb and the stick with it: the pointer holds still this long unless the
/// stick is pushed on purpose.
const STEADY: f64 = 0.12;
const STEADY_LIMIT: f32 = 0.8;

/// The D-pad, with y down as the screen has it.
const DIRECTIONS: [(Button, Vec2); 4] = [(Button::Up, vec2(0.0, -1.0)), (Button::Right, vec2(1.0, 0.0)), (Button::Down, vec2(0.0, 1.0)), (Button::Left, vec2(-1.0, 0.0))];

#[derive(Default)]
pub struct Core {
    pub pads: Pads,
    /// The left mouse button is down because of us.
    clicking: bool,
    steady_until: f64,
    /// The D-pad's repeat, in the order of `DIRECTIONS`.
    repeat: [shape::Repeat; 4],
    /// Keys that go up as the next frame starts.
    tapped: Vec<KeyCode>,
}

impl Core {
    /// Another window has the keyboard, or the last pad is gone: nothing stays held, and nothing
    /// that was held counts as done (a tower in hand stays in hand).
    pub fn let_go(&mut self, out: &mut impl Out) {
        self.pads.release();
        if std::mem::take(&mut self.clicking) { out.drop_button(); }
        for key in self.tapped.drain(..) { out.key(key, false); }
    }

    pub fn step(&mut self, place: Place, game: MatchView, now: Now, settings: &Settings, out: &mut impl Out) {
        if self.pads.lost {
            self.let_go(out);
            if place == Place::Match && !game.coop && !game.modal { out.pause(); }
            self.pads.end_frame();
            return;
        }
        for key in self.tapped.drain(..) { out.key(key, false); }
        // Up a frame or more after it went down, however quick the tap was.
        if self.clicking && !self.pads.held.has(Button::South) {
            self.clicking = false;
            out.button(false);
        }
        self.point(now, settings, out);
        if self.pads.pressed.has(Button::South) && !self.clicking {
            self.clicking = true;
            self.steady_until = now.time + STEADY;
            out.button(true);
        }
        if self.pads.pressed.has(Button::East) && self.escape_is_safe(place, game) { self.tap(KeyCode::Escape, out); }
        if self.pads.pressed.has(Button::Start) {
            match place {
                Place::Match if !game.modal => out.pause(),
                Place::Menu { pause: true } => self.tap(KeyCode::Escape, out),
                _ => self.tap(KeyCode::Enter, out),
            }
        }
        let scroll = shape::curve(shape::dead_zone(self.pads.right(), settings.right_dead), CURVE).y;
        if scroll != 0.0 { out.wheel(scroll * SCROLL * now.dt); }
        self.pads.end_frame();
    }

    /// The left stick moves the pointer, the left trigger slows it. By time, not by frame, and a
    /// frame that took long doesn't throw the pointer across the screen. The D-pad moves it in steps.
    fn point(&mut self, now: Now, settings: &Settings, out: &mut impl Out) {
        let slow = 1.0 - (1.0 - SLOWEST) * self.pads.l2().clamp(0.0, 1.0);
        let mut to = now.pointer;
        for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
            let held = self.pads.held.has(button) || self.pads.pressed.has(button);
            if self.repeat[i].tick(held, now.time) { to += way * (STEP * slow * now.size.y); }
        }
        let stick = shape::dead_zone(self.pads.left(), settings.left_dead);
        if stick != Vec2::ZERO && (now.time >= self.steady_until || stick.length() >= STEADY_LIMIT) {
            let step = shape::curve(stick, CURVE) * (SPEED * settings.speed() * slow * now.size.x * now.dt.clamp(0.0, 0.05));
            to += vec2(step.x, -step.y);
        }
        if to == now.pointer { return; }
        let to = to.clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
        if to != now.pointer { out.pointer(to); }
    }

    /// Whether Escape means "back" here. On the main menu it quits, and in a match with nothing
    /// open it pauses: B does neither.
    fn escape_is_safe(&self, place: Place, game: MatchView) -> bool {
        match place {
            Place::Title | Place::Home | Place::End => false,
            Place::Front | Place::Menu { .. } => true,
            Place::Match => game.can_cancel || game.modal,
        }
    }

    fn tap(&mut self, key: KeyCode, out: &mut impl Out) {
        if self.tapped.contains(&key) { return; }
        self.tapped.push(key);
        out.key(key, true);
    }
}

//! Playing with a controller (docs/dev/CONTROLLER.md: the research, the layout and the reasons).
//!
//! The controller never reaches the simulation. It moves the pointer and presses the mouse button
//! and keys the game already listens to (`macroquad::input::inject`), so a match can't tell it
//! from a mouse and a keyboard: co-op and replays get the same commands.
//!
//! - `device`: reads the pads on a thread of its own; `pad`: all of them as one, with edges.
//! - `shape`: dead zones, curves, repeat; `core`: what each button does, as events; `play`: the same
//!   in a match, which it sees through `Field` (controller_field.rs: to look at, not to touch).
//! - `menu`: outside a match, the hand going from button to button.
//! - `binds`: which button does what in a match; `rows`: the options, in Settings > Advanced > Controller.
//! - `awake`: keeps the screen on while somebody plays with a controller.
//! - `targets`: the buttons on the screen, for the D-pad; `keyboard`: Steam's, for text fields.
//!
//! Nothing here draws: what a player sees are the game's own screens and cursor.
//! - Here: the hooks main.rs and the menus call. Without a controller each is one check.
mod awake;
mod beside;
mod binds;
mod core;
mod device;
mod keyboard;
mod menu;
pub(crate) mod pad;
mod panel;
mod play;
mod raw;
pub mod rows;
mod settings;
mod shape;
mod steer;
mod targets;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_menu;
#[cfg(test)]
mod tests_play;

pub use self::core::{MatchView, Place, Refused};
#[cfg(test)]
pub use self::beside::spot as beside_spot;
pub use self::panel::{Can, Slot};
pub use self::play::{Ability, Field, Item, Tile, Tower};
pub use self::raw::takes_clicks;
pub use self::targets::{curtain, drawn, seen, watching};
use self::core::{Core, Now, Out};
use macroquad::input::inject;
use macroquad::prelude::*;
use settings::Settings;
use std::cell::RefCell;

#[derive(Default)]
struct State {
    core: Core,
    settings: Option<Settings>,
    asked: Asked,
    played: bool,
    keyboard: keyboard::Keyboard,
    awake: awake::Awake,
    pad_last: bool,
    /// The action whose row in the settings waits for a button.
    waiting: Option<&'static str>,
}

/// What the controller wants that isn't a click or a key.
#[derive(Default)]
pub struct Asked {
    /// The pause menu.
    pub pause: bool,
    /// This tower of the shop in hand.
    pub tower: Option<String>,
    /// This tile of the shop marked.
    pub mark: Option<usize>,
    /// The game's own words for why nothing happened.
    pub refused: Option<Refused>,
    /// Hotkeys pressed, by action.
    actions: Vec<String>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    /// Whether `asked` has anything: the one check the hotkeys make without a controller.
    static ANY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The game's own input, as `Out`.
struct GameInput<'a> { asked: &'a mut Asked }

impl Out for GameInput<'_> {
    fn pointer(&mut self, at: Vec2) { inject::pointer(at.x, at.y); }
    fn button(&mut self, down: bool) { inject::button(MouseButton::Left, down); }
    fn drop_button(&mut self) { inject::drop_button(MouseButton::Left); }
    // (The wheel as the platform reports it: hud::wheel_notches.)
    fn wheel(&mut self, notches: f32) { inject::wheel(0.0, if cfg!(windows) { notches * 120.0 } else { notches }); }
    fn key(&mut self, key: KeyCode, down: bool) { inject::key(key, down); }
    fn pause(&mut self) { self.asked.pause = true; }
    fn ask(&mut self, action: &str) { self.asked.actions.push(action.to_string()); ANY.set(true); }
    fn refuse(&mut self, why: Refused) { self.asked.refused = Some(why); }
    fn take(&mut self, tower: &str) { self.asked.tower = Some(tower.to_string()); }
    fn mark(&mut self, tile: usize) { self.asked.mark = Some(tile); }
}

/// Whether the game is what the player is using. Every program hears a controller, in front or not.
fn in_front() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc::{class, msg_send, runtime::{BOOL, NO, Object}, sel, sel_impl};
        let active: BOOL = unsafe { let app: *mut Object = msg_send![class!(NSApplication), sharedApplication]; msg_send![app, isActive] };
        if active == NO { return false; }
    }
    !miniquad::window::other_window_active() && !miniquad::window::is_minimized()
}

/// Once as every frame starts, before anything reads the input.
pub fn frame(place: Place) {
    // (Automatic runs have no player: a pad on the desk must not steer a benchmark.)
    static PLAYED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*PLAYED.get_or_init(|| std::env::var_os("RRBTD6_AUTOTEST").is_none()) { return; }
    device::start();
    let events = device::take();
    STATE.with_borrow_mut(|s| {
        // (Lost: the last one went, and what it held is still to be let go.)
        if events.is_empty() && !s.core.pads.connected() && !s.core.pads.lost && !s.core.pads.waits() && s.waiting.is_none() { return; }
        s.settings();
        let State { core, settings: Some(settings), asked, played, keyboard, awake, pad_last, waiting } = s else { return };
        // (Nothing of ours is in this frame yet: these are the mouse's and the keyboard's own.)
        if is_mouse_button_pressed(MouseButton::Left) { *waiting = None; }
        if is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some() { *pad_last = false; }
        *asked = Asked::default();
        ANY.set(false);
        core.pads.swap(settings.swaps());
        for event in events { core.pads.arrive(event); }
        core.pads.intake(core.match_play.busy(), false);
        *pad_last |= core.pads.used;
        core.mouse_last = !*pad_last;
        keyboard.frame(inject::listening(), *pad_last, get_time());
        targets::turn(core.pads.connected(), vec2(screen_width(), screen_height()), &mut core.targets, &mut core.away);
        let mut out = GameInput { asked };
        if !in_front() { core.let_go(&mut out); return; }
        if awake.due(core.pads.used, get_time()) { awake::tell(); }
        // A settings row waits for a button: that button does nothing else.
        if waiting.is_some() {
            if let Some(button) = core.listen(now(), &mut out) { s.got(button); }
            return;
        }
        // (A match has its turn in `play`, once this frame's game and camera are there. While it's
        // still loading there's none, and the pointer moves here.)
        if std::mem::take(played) && place == Place::Match { return; }
        core.step(place, &MatchView::default(), now(), settings, &mut out);
    });
}

fn now() -> Now { Now { dt: get_frame_time(), time: get_time(), size: vec2(screen_width(), screen_height()), pointer: mouse_position().into() } }

/// The controller's frame of a match, before the hotkeys and the mouse are read. What comes back
/// is for main.rs to do as the hotkeys do it.
pub fn play<F: Field>(field: impl FnOnce() -> F) -> Asked {
    STATE.with_borrow_mut(|s| {
        let State { core, settings: Some(settings), asked, played, waiting, .. } = s else { return Asked::default() };
        if waiting.is_some() || !core.pads.connected() && !core.pads.lost { return Asked::default(); }
        *played = true;
        // (What has come since the frame began: the match reads its input as late as it can.)
        for event in device::take() { core.pads.arrive(event); }
        core.pads.intake(core.match_play.busy(), true);
        if in_front() { core.play(&field(), now(), settings, &mut GameInput { asked }); }
        Asked { pause: std::mem::take(&mut asked.pause), tower: asked.tower.take(), mark: asked.mark.take(), refused: asked.refused.take(), actions: Vec::new() }
    })
}

/// Tests: an event on its way from a pad, as the thread that reads them keeps it for the next frame.
#[cfg(test)]
pub(crate) fn arrive(inbox: &mut Vec<pad::Event>, event: pad::Event) { device::add(inbox, event); }
#[cfg(test)]
pub(crate) use targets::{ahead, turn};
#[cfg(test)]
pub(crate) use shape::FEEL;

/// Where to draw the hand for this pointer: where it is, or a moment behind after a controller's jump.
pub fn hand(pointer: Vec2) -> Vec2 {
    if !watching() { return pointer; }
    STATE.with_borrow(|s| pointer + s.core.behind(get_time()))
}

/// Whether the controller pressed this action's hotkey this frame (keybinds.rs).
pub fn asked(action: &str) -> bool { ANY.get() && STATE.with_borrow(|s| s.asked.actions.iter().any(|a| a == action)) }

//! Playing with a controller (docs/dev/CONTROLLER.md: the research, the layout and the reasons).
//!
//! The controller never reaches the simulation. It moves the pointer and presses the mouse button
//! and keys the game already listens to (`macroquad::input::inject`), so a match can't tell it
//! from a mouse and a keyboard: co-op and replays get the same commands.
//!
//! - `device`: reads the pads on a thread of its own; `pad`: all of them as one, with edges.
//! - `shape`: dead zones, curves, repeat; `core`: what each button does, as events; `play`: the same
//!   in a match, which it sees through `Field` (controller_field.rs: to look at, not to touch).
//! - `binds`: which button does what in a match.
//! - `targets`: the buttons on the screen, for the D-pad; `keyboard`: Steam's, for text fields.
//!
//! Nothing here draws: what a player sees are the game's own screens and cursor.
//! - Here: the hooks main.rs and the menus call. Without a controller each is one check.
mod binds;
mod core;
mod device;
mod keyboard;
pub(crate) mod pad;
mod play;
mod settings;
mod shape;
mod targets;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_play;

pub use self::core::{MatchView, Place};
pub use self::play::{Ability, Field, Item, Tower};
pub use self::targets::{seen, watching};
use self::core::{Core, Now, Out};
use macroquad::input::inject;
use macroquad::prelude::*;
use settings::Settings;
use std::cell::RefCell;

#[derive(Default)]
struct State { core: Core, settings: Option<Settings>, asked: Asked, played: bool, drag: bool, keyboard: keyboard::Keyboard, pad_last: bool, pressed: Option<pad::Button> }

/// What the controller wants that isn't a click or a key.
#[derive(Default)]
pub struct Asked {
    /// The pause menu.
    pub pause: bool,
    /// This tower of the shop in hand.
    pub tower: Option<String>,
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
    fn take(&mut self, tower: &str) { self.asked.tower = Some(tower.to_string()); }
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
pub fn frame(root: &std::path::Path, place: Place) {
    // (Automatic runs have no player: a pad on the desk must not steer a benchmark.)
    static PLAYED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*PLAYED.get_or_init(|| std::env::var_os("RRBTD6_AUTOTEST").is_none()) { return; }
    device::start();
    let events = device::take();
    STATE.with_borrow_mut(|s| {
        if events.is_empty() && !s.core.pads.connected() { return; }
        let State { core, settings, asked, played, keyboard, pad_last, pressed, .. } = s;
        // (Nothing of ours is in this frame yet: these are the mouse's and the keyboard's own.)
        if is_mouse_button_pressed(MouseButton::Left) || get_last_key_pressed().is_some() { *pad_last = false; }
        let settings = settings.get_or_insert_with(|| Settings::load(&crate::read_settings(root)));
        *asked = Asked::default();
        ANY.set(false);
        for event in events { core.pads.apply(event); }
        *pressed = core.pads.pressed.first().filter(|b| !matches!(b, pad::Button::South | pad::Button::East));
        *pad_last |= core.pads.pressed != Default::default();
        keyboard.frame(inject::listening(), *pad_last, get_time());
        targets::turn(core.pads.connected(), vec2(screen_width(), screen_height()), &mut core.targets);
        let mut out = GameInput { asked };
        if !in_front() { core.let_go(&mut out); return; }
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
        let State { core, settings: Some(settings), asked, played, .. } = s else { return Asked::default() };
        if !core.pads.connected() && !core.pads.lost { return Asked::default(); }
        *played = true;
        if in_front() { core.play(&field(), now(), settings, &mut GameInput { asked }); }
        Asked { pause: std::mem::take(&mut asked.pause), tower: asked.tower.take(), actions: Vec::new() }
    })
}

/// Whether the controller pressed this action's hotkey this frame (keybinds.rs).
pub fn asked(action: &str) -> bool { ANY.get() && STATE.with_borrow(|s| s.asked.actions.iter().any(|a| a == action)) }

/// The Hotkeys screen: a row's text with the controller's button for it beside the key, while a
/// controller is connected.
pub fn hotkey_text(action: &str, key: &str) -> String {
    STATE.with_borrow(|s| match s.settings.as_ref().filter(|_| s.core.pads.connected()).and_then(|x| x.buttons.button(action)) {
        Some(b) if key.is_empty() => binds::name(b).to_string(),
        Some(b) => format!("{key} / {}", binds::name(b)),
        None => key.to_string(),
    })
}

/// While a row there waits for a key: a controller button pressed instead is bound and saved.
pub fn rebind(root: &std::path::Path, action: &str) -> bool {
    STATE.with_borrow_mut(|s| {
        // (Pressed this frame: `step` has been and gone, so its copy.)
        let Some(button) = s.pressed.take() else { return false };
        let Some(settings) = s.settings.as_mut() else { return false };
        settings.buttons.set(action, button);
        crate::save_setting(root, "controller", settings.to_json());
        true
    })
}

/// The Hotkeys screen's Restore button: the sheet's buttons too.
pub fn restore_buttons(root: &std::path::Path) {
    STATE.with_borrow_mut(|s| if let Some(settings) = s.settings.as_mut() {
        settings.buttons = Default::default();
        crate::save_setting(root, "controller", settings.to_json());
    });
}

/// Settings' Cursor Speed row (the game's own, `path`), shown while a controller is connected.
pub fn speed_slider(menu: &mut crate::uitree::Node, path: &str, root: &std::path::Path) {
    STATE.with_borrow_mut(|s| {
        let connected = s.core.pads.connected();
        menu.set_active(path, connected);
        if !connected { return; }
        menu.set_active(&format!("{path}/JewelBar"), false);
        let settings = s.settings.get_or_insert_with(|| Settings::load(&crate::read_settings(root)));
        let slider = format!("{path}/Slider");
        let was = s.drag;
        s.drag = (was && is_mouse_button_down(MouseButton::Left)) || menu.clicked(&slider);
        if s.drag && let Some(r) = menu.rect(&format!("{slider}/Handle Slide Area")) {
            settings.cursor_speed = ((mouse_position().0 - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
        }
        // (Saved once, as it is let go: the file isn't written for every pixel.)
        if was && !s.drag { crate::save_setting(root, "controller", settings.to_json()); }
        crate::menus::set_slider(menu, &slider, settings.cursor_speed);
        menu.set_text(&format!("{path}/PercentText"), &format!("{}%", (settings.speed() * 100.0).round()));
    });
}

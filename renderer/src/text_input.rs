//! Text-field helpers shared by the game's input fields.

use macroquad::prelude::*;
use std::cell::Cell;

/// Held this long, Backspace starts repeating, then every REPEAT seconds (as a Unity InputField /
/// the OS key repeat does).
const DELAY: f64 = 0.45;
const REPEAT: f64 = 0.035;

thread_local! {
    /// When Backspace went down, and when it last deleted.
    static HELD: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
}

/// Whether to delete a character this frame: on the press, then repeatedly while it's held.
pub fn backspace_repeat() -> bool {
    let now = get_time();
    if is_key_pressed(KeyCode::Backspace) {
        HELD.with(|h| h.set(Some((now, now))));
        return true;
    }
    if !is_key_down(KeyCode::Backspace) {
        HELD.with(|h| h.set(None));
        return false;
    }
    HELD.with(|h| match h.get() {
        Some((down, last)) if now - down >= DELAY && now - last >= REPEAT => {
            h.set(Some((down, now)));
            true
        }
        _ => false,
    })
}

/// Primary shortcut modifier held: Ctrl on every OS, plus Cmd (`Super`) on macOS.
pub fn command_down() -> bool {
    is_key_down(KeyCode::LeftControl)
        || is_key_down(KeyCode::RightControl)
        || (cfg!(target_os = "macos")
            && (is_key_down(KeyCode::LeftSuper) || is_key_down(KeyCode::RightSuper)))
}

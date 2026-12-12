//! Mod API 2 example: input events (`on_key`, `on_mouse`).
//! Press B with the mouse over the map to drop a pile of road spikes there, at most once a
//! second per player. The manifest claims B (so it no longer picks up a Heli Pilot) and asks for
//! mouse moves. In co-op every player can drop their own: the events carry the player.
#![no_std]
use rtd6_mod::{ctx, input, projectile};

/// Per player (co-op slots 0-3): the last map position under the mouse (NaN: not over the map)
/// and the tick of the last drop.
static mut AT: [(f64, f64); 4] = [(f64::NAN, f64::NAN); 4];
static mut LAST: [f64; 4] = [-1e9; 4];

#[unsafe(no_mangle)]
pub extern "C" fn on_mouse() {
    let p = input::player() as usize % 4;
    if input::action() == input::MOVE {
        let at = if input::over_map() { (input::mouse_x(), input::mouse_y()) } else { (f64::NAN, f64::NAN) };
        unsafe { AT[p] = at; }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_key() {
    if input::key() != input::KEY_B || input::action() != input::DOWN { return; }
    let p = input::player() as usize % 4;
    let ((x, y), last) = unsafe { (AT[p], LAST[p]) };
    let now = ctx::tick();
    if x.is_nan() || now - last < 60.0 { return; }
    if projectile::spawn("spikes", x, y, 0.0) != 0 { unsafe { LAST[p] = now; } }
}

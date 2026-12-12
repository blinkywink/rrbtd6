//! Mod API 2 example: the camera (`camera`, look mode, `pointer_lock`).
//! Press C: the stock camera -> an orbit around the map -> a mouse look from the map's south
//! edge (pointer locked; Escape frees the mouse) -> the stock camera. Each co-op player has
//! their own view: the key event carries the player, and the commands name them.
#![no_std]
use rtd6_mod::{camera::{self, Camera}, input};

/// The orbit: radius, height, the pitch down to the map's centre (atan(H / R)), and half a
/// degree a tick as a rotation (no sin / cos in no_std: the angle's sine and cosine are turned
/// by it each tick).
const R: f64 = 220.0;
const H: f64 = 140.0;
const PITCH: f64 = -32.47;
const COS: f64 = 0.999_961_923_064_171_3;
const SIN: f64 = 0.008_726_535_498_373_935;

/// Per co-op slot: 0 stock, 1 orbit, 2 look.
static mut MODE: [u8; 4] = [0; 4];
/// The orbit's angle (degrees from +z toward +x) and its sine and cosine; it starts south of the
/// map (-z), looking up the screen.
static mut ORBIT: (f64, f64, f64) = (180.0, 0.0, -1.0);

#[unsafe(no_mangle)]
pub extern "C" fn on_key() {
    if input::key() != input::KEY_C || input::action() != input::DOWN { return; }
    let p = input::player() % 4;
    let m = unsafe { MODE[p as usize] = (MODE[p as usize] + 1) % 3; MODE[p as usize] };
    match m {
        // (The orbit's commands come from on_tick.)
        1 => { camera::pointer_lock(false, Some(p)); }
        2 => {
            Camera::new([0.0, 12.0, -140.0]).yaw(0.0).pitch(-5.0).look(0.15, -80.0, 60.0).blend_ticks(30).player(p).send();
            camera::pointer_lock(true, Some(p));
        }
        _ => { camera::reset(Some(p)); camera::pointer_lock(false, Some(p)); }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (a, s, c) = unsafe { ORBIT };
    let (s, c) = (s * COS + c * SIN, c * COS - s * SIN);
    let a = if a + 0.5 >= 360.0 { a + 0.5 - 360.0 } else { a + 0.5 };
    unsafe { ORBIT = (a, s, c); }
    for p in 0..4u32 {
        if unsafe { MODE[p as usize] } == 1 {
            Camera::new([R * s, H, R * c]).yaw(a + 180.0).pitch(PITCH).player(p).send();
        }
    }
}

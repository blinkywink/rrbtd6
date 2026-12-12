//! predict-walk's sim module (lockstep, hashed). Each player's position moves only by the
//! segments their presentation module sends (`on_message`, untrusted: malformed or old messages
//! are ignored, and walking time is capped by a per-player budget refilled each step). Every step
//! it publishes the positions and each player's last applied message, and sends the sim camera
//! (what a player without the presentation module sees).
#![no_std]
use predict_walk_shared::{self as walk, Segment, PLAYERS};
use rtd6_mod::{camera::{self, Camera}, input, present};

static mut POS: [[f64; 2]; PLAYERS] = [walk::START; PLAYERS];
static mut SEQ: [u32; PLAYERS] = [0; PLAYERS];
static mut BUDGET: [f64; PLAYERS] = [walk::BUDGET; PLAYERS];
static mut STARTED: bool = false;

#[unsafe(no_mangle)]
pub extern "C" fn on_message() {
    let mut buf = [0u8; walk::MESSAGE];
    let Some(n) = present::message(&mut buf) else { return };
    let p = input::player() as usize;
    if n > buf.len() || p >= PLAYERS { return; }
    let mut segments = [Segment::default(); walk::MAX_SEGMENTS];
    let Some((seq, count)) = walk::decode(&buf[..n], &mut segments) else { return };
    let (pos, last, budget) = unsafe { (&mut (*core::ptr::addr_of_mut!(POS))[p], &mut (*core::ptr::addr_of_mut!(SEQ))[p], &mut (*core::ptr::addr_of_mut!(BUDGET))[p]) };
    // (Old or repeated: ignored. A rejoined presentation module continues after `last`.)
    if seq <= *last { return; }
    for s in segments[..count].iter().filter(|s| walk::moves(s.held)) {
        let dt = (s.dt as f64).min(*budget);
        *budget -= dt;
        *pos = walk::advance(*pos, s, dt);
    }
    *last = seq;
}

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (pos, seq, budget) = unsafe { (&*core::ptr::addr_of!(POS), &*core::ptr::addr_of!(SEQ), &mut *core::ptr::addr_of_mut!(BUDGET)) };
    let first = unsafe { !core::mem::replace(&mut *core::ptr::addr_of_mut!(STARTED), true) };
    let mut out = [0u8; walk::PUBLISHED];
    for p in 0..PLAYERS {
        budget[p] = (budget[p] + 1.0 / 60.0).min(walk::BUDGET);
        walk::set_player(&mut out, p, pos[p], seq[p]);
        let c = Camera::new([pos[p][0], walk::EYE, pos[p][1]]).player(p as u32).look(0.15, -80.0, 80.0);
        (if first { c.yaw(0.0).pitch(0.0) } else { c }).send();
    }
    if first { camera::pointer_lock(true, None); }
    present::publish(&out);
}

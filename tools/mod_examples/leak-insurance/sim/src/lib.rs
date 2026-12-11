//! Mod API 2 stage C example: leak insurance.
//! - Premium: every 20 bloons the towers pop (not the mod's own damage) banks 1 point, up to 10.
//!   A leak spends banked points before it costs lives (`before_leak`).
//! - Cover: no single leak costs more than 10 lives (`before_leak`).
//! - Claim: each leaked bloon pays $25 (`on_bloon_gone`, reason leaked).
//! - Shown: the banked points and the pops to the next are `publish`ed for the presentation module's
//!   line of text (present/); nothing in the game reads them back.
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use rtd6_mod::{decide, events, present};

const POPS_PER_POINT: u32 = 20;
const MAX_POINTS: u32 = 10;
const MAX_LIVES: f64 = 10.0;
const CLAIM: u32 = 25;

static POPS: AtomicU32 = AtomicU32::new(0);
static POINTS: AtomicU32 = AtomicU32::new(0);

/// What the presentation module shows: banked points, pops towards the next, pops a point costs.
fn show() { present::publish(&[POINTS.load(Relaxed) as u8, POPS.load(Relaxed) as u8, POPS_PER_POINT as u8]); }

#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    match events::reason() {
        events::POPPED if events::cause() != events::MOD => {
            let pops = POPS.load(Relaxed) + 1;
            if pops >= POPS_PER_POINT { POINTS.store((POINTS.load(Relaxed) + 1).min(MAX_POINTS), Relaxed); }
            POPS.store(pops % POPS_PER_POINT, Relaxed);
            show();
        }
        events::LEAKED => { rtd6_mod::cmd::cash(CLAIM as f64).send(); }
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let lives = events::lives().min(MAX_LIVES);
    let points = POINTS.load(Relaxed);
    let spent = (points as f64).min(lives as u32 as f64);
    POINTS.store(points - spent as u32, Relaxed);
    if lives - spent != events::lives() { decide::lives(lives - spent); }
    show();
}

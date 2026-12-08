//! Mod API 2 stage C example: leak insurance.
//! - Premium: every 20 bloons the towers pop (not the mod's own damage) adds 1 to the game's mod
//!   shield, up to 10. The shield takes leak damage before lives (after the Mana Shield).
//! - Cover: no single leak costs more than 10 lives (`before_leak`).
//! - Claim: each leaked bloon pays $25 (`on_bloon_gone`, reason leaked).
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use rtd6_mod::{decide, events, shield};

const POPS_PER_POINT: u32 = 20;
const SHIELD_CAP: f64 = 10.0;
const MAX_LIVES: f64 = 10.0;
const CLAIM: u32 = 25;

static POPS: AtomicU32 = AtomicU32::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    match events::reason() {
        events::POPPED if events::cause() != events::MOD => {
            let pops = POPS.load(Relaxed) + 1;
            if pops >= POPS_PER_POINT { shield::add(1.0, SHIELD_CAP); }
            POPS.store(pops % POPS_PER_POINT, Relaxed);
        }
        events::LEAKED => rtd6_mod::command_fmt(format_args!(r#"{{"op":"cash","amount":{CLAIM}}}"#)),
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let lives = events::lives();
    if lives > MAX_LIVES { decide::lives(MAX_LIVES); }
}

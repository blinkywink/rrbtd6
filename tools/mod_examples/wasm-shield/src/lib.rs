//! Absorbs the first five hits on any bloon, and pays $100 each round.
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use rtd6_mod::{command_fmt, decide};

static CHARGES: AtomicU32 = AtomicU32::new(5);

#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    let left = CHARGES.load(Relaxed);
    if left == 0 { return; }
    CHARGES.store(left - 1, Relaxed);
    decide::cancel();
    if left == 1 { decide::unsubscribe(); }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    command_fmt(format_args!(r#"{{"op":"cash","amount":{}}}"#, 100));
}

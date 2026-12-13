//! Mod API 2 stage D example: stacking poison (`statuses.json`).
//! - Every tower attack that lands (including status-only hits) adds a stack of poison to the
//!   bloon, credited to that tower: up to 5 stacks, each new one refreshing the 3 seconds.
//! - The game does the rest: every 0.5 s a poisoned bloon takes 1 damage per stack (cause
//!   "status", the tower gets the pops), moves at 90% speed, and its children carry the poison on.
//!   Leads are immune.
#![no_std]
use rtd6_mod::{entity, events, status};

#[unsafe(no_mangle)]
pub extern "C" fn on_hit() {
    // (Not its own ticks, nor other mods' damage.)
    let cause = events::cause();
    if cause != events::ATTACK && cause != events::ABILITY { return; }
    status::apply(entity::event_ref(), "poison", 1, 0.0, events::tower());
}

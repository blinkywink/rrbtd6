//! Status Glow, the sim module (lockstep, the same for every player): a tower's attack that lands
//! poisons the bloon. That is all the game state there is; the glow is the presentation module's.
#![no_std]
use rtd6_mod::{entity, events, status};

#[unsafe(no_mangle)]
pub extern "C" fn on_hit() {
    // (Not the poison's own ticks, nor other mods' damage.)
    if events::cause() != events::ATTACK { return; }
    status::apply(entity::event_ref(), "poison", 1, 0.0, events::tower());
}

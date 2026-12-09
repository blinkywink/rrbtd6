//! Mod API 2 example: trap bloons (`spawn_projectile`).
//! - Spike Bloon: popped, it leaves a small pile of road spikes where it was, which pop the
//!   bloons behind it.
//! - Bomb Bloon: popped, it goes off like a Bomb Shooter's bomb, popping the bloons around it.
//! Both are tinted when they appear, so they can be told apart.
#![no_std]
use rtd6_mod::{entity, events, get_number, get_str, projectile, visual};

const SPIKE: &str = "trap-bloons-SpikeBloon";
const BOMB: &str = "trap-bloons-BombBloon";

fn bloon<'a>(buf: &'a mut [u8]) -> &'a str { get_str("event.bloon", buf).unwrap_or("") }

#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_spawn() {
    let mut buf = [0u8; 48];
    let tint = match bloon(&mut buf) { SPIKE => 0x9a9a9a, BOMB => 0xff7a1a, _ => return };
    visual::Look::new().tint(tint).show(entity::event_ref());
}

#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() != events::POPPED { return; }
    let mut buf = [0u8; 48];
    let template = match bloon(&mut buf) { SPIKE => "spikes", BOMB => "bomb", _ => return };
    let (Some(x), Some(y)) = (get_number("event.x"), get_number("event.y")) else { return };
    projectile::spawn(template, x, y, 0.0);
}

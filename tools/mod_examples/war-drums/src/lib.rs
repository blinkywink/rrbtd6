//! Mod API 2 stage D example: a tower aura (`statuses.json`).
//! - Twice a second every Monkey Village drums: each other tower within 60 of it gets "drums" for
//!   a second (so it stays on while the tower is in reach), credited to the Village.
//! - The game applies it after the towers' own buffs: range x 1.25, attack cooldown x 0.75, damage
//!   and pierce x 2 on the projectiles they fire.
#![no_std]
use rtd6_mod::entity::{self, Query, Ref};
use rtd6_mod::{field, status};

const RADIUS: f64 = 60.0;

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (fx, fy) = (field("tower.x"), field("tower.y"));
    let mut villages = [0 as Ref; 16];
    let Some(n) = Query::towers().name("MonkeyVillage").run(&mut villages) else { return };
    for &v in &villages[..n.min(villages.len())] {
        let (Some(x), Some(y)) = (entity::get(v, fx), entity::get(v, fy)) else { continue };
        let mut near = [0 as Ref; 64];
        let Some(m) = Query::towers().circle(x, y, RADIUS).exclude(v).run(&mut near) else { continue };
        for &t in &near[..m.min(near.len())] {
            status::apply(t, "drums", 1, 0.0, v);
        }
    }
}

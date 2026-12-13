//! Mod API 2 stage B example: a projectile that hits a bloon turns toward the nearest other bloon
//! within reach, keeping its speed. Uses only entity calls: each step it queries the projectiles,
//! keeps each one's pierce in its own data, and when the pierce has dropped (a hit), sets the
//! velocity toward the nearest bloon that isn't the one it just turned to.
#![no_std]
use rtd6_mod::entity::{self, Query, Ref};
use rtd6_mod::fields;

fields! {
    PIERCE = "projectile.pierce", X = "projectile.x", Y = "projectile.y",
    VX = "projectile.velocity.x", VY = "projectile.velocity.y",
    BX = "bloon.x", BY = "bloon.y",
}
/// How far a projectile looks for its next bloon, and how close one must not be (it would be
/// the bloon just hit, or its child).
const REACH: f64 = 80.0;
const NEAR: f64 = 6.0;

/// Data: the pierce last seen (f64) and the bloon it last turned to.
fn load(p: Ref) -> Option<(f64, Ref)> {
    let mut b = [0u8; 16];
    (entity::data(p, &mut b)? == 16).then(|| (f64::from_le_bytes(b[..8].try_into().unwrap()), i64::from_le_bytes(b[8..].try_into().unwrap())))
}
fn save(p: Ref, pierce: f64, target: Ref) {
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&pierce.to_le_bytes());
    b[8..].copy_from_slice(&target.to_le_bytes());
    entity::set_data(p, &b);
}

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let mut shots = [0 as Ref; 128];
    let Some(n) = Query::projectiles().run(&mut shots) else { return };
    for &p in &shots[..n.min(shots.len())] {
        let (Some(pierce), Some(x), Some(y), Some(vx), Some(vy)) =
            (entity::get(p, PIERCE()), entity::get(p, X()), entity::get(p, Y()), entity::get(p, VX()), entity::get(p, VY())) else { continue };
        let Some((was, last)) = load(p) else { save(p, pierce, 0); continue };
        let mut target = last;
        if pierce < was {
            let mut near = [0 as Ref; 4];
            let found = Query::bloons().circle(x, y, REACH).exclude(last).run(&mut near).unwrap_or(0);
            for &b in &near[..found.min(near.len())] {
                let (Some(bx), Some(by)) = (entity::get(b, BX()), entity::get(b, BY())) else { continue };
                let (dx, dy) = (bx - x, by - y);
                let d = hypot(dx, dy);
                if d <= NEAR { continue; }
                let speed = hypot(vx, vy);
                entity::set(p, VX(), dx / d * speed);
                entity::set(p, VY(), dy / d * speed);
                target = b;
                break;
            }
        }
        if pierce != was || target != last { save(p, pierce, target); }
    }
}

fn hypot(x: f64, y: f64) -> f64 { rtd6_mod::sqrt(x * x + y * y) }

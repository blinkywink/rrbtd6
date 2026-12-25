//! Keeps the frame rate, not the balance: past a number of shots a second a fused tower fires
//! fewer of them, each as much stronger, so the damage in all stays the same.
use super::{each_shot, fires, usable};
use crate::data::{Proj, Tier, Weapon};

/// Shots one throw of `p` leads to, itself included.
fn made(p: &Proj, depth: u32) -> f32 {
    if depth > 5 {
        return 0.0;
    }
    let meets = p.pierce.clamp(1.0, 12.0);
    let hit: f32 = p.on_contact.iter().map(|c| {
        let n = if c.share > 0 { meets.min(c.share as f32) } else { meets };
        n * c.emission.count.max(1) as f32 * made(&c.projectile, depth + 1)
    }).sum();
    let end: f32 = p.on_exhaust.iter().map(|c| c.emission.count.max(1) as f32 * made(&c.projectile, depth + 1)).sum();
    1.0 + hit + end
}

fn per_throw(w: &Weapon) -> f32 {
    let burst = w.burst.as_ref().map_or(1, |b| b.count.max(1)) as f32;
    let one = |p: &Proj, count: u32| count.max(1) as f32 * burst * made(p, 0);
    let main = one(&w.projectile, w.emission.count);
    let alts: Vec<(f32, f32)> = w.alternate.iter().chain(&w.alternates).map(|a| (1.0 / a.interval.max(1) as f32, one(&a.projectile, a.emission.count))).collect();
    let share: f32 = alts.iter().map(|a| a.0).sum::<f32>().min(1.0);
    main * (1.0 - share) + alts.iter().map(|(s, n)| s * n).sum::<f32>()
}

/// Shots a second the tower's attacks make at most.
pub fn shots_per_second(t: &Tier) -> f32 {
    t.attacks.iter().filter(|a| usable(a)).flat_map(|a| &a.weapons).filter(|w| fires(w)).map(|w| per_throw(w) / w.rate.max(1.0 / 600.0)).sum()
}

/// The shortest time between two throws of a fused tower's weapon.
const MIN_RATE: f32 = 1.0 / 20.0;

fn thin(count: &mut u32, by: f32) -> f32 {
    let old = (*count).max(1) as f32;
    let new = (old / by).round().max(1.0);
    *count = new as u32;
    old / new
}

fn stronger(p: &mut Proj, by: f32) {
    each_shot(p, &mut |p| {
        p.damage *= by;
        p.effects.iter_mut().for_each(|e| e.damage *= by);
    });
}

/// Fits the tower under `limit` shots a second; returns the share of its shots it still makes.
pub fn limit(t: &mut Tier, limit: f32) -> f32 {
    let before = shots_per_second(t);
    for _ in 0..4 {
        let over = shots_per_second(t) / limit;
        for w in t.attacks.iter_mut().filter(|a| usable(a)).flat_map(|a| a.weapons.iter_mut()).filter(|w| fires(w)) {
            // Too fast for the frame: whatever the limit.
            let slow = (MIN_RATE / w.rate.max(1e-6)).max(1.0);
            let mut by = slow;
            w.rate *= slow;
            if over > 1.05 {
                // First what comes out of the shots, then the shots, then the pace.
                let mut left = over;
                let main = w.emission.count.max(1);
                let inner = made(&w.projectile, 0);
                if inner > 4.0 {
                    let cut = left.min(inner / 2.0);
                    for c in w.projectile.on_contact.iter_mut().chain(w.alternate.iter_mut().chain(w.alternates.iter_mut()).flat_map(|a| a.projectile.on_contact.iter_mut())) {
                        let mut k = thin(&mut c.emission.count, cut);
                        if c.share > 1 && k < cut {
                            k *= thin(&mut c.share, cut / k);
                        }
                        stronger(&mut c.projectile, k);
                    }
                    for c in &mut w.projectile.on_exhaust {
                        let k = thin(&mut c.emission.count, cut);
                        stronger(&mut c.projectile, k);
                    }
                    left = 1.0;
                }
                if left > 1.0 && main > 12 {
                    let k = thin(&mut w.emission.count, left.min(main as f32 / 12.0));
                    w.alternate.iter_mut().chain(w.alternates.iter_mut()).for_each(|a| a.emission.count = w.emission.count);
                    by *= k;
                    left /= k;
                }
                if left > 1.0 {
                    w.rate *= left;
                    by *= left;
                }
            }
            if by > 1.0 {
                stronger(&mut w.projectile, by);
                w.alternate.iter_mut().chain(w.alternates.iter_mut()).for_each(|a| stronger(&mut a.projectile, by));
            }
        }
    }
    if before > 0.0 { (shots_per_second(t) / before).min(1.0) } else { 1.0 }
}

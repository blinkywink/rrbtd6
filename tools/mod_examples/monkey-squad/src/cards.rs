//! What a level up offers.
use crate::{kinds::KINDS, random, Member, CARDS, TEAM};
use rtd6_mod::helpers;

#[derive(Clone, Copy, PartialEq)]
pub enum Card {
    None,
    /// This kind of tower joins.
    Join(u8),
    /// A member's next tier on a path, by the game's own rules for what it can still have.
    Up { who: u8, path: u8, tier: u8 },
    /// Three tier 5s of one tower (the game's rule): `who` becomes the Paragon and the others go into it.
    Paragon { who: u8, path: u8 },
    Lives(u16),
    Cash(u16),
}

/// Three different ones. A squad with room gets a teammate offered more often than not, and there's
/// always something for who's there already, if they can still have anything.
pub fn deal(team: &[Member; TEAM], n: usize, lives: f64) -> [Card; CARDS] {
    let mut pool = [(Card::None, 0u32); 3 * TEAM + 4];
    let mut len = 0;
    let mut add = |card: Card, weight: u32| if len < pool.len() { pool[len] = (card, weight); len += 1; };
    let mut ups = 0;
    for (i, m) in team[..n].iter().enumerate() {
        for path in 0..3u8 {
            if m.paragon || helpers::next_upgrade(m.id as f64, path as u32).is_none() { continue; }
            let tier = m.tiers[path as usize] + 1;
            if tier > 5 { add(Card::Paragon { who: i as u8, path }, 400); continue; }
            ups += 1;
            // (Its best path a little sooner than a new one, and who has fewest tiers a little sooner too.)
            let best = m.tiers.iter().max() == Some(&m.tiers[path as usize]) && tier > 1;
            add(Card::Up { who: i as u8, path, tier }, 10 + if best { 8 } else { 0 } + if i == 0 { 4 } else { 0 } + if m.tiers == [0; 3] { 6 } else { 0 });
        }
    }
    if n < TEAM {
        let weight = (10 * ups).max(20) / if n < 3 { 1 } else { 2 };
        for _ in 0..2 {
            let k = joiner(team, n);
            add(Card::Join(k), weight);
        }
    }
    if lives < 60.0 { add(Card::Lives(25), 24); }
    let mut out = [Card::None; CARDS];
    for i in 0..CARDS {
        let total: u32 = pool[..len].iter().map(|p| p.1).sum();
        if total == 0 { break; }
        let mut pick = (random() % total as u64) as u32;
        let Some(at) = pool[..len].iter().position(|p| if pick < p.1 { true } else { pick -= p.1; false }) else { break };
        out[i] = pool[at].0;
        for p in &mut pool[..len] { if p.0 == out[i] { p.1 = 0; } }
    }
    // (Someone is there and could get better, and all three are new faces: one makes room.)
    if ups > 0 && out.iter().all(|c| matches!(c, Card::Join(_) | Card::None)) {
        if let Some(p) = pool[..len].iter().find(|p| matches!(p.0, Card::Up { .. })) { out[CARDS - 1] = p.0; }
    }
    // Nothing left to have: a rest or some money.
    for (i, c) in out.iter_mut().enumerate() {
        if *c == Card::None { *c = match i { 0 => Card::Lives(20), 1 => Card::Cash(500), _ => Card::Lives(10) }; }
    }
    out
}
/// Someone new, mostly. A tower whose tier 5 is there already may well come again: three of them make a Paragon.
fn joiner(team: &[Member; TEAM], n: usize) -> u8 {
    if let Some(m) = team[..n].iter().find(|m| m.tiers.contains(&5)) && random() % 3 == 0 { return m.kind; }
    for _ in 0..12 {
        let k = (random() % KINDS.len() as u64) as u8;
        if !team[..n].iter().any(|m| m.kind == k) { return k; }
    }
    (random() % KINDS.len() as u64) as u8
}

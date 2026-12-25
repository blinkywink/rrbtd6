//! Tower fusion: what one tower's upgrades do to another tower's attack.
//!
//! The rule is one tower, one attack. The base keeps its own model; every upgrade of the absorbed
//! tower is compared with the tier before it (`changes::diff`), the difference becomes a list of
//! `Change`s (faster, more pierce, freezes, bursts on hit, seeks...), and each one is worked into
//! the base's own attack (`apply::build`). Nothing here fires on its own beside the base.
//!
//! No tower is named in this folder: everything is read from the tiers the game loaded, so a
//! game update, a balance mod or a custom tower is picked up without a change here. A mod's
//! `fusion` edit (`rules::Rules`) adds hand-made results on top.
//!
//! `renderer/src/game/fusion.rs` is the only user: it keeps the merged model on the tower.
pub mod apply;
pub mod changes;
pub mod does;
pub mod lag;
#[cfg(test)]
pub mod report;
pub mod rules;
#[cfg(test)]
pub(crate) mod test_data;
#[cfg(test)]
pub(crate) mod tests;

use crate::data::{Attack, Contact, Emission, Exhaust, Proj, Tier, Weapon};
use std::sync::{Arc, OnceLock};

/// One absorbed tower: what it was when it went in.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Part {
    pub tower: String,
    pub tiers: [u8; 3],
    /// Its Paragon degree (0: not a Paragon).
    #[serde(default)]
    pub degree: u32,
}

/// Where tiers are looked up: tower id and tier triple.
pub type Lookup<'a> = &'a dyn Fn(&str, [u8; 3]) -> Option<Arc<Tier>>;

/// What the upgrade tier `tier` of path `path` (tier 0: the tower itself) adds.
#[derive(Clone)]
pub struct Step {
    pub path: usize,
    pub tier: u8,
    pub changes: Vec<changes::Change>,
}

/// The state with only `path` upgraded, `k` times (a hero's is [level, 0, 0]).
fn pure(path: usize, k: u8) -> [u8; 3] {
    let mut t = [0; 3];
    t[path] = k;
    t
}

/// Everything `part` brings, in the order it is applied: the tower itself, then each path from
/// its first upgrade up. A path tier with no state of its own (a mod's combination) is skipped.
pub fn steps(part: &Part, get: Lookup) -> Vec<Step> {
    let hero = get(&part.tower, [0, 0, 0]).is_none();
    let first = if hero { 1 } else { 0 };
    let Some(base) = get(&part.tower, pure(0, first)) else { return Vec::new() };
    let mut out = vec![Step { path: 0, tier: 0, changes: changes::essence(&base) }];
    for path in 0..3 {
        let top = if part.degree > 0 { part.tiers[path].max(5) } else { part.tiers[path] };
        let mut prev = base.clone();
        for k in first + 1..=top {
            let Some(next) = get(&part.tower, pure(path, k)) else { continue };
            out.push(Step { path, tier: k, changes: changes::diff(&prev, &next) });
            prev = next;
        }
        if hero {
            break;
        }
    }
    if part.degree > 0 {
        // (A Paragon's own model shares nothing with the tower's tiers; its strength is the degree's.)
        out.push(Step { path: 3, tier: 0, changes: vec![changes::Change::Power(2.0 + part.degree as f32 / 25.0)] });
    }
    out
}

/// A shot that can hurt or affect a bloon by itself (not a carrier such as a mortar shell).
pub fn hits(p: &Proj) -> bool {
    !p.no_hit && (p.damage > 0.0 || !p.effects.is_empty() || p.psi.is_some())
}

/// The damage a shot and everything that comes out of it deal to one bloon.
pub fn worth(p: &Proj) -> f32 {
    let own = if p.no_hit { 0.0 } else { p.damage.max(0.0) + p.effects.iter().map(|e| e.damage.max(0.0)).sum::<f32>() + p.psi.map_or(0.0, |x| x[0]) };
    own + children(p).iter().map(|(_, c, e)| worth(c) * e.count.max(1) as f32).sum::<f32>()
}

/// The shots that come out of a shot, each under a name that stays the same from tier to tier.
pub fn children(p: &Proj) -> Vec<(String, &Proj, &Emission)> {
    let mut v: Vec<(String, &Proj, &Emission)> = Vec::new();
    v.extend(p.on_contact.iter().enumerate().map(|(i, c)| (format!("contact{i}"), &c.projectile, &c.emission)));
    v.extend(p.on_exhaust.iter().enumerate().map(|(i, c)| (format!("exhaust{i}"), &c.projectile, &c.emission)));
    v.extend(p.on_interval.iter().map(|c| ("interval".to_string(), &c.projectile, &c.emission)));
    v.extend(p.track_expire.iter().map(|c| ("track".to_string(), &c.projectile, &c.emission)));
    v
}

/// `f` on a shot and on everything that comes out of it.
pub fn each_shot(p: &mut Proj, f: &mut dyn FnMut(&mut Proj)) {
    f(p);
    p.on_contact.iter_mut().for_each(|c| each_shot(&mut c.projectile, f));
    p.on_exhaust.iter_mut().for_each(|c| each_shot(&mut c.projectile, f));
    if let Some(c) = &mut p.on_interval {
        each_shot(&mut c.projectile, f);
    }
    if let Some(c) = &mut p.track_expire {
        each_shot(&mut c.projectile, f);
    }
}

/// `f` on every shot of a weapon: its own, its alternates' and what comes out of them.
pub fn weapon_shots(w: &mut Weapon, f: &mut dyn FnMut(&mut Proj)) {
    each_shot(&mut w.projectile, f);
    w.alternate.iter_mut().chain(w.alternates.iter_mut()).for_each(|a| each_shot(&mut a.projectile, f));
    if let Some(p) = &mut w.emission.secondary {
        each_shot(p, f);
    }
}

/// An attack the merge may change: aimed at bloons, and not one that throws brews, spends a
/// graveyard or belongs to a spell.
pub fn usable(a: &Attack) -> bool {
    a.brew.is_none() && a.necro.is_none() && !a.spell
}
pub fn fires(w: &Weapon) -> bool {
    !w.to_bank && w.projectile.cash.is_none() && acts(&w.projectile)
}

/// A shot that does something to bloons, itself or through what comes out of it.
pub fn acts(p: &Proj) -> bool {
    hits(p) || children(p).iter().any(|(_, c, _)| acts(c))
}

/// The attack and weapon a tower is known by: the first that hurts bloons.
pub fn main_weapon(t: &Tier) -> Option<(usize, usize)> {
    t.attacks.iter().enumerate().filter(|(_, a)| usable(a)).find_map(|(i, a)| a.weapons.iter().position(fires).map(|w| (i, w)))
}

/// The picture of what a tower throws.
pub fn main_display(t: &Tier) -> Option<String> {
    let (a, w) = main_weapon(t)?;
    let p = &t.attacks[a].weapons[w].projectile;
    p.display.clone().or_else(|| hitter(p).display.clone())
}

/// The shot of a weapon that does the hitting: itself, or for a carrier (a mortar shell, a plain
/// bomb) the first thing out of it that does.
pub fn hitter(p: &Proj) -> &Proj {
    if hits(p) {
        return p;
    }
    children(p).into_iter().map(|(_, c, _)| c).find(|c| acts(c)).map_or(p, hitter)
}

const PLAIN: &str = r#"{"pierce":1,"radius":3,"damage":0,"immune":0,"speed":0,"lifespan":0.1}"#;

/// A shot with nothing on it.
pub fn plain_shot() -> Proj {
    static P: OnceLock<Proj> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str(PLAIN).expect("plain shot")).clone()
}
pub fn single() -> Emission {
    static E: OnceLock<Emission> = OnceLock::new();
    E.get_or_init(|| serde_json::from_str(r#"{"kind":"Single"}"#).expect("single emission")).clone()
}
pub fn arc(count: u32, angle: f32) -> Emission {
    Emission { kind: "Arc".into(), count, angle, ..single() }
}
pub fn contact(projectile: Proj, emission: Emission) -> Contact {
    static C: OnceLock<Contact> = OnceLock::new();
    let c = C.get_or_init(|| serde_json::from_str(&format!(r#"{{"projectile":{PLAIN},"emission":{{"kind":"Single"}}}}"#)).expect("contact"));
    Contact { projectile, emission, ..c.clone() }
}
pub fn exhaust(projectile: Proj, emission: Emission) -> Exhaust {
    static C: OnceLock<Exhaust> = OnceLock::new();
    let c = C.get_or_init(|| serde_json::from_str(&format!(r#"{{"projectile":{PLAIN},"emission":{{"kind":"Single"}}}}"#)).expect("exhaust"));
    Exhaust { projectile, emission, ..c.clone() }
}

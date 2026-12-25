//! Works a list of `Change`s into the base tower's own attack.
//!
//! The base keeps how it attacks: a ring stays a ring, a sniper stays a sniper, a blast round the
//! tower stays a blast. Each change is fitted to that (`Delivery`): more shots on a tower that
//! throws are more shots; on one that blasts, the blast throws them; on one that hits its target
//! at once, they fly out of the target.
use super::changes::{self, Change};
use super::{acts, arc, contact, each_shot, exhaust, fires, hits, lag, main_weapon, rules, steps, usable, weapon_shots, worth, Lookup, Part};
use crate::data::*;
use std::collections::HashMap;
use std::sync::Arc;

/// How the base's main shot reaches bloons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delivery {
    /// Flies out of the tower: directions and homing mean something.
    Flies,
    /// A blast or pulse round the tower.
    Bursts,
    /// Put on its target, sent along a set path or dropped somewhere: hits, but isn't steered.
    Placed,
}

pub fn delivery(w: &Weapon) -> Delivery {
    let p = &w.projectile;
    if p.instant || p.arrive.is_some() || p.no_hit || p.lightning || p.path.is_some() || p.track_travel.is_some() || p.adora.is_some() || p.silas.is_some() || p.orbit_track.is_some() || p.round_time || w.emission.kind.starts_with("Line") || w.emission.track_exit.is_some() || !w.emission.closest.is_empty() {
        Delivery::Placed
    } else if p.speed <= 0.0 {
        Delivery::Bursts
    } else {
        Delivery::Flies
    }
}

/// How an upgrade ended up on the base, for the preview and the coverage report.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    Whole,
    /// Stood in for by something close.
    Partly,
    /// Nothing the merge can use: the small bonus every upgrade gives.
    Bonus,
}

/// What one absorbed upgrade did.
#[cfg_attr(not(test), allow(dead_code))] // `path`, `listed` and `fit`: the coverage report's
#[derive(Clone, Debug)]
pub struct Did {
    pub part: usize,
    pub path: usize,
    pub tier: u8,
    pub fit: Fit,
    /// Something of it comes from the mod's own list, not from the game's data.
    pub listed: bool,
    pub words: Vec<String>,
}

pub struct Merged {
    pub tier: Tier,
    pub did: Vec<Did>,
    /// The name the latest recipe gives.
    pub name: Option<String>,
    /// Without one: the latest big upgrade it is named after (tower, path 0-2, tier).
    pub after: Option<(String, usize, u8)>,
    /// How much of the damage was moved from more shots to stronger ones (1: none).
    pub lag: f32,
}

struct Extra {
    owner: usize,
    key: String,
    shot: Proj,
    emission: Emission,
    every: f32,
}
struct Volley {
    owner: usize,
    extra: u32,
    around: bool,
    shot: Proj,
}

#[derive(Default)]
struct Sums {
    rate: f32,
    fires: f32,
    damage: f32,
    pierce: f32,
    range: f32,
    size: f32,
    speed: f32,
    life: f32,
    power: f32,
    pops: u32,
}

struct Work {
    tier: Tier,
    /// The base has an attack of its own (a farm or village takes the absorbed tower's).
    sums: Sums,
    extras: Vec<Extra>,
    volleys: Vec<Volley>,
    effects: Vec<(usize, EffectSpec)>,
    effect_rules: Vec<EffectMod>,
    tags: Vec<TagMod>,
    states: Vec<StateMod>,
    kinds: Vec<TypeMod>,
    crits: Vec<Crit>,
    /// A hand-made crit: every this many shots, this many times the damage.
    lucky: Option<(u32, f32)>,
    features: Vec<(usize, Arc<Proj>, &'static str)>,
    camo: bool,
    walls: bool,
    global: bool,
    fly: Option<Arc<Tier>>,
    delivery: Delivery,
}

/// `base` with every part absorbed, in order. `None` when neither the base nor any part attacks
/// and there is nothing else to add.
pub fn build(base_name: &str, base: &Tier, parts: &[Part], get: Lookup, rules: &rules::Rules) -> Merged {
    let mut tier = base.clone();
    let mut adopted = None;
    if main_weapon(&tier).is_none() {
        // A farm or a village: it takes the first absorbed tower's attack as its own, one attack.
        adopted = parts.iter().position(|p| own_model(p, get).is_some_and(|t| main_weapon(&t).is_some()));
        if let Some(t) = adopted.and_then(|i| own_model(&parts[i], get)) {
            tier.attacks.extend(t.attacks.iter().filter(|a| usable(a) && a.weapons.iter().any(fires)).cloned());
            tier.range = tier.range.max(t.range);
            if tier.air.is_none() {
                tier.air = t.air.clone();
                tier.air_modes = t.air_modes.clone();
                tier.pursuit_distance = t.pursuit_distance;
            }
        }
    }
    let how = main_weapon(&tier).map_or(Delivery::Flies, |(a, w)| delivery(&tier.attacks[a].weapons[w]));
    let mut w = Work {
        tier,
        sums: Sums { rate: 1.0, range: 1.0, size: 1.0, speed: 1.0, life: 1.0, power: 1.0, ..Default::default() },
        extras: Vec::new(),
        volleys: Vec::new(),
        effects: Vec::new(),
        effect_rules: Vec::new(),
        tags: Vec::new(),
        states: Vec::new(),
        kinds: Vec::new(),
        crits: Vec::new(),
        lucky: None,
        features: Vec::new(),
        camo: false,
        walls: false,
        global: false,
        fly: None,
        delivery: how,
    };
    let mut did = Vec::new();
    let (mut name, mut after) = (None, None);
    for (i, part) in parts.iter().enumerate() {
        for step in steps(part, get) {
            let mut fit = Fit::Bonus;
            let mut words = Vec::new();
            let recipes: Vec<_> = if step.path < 3 { rules.recipes_for(base_name, &part.tower, step.path, step.tier).collect() } else { Vec::new() };
            let general = !recipes.iter().any(|r| r.instead);
            // A recipe goes on top; the list of upgrades fills in what the general merge didn't find.
            let mut hand: Vec<Change> = recipes.iter().enumerate().flat_map(|(k, r)| r.add.changes(step.path.min(3) as u8 + 4 * (k as u8 + 1), get)).collect();
            if let Some(least) = rules.least(&part.tower, step.path, step.tier) {
                hand.extend(least.changes(step.path as u8, get).into_iter().filter_map(|c| missing(c, &step.changes)));
            }
            if let Some(n) = recipes.iter().rev().find_map(|r| r.name.clone()) {
                (name, after) = (Some(n), None);
            } else if step.path < 3 && step.tier >= 3 {
                (name, after) = (None, Some((part.tower.clone(), step.path, step.tier)));
            }
            for (c, by_hand) in step.changes.iter().filter(|_| general).map(|c| (c, false)).chain(hand.iter().map(|c| (c, true))) {
                if let Change::Fly(from) = c {
                    if !rules.flies(&part.tower, step.path, step.tier) {
                        continue;
                    }
                    if w.tier.air.is_some() {
                        // Already flying: a better plane makes it quicker.
                        w.sums.rate *= 0.9;
                    }
                    w.fly = Some(from.clone());
                    fit = Fit::Whole;
                    words.push(c.words());
                    continue;
                }
                // (The adopted attack already has its own tower's upgrades on it.)
                if adopted == Some(i) && !by_hand && attack_only(c) {
                    fit = Fit::Whole;
                    words.push(c.words());
                    continue;
                }
                let ok = w.take(i, c);
                if ok != Fit::Bonus {
                    words.push(c.words());
                }
                fit = match (fit, ok) {
                    (Fit::Bonus, x) => x,
                    (Fit::Whole, Fit::Partly) | (Fit::Partly, Fit::Whole) => Fit::Partly,
                    (x, _) => x,
                };
            }
            if fit == Fit::Bonus {
                w.sums.pierce += 1.0;
                w.sums.rate *= 0.95;
                words = vec!["+1 pierce, 5% faster".into()];
            }
            let mut seen: Vec<String> = Vec::new();
            words.retain(|x| !x.is_empty() && !seen.contains(x) && { seen.push(x.clone()); true });
            did.push(Did { part: i, path: step.path, tier: step.tier, fit, listed: !hand.is_empty(), words });
        }
    }
    let lag = w.finish(rules);
    let mut tier = w.tier;
    sane(&mut tier);
    Merged { tier, did, name, after, lag }
}

/// The model a part had when it was absorbed; its best single path when the data has no state for
/// the combination (or it was a Paragon).
pub fn own_model(p: &Part, get: Lookup) -> Option<Arc<Tier>> {
    get(&p.tower, p.tiers).or_else(|| {
        let path = (0..3).max_by_key(|&i| (p.tiers[i], 2 - i))?;
        get(&p.tower, super::pure(path, p.tiers[path])).or_else(|| get(&p.tower, [0; 3])).or_else(|| get(&p.tower, [1, 0, 0]))
    })
}

/// What `c` adds to the changes the general merge read off the real upgrade: nothing when one of
/// them is of the same kind, whatever its numbers.
fn missing(c: Change, real: &[Change]) -> Option<Change> {
    // What a payload is like: a blast, something that stays, something that flies.
    let like = |p: &Proj| if p.speed > 0.0 { 2 } else { i32::from(p.lifespan >= 1.0) };
    let has = |f: &dyn Fn(&Change) -> bool| real.iter().any(f);
    let found = match &c {
        Change::Payload { shot, .. } => has(&|r| matches!(r, Change::Payload { shot: o, .. } if like(o) == like(shot))),
        Change::Effect(e) => has(&|r| matches!(r, Change::Effect(o) if o.kind == e.kind && (o.mult <= 0.0) == (e.mult <= 0.0))),
        Change::Tag(m) => has(&|r| matches!(r, Change::Tag(o) if o.tag == m.tag)),
        Change::Range(_) => has(&|r| matches!(r, Change::Range(_) | Change::Global)),
        Change::Crits(..) => has(&|r| matches!(r, Change::Crit(_))),
        Change::Feature { from, names } => {
            let real: Vec<&str> = real.iter().filter_map(|r| if let Change::Feature { names, .. } = r { Some(names) } else { None }).flatten().copied().collect();
            let family = |n: &str| match n { "adora" => "seek", "push" | "wind" | "windlash" => "knockback", n => FAMILY.iter().find(|x| **x == n).copied().unwrap_or("") };
            let names: Vec<_> = names.iter().copied().filter(|n| !real.iter().any(|r| r == n || (!family(n).is_empty() && family(r) == family(n)))).collect();
            return (!names.is_empty()).then(|| Change::Feature { from: from.clone(), names });
        }
        c => has(&|r| std::mem::discriminant(r) == std::mem::discriminant(c)),
    };
    (!found).then_some(c)
}
const FAMILY: [&str; 2] = ["seek", "knockback"];

/// Changes that are only about the shots (an adopted attack has them already).
fn attack_only(c: &Change) -> bool {
    !matches!(c, Change::Trait { .. } | Change::Support(_) | Change::Zone(_) | Change::Ability(_) | Change::Cash(_) | Change::Brew(_) | Change::Power(_) | Change::Global | Change::Range(_)) && !matches!(c, Change::Payload { key, .. } if key.starts_with("crew"))
}

fn finite(x: f32, or: f32) -> f32 {
    if x.is_finite() { x } else { or }
}

/// A shot made ready to come out of another one.
fn carried(p: &Proj, e: &Emission) -> Option<(Proj, Emission)> {
    let mut p = p.clone();
    let mut e = e.clone();
    // A carrier (a mortar shell, a thrown sentry) hands over what it carries.
    for _ in 0..4 {
        if let Some(spec) = p.create_tower.first().cloned() {
            let (a, w) = main_weapon(&spec.tier)?;
            let w = &spec.tier.attacks[a].weapons[w];
            (p, e) = (w.projectile.clone(), w.emission.clone());
        } else if !hits(&p) {
            let (q, f) = super::children(&p).into_iter().find(|(_, c, _)| acts(c)).map(|(_, c, e)| (c.clone(), e.clone()))?;
            (p, e) = (q, f);
        } else {
            break;
        }
    }
    if !hits(&p) || p.cash.is_some() {
        return None;
    }
    if p.instant || p.arrive.is_some() {
        // Something put on its target: a small hit where the base's shot landed.
        p.instant = false;
        p.arrive = None;
        p.speed = 0.0;
        p.lifespan = p.lifespan.clamp(0.05, 0.2);
        p.radius = p.radius.max(6.0);
    }
    p.only_target = false;
    p.tower_bound = false;
    p.link_radius = false;
    p.range_radius = None;
    p.max_pierce = 0.0;
    if !matches!(e.kind.as_str(), "Single" | "Arc") {
        e = if e.count > 1 { arc(e.count, 360.0) } else { super::single() };
    }
    e.secondary = None;
    e.at_tower = false;
    // One shot from a hit has no direction of its own: more of them go all round.
    if e.count > 1 && p.speed > 0.0 {
        e.kind = "Arc".into();
        e.angle = 360.0;
    }
    e.count = e.count.clamp(1, 32);
    Some((p, e))
}

/// Two of the same effect on one tower: longer and stronger, not a second copy.
fn stronger(old: &mut EffectSpec, add: &EffectSpec) {
    old.lifespan = old.lifespan.max(add.lifespan) + 0.35 * old.lifespan.min(add.lifespan);
    old.damage += add.damage;
    if matches!(old.kind.as_str(), "slow" | "freeze") {
        old.mult = (old.mult * add.mult.clamp(0.5, 1.0)).max(0.02);
    } else {
        old.mult = old.mult.max(add.mult);
    }
    old.layers = if old.layers == 0 || add.layers == 0 { 0 } else { old.layers + add.layers };
    old.moabs |= add.moabs;
    for (k, x) in &add.by_class {
        let e = old.by_class.entry(k.clone()).or_insert(0.0);
        *e = e.max(*x);
    }
}

impl Work {
    fn take(&mut self, i: usize, c: &Change) -> Fit {
        let s = &mut self.sums;
        match c {
            Change::Rate(r) => s.rate *= r.clamp(0.02, 1.0),
            Change::Fires(f) => s.fires += f.clamp(0.0, 60.0),
            Change::Damage(d) => s.damage += finite(*d, 0.0),
            Change::Pierce(p) => s.pierce += finite(*p, 0.0),
            Change::Range(r) => s.range *= r.clamp(1.0, 3.0),
            Change::Size(r) => s.size *= r.clamp(1.0, 3.0),
            Change::Speed(r) => s.speed *= r.clamp(1.0, 3.0),
            Change::Life(r) => s.life *= r.clamp(1.0, 5.0),
            Change::Power(x) => s.power *= x.clamp(1.0, 100.0),
            Change::Pops(b) => s.pops |= b,
            Change::Global => self.global = true,
            Change::Camo => self.camo = true,
            Change::Walls => self.walls = true,
            Change::Shots { extra, around, shot, .. } => {
                match self.volleys.iter_mut().find(|v| v.owner == i && v.around == *around) {
                    Some(v) => {
                        v.extra += extra;
                        if worth(shot) >= worth(&v.shot) {
                            v.shot = (**shot).clone();
                        }
                    }
                    None => self.volleys.push(Volley { owner: i, extra: *extra, around: *around, shot: (**shot).clone() }),
                }
                if self.delivery != Delivery::Flies {
                    return Fit::Partly;
                }
            }
            Change::Effect(e) => match self.effects.iter_mut().find(|(_, o)| o.kind == e.kind && o.id == e.id) {
                Some((owner, o)) if *owner == i => *o = (**e).clone(),
                Some((_, o)) => stronger(o, e),
                None => self.effects.push((i, (**e).clone())),
            },
            Change::EffectRule(m) => {
                if !self.effect_rules.iter().any(|o| o.id == m.id && o.tags == m.tags) {
                    self.effect_rules.push((**m).clone());
                }
            }
            Change::Tag(m) => match self.tags.iter_mut().find(|o| o.tag == m.tag && o.all == m.all) {
                Some(o) => {
                    o.add += m.add;
                    o.mult *= m.mult.clamp(1.0, 10.0);
                }
                None => self.tags.push(m.clone()),
            },
            Change::State(m) => self.states.push(m.clone()),
            Change::Kind(m) => self.kinds.push(m.clone()),
            Change::Crit(c) => self.crits.push((**c).clone()),
            Change::Crits(every, times) => {
                // (Several add up: a crit more often, and each one's extra on top.)
                let (e, t) = self.lucky.unwrap_or((*every, 1.0));
                self.lucky = Some((e.min(*every), (t + times - 1.0).min(1000.0)));
            }
            Change::Feature { from, names } => {
                let mut fit = Fit::Whole;
                for n in names {
                    if self.delivery != Delivery::Flies && steers(n) {
                        fit = Fit::Partly;
                    }
                    self.features.push((i, from.clone(), n));
                }
                return fit;
            }
            Change::Payload { shot, emission, every, key } => {
                let Some((shot, emission)) = carried(shot, emission) else { return Fit::Bonus };
                match self.extras.iter_mut().find(|x| x.owner == i && x.key == *key) {
                    Some(x) => *x = Extra { owner: i, key: key.clone(), shot, emission, every: *every },
                    None => self.extras.push(Extra { owner: i, key: key.clone(), shot, emission, every: *every }),
                }
            }
            Change::Trait { from, names } => {
                for n in names {
                    changes::copy_trait(&mut self.tier, from, n);
                }
            }
            Change::Support(sp) => match self.tier.supports.iter_mut().find(|o| o.kind == sp.kind && o.id == sp.id) {
                // (Within one tower a later tier's version; from a second one, both add up.)
                Some(o) => {
                    o.add = if o.add == sp.add { o.add } else { o.add.max(sp.add) };
                    o.mult = if sp.kind == "rate" { o.mult.min(sp.mult) * if o.mult == sp.mult { 0.95 } else { 1.0 } } else { o.mult.max(sp.mult) };
                }
                None => {
                    let mut sp = (**sp).clone();
                    // The fused tower is inside its own aura: that is what it absorbed.
                    sp.on_self = true;
                    self.tier.supports.push(sp);
                }
            },
            Change::Zone(z) => match self.tier.zones.iter_mut().find(|o| o.id == z.id) {
                Some(o) => {
                    o.radius = o.radius.max(z.radius);
                    o.scale = if o.scale == z.scale { o.scale * 0.85 } else { o.scale.min(z.scale) };
                }
                None => self.tier.zones.push((**z).clone()),
            },
            Change::Ability(a) => {
                if !ability_ok(a) {
                    return Fit::Bonus;
                }
                match self.tier.abilities.iter_mut().find(|o| o.name == a.name) {
                    Some(o) => o.cooldown = (o.cooldown.min(a.cooldown) * 0.75).max(5.0),
                    None => {
                        let mut a = (**a).clone();
                        a.unlock = 0;
                        self.tier.abilities.push(a);
                    }
                }
            }
            Change::Brew(b) => {
                s.damage += b.damage.max(0.0);
                s.pierce += b.pierce.max(0.0);
                if b.rate > 0.0 && b.rate < 1.0 {
                    s.rate *= b.rate.max(0.3);
                }
                if b.range > 0.0 {
                    s.range *= if b.range > 1.0 { b.range.min(2.0) } else { 1.0 + b.range };
                }
                self.tags.extend(b.tag_mods.iter().cloned());
            }
            Change::Cash(c) => self.tier.round_cash += c.max(0.0),
            Change::Fly(_) => {}
        }
        Fit::Whole
    }

    fn finish(&mut self, rules: &rules::Rules) -> f32 {
        let main = main_weapon(&self.tier);
        let s = std::mem::take(&mut self.sums);
        // Range first: shots, blasts and attacks grow with the tower's circle.
        let old = self.tier.range;
        if self.global {
            self.tier.range = (old * 1.5).max(120.0);
        }
        self.tier.range = (self.tier.range * s.range.clamp(1.0, 6.0)).min(old.max(600.0));
        let grow = if old > 0.0 { self.tier.range / old } else { 1.0 };
        let Some(main) = main else { return 1.0 };
        // The faster of the two paces: shots a second add up, then each upgrade's speed counts.
        let was = self.tier.attacks[main.0].weapons[main.1].rate.max(0.001);
        let rate = (1.0 / (1.0 / was + s.fires) * s.rate).max(0.0005);
        let quick = rate / was;
        let pace = rate;
        for a in self.tier.attacks.iter_mut().filter(|a| usable(a)) {
            a.camo |= self.camo;
            a.through_walls |= self.walls;
            a.range = if a.range < 9000.0 { a.range * grow } else { a.range };
            for w in a.weapons.iter_mut().filter(|w| fires(w)) {
                w.rate *= quick;
            }
        }
        self.throw(main);
        self.load(main, pace);
        self.stats(&s, grow);
        if let Some(from) = self.fly.take() {
            self.board(&from);
        }
        lag::limit(&mut self.tier, rules.shots_per_second)
    }

    /// More shots a throw.
    fn throw(&mut self, main: (usize, usize)) {
        let how = self.delivery;
        let volleys = std::mem::take(&mut self.volleys);
        let mut spare = Vec::new();
        let w = &mut self.tier.attacks[main.0].weapons[main.1];
        for v in volleys {
            let extra = v.extra.min(200);
            if how == Delivery::Flies && matches!(w.emission.kind.as_str(), "Single" | "Arc" | "Parallel" | "Random" | "RandomArc" | "Line") {
                let e = &mut w.emission;
                let count = e.count.max(1) + extra;
                let round = v.around || (e.kind == "Arc" && e.angle >= 360.0);
                let angle = if round { 360.0 } else { e.angle.max(8.0 * (count - 1) as f32).min(150.0) };
                *e = Emission { kind: "Arc".into(), count, angle, ..e.clone() };
                continue;
            }
            // A ring of the absorbed tower's own shots (the base's, when it has none that fly).
            let shot = if v.shot.speed > 0.0 && hits(&v.shot) { v.shot } else {
                let mut p = super::hitter(&w.projectile).clone();
                if p.speed <= 0.0 {
                    p.speed = 300.0;
                    p.lifespan = 0.25;
                    p.radius = p.radius.min(6.0);
                    p.pierce = p.pierce.min(10.0);
                }
                p.on_contact.clear();
                p.on_exhaust.clear();
                p
            };
            if let Some((p, _)) = carried(&shot, &super::single()) {
                spare.push(Extra { owner: v.owner, key: "ring".into(), shot: p, emission: arc((extra + 1).min(64), 360.0), every: 0.0 });
            }
        }
        for x in spare {
            if how == Delivery::Bursts {
                w.projectile.on_exhaust.push(exhaust(x.shot, x.emission));
            } else {
                self.extras.push(x);
            }
        }
    }

    /// What the base's shots carry.
    fn load(&mut self, main: (usize, usize), pace: f32) {
        let extras = std::mem::take(&mut self.extras);
        let w = &mut self.tier.attacks[main.0].weapons[main.1];
        let mut late: Vec<(u32, i32, Vec<Contact>)> = Vec::new();
        for (k, x) in extras.into_iter().enumerate() {
            let mut e = x.emission;
            let mut shot = x.shot;
            // (Its own seeking or pierce rules came with it; the base's stats are added after.)
            let every = if x.every > 0.0 { x.every / pace } else { 1.0 };
            if every < 1.0 {
                // Faster than the base: several at once, and what is left over as damage.
                let n = (1.0 / every).min(400.0);
                let copies = (n.floor() as u32).clamp(1, 6);
                let more = n / copies as f32;
                if copies > 1 && shot.speed > 0.0 {
                    e = arc((e.count.max(1) * copies).min(32), 360.0);
                } else {
                    e.count = (e.count.max(1) * copies).min(32);
                }
                each_shot(&mut shot, &mut |p| p.damage *= more);
            }
            let flies = shot.speed > 0.0;
            let mut c = contact(shot, e);
            c.pass_on_collided = flies;
            // A shot that goes through many bloons lets go of a few, each as strong as the share
            // of the hits it stands for.
            let pierce = super::hitter(&w.projectile).pierce.max(1.0);
            c.share = 4;
            if pierce > 4.0 {
                let more = (pierce.min(20.0) / 4.0).sqrt();
                each_shot(&mut c.projectile, &mut |p| p.damage *= more);
            }
            let n = every.round().clamp(1.0, 200.0) as u32;
            if n <= 1 {
                attach(&mut w.projectile, c.clone());
                w.alternate.iter_mut().chain(w.alternates.iter_mut()).for_each(|a| attach(&mut a.projectile, c.clone()));
            } else {
                match late.iter_mut().find(|(m, _, _)| *m == n) {
                    Some((_, _, v)) => v.push(c),
                    None => late.push((n, k as i32, vec![c])),
                }
            }
        }
        if late.is_empty() {
            return;
        }
        w.alternates.extend(w.alternate.take());
        let top = w.alternates.iter().map(|a| a.priority).max().unwrap_or(0);
        // (The rarest first: two due on one throw go one after the other, the rarer one first.)
        late.sort_by_key(|(n, k, _)| (*n, *k));
        for (i, (n, _, v)) in late.into_iter().take(12).enumerate() {
            let mut p = w.projectile.clone();
            // It looks like what it carries.
            if let Some(d) = v.iter().find_map(|c| c.projectile.display.clone()).filter(|_| p.display.is_some()) {
                p.display = Some(d);
            }
            v.into_iter().for_each(|c| attach(&mut p, c));
            w.alternates.push(Alternate { interval: n, projectile: p, emission: w.emission.clone(), priority: top + 1 + i as i32 });
        }
        if w.alternates.len() == 1 {
            w.alternate = w.alternates.pop();
        }
    }

    /// Numbers and behaviours, on every shot of every attack.
    fn stats(&mut self, s: &Sums, grow: f32) {
        let mut features = std::mem::take(&mut self.features);
        // (A later tier's version of the same behaviour, from the same tower, wins.)
        let mut last: HashMap<(usize, &str), usize> = HashMap::new();
        for (k, (i, _, n)) in features.iter().enumerate() {
            last.insert((*i, n), k);
        }
        let mut k = 0;
        features.retain(|(i, _, n)| {
            k += 1;
            last[&(*i, *n)] == k - 1
        });
        let how = self.delivery;
        let mut bonus = 0.0f32;
        for a in self.tier.attacks.iter_mut().filter(|a| usable(a)) {
            for w in a.weapons.iter_mut().filter(|w| fires(w)) {
                for c in &self.crits {
                    match &mut w.crit {
                        Some(o) => {
                            o.damage = o.damage.max(c.damage) + o.damage.min(c.damage) * 0.5;
                            o.lower = o.lower.min(c.lower).max(1);
                            o.upper = o.upper.min(c.upper).max(o.lower);
                        }
                        None => w.crit = Some(c.clone()),
                    }
                }
                w.projectile.lifespan = w.projectile.lifespan.min(600.0);
                // Behaviours of the shot itself, not of what it leaves.
                let mut own = |p: &mut Proj| {
                    for (_, from, n) in &features {
                        bonus = bonus.max(feature(p, from, n, how));
                    }
                };
                own(&mut w.projectile);
                w.alternate.iter_mut().chain(w.alternates.iter_mut()).for_each(|a| own(&mut a.projectile));
                let mut deep = 0;
                weapon_shots(w, &mut |p| {
                    deep += 1;
                    if p.speed > 0.0 {
                        p.speed *= s.speed;
                        p.lifespan = (p.lifespan * grow.min(4.0) / s.speed.max(1.0) * s.life.min(3.0)).min(60.0);
                    } else if p.lifespan >= 1.0 {
                        p.lifespan = (p.lifespan * s.life).min(600.0);
                    } else if how == Delivery::Bursts && deep == 1 {
                        p.radius *= grow.min(4.0);
                    }
                    if !hits(p) {
                        return;
                    }
                    p.radius = (p.radius * s.size.min(4.0)).min(400.0);
                    p.pierce = (p.pierce + s.pierce).max(1.0);
                    if p.max_pierce > 0.0 {
                        p.max_pierce += s.pierce;
                    }
                    if s.damage > 0.0 {
                        p.damage = p.damage.max(0.0) + s.damage;
                        p.damage_model = true;
                    }
                    p.damage *= s.power;
                    p.immune &= !s.pops;
                    for m in &self.tags {
                        match p.tag_mods.iter_mut().find(|o| o.tag == m.tag && o.all == m.all) {
                            Some(o) => {
                                o.add += m.add;
                                o.mult *= m.mult.clamp(1.0, 10.0);
                            }
                            None => p.tag_mods.push(m.clone()),
                        }
                    }
                    p.state_mods.extend(self.states.iter().cloned());
                    p.type_mods.extend(self.kinds.iter().cloned());
                    for (_, e) in &self.effects {
                        match p.effects.iter_mut().find(|o| o.kind == e.kind && o.id == e.id) {
                            Some(o) => stronger(o, e),
                            None => p.effects.push(e.clone()),
                        }
                    }
                    for m in &self.effect_rules {
                        if !p.effect_mods.iter().any(|o| o.id == m.id && o.tags == m.tags) {
                            p.effect_mods.push(m.clone());
                        }
                    }
                });
            }
        }
        // A crit is a damage of its own in the data: never below twice what the shots now do.
        for w in self.tier.attacks.iter_mut().filter(|a| usable(a)).flat_map(|a| a.weapons.iter_mut()).filter(|w| fires(w)) {
            let hit = super::hitter(&w.projectile).damage.max(0.0);
            if let Some((every, times)) = self.lucky {
                let every = every.max(1);
                match &mut w.crit {
                    Some(c) => {
                        c.damage = c.damage.max(hit * times);
                        c.upper = c.upper.min(every);
                        c.lower = c.lower.min(c.upper).max(1);
                    }
                    None => w.crit = Some(Crit { damage: hit * times, lower: every, upper: every, display: None }),
                }
            }
            if let Some(c) = &mut w.crit {
                c.damage = c.damage.max(hit * 2.0);
            }
        }
        if bonus > 0.0 {
            for a in self.tier.attacks.iter_mut().filter(|a| usable(a)) {
                a.weapons.iter_mut().filter(|w| fires(w)).for_each(|w| weapon_shots(w, &mut |p| {
                    if hits(p) {
                        p.pierce += bonus;
                        p.radius *= 1.0 + 0.05 * bonus.min(10.0);
                    }
                }));
            }
        }
        // Abilities that fire shots of their own keep them; the upgrades' damage counts there too.
        for a in self.tier.abilities.iter_mut().flat_map(|a| a.activate.iter_mut()).flat_map(|x| x.attacks.iter_mut()) {
            for w in &mut a.weapons {
                weapon_shots(w, &mut |p| {
                    if hits(p) && p.damage > 0.0 {
                        p.damage = (p.damage + s.damage) * s.power;
                        p.immune &= !s.pops;
                    }
                });
            }
        }
    }

    /// The base rides the plane: it flies the plane's paths and its shots leave from the air.
    fn board(&mut self, from: &Tier) {
        let Some(air) = &from.air else { return };
        let grounded = self.tier.air.is_none();
        self.tier.air = Some(air.clone());
        self.tier.air_modes = from.air_modes.clone();
        self.tier.pursuit_distance = from.pursuit_distance;
        self.tier.hover = from.hover.clone();
        if !grounded {
            return;
        }
        for a in self.tier.attacks.iter_mut().filter(|a| usable(a)) {
            for w in &mut a.weapons {
                w.from_air = true;
                // (An "Arc" keeps the way it is aimed; anything else would leave along the plane's nose.)
                if w.emission.kind == "Single" {
                    w.emission.kind = "Arc".into();
                    w.emission.count = 1;
                }
                w.eject = [0.0, 0.0, w.eject[2]];
            }
        }
    }
}

/// Behaviours that turn or move the shot: nothing to steer on a blast or a shot put on its target.
fn steers(n: &str) -> bool {
    matches!(n, "seek" | "adora" | "rebound" | "blocker_rebound" | "accel" | "scale_damage" | "scale_over_time" | "clear_hits")
}

/// Puts one behaviour on a shot. Returns the pierce to give everywhere when it can't be had as it
/// is: the shot already does it, or can't be steered.
fn feature(p: &mut Proj, from: &Proj, n: &str, how: Delivery) -> f32 {
    if how != Delivery::Flies && steers(n) {
        return if n == "seek" || n == "adora" { 3.0 } else { 1.0 };
    }
    match n {
        "seek" | "adora" => {
            if let Some(s) = &mut p.seek {
                s.turn_rate = (s.turn_rate * 1.5).min(3600.0);
                s.distance = (s.distance * 1.5).min(9999.0);
                return 1.0;
            }
            if p.adora.is_some() {
                return 2.0;
            }
            // (Adora's homing brings its own flight: other shots get plain seeking.)
            p.seek = from.seek.clone().or_else(|| serde_json::from_str(r#"{"distance":999,"turn_rate":540,"max_angle":360,"new_targets":true}"#).ok());
            p.lifespan = p.lifespan.max(1.0);
            0.0
        }
        "retarget" => {
            match (&mut p.retarget, &from.retarget) {
                (Some(o), Some(r)) => o.max_bounces = (o.max_bounces + r.max_bounces).min(1000),
                (o @ None, Some(r)) => *o = Some(r.clone()),
                _ => return 1.0,
            }
            // A bounce takes a hit.
            p.pierce += from.retarget.as_ref().map_or(0.0, |r| r.max_bounces.min(20) as f32);
            0.0
        }
        _ if changes::has_feature(p, n) => {
            changes::copy_feature(p, from, n);
            1.0
        }
        _ => {
            changes::copy_feature(p, from, n);
            0.0
        }
    }
}

/// Where a shot lets go of what it carries: at the bloons it hits, or for a carrier at the hits
/// of what comes out of it.
fn attach(p: &mut Proj, c: Contact) {
    if hits(p) || p.on_contact.iter().any(|x| acts(&x.projectile)) {
        p.on_contact.push(c);
        return;
    }
    if let Some(x) = p.on_exhaust.iter_mut().find(|x| acts(&x.projectile)) {
        return attach(&mut x.projectile, c);
    }
    p.on_contact.push(c);
}

/// Abilities that work on any tower: not the ones that turn it into something else, move it,
/// need its own weapons by name, or open a picker of their own.
fn ability_ok(a: &Ability) -> bool {
    a.morph.is_none() && a.morph_self.is_none() && a.leap.is_none() && a.final_strike.is_none() && a.cascade.is_none() && a.burial.is_none() && a.warcry.is_none()
        && a.takedown.is_none() && a.rod_zap.is_none() && a.ammo.is_none() && a.loan.is_none() && a.switch.is_none() && a.tech_link.is_none() && !a.tech_unlink
        && !a.activate_tech && !a.door_gunner && !a.deploy && a.freeze_mines.is_none() && a.darkshift.is_none() && a.blood_sac.is_none() && a.flight_boost.is_none()
        && a.expire_after.is_none() && a.go_go.is_none() && a.place_at.is_none() && a.overclock.is_none() && a.track_charge.is_none() && a.custom_tag.is_none() && !a.hidden
}

/// Numbers no data, recipe or pile of merges may push past what the simulation can hold.
fn sane(t: &mut Tier) {
    t.range = finite(t.range, 40.0).clamp(0.0, 5000.0);
    for a in &mut t.attacks {
        a.range = finite(a.range, t.range);
        for w in &mut a.weapons {
            w.rate = finite(w.rate, 1.0).max(0.0);
            weapon_shots(w, &mut |p| {
                p.damage = finite(p.damage, 1.0).min(1e9);
                p.pierce = finite(p.pierce, 1.0).min(1e8);
                p.radius = finite(p.radius, 3.0).clamp(0.0, 2000.0);
                p.speed = finite(p.speed, 300.0).min(6000.0);
                p.lifespan = finite(p.lifespan, 1.0);
            });
        }
    }
}

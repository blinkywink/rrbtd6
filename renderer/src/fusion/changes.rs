//! What an upgrade changed, read by comparing a tier with the one before it.
use super::{acts, children, fires, hitter, main_weapon, usable, worth};
use crate::data::*;
use std::sync::Arc;

/// One thing an absorbed upgrade does to the base's attack.
#[derive(Clone)]
pub enum Change {
    /// The time between shots times this (below 1: faster).
    Rate(f32),
    /// Shots a second added (a tower's own speed, when it is absorbed).
    Fires(f32),
    Damage(f32),
    Pierce(f32),
    /// Range times this.
    Range(f32),
    /// The whole map, or as good as.
    Global,
    /// More shots a throw; `around`: in every direction.
    Shots { extra: u32, around: bool, shot: Box<Proj>, emission: Box<Emission> },
    /// The shot's (or its burst's) size times this.
    Size(f32),
    Speed(f32),
    /// How long shots and what they leave behind last, times this.
    Life(f32),
    /// Bloon properties the shots can now pop.
    Pops(u32),
    Camo,
    Walls,
    Effect(Box<EffectSpec>),
    EffectRule(Box<EffectMod>),
    Tag(TagMod),
    State(StateMod),
    Kind(TypeMod),
    Crit(Box<Crit>),
    /// Shot behaviours copied by name from the shot that has them (`FEATURES`).
    Feature { from: Arc<Proj>, names: Vec<&'static str> },
    /// Comes out of the base's shot where it hits, every `every` seconds at the absorbed
    /// tower's own pace (0: on every shot).
    /// `key` names it within the absorbed tower: a later tier's version takes the place of the last.
    Payload { shot: Box<Proj>, emission: Box<Emission>, every: f32, key: String },
    /// Tower-wide behaviours copied by name from the tier that has them (`TRAITS`).
    Trait { from: Arc<Tier>, names: Vec<&'static str> },
    Support(Box<Support>),
    Zone(Box<Zone>),
    Ability(Box<Ability>),
    /// The absorbed tower's brew, always on the fused tower itself.
    Brew(Box<Brew>),
    /// Cash at the end of each round.
    Cash(f64),
    /// The base rides the absorbed tower's plane.
    Fly(Arc<Tier>),
    /// All damage times this (a Paragon's degree).
    Power(f32),
}

/// Fields of `Proj` that work the same on any shot, and the words for each in the preview.
macro_rules! shot_features {
    ($($f:ident: $words:literal),* $(,)?) => {
        pub const FEATURES: &[(&str, &str)] = &[$((stringify!($f), $words)),*];
        /// The features `next` has and `prev` doesn't.
        fn new_features(prev: Option<&Proj>, next: &Proj) -> Vec<&'static str> {
            let mut v = Vec::new();
            $(if next.$f.is_on() && !prev.is_some_and(|p| p.$f.is_on()) { v.push(stringify!($f)); })*
            v
        }
        pub fn has_feature(p: &Proj, name: &str) -> bool {
            match name { $(stringify!($f) => p.$f.is_on(),)* _ => false }
        }
        pub fn copy_feature(to: &mut Proj, from: &Proj, name: &str) {
            match name { $(stringify!($f) => to.$f = from.$f.clone(),)* _ => {} }
        }
    };
}
shot_features! {
    seek: "seeks bloons",
    adora: "seeks bloons",
    retarget: "bounces to another bloon",
    knockback: "knocks bloons back",
    push: "pushes bloons back",
    wind: "blows bloons back",
    windlash: "blows bloons back",
    chill: "chills bloons",
    chill_nearby: "chills nearby bloons",
    chill_shrapnel: "chilled bloons burst into ice",
    galvanize: "stuns bloons with electricity",
    galvanize_chain: "electricity jumps between bloons",
    pct_max: "hurts big bloons by their size",
    morph_to: "shrinks bloons",
    distribute_set: "damage carries into the bloons inside",
    decamo: "removes camo",
    cleanse_regrow: "removes regrow",
    cleanse_fortified: "removes fortified",
    cleanse_lead: "removes lead",
    cleanse_more: "strips bloon properties",
    remove_effects: "clears bloon buffs",
    add_tags: "marks bloons",
    ab_mods: "effects last longer",
    clear_hits: "can hit the same bloon again",
    refresh_pierce: "never wears out",
    scale_damage: "hits harder the longer it flies",
    scale_over_time: "grows as it flies",
    rebound: "bounces off the edges",
    blocker_rebound: "bounces off walls",
    accel: "speeds up",
    cash_damage: "hits harder the more cash you have",
    wrath: "hits harder the more bloons are around",
    freeze_others: "freezes",
}

macro_rules! tower_traits {
    ($($f:ident: $words:literal),* $(,)?) => {
        pub const TRAITS: &[(&str, &str)] = &[$((stringify!($f), $words)),*];
        fn new_traits(prev: Option<&Tier>, next: &Tier) -> Vec<&'static str> {
            let mut v = Vec::new();
            $(if next.$f.is_on() && (prev.is_none_or(|p| !p.$f.is_on()) || prev.is_some_and(|p| next.$f.more_than(&p.$f))) { v.push(stringify!($f)); })*
            v
        }
        pub fn copy_trait(to: &mut Tier, from: &Tier, name: &str) {
            match name { $(stringify!($f) => to.$f.merge(&from.$f),)* _ => {} }
        }
    };
}
tower_traits! {
    discount_zones: "nearby upgrades cost less",
    cashback: "gives cash back",
    cashback_more: "gives cash back",
    collect_zone: "collects cash",
    collect_zone_more: "collects cash",
    skim: "earns cash from bloons",
    cash_zones: "bloons nearby are worth more",
    round_lives: "gives lives each round",
    bonus_lives: "gives lives each round",
    round_start_rate: "attacks faster as a round starts",
    vigilante: "attacks faster after a leak",
    blowback: "stronger winds",
    ignore_zone: "nearby bloons lose immunities",
    grow_block: "stops regrow",
    freeze_water: "freezes water",
    free_tower: "makes towers cheaper",
    moab_shove: "holds back MOABs",
    hex: "hexes MOABs",
    round_speed: "attacks faster every round",
    damage_speed: "attacks faster as it does damage",
    detect_camo: "sees camo",
    sellback: "sells for more",
    trade_empire: "earns with merchant ships",
    spirit: "thorns grow along the track",
    comanche: "calls in helicopters",
    preempt: "strikes MOABs as they appear",
}

/// "This behaviour is there", for the kinds of field it is stored in.
trait On: Clone {
    fn is_on(&self) -> bool;
    fn more_than(&self, _prev: &Self) -> bool {
        false
    }
    fn merge(&mut self, from: &Self) {
        *self = from.clone();
    }
}
impl<T: Clone> On for Option<T> {
    fn is_on(&self) -> bool {
        self.is_some()
    }
}
impl<T: Clone> On for Vec<T> {
    fn is_on(&self) -> bool {
        !self.is_empty()
    }
    fn more_than(&self, prev: &Self) -> bool {
        self.len() > prev.len()
    }
    fn merge(&mut self, from: &Self) {
        self.extend(from.iter().cloned());
    }
}
impl On for bool {
    fn is_on(&self) -> bool {
        *self
    }
}
impl On for f32 {
    fn is_on(&self) -> bool {
        *self > 0.0
    }
    fn more_than(&self, prev: &Self) -> bool {
        self > prev
    }
    fn merge(&mut self, from: &Self) {
        *self += *from;
    }
}
impl On for f64 {
    fn is_on(&self) -> bool {
        *self > 0.0
    }
    fn more_than(&self, prev: &Self) -> bool {
        self > prev
    }
    fn merge(&mut self, from: &Self) {
        *self += *from;
    }
}

/// Merges changes of one kind so that a tier with the same +1 on five shots gives +1 once.
#[derive(Default)]
struct Found {
    rate: f32,
    damage: f32,
    pierce: f32,
    size: f32,
    speed: f32,
    life: f32,
    pops: u32,
    rest: Vec<Change>,
}
impl Found {
    fn done(self) -> Vec<Change> {
        let mut v = Vec::new();
        if self.rate > 0.0 && self.rate < 0.999 {
            v.push(Change::Rate(self.rate));
        }
        if self.damage > 0.0 {
            v.push(Change::Damage(self.damage));
        }
        if self.pierce > 0.0 {
            v.push(Change::Pierce(self.pierce));
        }
        for (x, f) in [(self.size, Change::Size as fn(f32) -> Change), (self.speed, Change::Speed), (self.life, Change::Life)] {
            if x > 1.001 {
                v.push(f(x));
            }
        }
        if self.pops != 0 {
            v.push(Change::Pops(self.pops));
        }
        v.extend(self.rest);
        v
    }
}

fn ratio(next: f32, prev: f32) -> f32 {
    if prev > 0.0 && next.is_finite() && prev.is_finite() { next / prev } else { 1.0 }
}

/// An explosion, wall or pile rather than a shot in flight.
fn still(p: &Proj) -> bool {
    p.speed <= 0.0 && p.path.is_none()
}

fn effect_stronger(next: &EffectSpec, prev: &EffectSpec) -> bool {
    let slows = |k: &str| matches!(k, "slow" | "glue" | "freeze");
    next.lifespan > prev.lifespan
        || next.damage > prev.damage
        || (prev.interval > 0.0 && next.interval < prev.interval)
        || (prev.layers != 0 && (next.layers == 0 || next.layers > prev.layers))
        || (next.moabs && !prev.moabs)
        || (slows(&next.kind) && next.mult < prev.mult)
        || (!slows(&next.kind) && next.mult > prev.mult)
        || next.by_class.len() > prev.by_class.len()
}

/// What `next`'s shot does that `prev`'s didn't, into `out` (`prev` None: all of it).
fn shot_diff(prev: &Proj, next: &Proj, out: &mut Found, depth: u32, at: &str) {
    out.damage = out.damage.max(next.damage - prev.damage);
    if !(prev.no_hit || next.no_hit) {
        out.pierce = out.pierce.max(next.pierce - prev.pierce);
    }
    out.size = out.size.max(ratio(next.radius, prev.radius));
    if !still(next) && !still(prev) {
        out.speed = out.speed.max(ratio(next.speed, prev.speed));
    }
    // (A faster shot with a shorter life reaches as far: its reach is the attack's range.)
    if still(next) == still(prev) {
        out.life = out.life.max(ratio(next.lifespan * next.speed.max(1.0), prev.lifespan * prev.speed.max(1.0)));
    }
    out.pops |= prev.immune & !next.immune;
    for m in &next.tag_mods {
        let old = prev.tag_mods.iter().find(|o| o.tag == m.tag);
        if old.is_none_or(|o| m.add > o.add || m.mult > o.mult) {
            let mut m = m.clone();
            if let Some(o) = old {
                m.add -= o.add;
                m.mult = ratio(m.mult, o.mult).max(1.0);
            }
            out.rest.push(Change::Tag(m));
        }
    }
    for m in &next.state_mods {
        if !prev.state_mods.iter().any(|o| o.state == m.state && o.states == m.states && o.add >= m.add && o.mult >= m.mult) {
            out.rest.push(Change::State(m.clone()));
        }
    }
    for m in &next.type_mods {
        if !prev.type_mods.iter().any(|o| o.id == m.id && o.add >= m.add && o.mult >= m.mult) {
            out.rest.push(Change::Kind(m.clone()));
        }
    }
    effects_diff(&prev.effects, next, out);
    let names = new_features(Some(prev), next);
    if !names.is_empty() {
        out.rest.push(Change::Feature { from: Arc::new(next.clone()), names });
    }
    if depth > 4 {
        return;
    }
    let old = children(prev);
    for (key, shot, emission) in children(next) {
        let name = format!("{at}{key}");
        match old.iter().find(|(k, _, _)| *k == key) {
            Some((_, o, oe)) => {
                shot_diff(o, shot, out, depth + 1, &name);
                if emission.count > oe.count {
                    out.rest.push(payload(shot, emission, 0.0, name));
                }
            }
            None if acts(shot) => out.rest.push(payload(shot, emission, 0.0, name)),
            None => {}
        }
    }
}

fn effects_diff(prev: &[EffectSpec], next: &Proj, out: &mut Found) {
    for e in &next.effects {
        let old = prev.iter().find(|o| o.kind == e.kind && o.id == e.id);
        if old.is_none_or(|o| effect_stronger(e, o)) {
            out.rest.push(Change::Effect(Box::new(e.clone())));
            for m in next.effect_mods.iter().filter(|m| m.id == e.id) {
                out.rest.push(Change::EffectRule(Box::new(m.clone())));
            }
        }
    }
}

fn throws(w: &Weapon) -> u32 {
    let e = &w.emission;
    e.count.max(1) * w.burst.as_ref().map_or(1, |b| b.count.max(1))
}

fn weapon_diff(prev: &Weapon, next: &Weapon, out: &mut Found) {
    let r = ratio(next.rate, prev.rate);
    if r > 0.0 && (out.rate == 0.0 || r < out.rate) {
        out.rate = r;
    }
    let (a, b) = (throws(prev), throws(next));
    if b > a {
        out.rest.push(Change::Shots { extra: b - a, around: next.emission.angle >= 360.0, shot: Box::new(next.projectile.clone()), emission: Box::new(next.emission.clone()) });
    }
    if let Some(c) = &next.crit {
        if prev.crit.as_ref().is_none_or(|o| c.damage > o.damage || c.upper < o.upper) {
            out.rest.push(Change::Crit(Box::new(c.clone())));
        }
    }
    for (i, a) in next.alternate.iter().chain(&next.alternates).enumerate() {
        let old = prev.alternate.iter().chain(&prev.alternates).nth(i);
        match old {
            Some(o) => shot_diff(&o.projectile, &a.projectile, out, 1, &format!("alt{i}")),
            None if acts(&a.projectile) => out.rest.push(payload(&a.projectile, &a.emission, next.rate * a.interval.max(1) as f32, format!("{}alt{i}", next.name))),
            None => {}
        }
    }
    shot_diff(&prev.projectile, &next.projectile, out, 0, "");
}

/// A weapon's own name, or its place when the data gives none.
fn weapon_key(a: &Attack, i: usize, w: &Weapon, j: usize) -> String {
    let or = |s: &str, k: usize| if s.is_empty() { k.to_string() } else { s.to_string() };
    format!("{}/{}", or(&a.model_name, i), or(&w.name, j))
}

/// A whole weapon as something the base's shots carry.
pub fn payload(shot: &Proj, emission: &Emission, every: f32, key: String) -> Change {
    Change::Payload { shot: Box::new(shot.clone()), emission: Box::new(emission.clone()), every, key }
}
/// Everything a made-up shot (a recipe's) does, as if an upgrade had added it.
pub fn shot_adds(p: &Proj) -> Vec<Change> {
    let mut out = Found::default();
    shot_diff(&super::plain_shot(), p, &mut out, 0, "");
    out.done()
}

/// The shot of a sub-tower a weapon builds (a sentry, a pet): it fires from the base's shots,
/// so there is still only one tower.
fn crew(spec: &SubTowerSpec, out: &mut Vec<Change>) {
    if let Some((a, w)) = main_weapon(&spec.tier) {
        let w = &spec.tier.attacks[a].weapons[w];
        out.push(payload(&w.projectile, &w.emission, w.rate, format!("crew{}", spec.name)));
    }
}

fn cash_per_round(t: &Tier) -> f64 {
    let farm: f64 = t.attacks.iter().flat_map(|a| &a.weapons).filter_map(|w| {
        let c = w.projectile.cash.as_ref()?;
        let n = w.per_round.map_or(1.0, |n| n as f64) * w.emission.count.max(1) as f64;
        Some(n * ((c.min + c.max) * 0.5 + c.bonus).max(0.0) as f64)
    }).sum();
    farm + t.round_cash.max(0.0)
}

fn created(w: &Weapon) -> Vec<&Arc<SubTowerSpec>> {
    let mut v: Vec<_> = w.projectile.create_tower.iter().collect();
    for (_, c, _) in children(&w.projectile) {
        v.extend(c.create_tower.iter());
    }
    v
}

fn support_better(n: &Support, o: &Support) -> bool {
    n.add > o.add || (n.kind == "rate" && n.mult < o.mult) || (n.kind != "rate" && n.mult > o.mult)
}

/// What changed for the tower as a whole.
fn tower_diff(prev: Option<&Tier>, next: &Tier, out: &mut Vec<Change>) {
    let names = new_traits(prev, next);
    if !names.is_empty() {
        out.push(Change::Trait { from: Arc::new(next.clone()), names });
    }
    for s in &next.supports {
        let old = prev.and_then(|p| p.supports.iter().find(|o| o.kind == s.kind && o.id == s.id));
        if old.is_none_or(|o| support_better(s, o)) {
            out.push(Change::Support(Box::new(s.clone())));
        }
    }
    for z in &next.zones {
        let old = prev.and_then(|p| p.zones.iter().find(|o| o.id == z.id));
        if old.is_none_or(|o| z.scale < o.scale || z.radius > o.radius) {
            out.push(Change::Zone(Box::new(z.clone())));
        }
    }
    for a in &next.abilities {
        let old = prev.and_then(|p| p.abilities.iter().find(|o| o.name == a.name));
        if old.is_none_or(|o| a.cooldown < o.cooldown || a.activate.len() > o.activate.len()) {
            out.push(Change::Ability(Box::new(a.clone())));
        }
    }
    for b in next.attacks.iter().filter_map(|a| a.brew.as_ref()) {
        let old = prev.and_then(|p| p.attacks.iter().filter_map(|a| a.brew.as_ref()).find(|o| o.kind == b.kind));
        if old.is_none_or(|o| b.damage > o.damage || b.pierce > o.pierce || b.rate != o.rate || b.range > o.range || b.id != o.id) {
            out.push(Change::Brew(Box::new(b.clone())));
        }
    }
    let (was, now) = (prev.map_or(0.0, cash_per_round), cash_per_round(next));
    if now > was {
        out.push(Change::Cash(now - was));
    }
    let subs = |t: &Tier| -> Vec<Arc<SubTowerSpec>> {
        let mut v: Vec<_> = t.pets.to_vec();
        v.extend(t.attacks.iter().flat_map(|a| a.weapons.iter()).flat_map(created).cloned());
        v
    };
    let old: Vec<_> = prev.map(subs).unwrap_or_default();
    let mut seen: Vec<String> = Vec::new();
    for s in subs(next) {
        let better = old.iter().find(|o| o.name == s.name).is_none_or(|o| tier_worth(&s.tier) > tier_worth(&o.tier) * 1.001);
        if better && !seen.contains(&s.name) {
            seen.push(s.name.clone());
            crew(&s, out);
        }
    }
}

/// Damage a second, roughly: enough to tell a better version of a sub-tower.
pub fn tier_worth(t: &Tier) -> f32 {
    t.attacks.iter().filter(|a| usable(a)).flat_map(|a| &a.weapons).filter(|w| fires(w)).map(|w| {
        worth(&w.projectile) * throws(w) as f32 * hitter(&w.projectile).pierce.clamp(1.0, 50.0) / w.rate.max(0.02)
    }).sum()
}

/// What the tower itself, with no upgrades, does to the base that absorbs it.
pub fn essence(t: &Tier) -> Vec<Change> {
    let mut v = Vec::new();
    let mut out = Found::default();
    if let Some((ai, wi)) = main_weapon(t) {
        let (a, w) = (&t.attacks[ai], &t.attacks[ai].weapons[wi]);
        let hit = hitter(&w.projectile);
        out.damage = hit.damage.max(0.0);
        // (A blast's pierce is how many bloons it covers, not how far it goes: only part of it.)
        out.pierce = if hit.pierce > 10.0 { 10.0 + (hit.pierce - 10.0).min(1000.0) * 0.1 } else { hit.pierce.max(0.0) }.round();
        out.pops = !hit.immune;
        effects_diff(&[], hit, &mut out);
        let names = new_features(None, &w.projectile);
        if !names.is_empty() {
            out.rest.push(Change::Feature { from: Arc::new(w.projectile.clone()), names });
        }
        for (key, shot, emission) in children(&w.projectile) {
            if acts(shot) {
                out.rest.push(payload(shot, emission, 0.0, key));
            }
        }
        for m in &hit.tag_mods {
            out.rest.push(Change::Tag(m.clone()));
        }
        if throws(w) > 1 {
            out.rest.push(Change::Shots { extra: throws(w) - 1, around: w.emission.angle >= 360.0, shot: Box::new(w.projectile.clone()), emission: Box::new(w.emission.clone()) });
        }
        // A trap or pile stays where the shot lands.
        if a.track_target.is_some() && still(&w.projectile) || w.projectile.round_time {
            out.rest.push(payload(&w.projectile, &w.emission, w.rate, "left".into()));
        }
        if let Some(c) = &w.crit {
            out.rest.push(Change::Crit(Box::new(c.clone())));
        }
        if w.rate > 0.0 {
            v.push(Change::Fires(0.35 / w.rate.max(0.03)));
        }
        if a.camo {
            v.push(Change::Camo);
        }
        if a.through_walls {
            v.push(Change::Walls);
        }
        for (i, b) in t.attacks.iter().enumerate().filter(|(_, b)| usable(b)) {
            for (j, x) in b.weapons.iter().enumerate().filter(|(_, x)| fires(x)) {
                if (i, j) != (ai, wi) {
                    out.rest.push(payload(&x.projectile, &x.emission, x.rate, weapon_key(b, i, x, j)));
                }
            }
        }
    }
    v.splice(0..0, out.done());
    if t.global {
        v.push(Change::Global);
    } else {
        v.push(Change::Range(1.1));
    }
    tower_diff(None, t, &mut v);
    v
}

/// What `next` does that `prev`, the tier before it, didn't.
pub fn diff(prev: &Tier, next: &Tier) -> Vec<Change> {
    let mut out = Found::default();
    let mut v = Vec::new();
    let mut paired: Vec<(usize, usize)> = Vec::new();
    for (i, a) in next.attacks.iter().enumerate().filter(|(_, a)| usable(a)) {
        // The same attack: by its name, else by its place.
        let old = prev.attacks.iter().position(|o| !a.model_name.is_empty() && o.model_name == a.model_name).or_else(|| (i < prev.attacks.len() && prev.attacks[i].model_name.is_empty()).then_some(i));
        for (j, w) in a.weapons.iter().enumerate().filter(|(_, w)| fires(w)) {
            let was = old.and_then(|o| {
                let ws = &prev.attacks[o].weapons;
                ws.iter().position(|x| !w.name.is_empty() && x.name == w.name).or_else(|| (j < ws.len() && (ws[j].name.is_empty() || ws.len() == a.weapons.len())).then_some(j)).map(|k| (o, k))
            });
            match was.filter(|k| !paired.contains(k) && fires(&prev.attacks[k.0].weapons[k.1])) {
                Some(k) => {
                    paired.push(k);
                    weapon_diff(&prev.attacks[k.0].weapons[k.1], w, &mut out);
                }
                // A weapon the tower didn't have: the base's shots carry what it fires.
                None => out.rest.push(payload(&w.projectile, &w.emission, w.rate, weapon_key(a, i, w, j))),
            }
        }
    }
    // An upgrade that swaps the attack for another one: the new shot is in the list above; its
    // extra strength counts too.
    if let (Some((a, b)), Some((c, d))) = (main_weapon(prev), main_weapon(next)) {
        let (o, n) = (&prev.attacks[a], &next.attacks[c]);
        if n.camo && !o.camo {
            v.push(Change::Camo);
        }
        if n.through_walls && !o.through_walls {
            v.push(Change::Walls);
        }
        if !paired.contains(&(a, b)) && out.damage <= 0.0 {
            out.damage = (hitter(&n.weapons[d].projectile).damage - hitter(&o.weapons[b].projectile).damage).max(0.0);
        }
    }
    let r = ratio(next.range, prev.range);
    if next.global && !prev.global {
        v.push(Change::Global);
    } else if r > 1.001 {
        v.push(Change::Range(r));
    }
    if next.air.is_some() {
        v.push(Change::Fly(Arc::new(next.clone())));
    }
    v.splice(0..0, out.done());
    tower_diff(Some(prev), next, &mut v);
    v
}

fn trim(x: f32) -> String {
    let s = format!("{x:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}
fn percent(x: f32) -> String {
    format!("{}%", ((x - 1.0) * 100.0).round() as i32)
}

impl Change {
    /// A few plain words for the preview and the coverage report.
    pub fn words(&self) -> String {
        match self {
            Change::Rate(r) => format!("{} faster", percent(1.0 / r.max(0.001))),
            Change::Fires(_) => "attacks faster".into(),
            Change::Damage(d) => format!("+{} damage", trim(*d)),
            Change::Pierce(p) => format!("+{} pierce", trim(*p)),
            Change::Range(r) => format!("{} more range", percent(*r)),
            Change::Global => "reaches the whole map".into(),
            Change::Shots { extra, around: true, .. } => format!("fires {} ways", extra + 1),
            Change::Shots { extra, .. } => format!("+{extra} shots"),
            Change::Size(r) => format!("{} bigger shots", percent(*r)),
            Change::Speed(r) => format!("{} faster shots", percent(*r)),
            Change::Life(r) => format!("shots last {} longer", percent(*r)),
            Change::Pops(_) => "pops more bloon types".into(),
            Change::Camo => "sees camo".into(),
            Change::Walls => "shoots through walls".into(),
            Change::Effect(e) => match e.kind.as_str() {
                "freeze" => "freezes bloons".into(),
                "slow" if e.glue > 0 => "glues bloons".into(),
                "slow" => "slows bloons".into(),
                "dot" => "keeps hurting bloons".into(),
                "stun" => "stuns bloons".into(),
                k => format!("puts {k} on bloons"),
            },
            Change::EffectRule(_) => "effects reach more bloons".into(),
            Change::Tag(m) => format!("extra damage to {}", m.tag),
            Change::State(m) => format!("extra damage to {} bloons", if m.state.is_empty() { "affected" } else { &m.state }),
            Change::Kind(m) => format!("extra damage to {}", m.id),
            Change::Crit(_) => "critical hits".into(),
            Change::Feature { names, .. } => words_of(FEATURES, names),
            Change::Trait { names, .. } => words_of(TRAITS, names),
            Change::Payload { every, .. } if *every <= 0.0 => "shots burst on hit".into(),
            Change::Payload { .. } => "some shots carry another attack".into(),
            Change::Support(_) => "helps towers nearby".into(),
            Change::Zone(_) => "slows bloons nearby".into(),
            Change::Ability(a) => format!("ability: {}", a.name),
            Change::Brew(_) => "always brewed".into(),
            Change::Cash(c) => format!("+${} a round", c.round()),
            Change::Fly(_) => "flies".into(),
            Change::Power(x) => format!("{} times the damage", trim(*x)),
        }
    }
}
fn words_of(list: &[(&str, &str)], names: &[&'static str]) -> String {
    let mut v: Vec<&str> = names.iter().filter_map(|n| list.iter().find(|(k, _)| k == n).map(|(_, w)| *w)).collect();
    v.dedup();
    v.join(", ")
}
/// Words for a whole step.
pub fn hits_words(v: &[Change]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in v.iter().map(Change::words).filter(|w| !w.is_empty()) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

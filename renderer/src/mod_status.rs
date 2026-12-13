//! Mod API 2 stage D (`docs/dev/research/mod-api-v2.md` section 3): engine-tracked statuses.
//!
//! A mod declares its statuses in its manifest (`Decl`); `content::compile` puts them in the game
//! JSON (`mod_statuses`, with the mod's id), so co-op peers get the same list (`Game::mod_statuses`,
//! a status's key is its index there). A status on an entity is a `Status` in the mod's own slot
//! (`mod_refs::Slot` whose owner is the bare mod id, next to its scripts' slots): it is hashed,
//! copied to bloon children and kept through tower upgrades with the rest of the slots. Each
//! carries its declaration's modifiers (`Fx`), so movement and damage read them off the entity.
//! `Game::mod_status_step` ticks and ends them at the step boundary.
use serde::{Deserialize, Serialize};

/// Per mod: status types. Per entity per mod: statuses on it at once.
pub const MAX_TYPES: usize = 32;
pub const PER_ENTITY: usize = 16;
pub const MAX_STACKS: u32 = 1000;
/// Statuses removed by scripts waiting for their `on_status_end`; more get none.
pub const MAX_ENDED: usize = 16384;
const MAX_SECS: f64 = 3600.0;
const ID_LEN: usize = 32;

/// `apply`'s further status codes (after `mod_refs`'s ok, gone, invalid).
pub const IMMUNE: u32 = 3;
pub const FULL: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reapply {
    /// Stacks the larger of the two, time left the new duration.
    #[default]
    Refresh,
    /// Stacks added (up to `max_stacks`), time left the new duration.
    AddRefresh,
    /// Stacks the larger, time left the longer.
    Longest,
    /// Nothing changes.
    Ignore,
}

/// Modifiers while the status is on: once whatever its stacks, or per stack (`Decl::per_stack`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Modify {
    /// Bloons: speed x this; damage taken (+ add) x mult.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub damage_taken_add: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub damage_taken_mult: Option<f64>,
    /// Towers, after native buffs: range, attack cooldown (below 1 is faster), damage and pierce,
    /// each x this.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub range: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub rate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub damage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub pierce: Option<f64>,
}

fn one() -> u32 { 1 }
fn is_one(v: &u32) -> bool { *v == 1 }

/// A manifest's status declaration.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Decl {
    pub id: String,
    /// "bloon" or "tower".
    pub on: String,
    /// Seconds a status lasts when `apply` gives none.
    pub duration: f64,
    #[serde(default = "one", skip_serializing_if = "is_one")] pub max_stacks: u32,
    #[serde(default)] pub reapply: Reapply,
    /// Seconds between ticks (0: none); each tick deals this x stacks (bloons).
    #[serde(default, skip_serializing_if = "is_zero")] pub tick: f64,
    #[serde(default, skip_serializing_if = "is_zero_u")] pub tick_damage_per_stack: u32,
    /// Bloon children get it too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub inherit: bool,
    /// Bloon properties (`IMMUNITY`) that never take it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub immune: Vec<String>,
    #[serde(default)] pub modify: Modify,
    /// `modify` applies once for every stack (`fx_for`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub per_stack: bool,
    /// What is drawn while it is on (`mod_visual`; never part of a `Status`, so never hashed).
    #[serde(default, skip_serializing_if = "Option::is_none")] pub visual: Option<crate::mod_visual::Visual>,
    /// The mod it belongs to: set by `content::compile`, never in a manifest.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub owner: String,
}
fn is_zero(v: &f64) -> bool { *v == 0.0 }
fn is_zero_u(v: &u32) -> bool { *v == 0 }

/// `immune`'s names: `query`'s `has` bits (`mod_refs`).
pub const IMMUNITY: [(&str, u32); 9] = [("lead", crate::mod_refs::LEAD), ("black", crate::mod_refs::BLACK), ("white", crate::mod_refs::WHITE),
    ("purple", crate::mod_refs::PURPLE), ("frozen", crate::mod_refs::FROZEN),
    ("camo", crate::mod_refs::CAMO), ("fortified", crate::mod_refs::FORTIFIED), ("regrow", crate::mod_refs::REGROW), ("moab", crate::mod_refs::MOAB)];

/// Seconds as whole steps (at least 1).
pub fn steps(secs: f64) -> u64 { (secs * crate::game::FPS as f64).round().max(1.0) as u64 }

impl Decl {
    pub fn bloon(&self) -> bool { self.on == "bloon" }
    pub fn immune_bits(&self) -> u32 {
        self.immune.iter().map(|n| IMMUNITY.iter().find(|i| i.0 == n).map_or(0, |i| i.1)).fold(0, |m, b| m | b)
    }
    /// The modifiers and flags each instance carries.
    pub fn fx(&self) -> Fx {
        let m = &self.modify;
        let f = |v: Option<f64>, d: f32| v.map_or(d, |v| v as f32);
        Fx { speed: f(m.speed, 1.0), taken_add: f(m.damage_taken_add, 0.0), taken_mult: f(m.damage_taken_mult, 1.0),
            range: f(m.range, 1.0), rate: f(m.rate, 1.0), damage: f(m.damage, 1.0), pierce: f(m.pierce, 1.0),
            inherit: self.inherit, immune: self.immune_bits() }
    }
    /// `fx` at `stacks` stacks. With `per_stack`, each multiplier is multiplied by itself once per
    /// stack (m^stacks) and `damage_taken_add` is add x stacks, each then held to the range one
    /// declared value may have. Plain f64 multiplies, so every platform gets the same bits.
    pub fn fx_for(&self, stacks: u32) -> Fx {
        let mut fx = self.fx();
        if !self.per_stack { return fx; }
        let pow = |m: f32, lo: f64, hi: f64| {
            if m == 1.0 { return 1.0; }
            let (mut base, mut n, mut out) = (m as f64, stacks.min(MAX_STACKS), 1.0f64);
            while n > 0 {
                if n & 1 == 1 { out *= base; }
                base *= base;
                n >>= 1;
            }
            out.clamp(lo, hi) as f32
        };
        fx.speed = pow(fx.speed, 0.0, 10.0);
        fx.taken_add = (fx.taken_add as f64 * stacks as f64).clamp(-1e6, 1e6) as f32;
        fx.taken_mult = pow(fx.taken_mult, 0.0, 100.0);
        fx.range = pow(fx.range, 0.01, 10.0);
        fx.rate = pow(fx.rate, 0.01, 100.0);
        fx.damage = pow(fx.damage, 0.0, 100.0);
        fx.pierce = pow(fx.pierce, 0.0, 100.0);
        fx
    }
    fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if id.is_empty() || id.len() > ID_LEN || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b)) {
            return Err(format!("Status ID {id:?} must be 1-{ID_LEN} lowercase letters, digits, - or _"));
        }
        let bad = |what: &str| Err(format!("Status {id}: {what}"));
        let bloon = match self.on.as_str() { "bloon" => true, "tower" => false, _ => return bad("on must be bloon or tower") };
        if !self.duration.is_finite() || self.duration <= 0.0 || self.duration > MAX_SECS { return bad("duration must be above 0 and at most 3600 seconds"); }
        if !(1..=MAX_STACKS).contains(&self.max_stacks) { return bad("max_stacks must be 1-1000"); }
        if !self.tick.is_finite() || self.tick < 0.0 || self.tick > MAX_SECS || self.tick > 0.0 && self.tick < 1.0 / 60.0 {
            return bad("tick must be 0 (none) or 1/60 to 3600 seconds");
        }
        if self.tick_damage_per_stack > 1_000_000 || self.tick_damage_per_stack > 0 && (self.tick == 0.0 || !bloon) {
            return bad("tick_damage_per_stack (at most 1,000,000) needs a tick, on bloons");
        }
        if !bloon && (self.inherit || !self.immune.is_empty()) { return bad("inherit and immune are for bloon statuses"); }
        if let Some(n) = self.immune.iter().find(|n| !IMMUNITY.iter().any(|i| i.0 == n.as_str())) {
            return bad(&format!("unknown immunity {n:?} (one of {})", IMMUNITY.iter().map(|i| i.0).collect::<Vec<_>>().join(", ")));
        }
        let m = &self.modify;
        let within = |v: Option<f64>, lo: f64, hi: f64| v.is_none_or(|v| v.is_finite() && (lo..=hi).contains(&v));
        let ok = if bloon {
            within(m.speed, 0.0, 10.0) && within(m.damage_taken_add, -1e6, 1e6) && within(m.damage_taken_mult, 0.0, 100.0)
                && m.range.is_none() && m.rate.is_none() && m.damage.is_none() && m.pierce.is_none()
        } else {
            within(m.range, 0.01, 10.0) && within(m.rate, 0.01, 100.0) && within(m.damage, 0.0, 100.0) && within(m.pierce, 0.0, 100.0)
                && m.speed.is_none() && m.damage_taken_add.is_none() && m.damage_taken_mult.is_none()
        };
        if !ok {
            return bad("modify: bloons take speed (0-10), damage_taken_add (+-1e6), damage_taken_mult (0-100); towers range (0.01-10), rate (0.01-100), damage, pierce (0-100)");
        }
        if !self.owner.is_empty() { return bad("owner is set by the game"); }
        if let Some(v) = &self.visual { if let Err(e) = v.validate() { return bad(&e); } }
        Ok(())
    }
}
/// A manifest's statuses: api 2 only, at most `MAX_TYPES`, ids unique.
pub fn validate(list: &[Decl], api: u32) -> Result<(), String> {
    if list.is_empty() { return Ok(()); }
    if api < 2 { return Err("statuses need api_version 2".into()); }
    if list.len() > MAX_TYPES { return Err(format!("A mod declares at most {MAX_TYPES} statuses")); }
    for (k, d) in list.iter().enumerate() {
        d.validate()?;
        if list[..k].iter().any(|e| e.id == d.id) { return Err(format!("Duplicate status ID {}", d.id)); }
    }
    Ok(())
}

/// What an instance carries from its declaration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    pub speed: f32, pub taken_add: f32, pub taken_mult: f32,
    pub range: f32, pub rate: f32, pub damage: f32, pub pierce: f32,
    pub inherit: bool, pub immune: u32,
}

/// A status on an entity.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// `Game::mod_statuses` index.
    pub key: u16,
    pub stacks: u32,
    /// The step it ends, and its next tick (`u64::MAX`: none).
    pub end: u64,
    pub tick: u64,
    /// The tower it is credited to (0: none) and its source (`mod_events::Events::sources`,
    /// interned when the status is stored; cause "status").
    pub credit: u64,
    pub src: u32,
    pub fx: Fx,
}
impl Status {
    pub fn hash(&self, h: &mut blake3::Hasher) {
        for v in [self.key as u64, self.stacks as u64, self.end, self.tick, self.credit, self.src as u64] { h.update(&v.to_le_bytes()); }
        let f = &self.fx;
        for v in [f.speed, f.taken_add, f.taken_mult, f.range, f.rate, f.damage, f.pierce] { h.update(&v.to_bits().to_le_bytes()); }
        h.update(&[f.inherit as u8]);
        h.update(&f.immune.to_le_bytes());
    }
    /// The step it is next due (a tick or its end).
    pub fn due(&self) -> u64 { self.end.min(self.tick) }
}

/// A status a script removed (`remove`), for `on_status_end` at the next boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct Ended { pub at: u64, pub r: i64, pub key: u16, pub stacks: u32, pub credit: u64, pub src: u32 }
impl Ended {
    pub fn hash(&self, h: &mut blake3::Hasher) {
        for v in [self.at, self.r as u64, self.key as u64, self.stacks as u64, self.credit, self.src as u64] { h.update(&v.to_le_bytes()); }
    }
}

/// Every status on an entity.
fn all(slots: &crate::mod_refs::ModSlots) -> impl Iterator<Item = &Status> {
    slots.as_deref().into_iter().flatten().flat_map(|s| s.statuses.iter())
}
/// A bloon's speed multiplier from its statuses (None: no status changes it).
pub fn speed(slots: &crate::mod_refs::ModSlots) -> Option<f32> {
    all(slots).filter(|s| s.fx.speed != 1.0).map(|s| s.fx.speed).reduce(|a, b| a * b)
}
/// `Bloon::speed_mult`'s slows, then its statuses' speed modifiers (unchanged without any).
pub trait SpeedMult { fn dmul_status(self, slots: &crate::mod_refs::ModSlots) -> f32; }
impl SpeedMult for f32 {
    fn dmul_status(self, slots: &crate::mod_refs::ModSlots) -> f32 {
        if slots.is_none() { return self; }
        speed(slots).map_or(self, |s| self * s)
    }
}
/// A bloon's damage taken modifiers (added, then multiplied), or None.
pub fn taken(slots: &crate::mod_refs::ModSlots) -> Option<(f64, f64)> {
    let mut found = None;
    for s in all(slots).filter(|s| s.fx.taken_add != 0.0 || s.fx.taken_mult != 1.0) {
        let (a, m) = found.get_or_insert((0.0f64, 1.0f64));
        *a += s.fx.taken_add as f64;
        *m *= s.fx.taken_mult as f64;
    }
    found
}
/// A tower's multipliers (range, rate, damage, pierce) from its statuses, or None.
pub fn tower(slots: &crate::mod_refs::ModSlots) -> Option<[f32; 4]> {
    all(slots).map(|s| [s.fx.range, s.fx.rate, s.fx.damage, s.fx.pierce]).filter(|m| *m != [1.0; 4])
        .reduce(|a, b| [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]])
}
/// A bloon child's statuses: only inherited ones it is not immune to (`bits`: `query`'s).
pub fn inherit(slots: &mut crate::mod_refs::ModSlots, bits: u32) {
    let keep = |s: &Status| s.fx.inherit && s.fx.immune & bits == 0;
    if all(slots).all(keep) { return; }
    let Some(list) = slots.as_mut() else { return };
    for slot in std::sync::Arc::make_mut(list).iter_mut() { slot.statuses.retain(keep); }
    std::sync::Arc::make_mut(list).retain(|s| !s.is_empty());
    if list.is_empty() { *slots = None; }
}

/// The mod a script belongs to (a script's id is `<mod>:<name>`).
pub fn mod_of(script: &str) -> &str { script.split_once(':').map_or(script, |x| x.0) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn decl(v: serde_json::Value) -> Result<Vec<Decl>, String> {
        let list: Vec<Decl> = serde_json::from_value(v).map_err(|e| e.to_string())?;
        validate(&list, 2).map(|_| list)
    }
    #[test] fn mod_status_per_stack_modifiers_compound_and_stay_bounded() {
        let once = decl(json!([{"id":"p","on":"bloon","duration":1,"modify":{"speed":0.5}}])).unwrap();
        assert_eq!(once[0].fx_for(5), once[0].fx());
        let d = &decl(json!([{"id":"p","on":"bloon","duration":1,"max_stacks":1000,"per_stack":true,
            "modify":{"speed":0.5,"damage_taken_add":2,"damage_taken_mult":1.5}}])).unwrap()[0];
        assert_eq!(d.fx_for(1), d.fx());
        let f = d.fx_for(3);
        assert_eq!((f.speed, f.taken_add, f.taken_mult), (0.125, 6.0, 3.375));
        let f = d.fx_for(1000);
        assert_eq!((f.speed, f.taken_add, f.taken_mult), (0.0, 2000.0, 100.0));
        let t = &decl(json!([{"id":"t","on":"tower","duration":1,"max_stacks":1000,"per_stack":true,
            "modify":{"range":2,"rate":0.5,"damage":2}}])).unwrap()[0];
        let f = t.fx_for(1000);
        assert_eq!((f.range, f.rate, f.damage, f.pierce), (10.0, 0.01, 100.0, 1.0));
    }
    #[test] fn mod_status_declarations_are_strict() {
        let ok = decl(json!([{"id":"poison","on":"bloon","duration":5.0,"max_stacks":8,"reapply":"add_refresh","tick":1.0,
            "tick_damage_per_stack":1,"inherit":true,"immune":["lead"],"modify":{"speed":0.9}}])).unwrap();
        assert_eq!(ok[0].fx().immune, 1);
        assert_eq!(ok[0].reapply, Reapply::AddRefresh);
        assert!(decl(json!([{"id":"aura","on":"tower","duration":1,"modify":{"range":1.2,"rate":0.8}}])).is_ok());
        for bad in [json!([{"id":"Poison","on":"bloon","duration":1}]), json!([{"id":"p","on":"projectile","duration":1}]),
            json!([{"id":"p","on":"bloon","duration":0}]), json!([{"id":"p","on":"bloon","duration":1,"max_stacks":0}]),
            json!([{"id":"p","on":"bloon","duration":1,"tick_damage_per_stack":1}]), json!([{"id":"p","on":"tower","duration":1,"tick":1,"tick_damage_per_stack":1}]),
            json!([{"id":"p","on":"bloon","duration":1,"immune":["ceramic"]}]), json!([{"id":"p","on":"bloon","duration":1,"modify":{"range":2}}]),
            json!([{"id":"p","on":"tower","duration":1,"modify":{"speed":2}}]), json!([{"id":"p","on":"bloon","duration":1,"modify":{"speed":-1}}]),
            json!([{"id":"p","on":"bloon","duration":1,"owner":"x"}]), json!([{"id":"p","on":"bloon","duration":1,"extra":1}]),
            json!([{"id":"p","on":"bloon","duration":1},{"id":"p","on":"tower","duration":1}]),
            json!([{"id":"p","on":"tower","duration":1,"inherit":true}]), json!([{"id":"p","on":"bloon","duration":1,"tick":0.001}])] {
            assert!(decl(bad.clone()).is_err(), "{bad}");
        }
        let many: Vec<_> = (0..33).map(|i| json!({"id":format!("s{i}"),"on":"bloon","duration":1})).collect();
        assert!(decl(json!(many)).is_err(), "at most 32");
        assert!(validate(&decl(json!([{"id":"p","on":"bloon","duration":1}])).unwrap(), 1).is_err(), "api 2 only");
    }
}

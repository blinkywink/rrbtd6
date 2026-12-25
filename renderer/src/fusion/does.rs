//! Building blocks for hand-made fusions (`does` in a recipe): one short line for something a
//! shot can do, whatever the base throws. Each becomes the same changes a real upgrade gives, so
//! the merge fits them to the base like any other, and it stays one tower with one attack.
use super::changes::{payload, shot_adds, Change};
use super::{arc, plain_shot, single, Lookup};
use crate::data::{Emission, Proj};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// What a hand-made fusion does: numbers on the base's own shots first, then building blocks. What
/// is left out does nothing.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Hand {
    /// Time between shots times this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pierce: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub life: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<f32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub global: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub camo: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub walls: bool,
    /// More shots a throw, all round with `around`.
    #[serde(skip_serializing_if = "is_zero")]
    pub shots: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub around: bool,
    /// Any fields of a projectile (FIELDS.md): what they do is added to the base's shots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub carry: Vec<Carry>,
    /// Shots turn toward bloons.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub homing: bool,
    /// Shots jump to this many more bloons.
    #[serde(skip_serializing_if = "is_zero")]
    pub chain: u32,
    /// An explosion where a shot hits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blast: Option<Blast>,
    /// Pieces that fly out of what a shot hits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shards: Option<Pieces>,
    /// Spikes left where a shot hits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leave: Option<Pieces>,
    /// Small things that go after bloons by themselves: drones, wolves, ghosts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hunters: Option<Pieces>,
    /// One big slow shot that rolls through everything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wave: Option<Blast>,
    /// Lightning that jumps from bloon to bloon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bolt: Option<Pieces>,
    /// A patch that keeps hurting what is in it: fire, a whirlpool, a cloud.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<Blast>,
    /// Damage a second, for how long.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burn: Option<[f32; 2]>,
    /// Seconds frozen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freeze: Option<f32>,
    /// Seconds held in place; MOABs too with `holds_moabs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stun: Option<f32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub holds_moabs: bool,
    /// Speed it slows to (0 to 1), for how long; MOABs too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slow: Option<[f32; 2]>,
    /// More damage from every hit by any tower, for how long.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brittle: Option<[f32; 2]>,
    /// How hard hits push bloons back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knock: Option<f32>,
    /// What hits take off bloons: camo, regrow, fortified, lead.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strip: Vec<String>,
    /// Extra damage by what a bloon is: Moabs, Ceramic, Fortified, Lead, Camo, Bad.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, f32>,
    /// Every this many shots, one that hits this many times as hard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crit: Option<[f32; 2]>,
    /// Part of a MOAB's full health that each hit takes as well.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<f32>,
    /// Pops every kind of bloon.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pops_all: bool,
    /// Cash each round.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cash: Option<f64>,
}

/// The main shot of `tower` at `tiers`, out of the base's shots.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Carry {
    pub tower: String,
    pub tiers: [u8; 3],
    /// Seconds between two of them (0: every shot).
    #[serde(default)]
    pub every: f32,
    /// How many at once, all round.
    #[serde(default)]
    pub count: u32,
}

fn shot_of(v: &serde_json::Value) -> Result<Proj, String> {
    let mut o = serde_json::json!({"pierce":1,"radius":3,"damage":0,"immune":0,"speed":0,"lifespan":0.1});
    let Some(add) = v.as_object() else { return Err("fusion: a recipe's shot must be an object".into()) };
    for (k, x) in add {
        o[k] = x.clone();
    }
    serde_json::from_value(o).map_err(|e| format!("fusion: a recipe's shot: {e}"))
}

fn is_zero(x: &u32) -> bool {
    *x == 0
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Blast {
    pub damage: f32,
    pub radius: f32,
    #[serde(default = "thirty")]
    pub pierce: f32,
    /// Seconds between two (0: every shot).
    #[serde(default)]
    pub every: f32,
    /// A field's own: how long it lasts.
    #[serde(default = "three")]
    pub seconds: f32,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pieces {
    pub count: u32,
    pub damage: f32,
    #[serde(default = "three")]
    pub pierce: f32,
    #[serde(default)]
    pub every: f32,
    #[serde(default = "three")]
    pub seconds: f32,
}
fn thirty() -> f32 {
    30.0
}
fn three() -> f32 {
    3.0
}

fn proj(v: Value) -> Proj {
    serde_json::from_value(v).expect("a building block's shot")
}
fn seek(turn: f32) -> Value {
    json!({"distance": 999, "turn_rate": turn, "max_angle": 360, "new_targets": true})
}
fn many(n: u32) -> Emission {
    if n > 1 { arc(n, 360.0) } else { single() }
}

impl Hand {
    pub fn check(&self) -> Result<(), String> {
        let ok = |x: f32, a: f32, b: f32, what: &str| if x.is_finite() && x >= a && x <= b { Ok(()) } else { Err(format!("fusion: {what} must be {a} to {b}")) };
        for (x, what) in [(self.rate, "rate"), (self.size, "size"), (self.speed, "speed"), (self.life, "life"), (self.range, "range"), (self.power, "power")] {
            ok(x.unwrap_or(1.0), 0.05, 100.0, what)?;
        }
        ok(self.damage.unwrap_or(0.0), 0.0, 1e6, "damage")?;
        ok(self.pierce.unwrap_or(0.0), 0.0, 1e6, "pierce")?;
        ok(self.shots as f32, 0.0, 100.0, "shots")?;
        for c in &self.carry {
            ok(c.every, 0.0, 600.0, "carry every")?;
            ok(c.count as f32, 0.0, 64.0, "carry count")?;
        }
        if let Some(v) = &self.shot {
            shot_of(v)?;
        }
        ok(self.chain as f32, 0.0, 200.0, "chain")?;
        for (b, what) in [(&self.blast, "blast"), (&self.wave, "wave"), (&self.field, "field")] {
            let Some(b) = b else { continue };
            for (x, a, z) in [(b.damage, 0.0, 1e6), (b.radius, 1.0, 400.0), (b.pierce, 1.0, 1e6), (b.every, 0.0, 600.0), (b.seconds, 0.05, 60.0)] {
                ok(x, a, z, what)?;
            }
        }
        for (p, what) in [(&self.shards, "shards"), (&self.leave, "leave"), (&self.hunters, "hunters"), (&self.bolt, "bolt")] {
            let Some(p) = p else { continue };
            for (x, a, z) in [(p.count as f32, 1.0, 32.0), (p.damage, 0.0, 1e6), (p.pierce, 1.0, 1e6), (p.every, 0.0, 600.0), (p.seconds, 0.05, 60.0)] {
                ok(x, a, z, what)?;
            }
        }
        for (v, a, what) in [(self.burn, 0.0, "burn"), (self.brittle, 0.0, "brittle"), (self.crit, 1.0, "crit")] {
            if let Some([x, y]) = v {
                ok(x, a, 1e6, what)?;
                ok(y, 0.05, 600.0, what)?;
            }
        }
        if let Some([to, secs]) = self.slow {
            ok(to, 0.0, 1.0, "slow")?;
            ok(secs, 0.05, 60.0, "slow")?;
        }
        ok(self.freeze.unwrap_or(1.0), 0.05, 60.0, "freeze")?;
        ok(self.stun.unwrap_or(1.0), 0.05, 60.0, "stun")?;
        ok(self.knock.unwrap_or(1.0), 0.05, 20.0, "knock")?;
        ok(self.percent.unwrap_or(0.0), 0.0, 1.0, "percent")?;
        ok(self.cash.unwrap_or(0.0) as f32, 0.0, 1e7, "cash")?;
        for x in self.extra.values() {
            ok(*x, 0.0, 1e6, "extra")?;
        }
        match self.strip.iter().find(|s| !matches!(s.as_str(), "camo" | "regrow" | "fortified" | "lead")) {
            Some(s) => Err(format!("fusion: strip takes camo, regrow, fortified and lead, not {s}")),
            None => Ok(()),
        }
    }

    /// The changes these make. `path` (0 to 3) keeps the same block on two paths of one tower apart.
    pub fn changes(&self, path: u8, get: Lookup) -> Vec<Change> {
        let mut v = Vec::new();
        let some = |x: Option<f32>, f: fn(f32) -> Change| x.map(f);
        v.extend(some(self.rate, Change::Rate));
        v.extend(some(self.damage, Change::Damage));
        v.extend(some(self.pierce, Change::Pierce));
        v.extend(some(self.range, Change::Range));
        v.extend(some(self.size, Change::Size));
        v.extend(some(self.speed, Change::Speed));
        v.extend(some(self.life, Change::Life));
        v.extend(some(self.power, Change::Power));
        for (on, c) in [(self.global, Change::Global), (self.camo, Change::Camo), (self.walls, Change::Walls)] {
            if on {
                v.push(c);
            }
        }
        if self.shots > 0 {
            v.push(Change::Shots { extra: self.shots, around: self.around, shot: Box::new(plain_shot()) });
        }
        if let Some(p) = self.shot.as_ref().and_then(|s| shot_of(s).ok()) {
            v.extend(shot_adds(&p));
        }
        for c in &self.carry {
            let Some(t) = get(&c.tower, c.tiers) else { continue };
            let Some((a, w)) = super::main_weapon(&t) else { continue };
            let w = &t.attacks[a].weapons[w];
            let e = if c.count > 1 { super::arc(c.count, 360.0) } else { w.emission.clone() };
            v.push(payload(&w.projectile, &e, c.every, format!("carry{:?}", c.tiers)));
        }
        v.extend(self.blocks(path));
        v
    }

    fn blocks(&self, path: u8) -> Vec<Change> {
        // What the shot itself does, read off a made-up one like any upgrade's.
        let mut shot = json!({"pierce":1,"radius":3,"damage":0,"immune":0,"speed":0,"lifespan":0.1});
        let mut effects = Vec::new();
        let id = |s: &str| format!("Fusion{s}{path}");
        if self.homing {
            shot["seek"] = seek(720.0);
        }
        if self.chain > 0 {
            shot["retarget"] = json!({"distance": 120, "max_bounces": self.chain, "delay": 0.0, "expire_if_none": true});
        }
        if let Some([damage, secs]) = self.burn {
            effects.push(json!({"kind":"dot","id":id("Burn"),"mult":1.0,"damage":damage * 0.5,"interval":0.5,"lifespan":secs,"layers":2,"immune":0}));
        }
        if let Some(secs) = self.freeze {
            effects.push(json!({"kind":"freeze","id":id("Freeze"),"mult":0.0,"lifespan":secs,"layers":1,"overlay":"Ice"}));
        }
        if let Some(secs) = self.stun {
            effects.push(json!({"kind":"slow","id":id("Stun"),"mult":0.0,"lifespan":secs,"layers":1,"moabs":self.holds_moabs}));
        }
        if let Some([to, secs]) = self.slow {
            effects.push(json!({"kind":"slow","id":id("Slow"),"mult":to,"lifespan":secs,"layers":3,"moabs":true}));
        }
        if let Some([damage, secs]) = self.brittle {
            effects.push(json!({"kind":"brittle","id":id("Brittle"),"mult":1.0,"damage":damage,"lifespan":secs,"layers":2,"moabs":true}));
        }
        if !effects.is_empty() {
            shot["effects"] = json!(effects);
        }
        if let Some(k) = self.knock {
            shot["knockback"] = json!({"lightMultiplier": k, "heavyMultiplier": k * 0.7, "moabMultiplier": k * 0.15, "lifespan": 0.35});
        }
        for s in &self.strip {
            match s.as_str() {
                "camo" => shot["decamo"] = json!(true),
                s => shot[format!("cleanse_{s}")] = json!(true),
            }
        }
        if !self.extra.is_empty() {
            shot["tag_mods"] = self.extra.iter().map(|(t, x)| json!({"tag": t, "mult": 1.0, "add": x})).collect();
        }
        if let Some(p) = self.percent {
            shot["pct_max"] = json!({"percent": p, "tags": ["Moabs"]});
        }
        let mut out = shot_adds(&proj(shot));
        if self.pops_all {
            out.push(Change::Pops(u32::MAX));
        }
        if let Some([every, times]) = self.crit {
            out.push(Change::Crits(every as u32, times));
        }
        if let Some(c) = self.cash {
            out.push(Change::Cash(c));
        }
        let mut put = |name: &str, p: Value, e: Emission, every: f32| out.push(payload(&proj(p), &e, every, format!("does {name}{path}")));
        if let Some(b) = &self.blast {
            put("blast", json!({"pierce":b.pierce,"radius":b.radius,"damage":b.damage,"immune":0,"speed":0,"lifespan":0.05}), single(), b.every);
        }
        if let Some(b) = &self.wave {
            put("wave", json!({"pierce":b.pierce * 3.0,"radius":b.radius,"damage":b.damage,"immune":0,"speed":140,"lifespan":1.2}), single(), b.every);
        }
        if let Some(b) = &self.field {
            put("field", json!({"pierce":b.pierce * 4.0,"radius":b.radius,"damage":b.damage,"immune":0,"speed":0,"lifespan":b.seconds,"clear_hits":0.5}), single(), b.every);
        }
        if let Some(p) = &self.shards {
            put("shards", json!({"pierce":p.pierce,"radius":3,"damage":p.damage,"immune":0,"speed":320,"lifespan":0.35}), many(p.count), p.every);
        }
        if let Some(p) = &self.leave {
            // (Thrown a little way, so that a pile spreads out.)
            put("leave", json!({"pierce":p.pierce,"radius":5,"damage":p.damage,"immune":0,"speed":0,"lifespan":p.seconds}), many(p.count), p.every);
        }
        if let Some(p) = &self.hunters {
            put("hunters", json!({"pierce":p.pierce,"radius":4,"damage":p.damage,"immune":0,"speed":220,"lifespan":p.seconds,"seek":seek(540.0)}), many(p.count), p.every);
        }
        if let Some(p) = &self.bolt {
            put("bolt", json!({"pierce":p.count as f32 + 1.0,"radius":4,"damage":p.damage,"immune":0,"speed":900,"lifespan":1.0,"seek":seek(3600.0),
                "retarget":{"distance":140,"max_bounces":p.count,"delay":0.0,"expire_if_none":true}}), single(), p.every);
        }
        out
    }
}

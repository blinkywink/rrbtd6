//! What a mod's `fusion` content edit sets: the hand-made results on top of the general merge,
//! and the numbers and colours of the mode. Without one nothing can be fused.
use super::changes::{self, Change};
use super::{plain_shot, Lookup};
use crate::data::Proj;
use std::sync::Arc;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Shots (and what comes out of them) a second one fused tower may make. Past it the tower
    /// fires fewer, stronger shots: the same damage in all, only for the frame rate.
    #[serde(default = "shots_per_second")]
    pub shots_per_second: f32,
    /// Frames the absorb animation takes.
    #[serde(default = "absorb_frames")]
    pub absorb_frames: u32,
    /// An absorbed plane or helicopter carries the base from this tier on, on any path.
    #[serde(default = "fly_tier")]
    pub fly_tier: u8,
    /// Upgrades that carry the base earlier than `fly_tier`: [tower, path 1-3, tier].
    #[serde(default)]
    pub fly: Vec<(String, u8, u8)>,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    /// Glow and shot colour an absorbed tower gives, 0-1 each: {tower: [r, g, b]}.
    #[serde(default)]
    pub colors: std::collections::BTreeMap<String, [f32; 3]>,
}
fn shots_per_second() -> f32 {
    120.0
}
fn absorb_frames() -> u32 {
    96
}
fn fly_tier() -> u8 {
    3
}
impl Default for Rules {
    fn default() -> Self {
        serde_json::from_str("{}").expect("every rule has a default")
    }
}

/// A hand-made result for one upgrade of an absorbed tower.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The base it is for ("*": every one).
    #[serde(default = "any")]
    pub base: String,
    pub absorb: String,
    /// 1, 2 or 3; 0 with tier 0: the tower itself.
    pub path: u8,
    pub tier: u8,
    /// What the fused tower is called from here on.
    #[serde(default)]
    pub name: Option<String>,
    /// Leaves out what the general merge makes of this upgrade.
    #[serde(default)]
    pub instead: bool,
    #[serde(default)]
    pub add: Hand,
}
fn any() -> String {
    "*".into()
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Hand {
    /// Time between shots times this.
    pub rate: Option<f32>,
    pub damage: Option<f32>,
    pub pierce: Option<f32>,
    pub range: Option<f32>,
    pub size: Option<f32>,
    pub speed: Option<f32>,
    pub life: Option<f32>,
    pub power: Option<f32>,
    pub global: bool,
    pub camo: bool,
    pub walls: bool,
    /// More shots a throw, all round with `around`.
    pub shots: u32,
    pub around: bool,
    /// Any fields of a projectile (FIELDS.md): what they do is added to the base's shots.
    pub shot: Option<serde_json::Value>,
    pub carry: Vec<Carry>,
}

/// The main shot of `tower` at `tiers`, out of the base's shots.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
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

impl Rules {
    pub fn check(&self) -> Result<(), String> {
        let within = |x: f32, a: f32, b: f32, what: &str| if x.is_finite() && x >= a && x <= b { Ok(()) } else { Err(format!("fusion: {what} must be {a} to {b}")) };
        within(self.shots_per_second, 10.0, 1000.0, "shots_per_second")?;
        within(self.absorb_frames as f32, 1.0, 600.0, "absorb_frames")?;
        if self.recipes.len() > 500 || self.colors.len() > 500 || self.fly.len() > 500 {
            return Err("fusion: at most 500 recipes, colours and fly entries".into());
        }
        for r in &self.recipes {
            if r.path > 3 || (r.path == 0) != (r.tier == 0) {
                return Err(format!("fusion: recipe for {}: path is 1 to 3 with a tier, or both 0", r.absorb));
            }
            let h = &r.add;
            for (x, what) in [(h.rate, "rate"), (h.size, "size"), (h.speed, "speed"), (h.life, "life"), (h.range, "range"), (h.power, "power")] {
                within(x.unwrap_or(1.0), 0.05, 100.0, what)?;
            }
            for (x, what) in [(h.damage, "damage"), (h.pierce, "pierce")] {
                within(x.unwrap_or(0.0), 0.0, 1e6, what)?;
            }
            within(h.shots as f32, 0.0, 100.0, "shots")?;
            for c in &h.carry {
                within(c.every, 0.0, 600.0, "carry every")?;
                within(c.count as f32, 0.0, 64.0, "carry count")?;
            }
            if let Some(v) = &h.shot {
                shot_of(v)?;
            }
        }
        Ok(())
    }

    /// The game data's entry with this mod's on top: a second mod adds its recipes, colours and
    /// flights to the first one's, and its numbers win.
    pub fn onto(&self, old: serde_json::Value) -> Result<serde_json::Value, String> {
        let mut new = self.clone();
        if !old.is_null() {
            let old: Rules = serde_json::from_value(old).map_err(|e| format!("fusion: {e}"))?;
            new.fly = old.fly.into_iter().chain(new.fly).collect();
            new.recipes = old.recipes.into_iter().chain(new.recipes).collect();
            new.colors = old.colors.into_iter().chain(new.colors).collect();
            new.check()?;
        }
        serde_json::to_value(new).map_err(|e| e.to_string())
    }

    pub fn flies(&self, tower: &str, path: usize, tier: u8) -> bool {
        tier >= self.fly_tier || self.fly.iter().any(|(t, p, k)| t == tower && *p as usize == path + 1 && tier >= *k)
    }

    /// The recipes for this upgrade on this base.
    pub fn recipes_for<'a>(&'a self, base: &'a str, absorb: &'a str, path: usize, tier: u8) -> impl Iterator<Item = &'a Recipe> {
        let path = if tier == 0 { 0 } else { path as u8 + 1 };
        self.recipes.iter().filter(move |r| (r.base == "*" || r.base == base) && r.absorb == absorb && r.path == path && r.tier == tier)
    }
}

impl Hand {
    pub fn changes(&self, get: Lookup) -> Vec<Change> {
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
            v.push(Change::Shots { extra: self.shots, around: self.around, shot: Box::new(plain_shot()), emission: Box::new(super::single()) });
        }
        if let Some(p) = self.shot.as_ref().and_then(|s| shot_of(s).ok()) {
            v.extend(changes::shot_adds(&p));
        }
        for c in &self.carry {
            let Some(t) = get(&c.tower, c.tiers) else { continue };
            let Some((a, w)) = super::main_weapon(&t) else { continue };
            let w = &t.attacks[a].weapons[w];
            let e = if c.count > 1 { super::arc(c.count, 360.0) } else { w.emission.clone() };
            v.push(changes::payload(&w.projectile, &e, c.every, format!("carry{:?}", c.tiers)));
        }
        v
    }
}

/// The colour a tower gives when no rule names one: from its id, the same every time.
pub fn color_of(rules: &Rules, tower: &str) -> [f32; 3] {
    if let Some(c) = rules.colors.get(tower) {
        return c.map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 1.0 });
    }
    let h = tower.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    let hue = (h % 360) as f32 / 60.0;
    let x = 1.0 - (hue % 2.0 - 1.0).abs();
    let (r, g, b) = match hue as u32 { 0 => (1.0, x, 0.0), 1 => (x, 1.0, 0.0), 2 => (0.0, 1.0, x), 3 => (0.0, x, 1.0), 4 => (x, 0.0, 1.0), _ => (1.0, 0.0, x) };
    [0.35 + 0.65 * r, 0.35 + 0.65 * g, 0.35 + 0.65 * b]
}

/// Kept as one shared copy by the match.
pub type Shared = Arc<Rules>;

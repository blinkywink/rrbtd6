//! What a mod's `fusion` content edit sets: the hand-made results on top of the general merge,
//! and the numbers and colours of the mode. Without one nothing can be fused.
use super::does::Hand;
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
    /// What each upgrade of an absorbed tower gives at the least: {tower: [path 1, 2, 3]}, tier 1
    /// first. The game's own numbers win: only what the general merge didn't find is added.
    #[serde(default)]
    pub upgrades: std::collections::BTreeMap<String, [Vec<Hand>; 3]>,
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
            r.add.check()?;
        }
        for (tower, paths) in &self.upgrades {
            for h in paths.iter().flatten() {
                h.check().map_err(|e| format!("{e} (upgrades of {tower})"))?;
            }
        }
        if self.upgrades.len() > 200 || self.upgrades.values().flatten().any(|p| p.len() > 10) {
            return Err("fusion: at most 200 towers in upgrades, 10 tiers a path".into());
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
            new.upgrades = old.upgrades.into_iter().chain(new.upgrades).collect();
            new.check()?;
        }
        serde_json::to_value(new).map_err(|e| e.to_string())
    }

    pub fn flies(&self, tower: &str, path: usize, tier: u8) -> bool {
        tier >= self.fly_tier || self.fly.iter().any(|(t, p, k)| t == tower && *p as usize == path + 1 && tier >= *k)
    }

    /// What this upgrade gives at the least.
    pub fn least(&self, absorb: &str, path: usize, tier: u8) -> Option<&Hand> {
        self.upgrades.get(absorb)?.get(path)?.get((tier as usize).checked_sub(1)?)
    }

    /// The recipes for this upgrade on this base.
    pub fn recipes_for<'a>(&'a self, base: &'a str, absorb: &'a str, path: usize, tier: u8) -> impl Iterator<Item = &'a Recipe> {
        let path = if tier == 0 { 0 } else { path as u8 + 1 };
        self.recipes.iter().filter(move |r| (r.base == "*" || r.base == base) && r.absorb == absorb && r.path == path && r.tier == tier)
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

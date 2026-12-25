//! Tower fusion in a match (crate::fusion has the merge itself): which towers have been absorbed
//! into which, the absorb animation's clock, and the merged model each fused tower runs on.
//!
//! Only a mod with a `fusion` content edit turns it on; without one nothing here runs, no tower
//! has a `fusion` state and the game is the same as before.
//!
//! The merged model is worked out once per change (an upgrade, a hero level, another merge) from
//! the tower's own model and the list of what it absorbed, so only that list is saved and hashed.
use super::*;
use crate::fusion::{apply, rules, Part};
use std::sync::Arc;

/// A fused tower.
#[derive(Clone)]
pub struct State {
    pub parts: Vec<Part>,
    /// The base's own model the merged one was made from.
    native: Arc<Tier>,
    pub model: Arc<Tier>,
    /// What a recipe calls it.
    pub name: Option<String>,
    pub did: Arc<Vec<apply::Did>>,
    /// The colour of each absorbed tower, and what circles the tower for it (a projectile
    /// display and its colour): looks only.
    pub colors: Vec<[f32; 3]>,
    pub ring: Vec<(Option<String>, [f32; 3])>,
    /// The step the last merge ended (0: loaded from a save).
    pub merged_at: u64,
    /// The share of its shots it still makes (the lag limit; its damage is the same).
    pub lag: f32,
}

impl State {
    /// It flies only because of what it absorbed.
    pub fn rides(&self) -> bool {
        self.model.air.is_some() && self.native.air.is_none()
    }
}

/// Two towers becoming one.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Merging {
    pub base: u64,
    pub absorb: u64,
    pub left: u32,
    pub total: u32,
}

/// The match's fusions.
#[derive(Clone, Default)]
pub struct Mode {
    pub rules: Option<rules::Shared>,
    pub merging: Vec<Merging>,
}

/// A tower id in words: "TackShooter" is "Tack Shooter".
fn title(id: &str) -> String {
    let mut out = String::new();
    let mut was = ' ';
    for c in id.chars() {
        if c.is_uppercase() && was.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        was = c;
    }
    out
}

/// What upgrades did, for a glance: each thing once, the highest tiers' first (they are what the
/// player bought the tower for).
fn gains(did: &[apply::Did]) -> Vec<String> {
    let mut did: Vec<_> = did.iter().collect();
    did.sort_by_key(|d| std::cmp::Reverse(d.tier));
    let mut out: Vec<String> = Vec::new();
    for w in did.iter().flat_map(|d| &d.words) {
        if !out.contains(w) && out.len() < 12 {
            out.push(w.clone());
        }
    }
    out
}

/// Why two towers can't be fused, in the player's words.
pub const NOT_TOWERS: &str = "Pick two of your towers";

impl Game {
    pub(crate) fn fusion_find(&self, id: u64) -> Option<usize> {
        self.towers.iter().position(|t| t.id == id && t.sub.is_none())
    }

    fn fusion_lookup(&self) -> impl Fn(&str, [u8; 3]) -> Option<Arc<Tier>> + '_ {
        |name, tiers| {
            let d = self.tower_defs.iter().position(|(n, _)| n == name)?;
            self.tower_tiers.get(d)?.as_ref()?.by_tiers(tiers).cloned()
        }
    }

    /// The tower's model without what it absorbed.
    fn fusion_native(&self, t: usize) -> Option<Arc<Tier>> {
        let tw = &self.towers[t];
        if let Some((_, m)) = &tw.paragon {
            return Some(m.clone());
        }
        if let Some((m, _, _)) = &tw.morph {
            return Some(m.clone());
        }
        if let Some((_, m)) = &tw.temple {
            return Some(m.clone());
        }
        self.tower_tiers[tw.def].as_ref()?.by_tiers(tw.tiers).cloned()
    }

    /// What tower `t` brings when it is absorbed: all it had absorbed, and itself.
    fn fusion_parts(&self, t: usize) -> Vec<Part> {
        let tw = &self.towers[t];
        let me = Part { tower: self.tower_defs[tw.def].0.clone(), tiers: tw.tiers, degree: tw.paragon.as_ref().map_or(0, |(d, _)| (*d).max(1)) };
        std::iter::once(me).chain(tw.fusion.iter().flat_map(|f| f.parts.iter().cloned())).collect()
    }

    /// Whether `absorb` can go into `base` now; the reason when not.
    pub fn fusion_check(&self, base: u64, absorb: u64, player: Option<u8>) -> Result<(usize, usize), &'static str> {
        if self.fusion.rules.is_none() {
            return Err("Fusion is off");
        }
        let (Some(b), Some(a)) = (self.fusion_find(base), self.fusion_find(absorb)) else { return Err(NOT_TOWERS) };
        if a == b {
            return Err("Pick a different tower to absorb");
        }
        for t in [a, b] {
            let tw = &self.towers[t];
            let known = self.tower_tiers[tw.def].as_ref().is_some_and(|tt| !tt.upgrades.is_empty() || tt.hero.is_some());
            if !known || self.fusion_native(t).is_none() {
                return Err("That one can't be fused");
            }
            if tw.redeploying || tw.hover_carry.is_some() || tw.rd_carry.is_some() {
                return Err("That tower is being moved");
            }
            if self.fusion.merging.iter().any(|m| m.base == tw.id || m.absorb == tw.id) {
                return Err("That tower is already merging");
            }
            if player.is_some_and(|p| self.mod_tower_player(tw.id) != p as i64) {
                return Err("That tower isn't yours");
            }
        }
        if self.towers.iter().any(|t| t.deck.is_some_and(|(s, _)| s == absorb)) {
            return Err("Towers are standing on that one");
        }
        if self.fusion_parts(a).len() + self.towers[b].fusion.as_ref().map_or(0, |f| f.parts.len()) > 64 {
            return Err("That tower can't absorb any more");
        }
        Ok((b, a))
    }

    fn fusion_build(&self, t: usize, parts: &[Part]) -> Option<(Arc<Tier>, apply::Merged)> {
        let rules = self.fusion.rules.clone().unwrap_or_default();
        let native = self.fusion_native(t)?;
        let name = &self.tower_defs[self.towers[t].def].0;
        let mut merged = apply::build(name, &native, parts, &self.fusion_lookup(), &rules);
        if let (None, Some((from, path, tier))) = (&merged.name, &merged.after) {
            // The newest big upgrade gives the name: "Juggernaut Tack Shooter".
            let up = self.tower_defs.iter().position(|(n, _)| n == from).and_then(|d| self.tower_tiers[d].as_ref());
            let up = up.and_then(|tt| tt.upgrades.iter().find(|u| u.path as usize == *path && u.tier as u8 + 1 == *tier));
            merged.name = up.filter(|u| !u.name.is_empty()).map(|u| format!("{} {}", title(&u.name), title(name)));
        }
        Some((native, merged))
    }

    /// What fusing the two would give: the name and what each absorbed upgrade does.
    pub fn fusion_preview(&self, base: u64, absorb: u64) -> Option<apply::Merged> {
        let (b, a) = (self.fusion_find(base)?, self.fusion_find(absorb)?);
        let mut parts = self.towers[b].fusion.as_ref().map(|f| f.parts.clone()).unwrap_or_default();
        let old = parts.len();
        parts.extend(self.fusion_parts(a));
        let (_, mut m) = self.fusion_build(b, &parts)?;
        m.did.retain(|d| d.part >= old);
        Some(m)
    }

    /// The `fusion_preview` script helper: whether the two can be fused, else why not, and what it
    /// would give.
    pub(crate) fn mod_fusion_preview(&self, base: u64, absorb: u64) -> serde_json::Value {
        let name = |t: usize| self.tower_defs[self.towers[t].def].0.clone();
        match self.fusion_check(base, absorb, None) {
            Err(why) => serde_json::json!({"ok": false, "why": why}),
            Ok((b, a)) => {
                let Some(m) = self.fusion_preview(base, absorb) else { return serde_json::json!({"ok": false, "why": "That one can't be fused"}) };
                serde_json::json!({"ok": true, "base": title(&name(b)), "absorb": title(&name(a)), "name": m.name, "gains": gains(&m.did),
                    "merges": self.towers[b].fusion.as_ref().map_or(0, |f| f.parts.len()) + self.fusion_parts(a).len()})
            }
        }
    }

    /// The `fusion_of` script helper: what a tower has absorbed; null when nothing.
    pub(crate) fn mod_fusion_of(&self, id: u64) -> Option<serde_json::Value> {
        let t = self.fusion_find(id)?;
        let merging = self.fusion.merging.iter().any(|m| m.base == id || m.absorb == id);
        let f = self.towers[t].fusion.as_ref();
        if f.is_none() && !merging {
            return None;
        }
        Some(serde_json::json!({"merging": merging, "name": f.and_then(|f| f.name.clone()),
            "tower": title(&self.tower_defs[self.towers[t].def].0),
            "parts": f.map(|f| f.parts.iter().map(|p| serde_json::json!({"tower": p.tower, "title": title(&p.tower), "tiers": p.tiers, "degree": p.degree})).collect::<Vec<_>>()).unwrap_or_default(),
            "gains": f.map(|f| gains(&f.did)).unwrap_or_default(), "shots": f.map_or(1.0, |f| f.lag)}))
    }

    /// Starts fusing `absorb` into `base` (the mod command `fuse_towers`).
    pub fn fuse_towers(&mut self, base: u64, absorb: u64, player: Option<u8>) -> bool {
        let Ok((b, a)) = self.fusion_check(base, absorb, player) else { return false };
        let total = self.fusion.rules.as_ref().map_or(1, |r| r.absorb_frames).max(1);
        self.fusion.merging.push(Merging { base, absorb, left: total, total });
        for t in [a, b] {
            self.towers[t].mute = self.towers[t].mute.dmax(2.0);
        }
        true
    }

    /// One step of every merge under way; the towers in one don't fire.
    pub(crate) fn fusion_step(&mut self) {
        if self.fusion.rules.is_none() {
            return;
        }
        for t in 0..self.towers.len() {
            self.fusion_refresh(t);
        }
        if self.fusion.merging.is_empty() {
            return;
        }
        let mut done = Vec::new();
        let mut merging = std::mem::take(&mut self.fusion.merging);
        merging.retain_mut(|m| {
            let (Some(b), Some(a)) = (self.fusion_find(m.base), self.fusion_find(m.absorb)) else { return false };
            for t in [a, b] {
                self.towers[t].mute = self.towers[t].mute.dmax(2.0);
            }
            m.left -= 1;
            if m.left == 0 {
                done.push(*m);
            }
            m.left > 0
        });
        self.fusion.merging = merging;
        for m in done {
            self.fusion_finish(m);
        }
    }

    fn fusion_finish(&mut self, m: Merging) {
        let Some(a) = self.fusion_find(m.absorb) else { return };
        let add = self.fusion_parts(a);
        let gone = &self.towers[a];
        let (pops, damage, earned, invested, lives) = (gone.pops, gone.damage, gone.cash_earned, gone.invested, gone.lives_gained);
        self.sell_or_destroy(a, false);
        let Some(b) = self.fusion_find(m.base) else { return };
        let tw = &mut self.towers[b];
        tw.pops += pops;
        tw.damage += damage;
        tw.cash_earned += earned;
        tw.invested += invested;
        tw.lives_gained += lives;
        let mut parts = tw.fusion.take().map(|f| f.parts).unwrap_or_default();
        parts.extend(add);
        self.fusion_set(b, parts);
        if let Some(f) = &mut self.towers[b].fusion {
            f.merged_at = self.sim_elapsed;
        }
        let pos = self.towers[b].pos;
        self.place_fx.push((pos, "UpgradeEffectTier5".into(), 1.5));
    }

    /// Makes tower `t` one that has absorbed `parts` (a merge that ended, a loaded game).
    pub fn fusion_set(&mut self, t: usize, parts: Vec<Part>) {
        let merged_at = self.towers[t].fusion.take().map_or(0, |f| f.merged_at);
        if parts.is_empty() {
            return;
        }
        let Some((native, m)) = self.fusion_build(t, &parts) else { return };
        let rules = self.fusion.rules.clone().unwrap_or_default();
        let colors: Vec<_> = parts.iter().map(|p| rules::color_of(&rules, &p.tower)).collect();
        let ring = {
            let get = self.fusion_lookup();
            parts.iter().zip(&colors).map(|(p, c)| (apply::own_model(p, &get).and_then(|t| crate::fusion::main_display(&t)), *c)).collect()
        };
        self.towers[t].fusion = Some(Box::new(State { parts, native, model: Arc::new(m.tier), name: m.name, did: Arc::new(m.did), colors, ring, merged_at, lag: m.lag }));
        self.fusion_changed(t);
    }

    /// The tower's own model changed (an upgrade, a hero level, a Paragon): merges again.
    pub(crate) fn fusion_refresh(&mut self, t: usize) {
        let Some(f) = self.towers[t].fusion.as_ref() else { return };
        if self.fusion_native(t).is_some_and(|n| Arc::ptr_eq(&n, &f.native)) {
            return;
        }
        let parts = f.parts.clone();
        self.fusion_set(t, parts);
    }

    /// What a new model needs, as after an upgrade.
    fn fusion_changed(&mut self, t: usize) {
        self.towers[t].model_clock = Some((self.sim_elapsed as i64, self.round_clock));
        self.towers[t].upgraded = true;
        self.sync_abilities(t);
        self.init_point(t);
        self.random_pos_init(t);
        self.spirit_init(t);
        if self.tier(t).is_some_and(|x| x.air.is_some()) {
            if self.towers[t].air.is_none() {
                self.init_air(t);
            } else if let Some(a) = self.towers[t].air.as_mut() {
                a.pm_cur = PM_NONE;
            }
        } else {
            self.towers[t].air = None;
        }
    }

    /// The state a match with fusions adds to the co-op checksum (nothing when there are none).
    pub(crate) fn fusion_hash(&self, h: &mut impl FnMut(u64)) {
        for t in &self.towers {
            let Some(f) = &t.fusion else { continue };
            h(t.id);
            for p in &f.parts {
                p.tower.bytes().for_each(|b| h(b as u64));
                h(u64::from_le_bytes([p.tiers[0], p.tiers[1], p.tiers[2], 1, 0, 0, 0, 0]));
                h(p.degree as u64);
            }
        }
        for m in &self.fusion.merging {
            h(m.base);
            h(m.absorb);
            h(m.left as u64);
        }
    }

    /// How far along tower `id`'s merge is, 0 to 1, whether it is the base, and the other tower's
    /// place (display).
    pub fn fusion_pose(&self, id: u64) -> Option<(f32, bool, [f32; 2])> {
        let m = self.fusion.merging.iter().find(|m| m.base == id || m.absorb == id)?;
        let base = m.base == id;
        let other = self.fusion_find(if base { m.absorb } else { m.base })?;
        Some((1.0 - m.left as f32 / m.total.max(1) as f32, base, self.towers[other].pos))
    }
}

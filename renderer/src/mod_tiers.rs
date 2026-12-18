//! Generated tier states (the `generate_tiers` content edit): every tier state a tower's data
//! lacks (4-3-0, 3-3-3, 5-5-5...) built from two states it has, so that upgrade rules a mod sets
//! (`upgrade_rules`, mod_rules.rs) have states to reach. The method is doombubbles' Ultimate
//! Crosspathing for BTD6 (github.com/doombubbles/ultimate-crosspathing, 1.9.1), with its merge
//! rules as the defaults; a mod can change each rule.
//!
//! - Each missing state is merged from a "left" and a "right" parent that exist and their common
//!   ancestor (`parents`, the BTD6 mod's GetTiersForMerging, by the tower's path priority), in
//!   passes until nothing new can be built. A state that wouldn't load as a tier is left out.
//! - The merge (the BTD6 mod's DeepMerging, ff0f451) starts from left and adds what right changed
//!   from the ancestor: a number gains right - ancestor (`scale` fields scale by right / ancestor
//!   instead), a string or flag right changed is taken (`prefer_true` flags: either's), bloon
//!   property sets keep what both pop, `keep` fields keep left's. Lists match each left part with
//!   right's first same part (ModelsAreTheSame), right's unmatched parts added; parts that aren't
//!   the same keep left's, but for emissions (more shots) and projectiles (a shallow merge).
//! - Once every state is made, each new state's `fixes` (the BTD6 mod's PostMergeFixes, as mod
//!   data) run, as the BTD6 mod runs them when its made towers load: parents merge unfixed.
//! - Each new state looks like the existing state its left parents come from, since the BTD6
//!   mod's merge starts from a copy of left (`look_like` in the tower's tiers; main.rs
//!   overlay_mod_visuals).
//!
//! Nothing here runs unless an enabled mod asks for it; existing states are never replaced.

use super::rules::Num;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

/// The most upgrades a state can have (three paths of five).
pub const MAX_TOTAL: u8 = 15;

/// The `generate_tiers` content edit.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Generate {
    /// The towers to fill in (by ID); every tower with three upgrade paths when not given.
    /// Heroes level up rather than take paths, so they are never filled in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub towers: Option<Vec<String>>,
    /// The most upgrades a new state may have in all paths together (1 to 15; 15 when not given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total: Option<Num>,
    /// Path order (highest priority first) by tower ID; `default` for the rest ([0, 2, 1] when
    /// not given). The higher priority path's parent is "left": its look and its kept fields win.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub path_priority: BTreeMap<String, [u8; 3]>,
    /// Groups of source states with identical attack displays, by tower ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attack_displays: BTreeMap<String, Vec<DisplayGroup>>,
    /// How two states are merged.
    #[serde(default)]
    pub merge: MergeRules,
    /// Changes made to each new state after its merge (the BTD6 mod's PostMergeFixes), in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixes: Vec<Fix>,
}

/// Each attack in the interval has the same display across the listed tiers.
/// The first tier supplies the renderer's existing model and placement offset.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DisplayGroup {
    tiers: Vec<String>,
    first: i32,
    count: usize,
    /// Alias a single display that occupies another slot in a different tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<(String, u8)>,
}

const DISPLAY: &str = "__mod_attack_display";

fn tag_displays(table: &mut Value, groups: &[DisplayGroup]) {
    for group in groups {
        for tier in &group.tiers {
            let Some(state) = table["tiers"].get_mut(tier) else { continue };
            let field = if group.first < 0 { "abilities" } else { "attacks" };
            let Some(items) = state.get_mut(field).and_then(Value::as_array_mut) else { continue };
            for (index, item) in items.iter_mut().enumerate().skip(group.first.max(0) as usize).take(group.count) {
                if item.is_object() {
                    let slot = if group.first < 0 { -1 } else { index as i32 };
                    item[DISPLAY] = match &group.source {
                        Some(source) => serde_json::json!(source),
                        None => serde_json::json!([group.tiers[0], slot]),
                    };
                }
            }
        }
    }
}

fn collect_displays(table: &mut Value) {
    let mut looks = Map::new();
    let Some(states) = table.get("tiers").and_then(Value::as_object) else { return };
    let keys: Vec<_> = states.keys().cloned().collect();
    for tier in keys {
        let generated = table["look_like"].get(&tier).is_some();
        let state = &mut table["tiers"][&tier];
        let mut refs = Vec::new();
        for field in ["attacks", "abilities"] {
            let Some(parts) = state.get_mut(field).and_then(Value::as_array_mut) else { continue };
            for (index, part) in parts.iter_mut().enumerate() {
                if let Some(source) = part.as_object_mut().and_then(|m| m.remove(DISPLAY)) {
                    let dest = if field == "abilities" { -1 } else { index as i32 };
                    if generated && field == "attacks" {
                        part["independent_display"] = Value::Bool(true);
                    }
                    refs.push(serde_json::json!([source[0], source[1], dest]));
                }
            }
        }
        if generated {
            looks.insert(tier, Value::Array(refs));
        }
    }
    table["attack_looks"] = Value::Object(looks);
}

/// A change made to the new states of some towers that have at least some upgrades.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fix {
    /// Skip this group of changes when the resolved number is nonzero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_zero: Option<Num>,
    /// The towers it is for (by ID); every tower filled in when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub towers: Option<Vec<String>>,
    /// The least tier of each path a state needs for the fix ([0, 4, 0]: a state with the middle
    /// path's tier 4 upgrade). Every new state when not given.
    #[serde(default)]
    pub when: [u8; 3],
    /// Each path's tier must be below this ([6, 3, 6]: a middle path below tier 3). No limit when
    /// not given.
    #[serde(default = "no_limit", skip_serializing_if = "is_no_limit")]
    pub below: [u8; 3],
    /// What it does, in order.
    pub actions: Vec<FixAction>,
}

/// One change in a fix. Paths are "/"-separated field names inside a tier state ("/range",
/// "/attacks/0/weapons/0/projectile"); in a list, a number picks one part and `*` every part;
/// `**` is the value and every object inside it; `[name=Bomb Blitz]` keeps the parts (or, after
/// `**`, the objects) whose field has that value (`a|b`: either; a list field: any of its parts),
/// `[field]` those that have the field, `[name~=Third]` those whose field has that text in it,
/// `[=Moabs]` the list parts that are that value, and `&` joins tests. A path that finds nothing changes nothing.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum FixAction {
    /// Sets the value at `path` (its last field is added when missing, except under `**`).
    Set { path: String, value: Value },
    /// Sets the value at `path` to the number at `from` (in the `from_tier` state when given),
    /// times each `times` value, divided by each `divide` value, x `mult` + `add` (cut to a whole
    /// number when the value it replaces is one).
    SetFrom {
        path: String,
        from: String,
        #[serde(default)]
        add: f64,
        #[serde(default = "one")]
        mult: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_tier: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        times: Vec<TierValue>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        divide: Vec<TierValue>,
    },
    /// Replaces each value at `to` with a copy of the first value at `from` (in the `from_tier`
    /// state when given), without the copy's `remove` fields and with the replaced value's own
    /// `keep` fields. With `unless_same_in`, nothing is copied when that state has the same value
    /// at `from`.
    Copy {
        from: String,
        to: String,
        #[serde(default)]
        keep: Vec<String>,
        #[serde(default)]
        remove: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_tier: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless_same_in: Option<String>,
    },
    /// In each list at `path` with more than one part whose `where` value is `equals`: those
    /// parts are taken out and the first is put back at the end.
    KeepFirst {
        path: String,
        #[serde(rename = "where")]
        where_: String,
        equals: Value,
    },
    /// Takes out what the path's last part picks (a field, a list part, every part, or the
    /// parts a `[...]` filter keeps).
    Remove { path: String },
    /// Sets every number at `path` to the largest of them.
    SetMax { path: String },
    /// Multiplies every number at `path` by `by`.
    Scale {
        path: String,
        by: f64,
        /// Optional zero-based positions across all path matches, in traversal order.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        indices: Option<Vec<u16>>,
    },
    /// Sets each value at `to` to a list of the first value at each `from` path (those found).
    Gather { from: Vec<String>, to: String },
    /// Replace a ground attack with its alternate form and replay other paths on its weapon.
    RebaseAttack {
        source: String,
        target: String,
        base_path: usize,
        cross_limit: u8,
        #[serde(default)]
        copy_changed: Option<String>,
    },
}

/// A number in another state of the tower: `tier` is a `from_tier` template ("{0}00", "000").
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TierValue {
    pub tier: String,
    pub path: String,
}
fn no_limit() -> [u8; 3] {
    [6, 6, 6]
}
fn is_no_limit(b: &[u8; 3]) -> bool {
    *b == [6, 6, 6]
}
fn one() -> f64 {
    1.0
}

/// How parents are merged. Field names match without regard to case; a name in `scale` or
/// `keep` wins over the `_containing` lists, and `keep_containing` wins over `scale_containing`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct MergeRules {
    /// Fields that keep left's value.
    pub keep: Vec<String>,
    /// Fields whose name contains one of these keep left's value.
    pub keep_containing: Vec<String>,
    /// Number fields that scale (left x right / ancestor) instead of adding.
    pub scale: Vec<String>,
    /// Number fields whose name contains one of these scale.
    pub scale_containing: Vec<String>,
    /// The fields that name a list's parts (tried in order), so lists are matched part by part.
    pub list_keys: Vec<String>,
    /// A tier state's own fields that stay left's, even when left has none.
    pub left_state_fields: Vec<String>,
    /// Number fields that are sets of bloon properties: the merge keeps what both have (a bloon
    /// either parent can pop, the merged state can).
    pub bitwise_and: Vec<String>,
    /// Flags that are on when either parent's is.
    pub prefer_true: Vec<String>,
    /// Abilities whose names both start with one of these are the same ability.
    pub shared_abilities: Vec<String>,
    /// With the merged state's range above right's, every attack (its abilities' too) reaches at
    /// least the merged range.
    pub new_attacks_reach_range: bool,
    /// Convert extra shots to damage for radius-linked projectiles.
    pub linked_emission_damage: bool,
    /// The state's own attacks reach at least its range.
    pub attacks_reach_tower_range: bool,
}
impl Default for MergeRules {
    /// The BTD6 mod's: DeepMerging.DontMerge, Multiplicative, MergeWeaponRates, BetterBooleans,
    /// MergeBloonProperties, ModelsAreTheSame and FixSmallRanges.
    fn default() -> Self {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Self {
            keep: list(&["is_power_tower", "is_power_pro"]),
            keep_containing: list(&["anim", "offset", "eject", "rate"]),
            scale: list(&["rate"]),
            scale_containing: list(&["pierce", "range"]),
            list_keys: list(&["model_name", "name", "id", "tag"]),
            left_state_fields: list(&["portrait", "tsm_theme", "set"]),
            bitwise_and: list(&["immune", "cant_hit"]),
            prefer_true: list(&["camo", "detect_camo", "ignore_blockers", "shared_range"]),
            shared_abilities: list(&["Super Monkey Beacon", "Monkey Boost Pro"]),
            new_attacks_reach_range: true,
            linked_emission_damage: false,
            attacks_reach_tower_range: true,
        }
    }
}

const DEFAULT_PRIORITY: [u8; 3] = [0, 2, 1];

impl Generate {
    pub fn validate(&self) -> Result<(), String> {
        let id_ok = |id: &str| super::content::identifier(id);
        if let Some(towers) = &self.towers {
            if towers.is_empty() || towers.len() > 512 {
                return Err("generate_tiers: towers lists 1 to 512 tower IDs (leave it out for every tower)".into());
            }
            if let Some(bad) = towers.iter().find(|t| !id_ok(t)) {
                return Err(format!("generate_tiers: invalid tower ID {bad:?}"));
            }
        }
        if let Some(Num::Value(v)) = &self.max_total
            && !(v.is_finite() && v.fract() == 0.0 && (1.0..=MAX_TOTAL as f64).contains(v)) {
                return Err(format!("generate_tiers: max_total must be a whole number from 1 to {MAX_TOTAL} (found {v})"));
            }
        for (id, groups) in &self.attack_displays {
            if !id_ok(id) || groups.len() > 216 {
                return Err("invalid attack display group list".into());
            }
            for group in groups {
                if group.tiers.is_empty() || group.tiers.len() > 216 ||
                    group.tiers.iter().any(|k| triple(k).is_none()) ||
                    !(-1..256).contains(&group.first) || !(1..=256).contains(&group.count) ||
                    (group.first == -1 && group.count != 1) ||
                    group.source.as_ref().is_some_and(|(k, _)| triple(k).is_none() || group.count != 1) {
                    return Err(format!("invalid attack display group for {id}"));
                }
            }
        }
        if self.path_priority.len() > 512 {
            return Err("generate_tiers: at most 512 path priorities".into());
        }
        for (id, order) in &self.path_priority {
            if id != "default" && !id_ok(id) {
                return Err(format!("generate_tiers: invalid tower ID {id:?} in path_priority"));
            }
            let mut sorted = *order;
            sorted.sort_unstable();
            if sorted != [0, 1, 2] {
                return Err(format!("generate_tiers: path_priority for {id} must list the paths 0, 1 and 2 once each, highest priority first"));
            }
        }
        let m = &self.merge;
        for (name, list) in [("keep", &m.keep), ("keep_containing", &m.keep_containing), ("scale", &m.scale),
            ("scale_containing", &m.scale_containing), ("list_keys", &m.list_keys), ("left_state_fields", &m.left_state_fields),
            ("bitwise_and", &m.bitwise_and), ("prefer_true", &m.prefer_true)] {
            if list.len() > 64 || list.iter().any(|f| f.is_empty() || f.len() > 64 || f.chars().any(|c| c.is_control() || c.is_whitespace())) {
                return Err(format!("generate_tiers: merge {name} holds at most 64 field names, each 1 to 64 characters with no spaces"));
            }
        }
        if m.shared_abilities.len() > 64 || m.shared_abilities.iter().any(|f| f.is_empty() || f.len() > 64 || f.chars().any(char::is_control)) {
            return Err("generate_tiers: merge shared_abilities holds at most 64 names, each 1 to 64 characters".into());
        }
        if self.fixes.len() > 256 {
            return Err("generate_tiers: at most 256 fixes".into());
        }
        for (i, fix) in self.fixes.iter().enumerate() {
            let at = |e: String| format!("generate_tiers: fix {}: {e}", i + 1);
            if let Some(towers) = &fix.towers {
                if towers.is_empty() || towers.len() > 512 {
                    return Err(at("towers lists 1 to 512 tower IDs (leave it out for every tower)".into()));
                }
                if let Some(bad) = towers.iter().find(|t| !id_ok(t)) {
                    return Err(at(format!("invalid tower ID {bad:?}")));
                }
            }
            if fix.when.iter().any(|&t| t > 5) {
                return Err(at("when gives a tier from 0 to 5 for each path".into()));
            }
            if fix.below.iter().any(|&t| !(1..=6).contains(&t)) || (0..3).any(|p| fix.when[p] >= fix.below[p]) {
                return Err(at("below gives a tier from 1 to 6 for each path, above when's".into()));
            }
            if fix.actions.is_empty() || fix.actions.len() > 32 {
                return Err(at("actions lists 1 to 32 changes".into()));
            }
            for action in &fix.actions {
                action.validate().map_err(at)?;
            }
        }
        Ok(())
    }

    /// Fills in the towers' missing tier states in game data; returns how many were made.
    pub fn apply(&self, game: &mut Value) -> Result<usize, String> {
        self.validate()?;
        let max_total = self.max_total.as_ref().map(Num::value).transpose()?.map_or(MAX_TOTAL, |v| v as u8);
        let mut active = Vec::new();
        for fix in &self.fixes {
            if fix.if_zero.as_ref().map(Num::value).transpose()?.unwrap_or_default() == 0.0 {
                active.push(fix);
            }
        }
        let mut all: BTreeMap<_, _> = game.get("tower_tiers").and_then(Value::as_object)
            .ok_or("Game data has no tower tiers")?.iter().collect();
        // Power tower definitions live separately until Game::new. Include their
        // tier tables here so the same priorities, caps and fixes apply.
        if let Some(powers) = game.get("power_towers").and_then(Value::as_object) {
            for (id, power) in powers {
                if let Some(tt) = power.get("tiers") {
                    all.entry(id).or_insert(tt);
                }
            }
        }
        let ids: Vec<String> = match &self.towers {
            Some(list) => {
                for id in list {
                    let tt = all.get(id).ok_or_else(|| format!("generate_tiers: unknown tower {id}"))?;
                    if is_hero(tt) {
                        return Err(format!("generate_tiers: {id} is a hero; heroes level up and have no upgrade paths"));
                    }
                    if !has_paths(tt) {
                        return Err(format!("generate_tiers: {id} has no three-path tier states"));
                    }
                }
                list.clone()
            }
            None => all.into_iter().filter(|(_, tt)| !is_hero(tt) && has_paths(tt)).map(|(k, _)| k.clone()).collect(),
        };
        let reads = |v: &Value| crate::data::Tier::deserialize(v).is_ok();
        let mut made = 0;
        for id in ids {
            let priority = self.path_priority.get(&id).or_else(|| self.path_priority.get("default")).copied().unwrap_or(DEFAULT_PRIORITY);
            let fixes: Vec<&Fix> = active.iter().copied().filter(|f| f.towers.as_ref().is_none_or(|t| t.contains(&id))).collect();
            let table = if game["tower_tiers"].get(&id).is_some() {
                &mut game["tower_tiers"][&id]
            } else {
                &mut game["power_towers"][&id]["tiers"]
            };
            let groups = self.attack_displays.get(&id);
            if let Some(groups) = groups { tag_displays(table, groups); }
            made += fill_tower(table, priority, max_total, &self.merge, &fixes, &reads);
            if groups.is_some() { collect_displays(table); }
        }
        Ok(made)
    }
}

fn is_hero(tt: &Value) -> bool {
    tt.get("hero").is_some_and(|h| !h.is_null())
}
fn has_paths(tt: &Value) -> bool {
    tt.get("tiers").and_then(Value::as_object).is_some_and(|t| !t.is_empty() && t.keys().all(|k| triple(k).is_some()))
}

/// Towers.GetTiersForMerging: the (left, right) tier states `tiers` is merged from, for a tower
/// whose path priority is `priority` (highest first). Their common ancestor is the per-path
/// minimum of the two. `three_tier`: paths that stop at tier 3 (Powers Pro).
pub fn parents(priority: [u8; 3], tiers: [u8; 3], three_tier: bool) -> ([u8; 3], [u8; 3]) {
    let [high, medium, low] = priority.map(usize::from);
    let (mut left, mut right) = (tiers, tiers);
    let mut ordered = tiers;
    ordered.sort_unstable_by(|a, b| b.cmp(a));
    if three_tier
        && let Some(zero) = tiers.iter().position(|&t| t == 0) {
            if zero == high {
                left[low] = 0;
                right[medium] = 0;
            } else if zero == medium {
                left[low] = 0;
                right[high] = 0;
            } else {
                left[medium] = 0;
                right[high] = 0;
            }
            return (left, right);
        }
    if tiers.iter().all(|&t| t == ordered[0]) {
        left[low] = 0;
        right[medium] = 0;
    } else if ordered[0] == ordered[1] && ordered[0] >= 3 {
        // Two paths at tier 3+.
        if tiers[low] == ordered[2] {
            left[medium] = left[medium].min(2);
            right[high] = right[high].min(2);
        } else if tiers[medium] == ordered[2] {
            left[low] = left[low].min(2);
            right[high] = right[high].min(2);
        } else if tiers[high] == ordered[2] {
            left[low] = left[low].min(2);
            right[medium] = right[medium].min(2);
        }
    } else if tiers.iter().all(|&t| t > 0) {
        if ordered[1] == ordered[2] {
            if ordered[0] == tiers[high] {
                left[low] = 0;
                right[medium] = 0;
            } else if ordered[0] == tiers[medium] {
                left[low] = 0;
                right[high] = 0;
            } else if ordered[0] == tiers[low] {
                left[medium] = 0;
                right[high] = 0;
            }
        } else {
            if let Some(i) = (0..3).find(|&i| tiers[i] == ordered[2]) {
                left[i] = 0;
            }
            if let Some(i) = (0..3).rev().find(|&i| tiers[i] == ordered[1]) {
                right[i] = 0;
            }
        }
    } else {
        if let Some(i) = (0..3).find(|&i| tiers[i] == ordered[1]) {
            left[i] = left[i].min(2);
        }
        if let Some(i) = (0..3).rev().find(|&i| tiers[i] == ordered[0]) {
            right[i] = right[i].min(2);
        }
    }
    (left, right)
}

fn key(t: [u8; 3]) -> String {
    format!("{}{}{}", t[0], t[1], t[2])
}

/// A tier key ("320") as a triple: three digits only (heroes' "1200" and others aren't).
pub fn triple(k: &str) -> Option<[u8; 3]> {
    let b = k.as_bytes();
    (b.len() == 3 && b.iter().all(u8::is_ascii_digit)).then(|| [b[0] - b'0', b[1] - b'0', b[2] - b'0'])
}

/// One tower's missing states (the BTD6 mod's GenerateTask: passes over every tier state until
/// none is new). A merge that `reads` refuses is left out, as the BTD6 mod leaves out a tower
/// whose merge fails. As in the BTD6 mod, whose fixes run when the made towers load, the fixes
/// change the new states only once all are made (so states are merged from unfixed parents); a
/// fixed state that no longer reads stays unfixed. Each new state looks like the existing state
/// its left parents come from (the BTD6 mod's merge starts from a copy of left), in `look_like`.
pub fn fill_tower(tt: &mut Value, priority: [u8; 3], max_total: u8, rules: &MergeRules, fixes: &[&Fix], reads: &dyn Fn(&Value) -> bool) -> usize {
    let Some(tiers) = tt.get_mut("tiers").and_then(Value::as_object_mut) else { return 0 };
    let original: Vec<[u8; 3]> = tiers.keys().filter_map(|k| triple(k)).collect();
    let mut top = [0u8; 3];
    for k in &original {
        for p in 0..3 {
            top[p] = top[p].max(k[p]);
        }
    }
    let three_tier = top.iter().all(|&t| t == 3);
    let rules = Compiled::new(rules);
    let mut made = Vec::new();
    let mut left_of: BTreeMap<String, [u8; 3]> = BTreeMap::new();
    loop {
        let mut new: Vec<(String, Value)> = Vec::new();
        for a in 0..=top[0] {
            for b in 0..=top[1] {
                for c in 0..=top[2] {
                    let t = [a, b, c];
                    let sum: u32 = t.iter().map(|&x| x as u32).sum();
                    if sum == 0 || sum > max_total as u32 || tiers.contains_key(&key(t)) {
                        continue;
                    }
                    let (l, r) = parents(priority, t, three_tier);
                    let anc = [l[0].min(r[0]), l[1].min(r[1]), l[2].min(r[2])];
                    let (Some(lv), Some(rv), Some(av)) = (tiers.get(&key(l)), tiers.get(&key(r)), tiers.get(&key(anc))) else { continue };
                    let m = rules.merge_state(lv, rv, av);
                    if reads(&m) {
                        left_of.insert(key(t), l);
                        new.push((key(t), m));
                    }
                }
            }
        }
        if new.is_empty() {
            break;
        }
        made.extend(new.iter().map(|(k, _)| k.clone()));
        tiers.extend(new);
    }
    if !fixes.is_empty() && !made.is_empty() {
        // Cross-tier reads must see the unfixed parents until every fix has run.
        let mut fixed = Vec::with_capacity(made.len());
        for k in &made {
            let t = triple(k).unwrap();
            let ctx = FixCtx { tiers: t, states: tiers, rules: &rules };
            let mut s = tiers[k].clone();
            for fix in fixes.iter().filter(|f| (0..3).all(|p| t[p] >= f.when[p] && t[p] < f.below[p])) {
                for action in &fix.actions {
                    action.apply(&mut s, &ctx);
                }
            }
            if reads(&s) {
                fixed.push((k.clone(), s));
            }
        }
        tiers.extend(fixed);
    }
    for k in &made {
        rules.fix_small_ranges(tiers.get_mut(k).unwrap());
    }
    if !made.is_empty() {
        if !tt.get("look_like").is_some_and(Value::is_object) {
            tt["look_like"] = Value::Object(Map::new());
        }
        let look = tt["look_like"].as_object_mut().unwrap();
        for k in &made {
            let mut from = left_of[k];
            while let Some(&l) = left_of.get(&key(from)) {
                from = l;
            }
            look.insert(k.clone(), Value::String(key(from)));
        }
    }
    made.len()
}

/// Merge rules with names lowercased once.
struct Compiled {
    keep: HashSet<String>,
    keep_containing: Vec<String>,
    scale: HashSet<String>,
    scale_containing: Vec<String>,
    bitwise_and: HashSet<String>,
    prefer_true: HashSet<String>,
    list_keys: Vec<String>,
    shared_abilities: Vec<String>,
    left_state_fields: Vec<String>,
    linked_emission_damage: bool,
    reach: bool,
    small_ranges: bool,
}
enum Kind {
    Keep,
    Scale,
    Add,
}
/// Whether an object is a projectile (ProjectileModel), an attack or an ability, by its fields.
fn is_projectile(o: &Map<String, Value>) -> bool {
    o.contains_key("pierce") && o.contains_key("damage") && o.contains_key("radius")
}
fn is_attack(o: &Map<String, Value>) -> bool {
    o.contains_key("weapons") && o.contains_key("model_name")
}
fn is_ability(o: &Map<String, Value>) -> bool {
    o.contains_key("cooldown") && o.contains_key("name")
}
/// An attack with a LineProjectileEmission weapon.
fn has_line(o: &Map<String, Value>) -> bool {
    o.get("weapons").and_then(Value::as_array).is_some_and(|w| w.iter().any(|w| w["emission"]["kind"] == "Line"))
}
impl Compiled {
    fn new(r: &MergeRules) -> Self {
        let low = |l: &Vec<String>| l.iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>();
        Self {
            keep: low(&r.keep).into_iter().collect(),
            keep_containing: low(&r.keep_containing),
            scale: low(&r.scale).into_iter().collect(),
            scale_containing: low(&r.scale_containing),
            bitwise_and: low(&r.bitwise_and).into_iter().collect(),
            prefer_true: low(&r.prefer_true).into_iter().collect(),
            list_keys: r.list_keys.clone(),
            shared_abilities: r.shared_abilities.clone(),
            left_state_fields: r.left_state_fields.clone(),
            linked_emission_damage: r.linked_emission_damage,
            reach: r.new_attacks_reach_range,
            small_ranges: r.attacks_reach_tower_range,
        }
    }
    fn kind(&self, field: &str) -> Kind {
        let f = field.to_ascii_lowercase();
        if self.scale.contains(&f) {
            Kind::Scale
        } else if self.keep.contains(&f) || self.keep_containing.iter().any(|s| f.contains(s.as_str())) {
            Kind::Keep
        } else if self.scale_containing.iter().any(|s| f.contains(s.as_str())) {
            Kind::Scale
        } else {
            Kind::Add
        }
    }

    /// Towers.NewMerge for one tier state: left's state with right's changes (from their ancestor),
    /// then the attack ranges of MergeArray and FixSmallRanges.
    fn merge_state(&self, left: &Value, right: &Value, ancestor: &Value) -> Value {
        let mut out = self.merge(left, right, Some(ancestor), "", false);
        // The state's own fields the BTD6 mod doesn't merge (TowerModel fields other than range,
        // mods and behaviors): left's.
        if let (Some(o), Some(l)) = (out.as_object_mut(), left.as_object()) {
            for k in &self.left_state_fields {
                match l.get(k) {
                    Some(v) => {
                        o.insert(k.clone(), v.clone());
                    }
                    None => {
                        o.remove(k);
                    }
                }
            }
        }
        let range = |v: &Value| v.get("range").and_then(Value::as_f64);
        let Some(tr) = range(&out) else { return out };
        let raise = |a: &mut Value, to: f64| {
            if range(a).is_some_and(|x| x < to) {
                a["range"] = num(to, a["range"].is_i64() || a["range"].is_u64());
            }
        };
        // MergeArray: with the merged tower outranging right, each attack in the tower's lists (its
        // own and its abilities') reaches at least the merged range.
        if self.reach && range(right).is_some_and(|rr| tr > rr) {
            for a in attacks_mut(&mut out, true) {
                raise(a, tr);
            }
        }
        out
    }

    // FixSmallRanges runs only after generation. Raising parent ranges earlier
    // would multiply those changes into descendants a second time.
    fn fix_small_ranges(&self, state: &mut Value) {
        if !self.small_ranges { return; }
        let Some(range) = state.get("range").and_then(Value::as_f64) else { return };
        for attack in attacks_mut(state, false) {
            if attack.get("range").and_then(Value::as_f64).is_some_and(|r| r < range) {
                attack["range"] = num(range, attack["range"].is_i64() || attack["range"].is_u64());
            }
        }
    }

    /// MergeInt / MergeFloat.
    fn merge_num(&self, field: &str, l: &Value, r: &Value, a: Option<&Value>) -> Value {
        let Some(a) = a.filter(|a| a.is_number()) else { return l.clone() };
        let scale = matches!(self.kind(field), Kind::Scale) && !field.is_empty();
        // Weapon intervals compound even when both parents made the same change.
        if l == r && !(scale && field == "rate") {
            return l.clone();
        }
        let (lf, rf, af) = (l.as_f64().unwrap_or(0.0), r.as_f64().unwrap_or(0.0), a.as_f64().unwrap_or(0.0));
        // Range equality in later merges depends on Unity's single-precision rounding.
        if scale && field == "range" && af != 0.0 {
            return num((lf as f32 * (rf as f32 / af as f32)) as f64, false);
        }
        let v = if scale && af != 0.0 { lf * (rf / af) } else { lf + (rf - af) };
        // An integer field stays one (C#'s int arithmetic truncates), and one that can't be negative
        // in any of the three isn't made negative.
        if l.is_i64() || l.is_u64() {
            let v = if [lf, rf, af].iter().all(|&x| x >= 0.0) { v.max(0.0) } else { v };
            return Value::from(v.trunc() as i64);
        }
        num(v, false)
    }

    /// ModelsAreTheSame: whether two parts are the same part (`in_list`: matching a list's parts,
    /// where any two projectiles match).
    fn same(&self, l: &Value, r: &Value, in_list: bool, field: &str) -> bool {
        let (Some(lo), Some(ro)) = (l.as_object(), r.as_object()) else { return l == r };
        if is_ability(lo) && is_ability(ro) {
            let (ln, rn) = (lo["name"].as_str().unwrap_or(""), ro["name"].as_str().unwrap_or(""));
            return ln == rn || self.shared_abilities.iter().any(|p| ln.starts_with(p.as_str()) && rn.starts_with(p.as_str()));
        }
        if is_projectile(lo) && is_projectile(ro) {
            return in_list || lo.get("pid").unwrap_or(&Value::Null) == ro.get("pid").unwrap_or(&Value::Null);
        }
        if is_attack(lo) && is_attack(ro) {
            let rotate = |o: &Map<String, Value>| o.get("rotate").and_then(Value::as_bool).unwrap_or(true);
            if has_line(lo) != has_line(ro) || rotate(lo) != rotate(ro) || lo.get(DISPLAY) != ro.get(DISPLAY) {
                return false;
            }
        }
        // An emission's type is its kind, and so is any other part's with a kind.
        if field.contains("emission") || lo.get("kind").is_some_and(Value::is_string) && ro.get("kind").is_some_and(Value::is_string) {
            return lo.get("kind") == ro.get("kind") && (field.contains("emission") || self.same_by_keys(lo, ro));
        }
        self.same_by_keys(lo, ro)
    }
    /// ModelsAreTheSame's names: the first of `list_keys` either part has.
    fn same_by_keys(&self, lo: &Map<String, Value>, ro: &Map<String, Value>) -> bool {
        for k in &self.list_keys {
            let (lk, rk) = (lo.get(k).and_then(Value::as_str), ro.get(k).and_then(Value::as_str));
            if lk.is_some() || rk.is_some() {
                return lk == rk;
            }
        }
        true
    }

    /// DeepMerge.
    fn merge(&self, l: &Value, r: &Value, a: Option<&Value>, field: &str, shallow: bool) -> Value {
        if r.is_null() {
            return l.clone();
        }
        if l.is_null() {
            return r.clone();
        }
        if !field.is_empty() && matches!(self.kind(field), Kind::Keep) {
            return l.clone();
        }
        let f = field.to_ascii_lowercase();
        match (l, r) {
            // BloonProperties: what either can pop.
            (Value::Number(_), Value::Number(_)) if self.bitwise_and.contains(&f) => match (l.as_u64(), r.as_u64()) {
                (Some(x), Some(y)) => Value::from(x & y),
                _ => l.clone(),
            },
            (Value::Number(_), Value::Number(_)) => self.merge_num(&f, l, r, a),
            // BetterBooleans.
            (Value::Bool(x), Value::Bool(y)) if self.prefer_true.contains(&f) => Value::Bool(*x || *y),
            (Value::Bool(_), Value::Bool(_)) | (Value::String(_), Value::String(_)) => take_changed(l, r, a),
            (Value::Object(lo), Value::Object(ro)) => {
                // The caller already paired the two tier roots. Their qualified names differ.
                if !field.is_empty() && !shallow && !self.same(l, r, false, field) {
                    return self.merge_different(lo, ro, a, field);
                }
                // An emission's ancestor of another kind is another C# type, without these fields.
                let ao = a.and_then(Value::as_object).filter(|ao| !field.contains("emission") || ao.get("kind") == lo.get("kind"));
                let mut out = Map::new();
                for (k, lv) in lo {
                    let (rv, av) = (ro.get(k).unwrap_or(&Value::Null), ao.and_then(|o| o.get(k)));
                    // A shallow merge reaches lists only; parts below still merge in full.
                    let s = shallow && lv.is_array() && rv.is_array();
                    out.insert(k.clone(), self.merge(lv, rv, av, k, s));
                }
                for (k, rv) in ro {
                    if !lo.contains_key(k) {
                        out.insert(k.clone(), rv.clone());
                    }
                }
                // DeepMerging.MergeDifferentModels keeps the linked weapon's emission.
                if self.linked_emission_damage && l.pointer("/projectile/link_radius") == Some(&Value::Bool(true))
                    && l.pointer("/emission/kind") != r.pointer("/emission/kind")
                    && let Some(base) = a.and_then(|v| v.get("emission"))
                    && let Some(right) = r.get("emission")
                    && let Some(left) = l.get("emission")
                {
                    let count = |e: &Value| e.get("count").and_then(Value::as_f64).unwrap_or(1.0);
                    out.insert("emission".into(), left.clone());
                    if count(base) > 0.0
                        && let Some(damage) = out.get_mut("projectile").and_then(|p| p.get_mut("damage"))
                        && let Some(d) = damage.as_f64()
                    {
                        *damage = Value::from((d * count(right) / count(base)).round_ties_even());
                    }
                }
                Value::Object(out)
            }
            (Value::Array(la), Value::Array(ra)) => self.merge_array(field, la, ra, a.and_then(Value::as_array), shallow),
            _ => take_changed(l, r, a),
        }
    }

    /// MergeDifferentModels: an emission with more shots (a line first) wins; two projectiles
    /// merge shallowly; any other pair keeps left's.
    fn merge_different(&self, lo: &Map<String, Value>, ro: &Map<String, Value>, a: Option<&Value>, field: &str) -> Value {
        let (l, r) = (Value::Object(lo.clone()), Value::Object(ro.clone()));
        if field.contains("emission") {
            let count = |o: &Map<String, Value>| if o.get("kind").is_some_and(|k| k == "Line") { 10000 } else { o.get("count").and_then(Value::as_u64).unwrap_or(1) };
            return if count(ro) > count(lo) { r } else { l };
        }
        if is_projectile(lo) && is_projectile(ro) && a.and_then(Value::as_object).is_some_and(is_projectile) {
            return self.merge(&l, &r, a, field, true);
        }
        l
    }

    /// MergeArray.
    fn merge_array(&self, field: &str, la: &[Value], ra: &[Value], aa: Option<&Vec<Value>>, shallow: bool) -> Value {
        if la == ra && !la.iter().any(Value::is_object) {
            return Value::Array(la.to_vec());
        }
        // Lists of parts: each of left's merged with the first of right's that is the same part
        // (unless shallow), then right's that match none of left's added.
        if !(la.is_empty() && ra.is_empty()) && la.iter().chain(ra).all(Value::is_object) {
            let mut out = Vec::with_capacity(la.len() + ra.len());
            for lv in la {
                match ra.iter().find(|rv| self.same(lv, rv, true, field)) {
                    Some(rv) if !shallow => {
                        let av = aa.and_then(|aa| aa.iter().find(|x| self.same(lv, x, true, field)));
                        out.push(self.merge(lv, rv, av, field, false));
                    }
                    _ => out.push(lv.clone()),
                }
            }
            out.extend(ra.iter().filter(|rv| !la.iter().any(|lv| self.same(lv, rv, true, field))).cloned());
            return Value::Array(out);
        }
        // A fixed group of numbers (a C# model's separate fields here): part by part.
        if la.len() == ra.len() && aa.is_none_or(|aa| aa.len() == la.len()) && la.iter().chain(ra).any(Value::is_number) {
            return Value::Array(la.iter().zip(ra).enumerate().map(|(i, (lv, rv))| self.merge(lv, rv, aa.and_then(|aa| aa.get(i)), field, false)).collect());
        }
        // Other lists: right's when only right changed the length, else left's.
        match aa {
            Some(aa) if la.len() == aa.len() && ra.len() != aa.len() => Value::Array(ra.to_vec()),
            _ => Value::Array(la.to_vec()),
        }
    }
}

/// A state's attacks: its own, and with `abilities` its abilities' too.
fn attacks_mut(state: &mut Value, abilities: bool) -> Vec<&mut Value> {
    let mut out = Vec::new();
    let Some(o) = state.as_object_mut() else { return out };
    for (k, v) in o.iter_mut() {
        match (k.as_str(), v) {
            ("attacks", Value::Array(list)) => out.extend(list.iter_mut()),
            ("abilities", Value::Array(list)) if abilities => {
                for ab in list {
                    if let Some(Value::Array(acts)) = ab.get_mut("activate") {
                        for act in acts {
                            if let Some(Value::Array(atk)) = act.get_mut("attacks") {
                                out.extend(atk.iter_mut());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A part of a fix's path.
#[derive(Debug, PartialEq)]
enum Seg {
    Key(String),
    Index(usize),
    All,
    /// `**`: this value, when it is an object, and every object inside it.
    Deep,
    /// `[...]`: in a list its parts that pass, on an object the object if it passes.
    Filter(Vec<Cond>),
}
/// One test in a `[...]` filter.
#[derive(Debug, PartialEq)]
enum Cond {
    /// `[field]`: the field is there and not null.
    Has(String),
    /// `[field=a|b]`: the field (or, with no field, the value itself) is one of these; a list
    /// field passes when any of its parts is.
    Is(Option<String>, Vec<String>),
    /// `[field~=text]`: the field is a string with that text in it.
    Contains(String, String),
}
fn parse_path(p: &str) -> Result<Vec<Seg>, String> {
    let Some(rest) = p.strip_prefix('/') else { return Err(format!("path {p:?} must start with /")) };
    if p.len() > 256 {
        return Err(format!("path {p:?} is longer than 256 characters"));
    }
    if rest.is_empty() {
        return Ok(Vec::new());
    }
    rest.split('/')
        .map(|s| {
            if s.is_empty() {
                Err(format!("path {p:?} has an empty part"))
            } else if s == "*" {
                Ok(Seg::All)
            } else if s == "**" {
                Ok(Seg::Deep)
            } else if let Some(inner) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let bad = || format!("path {p:?}: {s} must be [field], [field=value], [field~=text], [=value] or several joined by &");
                inner
                    .split('&')
                    .map(|c| match c.split_once('=') {
                        Some((k, v)) if k.ends_with('~') && k.len() > 1 && !v.is_empty() => Ok(Cond::Contains(k.trim_end_matches('~').to_string(), v.to_string())),
                        Some((k, v)) if !v.is_empty() && !k.ends_with('~') => Ok(Cond::Is((!k.is_empty()).then(|| k.to_string()), v.split('|').map(str::to_string).collect())),
                        None if !c.is_empty() => Ok(Cond::Has(c.to_string())),
                        _ => Err(bad()),
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Seg::Filter)
            } else if let Ok(i) = s.parse::<usize>() {
                Ok(Seg::Index(i))
            } else {
                Ok(Seg::Key(s.to_string()))
            }
        })
        .collect()
}
fn path(p: &str) -> Vec<Seg> {
    parse_path(p).unwrap_or_default()
}
fn is_one_of(v: &Value, wants: &[String]) -> bool {
    match v {
        Value::String(s) => wants.iter().any(|w| w == s),
        Value::Array(a) => a.iter().any(|x| is_one_of(x, wants)),
        Value::Null => false,
        other => {
            let s = other.to_string();
            wants.iter().any(|w| *w == s || w.parse::<f64>().ok().zip(other.as_f64()).is_some_and(|(a, b)| a == b))
        }
    }
}
fn passes(v: &Value, conds: &[Cond]) -> bool {
    conds.iter().all(|c| match c {
        Cond::Has(k) => v.get(k).is_some_and(|x| !x.is_null()),
        Cond::Is(Some(k), wants) => v.get(k).is_some_and(|x| is_one_of(x, wants)),
        Cond::Is(None, wants) => is_one_of(v, wants),
        Cond::Contains(k, text) => v.get(k).and_then(Value::as_str).is_some_and(|s| s.contains(text.as_str())),
    })
}
/// The values at a path, in order (outer parts before the parts inside them).
fn select<'a>(v: &'a Value, segs: &[Seg], out: &mut Vec<&'a Value>) {
    let Some((s, rest)) = segs.split_first() else {
        out.push(v);
        return;
    };
    match (s, v) {
        (Seg::Key(k), Value::Object(o)) => o.get(k).into_iter().for_each(|c| select(c, rest, out)),
        (Seg::Index(i), Value::Object(o)) => o.get(&i.to_string()).into_iter().for_each(|c| select(c, rest, out)),
        (Seg::Index(i), Value::Array(a)) => a.get(*i).into_iter().for_each(|c| select(c, rest, out)),
        (Seg::All, Value::Array(a)) => a.iter().for_each(|c| select(c, rest, out)),
        (Seg::Filter(c), Value::Array(a)) => a.iter().filter(|x| passes(x, c)).for_each(|x| select(x, rest, out)),
        (Seg::Filter(c), Value::Object(_)) if passes(v, c) => select(v, rest, out),
        (Seg::Deep, _) => {
            if v.is_object() {
                select(v, rest, out);
            }
            match v {
                Value::Object(o) => o.values().for_each(|c| select(c, segs, out)),
                Value::Array(a) => a.iter().for_each(|c| select(c, segs, out)),
                _ => {}
            }
        }
        _ => {}
    }
}
/// Calls `f` on each value at a path (`create`: the last part may be a field to add). Under `**`
/// the parts inside an object are visited before it.
fn visit_mut(v: &mut Value, segs: &[Seg], create: bool, f: &mut dyn FnMut(&mut Value)) {
    let Some((s, rest)) = segs.split_first() else {
        f(v);
        return;
    };
    match (s, v) {
        (Seg::Key(k), Value::Object(o)) => {
            if rest.is_empty() && create && !o.contains_key(k) {
                o.insert(k.clone(), Value::Null);
            }
            if let Some(c) = o.get_mut(k) {
                visit_mut(c, rest, create, f);
            }
        }
        (Seg::Index(i), Value::Object(o)) => {
            if let Some(c) = o.get_mut(&i.to_string()) {
                visit_mut(c, rest, create, f);
            }
        }
        (Seg::Index(i), Value::Array(a)) => {
            if let Some(c) = a.get_mut(*i) {
                visit_mut(c, rest, create, f);
            }
        }
        (Seg::All, Value::Array(a)) => a.iter_mut().for_each(|c| visit_mut(c, rest, create, f)),
        (Seg::Filter(c), Value::Array(a)) => a.iter_mut().filter(|x| passes(x, c)).for_each(|x| visit_mut(x, rest, create, f)),
        (Seg::Filter(c), v @ Value::Object(_)) => {
            if passes(v, c) {
                visit_mut(v, rest, create, f);
            }
        }
        (Seg::Deep, v) => {
            match v {
                Value::Object(o) => o.values_mut().for_each(|c| visit_mut(c, segs, create, f)),
                Value::Array(a) => a.iter_mut().for_each(|c| visit_mut(c, segs, create, f)),
                _ => {}
            }
            if v.is_object() {
                visit_mut(v, rest, create, f);
            }
        }
        _ => {}
    }
}

/// Where a fix runs: the state's tiers and every state of its tower before any fix.
pub struct FixCtx<'a> {
    pub tiers: [u8; 3],
    pub states: &'a Map<String, Value>,
    rules: &'a Compiled,
}
impl FixCtx<'_> {
    fn attack(&self, tiers: [u8; 3], name: &str) -> Option<&Value> {
        self.states.get(&key(tiers))?["attacks"].as_array()?.iter().find(|a| a["model_name"] == name)
    }

    fn rebase_attack(&self, state: &mut Value, source: &str, target: &str, base: usize, limit: u8, copy_changed: Option<&str>) {
        let Some(attacks) = state["attacks"].as_array_mut() else { return };
        let Some(ground) = attacks.iter().find(|a| a["model_name"] == source).cloned() else { return };
        let mut origin = [0; 3];
        origin[base] = self.tiers[base];
        let Some(template) = self.attack(origin, target) else {
            // An attack introduced later on the base path supplies the firing geometry.
            if let Some(later) = (origin[base] + 1..=5).find_map(|level| {
                origin[base] = level;
                self.attack(origin, target)
            }) {
                let mut converted = later.clone();
                let mut weapon = ground["weapons"][0].clone();
                // (Attacks a mod edit left without weapons, or with a non-object one: left as they are.)
                if !(weapon.is_object() || weapon.is_null()) || !converted.is_object()
                    || !converted["weapons"].as_array().is_some_and(|w| w.first().is_some_and(|w| w.is_object() || w.is_null())) { return }
                for field in ["emission", "from_air"] {
                    weapon[field] = later["weapons"][0][field].clone();
                }
                converted["weapons"][0] = weapon;
                converted["range"] = ground["range"].clone();
                attacks.retain(|a| a["model_name"] != source && a["model_name"] != target);
                attacks.push(converted);
            }
            return;
        };
        let mut alternate = attacks.iter().find(|a| a["model_name"] == target).unwrap_or(template).clone();
        let original = &template["weapons"][0];
        let mut weapon = original.clone();
        for (axis, level) in self.tiers.into_iter().enumerate() {
            if axis == base || level == 0 { continue }
            let mut cross = origin;
            cross[axis] = level.min(limit);
            if let Some(other) = self.attack(cross, target) {
                weapon = self.rules.merge(&weapon, &other["weapons"][0], Some(original), "", false);
            }
            let single = |n| {
                let mut tiers = [0; 3];
                tiers[axis] = n;
                self.attack(tiers, source)
            };
            let Some(ancestor) = (cross[axis]..level).find_map(single) else { continue };
            let Some(right) = single(level) else { continue };
            if original["name"] == ground["weapons"][0]["name"] {
                let old = &ancestor["weapons"][0];
                let new = &right["weapons"][0];
                let emission = weapon["emission"].clone();
                weapon = self.rules.merge(&weapon, new, Some(old), "", false);
                if new["emission"]["kind"] != emission["kind"] {
                    weapon["emission"] = emission;
                }
                if let Some(selector) = copy_changed
                    && let Some(value) = first(new, selector).filter(|v| Some(*v) != first(old, selector))
                {
                    visit_mut(&mut weapon, &path(selector), false, &mut |v| *v = value.clone());
                }
            }
            for field in ["exclude_tags", "require_tags", "exclude_bloons"] {
                if let (Some(out), Some(old), Some(new)) = (alternate[field].as_array_mut(),
                    ancestor[field].as_array(), right[field].as_array()) {
                    out.retain(|v| !old.contains(v) || new.contains(v));
                    out.extend(new.iter().filter(|v| !old.contains(v)).cloned());
                }
            }
            for field in ["cant_moab", "only_moab"] {
                if right[field] != ancestor[field] {
                    alternate[field] = right[field].clone();
                }
            }
        }
        alternate["weapons"][0] = weapon;
        attacks.retain(|a| a["model_name"] != source);
        if let Some(current) = attacks.iter_mut().find(|a| a["model_name"] == target) {
            *current = alternate;
        } else {
            attacks.push(alternate);
        }
    }

    /// A `from_tier` template ("{0}00": this state's top path tier, the others 0).
    fn state(&self, template: &str) -> Option<&Value> {
        self.states.get(&fill_tier(template, self.tiers)?)
    }
}
fn fill_tier(template: &str, t: [u8; 3]) -> Option<String> {
    let k = template.replace("{0}", &t[0].to_string()).replace("{1}", &t[1].to_string()).replace("{2}", &t[2].to_string());
    triple(&k).filter(|x| x.iter().all(|&p| p <= 5)).map(|_| k)
}
fn first<'a>(v: &'a Value, p: &str) -> Option<&'a Value> {
    let mut found = Vec::new();
    select(v, &path(p), &mut found);
    found.first().copied()
}
fn creates(p: &str) -> bool {
    !path(p).contains(&Seg::Deep)
}

impl FixAction {
    fn validate(&self) -> Result<(), String> {
        let fields = |l: &Vec<String>| {
            if l.len() > 32 || l.iter().any(|f| f.is_empty() || f.len() > 64) {
                Err("keep and remove list at most 32 field names".to_string())
            } else {
                Ok(())
            }
        };
        let tier = |t: &Option<String>| match t {
            Some(t) if fill_tier(t, [0, 0, 0]).is_none() || t.len() > 16 => {
                Err(format!("tier {t:?} must be three tiers, each a digit or {{0}}, {{1}} or {{2}} (this state's tier in that path)"))
            }
            _ => Ok(()),
        };
        let finite = |x: f64, what: &str| if x.is_finite() { Ok(()) } else { Err(format!("{what} must be a number")) };
        match self {
            FixAction::Set { path, .. } | FixAction::SetMax { path } => parse_path(path).map(drop),
            FixAction::SetFrom { path, from, add, mult, from_tier, times, divide } => {
                finite(*add, "set_from's add")?;
                finite(*mult, "set_from's mult")?;
                parse_path(path)?;
                parse_path(from)?;
                tier(from_tier)?;
                for r in times.iter().chain(divide) {
                    tier(&Some(r.tier.clone()))?;
                    parse_path(&r.path)?;
                }
                if times.len() + divide.len() > 8 {
                    return Err("set_from takes at most 8 times and divide values".into());
                }
                Ok(())
            }
            FixAction::Copy { from, to, keep, remove, from_tier, unless_same_in } => {
                parse_path(from)?;
                parse_path(to)?;
                tier(from_tier)?;
                tier(unless_same_in)?;
                fields(keep)?;
                fields(remove)
            }
            FixAction::KeepFirst { path, where_, .. } => {
                parse_path(path)?;
                parse_path(where_).map(drop)
            }
            FixAction::Remove { path } => match parse_path(path)?.last() {
                None | Some(Seg::Deep) => Err(format!("remove's path {path:?} must end in a field, a number, * or a [...] filter")),
                _ => Ok(()),
            },
            FixAction::Scale { path, by, .. } => {
                finite(*by, "scale's by")?;
                parse_path(path).map(drop)
            }
            FixAction::RebaseAttack { source, target, base_path, cross_limit, copy_changed } => {
                if *base_path >= 3 || *cross_limit > 5 || source == target {
                    return Err("rebase_attack needs distinct names, base_path 0..2 and cross_limit 0..5".into());
                }
                if let Some(selector) = copy_changed {
                    parse_path(selector)?;
                }
                fields(&vec![source.clone(), target.clone()])
            }
            FixAction::Gather { from, to } => {
                if from.is_empty() || from.len() > 16 {
                    return Err("gather takes 1 to 16 from paths".into());
                }
                for f in from {
                    parse_path(f)?;
                }
                parse_path(to).map(drop)
            }
        }
    }
    fn apply(&self, state: &mut Value, ctx: &FixCtx) {
        match self {
            FixAction::Set { path: p, value } => visit_mut(state, &path(p), creates(p), &mut |v| *v = value.clone()),
            FixAction::SetFrom { path: p, from, add, mult, from_tier, times, divide } => {
                let src = match from_tier {
                    Some(t) => ctx.state(t),
                    None => Some(&*state),
                };
                let Some(mut x) = src.and_then(|s| first(s, from)).and_then(Value::as_f64) else { return };
                for (r, div) in times.iter().map(|r| (r, false)).chain(divide.iter().map(|r| (r, true))) {
                    let Some(y) = ctx.state(&r.tier).and_then(|s| first(s, &r.path)).and_then(Value::as_f64) else { return };
                    if div {
                        if y == 0.0 {
                            return;
                        }
                        x /= y;
                    } else {
                        x *= y;
                    }
                }
                let to = x * mult + add;
                // (A whole-number field keeps whole numbers, cut toward 0 as C#'s int sums are.)
                visit_mut(state, &path(p), creates(p), &mut |v| {
                    let int = v.is_i64() || v.is_u64();
                    *v = num(if int { to.trunc() } else { to }, int);
                });
            }
            FixAction::Copy { from, to, keep, remove, from_tier, unless_same_in } => {
                let src = match from_tier {
                    Some(t) => ctx.state(t),
                    None => Some(&*state),
                };
                let Some(src) = src.and_then(|s| first(s, from)).cloned() else { return };
                if let Some(t) = unless_same_in
                    && ctx.state(t).and_then(|s| first(s, from)) == Some(&src) {
                        return;
                    }
                visit_mut(state, &path(to), false, &mut |v| {
                    let mut new = src.clone();
                    if let Some(o) = new.as_object_mut() {
                        for k in remove {
                            o.remove(k);
                        }
                        for k in keep {
                            match v.get(k) {
                                Some(kv) => {
                                    o.insert(k.clone(), kv.clone());
                                }
                                None => {
                                    o.remove(k);
                                }
                            }
                        }
                    }
                    *v = new;
                });
            }
            FixAction::KeepFirst { path: p, where_, equals } => {
                let w = path(where_);
                visit_mut(state, &path(p), false, &mut |v| {
                    let Some(list) = v.as_array_mut() else { return };
                    let hit = |x: &Value| {
                        let mut found = Vec::new();
                        select(x, &w, &mut found);
                        found.contains(&equals)
                    };
                    let idx: Vec<usize> = (0..list.len()).filter(|&i| hit(&list[i])).collect();
                    if idx.len() > 1 {
                        let first = list[idx[0]].clone();
                        for &i in idx.iter().rev() {
                            list.remove(i);
                        }
                        list.push(first);
                    }
                });
            }
            FixAction::Remove { path: p } => {
                let mut segs = path(p);
                let Some(last) = segs.pop() else { return };
                visit_mut(state, &segs, false, &mut |v| match (&last, v) {
                    (Seg::Key(k), Value::Object(o)) => {
                        o.remove(k);
                    }
                    (Seg::Index(i), Value::Object(o)) => {
                        o.remove(&i.to_string());
                    }
                    (Seg::Index(i), Value::Array(a)) => {
                        if *i < a.len() {
                            a.remove(*i);
                        }
                    }
                    (Seg::All, Value::Array(a)) => a.clear(),
                    (Seg::Filter(c), Value::Array(a)) => a.retain(|x| !passes(x, c)),
                    _ => {}
                });
            }
            FixAction::SetMax { path: p } => {
                let mut found = Vec::new();
                select(state, &path(p), &mut found);
                let Some(max) = found.iter().filter_map(|v| v.as_f64()).reduce(f64::max) else { return };
                visit_mut(state, &path(p), false, &mut |v| {
                    if v.is_number() {
                        *v = num(max, v.is_i64() || v.is_u64());
                    }
                });
            }
            FixAction::Scale { path: p, by, indices } => {
                let mut position = 0usize;
                visit_mut(state, &path(p), false, &mut |v| {
                    if indices.as_ref().is_none_or(|list| list.iter().any(|&i| i as usize == position))
                        && let Some(x) = v.as_f64()
                    {
                        *v = num(x * by, v.is_i64() || v.is_u64());
                    }
                    position += 1;
                });
            }
            FixAction::RebaseAttack { source, target, base_path, cross_limit, copy_changed } => {
                ctx.rebase_attack(state, source, target, *base_path, *cross_limit, copy_changed.as_deref());
            }
            FixAction::Gather { from, to } => {
                let got: Vec<Value> = from.iter().filter_map(|f| first(state, f).cloned()).collect();
                visit_mut(state, &path(to), false, &mut |v| *v = Value::Array(got.clone()));
            }
        }
    }
}

fn num(x: f64, int: bool) -> Value {
    if int && x.fract() == 0.0 && x.abs() < 9e15 {
        Value::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

/// MergeString (and flags): right's value when left still has the ancestor's and right changed it.
fn take_changed(l: &Value, r: &Value, a: Option<&Value>) -> Value {
    if a.is_some_and(|a| a == l) && Some(r) != a { r.clone() } else { l.clone() }
}

/// One state merged from its parents with these rules.
#[cfg(test)]
pub fn merge_state(rules: &MergeRules, left: &Value, right: &Value, ancestor: &Value) -> Value {
    let compiled = Compiled::new(rules);
    let mut state = compiled.merge_state(left, right, ancestor);
    compiled.fix_small_ranges(&mut state);
    state
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    const DART: [u8; 3] = [0, 2, 1];
    fn merge(l: &Value, r: &Value, a: &Value) -> Value {
        Compiled::new(&MergeRules::default()).merge(l, r, Some(a), "", false)
    }

    #[test]
    fn parents_follow_the_btd6_mod() {
        // Dart Monkey: top > bottom > middle.
        assert_eq!(parents(DART, [4, 3, 0], false), ([4, 2, 0], [2, 3, 0]));
        assert_eq!(parents(DART, [3, 3, 3], false), ([3, 0, 3], [3, 3, 0]));
        assert_eq!(parents(DART, [5, 5, 5], false), ([5, 0, 5], [5, 5, 0]));
        assert_eq!(parents(DART, [3, 3, 0], false), ([3, 2, 0], [2, 3, 0]));
        assert_eq!(parents(DART, [2, 2, 1], false), ([2, 2, 0], [2, 0, 1]));
        assert_eq!(parents(DART, [5, 2, 1], false), ([5, 2, 0], [5, 0, 1]));
        // Bomb Shooter: bottom > middle > top.
        assert_eq!(parents([2, 1, 0], [3, 3, 3], false), ([0, 3, 3], [3, 0, 3]));
        // Powers Pro: three tiers a path.
        assert_eq!(parents([0, 1, 2], [3, 2, 0], true), ([3, 0, 0], [0, 2, 0]));
    }

    #[test]
    fn numbers_add_and_scale_from_the_ancestor() {
        let a = json!({"range": 40.0, "rate": 1.0, "damage": 1, "camo": false, "display": "base", "portrait": "p000"});
        let l = json!({"range": 40.0, "rate": 0.5, "damage": 3, "camo": false, "display": "left", "portrait": "p200"});
        let r = json!({"range": 60.0, "rate": 0.8, "damage": 2, "camo": true, "display": "base", "portrait": "p020"});
        let m = merge_state(&MergeRules::default(), &l, &r, &a);
        assert_eq!(m["range"], json!(60.0));
        assert!((m["rate"].as_f64().unwrap() - 0.4).abs() < 1e-9, "rate scales: 0.5 x 0.8 / 1");
        assert_eq!(m["damage"], json!(4), "damage adds: 3 + (2 - 1)");
        assert_eq!(m["camo"], json!(true), "a flag right turned on");
        assert_eq!(m["display"], json!("left"), "left changed it: left's stays");
        assert_eq!(m["portrait"], json!("p200"), "the state's own fields are left's");
    }

    #[test]
    fn named_lists_match_by_name_and_gain_right_parts() {
        let a = json!({"attacks": [{"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 1.0, "proj": {"pierce": 2.0, "damage": 1.0}}]}]});
        let l = json!({"attacks": [{"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 1.0, "proj": {"pierce": 4.0, "damage": 1.0}}]}]});
        let r = json!({"attacks": [
            {"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 0.5, "proj": {"pierce": 2.0, "damage": 2.0}}]},
            {"model_name": "Extra", "range": 30}
        ]});
        let m = merge(&l, &r, &a);
        let at = m["attacks"].as_array().unwrap();
        assert_eq!(at.len(), 2, "right's new attack is added");
        assert_eq!(at[1]["model_name"], "Extra");
        let w = &at[0]["weapons"][0];
        assert_eq!(w["rate"], json!(0.5));
        assert_eq!(w["proj"]["pierce"], json!(4.0), "4 x 2 / 2");
        assert_eq!(w["proj"]["damage"], json!(2.0), "1 + (2 - 1)");
    }

    #[test]
    fn other_rates_offsets_and_animations_keep_left() {
        let a = json!({"rate_min": 0.1, "preempt_offset": [0.0, 0.0, 0.0], "turn_rate": 1.0});
        let l = json!({"rate_min": 0.2, "preempt_offset": [1.0, 0.0, 0.0], "turn_rate": 1.0});
        let r = json!({"rate_min": 0.3, "preempt_offset": [0.0, 5.0, 0.0], "turn_rate": 9.0});
        assert_eq!(merge(&l, &r, &a), l);
    }

    #[test]
    fn a_mod_can_change_the_merge_rules() {
        let a = json!({"damage": 2.0, "speed": 10.0, "label": "a", "parts": [{"key": "x", "n": 1}]});
        let l = json!({"damage": 4.0, "speed": 10.0, "label": "a", "parts": [{"key": "x", "n": 3}]});
        let r = json!({"damage": 3.0, "speed": 20.0, "label": "r", "parts": [{"key": "x", "n": 1}, {"key": "y", "n": 1}]});
        let rules = MergeRules { keep: vec!["Label".into()], scale: vec!["damage".into()], list_keys: vec!["key".into()], ..MergeRules::default() };
        let m = merge_state(&rules, &l, &r, &a);
        assert_eq!(m["damage"], json!(6.0), "scaled: 4 x 3 / 2");
        assert_eq!(m["speed"], json!(20.0), "added: 10 + (20 - 10)");
        assert_eq!(m["label"], json!("a"), "kept (names match without regard to case)");
        assert_eq!(m["parts"], json!([{"key": "x", "n": 3}, {"key": "y", "n": 1}]), "matched by the mod's list key");
    }

    #[test]
    fn new_attacks_reach_the_merged_range() {
        let a = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 40.0}]});
        let l = json!({"range": 60.0, "attacks": [{"model_name": "A", "range": 60.0}]});
        let r = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 40.0}, {"model_name": "B", "range": 40.0}, {"model_name": "G", "range": 9999999.0}]});
        let m = merge_state(&MergeRules::default(), &l, &r, &a);
        assert_eq!(m["attacks"][1]["range"], json!(60.0));
        assert_eq!(m["attacks"][2]["range"], json!(9999999.0), "map-wide attacks stay");
        let off = merge_state(&MergeRules { new_attacks_reach_range: false, attacks_reach_tower_range: false, ..MergeRules::default() }, &l, &r, &a);
        assert_eq!(off["attacks"][1]["range"], json!(40.0));
    }

    fn proj(pid: &str, pierce: f64, extra: Value) -> Value {
        let mut p = json!({"pid": pid, "pierce": pierce, "radius": 2.0, "damage": 1.0, "immune": 0});
        p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        p
    }

    #[test]
    fn different_parts_keep_left_and_more_shots_win() {
        // Emissions of different kinds: the one with more shots (a line beats any count).
        let e = |kind: &str, count: u32| json!({"kind": kind, "count": count});
        let w = |em: Value| json!({"weapons": [{"name": "W", "rate": 1.0, "emission": em}]});
        assert_eq!(merge(&w(e("Single", 1)), &w(e("Arc", 3)), &w(e("Single", 1)))["weapons"][0]["emission"], e("Arc", 3));
        assert_eq!(merge(&w(e("Arc", 5)), &w(e("Arc", 3)), &w(e("Arc", 1)))["weapons"][0]["emission"], e("Arc", 7), "same kind: merged, 5 + (3 - 1)");
        assert_eq!(merge(&w(e("Arc", 5)), &w(e("Arc", 3)), &w(e("Single", 1)))["weapons"][0]["emission"], e("Arc", 5), "an ancestor of another kind has no count");
        assert_eq!(merge(&w(e("Arc", 8)), &w(e("Line", 1)), &w(e("Single", 1)))["weapons"][0]["emission"], e("Line", 1));
        assert_eq!(merge(&w(e("Arc", 8)), &w(e("Random", 8)), &w(e("Single", 1)))["weapons"][0]["emission"], e("Arc", 8), "a tie keeps left's");
        // Other parts that aren't the same part (by name) keep left's whole.
        let a = json!({"zone": {"name": "Slow", "radius": 10.0}});
        let r = json!({"zone": {"name": "Freeze", "radius": 30.0}});
        assert_eq!(merge(&a, &r, &a), a);
    }

    #[test]
    fn projectiles_with_other_ids_merge_shallowly() {
        let anc = json!({"projectile": proj("Spike", 5.0, json!({"subs": [{"name": "A", "n": 1}]}))});
        let l = json!({"projectile": proj("Spike", 10.0, json!({"subs": [{"name": "A", "n": 2}]}))});
        let r = json!({"projectile": proj("Mine", 5.0, json!({"subs": [{"name": "A", "n": 5}, {"name": "B", "n": 1}], "explode": {"damage": 9.0}}))});
        let m = merge(&l, &r, &anc)["projectile"].clone();
        assert_eq!(m["pid"], "Mine", "right changed the id, so right's (MergeString)");
        assert_eq!(m["pierce"], json!(10.0), "members still merge");
        assert_eq!(m["explode"], json!({"damage": 9.0}), "right's new parts are added");
        // Shallow: the list's matching part is not merged, right's new part is added.
        assert_eq!(m["subs"], json!([{"name": "A", "n": 2}, {"name": "B", "n": 1}]));
        // Without an ancestor projectile there, left's stays whole.
        let m = merge(&l, &r, &json!({}))["projectile"].clone();
        assert_eq!(m, l["projectile"]);
    }

    #[test]
    fn bloon_properties_and_better_flags() {
        let a = json!({"immune": 0b0110, "camo": false, "ignore_blockers": false, "shared_range": true, "flag": true});
        let l = json!({"immune": 0b0100, "camo": false, "ignore_blockers": true, "shared_range": false, "flag": false});
        let r = json!({"immune": 0b0010, "camo": true, "ignore_blockers": false, "shared_range": true, "flag": true});
        let m = merge(&l, &r, &a);
        assert_eq!(m["immune"], json!(0), "pops what either parent pops");
        assert_eq!((m["camo"].as_bool(), m["ignore_blockers"].as_bool(), m["shared_range"].as_bool()), (Some(true), Some(true), Some(true)));
        assert_eq!(m["flag"], json!(false), "other flags: left changed it");
    }

    #[test]
    fn list_parts_match_the_first_same_part() {
        let atk = |name: &str, kind: &str, pierce: f64| json!({"model_name": name, "range": 40.0, "weapons": [{"name": "W", "rate": 1.0, "emission": {"kind": kind, "count": 1}, "projectile": proj("", pierce, json!({}))}]});
        // Two parts with one name: left's first takes right's first; a line attack never matches
        // another attack.
        let a = json!({"attacks": [atk("A", "Single", 1.0)]});
        let l = json!({"attacks": [atk("A", "Single", 3.0), atk("A", "Single", 7.0)]});
        let r = json!({"attacks": [atk("A", "Single", 2.0), atk("A", "Line", 9.0)]});
        let m = merge(&l, &r, &a);
        let at = m["attacks"].as_array().unwrap();
        assert_eq!(at.len(), 3);
        assert_eq!(at[0]["weapons"][0]["projectile"]["pierce"], json!(6.0), "3 x 2 / 1");
        assert_eq!(at[1]["weapons"][0]["projectile"]["pierce"], json!(14.0), "also matched right's first");
        assert_eq!(at[2]["weapons"][0]["emission"]["kind"], "Line", "the line attack is added");
        // An empty list takes the other's parts.
        assert_eq!(merge(&json!({"attacks": []}), &json!({"attacks": [atk("B", "Single", 1.0)]}), &json!({"attacks": []}))["attacks"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn same_abilities_by_name_and_shared_prefix() {
        let ab = |name: &str, cd: f64| json!({"name": name, "cooldown": cd, "activate": []});
        let a = json!({"abilities": [ab("Super Monkey Beacon", 60.0)]});
        let l = json!({"abilities": [ab("Super Monkey Beacon", 50.0)]});
        let r = json!({"abilities": [ab("Super Monkey Beacon Pro", 40.0)]});
        let m = merge(&l, &r, &a);
        assert_eq!(m["abilities"].as_array().unwrap().len(), 1, "one ability");
        assert_eq!(m["abilities"][0]["cooldown"], json!(30.0));
        let r = json!({"abilities": [ab("Other", 40.0)]});
        assert_eq!(merge(&l, &r, &a)["abilities"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn attacks_reach_the_tower_range() {
        let a = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 40.0}]});
        let l = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 30.0}]});
        let r = json!({"range": 50.0, "attacks": [{"model_name": "A", "range": 40.0}],
            "abilities": [{"name": "X", "cooldown": 1.0, "activate": [{"attacks": [{"model_name": "S", "range": 10.0}]}]}]});
        let m = merge_state(&MergeRules::default(), &l, &r, &a);
        assert_eq!(m["range"], json!(50.0));
        assert_eq!(m["attacks"][0]["range"], json!(50.0), "the tower's own attack");
        assert_eq!(m["abilities"][0]["activate"][0]["attacks"][0]["range"], json!(10.0), "not above right's range: abilities' stay");
    }

    fn fix(v: Value) -> Fix {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn fixes_set_copy_and_keep_first() {
        let mut s = json!({"range": 40.0, "zones": [{"radius": 10.0}], "bank": null,
            "attacks": [
                {"model_name": "A", "camo": false, "weapons": [{"emission": {"kind": "Line"}, "projectile": {"pid": "P", "age_lifespan": 3.0}}]},
                {"model_name": "B", "weapons": [{"emission": {"kind": "Single"}}]},
                {"model_name": "C", "weapons": [{"emission": {"kind": "Line"}}]}],
            "abilities": [{"name": "Bomb Blitz", "activate": [{"one_shot": false, "attacks": [{"weapons": [{"projectile": {"pid": "S", "age_random": [1, 2], "age_lifespan": 9.0}}]}]}]}]});
        let f = fix(json!({"actions": [
            {"do": "set", "path": "/attacks/*/camo", "value": true},
            {"do": "set", "path": "/abilities/[name=Bomb Blitz]/activate/*/one_shot", "value": true},
            {"do": "set", "path": "/bank/auto", "value": true},
            {"do": "set_from", "path": "/zones/0/radius", "from": "/range", "add": 5},
            {"do": "copy", "from": "/attacks/0/weapons/0/projectile", "to": "/abilities/0/activate/*/attacks/*/weapons/0/projectile", "keep": ["age_random"], "remove": ["age_lifespan"]},
            {"do": "keep_first", "path": "/attacks", "where": "/weapons/*/emission/kind", "equals": "Line"}]}));
        let none = Map::new();
        for a in &f.actions {
            a.apply(&mut s, &FixCtx { tiers: [0, 0, 0], states: &none, rules: &Compiled::new(&MergeRules::default()) });
        }
        assert_eq!(s["attacks"].as_array().unwrap().iter().map(|a| a["model_name"].as_str().unwrap()).collect::<Vec<_>>(), ["B", "A"], "one line attack, put last");
        assert!(s["attacks"].as_array().unwrap().iter().all(|a| a["camo"] == true), "a missing last field is added");
        assert_eq!(s["abilities"][0]["activate"][0]["one_shot"], true);
        assert!(s["bank"].is_null(), "nothing to set inside a missing part");
        assert_eq!(s["zones"][0]["radius"], json!(45.0));
        assert_eq!(s["abilities"][0]["activate"][0]["attacks"][0]["weapons"][0]["projectile"], json!({"pid": "P", "age_random": [1, 2]}));
        // Bad fixes are refused with the fix's number.
        for (bad, says) in [(json!({"fixes": [{"actions": [{"do": "set", "path": "attacks", "value": 1}]}]}), "fix 1: path \"attacks\" must start with /"),
            (json!({"fixes": [{"when": [6, 0, 0], "actions": [{"do": "set", "path": "/a", "value": 1}]}]}), "when gives a tier"),
            (json!({"fixes": [{"actions": []}]}), "1 to 32 changes"),
            (json!({"fixes": [{"actions": [{"do": "set", "path": "/a/[x=]", "value": 1}]}]}), "[field=value]"),
            (json!({"fixes": [{"when": [0, 3, 0], "below": [6, 3, 6], "actions": [{"do": "set", "path": "/a", "value": 1}]}]}), "below gives a tier"),
            (json!({"fixes": [{"actions": [{"do": "remove", "path": "/a/**"}]}]}), "remove's path"),
            (json!({"fixes": [{"actions": [{"do": "copy", "from": "/a", "to": "/b", "from_tier": "{3}00"}]}]}), "must be three tiers")] {
            assert!(serde_json::from_value::<Generate>(bad).unwrap().validate().unwrap_err().contains(says), "{says}");
        }
        assert!(serde_json::from_value::<Generate>(json!({"fixes": [{"actions": [{"do": "nope", "path": "/a"}]}]})).is_err());
    }

    #[test]
    fn deep_paths_filters_and_more_actions() {
        let none = Map::new();
        let ctx = FixCtx { tiers: [0, 3, 2], states: &none, rules: &Compiled::new(&MergeRules::default()) };
        let mut s = json!({"attacks": [
            {"exclude_tags": ["Moabs", "Camo"], "cant_moab": true, "weapons": [
                {"name": "MainFollowUp", "custom_start": 0.0, "projectile": {"pid": "Glob", "retarget": {"distance": 5}, "path": {"speed": 3},
                    "tag_mods": [{"tag": "Moabs", "mult": 3.0}], "effect_mods": [{"tags": ["Moabs"], "prevent": true}, {"tags": ["Ceramic"], "prevent": false}],
                    "effects": [{"kind": "slow", "lifespan": 2.0}, {"kind": "dot", "lifespan": 11.0}, {"kind": "mark", "lifespan": 1.0}]}},
                {"name": "Third", "rate": 1.0, "projectile": {"pid": "Explosion", "path": {"speed": 1}, "tag_mods": [{"tag": "Ceramic", "mult": 2.0}, {"tag": "Fortified", "mult": 2.0}]}}]}]});
        for a in [
            json!({"do": "set", "path": "/**/[retarget]/path", "value": null}),
            json!({"do": "set", "path": "/**/missing", "value": 1}),
            json!({"do": "remove", "path": "/**/effect_mods/[prevent=true]"}),
            json!({"do": "remove", "path": "/**/exclude_tags/[=Moabs]"}),
            json!({"do": "set_max", "path": "/**/effects/[kind=slow|dot]/lifespan"}),
            json!({"do": "set", "path": "/**/weapons/[name~=FollowUp]/custom_start", "value": 2}),
            json!({"do": "scale", "path": "/attacks/0/weapons/[name=Third]/rate", "by": 0.2}),
            json!({"do": "gather", "from": ["/**/tag_mods/[tag=Moabs]", "/**/tag_mods/[tag=Ceramic]"], "to": "/**/[pid=Explosion]/tag_mods"}),
        ] {
            let a: FixAction = serde_json::from_value(a).unwrap();
            a.validate().unwrap();
            a.apply(&mut s, &ctx);
        }
        let w = &s["attacks"][0]["weapons"];
        assert!(w[0]["projectile"]["path"].is_null(), "a seeking projectile loses its path");
        assert_eq!(w[1]["projectile"]["path"], json!({"speed": 1}));
        assert!(s.to_string().find("missing").is_none(), "set adds no fields under **");
        assert_eq!(w[0]["projectile"]["effect_mods"], json!([{"tags": ["Ceramic"], "prevent": false}]));
        assert_eq!(s["attacks"][0]["exclude_tags"], json!(["Camo"]));
        let life: Vec<f64> = w[0]["projectile"]["effects"].as_array().unwrap().iter().map(|e| e["lifespan"].as_f64().unwrap()).collect();
        assert_eq!(life, [11.0, 11.0, 1.0]);
        assert_eq!(w[0]["custom_start"], json!(2));
        assert_eq!(w[1]["rate"].as_f64().unwrap(), 0.2);
        assert_eq!(w[1]["projectile"]["tag_mods"], json!([{"tag": "Moabs", "mult": 3.0}, {"tag": "Ceramic", "mult": 2.0}]));
        // Another state's values: this one's middle path alone, scaled by its bottom path's.
        let mut states = Map::new();
        states.insert("000".into(), json!({"cap": 10, "theme": "Default"}));
        states.insert("030".into(), json!({"cap": 40, "theme": "Scrap", "mode": true}));
        states.insert("002".into(), json!({"cap": 15, "theme": "Default"}));
        let ctx = FixCtx { tiers: [0, 3, 2], states: &states, rules: &Compiled::new(&MergeRules::default()) };
        let mut s = json!({"cap": 7, "theme": "Mixed", "mode": false});
        for a in [
            json!({"do": "set_from", "path": "/cap", "from": "/cap", "from_tier": "0{1}0", "times": [{"tier": "00{2}", "path": "/cap"}], "divide": [{"tier": "000", "path": "/cap"}]}),
            json!({"do": "copy", "from": "/mode", "to": "/mode", "from_tier": "0{1}0"}),
            json!({"do": "copy", "from": "/theme", "to": "/theme", "from_tier": "00{2}"}),
            json!({"do": "copy", "from": "/theme", "to": "/theme", "from_tier": "0{1}0", "unless_same_in": "000"}),
        ] {
            let a: FixAction = serde_json::from_value(a).unwrap();
            a.validate().unwrap();
            a.apply(&mut s, &ctx);
        }
        assert_eq!(s, json!({"cap": 60, "theme": "Scrap", "mode": true}));
    }

    #[test]
    fn rebase_attack_leaves_attacks_without_usable_weapons_alone() {
        // The target attack first appears at 3-0-0; a mod edit left it, or the source, with no
        // weapons list, an empty one, or a number for a weapon. Nothing changes and nothing crashes.
        let rebase: FixAction = serde_json::from_value(json!({"do": "rebase_attack", "source": "Ground", "target": "Air", "base_path": 0, "cross_limit": 5})).unwrap();
        rebase.validate().unwrap();
        let ground = |weapons: Value| json!({"attacks": [{"model_name": "Ground", "range": 30, "weapons": weapons}]});
        for (later, source) in [(json!(null), json!([{}])), (json!([]), json!([{}])), (json!([4]), json!([{}])), (json!("x"), json!([{}])), (json!([{}]), json!([7]))] {
            let mut states = Map::new();
            states.insert("300".into(), json!({"attacks": [{"model_name": "Air", "weapons": later}]}));
            let ctx = FixCtx { tiers: [2, 0, 0], states: &states, rules: &Compiled::new(&MergeRules::default()) };
            let mut s = ground(source.clone());
            rebase.apply(&mut s, &ctx);
            assert_eq!(s, ground(source), "{later}");
        }
        // A usable one is still converted: the source's weapon with the later attack's emission.
        let mut states = Map::new();
        states.insert("300".into(), json!({"attacks": [{"model_name": "Air", "range": 99, "weapons": [{"emission": "arc", "from_air": true}]}]}));
        let ctx = FixCtx { tiers: [2, 0, 0], states: &states, rules: &Compiled::new(&MergeRules::default()) };
        let mut s = ground(json!([{"rate": 1}]));
        rebase.apply(&mut s, &ctx);
        assert_eq!(s["attacks"], json!([{"model_name": "Air", "range": 30, "weapons": [{"rate": 1, "emission": "arc", "from_air": true}]}]));
    }

    #[test]
    fn fixes_run_once_every_state_is_made_and_looks_follow_left() {
        let mut tt = vanilla_tower();
        let f = fix(json!({"when": [1, 0, 0], "below": [6, 6, 3], "actions": [{"do": "scale", "path": "/pierce", "by": 100}]}));
        fill_tower(&mut tt, DART, MAX_TOTAL, &MergeRules::default(), &[&f], &|_| true);
        let tiers = tt["tiers"].as_object().unwrap();
        // 3-3-1 is fixed once (its parents were merged unfixed); 1-3-3 is not (bottom path 3).
        assert_eq!(tiers["331"]["pierce"], json!(400));
        assert_eq!(tiers["133"]["pierce"], json!(2));
        assert_eq!(tiers["520"]["pierce"], json!(6), "vanilla states are never fixed");
        // 5-5-5's left parents run back to one vanilla state, which it looks like.
        let mut l = [5, 5, 5];
        while tiers.contains_key(&key(l)) && vanilla_tower()["tiers"].get(key(l)).is_none() {
            l = parents(DART, l, false).0;
        }
        assert_eq!(tt["look_like"]["555"], key(l));
    }

    /// The BTD6 mod's check case: a 5-5-5 Spike Factory throws its Super Mines with Spike Storm,
    /// from the mod's own data (path priority and fixes).
    #[test]
    fn linked_damage_is_opt_in_and_rounds_to_even() {
        let weapon = |kind: &str, count: u32| json!({
            "emission": {"kind":kind,"count":count},
            "projectile":{"link_radius":true,"damage":5.0}
        });
        let (left, right, base) = (weapon("Single", 1), weapon("Arc", 5), weapon("Arc", 2));
        let mut rules = MergeRules::default();
        let plain = merge_state(&rules, &left, &right, &base);
        assert_eq!(plain["emission"]["count"], 5);
        assert_eq!(plain["projectile"]["damage"], 5.0);
        rules.linked_emission_damage = true;
        let linked = merge_state(&rules, &left, &right, &base);
        assert_eq!(linked["emission"], left["emission"]);
        assert_eq!(linked["projectile"]["damage"], 12.0);
    }

    #[test]
    fn qualified_tier_names_do_not_block_weapon_merges() {
        let base = json!({"name":"Example-220","attacks":[{"model_name":"Main","weapons":[{"name":"A","rate":1.0}]}]});
        let left = json!({"name":"Example-320","attacks":[{"model_name":"Main","weapons":[{"name":"A","rate":0.5}]}]});
        let right = json!({"name":"Example-230","attacks":[{"model_name":"Main","weapons":[{"name":"B","rate":2.0}]}]});
        let merged = merge_state(&MergeRules::default(), &left, &right, &base);
        assert_eq!(merged["attacks"][0]["weapons"], json!([{"name":"A","rate":0.5},{"name":"B","rate":2.0}]));
    }

    #[test]
    #[ignore = "requires local_extracted/game/game.json"]
    fn extracted_crosspath_states() {
        let mut game: Value = serde_json::from_slice(&std::fs::read(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")
        ).unwrap()).unwrap();
        let mut edit = serde_json::from_slice::<Value>(
            include_bytes!("../../mods/ultimate-crosspathing/mod.json")
        ).unwrap()["content"][0].take();
        edit.as_object_mut().unwrap().remove("op");
        let mut scrap_edit = edit.clone();
        super::super::rules::fill_settings(&mut scrap_edit, &BTreeMap::from([("scrap_mode".into(), 1.0)])).unwrap();
        let mut scrap_spec: Generate = serde_json::from_value(scrap_edit).unwrap();
        scrap_spec.towers = Some(vec!["Bloonscrapper".into()]);
        let mut scrap_game = json!({"tower_tiers": {"Bloonscrapper": game["tower_tiers"]["Bloonscrapper"]}});
        scrap_spec.apply(&mut scrap_game).unwrap();
        let states = &scrap_game["tower_tiers"]["Bloonscrapper"]["tiers"];
        for k in ["555", "033", "330"] {
            assert_eq!(states[k]["scrapper"]["scrap_mode"], true);
            assert!(states[k]["abilities"][0]["loan"].is_null());
        }
        super::super::rules::fill_settings(&mut edit, &BTreeMap::from([("scrap_mode".into(), 0.0)])).unwrap();
        let spec: Generate = serde_json::from_value(edit).unwrap();
        let count = spec.apply(&mut game).unwrap();
        assert!(count >= 4374, "only generated {count} states");
        let power = |id: &str| &game["power_towers"][id]["tiers"]["tiers"]["333"];
        let beacon = power("SuperMonkeyBeacon");
        assert_eq!(game["power_towers"]["SuperMonkeyBeacon"]["tiers"]["tiers"]["212"]["abilities"][0]["cooldown"], 120);
        assert_eq!(beacon["abilities"][0]["activate"][0]["lifespan"], 3.05);
        assert_eq!(first(beacon, "/**/weapons/[name~=Third]/custom_start"), Some(&json!(3)));
        let boost = &power("MonkeyBoostPro")["abilities"][0];
        assert_eq!(boost["cooldown"], 60);
        assert_eq!(boost["supports"][0]["lifespan"], 30);
        assert_eq!(power("TechBotPrime")["attacks"], json!([]));
        assert_eq!(power("TechBotPrime")["abilities"][0]["tech_link"]["in_radius"], true);
        let tiers = &game["tower_tiers"];
        let state = |id: &str, key: &str| &tiers[id]["tiers"][key];
        for (tower, attacks, displays) in [("SuperMonkey", 4, 3), ("DartlingGunner", 8, 7),
            ("Mermonkey", 9, 8), ("MonkeyBuccaneer", 3, 1)] {
            assert_eq!(state(tower, "555")["attacks"].as_array().unwrap().len(), attacks, "{tower}");
            assert_eq!(tiers[tower]["attack_looks"]["555"].as_array().unwrap().len(), displays, "{tower}");
        }
        assert_eq!(power("PortableLakePro")["attacks"].as_array().unwrap().len(), 11);
        assert!((state("WizardMonkey", "343")["range"].as_f64().unwrap() - 90.0).abs() < 0.001);
        let spike = state("SpikeFactory", "555");
        let main = &spike["attacks"][0]["weapons"][0]["projectile"];
        let storm = &spike["abilities"][0]["activate"][0]["attacks"][0]["weapons"][0]["projectile"];
        assert_eq!(main["damage"], storm["damage"]);
        assert_eq!(main["on_exhaust"], storm["on_exhaust"]);
        let weapons = &state("MonkeyBuccaneer", "330")["attacks"][0]["weapons"];
        for (index, orig) in [(4, 2), (5, 3)] {
            assert!(weapons[index]["name"].as_str().unwrap().contains("Cannon"));
            let base = &state("MonkeyBuccaneer", "230")["attacks"][0]["weapons"][orig];
            assert_eq!(weapons[index]["rate"].as_f64().unwrap(), base["rate"].as_f64().unwrap() * 0.2);
        }
        let seek = &state("BoomerangMonkey", "503")["attacks"][0]["weapons"][0]["projectile"];
        assert!(seek["path"].is_null() && !seek["retarget"].is_null() && seek["travel_strait"] == true);
        let glue = &state("GlueGunner", "504")["attacks"][0];
        assert_eq!(glue["exclude_tags"], json!([]));
        assert_eq!(glue["weapons"][0]["projectile"]["exclude_tags"], json!([]));
        assert_eq!(state("Bloonscrapper", "555")["abilities"][0]["loan"]["amount"], 1500.0);
        for key in ["303", "404", "555"] {
            let attacks = state("Bloonscrapper", key)["attacks"].as_array().unwrap();
            assert_eq!(attacks.len(), 2, "{key}");
            assert!(attacks.iter().all(|a| a["weapons"][0]["from_air"] == true), "{key}");
        }
        let scrap = state("Bloonscrapper", "555");
        assert_eq!(first(scrap, "/abilities/**/scrap_proj/preloaded"), Some(&json!(1500.0)));
        let scale = first(scrap, "/abilities/**/scrap_proj/max_scale").unwrap().as_f64().unwrap();
        assert!((scale - 1.0162).abs() < 1e-6, "{scale}");
        assert_eq!(state("BananaFarm", "532")["bank"]["collect_on_full"], true);
        let ring = &state("TackShooter", "505")["attacks"][0]["weapons"][0];
        assert_eq!(ring["emission"]["kind"], "Single");
        assert_eq!(ring["projectile"]["damage"], 27.0);
        let carrier = state("MonkeyBuccaneer", "552");
        assert_eq!(carrier["attacks"][1]["weapons"][0]["max_subs"]["ids"], json!(["BuccaneerPlane"]));
        assert!(carrier["attacks"][0]["weapons"].as_array().unwrap().iter().all(|w| w["emission"]["arc_off"].is_null()));
        // Use the real simulation, including upgrade validation and ability spawning.
        let mut data: crate::data::GameData = serde_json::from_value(game).unwrap();
        data.upgrade_rules = Some(crate::modding::rules::UpgradeRules {
            max_paths: 3, max_above: 3, ..Default::default()
        });
        let mut sim = crate::game::Game::new(data);
        sim.cash = 1e9;
        let def = sim.tower_defs.iter().position(|(n, _)| n == "SpikeFactory").unwrap();
        let t = crate::game::tests_support::place_near(&mut sim, def, 300.0);
        for path in 0..3 {
            for _ in 0..5 {
                assert!(sim.upgrade(t, path));
            }
        }
        sim.start_round();
        sim.towers[t].ability_cd.clear();
        assert!(sim.activate_ability("Spike Storm"));
        let mut coverage = [false; 10];
        let samples: Vec<_> = (0..100).map(|i| sim.track.pos(sim.track.length() * i as f32 / 100.0)).collect();
        for _ in 0..180 {
            sim.step();
            for p in &sim.projectiles {
                if p.spec.damage >= 60.0 && !p.spec.on_exhaust.is_empty() {
                    for (i, sample) in samples.iter().enumerate() {
                        if (p.pos[0] - sample[0]).hypot(p.pos[1] - sample[1]) < 10.0 {
                            coverage[i / 10] = true;
                        }
                    }
                }
            }
        }
        // The path includes off-map entry and exit segments. Compare against the
        // actual target supplier, including the first and last eligible segments.
        let mut eligible = [false; 10];
        for set in &sim.towers[t].track_sets {
            if set.key.contains("SpikeStorm") && let Some((points, _, _)) = &set.supply {
                for (i, sample) in samples.iter().enumerate() {
                    if points.iter().any(|p| (p[0] - sample[0]).hypot(p[1] - sample[1]) < 10.0) {
                        eligible[i / 10] = true;
                    }
                }
            }
        }
        assert!(eligible.iter().filter(|&&v| v).count() >= 8, "{eligible:?}");
        assert!(eligible.iter().zip(coverage).all(|(&e, c)| !e || c), "{eligible:?} vs {coverage:?}");

        let def = sim.tower_defs.iter().position(|(n, _)| n == "Bloonscrapper").unwrap();
        let t = crate::game::tests_support::place_near(&mut sim, def, 450.0);
        for path in 0..3 {
            for _ in 0..5 {
                assert!(sim.upgrade(t, path));
            }
        }
        sim.towers[t].ability_cd.clear();
        let before = sim.cash;
        assert!(sim.activate_ability("ScrapT5Cash"));
        assert_eq!(sim.cash - before, 1500.0);

    }

    #[test]
    fn a_555_spike_factory_storms_super_mines() {
        let m: Value = serde_json::from_slice(include_bytes!("../../mods/ultimate-crosspathing/mod.json")).unwrap();
        let spec: Generate = serde_json::from_value({
            let mut g = m["content"][0].clone();
            g.as_object_mut().unwrap().remove("op");
            g
        })
        .unwrap();
        spec.validate().unwrap();
        let priority = spec.path_priority["SpikeFactory"];
        // Each vanilla state: its main projectile (Super Mines at top 5, Perma-Spike lifespans on
        // the bottom), and Spike Storm from the middle path's tier 4.
        let mut tiers = Map::new();
        for a in 0..=5u8 {
            for b in 0..=5u8 {
                for c in 0..=5u8 {
                    let t = [a, b, c];
                    if t.iter().filter(|&&x| x > 0).count() > 2 || t.iter().filter(|&&x| x > 2).count() > 1 {
                        continue;
                    }
                    let main = proj(if a == 5 { "SuperMine" } else { "Spike" }, 5.0 + a as f64, json!({"age_lifespan": 40.0 + 20.0 * c as f64}));
                    let storm = |extra: f64| json!({"model_name": "Storm", "range": 999.0, "weapons": [{"name": "W", "rate": 0.1, "emission": {"kind": "Random", "count": 1}, "projectile": proj("Spike", 5.0, json!({"age_random": [10, 12], "age_lifespan": extra}))}]});
                    let abilities = if b >= 4 { json!([{"name": "Spike Storm", "cooldown": 40.0, "activate": [{"lifespan": 4.0, "attacks": [storm(5.0)]}]}]) } else { json!([]) };
                    tiers.insert(key(t), json!({"range": 34.0, "attacks": [{"model_name": "Spikes", "range": 34.0, "weapons": [{"name": "W", "rate": 2.0 - 0.2 * b as f64, "emission": {"kind": "Single", "count": 1}, "projectile": main}]}], "abilities": abilities}));
                }
            }
        }
        let mut tt = json!({"tiers": tiers, "upgrades": []});
        let fixes: Vec<&Fix> = spec.fixes.iter().filter(|f| f.towers.as_ref().is_none_or(|t| t.iter().any(|t| t == "SpikeFactory"))).collect();
        fill_tower(&mut tt, priority, MAX_TOTAL, &spec.merge, &fixes, &|_| true);
        let t = &tt["tiers"]["555"];
        let main = &t["attacks"][0]["weapons"][0]["projectile"];
        assert_eq!(main["pid"], "SuperMine");
        let thrown = &t["abilities"][0]["activate"][0]["attacks"][0]["weapons"][0]["projectile"];
        assert_eq!(thrown["pid"], "SuperMine", "Spike Storm throws the tower's Super Mines");
        assert_eq!(thrown["pierce"], main["pierce"]);
        assert_eq!(thrown["age_random"], json!([10, 12]), "with the storm's own lifespan");
        assert!(thrown.get("age_lifespan").is_none());
        // A vanilla 0-5-0 is untouched: fixes only change new states.
        assert_eq!(tt["tiers"]["050"]["abilities"][0]["activate"][0]["attacks"][0]["weapons"][0]["projectile"]["pid"], "Spike");
    }

    /// A tower with every vanilla tier state (the 5-2-0 rule) and a stat per path.
    pub(crate) fn vanilla_tower() -> Value {
        let mut tiers = Map::new();
        for a in 0..=5u8 {
            for b in 0..=5u8 {
                for c in 0..=5u8 {
                    let t = [a, b, c];
                    if t.iter().filter(|&&x| x > 0).count() > 2 || t.iter().filter(|&&x| x > 2).count() > 1 {
                        continue;
                    }
                    tiers.insert(key(t), json!({"range": 40.0, "pierce": 1 + a as i64, "damage": 1 + b as i64, "speed": 1 + c as i64, "attacks": []}));
                }
            }
        }
        json!({"tiers": tiers, "upgrades": []})
    }

    #[test]
    fn every_crosspath_is_built_and_looks_like_its_closest_state() {
        let mut tt = vanilla_tower();
        let made = fill_tower(&mut tt, DART, MAX_TOTAL, &MergeRules::default(), &[], &|_| true);
        let tiers = tt["tiers"].as_object().unwrap();
        // 6^3 states, all but 000 up to 15 upgrades, minus the 64 that exist.
        assert_eq!(tiers.len(), 216);
        assert_eq!(made, 216 - 64);
        let t555 = &tiers["555"];
        assert_eq!((t555["pierce"].as_i64(), t555["damage"].as_i64(), t555["speed"].as_i64()), (Some(6), Some(6), Some(6)));
        let t431 = &tiers["431"];
        assert_eq!((t431["pierce"].as_i64(), t431["damage"].as_i64(), t431["speed"].as_i64()), (Some(5), Some(4), Some(2)));
        // Existing states are untouched and keep their own look.
        assert_eq!(tiers["520"]["damage"], json!(3));
        let look = tt["look_like"].as_object().unwrap();
        assert_eq!(look.len(), made);
        assert!(look.get("520").is_none());
        // Each looks like the existing state its left parents come from.
        assert!(look.values().all(|v| tiers.contains_key(v.as_str().unwrap()) && vanilla_tower()["tiers"].get(v.as_str().unwrap()).is_some()));
        let (l, _) = parents(DART, [3, 3, 3], false);
        assert_eq!(look["333"], look.get(&key(l)).cloned().unwrap_or(Value::String(key(l))));
    }

    #[test]
    fn max_total_bounds_the_new_states_and_unreadable_ones_are_left_out() {
        let mut tt = vanilla_tower();
        let made = fill_tower(&mut tt, DART, 7, &MergeRules::default(), &[], &|_| true);
        assert!(made > 0 && tt["tiers"].as_object().unwrap().keys().all(|k| triple(k).unwrap().iter().map(|&x| x as u32).sum::<u32>() <= 7));
        let mut tt = vanilla_tower();
        let made = fill_tower(&mut tt, DART, MAX_TOTAL, &MergeRules::default(), &[], &|v| v["pierce"].as_i64() != Some(6));
        assert!(made > 0 && made < 152, "states that don't read are left out: {made}");
        let tiers = tt["tiers"].as_object().unwrap();
        assert!(tiers.iter().all(|(k, v)| vanilla_tower()["tiers"].get(k).is_some() || v["pierce"].as_i64() != Some(6)));
    }

    #[test]
    fn the_edit_picks_towers_and_reports_clear_errors() {
        let game = || json!({"tower_tiers": {"DartMonkey": vanilla_tower(), "Quincy": {"hero": {"xp_scale": 1.0}, "tiers": {"100": {}}, "upgrades": []},
            "Odd": {"tiers": {"100": {}, "1200": {}}, "upgrades": []}}});
        let all = |_: &Value| true;
        // Every tower with three paths: the Dart Monkey (not the hero, not Odd's level keys).
        let mut g = game();
        let pick = |g: &Value| g["tower_tiers"].as_object().unwrap().iter().filter(|(_, t)| !is_hero(t) && has_paths(t)).map(|(k, _)| k.clone()).collect::<Vec<_>>();
        assert_eq!(pick(&g), ["DartMonkey"]);
        let made = fill_tower(&mut g["tower_tiers"]["DartMonkey"], DART, MAX_TOTAL, &MergeRules::default(), &[], &all);
        assert_eq!(made, 152);
        // Filling again makes nothing: existing states are never replaced.
        assert_eq!(fill_tower(&mut g["tower_tiers"]["DartMonkey"], DART, MAX_TOTAL, &MergeRules::default(), &[], &all), 0);
        for (edit, says) in [(json!({"towers": ["Nope"]}), "unknown tower Nope"), (json!({"towers": ["Quincy"]}), "is a hero"),
            (json!({"towers": ["Odd"]}), "no three-path"), (json!({"path_priority": {"DartMonkey": [0, 0, 1]}}), "paths 0, 1 and 2 once each"),
            (json!({"max_total": 16}), "max_total must be a whole number from 1 to 15"), (json!({"merge": {"keep": ["a b"]}}), "no spaces")] {
            let spec: Generate = serde_json::from_value(edit).unwrap();
            assert!(spec.apply(&mut game()).unwrap_err().contains(says), "{says}");
        }
        assert!(serde_json::from_value::<Generate>(json!({"merge": {"keeep": []}})).is_err(), "unknown merge rule");
    }
}

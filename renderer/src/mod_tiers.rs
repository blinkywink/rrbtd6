//! Generated tier states (the `generate_tiers` content edit): every tier state a tower's data
//! lacks (4-3-0, 3-3-3, 5-5-5...) built from two states it has, so that upgrade rules a mod sets
//! (`upgrade_rules`, mod_rules.rs) have states to reach. The method is doombubbles' Ultimate
//! Crosspathing for BTD6 (github.com/doombubbles/ultimate-crosspathing, 1.9.1), with its merge
//! rules as the defaults; a mod can change each rule.
//!
//! - Each missing state is merged from a "left" and a "right" parent that exist and their common
//!   ancestor (`parents`, the BTD6 mod's GetTiersForMerging, by the tower's path priority), in
//!   passes until nothing new can be built. A state that wouldn't load as a tier is left out.
//! - The merge (the BTD6 mod's DeepMerging) starts from left and adds what right changed from the
//!   ancestor: a number gains right - ancestor (`scale` fields scale by right / ancestor instead),
//!   a string or flag right changed is taken, `keep` fields keep left's, and lists of named parts
//!   (attacks, weapons...) are matched by name, right's new ones added.
//! - Each new state looks like the closest existing state below it, highest priority path first
//!   (`look_like` in the tower's tiers; main.rs overlay_mod_visuals).
//!
//! Nothing here runs unless an enabled mod asks for it; existing states are never replaced.

use super::rules::Num;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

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
    /// How two states are merged.
    #[serde(default)]
    pub merge: MergeRules,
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
    /// A merged attack reaches at least the merged tower's range (map-wide attacks aside).
    pub new_attacks_reach_range: bool,
}
impl Default for MergeRules {
    /// The BTD6 mod's: DeepMerging.DontMerge, Multiplicative and MergeWeaponRates.
    fn default() -> Self {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Self {
            keep: list(&["is_power_tower", "is_power_pro"]),
            keep_containing: list(&["anim", "offset", "eject", "rate"]),
            scale: list(&["rate"]),
            scale_containing: list(&["pierce", "range"]),
            list_keys: list(&["model_name", "name", "id"]),
            left_state_fields: list(&["portrait", "tsm_theme", "set"]),
            new_attacks_reach_range: true,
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
        if let Some(Num::Value(v)) = &self.max_total {
            if !(v.is_finite() && v.fract() == 0.0 && (1.0..=MAX_TOTAL as f64).contains(v)) {
                return Err(format!("generate_tiers: max_total must be a whole number from 1 to {MAX_TOTAL} (found {v})"));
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
            ("scale_containing", &m.scale_containing), ("list_keys", &m.list_keys), ("left_state_fields", &m.left_state_fields)] {
            if list.len() > 64 || list.iter().any(|f| f.is_empty() || f.len() > 64 || f.chars().any(|c| c.is_control() || c.is_whitespace())) {
                return Err(format!("generate_tiers: merge {name} holds at most 64 field names, each 1 to 64 characters with no spaces"));
            }
        }
        Ok(())
    }

    /// Fills in the towers' missing tier states in game data; returns how many were made.
    pub fn apply(&self, game: &mut Value) -> Result<usize, String> {
        self.validate()?;
        let max_total = self.max_total.as_ref().map(Num::value).transpose()?.map_or(MAX_TOTAL, |v| v as u8);
        let all = game.get_mut("tower_tiers").and_then(Value::as_object_mut).ok_or("Game data has no tower tiers")?;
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
            None => all.iter().filter(|(_, tt)| !is_hero(tt) && has_paths(tt)).map(|(k, _)| k.clone()).collect(),
        };
        let reads = |v: &Value| serde_json::from_value::<crate::data::Tier>(v.clone()).is_ok();
        let mut made = 0;
        for id in ids {
            let priority = self.path_priority.get(&id).or_else(|| self.path_priority.get("default")).copied().unwrap_or(DEFAULT_PRIORITY);
            made += fill_tower(all.get_mut(&id).unwrap(), priority, max_total, &self.merge, &reads);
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
    if three_tier {
        if let Some(zero) = tiers.iter().position(|&t| t == 0) {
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
/// whose merge fails. Each new state's look goes in `look_like`.
pub fn fill_tower(tt: &mut Value, priority: [u8; 3], max_total: u8, rules: &MergeRules, reads: &dyn Fn(&Value) -> bool) -> usize {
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
    if !made.is_empty() {
        if !tt.get("look_like").is_some_and(Value::is_object) {
            tt["look_like"] = Value::Object(Map::new());
        }
        let look = tt["look_like"].as_object_mut().unwrap();
        for k in &made {
            if let Some(from) = look_like(priority, triple(k).unwrap(), &original) {
                look.insert(k.clone(), Value::String(key(from)));
            }
        }
    }
    made.len()
}

/// The existing state a new one looks like: the closest below it, highest priority path first.
pub fn look_like(priority: [u8; 3], t: [u8; 3], have: &[[u8; 3]]) -> Option<[u8; 3]> {
    let [h, m, l] = priority.map(usize::from);
    have.iter().filter(|s| (0..3).all(|p| s[p] <= t[p])).max_by_key(|s| (s[h], s[m], s[l])).copied()
}

/// Merge rules with names lowercased once.
struct Compiled {
    keep: HashSet<String>,
    keep_containing: Vec<String>,
    scale: HashSet<String>,
    scale_containing: Vec<String>,
    list_keys: Vec<String>,
    left_state_fields: Vec<String>,
    reach: bool,
}
enum Kind {
    Keep,
    Scale,
    Add,
}
impl Compiled {
    fn new(r: &MergeRules) -> Self {
        let low = |l: &Vec<String>| l.iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>();
        Self {
            keep: low(&r.keep).into_iter().collect(),
            keep_containing: low(&r.keep_containing),
            scale: low(&r.scale).into_iter().collect(),
            scale_containing: low(&r.scale_containing),
            list_keys: r.list_keys.clone(),
            left_state_fields: r.left_state_fields.clone(),
            reach: r.new_attacks_reach_range,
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

    /// Towers.NewMerge for one tier state: left's state with right's changes (from their ancestor).
    fn merge_state(&self, left: &Value, right: &Value, ancestor: &Value) -> Value {
        let mut out = self.merge(left, right, Some(ancestor), "");
        // The state's own fields the BTD6 mod doesn't merge: left's (its portrait, menu theme...).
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
        // MergeArray's newly merged attacks: with the merged tower's range above right's, an attack
        // reaches at least that range (map-wide attacks aside).
        let range = |v: &Value| v.get("range").and_then(Value::as_f64);
        if self.reach {
            if let (Some(tr), Some(rr)) = (range(&out), range(right)) {
                if tr > rr {
                    if let Some(attacks) = out.get_mut("attacks").and_then(Value::as_array_mut) {
                        for a in attacks {
                            if range(a).is_some_and(|x| x < 1e5 && x < tr) {
                                a["range"] = num(tr, a["range"].is_i64() || a["range"].is_u64());
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// MergeInt / MergeFloat.
    fn merge_num(&self, scale: bool, l: &Value, r: &Value, a: Option<&Value>) -> Value {
        let Some(a) = a.filter(|a| a.is_number()) else { return l.clone() };
        if l == r {
            return l.clone();
        }
        let (lf, rf, af) = (l.as_f64().unwrap_or(0.0), r.as_f64().unwrap_or(0.0), a.as_f64().unwrap_or(0.0));
        let v = if scale && af != 0.0 { lf * (rf / af) } else { lf + (rf - af) };
        // An integer field stays one (C#'s int arithmetic truncates), and one that can't be negative
        // in any of the three isn't made negative.
        if l.is_i64() || l.is_u64() {
            let v = if [lf, rf, af].iter().all(|&x| x >= 0.0) { v.max(0.0) } else { v };
            return Value::from(v.trunc() as i64);
        }
        num(v, false)
    }

    /// A list's name field when every part in `lists` has a distinct one.
    fn name_field(&self, lists: &[&Vec<Value>]) -> Option<&str> {
        self.list_keys.iter().map(String::as_str).find(|f| {
            lists.iter().all(|list| {
                let mut seen = HashSet::new();
                !list.is_empty() && list.iter().all(|v| v.get(*f).and_then(Value::as_str).is_some_and(|s| !s.is_empty() && seen.insert(s)))
            })
        })
    }

    /// DeepMerge / MergeArray over game data values.
    fn merge(&self, l: &Value, r: &Value, a: Option<&Value>, field: &str) -> Value {
        if r.is_null() {
            return l.clone();
        }
        if l.is_null() {
            return r.clone();
        }
        let kind = if field.is_empty() { Kind::Add } else { self.kind(field) };
        if matches!(kind, Kind::Keep) {
            return l.clone();
        }
        match (l, r) {
            (Value::Number(_), Value::Number(_)) => self.merge_num(matches!(kind, Kind::Scale), l, r, a),
            (Value::Bool(_), Value::Bool(_)) | (Value::String(_), Value::String(_)) => take_changed(l, r, a),
            (Value::Object(lo), Value::Object(ro)) => {
                let ao = a.and_then(Value::as_object);
                let mut out = Map::new();
                for (k, lv) in lo {
                    let av = ao.and_then(|o| o.get(k));
                    out.insert(k.clone(), self.merge(lv, ro.get(k).unwrap_or(&Value::Null), av, k));
                }
                for (k, rv) in ro {
                    if !lo.contains_key(k) {
                        out.insert(k.clone(), rv.clone());
                    }
                }
                Value::Object(out)
            }
            (Value::Array(la), Value::Array(ra)) => self.merge_array(field, la, ra, a.and_then(Value::as_array)),
            _ => take_changed(l, r, a),
        }
    }

    fn merge_array(&self, field: &str, la: &Vec<Value>, ra: &Vec<Value>, aa: Option<&Vec<Value>>) -> Value {
        if la == ra {
            return Value::Array(la.clone());
        }
        let objects = la.iter().chain(ra).all(Value::is_object);
        // Lists of named parts: matched by name, merged, right's new ones added (left's order first).
        if objects {
            if let Some(nf) = self.name_field(&[la, ra]) {
                let name = |v: &Value| v[nf].as_str().map(str::to_owned);
                let by = |list: &Vec<Value>| -> HashMap<String, Value> { list.iter().filter_map(|v| Some((name(v)?, v.clone()))).collect() };
                let (rmap, amap) = (by(ra), aa.map(by).unwrap_or_default());
                let mut out: Vec<Value> = la
                    .iter()
                    .map(|lv| match name(lv).and_then(|n| rmap.get(&n).map(|rv| (n, rv))) {
                        Some((n, rv)) => self.merge(lv, rv, amap.get(&n), field),
                        None => lv.clone(),
                    })
                    .collect();
                let lnames: HashSet<String> = la.iter().filter_map(name).collect();
                out.extend(ra.iter().filter(|rv| name(rv).is_some_and(|n| !lnames.contains(&n))).cloned());
                return Value::Array(out);
            }
        }
        if let Some(aa) = aa {
            if aa == la {
                return Value::Array(ra.clone());
            }
            if aa == ra {
                return Value::Array(la.clone());
            }
        }
        // Same shape (a tuple, a fixed list): part by part.
        if la.len() == ra.len() && aa.is_none_or(|aa| aa.len() == la.len()) {
            return Value::Array(la.iter().zip(ra).enumerate().map(|(i, (lv, rv))| self.merge(lv, rv, aa.and_then(|aa| aa.get(i)), field)).collect());
        }
        if objects {
            // Unnamed parts: left's, and right's that are neither the ancestor's nor already left's.
            let mut out = la.clone();
            out.extend(ra.iter().filter(|rv| !la.contains(rv) && !aa.is_some_and(|aa| aa.contains(rv))).cloned());
            return Value::Array(out);
        }
        // MergeArray's other lists: right's when only right changed the length, else left's.
        match aa {
            Some(aa) if la.len() == aa.len() && ra.len() != aa.len() => Value::Array(ra.clone()),
            _ => Value::Array(la.clone()),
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
    Compiled::new(rules).merge_state(left, right, ancestor)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    const DART: [u8; 3] = [0, 2, 1];
    fn merge(l: &Value, r: &Value, a: &Value) -> Value {
        Compiled::new(&MergeRules::default()).merge(l, r, Some(a), "")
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
        let off = merge_state(&MergeRules { new_attacks_reach_range: false, ..MergeRules::default() }, &l, &r, &a);
        assert_eq!(off["attacks"][1]["range"], json!(40.0));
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
        let made = fill_tower(&mut tt, DART, MAX_TOTAL, &MergeRules::default(), &|_| true);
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
        // Top path first, then bottom.
        assert_eq!(look["333"], "302");
        assert_eq!(look["033"], "023");
    }

    #[test]
    fn max_total_bounds_the_new_states_and_unreadable_ones_are_left_out() {
        let mut tt = vanilla_tower();
        let made = fill_tower(&mut tt, DART, 7, &MergeRules::default(), &|_| true);
        assert!(made > 0 && tt["tiers"].as_object().unwrap().keys().all(|k| triple(k).unwrap().iter().map(|&x| x as u32).sum::<u32>() <= 7));
        let mut tt = vanilla_tower();
        let made = fill_tower(&mut tt, DART, MAX_TOTAL, &MergeRules::default(), &|v| v["pierce"].as_i64() != Some(6));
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
        let made = fill_tower(&mut g["tower_tiers"]["DartMonkey"], DART, MAX_TOTAL, &MergeRules::default(), &all);
        assert_eq!(made, 152);
        // Filling again makes nothing: existing states are never replaced.
        assert_eq!(fill_tower(&mut g["tower_tiers"]["DartMonkey"], DART, MAX_TOTAL, &MergeRules::default(), &all), 0);
        for (edit, says) in [(json!({"towers": ["Nope"]}), "unknown tower Nope"), (json!({"towers": ["Quincy"]}), "is a hero"),
            (json!({"towers": ["Odd"]}), "no three-path"), (json!({"path_priority": {"DartMonkey": [0, 0, 1]}}), "paths 0, 1 and 2 once each"),
            (json!({"max_total": 16}), "max_total must be a whole number from 1 to 15"), (json!({"merge": {"keep": ["a b"]}}), "no spaces")] {
            let spec: Generate = serde_json::from_value(edit).unwrap();
            assert!(spec.apply(&mut game()).unwrap_err().contains(says), "{says}");
        }
        assert!(serde_json::from_value::<Generate>(json!({"merge": {"keeep": []}})).is_err(), "unknown merge rule");
    }
}

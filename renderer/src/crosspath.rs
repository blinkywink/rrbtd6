//! Ultimate Crosspathing: the bundled `ultimate-crosspathing` mod (mods/), a port of doombubbles'
//! BTD6 mod of the same name (github.com/doombubbles/ultimate-crosspathing, 1.9.1 for BTD6 58.1).
//!
//! What the mod does, and what this does the same way:
//! - The 5-2-0 rule goes: a tower may take upgrades on all three paths, each path up to tier 5,
//!   as long as its upgrades add up to at most "Max Tiers" (the mod's setting: 7 to 15, default
//!   15, the full 5-5-5). Powers Pro (three tiers a path) may have all nine. The Beast Handler
//!   keeps to two paths (the mod's `blockBeastHandler`), at any tiers.
//! - Upgrades keep their own prices; nothing scales with the crosspath. Paragons are untouched
//!   (a tower still needs a tier 5 and every path's tier 5 among its kind).
//! - Each new tier state (4-3-0, 3-3-3, 5-5-5...) is built from two states that exist, "left" and
//!   "right", and their common ancestor (`parents`, the mod's GetTiersForMerging, path priorities
//!   per tower), in passes until nothing new can be built (the mod's GenerateTask). The merge
//!   (`merge`, the mod's DeepMerging) starts from left and adds what right changed from the
//!   ancestor: a number gains right - ancestor (pierce and range, and a weapon's rate, scale by
//!   right / ancestor instead); a string or flag right changed is taken; lists of named parts
//!   (attacks, weapons, abilities, supports, zones...) are matched by name, right's new ones added.
//!
//! RustTD6's models are its own flattened TowerModels (data.rs Tier), so the merge works on
//! game.json's `tower_tiers`, before the data is read: every rule above applies field by field.
//! It applies while that mod is enabled in the Mods screen, in local single-player games only, like
//! RustTD6 Utility's game switches (co-op must run the same models on every client).

use serde_json::{Map, Value};
use std::collections::HashMap;

/// The mod's Settings.MaxTiersMin / MaxTiersMax (the "Max Tiers" slider's range).
pub const MAX_TIERS_MIN: u8 = 7;
pub const MAX_TIERS_MAX: u8 = 15;
/// Settings.MaxTiersPowersPro's default and maximum: every Powers Pro upgrade.
pub const MAX_TIERS_POWERS_PRO: u8 = 9;
/// The mod's ID (mods/ultimate-crosspathing/mod.json, installed with the client).
pub const MOD_ID: &str = "ultimate-crosspathing";
/// settings.json key for the mod's "Max Tiers" setting (7..=15; 15 when missing).
pub const SETTING_MAX_TIERS: &str = "ultimate_crosspathing_max_tiers";

/// Whether the Ultimate Crosspathing mod is enabled (and installed).
pub fn on(root: &std::path::Path) -> bool {
    crate::modding::enabled(root).contains(MOD_ID)
        && crate::modding::Catalog::scan(&crate::modding::directory(root)).entries.iter()
            .any(|e| e.manifest.as_ref().is_ok_and(|m| m.id == MOD_ID))
}

/// The "Max Tiers" setting from settings.json, clamped to the mod's slider range.
pub fn max_tiers_setting(settings: &Value) -> u8 {
    settings[SETTING_MAX_TIERS].as_u64().map_or(MAX_TIERS_MAX, |v| v.clamp(MAX_TIERS_MIN as u64, MAX_TIERS_MAX as u64) as u8)
}

/// Towers.PathPriorities: (high, medium, low) path order for which parent a merge starts from
/// (and so whose look a crosspath keeps). Towers not listed use the Dart Monkey's.
pub fn priorities(base: &str) -> (usize, usize, usize) {
    match base {
        "TackShooter" | "MonkeyBuccaneer" | "SuperMonkey" | "Skywarden" | "BananaFarmerPro" | "MonkeyBoostPro" | "PortableLakePro" => (0, 1, 2),
        "BoomerangMonkey" | "SniperMonkey" | "BananaFarm" | "Mermonkey" | "SuperMonkeyBeacon" => (1, 2, 0),
        "BombShooter" | "SpikeFactory" => (2, 1, 0),
        "DartlingGunner" | "IceMonkey" | "GlueGunner" | "Bloonscrapper" | "TechBotPrime" => (2, 0, 1),
        // DartMonkey, NinjaMonkey, WizardMonkey and the rest.
        _ => (0, 2, 1),
    }
}

/// Whether a tower of `base` may be at `next` with the mod on (the tier state must also exist
/// in the data). `tiers_per_path`: 5, or 3 for Powers Pro. Patches.cs: a path is closed only once
/// the tiers add up to Max Tiers; the Beast Handler can't open a third path.
pub fn allowed(base: &str, next: [u8; 3], max_tiers: u8, tiers_per_path: u8) -> bool {
    let sum: u32 = next.iter().map(|&x| x as u32).sum();
    let cap = if tiers_per_path <= 3 { MAX_TIERS_POWERS_PRO } else { max_tiers.clamp(MAX_TIERS_MIN, MAX_TIERS_MAX) };
    if next.iter().any(|&x| x > tiers_per_path) || sum > cap as u32 {
        return false;
    }
    !(base == "BeastHandler" && next.iter().filter(|&&x| x > 0).count() > 2)
}

/// Towers.GetTiersForMerging: the (left, right) tier states `tiers` is merged from. Their common
/// ancestor is the per-path minimum of the two.
pub fn parents(base: &str, tiers: [u8; 3], power_pro: bool) -> ([u8; 3], [u8; 3]) {
    let (high, medium, low) = priorities(base);
    let (mut left, mut right) = (tiers, tiers);
    let mut ordered = tiers;
    ordered.sort_unstable_by(|a, b| b.cmp(a));
    if power_pro {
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

/// A tower's tier key ("320") as a triple: three digits only (heroes' "1200" and others aren't).
fn triple(k: &str) -> Option<[u8; 3]> {
    let b = k.as_bytes();
    (b.len() == 3 && b.iter().all(u8::is_ascii_digit)).then(|| [b[0] - b'0', b[1] - b'0', b[2] - b'0'])
}

/// game.json text with every tower's crosspaths added (None: it doesn't parse).
pub fn extend_game_json(json: &str) -> Option<String> {
    let mut v: Value = serde_json::from_str(json).ok()?;
    let made = extend(&mut v);
    eprintln!("Ultimate Crosspathing: {made} tier states built");
    serde_json::to_string(&v).ok()
}

/// Adds every buildable crosspath to game data's `tower_tiers`; returns how many were made.
pub fn extend(game: &mut Value) -> usize {
    let Some(all) = game.get_mut("tower_tiers").and_then(Value::as_object_mut) else { return 0 };
    let reads = |v: &Value| serde_json::from_value::<crate::data::Tier>(v.clone()).is_ok();
    all.iter_mut().map(|(base, tt)| extend_tower(base, tt, &reads)).sum()
}

/// One tower's crosspaths (GenerateTask: passes over every tier state until none is new). A merge
/// that `reads` refuses (one RustTD6 couldn't load as a model) is left out, as the mod leaves out
/// a tower whose merge fails.
pub fn extend_tower(base: &str, tt: &mut Value, reads: &dyn Fn(&Value) -> bool) -> usize {
    if tt.get("hero").is_some_and(|h| !h.is_null()) {
        return 0;
    }
    let Some(tiers) = tt.get_mut("tiers").and_then(Value::as_object_mut) else { return 0 };
    if tiers.is_empty() || tiers.keys().any(|k| triple(k).is_none()) {
        return 0;
    }
    let mut top = [0u8; 3];
    for k in tiers.keys().filter_map(|k| triple(k)) {
        for p in 0..3 {
            top[p] = top[p].max(k[p]);
        }
    }
    let power_pro = top.iter().all(|&t| t == 3);
    let mut made = 0;
    loop {
        let mut new: Vec<(String, Value)> = Vec::new();
        for a in 0..=top[0] {
            for b in 0..=top[1] {
                for c in 0..=top[2] {
                    let t = [a, b, c];
                    let sum: u32 = t.iter().map(|&x| x as u32).sum();
                    if sum == 0 || sum > MAX_TIERS_MAX as u32 || tiers.contains_key(&key(t)) {
                        continue;
                    }
                    let (l, r) = parents(base, t, power_pro);
                    let anc = [l[0].min(r[0]), l[1].min(r[1]), l[2].min(r[2])];
                    let (Some(lv), Some(rv), Some(av)) = (tiers.get(&key(l)), tiers.get(&key(r)), tiers.get(&key(anc))) else { continue };
                    let m = merge_tier(lv, rv, av);
                    if reads(&m) {
                        new.push((key(t), m));
                    }
                }
            }
        }
        if new.is_empty() {
            break;
        }
        made += new.len();
        tiers.extend(new);
    }
    made
}

/// Towers.NewMerge for one tier state: left's model with right's changes (from their ancestor).
pub fn merge_tier(left: &Value, right: &Value, ancestor: &Value) -> Value {
    let mut out = merge(left, right, Some(ancestor), "");
    // The TowerModel's own fields NewMerge doesn't merge: left's (its portrait, menu theme...).
    if let (Some(o), Some(l)) = (out.as_object_mut(), left.as_object()) {
        for k in ["portrait", "tsm_theme", "set"] {
            match l.get(k) {
                Some(v) => {
                    o.insert(k.to_string(), v.clone());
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
    out
}

fn num(x: f64, int: bool) -> Value {
    if int && x.fract() == 0.0 && x.abs() < 9e15 {
        Value::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

/// DeepMerging.DontMerge (field names that keep left's value): animation indices, offsets, eject
/// points and every "rate" but a weapon's own `rate` (MergeWeaponRates scales that one).
fn keep_left(field: &str) -> bool {
    let f = field.to_ascii_lowercase();
    f != "rate" && ["anim", "offset", "eject", "rate", "is_power_tower", "is_power_pro"].iter().any(|s| f.contains(s))
}

/// DeepMerging.Multiplicative ("pierce", "range") and MergeWeaponRates (a weapon's rate):
/// left x right / ancestor instead of left + right - ancestor.
fn multiplicative(field: &str) -> bool {
    let f = field.to_ascii_lowercase();
    f == "rate" || f.contains("pierce") || f.contains("range")
}

/// MergeInt / MergeFloat.
fn merge_num(field: &str, l: &Value, r: &Value, a: Option<&Value>) -> Value {
    let Some(a) = a.filter(|a| a.is_number()) else { return l.clone() };
    if l == r {
        return l.clone();
    }
    let (lf, rf, af) = (l.as_f64().unwrap_or(0.0), r.as_f64().unwrap_or(0.0), a.as_f64().unwrap_or(0.0));
    let v = if multiplicative(field) && af != 0.0 { lf * (rf / af) } else { lf + (rf - af) };
    // An integer field stays one (C#'s int arithmetic truncates), and one that can't be negative
    // in any of the three isn't made negative.
    if l.is_i64() || l.is_u64() {
        let v = if [lf, rf, af].iter().all(|&x| x >= 0.0) { v.max(0.0) } else { v };
        return Value::from(v.trunc() as i64);
    }
    num(v, false)
}

/// MergeString (and flags, which RustTD6 keeps where BTD6 has behaviour models): right's value
/// when left still has the ancestor's and right changed it.
fn take_changed(l: &Value, r: &Value, a: Option<&Value>) -> Value {
    if a.is_some_and(|a| a == l) && Some(r) != a { r.clone() } else { l.clone() }
}

/// A list's name field when every part in `lists` has a distinct one (attacks: model_name,
/// weapons and abilities: name, supports and zones: id).
fn name_field(lists: &[&Vec<Value>]) -> Option<&'static str> {
    ["model_name", "name", "id"].into_iter().find(|f| {
        lists.iter().all(|list| {
            let mut seen = std::collections::HashSet::new();
            !list.is_empty() && list.iter().all(|v| v.get(*f).and_then(Value::as_str).is_some_and(|s| !s.is_empty() && seen.insert(s)))
        })
    })
}

/// DeepMerge / MergeArray over game.json values.
pub fn merge(l: &Value, r: &Value, a: Option<&Value>, field: &str) -> Value {
    if r.is_null() {
        return l.clone();
    }
    if l.is_null() {
        return r.clone();
    }
    if !field.is_empty() && keep_left(field) {
        return l.clone();
    }
    match (l, r) {
        (Value::Number(_), Value::Number(_)) => merge_num(field, l, r, a),
        (Value::Bool(_), Value::Bool(_)) | (Value::String(_), Value::String(_)) => take_changed(l, r, a),
        (Value::Object(lo), Value::Object(ro)) => {
            let ao = a.and_then(Value::as_object);
            let mut out = Map::new();
            for (k, lv) in lo {
                let av = ao.and_then(|o| o.get(k));
                out.insert(k.clone(), merge(lv, ro.get(k).unwrap_or(&Value::Null), av, k));
            }
            for (k, rv) in ro {
                if !lo.contains_key(k) {
                    out.insert(k.clone(), rv.clone());
                }
            }
            Value::Object(out)
        }
        (Value::Array(la), Value::Array(ra)) => merge_array(field, la, ra, a.and_then(Value::as_array)),
        _ => take_changed(l, r, a),
    }
}

fn merge_array(field: &str, la: &Vec<Value>, ra: &Vec<Value>, aa: Option<&Vec<Value>>) -> Value {
    if la == ra {
        return Value::Array(la.clone());
    }
    let objects = la.iter().chain(ra).all(Value::is_object);
    // Lists of named models: matched by name, merged, right's new ones added (left's order first).
    if objects {
        if let Some(nf) = name_field(&[la, ra]) {
            let name = |v: &Value| v[nf].as_str().map(str::to_owned);
            let by = |list: &Vec<Value>| -> HashMap<String, Value> { list.iter().filter_map(|v| Some((name(v)?, v.clone()))).collect() };
            let (rmap, amap) = (by(ra), aa.map(by).unwrap_or_default());
            let mut out: Vec<Value> = la
                .iter()
                .map(|lv| match name(lv).and_then(|n| rmap.get(&n).map(|rv| (n, rv))) {
                    Some((n, rv)) => merge(lv, rv, amap.get(&n), field),
                    None => lv.clone(),
                })
                .collect();
            let lnames: std::collections::HashSet<String> = la.iter().filter_map(name).collect();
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
    if la.len() == ra.len() && aa.map_or(true, |aa| aa.len() == la.len()) {
        return Value::Array(la.iter().zip(ra).enumerate().map(|(i, (lv, rv))| merge(lv, rv, aa.and_then(|aa| aa.get(i)), field)).collect());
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

/// Model (and attack display) folders by tier key for a crosspath that has none exported: the
/// closest exported state below it, path priority first (the mod's merges keep the highest
/// priority path's look). Towers with other keys (heroes' levels) are left alone.
pub fn fill_model_keys<V: Clone>(base: &str, idx: &mut HashMap<String, V>) {
    let have: Vec<[u8; 3]> = idx.keys().filter_map(|k| triple(k)).collect();
    if have.is_empty() || idx.keys().any(|k| k.len() > 3 && k.bytes().all(|b| b.is_ascii_digit())) {
        return;
    }
    let (h, m, l) = priorities(base);
    let mut add = Vec::new();
    for a in 0..=5u8 {
        for b in 0..=5u8 {
            for c in 0..=5u8 {
                let t = [a, b, c];
                if idx.contains_key(&key(t)) {
                    continue;
                }
                let best = have.iter().filter(|s| (0..3).all(|p| s[p] <= t[p])).max_by_key(|s| (s[h], s[m], s[l]));
                if let Some(s) = best {
                    add.push((key(t), idx[&key(*s)].clone()));
                }
            }
        }
    }
    idx.extend(add);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parents_follow_the_mod() {
        // Dart Monkey: top > bottom > middle.
        assert_eq!(parents("DartMonkey", [4, 3, 0], false), ([4, 2, 0], [2, 3, 0]));
        assert_eq!(parents("DartMonkey", [3, 3, 3], false), ([3, 0, 3], [3, 3, 0]));
        assert_eq!(parents("DartMonkey", [5, 5, 5], false), ([5, 0, 5], [5, 5, 0]));
        assert_eq!(parents("DartMonkey", [3, 3, 0], false), ([3, 2, 0], [2, 3, 0]));
        assert_eq!(parents("DartMonkey", [2, 2, 1], false), ([2, 2, 0], [2, 0, 1]));
        assert_eq!(parents("DartMonkey", [5, 2, 1], false), ([5, 2, 0], [5, 0, 1]));
        // Bomb Shooter: bottom > middle > top.
        assert_eq!(parents("BombShooter", [3, 3, 3], false), ([0, 3, 3], [3, 0, 3]));
        // Powers Pro: three tiers a path.
        assert_eq!(parents("BananaFarmerPro", [3, 2, 0], true), ([3, 0, 0], [0, 2, 0]));
    }

    #[test]
    fn allowed_lifts_the_5_2_0_rule() {
        assert!(allowed("DartMonkey", [4, 3, 0], 15, 5));
        assert!(allowed("DartMonkey", [5, 5, 5], 15, 5));
        assert!(allowed("DartMonkey", [3, 3, 1], 7, 5));
        assert!(!allowed("DartMonkey", [4, 3, 1], 7, 5));
        assert!(!allowed("DartMonkey", [6, 0, 0], 15, 5));
        // Max Tiers below the slider's range counts as 7.
        assert!(allowed("DartMonkey", [5, 2, 0], 1, 5));
        assert!(!allowed("BeastHandler", [1, 1, 1], 15, 5));
        assert!(allowed("BeastHandler", [5, 5, 0], 15, 5));
        assert!(allowed("BananaFarmerPro", [3, 3, 3], 7, 3));
        assert!(!allowed("BananaFarmerPro", [4, 0, 0], 15, 3));
    }

    #[test]
    fn max_tiers_setting_is_clamped() {
        assert_eq!(max_tiers_setting(&json!({})), 15);
        assert_eq!(max_tiers_setting(&json!({SETTING_MAX_TIERS: 9})), 9);
        assert_eq!(max_tiers_setting(&json!({SETTING_MAX_TIERS: 2})), 7);
        assert_eq!(max_tiers_setting(&json!({SETTING_MAX_TIERS: 40})), 15);
    }

    #[test]
    fn numbers_add_and_scale_from_the_ancestor() {
        let a = json!({"range": 40.0, "rate": 1.0, "damage": 1, "camo": false, "display": "base", "portrait": "p000"});
        let l = json!({"range": 40.0, "rate": 0.5, "damage": 3, "camo": false, "display": "left", "portrait": "p200"});
        let r = json!({"range": 60.0, "rate": 0.8, "damage": 2, "camo": true, "display": "base", "portrait": "p020"});
        let m = merge_tier(&l, &r, &a);
        assert_eq!(m["range"], json!(60.0));
        assert!((m["rate"].as_f64().unwrap() - 0.4).abs() < 1e-9, "rate scales: 0.5 x 0.8 / 1");
        assert_eq!(m["damage"], json!(4), "damage adds: 3 + (2 - 1)");
        assert_eq!(m["camo"], json!(true), "a flag right turned on");
        assert_eq!(m["display"], json!("left"), "left changed it: left's stays");
        assert_eq!(m["portrait"], json!("p200"), "the TowerModel's own fields are left's");
    }

    #[test]
    fn named_lists_match_by_name_and_gain_right_parts() {
        let a = json!({"attacks": [{"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 1.0, "proj": {"pierce": 2.0, "damage": 1.0}}]}]});
        let l = json!({"attacks": [{"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 1.0, "proj": {"pierce": 4.0, "damage": 1.0}}]}]});
        let r = json!({"attacks": [
            {"model_name": "Main", "range": 30, "weapons": [{"name": "W", "rate": 0.5, "proj": {"pierce": 2.0, "damage": 2.0}}]},
            {"model_name": "Extra", "range": 30}
        ]});
        let m = merge(&l, &r, Some(&a), "");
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
        assert_eq!(merge(&l, &r, Some(&a), ""), l);
    }

    #[test]
    fn new_attacks_reach_the_merged_range() {
        let a = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 40.0}]});
        let l = json!({"range": 60.0, "attacks": [{"model_name": "A", "range": 60.0}]});
        let r = json!({"range": 40.0, "attacks": [{"model_name": "A", "range": 40.0}, {"model_name": "B", "range": 40.0}, {"model_name": "G", "range": 9999999.0}]});
        let m = merge_tier(&l, &r, &a);
        assert_eq!(m["attacks"][1]["range"], json!(60.0));
        assert_eq!(m["attacks"][2]["range"], json!(9999999.0), "map-wide attacks stay");
    }

    /// A tower with every vanilla tier state (the 5-2-0 rule) and a stat per path.
    fn vanilla_tower() -> Value {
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
    fn every_crosspath_is_built() {
        let mut tt = vanilla_tower();
        let made = extend_tower("DartMonkey", &mut tt, &|_| true);
        let tiers = tt["tiers"].as_object().unwrap();
        // 6^3 states, all but 000 up to 15 upgrades, minus the 64 that exist.
        assert_eq!(tiers.len(), 216);
        assert_eq!(made, 216 - 64);
        let t555 = &tiers["555"];
        assert_eq!((t555["pierce"].as_i64(), t555["damage"].as_i64(), t555["speed"].as_i64()), (Some(6), Some(6), Some(6)));
        let t431 = &tiers["431"];
        assert_eq!((t431["pierce"].as_i64(), t431["damage"].as_i64(), t431["speed"].as_i64()), (Some(5), Some(4), Some(2)));
        // Vanilla states are untouched.
        assert_eq!(tiers["520"]["damage"], json!(3));
    }

    #[test]
    fn heroes_and_odd_keys_are_skipped() {
        let mut hero = json!({"hero": {"xp_scale": 1.0}, "tiers": {"100": {}, "200": {}}});
        assert_eq!(extend_tower("Quincy", &mut hero, &|_| true), 0);
        let mut levels = json!({"tiers": {"100": {}, "1200": {}}});
        assert_eq!(extend_tower("Odd", &mut levels, &|_| true), 0);
        let mut tt = vanilla_tower();
        let made = extend_tower("DartMonkey", &mut tt, &|v| v["pierce"].as_i64() != Some(6));
        assert!(made > 0 && made < 152, "states that don't read are left out: {made}");
        let vanilla = vanilla_tower()["tiers"].as_object().unwrap().len();
        let tiers = tt["tiers"].as_object().unwrap();
        assert_eq!(tiers.len(), vanilla + made);
        assert!(tiers.iter().all(|(k, v)| vanilla_tower()["tiers"].get(k).is_some() || v["pierce"].as_i64() != Some(6)));
    }

    /// With the extracted game data (setup's local_extracted; skipped without it): every crosspath
    /// of every tower reads as a model, a Dart Monkey goes 4-3-3 then 5-5-5 and plays a round, and
    /// with the mod off the 5-2-0 rule holds.
    #[test]
    fn real_data_crosspaths_load_and_play() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json");
        let Ok(text) = std::fs::read_to_string(p) else {
            eprintln!("no local_extracted/game/game.json: skipped");
            return;
        };
        let json = extend_game_json(&text).expect("game.json parses");
        let data = || {
            let mut d: crate::data::GameData = serde_json::from_str(&json).expect("every crosspath reads as a Tier");
            d.mode = "Medium".into();
            d
        };
        let mut g = crate::game::Game::new(data());
        g.uc_max_tiers = MAX_TIERS_MAX;
        g.cash = 1e12;
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let t = crate::game::tests_support::place_near(&mut g, dart, 200.0);
        for path in [0, 0, 0, 0, 1, 1, 1, 2, 2, 2] {
            assert!(g.upgrade(t, path), "path {path} at {:?}", g.towers[t].tiers);
        }
        assert_eq!(g.towers[t].tiers, [4, 3, 3]);
        for path in [0, 1, 1, 2, 2] {
            assert!(g.upgrade(t, path), "path {path} at {:?}", g.towers[t].tiers);
        }
        assert_eq!(g.towers[t].tiers, [5, 5, 5]);
        assert!(g.tier(t).is_some());
        assert!((0..3).all(|p| g.next_upgrade(t, p).is_none() || g.paragon_ready(t)));
        g.start_round();
        for _ in 0..600 {
            g.step();
        }
        // Switch off: the game's rule.
        let mut g = crate::game::Game::new(data());
        g.cash = 1e12;
        let t = crate::game::tests_support::place_near(&mut g, dart, 200.0);
        for path in [0, 0, 0, 1, 1] {
            assert!(g.upgrade(t, path));
        }
        assert!(g.next_upgrade(t, 1).is_none() && g.next_upgrade(t, 2).is_none(), "3-2-0 is as far as 5-2-0 goes");
        // Max Tiers 7: 3-3-1 and no further.
        let mut g = crate::game::Game::new(data());
        g.uc_max_tiers = MAX_TIERS_MIN;
        g.cash = 1e12;
        let t = crate::game::tests_support::place_near(&mut g, dart, 200.0);
        for path in [0, 0, 0, 1, 1, 1, 2] {
            assert!(g.upgrade(t, path));
        }
        assert!((0..3).all(|p| g.next_upgrade(t, p).is_none()));
    }

    #[test]
    fn its_own_mod_ships_with_the_client_and_turns_it_on() {
        let m = crate::modding::Manifest::parse(crate::modding::BUNDLED_CROSSPATHING).unwrap();
        assert_eq!(m.id, MOD_ID);
        assert!(m.utility.is_empty() && m.content.is_empty(), "a mod of its own, not a Utility switch");
        let base = std::env::temp_dir().join(format!("rusttd6-crosspath-{}", std::process::id()));
        let root = base.join("local_extracted");
        std::fs::create_dir_all(&root).unwrap();
        assert!(!on(&root), "not installed");
        crate::modding::install_bundled(&root);
        let file = crate::modding::directory(&root).join(MOD_ID).join("mod.json");
        assert_eq!(std::fs::read(&file).unwrap(), crate::modding::BUNDLED_CROSSPATHING);
        assert!(!on(&root), "installed, off until the mod is enabled");
        std::fs::write(root.join("settings.json"), r#"{"mods":["rusttd6-utility"]}"#).unwrap();
        assert!(!on(&root), "another mod enabled");
        std::fs::write(root.join("settings.json"), r#"{"mods":["ultimate-crosspathing"]}"#).unwrap();
        assert!(on(&root));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
        assert!(!on(&root), "enabled but no longer in the Mods folder");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn model_keys_fall_back_by_path_priority() {
        let mut idx: HashMap<String, String> = ["000", "300", "002", "302", "030", "032", "203", "230"].iter().map(|k| (k.to_string(), format!("m{k}"))).collect();
        fill_model_keys("DartMonkey", &mut idx);
        // Top path first, then bottom.
        assert_eq!(idx["333"], "m302");
        assert_eq!(idx["033"], "m032");
        assert_eq!(idx["300"], "m300", "exported keys stay");
        let mut hero: HashMap<String, String> = [("100", "a"), ("1200", "b")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        fill_model_keys("Quincy", &mut hero);
        assert_eq!(hero.len(), 2);
    }
}

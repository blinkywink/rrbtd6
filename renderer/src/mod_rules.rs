//! Upgrade rules a mod can set (the `upgrade_rules` content edit, kept in game data as
//! `GameData::upgrade_rules`): which tier states a tower may be upgraded to. Without one the
//! game keeps BTD6's own rule (5-2-0): at most two paths, at most one of them above tier 2.
//!
//! Numbers in a mod's content may also be a reference to one of the mod's settings,
//! `{"$setting": "name"}` ([`Num`]); the player's value replaces it when the mod is applied.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;

/// The key a setting reference is written with: `{"$setting": "max_tiers"}`.
pub const SETTING_REF: &str = "$setting";

/// A number in a mod's content, or a reference to one of the mod's own settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Num {
    Value(f64),
    Setting(String),
}
impl Serialize for Num {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            // (Whole numbers stay integers, so they read back into integer fields.)
            Self::Value(v) if v.fract() == 0.0 && v.abs() < 9e15 => s.serialize_i64(*v as i64),
            Self::Value(v) => s.serialize_f64(*v),
            Self::Setting(name) => {
                let mut map = serde_json::Map::new();
                map.insert(SETTING_REF.into(), Value::String(name.clone()));
                map.serialize(s)
            }
        }
    }
}
impl<'de> Deserialize<'de> for Num {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        if let Some(v) = value.as_f64() {
            return Ok(Self::Value(v));
        }
        if let Some(name) = setting_ref(&value) {
            return Ok(Self::Setting(name.to_owned()));
        }
        Err(serde::de::Error::custom(format!("expected a number or {{\"{SETTING_REF}\": \"setting name\"}}, found {value}")))
    }
}
impl Num {
    /// The number, once settings are filled in (`Manifest::with_settings`).
    pub fn value(&self) -> Result<f64, String> {
        match self {
            Self::Value(v) => Ok(*v),
            Self::Setting(name) => Err(format!("setting \"{name}\" has no value")),
        }
    }
    /// A whole number in `min..=max`, named `field` in the error.
    fn whole(&self, field: &str, min: u8, max: u8) -> Result<Option<u8>, String> {
        match self {
            Self::Setting(_) => Ok(None),
            Self::Value(v) if v.is_finite() && v.fract() == 0.0 && *v >= min as f64 && *v <= max as f64 => Ok(Some(*v as u8)),
            Self::Value(v) => Err(format!("{field} must be a whole number from {min} to {max} (found {v})")),
        }
    }
}

/// The setting name when `value` is exactly `{"$setting": "name"}`.
pub fn setting_ref(value: &Value) -> Option<&str> {
    let map = value.as_object()?;
    (map.len() == 1).then(|| map.get(SETTING_REF)?.as_str()).flatten()
}

/// Every setting name referenced in `value`, in order.
pub fn setting_refs<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    if let Some(name) = setting_ref(value) {
        out.push(name);
        return;
    }
    match value {
        Value::Array(list) => list.iter().for_each(|v| setting_refs(v, out)),
        Value::Object(map) => map.values().for_each(|v| setting_refs(v, out)),
        _ => {}
    }
}

/// Replaces every setting reference in `value` with its number from `values`.
pub fn fill_settings(value: &mut Value, values: &BTreeMap<String, f64>) -> Result<(), String> {
    if let Some(name) = setting_ref(value) {
        let v = *values.get(name).ok_or_else(|| format!("Unknown setting \"{name}\""))?;
        *value = if v.fract() == 0.0 && v.abs() < 9e15 { Value::from(v as i64) } else { serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number) };
        return Ok(());
    }
    match value {
        Value::Array(list) => list.iter_mut().try_for_each(|v| fill_settings(v, values)),
        Value::Object(map) => map.values_mut().try_for_each(|v| fill_settings(v, values)),
        _ => Ok(()),
    }
}

/// Limits on a tower's tier states; each field set replaces the rule it overrides.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Limits<N> {
    /// How many paths may have upgrades (1 to 3).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub max_paths: Option<N>,
    /// The tier a path may reach and still count as "low" (0 to 5).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub above_tier: Option<N>,
    /// How many paths may go above `above_tier` (0 to 3).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub max_above: Option<N>,
    /// The most upgrades in all paths together (1 to 15); no limit when not set.
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub max_total: Option<N>,
}
fn none<N>() -> Option<N> {
    None
}

/// The `upgrade_rules` content edit, as a mod writes it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_paths: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above_tier: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_above: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total: Option<Num>,
    /// Towers whose paths stop at tier 3 (the Powers Pro towers).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_pro: Option<Limits<Num>>,
    /// One tower's own limits, by tower ID (these win over `power_pro`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub towers: BTreeMap<String, Limits<Num>>,
}

/// Upgrade rules in game data: BTD6's by default.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UpgradeRules {
    pub max_paths: u8,
    pub above_tier: u8,
    pub max_above: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total: Option<u8>,
    #[serde(default)]
    pub power_pro: Limits<u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub towers: BTreeMap<String, Limits<u8>>,
}
impl Default for UpgradeRules {
    fn default() -> Self {
        Self { max_paths: 2, above_tier: 2, max_above: 1, max_total: None, power_pro: Limits::default(), towers: BTreeMap::new() }
    }
}

fn check(limits: [(&str, &Option<Num>); 4]) -> Result<[Option<u8>; 4], String> {
    let bounds = [(1, 3), (0, 5), (0, 3), (1, 15)];
    let mut out = [None; 4];
    for (i, (field, value)) in limits.into_iter().enumerate() {
        if let Some(v) = value {
            out[i] = v.whole(field, bounds[i].0, bounds[i].1)?;
        }
    }
    Ok(out)
}
fn limits_of(l: &Limits<Num>) -> [(&'static str, &Option<Num>); 4] {
    [("max_paths", &l.max_paths), ("above_tier", &l.above_tier), ("max_above", &l.max_above), ("max_total", &l.max_total)]
}

impl Spec {
    pub fn validate(&self) -> Result<(), String> {
        check([("max_paths", &self.max_paths), ("above_tier", &self.above_tier), ("max_above", &self.max_above), ("max_total", &self.max_total)])
            .map_err(|e| format!("upgrade_rules: {e}"))?;
        if let Some(p) = &self.power_pro {
            check(limits_of(p)).map_err(|e| format!("upgrade_rules power_pro: {e}"))?;
        }
        if self.towers.len() > 512 {
            return Err("upgrade_rules: at most 512 towers".into());
        }
        for (id, limits) in &self.towers {
            if !super::content::identifier(id) {
                return Err(format!("upgrade_rules: invalid tower ID {id:?}"));
            }
            check(limits_of(limits)).map_err(|e| format!("upgrade_rules tower {id}: {e}"))?;
        }
        Ok(())
    }
    /// The rules in game data (settings already filled in).
    pub fn resolve(&self) -> Result<UpgradeRules, String> {
        self.validate()?;
        let one = |l: &Limits<Num>| -> Result<Limits<u8>, String> {
            let v = |n: &Option<Num>| n.as_ref().map(|n| n.value().map(|v| v as u8)).transpose();
            Ok(Limits { max_paths: v(&l.max_paths)?, above_tier: v(&l.above_tier)?, max_above: v(&l.max_above)?, max_total: v(&l.max_total)? })
        };
        let base = one(&Limits { max_paths: self.max_paths.clone(), above_tier: self.above_tier.clone(), max_above: self.max_above.clone(), max_total: self.max_total.clone() })?;
        let btd6 = UpgradeRules::default();
        Ok(UpgradeRules {
            max_paths: base.max_paths.unwrap_or(btd6.max_paths),
            above_tier: base.above_tier.unwrap_or(btd6.above_tier),
            max_above: base.max_above.unwrap_or(btd6.max_above),
            max_total: base.max_total,
            power_pro: self.power_pro.as_ref().map(one).transpose()?.unwrap_or_default(),
            towers: self.towers.iter().map(|(k, l)| Ok((k.clone(), one(l)?))).collect::<Result<_, String>>()?,
        })
    }
}

impl UpgradeRules {
    /// (max paths, above tier, max above, max total) for one tower: its own limits, else the
    /// Powers Pro ones (`power_pro`: its paths stop at tier 3), else the base rules.
    pub fn limits(&self, tower: &str, power_pro: bool) -> (u8, u8, u8, Option<u8>) {
        let mut out = (self.max_paths, self.above_tier, self.max_above, self.max_total);
        let layers = [power_pro.then_some(&self.power_pro), self.towers.get(tower)];
        for l in layers.into_iter().flatten() {
            out.0 = l.max_paths.unwrap_or(out.0);
            out.1 = l.above_tier.unwrap_or(out.1);
            out.2 = l.max_above.unwrap_or(out.2);
            out.3 = l.max_total.or(out.3);
        }
        out
    }
    /// Whether a `tower` may be at tier state `next` (the state must also exist in its data).
    pub fn allows(&self, tower: &str, next: [u8; 3], power_pro: bool) -> bool {
        let (max_paths, above_tier, max_above, max_total) = self.limits(tower, power_pro);
        let used = next.iter().filter(|&&t| t > 0).count();
        let above = next.iter().filter(|&&t| t > above_tier).count();
        let total: u32 = next.iter().map(|&t| t as u32).sum();
        used <= max_paths as usize && above <= max_above as usize && max_total.is_none_or(|m| total <= m as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn btd6_rules_are_the_default() {
        let r = UpgradeRules::default();
        for (t, ok) in [([5, 2, 0], true), ([2, 5, 0], true), ([0, 2, 5], true), ([3, 3, 0], false), ([1, 1, 1], false), ([5, 3, 0], false), ([2, 2, 0], true)] {
            assert_eq!(r.allows("DartMonkey", t, false), ok, "{t:?}");
        }
    }
    #[test]
    fn towers_override_powers_pro_which_override_the_base() {
        let spec: Spec = serde_json::from_value(json!({"max_paths":3,"max_above":3,"max_total":15,
            "power_pro":{"max_total":9},"towers":{"BeastHandler":{"max_paths":2}}})).unwrap();
        let r = spec.resolve().unwrap();
        assert!(r.allows("DartMonkey", [5, 5, 5], false));
        assert!(r.allows("DartMonkey", [4, 3, 2], false));
        assert!(!r.allows("BeastHandler", [1, 1, 1], false));
        assert!(r.allows("BeastHandler", [5, 5, 0], false));
        assert!(r.allows("BananaFarmerPro", [3, 3, 3], true));
        let tight = Spec { max_total: Some(Num::Value(7.0)), ..spec.clone() }.resolve().unwrap();
        assert!(!tight.allows("DartMonkey", [5, 3, 0], false) && tight.allows("DartMonkey", [5, 2, 0], false));
        assert!(tight.allows("BananaFarmerPro", [3, 3, 3], true), "Powers Pro keeps its own total");
    }
    #[test]
    fn rules_are_checked_with_clear_errors() {
        for (bad, says) in [(json!({"max_paths":4}), "max_paths must be a whole number from 1 to 3"),
            (json!({"max_total":2.5}), "max_total"), (json!({"towers":{"../x":{}}}), "invalid tower ID"),
            (json!({"towers":{"DartMonkey":{"max_above":9}}}), "tower DartMonkey: max_above")] {
            let spec: Spec = serde_json::from_value(bad).unwrap();
            assert!(spec.validate().unwrap_err().contains(says), "{says}");
        }
        assert!(serde_json::from_value::<Spec>(json!({"max_pahts":3})).is_err());
        let err = serde_json::from_value::<Spec>(json!({"max_total":{"$settin":"x"}})).unwrap_err().to_string();
        assert!(err.contains("expected a number or"), "{err}");
    }
    #[test]
    fn setting_references_are_found_and_filled() {
        let spec: Spec = serde_json::from_value(json!({"max_total":{"$setting":"max_tiers"}})).unwrap();
        assert_eq!(spec.max_total, Some(Num::Setting("max_tiers".into())));
        assert!(spec.validate().is_ok());
        assert!(spec.resolve().unwrap_err().contains("max_tiers"));
        let mut v = serde_json::to_value(&spec).unwrap();
        let mut refs = Vec::new();
        setting_refs(&v, &mut refs);
        assert_eq!(refs, ["max_tiers"]);
        fill_settings(&mut v, &BTreeMap::from([("max_tiers".into(), 9.0)])).unwrap();
        assert_eq!(v["max_total"], json!(9));
        assert_eq!(serde_json::from_value::<Spec>(v).unwrap().resolve().unwrap().max_total, Some(9));
        assert!(fill_settings(&mut json!({"$setting":"nope"}), &BTreeMap::new()).unwrap_err().contains("nope"));
    }
}

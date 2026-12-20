//! settings.json across versions. Every reader takes its own key and defaults what's missing, and
//! a save changes one key and keeps the others (main.rs `save_setting`). The "advanced" object is
//! saved whole from the Advanced struct (advanced.rs), so `set` keeps the keys in it that this
//! version doesn't know (written by a newer RustTD6) and drops only the ones older versions had
//! and this one removed. The tests load one old "advanced" object per version of the struct in the
//! git history (settings_fixtures.json, built by tools/settings_fixtures.py).

use serde_json::Value;

/// "advanced" keys an older RustTD6 saved that no version reads any more (the struct's removed
/// fields; `window_mode` is still read once, to set `fullscreen`).
pub const REMOVED: &[&str] = &[
    "hide_events", "perks_enabled", "window_mode", "fullscreen_preference", "hide_legends", "hide_store",
    "hide_race", "hide_boss_rush", "hide_odyssey", "hide_contested_territory", "hide_social_season",
    "hide_perks", "hide_map_friends", "full_textures", "memory_opt",
];

/// Sets `key` in the settings object to `value`. For "advanced", the keys of the old object that
/// `value` lacks stay (unless removed in an older version), so a newer version's settings survive
/// a save here.
pub fn set(settings: &mut Value, key: &str, value: Value) {
    if !settings.is_object() {
        *settings = Value::Object(Default::default());
    }
    let value = match (key, settings.get(key), value) {
        ("advanced", Some(Value::Object(old)), Value::Object(new)) => {
            let mut merged = old.clone();
            merged.retain(|k, _| !REMOVED.contains(&k.as_str()));
            merged.extend(new);
            Value::Object(merged)
        }
        (_, _, value) => value,
    };
    settings[key] = value;
}

/// The removed RustTD6 Utility mod (DEVIATIONS.md): its ID in the enabled mods (and in a
/// continued match's saved own setup), its switches ("mod_switches", which only it used) and its
/// settings go. Everything else is kept. True when anything changed.
pub fn drop_old_utility(settings: &mut Value) -> bool {
    const ID: &str = "rusttd6-utility";
    fn clean(setup: &mut Value) -> bool {
        let mut changed = false;
        if let Some(mods) = setup.get_mut("mods").and_then(Value::as_array_mut) {
            let before = mods.len();
            mods.retain(|m| m.as_str() != Some(ID));
            changed |= mods.len() != before;
        }
        for (key, inner) in [("mod_settings", true), ("settings", true), ("mod_switches", false), ("switches", false)] {
            let Some(obj) = setup.as_object_mut() else { break };
            if inner {
                if let Some(map) = obj.get_mut(key).and_then(Value::as_object_mut) {
                    changed |= map.remove(ID).is_some();
                }
            } else {
                changed |= obj.remove(key).is_some();
            }
        }
        changed
    }
    if !settings.is_object() {
        return false;
    }
    let mut changed = clean(settings);
    if let Some(own) = settings.get_mut("mods_restore").filter(|v| v.is_object()) {
        changed |= clean(own);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advanced::Advanced;
    use serde_json::json;

    fn fixtures() -> Vec<Value> {
        serde_json::from_str::<Vec<Value>>(include_str!("settings_fixtures.json")).unwrap()
    }

    /// What `Advanced::load` makes of a saved object, as it would be saved again.
    fn loaded(advanced: &Value) -> Value {
        serde_json::to_value(Advanced::load(&json!({ "advanced": advanced }))).unwrap()
    }

    fn same(a: &Value, b: &Value) -> bool {
        match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-6,
            _ => a == b,
        }
    }

    #[test]
    fn every_old_version_loads_with_its_fields_kept_and_new_ones_defaulted() {
        let fixtures = fixtures();
        assert!(fixtures.len() >= 18, "{}", fixtures.len());
        let defaults = serde_json::to_value(Advanced::default()).unwrap();
        let known = defaults.as_object().unwrap();
        for f in &fixtures {
            let old = &f["advanced"];
            let commit = &f["commit"];
            let now = loaded(old);
            for (key, default) in known {
                let expected = match (key.as_str(), old.get(key)) {
                    // Saved in this version: kept, except where the load's own rules apply.
                    ("double_cash_enabled", Some(v)) => json!(v.as_bool().unwrap() && old["hide_double_cash"] != json!(true)),
                    ("fast_track_enabled", Some(v)) => json!(v.as_bool().unwrap() && old["hide_fast_track"] != json!(true)),
                    (_, Some(v)) => v.clone(),
                    // The old three-way Window Mode: Fullscreen (1) or Borderless (2) is fullscreen.
                    ("fullscreen", None) if old.get("window_mode").is_some() => json!(matches!(old["window_mode"].as_u64(), Some(1 | 2))),
                    // A field this version didn't have: today's default.
                    (_, None) => default.clone(),
                };
                assert!(same(&now[key], &expected), "{commit}: {key} is {} after loading, expected {expected}", now[key]);
            }
        }
    }

    #[test]
    fn every_key_an_old_version_saved_is_read_or_listed_as_removed() {
        let defaults = serde_json::to_value(Advanced::default()).unwrap();
        for f in fixtures() {
            for key in f["advanced"].as_object().unwrap().keys() {
                assert!(defaults.get(key).is_some() || REMOVED.contains(&key.as_str()), "{}: {key} is neither read nor in REMOVED", f["commit"]);
            }
        }
        for key in REMOVED {
            assert!(defaults.get(*key).is_none(), "{key} is read again: take it out of REMOVED");
        }
    }

    #[test]
    fn a_newer_versions_settings_survive_a_load_and_save() {
        for f in fixtures() {
            let mut advanced = f["advanced"].clone();
            advanced["from_a_newer_version"] = json!({"level": 3, "names": ["a", "b"]});
            let mut settings = json!({
                "volumes": [0.4, 0.6, 0.8],
                "hero": "Quincy",
                "language": "French",
                "rusttd6-utility": {"practice_start": true},
                "advanced": advanced,
                "added_after_this_version": [1, 2, 3],
            });
            let before = settings.clone();
            // As the Accessibility menu saves it.
            let now = loaded(&settings["advanced"]);
            set(&mut settings, "advanced", now.clone());
            for key in ["volumes", "hero", "language", "rusttd6-utility", "added_after_this_version"] {
                assert_eq!(settings[key], before[key], "{}: {key}", f["commit"]);
            }
            assert_eq!(settings["advanced"]["from_a_newer_version"], before["advanced"]["from_a_newer_version"]);
            for key in REMOVED {
                assert!(settings["advanced"].get(*key).is_none(), "{}: {key} was kept", f["commit"]);
            }
            // And through the file, read back: the same settings.
            let text = serde_json::to_string_pretty(&settings).unwrap();
            let again: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(loaded(&again["advanced"]), now, "{}", f["commit"]);
            assert_eq!(again["added_after_this_version"], json!([1, 2, 3]));
            // Another key's save keeps "advanced" as it was.
            let mut other = again.clone();
            set(&mut other, "hero", json!("Obyn"));
            assert_eq!(other["advanced"], again["advanced"]);
        }
    }

    #[test]
    fn the_old_utility_mod_s_keys_are_dropped_and_the_rest_kept() {
        let mut s = json!({
            "mods": ["a", "rusttd6-utility", "b"],
            "mod_switches": {"rusttd6-utility": {"infinite_cash": true, "all_knowledge": true}},
            "mod_settings": {"rusttd6-utility": {"x": 1}, "a": {"y": 2}},
            "mods_restore": {"mods": ["rusttd6-utility"], "switches": {"rusttd6-utility": {}}, "settings": {}},
            "hero": "Quincy",
        });
        assert!(drop_old_utility(&mut s));
        assert_eq!(s, json!({"mods": ["a", "b"], "mod_settings": {"a": {"y": 2}}, "mods_restore": {"mods": [], "settings": {}}, "hero": "Quincy"}));
        assert!(!drop_old_utility(&mut s));
        let mut plain = json!({"hero": "Obyn"});
        assert!(!drop_old_utility(&mut plain));
        assert!(!drop_old_utility(&mut json!([1])));
    }

    #[test]
    fn set_replaces_other_keys_whole_and_mends_a_non_object() {
        let mut s = json!({"hero_skins": {"Quincy": "Cyber", "Obyn": "Ocean"}});
        set(&mut s, "hero_skins", json!({"Quincy": "Cyber"}));
        assert_eq!(s["hero_skins"], json!({"Quincy": "Cyber"}));
        let mut s = json!([1, 2]);
        set(&mut s, "hero", json!("Quincy"));
        assert_eq!(s, json!({"hero": "Quincy"}));
        let mut s = json!({"advanced": 5});
        set(&mut s, "advanced", json!({"vsync": false}));
        assert_eq!(s["advanced"], json!({"vsync": false}));
    }
}

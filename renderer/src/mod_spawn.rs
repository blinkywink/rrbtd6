//! Mod API 2: projectiles a script spawns (`spawn_projectile`), from templates the manifest
//! declares. A template starts from a native projectile (a Power's, such as `RoadSpikes`, or any
//! projectile in the game data by JSON pointer) with optional overrides merged into it, the same
//! way an upgrade edit's `projectile_from` / `projectile` are. It is compiled into the game JSON
//! (`mod_projectiles`, keyed `<mod id>:<name>`), so the final `GameData` load type-checks it and
//! co-op peers get the same list.
//!
//! A spawn from a dispatched hook (`on_tick`, timers, lifecycle and round events) is made right
//! after that dispatch, when nothing native has run in between, so the reference the call returns
//! (the uid it gets) is exact and usable at once: in the same hook `set`, `set_data`, `timer`
//! and visuals on it work (kept and applied as it is made), `get` answers its id, owner and
//! position. A hit hook (`before_damage`, `on_hit`, `before_fire`, `before_leak`) runs mid-pass,
//! where nothing may be made and the uid can't be known: it can't spawn (0). Mod spawns skip
//! `before_fire`, so no script can change how many are made. From then on it is a normal
//! projectile (children, ends).
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Templates per mod.
pub const MAX_TEMPLATES: usize = 64;
/// Mod-spawned projectiles alive at once, all mods together; more are refused.
pub const MAX_LIVE: usize = 512;
/// Spawns per step, all mods together; more are refused.
pub const MAX_PER_STEP: u32 = 64;
/// How far from the origin a spawn may be (map units; maps are about 300 x 235).
pub const MAX_COORD: f64 = 2000.0;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub name: String,
    /// A Power's projectile (`RoadSpikes`, `GlueTrap`, `MoabMine`, `CamoTrap`, `CashDrop`) or a
    /// JSON pointer to a projectile in the game data (`/tower_tiers/BombShooter/tiers/000/...`).
    pub from: String,
    /// Fields merged into it (each must exist on it, as for an upgrade's `projectile`).
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub projectile: Value,
}

fn name_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

/// Load-time checks that need no game data.
pub fn validate(list: &[Template], api: u32) -> Result<(), String> {
    if list.is_empty() { return Ok(()); }
    if api < 2 { return Err("projectiles need api_version 2".into()); }
    if list.len() > MAX_TEMPLATES { return Err(format!("A mod declares at most {MAX_TEMPLATES} projectile templates")); }
    for (k, t) in list.iter().enumerate() {
        if !name_ok(&t.name) { return Err(format!("Invalid projectile template name {:?} (letters, digits, _ - ., at most 64)", t.name)); }
        if list[..k].iter().any(|e| e.name == t.name) { return Err(format!("Duplicate projectile template {}", t.name)); }
        if t.from.starts_with('/') {
            if t.from.len() > 512 || !t.from.starts_with("/tower_tiers/") && !t.from.starts_with("/power_projectiles/") && !t.from.starts_with("/heroes/") {
                return Err(format!("Projectile template {}: `from` must point into tower_tiers, heroes or power_projectiles", t.name));
            }
        } else if !name_ok(&t.from) {
            return Err(format!("Projectile template {}: `from` is a Power's name (RoadSpikes) or a JSON pointer", t.name));
        }
        if !t.projectile.is_null() && !t.projectile.is_object() { return Err(format!("Projectile template {}: `projectile` must be an object", t.name)); }
    }
    Ok(())
}

/// The template's projectile JSON from `game` (before `mod_projectiles` is added).
pub fn resolve(game: &Value, t: &Template, merge: impl Fn(&mut Value, &Value) -> Result<(), String>) -> Result<Value, String> {
    let base = if t.from.starts_with('/') { game.pointer(&t.from) } else { game["power_projectiles"].get(&t.from) };
    let mut proj = base.filter(|v| v.is_object() && v.get("pierce").is_some())
        .ok_or_else(|| format!("Projectile template {}: no projectile at {}", t.name, t.from))?.clone();
    merge(&mut proj, &t.projectile).map_err(|e| format!("Projectile template {}: {e}", t.name))?;
    Ok(proj)
}

/// A queued spawn (`Runtime::spawns`, or `held` from a hit hook).
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    /// `mod_projectiles` key.
    pub key: String,
    pub at: [f32; 2],
    /// Radians, as `before_fire`'s direction.
    pub dir: f32,
    /// Tower id credited, 0 none.
    pub owner: u64,
    /// The uid the reference promised.
    pub uid: u64,
}
/// What a dispatched hook may still spawn (`Call::spawn`; None in hit hooks).
#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// The uid the call's first spawn will get, less one.
    pub base: u64,
    /// How many it may queue.
    pub left: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn t(name: &str, from: &str, projectile: Value) -> Template { Template { name: name.into(), from: from.into(), projectile } }
    fn err(list: &[Template]) -> String { validate(list, 2).unwrap_err() }

    #[test]
    fn templates_need_api_2_and_a_bounded_list() {
        assert_eq!(validate(&[], 1), Ok(()));
        let one = [t("spike", "RoadSpikes", Value::Null)];
        assert_eq!(validate(&one, 1).unwrap_err(), "projectiles need api_version 2");
        assert_eq!(validate(&one, 2), Ok(()));
        let many: Vec<_> = (0..=MAX_TEMPLATES).map(|i| t(&format!("p{i}"), "RoadSpikes", Value::Null)).collect();
        assert!(validate(&many[..MAX_TEMPLATES], 2).is_ok());
        assert!(err(&many).contains("at most 64"));
    }

    #[test]
    fn names_are_plain_and_unique() {
        for bad in ["", "has space", "slash/", "ünicode", &"x".repeat(65)] {
            assert!(err(&[t(bad, "RoadSpikes", Value::Null)]).starts_with("Invalid projectile template name"), "{bad:?}");
        }
        assert!(validate(&[t("a-b_c.1", "RoadSpikes", Value::Null)], 2).is_ok());
        let twice = [t("spike", "RoadSpikes", Value::Null), t("spike", "GlueTrap", Value::Null)];
        assert_eq!(err(&twice), "Duplicate projectile template spike");
    }

    #[test]
    fn from_is_a_power_or_a_pointer_into_projectile_data() {
        for ok in ["/tower_tiers/BombShooter/tiers/000/attacks/0", "/power_projectiles/RoadSpikes", "/heroes/Quincy/x", "MoabMine"] {
            assert!(validate(&[t("p", ok, Value::Null)], 2).is_ok(), "{ok}");
        }
        for bad in ["/bloons/Red", "/start", "/towers/DartMonkey"] {
            assert!(err(&[t("p", bad, Value::Null)]).contains("must point into tower_tiers"), "{bad}");
        }
        let long = format!("/tower_tiers/{}", "a".repeat(512));
        assert!(err(&[t("p", &long, Value::Null)]).contains("must point into"));
        assert!(err(&[t("p", "Road Spikes", Value::Null)]).contains("is a Power's name"));
        assert!(err(&[t("p", "RoadSpikes", json!([1]))]).ends_with("`projectile` must be an object"));
    }

    #[test]
    fn resolve_finds_the_projectile_and_merges_the_overrides() {
        let game = json!({
            "power_projectiles": {"RoadSpikes": {"pierce": 10, "damage": 1}},
            "tower_tiers": {"BombShooter": {"tiers": {"000": {"proj": {"pierce": 2}, "not_a_projectile": {"damage": 1}}}}}
        });
        let merge = |p: &mut Value, o: &Value| {
            for (k, v) in o.as_object().into_iter().flatten() {
                if p.get(k).is_none() { return Err(format!("no field {k}")); }
                p[k] = v.clone();
            }
            Ok(())
        };
        let spikes = resolve(&game, &t("s", "RoadSpikes", json!({"pierce": 20})), merge).unwrap();
        assert_eq!(spikes, json!({"pierce": 20, "damage": 1}));
        let bomb = resolve(&game, &t("b", "/tower_tiers/BombShooter/tiers/000/proj", Value::Null), merge).unwrap();
        assert_eq!(bomb, json!({"pierce": 2}));
        // Something there that isn't a projectile, or nothing there: refused with where it looked.
        let e = resolve(&game, &t("x", "/tower_tiers/BombShooter/tiers/000/not_a_projectile", Value::Null), merge).unwrap_err();
        assert_eq!(e, "Projectile template x: no projectile at /tower_tiers/BombShooter/tiers/000/not_a_projectile");
        assert!(resolve(&game, &t("x", "GlueTrap", Value::Null), merge).unwrap_err().ends_with("no projectile at GlueTrap"));
        // A bad override says which template.
        assert_eq!(resolve(&game, &t("s", "RoadSpikes", json!({"speed": 1})), merge).unwrap_err(), "Projectile template s: no field speed");
    }
}

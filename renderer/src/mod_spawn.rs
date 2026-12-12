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

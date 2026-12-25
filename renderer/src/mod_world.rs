//! The `world` content edit: a larger map around towers and bloons of their real size
//! (`game/world.rs` does the scaling). Authors: mods/README.md, "Squads, crowds and big worlds".
use super::rules::Num;
use crate::game::world::WorldSize;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The `world` edit: `WorldSize`, its scale possibly a setting.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub scale: Num,
    #[serde(default = "one_lane")]
    pub lanes: u8,
    #[serde(default)]
    pub gap: f32,
}
fn one_lane() -> u8 { 1 }

impl World {
    pub fn validate(&self) -> Result<(), String> {
        let scale = if let Num::Value(v) = &self.scale { *v as f32 } else { 1.0 };
        WorldSize { scale, lanes: self.lanes, gap: self.gap }.validate()
    }
    pub fn apply(&self, game: &mut Value) -> Result<(), String> {
        if !game["world"].is_null() { return Err("the world size is already set by another enabled mod".into()); }
        let size = WorldSize { scale: self.scale.value()? as f32, lanes: self.lanes, gap: self.gap };
        size.validate()?;
        game["world"] = serde_json::to_value(size).map_err(|e| e.to_string())?;
        Ok(())
    }
}

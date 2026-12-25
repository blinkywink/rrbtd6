//! Lists every upgrade as handled, partly handled or not, from the game data that is there.
//!
//! `RRBTD6_FUSION_REPORT=<file> cargo test -p btd6-game fusion_report -- --nocapture` writes it
//! for the game's own data (or the made-up test data when there is none).
use super::apply::{build, Fit};
use super::{rules::Rules, Lookup, Part};
use serde_json::Value;
use std::collections::BTreeSet;

/// Data the merge reads (or that only draws or sounds something), by field name. Anything else
/// that an upgrade changes is named in the report.
const KNOWN: &[&str] = &[
    "rate", "damage", "pierce", "radius", "range", "speed", "lifespan", "immune", "count", "angle", "kind", "camo", "global", "through_walls", "damage_model", "name", "model_name", "id", "pid",
    "effects", "effect_mods", "tag_mods", "state_mods", "type_mods", "on_contact", "on_exhaust", "on_interval", "track_expire", "alternate", "alternates", "interval", "projectile", "emission", "weapons", "attacks",
    "crit", "burst", "supports", "zones", "abilities", "brew", "cash", "min", "max", "bonus", "per_round", "round_cash", "create_tower", "pets", "tier", "air", "air_modes", "pursuit_distance", "hover", "mult", "add", "tags", "tag",
    "layers", "moabs", "moab_add", "all", "lower", "upper", "damage_seconds", "cooldown", "activate", "max_pierce", "no_hit", "instant", "arrive", "time", "round_time", "rounds", "targets", "set", "is_sub", "parent", "states", "state", "by_class",
    // Pictures, sounds and words.
    "display", "extras", "range_links", "air_fx", "upgrade_fx", "point_line", "parent_attack_fx", "round_end_fx", "eject", "eject_fx", "contact_fx", "exhaust_fx", "fraction_fx", "expire_fx", "emit_fx", "after_fx", "scale_fx", "fire_fx", "fire_sounds", "hit_sounds",
    "expire_sounds", "exhaust_sounds", "pickup_sounds", "sounds", "portrait", "insta_icon", "tsm_theme", "icon", "buff_name", "buff_max", "buff_icon", "anim_state", "alt_anim", "cycle_anim", "animation_offset", "rate_anim_offset", "pierce_sprites", "bounce_tracer",
    "hit_text", "bolts", "overlay", "fx", "spin", "orbit", "line_fx", "rotate", "turn_rate", "offset_z", "extra_rotation", "check_frames", "vs_blocker_radius", "spread", "offset", "random_angle", "abs_markers", "markers", "upgrade", "model", "attack_pos", "cant_moab", "displays", "default_rot",
];

fn changed(prev: Option<&Value>, next: &Value, key: &str, out: &mut BTreeSet<String>) {
    match next {
        Value::Object(o) => {
            for (k, v) in o {
                let old = prev.and_then(|p| p.get(k));
                if old != Some(v) {
                    changed(old, v, k, out);
                }
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                let old = prev.and_then(|p| p.get(i));
                if old != Some(v) {
                    changed(old, v, key, out);
                }
            }
        }
        Value::Null => {}
        v if v == &Value::Bool(false) || v.as_f64() == Some(0.0) || v.as_str() == Some("") => {}
        _ => {
            out.insert(key.to_string());
        }
    }
}

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub struct Totals {
    pub whole: usize,
    pub partly: usize,
    pub not: usize,
    /// Of the first two: with something from the mod's own list.
    pub listed: usize,
}

/// `game`: the raw game.json; `base`: the tower every upgrade is tried on.
pub fn markdown(game: &Value, get: Lookup, rules: &Rules, base: &str) -> (String, Totals) {
    let mut t = Totals::default();
    let mut body = String::new();
    let Some(base_tier) = get(base, [0; 3]) else { return (format!("no tower named {base}\n"), t) };
    let known = |k: &String| KNOWN.contains(&k.as_str()) || super::changes::FEATURES.iter().chain(super::changes::TRAITS).any(|(n, _)| n == k);
    let empty = serde_json::Map::new();
    let towers = game["tower_tiers"].as_object().unwrap_or(&empty);
    for (name, def) in towers {
        let raw = &def["tiers"];
        body.push_str(&format!("\n## {name}\n\n"));
        for path in 0..3usize {
            for k in 1..=20u8 {
                let mut tiers = [0; 3];
                tiers[path] = k;
                let mut was = [0; 3];
                was[path] = k - 1;
                let key = |t: [u8; 3]| format!("{}{}{}", t[0], t[1], t[2]);
                let Some(next) = raw.get(key(tiers)) else { continue };
                if get(name, tiers).is_none() {
                    continue;
                }
                let label = def["upgrades"].as_array().into_iter().flatten().find(|u| u["path"] == path && u["tier"] == k - 1).and_then(|u| u["name"].as_str()).unwrap_or("");
                let m = build(base, &base_tier, &[Part { tower: name.clone(), tiers, degree: 0 }], get, rules);
                let Some(did) = m.did.iter().find(|d| d.path == path && d.tier == k) else { continue };
                let mut fields = BTreeSet::new();
                changed(raw.get(key(was)), next, "", &mut fields);
                let left: Vec<String> = fields.into_iter().filter(|k| !k.is_empty() && !known(k)).collect();
                t.listed += usize::from(did.listed && did.fit != Fit::Bonus);
                let state = match did.fit {
                    Fit::Bonus => {
                        t.not += 1;
                        "NOT (small bonus instead)"
                    }
                    Fit::Partly => {
                        t.partly += 1;
                        "partly"
                    }
                    Fit::Whole if left.is_empty() => {
                        t.whole += 1;
                        "handled"
                    }
                    Fit::Whole => {
                        t.partly += 1;
                        "partly"
                    }
                };
                body.push_str(&format!("- {}{}: {state}{}: {}{}\n", key(tiers), if label.is_empty() { String::new() } else { format!(" {label}") }, if did.listed { " (with the mod's list)" } else { "" }, did.words.join("; "), if left.is_empty() { String::new() } else { format!(" (also changes: {})", left.join(", ")) }));
            }
        }
    }
    (format!("# Fusion: what happens to each upgrade\n\nTried on {base}. {} handled, {} partly, {} not; {} with something from the mod's own list.\n{body}", t.whole, t.partly, t.not, t.listed), t)
}

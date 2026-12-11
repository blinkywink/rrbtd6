//! SPIKE (not for merge): one declarative row per mod-visible field generates the name table,
//! the getter, the write check and the write's apply, which `mod_refs` / `mod_api` /
//! `mod_runtime::num` / the SDK / the docs each keep by hand today. Bloon fields only.
//!
//! Ids are explicit and fixed: they are hashed with every queued write (`mod_refs` `Write::Set`),
//! so they feed the co-op digest and replays and must never be renumbered.
use crate::data::BloonDef;
use crate::game::{Bloon, Game};
use crate::mod_entities::Fields;

/// What a write does once the boundary applies it.
pub enum Apply { Patch(Fields), RemoveCamo }
fn patch(f: impl FnOnce(&mut Fields)) -> Apply { let mut x = Fields::default(); f(&mut x); Apply::Patch(x) }
fn int(v: f64) -> bool { v.fract() == 0.0 }
fn bits(b: &Bloon, d: &BloonDef) -> u32 { crate::mod_refs::bloon_bits_of(b, d) }

pub struct FieldInfo { pub id: u32, pub name: &'static str, pub settable: bool }

macro_rules! bloon_fields {
    ($( $id:literal $name:literal => |$g:ident, $b:ident, $d:ident| $get:expr
        $(, set |$v:ident| $ok:expr => |$pos:ident, $x:ident| $apply:expr)? ;)*) => {
        pub const BLOON_FIELDS: &[FieldInfo] = &[$(FieldInfo { id: $id, name: $name, settable: bloon_fields!(@has $($ok)?) }),*];
        #[allow(unused_variables)]
        pub fn bloon_get(g: &Game, i: usize, field: u32) -> Option<f64> {
            match field {
                $($id => { let $g = g; let $b = &g.bloons[i]; let $d = &g.defs[$b.kind]; Some($get) })*
                _ => None,
            }
        }
        #[allow(unused_variables)]
        pub fn bloon_settable(field: u32, v: f64) -> bool {
            v.is_finite() && match field { $($( $id => { let $v = v; $ok } )?)* _ => false }
        }
        /// The write's effect for a bloon at `pos`; None for a field that can't be written.
        #[allow(unused_variables)]
        pub fn bloon_apply(field: u32, pos: [f32; 2], value: f64) -> Option<Apply> {
            match field { $($( $id => { let $pos = pos; let $x = value; Some($apply) } )?)* _ => None }
        }
    };
    (@has $ok:expr) => { true };
    (@has) => { false };
}

use crate::mod_refs::{make, BLACK, BLOON, FROZEN, LEAD, PURPLE, WHITE};
bloon_fields! {
    10 "bloon.id" => |g, b, d| b.id as f64;
    11 "bloon.layer" => |g, b, d| b.layer as f64;
    12 "bloon.hp" => |g, b, d| b.hp as f64,
        set |v| int(v) && (1.0..=1e9).contains(&v) => |pos, x| patch(|f| f.hp = Some(x as i32));
    13 "bloon.x" => |g, b, d| b.pos[0] as f64,
        set |v| v.abs() <= 2000.0 => |pos, x| patch(|f| f.position = Some([x as f32, pos[1]]));
    14 "bloon.y" => |g, b, d| b.pos[1] as f64,
        set |v| v.abs() <= 2000.0 => |pos, x| patch(|f| f.position = Some([pos[0], x as f32]));
    15 "bloon.distance" => |g, b, d| b.dist as f64,
        set |v| (0.0..=1e6).contains(&v) => |pos, x| patch(|f| f.distance = Some(x as f32));
    16 "bloon.path" => |g, b, d| b.path as f64,
        set |v| int(v) && (0.0..=255.0).contains(&v) => |pos, x| patch(|f| f.path = Some(x as u8));
    17 "bloon.is_moab" => |g, b, d| d.is_moab as u8 as f64;
    101 "bloon.hold" => |g, b, d| b.mod_hold.is_some() as u8 as f64,
        set |v| v == 0.0 || v == 1.0 => |pos, x| patch(|f| f.hold = Some(x != 0.0));
    // Camo can be removed (as RemoveBloonModifiers does), not added.
    102 "bloon.camo" => |g, b, d| b.camo(d) as u8 as f64,
        set |v| v == 0.0 => |pos, x| Apply::RemoveCamo;
    103 "bloon.fortified" => |g, b, d| d.tags.iter().any(|t| t == "Fortified") as u8 as f64;
    104 "bloon.regrow" => |g, b, d| d.grow.is_some() as u8 as f64;
    105 "bloon.ref" => |g, b, d| make(BLOON, b.id) as f64;
    106 "bloon.properties" => |g, b, d| bits(b, d) as f64;
    107 "bloon.lead" => |g, b, d| (bits(b, d) & LEAD != 0) as u8 as f64;
    108 "bloon.black" => |g, b, d| (bits(b, d) & BLACK != 0) as u8 as f64;
    109 "bloon.white" => |g, b, d| (bits(b, d) & WHITE != 0) as u8 as f64;
    110 "bloon.zebra" => |g, b, d| (bits(b, d) & 6 == 6) as u8 as f64;
    111 "bloon.purple" => |g, b, d| (bits(b, d) & PURPLE != 0) as u8 as f64;
    112 "bloon.frozen" => |g, b, d| (bits(b, d) & FROZEN != 0) as u8 as f64;
}

/// The SDK side, generated from the same rows (what `tools/modsdk-rs` would include).
pub fn sdk_rust() -> String {
    BLOON_FIELDS.iter().map(|f| format!("pub const {}: u32 = {};\n", f.name.replace('.', "_").to_uppercase(), f.id)).collect()
}

/// Bulk read: per live bloon (list order), its reference then each field, as little-endian f64.
/// Returns how many rows there are and the whole rows that fit in `cap` bytes.
pub fn bloon_rows(g: &Game, fields: &[u32], cap: usize) -> Option<(usize, Vec<u8>, u64)> {
    if fields.is_empty() || fields.len() > 16 || fields.iter().any(|f| !BLOON_FIELDS.iter().any(|x| x.id == *f)) { return None; }
    let row = 8 * (1 + fields.len());
    let (mut n, mut out) = (0, Vec::with_capacity(cap.min(g.bloons.len() * row)));
    for (i, b) in g.bloons.iter().enumerate() {
        if b.hp <= 0 { continue; }
        n += 1;
        if out.len() + row > cap { continue; }
        out.extend((make(BLOON, b.id) as f64).to_le_bytes());
        for &f in fields { out.extend(bloon_get(g, i, f).map_or(f64::NAN, |v| if v.is_nan() { f64::NAN } else { v }).to_le_bytes()); }
    }
    // Host work in `mod_refs` units: the scan, plus a quarter unit a value.
    let units = g.bloons.len() as u64 + (n * fields.len()) as u64 / 4;
    Some((n, out, units))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests_support::game;
    use crate::mod_refs as m;

    #[test]
    fn schema_ids_are_unique_and_match_the_hand_tables() {
        let mut ids: Vec<u32> = BLOON_FIELDS.iter().map(|f| f.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), BLOON_FIELDS.len());
        for f in BLOON_FIELDS { assert_eq!(m::field_id(f.name), Some(f.id), "{}", f.name); }
        let hand = (0..200).filter(|&id| m::field_kind(id) == Some(BLOON)).count();
        assert_eq!(hand, BLOON_FIELDS.len(), "every hand-kept bloon id has a row");
        let probes = [-1e10, -2001.0, -2000.0, -1.5, -1.0, -0.0, 0.0, 0.5, 1.0, 2.0, 255.0, 256.0, 2000.0, 2000.5, 1e6, 1e6 + 1.0, 1e9, 1e9 + 1.0, f64::NAN, f64::INFINITY];
        for id in 0..200 { for v in probes { assert_eq!(bloon_settable(id, v), m::field_kind(id) == Some(BLOON) && m::settable(id, v), "{id} {v}"); } }
        assert!(sdk_rust().contains("pub const BLOON_HP: u32 = 12;\n"));
    }

    #[test]
    #[ignore = "requires locally extracted game data"]
    fn schema_getters_and_writes_match_the_hand_code() {
        let mut g = game();
        for name in ["Red", "Zebra", "Lead", "Ceramic", "Moab", "Purple"] { assert!(g.debug_spawn(name, 3, 30.0), "{name}"); }
        for _ in 0..30 { g.step(); }
        assert!(g.bloons.len() >= 10);
        for i in 0..g.bloons.len() {
            for f in BLOON_FIELDS { assert_eq!(bloon_get(&g, i, f.id).map(f64::to_bits), m::bloon_field(&g, i, f.id).map(f64::to_bits), "{}", f.name); }
        }
        // Each write through the generated apply leaves the same game as the hand `match`.
        let writes = [(12, 3.0), (13, 120.5), (14, -40.0), (15, 300.0), (16, 0.0), (101, 1.0), (101, 0.0), (102, 0.0)];
        for i in [0, g.bloons.len() / 2, g.bloons.len() - 1] {
            for (field, value) in writes {
                let (id, layer) = (g.bloons[i].id, g.bloons[i].layer);
                let mut hand = g.clone();
                hand.mod_runtime.writes.push(m::Write::Set { r: make(BLOON, id), field, value, layer: 0 });
                hand.mod_apply_writes();
                let mut made = g.clone();
                match bloon_apply(field, made.bloons[i].pos, value).unwrap() {
                    Apply::Patch(f) => made.mod_patch_bloon(id, Some(layer), &f),
                    Apply::RemoveCamo => made.mod_remove_camo(i),
                }
                assert_eq!(hand.coop_digest(), made.coop_digest(), "bloon {i} field {field} = {value}");
            }
        }
    }
}

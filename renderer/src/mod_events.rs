//! Mod API 2 stage C (`docs/dev/research/mod-api-v2.md` section 2): event bits, source snapshots,
//! the bloon and projectile lifecycle events and the mod shield.
//!
//! - `on_hit` and `before_leak` run where they happen (decision-only, like `before_damage`).
//! - Bloon and projectile lifecycle events are worked out at the end of the step
//!   (`Game::mod_drain_events`) and dispatched there, where commands are safe:
//!   - Bloons: every removal (`remove_bloon`, a leak, `clear_bloons`) leaves a `Note`. A removed id
//!     that is listed again (a degrade's first child keeps its parent's id) or removed again later
//!     in the step is a layer change; otherwise the bloon is gone. Ids from `next_id` at the last
//!     drain on are this step's: each gets one spawn, before anything else about it.
//!   - Projectiles: the live uids at the last drain and every uid made since (`next_uid` counts
//!     only projectiles) against the live ones now give each ended projectile exactly once. The
//!     reason comes from where it was removed (`Game::mod_proj_ended`), else "removed".
use std::collections::BTreeMap;
use serde_json::{json, Value};
use crate::game::Game;

/// `Runtime::notify` bits: an api 2 script is listening (each site tests one bit).
pub const ON_HIT: u32 = 1;
pub const BLOON_SPAWN: u32 = 2;
pub const BLOON_LAYER: u32 = 4;
pub const BEFORE_LEAK: u32 = 8;
pub const BLOON_GONE: u32 = 16;
pub const PROJ_SPAWN: u32 = 32;
pub const PROJ_END: u32 = 64;
/// (Stage D's, dispatched where statuses tick and end: `Game::mod_status_step`.)
pub const STATUS_TICK: u32 = 128;
pub const STATUS_END: u32 = 256;
pub const BLOON_EVENTS: u32 = BLOON_SPAWN | BLOON_LAYER | BLOON_GONE;
pub const EVENTS: [(&str, u32); 9] = [("on_hit", ON_HIT), ("on_bloon_spawn", BLOON_SPAWN), ("on_bloon_layer", BLOON_LAYER),
    ("before_leak", BEFORE_LEAK), ("on_bloon_gone", BLOON_GONE), ("on_projectile_spawn", PROJ_SPAWN), ("on_projectile_end", PROJ_END),
    ("on_status_tick", STATUS_TICK), ("on_status_end", STATUS_END)];
/// Hooks only api 2 scripts get: an api 1 script with a function of that name keeps it uncalled.
pub fn v2_only(event: &str) -> bool { event == "on_timer" || EVENTS.iter().any(|e| e.0 == event) }

/// Causes, as numbers (`source.cause`) and names.
pub const ATTACK: u8 = 0;
pub const ABILITY: u8 = 1;
pub const DOT: u8 = 2;
pub const STATUS: u8 = 3;
pub const MOD: u8 = 4;
pub const CAUSES: [&str; 5] = ["attack", "ability", "damage_over_time", "status", "mod"];

/// Who an attack or effect is from, taken when it is made: interned (`Events::sources`), so a
/// projectile or effect holds only its index (0: unknown).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source {
    /// The tower that made it (a sub-tower is itself), and the tower credited (its owner).
    pub attacker: u64,
    pub tower: u64,
    /// The attacker's `tower_defs` index + 1 (0: unknown).
    pub def: u32,
    pub tiers: [u8; 3],
    pub paragon: bool,
    pub cause: u8,
}
/// The hit being dealt (`Game::mod_hit`): its source, a cause that replaces the source's (a
/// damage-over-time tick of an attack's effect), the projectile, and whether `on_hit` has already
/// run for it (a further Bloon.Damage of the same hit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit { pub src: u32, pub cause: Option<u8>, pub projectile: u64, pub quiet: bool }
impl Hit {
    pub fn of(src: u32, cause: u8) -> Self { Self { src, cause: Some(cause), ..Self::default() } }
}

/// Bloon removal reasons, and projectile end reasons.
pub const POPPED: u8 = 0;
pub const LEAKED: u8 = 1;
pub const REMOVED: u8 = 2;
pub const GONE_REASONS: [&str; 3] = ["popped", "leaked", "removed"];
pub const PIERCE: u8 = 0;
pub const EXPIRED: u8 = 1;
pub const END_REASONS: [&str; 3] = ["pierce", "expired", "removed"];

/// A bloon left the list (`Game::mod_note_removed`).
#[derive(Clone, Debug, PartialEq)]
pub struct Note { pub id: u64, pub layer: u64, pub kind: usize, pub pos: [f32; 2], pub reason: u8, pub hit: Hit }

/// Notes and recorded ends per step; more are dropped, the same way on every player.
pub const MAX_NOTES: usize = 16384;
const MAX_SOURCES: usize = 65536;
pub const MAX_SHIELD: f64 = 1e9;

/// Stage C's state (`Game::mod_events`: hooks see the game while the runtime is taken out of it);
/// default, and not hashed, without an api 2 script.
#[derive(Clone, Default)]
pub struct Events {
    pub notes: Vec<Note>,
    /// Projectiles removed this step with their reason, in order.
    pub ends: Vec<(u64, u8)>,
    /// `next_id` / `next_uid` at the last drain, and the live projectiles then (while
    /// `on_projectile_end` is listened to).
    pub bloon_mark: u64,
    pub proj_mark: u64,
    pub proj_live: Vec<u64>,
    /// Interned sources (index 0 unknown), and each tower's newest one.
    pub sources: Vec<Source>,
    pub(crate) index: BTreeMap<Source, u32>,
    pub(crate) last: BTreeMap<u64, u32>,
    /// The mod shield: leak damage it takes before lives (after the Mana Shield).
    pub shield: f64,
}
impl Events {
    pub fn hash(&self, h: &mut blake3::Hasher) {
        let n = |h: &mut blake3::Hasher, v: u64| { h.update(&v.to_le_bytes()); };
        n(h, self.notes.len() as u64);
        for x in &self.notes {
            for v in [x.id, x.layer, x.kind as u64, x.pos[0].to_bits() as u64, x.pos[1].to_bits() as u64, x.reason as u64] { n(h, v); }
            hash_hit(&x.hit, h);
        }
        n(h, self.ends.len() as u64);
        for &(u, r) in &self.ends { n(h, u); n(h, r as u64); }
        n(h, self.bloon_mark);
        n(h, self.proj_mark);
        n(h, self.proj_live.len() as u64);
        for &u in &self.proj_live { n(h, u); }
        n(h, self.sources.len() as u64);
        for s in &self.sources {
            for v in [s.attacker, s.tower, s.def as u64, s.paragon as u64, s.cause as u64] { n(h, v); }
            h.update(&s.tiers);
        }
        n(h, self.last.len() as u64);
        for (&t, &i) in &self.last { n(h, t); n(h, i as u64); }
        n(h, self.shield.to_bits());
    }
    pub(crate) fn intern(&mut self, s: Source) -> u32 {
        if let Some(&i) = self.index.get(&s) { return i; }
        if self.sources.is_empty() { self.sources.push(Source::default()); }
        if self.sources.len() >= MAX_SOURCES { return 0; }
        let i = self.sources.len() as u32;
        self.sources.push(s);
        self.index.insert(s, i);
        i
    }
    /// `shield(amount, cap)`: an addition stops at `cap` (a shield already above it stays); a
    /// negative amount takes off, to 0.
    pub fn add_shield(&mut self, amount: f64, cap: f64) {
        self.shield = if amount >= 0.0 { self.shield.max((self.shield + amount).min(cap)) } else { (self.shield + amount).max(0.0) };
    }
}
pub fn hash_hit(x: &Hit, h: &mut blake3::Hasher) {
    for v in [x.src as u64, x.cause.map_or(u64::MAX, u64::from), x.projectile, x.quiet as u64] { h.update(&v.to_le_bytes()); }
}

/// A source as scripts see it.
pub fn source_json(g: &Game, hit: &Hit) -> Value {
    let s = g.mod_events.sources.get(hit.src as usize).copied().unwrap_or_default();
    let def = s.def.checked_sub(1).and_then(|d| g.tower_defs.get(d as usize)).map_or("", |d| d.0.as_str());
    json!({"attacker": crate::mod_refs::make(crate::mod_refs::TOWER, s.attacker), "tower": crate::mod_refs::make(crate::mod_refs::TOWER, s.tower),
        "definition": def, "tiers": s.tiers, "paragon": s.paragon, "cause": CAUSES[hit.cause.unwrap_or(s.cause) as usize],
        "projectile": crate::mod_refs::make(crate::mod_refs::PROJECTILE, hit.projectile)})
}
/// `source.*` numeric fields (`mod_refs::field_id`) of a hit.
pub fn source_field(g: &Game, hit: &Hit, field: u32) -> f64 {
    let s = g.mod_events.sources.get(hit.src as usize).copied().unwrap_or_default();
    use crate::mod_refs::{make, PROJECTILE, TOWER};
    match field {
        160 => hit.cause.unwrap_or(s.cause) as f64,
        161 => make(TOWER, s.attacker) as f64,
        162 => make(TOWER, s.tower) as f64,
        163 => make(PROJECTILE, hit.projectile) as f64,
        164..=166 => s.tiers[(field - 164) as usize] as f64,
        167 => s.paragon as u8 as f64,
        _ => 0.0,
    }
}
/// The same fields read from an event's JSON (`on_bloon_gone`).
pub fn source_field_json(v: &Value, field: u32) -> f64 {
    let s = &v["source"];
    match field {
        160 => s["cause"].as_str().and_then(|c| CAUSES.iter().position(|x| *x == c)).map_or(0.0, |i| i as f64),
        161 => s["attacker"].as_f64().unwrap_or(0.0),
        162 => s["tower"].as_f64().unwrap_or(0.0),
        163 => s["projectile"].as_f64().unwrap_or(0.0),
        164..=166 => s["tiers"][(field - 164) as usize].as_f64().unwrap_or(0.0),
        167 => s["paragon"].as_bool().unwrap_or(false) as u8 as f64,
        _ => 0.0,
    }
}
pub fn reason_code(v: &Value) -> f64 {
    let r = v["reason"].as_str().unwrap_or("");
    GONE_REASONS.iter().chain(END_REASONS.iter()).position(|x| *x == r).map_or(-1.0, |i| (i % 3) as f64)
}

/// A projectile leaving the list: why, from what it has left.
pub fn end_reason(p: &crate::game::Projectile) -> u8 {
    if p.pierce <= 0.0 { PIERCE } else if p.frames_left <= 0.0 { EXPIRED } else { REMOVED }
}
/// Records why `p` leaves the list (`on_projectile_end`), at a removal site.
#[inline]
pub fn note_end(notify: u32, ev: &mut Events, p: &crate::game::Projectile) {
    if notify & PROJ_END != 0 && ev.ends.len() < MAX_NOTES { ev.ends.push((p.uid, end_reason(p))); }
}

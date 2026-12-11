//! Mod API 2 stage B (`docs/dev/research/mod-api-v2.md` section 1): entity references, native
//! fields by name, each mod's data and named timers on an entity, synchronous queries and damage.
//! Rhai (`mod_runtime`) and Wasm (`mod_wasm`) call the same `Api`, so they behave the same.
//!
//! A hook sees the game read-only. Writes to native fields (`set`, `damage`) are queued in call
//! order and land at the next simulation boundary (`Game::mod_apply_writes`). Data and timers
//! are immediate: they go to the call's own `Call::pending`, which its reads see first, and are
//! stored on the entity as soon as the hook returns (nothing else can tell the difference, since
//! a mod sees only its own).
use std::cell::RefCell;
use std::sync::Arc;
use serde_json::Value;
use crate::game::Game;

/// A reference: kind in bits 48-50, the id below (so it is also exact as an f64). 0 is none.
pub const BLOON: u8 = 1;
pub const TOWER: u8 = 2;
pub const PROJECTILE: u8 = 3;
const ID_BITS: u64 = (1 << 48) - 1;
pub fn make(kind: u8, id: u64) -> i64 { if id == 0 || id > ID_BITS { 0 } else { ((kind as i64) << 48) | id as i64 } }
pub fn split(r: i64) -> Option<(u8, u64)> {
    let kind = (r >> 48) as u8;
    let id = r as u64 & ID_BITS;
    ((BLOON..=PROJECTILE).contains(&kind) && r >> 48 == kind as i64 && id != 0).then_some((kind, id))
}

/// Status codes the calls return.
pub const OK: u32 = 0;
pub const GONE: u32 = 1;
pub const INVALID: u32 = 2;

pub const DATA_BYTES: usize = 512;
pub const TIMERS: usize = 8;
const TIMER_NAME: usize = 32;
const MAX_TICKS: i64 = 10_000_000;
/// Queued writes per step, then dropped (the same on every player).
pub const MAX_WRITES: usize = 4096;
const MAX_QUERY: usize = 256;
/// Wasm fuel per unit of host work: one entity looked up or one query candidate examined. A Rhai
/// script pays one operation (of its shared 100,000) per `RHAI_UNITS`.
pub const UNIT_FUEL: u64 = 10;
const RHAI_UNITS: u64 = 16;

/// One script's state on an entity: its bytes and named timers (due step), timers sorted by name.
/// A slot owned by a bare mod id (no `:`) holds that mod's statuses (`mod_status`), by key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot { pub owner: String, pub data: Vec<u8>, pub timers: Vec<(String, u64)>, pub statuses: Vec<crate::mod_status::Status> }
impl Slot {
    pub fn is_empty(&self) -> bool { self.data.is_empty() && self.timers.is_empty() && self.statuses.is_empty() }
}
/// Every mod's slot on an entity, sorted by mod; shared (bloon children, emitted projectiles)
/// until written. None without mods.
pub type ModSlots = Option<Arc<Vec<Slot>>>;
/// Stores `slot` (its owner's), or removes it when it holds nothing.
pub fn store(slots: &mut ModSlots, slot: Slot) {
    let list = Arc::make_mut(slots.get_or_insert_with(Default::default));
    match list.binary_search_by(|s| s.owner.cmp(&slot.owner)) {
        Ok(i) if slot.is_empty() => { list.remove(i); }
        Ok(i) => list[i] = slot,
        Err(_) if slot.is_empty() => {}
        Err(i) => list.insert(i, slot),
    }
    if list.is_empty() { *slots = None; }
}
pub fn hash_slots(slots: &ModSlots, h: &mut blake3::Hasher) {
    let list = slots.as_deref().map_or(&[][..], |v| v);
    h.update(&(list.len() as u64).to_le_bytes());
    for s in list {
        for b in [s.owner.as_bytes(), &s.data] { h.update(&(b.len() as u64).to_le_bytes()); h.update(b); }
        h.update(&(s.timers.len() as u64).to_le_bytes());
        for (name, due) in &s.timers { h.update(&(name.len() as u64).to_le_bytes()); h.update(name.as_bytes()); h.update(&due.to_le_bytes()); }
        // (Stage D: only slots holding statuses add to the hash.)
        if !s.statuses.is_empty() {
            h.update(&(s.statuses.len() as u64).to_le_bytes());
            for x in &s.statuses { x.hash(h); }
        }
    }
}

/// A queued native write.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    Set { r: i64, field: u32, value: f64, layer: u64 },
    Damage { id: u64, amount: i32, tag: String, credit: u64, layer: u64 },
}
impl Write {
    pub fn hash(&self, h: &mut blake3::Hasher) {
        match self {
            Write::Set { r, field, value, layer } => { h.update(&[0]); for v in [*r as u64, *field as u64, value.to_bits(), *layer] { h.update(&v.to_le_bytes()); } }
            Write::Damage { id, amount, tag, credit, layer } => {
                h.update(&[1]);
                for v in [*id, *amount as u32 as u64, *credit, *layer] { h.update(&v.to_le_bytes()); }
                h.update(&(tag.len() as u64).to_le_bytes()); h.update(tag.as_bytes());
            }
        }
    }
}

/// One hook call's entity work.
pub struct Call {
    pub owner: Arc<str>,
    pub api: u32,
    /// This mod's slots written during the call (by reference), stored after it.
    pub pending: Vec<(i64, Slot)>,
    pub writes: Vec<Write>,
    /// Host work not yet charged, in units.
    pub cost: u64,
    /// The Rhai operation counter to charge, and the units not yet charged to it.
    pub ops: Option<Arc<std::sync::atomic::AtomicU64>>,
    rhai_units: u64,
    /// The earliest timer set during the call.
    pub due: u64,
    /// The earliest status tick or end set during the call, and the statuses it removed.
    pub status_due: u64,
    pub ended: Vec<crate::mod_status::Ended>,
    /// What it asked to show (presentation only: `mod_visual`).
    pub visuals: Vec<crate::mod_visual::Op>,
    /// What it may spawn (None in hit hooks) and what it spawned (`mod_spawn`).
    pub spawn: Option<crate::mod_spawn::Room>,
    pub spawns: Vec<crate::mod_spawn::Spawn>,
    /// Bytes `shader_write` copied in this call (`mod_shaders::CALL_BYTES`).
    pub shader_bytes: usize,
}
impl Call {
    pub fn new(owner: Arc<str>, api: u32) -> Self {
        Self { owner, api, pending: Vec::new(), writes: Vec::new(), cost: 0, ops: None, rhai_units: 0, due: u64::MAX, status_due: u64::MAX, ended: Vec::new(), visuals: Vec::new(), spawn: None, spawns: Vec::new(), shader_bytes: 0 }
    }
    fn charge(&mut self, units: u64) {
        self.cost += units;
        if let Some(ops) = &self.ops {
            self.rhai_units += units;
            let n = self.rhai_units / RHAI_UNITS;
            self.rhai_units %= RHAI_UNITS;
            if n > 0 { ops.fetch_add(n, std::sync::atomic::Ordering::Relaxed); }
        }
    }
}

/// Field ids (`field_id`), shared with `num`: 10-17 are api 1's, the rest api 2's. 160-187
/// are read with `num` only (the event's source and details: `mod_events`; input: `mod_input`).
pub const EVENT_REF: u32 = 100;
pub(crate) const FIELDS: &[(u32, &str)] = &[
    (160, "source.cause"), (161, "source.attacker"), (162, "source.tower"), (163, "source.projectile"),
    (164, "source.tier.top"), (165, "source.tier.middle"), (166, "source.tier.bottom"), (167, "source.paragon"),
    (170, "event.status_only"), (171, "event.lives"), (172, "event.reason"),
    (173, "event.player"), (174, "event.action"), (175, "event.code"), (176, "event.mods"), (177, "event.button"),
    (178, "event.screen_x"), (179, "event.screen_y"), (180, "event.over_map"), (181, "event.wheel_x"), (182, "event.wheel_y"),
    (183, "event.dropped"), (184, "event.look_yaw"), (185, "event.look_pitch"), (186, "event.dx"), (187, "event.dy"),
    // (Versus: `docs/dev/research/mod-versus.md` sec. 4.1.)
    (188, "source.player"), (189, "event.path"), (190, "player"), (191, "tower.player"),
    (10, "bloon.id"), (11, "bloon.layer"), (12, "bloon.hp"), (13, "bloon.x"), (14, "bloon.y"), (15, "bloon.distance"),
    (16, "bloon.path"), (17, "bloon.is_moab"), (EVENT_REF, "event.ref"),
    (101, "bloon.hold"), (102, "bloon.camo"), (103, "bloon.fortified"), (104, "bloon.regrow"), (105, "bloon.ref"),
    (106, "bloon.properties"), (107, "bloon.lead"), (108, "bloon.black"), (109, "bloon.white"), (110, "bloon.zebra"),
    (111, "bloon.purple"), (112, "bloon.frozen"),
    (120, "tower.id"), (121, "tower.x"), (122, "tower.y"), (123, "tower.target"), (124, "tower.point.x"), (125, "tower.point.y"),
    (126, "tower.tier.top"), (127, "tower.tier.middle"), (128, "tower.tier.bottom"), (129, "tower.pops"),
    (140, "projectile.id"), (141, "projectile.owner"), (142, "projectile.x"), (143, "projectile.y"),
    (144, "projectile.velocity.x"), (145, "projectile.velocity.y"), (146, "projectile.damage"), (147, "projectile.pierce"),
    (148, "projectile.remaining"),
];
pub fn field_id(name: &str) -> Option<u32> { FIELDS.iter().find(|f| f.1 == name).map(|f| f.0) }
pub(crate) fn field_kind(field: u32) -> Option<u8> {
    Some(match field { 10..=17 | 101..=112 => BLOON, 120..=129 | 191 => TOWER, 140..=148 => PROJECTILE, _ => return None })
}
/// `tower.target`'s numbers, and their names in api 1's `entity_patch`.
pub fn target_label(v: f64) -> &'static str { ["First", "Last", "Close", "Strong", "Point"][(v as usize).min(4)] }
const TARGETS: [crate::game::TargetMode; 5] = {
    use crate::game::TargetMode::*;
    [First, Last, Close, Strong, Point]
};

/// A bloon's field (by index), for `get` and the `num` of a hook about that bloon.
pub fn bloon_field(g: &Game, i: usize, field: u32) -> Option<f64> {
    let b = &g.bloons[i];
    let d = &g.defs[b.kind];
    Some(match field {
        10 => b.id as f64, 11 => b.layer as f64, 12 => b.hp as f64, 13 => b.pos[0] as f64, 14 => b.pos[1] as f64,
        15 => b.dist as f64, 16 => b.path as f64, 17 => d.is_moab as u8 as f64,
        101 => b.mod_hold.is_some() as u8 as f64, 102 => b.camo(d) as u8 as f64,
        103 => d.tags.iter().any(|t| t == "Fortified") as u8 as f64, 104 => d.grow.is_some() as u8 as f64,
        105 => make(BLOON, b.id) as f64,
        // The bits native immunity checks (`Bloon::properties`: the model's, plus frozen, less
        // what RemoveBloonProperty took off), with `query`'s camo / fortified / regrow / MOAB.
        106..=112 => {
            let bits = bloon_bits_of(b, d);
            match field { 106 => bits as f64, 110 => (bits & 6 == 6) as u8 as f64, _ => (bits & [LEAD, BLACK, WHITE, 0, PURPLE, FROZEN][(field - 107) as usize] != 0) as u8 as f64 }
        }
        _ => return None,
    })
}
pub(crate) fn tower_field(g: &Game, i: usize, field: u32) -> Option<f64> {
    let t = &g.towers[i];
    Some(match field {
        120 => t.id as f64, 121 => t.pos[0] as f64, 122 => t.pos[1] as f64,
        123 => TARGETS.iter().position(|m| *m == t.target).map_or(-1.0, |i| i as f64),
        124 => t.point.map_or(t.pos[0], |p| p[0]) as f64, 125 => t.point.map_or(t.pos[1], |p| p[1]) as f64,
        126..=128 => t.tiers[(field - 126) as usize] as f64, 129 => t.pops as f64,
        191 => g.mod_tower_player(t.id) as f64,
        _ => return None,
    })
}
pub(crate) fn projectile_field(g: &Game, i: usize, field: u32) -> Option<f64> {
    let p = &g.projectiles[i];
    Some(match field {
        140 => p.uid as f64, 141 => p.owner as f64, 142 => p.pos[0] as f64, 143 => p.pos[1] as f64,
        144 => p.vel[0] as f64, 145 => p.vel[1] as f64, 146 => p.spec.damage as f64, 147 => p.pierce as f64,
        148 => p.frames_left as f64 / 60.0,
        _ => return None,
    })
}
/// Whether `value` may be written to `field` (checked when queued; the entity at apply time).
pub(crate) fn settable(field: u32, v: f64) -> bool {
    let int = v.fract() == 0.0;
    v.is_finite() && match field {
        12 => int && (1.0..=1e9).contains(&v),
        13 | 14 => v.abs() <= 2000.0,
        15 => (0.0..=1e6).contains(&v),
        16 => int && (0.0..=255.0).contains(&v),
        101 => v == 0.0 || v == 1.0,
        // Camo can be removed (as RemoveBloonModifiers does), not added.
        102 => v == 0.0,
        123 => int && (0.0..TARGETS.len() as f64).contains(&v),
        124 | 125 => v.abs() <= 1000.0,
        144 | 145 => v.abs() <= 1e5,
        146 | 147 => (0.0..=1e9).contains(&v),
        148 => (0.0..=3600.0).contains(&v),
        _ => false,
    }
}

/// Where a live entity is. Bloons with no health left are gone (a pass can leave them in the
/// list until it ends): a script never sees a dead bloon.
fn find(g: &Game, kind: u8, id: u64, call: &mut Call) -> Option<usize> {
    call.charge(1);
    match kind {
        BLOON => g.mod_bloon_index(id).filter(|&i| g.bloons[i].hp > 0),
        TOWER => g.towers.iter().position(|t| t.id == id),
        _ => {
            let i = g.projectiles.iter().position(|p| p.uid == id);
            // (A scan: it costs by how far it went.)
            call.charge(i.unwrap_or(g.projectiles.len()) as u64 / 32);
            i
        }
    }
}
/// Whether `r` names a projectile these spawns will make (`mod_spawn`).
pub fn pending_spawn(spawns: &[crate::mod_spawn::Spawn], r: i64) -> bool {
    matches!(split(r), Some((PROJECTILE, id)) if spawns.iter().any(|s| s.uid == id))
}
/// `find`, or for a projectile this call spawned (made after its dispatch) `Some(None)`.
fn find_or_spawned(g: &Game, kind: u8, id: u64, call: &mut Call) -> Option<Option<usize>> {
    match find(g, kind, id, call) {
        Some(i) => Some(Some(i)),
        None if kind == PROJECTILE && call.spawns.iter().any(|s| s.uid == id) => Some(None),
        None => None,
    }
}
fn slots(g: &Game, kind: u8, i: usize) -> &ModSlots {
    match kind { BLOON => &g.bloons[i].mod_data, TOWER => &g.towers[i].mod_data, _ => &g.projectiles[i].mod_data }
}

pub struct Api<'a> { pub g: &'a Game, pub call: &'a RefCell<Call> }
impl Api<'_> {
    pub fn api(&self) -> u32 { self.call.borrow().api }
    /// Host work done since the last call of this, in Wasm fuel.
    pub fn take_fuel(&self) -> u64 { std::mem::take(&mut self.call.borrow_mut().cost) * UNIT_FUEL }
    pub fn get(&self, r: i64, field: u32) -> Option<f64> {
        let (kind, id) = split(r)?;
        if field_kind(field) != Some(kind) { return None; }
        let mut call = self.call.borrow_mut();
        let Some(i) = find_or_spawned(self.g, kind, id, &mut call)? else {
            // (Spawned by this call, not made yet: what is fixed already.)
            let s = call.spawns.iter().find(|s| s.uid == id)?;
            return match field { 140 => Some(s.uid as f64), 141 => Some(s.owner as f64), 142 => Some(s.at[0] as f64), 143 => Some(s.at[1] as f64), _ => None };
        };
        match kind { BLOON => bloon_field(self.g, i, field), TOWER => tower_field(self.g, i, field), _ => projectile_field(self.g, i, field) }
    }
    /// SPIKE: `mod_schema::bloon_rows`, charged to the call.
    pub fn rows(&self, fields: &[u32], cap: usize) -> Option<(usize, Vec<u8>)> {
        let (n, out, units) = crate::mod_schema::bloon_rows(self.g, fields, cap)?;
        self.call.borrow_mut().charge(units);
        Some((n, out))
    }
    pub fn set(&self, r: i64, field: u32, value: f64, layer: u64) -> u32 {
        let Some((kind, id)) = split(r) else { return GONE };
        if field_kind(field) != Some(kind) || !settable(field, value) || layer != 0 && kind != BLOON { return INVALID; }
        let mut call = self.call.borrow_mut();
        match find_or_spawned(self.g, kind, id, &mut call) {
            Some(Some(i)) if kind != BLOON || layer == 0 || self.g.bloons[i].layer == layer => {}
            // (A projectile this call spawned: the write lands after it is made.)
            Some(None) => {}
            _ => return GONE,
        }
        call.writes.push(Write::Set { r, field, value, layer });
        OK
    }
    /// This script's slot on `r` as the call sees it, or None if `r` is gone.
    fn slot(&self, r: i64, call: &mut Call) -> Option<Slot> {
        let owner = call.owner.clone();
        self.slot_of(r, &owner, call)
    }
    /// `owner`'s slot on `r` as the call sees it (its script's, or its mod's statuses).
    fn slot_of(&self, r: i64, owner: &str, call: &mut Call) -> Option<Slot> {
        let (kind, id) = split(r)?;
        let i = find_or_spawned(self.g, kind, id, call)?;
        if let Some((_, s)) = call.pending.iter().find(|(p, s)| *p == r && s.owner == owner) { return Some(s.clone()); }
        Some(i.and_then(|i| slots(self.g, kind, i).as_deref().and_then(|v| v.iter().find(|s| s.owner == owner)).cloned())
            .unwrap_or_else(|| Slot { owner: owner.to_string(), ..Default::default() }))
    }
    fn keep(call: &mut Call, r: i64, slot: Slot) {
        match call.pending.iter_mut().find(|(p, s)| *p == r && s.owner == slot.owner) { Some(p) => p.1 = slot, None => call.pending.push((r, slot)) }
    }
    pub fn data(&self, r: i64) -> Option<Vec<u8>> { self.slot(r, &mut self.call.borrow_mut()).map(|s| s.data) }
    pub fn set_data(&self, r: i64, bytes: &[u8]) -> u32 {
        if bytes.len() > DATA_BYTES { return INVALID; }
        let mut call = self.call.borrow_mut();
        let Some(mut slot) = self.slot(r, &mut call) else { return GONE };
        slot.data = bytes.to_vec();
        Self::keep(&mut call, r, slot);
        OK
    }
    /// Fires `ticks` steps from now (at that step's boundary); 0 cancels.
    pub fn timer(&self, r: i64, name: &str, ticks: i64) -> u32 {
        if name.is_empty() || name.len() > TIMER_NAME || !(0..=MAX_TICKS).contains(&ticks) { return INVALID; }
        let mut call = self.call.borrow_mut();
        let Some(mut slot) = self.slot(r, &mut call) else { return GONE };
        let due = self.g.sim_elapsed + ticks as u64;
        match slot.timers.binary_search_by(|t| t.0.as_str().cmp(name)) {
            Ok(i) if ticks == 0 => { slot.timers.remove(i); }
            Ok(i) => slot.timers[i].1 = due,
            Err(_) if ticks == 0 => {}
            Err(_) if slot.timers.len() >= TIMERS => return INVALID,
            Err(i) => slot.timers.insert(i, (name.to_owned(), due)),
        }
        if ticks > 0 { call.due = call.due.min(due); }
        Self::keep(&mut call, r, slot);
        OK
    }
    pub fn damage(&self, r: i64, amount: i64, tag: &str, credit: i64, layer: u64) -> u32 {
        let Some((kind, id)) = split(r) else { return GONE };
        let credit = match split(credit) { Some((TOWER, t)) => t, _ if credit == 0 => 0, _ => return INVALID };
        if kind != BLOON || !(0..=1_000_000_000).contains(&amount) || tag.len() > 64 { return INVALID; }
        let mut call = self.call.borrow_mut();
        match find(self.g, kind, id, &mut call) {
            Some(i) if layer == 0 || self.g.bloons[i].layer == layer => {}
            _ => return GONE,
        }
        call.writes.push(Write::Damage { id, amount: amount as i32, tag: tag.to_owned(), credit, layer });
        OK
    }
    /// Spawns this mod's projectile template `name` at `(x, y)`,
    /// facing `dir` radians, credited to tower `owner` (a reference) or no one (0). Made right
    /// after this hook's dispatch with the uid the reference names (see `mod_spawn`). 0 when
    /// refused: a hit hook, an unknown template, a bad position or owner, or the caps
    /// (`mod_spawn::MAX_LIVE`, `MAX_PER_STEP`).
    pub fn spawn_projectile(&self, name: &str, x: f64, y: f64, dir: f64, owner: i64) -> i64 {
        use crate::mod_spawn as s;
        let mut call = self.call.borrow_mut();
        call.charge(1);
        let Some(room) = call.spawn else { return 0 };
        if call.spawns.len() >= room.left as usize || ![x, y, dir].iter().all(|v| v.is_finite()) || x.abs() > s::MAX_COORD || y.abs() > s::MAX_COORD || dir.abs() > 1e6 { return 0; }
        // (Only this mod's own templates: `name` or `<its id>:name`.)
        let own = crate::mod_status::mod_of(&call.owner);
        let key = match name.split_once(':') { Some((m, _)) if m != own => return 0, Some(_) => name.to_owned(), None => format!("{own}:{name}") };
        if key.len() > 160 || !self.g.mod_projectiles.contains_key(&key) { return 0; }
        let owner = match split(owner) {
            Some((TOWER, t)) if find(self.g, TOWER, t, &mut call).is_some() => t,
            _ if owner == 0 => 0,
            _ => return 0,
        };
        let uid = room.base + call.spawns.len() as u64 + 1;
        call.spawns.push(s::Spawn { key, at: [x as f32, y as f32], dir: dir as f32, owner, uid });
        make(PROJECTILE, uid)
    }
    /// The references `spec` matches (see `mods/README.md`), or None if it is malformed.
    pub fn query(&self, spec: &Value) -> Option<Vec<i64>> {
        let mut q = Query::parse(spec)?;
        if let Some(key) = q.status.as_deref().map(|name| self.status_key(name, false)) {
            let key = key?;
            if self.g.mod_statuses[key as usize].bloon() != (q.kind == BLOON) { return None; }
            q.status_key = Some(key);
        }
        Some(q.run(self.g, &mut self.call.borrow_mut()))
    }

    /// A status's key: `name` is this mod's, or `mod:name` another's (readable only, unless `own`).
    fn status_key(&self, name: &str, own: bool) -> Option<u16> {
        let call = self.call.borrow();
        let mine = crate::mod_status::mod_of(&call.owner);
        let (owner, id) = name.split_once(':').unwrap_or((mine, name));
        if own && owner != mine { return None; }
        self.g.mod_statuses.iter().position(|d| d.owner == owner && d.id == id).map(|k| k as u16)
    }
    /// `apply(ref, id, stacks, duration, source)`: `duration` seconds (0: the declared one),
    /// `source` a tower reference or 0. Immediate. See `mod_status::Reapply`.
    pub fn apply(&self, r: i64, name: &str, stacks: i64, secs: f64, source: i64) -> u32 {
        use crate::mod_status as st;
        let Some(key) = self.status_key(name, true) else { return INVALID };
        let d = &self.g.mod_statuses[key as usize];
        let credit = match split(source) { Some((TOWER, t)) => t, _ if source == 0 => 0, _ => return INVALID };
        if !(1..=st::MAX_STACKS as i64).contains(&stacks) || !secs.is_finite() || !(0.0..=3600.0).contains(&secs) { return INVALID; }
        let Some((kind, id)) = split(r) else { return GONE };
        if kind != if d.bloon() { BLOON } else { TOWER } { return INVALID; }
        let mut call = self.call.borrow_mut();
        let Some(i) = find(self.g, kind, id, &mut call) else { return GONE };
        // (Immunity and inheritance; the modifiers are set for the stacks it ends up with.)
        let fx = d.fx();
        if kind == BLOON && fx.immune & bloon_bits(self.g, i) != 0 { return st::IMMUNE; }
        let Some(mut slot) = self.slot_of(r, &d.owner, &mut call) else { return GONE };
        let now = self.g.sim_elapsed;
        let end = now + st::steps(if secs > 0.0 { secs } else { d.duration });
        let stacks = (stacks as u32).min(d.max_stacks);
        match slot.statuses.binary_search_by_key(&key, |s| s.key) {
            Ok(k) => {
                let s = &mut slot.statuses[k];
                match d.reapply {
                    st::Reapply::Ignore => return OK,
                    st::Reapply::Refresh => { s.stacks = s.stacks.max(stacks); s.end = end; }
                    st::Reapply::AddRefresh => { s.stacks = s.stacks.saturating_add(stacks).min(d.max_stacks); s.end = end; }
                    st::Reapply::Longest => { s.stacks = s.stacks.max(stacks); s.end = s.end.max(end); }
                }
                s.fx = d.fx_for(s.stacks);
                // (The tick keeps its phase: a status reapplied often still ticks.)
                if s.credit != credit { s.credit = credit; s.src = 0; }
                call.status_due = call.status_due.min(s.due());
            }
            Err(_) if slot.statuses.len() >= st::PER_ENTITY => return st::FULL,
            Err(k) => {
                let tick = if d.tick > 0.0 { now + st::steps(d.tick) } else { u64::MAX };
                let s = st::Status { key, stacks, end, tick, credit, src: 0, fx: d.fx_for(stacks) };
                call.status_due = call.status_due.min(s.due());
                slot.statuses.insert(k, s);
            }
        }
        Self::keep(&mut call, r, slot);
        OK
    }
    /// `remove(ref, id)`: immediate; its `on_status_end` (reason "removed") comes at the next
    /// step boundary.
    pub fn remove(&self, r: i64, name: &str) -> u32 {
        let Some(key) = self.status_key(name, true) else { return INVALID };
        let owner = self.g.mod_statuses[key as usize].owner.clone();
        let mut call = self.call.borrow_mut();
        let Some(mut slot) = self.slot_of(r, &owner, &mut call) else { return GONE };
        if let Ok(k) = slot.statuses.binary_search_by_key(&key, |s| s.key) {
            let s = slot.statuses.remove(k);
            call.ended.push(crate::mod_status::Ended { at: self.g.sim_elapsed, r, key, stacks: s.stacks, credit: s.credit, src: s.src });
            Self::keep(&mut call, r, slot);
        }
        OK
    }
    /// `status(ref, id)`: (stacks, seconds left, source tower reference), None if `r` is gone or
    /// hasn't it (or the id is unknown).
    pub fn status(&self, r: i64, name: &str) -> Option<(u32, f64, i64)> {
        let key = self.status_key(name, false)?;
        let owner = self.g.mod_statuses[key as usize].owner.clone();
        let mut call = self.call.borrow_mut();
        let slot = self.slot_of(r, &owner, &mut call)?;
        let s = slot.statuses.iter().find(|s| s.key == key)?;
        Some((s.stacks, s.end.saturating_sub(self.g.sim_elapsed) as f64 / crate::game::FPS as f64, make(TOWER, s.credit)))
    }

    /// `show(ref, look)`: this mod's look on an entity (replacing its last), drawn after the hook
    /// returns; a projectile takes only `tint` and `seconds`. Presentation only (`mod_visual`): the
    /// result says only whether `r` is there and the look well formed.
    pub fn show(&self, r: i64, spec: &Value) -> u32 {
        let owner = crate::mod_status::mod_of(&self.call.borrow().owner).to_owned();
        let Some((look, secs)) = crate::mod_visual::Look::parse(spec, &owner, &self.g.mod_icons) else { return INVALID };
        if split(r).is_some_and(|(k, _)| k == PROJECTILE) && (look.icon.is_some() || look.bar.is_some() || look.color.is_some() || look.effect.is_some() || look.slot.is_some()) { return INVALID; }
        let until = if secs > 0.0 { self.g.sim_elapsed + crate::mod_status::steps(secs) } else { u64::MAX };
        self.visual(r, || crate::mod_visual::Op::Show(r, owner, Some((look, until))))
    }
    /// `hide(ref)`: removes this mod's `show` (statuses' visuals stay).
    pub fn hide(&self, r: i64) -> u32 {
        let owner = crate::mod_status::mod_of(&self.call.borrow().owner).to_owned();
        self.visual(r, || crate::mod_visual::Op::Show(r, owner, None))
    }
    /// `shader_id(name)`: this mod's data texture (0-3) or uniform (16-23); u32::MAX if not
    /// declared (`mod_shaders`). Presentation only, like every `shader_*` call: the result depends
    /// only on the manifest, the arguments and this call's own byte count.
    pub fn shader_id(&self, name: &str) -> u32 {
        let mut call = self.call.borrow_mut();
        call.charge(1);
        let owner = crate::mod_status::mod_of(&call.owner).to_owned();
        crate::mod_shaders::id_of(&self.g.mod_shaders, &owner, name)
    }
    /// `shader_write(id, offset, bytes)`: one unit per 10 bytes (1 Wasm fuel a byte).
    pub fn shader_write(&self, id: u32, offset: u32, bytes: &[u8]) -> u32 {
        let mut call = self.call.borrow_mut();
        call.charge(1 + bytes.len() as u64 / 10);
        let owner = crate::mod_status::mod_of(&call.owner).to_owned();
        let mut used = call.shader_bytes;
        let r = crate::mod_shaders::write(&self.g.mod_shaders, &self.g.mod_shader_data, &owner, id, offset, bytes, &mut used);
        call.shader_bytes = used;
        r
    }
    pub fn shader_dirty(&self, id: u32, first: u32, count: u32) -> u32 {
        let mut call = self.call.borrow_mut();
        call.charge(1);
        let owner = crate::mod_status::mod_of(&call.owner).to_owned();
        crate::mod_shaders::dirty(&self.g.mod_shaders, &self.g.mod_shader_data, &owner, id, first, count)
    }
    pub fn shader_uniform(&self, id: u32, v: [f32; 4]) -> u32 {
        let mut call = self.call.borrow_mut();
        call.charge(1);
        let owner = crate::mod_status::mod_of(&call.owner).to_owned();
        crate::mod_shaders::uniform(&self.g.mod_shaders, &self.g.mod_shader_data, &owner, id, v)
    }

    /// `float_text(ref, text, colour)`: rises from where the entity (a projectile too) is now.
    pub fn float_text(&self, r: i64, text: &str, color: [u8; 3]) -> u32 {
        let Some(text) = crate::mod_visual::Text::clean(text) else { return INVALID };
        let Some((kind, id)) = split(r) else { return GONE };
        let mut call = self.call.borrow_mut();
        let Some(i) = find_or_spawned(self.g, kind, id, &mut call) else { return GONE };
        let (pos, height) = match (kind, i) {
            (BLOON, Some(i)) => { let b = &self.g.bloons[i]; (b.pos, if self.g.defs[b.kind].model.is_some() { 120.0 } else { 20.0 }) }
            (TOWER, Some(i)) => (self.g.towers[i].pos, 12.0),
            (_, Some(i)) => (self.g.projectiles[i].pos, 12.0),
            (_, None) => (call.spawns.iter().find(|s| s.uid == id).map_or([0.0; 2], |s| s.at), 12.0),
        };
        let owner = crate::mod_status::mod_of(&call.owner).to_owned();
        Self::push_visual(&mut call, crate::mod_visual::Op::Text(crate::mod_visual::Text { at: self.g.sim_elapsed, pos, height, text, color, owner }));
        OK
    }
    fn visual(&self, r: i64, op: impl FnOnce() -> crate::mod_visual::Op) -> u32 {
        let Some((kind, id)) = split(r) else { return GONE };
        let mut call = self.call.borrow_mut();
        if find_or_spawned(self.g, kind, id, &mut call).is_none() { return GONE; }
        Self::push_visual(&mut call, op());
        OK
    }
    /// (A call keeps at most this many: the rest are not drawn.)
    fn push_visual(call: &mut Call, op: crate::mod_visual::Op) {
        if call.visuals.len() < crate::mod_visual::MAX_TEXTS * 8 { call.visuals.push(op); }
    }
}

/// A bloon's `query` bits (`has` / `lacks`, and statuses' `immune`).
pub fn bloon_bits(g: &Game, i: usize) -> u32 {
    let b = &g.bloons[i];
    bloon_bits_of(b, &g.defs[b.kind])
}
pub fn bloon_bits_of(b: &crate::game::Bloon, d: &crate::data::BloonDef) -> u32 {
    b.properties(d) | if b.camo(d) { CAMO } else { 0 } | if d.tags.iter().any(|t| t == "Fortified") { FORTIFIED } else { 0 }
        | if d.grow.is_some() { REGROW } else { 0 } | if d.is_moab { MOAB } else { 0 }
}
/// Whether an entity's slots hold status `key` (of mod `owner`).
fn has_status(slots: &ModSlots, owner: &str, key: u16) -> bool {
    slots.as_deref().into_iter().flatten().any(|s| s.owner == owner && s.statuses.iter().any(|x| x.key == key))
}

/// `query`'s bits for `has` / `lacks` and `bloon.properties`: the native BloonProperties (1 lead,
/// 2 black, 4 white, 8 purple, 16 frozen; a Zebra is black and white), then these.
pub const LEAD: u32 = 1;
pub const BLACK: u32 = 2;
pub const WHITE: u32 = 4;
pub const PURPLE: u32 = 8;
pub const FROZEN: u32 = crate::game::FROZEN;
pub const CAMO: u32 = 32;
pub const FORTIFIED: u32 = 64;
pub const REGROW: u32 = 128;
pub const MOAB: u32 = 256;
#[derive(Debug, PartialEq)]
enum Shape { All, Circle([f32; 3]), Path(u8, f32, f32) }
#[derive(Debug, PartialEq)]
struct Query { kind: u8, shape: Shape, has: u32, lacks: u32, name: Option<String>, tag: Option<String>, status: Option<String>, status_key: Option<u16>, exclude: i64, limit: usize }
impl Query {
    fn parse(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let num = |v: &Value| v.as_f64().filter(|v| v.is_finite());
        let mut q = Query { kind: 0, shape: Shape::All, has: 0, lacks: 0, name: None, tag: None, status: None, status_key: None, exclude: 0, limit: 0 };
        for (k, v) in m {
            match k.as_str() {
                "kind" => q.kind = match v.as_str()? { "bloon" => BLOON, "tower" => TOWER, "projectile" => PROJECTILE, _ => return None },
                "circle" => {
                    let a = v.as_array().filter(|a| a.len() == 3)?;
                    let c = [num(&a[0])? as f32, num(&a[1])? as f32, num(&a[2])? as f32];
                    if c[2] < 0.0 { return None; }
                    q.shape = Shape::Circle(c);
                }
                "path" => {
                    let a = v.as_array().filter(|a| a.len() == 3)?;
                    q.shape = Shape::Path(u8::try_from(a[0].as_u64()?).ok()?, num(&a[1])? as f32, num(&a[2])? as f32);
                }
                "has" => q.has = u32::try_from(v.as_u64()?).ok()?,
                "lacks" => q.lacks = u32::try_from(v.as_u64()?).ok()?,
                "name" => q.name = Some(v.as_str().filter(|s| s.len() <= 96)?.to_owned()),
                "tag" => q.tag = Some(v.as_str().filter(|s| s.len() <= 64)?.to_owned()),
                "status" => q.status = Some(v.as_str().filter(|s| !s.is_empty() && s.len() <= 98)?.to_owned()),
                "exclude" => q.exclude = v.as_i64()?,
                "limit" => q.limit = usize::try_from(v.as_u64()?).ok().filter(|n| (1..=MAX_QUERY).contains(n))?,
                _ => return None,
            }
        }
        let bloon_only = q.has != 0 || q.lacks != 0 || q.tag.is_some() || matches!(q.shape, Shape::Path(..));
        (q.kind != 0 && q.limit != 0 && (q.kind == BLOON || !bloon_only) && (q.kind != PROJECTILE || q.name.is_none() && q.status.is_none())).then_some(q)
    }
    fn run(&self, g: &Game, call: &mut Call) -> Vec<i64> {
        let exclude = split(self.exclude).filter(|e| e.0 == self.kind).map_or(0, |e| e.1);
        let owner = self.status_key.map_or("", |k| g.mod_statuses[k as usize].owner.as_str());
        let lacks_status = |slots: &ModSlots| self.status_key.is_some_and(|k| !has_status(slots, owner, k));
        let near = |p: [f32; 2]| match self.shape {
            Shape::Circle([x, y, r]) => { let (dx, dy) = (p[0] - x, p[1] - y); let d2 = dx * dx + dy * dy; (d2 <= r * r).then_some(d2) }
            _ => Some(0.0),
        };
        // (key, id, layer): nearest first, or furthest along the track for bloons without a circle.
        let mut found: Vec<(f32, u64, u64)> = Vec::new();
        match self.kind {
            BLOON => {
                call.charge(g.bloons.len() as u64);
                for (i, b) in g.bloons.iter().enumerate() {
                    if b.hp <= 0 || b.id == exclude { continue; }
                    // (The shape first: the cheapest test, and most bloons fail a circle's. The
                    // filters only skip, so their order changes neither the result nor the fuel.)
                    let key = match self.shape {
                        Shape::Circle(_) => match near(b.pos) { Some(k) => k, None => continue },
                        Shape::Path(path, from, to) => { if b.path != path || b.dist < from || b.dist > to { continue; } -b.dist }
                        Shape::All => -b.dist,
                    };
                    let d = &g.defs[b.kind];
                    if lacks_status(&b.mod_data) { continue; }
                    if self.has != 0 || self.lacks != 0 {
                        let bits = bloon_bits(g, i);
                        if bits & self.has != self.has || bits & self.lacks != 0 { continue; }
                    }
                    if self.name.as_deref().is_some_and(|n| g.mod_bloon_name(b.kind) != n) { continue; }
                    if let Some(tag) = &self.tag {
                        if !d.tags.iter().any(|t| t == tag) && !b.mod_tags.as_deref().into_iter().flatten().any(|(t, exp, _)| t == tag && *exp > g.sim_elapsed) { continue; }
                    }
                    found.push((key, b.id, b.layer));
                }
            }
            TOWER => {
                call.charge(g.towers.len() as u64);
                for t in &g.towers {
                    if t.id == exclude || self.name.as_deref().is_some_and(|n| g.tower_defs[t.def].0 != n) || lacks_status(&t.mod_data) { continue; }
                    if let Some(k) = near(t.pos) { found.push((k, t.id, 0)); }
                }
            }
            _ => {
                call.charge(g.projectiles.len() as u64);
                for p in &g.projectiles {
                    if p.uid == exclude { continue; }
                    if let Some(k) = near(p.pos) { found.push((k, p.uid, 0)); }
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        found.iter().take(self.limit).map(|f| make(self.kind, f.1)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn mod_refs_round_trip_and_reject_junk() {
        for kind in [BLOON, TOWER, PROJECTILE] {
            let r = make(kind, 12345);
            assert_eq!(split(r), Some((kind, 12345)));
            assert_eq!(r as f64 as i64, r, "exact as a float");
        }
        for bad in [0, -1, 5 << 48 | 1, 1 << 48, i64::MIN | 1 << 48 | 1] { assert_eq!(split(bad), None, "{bad}"); }
        assert_eq!(make(BLOON, 0), 0);
    }
    #[test] fn mod_slots_sort_by_mod_and_vanish_when_empty() {
        let mut s: ModSlots = None;
        store(&mut s, Slot { owner: "b".into(), data: vec![1], timers: vec![], ..Default::default() });
        store(&mut s, Slot { owner: "a".into(), data: vec![], timers: vec![("t".into(), 4)], ..Default::default() });
        assert_eq!(s.as_deref().unwrap().iter().map(|s| s.owner.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        store(&mut s, Slot { owner: "a".into(), ..Default::default() });
        store(&mut s, Slot { owner: "b".into(), ..Default::default() });
        assert_eq!(s, None);
    }
    #[test] fn mod_query_specs_are_strict() {
        let ok = Query::parse(&json!({"kind":"bloon","circle":[1,2,3],"has":32,"tag":"x","exclude":0,"limit":4})).unwrap();
        assert_eq!(ok.shape, Shape::Circle([1.0, 2.0, 3.0]));
        assert_eq!(Query::parse(&json!({"kind":"tower","status":"m:aura","limit":2})).unwrap().status.as_deref(), Some("m:aura"));
        for bad in [json!({"kind":"bloon"}), json!({"kind":"bloon","limit":0}), json!({"kind":"bloon","limit":257}),
            json!({"kind":"tower","limit":1,"has":1}), json!({"kind":"tower","limit":1,"path":[0,0,1]}),
            json!({"kind":"bloon","limit":1,"circle":[0,0,-1]}), json!({"kind":"projectile","limit":1,"status":"x"}),
            json!({"kind":"bloon","limit":1,"status":""}),
            json!({"kind":"projectile","limit":1,"name":"x"}), json!([1])] {
            assert_eq!(Query::parse(&bad), None, "{bad}");
        }
    }
}

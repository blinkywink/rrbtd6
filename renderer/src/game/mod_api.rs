//! Reusable simulation helpers for the Mod API (`mod_runtime` and `mod_entities`).
use super::*;

impl Track {
    pub fn heading_at(&self, d: f32) -> f32 {
        let len = self.length();
        let d0 = (d - 0.5).clamp(0.0, len);
        let d1 = (d + 0.5).clamp(0.0, len);
        let (a, b) = (self.pos(d0), self.pos(d1));
        if (b[0] - a[0]).abs() + (b[1] - a[1]).abs() > 1e-5 {
            libm::atan2((b[1] - a[1]) as f64, (b[0] - a[0]) as f64) as f32
        } else {
            0.0
        }
    }

    /// Closest point on the track polyline to `q`:
    /// `(distance_along_track, world_pos, heading_rad, dist_to_track)`.
    pub fn closest(&self, q: [f32; 2]) -> (f32, [f32; 2], f32, f32) {
        if self.pts.len() < 2 {
            let p = self.pts.first().copied().unwrap_or([0.0, 0.0]);
            return (0.0, p, 0.0, (q[0] - p[0]).dhypot(q[1] - p[1]));
        }
        let use_dists = self.dists.len() == self.pts.len() && self.quick.len() > 1;
        let mut best_d2 = f32::INFINITY;
        let mut best_dist = 0.0f32;
        let mut best_pos = self.pts[0];
        let mut best_head = 0.0f32;
        for i in 0..self.pts.len() - 1 {
            let (a, b) = (self.pts[i], self.pts[i + 1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 1e-9 { ((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2 } else { 0.0 }.clamp(0.0, 1.0);
            let p = [a[0] + dx * t, a[1] + dy * t];
            let d2 = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
            if d2 < best_d2 {
                best_d2 = d2;
                let (d0, d1) = if use_dists { (self.dists[i], self.dists[i + 1]) } else { (self.cum[i], self.cum[i + 1]) };
                best_dist = d0 + (d1 - d0) * t;
                best_pos = p;
                best_head = if l2 > 1e-9 { libm::atan2(dy as f64, dx as f64) as f32 } else { 0.0 };
            }
        }
        (best_dist, best_pos, best_head, best_d2.sqrt())
    }
}

impl Game {
    /// Tower `id`'s ability `index` now: (seconds of cooldown left, its full cooldown, 1 if it can be
    /// used now, uses this round).
    pub(crate) fn mod_ability(&self, id: u64, index: usize) -> Option<[f64; 4]> {
        let t = self.towers.iter().position(|t| t.id == id)?;
        let a = self.tier(t)?.abilities.get(index)?;
        let tw = &self.towers[t];
        let left = tw.ability_cd.get(&a.name).copied().unwrap_or(0.0) / FPS;
        let ready = left <= 0.0 && self.ability_ready(t, a);
        Some([left.max(0.0) as f64, a.cooldown as f64, ready as u8 as f64, tw.ability_round.get(&a.name).copied().unwrap_or(0) as f64])
    }

    /// Tower `id`'s next upgrade on `path`: its cost.
    pub(crate) fn mod_next_upgrade(&self, id: u64, path: usize) -> Option<f64> {
        let t = self.towers.iter().position(|t| t.id == id && t.sub.is_none())?;
        if path > 2 { return None; }
        self.next_upgrade(t, path).map(|(_, cost)| cost)
    }

    /// The xp hero `id` needs for `level`.
    pub(crate) fn mod_hero_level_xp(&self, id: u64, level: u8) -> Option<f64> {
        let tw = self.towers.iter().find(|t| t.id == id)?;
        self.hero_def(tw.def)?.levels.iter().find(|l| l.level == level).map(|l| l.xp as f64)
    }

    pub(crate) fn mod_track_info(&self, path: usize) -> Option<(f32, f32, f32)> {
        let tr = self.tracks.get(path)?;
        let len = tr.length();
        let (spawn, leak) = self.track_ends.get(path).copied().unwrap_or((None, None));
        Some((len, spawn.unwrap_or(0.0), leak.unwrap_or(len)))
    }

    pub(crate) fn mod_track_point_at(&self, path: usize, distance: f32) -> Option<([f32; 2], f32)> {
        let tr = self.tracks.get(path)?;
        let d = distance.clamp(0.0, tr.length());
        Some((tr.pos(d), tr.heading_at(d)))
    }

    pub(crate) fn mod_closest_track_point(&self, q: [f32; 2]) -> Option<(usize, f32, [f32; 2], f32, f32)> {
        let mut best: Option<(usize, f32, [f32; 2], f32, f32)> = None;
        for (p, tr) in self.tracks.iter().enumerate() {
            let (d, pos, head, dist_to) = tr.closest(q);
            if best.is_none_or(|b| dist_to < b.4) {
                best = Some((p, d, pos, head, dist_to));
            }
        }
        best
    }

    pub(crate) fn mod_damage_bloon_by(&mut self, id: u64, layer: Option<u64>, amount: i32, tower: Option<u64>) {
        if let Some(i) = self.bloons.iter().position(|b| b.id == id && layer.is_none_or(|l| l == b.layer)) {
            let saved = self.distribute;
            self.distribute = (true, false);
            let dt0 = self.damage_tally;
            let hit = |g: &mut Game| match tower { Some(t) => g.mod_tower_hit(t, t, crate::mod_events::MOD), None => crate::mod_events::Hit::of(0, crate::mod_events::MOD) };
            let pops = self.damage_from(hit, i, amount, &mut Vec::new());
            let dmg = self.damage_tally.saturating_sub(dt0);
            self.distribute = saved;
            if let Some(tid) = tower {
                if let Some(tw) = self.towers.iter_mut().find(|t| t.id == tid) {
                    tw.pops += pops;
                    tw.damage += dmg;
                }
            }
        }
    }

    pub(crate) fn mod_patch_bloon(&mut self, id: u64, layer: Option<u64>, f: &crate::mod_entities::Fields) {
        let Some(i) = self.bloons.iter().position(|b| b.id == id && layer.is_none_or(|l| l == b.layer)) else { return };
        if let Some(hp) = f.hp {
            self.bloons[i].hp = hp;
        }
        let mut moved_track = false;
        if f.path.is_some() || f.distance.is_some() {
            let max_p = self.tracks.len().saturating_sub(1);
            let p = (f.path.unwrap_or(self.bloons[i].path) as usize).min(max_p);
            let d = f.distance.unwrap_or(self.bloons[i].dist).clamp(0.0, self.tracks[p].length());
            let b = &mut self.bloons[i];
            b.path = p as u8;
            b.dist = d;
            b.prev_dist = d;
            b.seg_dist = d;
            b.fresh = false;
            b.unplaced = false;
            moved_track = true;
        }
        if let Some(hold) = f.hold {
            if hold {
                if self.bloons[i].mod_hold.is_none() {
                    self.bloons[i].mod_hold = Some(self.bloons[i].pos);
                }
                self.bloons[i].fresh = false;
                self.bloons[i].unplaced = false;
            } else {
                self.bloons[i].mod_hold = None;
                let (p, d, k) = (self.bloons[i].path, self.bloons[i].dist, self.bloons[i].kind);
                let pos = self.tracks[p as usize].bloon_pos(d);
                let h = self.track_height(p, d, self.base_z(k));
                let b = &mut self.bloons[i];
                b.pos = pos;
                b.prev = pos;
                b.cell_pos = pos;
                b.height = h;
            }
        }
        if let Some(pos) = f.position {
            let b = &mut self.bloons[i];
            b.pos = pos;
            b.prev = pos;
            b.cell_pos = pos;
            if b.mod_hold.is_some() {
                b.mod_hold = Some(pos);
            }
        } else if moved_track && self.bloons[i].mod_hold.is_none() {
            let (p, d, k) = (self.bloons[i].path, self.bloons[i].dist, self.bloons[i].kind);
            let pos = self.tracks[p as usize].bloon_pos(d);
            let h = self.track_height(p, d, self.base_z(k));
            let rot = if self.defs[k].rotate_to_follow_path { self.path_rot(p, d) } else { None };
            let b = &mut self.bloons[i];
            b.pos = pos;
            b.prev = pos;
            b.cell_pos = pos;
            b.height = h;
            b.jumped = self.sim_elapsed + 1;
            if let Some(r) = rot {
                b.rot = r;
            }
        }
        if let Some(slow) = &f.slow {
            let frames = slow.secs * FPS;
            let now = self.sim_elapsed;
            let seq = { self.effect_seq += 1; self.effect_seq };
            let b = &mut self.bloons[i];
            if let Some(e) = b.effects.iter_mut().find(|e| *e.id == slow.id) {
                e.kind = EffectKind::Slow { mult: slow.mult, glue: 0, bonus: 0.0, tm: None };
                e.frames_left = frames;
                e.total = frames;
            } else {
                b.effects.push(Effect { glue: 0,
                    kind: EffectKind::Slow { mult: slow.mult, glue: 0, bonus: 0.0, tm: None },
                    id: slow.id.clone().into(),
                    frames_left: frames,
                    total: frames,
                    added: now,
                    layers: u32::MAX,
                    owner: 0,
                    src: 0,
                    distribute: (true, false),
                    keep: false,
                    overlay: Default::default(),
                    seq,
                });
            }
        }
        if let Some(tag) = &f.tag_add {
            let exp = self.sim_elapsed + (tag.secs * FPS).round().max(1.0) as u64;
            let tags = self.bloons[i].mod_tags.get_or_insert_with(|| Box::new(Vec::new()));
            if let Some(slot) = tags.iter_mut().find(|(n, _, _)| n == &tag.name) {
                slot.1 = exp;
                slot.2 = tag.children;
            } else if tags.len() < MOD_TAGS_PER_BLOON {
                // (Past that a new tag is dropped: every `has_tag` reads the whole list.)
                tags.push((tag.name.clone(), exp, tag.children));
            }
        }
        if let Some(rem) = &f.tag_remove {
            if let Some(tags) = self.bloons[i].mod_tags.as_mut() {
                tags.retain(|(n, _, _)| n != rem);
                if tags.is_empty() {
                    self.bloons[i].mod_tags = None;
                }
            }
        }
    }

    pub(crate) fn mod_transform_bloon(&mut self, id: u64, layer: Option<u64>, name: &str) {
        let Some(&new_kind) = self.by_name.get(name) else { return };
        let Some(i) = self.bloons.iter().position(|b| b.id == id && layer.is_none_or(|l| l == b.layer)) else { return };
        let old_kind = self.bloons[i].kind;
        let old_max = self.defs[old_kind].max_health.max(1);
        let new_max = self.defs[new_kind].max_health.max(1);
        let new_hp = ((self.bloons[i].hp as f64) * (new_max as f64) / (old_max as f64)).round().clamp(1.0, new_max as f64) as i32;
        let p = self.bloons[i].path;
        let d = self.bloons[i].dist;
        let rot = if self.defs[new_kind].rotate_to_follow_path { self.path_rot(p, d) } else { None };
        let b = &mut self.bloons[i];
        b.kind = new_kind;
        b.hp = new_hp;
        b.lowest = b.lowest.dmin(self.defs[new_kind].layer_number);
        if let Some(r) = rot {
            b.rot = r;
        }
    }

    /// The uid the next projectile made gets, less one (`mod_spawn`).
    pub(crate) fn mod_next_uid(&self) -> u64 {
        self.next_uid
    }

    /// The `spawn_projectile`s of the dispatch that just ran, in call order (`mod_spawn`), then
    /// the slots (data, timers) their calls wrote. Each must get the uid its call returned: one
    /// projectile from one emission, right after the dispatch: by construction, as `Origin::Mod`
    /// skips `before_fire` and `emit_native` makes one per count with no early return (tested for
    /// every Power template: `mod_spawn_templates_make_one_projectile_each`). The checks below
    /// (drop the rest of the batch) only guard against a future change there.
    pub(crate) fn mod_apply_spawns(&mut self, spawns: Vec<crate::mod_spawn::Spawn>) {
        let single = Self::single_emission();
        let mut made = 0;
        for s in &spawns {
            if self.next_uid + 1 != s.uid { break; }
            let Some(proj) = self.mod_projectiles.get(&s.key).cloned() else { break };
            // (A tower credited may have been sold by a command of the same dispatch.)
            let owner = if s.owner != 0 && self.towers.iter().any(|t| t.id == s.owner) { s.owner } else { 0 };
            self.emit(&Origin::Mod, s.at, s.dir, &single, &proj, None, [0; 3], owner);
            if self.next_uid != s.uid { break; }
            let tick = self.sim_elapsed;
            self.mod_runtime.count_spawn(tick, s.uid);
            made = s.uid;
        }
        for (r, slot) in std::mem::take(&mut self.mod_runtime.spawn_slots) {
            if crate::mod_refs::split(r).is_some_and(|(_, uid)| uid <= made) { self.mod_store_slot(r, slot); }
        }
    }

    pub(crate) fn mod_spawn_fx(&mut self, pos: [f32; 2], fx: &str, scale: f32) {
        self.place_fx.push((pos, fx.to_owned(), scale));
    }

    /// The bloon with this id (`bloon_idx`), dead or not.
    pub(crate) fn mod_bloon_index(&self, id: u64) -> Option<usize> {
        bloon_idx(&self.bloons, &self.bidx, id)
    }

    /// Stores a mod's slot written during a hook (`mod_refs::Api`), right after it.
    pub(crate) fn mod_store_slot(&mut self, r: i64, mut slot: crate::mod_refs::Slot) {
        use crate::mod_refs as m;
        let Some((kind, id)) = m::split(r) else { return };
        if !slot.statuses.is_empty() {
            self.mod_status_sources(&mut slot);
        }
        let slots = match kind {
            m::BLOON => self.mod_bloon_index(id).map(|i| &mut self.bloons[i].mod_data),
            m::TOWER => self.towers.iter_mut().find(|t| t.id == id).map(|t| &mut t.mod_data),
            _ => self.projectiles.iter_mut().find(|p| p.uid == id).map(|p| &mut p.mod_data),
        };
        if let Some(slots) = slots {
            m::store(slots, slot);
        }
    }

    /// api 2's queued `set` and `damage`, in call order: each checks its entity again.
    pub(crate) fn mod_apply_writes(&mut self) {
        use crate::mod_entities::{Kind, Patch};
        use crate::mod_refs as m;
        for w in std::mem::take(&mut self.mod_runtime.writes) {
            match w {
                m::Write::Damage { id, amount, tag, credit, layer } => {
                    if self.mod_bloon_index(id).is_none_or(|i| self.bloons[i].hp <= 0) {
                        continue;
                    }
                    self.mod_damage_tag = (!tag.is_empty()).then_some(tag);
                    self.mod_damage_bloon_by(id, (layer != 0).then_some(layer), amount, (credit != 0).then_some(credit));
                    self.mod_damage_tag = None;
                }
                m::Write::Set { r, field, value, layer } => {
                    use crate::mod_schema as schema;
                    let Some((kind, id)) = m::split(r) else { continue };
                    let (i, effect) = match kind {
                        m::BLOON => {
                            let Some(i) = self.mod_bloon_index(id).filter(|&i| self.bloons[i].hp > 0 && (layer == 0 || self.bloons[i].layer == layer)) else { continue };
                            (i, schema::bloon::apply(self, i, field, value))
                        }
                        m::TOWER => {
                            let Some(i) = self.towers.iter().position(|t| t.id == id) else { continue };
                            (i, schema::tower::apply(self, i, field, value))
                        }
                        _ => {
                            let Some(i) = self.projectiles.iter().position(|p| p.uid == id) else { continue };
                            (i, schema::projectile::apply(self, i, field, value))
                        }
                    };
                    match (effect, kind) {
                        (None, _) => {}
                        (Some(schema::Apply::RemoveCamo), _) => self.mod_remove_camo(i),
                        (Some(schema::Apply::Patch(f)), m::BLOON) => self.mod_patch_bloon(id, Some(self.bloons[i].layer), &f),
                        (Some(schema::Apply::Patch(f)), m::TOWER) => Patch { kind: Kind::Towers, id, layer: None, fields: f }.apply(self),
                        (Some(schema::Apply::Patch(f)), _) => Patch { kind: Kind::Projectiles, id, layer: None, fields: f }.apply(self),
                    }
                }
            }
        }
    }

    /// Camo removed (`set(bloon, "bloon.camo", 0)`), as RemoveBloonModifiers.Collide strips it:
    /// `decamo`, which children inherit, and the model without "Camo" (not a Reanimated one's),
    /// health scaled to the new model's.
    pub(crate) fn mod_remove_camo(&mut self, i: usize) {
        self.bloons[i].decamo = true;
        let old = self.bloons[i].kind;
        if self.defs[old].tags.iter().any(|t| t == "Reanimated") {
            return;
        }
        let name = self.names[old].replace("Camo", "");
        if let Some(&k) = self.by_name.get(&name) {
            let (o, n) = (self.defs[old].max_health, self.defs[k].max_health);
            if o != n && o != 0 {
                self.bloons[i].hp = ((self.bloons[i].hp as f32 / o as f32) * n as f32) as i32;
            }
            self.bloons[i].kind = k;
        }
    }

    /// api 2's timers due by this step, one `on_timer` each to its mod: by due step, then entity
    /// (bloons, towers, projectiles; by id), then mod, then timer name. A fired timer is gone; one
    /// set while they fire is due a step later at the soonest.
    pub(crate) fn mod_fire_timers(&mut self) {
        use crate::mod_refs as m;
        let now = self.sim_elapsed;
        if self.mod_runtime.timer_due > now {
            return;
        }
        let mut due: Vec<(u64, u8, u64, String, String)> = Vec::new();
        let mut next = u64::MAX;
        let mut take = |slots: &mut m::ModSlots, kind: u8, id: u64| {
            let Some(list) = slots.as_deref() else { return };
            if !list.iter().any(|s| s.timers.iter().any(|t| t.1 <= now)) {
                next = list.iter().flat_map(|s| s.timers.iter().map(|t| t.1)).fold(next, u64::min);
                return;
            }
            let mut list = list.clone();
            for s in &mut list {
                s.timers.retain(|(name, at)| {
                    if *at <= now {
                        due.push((*at, kind, id, s.owner.clone(), name.clone()));
                    } else {
                        next = next.min(*at);
                    }
                    *at > now
                });
            }
            list.retain(|s| !s.is_empty());
            *slots = (!list.is_empty()).then(|| std::sync::Arc::new(list));
        };
        for b in self.bloons.iter_mut().filter(|b| b.hp > 0) {
            take(&mut b.mod_data, m::BLOON, b.id);
        }
        for t in &mut self.towers {
            take(&mut t.mod_data, m::TOWER, t.id);
        }
        for p in &mut self.projectiles {
            take(&mut p.mod_data, m::PROJECTILE, p.uid);
        }
        self.mod_runtime.timer_due = next;
        due.sort();
        for (_, kind, id, owner, name) in due {
            let kind_name = match kind { m::BLOON => "bloon", m::TOWER => "tower", _ => "projectile" };
            use crate::mod_events::ev;
            let payload = crate::mod_runtime::EventData::new().n(ev::REF, m::make(kind, id) as f64).n(ev::ID, id as f64).t(ev::NAME, &name)
                .rhai(self.mod_runtime.rhai_listens("on_timer"), || serde_json::json!({"ref": m::make(kind, id), "kind": kind_name, "id": id, "name": name}));
            self.mod_event_payload("on_timer", Some(&owner), payload);
        }
    }

    pub(crate) fn mod_prune_tags(&mut self) {
        if !self.mod_runtime.active() {
            return;
        }
        let now = self.sim_elapsed;
        for b in &mut self.bloons {
            if let Some(tags) = b.mod_tags.as_mut() {
                tags.retain(|(_, exp, _)| *exp > now);
                if tags.is_empty() {
                    b.mod_tags = None;
                }
            }
        }
    }
}

/// How many mod tags one bloon holds at a time (`entity_patch`'s `tag_add`).
pub(crate) const MOD_TAGS_PER_BLOON: usize = 32;

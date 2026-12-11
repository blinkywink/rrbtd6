//! Mod API 2 stage C's engine side (`crate::mod_events`): sources, hits, leaks and the end-of-step
//! lifecycle events.
use super::*;
use crate::mod_events::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

impl Game {
    /// The source of an attack `attacker` (credited to `owner`) makes now; `tiers` if the attack
    /// carries its own (a projectile's), else the tower's. A gone tower's definition is the one
    /// last seen. 0 unless an api 2 script is loaded.
    pub(crate) fn mod_source(&mut self, attacker: u64, owner: u64, tiers: Option<[u8; 3]>, cause: u8) -> u32 {
        if !self.mod_runtime.v2 { return 0; }
        self.mod_source_in_hook(attacker, owner, tiers, cause)
    }
    /// `mod_source` while a hook runs (the runtime is out of the game then; only api 2 scripts
    /// get here).
    pub(crate) fn mod_source_in_hook(&mut self, attacker: u64, owner: u64, tiers: Option<[u8; 3]>, cause: u8) -> u32 {
        let live = self.towers.iter().find(|t| t.id == attacker);
        let ev = &mut self.mod_events;
        let (def, paragon, now) = match live {
            Some(t) => (t.def as u32 + 1, t.paragon.is_some(), t.tiers),
            None => ev.last.get(&attacker).map(|&i| ev.sources[i as usize]).map_or((0, false, [0; 3]), |s| (s.def, s.paragon, s.tiers)),
        };
        let i = ev.intern(Source { attacker, tower: owner, def, tiers: tiers.unwrap_or(now), paragon, cause });
        if live.is_some() && i != 0 { ev.last.insert(attacker, i); }
        i
    }
    /// The source of a projectile being made by `owner`'s attack: the hit being dealt's when that
    /// is the same tower's (a contact child), else the attack's now with `origin`'s cause.
    pub(crate) fn mod_proj_source(&mut self, origin: &Origin, owner: u64, tiers: [u8; 3]) -> u32 {
        if !self.mod_runtime.v2 { return 0; }
        let hit = self.mod_hit.src;
        if hit != 0 && self.mod_events.sources.get(hit as usize).is_some_and(|s| s.tower == owner) { return hit; }
        let attacker = self.emit_by.filter(|&(o, _)| o == owner).map_or(owner, |(_, e)| e);
        let cause = match origin {
            Origin::Tower => ATTACK,
            Origin::Ability => ABILITY,
            Origin::Mod => MOD,
            // (Source 0, unknown, is an attack.)
            Origin::Child(_, src) => self.mod_events.sources.get(*src as usize).map_or(ATTACK, |s| s.cause),
        };
        self.mod_source(attacker, owner, Some(tiers), cause)
    }
    /// A hit from tower `attacker` (credited to `owner`) with no projectile.
    pub(crate) fn mod_tower_hit(&mut self, attacker: u64, owner: u64, cause: u8) -> Hit {
        Hit::of(self.mod_source(attacker, owner, None, cause), cause)
    }
    /// A tick of effect `eid` on bloon `i` (from `owner`): the effect's own source.
    pub(crate) fn mod_effect_hit(&mut self, i: usize, eid: &str, owner: u64, cause: u8) -> Hit {
        let src = self.bloons[i].effects.iter().find(|e| *e.id == *eid).map_or(0, |e| e.src);
        if src != 0 { Hit::of(src, cause) } else { self.mod_tower_hit(owner, owner, cause) }
    }
    /// `apply_effects` for projectile `p`'s hit: the effects get its source.
    pub(super) fn apply_effects_from(&mut self, p: usize, i: usize, spec: &Proj, owner: u64, dmg: f32, after: bool) {
        if !self.mod_runtime.v2 { return self.apply_effects(i, spec, owner, dmg, after); }
        let hit = self.mod_proj_hit(p, true);
        let saved = std::mem::replace(&mut self.mod_hit, hit);
        self.apply_effects(i, spec, owner, dmg, after);
        self.mod_hit = saved;
    }
    /// A projectile's hit: its own source, itself.
    pub(crate) fn mod_proj_hit(&self, p: usize, quiet: bool) -> Hit {
        let pr = &self.projectiles[p];
        Hit { src: pr.mod_src, cause: None, projectile: pr.uid, quiet }
    }
    /// The source of an effect being made: the hit being dealt's, else `owner`'s now.
    pub(crate) fn mod_effect_source(&mut self, owner: u64) -> u32 {
        if !self.mod_runtime.v2 { return 0; }
        if self.mod_hit.src != 0 { return self.mod_hit.src; }
        let cause = self.mod_cause;
        self.mod_source(owner, owner, None, cause)
    }
    /// `damage` as hit `hit` (built only with an api 2 script loaded).
    pub(crate) fn damage_from(&mut self, hit: impl FnOnce(&mut Game) -> Hit, i: usize, dmg: i32, out_children: &mut Vec<u64>) -> u64 {
        if !self.mod_runtime.v2 { return self.damage(i, dmg, out_children); }
        let hit = hit(self);
        let saved = std::mem::replace(&mut self.mod_hit, hit);
        let n = self.damage(i, dmg, out_children);
        self.mod_hit = saved;
        n
    }
    /// `on_hit` for a hit landing on bloon `i` (`damage` what it will take, 0 if cancelled).
    pub(crate) fn mod_on_hit(&mut self, i: usize, damage: i32, status_only: bool) {
        // (A Psi-held bloon is invulnerable.)
        if self.mod_runtime.notify & ON_HIT != 0 && !self.mod_hit.quiet && self.bloons[i].psi.is_none() {
            self.mod_intercept("on_hit", crate::mod_runtime::Payload::Hit { bloon: i, damage, status_only });
        }
    }
    /// A status-only hit (an attack's effects, no Bloon.Damage) from tower `owner`.
    pub(crate) fn mod_status_hit(&mut self, i: usize, owner: u64) {
        if self.mod_runtime.notify & ON_HIT == 0 { return; }
        let src = self.mod_source(owner, owner, None, ATTACK);
        let saved = std::mem::replace(&mut self.mod_hit, Hit { src, ..Hit::default() });
        self.mod_on_hit(i, 0, true);
        self.mod_hit = saved;
    }
    /// `before_leak`: the lives bloon `i` costs, and whether a script cancelled the leak's damage.
    pub(crate) fn mod_before_leak(&mut self, i: usize, lives: f64) -> (f64, bool) {
        let d = self.mod_intercept("before_leak", crate::mod_runtime::Payload::Leak { bloon: i, lives });
        if d.cancel { (0.0, true) } else { (d.lives.unwrap_or(lives), false) }
    }
    /// Bloon `i` leaves the list (before it does).
    pub(crate) fn mod_note_removed(&mut self, i: usize, reason: u8) {
        if self.mod_events.notes.len() >= MAX_NOTES { return; }
        let b = &self.bloons[i];
        let hit = if reason == POPPED { self.mod_hit } else { Hit::default() };
        self.mod_events.notes.push(Note { id: b.id, layer: b.layer, kind: b.kind, pos: b.pos, reason, hit, path: b.path });
    }
    /// The step's lifecycle events, dispatched in this order: bloon events as they happened (a
    /// spawn before anything else about that bloon), spawns of bloons still listed (by id),
    /// projectile spawns (by uid), projectile ends (as recorded, then by uid).
    pub(crate) fn mod_drain_events(&mut self) {
        if !self.mod_runtime.visuals.is_empty() { self.mod_visual_prune(); }
        let bits = self.mod_runtime.notify;
        let ev = &mut self.mod_events;
        let proj_mark = std::mem::replace(&mut ev.proj_mark, self.next_uid);
        let notes = std::mem::take(&mut ev.notes);
        let born = std::mem::take(&mut ev.born);
        let ends = std::mem::take(&mut self.projectiles.ends);
        // (`mod_spawn`'s live cap: the mod-spawned projectiles that ended.)
        if !self.mod_runtime.spawn_live.is_empty() {
            let live = &mut self.mod_runtime.spawn_live;
            for &(uid, _) in &ends { if let Ok(k) = live.binary_search(&uid) { live.remove(k); } }
        }
        use crate::mod_events::ev;
        use crate::mod_runtime::EventData;
        let rhai = |e: &str| self.mod_runtime.rhai_listens(e);
        let (rh_spawn, rh_layer, rh_gone, rh_pspawn, rh_pend) = (rhai("on_bloon_spawn"), rhai("on_bloon_layer"), rhai("on_bloon_gone"), rhai("on_projectile_spawn"), rhai("on_projectile_end"));
        let mut out: Vec<(&'static str, EventData)> = Vec::new();
        if bits & BLOON_EVENTS != 0 {
            let bloon_ref = |id: u64| crate::mod_refs::make(crate::mod_refs::BLOON, id);
            // Each note's next note about the same id.
            let mut next = vec![usize::MAX; notes.len()];
            let mut seen: BTreeMap<u64, usize> = BTreeMap::new();
            for (k, n) in notes.iter().enumerate().rev() {
                if let Some(j) = seen.insert(n.id, k) { next[k] = j; }
            }
            let new: BTreeSet<u64> = born.iter().copied().collect();
            let mut spawned = BTreeSet::new();
            for (k, n) in notes.iter().enumerate() {
                let name = self.mod_bloon_name(n.kind);
                if new.contains(&n.id) && spawned.insert(n.id) && bits & BLOON_SPAWN != 0 {
                    out.push(("on_bloon_spawn", EventData::new().n(ev::REF, bloon_ref(n.id) as f64).n(ev::ID, n.id as f64).n(ev::LAYER, n.layer as f64).t(ev::BLOON, name)
                        .n(ev::X, n.pos[0] as f64).n(ev::Y, n.pos[1] as f64).n(ev::PATH, n.path as f64)
                        .rhai(rh_spawn, || json!({"ref": bloon_ref(n.id), "id": n.id, "layer": n.layer, "bloon": name, "x": n.pos[0], "y": n.pos[1], "path": n.path}))));
                }
                let now = if next[k] != usize::MAX {
                    let m = &notes[next[k]];
                    Some((m.layer, m.kind, m.path))
                } else {
                    self.mod_bloon_index(n.id).filter(|&j| self.bloons[j].hp > 0).map(|j| (self.bloons[j].layer, self.bloons[j].kind, self.bloons[j].path))
                };
                match now {
                    Some((layer, kind, path)) => if bits & BLOON_LAYER != 0 {
                        out.push(("on_bloon_layer", EventData::new().n(ev::REF, bloon_ref(n.id) as f64).n(ev::ID, n.id as f64).n(ev::LAYER, layer as f64)
                            .t(ev::BLOON, self.mod_bloon_name(kind)).n(ev::PATH, path as f64)
                            .rhai(rh_layer, || json!({"ref": bloon_ref(n.id), "id": n.id, "layer": layer, "from_layer": n.layer,
                            "bloon": self.mod_bloon_name(kind), "from_bloon": name, "path": path}))));
                    },
                    None => if bits & BLOON_GONE != 0 {
                        let reason = GONE_REASONS[n.reason as usize];
                        let mut e = EventData::new().n(ev::REF, bloon_ref(n.id) as f64).n(ev::ID, n.id as f64).n(ev::LAYER, n.layer as f64).t(ev::BLOON, name)
                            .n(ev::X, n.pos[0] as f64).n(ev::Y, n.pos[1] as f64).n(ev::REASON, crate::mod_events::reason_number(reason)).t(ev::REASON_NAME, reason).n(ev::PATH, n.path as f64);
                        if n.reason == POPPED { e = e.nums(&crate::mod_events::source_nums(self, &n.hit)); }
                        out.push(("on_bloon_gone", e.rhai(rh_gone, || {
                            let source = if n.reason == POPPED { source_json(self, &n.hit) } else { Value::Null };
                            json!({"ref": bloon_ref(n.id), "id": n.id, "layer": n.layer, "bloon": name, "x": n.pos[0], "y": n.pos[1],
                                "reason": reason, "source": source, "path": n.path})
                        })));
                    },
                }
            }
            if bits & BLOON_SPAWN != 0 {
                let mut fresh: Vec<usize> = (0..self.bloons.len()).filter(|&j| new.contains(&self.bloons[j].id) && self.bloons[j].hp > 0 && !spawned.contains(&self.bloons[j].id)).collect();
                fresh.sort_by_key(|&j| self.bloons[j].id);
                for j in fresh {
                    let b = &self.bloons[j];
                    out.push(("on_bloon_spawn", EventData::new().n(ev::REF, bloon_ref(b.id) as f64).n(ev::ID, b.id as f64).n(ev::LAYER, b.layer as f64).t(ev::BLOON, self.mod_bloon_name(b.kind))
                        .n(ev::X, b.pos[0] as f64).n(ev::Y, b.pos[1] as f64).n(ev::PATH, b.path as f64)
                        .rhai(rh_spawn, || json!({"ref": bloon_ref(b.id), "id": b.id, "layer": b.layer, "bloon": self.mod_bloon_name(b.kind), "x": b.pos[0], "y": b.pos[1], "path": b.path}))));
                }
            }
        }
        if bits & (PROJ_SPAWN | PROJ_END) != 0 {
            let proj_ref = |id: u64| crate::mod_refs::make(crate::mod_refs::PROJECTILE, id);
            let mut live: Vec<(u64, usize)> = self.projectiles.iter().enumerate().map(|(i, p)| (p.uid, i)).collect();
            live.sort_unstable();
            let alive = |u: u64| live.binary_search_by_key(&u, |x| x.0).ok().map(|k| live[k].1);
            if bits & PROJ_SPAWN != 0 {
                for uid in proj_mark + 1..=self.next_uid {
                    let mut e = EventData::new().n(ev::REF, proj_ref(uid) as f64).n(ev::ID, uid as f64);
                    if let Some(i) = alive(uid) {
                        let p = &self.projectiles[i];
                        let hit = Hit { src: p.mod_src, cause: None, projectile: uid, quiet: false };
                        e = e.n(ev::X, p.pos[0] as f64).n(ev::Y, p.pos[1] as f64).nums(&crate::mod_events::source_nums(self, &hit));
                    }
                    let e = e.rhai(rh_pspawn, || {
                        let mut v = json!({"ref": proj_ref(uid), "id": uid});
                        if let Some(i) = alive(uid) {
                            let p = &self.projectiles[i];
                            v["x"] = json!(p.pos[0]);
                            v["y"] = json!(p.pos[1]);
                            v["source"] = source_json(self, &Hit { src: p.mod_src, cause: None, projectile: uid, quiet: false });
                        }
                        v
                    });
                    out.push(("on_projectile_spawn", e));
                }
            }
            let ev = &mut self.mod_events;
            if bits & PROJ_END != 0 {
                let mut ended: Vec<u64> = ev.proj_live.iter().copied().chain(proj_mark + 1..=self.next_uid).filter(|&u| alive(u).is_none()).collect();
                ended.sort_unstable();
                ended.dedup();
                let mut done = BTreeSet::new();
                for &(uid, reason) in &ends {
                    if ended.binary_search(&uid).is_ok() && done.insert(uid) {
                        let r = END_REASONS[reason as usize];
                        out.push(("on_projectile_end", EventData::new().n(ev::REF, proj_ref(uid) as f64).n(ev::ID, uid as f64).n(ev::REASON, crate::mod_events::reason_number(r)).t(ev::REASON_NAME, r)
                            .rhai(rh_pend, || json!({"ref": proj_ref(uid), "id": uid, "reason": r}))));
                    }
                }
                // (A projectile gone without a recorded `End`: none should be; tests check.)
                for uid in ended.into_iter().filter(|u| !done.contains(u)) {
                    #[cfg(test)] ev.unrecorded.push(uid);
                    let r = END_REASONS[REMOVED as usize];
                    out.push(("on_projectile_end", EventData::new().n(ev::REF, proj_ref(uid) as f64).n(ev::ID, uid as f64).n(ev::REASON, crate::mod_events::reason_number(r)).t(ev::REASON_NAME, r)
                        .rhai(rh_pend, || json!({"ref": proj_ref(uid), "id": uid, "reason": r}))));
                }
                ev.proj_live = live.iter().map(|x| x.0).collect();
            } else {
                ev.proj_live.clear();
            }
        } else {
            self.mod_events.proj_live.clear();
        }
        for (event, payload) in out {
            self.mod_event_payload(event, None, payload);
        }
    }
}

//! Mod API 2 stage D's engine side (`crate::mod_status`): ticks, ends and their events.
use super::*;
use crate::mod_refs as m;
use crate::mod_status::steps;
use serde_json::json;

/// A tick or end due now: (due step, entity kind, id, status key, 0 tick / 1 end, stacks, credit,
/// source, end reason).
type Due = (u64, u8, u64, u16, u8, u32, u64, u32, &'static str);

impl Game {
    /// The statuses due by this step, then those scripts removed, in the order due step, entity
    /// (bloons, towers; by id), mod, status, a tick before an end. A tick deals the declared damage
    /// (source cause "status", credited to the status's tower) and then `on_status_tick` goes to
    /// the status's mod; an end is `on_status_end` (expired or removed). A popped bloon's or sold
    /// tower's statuses end with it, without events.
    pub(crate) fn mod_status_step(&mut self) {
        let now = self.sim_elapsed;
        let rt = &mut self.mod_runtime;
        let scan = rt.status_due.is_some_and(|d| d <= now);
        if !scan && rt.status_ended.is_empty() {
            return;
        }
        let mut due: Vec<Due> = Vec::new();
        for e in std::mem::take(&mut rt.status_ended) {
            if let Some((kind, id)) = m::split(e.r) {
                due.push((e.at, kind, id, e.key, 1, e.stacks, e.credit, e.src, "removed"));
            }
        }
        if scan {
            let defs = &self.mod_statuses;
            let mut next = u64::MAX;
            let mut take = |slots: &mut m::ModSlots, kind: u8, id: u64| {
                let Some(list) = slots.as_deref() else { return };
                let all = || list.iter().flat_map(|s| s.statuses.iter());
                if !all().any(|x| x.due() <= now) {
                    next = all().map(|x| x.due()).fold(next, u64::min);
                    return;
                }
                let mut list = list.clone();
                for s in &mut list {
                    s.statuses.retain_mut(|x| {
                        if x.tick <= now && x.tick <= x.end {
                            due.push((x.tick, kind, id, x.key, 0, x.stacks, x.credit, x.src, ""));
                            let every = steps(defs[x.key as usize].tick);
                            x.tick += every;
                            if x.tick <= now {
                                x.tick = now + every;
                            }
                        }
                        if x.end <= now {
                            due.push((x.end, kind, id, x.key, 1, x.stacks, x.credit, x.src, "expired"));
                            return false;
                        }
                        next = next.min(x.due());
                        true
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
            self.mod_runtime.status_due = (next != u64::MAX).then_some(next);
        }
        let defs = &self.mod_statuses;
        due.sort_by(|a, b| {
            let (da, db) = (&defs[a.3 as usize], &defs[b.3 as usize]);
            (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)).then_with(|| da.owner.cmp(&db.owner)).then_with(|| da.id.cmp(&db.id)).then(a.4.cmp(&b.4))
        });
        for (_, kind, id, key, phase, stacks, credit, src, reason) in due {
            let d = &self.mod_statuses[key as usize];
            let (owner, name) = (d.owner.clone(), d.id.clone());
            let r = m::make(kind, id);
            use crate::mod_events::ev;
            let player = if credit == 0 { -1 } else { self.mod_tower_player(credit) };
            let mut data = crate::mod_runtime::EventData::new().n(ev::REF, r as f64).n(ev::ID, id as f64).t(ev::STATUS, &name).n(ev::STACKS, stacks as f64).n(ev::PLAYER, player as f64);
            let mut v = json!({"ref": r, "kind": if kind == m::BLOON { "bloon" } else { "tower" }, "id": id, "status": name, "stacks": stacks,
                "source": m::make(m::TOWER, credit), "player": player});
            if phase == 0 {
                let amount = (d.tick_damage_per_stack as u64 * stacks as u64).min(1_000_000_000) as i32;
                if kind == m::BLOON && amount > 0 {
                    v["damage"] = json!(amount);
                    data = data.n(ev::DAMAGE, amount as f64);
                    self.mod_status_damage(id, amount, credit, src, format!("{owner}:{name}"));
                }
                if self.mod_runtime.listens("on_status_tick") {
                    let data = data.rhai(self.mod_runtime.rhai_listens("on_status_tick"), || v);
                    self.mod_event_payload("on_status_tick", Some(&owner), data);
                }
            } else if self.mod_runtime.listens("on_status_end") {
                v["reason"] = json!(reason);
                let data = data.n(ev::REASON, crate::mod_events::reason_number(reason)).t(ev::REASON_NAME, reason)
                    .rhai(self.mod_runtime.rhai_listens("on_status_end"), || v);
                self.mod_event_payload("on_status_end", Some(&owner), data);
            }
        }
    }

    /// A status tick's damage to bloon `id`: as hit from its source with cause "status", its tag
    /// the status's `mod:id`, pops and damage credited to tower `credit`.
    fn mod_status_damage(&mut self, id: u64, amount: i32, credit: u64, src: u32, tag: String) {
        let Some(i) = self.mod_bloon_index(id).filter(|&i| self.bloons[i].hp > 0) else { return };
        let saved = self.distribute;
        self.distribute = (true, false);
        let dt0 = self.damage_tally;
        self.mod_damage_tag = Some(tag);
        let hit = crate::mod_events::Hit::of(src, crate::mod_events::STATUS);
        let pops = self.damage_from(|_| hit, i, amount, &mut Vec::new());
        self.mod_damage_tag = None;
        let dmg = self.damage_tally.saturating_sub(dt0);
        self.distribute = saved;
        if let Some(tw) = self.towers.iter_mut().find(|t| t.id == credit && credit != 0) {
            tw.pops += pops;
            tw.damage += dmg;
        }
    }

    /// A slot about to be stored: statuses credited to a tower get their source (cause "status").
    pub(crate) fn mod_status_sources(&mut self, slot: &mut crate::mod_refs::Slot) {
        for k in 0..slot.statuses.len() {
            let x = &slot.statuses[k];
            if x.src == 0 && x.credit != 0 {
                let credit = x.credit;
                slot.statuses[k].src = self.mod_source_in_hook(credit, credit, None, crate::mod_events::STATUS);
            }
        }
    }
}

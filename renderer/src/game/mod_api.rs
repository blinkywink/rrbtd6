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
            let pops = self.damage(i, amount, &mut Vec::new());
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
            if let Some(e) = b.effects.iter_mut().find(|e| &*e.id == slow.id) {
                e.kind = EffectKind::Slow { mult: slow.mult, glue: 0, bonus: 0.0 };
                e.frames_left = frames;
                e.total = frames;
            } else {
                b.effects.push(Effect {
                    kind: EffectKind::Slow { mult: slow.mult, glue: 0, bonus: 0.0 },
                    id: slow.id.clone().into(),
                    frames_left: frames,
                    total: frames,
                    added: now,
                    layers: u32::MAX,
                    owner: 0,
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
            } else {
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

    pub(crate) fn mod_spawn_fx(&mut self, pos: [f32; 2], fx: &str, scale: f32) {
        self.place_fx.push((pos, fx.to_owned(), scale));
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

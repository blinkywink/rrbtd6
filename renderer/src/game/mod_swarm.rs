//! Mod API 2's roaming matches: bloons that leave the track and walk to a mod's towers (`swarm`),
//! towers that move (`move_tower`), and the world past one screen.
//!
//! **Bloons.** Everything the game does with a bloon goes through its path and distance: targeting
//! looks at the track's segments near a tower, a slow scales its step along the track, a knockback
//! takes distance off. So a swarming bloon stays "on the track" for all of that: it walks where it
//! likes (`Seat::pos`), and its distance is kept at the track's nearest point to it. On a track that
//! winds back and forth over the whole screen (the mod's map has one) that point is always a few
//! units away, so towers find it as they always do. What takes distance off (wind, knockback) pushes
//! it back from the towers by as much.
//!
//! **The world.** The game plays on one screen, 300 x 232 units about (0, 0): past it bloons aren't
//! targets, the collision grid ends and planes turn round. While a swarm is on, that screen is about
//! the swarm's first tower instead (`middle`, in steps of a collision cell), and the track goes along
//! with it. Everything else keeps its real place, so nothing on the ground slides.
//!
//! With no swarm (every unmodded match) `middle` is (0, 0) and nothing here runs.
//!
//! Deterministic: f32 arithmetic and square roots only, bloons in list order, no random numbers.
use super::*;

thread_local! {
    /// The middle of the screen in play, for the bounds tests that have no `Game` at hand. Set as
    /// each step starts, from the game stepping.
    static MIDDLE: std::cell::Cell<[f32; 2]> = const { std::cell::Cell::new([0.0; 2]) };
}
#[inline]
pub fn middle() -> [f32; 2] { MIDDLE.get() }

/// `middle` moves by collision cells, so a bloon's cell stays the same cell.
const STEP: f32 = GAME_GRID_CELL;
/// How far apart the bloons' neighbour cells are; two bloons keep apart only below this.
const NEAR: f32 = 16.0;
/// Frames between two rams of the same MOAB-class bloon.
const RAM_EVERY: u64 = 45;

/// The `swarm` command's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Added to a bloon's and a tower's radius: they touch at the sum.
    pub touch: f32,
    /// Times the bloons' own speed.
    pub speed: f32,
    /// Times two bloons' radii: how far apart they keep.
    pub spacing: f32,
    /// How far a MOAB-class bloon bounces off a tower it rams.
    pub push: f32,
    /// A bloon further than this from the first tower comes back in on the other side (0: never).
    pub wrap: f32,
    /// Units a second, before slows; 0: no limit.
    pub slowest: f32,
    pub fastest: f32,
}

/// Where a swarming bloon really is.
#[derive(Clone, Copy, Debug)]
struct Seat {
    pos: [f32; 2],
    /// The track distance it was given last: less than that now, and something pushed it back.
    dist: f32,
    /// How much further it is still to be pushed.
    back: f32,
    /// Which way it faces.
    face: [f32; 2],
    /// It can't ram before this step.
    ram: u64,
}

#[derive(Clone, Debug)]
pub struct Swarm {
    pub on: bool,
    pub frozen: bool,
    pub towers: Vec<u64>,
    pub rules: Rules,
    middle: [f32; 2],
    seats: FastMap<u64, Seat>,
    /// This step's targets: middle and radius, the first tower first.
    aims: Vec<([f32; 2], f32)>,
    /// This step's bloons by cell: (cell, id, where, radius, MOAB-class).
    near: Vec<((i32, i32), u64, [f32; 2], f32, bool)>,
}
impl Default for Swarm {
    fn default() -> Self {
        Self { on: false, frozen: false, towers: Vec::new(), rules: Rules { touch: 0.0, speed: 1.0, spacing: 1.0, push: 30.0, wrap: 0.0, slowest: 0.0, fastest: 0.0 },
            middle: [0.0; 2], seats: Default::default(), aims: Vec::new(), near: Vec::new() }
    }
}
fn cell(p: [f32; 2]) -> (i32, i32) { ((p[0] / NEAR).floor() as i32, (p[1] / NEAR).floor() as i32) }
fn unit(v: [f32; 2]) -> Option<[f32; 2]> {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    (l > 1e-4).then(|| [v[0] / l, v[1] / l])
}

impl Swarm {
    pub(super) fn hash(&self, h: &mut blake3::Hasher) {
        let r = &self.rules;
        h.update(&[self.on as u8, self.frozen as u8]);
        for t in &self.towers { h.update(&t.to_le_bytes()); }
        for v in [r.touch, r.speed, r.spacing, r.push, r.wrap, r.slowest, r.fastest, self.middle[0], self.middle[1]] { h.update(&v.to_bits().to_le_bytes()); }
        let mut seats: Vec<_> = self.seats.iter().collect();
        seats.sort_unstable_by_key(|s| *s.0);
        for (id, s) in seats {
            h.update(&id.to_le_bytes());
            h.update(&s.ram.to_le_bytes());
            for v in [s.pos[0], s.pos[1], s.dist, s.back, s.face[0], s.face[1]] { h.update(&v.to_bits().to_le_bytes()); }
        }
    }
    /// The nearest target: the way there, how far, and its radius.
    fn aim(&self, from: [f32; 2]) -> Option<([f32; 2], f32, f32)> {
        let mut best: Option<([f32; 2], f32, f32)> = None;
        for &(at, radius) in &self.aims {
            let d = [at[0] - from[0], at[1] - from[1]];
            let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if best.is_none_or(|b| l < b.1) { best = Some((d, l, radius)); }
        }
        best.map(|(d, l, r)| (unit(d).unwrap_or([0.0, 1.0]), l, r))
    }
    /// Which way its neighbours push the bloon, 0 to about 1 for each that's close.
    fn crowd(&self, id: u64, at: [f32; 2], radius: f32, moab: bool) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        let c = cell(at);
        for x in c.0 - 1..=c.0 + 1 {
            let from = self.near.partition_point(|n| n.0 < (x, c.1 - 1));
            for n in self.near[from..].iter().take_while(|n| n.0 <= (x, c.1 + 1)) {
                if n.1 == id || n.4 != moab { continue; }
                let gap = ((radius + n.3) * self.rules.spacing).min(NEAR);
                let d = [at[0] - n.2[0], at[1] - n.2[1]];
                let l = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if l >= gap || gap <= 0.0 { continue; }
                // (On the same spot: each its own way, by its id.)
                let way = unit(d).unwrap_or_else(|| { let k = (id % 16) as f32 / 8.0 - 1.0; unit([k, if id % 2 == 0 { 0.6 } else { -0.6 }]).unwrap_or([1.0, 0.0]) });
                let k = 1.0 - l / gap;
                out = [out[0] + way[0] * k, out[1] + way[1] * k];
            }
        }
        out
    }
}

/// `spawn_at`'s bloon.
pub struct Sent<'a> { pub name: &'a str, pub at: [f32; 2], pub camo: bool, pub regrow: bool, pub fortified: bool }

impl Game {
    fn swarm_mut(&mut self) -> &mut Swarm { self.mod_swarm.get_or_insert_with(Default::default) }

    /// The `swarm` command. Off: the bloons go on along the track from where they are, and the
    /// screen is the map's again.
    pub(crate) fn swarm_set(&mut self, on: bool, towers: Vec<u64>, rules: Rules) {
        if !on && self.mod_swarm.is_none() { return; }
        let s = self.swarm_mut();
        (s.on, s.towers, s.rules) = (on, towers, rules);
        if !on { s.seats.clear(); }
    }
    /// The `freeze` command: nothing in the match moves, and only buttons, keys and map picks reach
    /// scripts, until it's off again.
    pub(crate) fn swarm_freeze(&mut self, on: bool) {
        if on || self.mod_swarm.is_some() { self.swarm_mut().frozen = on; }
    }
    pub(crate) fn swarm_frozen(&self) -> bool { self.mod_swarm.as_ref().is_some_and(|s| s.frozen) }

    /// As a step starts: the screen in play is about the first tower, and what this step's moves look at.
    pub(super) fn swarm_window(&mut self) {
        let Some(mut s) = self.mod_swarm.take() else { MIDDLE.set([0.0; 2]); return };
        s.aims.clear();
        if s.on {
            for id in &s.towers {
                if let Some(t) = self.towers.iter().position(|t| t.id == *id) { s.aims.push((self.towers[t].pos, self.tower_radius(t))); }
            }
        }
        let want = match s.aims.first() {
            Some(a) => [(a.0[0] / STEP).round() * STEP, (a.0[1] / STEP).round() * STEP],
            None if s.on => s.middle,
            None => [0.0; 2],
        };
        if want != s.middle {
            self.swarm_shift([want[0] - s.middle[0], want[1] - s.middle[1]]);
            s.middle = want;
        }
        MIDDLE.set(s.middle);
        s.near.clear();
        if s.on && !s.frozen {
            let (lead, wrap) = (s.aims.first().map(|a| a.0), s.rules.wrap);
            for b in &self.bloons {
                let d = &self.defs[b.kind];
                if let Some(seat) = s.seats.get_mut(&b.id) {
                    // (Left behind: in again on the other side, a little nearer.)
                    if let Some(c) = lead.filter(|_| wrap > 0.0 && b.effects.is_empty()) {
                        let v = [seat.pos[0] - c[0], seat.pos[1] - c[1]];
                        if v[0] * v[0] + v[1] * v[1] > wrap * wrap { seat.pos = [c[0] - v[0] * 0.92, c[1] - v[1] * 0.92]; }
                    }
                    s.near.push((cell(seat.pos), b.id, seat.pos, d.radius, d.is_moab));
                } else {
                    s.near.push((cell(b.pos), b.id, b.pos, d.radius, d.is_moab));
                }
            }
            s.near.sort_unstable_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            if self.sim_elapsed % 64 == 0 {
                let live: FastSet<u64> = self.bloons.iter().map(|b| b.id).collect();
                s.seats.retain(|id, _| live.contains(id));
            }
        }
        self.mod_swarm = Some(s);
    }

    /// The track, and what's worked out from it, moved with the screen.
    fn swarm_shift(&mut self, by: [f32; 2]) {
        let go = |q: &mut [f32; 2]| { q[0] += by[0]; q[1] += by[1]; };
        let track = |t: &mut Track| t.pts.iter_mut().chain(&mut t.quick).for_each(go);
        track(&mut self.track);
        self.tracks.iter_mut().for_each(track);
        self.track_segs.iter_mut().flatten().for_each(go);
        self.all_segs.iter_mut().flat_map(|s| &mut s.0).for_each(go);
        self.idle_segs.iter_mut().flat_map(|s| &mut s.1).for_each(go);
        self.spirit_segs.iter_mut().flat_map(|s| &mut s.0).for_each(go);
        go(&mut self.bounds.0);
        go(&mut self.bounds.1);
        // (Track points and spots around them that towers have picked to throw at: picked again.)
        for t in &mut self.towers {
            t.track_sets.clear();
            t.acid_pts = None;
            t.randpos.iter_mut().for_each(|r| r.1.dirty = true);
        }
    }

    /// The track's nearest point to `at`, as a distance along it.
    fn swarm_dist(&self, path: u8, at: [f32; 2]) -> f32 {
        self.tracks.get(path as usize).map_or(0.0, |t| t.closest([at[0], at[1] - 4.0]).0)
    }

    /// Bloon `i`'s move (`move_bloon_track`): Some(whether it's gone), or None while something else
    /// has hold of it. `mult`: its slows.
    pub(super) fn swarm_move(&mut self, i: usize, mult: f32, leak_voice: &mut bool) -> Option<bool> {
        if !self.mod_swarm.as_ref().is_some_and(|s| s.on && !s.aims.is_empty()) { return None; }
        let id = self.bloons[i].id;
        let b = &self.bloons[i];
        if b.held || b.gyr_sib.is_some() || b.boss_off || b.squeeze.is_some() || b.scrap.is_some() {
            self.mod_swarm.as_mut()?.seats.remove(&id);
            return None;
        }
        let d = &self.defs[b.kind];
        let s = self.mod_swarm.as_ref()?;
        let (moab, radius) = (d.is_moab, d.radius);
        let mut seat = s.seats.get(&id).copied().unwrap_or(Seat { pos: b.pos, dist: b.dist, back: 0.0, face: [0.0, 1.0], ram: 0 });
        let mut pace = b.model_speed(d, b.frozen_speed(d, b.def_speed(d))) * s.rules.speed;
        // (Standing still stays that.)
        if pace > 0.0 { pace = pace.max(s.rules.slowest); }
        if s.rules.fastest > 0.0 { pace = pace.min(s.rules.fastest); }
        let step = speed_frames(pace * mult) * self.map_speed;
        if b.dist < seat.dist - 0.01 { seat.back = (seat.back + seat.dist - b.dist).min(400.0); }
        let (way, far, reach) = s.aim(seat.pos)?;
        let wind_over;
        if seat.back > 0.0 {
            // (Wind carries it at the wind's speed; a push is over in a few frames.)
            let go = match b.wind { Some(m) => (step.abs() * m).max(1.0), None => (seat.back * 0.25).max(2.0) }.min(seat.back);
            seat.pos = [seat.pos[0] - way[0] * go, seat.pos[1] - way[1] * go];
            seat.back -= go;
            wind_over = seat.back <= 0.0;
        } else {
            let c = s.crowd(id, seat.pos, radius, moab);
            let v = [way[0] + c[0] * 1.6, way[1] + c[1] * 1.6];
            let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1.0);
            seat.pos = [seat.pos[0] + v[0] / l * step, seat.pos[1] + v[1] / l * step];
            seat.face = unit([seat.face[0] * 0.92 + v[0] / l * 0.08, seat.face[1] * 0.92 + v[1] / l * 0.08]).unwrap_or(way);
            wind_over = b.wind.is_some();
        }
        let touches = far <= radius + reach + s.rules.touch;
        let path = b.path;
        let ram = touches && moab && self.sim_elapsed >= seat.ram;
        if ram {
            seat.ram = self.sim_elapsed + RAM_EVERY;
            seat.back += s.rules.push;
        }
        let dist = self.swarm_dist(path, seat.pos);
        seat.dist = dist;
        self.mod_swarm.as_mut()?.seats.insert(id, seat);
        let b = &mut self.bloons[i];
        b.first_move = std::mem::take(&mut b.unplaced);
        b.fresh = false;
        b.wind_new = false;
        b.mult = mult;
        b.seg_dist = b.dist;
        b.dist = dist;
        b.pos = seat.pos;
        if wind_over {
            (b.wind, b.wind_seg, b.wind_model, b.wind_direct) = (None, None, None, false);
            b.wind_end = self.sim_elapsed;
        }
        if ram {
            self.swarm_ram(i, leak_voice);
        } else if touches && !moab {
            self.bloon_leaks(i, leak_voice);
            return Some(true);
        }
        Some(false)
    }

    /// A MOAB-class bloon hits a tower: it costs what `before_leak` says of its leak, and stays.
    fn swarm_ram(&mut self, i: usize, leak_voice: &mut bool) {
        if self.leak_immune > 0.0 { return; }
        let lost = self.rbe[self.bloons[i].kind] as f64;
        let (lost, cancel) = if self.mod_runtime.notify & crate::mod_events::BEFORE_LEAK != 0 { self.mod_before_leak(i, lost) } else { (lost, false) };
        if cancel { return; }
        let held = lost.min(self.shield as f64);
        self.shield -= held as f32;
        self.took_leak_damage = true;
        self.lives -= lost - held;
        *leak_voice = true;
        if lost > held {
            self.vigilante_lives_lost();
            self.lives_lost_abilities();
        }
    }

    /// The bloon just made is child `n` of `of` from a pop at `at`: beside it, not at its track spot.
    pub(super) fn swarm_child(&mut self, at: [f32; 2], n: usize, of: usize) {
        if !self.mod_swarm.as_ref().is_some_and(|s| s.on) { return; }
        let Some(b) = self.bloons.last() else { return };
        let (id, path, r) = (b.id, b.path, self.defs[b.kind].radius);
        const ROUND: [[f32; 2]; 8] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [0.7, 0.7], [-0.7, -0.7], [0.7, -0.7], [-0.7, 0.7]];
        let off = if of > 1 { ROUND[(n + at[0].to_bits() as usize) % 8].map(|v| v * r * (0.6 + 0.5 * (n / 8) as f32)) } else { [0.0; 2] };
        let pos = [at[0] + off[0], at[1] + off[1]];
        let dist = self.swarm_dist(path, pos);
        // (The first child is the same bloon: how far it's still to go back, and when it may ram.)
        let mut seat = Seat { pos, dist, back: 0.0, face: [0.0, 1.0], ram: 0 };
        if n == 0 && let Some(old) = self.mod_swarm.as_ref().and_then(|s| s.seats.get(&id)) { (seat.back, seat.face, seat.ram) = (old.back, old.face, old.ram); }
        if let Some(s) = self.mod_swarm.as_mut() { s.seats.insert(id, seat); }
        if let Some(b) = self.bloons.last_mut() {
            (b.pos, b.prev, b.cell_pos) = (pos, pos, pos);
            (b.dist, b.seg_dist, b.prev_dist) = (dist, dist, dist);
        }
    }

    /// The `spawn_at` command: a bloon at a map point, now.
    pub(crate) fn swarm_spawn(&mut self, b: &Sent) -> bool {
        // (As the sandbox's menu: the closest variant there is, and a DDT is always camo.)
        let camo = b.camo || b.name == "Ddt";
        let mut tries = Vec::new();
        for (r, f, c) in [(b.regrow, b.fortified, camo), (false, b.fortified, camo), (b.regrow, false, camo), (b.regrow, b.fortified, false),
            (false, false, camo), (false, b.fortified, false), (b.regrow, false, false), (false, false, false)] {
            tries.push(format!("{}{}{}{}", b.name, if r { "Regrow" } else { "" }, if f { "Fortified" } else { "" }, if c { "Camo" } else { "" }));
        }
        let Some(&kind) = tries.iter().find_map(|n| self.by_name.get(n)) else { return false };
        let path = self.spawn_tracks.first().copied().unwrap_or(0) as u8;
        let dist = self.swarm_dist(path, b.at);
        let id = self.spawn_on_unheld(kind, dist, path);
        let height = self.base_z(kind);
        if let Some(new) = self.bloons.last_mut().filter(|n| n.id == id) {
            (new.pos, new.prev, new.cell_pos) = (b.at, b.at, b.at);
            (new.seg_dist, new.prev_dist) = (dist, dist);
            new.height = height;
            // (As a boss: the round ends without it.)
            new.spawn_round = u32::MAX;
        }
        if let Some(s) = self.mod_swarm.as_mut().filter(|s| s.on) {
            s.seats.insert(id, Seat { pos: b.at, dist, back: 0.0, face: [0.0, 1.0], ram: 0 });
        }
        true
    }

    /// The `summon` command: a tower put down for nothing, wherever that is.
    pub(crate) fn swarm_summon(&mut self, def: usize, at: [f32; 2]) -> bool {
        let cash = self.cash;
        self.cash = self.cash.max(0.0) + self.place_cost(def, at);
        let placed = self.place_at(def, at, false);
        self.cash = cash;
        placed
    }

    /// `on_tower_placed` for the tower just put down.
    pub(crate) fn mod_note_placed(&mut self, id: u64) {
        if !self.mod_runtime.listens("on_tower_placed") { return; }
        let Some(i) = self.towers.iter().position(|t| t.id == id) else { return };
        let rhai = self.mod_runtime.rhai_listens("on_tower_placed");
        let event = crate::mod_events::tower_top(self, i, crate::mod_runtime::EventData::new()).rhai(rhai, || crate::mod_entities::tower(self, i));
        self.mod_event_payload("on_tower_placed", None, event);
    }

    /// The `move_tower` command.
    pub(crate) fn swarm_move_tower(&mut self, id: u64, to: [f32; 2], face: bool) {
        let Some(t) = self.towers.iter_mut().find(|t| t.id == id && t.sub.is_none() && !t.redeploying) else { return };
        let by = [to[0] - t.pos[0], to[1] - t.pos[1]];
        t.pos = to;
        if face && t.attack_t > 0.5 && by[0] * by[0] + by[1] * by[1] > 1e-6 { t.angle = by[1].datan2(by[0]); }
        (t.area_on, t.deck) = (None, None);
        // (A spot it was told to aim at, or fly between, comes along.)
        for q in t.point.iter_mut().chain(&mut t.patrol) { q[0] += by[0]; q[1] += by[1]; }
    }

    /// The `use_abilities` command.
    pub(crate) fn mod_use_abilities(&mut self, id: u64) {
        let Some(t) = self.towers.iter().position(|t| t.id == id && t.sub.is_none()) else { return };
        let names: Vec<String> = self.tier(t).map(|x| x.abilities.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
        for name in names {
            if self.ability_targets_tower(&name) || self.ability_targets_point(&name) || self.ability_is_redeploy(&name) { continue; }
            // (One of them may have taken the tower away.)
            let Some(t) = self.towers.iter().position(|t| t.id == id) else { return };
            self.ability_on_tower_plain(t, &name);
        }
    }

    /// For drawing: where the camera looks while a swarm is on.
    pub fn swarm_view(&self) -> Option<[f32; 2]> {
        let s = self.mod_swarm.as_ref().filter(|s| s.on)?;
        s.towers.iter().find_map(|id| self.towers.iter().find(|t| t.id == *id)).map(|t| t.pos).or(Some(s.middle))
    }
    /// For drawing, and MOABs' collision circles: which way a swarming bloon faces.
    pub fn swarm_face(&self, id: u64) -> Option<[f32; 2]> {
        self.mod_swarm.as_ref()?.seats.get(&id).map(|s| s.face)
    }
}

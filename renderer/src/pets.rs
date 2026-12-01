//! Trophy Store pets: the pet a tower shows (TowerPet items) and how it moves around it, the game's
//! Wander behaviour (Assets.Scripts.Simulation.Towers.Pets.Wander) step for step. docs/dev/PETS.md
//! has the decoded code; this file names each piece's source.
//!
//! Positions are in the game's ground frame (x, z = -sim y). Reflecting y flips every angle and
//! cross product the same way, so distances, disc sampling and polygon clipping come out the same.
use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

/// Wander.WanderState.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    None,
    Idle,
    FindTarget,
    Movement,
}

/// WanderModel.
#[derive(Clone, Debug, PartialEq)]
pub struct Wander {
    pub stay_in_area: bool,
    pub speed: f32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub idle_min: f32,
    pub idle_max: f32,
    /// motionCurve keys (time, value, inSlope, outSlope).
    pub curve: Vec<[f32; 4]>,
    pub start_at_tower: bool,
}

/// One enabled pet: its display (models/pets/<name>), Wander, and the place / sell effects
/// (effects/<name>).
#[derive(Clone, Debug, PartialEq)]
pub struct PetDef {
    pub display: String,
    pub flying: bool,
    pub wander: Wander,
    pub place_fx: Option<String>,
    pub sell_fx: Option<String>,
    /// PetCreateSoundOnPlace: (sound, delay in seconds).
    pub place_sound: Option<(String, f32)>,
    /// PetCreateSoundOnIdle: sound1..4 and the idleMin..idleMax frames between them.
    pub idle_sounds: [Option<String>; 4],
    pub idle_frames: (i32, i32),
}

/// A pet's Wander state, as the game keeps it.
#[derive(Clone, Debug)]
pub struct Pet {
    pub pos: [f32; 2],
    /// Degrees, in the ground frame (atan2 of z, x).
    pub rotation: f32,
    pub state: State,
    elapsed: i32,
    total_movement: i32,
    total_rotation: i32,
    start: [f32; 2],
    target: [f32; 2],
    start_rotation: f32,
    target_rotation: f32,
    leave_idle_in: i32,
    /// Frames since it was placed (its drop-in animation) and since it last started walking.
    pub age: u32,
    pub walk_age: u32,
    /// Its PetCreateEffectOnSell effect, played where it is when its tower goes.
    pub sell_fx: Option<String>,
    /// PetCreateSoundOnIdle: frames waited and to wait; the place sound's frames to go.
    idle_frame: i32,
    idle_delay: i32,
    place_sound_in: Option<i32>,
}

/// The map's areas as the game holds them for these queries: the base area (the world bounds)
/// first, then the scene's enabled areas, each with its holes.
pub struct MapAreas {
    pub areas: Vec<(Vec<[f32; 2]>, Vec<Vec<[f32; 2]>>)>,
}

/// `Constants.worldXMin/Max`, `worldZMin/Max` (game.rs WORLD_X / WORLD_Z).
const WORLD_X: f32 = 150.0;
const WORLD_Z: f32 = 116.0;

impl MapAreas {
    /// maps/<map>/map.json's areas (enabled ones), after the world-bounds base area, as Game::new
    /// builds them.
    pub fn load(map_json: &Path) -> MapAreas {
        let base = (vec![[-WORLD_X, -WORLD_Z], [WORLD_X, -WORLD_Z], [WORLD_X, WORLD_Z], [-WORLD_X, WORLD_Z]], Vec::new());
        let map: Value = std::fs::read_to_string(map_json).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let pts = |v: &Value| -> Vec<[f32; 2]> {
            v.as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32])).collect()
        };
        let scene = map["areas"].as_array().into_iter().flatten().filter(|a| !a["isDisabled"].as_bool().unwrap_or(false))
            .map(|a| (pts(&a["points"]), a["holes"].as_array().into_iter().flatten().map(pts).collect()));
        MapAreas { areas: std::iter::once(base).chain(scene).collect() }
    }

    /// The area a tower stands on (Tower.areaPlacedOn: the area at its spot), as an index.
    pub fn area_index_at(&self, p: [f32; 2]) -> Option<usize> {
        self.area_at(p)
    }

    /// Map.IsPointOnMap (game.rs on_map with no border).
    fn on_map(p: [f32; 2]) -> bool {
        p[0].abs() <= WORLD_X && p[1].abs() <= WORLD_Z
    }

    /// Map.GetAreaAtPoint: the first scene area holding the point, else the base area (game.rs
    /// area_clear's order). Its index here.
    fn area_at(&self, p: [f32; 2]) -> Option<usize> {
        (1..self.areas.len()).find(|&i| in_area(p, &self.areas[i])).or_else(|| self.areas.first().filter(|a| in_area(p, a)).map(|_| 0))
    }
}

/// AreaModel.IsPointInside: in the outline, in none of the holes (game.rs in_area / point_in_poly).
fn in_area(p: [f32; 2], a: &(Vec<[f32; 2]>, Vec<Vec<[f32; 2]>>)) -> bool {
    point_in_poly(p, &a.0) && !a.1.iter().any(|h| point_in_poly(p, h))
}

fn point_in_poly(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    if poly.is_empty() {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Polygon.IntersectsClosest (VERIFIED-DECOMP @0x180f22d00): the segment s -> t against each edge;
/// parallel edges (|denominator| < float.Epsilon) skipped; the hit closest to s.
fn poly_intersects_closest(poly: &[[f32; 2]], s: [f32; 2], t: [f32; 2]) -> Option<[f32; 2]> {
    let (dx, dy) = (t[0] - s[0], t[1] - s[1]);
    let mut best: Option<([f32; 2], f32)> = None;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
        let denom = ey * dx - ex * dy;
        if denom > -f32::from_bits(1) && denom < f32::from_bits(1) {
            continue;
        }
        let (fx, fy) = (p[0] - s[0], p[1] - s[1]);
        let edge = (1.0 / denom) * (fx * dy - fy * dx);
        let along = (1.0 / denom) * (fx * ey - ex * fy);
        if along < 0.0 || along > 1.0 || edge < 0.0 || edge > 1.0 {
            continue;
        }
        let hit = [along * dx + s[0], along * dy + s[1]];
        let d2 = (hit[0] - s[0]).powi(2) + (hit[1] - s[1]).powi(2);
        if best.is_none_or(|(_, b)| d2 < b) {
            best = Some((hit, d2));
        }
    }
    best.map(|(h, _)| h)
}

/// Area.IntersectsClosest (VERIFIED-DECOMP @0x180f48fd0): the outline's closest hit, then any hole's
/// closer one.
fn area_intersects_closest(a: &(Vec<[f32; 2]>, Vec<Vec<[f32; 2]>>), s: [f32; 2], t: [f32; 2]) -> Option<[f32; 2]> {
    let d2 = |h: [f32; 2]| (h[0] - s[0]).powi(2) + (h[1] - s[1]).powi(2);
    let mut best = poly_intersects_closest(&a.0, s, t);
    for hole in &a.1 {
        if let Some(h) = poly_intersects_closest(hole, s, t) {
            if best.is_none_or(|b| d2(h) < d2(b)) {
                best = Some(h);
            }
        }
    }
    best
}

/// Area.Intersects (VERIFIED-DECOMP @0x180f494b0): the segment crosses the outline or a hole.
fn area_intersects(a: &(Vec<[f32; 2]>, Vec<Vec<[f32; 2]>>), s: [f32; 2], t: [f32; 2]) -> bool {
    poly_intersects_closest(&a.0, s, t).is_some() || a.1.iter().any(|h| poly_intersects_closest(h, s, t).is_some())
}

/// Math.FindIntersectionLineCircle (VERIFIED-DECOMP @0x180f1efb0): (code, first point). Code 1: both
/// solutions on the segment, 2: only the first, 3: only the second, 0: neither.
fn line_circle(s: [f32; 2], t: [f32; 2], c: [f32; 2], r: f32) -> (u8, [f32; 2]) {
    let d = [t[0] - s[0], t[1] - s[1]];
    let f = [s[0] - c[0], s[1] - c[1]];
    let a = d[0] * d[0] + d[1] * d[1];
    let b = 2.0 * (f[0] * d[0] + f[1] * d[1]);
    let cc = f[0] * f[0] + f[1] * f[1] - r * r;
    let disc = b * b - cc * a * 4.0;
    if disc < 0.0 {
        return (0, [0.0; 2]);
    }
    let root = disc.sqrt();
    let t1 = (-b - root) / (a + a);
    let t2 = (-b + root) / (a + a);
    let p1 = [t1 * d[0] + s[0], t1 * d[1] + s[1]];
    let (in1, in2) = ((0.0..=1.0).contains(&t1), (0.0..=1.0).contains(&t2));
    (if in1 && in2 { 1 } else if in1 { 2 } else if in2 { 3 } else { 0 }, p1)
}

/// UnityEngine.AnimationCurve.Evaluate within its keys (cubic Hermite), held at the ends.
fn curve(keys: &[[f32; 4]], t: f32) -> f32 {
    let Some(first) = keys.first() else { return t };
    if keys.len() == 1 || t <= first[0] {
        return first[1];
    }
    let last = keys[keys.len() - 1];
    if t >= last[0] {
        return last[1];
    }
    let i = keys.windows(2).position(|w| t < w[1][0]).unwrap_or(keys.len() - 2);
    let (a, b) = (keys[i], keys[i + 1]);
    let dt = b[0] - a[0];
    if dt <= 0.0 {
        return a[1];
    }
    let s = (t - a[0]) / dt;
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * a[1] + (s3 - 2.0 * s2 + s) * dt * a[3] + (-2.0 * s3 + 3.0 * s2) * b[1] + (s3 - s2) * dt * b[2]
}

/// Wander.EaseRotation (VERIFIED-DECOMP @0x180c332c0).
fn ease_rotation(t: f32) -> f32 {
    if t < 0.5 { (t + t) * t } else { (4.0 - (t + t)) * t - 1.0 }
}

/// Mathf.LerpAngle (degrees): along the shorter way round. INFERRED for the inlined rotation lerp.
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut d = (b - a).rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    a + d * t.clamp(0.0, 1.0)
}

/// The pets' random numbers: the simulation's unsynced random in the game (useSyncedRandom is
/// false for every pet), its own stream per player, so any stream behaves the same here.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    /// BufferedRandom.NextDouble: [0, 1).
    fn next_double(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// BufferedRandom.Next(min, max): [min, max).
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        if max <= min { min } else { min + (self.next_double() * (max - min) as f32) as i32 }
    }
}

impl Pet {
    /// Wander.OnPlace / StartWander (VERIFIED-DECOMP @0x180c33e80, @0x180c34940): on the tower when
    /// startAtTower, else at the first of 100 FindInitialPosition tries that works (all failing:
    /// on the tower); then Idle.
    pub fn place(w: &Wander, tower: [f32; 2], areas: &MapAreas, rng: &mut Rng) -> Pet {
        let mut pet = Pet { pos: tower, rotation: 0.0, state: State::None, elapsed: 0, total_movement: 0, total_rotation: 0, start: tower,
            target: tower, start_rotation: 0.0, target_rotation: 0.0, leave_idle_in: 0, age: 0, walk_age: 0, sell_fx: None,
            idle_frame: 0, idle_delay: 0, place_sound_in: None };
        if !w.start_at_tower {
            for _ in 0..100 {
                if let Some(p) = pet.initial_position(w, tower, areas, rng) {
                    pet.pos = p;
                    break;
                }
            }
        }
        pet.enter_idle(w, rng);
        pet
    }

    /// The pet's sounds from placing on (PetCreateSoundOnIdle.Initialise @0x180c23330: the first idle
    /// sound after Next(idleMin, idleMax) frames; PetCreateSoundOnPlace.OnPlace @0x180c23830: the place
    /// sound, after its delay).
    pub fn start_sounds(&mut self, def: &PetDef, rng: &mut Rng) {
        self.idle_delay = rng.next_range(def.idle_frames.0, def.idle_frames.1);
        self.idle_frame = 0;
        self.place_sound_in = def.place_sound.as_ref().map(|(_, d)| (d * 60.0) as i32);
    }

    /// One frame of the pet's sounds, the ones to play pushed to `out`. PetCreateSoundOnIdle.Process
    /// (VERIFIED-DECOMP @0x180c23590): while fewer than `delay` frames have passed, count; then
    /// Next(0, 6) picks sound1..4 for 0..3 and sound1 for 4 and 5. INFERRED: the wait starts again
    /// with a new delay after each sound (the rest of the method is past the decompiler's view).
    pub fn step_sounds(&mut self, def: &PetDef, rng: &mut Rng, out: &mut Vec<String>) {
        if let Some(n) = self.place_sound_in.as_mut() {
            if *n <= 0 {
                if let Some((sound, _)) = &def.place_sound {
                    out.push(sound.clone());
                }
                self.place_sound_in = None;
            } else {
                *n -= 1;
            }
        }
        if def.idle_sounds.iter().all(Option::is_none) {
            return;
        }
        if self.idle_frame < self.idle_delay {
            self.idle_frame += 1;
            return;
        }
        let k = rng.next_range(0, 6) as usize;
        if let Some(sound) = def.idle_sounds.get(if k < 4 { k } else { 0 }).cloned().flatten() {
            out.push(sound);
        }
        self.idle_frame = 0;
        self.idle_delay = rng.next_range(def.idle_frames.0, def.idle_frames.1);
    }

    /// Wander.FindInitialPosition (VERIFIED-DECOMP @0x180c33410).
    fn initial_position(&self, w: &Wander, tower: [f32; 2], areas: &MapAreas, rng: &mut Rng) -> Option<[f32; 2]> {
        let a = rng.next_double() * 2.0 * std::f32::consts::PI;
        let p = [a.cos() * w.inner_radius + tower[0], a.sin() * w.inner_radius + tower[1]];
        if !MapAreas::on_map(p) {
            return None;
        }
        if w.stay_in_area && areas.areas.iter().any(|ar| area_intersects(ar, self.pos, p)) {
            return None;
        }
        Some(p)
    }

    /// Entering Idle (EnteringState 1 / BeginIdle @0x180c32ed0): idle for Next(min * 60, max * 60)
    /// frames.
    fn enter_idle(&mut self, w: &Wander, rng: &mut Rng) {
        self.state = State::Idle;
        self.leave_idle_in = rng.next_range((w.idle_min * 60.0) as i32, (w.idle_max * 60.0) as i32);
    }

    /// Wander.FindTargetPosition (VERIFIED-DECOMP @0x180c33730). `tower_area`: the area the tower
    /// was placed on (Tower.areaPlacedOn) as an index into `areas`.
    fn find_target(&self, w: &Wander, tower: [f32; 2], tower_area: Option<usize>, areas: &MapAreas, rng: &mut Rng) -> Option<[f32; 2]> {
        let mut start = self.pos;
        let r = rng.next_double().max(0.0).sqrt();
        let a = rng.next_double() * 2.0 * std::f32::consts::PI;
        let mut target = [a.cos() * r * w.outer_radius + tower[0], a.sin() * r * w.outer_radius + tower[1]];
        if !MapAreas::on_map(target) {
            return None;
        }
        if w.inner_radius > 0.0 {
            let (code, hit) = line_circle(start, target, tower, w.inner_radius);
            if code == 1 || code == 2 {
                target = hit;
            }
        }
        if w.stay_in_area {
            if areas.area_at(self.pos) != tower_area {
                start = tower;
            }
            for area in &areas.areas {
                if let Some(h) = area_intersects_closest(area, start, target) {
                    target = h;
                }
            }
        }
        let back = [start[0] - target[0], start[1] - target[1]];
        let len = (back[0] * back[0] + back[1] * back[1]).sqrt();
        if len > 0.0 {
            target = [target[0] + back[0] / len * 5.0, target[1] + back[1] / len * 5.0];
        }
        let d = [target[0] - start[0], target[1] - start[1]];
        (d[0] * d[0] + d[1] * d[1] >= 100.0).then_some(target)
    }

    /// Entering Movement (EnteringState 3 / BeginMovement @0x180c32fc0).
    fn enter_movement(&mut self, w: &Wander, target: [f32; 2]) {
        self.state = State::Movement;
        self.start = self.pos;
        self.target = target;
        self.elapsed = 0;
        self.walk_age = 0;
        let d = [target[0] - self.pos[0], target[1] - self.pos[1]];
        self.total_movement = ((d[0] * d[0] + d[1] * d[1]).sqrt() / w.speed * 60.0) as i32;
        self.start_rotation = self.rotation;
        self.target_rotation = d[1].atan2(d[0]).to_degrees();
        let turn = (self.target_rotation - self.start_rotation).abs();
        self.total_rotation = ((turn / 720.0 * 60.0) as i32).min(self.total_movement);
    }

    /// Wander.Process (VERIFIED-DECOMP @0x180c34210): one simulation frame.
    pub fn step(&mut self, w: &Wander, tower: [f32; 2], tower_area: Option<usize>, areas: &MapAreas, rng: &mut Rng) {
        self.age = self.age.saturating_add(1);
        self.walk_age = self.walk_age.saturating_add(1);
        match self.state {
            State::None => {}
            State::Idle => {
                if self.leave_idle_in >= 0 {
                    self.leave_idle_in -= 1;
                    if self.leave_idle_in < 1 {
                        self.state = State::FindTarget;
                    }
                }
            }
            State::FindTarget => {
                if let Some(t) = self.find_target(w, tower, tower_area, areas, rng) {
                    self.enter_movement(w, t);
                }
            }
            State::Movement => {
                let old = self.elapsed;
                self.elapsed += 1;
                if old <= self.total_movement {
                    let k = curve(&w.curve, (self.elapsed as f32 / self.total_movement as f32).clamp(0.0, 1.0));
                    self.pos = [self.start[0] + (self.target[0] - self.start[0]) * k, self.start[1] + (self.target[1] - self.start[1]) * k];
                    let r = (self.elapsed as f32 / self.total_rotation as f32).clamp(0.0, 1.0);
                    self.rotation = lerp_angle(self.start_rotation, self.target_rotation, ease_rotation(if r.is_nan() { 1.0 } else { r }));
                } else {
                    self.enter_idle(w, rng);
                }
            }
        }
    }
}

/// The enabled pets by tower id (TowerCosmetics.pet: one per tower; INFERRED the first enabled, as
/// the tower slots keep theirs; the pet exclusivity groups allow one per tower anyway). Pets whose
/// model isn't exported are left out.
pub fn pets_of(changes: &[Value], names: &HashMap<String, String>, exported: impl Fn(&str) -> bool) -> HashMap<String, PetDef> {
    let mut out = HashMap::new();
    for c in changes.iter().filter(|c| c["type"] == "TowerPet") {
        let p = &c["change"];
        let (Some(tower), Some(display)) = (p["towerId"].as_str(), p["display"]["guidRef"].as_str().and_then(|g| names.get(g))) else { continue };
        if out.contains_key(tower) || !exported(display) {
            continue;
        }
        let behaviour = |class: &str| p["behaviours"].as_array().and_then(|b| b.iter().find(|x| x["class"] == class)).cloned().unwrap_or_default();
        let wd = behaviour("Wander");
        let f = |k: &str| wd[k].as_f64().unwrap_or(0.0) as f32;
        let keys = wd["motionCurve"]["m_Curve"].as_array().into_iter().flatten().filter_map(|k| {
            Some([k["time"].as_f64()? as f32, k["value"].as_f64()? as f32, k["inSlope"].as_f64()? as f32, k["outSlope"].as_f64()? as f32])
        }).collect();
        let fx = |class: &str| behaviour(class)["effect"]["guidRef"].as_str().and_then(|g| names.get(g)).cloned();
        let place = behaviour("PetCreateSoundOnPlace");
        let idle = behaviour("PetCreateSoundOnIdle");
        let sound = |v: &Value| v["guidRef"].as_str().and_then(|g| names.get(g)).cloned();
        out.insert(tower.to_owned(), PetDef {
            display: display.clone(),
            flying: p["isFlying"].as_i64().unwrap_or(0) != 0,
            wander: Wander {
                stay_in_area: wd["stayInArea"].as_i64().unwrap_or(0) != 0,
                speed: f("speed").max(0.001),
                inner_radius: f("innerRadius"),
                outer_radius: f("outerRadius"),
                idle_min: f("idleTimeMin"),
                idle_max: f("idleTimeMax"),
                curve: keys,
                start_at_tower: wd["startAtTower"].as_i64().unwrap_or(0) != 0,
            },
            place_fx: fx("PetCreateEffectOnPlace"),
            sell_fx: fx("PetCreateEffectOnSell"),
            place_sound: sound(&place["sound"]).map(|s| (s, place["delay"].as_f64().unwrap_or(0.0) as f32)),
            idle_sounds: [sound(&idle["sound1"]), sound(&idle["sound2"]), sound(&idle["sound3"]), sound(&idle["sound4"])],
            idle_frames: (idle["idleMin"].as_i64().unwrap_or(1000) as i32, idle["idleMax"].as_i64().unwrap_or(3000) as i32),
        });
    }
    out
}

/// A pet display's Animator controller (models/pets/<display>/animator.json,
/// tools/assets/export_pet_animators.py): its states, transitions and state machine behaviours.
#[derive(Clone, Debug, Default)]
pub struct AnimatorDef {
    /// Parameter names, their AnimatorControllerParameterType (1 Float, 3 Int, 4 Bool) and default.
    params: Vec<(String, u8, f32)>,
    entry: usize,
    states: Vec<AnimState>,
    /// State machine entry / exit selectors: a transition's destination >= 30000 is one of these.
    selectors: Vec<Vec<AnimTransition>>,
    behaviours: Vec<AnimBehaviour>,
}

#[derive(Clone, Debug)]
struct AnimState {
    /// Its own m_FullPathID, then each enclosing state machine's.
    ids: Vec<u32>,
    clip: String,
    speed: f32,
    transitions: Vec<AnimTransition>,
}

#[derive(Clone, Debug)]
struct AnimTransition {
    to: usize,
    /// (parameter index, AnimatorConditionMode, threshold).
    conditions: Vec<(usize, u8, f32)>,
    exit: Option<f32>,
    /// The crossfade: its length (seconds when `fixed`, else a fraction of the source state's
    /// length).
    duration: f32,
    fixed: bool,
}

#[derive(Clone, Debug)]
enum AnimBehaviour {
    /// AnimatorRandomIdleSelector: the "Idle" int's thresholds (cumulative weights).
    RandomIdle { ids: Vec<u32>, thresholds: Vec<f32>, lock: bool, param: Option<usize> },
    /// AnimatorRepeat: repeatCount and its bool.
    Repeat { ids: Vec<u32>, count: i32, param: Option<usize> },
}

impl AnimatorDef {
    pub fn load(path: &Path) -> Option<AnimatorDef> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        let params: Vec<(String, u8, f32)> = v["params"]
            .as_object()?
            .iter()
            .map(|(k, p)| (k.clone(), p[0].as_u64().unwrap_or(0) as u8, p[1].as_f64().or_else(|| p[1].as_bool().map(|b| b as u8 as f64)).unwrap_or(0.0) as f32))
            .collect();
        let index = |n: &str| params.iter().position(|p| p.0 == n);
        let transition = |t: &Value| AnimTransition {
            to: t["to"].as_u64().unwrap_or(0) as usize,
            conditions: t["if"].as_array().into_iter().flatten().filter_map(|c| Some((index(c[0].as_str()?)?, c[1].as_u64()? as u8, c[2].as_f64()? as f32))).collect(),
            exit: t["exit"].as_f64().map(|e| e as f32),
            duration: t["dur"].as_f64().unwrap_or(0.0) as f32,
            fixed: t["fixed"].as_bool().unwrap_or(true),
        };
        let ids = |b: &Value| b["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_u64().map(|i| i as u32)).collect::<Vec<u32>>();
        let states = v["states"]
            .as_array()?
            .iter()
            .map(|s| AnimState {
                ids: ids(s),
                clip: s["clip"].as_str().unwrap_or("").to_string(),
                speed: s["speed"].as_f64().unwrap_or(1.0) as f32,
                transitions: s["tr"].as_array().into_iter().flatten().map(transition).collect(),
            })
            .collect();
        let selectors = v["selectors"].as_array().into_iter().flatten().map(|s| s["tr"].as_array().into_iter().flatten().map(transition).collect()).collect();
        let behaviours = v["behaviours"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| match b["kind"].as_str()? {
                "random_idle" => Some(AnimBehaviour::RandomIdle {
                    ids: ids(b),
                    thresholds: random_idle_thresholds(
                        b["count"].as_i64().unwrap_or(0).max(0) as usize,
                        &b["weights"].as_array().into_iter().flatten().filter_map(|w| w.as_f64().map(|w| w as f32)).collect::<Vec<f32>>(),
                    ),
                    lock: b["lock"].as_bool().unwrap_or(false),
                    param: index("Idle"),
                }),
                "repeat" => Some(AnimBehaviour::Repeat { ids: ids(b), count: b["count"].as_i64().unwrap_or(0) as i32, param: index(b["param"].as_str()?) }),
                _ => None,
            })
            .collect();
        Some(AnimatorDef { params, entry: v["entry"].as_u64().unwrap_or(0) as usize, states, selectors, behaviours })
    }
}

/// AnimatorRandomIdleSelector.CalculateWeightedProbabilities (VERIFIED-DECOMP @0x1804dcc50): an
/// empty weightOverrides gets 1; each missing weight up to idleCount is weightOverrides[0] x 0.03
/// (the constant @0x183e4fc1c); the thresholds are the running sums of weight / total.
fn random_idle_thresholds(count: usize, weights: &[f32]) -> Vec<f32> {
    let mut w = weights.to_vec();
    if w.is_empty() {
        w.push(1.0);
    }
    while w.len() < count {
        w.push(w[0] * 0.03);
    }
    let total: f32 = w[..count].iter().sum();
    let mut sum = 0.0;
    w[..count]
        .iter()
        .map(|x| {
            sum += x / total;
            sum
        })
        .collect()
}

/// A pet display's Animator as Unity runs it: each update the first transition of the current
/// state whose conditions hold (and whose exit time has passed) is taken, through the state
/// machines' selectors, and crossfades over its duration: both states play on, the destination's
/// weight rising linearly from 0 to 1, no other transition taken meanwhile (every pet transition's
/// interruption source is None). INFERRED: the blend lerps the two poses' vertices (Unity blends the
/// bones' transforms before skinning; alike for these short fades).
#[derive(Clone, Debug)]
pub struct PetAnimator {
    pub state: usize,
    /// Seconds in the current state.
    pub time: f32,
    values: Vec<f32>,
    repeats: Vec<i32>,
    /// The crossfade under way: the source state, its time, seconds into the fade, its length.
    fade: Option<(usize, f32, f32, f32)>,
}

impl PetAnimator {
    pub fn new(def: &AnimatorDef, rng: &mut Rng) -> PetAnimator {
        let mut a = PetAnimator { state: def.entry, time: 0.0, values: def.params.iter().map(|p| p.2).collect(), repeats: vec![0; def.behaviours.len()], fade: None };
        if def.entry < def.states.len() {
            a.enter(def, def.entry, rng);
        }
        a
    }

    /// The current clip's name and its time.
    pub fn pose<'a>(&self, def: &'a AnimatorDef) -> (&'a str, f32) {
        def.states.get(self.state).map_or(("", 0.0), |s| (s.clip.as_str(), self.time * s.speed))
    }

    /// During a crossfade: the source state's clip, its time and its weight (1 - the fade's progress).
    pub fn fading_from<'a>(&self, def: &'a AnimatorDef) -> Option<(&'a str, f32, f32)> {
        let (from, t, elapsed, len) = self.fade?;
        let s = def.states.get(from)?;
        Some((s.clip.as_str(), t * s.speed, 1.0 - (elapsed / len.max(1e-6)).clamp(0.0, 1.0)))
    }

    /// Wander's display calls (VERIFIED-DECOMP Wander.BeginIdle / BeginMovement / ProcessMovement):
    /// DisplayNode.AnimationState sets "State" (1 while moving, else 0), UnityDisplayNode.SetPetIdle
    /// the "PetIdle" bool (CommonParameterNames.kPetIdle: true idle, false moving); each only where
    /// the controller has it.
    pub fn set_moving(&mut self, def: &AnimatorDef, moving: bool) {
        for (i, p) in def.params.iter().enumerate() {
            match p.0.as_str() {
                "State" => self.values[i] = moving as u8 as f32,
                "PetIdle" => self.values[i] = !moving as u8 as f32,
                _ => {}
            }
        }
    }

    /// Advances `dt` seconds of the game's scaled time; `duration` gives a clip's length.
    pub fn step(&mut self, def: &AnimatorDef, dt: f32, duration: impl Fn(&str) -> f32, rng: &mut Rng) {
        let Some(st) = def.states.get(self.state) else { return };
        self.time += dt;
        if let Some((from, t, elapsed, len)) = self.fade {
            self.fade = (elapsed + dt < len).then_some((from, t + dt, elapsed + dt, len));
            return;
        }
        let len = duration(&st.clip).max(1e-4);
        let normalized = self.time * st.speed / len;
        let next = st.transitions.iter().find(|t| t.exit.is_none_or(|e| normalized >= e) && self.holds(&t.conditions))
            .and_then(|t| Some((self.resolve(def, t.to, 0)?, if t.fixed { t.duration } else { t.duration * len / st.speed.max(1e-4) })));
        if let Some((to, fade)) = next {
            let (from, from_time) = (self.state, self.time);
            self.enter(def, to, rng);
            self.fade = (fade > 0.0).then_some((from, from_time, 0.0, fade));
        }
    }

    fn holds(&self, conditions: &[(usize, u8, f32)]) -> bool {
        conditions.iter().all(|&(p, mode, v)| {
            let x = self.values[p];
            match mode {
                1 => x != 0.0,
                2 => x == 0.0,
                3 => x > v,
                4 => x < v,
                6 => x == v,
                7 => x != v,
                _ => false,
            }
        })
    }

    /// A destination: >= 30000 is a selector, whose first transition that holds leads on.
    fn resolve(&self, def: &AnimatorDef, to: usize, depth: u32) -> Option<usize> {
        if to < 30000 {
            return (to < def.states.len()).then_some(to);
        }
        if depth > 8 {
            return None;
        }
        let sel = def.selectors.get(to - 30000)?;
        sel.iter().find(|t| self.holds(&t.conditions)).and_then(|t| self.resolve(def, t.to, depth + 1))
    }

    /// Entering a state: the OnStateEnter of its (and its state machines') behaviours.
    fn enter(&mut self, def: &AnimatorDef, to: usize, rng: &mut Rng) {
        self.state = to;
        self.time = 0.0;
        let ids = &def.states[to].ids;
        for (i, b) in def.behaviours.iter().enumerate() {
            match b {
                // AnimatorRandomIdleSelector.OnStateEnter (VERIFIED-DECOMP @0x1804dcff0): "Idle" =
                // the first threshold above Random.value (0 when locked or none is).
                AnimBehaviour::RandomIdle { ids: on, thresholds, lock, param } if on.iter().any(|x| ids.contains(x)) => {
                    let r = rng.next_double();
                    let pick = if *lock { 0 } else { thresholds.iter().position(|&t| r < t).unwrap_or(0) };
                    if let Some(p) = param {
                        self.values[*p] = pick as f32;
                    }
                }
                // AnimatorRepeat.OnStateEnter (VERIFIED-DECOMP @0x1804dd250): with its bool unset,
                // repeats = repeatCount, else one fewer; the bool = repeats > 0.
                AnimBehaviour::Repeat { ids: on, count, param: Some(p) } if on.iter().any(|x| ids.contains(x)) => {
                    self.repeats[i] = if self.values[*p] == 0.0 { *count } else { self.repeats[i] - 1 };
                    self.values[*p] = (self.repeats[i] > 0) as u8 as f32;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: [f32; 2], h: f32) -> Vec<[f32; 2]> {
        vec![[c[0] - h, c[1] - h], [c[0] + h, c[1] - h], [c[0] + h, c[1] + h], [c[0] - h, c[1] + h]]
    }

    #[test]
    fn segment_clips_to_the_closest_edge() {
        let poly = square([10.0, 0.0], 2.0);
        let hit = poly_intersects_closest(&poly, [0.0, 0.0], [20.0, 0.0]).unwrap();
        assert!((hit[0] - 8.0).abs() < 1e-5 && hit[1].abs() < 1e-5, "{hit:?}");
        assert!(poly_intersects_closest(&poly, [0.0, 5.0], [20.0, 5.0]).is_none());
    }

    #[test]
    fn line_circle_reports_which_solutions_lie_on_the_segment() {
        let (code, p) = line_circle([-10.0, 0.0], [10.0, 0.0], [0.0, 0.0], 5.0);
        assert_eq!(code, 1);
        assert!((p[0] + 5.0).abs() < 1e-5);
        assert_eq!(line_circle([0.0, 0.0], [10.0, 0.0], [0.0, 0.0], 5.0).0, 3);
        assert_eq!(line_circle([0.0, 10.0], [10.0, 10.0], [0.0, 0.0], 5.0).0, 0);
    }

    #[test]
    fn ease_and_angles() {
        assert_eq!(ease_rotation(0.0), 0.0);
        assert!((ease_rotation(0.5) - 0.5).abs() < 1e-6);
        assert_eq!(ease_rotation(1.0), 1.0);
        assert!((lerp_angle(350.0, 10.0, 0.5) - 360.0).abs() < 1e-4);
    }

    #[test]
    fn a_pet_idles_then_walks_inside_the_disc_and_stays_on_the_map() {
        let w = Wander { stay_in_area: true, speed: 30.0, inner_radius: 15.0, outer_radius: 70.0, idle_min: 0.1, idle_max: 0.2,
            curve: vec![[0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]], start_at_tower: false };
        let areas = MapAreas { areas: vec![(square([0.0, 0.0], 150.0), Vec::new()), (square([40.0, 0.0], 5.0), Vec::new())] };
        let mut rng = Rng::new(7);
        let tower = [0.0, 0.0];
        let mut pet = Pet::place(&w, tower, &areas, &mut rng);
        let d = (pet.pos[0].powi(2) + pet.pos[1].powi(2)).sqrt();
        assert!((d - 15.0).abs() < 1e-3, "starts on the inner circle: {d}");
        let mut walked = false;
        for _ in 0..5000 {
            pet.step(&w, tower, areas.area_at(tower), &areas, &mut rng);
            walked |= pet.state == State::Movement;
            let r = (pet.pos[0].powi(2) + pet.pos[1].powi(2)).sqrt();
            assert!(r <= 70.0 + 1e-3, "inside the outer radius: {r}");
            assert!(!(35.0..45.0).contains(&pet.pos[0]) || !(-5.0..5.0).contains(&pet.pos[1]) || pet.state != State::Idle, "never rests inside another area");
        }
        assert!(walked);
    }

    #[test]
    fn idle_sounds_wait_their_frames_and_favour_the_first() {
        let def = PetDef { display: String::new(), flying: false, wander: Wander { stay_in_area: false, speed: 1.0, inner_radius: 1.0, outer_radius: 2.0,
            idle_min: 1.0, idle_max: 1.0, curve: Vec::new(), start_at_tower: true }, place_fx: None, sell_fx: None,
            place_sound: Some(("Place".into(), 0.5)), idle_sounds: [Some("A".into()), Some("B".into()), None, None], idle_frames: (10, 11) };
        let mut rng = Rng::new(3);
        let mut pet = Pet::place(&def.wander, [0.0, 0.0], &MapAreas { areas: Vec::new() }, &mut rng);
        pet.start_sounds(&def, &mut rng);
        let mut heard = Vec::new();
        for _ in 0..600 {
            pet.step_sounds(&def, &mut rng, &mut heard);
        }
        assert_eq!(heard.iter().filter(|s| *s == "Place").count(), 1);
        let idle = heard.iter().filter(|s| *s != "Place").count();
        // A pick every 11 frames (~54); picks 2 and 3 name empty slots here, so ~4/6 of them sound.
        assert!((28..=44).contains(&idle), "{idle}");
        assert!(heard.iter().filter(|s| *s == "A").count() > heard.iter().filter(|s| *s == "B").count());
    }

    #[test]
    fn exported_pets_parse() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/trophy_changes.json");
        let Some(data) = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return };
        let names: HashMap<String, String> = serde_json::from_value(data["names"].clone()).unwrap();
        let changes: Vec<Value> = data["items"].as_object().unwrap().values().flat_map(|v| v.as_array().unwrap().clone()).collect();
        let pets = pets_of(&changes, &names, |_| true);
        assert!(pets.len() >= 30, "{}", pets.len());
        let kangaroo = pets.values().find(|p| p.display == "BoomerangKangarooDisplay").unwrap();
        assert!(kangaroo.wander.speed > 0.0 && kangaroo.wander.outer_radius > kangaroo.wander.inner_radius);
        assert!(!kangaroo.wander.curve.is_empty());
    }

    #[test]
    fn random_idle_thresholds_pad_and_normalise() {
        let t = random_idle_thresholds(4, &[1.0, 1.0, 1.0, 2.0]);
        assert!((t[0] - 0.2).abs() < 1e-6 && (t[3] - 1.0).abs() < 1e-6);
        let t = random_idle_thresholds(3, &[1.0]);
        assert!((t[0] - 1.0 / 1.06).abs() < 1e-6);
        assert_eq!(random_idle_thresholds(1, &[]), vec![1.0]);
    }

    #[test]
    fn animator_crossfades_over_the_transition_duration() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-pet-animator-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("animator.json");
        std::fs::write(&path, r#"{"params":{"State":[3,0]},"entry":0,"selectors":[],"behaviours":[],"states":[
            {"name":"Idle","ids":[1],"clip":"Idle","speed":1.0,"tr":[{"to":1,"if":[["State",6,1.0]],"exit":null,"dur":0.25,"fixed":true}]},
            {"name":"Walk","ids":[2],"clip":"Walk","speed":1.0,"tr":[]}]}"#).unwrap();
        let def = AnimatorDef::load(&path).unwrap();
        let mut rng = Rng::new(7);
        let mut a = PetAnimator::new(&def, &mut rng);
        a.step(&def, 0.5, |_| 1.0, &mut rng);
        assert_eq!(a.pose(&def).0, "Idle");
        a.set_moving(&def, true);
        a.step(&def, 1.0 / 60.0, |_| 1.0, &mut rng);
        assert_eq!(a.pose(&def).0, "Walk");
        let (from, t, w) = a.fading_from(&def).unwrap();
        assert_eq!(from, "Idle");
        assert!((w - 1.0).abs() < 1e-6 && t > 0.5);
        for _ in 0..6 {
            a.step(&def, 1.0 / 60.0, |_| 1.0, &mut rng);
        }
        let (_, _, w) = a.fading_from(&def).unwrap();
        assert!((w - (1.0 - 0.1 / 0.25)).abs() < 1e-3, "{w}");
        for _ in 0..10 {
            a.step(&def, 1.0 / 60.0, |_| 1.0, &mut rng);
        }
        assert!(a.fading_from(&def).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}

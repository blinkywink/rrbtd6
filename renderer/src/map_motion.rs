//! Map props' idle animation (tools/assets/export_map_motion.py's motion.json): each scene
//! Animator's / PlayableAnimatorSimple's clip from the start, moving the map model's own parts.
//! Rigid parts follow their node (world now x rest inverse); skinned parts (trees, bushes) are
//! re-skinned from their bones. Same evaluation as the home world (home_world.rs). A rig nested in
//! another's subtree ("within") hangs from that rig's animated node.
//!
//! Driver: a rig with a "controller" (an Animator whose AnimatorController has more than one
//! state) runs its layer-0 state machine: Animator.SetTrigger from PlayAnimationAction (map events,
//! `LogicState::anims`) and PlayAnimationOnClick (`MapClicks::anims`) sets a trigger parameter;
//! each frame the any-state transitions, then the current state's, are checked in order (all
//! conditions true; with an exit time, the state's normalized time crossing it), the first that
//! holds is taken and consumes its triggers, cross-fading linearly over its duration (seconds, or
//! of the source state's length when not fixed); the destination starts at its offset. A state
//! plays its clip at its speed, looping or holding the last frame. Unity Animator semantics;
//! every exported state writes defaults, so a node its clip doesn't bind takes its rest pose.
//!
//! Besides transforms, a clip's GameObject m_IsActive (5) and Renderer m_Enabled (6) curves hide
//! the model parts at a node (m_IsActive: its whole subtree), and its material curves (7) set a
//! translated shader's property or, for a plain part, its tint (_Color / _BaseColor / a
//! SpriteRenderer's m_Color: the vertex colour); unbound, the scene's own value (write defaults).
//! A cross-fade blends them as floats; a toggle is on above 0.5.
//!
//! A rig with "sold" is inactive in the scene (a removeable's PlayAnimationOnRemoveableSold
//! animationPrefab: Cracked's pickaxe worker): still and hidden (render3d's "inactive" parts) until
//! `play_sold` places its root and starts its clip from 0; `stop_sold` hides it again.
use crate::frontend::home_world::{local_pose, sample, skin_position, Channels, RigidNodeData, SkinData, SkinVertex};
use crate::render3d::Model;
use macroquad::prelude::*;
use std::path::Path;

struct Skin { mesh: usize, vertices: Vec<SkinVertex>, bones: Vec<usize>, binds: Vec<Mat4>, matrices: Vec<Mat4> }
struct Clip {
    data: SkinData,
    parent: Mat4,
    worlds: Vec<Mat4>,
    inverse_rest: Vec<Mat4>,
    /// Per node: its rigid parts with their rest vertices.
    rigid: Vec<Vec<(usize, Vec<Vec3>)>>,
    skins: Vec<Skin>,
    speed: f32,
    phase: f32,
    driver: Option<Driver>,
    /// Per node: the model parts at its path, when the rig has toggle curves (else empty).
    shown: Vec<Vec<usize>>,
    /// Per node: active in hierarchy this frame (nested rigs inherit their enclosing node's).
    active: Vec<bool>,
    /// The parts this rig hid last frame.
    hid: Vec<usize>,
    /// Material curves: (node, property, component, the parts' scene values).
    mats: Vec<(usize, String, i32, Vec<MatTarget>)>,
    /// A sold rig: its root's scene path and its parent in the root's space.
    sold: Option<(String, Mat4)>,
    /// A sold rig playing: the clock it started at.
    started: Option<f32>,
}
/// A material curve's part with its scene value: a translated shader's property, or a plain
/// part's vertex colour component (per vertex).
enum MatTarget { Fx(usize, f32), Vertex(usize, Vec<u8>) }

/// The value of a generic channel (attribute 5 / 6, or 7 with `prop` / `comp`) among `channels`.
fn generic(channels: &[Channels], attribute: u32, prop: Option<&str>, comp: i32, time: f32) -> Option<f32> {
    channels.iter().find(|c| c.attribute == attribute && c.prop.as_deref() == prop && (attribute != 7 || c.comp == comp))
        .and_then(|c| c.curves.first()).and_then(|k| sample(k, time))
}
pub struct MapMotion { clips: Vec<Clip>, last_time: f32 }

#[derive(serde::Deserialize)]
struct TransitionData {
    to: usize,
    exit: Option<f32>,
    duration: f32,
    fixed: bool,
    #[serde(default)]
    offset: f32,
    #[serde(rename = "self", default = "yes")]
    to_self: bool,
    /// [parameter, mode (1 If, 2 IfNot, 3 Greater, 4 Less, 6 Equals, 7 NotEqual), threshold].
    conditions: Vec<(String, u32, f32)>,
}
fn yes() -> bool { true }
#[derive(serde::Deserialize)]
struct StateData { name: String, clip: Option<usize>, speed: f32, transitions: Vec<TransitionData> }
#[derive(serde::Deserialize)]
struct ControllerClip { start: f32, stop: f32, looped: bool, nodes: Vec<(usize, Vec<Channels>)> }
#[derive(serde::Deserialize)]
struct ControllerData {
    default: usize,
    /// [name, type (1 float, 3 int, 4 bool, 9 trigger), default].
    params: Vec<(String, u32, f32)>,
    states: Vec<StateData>,
    any: Vec<TransitionData>,
    clips: Vec<ControllerClip>,
}
/// motion.json entries' "controller" (next to the SkinData fields).
#[derive(serde::Deserialize)]
struct EntryController { #[serde(default)] controller: Option<ControllerData>, #[serde(default)] sold: Option<SoldData> }
#[derive(serde::Deserialize)]
struct SoldData { path: String, below: [f32; 16] }

struct Driver {
    data: ControllerData,
    /// Per clip, per rig node: the channels it binds.
    channels: Vec<Vec<Vec<Channels>>>,
    params: Vec<f32>,
    state: usize,
    /// Seconds in the state (before its speed).
    time: f32,
    /// A cross-fade: (from state, its time, seconds elapsed, seconds long).
    fade: Option<(usize, f32, f32, f32)>,
}

impl Driver {
    fn new(data: ControllerData, nodes: usize) -> Option<Self> {
        if data.default >= data.states.len() {
            return None;
        }
        let channels = data.clips.iter().map(|c| {
            let mut per: Vec<Vec<Channels>> = (0..nodes).map(|_| Vec::new()).collect();
            for (i, chs) in &c.nodes {
                if let Some(slot) = per.get_mut(*i) {
                    slot.extend(chs.iter().map(|x| Channels { attribute: x.attribute, curves: x.curves.clone(), prop: x.prop.clone(), comp: x.comp }));
                }
            }
            per
        }).collect();
        let params = data.params.iter().map(|p| p.2).collect();
        Some(Driver { state: data.default, time: 0.0, fade: None, params, channels, data })
    }

    fn length(&self, state: usize) -> f32 {
        self.data.states[state].clip.and_then(|c| self.data.clips.get(c)).map_or(0.0, |c| (c.stop - c.start).max(0.0))
    }

    /// The state's normalized time after `time` seconds in it.
    fn normalized(&self, state: usize, time: f32) -> f32 {
        let len = self.length(state);
        if len <= 0.0 { if time > 0.0 { 1.0 } else { 0.0 } } else { time * self.data.states[state].speed / len }
    }

    /// Animator.SetTrigger: a trigger parameter of that name is set (others: nothing).
    fn set_trigger(&mut self, name: &str) {
        for (i, p) in self.data.params.iter().enumerate() {
            if p.0 == name && p.1 == 9 {
                self.params[i] = 1.0;
            }
        }
    }

    fn holds(&self, t: &TransitionData, before: f32, now: f32) -> bool {
        if t.exit.is_none() && t.conditions.is_empty() {
            return false;
        }
        if let Some(exit) = t.exit {
            // Exit time >= 1: once reached; below 1: each loop as it passes (not on entering).
            let crossed = if exit >= 1.0 { now >= exit } else { now >= exit && (now - exit).floor() != (before - exit).floor() };
            if !crossed {
                return false;
            }
        }
        t.conditions.iter().all(|(name, mode, value)| {
            let Some(i) = self.data.params.iter().position(|p| &p.0 == name) else { return false };
            let v = self.params[i];
            match mode {
                1 => v != 0.0,
                2 => v == 0.0,
                3 => v > *value,
                4 => v < *value,
                6 => v == *value,
                7 => v != *value,
                _ => false,
            }
        })
    }

    fn take(&mut self, any: bool, k: usize) {
        let (to, duration, fixed, offset, used) = {
            let t = if any { &self.data.any[k] } else { &self.data.states[self.state].transitions[k] };
            (t.to, t.duration, t.fixed, t.offset, t.conditions.iter().map(|c| c.0.clone()).collect::<Vec<_>>())
        };
        for name in used {
            for (i, p) in self.data.params.iter().enumerate() {
                if p.0 == name && p.1 == 9 {
                    self.params[i] = 0.0;
                }
            }
        }
        let seconds = if fixed { duration } else { duration * self.length(self.state) };
        self.fade = (seconds > 0.0).then_some((self.state, self.time, 0.0, seconds));
        let speed = self.data.states[to].speed;
        self.time = if speed != 0.0 { offset * self.length(to) / speed } else { 0.0 };
        self.state = to;
    }

    fn advance(&mut self, dt: f32) {
        let before = self.normalized(self.state, self.time);
        self.time += dt;
        if let Some(f) = &mut self.fade {
            f.1 += dt;
            f.2 += dt;
            if f.2 >= f.3 {
                self.fade = None;
            }
            return; // (no new transition mid cross-fade)
        }
        let now = self.normalized(self.state, self.time);
        let states = self.data.states.len();
        if let Some(k) = (0..self.data.any.len()).find(|&k| {
            let t = &self.data.any[k];
            t.to < states && (t.to_self || t.to != self.state) && self.holds(t, before, now)
        }) {
            self.take(true, k);
        } else if let Some(k) = (0..self.data.states[self.state].transitions.len()).find(|&k| {
            let t = &self.data.states[self.state].transitions[k];
            t.to < states && self.holds(t, before, now)
        }) {
            self.take(false, k);
        }
    }

    /// The clip time of `state` after `time` seconds, and its channels.
    fn clip_at(&self, state: usize, time: f32) -> Option<(usize, f32)> {
        let st = &self.data.states[state];
        let c = st.clip?;
        let clip = self.data.clips.get(c)?;
        let duration = (clip.stop - clip.start).max(0.0001);
        let elapsed = (time * st.speed).max(0.0);
        Some((c, clip.start + if clip.looped { elapsed.rem_euclid(duration) } else { elapsed.min(duration) }))
    }

    /// A generic channel of node `i` now; a cross-fade blends it with the source state's (a side
    /// that doesn't bind it takes `default`).
    fn generic(&self, i: usize, attribute: u32, prop: Option<&str>, comp: i32, default: Option<f32>) -> Option<f32> {
        let at = |state: usize, time: f32| self.clip_at(state, time).and_then(|(c, t)| generic(&self.channels[c][i], attribute, prop, comp, t));
        let now = at(self.state, self.time);
        let Some((from, time, elapsed, seconds)) = self.fade else { return now };
        let w = (elapsed / seconds).clamp(0.0, 1.0);
        match (at(from, time).or(default), now.or(default)) {
            (Some(a), Some(b)) => Some(a + (b - a) * w),
            (a, b) => b.or(a),
        }
    }

    fn local(&self, node: &RigidNodeData, i: usize) -> Mat4 {
        let pose = |state: usize, time: f32| -> (Vec3, Quat, Vec3) {
            match self.clip_at(state, time) {
                Some((c, t)) => trs(node, &self.channels[c][i], t),
                None => trs(node, &[], 0.0),
            }
        };
        let (mut p, mut r, mut s) = pose(self.state, self.time);
        if let Some((from, time, elapsed, seconds)) = self.fade {
            let w = (elapsed / seconds).clamp(0.0, 1.0);
            let (p0, r0, s0) = pose(from, time);
            p = p0.lerp(p, w);
            r = r0.slerp(r, w);
            s = s0.lerp(s, w);
        }
        Mat4::from_scale_rotation_translation(s, r, p)
    }
}

/// local_pose's transform from `channels` instead of the node's own (none bound: its rest).
fn trs(node: &RigidNodeData, channels: &[Channels], time: f32) -> (Vec3, Quat, Vec3) {
    let mut position = node.position;
    let mut scale = node.scale;
    let mut rotation = node.rotation;
    for ch in channels {
        match ch.attribute {
            1 => for (v, c) in position.iter_mut().zip(&ch.curves) { if let Some(x) = sample(c, time) { *v = x; } },
            2 => for (v, c) in rotation.iter_mut().zip(&ch.curves) { if let Some(x) = sample(c, time) { *v = x; } },
            3 => for (v, c) in scale.iter_mut().zip(&ch.curves) { if let Some(x) = sample(c, time) { *v = x; } },
            4 => {
                let mut e = [0.0; 3];
                for (v, c) in e.iter_mut().zip(&ch.curves) { *v = sample(c, time).unwrap_or(0.0).to_radians(); }
                rotation = Quat::from_euler(EulerRot::YXZ, e[1], e[0], e[2]).to_array();
            }
            _ => {}
        }
    }
    (Vec3::from_array(position), Quat::from_array(rotation).normalize(), Vec3::from_array(scale))
}

impl MapMotion {
    pub fn load(dir: &Path, model: &Model) -> Option<Self> {
        let text = crate::packed::read_to_string(&dir.join("motion.json")).ok()?;
        let entries: Vec<SkinData> = serde_json::from_str(&text).ok()?;
        let (mut controllers, mut solds): (Vec<Option<ControllerData>>, Vec<Option<SoldData>>) = serde_json::from_str::<Vec<EntryController>>(&text)
            .map(|v| v.into_iter().map(|e| (e.controller, e.sold)).unzip()).unwrap_or_default();
        controllers.resize_with(entries.len(), || None);
        solds.resize_with(entries.len(), || None);
        let mut skinned = std::collections::HashSet::new();
        let mut clips = Vec::new();
        for ((data, controller), sold) in entries.into_iter().zip(controllers).zip(solds) {
            let mut slots = std::collections::HashMap::<String, usize>::new();
            let mut skins = Vec::new();
            for part in &data.parts {
                let candidates = model.parts_at_path(&part.path);
                let slot = slots.entry(part.path.clone()).or_default();
                let mesh = candidates.get(part.slot.unwrap_or(*slot)).copied();
                *slot += 1;
                let Some(mesh) = mesh.filter(|&i| model.parts[i].vertices.len() == part.vertices.len()) else { continue };
                if part.bones.len() != part.binds.len() || part.bones.iter().any(|&b| b >= data.rig.nodes.len()) { continue; }
                if part.vertices.len() != part.weights.len() || part.vertices.len() != part.indices.len() { continue; }
                if part.weights.iter().zip(&part.indices).any(|(w, i)| w.len() > 4 || w.len() != i.len() || i.iter().any(|&i| i >= part.bones.len())) { continue; }
                let vertices = part.vertices.iter().zip(&part.weights).zip(&part.indices).map(|((p, w), i)| {
                    let mut weights = [0.0; 4];
                    let mut indices = [0; 4];
                    weights[..w.len()].copy_from_slice(w);
                    indices[..i.len()].copy_from_slice(i);
                    SkinVertex { position: Vec3::from_array(*p), weights, indices }
                }).collect();
                skinned.insert(mesh);
                skins.push(Skin { mesh, vertices, bones: part.bones.clone(), binds: part.binds.iter().map(Mat4::from_cols_array).collect(),
                    matrices: vec![Mat4::IDENTITY; part.bones.len()] });
            }
            let speed = data.speed_range.map_or(data.rig.speed, |[lo, hi]| macroquad::rand::gen_range(lo, hi));
            let phase = if data.random_start { macroquad::rand::gen_range(0.0, (data.rig.stop - data.rig.start).max(0.0001)) } else { 0.0 };
            let driver = controller.and_then(|c| Driver::new(c, data.rig.nodes.len()));
            // Every generic channel the rig's clips bind, per node.
            let mut toggles = false;
            let mut mats: Vec<(usize, String, i32, Vec<MatTarget>)> = Vec::new();
            let mut note = |i: usize, ch: &Channels| match (ch.attribute, &ch.prop) {
                (5 | 6, _) => toggles = true,
                (7, Some(p)) if !mats.iter().any(|m| m.0 == i && &m.1 == p && m.2 == ch.comp) => mats.push((i, p.clone(), ch.comp, Vec::new())),
                _ => {}
            };
            for (i, n) in data.rig.nodes.iter().enumerate() {
                n.channels.iter().for_each(|ch| note(i, ch));
                if let Some(d) = &driver {
                    d.channels.iter().flat_map(|c| c.get(i)).flatten().for_each(|ch| note(i, ch));
                }
            }
            for (i, prop, comp, targets) in &mut mats {
                for part in model.parts_at_path(&data.rig.nodes[*i].path) {
                    let c = (*comp).clamp(0, 3) as usize;
                    if let Some(fx) = &model.fx[part] {
                        if let Some(v) = fx.prop(prop, *comp) {
                            targets.push(MatTarget::Fx(part, v));
                        }
                    } else if model.grads[part].is_none() && matches!(prop.as_str(), "_Color" | "_BaseColor" | "m_Color") && *comp >= 0 {
                        targets.push(MatTarget::Vertex(part, model.parts[part].vertices.iter().map(|v| v.color[c]).collect()));
                    }
                }
            }
            // (A nested rig follows its enclosing node's active too.)
            let shown = if toggles || data.within.is_some() { data.rig.nodes.iter().map(|n| model.parts_at_path(&n.path)).collect() } else { Vec::new() };
            clips.push(Clip {
                shown, mats, active: vec![true; data.rig.nodes.len()], hid: Vec::new(),
                sold: sold.map(|s| (s.path, Mat4::from_cols_array(&s.below))), started: None,
                driver,
                parent: Mat4::from_cols_array(&data.rig.parent),
                worlds: vec![Mat4::IDENTITY; data.rig.nodes.len()],
                inverse_rest: data.rig.nodes.iter().map(|n| Mat4::from_cols_array(&n.rest).inverse()).collect(),
                rigid: Vec::new(), skins, speed, phase, data,
            });
        }
        // Rigid parts: a node's own parts that no clip skins.
        for clip in &mut clips {
            clip.rigid = clip.data.rig.nodes.iter().map(|n| model.parts_at_path(&n.path).into_iter().filter(|i| !skinned.contains(i))
                .map(|i| (i, model.parts[i].vertices.iter().map(|v| v.position).collect())).collect()).collect();
        }
        if std::env::var_os("RRBTD6_TIMING").is_some() {
            eprintln!("map motion: {} clips, {} rigid parts, {} skinned parts", clips.len(),
                clips.iter().flat_map(|c| &c.rigid).map(Vec::len).sum::<usize>(), clips.iter().map(|c| c.skins.len()).sum::<usize>());
        }
        (!clips.is_empty()).then_some(Self { clips, last_time: 0.0 })
    }

    /// Every driven Animator back in its default state, its parameters at their defaults (a new
    /// game on the same map).
    pub fn reset(&mut self) {
        for d in self.clips.iter_mut().filter_map(|c| c.driver.as_mut()) {
            d.state = d.data.default;
            d.time = 0.0;
            d.fade = None;
            d.params = d.data.params.iter().map(|p| p.2).collect();
        }
    }

    /// PlayAnimationOnRemoveableSold.PerformAction: the sold rigs under scene path `path` placed at
    /// Unity world `pos` / `rot` (its root's set_position / set_rotation) and played from 0 at
    /// `time`; their parts shown. False when no rig is there.
    pub fn play_sold(&mut self, model: &mut Model, path: &str, pos: [f32; 3], rot: [f32; 4], time: f32) -> bool {
        let placed = Mat4::from_rotation_translation(Quat::from_array(rot).normalize(), Vec3::from_array(pos));
        let mut any = false;
        for c in &mut self.clips {
            if let Some((root, below)) = &c.sold {
                if root == path {
                    c.parent = placed * *below;
                    c.started = Some(time);
                    any = true;
                }
            }
        }
        for p in model.subtree_parts(path) { model.set_part_hidden(p, false); }
        any
    }

    /// PlayAnimationOnRemoveableSold.Update after clipLength (SetActive(false)), or a new game:
    /// the sold rigs under `path` stop and their parts hide.
    pub fn stop_sold(&mut self, model: &mut Model, path: &str) {
        for c in &mut self.clips {
            if c.sold.as_ref().is_some_and(|(root, _)| root == path) { c.started = None; }
        }
        for p in model.subtree_parts(path) { model.set_part_hidden(p, true); }
    }

    /// Animator.SetTrigger(`name`) on the Animator at scene path `path` (every rig there).
    pub fn set_trigger(&mut self, path: &str, name: &str) {
        for c in &mut self.clips {
            if let Some(d) = &mut c.driver {
                if c.data.rig.nodes.first().is_some_and(|n| n.path == path) {
                    d.set_trigger(name);
                }
            }
        }
    }

    /// The state each driven Animator at `path` is in (tests, RRBTD6_AUTOTEST notes).
    pub fn state_of(&self, path: &str) -> Option<&str> {
        self.clips.iter().filter(|c| c.data.rig.nodes.first().is_some_and(|n| n.path == path))
            .find_map(|c| c.driver.as_ref().map(|d| d.data.states[d.state].name.as_str()))
    }

    /// Pose every prop at `time` seconds since the map loaded.
    pub fn update(&mut self, model: &mut Model, time: f32) {
        let reflection = Mat4::from_scale(vec3(1.0, 1.0, -1.0));
        let dt = (time - self.last_time).max(0.0);
        self.last_time = time;
        for c in 0..self.clips.len() {
            // A nested rig hangs from its enclosing rig's node, posed earlier this frame.
            let within = self.clips[c].data.within.filter(|&[o, n]| o < c && n < self.clips[o].worlds.len());
            let parent = within.map(|[o, n]| self.clips[o].worlds[n]);
            let clip = &mut self.clips[c];
            // (A sold rig not playing is hidden: nothing to pose.)
            if clip.sold.is_some() && clip.started.is_none() { continue; }
            let parent = parent.unwrap_or(clip.parent);
            let rig = &clip.data.rig;
            let duration = (rig.stop - rig.start).max(0.0001);
            // (PlayableAnimatorSimple.set_Time(0) at the sale.)
            let elapsed = (time - clip.started.unwrap_or(0.0)) * clip.speed + clip.phase;
            let t = rig.start + if rig.looped { elapsed.rem_euclid(duration) } else { elapsed.min(duration) };
            if let Some(d) = &mut clip.driver {
                d.advance(dt);
            }
            for (i, node) in rig.nodes.iter().enumerate() {
                let local = match &clip.driver { Some(d) => d.local(node, i), None => local_pose(node, t) };
                clip.worlds[i] = node.parent.and_then(|p| clip.worlds.get(p).copied()).unwrap_or(parent) * local;
                if clip.rigid[i].is_empty() { continue; }
                let matrix = reflection * clip.worlds[i] * clip.inverse_rest[i] * reflection;
                for (part, original) in &clip.rigid[i] {
                    for (vertex, p) in model.parts[*part].vertices.iter_mut().zip(original) {
                        vertex.position = matrix.transform_point3(*p);
                    }
                }
            }
            for skin in &mut clip.skins {
                for (i, m) in skin.matrices.iter_mut().enumerate() { *m = reflection * clip.worlds[skin.bones[i]] * skin.binds[i]; }
                for (vertex, source) in model.parts[skin.mesh].vertices.iter_mut().zip(&skin.vertices) {
                    vertex.position = skin_position(source, &skin.matrices);
                }
            }
            let value = |clip: &Clip, i: usize, attribute: u32, prop: Option<&str>, comp: i32, default: Option<f32>| match &clip.driver {
                Some(d) => d.generic(i, attribute, prop, comp, default),
                None => generic(&clip.data.rig.nodes[i].channels, attribute, prop, comp, t),
            };
            // GameObject active / Renderer enabled.
            let outer = within.map_or(true, |[o, n]| self.clips[o].active.get(n).copied().unwrap_or(true));
            let clip = &self.clips[c];
            if !clip.shown.is_empty() {
                let mut active = vec![true; clip.shown.len()];
                let mut hide = Vec::new();
                for (i, node) in clip.data.rig.nodes.iter().enumerate() {
                    let up = node.parent.and_then(|p| active.get(p).copied()).unwrap_or(outer);
                    active[i] = up && value(clip, i, 5, None, 0, Some(1.0)).is_none_or(|v| v > 0.5);
                    if !active[i] || value(clip, i, 6, None, 0, Some(1.0)).is_some_and(|v| v <= 0.5) {
                        hide.extend_from_slice(&clip.shown[i]);
                    }
                }
                let clip = &mut self.clips[c];
                for &p in &clip.hid {
                    if !hide.contains(&p) { model.set_part_hidden(p, false); }
                }
                for &p in &hide { model.set_part_hidden(p, true); }
                clip.hid = hide;
                clip.active = active;
            }
            // Material curves.
            let clip = &self.clips[c];
            for (i, prop, comp, targets) in &clip.mats {
                let v = value(clip, *i, 7, Some(prop), *comp, None);
                for target in targets {
                    match target {
                        MatTarget::Fx(part, scene) => if let Some(fx) = &model.fx[*part] { fx.set_prop(prop, *comp, v.unwrap_or(*scene)); },
                        MatTarget::Vertex(part, scene) => {
                            let k = (*comp).clamp(0, 3) as usize;
                            for (vertex, s) in model.parts[*part].vertices.iter_mut().zip(scene) {
                                vertex.color[k] = v.map_or(*s, |v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(to: usize, exit: Option<f32>, cond: &[&str]) -> TransitionData {
        TransitionData { to, exit, duration: 0.0, fixed: true, offset: 0.0, to_self: true,
            conditions: cond.iter().map(|c| (c.to_string(), 1, 0.0)).collect() }
    }

    #[test]
    fn trigger_plays_then_exit_time_returns() {
        // DamButton-like: Idle (looping), Click (1 s) back to Idle at exit time 1; Click from any state.
        let data = ControllerData {
            default: 0,
            params: vec![("ButtonClick".into(), 9, 0.0), ("Other".into(), 9, 0.0)],
            states: vec![
                StateData { name: "Idle".into(), clip: Some(0), speed: 1.0, transitions: vec![] },
                StateData { name: "Click".into(), clip: Some(1), speed: 1.0, transitions: vec![tr(0, Some(1.0), &[])] },
            ],
            any: vec![tr(1, None, &["ButtonClick"])],
            clips: vec![ControllerClip { start: 0.0, stop: 0.5, looped: true, nodes: vec![] },
                        ControllerClip { start: 0.0, stop: 1.0, looped: false, nodes: vec![] }],
        };
        let mut d = Driver::new(data, 1).unwrap();
        d.advance(0.1);
        assert_eq!(d.state, 0);
        d.set_trigger("Nope");
        d.set_trigger("ButtonClick");
        d.advance(0.1);
        assert_eq!(d.state, 1, "any-state transition on the trigger");
        assert_eq!(d.params[0], 0.0, "the trigger is consumed");
        d.advance(0.5);
        assert_eq!(d.state, 1);
        d.advance(0.6);
        assert_eq!(d.state, 0, "exit time 1 reached");
    }
}

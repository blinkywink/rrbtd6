//! Mod API 2: the mod-set world camera, look mode and pointer lock (design in
//! `docs/dev/research/mod-api-v2.md`, "Camera"; user docs `mods/README.md`, "Camera").
//!
//! - `Request`: the `camera` command (`mod_runtime::Command::Camera`), validated (`valid`) and
//!   clamped (`clamped`). `Store` (in `mod_runtime::Runtime`, presentation only: never hashed): per
//!   co-op slot the last camera and pointer-lock request, with a sequence number so the renderer
//!   sees each new one.
//! - `View`: this player's local view: the blend between requests (render time in steps), the
//!   look (mouse -> yaw / pitch every frame), the reset from the pause menu, the lock's state.
//! - Coordinates are Unity's: x and z on the map (z is the mods' map `y`), y up; degrees; yaw 0
//!   looks toward +z, yaw 90 toward +x; pitch positive looks up (`forward`).
use macroquad::prelude::{vec3, Camera3D, Mat4, Projection, Vec3};
use serde::Deserialize;

pub const SLOTS: usize = 4;
/// The eye's box (and a pick's: past it is no pick).
pub const BOX_XZ: f32 = 1000.0;
pub const BOX_Y: (f32, f32) = (-100.0, 2000.0);
pub const PITCH_LIMIT: f32 = 89.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode { #[default] Fixed, Look }

/// The `camera` command's defaults (`mod_commands`).
pub const FOV: f32 = 60.0;
pub const NEAR: f32 = 1.0;
pub const FAR: f32 = 5000.0;
pub const BLEND: u32 = 1;
pub const SENSITIVITY: f32 = 0.15;
fn fov() -> f32 { FOV }
fn near() -> f32 { NEAR }
fn far() -> f32 { FAR }
fn blend() -> u32 { BLEND }
fn sensitivity() -> f32 { SENSITIVITY }
fn pitch_min() -> f32 { -PITCH_LIMIT }
fn pitch_max() -> f32 { PITCH_LIMIT }

/// The `camera` command.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub eye: [f32; 3],
    /// Absent: the view's current one (look mode: the player's look is left alone).
    #[serde(default)] pub yaw: Option<f32>,
    #[serde(default)] pub pitch: Option<f32>,
    #[serde(default = "fov")] pub fov: f32,
    #[serde(default = "near")] pub near: f32,
    #[serde(default = "far")] pub far: f32,
    /// A co-op slot; absent: every player.
    #[serde(default)] pub player: Option<u8>,
    #[serde(default = "blend")] pub blend_ticks: u32,
    #[serde(default)] pub mode: Mode,
    #[serde(default = "sensitivity")] pub sensitivity: f32,
    #[serde(default = "pitch_min")] pub pitch_min: f32,
    #[serde(default = "pitch_max")] pub pitch_max: f32,
}
impl Request {
    /// Every number finite and the slot real: else the command is invalid (the script is disabled).
    pub fn valid(&self) -> bool {
        let nums = self.eye.iter().copied().chain(self.yaw).chain(self.pitch)
            .chain([self.fov, self.near, self.far, self.sensitivity, self.pitch_min, self.pitch_max]);
        nums.into_iter().all(f32::is_finite) && self.player.is_none_or(|p| (p as usize) < SLOTS)
    }
    /// The limits applied (`valid` first).
    pub fn clamped(&self) -> Request {
        let pitch_min = self.pitch_min.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        let pitch_max = self.pitch_max.clamp(pitch_min, PITCH_LIMIT);
        let (lo, hi) = if self.mode == Mode::Look { (pitch_min, pitch_max) } else { (-PITCH_LIMIT, PITCH_LIMIT) };
        let near = self.near.clamp(0.01, 100.0);
        Request {
            eye: [self.eye[0].clamp(-BOX_XZ, BOX_XZ), self.eye[1].clamp(BOX_Y.0, BOX_Y.1), self.eye[2].clamp(-BOX_XZ, BOX_XZ)],
            yaw: self.yaw.map(wrap),
            pitch: self.pitch.map(|p| p.clamp(lo, hi)),
            fov: self.fov.clamp(20.0, 120.0),
            near,
            far: self.far.clamp(near + 1.0, 20000.0),
            player: self.player,
            blend_ticks: self.blend_ticks.min(600),
            mode: self.mode,
            sensitivity: self.sensitivity.clamp(0.001, 10.0),
            pitch_min,
            pitch_max,
        }
    }
}
/// Degrees into (-180, 180].
pub fn wrap(a: f32) -> f32 {
    let r = a.rem_euclid(360.0);
    if r > 180.0 { r - 360.0 } else { r }
}

/// A slot's last camera (clamped) and lock request.
#[derive(Clone, Debug)]
pub struct Set { pub request: Request, pub seq: u64, pub owner: String }
#[derive(Clone, Debug)]
pub struct Lock { pub seq: u64, pub owner: String }
#[derive(Clone, Debug, Default)]
pub struct Store { pub cameras: [Option<Set>; SLOTS], pub locks: [Option<Lock>; SLOTS], seq: u64 }
impl Store {
    fn slots(player: Option<u8>) -> std::ops::Range<usize> {
        match player { Some(p) => p as usize..p as usize + 1, None => 0..SLOTS }
    }
    pub fn camera(&mut self, owner: &str, request: &Request) {
        self.seq += 1;
        let request = request.clamped();
        for s in Self::slots(request.player) {
            self.cameras[s] = Some(Set { request: request.clone(), seq: self.seq, owner: owner.into() });
        }
    }
    pub fn reset(&mut self, player: Option<u8>) {
        for s in Self::slots(player) { self.cameras[s] = None; }
    }
    pub fn lock(&mut self, owner: &str, on: bool, player: Option<u8>) {
        self.seq += 1;
        for s in Self::slots(player) {
            // A lock its owner asks for again is the same lock: a new one would undo the player's
            // Escape, and a script asking every tick could hold the pointer for good.
            if on && self.locks[s].as_ref().is_some_and(|l| l.owner == owner) { continue; }
            self.locks[s] = on.then(|| Lock { seq: self.seq, owner: owner.into() });
        }
    }
    /// A disabled script's camera and lock go.
    pub fn retain(&mut self, active: impl Fn(&str) -> bool) {
        for c in &mut self.cameras { if c.as_ref().is_some_and(|c| !active(&c.owner)) { *c = None; } }
        for l in &mut self.locks { if l.as_ref().is_some_and(|l| !active(&l.owner)) { *l = None; } }
    }
}

/// Unity forward of a yaw and pitch (degrees): (sin yaw cos pitch, sin pitch, cos yaw cos pitch).
pub fn forward(yaw: f32, pitch: f32) -> Vec3 {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    vec3(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())
}

/// What the view shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose { pub eye: Vec3, pub yaw: f32, pub pitch: f32, pub fov: f32, pub near: f32, pub far: f32 }
impl Pose {
    fn of(r: &Request, yaw: f32, pitch: f32) -> Pose {
        Pose { eye: vec3(r.eye[0], r.eye[1], r.eye[2]), yaw: r.yaw.unwrap_or(yaw), pitch: r.pitch.unwrap_or(pitch), fov: r.fov, near: r.near, far: r.far }
    }
    /// `a` toward `b` by `u` (0..1); yaw the shorter way round.
    pub fn lerp(a: &Pose, b: &Pose, u: f32) -> Pose {
        let u = u.clamp(0.0, 1.0);
        let l = |x: f32, y: f32| x + (y - x) * u;
        Pose { eye: a.eye.lerp(b.eye, u), yaw: wrap(a.yaw + wrap(b.yaw - a.yaw) * u), pitch: l(a.pitch, b.pitch), fov: l(a.fov, b.fov), near: l(a.near, b.near), far: l(a.far, b.far) }
    }
    /// The eye in GL space and the GL forward.
    fn gl(&self) -> (Vec3, Vec3) {
        let f = forward(self.yaw, self.pitch);
        (crate::render3d::gl(self.eye.x, self.eye.y, self.eye.z), crate::render3d::gl(f.x, f.y, f.z))
    }
    #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
    /// The view-projection (as macroquad's `Camera3D::matrix` for this camera).
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let (eye, f) = self.gl();
        Mat4::perspective_rh_gl(self.fov.to_radians(), aspect, self.near, self.far) * Mat4::look_at_rh(eye, eye + f, Vec3::Y)
    }
    /// The world camera, in the stock one's viewport and aspect.
    pub fn camera(&self, stock: &Camera3D) -> Camera3D {
        let (eye, f) = self.gl();
        Camera3D { position: eye, target: eye + f, up: Vec3::Y, fovy: self.fov.to_radians(), aspect: stock.aspect, projection: Projection::Perspective,
            z_near: self.near, z_far: self.far, viewport: stock.viewport, ..Default::default() }
    }
    /// Billboards' right and up (GL space) and the Unity forward (flat sprites turn to face it).
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let (_, f) = self.gl();
        let right = f.cross(Vec3::Y).normalize_or_zero();
        (right, right.cross(f).normalize_or_zero(), forward(self.yaw, self.pitch))
    }
}

/// The local look (look mode).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look { pub yaw: f32, pub pitch: f32, pub sensitivity: f32, pub min: f32, pub max: f32 }
impl Look {
    /// The pointer moved `dx`, `dy` logical pixels: right turns right, up looks up.
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.yaw = wrap(self.yaw + dx * self.sensitivity);
        self.pitch = (self.pitch - dy * self.sensitivity).clamp(self.min, self.max);
    }
}

/// This player's view of the mod camera.
#[derive(Default)]
pub struct View {
    seen: u64,
    from: Option<Pose>,
    to: Option<Pose>,
    /// The blend's start (render time, in steps) and length (steps).
    start: f64,
    span: f64,
    /// The step count when the previous request arrived (a stream's gap sets the span).
    last_arrival: Option<u64>,
    pub look: Option<Look>,
    /// The look last put in an input batch.
    pub sent_look: Option<[f32; 2]>,
    /// "Reset camera" (pause menu): the stock camera until the next request.
    pub stock: bool,
    /// The pose shown this frame.
    pub shown: Option<Pose>,
    /// Co-op's render clock: when the step count last changed, its rate, the last change's size.
    clock: Option<(u64, f64)>,
    rate: f64,
    burst: u64,
    /// Lock: the request seen, Escape pressed since it, the grab applied.
    lock_seen: u64,
    pub lock_escaped: bool,
    pub locked: bool,
    /// The pointer's last position (look deltas).
    pub last_mouse: Option<(f32, f32)>,
    /// After the lock: where it pinned the pointer, until a real position comes (no jump).
    pub resync: Option<(f32, f32)>,
}
impl View {
    /// The render time in steps: `steps` done plus `fraction` of the next (single player: `acc *
    /// FPS`), or (co-op: `None`) the real time since the count last changed times its rate.
    pub fn render_time(&mut self, steps: u64, fraction: Option<f32>, now: f64) -> f64 {
        match self.clock {
            Some((s, t)) if s != steps => {
                let gap = steps.saturating_sub(s);
                let secs = (now - t).max(1e-4);
                if gap > 0 && gap < 1000 { let r = gap as f64 / secs; self.rate = if self.rate > 0.0 { self.rate * 0.8 + r * 0.2 } else { r }; }
                self.burst = gap.max(1);
                self.clock = Some((steps, now));
            }
            None => { self.clock = Some((steps, now)); self.burst = 1; }
            _ => {}
        }
        let f = match fraction {
            Some(f) => f.clamp(0.0, 1.0) as f64,
            None => self.clock.map_or(0.0, |(_, t)| ((now - t) * self.rate).clamp(0.0, self.burst as f64)),
        };
        steps as f64 + f
    }
    /// This frame's pose from the slot's request (`None`: the stock camera), at render time `t`
    /// with `steps` done.
    pub fn update(&mut self, set: Option<&Set>, steps: u64, t: f64) -> Option<Pose> {
        let Some(set) = set else {
            *self = View { clock: self.clock, rate: self.rate, burst: self.burst, last_mouse: self.last_mouse, lock_seen: self.lock_seen, lock_escaped: self.lock_escaped, locked: self.locked, ..View::default() };
            return None;
        };
        if set.seq != self.seen {
            self.seen = set.seq;
            self.stock = false;
            let r = &set.request;
            let now = self.shown;
            let (yaw, pitch) = self.look.map(|l| (l.yaw, l.pitch)).or(now.map(|p| (p.yaw, p.pitch))).unwrap_or((0.0, 0.0));
            let mut to = Pose::of(r, yaw, pitch);
            to.pitch = to.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
            self.look = match r.mode {
                Mode::Look => Some(Look { yaw: to.yaw, pitch: to.pitch.clamp(r.pitch_min, r.pitch_max), sensitivity: r.sensitivity, min: r.pitch_min, max: r.pitch_max }),
                Mode::Fixed => None,
            };
            let gap = self.last_arrival.map(|a| steps.saturating_sub(a));
            self.last_arrival = Some(steps);
            // (A stream of requests: each blends over the gap to the next, so co-op's bursts and
            // fast forward stay smooth.)
            let b = r.blend_ticks as f64;
            let stream = gap.filter(|g| *g > 0 && (*g as f64) <= 30.0f64.max(b));
            self.span = if b == 0.0 { 0.0 } else { stream.map_or(b, |g| b.max(g as f64)) };
            // A stream whose gap sets the span blends from the previous target: starting from the
            // pose shown made no progress when requests came every frame and co-op's render time
            // restarted at each new step (the camera stood still). A longer blend in a stream
            // starts one gap in, so it closes in a bit each request.
            let (from, lead) = match stream {
                Some(g) if b <= g as f64 => (self.to.or(now), 0.0),
                Some(g) => (now, g as f64),
                None => (now, 0.0),
            };
            self.from = if self.span == 0.0 { None } else { from };
            self.to = Some(to);
            self.start = steps as f64 - lead;
        }
        let to = self.to?;
        let mut pose = match self.from {
            Some(from) if self.span > 0.0 => Pose::lerp(&from, &to, ((t - self.start) / self.span) as f32),
            _ => to,
        };
        if let Some(l) = self.look { pose.yaw = l.yaw; pose.pitch = l.pitch; }
        self.shown = Some(pose);
        (!self.stock).then_some(pose)
    }
    /// The pointer's movement this frame (logical pixels): from the pinned `centre` while locked,
    /// else from its last position; nothing across a lock's end or a gap (`last_mouse` `None`).
    pub fn pointer_delta(&mut self, pos: (f32, f32), centre: (f32, f32)) -> (f32, f32) {
        let d = if self.locked {
            (pos.0 - centre.0, pos.1 - centre.1)
        } else if let Some(r) = self.resync {
            if pos != r { self.resync = None; }
            (0.0, 0.0)
        } else {
            self.last_mouse.map_or((0.0, 0.0), |l| (pos.0 - l.0, pos.1 - l.1))
        };
        self.last_mouse = Some(pos);
        d
    }
    /// A mod camera is (or was until this frame) in use.
    pub fn engaged(&self) -> bool { self.to.is_some() }
    /// The lock wanted now: the slot's request, not escaped since it arrived.
    pub fn lock_wanted(&mut self, lock: Option<&Lock>) -> bool {
        let Some(l) = lock else { self.lock_escaped = false; return false };
        if l.seq != self.lock_seen { self.lock_seen = l.seq; self.lock_escaped = false; }
        !self.lock_escaped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::vec2;
    fn req(json: &str) -> Request { serde_json::from_str(json).unwrap() }
    #[test]
    fn mod_camera_forward_signs() {
        // Yaw 0 looks toward +z, 90 toward +x; pitch up is +y.
        assert!((forward(0.0, 0.0) - vec3(0.0, 0.0, 1.0)).length() < 1e-6);
        assert!((forward(90.0, 0.0) - vec3(1.0, 0.0, 0.0)).length() < 1e-6);
        assert!((forward(-90.0, 0.0) - vec3(-1.0, 0.0, 0.0)).length() < 1e-6);
        assert!(forward(0.0, 30.0).y > 0.49 && forward(0.0, -30.0).y < -0.49);
        // The rendered view agrees: a point ahead projects to the middle, one to the right of the
        // look direction to the right, one above upward (NDC).
        let pose = Pose { eye: vec3(0.0, 10.0, 0.0), yaw: 90.0, pitch: 0.0, fov: 60.0, near: 1.0, far: 1000.0 };
        let m = pose.matrix(1.5);
        let ndc = |p: Vec3| m.project_point3(crate::render3d::gl(p.x, p.y, p.z));
        assert!(ndc(vec3(50.0, 10.0, 0.0)).truncate().length() < 1e-4);
        assert!(ndc(vec3(50.0, 10.0, -10.0)).x > 0.1, "yaw 90 looks along +x: -z is on the right");
        assert!(ndc(vec3(50.0, 20.0, 0.0)).y > 0.1);
        // Look: mouse right turns right (yaw up), mouse up (dy < 0) looks up.
        let mut l = Look { yaw: 170.0, pitch: 0.0, sensitivity: 1.0, min: -10.0, max: 20.0 };
        l.turn(20.0, -50.0);
        assert_eq!((l.yaw, l.pitch), (-170.0, 20.0));
        let (right, up, _) = pose.basis();
        assert!((right - crate::render3d::gl(0.0, 0.0, -1.0)).length() < 1e-5 && (up - Vec3::Y).length() < 1e-5);
    }
    /// A map point under a mod camera: to the screen and picked back to the same point (the
    /// stock camera's round trip is `RRBTD6_VIEWPORT_CHECK`'s); behind the eye is off screen,
    /// the sky no pick.
    #[test]
    fn mod_camera_picking_round_trip() {
        use crate::render3d::{pick_ground_m, to_screen_m};
        let frame = macroquad::prelude::Rect::new(100.0, 50.0, 900.0, 600.0);
        for pose in [
            Pose { eye: vec3(0.0, 60.0, -200.0), yaw: 0.0, pitch: -20.0, fov: 60.0, near: 1.0, far: 5000.0 },
            Pose { eye: vec3(40.0, 8.0, 10.0), yaw: 135.0, pitch: -10.0, fov: 90.0, near: 0.5, far: 3000.0 },
        ] {
            let m = pose.matrix(frame.w / frame.h);
            let mut seen = 0;
            for p in [[0.0, 0.0], [-100.0, 60.0], [100.0, -60.0], [55.5, 12.25], [80.0, -40.0], [-30.0, -120.0]] {
                let s = to_screen_m(m, true, frame, [p[0], 0.0, p[1]]);
                if !frame.contains(s) { continue; }
                seen += 1;
                let back = pick_ground_m(m, frame, s).expect("on the ground in view");
                assert!((back[0] - p[0]).abs() < 0.05 && (back[1] - p[1]).abs() < 0.05, "{pose:?}: {p:?} -> {s:?} -> {back:?}");
            }
            assert!(seen >= 2, "{pose:?}: {seen} in view");
            // Behind the eye: far off screen.
            let f = forward(pose.yaw, pose.pitch);
            let behind = pose.eye - vec3(f.x, 0.0, f.z) * 50.0;
            assert!(!frame.contains(to_screen_m(m, true, frame, [behind.x, 0.0, behind.z])));
        }
        // Looking up: the top of the view is sky.
        let up = Pose { eye: vec3(0.0, 10.0, 0.0), yaw: 0.0, pitch: 30.0, fov: 60.0, near: 1.0, far: 5000.0 };
        assert_eq!(pick_ground_m(up.matrix(1.5), frame, vec2(550.0, 60.0)), None);
    }
    #[test]
    fn mod_camera_commands_validate_and_clamp() {
        let r = req(r#"{"eye":[0,50,-120]}"#);
        assert!(r.valid());
        assert_eq!((r.yaw, r.fov, r.near, r.far, r.blend_ticks, r.mode, r.player), (None, 60.0, 1.0, 5000.0, 1, Mode::Fixed, None));
        let c = req(r#"{"eye":[5000,-500,-9000],"yaw":540,"pitch":120,"fov":200,"near":0,"far":0.5,"blend_ticks":100000,"sensitivity":99}"#).clamped();
        assert_eq!(c.eye, [BOX_XZ, BOX_Y.0, -BOX_XZ]);
        assert_eq!((c.yaw, c.pitch, c.fov, c.near, c.far, c.blend_ticks, c.sensitivity), (Some(180.0), Some(89.0), 120.0, 0.01, 1.01, 600, 10.0));
        let c = req(r#"{"eye":[0,0,0],"mode":"look","pitch":-60,"pitch_min":-30,"pitch_max":-50}"#).clamped();
        assert_eq!((c.pitch_min, c.pitch_max, c.pitch), (-30.0, -30.0, Some(-30.0)));
        assert!(!req(r#"{"eye":[0,0,0],"player":4}"#).valid());
        let mut bad = r.clone();
        bad.yaw = Some(f32::NAN);
        assert!(!bad.valid());
        assert!(serde_json::from_str::<Request>(r#"{"eye":[0,0,0],"zoom":2}"#).is_err(), "unknown field");
        // The SDK's text (`tools/modsdk-rs`, test camera_json), through the command path.
        let sdk = r#"{"op":"camera","eye":[1.5,20,-3],"fov":60,"near":1,"far":5000,"blend_ticks":0,"yaw":90,"player":1,"mode":"look","sensitivity":0.2,"pitch_min":-60,"pitch_max":70}"#;
        let c = crate::mod_runtime::parse_camera(sdk).expect("a camera command");
        assert_eq!((c.eye, c.yaw, c.player, c.blend_ticks, c.mode, c.sensitivity, c.pitch_min), ([1.5, 20.0, -3.0], Some(90.0), Some(1), 0, Mode::Look, 0.2, -60.0));
        assert!(serde_json::from_str::<Request>(r#"{"eye":[0,0,0],"mode":"orbit"}"#).is_err());
        // The store: per slot, all by default; reset; a disabled owner's go.
        let mut s = Store::default();
        s.camera("a", &r);
        s.camera("b", &req(r#"{"eye":[1,2,3],"player":2}"#));
        assert!(s.cameras.iter().all(Option::is_some));
        assert_eq!(s.cameras[2].as_ref().unwrap().owner, "b");
        s.lock("b", true, Some(1));
        s.retain(|o| o != "b");
        assert!(s.cameras[2].is_none() && s.cameras[0].is_some() && s.locks[1].is_none());
        s.reset(None);
        assert!(s.cameras.iter().all(Option::is_none));
    }
    #[test]
    fn mod_camera_interpolates_by_step_fraction() {
        let set = |seq: u64, json: &str| Set { request: req(json).clamped(), seq, owner: "m".into() };
        let mut v = View::default();
        // The first request snaps.
        let p = v.update(Some(&set(1, r#"{"eye":[0,10,0],"yaw":0}"#)), 10, 10.0).unwrap();
        assert_eq!((p.eye, p.yaw), (vec3(0.0, 10.0, 0.0), 0.0));
        // One a step (blend 1): a step behind, the frame's fraction of the way.
        let a = set(2, r#"{"eye":[10,10,0],"yaw":350}"#);
        let p = v.update(Some(&a), 11, 11.25).unwrap();
        assert!((p.eye.x - 2.5).abs() < 1e-4 && (p.yaw - -2.5).abs() < 1e-4, "{p:?}: yaw the short way");
        let p = v.update(Some(&a), 11, 11.75).unwrap();
        assert!((p.eye.x - 7.5).abs() < 1e-4);
        assert_eq!(v.update(Some(&a), 12, 12.0).unwrap().eye.x, 10.0);
        // A request every 6 steps (co-op's frames) blends over the 6.
        let b = set(3, r#"{"eye":[16,10,0]}"#);
        v.update(Some(&b), 17, 17.0);
        let p = v.update(Some(&b), 17, 17.0 + 3.0).unwrap();
        assert!((p.eye.x - 13.0).abs() < 1e-4, "{p:?}");
        assert_eq!(p.yaw, -10.0, "no yaw: the current one");
        // blend_ticks 0 snaps.
        let p = v.update(Some(&set(4, r#"{"eye":[100,10,0],"blend_ticks":0}"#)), 18, 18.5).unwrap();
        assert_eq!(p.eye.x, 100.0);
        // Look mode: the look owns yaw / pitch until a request sets them.
        let p = v.update(Some(&set(5, r#"{"eye":[100,10,0],"mode":"look","pitch":10}"#)), 19, 19.0).unwrap();
        assert_eq!((p.yaw, p.pitch), (-10.0, 10.0));
        v.look.as_mut().unwrap().turn(100.0, 0.0);
        let p = v.update(Some(&set(6, r#"{"eye":[110,10,0],"mode":"look"}"#)), 20, 20.0).unwrap();
        assert!((p.yaw - 5.0).abs() < 1e-4, "kept: {p:?}");
        // A request every step, each arriving on the frame the count changes (co-op's render time
        // is exactly the step count then): the camera still moves, a step behind.
        let mut s = View::default();
        for k in 0..5u64 {
            let p = s.update(Some(&set(10 + k, &format!(r#"{{"eye":[{},10,0]}}"#, k * 10))), 30 + k, (30 + k) as f64).unwrap();
            assert_eq!(p.eye.x, (k.saturating_sub(1) * 10) as f32, "step {k}");
        }
        // A 60-step blend in such a stream closes in by a gap each request.
        let mut s = View::default();
        s.update(Some(&set(1, r#"{"eye":[0,10,0]}"#)), 40, 40.0);
        let p = s.update(Some(&set(2, r#"{"eye":[60,10,0],"blend_ticks":60}"#)), 41, 41.0).unwrap();
        assert!((p.eye.x - 1.0).abs() < 1e-4, "{p:?}");
        // Co-op's clock: steps in bursts of 6 every 0.1 s.
        let mut c = View::default();
        assert_eq!(c.render_time(0, None, 0.0), 0.0);
        assert_eq!(c.render_time(6, None, 0.1), 6.0);
        assert!((c.render_time(6, None, 0.15) - 9.0).abs() < 1e-6);
        assert_eq!(c.render_time(6, None, 0.5), 12.0, "at most the burst ahead");
        // Reset: back to the stock camera.
        assert!(v.update(None, 21, 21.0).is_none() && v.look.is_none());
    }
    #[test]
    fn a_repeated_pointer_lock_does_not_undo_escape() {
        let (mut store, mut view) = (Store::default(), View::default());
        store.lock("m:s", true, Some(0));
        assert!(view.lock_wanted(store.locks[0].as_ref()));
        view.lock_escaped = true;
        // The script asks again every tick: still the lock the player escaped.
        for _ in 0..3 { store.lock("m:s", true, Some(0)); }
        assert!(!view.lock_wanted(store.locks[0].as_ref()));
        // Off and on again is a new lock, and so is another script's.
        store.lock("m:s", false, Some(0));
        assert!(!view.lock_wanted(store.locks[0].as_ref()));
        store.lock("m:s", true, Some(0));
        assert!(view.lock_wanted(store.locks[0].as_ref()));
        view.lock_escaped = true;
        store.lock("other:s", true, Some(0));
        assert!(view.lock_wanted(store.locks[0].as_ref()));
    }
}

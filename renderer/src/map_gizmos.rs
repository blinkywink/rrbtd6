//! MapGizmos: map machines bought from their area's popup (UnityToSimulation.OnInteractWithGizmo_Impl
//! @0x1807dfc70 -> MapGizmo.OnInteract @0x1812a6810, each behaviour's OnInteract). The gizmo's
//! cost is its first behaviour's GetActivateCost above 0 (MapGizmo.GetActivateCost @0x1812a5780);
//! it is interactable while every behaviour is (@0x1812a61f0). Its activate / deactivate actions are
//! sounds, animations and scrolling textures only (the view's).
//!
//! Workshop (VERIFIED-DECOMP):
//! - GetActivateCost (@0x1812b8c40, both): firstUseCost before any use, else
//!   ((GetCurrentRound / roundsPerCostTier + 1) x roundCost + costPerTimesUsed x timesActivated) x
//!   costMultiplier (1), as an int.
//! - OnInteract (@0x1812b9140 / @0x1812d1b30): while not active and the cash covers it, RemoveCash, Activate.
//! - IsInteractable: not active.
//! - PowerCore.Activate (@0x1812b8910): normalPaths off, extendedPaths on (Map.ChangePathActiveness,
//!   UpdateActivePaths); activatedUntilFrame = roundTime + durationFrames; timesActivated + 1.
//!   Process (@0x1812b91e0): from roundTime >= activatedUntilFrame, inactive, the paths back.
//! - ReverseMotor.Activate (@0x1812d1480): Map.mapWideBloonSpeed kept, set to globalMapSpeedSet; the
//!   same timing; Process (@0x1812d1bd0) puts the speed back.
//! TrickyTracks trains (VERIFIED-DECOMP; `train_*` below):
//! - TrickyTracksTrainController: GetActivateCost (@0x1812b6b10) cost + costIncrease x trainSentCount;
//!   IsInteractable (@0x18052be90) false, IsDisabled (@0x180527790) true, OnInteract (@0x180516ff0)
//!   nothing: the controller's own popup refuses.
//! - TrickyTracksTrainSender: GetActivateCost (@0x1812b79a0) the controller's; IsInteractable
//!   (@0x1812b7b90) not the controller's inCooldown; OnInteract (@0x1812b7be0) the controller's
//!   SendTrain (@0x1812b73d0) with its senderIndex and track.
//! RRBTD6_NO_GIZMOS: nothing is bought. RRBTD6_NO_TRAINS: trains are neither bought nor sent.

use super::map_logic::Action;
use super::Game;
use serde::Deserialize;

/// .NET "N0" in English: digits grouped by threes with commas.
fn n0(v: i64) -> String {
    let d = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in d.chars().enumerate() {
        if k > 0 && (d.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0 { format!("-{out}") } else { out }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[allow(dead_code)]
pub struct GizmoDef {
    pub id: i64,
    /// Its GameObject's name (MapGizmoModel "MapGizmoModel_<name>").
    pub name: String,
    /// The Area its popup opens from.
    #[serde(default)]
    pub area: i64,
    #[serde(default)]
    pub behaviors: Vec<GizmoBehavior>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum GizmoBehavior {
    PowerCore { duration: f32, first: i32, round_cost: i32, tier: i32, per_use: i32, #[serde(default)] normal: Vec<i64>, #[serde(default)] extended: Vec<i64> },
    ReverseMotor { duration: f32, first: i32, round_cost: i32, tier: i32, per_use: i32, speed: f32 },
    /// DarkDungeonsStatue + its CreateTowerAction.
    Statue { cost: i32, tower: String, at: Option<[f32; 2]>, #[serde(default)] at_rev: Option<[f32; 2]>, #[serde(default)] force: bool, #[serde(default)] delay: i64, #[serde(default)] rot: f32 },
    /// TrickyTracksTrainController: the train projectile (game.json map_projectiles), delay / wait /
    /// cooldown in seconds, cost and costIncrease.
    TrainController { proj: String, delay: f32, wait: f32, cooldown: f32, cost: i32, cost_increase: i32 },
    /// TrickyTracksTrainSender: senderIndex and its track (Unity world points).
    TrainSender { index: i32, track: Vec<[f32; 3]> },
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct GizmoState {
    pub times: i32,
    pub active: bool,
    pub until: i64,
    pub speed_before: f32,
    /// CreateTowerActionSimBehavior.releaseAt (elapsed frames; -1 none).
    pub release_at: Option<i64>,
    /// TrickyTracksTrainController (`active` is its inCooldown, `times` trainSentCount):
    /// lastSentTrainFrames (roundTime), sendingTrain, waiting, senderIndex, trackPathToSend.
    pub last_sent: i64,
    pub sending: bool,
    pub waiting: bool,
    pub sender: i32,
    pub track: Vec<[f32; 3]>,
}

impl Game {
    pub fn gizmo_count(&self) -> usize {
        self.logic.def.gizmos.len()
    }

    #[allow(dead_code)]
    pub fn gizmo(&self, i: usize) -> Option<&GizmoDef> {
        self.logic.def.gizmos.get(i)
    }

    fn behavior_cost(&self, b: &GizmoBehavior, st: &GizmoState) -> i32 {
        match b {
            GizmoBehavior::PowerCore { first, round_cost, tier, per_use, .. } | GizmoBehavior::ReverseMotor { first, round_cost, tier, per_use, .. } => {
                if st.times == 0 {
                    *first
                } else {
                    ((self.round as i32 / (*tier).max(1) + 1) * round_cost + per_use * st.times) as f32 as i32
                }
            }
            // DarkDungeonsStatue.GetActivateCost (@0x1812a4240): cost x costMultiplier (1).
            GizmoBehavior::Statue { cost, .. } => *cost,
            // TrickyTracksTrainController.GetActivateCost (@0x1812b6b10): (int)(trainSentCount x
            // costIncrease + cost); a sender's is its controller's (@0x1812b79a0).
            GizmoBehavior::TrainController { cost, cost_increase, .. } => (st.times as f32 * *cost_increase as f32 + *cost as f32) as i32,
            GizmoBehavior::TrainSender { .. } => match self.train_controller() {
                Some((i, k)) => self.behavior_cost(&self.logic.def.gizmos[i].behaviors[k], &self.logic.gizmos[i][k]),
                None => 0,
            },
            GizmoBehavior::Other => 0,
        }
    }

    /// TrickyTracksTrainSender.CacheController: the map's TrickyTracksTrainController (gizmo,
    /// behaviour).
    fn train_controller(&self) -> Option<(usize, usize)> {
        self.logic.def.gizmos.iter().enumerate().find_map(|(i, g)| g.behaviors.iter().position(|b| matches!(b, GizmoBehavior::TrainController { .. })).map(|k| (i, k)))
    }

    /// MapGizmo.GetActivateCost.
    pub fn gizmo_cost(&self, i: usize) -> i32 {
        let Some(g) = self.logic.def.gizmos.get(i) else { return 0 };
        g.behaviors.iter().enumerate().map(|(k, b)| self.behavior_cost(b, &self.logic.gizmos[i][k])).find(|&c| c > 0).unwrap_or(0)
    }

    /// Dark Dungeons' statue: its popup wants both fires lit (main.rs times them).
    pub fn gizmo_needs_fires(&self, i: usize) -> bool {
        self.logic.def.gizmos.get(i).is_some_and(|g| g.behaviors.iter().any(|b| matches!(b, GizmoBehavior::Statue { .. })))
    }

    /// MapGizmo.IsInteractable.
    pub fn gizmo_interactable(&self, i: usize) -> bool {
        let Some(g) = self.logic.def.gizmos.get(i) else { return false };
        g.behaviors.iter().enumerate().all(|(k, b)| match b {
            GizmoBehavior::Other => true,
            // (DarkDungeonsStatue.IsInteractable @0x1812a46c0 also wants both fires lit within
            // their durations, on Time.realtimeSinceStartup: the popup's, not the sim's.)
            GizmoBehavior::Statue { .. } => !self.logic.gizmos[i][k].active && self.logic.gizmos[i][k].times == 0,
            GizmoBehavior::TrainController { .. } => false,
            // (Its second check, through Simulation +0x2a8 (+0xa0), is true while that is unset;
            // not modelled.)
            GizmoBehavior::TrainSender { .. } => self.train_controller().is_some_and(|(c, ck)| !self.logic.gizmos[c][ck].active),
            _ => !self.logic.gizmos[i][k].active,
        })
    }

    /// How many times each Dark Dungeons fire was lit, and its last duration (seconds of real time):
    /// the statue's popup times them (DarkDungeonsStatue.AreAllFiresActive @0x1812a4110).
    pub fn statue_fires(&self) -> [(u32, f32); 2] {
        self.logic.statue_fires
    }

    /// The popup's button (MapGizmoToSimulation.GetButtonText @0x1807eeab0: the first behaviour's
    /// non-empty GetDisplayMessage). Workshop (@0x1812b8cb0): active, "Time remaining" with the
    /// seconds left; else "WorkshopTrackExtensions" / "WorkshopReverseMotor" + " $" + the cost.
    /// Statue (@0x1812a4270): "DarkDungeonsStatueActivate" with the cost as N0. (`loc` gives a key's
    /// text.)
    pub fn gizmo_button_text(&self, i: usize, loc: &dyn Fn(&str) -> Option<String>) -> String {
        let Some(g) = self.logic.def.gizmos.get(i) else { return String::new() };
        for (k, b) in g.behaviors.iter().enumerate() {
            let st = &self.logic.gizmos[i][k];
            let cost = self.behavior_cost(b, st);
            let key = match b {
                GizmoBehavior::PowerCore { .. } => "WorkshopTrackExtensions",
                GizmoBehavior::ReverseMotor { .. } => "WorkshopReverseMotor",
                GizmoBehavior::Statue { .. } => {
                    let n = n0(cost as i64);
                    return loc("DarkDungeonsStatueActivate").map(|s| s.replace("{0}", &n)).unwrap_or_else(|| format!("Activate Statue: ${n}"));
                }
                // TrickyTracksTrainController.GetDisplayMessage (@0x1812b6b90): not in cooldown,
                // "TrickyTracksTrain" + " $" + the cost; else "TimeRemaining" with CurrentTime (its
                // getter not decompiled: STAND-IN P-GIZMOSECS, the cooldown's seconds left rounded
                // up). A sender shows its controller's (@0x1812b79e0).
                GizmoBehavior::TrainController { .. } | GizmoBehavior::TrainSender { .. } => {
                    let Some((ci, ck)) = self.train_controller() else { continue };
                    let cst = &self.logic.gizmos[ci][ck];
                    if cst.active {
                        let GizmoBehavior::TrainController { cooldown, .. } = &self.logic.def.gizmos[ci].behaviors[ck] else { continue };
                        let now = self.round_clock - self.round_active as i64;
                        let left = (*cooldown * 60.0) as i64 - (now - cst.last_sent);
                        let secs = (left.max(0) as f32 / 60.0).ceil() as i64;
                        return loc("TimeRemaining").map(|s| s.replace("{0}", &secs.to_string())).unwrap_or_else(|| format!("Time remaining: {secs}"));
                    }
                    let cost = self.behavior_cost(&self.logic.def.gizmos[ci].behaviors[ck], cst);
                    return format!("{} ${cost}", loc("TrickyTracksTrain").unwrap_or_else(|| "Send Train:".into()));
                }
                GizmoBehavior::Other => continue,
            };
            if st.active {
                // ((activatedUntilFrame - roundTime) / 60, rounded up: STAND-IN P-GIZMOSECS, the
                // rounding call @0x1804c5020 not identified.)
                let secs = ((st.until - self.round_clock).max(0) as f32 / 60.0).ceil() as i64;
                return loc("Time remaining").map(|s| s.replace("{0}", &secs.to_string())).unwrap_or_else(|| format!("Time remaining: {secs}"));
            }
            return format!("{} ${cost}", loc(key).unwrap_or_else(|| key.to_string()));
        }
        String::new()
    }

    /// The gizmo whose area contains `p` (its popup).
    pub fn gizmo_at(&self, p: [f32; 2]) -> Option<usize> {
        self.logic.def.gizmos.iter().position(|g| g.area != 0 && self.logic.pool.iter().any(|a| a.id == g.area && Self::in_area(p, a)))
    }

    /// MapGizmo.OnInteract: each behaviour's OnInteract. True when something was bought.
    pub fn buy_gizmo(&mut self, i: usize) -> bool {
        if env_flag!("RRBTD6_NO_GIZMOS") || i >= self.logic.def.gizmos.len() {
            return false;
        }
        let mut any = false;
        for k in 0..self.logic.def.gizmos[i].behaviors.len() {
            let b = self.logic.def.gizmos[i].behaviors[k].clone();
            if matches!(b, GizmoBehavior::Other | GizmoBehavior::TrainController { .. }) || self.logic.gizmos[i][k].active {
                continue;
            }
            if let GizmoBehavior::TrainSender { index, track } = &b {
                any |= self.train_send(*index, track);
                continue;
            }
            let cost = self.behavior_cost(&b, &self.logic.gizmos[i][k]) as f64;
            if self.cash < cost {
                continue;
            }
            self.cash -= cost;
            self.gizmo_activate(i, k);
            any = true;
        }
        any
    }

    fn gizmo_activate(&mut self, i: usize, k: usize) {
        let b = self.logic.def.gizmos[i].behaviors[k].clone();
        // The bridge queue runs as Simulate starts, before roundTime moves on for the frame; the
        // clone's round_clock as a step starts is already the frame's (its logic runs before the
        // increment). Recording map_workshop_powercore_tw: the ReverseMotor bought for rt 1800
        // slows 1799 frames (speed back at rt 3599). RRBTD6_NO_GIZMO_CLOCK: the frame's clock.
        let now = self.round_clock - (self.round_active && !env_flag!("RRBTD6_NO_GIZMO_CLOCK")) as i64;
        match b {
            GizmoBehavior::PowerCore { duration, normal, extended, .. } => {
                for id in normal {
                    self.logic_action(Action::Path { id, active: false });
                }
                for id in extended {
                    self.logic_action(Action::Path { id, active: true });
                }
                let st = &mut self.logic.gizmos[i][k];
                st.active = true;
                st.until = now + (duration * 60.0).round() as i64;
                st.times += 1;
            }
            // DarkDungeonsStatue.OnInteract (@0x1812a47e0): isActive, then CreateTowerAction.PerformAction
            // (@0x1812bac50 -> CreateTowerActionSimBehavior.PerformAction @0x18124ac50): with
            // forceReleaseMarker the destination is the marker; releaseAt = delayFrames + the elapsed
            // clock (sim+0x30), the tower made in Process (@0x18124b230) once releaseAt <= it
            // (TowerManager.CreateTower, free). Recording map_darkdungeons_statue_tw: DungeonStatue
            // at (0, -75.5) from rt 348, bought for 301.
            GizmoBehavior::Statue { delay, .. } => {
                let at = self.steps as i64 + delay;
                let st = &mut self.logic.gizmos[i][k];
                st.active = true;
                st.times += 1;
                st.release_at = Some(at);
            }
            GizmoBehavior::ReverseMotor { duration, speed, .. } => {
                let before = self.map_speed;
                self.map_speed = speed;
                let st = &mut self.logic.gizmos[i][k];
                st.active = true;
                st.speed_before = before;
                st.until = now + (duration * 60.0).round() as i64;
                st.times += 1;
            }
            GizmoBehavior::TrainController { .. } | GizmoBehavior::TrainSender { .. } | GizmoBehavior::Other => {}
        }
    }

    /// TrickyTracksTrainController.SendTrain (VERIFIED-DECOMP @0x1812b73d0): the cost
    /// (GetActivateCost) against the cash, else nothing; (birds scattered once: the view's);
    /// RemoveCash; senderIndex; (the gizmos' activate actions: signals and a sound);
    /// trackPathToSend = the track; trainSentCount + 1; lastSentTrainFrames = roundTime
    /// (Simulation +0x38); sendingTrain, waiting and inCooldown set. (No cooldown check here: that
    /// is the sender's IsInteractable, the popup's.)
    fn train_send(&mut self, index: i32, track: &[[f32; 3]]) -> bool {
        if env_flag!("RRBTD6_NO_TRAINS") {
            return false;
        }
        let Some((i, k)) = self.train_controller() else { return false };
        let cost = self.behavior_cost(&self.logic.def.gizmos[i].behaviors[k], &self.logic.gizmos[i][k]) as f64;
        if self.cash < cost {
            return false;
        }
        self.cash -= cost;
        // (roundTime as the bridge queue runs: see gizmo_activate.)
        let now = self.round_clock - (self.round_active && !env_flag!("RRBTD6_NO_GIZMO_CLOCK")) as i64;
        let st = &mut self.logic.gizmos[i][k];
        st.sender = index;
        st.track = track.to_vec();
        st.times += 1;
        st.last_sent = now;
        st.sending = true;
        st.waiting = true;
        st.active = true;
        true
    }

    /// TrickyTracksTrainController.Process (VERIFIED-DECOMP @0x1812b7070), on roundTime -
    /// lastSentTrainFrames: past delayFrames ((int)(delay x 60), model .ctor @0x181497830) with
    /// sendingTrain, CreateTrain; past delayFrames + waitFrames with waiting, waiting off
    /// (DeActivate: the view's); past cooldownFrames, inCooldown off (RefreshCooldowns: the view's).
    /// HYPOTHESIS P-TRAINPROC: the controller's Process runs with the map's other behaviours after
    /// the projectiles have moved (where EmitProjectileAction.Process runs, `logic_emit_process`),
    /// on that frame's roundTime: recording map_trickytracks_train_tw, the train bought for rt 200
    /// is at the track's first point at rt 261 and moves from 262. RRBTD6_TRAIN_EARLY: with the
    /// other gizmos, before the towers (the train then moves on its first frame).
    pub(crate) fn trains_process(&mut self) {
        if env_flag!("RRBTD6_TRAIN_EARLY") {
            return;
        }
        for i in 0..self.logic.def.gizmos.len() {
            for k in 0..self.logic.def.gizmos[i].behaviors.len() {
                if matches!(self.logic.def.gizmos[i].behaviors[k], GizmoBehavior::TrainController { .. }) {
                    self.train_process(i, k);
                }
            }
        }
    }

    fn train_process(&mut self, i: usize, k: usize) {
        let GizmoBehavior::TrainController { proj, delay, wait, cooldown, .. } = self.logic.def.gizmos[i].behaviors[k].clone() else { return };
        let frames = |s: f32| (s * 60.0) as i64;
        // (roundTime: after this frame's increment here, the clone's round_clock less one; see
        // gizmo_activate.)
        let now = if env_flag!("RRBTD6_TRAIN_EARLY") { self.round_clock } else { self.round_clock - self.round_active as i64 };
        let since = now - self.logic.gizmos[i][k].last_sent;
        if frames(delay) < since && self.logic.gizmos[i][k].sending {
            self.logic.gizmos[i][k].sending = false;
            let track = self.logic.gizmos[i][k].track.clone();
            self.train_create(&proj, &track);
        }
        let st = &mut self.logic.gizmos[i][k];
        if frames(delay) + frames(wait) < since && st.waiting {
            st.waiting = false;
        }
        if frames(cooldown) < since {
            st.active = false;
        }
    }

    /// TrickyTracksTrainController.CreateTrain (VERIFIED-DECOMP @0x1812b6450): the
    /// trainProjectileModel made by the map (no tower, no emission) at the track's first point
    /// (GetTrainTrackPointsArray's (-x, -z, y), x negated again: (x, -z, y), the clone's (x, z) at
    /// height y); then its FollowPath start position Vector3.zero (Vector3 .cctor @0x181288320,
    /// static +0x3c) and rotation 0 (+0x230), and FollowPath.SetPath (@0x180fe3af0) of the track,
    /// x negated again: the path is the track in world space. (Its display rotation towards the
    /// last point is the view's.) The clone emits it with a SingleEmission (`proj`'s) and gives it
    /// the track as its path in the clone's mirrored path frame (FollowPath in game.rs: a point
    /// (-x, -z) walks to the clone's (x, z) from origin 0 at rotation 0).
    fn train_create(&mut self, proj: &str, track: &[[f32; 3]]) {
        let Some(mp) = self.map_projectiles.get(proj).cloned() else { return };
        let Some(first) = track.first() else { return };
        let mut spec = mp.projectile.clone();
        if let Some(p) = spec.path.as_mut() {
            p.points = track.iter().map(|q| [-q[0], -q[2]]).collect();
        }
        let start = self.projectiles.len();
        let saved = (self.emit_rot, self.emit_z);
        self.emit_rot = None;
        self.emit_z = first[1];
        self.emit(&crate::game::Origin::Tower, [first[0], first[2]], 0.0, &mp.emission, &spec, None, [0; 3], 0);
        (self.emit_rot, self.emit_z) = saved;
        for pr in &mut self.projectiles[start..] {
            pr.origin = [0.0, 0.0];
            pr.grot = Some(0.0);
        }
    }

    /// The behaviours' Process, each frame.
    pub(super) fn gizmos_process(&mut self) {
        for i in 0..self.logic.def.gizmos.len() {
            for k in 0..self.logic.def.gizmos[i].behaviors.len() {
                if matches!(self.logic.def.gizmos[i].behaviors[k], GizmoBehavior::TrainController { .. }) {
                    if env_flag!("RRBTD6_TRAIN_EARLY") {
                        self.train_process(i, k);
                    }
                    continue;
                }
                let st = self.logic.gizmos[i][k].clone();
                if let (Some(at), GizmoBehavior::Statue { tower, at: p, at_rev, force, rot, .. }) = (st.release_at, &self.logic.def.gizmos[i].behaviors[k]) {
                    if at <= self.steps as i64 {
                        self.logic.gizmos[i][k].release_at = None;
                        // (Without forceReleaseMarker the game picks a spot near the track from shuffled
                        // offsets (CalculatePossibleOffsets / CheckPositions): STAND-IN P-CREATETOWERSPOT,
                        // the marker. No map in 58.2 does so.)
                        let _ = force;
                        let p = if self.logic.reversed { at_rev.or(*p) } else { *p };
                        let def = self.tower_defs.iter().position(|(n, _)| n == tower);
                        let rot = *rot;
                        if let (Some(p), Some(def)) = (p, def) {
                            if self.place_at(def, p, false) {
                                // TowerManager.CreateTower's rotation: the model's rotationY
                                // (recording map_darkdungeons_statue_tw: W 1279 at 180, its light
                                // emitted heading (0, -1)).
                                let t = self.towers.len() - 1;
                                self.towers[t].game_rot = Some(rot);
                                // HYPOTHESIS P-CREATETOWERLATE: the new tower first acts the next
                                // frame (the same recording: made at rt 348 with its W line's
                                // lastEmission still int.MinValue, it fires at 349; the sim
                                // behaviours' Process after the process list's towers, INFERRED).
                                // RRBTD6_NO_CREATETOWERLATE.
                                if !env_flag!("RRBTD6_NO_CREATETOWERLATE") {
                                    let id = self.towers[t].id;
                                    self.late_made.push(id);
                                }
                            }
                        }
                    }
                    continue;
                }
                if !st.active || self.round_clock < st.until {
                    continue;
                }
                self.logic.gizmos[i][k].active = false;
                match self.logic.def.gizmos[i].behaviors[k].clone() {
                    GizmoBehavior::PowerCore { normal, extended, .. } => {
                        for id in normal {
                            self.logic_action(Action::Path { id, active: true });
                        }
                        for id in extended {
                            self.logic_action(Action::Path { id, active: false });
                        }
                    }
                    GizmoBehavior::ReverseMotor { .. } => self.map_speed = st.speed_before,
                    GizmoBehavior::Statue { .. } | GizmoBehavior::TrainController { .. } | GizmoBehavior::TrainSender { .. } | GizmoBehavior::Other => {}
                }
            }
        }
    }
}

//! Boss events (gameType BossBloon): BossBloonManager and the boss bloons' behaviours
//! (game/bosses.json, crate::boss_logic). docs/dev/BOSSES.md has what is known and what's left.

use super::*;

/// A boss event game (InGameData.SetupBoss -> GameModel; Spawner.Init makes a BossBloonManager for
/// gameType BossBloon): the family, elite, BossGameData.spawnRounds, and the boss now out.
#[derive(Clone, Default)]
pub struct BossGame {
    pub family: String,
    pub elite: bool,
    pub spawn_rounds: Vec<i32>,
    /// BossBloonManager.currentBoss: its bloon id and the round clock it was made at.
    pub current: Option<(u64, i64)>,
    /// game/bosses.json by bloon id.
    pub tiers: std::sync::Arc<HashMap<String, crate::boss_logic::BossTier>>,
    /// The current boss's tier and its HealthPercentTriggers.
    pub tier: Option<crate::boss_logic::BossTier>,
    pub triggers: Vec<crate::boss_logic::HealthTrigger>,
    /// SpawnBloonsAction.spawnTimes: (round clock due, the action model's index in `tier.behaviors`).
    pub spawn_times: Vec<(i64, usize)>,
    /// SpawnBloonsAction.animIndex per action model.
    pub anim_index: HashMap<usize, usize>,
    /// Spawned bloons flying to their track spot (MoveWithAnimator).
    pub flights: Vec<Flight>,
    /// game/anim_curves.json by id (AnimCurve.GetAnimCurveData).
    pub curves: std::sync::Arc<HashMap<String, std::sync::Arc<crate::boss_logic::AnimCurveData>>>,
    /// TimeTrigger per TimeTriggerModel: (behaviour index, lastActivatedAt, timeTriggerPauseCount,
    /// simElapsedLast).
    pub timers: Vec<(usize, i64, i32, i64)>,
    /// WaitForSecondsAction per model: (behaviour index, startingTime) while isTimerOn.
    pub waits: Vec<(usize, i64)>,
    /// The InvulnerableMutator ("Invulnerable") is on the boss: BloonModel.isInvulnerable.
    pub invulnerable: bool,
    /// A round's end with the boss out (`boss_round_ending`).
    pub round_ending: bool,
    /// Flights that ended this frame (sim_elapsed, bloon ids): off track when Path.Process filed
    /// the segments at the frame's start.
    pub landed: (u64, Vec<u64>),
}

/// A spawn's MoveWithAnimator: the bloon, startPos (clone frame), its track point, the round clock
/// it was made at, animLengthFrames, and without animateToTrackPosition its curve, startRotation +
/// 180 and speedFrames (it follows the curve, then walks to the track).
#[derive(Clone)]
pub struct Flight {
    pub id: u64,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub t0: i64,
    pub frames: i64,
    pub walk: Option<(std::sync::Arc<crate::boss_logic::AnimCurveData>, f32, f32)>,
}

/// MoveWithAnimator's curve offset at `t` (Initialise 58.2 @0x1813599b0 / Process @0x181359cc0):
/// Vector3(curvePosX, -curvePosZ, curvePosY), its x and y Vector2.Rotate-d by startRotation + 180
/// (game frame), in the clone's frame (y flipped). The height (curvePosY) isn't kept.
fn curve_offset(c: &crate::boss_logic::AnimCurveData, t: f32, rot: f32) -> [f32; 2] {
    let (x, y) = offset_turned(c.x.evaluate(t), -c.z.evaluate(t), rot);
    [x, -y]
}

impl Game {
    /// BossBloonManager.OnRoundStart (VERIFIED-DECOMP @0x180f4ac50): with no boss out, the tier
    /// whose spawn round this is spawns (SpawnBoss @0x180f4b920: GameModel.GetBloon(name + "Elite"? +
    /// tier), Spawner.Emit at the path's spawn distance + SpawnDistance). Before the round's own
    /// emissions (recording boss_bloonarius_dart_204: Bloonarius1 is the first bloon of round 40).
    pub(super) fn boss_round_start(&mut self, round: i32) {
        let Some(bg) = self.boss_game.clone() else { return };
        if bg.current.is_some_and(|(id, _)| bloon_idx(&self.bloons, &self.bidx, id).is_some()) {
            return;
        }
        let Some(tier) = crate::boss_logic::tier_spawning(&bg.spawn_rounds, round) else { return };
        let name = crate::boss_logic::bloon_id(&bg.family, bg.elite, tier);
        let Some(&k) = self.by_name.get(&name) else { return };
        // SpawnDistance: GameModel.bossSpawnDistanceOverride unless unset (40, the literal at
        // 0x183e4ff98; BossGameData's ctor default 40 too), past the path's spawnDist
        // (Spawner.Emit: spawnDist + distance; recording boss_bloonarius_dart_204: 223.6 =
        // Tutorial's 183.6 + 40).
        let path = self.spawn_tracks.first().copied().unwrap_or(0) as u8;
        let start = self.track_ends.get(path as usize).and_then(|e| e.0).unwrap_or(0.0);
        let id = self.spawn_on(k, start + 40.0, path);
        if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
            let h = self.track_height(path, start + 40.0, self.base_z(k));
            self.bloons[j].height = h;
            self.bloons[j].boss_off = true;
            self.bloons[j].spawn_round = u32::MAX;
        }
        let rc = self.round_clock;
        if let Some(b) = self.boss_game.as_mut() {
            b.current = Some((id, rc));
            b.tier = b.tiers.get(&name).cloned();
            b.triggers = b.tier.as_ref().map(|t| t.health_triggers()).unwrap_or_default();
            b.spawn_times.clear();
            b.anim_index.clear();
            b.waits.clear();
            b.invulnerable = false;
            // TimeTrigger.Initialise (VERIFIED-DECOMP @0x18137e560, 58.1): lastActivatedAt = roundTime,
            // or with triggerImmediately (int)(interval x -60) (so it fires at its first Process).
            b.timers = b.tier.as_ref().map(|t| t.behaviors.iter().enumerate().filter(|(_, m)| m["type"] == "TimeTriggerModel").map(|(k, m)| {
                let last = if m["triggerImmediately"] == true { (m["interval"].as_f64().unwrap_or(0.0) as f32 * -60.0) as i32 as i64 } else { rc };
                (k, last, 0, rc)
            }).collect()).unwrap_or_default();
        }
    }

    /// SpawnDeathAnim (the boss's spawnAnimLength, 3 s): the boss is off its track (offTrackCount)
    /// and takes no damage for the animation, and moves from the frame after (recording
    /// boss_bloonarius_dart_204: hit from rt 78 at 20000, offTrackCount 1 to rt 180, first move at
    /// 182, first damage 191).
    /// The boss's own Process each frame: the entrance's offTrackCount goes after the animation
    /// (recording boss_bloonarius_dart_204: OT lines to rt 180).
    pub(super) fn boss_step(&mut self) {
        let Some((id, _)) = self.boss_game.as_ref().and_then(|b| b.current) else { return };
        if env_flag!("DBGBOSS") {
            let b = bloon_idx(&self.bloons, &self.bidx, id).map(|j| (self.bloons[j].boss_off, self.bloons[j].hp, self.bloons[j].dist));
            let bg = self.boss_game.as_ref().unwrap();
            eprintln!("BOSS rt {} t {:?} {:?} tier {} triggers {} queued {} flights {}", self.round_clock, self.boss_anim(id), b, bg.tier.is_some(), bg.triggers.len(), bg.spawn_times.len(), bg.flights.len());
        }
        if self.boss_anim(id).is_some_and(|t| t > 180) {
            if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                self.bloons[j].boss_off = false;
            }
        }
    }

    /// A hit on the boss (bloon `i`, its health before the hit): each HealthPercentTrigger
    /// (VERIFIED-DISASM HealthPercentTrigger.Damage) runs all its actions once per threshold passed.
    pub(super) fn boss_hit(&mut self, i: usize, health: i32, dmg: i32) {
        let Some(bg) = self.boss_game.as_mut() else { return };
        let mut runs: Vec<Vec<String>> = Vec::new();
        for t in 0..bg.triggers.len() {
            let n = bg.triggers[t].damage(health, dmg);
            for _ in 0..n {
                runs.push(bg.triggers[t].action_ids.clone());
            }
        }
        for ids in runs {
            self.boss_run_actions(i, &ids);
        }
    }

    /// BloonBehaviors' PerformAction for every action model with one of these actionIds, in the
    /// boss's behaviour order (Trigger gathers them by id in Initialise).
    fn boss_run_actions(&mut self, i: usize, ids: &[String]) {
        let Some(tier) = self.boss_game.as_ref().and_then(|b| b.tier.clone()) else { return };
        for id in ids {
            for (ai, a) in tier.behaviors.iter().enumerate() {
                if a["actionId"] != id.as_str() {
                    continue;
                }
                self.boss_action(i, ai, a);
            }
        }
    }

    /// One action model's PerformAction on the boss (bloon `i`).
    fn boss_action(&mut self, i: usize, ai: usize, a: &serde_json::Value) {
        let rc = self.round_clock;
        let f = |key: &str| a[key].as_f64().unwrap_or(0.0) as f32;
        match a["type"].as_str().unwrap_or("") {
            // SpawnBloonsAction.PerformAction (VERIFIED-DECOMP @0x181336750, 58.1): spawnCount
            // spawn times at now - (int)(i x spawnOverTime x -60) + 1.
            "SpawnBloonsActionModel" => {
                let count = a["spawnCount"].as_i64().unwrap_or(0) as i32;
                let over = f("spawnOverTime");
                let bg = self.boss_game.as_mut().unwrap();
                for k in 0..count {
                    let due = rc - ((k as f32 * over * -60.0) as i32) as i64 + 1;
                    bg.spawn_times.push((due, ai));
                }
            }
            // PlayAnimTriggerAction.PerformAction (VERIFIED-DECOMP @0x1813198c0, 58.1): the animation
            // trigger, and with pauseMovementDuration > 0 a PauseMovementMutator ("PauseMovement",
            // Mutate @0x181318c60: BloonModel.set_Speed(0)) for (int)(duration x 60) frames
            // (recording boss_bloonarius_super_300: PauseMovement:149 the frame after the 75% hit,
            // the boss still for 150 frames).
            "PlayAnimTriggerActionModel" if !env_flag!("RRBTD6_NO_BOSSPAUSE") => {
                let d = f("pauseMovementDuration");
                if d > 0.0 {
                    let frames = (d * 60.0) as i32 as f32;
                    let now = self.sim_elapsed;
                    self.effect_seq += 1;
                    let seq = self.effect_seq;
                    let b = &mut self.bloons[i];
                    b.effects.retain(|e| &*e.id != "PauseMovement");
                    b.effects.push(Effect { overlay: Default::default(), seq, kind: EffectKind::Slow { mult: 0.0, glue: 0, bonus: 0.0 }, id: "PauseMovement".into(), frames_left: frames, total: frames, added: now, layers: u32::MAX, owner: 0, distribute: (false, false), keep: true });
                }
            }
            // WaitForSecondsAction.PerformAction (VERIFIED-DECOMP @0x1813396a0, 58.1): startingTime =
            // roundTime, isTimerOn (a second PerformAction restarts it).
            "WaitForSecondsActionModel" => {
                let bg = self.boss_game.as_mut().unwrap();
                bg.waits.retain(|w| w.0 != ai);
                bg.waits.push((ai, rc));
            }
            // SetInvulnerableAction.SetInvulnerable (VERIFIED-DECOMP @0x18131f3b0, 58.1; not Diamondback
            // or Lych, whose own behaviours take it): set adds the InvulnerableMutator unless the boss
            // has one (Mutate @0x18135a370: BloonModel.isInvulnerable), unset removes it.
            "SetInvulnerableActionModel" if !env_flag!("RRBTD6_NO_BOSSINVULN") => {
                self.boss_game.as_mut().unwrap().invulnerable = a["set"] == true;
            }
            // SetSpeedPercentAction.PerformAction (VERIFIED-DECOMP @0x1813364e0, 58.1): revert removes
            // the "SetSpeedPercent" mutators; else with time or distance 0 the SpeedPercentMutator
            // (Mutate @0x1814d3950: speed x percent) stays on; else its percent becomes
            // (distance / time) / BloonModel.speed for (int)(time x 60) frames (a negative distance
            // moves the boss back). STAND-IN: isImmuneToSlow (Mutate keeps only speed-ups) isn't
            // exported for bosses; taken as false.
            "SetSpeedPercentActionModel" if !env_flag!("RRBTD6_NO_BOSSSPEED") => {
                if a["revert"] == true {
                    self.bloons[i].effects.retain(|e| &*e.id != "SetSpeedPercent");
                } else {
                    let (time, dist) = (f("time"), f("distance"));
                    let (mult, frames) = if time == 0.0 || dist == 0.0 {
                        (f("percent"), 999_999_999.0)
                    } else {
                        let speed = self.defs[self.bloons[i].kind].speed;
                        if speed == 0.0 {
                            return;
                        }
                        ((dist / time) / speed, (time * 60.0) as i32 as f32)
                    };
                    let now = self.sim_elapsed;
                    self.effect_seq += 1;
                    let seq = self.effect_seq;
                    let b = &mut self.bloons[i];
                    b.effects.retain(|e| &*e.id != "SetSpeedPercent");
                    b.effects.push(Effect { overlay: Default::default(), seq, kind: EffectKind::Slow { mult, glue: 0, bonus: 0.0 }, id: "SetSpeedPercent".into(), frames_left: frames, total: frames, added: now, layers: u32::MAX, owner: 0, distribute: (false, false), keep: true });
                }
            }
            t => {
                if env_flag!("DBGBOSS") {
                    eprintln!("BOSS rt {rc} action {t} {} not run", a["actionId"]);
                }
            }
        }
    }

    /// The boss's TimeTriggers and WaitForSecondsActions, in its Process.
    /// TimeTrigger.Process (VERIFIED-DECOMP @0x18137e660, 58.1): paused, lastActivatedAt moves on
    /// with roundTime; else when lastActivatedAt - (int)(interval x -60) <= roundTime it runs its
    /// actions and lastActivatedAt = roundTime. WaitForSecondsAction.Process (@0x1813396e0): when
    /// startingTime - (int)(delayTime x -60) <= roundTime, isTimerOn off and its actionIds run.
    fn boss_timers(&mut self, i: usize) {
        if env_flag!("RRBTD6_NO_BOSSTIMERS") {
            return;
        }
        let rc = self.round_clock;
        let Some(tier) = self.boss_game.as_ref().and_then(|b| b.tier.clone()) else { return };
        // (Process asks Bloon.get_IsInvulnerable (vtable 0x778) and fires only when it's false.)
        let inv = self.boss_is_invulnerable(&self.bloons[i]);
        let mut runs: Vec<Vec<String>> = Vec::new();
        {
            let bg = self.boss_game.as_mut().unwrap();
            for t in bg.timers.iter_mut() {
                let m = &tier.behaviors[t.0];
                if t.2 > 0 {
                    t.1 += rc - t.3;
                    t.3 = rc;
                    continue;
                }
                t.3 = rc;
                if inv {
                    continue;
                }
                if t.1 - (m["interval"].as_f64().unwrap_or(0.0) as f32 * -60.0) as i32 as i64 <= rc {
                    t.1 = rc;
                    runs.push(crate::boss_logic::action_ids(m));
                }
            }
            let mut k = 0;
            while k < bg.waits.len() {
                let (ai, start) = bg.waits[k];
                let m = &tier.behaviors[ai];
                if start - (m["delayTime"].as_f64().unwrap_or(0.0) as f32 * -60.0) as i32 as i64 <= rc {
                    bg.waits.remove(k);
                    runs.push(crate::boss_logic::action_ids(m));
                } else {
                    k += 1;
                }
            }
        }
        for ids in runs {
            self.boss_run_actions(i, &ids);
        }
    }

    /// Bloon.get_IsInvulnerable (VERIFIED-DECOMP @0x1812fcd90, 58.1: isInvunerable, else
    /// BloonModel.isInvulnerable) for the boss and its spawns: SpawnDeathAnim.OnSpawn
    /// (@0x181369050) sets it for the entrance (vtable slot 101, set_IsInvulnerable @0x1812fd4e0) and
    /// Process clears it at endSpawnAnimTime; SetInvulnerableAction's InvulnerableMutator sets the
    /// model's. An invulnerable bloon isn't a valid collision (Projectile.IsCollisionValid): the hit
    /// costs no pierce (recording boss_bloonarius_super_300 rt 78 / 79: the Sun Avatar's three
    /// projectiles touch the entering Bloonarius at pierce 6 and keep it).
    pub(super) fn boss_is_invulnerable(&self, b: &Bloon) -> bool {
        if env_flag!("RRBTD6_NO_BOSSINVCOLL") {
            return false;
        }
        let Some(bg) = self.boss_game.as_ref() else { return false };
        if bg.current.is_some_and(|(id, at)| id == b.id && (bg.invulnerable || self.round_clock - at <= 181)) {
            return true;
        }
        bg.flights.iter().any(|f| f.id == b.id)
    }

    /// A round ends with the boss out (its own bloons gone, AutoStartNextRound): the round's end
    /// work runs (its bonus: recording boss_bloonarius_dart_204 rt 898, +100 + 40; super_300 rt
    /// 272 +141, rt 3148 +142) but the path lists aren't flushed (dart_204 rt 898: the dead
    /// entries stay to the 60-frame flush). STAND-IN P-BOSSROUNDEND: read from the recordings, the
    /// call path (Spawner / Simulation.RoundEnd with a boss out) isn't decompiled yet.
    pub(super) fn boss_round_ending(&mut self, on: bool) {
        if let Some(b) = self.boss_game.as_mut() {
            b.round_ending = on;
        }
    }

    /// The HUD's view of the boss out: (health, maxHealth, tier from 1).
    pub fn boss_status(&self) -> Option<(i32, i32, usize)> {
        let bg = self.boss_game.as_ref()?;
        let (id, _) = bg.current?;
        let j = bloon_idx(&self.bloons, &self.bidx, id)?;
        let t = bg.tier.as_ref()?;
        Some((self.bloons[j].hp as i32, t.health, t.tier as usize))
    }

    /// BloonModel.isInvulnerable on the current boss (SetInvulnerableAction).
    pub(super) fn boss_invulnerable(&self, id: u64) -> bool {
        self.boss_game.as_ref().is_some_and(|b| b.invulnerable && b.current.is_some_and(|c| c.0 == id))
    }

    /// The boss's behaviours in its Process, after its move: SpawnBloonsAction.Process (VERIFIED-DECOMP
    /// @0x180fda5f0) spawns every queued time <= now (SpawnBloon @0x180fda6e0: on the boss's path at
    /// its distance + spawnDistAhead, or with spawnTrackMax > 0 at a synced NextDouble x (max - min)
    /// x (MaxDistUntilSpawn + MaxDistUntilLeak) + min x the same, drawn again while past
    /// MaxDistUntilLeak x max), then each flight's spot. A spawn flies from the boss to its spot for
    /// animationLength along its animation curve (the action's animCurveIds in turn), off its track
    /// and (invulnerableWhileAnimating) taking no damage (recording boss_bloonarius_dart_204: Green 615
    /// made at rt 612 from (-105.13, -7.9), on its track at 702, moving from 703).
    pub(super) fn boss_process(&mut self) {
        let Some(bg) = self.boss_game.clone() else { return };
        let Some((boss_id, _)) = bg.current else { return };
        let rc = self.round_clock;
        if let Some(j) = bloon_idx(&self.bloons, &self.bidx, boss_id) {
            self.boss_timers(j);
        }

        if let Some(j) = bloon_idx(&self.bloons, &self.bidx, boss_id) {
            let (bpos, bdist, bpath, brot) = (self.bloons[j].pos, self.bloons[j].dist, self.bloons[j].path, self.bloons[j].rot);
            let bg_curves = bg.curves.clone();
            let tier = bg.tier.clone();
            let mut k = 0;
            loop {
                let Some(bg) = self.boss_game.as_mut() else { break };
                if k >= bg.spawn_times.len() {
                    break;
                }
                if bg.spawn_times[k].0 > rc {
                    k += 1;
                    continue;
                }
                let (_, ai) = bg.spawn_times.remove(k);
                let Some(a) = tier.as_ref().and_then(|t| t.behaviors.get(ai)).cloned() else { continue };
                let Some(&kind) = a["bloonType"].as_str().and_then(|n| self.by_name.get(n)) else { continue };
                let f = |key: &str| a[key].as_f64().unwrap_or(0.0) as f32;
                let mut dist = bdist + f("spawnDistAhead");
                if f("spawnTrackMax") > 0.0 {
                    let (spawn, leak) = self.track_ends.get(bpath as usize).map_or((None, None), |e| (e.0, e.1));
                    let (s_until, l_until) = (-spawn.unwrap_or(0.0), leak.unwrap_or(0.0));
                    let (mn, mx) = (f("spawnTrackMin"), f("spawnTrackMax"));
                    loop {
                        let d = self.synced_double();
                        dist = (d * ((mx - mn) * (s_until + l_until)) as f64 + (mn * (s_until + l_until)) as f64) as f32;
                        if !(l_until * mx < mn + dist) {
                            break;
                        }
                    }
                    dist = dist.dmin(l_until * mx);
                }
                let id = self.spawn_on(kind, dist, bpath);
                // (SpawnBloon @0x1813369a0, 58.1: a MOAB-class child (BloonModel +0x90) takes its curve
                // from moabAnimCurveIds with its own moabAnimIndex; when that list is empty the curve
                // stays the last one used. RRBTD6_NO_BOSSMOABCURVE.)
                let moab = self.defs[kind].is_moab && !env_flag!("RRBTD6_NO_BOSSMOABCURVE") && a["moabAnimCurveIds"].as_array().is_some_and(|c| !c.is_empty());
                let list = if moab { "moabAnimCurveIds" } else { "animCurveIds" };
                let curves = a[list].as_array().map_or(0, |c| c.len()).dmax(1);
                let bg = self.boss_game.as_mut().unwrap();
                let ix = bg.anim_index.entry(if moab { ai | 1 << 30 } else { ai }).or_insert(0);
                let curve = *ix % curves;
                *ix = (*ix + 1) % curves;
                // MoveWithAnimator.Initialise (58.2 @0x1813599b0): startPos is the boss's position;
                // with animateToTrackPosition (spawnTrackMax > 0, SpawnBloon) the curve's offset at 0
                // is added to it, startRotation being the boss's (TransformBehavior.rotation, SpawnBloon
                // 58.2 @0x181330ad0). (Matches the start offsets measured before the curves were
                // exported: BleedRight (-5, -15), BleedLeft (0, 16), BleedRear (24, 0.2), boss heading
                // +x.) RRBTD6_NO_BOSSCURVES: no curve offsets.
                let to_track = f("spawnTrackMax") > 0.0;
                let rot = brot + 180.0;
                let cd = if env_flag!("RRBTD6_NO_BOSSCURVES") { None } else { bg_curves.get(a[list][curve].as_str().unwrap_or("")).cloned() };
                let start = match (&cd, to_track) {
                    (Some(c), true) => {
                        let o = curve_offset(c, 0.0, rot);
                        [bpos[0] + o[0], bpos[1] + o[1]]
                    }
                    _ => bpos,
                };
                let frames = (f("animationLength") * 60.0) as i64;
                if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                    let end = self.bloons[j].pos;
                    self.bloons[j].boss_off = true;
                    self.bloons[j].spawn_round = u32::MAX;
                    // (SpawnBloon @0x1813369a0, 58.1: the spawn's lowestLayerNumber (+0x174) = 0, so
                    // DistributeCash.PostDegrade (@0x18132eca0) pays nothing for it: recording
                    // boss_bloonarius_dart_204 rt 722, bleed Green 656 popped, cash unchanged.)
                    if !env_flag!("RRBTD6_NO_BOSSSPAWNCASH") {
                        self.bloons[j].lowest = 0;
                    }
                    self.bloons[j].pos = start;
                    self.bloons[j].prev = start;
                    // AddAnimatorMutator's animateToTrackPosition is spawnTrackMax > 0 (SpawnBloon
                    // @0x1813369a0); without it MoveWithAnimator.Process (58.2 @0x181359cc0) puts the
                    // spawn at startPos + the curve's offset, then walks it to the track point.
                    // RRBTD6_NO_BOSSWALK: straight to the track like the others.
                    let walk = match cd {
                        Some(c) if !to_track && !env_flag!("RRBTD6_NO_BOSSWALK") => Some((c, rot, speed_frames(self.defs[kind].speed))),
                        _ => None,
                    };
                    self.boss_game.as_mut().unwrap().flights.push(Flight { id, start, end, t0: rc, frames, walk });
                }
            }
        }
        // The flights (MoveWithAnimator.Process, 58.2 @0x181359cc0), t = animTimer / animLengthFrames:
        // with animateToTrackPosition Vector3.Lerp(startPos, track point, t), on the track at the end
        // and moving from the frame after; without, startPos + the curve's offset at t, then from the
        // curve's end travelToPath: each frame, within 3 x speedFrames (literal 3.0 @0x1843efd90) of the
        // track point the mutator goes (it stays put that frame), else it steps speedFrames toward it
        // (recording boss_bloonarius_super_300: Ceramic 49367 made at rt 3205 on the boss, on the
        // spew curve to rt 3295, then steps of 1.1458 to its track point).
        let flights = self.boss_game.as_ref().map(|b| b.flights.clone()).unwrap_or_default();
        let mut keep = Vec::new();
        let mut landed = Vec::new();
        for fl in flights {
            let Some(j) = bloon_idx(&self.bloons, &self.bidx, fl.id) else { continue };
            let (start, end) = (fl.start, fl.end);
            let t = (rc - fl.t0) as f32 / fl.frames.dmax(1) as f32;
            if let Some((c, rot, sf)) = &fl.walk {
                if rc - fl.t0 < fl.frames {
                    let o = curve_offset(c, t, *rot);
                    self.bloons[j].pos = [start[0] + o[0], start[1] + o[1]];
                    keep.push(fl);
                    continue;
                }
                let p = if rc - fl.t0 == fl.frames {
                    let o = curve_offset(c, t, *rot);
                    [start[0] + o[0], start[1] + o[1]]
                } else {
                    self.bloons[j].pos
                };
                let (dx, dy) = (end[0] - p[0], end[1] - p[1]);
                let lim = sf * 3.0;
                if dx * dx + dy * dy <= lim * lim {
                    self.bloons[j].pos = p;
                    self.bloons[j].boss_off = false;
                    landed.push(fl.id);
                    continue;
                }
                let m = (dx * dx + dy * dy).sqrt();
                self.bloons[j].pos = [p[0] + dx / m * sf, p[1] + dy / m * sf];
                keep.push(fl);
                continue;
            }
            if rc - fl.t0 >= fl.frames {
                // (The last frame keeps t x diff + startPos at t = 1, not the track point itself:
                // recording boss_bloonarius_super_300 rt 391, Green 4247 at y 11.900002, on the track
                // (11.9) from 392. RRBTD6_NO_BOSSLERPEND.)
                self.bloons[j].pos = if env_flag!("RRBTD6_NO_BOSSLERPEND") { end } else { [(end[0] - start[0]) * 1.0 + start[0], (end[1] - start[1]) * 1.0 + start[1]] };
                self.bloons[j].boss_off = false;
                landed.push(fl.id);
                continue;
            }
            self.bloons[j].pos = [t * (end[0] - start[0]) + start[0], t * (end[1] - start[1]) + start[1]];
            keep.push(fl);
        }
        let now = self.sim_elapsed;
        if let Some(bg) = self.boss_game.as_mut() {
            bg.flights = keep;
            bg.landed = (now, landed);
        }
    }

    /// Off its path's segment lists this frame: Path.Process files the bloons before they move, so
    /// a boss spawn still flying then (offTrackCount, MoveWithAnimator) isn't on one until the frame
    /// after it lands (recording x_boss_bloonarius rt 274: Green 5756 lands and an Archmage bolt
    /// within reach doesn't turn for it). P-BOSSLANDSEG, RRBTD6_NO_BOSSLANDSEG.
    pub(super) fn boss_unfiled(&self, b: &Bloon) -> bool {
        if env_flag!("RRBTD6_NO_BOSSLANDSEG") {
            return false;
        }
        b.boss_off || self.boss_game.as_ref().is_some_and(|g| g.landed.0 == self.sim_elapsed && g.landed.1.contains(&b.id))
    }

    pub(super) fn boss_flying(&self, id: u64) -> bool {
        self.boss_game.as_ref().is_some_and(|b| b.flights.iter().any(|f| f.id == id))
    }

    /// The current boss's BuffBloonSpeedModel: (speedBoost, debuffInRadius).
    fn boss_speed_buff(&self) -> Option<(f32, f32)> {
        if env_flag!("RRBTD6_NO_BOSSBUFFSPEED") {
            return None;
        }
        let bg = self.boss_game.as_ref()?;
        bg.current?;
        let m = bg.tier.as_ref()?.behaviors.iter().find(|m| m["type"] == "BuffBloonSpeedModel")?;
        Some((m["speedBoost"].as_f64().unwrap_or(1.0) as f32, m["debuffInRadius"].as_f64().unwrap_or(0.0) as f32))
    }

    /// BuffBloonSpeed.OnBloonSpawned (VERIFIED-DECOMP 58.1 @0x1813254d0; Attatched subscribes it
    /// when the boss is made): a bloon that isn't a boss (BloonModel.isBoss +0x91) and hasn't the
    /// mutator active gets BloonBuffMutator ("BossBloonBuffSpeed", recording x_boss_vortex's BM
    /// lines) for good (time -1): its speed x speedBoost. P-BOSSBUFFSPEED, RRBTD6_NO_BOSSBUFFSPEED.
    pub(super) fn boss_buff_spawned(&mut self, j: usize) {
        let Some((boost, _)) = self.boss_speed_buff() else { return };
        let b = &self.bloons[j];
        if self.defs[b.kind].is_boss || b.effects.iter().any(|e| &*e.id == "BossBloonBuffSpeed") {
            return;
        }
        self.effect_seq += 1;
        let seq = self.effect_seq;
        let added = self.sim_elapsed;
        self.bloons[j].effects.push(Effect {
            kind: EffectKind::Slow { mult: boost, glue: 0, bonus: 0.0 },
            id: "BossBloonBuffSpeed".into(),
            frames_left: f32::INFINITY,
            total: f32::INFINITY,
            added,
            layers: u32::MAX,
            owner: 0,
            distribute: (false, false),
            keep: true,
            overlay: "".into(),
            seq,
        });
    }

    /// BuffBloonSpeed.Process (VERIFIED-DECOMP 58.1 @0x181325630): on frames divisible by 15, or
    /// by 5 while the boss's TotalSpeedFrames is negative (knocked back), every other bloon with the
    /// mutator loses it when it is on the boss's path and no more than debuffInRadius behind it
    /// (distanceTraveled >= the boss's - radius), or on another path within radius of it.
    /// After bloon `id` moved: the boss's own behaviours that run in its Process after its move.
    pub(super) fn boss_after_move(&mut self, id: u64) {
        if self.boss_game.as_ref().and_then(|b| b.current).is_some_and(|(b, _)| b == id) {
            if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                self.boss_buff_process(j);
            }
        }
    }

    fn boss_buff_process(&mut self, j: usize) {
        let Some((_, r)) = self.boss_speed_buff() else { return };
        let t = self.sim_elapsed as i64;
        if t % 15 != 0 {
            let back = self.bloons[j].speed_mult(&self.defs[self.bloons[j].kind]) < 0.0;
            if !back || t % 5 != 0 {
                return;
            }
        }
        let (bid, bpath, bdist, bpos) = (self.bloons[j].id, self.bloons[j].path, self.bloons[j].dist, self.bloons[j].pos);
        for b in self.bloons.iter_mut().filter(|b| b.id != bid) {
            let Some(k) = b.effects.iter().position(|e| &*e.id == "BossBloonBuffSpeed") else { continue };
            let off = if b.path == bpath {
                !(b.dist < bdist - r)
            } else {
                let (dx, dy) = (b.pos[0] - bpos[0], b.pos[1] - bpos[1]);
                !(r * r < dx * dx + dy * dy)
            };
            if off {
                b.effects.remove(k);
            }
        }
    }

    pub(super) fn boss_anim(&self, id: u64) -> Option<i64> {
        let (bid, at) = self.boss_game.as_ref()?.current?;
        (bid == id).then(|| self.round_clock - at)
    }

}

impl Game {
    /// BossBloonManager.BloonLeaked (VERIFIED-DECOMP @0x18128ebf0): when the current boss leaks, the
    /// game is lost (sim +0x1e3 set) and Simulation.SetHealth(0). Switch RRBTD6_NO_BOSSLEAK.
    pub(super) fn boss_leaked(&mut self, id: u64) {
        if env_flag!("RRBTD6_NO_BOSSLEAK") {
            return;
        }
        if self.boss_game.as_ref().and_then(|b| b.current).is_some_and(|c| c.0 == id) {
            self.lives = 0.0;
        }
    }
}

impl Game {
    /// Bloon.Damage's BloonBehavior.GetModifiedDamage pass on the boss: each HealthPercentTrigger in
    /// turn (see boss_logic::HealthTrigger::modified_damage). Switch RRBTD6_NO_BOSSFALLTHROUGH.
    pub(super) fn boss_modified_damage(&self, i: usize, dmg: i32) -> i32 {
        if env_flag!("RRBTD6_NO_BOSSFALLTHROUGH") {
            return dmg;
        }
        let Some(bg) = self.boss_game.as_ref() else { return dmg };
        let health = self.bloons[i].hp as i32;
        bg.triggers.iter().fold(dmg as f32, |d, t| t.modified_damage(health, d)) as i32
    }
}

impl Game {
    /// BossBloonManager.OnRoundEnd (VERIFIED-DECOMP 58.2 @0x18128a6b0, 58.1 @0x18128f890) with a boss
    /// out: at or past GetBossMustBeDefeatedByRound (@0x18128ef40: currentBossTier, from 1, below the
    /// tier count: spawnRounds[tier] - 1, the round before the next tier; the last tier: its spawn
    /// round + 19), or before it but at or past Simulation.GetEndRound (58.2 @0x180bf2490: the map's
    /// end round index; the mode's last round) unless GameModel.gameType is 5, the game is lost
    /// (defeatByRunningOutOfRounds, gameLost, SetHealth(0)); not once won (gameWon). Recording
    /// x_boss_bloonarius_tier2 (Medium, round 60 = end round 59, tier 2 out): lives 0 at rt 162 as
    /// round 60's own bloons end. Switch RRBTD6_NO_BOSSROUNDLIMIT; RRBTD6_NO_BOSSENDROUND for the
    /// end-round case alone.
    /// Returns whether it lost the game.
    pub(super) fn boss_round_end(&mut self, round: i32) -> bool {
        if env_flag!("RRBTD6_NO_BOSSROUNDLIMIT") || self.won {
            return false;
        }
        let Some(bg) = self.boss_game.as_ref() else { return false };
        if bg.current.is_none_or(|(id, _)| bloon_idx(&self.bloons, &self.bidx, id).is_none()) {
            return false;
        }
        let Some(tier) = bg.tier.as_ref().map(|t| t.tier as usize) else { return false };
        let n = bg.spawn_rounds.len();
        let deadline = if tier < n { bg.spawn_rounds[tier] - 1 } else if tier >= 1 && tier - 1 < n { bg.spawn_rounds[tier - 1] + 19 } else { return false };
        if round < deadline && (round < self.end_round as i32 - 1 || env_flag!("RRBTD6_NO_BOSSENDROUND")) {
            return false;
        }
        self.lives = 0.0;
        true
    }
}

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
    /// ReflectProjectilesInRadiusAction (by its model's index): finalTick, and the model's
    /// innerRadius^2, outerRadius^2, reflectionDamper, onlyIfImmune.
    pub reflect: Vec<(usize, i64, f32, f32, f32, bool)>,
    /// The frame (sim_elapsed) BuffBloonSpeed.Process last looked at the bloons.
    pub buff_ran: u64,
    /// SpawnDeathAnim.endDeathAnimTime (sim_elapsed; 0: not dying). P-BOSSDEATH.
    pub death_end: u64,
    /// Bloon.armour (+0x198) on the boss, oldest first: GenerateArmourAction's layers.
    pub armour: Vec<ArmourLayer>,
    /// ApplyTowerSetImmunity: currentImmunityIndex and Bloon.TowerSetImmunity (+0x190; 0: none).
    pub immunity: (usize, u32),
    /// SpawnBloonsUntilArmourBreaksAction per model: (behaviour index, isSpawningBloons,
    /// framesToNextSpawn).
    pub rock_spawn: Vec<(usize, bool, i32)>,
    /// Spawner emissions these actions added, not yet made: (due frame, order, kind, the
    /// BloonEmissionModel's tower-set immunity), made in this order.
    pub emit_imm: Vec<(u32, u64, usize, u32)>,
    pub emit_seq: u64,
    /// Bloon.TowerSetImmunity of bloons those emissions made, by bloon id.
    pub set_immune: HashMap<u64, u32>,
}

/// An armour layer (Bloon.AddArmourLayer): the GenerateArmourActionModel's index in
/// `tier.behaviors`, its tags, and the armour left (+0x20; +0x24 the max).
#[derive(Clone)]
pub struct ArmourLayer {
    #[expect(dead_code, reason = "mirrors the game's state; not read yet")]
    pub model: usize,
    pub tags: Vec<String>,
    pub hp: i32,
    #[expect(dead_code, reason = "mirrors the game's state; not read yet")]
    pub max: i32,
    /// The layer's bloon properties (+0x28): what PreCheckDamageOutcome tests in place of the model's.
    pub props: u32,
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
            b.reflect.clear();
            b.armour.clear();
            b.immunity = (0, 0);
            b.rock_spawn.clear();
            b.timers = b.tier.as_ref().map(|t| t.behaviors.iter().enumerate().filter(|(_, m)| m["type"] == "TimeTriggerModel").map(|(k, m)| {
                let last = if m["triggerImmediately"] == true { (m["interval"].as_f64().unwrap_or(0.0) as f32 * -60.0) as i32 as i64 } else { rc };
                (k, last, 0, rc)
            }).collect()).unwrap_or_default();
        }
        // GenerateArmourAction.OnSpawn (VERIFIED-DECOMP 58.2 @0x181368fb0) runs AddArmour (recording
        // x_boss_dreadbloon: the "Armour:WeightIncrease" mutator from rt 1, 7500 health held under
        // the hits). P-BOSSARMOUR, RRBTD6_NO_BOSSARMOUR.
        if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
            let tier = self.boss_game.as_ref().and_then(|b| b.tier.clone());
            for (ai, a) in tier.iter().flat_map(|t| t.behaviors.iter().enumerate()) {
                if a["type"] == "GenerateArmourActionModel" {
                    self.boss_add_armour(j, ai, a);
                }
                // ApplyTowerSetImmunity.OnSpawn (VERIFIED-DECOMP 58.2 @0x181364690): index 0's set.
                if a["type"] == "ApplyTowerSetImmunityModel" {
                    self.boss_set_immunity(0, a);
                }
            }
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
        let death_end = self.boss_game.as_ref().map_or(0, |b| b.death_end);
        if death_end > 0 {
            // SpawnDeathAnim.Process (VERIFIED-DECOMP 58.2 @0x181363040): at endDeathAnimTime
            // offTrackCount--, IsInvulnerable off, RootObject.Destroy (no pop, no cash); then
            // BossBloonManager.BloonDestroyed (@0x18128e860): currentBoss null (recording
            // x_boss_bloonarius_elite: 0 health at rt 691, offTrackCount to 871, gone from 872).
            // The victory on the last tier isn't ported.
            if self.sim_elapsed >= death_end {
                if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                    self.remove_bloon(j);
                }
                if let Some(b) = self.boss_game.as_mut() {
                    b.current = None;
                    b.death_end = 0;
                    b.invulnerable = false;
                }
            }
            return;
        }
        if self.boss_anim(id).is_some_and(|t| t > 180) {
            if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                self.bloons[j].boss_off = false;
            }
        }
    }

    /// SpawnDeathAnim.LayersExhaused (VERIFIED-DECOMP 58.2 @0x181362dc0): a boss whose model has a
    /// death animation (deathAnimTrigLabel) isn't destroyed at 0 health: offTrackCount++,
    /// set_IsInvulnerable(true), RemoveAllMutators, endDeathAnimTime = now + (int)(deathAnimLength
    /// x 60) + 1 (recording x_boss_vortex rt 3211: Vortex1 at health 0 stays where it was, untargeted,
    /// no cash, to the end at 3391). Returns true when it took the hit. P-BOSSDEATH,
    /// RRBTD6_NO_BOSSDEATH.
    pub(super) fn boss_layers_exhausted(&mut self, i: usize, dmg: i32) -> bool {
        if env_flag!("RRBTD6_NO_BOSSDEATH") {
            return false;
        }
        let id = self.bloons[i].id;
        let Some(bg) = self.boss_game.as_ref() else { return false };
        if !bg.current.is_some_and(|c| c.0 == id) || bg.death_end > 0 || dmg < self.bloons[i].hp {
            return false;
        }
        let Some(len) = bg
            .tier
            .as_ref()
            .and_then(|t| t.behaviors.iter().find(|m| m["type"] == "SpawnDeathAnimModel"))
            .filter(|m| m["deathAnimTrigLabel"].as_str().is_some_and(|s| !s.is_empty()))
            .map(|m| m["deathAnimLength"].as_f64().unwrap_or(0.0) as f32)
        else {
            return false;
        };
        let end = self.sim_elapsed + (len * 60.0) as i32 as u64 + 1;
        let b = &mut self.bloons[i];
        b.hp = 0;
        b.boss_off = true;
        b.effects.clear();
        let bg = self.boss_game.as_mut().unwrap();
        bg.invulnerable = true;
        bg.death_end = end;
        true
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
                    b.effects.push(Effect { src: 0, overlay: Default::default(), seq, kind: EffectKind::Slow { mult: 0.0, glue: 0, bonus: 0.0 }, id: "PauseMovement".into(), frames_left: frames, total: frames, added: now, layers: u32::MAX, owner: 0, distribute: (false, false), keep: true });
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
                    b.effects.push(Effect { src: 0, overlay: Default::default(), seq, kind: EffectKind::Slow { mult, glue: 0, bonus: 0.0 }, id: "SetSpeedPercent".into(), frames_left: frames, total: frames, added: now, layers: u32::MAX, owner: 0, distribute: (false, false), keep: true });
                }
            }
            // StunTowersInRadiusAction.PerformAction (VERIFIED-DECOMP 58.2 @0x181332a10): each tower
            // (Factory order) but a power tower, one with Tower+0xbc set (unnamed; off for these) or
            // whose model has ignoreStun or baseId "Spirit-Tower" (a Beast Handler pet stuns its handler
            // instead), within radius (Vector2.DistanceSquared <= radius^2) of the boss, gets the
            // TowerFreezeMutator for (int)(stunDuration x 60) frames (x paragonStunTimeMultiplier on a
            // paragon) with its sub-towers (AddMutatorIncludeSubTowers). TowerFreezeMutator.Mutate
            // (@0x1814cd850) skips cantBeStunned too, and BehaviorMutator.StunTower (@0x181270ac0) sets
            // every WeaponModel.isStunned, which Weapon.Process (@0x180f41f80) won't fire through
            // (recording x_boss_vortex: no throws from rt 287 to 1246, 16 s).
            "StunTowersInRadiusActionModel" if !env_flag!("RRBTD6_NO_BOSSSTUN") => {
                let (r, dur, pmul) = (f("radius"), f("stunDuration"), f("paragonStunTimeMultiplier"));
                self.boss_stun_towers(i, r, dur, pmul);
            }
            // DestroyProjectilesInRadiusAction.PerformAction (VERIFIED-DECOMP 58.2 @0x18130e260): each
            // projectile (Factory order) but a PowerProjectile (ignorePowerProjectiles) or a
            // DontDestroyOnContinue one, within radius of the boss, is destroyed (its effect is visual).
            "DestroyProjectilesInRadiusActionModel" if !env_flag!("RRBTD6_NO_BOSSDESTROY") => {
                let pos = self.bloons[i].pos;
                let (r, ign) = (f("radius"), a["ignorePowerProjectiles"] == true);
                for p in self.projectiles.iter_mut() {
                    let fx = p.spec.boss_fx.unwrap_or([true, false, false, false, false]);
                    if (ign && fx[1]) || fx[3] || p.boss_gone {
                        continue;
                    }
                    let (dx, dy) = (pos[0] - p.pos[0], pos[1] - p.pos[1]);
                    if !(r * r < dx * dx + dy * dy) {
                        p.boss_gone = true;
                    }
                }
            }
            // ReflectProjectilesInRadiusAction.PerformAction (VERIFIED-DECOMP 58.2 @0x181376120):
            // finalTick = roundTime - (int)(lifespan x -60); Initialise squares the radii.
            "ReflectProjectilesInRadiusActionModel" if !env_flag!("RRBTD6_NO_BOSSREFLECT") => {
                let fin = rc - (f("lifespan") * -60.0) as i32 as i64;
                let (inner, outer) = (f("innerRadius"), f("outerRadius"));
                let bg = self.boss_game.as_mut().unwrap();
                bg.reflect.retain(|x| x.0 != ai);
                bg.reflect.push((ai, fin, inner * inner, outer * outer, f("reflectionDamper"), a["onlyIfImmune"] == true));
            }
            // Visual / sound only.
            // SpawnBloonsUntilArmourBreaksAction.PerformAction (VERIFIED-DECOMP 58.2 @0x181377730):
            // isSpawningBloons, framesToNextSpawn 0, SpawnInitialPack (@0x181377950):
            // initialSpawnPackSize emissions of bloonType at i x Math.Max(1, 300 / size) frames, each
            // with the boss's TowerSetImmunity, through Spawner.AddEmissions (recording
            // x_boss_dreadbloon: the 75% skull at rt 286 sends rocks at 286, 346, 406, 466, 526).
            "SpawnBloonsUntilArmourBreaksActionModel" if !env_flag!("RRBTD6_NO_BOSSROCKS") => {
                let n = a["initialSpawnPackSize"].as_i64().unwrap_or(0) as i32;
                let Some(&kind) = a["bloonType"].as_str().and_then(|s| self.by_name.get(s)) else { return };
                // (The clone's Spawner step has run when the hit comes: round_frame counts this frame.)
                let rf = self.round_frame;
                let bg = self.boss_game.as_mut().unwrap();
                match bg.rock_spawn.iter_mut().find(|r| r.0 == ai) {
                    Some(r) => { r.1 = true; r.2 = 0; }
                    None => bg.rock_spawn.push((ai, true, 0)),
                }
                let step = (300.0 / n.max(1) as f32).max(1.0);
                let imm = bg.immunity.1;
                for k in 0..n {
                    let due = rf + ((k as f32 * step).ceil() as u32);
                    self.boss_emit(due, kind, imm);
                }
            }
            // ApplyTowerSetImmunity.PerformAction (VERIFIED-DECOMP 58.2 @0x1813646d0): the next index.
            "ApplyTowerSetImmunityModel" => {
                let k = self.boss_game.as_ref().map_or(0, |b| b.immunity.0) + 1;
                self.boss_set_immunity(k, a);
            }
            // GenerateArmourAction.PerformAction: AddArmour, as on spawn.
            "GenerateArmourActionModel" if !env_flag!("RRBTD6_NO_BOSSARMOUR") => self.boss_add_armour(i, ai, a),
            "CreateEffectActionModel" | "CreateSoundOnActionModel" => {}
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
    /// The boss in its death animation (SpawnDeathAnim, P-BOSSDEATH).
    pub(super) fn boss_dying(&self, id: u64) -> bool {
        self.boss_game.as_ref().is_some_and(|b| b.death_end > 0 && b.current.is_some_and(|c| c.0 == id))
    }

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
        self.boss_rock_process();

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
            src: 0,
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
        // (The Spawner comes before the bloons in the process list, so a frame's spawn is there for
        // the boss's Process that frame, which the clone ran already: its test now; recording
        // x_boss_vortex rt 433, a Black sent out 30 ahead of Vortex on a Process frame never shows
        // the buff. RRBTD6_NO_BOSSBUFFSPAWNPROC.)
        let ran = !env_flag!("RRBTD6_NO_BOSSBUFFSPAWNPROC") && self.boss_game.as_ref().is_some_and(|bg| bg.buff_ran == self.sim_elapsed);
        let boss = self.boss_game.as_ref().and_then(|bg| bg.current).and_then(|(id, _)| bloon_idx(&self.bloons, &self.bidx, id));
        if let (true, Some(i), Some((_, r))) = (ran, boss, self.boss_speed_buff()) {
            let (bpath, bdist, bpos) = (self.bloons[i].path, self.bloons[i].dist, self.bloons[i].pos);
            let b = &self.bloons[j];
            let off = if b.path == bpath {
                !(b.dist < bdist - r)
            } else {
                let (dx, dy) = (b.pos[0] - bpos[0], b.pos[1] - bpos[1]);
                !(r * r < dx * dx + dy * dy)
            };
            if off {
                self.bloons[j].effects.retain(|e| &*e.id != "BossBloonBuffSpeed");
            }
        }
    }

    /// BuffBloonSpeed.Process (VERIFIED-DECOMP 58.1 @0x181325630): on frames divisible by 15, or
    /// by 5 while the boss's TotalSpeedFrames is negative (knocked back), every other bloon with the
    /// mutator loses it when it is on the boss's path and no more than debuffInRadius behind it
    /// (distanceTraveled >= the boss's - radius), or on another path within radius of it.
    /// After bloon `id` moved: the boss's own behaviours that run in its Process after its move.
    /// StunTowersInRadiusAction (see boss_action).
    fn boss_stun_towers(&mut self, i: usize, r: f32, dur: f32, pmul: f32) {
        let pos = self.bloons[i].pos;
        let mut hit: Vec<(u64, f32)> = Vec::new();
        for t in 0..self.towers.len() {
            let x = &self.towers[t];
            if self.power_tower_defs.values().any(|&d| d == x.def) || self.tower_defs[x.def].0 == "Spirit-Tower" {
                continue;
            }
            // (A Beast Handler pet: its handler, by distance from the handler.)
            let tw = match &x.sub {
                Some(s) if s.pet => match self.towers.iter().find(|o| o.id == s.parent) { Some(o) => o, None => x },
                _ => x,
            };
            let (dx, dy) = (pos[0] - tw.pos[0], pos[1] - tw.pos[1]);
            if r * r < dx * dx + dy * dy {
                continue;
            }
            let frames = if tw.paragon.is_some() { (pmul * dur * 60.0) as i32 } else { (dur * 60.0) as i32 } as f32;
            hit.push((tw.id, frames));
        }
        for (id, frames) in hit {
            for t in 0..self.towers.len() {
                if self.towers[t].id == id || self.towers[t].sub.as_ref().is_some_and(|s| s.parent == id && !s.pet) {
                    self.towers[t].boss_stun = frames;
                    // (The mutation remakes the tower's behaviours: its plane's PathMovement is a Copy,
                    // which finds its supplier again off its path; recording x_boss_vortex rt 287, the
                    // Ace's plane catching up 1.5 and truncated to 3 places for a frame.)
                    if let Some(a) = self.towers[t].air.as_mut() {
                        a.pm_switch = true;
                    }
                }
            }
        }
    }

    /// Removes the projectiles boss actions destroyed.
    pub(super) fn boss_sweep(&mut self) {
        if self.projectiles.iter().any(|p| p.boss_gone) {
            self.projectiles.retain(End::Removed, |p| !p.boss_gone);
        }
    }

    /// ReflectProjectilesInRadiusAction.Process (VERIFIED-DECOMP 58.2 @0x181376170), in the boss's
    /// Process: until finalTick < roundTime, each projectile (Factory order) with CanBeReflected
    /// (@0x180fb48b0: canCollideWithBloons, no PowerProjectile or CantBeReflected) within
    /// outerRadius (DistanceSquared <= outer^2; with onlyIfImmune only when no DamageModel of it would
    /// damage the boss: not modelled, false for these bosses) is destroyed inside innerRadius, else
    /// ReflectProjectile (@0x181376630): when ApproximateIfProjectileIsAimingAtBloon (each direction
    /// component beyond +-0.01 points the way of the boss, ApproximateNormalisedDistance @0x181375f10:
    /// 0 within 1), a synced draw r turns its direction by a = ((float)(2r) - 1) x PI / 5 + PI (double
    /// sin / cos, as float), a component then above 0.25 x reflectionDamper unless it has TrackTarget,
    /// and its rotation -= (float)(a / PI) x 180.
    fn boss_reflect(&mut self, j: usize) {
        if env_flag!("RRBTD6_NO_BOSSREFLECT") {
            return;
        }
        let rc = self.round_clock;
        let list: Vec<(usize, i64, f32, f32, f32, bool)> = match self.boss_game.as_ref() {
            Some(bg) if !bg.reflect.is_empty() => bg.reflect.clone(),
            _ => return,
        };
        let bp = self.bloons[j].pos;
        let bseq = self.bloons[j].cseq;
        for (_, fin, inner2, outer2, damper, _only_immune) in list {
            if fin < rc {
                continue;
            }
            for k in 0..self.projectiles.len() {
                let p = &self.projectiles[k];
                let fx = p.spec.boss_fx.unwrap_or([true, false, false, false, false]);
                if p.boss_gone || !fx[0] || fx[1] || fx[2] {
                    continue;
                }
                // (The process list runs in creation order: a projectile made after the boss moves
                // after its Process, where the clone moved it already in the collision pass; it is
                // seen where it was, and moves along its new direction. Recording x_boss_vortex rt
                // 287: the Ace's ring of rt 286 leaves along the reflected directions.)
                let younger = p.cseq > bseq && !p.fresh;
                let at = if younger { p.prev } else { p.pos };
                let (dx, dy) = (bp[0] - at[0], bp[1] - at[1]);
                let d2 = dx * dx + dy * dy;
                if !(d2 <= outer2) {
                    continue;
                }
                if d2 < inner2 {
                    self.projectiles[k].boss_gone = true;
                    continue;
                }
                let Some(d) = p.dir else { continue };
                // (Game frame: y up.)
                let sgn = |v: f32| if v > 0.01 { 1 } else if v >= -0.01 { 0 } else { -1 };
                let near = |pv: f32, bv: f32| if 1.0 <= (pv - bv).abs() { if bv < pv { -1 } else { 1 } } else { 0 };
                let (sx, sy) = (sgn(d[0]), sgn(d[1]));
                let (nx, ny) = (near(at[0], bp[0]), near(-at[1], -bp[1]));
                if !((sx == 0 || sx == nx) && (sy == 0 || sy == ny)) {
                    continue;
                }
                let track = fx[4];
                let r = self.synced_double();
                let a = (((r + r) as f32 - 1.0) as f64 * std::f64::consts::PI) / 5.0 + std::f64::consts::PI;
                let (sn, cs) = (a.dsin() as f32, a.dcos() as f32);
                let mut x = d[0] * cs - d[1] * sn;
                let mut y = d[1] * cs + d[0] * sn;
                if !track {
                    if 0.25 < x {
                        x *= damper;
                    }
                    if 0.25 < y {
                        y *= damper;
                    }
                }
                let p = &mut self.projectiles[k];
                p.dir = Some([x, y]);
                let sf = if p.speed_pf > 0.0 { p.speed_pf } else { p.spec.speed * FRAME_TIME };
                p.vel = [x * sf, -y * sf];
                if younger {
                    p.pos = [at[0] + p.vel[0], at[1] + p.vel[1]];
                }
                if let Some(g) = p.grot.as_mut() {
                    *g -= (a / std::f64::consts::PI) as f32 * 180.0;
                }
            }
        }
    }

    pub(super) fn boss_after_move(&mut self, id: u64) {
        if self.boss_game.as_ref().and_then(|b| b.current).is_some_and(|(b, _)| b == id) {
            // (In the boss's behaviour order: the Reflect action before BuffBloonSpeed.)
            if let Some(j) = bloon_idx(&self.bloons, &self.bidx, id) {
                self.boss_reflect(j);
            }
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
        if let Some(bg) = self.boss_game.as_mut() {
            bg.buff_ran = self.sim_elapsed;
        }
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
    /// GenerateArmourAction.AddArmour (VERIFIED-DECOMP 58.2 @0x181368bd0): a layer with the model's
    /// id, tags and (int)amount as both its armour and max; Bloon.AddArmourLayer (@0x1812ee7a0)
    /// scales those by max(coopMultiplier, 1) x armourMultiplier (when > 0; neither applies to these
    /// single-player bosses: INFERRED, x_boss_dreadbloon breaks at 3750) and keeps them at least 1;
    /// then the model's slowMutator (id "Armour:WeightIncrease", speedMultiplier, no end; recording BM
    /// lines) goes on the boss. Switch RRBTD6_NO_BOSSARMOUR.
    fn boss_add_armour(&mut self, i: usize, ai: usize, a: &serde_json::Value) {
        if env_flag!("RRBTD6_NO_BOSSARMOUR") {
            return;
        }
        let amount = (a["amount"].as_f64().unwrap_or(0.0) as f32 as i32).max(1);
        let tags: Vec<String> = a["tags"].as_array().map(|v| v.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
        let mult = a["speedMultiplier"].as_f64().unwrap_or(1.0) as f32;
        let Some(bg) = self.boss_game.as_mut() else { return };
        let props = a["properties"].as_u64().unwrap_or(0) as u32;
        bg.armour.push(ArmourLayer { model: ai, tags, hp: amount, max: amount, props });
        let now = self.sim_elapsed;
        self.effect_seq += 1;
        let seq = self.effect_seq;
        let b = &mut self.bloons[i];
        b.effects.retain(|e| &*e.id != "Armour:WeightIncrease");
        b.effects.push(Effect { src: 0, overlay: Default::default(), seq, kind: EffectKind::Slow { mult, glue: 0, bonus: 0.0 }, id: "Armour:WeightIncrease".into(), frames_left: f32::INFINITY, total: f32::INFINITY, added: now, layers: u32::MAX, owner: 0, distribute: (false, false), keep: true });
    }

    /// ApplyTowerSetImmunity at index `k`: GetCurrentImmunity (VERIFIED-DECOMP 58.2 @0x181364380;
    /// not Boss Rush) is the model's immunities[k] value, 0 past the end; Bloon.TowerSetImmunity
    /// takes it. P-BOSSSETIMMUNE, RRBTD6_NO_BOSSSETIMMUNE.
    fn boss_set_immunity(&mut self, k: usize, a: &serde_json::Value) {
        let v = a["immunities"].as_array().and_then(|l| l.get(k)).and_then(|e| e["v"].as_u64()).unwrap_or(0) as u32;
        if let Some(bg) = self.boss_game.as_mut() {
            bg.immunity = (k, v);
        }
    }

    /// Bloon.PreCheckDamageOutcome's tower-set test (VERIFIED-DECOMP 58.2 @0x1812f3d20, as
    /// IsImmuneByTowerSet @0x1812f2ab0): with a TowerSetImmunity, a hit by a projectile whose tower
    /// set (Projectile +0x1c0) contains it and equals it, with damage above 0, is an immune hit
    /// (recording x_boss_dreadbloon: the Primary Dart, Bomb and Ice Monkeys do nothing to it in
    /// phase 1, Super Brittle only goes on at rt 341). Armour or not.
    pub(super) fn boss_set_immune(&self, id: u64, tower: u64) -> bool {
        if env_flag!("RRBTD6_NO_BOSSSETIMMUNE") {
            return false;
        }
        let Some(bg) = self.boss_game.as_ref() else { return false };
        let imm = if bg.current.is_some_and(|c| c.0 == id) { bg.immunity.1 } else { bg.set_immune.get(&id).copied().unwrap_or(0) };
        if imm == 0 {
            return false;
        }
        let set = self.towers.iter().position(|t| t.id == tower).and_then(|t| self.tier(t)).map_or(0, |t| t.set);
        set & imm == imm && set == imm
    }

    /// Bloon.PreCheckDamageOutcome's property mask (VERIFIED-DECOMP 58.2 @0x1812f3d20): with armour,
    /// the last layer's properties, not the model's (the Dreadbloon's Lead, 1, gone while armoured:
    /// recording x_boss_dreadbloon, the armour breaks at rt 283 after its sharp hits counted).
    /// WillDamageBloon (@0x1812f66c0) keeps the model's. P-BOSSARMOUR.
    pub(super) fn boss_hit_props(&self, id: u64, props: u32) -> u32 {
        if env_flag!("RRBTD6_NO_BOSSARMOUR") || !self.boss_armoured(id) {
            return props;
        }
        self.boss_game.as_ref().and_then(|b| b.armour.last()).map_or(props, |l| l.props)
    }

    /// Spawner.AddEmissions for a boss action: one emission of `kind` due at round frame `due`
    /// (Spawner.Process makes it once its time <= the round's elapsed frames), its bloon getting
    /// TowerSetImmunity `imm`. HYPOTHESIS: the path by the clone's emission index 0 (one-path maps
    /// only in the recordings).
    fn boss_emit(&mut self, due: u32, kind: usize, imm: u32) {
        let Some(bg) = self.boss_game.as_mut() else { return };
        bg.emit_seq += 1;
        let seq = bg.emit_seq;
        bg.emit_imm.push((due, seq, kind, imm));
        // (Due already: this frame's spawns, made after the collisions as the Spawner's are.)
        if due <= self.round_frame {
            let path = self.spawn_tracks.first().copied().unwrap_or(0) as u8;
            self.frame_spawns.push((kind, path));
            return;
        }
        // (Spawner.AddEmissions (VERIFIED-DECOMP 58.2 @0x1812b14c0) appends to the round's emission
        // list, so a round emission due the same frame goes first: recording x_boss_dreadbloon rt
        // 604, the round's Black before the rock. `BOSS_EMIT_IDX` sorts after every round index;
        // its spawn path is the first. P-BOSSROCKS.)
        let idx = if env_flag!("RRBTD6_NO_BOSSROCKS") { 0 } else { super::BOSS_EMIT_IDX };
        self.pending.push((due, kind, idx));
        self.pending.sort_by_key(|p| std::cmp::Reverse((p.0, p.2)));
    }

    /// A bloon the Spawner made (bloon `j`): if a boss emission of its kind was due, it takes that
    /// emission's TowerSetImmunity (BloonEmissionModel +0x44).
    pub(super) fn boss_emitted(&mut self, j: usize) {
        let (id, kind) = (self.bloons[j].id, self.bloons[j].kind);
        let Some(bg) = self.boss_game.as_mut() else { return };
        let Some(k) = bg.emit_imm.iter().enumerate().filter(|(_, e)| e.2 == kind).min_by_key(|(_, e)| (e.0, e.1)).map(|(k, _)| k) else { return };
        let (_, _, _, imm) = bg.emit_imm.remove(k);
        if imm != 0 {
            bg.set_immune.insert(id, imm);
        }
    }

    /// SpawnBloonsUntilArmourBreaksAction.Process (VERIFIED-DECOMP 58.2 @0x181377760) while
    /// isSpawningBloons: framesToNextSpawn counts down, and at 0 one emission of bloonType goes to
    /// the Spawner (immunity: the boss's with inheritImmunityFromParent, else none) and
    /// framesToNextSpawn = (int)(timeBetweenSpawns x 60) (recording x_boss_dreadbloon: a rock the
    /// frame after the skull's pack, rt 287). OnArmourBroken stops it (`boss_armour_damage`).
    fn boss_rock_process(&mut self) {
        if env_flag!("RRBTD6_NO_BOSSROCKS") {
            return;
        }
        let Some(bg) = self.boss_game.clone() else { return };
        let Some(tier) = bg.tier.as_ref() else { return };
        for (n, &(ai, on, frames)) in bg.rock_spawn.iter().enumerate() {
            if !on {
                continue;
            }
            if frames > 0 {
                self.boss_game.as_mut().unwrap().rock_spawn[n].2 = frames - 1;
                continue;
            }
            let a = &tier.behaviors[ai];
            let Some(&kind) = a["bloonType"].as_str().and_then(|s| self.by_name.get(s)) else { continue };
            let imm = if a["inheritImmunityFromParent"] == true { bg.immunity.1 } else { 0 };
            let due = self.round_frame + 1;
            self.boss_emit(due, kind, imm);
            self.boss_game.as_mut().unwrap().rock_spawn[n].2 = (a["timeBetweenSpawns"].as_f64().unwrap_or(0.0) as f32 * 60.0) as i32;
        }
    }

    /// Whether bloon `id` is the boss with armour on (Bloon.get_HasArmour).
    pub(super) fn boss_armoured(&self, id: u64) -> bool {
        self.boss_game.as_ref().is_some_and(|b| b.current.is_some_and(|c| c.0 == id) && !b.armour.is_empty())
    }

    /// Bloon.ExecuteDamageTask / RecieveDamage with armour on (VERIFIED-DECOMP 58.2 @0x1812f1020 /
    /// @0x1812f43d0): GetModifiedBloonDamage (@0x1812f1a10) skips the bloon behaviours' modifiers
    /// (the skull cap, DamageReduction), then each of the hitting projectile's
    /// DamageModifierForTag models whose tags meet the layer's (CalculateExtraTagDamageForArmour
    /// @0x1812ef460: mustIncludeAllTags needs all of them, else any; x damageMultiplier when above 1,
    /// + damageAddative when above 0, on the running total) adds to it. The damage comes off the
    /// last layer's armour, not health, and no HealthPercentTrigger runs; at or past what's left the
    /// layer goes (the excess is lost) and OnArmourBroken fires: GenerateArmourAction's handler
    /// (@0x181368d40) takes the slow mutator off. Returns true when the armour took the hit.
    pub(super) fn boss_armour_damage(&mut self, i: usize, dmg: i32) -> bool {
        let id = self.bloons[i].id;
        if env_flag!("RRBTD6_NO_BOSSARMOUR") || !self.boss_armoured(id) {
            return false;
        }
        let mods = std::mem::take(&mut self.armour_mods);
        let bg = self.boss_game.as_mut().unwrap();
        let layer = bg.armour.last_mut().unwrap();
        let mut d = dmg as f32;
        for m in &mods {
            let want: Vec<&str> = m.tag.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            if m.all && !want.iter().all(|w| layer.tags.iter().any(|t| t == w)) {
                continue;
            }
            if layer.tags.iter().any(|t| want.contains(&t.as_str())) {
                let mut v = d;
                if m.mult > 1.0 {
                    v *= m.mult;
                }
                if m.add > 0.0 {
                    v += m.add;
                }
                d += v - d;
            }
        }
        let d = d as i32;
        if d < layer.hp {
            layer.hp -= d;
        } else {
            bg.armour.pop();
            // (SpawnBloonsUntilArmourBreaksAction.OnArmourBroken: StopSpawningBloons.)
            bg.rock_spawn.iter_mut().for_each(|r| r.1 = false);
            self.bloons[i].effects.retain(|e| &*e.id != "Armour:WeightIncrease");
        }
        true
    }

    /// Bloon.Damage's BloonBehavior.GetModifiedDamage pass on the boss: each HealthPercentTrigger in
    /// turn (see boss_logic::HealthTrigger::modified_damage). Switch RRBTD6_NO_BOSSFALLTHROUGH.
    pub(super) fn boss_modified_damage(&self, i: usize, dmg: i32) -> i32 {
        if env_flag!("RRBTD6_NO_BOSSFALLTHROUGH") {
            return dmg;
        }
        let Some(bg) = self.boss_game.as_ref() else { return dmg };
        let health = self.bloons[i].hp as i32;
        // DamageReduction.GetModifiedDamage (VERIFIED-DECOMP 58.2 @0x1813245e0): the damage less
        // DamageReductionModel.amount, nothing off with armour on (get_HasArmour); in the model's
        // behaviour order, before its HealthPercentTrigger (recording x_boss_dreadbloon_elite rt 293:
        // a Sun Temple bolt's 80 + Cripple MOAB's 5 takes 84 off DreadbloonElite1, amount 1).
        // P-BOSSDMGREDUCE, RRBTD6_NO_BOSSDMGREDUCE.
        // (Not on a hit of 0: recording x_boss_dreadbloon_elite rt 385, the Bloon Crush bombs' 0 hits
        // leave the boss's health as it is. INFERRED: Bloon.Damage isn't reached with 0.)
        let reduce = if env_flag!("RRBTD6_NO_BOSSDMGREDUCE") || dmg <= 0 || self.boss_armoured(self.bloons[i].id) {
            0.0
        } else {
            bg.tier.iter().flat_map(|t| t.behaviors.iter()).filter(|b| b["type"] == "DamageReductionModel").filter_map(|b| b["amount"].as_f64()).sum::<f64>() as f32
        };
        bg.triggers.iter().fold(dmg as f32 - reduce, |d, t| t.modified_damage(health, d)) as i32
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

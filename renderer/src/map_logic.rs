//! A map's removeables and map events (Map.SellRemoveable, Triggers.MapEvent and its triggers and
//! actions), from map.json's "logic" (tools/assets/export_map_mechanics.py). A child of game.rs.
//!
//! VERIFIED-DISASM: Map.SellRemoveable @0x180f5e810, MapEvent.IsTriggered, AfterRoundTrigger.TriggerCond
//! @0x180f7a5b0 and OnRoundEnd, PreBloonSpawnTrigger.OnPreBloonSpawn, Map.CreateArea. Not run against a
//! recording of these maps. Not modelled: the triggers and actions the export leaves out (clicks, sim
//! time, start of round, moving areas, projectiles...), towers removed by a new area
//! (FindAndDestroyTowersIfInInvalidLocations), RegenRemovable.

use super::*;
use crate::data::{Area, MapPath};
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug, Default)]
pub struct LogicDef {
    #[serde(default)]
    pub removeables: Vec<RemoveableDef>,
    #[serde(default)]
    pub events: Vec<EventDef>,
    /// EnablePathTargetZoneActions: position (clone frame), range, enableOnInit.
    #[serde(default)]
    pub target_zones: Vec<TargetZoneDef>,
    /// ShipCaptureController: each side's path ids.
    #[serde(default)]
    pub ship_capture: Option<ShipCaptureDef>,
    /// RegenRemovables: id and isActive at the start.
    #[serde(default)]
    pub regens: Vec<RegenDef>,
    /// MovingPlatformActions (Sanctuary).
    #[serde(default)]
    pub platforms: Vec<PlatformDef>,
    /// Map props the player taps (map_clicks.rs).
    #[serde(default)]
    pub clicks: Vec<ClickDef>,
    /// MapGizmos (map_gizmos.rs).
    #[serde(default)]
    pub gizmos: Vec<super::map_gizmos::GizmoDef>,
    /// ApplyTowerFreeze (Glacial Trail): stunFrequencyRounds, stunDurationRounds, ignoreList.
    #[serde(default)]
    pub tower_freeze: Option<TowerFreezeDef>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct TowerFreezeDef {
    pub every: i32,
    pub rounds: u32,
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// An OnClickHandler the player taps: its component id, GameObject, ground point (clone frame) and
/// clicksBeforeActivate / activationsTillDestroy / activationLockTime / clickInterval.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct ClickHandlerDef {
    pub id: i64,
    #[allow(dead_code)]
    pub go: i64,
    pub at: [f32; 2],
    pub clicks: i32,
    pub till: i32,
    pub lock: f32,
    pub interval: f32,
    /// PlayAnimationOnClick (VERIFIED-DECOMP 58.2 OnActivate @0x180525090): on activation,
    /// SetTrigger(trigger) on each Animator under it (map_clicks.rs `anims`, map_motion.rs).
    #[serde(default)]
    pub anim: Option<ClickAnimDef>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ClickAnimDef {
    pub trigger: String,
    /// The Animators' scene paths (map_motion.rs rigs by path).
    pub paths: Vec<String>,
}

/// A name Map.InteractableClicked gets: an InteractableClick's (its wired handler flattened in), or
/// an InteractableClickSequence's (its steps, timeToBreakSequence).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct ClickDef {
    pub name: String,
    #[serde(default)]
    pub handler: Option<ClickHandlerDef>,
    #[serde(default)]
    pub steps: Vec<ClickHandlerDef>,
    #[serde(default, rename = "break")]
    pub break_after: f32,
    /// Untappable until an event's ClickActive turns it on (HYPOTHESIS P-CLICKGATE, see
    /// `map_click`).
    #[serde(default)]
    pub inactive: bool,
}

/// A MovingPlatformAction: its areas, triggerNumToStateNum, stateTimes, the x / z position and y
/// rotation AnimationCurves ([time, value, inSlope, outSlope] keys) and the areas' authored
/// outlines.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct PlatformDef {
    pub id: i64,
    pub areas: Vec<i64>,
    pub map: Vec<usize>,
    pub times: Vec<f32>,
    /// startingState (GotoPreAction's; not run at a game's start: recording
    /// map_features_new/map_sanctuary_platforms_r40, the catch-up from the authored pose alone
    /// gives the game's outlines to the bit).
    #[serde(default)]
    #[allow(dead_code)]
    pub start: usize,
    #[serde(default)]
    pub x: Vec<[f32; 4]>,
    #[serde(default)]
    pub z: Vec<[f32; 4]>,
    #[serde(default)]
    pub r: Vec<[f32; 4]>,
    #[serde(default)]
    pub authored: Vec<AuthoredArea>,
}

/// An Area's outline as the scene has it: local (x, z) points and its Transform's world position.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct AuthoredArea {
    pub id: i64,
    pub pos: [f32; 3],
    #[serde(default)]
    pub rot: Option<[f32; 4]>,
    #[serde(default)]
    pub scale: Option<[f32; 3]>,
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub holes: Vec<Vec<[f32; 2]>>,
}

/// One MovingPlatformAction's state: currentTime, destinationTime (doubles), triggerCount,
/// processMovement, needToUpdateThrowCache.
#[derive(Clone, Copy, Default, Debug)]
struct PlatformState {
    current: f64,
    dest: f64,
    count: i32,
    process: bool,
    need_end: bool,
}

/// AnimationCurve.Evaluate for a curve of plain (unweighted, finite-tangent) keys, clamped
/// outside them (pre / postWrapMode Clamp). HYPOTHESIS P-CURVEEVAL: Unity's segment cache
/// (dx = max(rhs.time - lhs.time, 0.0001), dy, length = 1 / dx^2, d1 = outSlope x dx, d2 = inSlope x
/// dx, c0 = (d1 + d2 - dy - dy) x length / dx, c1 = (dy + dy + dy - d1 - d1 - d2) x length,
/// c2 = outSlope, c3 = value; t' = t - lhs.time; ((c0 t' + c1) t' + c2) t' + c3) in f32;
/// RRBTD6_HERMITE_BASIS evaluates the Hermite basis form instead. An empty curve is 0
/// (MoveSimAreas reads a missing curve as 0).
pub(crate) fn curve_eval(keys: &[[f32; 4]], t: f32) -> f32 {
    if keys.is_empty() {
        return 0.0;
    }
    if keys.len() == 1 || t <= keys[0][0] {
        return keys[0][1];
    }
    let last = keys[keys.len() - 1];
    if t >= last[0] {
        return last[1];
    }
    let i = keys.iter().rposition(|k| k[0] <= t).unwrap_or(0).min(keys.len() - 2);
    let (lhs, rhs) = (keys[i], keys[i + 1]);
    if env_flag!("RRBTD6_HERMITE_BASIS") {
        let dx = rhs[0] - lhs[0];
        let u = (t - lhs[0]) / dx;
        let (u2, m0, m1) = (u * u, lhs[3] * dx, rhs[2] * dx);
        let u3 = u2 * u;
        return (2.0 * u3 - 3.0 * u2 + 1.0) * lhs[1] + (u3 - 2.0 * u2 + u) * m0 + (u3 - u2) * m1 + (-2.0 * u3 + 3.0 * u2) * rhs[1];
    }
    let dx = (rhs[0] - lhs[0]).max(0.0001);
    let dy = rhs[1] - lhs[1];
    let length = 1.0 / (dx * dx);
    let (d1, d2) = (lhs[3] * dx, rhs[2] * dx);
    let c0 = (d1 + d2 - dy - dy) * length / dx;
    let c1 = (dy + dy + dy - d1 - d1 - d2) * length;
    let tt = t - lhs[0];
    if env_flag!("RRBTD6_CURVE_FMA") {
        return tt.mul_add(tt.mul_add(tt.mul_add(c0, c1), lhs[3]), lhs[1]);
    }
    (tt * (tt * (tt * c0 + c1) + lhs[3])) + lhs[1]
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct RegenDef {
    pub id: i64,
    /// Its GameObject's name (the RegenRemovableModel's name).
    #[serde(default)]
    #[allow(dead_code)]
    pub name: String,
    pub active: bool,
    /// The Area under its GameObject (MapLoader.GatherMapAreasAndBlockers @0x18180e920:
    /// GetComponentInParent<RegenRemovable> -> RegenRemovableModel.areaId); 0: none.
    #[serde(default)]
    pub area: i64,
    /// RegenRemovableModel.setInactiveOnRemoved.
    #[serde(default)]
    pub inactive_on_removed: bool,
    /// LinearRoundBasedCost; none: free (Ancient Portal's switches).
    #[serde(default)]
    pub cost: Option<RegenCost>,
}

/// LinearRoundBasedCostModel: defaultCost, costIncrease, firstRoundForIncrease, roundsBetweenIncreases.
#[derive(Deserialize, Clone, Copy, Debug, Default)]
pub struct RegenCost {
    pub base: f32,
    pub inc: f32,
    pub first: i32,
    pub between: i32,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct RemoveableDef {
    pub id: i64,
    #[allow(dead_code)]
    pub name: String,
    pub cost: i32,
    pub active: bool,
    pub destroy_area: bool,
    /// The Area scripts below it (Map.GetAreasLinkedToRemovable).
    pub areas: Vec<i64>,
    /// Parts of the map's model that go when it's sold.
    pub hide: Vec<usize>,
    /// Seconds the display keeps them after the sale (HideObjectOnRemoveableSold.delay, display
    /// only: Map.SellRemoveable VERIFIED-DECOMP @0x180f5e810 destroys the removeable at once).
    #[serde(default)]
    pub hide_delay: f32,
    /// Display-side sale scripts (Unity map scripts on OnRemoveableSold; nothing in the sim):
    /// PlayAnimationOnRemoveableSold (Cracked's pickaxe worker) and PlayEffectOnRemoveableSold.
    #[serde(default)]
    pub sold_anims: Vec<SoldAnim>,
    #[serde(default)]
    pub sold_fx: Vec<SoldFx>,
    /// Removeable.textKey: the panel's localized text ("Build Map Object" = "Build for ${0}" on
    /// High Finance, recording obstacle_buy_highfinance); none: "Removable Cost".
    #[serde(default)]
    pub text_key: Option<String>,
    /// CreateObjectOnRemoveableSold: parts of the map's model (exported "inactive", hidden at load)
    /// shown `show_delay` s after the sale (High Finance's finished building).
    #[serde(default)]
    pub show: Vec<usize>,
    #[serde(default)]
    pub show_delay: f32,
}

/// PlayAnimationOnRemoveableSold (PerformAction VERIFIED-DECOMP @0x181829630, Update @0x181829ad0):
/// the scene's inactive object at `path` is activated at world `pos` / rotation `rot` (Unity space,
/// quaternion x y z w), its PlayableAnimatorSimple clip played from 0, and deactivated once
/// `length` seconds have passed.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct SoldAnim { pub path: String, pub pos: [f32; 3], pub rot: [f32; 4], pub length: f32 }

/// PlayEffectOnRemoveableSold: the effect (effects/<effect>) at world `pos` / rotation `rot` (Unity
/// quaternion x y z w; PerformAction @0x181829e60 keeps both) after `delay` seconds. Peninsula's
/// splash sits offset in its prefab, so only the rotation puts it on the kelp (recording
/// obstacle_buy_peninsula).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct SoldFx { pub effect: String, pub pos: [f32; 3], #[serde(default)] pub rot: Option<[f32; 4]>, pub delay: f32 }

#[derive(Deserialize, Clone, Debug, Default)]
pub struct EventDef {
    pub id: i64,
    pub once: bool,
    pub all: bool,
    pub active: bool,
    pub triggers: Vec<Trigger>,
    pub actions: Vec<Action>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind")]
pub enum Trigger {
    /// missed: triggerOnceIfRoundMissed (TriggerCond: a round index past `round` fires it once).
    AfterRound { round: i32, nth: i32, primes: bool, #[serde(default)] missed: bool },
    StartMap,
    PreBloonSpawn { tag: String },
    RemoveableSold { id: i64 },
    StartRound { round: i32, nth: i32, primes: bool, from_start: bool },
    /// Frames of play, or of round time.
    SimTime { frames: u32, round_time: bool },
    /// percent: of the starting lives, instead of `lives`.
    LivesLower { lives: i32, percent: Option<f64> },
    /// OnMapLoadedWithActiveRegenRemovableTrigger: only on loading a save (SetSaveData), so never here.
    RegenLoad { apply_inactive: bool },
    /// RepeatableTrigger: Init (@0x1812cb3e0) adds CheckIfTriggered to its triggeredBy
    /// RegenRemovableModel's OnRemoved (+0x60), invoked by RegenRemovable.Remove (a sale).
    RegenRemoved { id: i64 },
    /// InteractableClickTrigger.OnClick (VERIFIED-DECOMP @0x1812c3c10): Map.InteractableClicked's name
    /// equals the InteractableClick's GameObject name; with cooldownDurationFrames > 0, ignored until
    /// roundTime >= lastFrameActivated + cooldown (lastFrameActivated starts at -cooldown,
    /// Initialise @0x1812c3b30), then lastFrameActivated = roundTime. Also
    /// InteractableClickSequenceTrigger.SeqComplete (@0x1812c3900): the sequence's name, cd 0.
    /// Only while its event is active (Init subscribes, DeInit unsubscribes).
    Click { name: String, cd: u32 },
    /// TowerPlacedTrigger.CheckTower (VERIFIED-DECOMP 58.2 @0x1812d0940), run by OnTowerCreated /
    /// OnTowerUpgraded / OnTowerMutated (all @0x1812d0e50) while its event is active (Init
    /// @0x1812d0c60 subscribes): the tower's baseId is `tower` (any when empty), its tier on each
    /// path >= tiers[i], and mutated by one of `mutators` (all of them with `all_mutators`).
    /// (Mutators aren't modelled: a trigger that lists any never fires; none of the maps lists one.)
    TowerPlaced { tower: String, tiers: Vec<i32>, #[serde(default)] mutators: Vec<String>, #[serde(default)] all_mutators: bool },
    /// A newer export's kind: never fires, and the map still loads.
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ShipCaptureDef {
    pub left: Vec<i64>,
    pub right: Vec<i64>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct TargetZoneDef {
    pub id: i64,
    pub pos: [f32; 2],
    pub range: f32,
    #[serde(default)]
    pub init: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum Action {
    /// EnableGameObjectAction (delay 0) over a tappable prop's GameObject: SetActive(turnOn) at once
    /// (PerformAction / ShowGameObjects, VERIFIED-DECOMP 58.2 @0x181824100 / @0x1818242c0), so the
    /// prop can be tapped from then (HYPOTHESIS P-CLICKGATE, `map_click`).
    ClickActive { name: String, active: bool },
    /// DarkDungeonsFireTriggerAction: the statue notes fire `fire` (0 left, 1 right) lit for
    /// `duration` seconds of real time (DarkDungeonsStatue.OnFireActivated @0x1812a4170,
    /// Time.realtimeSinceStartup): only its popup reads it (map_gizmos.rs statue_fires).
    StatueFire { fire: usize, duration: f32 },
    Path { id: i64, active: bool },
    Area { ids: Vec<i64>, create: bool },
    Removeable { id: i64, active: bool },
    Sell { id: i64 },
    Event { id: i64, active: bool },
    /// RotateAreaAction: `area` turns `rotation` degrees (Unity's sense) over `duration` seconds
    /// about `pivot` (clone frame), with the towers on it.
    RotateArea { id: i64, area: i64, rotation: f32, duration: f32, pivot: [f32; 2] },
    /// CycleAreasAction: one of `ids` off (invert) or on, the rest the other way, turning with the round.
    CycleAreas { ids: Vec<i64>, invert: bool, from_start: bool, per: i32 },
    /// EnablePathTargetZoneAction: the zone `id` of LogicDef::target_zones.
    EnableTargetZone { id: i64 },
    /// Tower.UpdateThrowCache for every tower (ToggleSplitterAction.PerformAction's end).
    ThrowCache,
    /// SetAreaActiveAction: the area's Area.isActive.
    AreaActive { id: i64, active: bool },
    /// SuspendTowersOnAreaAction: Tower.Suspend (Unsuspend with `unsuspend`) for every tower
    /// whose areaPlacedOn is `area`.
    Suspend {
        area: i64,
        #[serde(default)]
        unsuspend: bool,
    },
    /// SetRegenRemovableActiveAction: the RegenRemovable's isActive.
    RegenActive { id: i64, active: bool },
    /// MovingPlatformAction: LogicDef::platforms' `id`.
    MovingPlatform { id: i64 },
    /// PlayMusicUnityAction: InGameMusicFactory.SwitchNewMusicTrack(id) (`LogicState::music`).
    Music { id: String },
    /// PlayAnimationAction (VERIFIED-DECOMP 58.2): PerformAction (@0x181829480) is the Animator at
    /// `path` SetTrigger(trigger); GotoPostAction (@0x1818293f0, an event caught up at the start:
    /// MapEvent.PostTrigger -> MapEventModel.GotoPostActions) SetTrigger(post). Cosmetic: only
    /// `LogicState::anims` (the renderer's map_motion.rs plays it).
    Anim { id: i64, path: String, trigger: String, post: String },
    /// CycleAnimationsAction (VERIFIED-DECOMP 58.2 PerformAction @0x181823450, GotoPostAction
    /// @0x181823330): index i = (currentRound [- startRound with fromStartingRound] - 1) /
    /// Max(1, roundsPerRotate); unchanged from lastRotationIndex (-1 at first, .ctor @0x181823560),
    /// nothing; else animations[i % m].SetTrigger(triggers[i % n]) (posts when caught up). The
    /// round is `LogicState::anim_round`. Cosmetic: only `LogicState::anims`.
    CycleAnim { id: i64, paths: Vec<Option<String>>, triggers: Vec<String>, posts: Vec<String>, from_start: bool, per: i32 },
    /// EmitProjectileAction (`logic_emit`): game.json map_projectiles[proj] at `pos` (clone frame,
    /// height `z`) after `delay` frames; setDirection / emitRotationDegrees; targetPriority and
    /// targetRange.
    Emit {
        proj: String,
        pos: [f32; 2],
        #[serde(default)]
        z: f32,
        #[serde(default)]
        delay: i64,
        #[serde(default)]
        set_dir: bool,
        #[serde(default)]
        rot: f32,
        #[serde(default)]
        priority: String,
        #[serde(default)]
        range: f32,
    },
    /// A newer export's kind: does nothing, and the map still loads.
    #[serde(other)]
    Other,
}

/// One removeable's state in `LogicState::removeables`.
#[derive(Clone, Copy, Default)]
struct RemoveableState {
    active: bool,
    sold: bool,
}

#[derive(Clone, Default)]
pub struct LogicState {
    pub def: crate::game::Shared<LogicDef>,
    removeables: Vec<RemoveableState>,
    events_active: Vec<bool>,
    /// MapTrigger.triggered per event, per trigger.
    triggered: Vec<Vec<bool>>,
    /// AfterRoundTrigger hasTriggeredFromRoundSkip and its trigger count (CheckIfTriggered), per
    /// event, per trigger (filled on first use).
    round_skip: Vec<Vec<(bool, i32)>>,
    /// Every Area of the map: DestroyArea and CreateArea move them out of and into `Game::areas`.
    pub(super) pool: crate::game::Shared<Vec<Area>>,
    /// The active paths' data (parallel to `Game::tracks`), and paths not yet on the map.
    paths: crate::game::Shared<Vec<MapPath>>,
    pub(crate) dormant: crate::game::Shared<Vec<MapPath>>,
    /// Every path's id in the map's order (Splitter.paths: UpdateActivePaths keeps that order).
    path_order: Vec<i64>,
    splitter_ids: Vec<i64>,
    spawner: Option<crate::map_routes::SpawnerDef>,
    pub(super) reversed: bool,
    /// Model parts newly hidden; the renderer takes them.
    pub hide_parts: Vec<usize>,
    /// The music track a PlayMusicUnityAction last switched to (the renderer follows it).
    pub music: Option<String>,
    /// Every Animator.SetTrigger the map's PlayAnimationActions made, (animator path, label), in
    /// order: the renderer plays the ones it hasn't (map_motion.rs). Nothing in the simulation reads it.
    pub anims: Vec<(String, String)>,
    /// Lives leaked since the last step's check (a leak happens while its bloon is borrowed).
    pub lives_lost: f64,
    /// RotateAreaAction per action id: (area, pivot, rotationPerFrame (radians), durationFrames,
    /// spinList (start frames), currRotation).
    spins: Vec<(i64, i64, [f32; 2], f32, i64, Vec<i64>, f32)>,
    /// While logic_start runs: each caught-up event's trigger count.
    catch_up: Option<Vec<(i64, i32)>>,
    /// Areas a caught-up RotateAreaAction turned (GotoPostAction: Map.RotateArea with
    /// updateThrowCache off), with the step: towers on them then are on the move.
    caught_areas: Vec<(i64, u64)>,
    /// ShipCaptureController.left/rightShipLastState (ShipState: 0 None, 1 Arriving, 2 Docked,
    /// 3 Leaving).
    ship_states: (i32, i32),
    /// Path ids Map.ChangePathActiveness turned off: not routed to (Splitter.activePaths).
    inactive: Vec<i64>,
    /// CycleAreasAction.lastRotationIndex per action (keyed by its first area id).
    cycle_last: Vec<(i64, i32)>,
    /// CycleAnimationsAction.currentRound / startRound (every one gets the same: MapLoader.UpdateRound
    /// / SetStartRound @0x181811dd0 / @0x181811590 call each MapUnityAction's): at load
    /// GameModel.startRound for both (_LoadGameEnumerator_d__8.MoveNext @0x180841fd0, a new game);
    /// InGame.RoundEnd (@0x180dddb60) sets highestCompletedRound + 2 (UI.UpdateRoundForMap
    /// @0x18084c2f0, isSet false), after the map's AfterRound events ran: Simulation.RoundEnd
    /// (@0x180bf7d60) runs the map triggers before its (round, highestCompletedRound) event.
    anim_round: i32,
    anim_start: i32,
    /// CycleAnimationsAction.lastRotationIndex per action id.
    anim_last: Vec<(i64, i32)>,
    /// While logic_round_end runs.
    in_round_end: bool,
    /// Areas SetAreaActiveAction turned off (Area.isActive false): out of `Game::areas` (every
    /// Map.areas walk skips them), their blockers kept.
    area_off: Vec<i64>,
    /// RegenRemovable isActive per id.
    regen_active: Vec<(i64, bool)>,
    /// SimTimeElapsedTrigger.startedCountingAt (play frames, round frames) per (event, trigger):
    /// Init, when MapEvent.SetActive turns the event on (@0x1812c6500); none: 0.
    sim_start: Vec<((usize, usize), (u32, u32))>,
    /// InteractableClickTrigger.lastFrameActivated per (event, trigger).
    click_last: Vec<((usize, usize), i64)>,
    /// Tappable props' names that can't be tapped now (ClickDef.inactive, ClickActive).
    clicks_off: Vec<String>,
    /// Per LogicDef::gizmos, per behaviour (map_gizmos.rs).
    pub(super) gizmos: Vec<Vec<super::map_gizmos::GizmoState>>,
    /// DarkDungeonsFireTriggerActions run per fire, with the last duration.
    pub(super) statue_fires: [(u32, f32); 2],
    /// Per LogicDef::platforms.
    platforms: Vec<PlatformState>,
    /// The platforms' authored outlines are in place.
    platforms_placed: bool,
    /// EmitProjectileAction.emitProjectileAt (Simulation.time, `sim_elapsed`) per action (by its
    /// `proj` key), with the action: a delayed emit waiting for `logic_emit_process`.
    emit_at: Vec<(u64, Action)>,
}

impl LogicState {
    /// Removeable `i` (of def.removeables) has been sold (the display's sale scripts).
    pub fn removeable_sold(&self, i: usize) -> bool {
        self.removeables.get(i).is_some_and(|r| r.sold)
    }

    pub fn new(map: &crate::data::MapData, paths: Vec<MapPath>, splitter_ids: Vec<i64>, reversed: bool) -> Self {
        let def = map.logic.clone().unwrap_or_default();
        LogicState {
            removeables: def.removeables.iter().map(|r| RemoveableState { active: r.active, sold: false }).collect(),
            events_active: def.events.iter().map(|e| e.active).collect(),
            triggered: def.events.iter().map(|e| vec![false; e.triggers.len()]).collect(),
            round_skip: Vec::new(),
            spins: Vec::new(),
            catch_up: None,
            caught_areas: Vec::new(),
            ship_states: (0, 0),
            inactive: Vec::new(),
            cycle_last: Vec::new(),
            anim_round: -1,
            anim_start: -1,
            anim_last: Vec::new(),
            in_round_end: false,
            area_off: Vec::new(),
            regen_active: def.regens.iter().map(|r| (r.id, r.active)).collect(),
            sim_start: Vec::new(),
            click_last: Vec::new(),
            clicks_off: def.clicks.iter().filter(|c| c.inactive).map(|c| c.name.replace(' ', "_")).collect(),
            gizmos: def.gizmos.iter().map(|g| vec![Default::default(); g.behaviors.len()]).collect(),
            statue_fires: [(0, 0.0); 2],
            platforms: vec![PlatformState::default(); def.platforms.len()],
            platforms_placed: false,
            emit_at: Vec::new(),
            pool: map.areas.clone().into(),
            paths: paths.into(),
            dormant: map.paths.iter().filter(|p| !p.active && p.points.len() > 1).cloned().collect(),
            path_order: map.paths.iter().map(|p| p.id).collect(),
            splitter_ids,
            spawner: map.spawner_for(reversed).cloned(),
            reversed,
            hide_parts: Vec::new(),
            music: None,
            anims: Vec::new(),
            lives_lost: 0.0,
            def: def.into(),
        }
    }

    /// AfterRoundTrigger.TriggerCond for round index `r` with triggerOnceIfRoundMissed
    /// (VERIFIED-DECOMP @0x180f7a5b0): once the skip has fired, a count of 0 always fires; before
    /// it, an index past `round` fires and sets it; otherwise the plain condition.
    fn after_round_cond(r: i32, round: i32, nth: i32, primes: bool, missed: bool, skip: &mut (bool, i32)) -> bool {
        if missed {
            if skip.0 {
                if skip.1 == 0 {
                    return true;
                }
            } else if r > round {
                skip.0 = true;
                return true;
            }
        }
        LogicState::after_round(r, round, nth, primes)
    }

    /// AfterRoundTrigger.GetTriggerCount's count for round index `r` (CheckIfTriggered @0x180f79f20).
    fn after_round_count(r: i32, round: i32, nth: i32, primes: bool) -> i32 {
        if primes {
            return (1..=r + 1).filter(|&k| LogicState::after_round(k, i32::MAX, 0, true)).count() as i32;
        }
        if round > r {
            return 0;
        }
        if nth > 0 { (r - round) / nth + 1 } else { 1 }
    }

    /// AfterRoundTrigger.TriggerCond for round index `r` (without triggerOnceIfRoundMissed).
    fn after_round(r: i32, round: i32, nth: i32, primes: bool) -> bool {
        if r == round {
            return true;
        }
        if r > round && nth > 0 {
            return (r - round) % nth == 0;
        }
        primes && r >= 2 && (2..r).take_while(|d| d * d <= r).all(|d| r % d != 0)
    }
}

/// VERIFIED-DECOMP P-ARSPAWNERROUND: AfterRoundTrigger.TriggerCond(k) (58.2 @0x1812b9cf0) tests
/// Spawner.get_CurrentRound (@0x1812b5370, a KonFuze int) + k - 1, and CheckIfTriggered's count
/// (@0x1812b9660) uses CurrentRound - 1 as the round index: the Spawner's round is 1-based (round
/// index + 1; Spawner.SetRound(n) @0x1812b4c10 stores n and n - 1 as the emitting index). At load
/// and on a round set CheckIfTriggered tests index and index + 1; at a round's end the Spawner is
/// already on the next round (index + 2). Recordings: map_polyphemus_suspend_r45 (Standard, round 45):
/// TriggerEyeClose (round 6, every 10) fires as round index 44 ends (46); at load in CHIMPS (index
/// 5: 6) it fires (_water_r40, _eye_r6), on Hard (index 2: 3) not; mp_quarry_sub (round 39, set to
/// index 39) fires at the set. RRBTD6_NO_ARSPAWNERROUND: the round index as before.
fn ar_spawner_offset(k: i32) -> i32 {
    if env_flag!("RRBTD6_NO_ARSPAWNERROUND") { 0 } else { k }
}

impl Game {
    /// Map.GetAreaAtPoint (VERIFIED-DECOMP @0x180f57ea0) as TowerManager.GetAreaDiscount calls it:
    /// the first active scene area (not type 5) holding `p`, else the base area.
    pub(crate) fn area_at_point(&self, p: [f32; 2]) -> Option<&Area> {
        self.areas
            .iter()
            .skip(1)
            .find(|a| a.kind != crate::data::AREA_SKIPPED && Self::in_area(p, a))
            .or_else(|| self.areas.first().filter(|a| Self::in_area(p, a)))
    }

    /// TowerManager.GetAreaDiscount (VERIFIED-DECOMP @0x180c28530): the PriceAreaBuffModels of the
    /// area at `p` (Map.GetAreaAtPoint), their multipliers summed in f32 (One Two Tree's plots
    /// 0.1, Polyphemus's water 0.15).
    pub(crate) fn area_discount(&self, p: [f32; 2]) -> f32 {
        let mut d = 0.0f32;
        if let Some(a) = self.area_at_point(p) {
            for b in a.buffs.iter().filter(|b| b.kind == "Price") {
                d += b.value;
            }
        }
        d
    }

    /// The area mutators on tower `t` (Tower.set_AreaPlacedOn, VERIFIED-DECOMP @0x180c1b740): its
    /// areaPlacedOn's AreaModel.buffs whose filterInTowerSets is empty or holds the tower's
    /// towerSet (TowerSetHelpers.ContainsFlags); a sub-tower placed on no area takes its parent's
    /// area. Tower.AddMutatorIncludeSubTowers also puts the parent's onto its sub-towers; a
    /// mutator id already on the tower (Mutable.IsMutatedBy) isn't added twice. Price buffs act
    /// through GetAreaDiscount instead (AreaTowerPriceMutator.Mutate is empty, @0x1804ee640).
    pub(crate) fn area_buffs_on(&self, t: usize) -> Vec<crate::data::AreaBuff> {
        let mut out: Vec<crate::data::AreaBuff> = Vec::new();
        if !self.areas.iter().any(|a| !a.buffs.is_empty()) {
            return out;
        }
        let parent = self.towers[t].sub.as_ref().map(|s| s.parent).and_then(|p| self.towers.iter().position(|o| o.id == p));
        let area_buffs = |k: usize| -> Option<(&Vec<crate::data::AreaBuff>, u32)> {
            let id = *self.area_of.get(&self.towers[k].id)?;
            let a = self.areas.iter().find(|a| a.id == id)?;
            Some((&a.buffs, self.tier(k).map_or(0, |tr| tr.set)))
        };
        let own = area_buffs(t).or_else(|| parent.and_then(|p| area_buffs(p)));
        let from_parent = parent.and_then(|p| area_buffs(p));
        for (buffs, set) in own.into_iter().chain(from_parent) {
            for b in buffs {
                if b.kind == "Price" || (b.sets != 0 && b.sets & set == 0) {
                    continue;
                }
                if !out.iter().any(|x| x.id == b.id && x.kind == b.kind) {
                    out.push(b.clone());
                }
            }
        }
        out
    }

    /// The area mutators' changes to tower `t`'s models (RRBTD6_NO_AREABUFFS turns them off):
    /// - AreaTowerDamageMutator.Mutate (VERIFIED-DECOMP @0x1810fb3a0): every DamageModel's damage
    ///   + increase;
    /// - AreaTowerPierceMutator.Mutate (@0x1810fb890): every ProjectileModel's pierce + pierce
    ///   (sub-projectiles too);
    /// - AreaTowerRateMutator.Mutate (@0x1810fc100): every WeaponModel's rate x multiplier;
    /// - AreaTowerRangeMutator.Mutate (@0x1810fbc20): range + the base model's range x multiplier,
    ///   the same on each attack without fixedRange, whose first TravelStrait's lifespan grows by
    ///   the base one's x multiplier (RangeSupport's MutatorTower shape);
    /// - AreaTowerCamoDetectMutator.Mutate (@0x1810fb0f0): every FilterInvisibleModel off;
    /// - AbilityCooldownAreaBuffMutator.BuffTowerModel (@0x1810f9190): each ability's
    ///   cooldownSpeedScale + (multiplier - 1);
    /// - DamageTypeAreaBuffModel.MutatorTower.Mutate (@0x181106000): every DamageModel's
    ///   immuneBloonProperties & the damage type's mask.
    /// Not modelled: HeroXpAreaBuff (MutatorTower.Mutate @0x181106be0: HeroModel.xpRatio +
    /// multiplier - 1; Ancient Portal's hero zone only). STAND-IN: the mutators go in this fixed
    /// order with the tower's other buffs, not by their priority among the tower's mutators.
    pub(crate) fn apply_area_buffs(&self, t: usize, b: &mut Buff) {
        if env_flag!("RRBTD6_NO_AREABUFFS") {
            return;
        }
        for ab in self.area_buffs_on(t) {
            match ab.kind.as_str() {
                "Damage" => b.damage_add += ab.value,
                "Pierce" => b.pierce_all += ab.value,
                "Rate" => b.rate_mult *= ab.value,
                "Range" => {
                    b.range_mult += ab.value;
                    b.range_life_mult += ab.value;
                }
                "CamoDetect" => b.camo = true,
                "AbilityCooldown" => b.ability_cd_mult += ab.value - 1.0,
                "DamageType" => b.immune = Some(b.immune.unwrap_or(u32::MAX) & ab.value as u32),
                _ => {}
            }
        }
    }

    /// EnablePathTargetZoneAction.EnablePathTargetZone (@0x180f7c900): every path segment whose
    /// point is within the zone's range (PathManager.GetPathSegmentsInRange, distance^2 <
    /// range^2) gets canTargetSegment; then Tower.UpdateThrowCache for every tower (recording
    /// map_mushroomgrotto_dart_205_r40: the dark track is targetable only where the centre
    /// mushroom's init zone of 45 reaches).
    fn logic_enable_zone(&mut self, z: &TargetZoneDef) {
        let r2 = z.range * z.range;
        for (pi, sg) in self.track_segs.iter().enumerate() {
            for (k, q) in sg.iter().enumerate() {
                if (q[0] - z.pos[0]).powi(2) + (q[1] - z.pos[1]).powi(2) < r2 {
                    if let Some(v) = self.track_seg_ok.get_mut(pi).and_then(|v| v.get_mut(k)) {
                        *v = true;
                    }
                }
            }
        }
        for t in 0..self.towers.len() {
            for set in self.towers[t].track_sets.iter_mut() {
                set.sig = 0;
                if let Some(sp) = set.supply.as_mut() {
                    sp.2 = [9; 3];
                }
            }
        }
    }

    /// MapAction.Init: enableOnInit zones.
    pub(crate) fn logic_init_zones(&mut self) {
        let zones: Vec<TargetZoneDef> = self.logic.def.target_zones.iter().filter(|z| z.init).cloned().collect();
        for z in zones {
            self.logic_enable_zone(&z);
        }
    }

    /// StartMapTrigger and the catch-up of AfterRoundTrigger.CheckIfTriggered at a later start round.
    pub(super) fn logic_start(&mut self) {
        let round = self.round as i32;
        // MapLoader.SetStartRound(GameModel.startRound) / UpdateRound(the round loaded at: startRound,
        // a save's round; 1-based) at load.
        self.logic.anim_start = self.start_round as i32 + 1;
        self.logic.anim_round = self.round as i32 + 1;
        // MovingPlatformAction (on by default since 2026-12-10: every Sanctuary recording is no
        // worse with it; RRBTD6_NO_PLATFORMS: off).
        if !env_flag!("RRBTD6_NO_PLATFORMS") {
            self.logic_platforms_authored();
            self.logic_platforms_goto(round, false);
        }
        // CheckIfTriggered: TriggerCond(0) || TriggerCond(1), then the trigger count.
        let round = round + ar_spawner_offset(1);
        let hits = self.logic_after_round_hits(|r, at, nth, primes, missed, skip| {
            let hit = LogicState::after_round_cond(r - 1, at, nth, primes, missed, skip)
                || LogicState::after_round_cond(r, at, nth, primes, missed, skip);
            if hit {
                skip.1 = LogicState::after_round_count(r - 1, at, nth, primes);
            }
            hit
        }, round);
        // (A RotateAreaAction caught up here turns at once: GotoPostAction with the trigger count.)
        self.logic.catch_up = Some(hits.iter().map(|&(e, i)| (self.logic.def.events[e].id, self.logic.round_skip[e][i].1)).collect());
        // INFERRED P-STARTMAPFIRST: the StartMap events run before the AfterRound catch-up. The
        // catch-up isn't in AfterRoundTrigger.Init (VERIFIED-DECOMP 58.2 @0x1812b99b0: it only
        // subscribes OnRoundEnd / OnRoundSet); OnRoundSet (@0x1812b9c40) queues it as a process, and
        // StartMapTrigger fires from its own Process (@0x1812cf500). Recordings pending_574/
        // map_features/map_polyphemus_water_r40 and _eye_r6 (CHIMPS, loaded at round 6):
        // TriggerEyeClose's AreaActive(EyeClickArea, true) stays, after map start's "false" (the Sub
        // on the water gets no Water buffs). RRBTD6_NO_STARTMAPFIRST: both in one event pass.
        if !env_flag!("RRBTD6_NO_STARTMAPFIRST") {
            self.logic_trigger_at(|_, _, t| matches!(t, Trigger::StartMap));
            self.logic_trigger_at(|e, i, _| hits.contains(&(e, i)));
        } else {
            self.logic_trigger_at(|e, i, t| matches!(t, Trigger::StartMap) || hits.contains(&(e, i)));
        }
        self.logic.catch_up = None;
        // (P-REGENLOAD is gone: OnMapLoadedWithActiveRegenRemovableTrigger fires only from SetSaveData,
        // VERIFIED-DECOMP 58.2 @0x1812c8220, when a saved game is loaded; never in a new game.
        // What it stood for is P-ARSPAWNERROUND + P-STARTMAPFIRST.)
    }

    /// The (event, trigger) pairs of AfterRound triggers `cond` passes for round `r`.
    fn logic_after_round_hits(&mut self, mut cond: impl FnMut(i32, i32, i32, bool, bool, &mut (bool, i32)) -> bool, r: i32) -> Vec<(usize, usize)> {
        let l = &mut self.logic;
        if l.round_skip.len() != l.def.events.len() {
            l.round_skip = l.def.events.iter().map(|e| vec![(false, 0); e.triggers.len()]).collect();
        }
        let mut hits = Vec::new();
        for (e, ev) in l.def.events.iter().enumerate() {
            for (i, t) in ev.triggers.iter().enumerate() {
                if let Trigger::AfterRound { round: at, nth, primes, missed } = t {
                    if cond(r, *at, *nth, *primes, *missed, &mut l.round_skip[e][i]) {
                        hits.push((e, i));
                    }
                }
            }
        }
        hits
    }

    /// AfterRoundTrigger.OnRoundEnd: TriggerCond(1) is the round index that just finished.
    pub(super) fn logic_round_end(&mut self) {
        // (Pre-increment here: self.round is the round index that just ended; the Spawner's round is
        // already the next one, 1-based: + 2.)
        let round = self.round as i32 + ar_spawner_offset(2);
        let hits = self.logic_after_round_hits(|r, at, nth, primes, missed, skip| LogicState::after_round_cond(r, at, nth, primes, missed, skip), round);
        self.logic.in_round_end = true;
        self.logic_trigger_at(|e, i, _| hits.contains(&(e, i)));
        self.logic.in_round_end = false;
        // InGame.RoundEnd -> UpdateRoundForMap(highestCompletedRound + 2, false) (VERIFIED-DECOMP 58.2).
        self.logic.anim_round = self.round as i32 + 2;
    }

    /// AfterRoundTrigger.OnRoundSet (VERIFIED-DECOMP @0x180f7a500): the round set (a later start,
    /// sandbox Set Round) checks TriggerCond(1), the round index now (recording
    /// map_coveredgarden_dart_205_r40: the game set to round 40 has cycled its windows to round
    /// index 39's).
    /// (A RotateAreaAction turns at once here too, to the trigger count: recording
    /// map_geared_dart_205_r40, no spin before round 40's end.)
    /// ShipCaptureControllerModel.GetLeftShipStatus / GetRightShipStatus (@0x181131a10 /
    /// @0x181131a20) for round index `r`.
    fn ship_status(r: i32, left: bool) -> i32 {
        let by10 = |k: i32| match k { 0..=3 | 9 => 2, 4..=7 => 3, 8 => 1, _ => 0 };
        let by15 = |k: i32| match k { 0..=8 | 14 => 2, 9..=12 => 3, 13 => 1, _ => 0 };
        if r > 38 {
            let (a, b) = if left { (30, 15) } else { (40, 25) };
            let v = if r - a < 0 { r - b } else { r - a };
            by15(v % 15)
        } else if left {
            by10((r + 5) % 10)
        } else {
            by10(r % 10)
        }
    }

    /// ShipCaptureController.UpdateShips -> UpdateActivePaths (@0x180f8f010): a side whose ship's
    /// state changed has its paths made active iff docked (recording map_shipcapture_dart_205_r40:
    /// round 40 runs on the right ship's two paths only, TR / BR alternately).
    fn logic_ship_capture(&mut self, r: i32) {
        let Some(sc) = self.logic.def.ship_capture.clone() else { return };
        let (l, rt) = (Self::ship_status(r, true), Self::ship_status(r, false));
        let (ol, orr) = self.logic.ship_states;
        if l != ol {
            for &id in &sc.left {
                self.logic_action(Action::Path { id, active: l == 2 });
            }
        }
        if rt != orr {
            for &id in &sc.right {
                self.logic_action(Action::Path { id, active: rt == 2 });
            }
        }
        self.logic.ship_states = (l, rt);
    }

    pub(crate) fn logic_round_set(&mut self) {
        let round = self.round as i32;
        let ar = round + ar_spawner_offset(1);
        if !env_flag!("RRBTD6_NO_PLATFORMS") {
            self.logic_platforms_goto(round, true);
        }
        // ShipCaptureController.OnRoundSet (@0x180f8eef0): the ships for the round now.
        self.logic_ship_capture(round);
        // P-ARSPAWNERROUND: as at the start, CheckIfTriggered (TriggerCond(0) || TriggerCond(1), the
        // count from CurrentRound - 1) with the 1-based Spawner round: the round index or the next
        // (recording mp_quarry_sub, CHIMPS set to index 39: the round-39 event has taken the
        // Removable away by frame 0). Off: TriggerCond(1) on the round index, as before.
        let spawner = ar != round;
        let hits = self.logic_after_round_hits(
            |r, at, nth, primes, missed, skip| {
                (spawner && LogicState::after_round_cond(r - 1, at, nth, primes, missed, skip)) || LogicState::after_round_cond(r, at, nth, primes, missed, skip)
            },
            ar,
        );
        let counts: Vec<(i64, i32)> = hits
            .iter()
            .filter_map(|&(e, i)| match self.logic.def.events[e].triggers[i] {
                Trigger::AfterRound { round: at, nth, primes, .. } => Some((self.logic.def.events[e].id, LogicState::after_round_count(round, at, nth, primes))),
                _ => None,
            })
            .collect();
        self.logic.catch_up = Some(counts);
        self.logic_trigger_at(|e, i, _| hits.contains(&(e, i)));
        self.logic.catch_up = None;
    }

    /// StartRoundTrigger.OnRoundStart (TriggerCond): `round` is the round starting, counted from the
    /// game's start round with countFromStartRound.
    pub(super) fn logic_round_start(&mut self, start_round: i32) {
        let current = self.round as i32;
        // ShipCaptureController.OnRoundStart (@0x180f8ef00).
        self.logic_ship_capture(current);
        self.logic_trigger(|t| matches!(t, Trigger::StartRound { round, nth, primes, from_start }
            if LogicState::after_round(current - if *from_start { start_round } else { 0 }, *round, *nth, *primes)));
    }

    /// SimTimeElapsedTrigger.Process, each frame. `play` and `round_time` are the frame counts it
    /// reads. STAND-IN: counts from the game's start and doesn't restart after firing, so an event
    /// that repeats fires once per frame only if it isn't `once`; RepeatableTrigger isn't modelled.
    pub(super) fn logic_sim_time(&mut self, play: u32, round_time: u32) {
        if self.logic.def.events.is_empty() {
            // (A map with gizmos and no map events: TrickyTracks' trains.)
            self.gizmos_process();
            return;
        }
        // MovingPlatformAction.Process runs before the towers' attacks (recording
        // map_features_new/map_sanctuary_platforms_r40: the riding Dart throws at rt 320 from where
        // the platform has carried it that frame; after the towers it throws a frame late).
        // RRBTD6_PLAT_LATE: after the towers, as RotateAreaAction.
        if !env_flag!("RRBTD6_NO_PLATFORMS") && !env_flag!("RRBTD6_PLAT_LATE") && !env_flag!("RRBTD6_PLAT_NOPROC") {
            self.logic_platforms_process();
        }
        let lost = std::mem::take(&mut self.logic.lives_lost);
        if lost > 0.0 {
            self.logic_lives_lost(lost, self.start_lives);
        }
        self.gizmos_process();
        // SimTimeElapsedTrigger.Process (VERIFIED-DECOMP @0x1812cf210): clock - startedCountingAt >= timeFrames.
        let starts = std::mem::take(&mut self.logic.sim_start);
        let since = |e: usize, i: usize| starts.iter().find(|s| s.0 == (e, i)).map_or((0, 0), |s| s.1);
        self.logic_trigger_at(|e, i, t| {
            matches!(t, Trigger::SimTime { frames, round_time: rt } if { let s = since(e, i); if *rt { round_time.saturating_sub(s.1) } else { play.saturating_sub(s.0) } } >= *frames)
        });
        if self.logic.sim_start.is_empty() {
            self.logic.sim_start = starts;
        } else {
            // (An action in there turned an event on: keep both, the newer first.)
            let newer = std::mem::take(&mut self.logic.sim_start);
            self.logic.sim_start = newer.iter().cloned().chain(starts.into_iter().filter(|s| !newer.iter().any(|n| n.0 == s.0))).collect();
        }
    }

    /// Map.InteractableClicked (a player's tap on a map prop, or a finished click sequence): the
    /// active events' Click triggers of that name (spaces or underscores alike). RRBTD6_NO_MAPCLICK:
    /// none.
    /// Frames since the game's start.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// The map's tappable props (map_clicks.rs).
    pub fn map_clicks(&self) -> &[ClickDef] {
        &self.logic.def.clicks
    }

    /// map_click by index in `map_clicks` (co-op's MapClick action).
    pub fn map_click_index(&mut self, i: usize) -> bool {
        match self.logic.def.clicks.get(i).map(|c| c.name.clone()) {
            Some(n) => self.map_click(&n),
            None => false,
        }
    }

    pub fn map_click(&mut self, name: &str) -> bool {
        if env_flag!("RRBTD6_NO_MAPCLICK") {
            return false;
        }
        let key = name.replace(' ', "_");
        // HYPOTHESIS P-CLICKGATE: a prop only an event's EnableGameObjectAction turns on starts
        // inactive (EnableGameObjectAction.SetToOriginalState @0x181824200 turns a turnOn action's
        // objects off) and can't be tapped (SimRecorder: "# mapitem click DoorClick ... active 0" and
        // "# mapclick_inactive" before Luminous Cove's cave is ready, mapmech_luminouscove_*) until
        // the event runs (ClickActive). RRBTD6_NO_CLICKGATE: always tappable.
        if self.logic.clicks_off.contains(&key) && !env_flag!("RRBTD6_NO_CLICKGATE") {
            return false;
        }
        let now = self.round_clock;
        let mut any = false;
        for e in 0..self.logic.def.events.len() {
            for i in 0..self.logic.def.events[e].triggers.len() {
                let Trigger::Click { name: n, cd } = &self.logic.def.events[e].triggers[i] else { continue };
                if !self.logic.events_active[e] || n.replace(' ', "_") != key {
                    continue;
                }
                let cd = *cd as i64;
                let last = self.logic.click_last.iter().find(|c| c.0 == (e, i)).map_or(-cd, |c| c.1);
                if cd > 0 && now < cd + last {
                    continue;
                }
                match self.logic.click_last.iter_mut().find(|c| c.0 == (e, i)) {
                    Some(c) => c.1 = now,
                    None => self.logic.click_last.push(((e, i), now)),
                }
                any = true;
                self.logic.triggered[e][i] = true;
                self.logic_check_event(e);
            }
        }
        any
    }

    /// The map's events have a RotateAreaAction (towers can move with an area).
    #[allow(dead_code)]
    pub(crate) fn logic_turns_areas(&self) -> bool {
        self.logic.def.events.iter().any(|e| e.actions.iter().any(|a| matches!(a, Action::RotateArea { .. })))
    }

    /// RotateAreaAction.Process (VERIFIED-DECOMP @0x180f8d720), each frame: spins that have run
    /// durationFrames end; the rest turn the area by their count x rotationPerFrame
    /// (Map.RotateArea @0x180f5e130: the area's outline and holes about its pivot, then each
    /// tower on it: Tower.RotateAroundPivot @0x180c159d0, RotateTower adds the angle in degrees
    /// to its rotation, Vector2.RotateAroundPoint @0x180f45c20 turns its position by -angle).
    /// STAND-IN: a tower is on the area when the area is the first holding its centre; pets,
    /// grounded air units, the tower's own created areas and the catch-up at a later start round
    /// (GotoPostAction) aren't modelled.
    /// (After the towers' turn: recording map_geared_spike_204_r40, every throw during a turn
    /// ejects from where the tower stood before that frame's step.)
    pub(crate) fn logic_spin(&mut self) {
        if self.logic.def.events.is_empty() {
            return;
        }
        if !env_flag!("RRBTD6_NO_PLATFORMS") && env_flag!("RRBTD6_PLAT_LATE") {
            self.logic_platforms_process();
        }
        let now = self.steps as i64;
        for k in 0..self.logic.spins.len() {
            let (_, area, pivot, per, dur, _, _) = self.logic.spins[k];
            // (updateThrowCache on the latest spin's last frame: (frame - its start) + 1 ==
            // durationFrames.)
            let last = self.logic.spins[k].5.last().is_some_and(|&s| now - s + 1 == dur);
            self.logic.spins[k].5.retain(|&s| dur > now - s);
            let n = self.logic.spins[k].5.iter().filter(|&&s| s <= now).count();
            if n == 0 {
                continue;
            }
            let a = n as f32 * per;
            self.logic.spins[k].6 += a;
            self.logic_turn_area(area, pivot, a, true);
            if last {
                self.logic_throw_cache(area);
            }
        }
    }

    /// A tower placed on an area the start's catch-up turned this step: in the game it was placed
    /// first and GotoPostAction moved it with updateThrowCache off (SimRecorder OM lines: a tower
    /// on Geared's gear is on the move from rt 1, none on Tutorial). STAND-IN for that order.
    pub(crate) fn logic_placed_on_caught_area(&mut self, id: u64) {
        let step = self.steps as u64;
        let Some(t) = self.towers.iter().position(|x| x.id == id) else { return };
        let pos = self.towers[t].pos;
        let area = self.areas.iter().find(|ar| ar.id != 0 && Self::in_area(pos, ar)).map(|ar| ar.id);
        if area.is_some_and(|a| self.logic.caught_areas.iter().any(|&(c, s)| c == a && s == step)) {
            self.towers[t].on_the_move = true;
            self.pm_tower_repositioned(t);
        }
    }

    /// HYPOTHESIS P-AIRATTACH (timing from the recording; the copy VERIFIED-DECOMP): AirUnit.Attatched
    /// (58.2 @0x18100c7d0) does TransformBehavior.Set (@0x181378d10: copies position and rotation)
    /// from the tower's transform, and Map.MoveArea / RotateArea (@0x180f5ce40 / @0x180f5e130) move
    /// only towers and grounded air units (Map.TryToGroundAirUnit: save loading and Rosalia only).
    /// Yet a plane its PathMovement hasn't moved yet (or made this frame) starts where an area move
    /// has put its tower: recording update58/rt_0026, the Ace on Sanctuary's platform carried from
    /// 20 to 19.97561 in the first frame, its 8 radial darts leave from x 19.97561 (the clone's from
    /// 20); so its Attatched copy comes after that move. RRBTD6_NO_AIRATTACH.
    fn air_follow_unattached(&mut self, t: usize) {
        if env_flag!("RRBTD6_NO_AIRATTACH") {
            return;
        }
        let now = self.sim_elapsed;
        let (pos, rot) = (self.towers[t].pos, self.towers[t].game_rot.unwrap_or(0.0));
        let patterns = self.tier(t).and_then(|x| x.air.as_ref()).is_some_and(|a| !a.patterns.is_empty());
        if let Some(a) = self.towers[t].air.as_mut().filter(|a| a.hm_born == now || (patterns && a.pm_moved == u64::MAX)) {
            a.pos = pos;
            if patterns {
                a.pm_rot = rot;
            }
        }
    }

    /// PathMovement.TowerRepositioned (VERIFIED-DECOMP 58.2 @0x1810a69e0, Tower.towerRepositioned
    /// fired at the end of Tower.MoveTower / PositionTower with !updateThrowCache): going on the
    /// move it keeps the tower's (moved) position as beforeOnTheMovePos; coming off it, onPath and
    /// onTheMove go false. PathMovement.Process lays the path from beforeOnTheMovePos while on the
    /// move: recording update58/rt_0026, the Ace's plane on Sanctuary's moving platform at rt 2
    /// is at 19.97561 + its take-off step (19.981697), not from the tower's new 19.903526.
    /// P-PMONTHEMOVE, RRBTD6_NO_PMONTHEMOVE.
    fn pm_tower_repositioned(&mut self, t: usize) {
        if env_flag!("RRBTD6_NO_PMONTHEMOVE") || !self.tier(t).and_then(|x| x.air.as_ref()).is_some_and(|a| !a.patterns.is_empty()) {
            return;
        }
        let (on, pos) = (self.towers[t].on_the_move, self.towers[t].pos);
        if let Some(a) = self.towers[t].air.as_mut() {
            if !a.pm_otm && on {
                a.pm_otm_pos = pos;
                a.pm_otm = true;
            } else if a.pm_otm && !on {
                a.on_path = false;
                a.pm_otm = false;
            }
        }
    }

    /// The tower is in Map.areaTowers of `area`: the area it was made on (`Game::area_of`), else the
    /// first holding its centre now.
    fn on_area(&self, t: usize, area: i64) -> bool {
        match self.area_of.get(&self.towers[t].id) {
            Some(&a) => a == area,
            None => self.areas.iter().find(|ar| ar.id != 0 && Self::in_area(self.towers[t].pos, ar)).is_some_and(|ar| ar.id == area),
        }
    }

    /// Tower.UpdateThrowCache for the towers on `area` (Map.RotateArea's updateThrowCache, the
    /// spin's last frame): each TrackTargetSupplier's ThrowCacheUpdated (@0x180e09ec0) sets
    /// generatePoints, so its next Process remakes and reshuffles its points (recording
    /// map_geared_spike_204_r40: a 10-point shuffle at the end of each turn of the gear).
    fn logic_throw_cache(&mut self, area: i64) {
        let on: Vec<usize> = (0..self.towers.len())
            .filter(|&t| self.on_area(t, area))
            .collect();
        for t in on {
            self.towers[t].on_the_move = false;
            self.pm_tower_repositioned(t);
            // HYPOTHESIS P-THROWCACHEPOS: GeneratePoints measures from where the tower is now; the
            // supplier's stored centre (`args.0`, from its last pick) is stale after the gear has
            // carried the tower (recording map_geared_spike_204_mk rt 1158: 8 points from
            // (-86.7, -27.3), not 3 from the rt-1096 spot; its on-the-move picks between turns were
            // all under 8). RRBTD6_NO_THROWCACHEPOS.
            let here = self.towers[t].pos;
            let keep = env_flag!("RRBTD6_NO_THROWCACHEPOS");
            for set in self.towers[t].track_sets.iter_mut() {
                if !keep {
                    set.args.0 = here;
                }
                set.sig = 0;
                if let Some(sp) = set.supply.as_mut() {
                    sp.2 = [9; 3];
                }
            }
            // (And GeneratePoints runs at once, in that frame, as well as at the next Process: the
            // game's two 8-point shuffles at 1158 and 1159.)
            if !keep {
                for k in 0..self.towers[t].track_sets.len() {
                    if self.towers[t].track_sets[k].supply.is_some() {
                        self.track_supply_refresh_one(t, k);
                        self.towers[t].track_sets[k].sig = 0;
                        if let Some(sp) = self.towers[t].track_sets[k].supply.as_mut() {
                            sp.2 = [9; 3];
                        }
                    }
                }
            }
        }
    }

    /// Map.RotateArea (@0x180f5e130): area `area`'s outline and holes, then (with `towers`) the
    /// towers on it, turned by `a` radians about `pivot`.
    fn logic_turn_area(&mut self, area: i64, pivot: [f32; 2], a: f32, towers: bool) {
        {
            // In the game's frame (y up): x' = dx cos(-a) - dy sin(-a) + px, y' = dx sin(-a) + dy cos(-a) + py.
            let (sn, cs) = crt_sin_cos(-a);
            let pv = [pivot[0], -pivot[1]];
            let turn = |p: [f32; 2]| -> [f32; 2] {
                let (dx, dy) = (p[0] - pv[0], -p[1] - pv[1]);
                [dx * cs - dy * sn + pv[0], -(dy * cs + dx * sn + pv[1])]
            };
            let on: Vec<usize> = (0..self.towers.len())
                // (Map.areaTowers holds sub-towers too: recording map_geared_engineer_204_r40, the
                // Sentries on the gear turn with it.)
                .filter(|_| towers)
                // (The clone's base land, id 0, is first in its list; the game's BaseArea is last.)
                .filter(|&t| self.on_area(t, area))
                // (No hero rule: a tower the recorder forced in is on area -1, `area_of`; recordings
                // hero_maps/map_geared_churchill_l10_r40 and map_geared_farm_200_r40.)
                .collect();
            for ar in self.areas.iter_mut().chain(self.logic.pool.iter_mut()).filter(|ar| ar.id == area) {
                ar.points = ar.points.iter().map(|&p| turn(p)).collect();
                ar.holes = ar.holes.iter().map(|h| h.iter().map(|&p| turn(p)).collect()).collect();
            }
            let deg = a * (180.0 / std::f32::consts::PI);
            for t in on {
                // (Tower.PositionTower with updateThrowCache off: on the move.)
                self.towers[t].on_the_move = true;
                // Tower.PositionTower (VERIFIED-DECOMP @0x180c15230): delta = new - Position, then
                // MoveTower's Position += delta, in the game's frame (recording
                // map_features_new/map_sanctuary_platforms_r40: the riding Dart's y). RRBTD6_NO_POSDELTA.
                let old = self.towers[t].pos;
                let new = turn(old);
                self.towers[t].pos = if env_flag!("RRBTD6_NO_POSDELTA") {
                    new
                } else {
                    let (gx, gy) = (old[0], -old[1]);
                    let (dx, dy) = (new[0] - gx, -new[1] - gy);
                    [dx + gx, -(dy + gy)]
                };
                self.pm_tower_repositioned(t);
                self.air_follow_unattached(t);
                // Tower.RotateTower (VERIFIED-DECOMP 58.2 @0x180d13750): TowerModel.doesntRotate
                // skips the turn unless forced, and RotateAroundPivot (@0x180d135f0) doesn't force
                // it (r9b 0; every other caller passes 1). RRBTD6_NO_DOESNTROTATE.
                if self.tier(t).is_some_and(|x| x.doesnt_rotate) && !env_flag!("RRBTD6_NO_DOESNTROTATE") {
                    continue;
                }
                self.towers[t].game_rot = Some(self.towers[t].game_rot.unwrap_or(0.0) + deg);
                self.air_follow_unattached(t);
            }
        }
    }

    /// The MovingPlatformActions' areas get the outline the scene authors (Area.ToModel: the
    /// Transform's world point of each local point, Vector3.ToSimulationSpace: y = -z - y / tan60),
    /// for currentTime 0; map.json's outlines are a dump taken mid-game. (Only Transforms without
    /// rotation or scale, as Sanctuary's.)
    fn logic_platforms_authored(&mut self) {
        if self.logic.platforms_placed || env_flag!("RRBTD6_PLAT_NOAUTH") {
            return;
        }
        self.logic.platforms_placed = true;
        let defs = self.logic.def.platforms.clone();
        for a in defs.iter().flat_map(|p| p.authored.iter()) {
            let plain = a.rot.is_none_or(|q| q == [0.0, 0.0, 0.0, 1.0]) && a.scale.is_none_or(|s| s == [1.0, 1.0, 1.0]);
            if !plain || a.points.len() < 3 {
                continue;
            }
            let [px, py, pz] = a.pos;
            let conv = |q: &[f32; 2]| -> [f32; 2] {
                let (wx, wz) = (q[0] + px, q[1] + pz);
                let sim_y = -wz - py / TAN60;
                [wx, -sim_y]
            };
            let pts: Vec<[f32; 2]> = a.points.iter().map(conv).collect();
            let holes: Vec<Vec<[f32; 2]>> = a.holes.iter().map(|h| h.iter().map(conv).collect()).collect();
            for ar in self.areas.iter_mut().chain(self.logic.pool.iter_mut()).filter(|ar| ar.id == a.id) {
                ar.points = pts.clone();
                ar.holes = holes.clone();
            }
        }
    }

    /// MovingPlatformAction.GotoPostAction (VERIFIED-DECOMP @0x180f87bb0) for every platform whose
    /// event has a StartRound trigger, with that trigger's count at round index `r` (the round
    /// index for Sanctuary's every-round triggers: recording map_features_new/
    /// map_sanctuary_platforms_r40, a CHIMPS game made at index 5 and set to 39 starts its platforms
    /// at triggerNumToStateNum[4 % n] and then [38 % n]): triggerCount = count, destinationTime =
    /// stateTimes[triggerNumToStateNum[(count - 1) mod n]], MoveSimAreas from currentTime with the
    /// towers when `towers` (the round set; none on the map at its creation), currentTime = it.
    fn logic_platforms_goto(&mut self, r: i32, towers: bool) {
        for k in 0..self.logic.def.platforms.len() {
            let id = self.logic.def.platforms[k].id;
            let trig = self.logic.def.events.iter().find(|e| e.actions.iter().any(|a| matches!(a, Action::MovingPlatform { id: i } if *i == id))).and_then(|e| {
                e.triggers.iter().find_map(|t| match t {
                    Trigger::StartRound { round, nth, primes, from_start } => Some((*round, *nth, *primes, *from_start)),
                    _ => None,
                })
            });
            let Some((at, nth, primes, from_start)) = trig else { continue };
            let rr = r - if from_start { self.start_round as i32 } else { 0 };
            let count = LogicState::after_round_count(rr, at, nth, primes);
            let def = &self.logic.def.platforms[k];
            if def.map.is_empty() {
                continue;
            }
            let n = def.map.len() as i32;
            let idx = (count - 1).rem_euclid(n) as usize;
            let Some(&dest) = def.times.get(def.map[idx]) else { continue };
            let cur = self.logic.platforms[k].current as f32;
            self.logic.platforms[k].count = count;
            self.logic.platforms[k].dest = dest as f64;
            self.logic_platform_move(k, cur, dest, towers, false);
            self.logic.platforms[k].current = dest as f64;
            if env_flag!("RRBTD6_DBGPLAT") {
                for &a in &self.logic.def.platforms[k].areas {
                    if let Some(ar) = self.areas.iter().find(|ar| ar.id == a) {
                        eprintln!("GOTO {} {} {} {:?}", count, a, dest, ar.points.iter().map(|p| (p[0], -p[1])).collect::<Vec<_>>());
                    }
                }
            }
        }
    }

    /// MovingPlatformAction.Process (VERIFIED-DISASM @0x180f88680), each frame after the towers:
    /// while processMovement, currentTime steps (double) by +-1 x (1/60 f32) toward the destination
    /// (overshooting: clamped, and that step updates the towers' throw cache), MoveSimAreas from the
    /// old time to the new; once there, processMovement off and EndTowerMovementOnArea on its
    /// areas (Map @0x180f56b70: their towers' UpdateThrowLocation, on-the-move targeting off).
    fn logic_platforms_process(&mut self) {
        for k in 0..self.logic.platforms.len() {
            let st = self.logic.platforms[k];
            if !st.process {
                continue;
            }
            if st.current != st.dest {
                let sign: f32 = if st.dest > st.current || st.current == st.dest { 1.0 } else { -1.0 };
                let old = st.current;
                let mut new = (sign * (1.0f32 / 60.0)) as f64 + old;
                let under = if st.dest <= old && old != st.dest { st.dest < new } else { new < st.dest };
                let clamp = !under && new != st.dest;
                if clamp {
                    new = st.dest;
                }
                self.logic.platforms[k].current = new;
                self.logic_platform_move(k, old as f32, new as f32, true, clamp);
                self.logic.platforms[k].need_end = true;
                if env_flag!("RRBTD6_DBGPLAT") {
                    for &a in &self.logic.def.platforms[k].areas {
                        if let Some(ar) = self.areas.iter().find(|ar| ar.id == a) {
                            eprintln!("PLAT {} {} {} {:?}", self.round_clock, a, new, ar.points.iter().map(|p| (p[0], -p[1])).collect::<Vec<_>>());
                            for t in 0..self.towers.len() {
                                if self.on_area(t, a) {
                                    eprintln!("PTW {} {} {} {} {:?}", self.round_clock, self.towers[t].id, self.towers[t].pos[0], -self.towers[t].pos[1], self.towers[t].game_rot);
                                }
                            }
                        }
                    }
                }
                continue;
            }
            self.logic.platforms[k].process = false;
            if st.need_end {
                let areas = self.logic.def.platforms[k].areas.clone();
                for a in areas {
                    for t in 0..self.towers.len() {
                        if self.on_area(t, a) {
                            self.towers[t].on_the_move = false;
                            self.pm_tower_repositioned(t);
                        }
                    }
                }
                self.logic.platforms[k].need_end = false;
            }
        }
    }

    /// MovingPlatformAction.MoveSimAreas (VERIFIED-DECOMP @0x180f88220): the curves at `t0` and
    /// `t1`; a rotation of (r1 - r0) x 0.017453292 x -1 turns each area about (x0, -z0)
    /// (Map.RotateAreaAroundPivot @0x180f5dca0: Polygon.Rotate, the outline only, then the area's
    /// towers by Tower.RotateAroundPivot); then a move of (x1 - x0, -(z1 - z0)) (Map.MoveArea
    /// @0x180f5ce40: outline and holes, then Tower.MoveTower @0x180c11a30, position += delta,
    /// UpdateThrowLocation when `update`, on-the-move targeting = !update). Not modelled: pets,
    /// grounded air units and created areas carried along, UpdateThrowLocation itself.
    fn logic_platform_move(&mut self, k: usize, t0: f32, t1: f32, towers: bool, update: bool) {
        let def = self.logic.def.platforms[k].clone();
        let (x0, x1) = (curve_eval(&def.x, t0), curve_eval(&def.x, t1));
        let (z0, z1) = (curve_eval(&def.z, t0), curve_eval(&def.z, t1));
        let (r0, r1) = (curve_eval(&def.r, t0), curve_eval(&def.r, t1));
        let rot = (r1 - r0) * 0.017453292f32 * -1.0f32;
        if rot != 0.0 {
            for &a in &def.areas {
                // (Pivot (x0, -z0) in the game's frame: (x0, z0) in the clone's.)
                let holes: Vec<(usize, Vec<Vec<[f32; 2]>>)> = self.areas.iter().enumerate().filter(|(_, ar)| ar.id == a).map(|(i, ar)| (i, ar.holes.clone())).collect();
                let pool_holes: Vec<(usize, Vec<Vec<[f32; 2]>>)> = self.logic.pool.iter().enumerate().filter(|(_, ar)| ar.id == a).map(|(i, ar)| (i, ar.holes.clone())).collect();
                self.logic_turn_area(a, [x0, z0], rot, towers);
                // (Polygon.Rotate turns the outline only.)
                for (i, h) in holes {
                    self.areas[i].holes = h;
                }
                for (i, h) in pool_holes {
                    self.logic.pool[i].holes = h;
                }
                if towers {
                    for t in 0..self.towers.len() {
                        if self.on_area(t, a) {
                            self.towers[t].on_the_move = !update;
                            self.pm_tower_repositioned(t);
                        }
                    }
                }
            }
        }
        let (dx, dy) = (x1 - x0, -(z1 - z0));
        if (dx * dx + dy * dy).sqrt() != 0.0 {
            for &a in &def.areas {
                // (Game y = -clone y: +dy there is -dy here.)
                for ar in self.areas.iter_mut().chain(self.logic.pool.iter_mut()).filter(|ar| ar.id == a) {
                    for p in ar.points.iter_mut().chain(ar.holes.iter_mut().flatten()) {
                        *p = [p[0] + dx, -(-p[1] + dy)];
                    }
                }
                if towers {
                    for t in 0..self.towers.len() {
                        if self.on_area(t, a) {
                            let p = self.towers[t].pos;
                            self.towers[t].pos = [dx + p[0], -(dy + -p[1])];
                            self.towers[t].on_the_move = !update;
                            self.pm_tower_repositioned(t);
                            self.air_follow_unattached(t);
                        }
                    }
                }
            }
        }
    }

    /// On a map with MovingPlatformActions a tower keeps the Position.z it was placed at: a
    /// platform moving under it or carrying it changes no tower's z (Map.MoveArea /
    /// RotateAreaAroundPivot move x and y only; recording maps/map_sanctuary_dart_205_r40, a Dart
    /// on the ground a platform sweeps under first throws at rt 44 as from z 0).
    pub(crate) fn logic_platform_fix_z(&mut self, t: usize) {
        if env_flag!("RRBTD6_NO_PLATFORMS") || self.logic.def.platforms.is_empty() || self.towers[t].z_fixed.is_some() {
            return;
        }
        let z = self.terrain_z(self.towers[t].pos);
        self.towers[t].z_fixed = Some(z);
        // (And one placed on the base area stays there: Map.areaTowers is by areaPlacedOn, so a
        // platform sweeping under it doesn't carry it; recording maps/map_sanctuary_dart_205_r40.)
        let id = self.towers[t].id;
        self.area_of.entry(id).or_insert(0);
    }

    /// LivesLowerThanTrigger.OnLivesLost: the health went from above the limit to at or below it.
    pub(super) fn logic_lives_lost(&mut self, lost: f64, starting: f64) {
        let health = self.lives;
        self.logic_trigger(|t| match t {
            Trigger::LivesLower { lives, percent } => {
                let limit = percent.map_or(*lives as f64, |p| p * starting);
                health <= limit && health + lost > limit
            }
            _ => false,
        });
    }

    /// PreBloonSpawnTrigger: before Spawner.Emit routes this bloon.
    pub(super) fn logic_pre_spawn(&mut self, bloon: usize) {
        if self.logic.def.events.is_empty() {
            return;
        }
        let tags = self.defs[bloon].tags.clone();
        self.logic_trigger(|t| matches!(t, Trigger::PreBloonSpawn { tag } if tags.contains(tag)));
    }

    /// Sets the triggers `hit` selects, then runs each active event that is now triggered
    /// (MapEvent.TriggerTriggered, IsTriggered: any trigger, or all with allTriggersRequired).
    fn logic_trigger(&mut self, hit: impl Fn(&Trigger) -> bool) {
        self.logic_trigger_at(|_, _, t| hit(t));
    }

    fn logic_trigger_at(&mut self, hit: impl Fn(usize, usize, &Trigger) -> bool) {
        for e in 0..self.logic.def.events.len() {
            let mut any = false;
            for (i, t) in self.logic.def.events[e].triggers.iter().enumerate() {
                if hit(e, i, t) {
                    self.logic.triggered[e][i] = true;
                    any = true;
                }
            }
            if any {
                self.logic_check_event(e);
            }
        }
    }

    /// EmitProjectileAction.PerformAction (VERIFIED-DECOMP @0x1812bbe60): delayFrames < 1 emits at
    /// once; otherwise emitProjectileAt = delayFrames + Simulation.time and its Process is taken
    /// off and added again (a second trigger while it waits moves the time on).
    fn logic_emit_perform(&mut self, a: Action) {
        let Action::Emit { proj, delay, .. } = &a else { return };
        if *delay < 1 {
            self.logic_emit(&a);
            return;
        }
        let at = self.sim_elapsed + *delay as u64;
        let key = proj.clone();
        self.logic.emit_at.retain(|(_, x)| !matches!(x, Action::Emit { proj, .. } if *proj == key));
        self.logic.emit_at.push((at, a));
    }

    /// EmitProjectileAction.Process (VERIFIED-DECOMP @0x1812bbf70): once emitProjectileAt <=
    /// Simulation.time, EmitProjectile, and the process taken off.
    pub(crate) fn logic_emit_process(&mut self) {
        if self.logic.emit_at.is_empty() {
            return;
        }
        let now = self.sim_elapsed;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.logic.emit_at).into_iter().partition(|(at, _)| *at <= now);
        self.logic.emit_at = wait;
        for (_, a) in due {
            self.logic_emit(&a);
        }
    }

    /// EmitProjectileAction.EmitProjectile (VERIFIED-DECOMP @0x1812bb4b0): the emission model's
    /// Emit (vtable +0x298) of the projectile model at the model's position with no Target, no
    /// tower and no weapon; then each projectile made: with setDirection its direction is
    /// Vector3.forward ((0, 1, 0), Vector3 .cctor @0x181288320) turned emitRotationDegrees
    /// (Vector2.Rotate) and its rotation that direction's (`emit_rot`, as an emission's own
    /// rotation); with a targetPriority, Projectile.SetTarget (vtable +0x7e8) of a Target on
    /// `logic_emit_target`'s bloon. Owner 0: no tower's.
    fn logic_emit(&mut self, a: &Action) {
        let Action::Emit { proj, pos, z, set_dir, rot, priority, range, .. } = a else { return };
        let Some(mp) = self.map_projectiles.get(proj).cloned() else { return };
        let start = self.projectiles.len();
        let saved = (self.emit_rot, self.emit_z);
        self.emit_rot = set_dir.then_some(*rot);
        self.emit_z = *z;
        self.emit(&crate::game::Origin::Tower, *pos, 0.0, &mp.emission, &mp.projectile, None, [0; 3], 0);
        (self.emit_rot, self.emit_z) = saved;
        // A player's input (a removeable / regen sale, a click: outside a step here) runs from the
        // bridge's queue before the frame's Simulation.time increment, so RefreshPierce /
        // ClearHitBloons.Initialise's lastRefresh / lastClear (Simulation.time, VERIFIED-DECOMP
        // RefreshPierce.Initialise @0x180cd53f0) is the clone's clock less one (as the gizmos'
        // activation clock, map_gizmos.rs). Recording-backed, P-INPUTCLOCK (RRBTD6_NO_INPUTCLOCK):
        // map_castlerevenge_engine_tw, the engine's projectile made by the sale at rt 4500
        // refreshes its pierce at rt 4716, 4836, 4956, 4980 (0.4 s = 24 frames from rt 4500).
        if !self.in_step && !env_flag!("RRBTD6_NO_INPUTCLOCK") {
            for pr in &mut self.projectiles[start..] {
                pr.refresh_t -= 1.0;
                pr.clear_t -= 1.0;
            }
        }
        if priority.is_empty() {
            return;
        }
        for k in start..self.projectiles.len() {
            let tgt = self.logic_emit_target(*pos, priority, *range);
            let cache = tgt.and_then(|id| bloon_idx(&self.bloons, &self.bidx, id)).map(|j| self.bloons[j].pos);
            let pr = &mut self.projectiles[k];
            pr.aim = tgt;
            pr.aim_cache = cache;
            if pr.spec.only_target && !pr.spec.instant {
                pr.cot = tgt;
            }
            if pr.spec.seek.is_some() {
                pr.seek = tgt;
            }
        }
    }

    /// EmitProjectile's Target: TargetType(targetPriority); targetRange >= 800 (.rdata
    /// 0x1843f04cc) takes BloonManager.GetGlobalBest(position, targetRange, the type, no filter,
    /// flags off) (VERIFIED-DECOMP @0x18130aac0): the type's global best (Targetting's cache, here
    /// as `strong_target_from`'s leader for Strong and `drone_global_lead` for First / Last), when
    /// Vector3.DistanceSquared2 to its Position is within min(range, 2000) (.rdata 0x1843efdb0).
    /// STAND-IN P-MAPEMITTARGET: a range under 800 (BloonManager.GetTarget) and the other target
    /// types give none (no map has them: Ravine's sword and Tinkerton's missile are Strong, 2000);
    /// the flags-off key taken as the non-camo leader.
    fn logic_emit_target(&self, pos: [f32; 2], priority: &str, range: f32) -> Option<u64> {
        if range < 800.0 {
            return None;
        }
        let ok = |g: &Self, b: &Bloon| b.hp > 0 && !b.camo(&g.defs[b.kind]);
        let id = match priority {
            "Strong" => {
                let rank = |b: &Bloon| self.path_rank.get(&b.id).map_or(u32::MAX, |r| r.1);
                let mut by_rank: Vec<&Bloon> = self.bloons.iter().filter(|b| !b.off_track()).collect();
                by_rank.sort_by_key(|b| rank(b));
                let mut best: Option<(f32, f32, u64)> = None;
                for b in by_rank {
                    if !ok(self, b) {
                        continue;
                    }
                    let d = &self.defs[b.kind];
                    if best.is_none_or(|(bd, bs, _)| d.danger > bd || (d.danger == bd && b.prev_dist > bs)) {
                        best = Some((d.danger, b.prev_dist, b.id));
                    }
                }
                best.map(|x| x.2)
            }
            "First" | "Last" => self.drone_global_lead(priority == "Last", &ok).map(|i| self.bloons[i].id),
            _ => None,
        }?;
        let b = &self.bloons[bloon_idx(&self.bloons, &self.bidx, id)?];
        let r = range.dmin(2000.0);
        let (dx, dy) = (b.pos[0] - pos[0], b.pos[1] - pos[1]);
        (dx * dx + dy * dy <= r * r).then_some(id)
    }

    fn logic_check_event(&mut self, e: usize) {
        if !self.logic.events_active[e] {
            return;
        }
        let def = &self.logic.def.events[e];
        let flags = &self.logic.triggered[e];
        let fire = if def.all { flags.iter().all(|&f| f) } else { flags.iter().any(|&f| f) };
        if !fire {
            return;
        }
        let actions = def.actions.clone();
        // PostTrigger: a repeating event waits for its triggers again; oneTimeEvent ends.
        if def.once {
            self.logic.events_active[e] = false;
        }
        self.logic.triggered[e].iter_mut().for_each(|f| *f = false);
        for a in actions {
            self.logic_action(a);
        }
    }

    /// TowerPlacedTrigger (Trigger::TowerPlaced): OnTowerCreated / OnTowerUpgraded / OnTowerMutated
    /// for tower `t`. RRBTD6_NO_TOWERPLACEDTRIG: none.
    pub(crate) fn logic_tower_placed(&mut self, t: usize) {
        if env_flag!("RRBTD6_NO_TOWERPLACEDTRIG") || !self.logic.def.events.iter().any(|e| e.triggers.iter().any(|x| matches!(x, Trigger::TowerPlaced { .. }))) {
            return;
        }
        let base = self.tower_defs[self.towers[t].def].0.clone();
        let tiers = self.towers[t].tiers;
        let active = self.logic.events_active.clone();
        self.logic_trigger_at(|e, _, x| {
            let Trigger::TowerPlaced { tower, tiers: need, mutators, .. } = x else { return false };
            // (CheckTower: the tier loop stops at the shorter list.)
            active[e] && (tower.is_empty() || *tower == base) && mutators.is_empty()
                && need.iter().zip(tiers.iter()).all(|(n, &h)| h as i32 >= *n)
        });
    }

    pub(super) fn logic_action(&mut self, action: Action) {
        match action {
            Action::Other => {}
            Action::ClickActive { name, active } => {
                let key = name.replace(' ', "_");
                self.logic.clicks_off.retain(|n| *n != key);
                if !active {
                    self.logic.clicks_off.push(key);
                }
            }
            Action::Music { id } => self.logic.music = Some(id),
            Action::Anim { id, path, trigger, post } => {
                // Caught up at the start (like RotateArea's GotoPostAction below): the post label.
                let ev = self.logic.def.events.iter().find(|e| e.actions.iter().any(|x| matches!(x, Action::Anim { id: i, .. } if *i == id))).map(|e| e.id);
                let caught = self.logic.catch_up.as_ref().is_some_and(|c| c.iter().any(|x| Some(x.0) == ev));
                let label = if caught { post } else { trigger };
                if !label.is_empty() {
                    self.logic.anims.push((path, label));
                }
            }
            Action::CycleAnim { id, paths, triggers, posts, from_start, per } => {
                let ev = self.logic.def.events.iter().find(|e| e.actions.iter().any(|x| matches!(x, Action::CycleAnim { id: i, .. } if *i == id))).map(|e| e.id);
                let caught = self.logic.catch_up.as_ref().is_some_and(|c| c.iter().any(|x| Some(x.0) == ev));
                let labels = if caught { posts } else { triggers };
                if labels.is_empty() || paths.is_empty() {
                    return;
                }
                let r = self.logic.anim_round - if from_start { self.logic.anim_start } else { 0 };
                let idx = (r - 1) / per.max(1);
                match self.logic.anim_last.iter_mut().find(|c| c.0 == id) {
                    Some(c) if c.1 == idx => return,
                    Some(c) => c.1 = idx,
                    None if idx == -1 => return,
                    None => self.logic.anim_last.push((id, idx)),
                }
                // (C# %: a negative index throws there, nothing plays.)
                let (Ok(l), Ok(a)) = (usize::try_from(idx % labels.len() as i32), usize::try_from(idx % paths.len() as i32)) else { return };
                if let Some(path) = paths[a].clone() {
                    self.logic.anims.push((path, labels[l].clone()));
                }
            }
            Action::Emit { .. } if env_flag!("RRBTD6_NO_MAPEMIT") => {}
            a @ Action::Emit { .. } => self.logic_emit_perform(a),
            Action::AreaActive { id, active } => self.logic_area_active(id, active),
            Action::Suspend { .. } if env_flag!("RRBTD6_NO_SUSPEND") => {}
            Action::Suspend { area, unsuspend } => self.logic_suspend(area, unsuspend),
            Action::MovingPlatform { .. } if env_flag!("RRBTD6_NO_PLATFORMS") => {}
            Action::MovingPlatform { id } => {
                // PerformAction (VERIFIED-DECOMP @0x180f88600): destinationTime =
                // stateTimes[triggerNumToStateNum[triggerCount % n]], triggerCount + 1,
                // processMovement on.
                if let Some(k) = self.logic.def.platforms.iter().position(|p| p.id == id) {
                    let def = &self.logic.def.platforms[k];
                    let st = &mut self.logic.platforms[k];
                    if !def.map.is_empty() {
                        let idx = st.count.rem_euclid(def.map.len() as i32) as usize;
                        if let Some(&tm) = def.times.get(def.map[idx]) {
                            st.dest = tm as f64;
                        }
                    }
                    st.count += 1;
                    st.process = true;
                }
            }
            Action::RegenActive { id, active } => {
                if let Some(r) = self.logic.regen_active.iter_mut().find(|r| r.0 == id) {
                    r.1 = active;
                }
            }
            Action::ThrowCache => {
                for t in 0..self.towers.len() {
                    for set in self.towers[t].track_sets.iter_mut() {
                        set.sig = 0;
                        if let Some(sp) = set.supply.as_mut() {
                            sp.2 = [9; 3];
                        }
                    }
                }
            }
            Action::EnableTargetZone { id } => {
                if let Some(z) = self.logic.def.target_zones.iter().find(|z| z.id == id).cloned() {
                    self.logic_enable_zone(&z);
                }
            }
            Action::RotateArea { id, area, rotation, duration, pivot } => {
                // Initialise (VERIFIED-DECOMP @0x180f8d390): rotationPerFrame = rotation / duration
                // x 1/60, durationFrames = (int)(duration x 60); the model's rotation is radians the
                // other way round (Vector2.RotateAroundPoint turns by its negation; recording
                // map_geared_dart_205_r40: the tower goes +0.1875 deg a frame round the pivot in the
                // game's frame, its own rotation -0.1875). PerformAction (@0x180f8d600): spinList
                // gets the next frame.
                let k = match self.logic.spins.iter().position(|s| s.0 == id) {
                    Some(k) => k,
                    None => {
                        let rad = -rotation * (std::f32::consts::PI / 180.0);
                        self.logic.spins.push((id, area, pivot, rad / duration * (1.0f32 / 60.0), (duration * 60.0) as i64, Vec::new(), 0.0));
                        self.logic.spins.len() - 1
                    }
                };
                // Caught up at the start: GotoPostAction (@0x180f8d190) turns the area at once to
                // count x rotation (no spin). STAND-IN: the count is the event's first caught-up
                // trigger's; recording map_geared_dart_205_r40 starts its gear elsewhere (the tower
                // 90 deg round from its spot, the outline 225 deg from round 1's), so how the game
                // reaches round 40's state isn't settled; the towers placed after don't turn.
                let ev = self.logic.def.events.iter().find(|e| e.actions.iter().any(|x| matches!(x, Action::RotateArea { id: i, .. } if *i == id))).map(|e| e.id);
                if let Some(n) = self.logic.catch_up.as_ref().and_then(|c| c.iter().find(|x| Some(x.0) == ev)).map(|x| x.1) {
                    let rad = -rotation * (std::f32::consts::PI / 180.0);
                    let a = n as f32 * rad - self.logic.spins[k].6;
                    self.logic.spins[k].6 += a;
                    self.logic_turn_area(area, pivot, a, false);
                    let step = self.steps as u64;
                    self.logic.caught_areas.push((area, step));
                    return;
                }
                let at = self.steps as i64 + 1;
                self.logic.spins[k].5.push(at);
            }
            Action::CycleAreas { ids, invert, from_start, per } => {
                // PerformAction (VERIFIED-DECOMP @0x180f7b680): index = GetCurrentRound (+ 1 -
                // startRound with fromStartingRound) / roundsPerRotate; unchanged, nothing; else
                // area (k + index) % n for k = 0.. : k = 0 destroyed with invert (else made if
                // missing), the rest made if missing (else destroyed). INFERRED: the areas run the
                // other way round from the scene's list, (k - index) % n (recording
                // map_coveredgarden_dart_205_r40: round 40 starts without WindowUpperLeft, list
                // index 1, and round 41 drops WindowLowerLeft, index 0, under the tower: its z 200
                // -> 0 in the probe's RT lines).
                if ids.is_empty() {
                    return;
                }
                // (At a round's end GetCurrentRound is already the next round's index.)
                let cur = self.round as i32 + self.logic.in_round_end as i32;
                let r = cur + if from_start { 1 - self.start_round as i32 } else { 0 };
                let idx = r / per.dmax(1);
                let key = ids[0];
                match self.logic.cycle_last.iter_mut().find(|c| c.0 == key) {
                    Some(c) if c.1 == idx => return,
                    Some(c) => c.1 = idx,
                    None => self.logic.cycle_last.push((key, idx)),
                }
                let n = ids.len() as i32;
                for k in 0..n {
                    let id = ids[(k - idx).rem_euclid(n) as usize];
                    if (k == 0) == invert {
                        self.logic_destroy_area(id);
                    } else {
                        self.logic_create_area(id);
                    }
                }
            }
            Action::Path { id, active } => {
                if active {
                    let was_off = self.logic.inactive.contains(&id);
                    self.logic.inactive.retain(|&x| x != id);
                    self.logic_activate_path(id);
                    if was_off {
                        self.logic_rebuild_routes();
                        self.logic_rebuild_spawn_route();
                    }
                } else if self.logic.paths.iter().any(|p| p.id == id) && !self.logic.inactive.contains(&id) {
                    // (Map.ChangePathActiveness off: Splitter.UpdateActivePaths drops it; bloons on
                    // it carry on. Recording map_shipcapture_dart_205_r40: the left ship's paths.)
                    self.logic.inactive.push(id);
                    self.logic_rebuild_routes();
                    self.logic_rebuild_spawn_route();
                }
            }
            Action::Area { ids, create } => {
                for id in ids {
                    if create {
                        self.logic_create_area(id);
                    } else {
                        self.logic_destroy_area(id);
                    }
                }
            }
            Action::Removeable { id, active } => {
                if let Some(i) = self.logic.def.removeables.iter().position(|r| r.id == id) {
                    self.logic.removeables[i].active = active;
                }
            }
            Action::Sell { id } => {
                if let Some(i) = self.logic.def.removeables.iter().position(|r| r.id == id) {
                    self.logic_destroy_removeable(i);
                }
            }
            Action::StatueFire { fire, duration } => {
                if let Some(f) = self.logic.statue_fires.get_mut(fire) {
                    f.0 += 1;
                    f.1 = duration;
                }
            }
            Action::Event { id, active } => {
                if let Some(e) = self.logic.def.events.iter().position(|ev| ev.id == id) {
                    // MapEvent.SetActive (VERIFIED-DECOMP @0x1812c6500): a change on runs each trigger's
                    // Init: SimTimeElapsedTrigger counts from now (Init @0x1812cf010), so a cooldown
                    // event turned on again waits its full time. RRBTD6_NO_EVENT_INIT: off.
                    if active && !self.logic.events_active[e] && !env_flag!("RRBTD6_NO_EVENT_INIT") {
                        let mut clock = (self.steps as u32, self.round_clock as u32);
                        // A player's input runs before the frame's clocks move (P-INPUTCLOCK, see
                        // logic_emit): recording map_ancientportal_portal_tw, the right portal's
                        // sale at rt 1200 turns on its 600-frame cooldown (event 2107), whose
                        // left trigger area is on for the sale at rt 1800.
                        if !self.in_step && !env_flag!("RRBTD6_NO_INPUTCLOCK") {
                            clock = (clock.0.saturating_sub(1), clock.1.saturating_sub(self.round_active as u32));
                        }
                        for i in 0..self.logic.def.events[e].triggers.len() {
                            if matches!(self.logic.def.events[e].triggers[i], Trigger::SimTime { .. }) {
                                self.logic.triggered[e][i] = false;
                                self.logic.sim_start.retain(|s| s.0 != (e, i));
                                self.logic.sim_start.push(((e, i), clock));
                            }
                        }
                    }
                    self.logic.events_active[e] = active;
                    if active {
                        self.logic_check_event(e);
                    }
                }
            }
        }
    }

    /// The active, unsold removeable whose areas contain `p`.
    pub fn removeable_at(&self, p: [f32; 2]) -> Option<usize> {
        let l = &self.logic;
        l.def.removeables.iter().enumerate().find_map(|(i, r)| {
            let live = l.removeables[i].active && !l.removeables[i].sold;
            (live && l.pool.iter().any(|a| r.areas.contains(&a.id) && Self::in_area(p, a))).then_some(i)
        }).or_else(|| self.regen_at(p))
    }

    /// A point inside the first active, unsold removeable's areas (nearest its areas' vertex mean),
    /// for the autotest (RRBTD6_OBSTACLE_TEST=first,...).
    pub fn first_removeable_point(&self) -> Option<[f32; 2]> {
        let l = &self.logic;
        let i = (0..l.def.removeables.len()).find(|&i| l.removeables[i].active && !l.removeables[i].sold
            && l.pool.iter().any(|a| l.def.removeables[i].areas.contains(&a.id)))?;
        let pts: Vec<[f32; 2]> = l.pool.iter().filter(|a| l.def.removeables[i].areas.contains(&a.id)).flat_map(|a| a.points.iter().copied()).collect();
        let n = pts.len() as f32;
        let c = [pts.iter().map(|p| p[0]).sum::<f32>() / n, pts.iter().map(|p| p[1]).sum::<f32>() / n];
        let (lo, hi) = pts.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
        let mut best: Option<([f32; 2], f32)> = None;
        for gx in 0..=40 {
            for gy in 0..=40 {
                let p = [lo[0] + (hi[0] - lo[0]) * gx as f32 / 40.0, lo[1] + (hi[1] - lo[1]) * gy as f32 / 40.0];
                let d = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2);
                if self.removeable_at(p) == Some(i) && best.is_none_or(|b| d < b.1) {
                    best = Some((p, d));
                }
            }
        }
        best.map(|b| b.0)
    }

    pub fn removeable(&self, i: usize) -> Option<&RemoveableDef> {
        self.logic.def.removeables.get(i)
    }

    /// LinearRoundBasedCost.CalculateCost (VERIFIED-DECOMP @0x1812a5360): defaultCost, plus costIncrease
    /// for each k = first, first + between, ... while k <= GetCurrentRound + 1; times costMultiplier
    /// (1). None: no FormulaicCost, free.
    pub fn regen_cost(&self, j: usize) -> Option<f32> {
        let c = self.logic.def.regens.get(j)?.cost?;
        let r = self.round as i32 + 1;
        let mut v = c.base;
        if c.first <= r {
            let mut k = c.first;
            loop {
                k += c.between.max(1);
                v += c.inc;
                if k > r {
                    break;
                }
            }
        }
        Some(v)
    }

    /// The active RegenRemovable whose area (active) contains `p` (Map.GetDistanceFromRegenRemovable
    /// @0x181298b70), as a removeable index past the Removeables: removeables.len() + j.
    fn regen_at(&self, p: [f32; 2]) -> Option<usize> {
        let l = &self.logic;
        l.def.regens.iter().enumerate().find_map(|(j, r)| {
            let live = l.regen_active.get(j).is_some_and(|a| a.1) && r.area != 0;
            (live && self.areas.iter().any(|a| a.id == r.area && Self::in_area(p, a))).then_some(l.def.removeables.len() + j)
        })
    }

    #[allow(dead_code)]
    pub fn regen(&self, j: usize) -> Option<&RegenDef> {
        self.logic.def.regens.get(j)
    }

    /// The panel text's localisation key for removeable index `i` (Removeable.textKey; a
    /// RegenRemovable has none).
    pub fn removeable_text_key(&self, i: usize) -> Option<&str> {
        self.logic.def.removeables.get(i)?.text_key.as_deref()
    }

    /// What the buy button shows for removeable index `i` (a RegenRemovable past the Removeables):
    /// its cost.
    pub fn removeable_price(&self, i: usize) -> Option<i32> {
        let n = self.logic.def.removeables.len();
        if i < n {
            return self.removeable(i).map(|r| r.cost);
        }
        self.logic.def.regens.get(i - n)?;
        Some(self.regen_cost(i - n).unwrap_or(0.0) as i32)
    }

    /// Map.SellRegenRemovable (VERIFIED-DECOMP @0x18129dfb0): only while active; with a cost
    /// formula, false when the cash is short, else RemoveCash; its area off (Area.isActive), then
    /// RegenRemovable.Remove (@0x1812b0420): OnRemoved (RepeatableTrigger events), then isActive
    /// false with setInactiveOnRemoved. RRBTD6_NO_REGENSELL: not buyable.
    pub fn sell_regen(&mut self, j: usize) -> bool {
        if env_flag!("RRBTD6_NO_REGENSELL") {
            return false;
        }
        let Some(def) = self.logic.def.regens.get(j).cloned() else { return false };
        if !self.logic.regen_active.get(j).is_some_and(|a| a.1) {
            return false;
        }
        if let Some(cost) = self.regen_cost(j) {
            if self.cash < cost as f64 {
                return false;
            }
            self.cash -= cost as f64;
        }
        if !self.areas.iter().any(|a| a.id == def.area) {
            return false;
        }
        self.logic_area_active(def.area, false);
        self.logic_trigger(|t| matches!(t, Trigger::RegenRemoved { id } if *id == def.id));
        if def.inactive_on_removed {
            self.logic.regen_active[j].1 = false;
        }
        true
    }

    /// The sold removeables' indices (a map save's activeRemoveablesByName, saved_games.rs).
    pub(crate) fn sold_removeables(&self) -> Vec<usize> {
        self.logic.removeables.iter().enumerate().filter(|(_, r)| r.sold).map(|(i, _)| i).collect()
    }

    /// Map.SellRemoveable: false without the cash.
    pub fn sell_removeable(&mut self, i: usize) -> bool {
        let n = self.logic.def.removeables.len();
        if i >= n {
            return self.sell_regen(i - n);
        }
        let Some(cost) = self.logic.def.removeables.get(i).map(|r| r.cost as f64) else { return false };
        let s = self.logic.removeables[i];
        if !s.active || s.sold || self.cash < cost {
            return false;
        }
        self.cash -= cost;
        self.logic_destroy_removeable(i);
        true
    }

    /// Map.DestroyRemoveable, then OnRemoveableSold.
    fn logic_destroy_removeable(&mut self, i: usize) {
        if self.logic.removeables[i].sold {
            return;
        }
        self.logic.removeables[i].sold = true;
        let def = self.logic.def.removeables[i].clone();
        if def.destroy_area {
            for id in &def.areas {
                self.logic_destroy_area(*id);
            }
        }
        self.logic.hide_parts.extend(def.hide);
        self.logic_trigger(|t| matches!(t, Trigger::RemoveableSold { id } if *id == def.id));
    }

    fn logic_destroy_area(&mut self, id: i64) {
        if let Some(i) = self.areas.iter().position(|a| a.id == id && id != 0) {
            // P-THROWCACHEZ: the z the towers on it had (their cached lines of sight keep it unless
            // blockers go with the area: Map.BlockersChanged then rebuilds every tower's).
            let pre: Vec<(u64, f32)> = self.towers.iter().filter(|tw| self.area_of.get(&tw.id) == Some(&id) && tw.sub.is_none()).map(|tw| (tw.id, self.stand_z(tw.pos))).collect();
            let gone = self.areas.remove(i);
            if !env_flag!("RRBTD6_NO_THROWCACHEZ") {
                if !gone.blockers.is_empty() {
                    for tw in self.towers.iter_mut() {
                        tw.los_z = None;
                    }
                } else {
                    for (tid, z) in pre {
                        if let Some(tw) = self.towers.iter_mut().find(|tw| tw.id == tid) {
                            if tw.los_z.is_none_or(|l| l.1 != tw.tiers || l.2 != tw.paragon.as_ref().map(|q| q.0)) {
                                tw.los_z = Some((z, tw.tiers, tw.paragon.as_ref().map(|q| q.0)));
                            }
                        }
                    }
                }
            }
            self.logic_rebuild_blockers();
            // (The towers that stay take the area under them now: Tower.set_AreaPlacedOn, which
            // swaps their area buffs' mutators.)
            let moved: Vec<(u64, [f32; 2])> = self.towers.iter().filter(|tw| self.area_of.get(&tw.id) == Some(&id)).map(|tw| (tw.id, tw.pos)).collect();
            let on_gone: Vec<u64> = moved.iter().map(|m| m.0).collect();
            for (tid, pos) in moved {
                match self.areas.iter().find(|ar| ar.id != 0 && Self::in_area(pos, ar)).map(|ar| ar.id) {
                    Some(a) => {
                        self.area_of.insert(tid, a);
                    }
                    None => {
                        self.area_of.remove(&tid);
                    }
                }
                // Its Position.z is the new area's height (0 on none) from now on: a window made again
                // under it later doesn't raise it (Map.CreateArea moves no towers; recording
                // lives/map_coveredgarden_dart_205_r40: z 200 -> 0 at round 41's CycleAreas, its darts
                // still from 0 after round 42 makes WindowLowerLeft again). P-BASESKIPID.
                if !env_flag!("RRBTD6_NO_BASESKIPID") {
                    let z = self.terrain_z(pos);
                    if let Some(tw) = self.towers.iter_mut().find(|tw| tw.id == tid) {
                        tw.z_area = Some(z);
                    }
                }
            }
            // Map.DestroyArea (VERIFIED-DECOMP @0x180f55750): every tower placed on the area is checked with
            // Map.CanPlace where it stands; one that can't stay is sold (TowerManager.SellTower), the others
            // take the area under them now. HYPOTHESIS P-AREASELL: only sub-towers here (Ezili's Sacrificial
            // Totem on Covered Garden's window: recording map_coveredgarden_ezili_l10_r40, totem 823 gone at the
            // round-40 CycleAreas of rt 539; Ezili herself stays), the land test as their placement.
            // RRBTD6_NO_AREASELL.
            if !env_flag!("RRBTD6_NO_AREASELL") {
                let mut k = 0;
                while k < self.towers.len() {
                    let drop = {
                        let tw = &self.towers[k];
                        tw.sub.as_ref().is_some_and(|s| {
                            let r = s.spec.place_radius.dmax(s.spec.radius);
                            // (Map.CanPlace's Map.OverlapsOtherEntity: another tower's radius + this one's;
                            // the totem 13.9 from Ezili, 6 + 8.)
                            let overlaps = self.towers.iter().enumerate().any(|(j, o)| j != k && {
                                let orad = o.sub.as_ref().map_or(self.tower_defs[o.def].1.radius, |os| os.spec.place_radius.dmax(os.spec.radius));
                                (o.pos[0] - tw.pos[0]).hypot(o.pos[1] - tw.pos[1]) < r + orad
                            });
                            // (A land-only tower on a Track area can't be placed: Map.GetAreaAtPoint finds the
                            // Track before the base land; the clone's id-0 land area sits ahead of it in `areas`.)
                            let on_track = self.areas.iter().any(|a| a.kind == 0 && a.id != 0 && Game::in_area(tw.pos, a));
                            !s.pet && s.spec.areas.contains(&2) && Game::in_area(tw.pos, &gone) && (overlaps || on_track || !self.land_clear(tw.pos, r))
                        })
                    };
                    if drop {
                        self.towers.remove(k);
                        self.removed.push((k, usize::MAX));
                    } else {
                        k += 1;
                    }
                }
            }
            // Main towers too (VERIFIED-DECOMP Map.DestroyArea: every tower on the area failing CanPlace is
            // sold): recordings mortar_0xx..4xx (58.2, Erosion, CHIMPS): the Mortar on LandArea-platform-1
            // (-112.8, -30.9) is gone at frame 1, when round 40's erosion destroys that platform and leaves
            // the base water under it; no tower lines, no shells. Only the area half of CanPlace here (a
            // tower that stood legally doesn't newly overlap). P-AREASELLMAIN, RRBTD6_NO_AREASELLMAIN.
            if !env_flag!("RRBTD6_NO_AREASELLMAIN") {
                for tid in on_gone {
                    let Some(k) = self.towers.iter().position(|tw| tw.id == tid) else { continue };
                    if self.towers[k].sub.is_some() || self.towers[k].deck.is_some() {
                        continue;
                    }
                    let (def, pos) = (self.towers[k].def, self.towers[k].pos);
                    // (Tower.AreaPlacedOn is the placeable area it stood on; the clone's area_of is the
                    // first area holding it, which can be an unplaceable overlay: recording
                    // mp_coveredgarden_mortar keeps its Mortar when a kind-3 flower bed goes.)
                    let areas = &self.tower_defs[def].1.areas;
                    let stood = gone.kind == AREA_LAND && (areas.is_empty() || areas.contains(&AREA_LAND)) || areas.contains(&gone.kind);
                    if stood && !self.area_allows(def, pos) {
                        self.sell_forced(k);
                    }
                }
            }
        }
    }

    /// SuspendTowersOnAreaAction.PerformAction (VERIFIED-DECOMP 58.2 @0x1812cfcf0): the map's area
    /// with the action's id (none: nothing), then each tower of TowerManager.GetTowers (tower
    /// order) whose areaPlacedOn (ObjectId op_Equality) is that area gets Tower.Suspend(scale on,
    /// selection blocked) or Tower.Unsuspend (isUnsuspendAction). Polyphemus: the Water area
    /// (comp 6108) when the eye opens after round index 6, 16, ... (its MapActions run this
    /// before SetAreaActiveAction turns EyeClickArea on), and the unsuspend when the lid
    /// (RegenRemovable) is bought (recordings mapmech_polyphemus_suspend_*: the water Sub and
    /// Buccaneer stop at rt 4002; _lid_late's resume at the purchase). RRBTD6_NO_SUSPEND.
    /// (Its closing step, an analytics / UI delegate when some tower changed, has no sim effect.)
    fn logic_suspend(&mut self, area: i64, unsuspend: bool) {
        if area == 0 || !self.logic.pool.iter().any(|a| a.id == area) && !self.areas.iter().any(|a| a.id == area) {
            return;
        }
        let ids: Vec<u64> = (0..self.towers.len()).filter(|&t| self.on_area(t, area)).map(|t| self.towers[t].id).collect();
        for id in ids {
            if unsuspend {
                self.tower_set_suspended(id, false);
            } else {
                self.tower_suspend(id);
            }
        }
    }

    /// Tower.Suspend (VERIFIED-DECOMP 58.2 @0x180d154d0): a Beast Handler pet
    /// (TowerModel.IsBeastHandlerPet) or a "Spirit-Tower" is destroyed (TowerManager.DestroyTower)
    /// instead; any other tower gets ChangeSuspendedState(true).
    pub(crate) fn tower_suspend(&mut self, id: u64) {
        let Some(t) = self.towers.iter().position(|x| x.id == id) else { return };
        let pet = self.towers[t].sub.as_ref().is_some_and(|s| s.pet);
        if pet || self.tower_defs[self.towers[t].def].0 == "Spirit-Tower" {
            self.sell_or_destroy(t, false);
            return;
        }
        self.tower_set_suspended(id, true);
    }

    /// Tower.ChangeSuspendedState (VERIFIED-DECOMP 58.2 @0x180d09d80), the sim part: nothing when
    /// the state is already `on`; isSuspended = on; then its child towers (TowerManager.
    /// GetChildTowers: the sub-towers it made) follow: suspending, a Geraldo item
    /// (TowerModel.isGeraldoItem) is unsuspended instead and the rest get Tower.Suspend;
    /// unsuspending, all are unsuspended. Then Tower.UpdateThrowCache, and the towers standing on
    /// the areas it made (a ship's deck, `area_on`: INFERRED, the behaviours it walks hold the
    /// created area at +0x70) follow the same way. Not modelled: the display's scale offset, the
    /// ability bar hiding (AbilitiesChanged) and IsSelectionBlocked (UI only).
    pub(crate) fn tower_set_suspended(&mut self, id: u64, on: bool) {
        let Some(t) = self.towers.iter().position(|x| x.id == id) else { return };
        if self.towers[t].suspended == on {
            return;
        }
        self.towers[t].suspended = on;
        let items: Vec<String> = self.geraldo_items().iter().flat_map(|it| it.towers.iter().chain(it.merge.iter()).map(|(_, s)| s.name.clone())).collect();
        let children: Vec<(u64, bool)> = self
            .towers
            .iter()
            .filter(|x| x.sub.as_ref().is_some_and(|s| s.parent == id))
            .map(|x| (x.id, x.sub.as_ref().is_some_and(|s| items.contains(&s.spec.name))))
            .collect();
        for (c, item) in children {
            if on && !item {
                self.tower_suspend(c);
            } else {
                self.tower_set_suspended(c, false);
            }
        }
        if let Some(t) = self.towers.iter().position(|x| x.id == id) {
            for set in self.towers[t].track_sets.iter_mut() {
                set.sig = 0;
                if let Some(sp) = set.supply.as_mut() {
                    sp.2 = [9; 3];
                }
            }
        }
        let decked: Vec<u64> = self.towers.iter().filter(|x| x.area_on.is_some_and(|(s, _)| s == id)).map(|x| x.id).collect();
        for d in decked {
            if on {
                self.tower_suspend(d);
            } else {
                self.tower_set_suspended(d, false);
            }
        }
    }

    /// SetAreaActiveAction.PerformAction (VERIFIED-DECOMP @0x180f8e530): Area.isActive (+0xa4) set,
    /// nothing else (no tower checks, blockers as they were). Map.GetAreaAtPoint (@0x180f57ea0) and
    /// the placement walks skip an inactive area, so here it leaves `Game::areas` and comes back
    /// at its place in the map's order (Polyphemus: the EyeClickArea over the water is turned off
    /// by the OnMapCreated event, on again when the eye closes after round index 6, 16, ...).
    fn logic_area_active(&mut self, id: i64, active: bool) {
        if id == 0 {
            return;
        }
        if !active {
            if let Some(i) = self.areas.iter().position(|a| a.id == id) {
                self.areas.remove(i);
                self.logic.area_off.push(id);
                self.logic_rebuild_blockers();
            }
            return;
        }
        let Some(k) = self.logic.area_off.iter().position(|&x| x == id) else { return };
        self.logic.area_off.remove(k);
        let Some(order) = self.logic.pool.iter().position(|a| a.id == id) else { return };
        let mut area = self.logic.pool[order].clone();
        area.is_disabled = false;
        let pool = &self.logic.pool;
        // SetAreaActiveAction only flips Area.isActive: the area keeps its place in Map.areas, which
        // CreateMap sorted by height (P-AREASORT, game.rs). RRBTD6_NO_AREAREINSERT: the map.json index. So it goes back at its rank in the
        // pool sorted the same way (stable, height descending), not at its map.json index
        // (recording map_polyphemus_eye_r6: EyeClickArea, 45, on again at the start, is ahead of
        // Water, 0.1, so the sub placed there stands at 45 and its darts fly over the trees).
        let sorted = !env_flag!("RRBTD6_NO_AREASORT") && !env_flag!("RRBTD6_NO_AREAREINSERT");
        let rank = |id: i64| -> Option<usize> {
            let o = pool.iter().position(|q| q.id == id)?;
            if !sorted {
                return Some(o);
            }
            let h = pool[o].height;
            Some(pool.iter().enumerate().filter(|(j, q)| q.height > h || (q.height == h && *j < o)).count())
        };
        let me = rank(id).unwrap_or(order);
        let at = self
            .areas
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, a)| rank(a.id).is_some_and(|o| o > me))
            .map_or(self.areas.len(), |(i, _)| i);
        self.areas.insert(at, area);
        self.logic_rebuild_blockers();
    }

    /// Map.CreateArea -> InsertArea.
    fn logic_create_area(&mut self, id: i64) {
        if self.areas.iter().any(|a| a.id == id) {
            return;
        }
        let Some(mut area) = self.logic.pool.iter().find(|a| a.id == id).cloned() else { return };
        area.is_disabled = false;
        // (Map.CreateBlockers -> BlockersChanged: every tower's lines of sight again. P-THROWCACHEZ.)
        if !area.blockers.is_empty() {
            for tw in self.towers.iter_mut() {
                tw.los_z = None;
            }
        }
        let at = area_insert_index(&self.areas, area.height);
        self.areas.insert(at, area);
        self.logic_rebuild_blockers();
    }

    /// Map.CreateBlockers / DestroyArea: the blockers of the areas on the map now.
    fn logic_rebuild_blockers(&mut self) {
        if self.logic.area_off.is_empty() {
            self.blockers = self.areas.iter().flat_map(|a| a.blockers.iter().map(move |&c| (c, a.is_disabled))).collect();
            self.blocker_grid = (blocker_grid(&self.areas)).into();
            return;
        }
        // (An inactive area's blockers stay: SetAreaActiveAction touches only Area.isActive.)
        let off: Vec<Area> = self.logic.pool.iter().filter(|a| self.logic.area_off.contains(&a.id)).cloned().collect();
        let all: Vec<Area> = self.areas.iter().cloned().chain(off).collect();
        self.blockers = all.iter().flat_map(|a| a.blockers.iter().map(move |&c| (c, a.is_disabled))).collect();
        self.blocker_grid = (blocker_grid(&all)).into();
    }

    /// Map.ChangePathActiveness: the path joins the tracks (existing indices stay) and every
    /// splitter's active paths are worked out again (Splitter.UpdateActivePaths).
    fn logic_activate_path(&mut self, id: i64) {
        let Some(i) = self.logic.dormant.iter().position(|p| p.id == id) else { return };
        // (Map.UpdateActivePaths -> Tower.UpdateThrowCache on every tower. P-THROWCACHEZ.)
        for tw in self.towers.iter_mut() {
            tw.los_z = None;
        }
        let mut p = self.logic.dormant.remove(i);
        if self.logic.reversed {
            (p.spawn, p.leak, p.until_leak) = (None, None, None);
            p.points.reverse();
            std::mem::swap(&mut p.entry, &mut p.exit);
            std::mem::swap(&mut p.entry_splitter, &mut p.exit_splitter);
        }
        let track = Track::with_info(p.points.clone(), &p.dists, &p.speeds, &p.quick);
        // (Its spawn / leak distances and segment tables too: recording map_cargo_dart_205_r40, the
        // round-40 MOAB on the path turned on at the start is held at PathSpecial's spawnDistance
        // 132.49 - radius x 1.25, 106.24, like any path's.)
        self.track_ends.push(Game::path_ends(&p));
        self.track_until.push(p.until_leak);
        self.track_inv.push(Game::path_inv(&p));
        self.track_segs.push(track.segments());
        self.track_rot.push(p.quick_rot.clone());
        self.track_qz.push(p.quick_z.clone());
        self.track_seg_ok.push(Game::path_seg_ok(&p));
        self.track_seg_inv.push(Game::path_seg_invs(&p));
        self.tracks.push(track);
        self.logic.paths.push(p);
        self.logic_rebuild_routes();
        // PathSegment..ctor (VERIFIED-DECOMP @0x180f6d050): distanceUntilLeak = Path +0x60 - centre,
        // +0x60 being leakDist without an exit router, else the router path's own (virtual) plus
        // this path's length: worked out from the map's paths, on or off. A path the map turns on
        // later chains through its exit paths like one on from the start (recording
        // hero_maps6/map_bloonariusprime_benjamin_l10_r40 rt 1789: PathPrime1's segments, exiting
        // into PathPrime2, come after all of PathPrime2's in the First list, so the Trojan's 5th
        // of 11 is Black 597). RRBTD6_NO_ACTIVEUNTIL: the turned-on path's own until_leak (none).
        if !env_flag!("RRBTD6_NO_ACTIVEUNTIL") {
            let reversed = self.logic.reversed;
            let all: Vec<crate::data::MapPath> = self.logic.paths.iter().cloned()
                .chain(self.logic.dormant.iter().filter(|_| !reversed).cloned()).collect();
            let exits: Vec<(Vec<usize>, usize)> = all.iter()
                .map(|q| (q.exit.iter().filter_map(|t| all.iter().position(|o| o.id == *t)).collect(), 0)).collect();
            let mut until = Game::path_until_leaks(&all, &exits);
            until.truncate(self.logic.paths.len());
            self.track_until = until.into();
        }
        self.logic_rebuild_spawn_route();
    }

    /// Splitter.UpdateActivePaths (VERIFIED-DECOMP @0x180f62ed0): each splitter's activePaths are its
    /// paths with isActive, in order; Rout (@0x180f62e40) takes nextPathIndex (kept; wraps to 0 past
    /// the end) from them. So a path turned off drops out of the routes too (recording
    /// map_workshop_powercore_tw rt 325: after the PowerCore, bloons take P4-Extra, not P4).
    /// RRBTD6_NO_ROUTE_ACTIVE: turned-off paths stay in the routes.
    fn logic_rebuild_routes(&mut self) {
        let paths = &self.logic.paths;
        let off: &[i64] = if env_flag!("RRBTD6_NO_ROUTE_ACTIVE") { &[] } else { &self.logic.inactive };
        let ids = &mut self.logic.splitter_ids;
        let mut route = |to: &[i64], splitter: i64| -> (Vec<usize>, usize) {
            let list = to.iter().filter(|t| !off.contains(t)).filter_map(|t| paths.iter().position(|q| q.id == *t)).collect();
            let s = ids.iter().position(|x| *x == splitter).unwrap_or_else(|| {
                ids.push(splitter);
                ids.len() - 1
            });
            (list, s)
        };
        self.track_exit = paths.iter().map(|q| route(&q.exit, q.exit_splitter)).collect();
        self.track_entry = paths.iter().map(|q| route(&q.entry, q.entry_splitter)).collect();
        self.routs.resize(ids.len().dmax(self.routs.len()), 0);
    }

    /// The spawn tracks and the spawner's route over the active paths.
    fn logic_rebuild_spawn_route(&mut self) {
        let paths = &self.logic.paths;
        let off = &self.logic.inactive;
        self.spawn_tracks = (0..paths.len()).filter(|&k| paths[k].entry.is_empty() && !paths[k].name.contains("Boss") && !off.contains(&paths[k].id)).collect();
        // Splitter.UpdateActivePaths (VERIFIED-DECOMP @0x180f62ed0) filters its paths list, the
        // map's order, not the order the paths came on (tracks are appended as they turn on):
        // recording map_spapits_sequence_tw, after the tar-pit switch round 41's Blacks go PathE,
        // A, B, C, D (map order), though the event turns on A, B, C, D, E. RRBTD6_NO_PATHORDER.
        if !env_flag!("RRBTD6_NO_PATHORDER") {
            let order = &self.logic.path_order;
            self.spawn_tracks.sort_by_key(|&k| order.iter().position(|id| *id == paths[k].id).unwrap_or(usize::MAX));
        }
        if self.spawn_tracks.is_empty() {
            self.spawn_tracks.push(0);
        }
        self.spawn_route = self.logic.spawner.as_ref().and_then(|s| {
            crate::map_routes::SpawnRoute::new(s, |id| if off.contains(&id) { None } else { self.logic.paths.iter().position(|t| t.id == id) })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: i64, height: f32) -> Area {
        Area { id, kind: 3, points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], holes: Vec::new(), height, render_offset: 0.0, blockers: Vec::new(), is_disabled: false, is_blocker: false, is_input_blocking: false, buffs: Vec::new() }
    }

    fn game_with(logic: LogicDef, areas: Vec<Area>) -> Game {
        let mut g = super::tests_support::game();
        g.logic = LogicState {
            removeables: logic.removeables.iter().map(|r| RemoveableState { active: r.active, sold: false }).collect(),
            events_active: logic.events.iter().map(|e| e.active).collect(),
            triggered: logic.events.iter().map(|e| vec![false; e.triggers.len()]).collect(),
            regen_active: logic.regens.iter().map(|r| (r.id, r.active)).collect(),
            pool: areas.clone().into(),
            def: logic.into(),
            ..Default::default()
        };
        // (Only these areas: the test game's game.json embeds its map's own since game_data 16.)
        g.areas.retain(|a| a.id == 0);
        g.areas.extend(areas);
        g
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn selling_takes_the_cash_and_the_areas_and_fires_events() {
        let tree = RemoveableDef { id: 1, name: "Tree".into(), cost: 500, active: true, destroy_area: true, areas: vec![10], hide: vec![3], hide_delay: 0.0, sold_anims: vec![], sold_fx: vec![], ..Default::default() };
        let event = EventDef { id: 2, once: true, all: false, active: true, triggers: vec![Trigger::RemoveableSold { id: 1 }], actions: vec![Action::Area { ids: vec![11], create: false }] };
        let mut g = game_with(LogicDef { removeables: vec![tree], events: vec![event], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0), area(11, 1.0)]);
        assert_eq!(g.removeable_at([5.0, 5.0]), Some(0));
        g.cash = 499.0;
        assert!(!g.sell_removeable(0), "not enough cash");
        assert_eq!(g.areas.iter().filter(|a| a.id != 0).count(), 2);
        g.cash = 700.0;
        assert!(g.sell_removeable(0));
        assert_eq!(g.cash, 200.0);
        assert_eq!(g.areas.iter().filter(|a| a.id != 0).count(), 0, "its area and the event's");
        assert_eq!(g.logic.hide_parts, vec![3]);
        assert_eq!(g.removeable_at([5.0, 5.0]), None);
        assert!(!g.sell_removeable(0), "only once");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn a_play_music_action_switches_the_map_music_when_its_event_fires() {
        // Skull Peak: selling the volcano's removeable erupts it, and its PlayMusicUnityAction
        // switches the music (SwitchNewMusicTrack).
        let volcano = RemoveableDef { id: 1, name: "Volcano".into(), cost: 10, active: true, destroy_area: false, areas: vec![10], hide: vec![], hide_delay: 0.0, sold_anims: vec![], sold_fx: vec![], ..Default::default() };
        let event = EventDef { id: 2, once: true, all: false, active: true, triggers: vec![Trigger::RemoveableSold { id: 1 }], actions: vec![Action::Music { id: "MusicTribesJaloonMix".into() }] };
        let mut g = game_with(LogicDef { removeables: vec![volcano], events: vec![event], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0)]);
        assert_eq!(g.logic.music, None);
        g.cash = 10.0;
        assert!(g.sell_removeable(0));
        assert_eq!(g.logic.music.as_deref(), Some("MusicTribesJaloonMix"));
    }

    /// P-ARSPAWNERROUND: at a round's end the 1-based Spawner round is already the next one, so a
    /// round-39 trigger fires as round index 37 ends.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn after_round_fires_at_the_end_of_that_round_index() {
        let hidden = RemoveableDef { id: 1, name: "Late".into(), cost: 1, active: false, destroy_area: false, areas: vec![10], hide: vec![], hide_delay: 0.0, sold_anims: vec![], sold_fx: vec![], ..Default::default() };
        let event = EventDef { id: 2, once: true, all: false, active: true, triggers: vec![Trigger::AfterRound { round: 39, nth: 0, primes: false, missed: false }], actions: vec![Action::Removeable { id: 1, active: true }] };
        let mut g = game_with(LogicDef { removeables: vec![hidden], events: vec![event], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0)]);
        g.round = 36;
        g.logic_round_end();
        assert_eq!(g.removeable_at([5.0, 5.0]), None);
        g.round = 37;
        g.logic_round_end();
        assert_eq!(g.removeable_at([5.0, 5.0]), Some(0));
    }

    /// triggerOnceIfRoundMissed: a game started past the round fires it at the start (Erosion:
    /// round 40 starts with the round-18 land gone; the game refused a tower there).
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn missed_after_round_fires_once_at_a_later_start() {
        let mk = |missed| EventDef { id: 2, once: true, all: false, active: true, triggers: vec![Trigger::AfterRound { round: 18, nth: 0, primes: false, missed }], actions: vec![Action::Area { ids: vec![10], create: false }] };
        for missed in [false, true] {
            let mut g = game_with(LogicDef { removeables: vec![], events: vec![mk(missed)], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0)]);
            g.round = 40;
            g.logic_start();
            assert_eq!(g.areas.iter().any(|a| a.id == 10), !missed, "missed {missed}");
        }
    }

    /// Every exported map loads (one that doesn't silently plays game.json's map instead) and its
    /// logic runs: every removeable bought, every round ended, every path turned on with bloons routed.
    #[test]
    fn every_exported_map_loads_and_runs() {
        let maps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/maps");
        let Ok(dir) = std::fs::read_dir(&maps) else { return };
        let (mut loaded, mut with_logic) = (0, 0);
        for entry in dir.flatten() {
            let Ok(text) = std::fs::read_to_string(entry.path().join("map.json")) else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            let map: crate::data::MapData = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            loaded += 1;
            if map.logic.is_none() && map.spawner.is_none() {
                continue;
            }
            with_logic += 1;
            let mut g = super::tests_support::game();
            let active: Vec<MapPath> = map.paths.iter().filter(|p| p.active && p.points.len() > 1).cloned().collect();
            let live: Vec<Area> = map.areas.iter().filter(|a| !a.is_disabled).cloned().collect();
            g.tracks = active.iter().map(|p| Track::with_info(p.points.clone(), &p.dists, &p.speeds, &p.quick)).collect();
            g.track_exit = (vec![(Vec::new(), 0); active.len()]).into();
            g.track_entry = (vec![(Vec::new(), 0); active.len()]).into();
            g.logic = LogicState::new(&map, active, Vec::new(), false);
            g.areas.extend(live);
            g.logic_start();
            g.cash = 1e9;
            for round in 0..200 {
                g.round = round;
                let bloon = round % g.defs.len();
                g.logic_pre_spawn(bloon);
                g.logic_round_end();
                for i in 0..g.logic.def.removeables.len() {
                    g.sell_removeable(i);
                }
                for &to in &g.spawn_tracks {
                    assert!(to < g.tracks.len(), "{name}: spawn track");
                }
                if let Some(route) = &g.spawn_route {
                    for e in 0..4 {
                        let tags = g.defs[bloon].tags.clone();
                        assert!(route.route(e, round as i32, &tags).is_none_or(|t| t < g.tracks.len()), "{name}: route");
                    }
                }
            }
        }
        if loaded > 0 {
            eprintln!("{loaded} maps loaded, {with_logic} with logic or a spawner");
        }
    }

    #[test]
    fn a_newer_exports_kinds_do_not_stop_a_map_loading() {
        let def: LogicDef = serde_json::from_value(serde_json::json!({"removeables":[],"events":[{"id":1,"once":true,"all":false,"active":true,
            "triggers":[{"kind":"SomethingNew","x":1},{"kind":"StartMap"}],"actions":[{"kind":"AlsoNew"}]}]})).unwrap();
        assert_eq!(def.events[0].triggers, vec![Trigger::Other, Trigger::StartMap]);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn start_round_and_lives_triggers_fire_at_their_moment() {
        let hidden = |id| RemoveableDef { id, name: "Late".into(), cost: 1, active: false, destroy_area: false, areas: vec![10], hide: vec![], hide_delay: 0.0, sold_anims: vec![], sold_fx: vec![], ..Default::default() };
        let event = |id, trigger, target| EventDef { id, once: true, all: false, active: true, triggers: vec![trigger], actions: vec![Action::Removeable { id: target, active: true }] };
        let logic = LogicDef { removeables: vec![hidden(1)], events: vec![event(2, Trigger::StartRound { round: 5, nth: 0, primes: false, from_start: false }, 1)], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None };
        let mut g = game_with(logic, vec![area(10, 1.0)]);
        g.round = 4;
        g.logic_round_start(0);
        assert_eq!(g.removeable_at([5.0, 5.0]), None);
        g.round = 5;
        g.logic_round_start(0);
        assert_eq!(g.removeable_at([5.0, 5.0]), Some(0));

        let logic = LogicDef { removeables: vec![hidden(1)], events: vec![event(2, Trigger::LivesLower { lives: 0, percent: Some(0.5) }, 1)], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None };
        let mut g = game_with(logic, vec![area(10, 1.0)]);
        g.lives = 60.0;
        g.logic_lives_lost(10.0, 100.0);
        assert_eq!(g.removeable_at([5.0, 5.0]), None);
        g.lives = 50.0;
        g.logic_lives_lost(10.0, 100.0);
        assert_eq!(g.removeable_at([5.0, 5.0]), Some(0));
    }

    /// SetAreaActiveAction: an area turned off leaves the walks and comes back at its place in the
    /// map's order; GetAreaDiscount sums the Price buffs of the area at the point.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn area_active_and_price_buffs() {
        let mut water = area(11, 0.1);
        water.buffs = vec![
            crate::data::AreaBuff { kind: "Price".into(), value: 0.15, sets: 0, id: "Area:Price".into(), priority: 0 },
            crate::data::AreaBuff { kind: "Rate".into(), value: 0.85, sets: 0, id: "Area:Rate".into(), priority: 0 },
        ];
        let lid = area(10, 45.0);
        let off = EventDef { id: 2, once: false, all: false, active: true, triggers: vec![Trigger::StartMap], actions: vec![Action::AreaActive { id: 10, active: false }] };
        let on = EventDef { id: 3, once: true, all: false, active: true, triggers: vec![Trigger::AfterRound { round: 6, nth: 10, primes: false, missed: false }], actions: vec![Action::AreaActive { id: 10, active: true }] };
        let mut g = game_with(LogicDef { removeables: vec![], events: vec![off, on], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![lid, water]);
        assert_eq!(g.area_at_point([5.0, 5.0]).map(|a| a.id), Some(10));
        assert_eq!(g.area_discount([5.0, 5.0]), 0.0);
        g.logic_start();
        assert_eq!(g.area_at_point([5.0, 5.0]).map(|a| a.id), Some(11), "the lid is off");
        assert_eq!(g.area_discount([5.0, 5.0]), 0.15);
        g.round = 4;
        g.logic_round_end();
        let order: Vec<i64> = g.areas.iter().map(|a| a.id).filter(|&i| i != 0).collect();
        assert_eq!(order, vec![10, 11], "back in its place");
        assert_eq!(g.area_discount([5.0, 5.0]), 0.0);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn regen_sale_cost_area_and_event() {
        // Polyphemus's eye lid: 0 + 500 at rounds 16, 26, 36 (<= GetCurrentRound + 1 = 40).
        let lid = RegenDef { id: 1, name: "Lid".into(), active: true, area: 10, inactive_on_removed: true, cost: Some(RegenCost { base: 0.0, inc: 500.0, first: 16, between: 10 }) };
        let ev = EventDef { id: 2, once: false, all: false, active: true, triggers: vec![Trigger::RegenRemoved { id: 1 }], actions: vec![Action::AreaActive { id: 11, active: false }] };
        let mut g = game_with(LogicDef { removeables: vec![], events: vec![ev], target_zones: vec![], ship_capture: None, regens: vec![lid], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0), area(11, 1.0)]);
        g.round = 39;
        assert_eq!(g.regen_cost(0), Some(1500.0));
        assert_eq!(g.removeable_at([5.0, 5.0]), Some(0));
        g.cash = 1000.0;
        assert!(!g.sell_removeable(0), "not enough cash");
        g.cash = 2000.0;
        assert!(g.sell_removeable(0));
        assert_eq!(g.cash, 500.0);
        assert!(!g.areas.iter().any(|a| a.id == 10 || a.id == 11), "its area off, and the event ran");
        assert!(!g.sell_removeable(0), "inactive after the sale");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn workshop_gizmo_cost_and_duration() {
        use super::super::map_gizmos::{GizmoBehavior, GizmoDef};
        let motor = GizmoDef { id: 1, name: "ReverseMotor".into(), area: 0, behaviors: vec![GizmoBehavior::ReverseMotor { duration: 0.5, first: 0, round_cost: 50, tier: 10, per_use: 50, speed: 1.0 }] };
        let mut g = game_with(LogicDef { gizmos: vec![motor], ..Default::default() }, vec![]);
        g.logic.gizmos = vec![vec![Default::default()]];
        g.map_speed = 1.5;
        g.cash = 1000.0;
        g.round = 25;
        assert_eq!(g.gizmo_cost(0), 0, "firstUseCost");
        assert!(g.buy_gizmo(0));
        assert_eq!(g.map_speed, 1.0);
        assert!(!g.gizmo_interactable(0) && !g.buy_gizmo(0), "not while active");
        // (25 / 10 + 1) x 50 + 50 x 1
        assert_eq!(g.gizmo_cost(0), 200);
        let until = g.logic.gizmos[0][0].until;
        g.round_clock = until - 1;
        g.gizmos_process();
        assert_eq!(g.map_speed, 1.0);
        g.round_clock = until;
        g.gizmos_process();
        assert_eq!(g.map_speed, 1.5, "speed back once the duration is over");
        assert!(g.buy_gizmo(0));
        assert_eq!(g.cash, 800.0);
    }

    #[test]
    fn gated_click_opens_with_click_active() {
        let ready = EventDef { id: 1, once: true, all: false, active: true, triggers: vec![Trigger::Click { name: "Debris1".into(), cd: 0 }], actions: vec![Action::ClickActive { name: "DoorClick".into(), active: true }] };
        let door = EventDef { id: 2, once: true, all: false, active: true, triggers: vec![Trigger::Click { name: "DoorClick".into(), cd: 0 }], actions: vec![Action::Area { ids: vec![10], create: false }] };
        let mut g = game_with(LogicDef { removeables: vec![], events: vec![ready, door], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0)]);
        g.logic.clicks_off = vec!["DoorClick".into()];
        assert!(!g.map_click("DoorClick"), "inactive at the start");
        assert!(g.areas.iter().any(|a| a.id == 10));
        assert!(g.map_click("Debris1"));
        assert!(g.map_click("DoorClick"));
        assert!(!g.areas.iter().any(|a| a.id == 10));
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn click_cooldown_and_cooldown_event_restart() {
        // Dark Dungeons' fire trap: a 60 s click cooldown; Scrapyard's crusher: a cooldown event
        // turned on by the click counts its 60 s from then (SimTimeElapsedTrigger.Init).
        let click = EventDef { id: 1, once: false, all: false, active: true, triggers: vec![Trigger::Click { name: "Fire Left".into(), cd: 3600 }], actions: vec![Action::Event { id: 2, active: true }] };
        let cool = EventDef { id: 2, once: false, all: false, active: false, triggers: vec![Trigger::SimTime { frames: 3600, round_time: true }], actions: vec![Action::AreaActive { id: 10, active: false }, Action::Event { id: 2, active: false }] };
        let mut g = game_with(LogicDef { removeables: vec![], events: vec![click, cool], target_zones: vec![], ship_capture: None, regens: vec![], platforms: vec![], clicks: vec![], gizmos: vec![], tower_freeze: None }, vec![area(10, 1.0)]);
        g.round_clock = 300;
        assert!(g.map_click("Fire_Left"), "first click, any time");
        g.round_clock = 1000;
        assert!(!g.map_click("Fire Left"), "cooling down");
        g.logic_sim_time(4000, 3800);
        assert!(g.areas.iter().any(|a| a.id == 10), "the cooldown event counts from its start, 300");
        g.logic_sim_time(4100, 3900);
        assert!(!g.areas.iter().any(|a| a.id == 10));
        g.round_clock = 3900;
        assert!(g.map_click("Fire Left"));
    }

    #[test]
    fn repeating_after_round_and_primes() {
        assert!(LogicState::after_round(5, 2, 1, false));
        assert!(!LogicState::after_round(4, 2, 3, false));
        assert!(LogicState::after_round(5, 2, 3, false));
        assert!(!LogicState::after_round(1, 2, 0, false));
        assert!(LogicState::after_round(7, 100, 0, true));
        assert!(!LogicState::after_round(9, 100, 0, true));
    }
}

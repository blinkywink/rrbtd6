//! BTD6-style saved games: a snapshot of the match as a won round ended, rebuilt on Continue
//! (docs/dev/research/saved-games.md).
//!
//! VERIFIED-DECOMP (BTD6 58.2 build):
//! - Trigger: InGame.RoundEnd @0x180dddb60 calls InGame.CreateMapSave @0x180dcd270 after a round
//!   ends with the match not lost (returns early on matchLost / health <= 0), except the round that
//!   wins the match (matchWon, round index 99). InGame.OnVictory @0x180a81730, InGame.Lose
//!   @0x180a801f0 and InGame.Restart @0x180abf410 remove the map's save.
//! - Content: MapSaveLoader.CreateMapSaveData @0x1807b1170 -> MapSaveDataModel (round, health,
//!   shield, extraShield, players' cash, loans, freeplayRoundSeed, mapName, mapDifficulty,
//!   modeName, placedTowers, bloons, placedProjectiles, mutators, gizmos, ...). Each tower:
//!   Tower.GetSaveData @0x180d0bed0 -> TowerSaveDataModel (position, rotation, baseId, path tiers,
//!   targetType, worth, damageDealt, cashEarned, pops, livesGained, createdOnRound,
//!   heroXpInCurrentLevel, flags) plus each behaviour's metaData; an ability's
//!   Ability.GetSaveMetaData @0x181125f50 keeps cooldownTimeRemaining, currentAdditionalCharges
//!   and frameAdded under its model name.
//! - Load: MapSaveLoader.LoadMapSaveData @0x1807b46a0: Spawner.SetRound, Simulation.SetHealth,
//!   SetShieldIgnoreMax, SetCash, TowerManager.CreateTower for each saved tower then
//!   Tower.SetSaveData @0x180d14270 (uniqueId, damageDealt, cashEarned, worth, pops, livesGained,
//!   SetTargetType, ...) and Ability.SetSaveMetaData @0x181127d80 (cooldownTimeRemaining), then
//!   loans and mutators. The match then waits for the player to start the next round.
//!
//! Account Monkey XP is not match state (drained into the profile at each round end) and is not
//! saved; a hero's in-match XP is (heroXpInCurrentLevel).
use crate::game::Game;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The save file's format. Each change gets the next number and a step in `upgrade`, so a save
/// written by any older RustTD6 still loads (converted on load, never refused for its version).
/// 1: the first saves (the fingerprint mixed the build's version in with the game data).
/// 2: `version` names the build that wrote it; the fingerprint covers the game data and Monkey
///    Knowledge only, so a new RustTD6 version keeps the saves of the one before.
pub const FORMAT: u32 = 2;

/// What `open` says about a save file that is there but can't be used.
#[derive(Debug, PartialEq)]
pub enum Unreadable {
    /// Not a save at all: empty, cut short by a crash, not JSON, or missing what a save needs.
    Damaged(String),
    /// Written by a newer RustTD6 whose format this build doesn't know.
    Newer(u32),
}
impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unreadable::Damaged(why) => write!(f, "damaged ({why})"),
            Unreadable::Newer(format) => write!(f, "format {format}, from a newer RustTD6 (this one reads up to {FORMAT})"),
        }
    }
}

/// The message for a save that `open` couldn't read (the popup offers a new game in its place).
pub const UNREADABLE: &str = "This save couldn't be loaded (it may be from a different version or damaged).";
/// The unreadable save popup's body: the message, then what Start Fresh does.
pub fn unreadable_body() -> String {
    format!("{UNREADABLE}\n\nStart fresh? The old file is kept beside your saves as a .damaged.json copy.")
}
/// A save of other game data or Monkey Knowledge (`same_game`), which isn't continued.
pub const OTHER_GAME: &str = "This saved game was made with other game data or Monkey Knowledge, so it can't be continued.";

/// The single-player Custom match's one save slot: its own file, apart from the per-map saves.
pub const CUSTOM_KEY: &str = "_custom_match";

/// A Custom match's whole setup (the rules editor's: rules, map or custom map, mods), kept in its
/// save so Continue reapplies all of it, whatever the player's own mods are now.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CustomSetup {
    pub rules: rrbtd6_coop::Challenge,
    /// game.json's mode name the match runs in.
    pub mode: String,
    /// The map's directory key (a custom map's `custommap:<code>` key).
    pub map: String,
    /// The mods added to the match (their ids, as the editor lists them).
    pub mods: Vec<String>,
}

/// TowerSaveDataModel's fields RustTD6 models.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TowerSave {
    /// uniqueId.
    pub id: u64,
    /// baseId (the tower's id in the shop).
    pub kind: String,
    pub position: [f32; 2],
    /// pathOneTier / pathTwoTier / pathThreeTier (a hero's level in the first).
    pub tiers: [u8; 3],
    /// targetType (TARGETS code, coop_game).
    pub target: u8,
    /// worth.
    pub worth: f64,
    /// damageDealt, cashEarned, pops, livesGained.
    pub damage: u64,
    pub cash_earned: f64,
    pub pops: u64,
    pub lives_gained: f64,
    /// heroXpInCurrentLevel.
    pub hero_xp: f32,
    /// Each ability's cooldownTimeRemaining (metaData under its name).
    pub cooldowns: Vec<(String, f32)>,
    /// Behaviour metaData RustTD6 models: Bank's cash, TargetSelectedPoint's point, TargetCamo,
    /// TargetLeftHand/RightHand (hand and the second target), SubmergedTarget, ToggleFocusStance.
    #[serde(default)]
    pub bank: f32,
    #[serde(default)]
    pub point: Option<[f32; 2]>,
    #[serde(default)]
    pub camo_prio: bool,
    #[serde(default)]
    pub left_hand: bool,
    #[serde(default)]
    pub left_target: u8,
    #[serde(default)]
    pub submerged: bool,
    #[serde(default)]
    pub focus: bool,
    /// MutatorSaveDataModel (towerId, framesLeft): the tower's timed mutators (id, kind, value,
    /// frames left); their effects are read from this list, so restoring it restores them.
    #[serde(default)]
    pub mutators: Vec<(String, String, f32, i64)>,
    /// PatrolPointsSetting (the two points, set), HoverMovement's deploy point (Bloonscrapper),
    /// BananaFarmerRegrowBananas' linked farm, TechBotTriggerToggle, TechBotLink's spawn point.
    #[serde(default)]
    pub patrol: Option<[[f32; 2]; 2]>,
    #[serde(default)]
    pub hover_deploy: Option<[f32; 2]>,
    #[serde(default)]
    pub regrow_link: Option<u64>,
    #[serde(default)]
    pub tech_manual: bool,
    #[serde(default)]
    pub tech_spawn: Option<[f32; 2]>,
    /// rotation (Tower.SetSaveData puts it back: @0x180d14270, TowerSaveDataModel+0x5c): the
    /// game-frame rotation emissions start from, and the body's aim.
    #[serde(default)]
    pub rotation: Option<f32>,
    #[serde(default)]
    pub aim: f32,
    /// HoverMovement's save metaData (P-SAVEHOVER): the hover's position, rotation, currentSpeed,
    /// currentChargeCooldown.
    #[serde(default)]
    pub hover: Option<([f32; 2], f32, f32, i32)>,
    /// The towers it absorbed (a mod's fusion; left out of other saves).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fused: Vec<crate::fusion::Part>,
}

/// A sub-tower (TowerSaveDataModel with parentTowerId: MapSaveLoader.LoadMapSaveData @0x1807b46a0
/// makes it again under its parent): Engineer sentries, Beast Handler pets, Phoenix. Its model is
/// found again in the parent's tier by name and baseId.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SubSave {
    pub id: u64,
    pub parent: u64,
    pub name: String,
    pub base: String,
    pub pet: bool,
    pub position: [f32; 2],
    pub rotation: Option<f32>,
    pub aim: f32,
    pub target: u8,
    pub damage: u64,
    pub cash_earned: f64,
    pub pops: u64,
    pub cooldowns: Vec<(String, f32)>,
    /// SubTower's state: frames left, age, rounds left, path index, height, birth round time
    /// (createdAtRoundTime), orbit, merge power, flying back.
    pub frames_left: f32,
    pub age: f32,
    pub rounds_left: u32,
    pub path_index: Option<usize>,
    pub z: f32,
    pub born: i64,
    pub orbit_turns: u32,
    pub orbit_dir: [f32; 2],
    pub power: i32,
    pub back: bool,
}

/// BloonSaveDataModel's fields RustTD6 models (Bloon.SetSaveData): modelId, hp, pathId,
/// distanceTraveled; the camo / regrow state.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BloonSave {
    pub model: String,
    pub path: u8,
    pub dist: f32,
    pub hp: i32,
    pub decamo: bool,
    pub camo_mut: bool,
    pub grow_t: u32,
    pub grow_ceiling: u32,
}

/// MapSaveDataModel's fields RustTD6 models, with what must match to rebuild the match.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Save {
    pub format: u32,
    /// The RustTD6 version that wrote it (empty: a format 1 save, from before versions were kept).
    #[serde(default)]
    pub version: String,
    /// The game data and Monkey Knowledge the save was made with (`fingerprint`); other ones are
    /// refused (`same_game`). Empty: a format 1 save, whose fingerprint can't be checked any more.
    pub fingerprint: String,
    /// Map directory key (mapName), the game.json mode, and BTD6's mapDifficulty / modeName.
    pub map: String,
    pub mode: String,
    pub map_difficulty: String,
    pub mode_name: String,
    pub hero: Option<String>,
    /// The mod setup as saved (MapSaveDataModel.mods): the enabled mods (empty: no mods) and the
    /// mods' settings.
    #[serde(default)]
    pub mods: ModSetup,
    /// The mods each stretch of the match was played with: (first round, setup), a new entry when
    /// a Continue switched them.
    #[serde(default)]
    pub mod_history: Vec<(usize, ModSetup)>,
    /// A Custom match's setup (its save is `CUSTOM_KEY`'s); none: a map's own save.
    #[serde(default)]
    pub custom: Option<CustomSetup>,
    /// round: the next round to play.
    pub round: usize,
    pub health: f64,
    pub shield: f32,
    pub cash: f64,
    /// loans (the IMF Loan's debt).
    pub debt: f64,
    pub freeplay: bool,
    pub freeplay_seed: i32,
    pub towers: Vec<TowerSave>,
    /// The map's sold removeables (activeRemoveablesByName: the ones left), by index.
    #[serde(default)]
    pub removeables_sold: Vec<usize>,
    /// The bloons on screen (rounds sent early), in order.
    #[serde(default)]
    pub bloons: Vec<BloonSave>,
    /// Sub-towers, in creation order (P-SAVESUBS).
    #[serde(default)]
    pub subs: Vec<SubSave>,
    /// syncedObjectId: the next object id (P-SAVESYNCID; save_hero_mid: the game's bloons after
    /// Continue take ids from the saved 1056 on, in its path list order).
    #[serde(default)]
    pub next_id: u64,
}

/// What a single-player match's saves carry besides the game (main.rs builds it as the match
/// starts).
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub map: String,
    pub mode: String,
    pub hero: Option<String>,
    pub fingerprint: String,
    pub mods: ModSetup,
    pub mod_history: Vec<(usize, ModSetup)>,
    /// A Custom match: its setup, saved in its own slot.
    pub custom: Option<CustomSetup>,
}

/// settings.json's mod keys: "mods" (enabled ids, in order), "mod_settings". (A save from before
/// the RustTD6 Utility mod was removed also has its switches and maybe its ID: both are dropped as
/// it loads.)
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ModSetup {
    #[serde(deserialize_with = "without_old_utility")]
    pub mods: Vec<String>,
    #[serde(default, rename = "switches", skip_serializing, deserialize_with = "ignored")]
    _old_switches: (),
    #[serde(default)]
    pub settings: serde_json::Value,
}
fn ignored<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    serde::de::IgnoredAny::deserialize(d).map(|_| ())
}
fn without_old_utility<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let mut mods = Vec::<String>::deserialize(d)?;
    mods.retain(|m| m != crate::modding::OLD_UTILITY_ID);
    Ok(mods)
}
impl ModSetup {
    pub fn of(settings: &serde_json::Value) -> Self {
        Self {
            mods: settings["mods"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            settings: settings["mod_settings"].clone(),
            ..Default::default()
        }
    }
    /// The same setup (a missing or empty object counts as none).
    pub fn same(&self, o: &Self) -> bool {
        let empty = |v: &serde_json::Value| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()) || v.as_array().is_some_and(|a| a.is_empty());
        let eq = |a: &serde_json::Value, b: &serde_json::Value| a == b || (empty(a) && empty(b));
        self.mods == o.mods && eq(&self.settings, &o.settings)
    }
}

/// Continue with a save whose mod setup isn't the current one: the player picks (main.rs).
#[derive(Clone, Debug, PartialEq)]
pub enum ModChoice {
    Same,
    Differ {
        /// The save's mods that aren't installed.
        missing: Vec<String>,
        /// Whether the save's setup can be used: everything installed, or the missing ones in the
        /// mod catalogue (downloaded first).
        saved_available: bool,
    },
}
pub fn mod_choice(save: &ModSetup, current: &ModSetup, installed: &[String], in_catalogue: &[String]) -> ModChoice {
    if save.same(current) {
        return ModChoice::Same;
    }
    let missing: Vec<String> = save.mods.iter().filter(|m| !installed.contains(m)).cloned().collect();
    let saved_available = missing.iter().all(|m| in_catalogue.contains(m));
    ModChoice::Differ { missing, saved_available }
}
/// The popup's text (CommonPopup body).
pub fn mod_choice_body(save: &ModSetup, choice: &ModChoice) -> String {
    let list = if save.mods.is_empty() { "No mods".to_owned() } else { save.mods.join("\n") };
    let mut body = format!("This game was created with these mods:\n{list}");
    if let ModChoice::Differ { missing, saved_available } = choice
        && !missing.is_empty() {
            body += &if *saved_available {
                format!("\n\nNot installed, will be downloaded: {}", missing.join(", "))
            } else {
                format!("\n\nNot installed and not in the mod catalogue: {}", missing.join(", "))
            };
        }
    body + "\n\nThe save's mods are used for this match only. Loading a save with a different mod setup can break the game."
}

/// After each step of a saved match (sim_thread::run_steps): InGame.RoundEnd's CreateMapSave as a
/// round is won; InGame.Lose / OnVictory's RemoveCurrentMapSave as the match is lost or won.
pub fn after_step(root: &Path, meta: &Meta, g: &Game, round_before: usize, over_before: bool) {
    let key = if meta.custom.is_some() { CUSTOM_KEY } else { meta.map.as_str() };
    if g.round != round_before && saves_now_as(g, meta.custom.is_some()) {
        let mut s = snapshot(g, &meta.map, &meta.mode, meta.hero.as_deref(), &meta.fingerprint);
        s.mods = meta.mods.clone();
        s.mod_history = meta.mod_history.clone();
        s.custom = meta.custom.clone();
        if let Err(e) = write_as(root, key, &s) {
            eprintln!("saved game: couldn't write: {e}");
        }
        dump(g, "saved");
    } else if !over_before && ((g.game_over && !g.won) || (g.won && !g.freeplay)) {
        remove(root, key);
    }
}

/// The game.json mode -> (BTD6 difficulty, mode) names (frontend MODE_BUTTONS).
pub fn names(mode: &str) -> (String, String) {
    for (d, buttons) in crate::frontend::MODE_BUTTONS.iter().enumerate() {
        if let Some((id, _)) = buttons.iter().find(|(_, m)| *m == mode) {
            return (["Easy", "Medium", "Hard"][d].to_owned(), (*id).to_owned());
        }
    }
    ("Medium".into(), "Standard".into())
}

/// Whether the real game saves this match as a round ends (RoundEnd's early returns; a sandbox,
/// co-op or challenge match is not given a map save here).
#[cfg(test)]
pub fn saves_now(g: &Game) -> bool {
    saves_now_as(g, false)
}
/// `saves_now`, or for a Custom match (RustTD6's own: its rules are a challenge's, yet it saves).
/// (Not a roaming match: what its script knows isn't in a save, so it couldn't go on.)
pub fn saves_now_as(g: &Game, custom: bool) -> bool {
    g.mod_swarm.as_ref().is_none_or(|s| !s.on) && !g.sandbox && !g.game_over && g.lives > 0.0 && !(g.won && !g.freeplay) && g.match_result.is_none() && (custom || g.challenge.is_none())
}

/// MapSaveLoader.CreateMapSaveData: the snapshot as the round ended.
pub fn snapshot(g: &Game, map: &str, mode: &str, hero: Option<&str>, fingerprint: &str) -> Save {
    let (map_difficulty, mode_name) = names(mode);
    let towers = g
        .towers
        .iter()
        .filter(|t| t.sub.is_none())
        .map(|t| {
            let mut cooldowns: Vec<(String, f32)> = t.ability_cd.iter().map(|(k, v)| (k.clone(), *v)).collect();
            cooldowns.sort_by(|a, b| a.0.cmp(&b.0));
            TowerSave {
                id: t.id,
                kind: g.tower_defs[t.def].0.clone(),
                position: t.pos,
                tiers: t.tiers,
                target: crate::coop_game::target_code(t.target),
                worth: t.invested,
                damage: t.damage,
                cash_earned: t.cash_earned,
                pops: t.pops,
                lives_gained: t.lives_gained,
                hero_xp: t.xp,
                cooldowns,
                bank: t.bank,
                point: t.point,
                camo_prio: t.camo_prio,
                left_hand: t.flip,
                left_target: crate::coop_game::target_code(t.left_target),
                submerged: t.submerged,
                focus: t.focus,
                mutators: t.timed_muts.clone(),
                patrol: t.patrol_set.then_some(t.patrol),
                hover_deploy: t.hover_deploy,
                regrow_link: t.regrow_link,
                tech_manual: t.tech_manual,
                tech_spawn: t.tech_spawn,
                rotation: t.game_rot,
                aim: t.aim,
                hover: t.hover.as_ref().map(|h| (h.pos, h.heading, h.speed, h.charge_cd)),
                fused: t.fusion.as_ref().map(|f| f.parts.clone()).unwrap_or_default(),
            }
        })
        .collect();
    Save {
        format: FORMAT,
        version: env!("RRBTD6_VERSION").into(),
        fingerprint: fingerprint.into(),
        map: map.into(),
        mode: mode.into(),
        map_difficulty,
        mode_name,
        hero: hero.map(str::to_owned),
        mods: ModSetup::default(),
        mod_history: Vec::new(),
        custom: None,
        round: g.round,
        health: g.lives,
        shield: g.shield,
        cash: g.cash,
        debt: g.debt,
        freeplay: g.freeplay,
        freeplay_seed: g.freeplay_seed,
        towers,
        removeables_sold: g.sold_removeables(),
        next_id: g.next_id,
        subs: g
            .towers
            .iter()
            .filter_map(|t| {
                // (A squad's members aren't kept: they fall in again as the squad is loaded.)
                let s = t.sub.as_ref().filter(|s| !s.spec.squad)?;
                let mut cooldowns: Vec<(String, f32)> = t.ability_cd.iter().map(|(k, v)| (k.clone(), *v)).collect();
                cooldowns.sort_by(|a, b| a.0.cmp(&b.0));
                Some(SubSave {
                    id: t.id,
                    parent: s.parent,
                    name: s.spec.name.clone(),
                    base: s.spec.id.clone(),
                    pet: s.pet,
                    position: t.pos,
                    rotation: t.game_rot,
                    aim: t.aim,
                    target: crate::coop_game::target_code(t.target),
                    damage: t.damage,
                    cash_earned: t.cash_earned,
                    pops: t.pops,
                    cooldowns,
                    frames_left: s.frames_left,
                    age: s.age,
                    rounds_left: s.rounds_left,
                    path_index: s.path_index,
                    z: s.z,
                    born: s.born,
                    orbit_turns: s.orbit_turns,
                    orbit_dir: s.orbit_dir,
                    power: s.power,
                    back: s.back,
                })
            })
            .collect(),
        // P-SAVENOBLOONS (VERIFIED-DECOMP 58.2 CreateMapSaveData @0x1807b1170): bloons go in the save
        // only when GameModel.subGameType (+0x8c) is 4, 10, 11, 12 or 13 (boss events) and the
        // bloon's BloonModel.isSaved (+0x9a). Recordings save_apop_* (Hard Apopalypse, 20 to 323
        // bloons on screen at the save): `# save_clock ... bloons 0`, and none after Continue.
        // RRBTD6_NO_SAVENOBLOONS: every bloon on screen.
        bloons: g
            .bloons
            .iter()
            .filter(|_| g.boss_game.is_some() || std::env::var_os("RRBTD6_NO_SAVENOBLOONS").is_some())
            .filter_map(|b| {
                Some(BloonSave { model: g.bloon_name(b.kind)?.to_owned(), path: b.path, dist: b.dist, hp: b.hp, decamo: b.decamo, camo_mut: b.camo_mut, grow_t: b.grow_t, grow_ceiling: b.grow_ceiling })
            })
            .collect(),
    }
}

/// MapSaveLoader.LoadMapSaveData into a match freshly built from the save's map, mode and hero.
/// Towers are created with their saved tiers (CreateTower with the tiered model: here placed and
/// upgraded, the cash put back after), then Tower.SetSaveData's fields. Err: a tower that can't
/// be rebuilt.
/// The largest object id a save may hold. Real ids count up from 1 per tower and projectile, so
/// a save past this is damaged; refusing it keeps id arithmetic (`id + 1`) from overflowing.
const MAX_SAVED_ID: u64 = 1 << 53;

pub fn restore(g: &mut Game, s: &Save) -> Result<(), String> {
    if s.next_id > MAX_SAVED_ID || s.towers.iter().map(|t| t.id).chain(s.subs.iter().map(|t| t.id)).any(|id| id > MAX_SAVED_ID) {
        return Err("an object id is out of range".into());
    }
    g.freeplay_seed = s.freeplay_seed;
    g.cash = 1e12;
    // The removeables bought before (their areas free for the towers on them).
    for &i in &s.removeables_sold {
        if !g.sell_removeable(i) {
            return Err(format!("removeable {i} can't be removed again"));
        }
    }
    for t in &s.towers {
        let def = g.tower_defs.iter().position(|(id, _)| *id == t.kind).ok_or_else(|| format!("unknown tower {}", t.kind))?;
        // P-SAVELOADDIRECT: the load makes each tower at its saved spot and tiered model in one go
        // (MapSaveLoader -> CreateTower with the tiered model, no placement test and no upgrade
        // purchases), as SimRecorder's CreateTowerAt (compare_recording's place_tower). Recordings
        // save_farm_*: three farms 22.6 apart (CreateTowerAt, no overlap test) all back after the
        // game's Continue; place() refused the second ("can't be placed again"); save_beast_*:
        // BeastHandler-200 "can't reach tiers" through upgrade(). RRBTD6_NO_SAVELOADDIRECT: place +
        // upgrade as before.
        let direct = std::env::var_os("RRBTD6_NO_SAVELOADDIRECT").is_none();
        let placed = if direct { g.place_at(def, t.position, false) } else { g.place(def, t.position) };
        if !placed {
            return Err(format!("{} can't be placed again", t.kind));
        }
        let i = g.towers.iter().rposition(|x| x.sub.is_none()).ok_or("no tower")?;
        if direct && g.hero_def(def).is_none() {
            g.towers[i].tiers = t.tiers;
            g.logic_tower_placed(i);
        }
        // A hero: its level through the level-up path (Game::add_hero_xp with exactly the XP the
        // levels cost; the level-ups' unlocks, abilities and pets as in play), then its XP.
        if let Some(h) = g.hero_def(def).cloned() {
            let need: f32 = h.levels.iter().filter(|l| l.level > g.towers[i].tiers[0] && l.level <= t.tiers[0]).map(|l| l.xp).sum();
            if need > 0.0 {
                let rate = g.towers[i].mod_xp_rate;
                g.towers[i].mod_xp_rate = 0.0;
                g.towers[i].xp = need;
                g.add_hero_xp(i, 1.0);
                g.towers[i].mod_xp_rate = rate;
            }
            if g.towers[i].tiers[0] != t.tiers[0] {
                return Err(format!("{} can't reach level {}", t.kind, t.tiers[0]));
            }
        }
        // (Lower tiers first, then the crosspath, as BTD6's tier order.)
        for path in 0..3 {
            while g.towers[i].tiers[path] < t.tiers[path] {
                if !g.upgrade(i, path) {
                    return Err(format!("{} can't reach tiers {:?}", t.kind, t.tiers));
                }
            }
        }
        let x = &mut g.towers[i];
        x.id = t.id;
        x.invested = t.worth;
        x.damage = t.damage;
        x.cash_earned = t.cash_earned;
        x.pops = t.pops;
        x.lives_gained = t.lives_gained;
        x.xp = t.hero_xp;
        if let Some(m) = crate::coop_game::target_from_code(t.target) {
            x.target = m;
        }
        for (name, cd) in &t.cooldowns {
            x.ability_cd.insert(name.clone(), *cd);
        }
        x.bank = t.bank;
        x.point = t.point;
        x.camo_prio = t.camo_prio;
        x.flip = t.left_hand;
        if let Some(m) = crate::coop_game::target_from_code(t.left_target) {
            x.left_target = m;
        }
        x.submerged = t.submerged;
        x.timed_muts = t.mutators.clone();
        if let Some(p) = t.patrol {
            x.patrol = p;
            x.patrol_set = true;
        }
        x.hover_deploy = t.hover_deploy;
        x.regrow_link = t.regrow_link;
        x.tech_manual = t.tech_manual;
        x.tech_spawn = t.tech_spawn;
        // P-SAVEROTATION. RRBTD6_NO_SAVEROTATION: the new tower's own.
        if std::env::var_os("RRBTD6_NO_SAVEROTATION").is_none() {
            x.game_rot = t.rotation;
            x.aim = t.aim;
        }
        if x.focus != t.focus {
            g.toggle_stance(i);
        }
        // RRBTD6_NO_SAVEHOVER: the hover starts again from the tower's spot.
        if let Some((p, heading, speed, cd)) = t.hover
            && std::env::var_os("RRBTD6_NO_SAVEHOVER").is_none()
        {
            g.restore_hover(i, p, heading, speed, cd);
        }
        g.fusion_set(i, t.fused.clone());
    }
    // P-SAVESUBS: the sub-towers again under their parents (LoadMapSaveData makes each saved tower
    // with a parentTowerId as a sub-tower of it). RRBTD6_NO_SAVESUBS: none (the parents make new ones).
    if std::env::var_os("RRBTD6_NO_SAVESUBS").is_none() {
        for u in &s.subs {
            let Some(pi) = g.towers.iter().position(|x| x.id == u.parent) else {
                eprintln!("saved game: sub-tower {} ({}): no parent {}", u.id, u.name, u.parent);
                continue;
            };
            let Some(spec) = g.sub_spec_for(pi, &u.name, &u.base) else {
                eprintln!("saved game: sub-tower {} ({}): not in its parent's tier", u.id, u.name);
                continue;
            };
            let id0 = g.next_id;
            g.spawn_sub(spec, u.position, u.parent, u.pet);
            let Some(i) = g.towers.iter().position(|x| x.id == id0) else { continue };
            let x = &mut g.towers[i];
            x.id = u.id;
            x.game_rot = u.rotation;
            x.aim = u.aim;
            if let Some(m) = crate::coop_game::target_from_code(u.target) {
                x.target = m;
            }
            x.damage = u.damage;
            x.cash_earned = u.cash_earned;
            x.pops = u.pops;
            for (name, cd) in &u.cooldowns {
                x.ability_cd.insert(name.clone(), *cd);
            }
            if let Some(sb) = x.sub.as_mut() {
                sb.frames_left = u.frames_left;
                sb.age = u.age;
                sb.rounds_left = u.rounds_left;
                sb.path_index = u.path_index;
                sb.z = u.z;
                sb.born = u.born;
                sb.orbit_turns = u.orbit_turns;
                sb.orbit_dir = u.orbit_dir;
                sb.power = u.power;
                sb.back = u.back;
            }
        }
    }
    g.next_id = g.next_id.max(s.towers.iter().map(|t| t.id + 1).chain(s.subs.iter().map(|t| t.id + 1)).max().unwrap_or(0));
    // RRBTD6_NO_SAVESYNCID: past the towers' ids only.
    if std::env::var_os("RRBTD6_NO_SAVESYNCID").is_none() {
        g.next_id = g.next_id.max(s.next_id);
    }
    // Bloon.SetSaveData: each bloon on its path at its distance, with its health.
    for b in &s.bloons {
        let kind = g.bloon_kind(&b.model).ok_or_else(|| format!("unknown bloon {}", b.model))?;
        g.spawn_on_unheld(kind, b.dist, b.path);
        let x = g.bloons.last_mut().ok_or("no bloon")?;
        x.hp = b.hp;
        x.decamo = b.decamo;
        x.camo_mut = b.camo_mut;
        x.grow_t = b.grow_t;
        x.grow_ceiling = b.grow_ceiling;
    }
    // Spawner.SetRound, SetHealth, SetShieldIgnoreMax, SetCash, loans.
    g.round = s.round;
    g.lives = s.health;
    g.last_set_health = s.health;
    g.shield = s.shield;
    g.cash = s.cash;
    g.debt = s.debt;
    g.freeplay = s.freeplay;
    g.round_active = false;
    g.block_auto = true;
    g.xp_account = 0.0;
    g.xp_towers.clear();
    Ok(())
}

/// RRBTD6_SAVEDUMP=<file>: appends `{"event": .., "state": snapshot}` (one JSON line) for a
/// written save, a loaded one, and the Defeat screen's Continue, to compare with recordings.
pub fn dump(g: &Game, event: &str) {
    let Some(path) = std::env::var_os("RRBTD6_SAVEDUMP") else { return };
    let line = serde_json::json!({"event": event, "sim_elapsed": g.sim_elapsed, "state": snapshot(g, "", &g.mode_name, None, "")});
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

pub fn dir(root: &Path) -> PathBuf {
    root.join("saved-games")
}
fn file(root: &Path, map: &str) -> PathBuf {
    let safe: String = map.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
    dir(root).join(format!("{safe}.json"))
}
/// Writes atomically under the RustTD6 profile folder (save_file::write: a temporary file flushed to
/// the disk, then renamed over the old save), so a crash or a full disk mid-save leaves the previous
/// save as it was.
#[cfg(test)]
pub fn write(root: &Path, save: &Save) -> std::io::Result<()> {
    write_as(root, &save.map, save)
}
/// `write` into the slot `key` (a map's, or `CUSTOM_KEY`).
pub fn write_as(root: &Path, key: &str, save: &Save) -> std::io::Result<()> {
    crate::save_file::write_json(&file(root, key), save)?;
    set_summary(key, Some(summary_of(save)));
    Ok(())
}
/// The save markers' view of each map's save (as account_preview's imported savedGames
/// entries: map, round, mapDifficulty, modeName), read once and kept up to date by write/remove.
static SUMMARIES: std::sync::Mutex<Option<std::collections::HashMap<String, Option<serde_json::Value>>>> = std::sync::Mutex::new(None);
fn summary_of(s: &Save) -> serde_json::Value {
    serde_json::json!({"map": s.map, "round": s.round, "mapDifficulty": s.map_difficulty, "modeName": s.mode_name, "own": true})
}
/// A save that can't be read still has a summary (marked "unreadable", with what can be made out of
/// it), so its Continue button shows and the player hears why it can't be continued.
pub fn summary(root: &Path, map: &str) -> Option<serde_json::Value> {
    let mut cache = SUMMARIES.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(Default::default).entry(map.to_owned()).or_insert_with(|| match open(root, map) {
        Ok(save) => save.map(|s| summary_of(&s)),
        Err(_) => Some(unreadable_summary(root, map)),
    }).clone()
}
fn unreadable_summary(root: &Path, map: &str) -> serde_json::Value {
    let v: serde_json::Value = std::fs::read(file(root, map)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    serde_json::json!({"map": v["map"].as_str().unwrap_or(map), "round": v["round"].as_u64().unwrap_or(0),
        "mapDifficulty": v["map_difficulty"].as_str().unwrap_or(""), "modeName": v["mode_name"].as_str().unwrap_or(""),
        "own": true, "unreadable": true})
}
fn set_summary(map: &str, v: Option<serde_json::Value>) {
    let mut cache = SUMMARIES.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(Default::default).insert(map.to_owned(), v);
}
/// The save in slot `map`: Ok(None) when there is none, Err when the file is there but can't be
/// used. An older format is converted (`upgrade`); nothing here panics on a bad file.
pub fn open(root: &Path, map: &str) -> Result<Option<Save>, Unreadable> {
    let Ok(bytes) = std::fs::read(file(root, map)) else { return Ok(None) };
    parse(&bytes).map(Some)
}
/// `open`, with an unreadable save counted as none.
#[cfg(test)]
pub fn load(root: &Path, map: &str) -> Option<Save> {
    open(root, map).ok().flatten()
}
/// A save file's bytes, converted to the current format.
pub fn parse(bytes: &[u8]) -> Result<Save, Unreadable> {
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| Unreadable::Damaged(e.to_string()))?;
    let value = upgrade(value)?;
    serde_json::from_value(value).map_err(|e| Unreadable::Damaged(e.to_string()))
}
/// Converts a save of any older format, one step at a time, to `FORMAT`. A save from a newer
/// RustTD6 is refused (`Unreadable::Newer`), never guessed at.
pub fn upgrade(mut value: serde_json::Value) -> Result<serde_json::Value, Unreadable> {
    let Some(object) = value.as_object_mut() else { return Err(Unreadable::Damaged("not a JSON object".into())) };
    let format = match object.get("format") {
        Some(f) => f.as_u64().and_then(|f| u32::try_from(f).ok()).ok_or_else(|| Unreadable::Damaged("format is not a number".into()))?,
        None => return Err(Unreadable::Damaged("no format".into())),
    };
    if format == 0 {
        return Err(Unreadable::Damaged("format 0".into()));
    }
    if format > FORMAT {
        return Err(Unreadable::Newer(format));
    }
    if format < 2 {
        // 1 -> 2: the old fingerprint hashed the build's version in with the game data, so it can't
        // be checked against this build's; it is dropped (the save loads, and restore still refuses
        // towers or bloons the game data doesn't have). The writing build isn't known.
        object.insert("fingerprint".into(), "".into());
        object.insert("version".into(), "".into());
    }
    object.insert("format".into(), FORMAT.into());
    Ok(value)
}
/// Whether the save was made with this game data and Monkey Knowledge (`fingerprint` now). A
/// converted format 1 save has no fingerprint left to compare, and counts as the same.
pub fn same_game(save: &Save, fingerprint: &str) -> bool {
    save.fingerprint.is_empty() || save.fingerprint == fingerprint
}
/// The Custom match's save (its slot holds only saves that carry a setup).
#[cfg(test)]
pub fn load_custom(root: &Path) -> Option<Save> {
    load(root, CUSTOM_KEY).filter(|s| s.custom.is_some())
}
/// `open` for the Custom match's slot; a save there without a setup counts as unreadable.
pub fn open_custom(root: &Path) -> Result<Option<Save>, Unreadable> {
    match open(root, CUSTOM_KEY)? {
        Some(s) if s.custom.is_none() => Err(Unreadable::Damaged("a Custom match save without its setup".into())),
        other => Ok(other),
    }
}
/// Moves an unreadable save out of its slot, to `<slot>.damaged.json` beside it (replacing an older
/// such copy), so a new game can start there without throwing away what the player had. Returns
/// the copy's file name.
pub fn set_aside(root: &Path, map: &str) -> Option<String> {
    let path = file(root, map);
    let kept = crate::save_file::damaged_copy(&path);
    let _ = std::fs::remove_file(&kept);
    let moved = std::fs::rename(&path, &kept).is_ok();
    set_summary(map, None);
    moved.then(|| kept.file_name().unwrap_or_default().to_string_lossy().into_owned())
}
/// Whether starting a new Custom match would replace a saved one (the overwrite popup).
pub fn custom_saved(root: &Path) -> bool {
    summary(root, CUSTOM_KEY).is_some()
}
/// Removes the save in slot `map` (lost, won, or a new game over it). One that can't be read is set
/// aside instead (`set_aside`), so a file this build couldn't read isn't thrown away.
pub fn remove(root: &Path, map: &str) {
    if open(root, map).is_err() {
        set_aside(root, map);
        return;
    }
    let _ = std::fs::remove_file(file(root, map));
    set_summary(map, None);
}

/// What must match for a save to load: the game data and the profile's Monkey Knowledge (the mods
/// are the player's choice, `mod_choice`; the RustTD6 version isn't part of it: a newer build loads
/// an older one's saves).
pub fn fingerprint(game_json: &str, knowledge: &[String]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(&(game_json.len() as u64).to_le_bytes());
    h.update(game_json.as_bytes());
    let mut k = knowledge.to_vec();
    k.sort();
    h.update(k.join(",").as_bytes());
    h.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{tests_support, TargetMode};

    fn fresh() -> Game {
        let mut g = tests_support::game();
        g.freeplay_seed = 424242;
        g
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn a_save_round_trips_and_the_match_plays_on() {
        let mut g = fresh();
        let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
        let a = tests_support::place_near(&mut g, dart, 180.0);
        let b = tests_support::place_near(&mut g, dart, 320.0);
        assert!(g.upgrade(a, 0) && g.upgrade(a, 0) && g.upgrade(a, 2));
        assert!(g.upgrade(b, 1));
        g.set_target(a, TargetMode::Strong);
        g.start_round();
        // Play until two rounds are won.
        let mut saved = None;
        for _ in 0..40000 {
            let before = g.round;
            g.step();
            if g.round != before && saves_now(&g) {
                saved = Some(snapshot(&g, "test", "Medium", None, "fp"));
                if g.round >= 2 {
                    break;
                }
                g.start_round();
            }
        }
        let s = saved.expect("a round was won");
        let s: Save = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        let mut c = fresh();
        restore(&mut c, &s).unwrap();
        // Every saved field round-trips.
        assert_eq!(snapshot(&c, "test", "Medium", None, "fp"), s);
        // (A won round's end with bloons on screen, nothing to restore in this test.)
        assert!(!c.round_active && c.block_auto, "the next round waits for the player");
        // The match plays on.
        let (round, popped) = (c.round, c.popped);
        c.start_round();
        for _ in 0..3000 {
            c.step();
        }
        assert!(c.popped > popped && (c.round > round || c.round_active));
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn a_hero_s_level_and_xp_are_restored() {
        let mut g = fresh();
        let quincy = g.tower_defs.iter().position(|(id, _)| id == "Quincy").unwrap();
        let q = tests_support::place_near(&mut g, quincy, 200.0);
        let first = g.towers[q].tiers[0];
        let h = g.hero_def(quincy).cloned().unwrap();
        let need: f32 = h.levels.iter().filter(|l| l.level > first && l.level <= 7).map(|l| l.xp).sum();
        g.add_hero_xp(q, need + 10.0);
        let (level, xp) = (g.towers[q].tiers[0], g.towers[q].xp);
        assert!(level >= 7, "level {level}");
        let s = snapshot(&g, "test", "Medium", Some("Quincy"), "fp");
        let mut c = fresh();
        restore(&mut c, &s).unwrap();
        let r = c.towers.iter().find(|t| t.sub.is_none() && c.hero_def(t.def).is_some()).unwrap();
        assert_eq!((r.tiers[0], r.xp), (level, xp));
        // The level-ups' abilities came with them.
        assert_eq!(snapshot(&c, "test", "Medium", Some("Quincy"), "fp").towers, s.towers);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn bloons_on_screen_are_restored() {
        let mut g = fresh();
        g.round = 30;
        g.start_round();
        for _ in 0..400 {
            g.step();
        }
        assert!(!g.bloons.is_empty());
        let s = snapshot(&g, "test", "Medium", None, "fp");
        let mut c = fresh();
        restore(&mut c, &s).unwrap();
        assert_eq!(snapshot(&c, "test", "Medium", None, "fp").bloons, s.bloons);
        for _ in 0..60 {
            c.step();
        }
    }

    #[test]
    fn mod_choice_offers_the_save_s_mods_when_installed_or_downloadable() {
        let setup = |m: &[&str]| ModSetup { mods: m.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let none = setup(&[]);
        let a = setup(&["a"]);
        // (A save from before the RustTD6 Utility mod went: its switches and ID are dropped.)
        let old: ModSetup = serde_json::from_value(serde_json::json!({"mods": ["a", "rusttd6-utility"], "switches": {"rusttd6-utility": {"infinite_cash": true}}, "settings": {}})).unwrap();
        assert_eq!(old.mods, vec!["a".to_string()]);
        assert_eq!(mod_choice(&old, &a, &["a".into()], &[]), ModChoice::Same);
        assert_eq!(mod_choice(&none, &none, &[], &[]), ModChoice::Same);
        // Mods to none, none to mods, different mods.
        assert_eq!(mod_choice(&none, &a, &["a".into()], &[]), ModChoice::Differ { missing: vec![], saved_available: true });
        assert_eq!(mod_choice(&a, &none, &["a".into()], &[]), ModChoice::Differ { missing: vec![], saved_available: true });
        assert_eq!(mod_choice(&setup(&["b"]), &a, &["a".into()], &["b".into()]), ModChoice::Differ { missing: vec!["b".into()], saved_available: true });
        assert_eq!(mod_choice(&setup(&["b", "c"]), &a, &["a".into()], &["b".into()]), ModChoice::Differ { missing: vec!["b".into(), "c".into()], saved_available: false });
        // Same mods, other settings.
        let mut a3 = a.clone();
        a3.settings = serde_json::json!({"a": {"x": 1}});
        assert!(matches!(mod_choice(&a3, &a, &["a".into()], &[]), ModChoice::Differ { .. }));
        let body = mod_choice_body(&none, &mod_choice(&none, &a, &[], &[]));
        assert!(body.starts_with("This game was created with these mods:\nNo mods") && body.contains("can break the game"));
        assert!(mod_choice_body(&setup(&["b"]), &ModChoice::Differ { missing: vec!["b".into()], saved_available: false }).contains("not in the mod catalogue"));
    }

    fn custom_setup() -> CustomSetup {
        CustomSetup {
            rules: rrbtd6_coop::Challenge { cash: 500, lives: 20, ..Default::default() },
            mode: "Medium".into(),
            map: "custommap:abcdefg".into(),
            mods: vec!["mod-a".into(), "mod-b".into()],
        }
    }

    #[test]
    fn a_custom_setup_round_trips_and_an_old_save_has_none() {
        let c = custom_setup();
        let back: CustomSetup = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        // (A save written before the Custom match: no setup, it stays a map's save.)
        let mut v = serde_json::json!({"custom": serde_json::to_value(&c).unwrap()});
        assert_eq!(serde_json::from_value::<Option<CustomSetup>>(v["custom"].take()).unwrap(), Some(c));
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn the_custom_match_has_one_slot_apart_from_the_map_saves() {
        let root = std::env::temp_dir().join(format!("rrbtd6-custom-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let g = fresh();
        assert!(!custom_saved(&root) && load_custom(&root).is_none());
        // A map's own save is no Custom save.
        let map_save = snapshot(&g, "MonkeyMeadow", "Medium", None, "fp");
        write(&root, &map_save).unwrap();
        assert!(!custom_saved(&root) && load_custom(&root).is_none());
        let mut first = snapshot(&g, "custommap:abcdefg", "Medium", None, "fp");
        first.custom = Some(custom_setup());
        write_as(&root, CUSTOM_KEY, &first).unwrap();
        assert!(custom_saved(&root), "a saved Custom match asks before a new one replaces it");
        assert_eq!(load_custom(&root), Some(first.clone()));
        // The map's save is untouched, and the Custom setup comes back whole.
        assert_eq!(load(&root, "MonkeyMeadow"), Some(map_save));
        assert_eq!(load_custom(&root).unwrap().custom, Some(custom_setup()));
        // Overwrite: the new match takes the one slot.
        let mut second = snapshot(&g, "MonkeyMeadow", "Medium", None, "fp");
        second.round = first.round + 3;
        second.custom = Some(CustomSetup { map: "MonkeyMeadow".into(), mods: Vec::new(), ..custom_setup() });
        write_as(&root, CUSTOM_KEY, &second).unwrap();
        assert_eq!(load_custom(&root), Some(second));
        assert_eq!(summary(&root, CUSTOM_KEY).unwrap()["round"], first.round + 3);
        // Losing or winning removes it, never the map's save.
        remove(&root, CUSTOM_KEY);
        assert!(!custom_saved(&root) && load_custom(&root).is_none() && load(&root, "MonkeyMeadow").is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A save as RustTD6 0.873 wrote it (format 1: the build's version hashed into the fingerprint,
    /// no `version`), with a tower, a bloon on screen and a mod setup.
    const FORMAT_1_SAVE: &str = r#"{"format":1,"fingerprint":"5f1c0b7e4a9d2c3b8e6f0a1d2c3b4a5f6e7d8c9b0a1f2e3d4c5b6a7980f1e2d3","map":"MonkeyMeadow","mode":"Medium","map_difficulty":"Medium","mode_name":"Standard","hero":"Quincy","mods":{"mods":["mod-a"],"switches":{},"settings":{}},"mod_history":[[0,{"mods":["mod-a"],"switches":{},"settings":{}}]],"custom":null,"round":12,"health":150.0,"shield":0.0,"cash":845.5,"debt":0.0,"freeplay":false,"freeplay_seed":0,"towers":[{"id":3,"kind":"DartMonkey","position":[120.0,88.5],"tiers":[2,0,3],"target":0,"worth":615.0,"damage":420,"cash_earned":0.0,"pops":420,"lives_gained":0.0,"hero_xp":0.0,"cooldowns":[["Ability",4.5]],"bank":0.0,"point":null,"camo_prio":false,"left_hand":false,"left_target":0,"submerged":false,"focus":false,"mutators":[],"patrol":null,"hover_deploy":null,"regrow_link":null,"tech_manual":false,"tech_spawn":null}],"removeables_sold":[1],"bloons":[{"model":"Red","path":0,"dist":35.5,"hp":1,"decamo":false,"camo_mut":false,"grow_t":0,"grow_ceiling":0}]}"#;

    /// An early format 1 save, from before mods, Custom matches, sold removeables and bloons on
    /// screen were kept.
    const EARLY_FORMAT_1_SAVE: &str = r#"{"format":1,"fingerprint":"abc","map":"Logs","mode":"Easy","map_difficulty":"Easy","mode_name":"Standard","hero":null,"round":3,"health":200.0,"shield":0.0,"cash":120.0,"debt":0.0,"freeplay":false,"freeplay_seed":0,"towers":[]}"#;

    /// A save without game data: what `snapshot` makes, filled in by hand.
    fn plain_save(map: &str) -> Save {
        let mut s = parse(EARLY_FORMAT_1_SAVE.as_bytes()).unwrap();
        s.map = map.into();
        s.version = env!("RRBTD6_VERSION").into();
        s.fingerprint = "fp".into();
        s
    }

    fn slot_bytes(root: &Path, key: &str) -> Option<Vec<u8>> {
        std::fs::read(file(root, key)).ok()
    }

    #[test]
    fn a_format_1_save_is_converted_and_keeps_everything() {
        let s = parse(FORMAT_1_SAVE.as_bytes()).expect("an older save loads");
        assert_eq!((s.format, s.version.as_str(), s.fingerprint.as_str()), (FORMAT, "", ""));
        assert!(same_game(&s, &fingerprint("{}", &[])), "an older build's save isn't refused for its version");
        assert_eq!((s.map.as_str(), s.mode.as_str(), s.hero.as_deref(), s.round), ("MonkeyMeadow", "Medium", Some("Quincy"), 12));
        assert_eq!((s.health, s.cash), (150.0, 845.5));
        assert_eq!(s.mods.mods, vec!["mod-a".to_owned()]);
        let t = &s.towers[0];
        assert_eq!((t.kind.as_str(), t.tiers, t.position, t.worth), ("DartMonkey", [2, 0, 3], [120.0, 88.5], 615.0));
        assert_eq!(t.cooldowns, vec![("Ability".to_owned(), 4.5)]);
        assert_eq!((s.removeables_sold.clone(), s.bloons[0].model.as_str()), (vec![1], "Red"));
        // Written back, it is a current save.
        let again = parse(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(again, s);
        let early = parse(EARLY_FORMAT_1_SAVE.as_bytes()).expect("the earliest saves load too");
        assert!(early.mods.mods.is_empty() && early.custom.is_none() && early.bloons.is_empty() && early.removeables_sold.is_empty());
    }

    #[test]
    fn the_fingerprint_is_the_game_data_and_knowledge_only() {
        let a = fingerprint("{\"towers\":1}", &["b".into(), "a".into()]);
        assert_eq!(a, fingerprint("{\"towers\":1}", &["a".into(), "b".into()]));
        assert_ne!(a, fingerprint("{\"towers\":2}", &["a".into(), "b".into()]));
        assert_ne!(a, fingerprint("{\"towers\":1}", &["a".into()]));
        let mut s = plain_save("x");
        s.fingerprint = a.clone();
        assert!(same_game(&s, &a) && !same_game(&s, "other"));
    }

    #[test]
    fn saves_that_cant_be_read_are_errors_never_panics() {
        for bytes in crate::save_file::tests::DAMAGE {
            assert!(matches!(parse(bytes), Err(Unreadable::Damaged(_))), "{bytes:?}");
        }
        for bad in ["[]", "1", "{}", r#"{"format":"two"}"#, r#"{"format":0}"#, r#"{"format":-1}"#, r#"{"format":1}"#,
            r#"{"format":2,"map":"x"}"#] {
            assert!(matches!(parse(bad.as_bytes()), Err(Unreadable::Damaged(_))), "{bad}");
        }
        let newer = FORMAT_1_SAVE.replace("\"format\":1", "\"format\":99");
        assert_eq!(parse(newer.as_bytes()), Err(Unreadable::Newer(99)));
        assert!(Unreadable::Newer(99).to_string().contains("newer RustTD6"));
    }

    #[test]
    fn an_unreadable_save_shows_and_starting_fresh_keeps_a_copy() {
        let root = crate::save_file::tests::folder("unreadable-save");
        let key = "UnreadableMap";
        assert_eq!(open(&root, key), Ok(None), "no save yet");
        std::fs::create_dir_all(dir(&root)).unwrap();
        let newer = FORMAT_1_SAVE.replace("\"format\":1", "\"format\":7");
        std::fs::write(file(&root, key), &newer).unwrap();
        assert_eq!(open(&root, key), Err(Unreadable::Newer(7)));
        // Its Continue shows, with what can be made out of it, so the player is told.
        let shown = summary(&root, key).expect("an unreadable save still shows");
        assert_eq!((shown["unreadable"].as_bool(), shown["round"].as_u64(), shown["modeName"].as_str()), (Some(true), Some(12), Some("Standard")));
        // Start Fresh: the slot is empty and the file is kept beside it, as it was.
        assert_eq!(set_aside(&root, key).as_deref(), Some("UnreadableMap.damaged.json"));
        assert_eq!(open(&root, key), Ok(None));
        assert!(summary(&root, key).is_none());
        assert_eq!(std::fs::read_to_string(dir(&root).join("UnreadableMap.damaged.json")).unwrap(), newer);
        // A new game over an unreadable save (remove) sets it aside too, never deletes it.
        std::fs::write(file(&root, key), b"{\"format\":1,\"map\":").unwrap();
        remove(&root, key);
        assert_eq!(open(&root, key), Ok(None));
        assert_eq!(std::fs::read(dir(&root).join("UnreadableMap.damaged.json")).unwrap(), b"{\"format\":1,\"map\":");
        // Garbage that isn't JSON still shows, with nothing made out of it.
        std::fs::write(file(&root, key), b"\xff\xfe").unwrap();
        SUMMARIES.lock().unwrap().as_mut().unwrap().remove(key); // (as at the next start)
        let shown = summary(&root, key).unwrap();
        assert_eq!((shown["unreadable"].as_bool(), shown["round"].as_u64()), (Some(true), Some(0)));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_custom_slot_save_without_its_setup_is_unreadable() {
        let root = crate::save_file::tests::folder("custom-slot");
        assert_eq!(open_custom(&root), Ok(None));
        let s = plain_save("Logs");
        write_as(&root, CUSTOM_KEY, &s).unwrap();
        assert!(matches!(open_custom(&root), Err(Unreadable::Damaged(_))));
        let mut with = s.clone();
        with.custom = Some(custom_setup());
        write_as(&root, CUSTOM_KEY, &with).unwrap();
        assert_eq!(open_custom(&root), Ok(Some(with)));
        remove(&root, CUSTOM_KEY);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_save_that_fails_midway_leaves_the_previous_one() {
        let root = crate::save_file::tests::folder("save-fails");
        let key = "SaveFailsMap";
        let first = plain_save(key);
        write_as(&root, key, &first).unwrap();
        assert_eq!(open(&root, key), Ok(Some(first.clone())));
        assert_eq!(first.format, FORMAT);
        let before = slot_bytes(&root, key).unwrap();
        // The temporary file's name is taken (as when the disk is full or the game is killed while
        // writing it): the new save fails, and the old one is still there, whole.
        let mut tmp = file(&root, key).into_os_string();
        tmp.push(".tmp");
        std::fs::create_dir(&tmp).unwrap();
        let mut second = first.clone();
        second.round += 5;
        assert!(write_as(&root, key, &second).is_err());
        assert_eq!(slot_bytes(&root, key).unwrap(), before);
        assert_eq!(open(&root, key), Ok(Some(first)));
        std::fs::remove_dir(&tmp).unwrap();
        write_as(&root, key, &second).unwrap();
        assert_eq!(open(&root, key), Ok(Some(second)));
        assert_eq!(std::fs::read_dir(dir(&root)).unwrap().count(), 1, "no temporary file left");
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_leaves_the_previous_save() {
        // /dev/full takes nothing: writing a save into it fails like a full disk.
        let Ok(full) = std::fs::OpenOptions::new().write(true).open("/dev/full") else { return };
        drop(full);
        let root = crate::save_file::tests::folder("save-full");
        let key = "FullDiskMap";
        let first = plain_save(key);
        write_as(&root, key, &first).unwrap();
        let before = slot_bytes(&root, key).unwrap();
        let mut tmp = file(&root, key).into_os_string();
        tmp.push(".tmp");
        std::os::unix::fs::symlink("/dev/full", &tmp).unwrap();
        let mut second = first.clone();
        second.round += 1;
        assert!(write_as(&root, key, &second).is_err());
        assert_eq!(slot_bytes(&root, key).unwrap(), before);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn files_are_written_atomically_and_removed() {
        let root = std::env::temp_dir().join(format!("rrbtd6-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let g = fresh();
        let s = snapshot(&g, "MonkeyMeadow", "CHIMPS", Some("Quincy"), "fp");
        assert_eq!((s.map_difficulty.as_str(), s.mode_name.as_str()), ("Hard", "Clicks"));
        write(&root, &s).unwrap();
        assert_eq!(std::fs::read_dir(dir(&root)).unwrap().count(), 1, "no temporary file left");
        assert_eq!(load(&root, "MonkeyMeadow"), Some(s));
        remove(&root, "MonkeyMeadow");
        assert_eq!(load(&root, "MonkeyMeadow"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

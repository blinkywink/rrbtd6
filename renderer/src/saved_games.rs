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

pub const FORMAT: u32 = 1;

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
    /// The build and game data the save was made with (`fingerprint`); another is refused.
    pub fingerprint: String,
    /// Map directory key (mapName), the game.json mode, and BTD6's mapDifficulty / modeName.
    pub map: String,
    pub mode: String,
    pub map_difficulty: String,
    pub mode_name: String,
    pub hero: Option<String>,
    /// The mod setup as saved (MapSaveDataModel.mods): the enabled mods (empty: no mods), the
    /// RustTD6 Utility switches and the mods' settings.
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

/// settings.json's mod keys: "mods" (enabled ids, in order), "mod_switches", "mod_settings".
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ModSetup {
    pub mods: Vec<String>,
    #[serde(default)]
    pub switches: serde_json::Value,
    #[serde(default)]
    pub settings: serde_json::Value,
}
impl ModSetup {
    pub fn of(settings: &serde_json::Value) -> Self {
        Self {
            mods: settings["mods"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            switches: settings["mod_switches"].clone(),
            settings: settings["mod_settings"].clone(),
        }
    }
    /// The same setup (a missing or empty object counts as none).
    pub fn same(&self, o: &Self) -> bool {
        let empty = |v: &serde_json::Value| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()) || v.as_array().is_some_and(|a| a.is_empty());
        let eq = |a: &serde_json::Value, b: &serde_json::Value| a == b || (empty(a) && empty(b));
        self.mods == o.mods && eq(&self.switches, &o.switches) && eq(&self.settings, &o.settings)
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
    if let ModChoice::Differ { missing, saved_available } = choice {
        if !missing.is_empty() {
            body += &if *saved_available {
                format!("\n\nNot installed, will be downloaded: {}", missing.join(", "))
            } else {
                format!("\n\nNot installed and not in the mod catalogue: {}", missing.join(", "))
            };
        }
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
pub fn saves_now_as(g: &Game, custom: bool) -> bool {
    !g.sandbox && !g.game_over && g.lives > 0.0 && !(g.won && !g.freeplay) && g.match_result.is_none() && (custom || g.challenge.is_none())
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
            }
        })
        .collect();
    Save {
        format: FORMAT,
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
        bloons: g
            .bloons
            .iter()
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
pub fn restore(g: &mut Game, s: &Save) -> Result<(), String> {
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
        if !g.place(def, t.position) {
            return Err(format!("{} can't be placed again", t.kind));
        }
        let i = g.towers.iter().rposition(|x| x.sub.is_none()).ok_or("no tower")?;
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
        if x.focus != t.focus {
            g.toggle_stance(i);
        }
    }
    g.next_id = g.next_id.max(s.towers.iter().map(|t| t.id + 1).max().unwrap_or(0));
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
/// Writes atomically (a temporary file, then a rename) under the RustTD6 profile folder.
#[cfg(test)]
pub fn write(root: &Path, save: &Save) -> std::io::Result<()> {
    write_as(root, &save.map, save)
}
/// `write` into the slot `key` (a map's, or `CUSTOM_KEY`).
pub fn write_as(root: &Path, key: &str, save: &Save) -> std::io::Result<()> {
    std::fs::create_dir_all(dir(root))?;
    let path = file(root, key);
    let tmp = path.with_extension("tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec(save)?)?;
        f.sync_all()?;
    }
    std::fs::rename(tmp, path)?;
    set_summary(key, Some(summary_of(save)));
    Ok(())
}
/// The save markers' view of each map's save (as account_preview's imported savedGames
/// entries: map, round, mapDifficulty, modeName), read once and kept up to date by write/remove.
static SUMMARIES: std::sync::Mutex<Option<std::collections::HashMap<String, Option<serde_json::Value>>>> = std::sync::Mutex::new(None);
fn summary_of(s: &Save) -> serde_json::Value {
    serde_json::json!({"map": s.map, "round": s.round, "mapDifficulty": s.map_difficulty, "modeName": s.mode_name, "own": true})
}
pub fn summary(root: &Path, map: &str) -> Option<serde_json::Value> {
    let mut cache = SUMMARIES.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(Default::default).entry(map.to_owned()).or_insert_with(|| load(root, map).map(|s| summary_of(&s))).clone()
}
fn set_summary(map: &str, v: Option<serde_json::Value>) {
    let mut cache = SUMMARIES.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(Default::default).insert(map.to_owned(), v);
}
pub fn load(root: &Path, map: &str) -> Option<Save> {
    let s: Save = serde_json::from_slice(&std::fs::read(file(root, map)).ok()?).ok()?;
    (s.format == FORMAT).then_some(s)
}
/// The Custom match's save (its slot holds only saves that carry a setup).
pub fn load_custom(root: &Path) -> Option<Save> {
    load(root, CUSTOM_KEY).filter(|s| s.custom.is_some())
}
/// Whether starting a new Custom match would replace a saved one (the overwrite popup).
pub fn custom_saved(root: &Path) -> bool {
    summary(root, CUSTOM_KEY).is_some()
}
pub fn remove(root: &Path, map: &str) {
    let _ = std::fs::remove_file(file(root, map));
    set_summary(map, None);
}

/// What must match for a save to load: the build, the game data and the profile's Monkey
/// Knowledge (the mods are the player's choice, `mod_choice`).
pub fn fingerprint(version: &str, game_json: &str, knowledge: &[String]) -> String {
    let mut h = blake3::Hasher::new();
    for part in [version.as_bytes(), game_json.as_bytes()] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part);
    }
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
        // (A missing and an empty switches object are both "none".)
        let mut a2 = a.clone();
        a2.switches = serde_json::json!({});
        assert_eq!(mod_choice(&a, &a2, &["a".into()], &[]), ModChoice::Same);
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

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn files_are_written_atomically_and_removed() {
        let root = std::env::temp_dir().join(format!("rrbtd6-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let g = fresh();
        let s = snapshot(&g, "MonkeyMeadow", "CHIMPS", Some("Quincy"), "fp");
        assert_eq!((s.map_difficulty.as_str(), s.mode_name.as_str()), ("Hard", "Clicks"));
        write(&root, &s).unwrap();
        assert!(!file(&root, "MonkeyMeadow").with_extension("tmp").exists());
        assert_eq!(load(&root, "MonkeyMeadow"), Some(s));
        remove(&root, "MonkeyMeadow");
        assert_eq!(load(&root, "MonkeyMeadow"), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}

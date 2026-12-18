//! A co-op Custom match's rules (rrbtd6_coop::Challenge: the Challenge Editor's
//! DailyChallengeModel fields), applied as the game applies a challenge:
//! - DailyChallengeModel.PreApplyDC (@0x1810a1250): startRules.cash is the starting cash's "set"
//!   (CalcStartingCash takes the last set: the mode's base cash is replaced, Knowledge's and the
//!   mode's additions and multipliers still apply).
//! - ApplyDCToGameModel (@0x18109aa00), on the model the mode (and Knowledge) made: bloon
//!   modifiers, towers' counts and blocked tiers, start rules, ability cooldowns, removables.
//!
//! VERIFIED-DISASM per the notes in research (challenge rules, 2026-11-30); HYPOTHESIS where said.

use super::*;
use rrbtd6_coop::{Challenge, REMOVABLE_DISABLED};

/// A percent slider as the model's float (the editor stores multiplier x 100).
fn mult(p: u32) -> f32 {
    p as f32 / 100.0
}

/// Before the game is built: the map's removables, the towers' ability cooldowns and the mode's
/// start rules.
pub(super) fn apply_data(d: &mut GameData, c: &Challenge) {
    // removeableCostMultiplier, applied always: the slider's top is "Disabled" (999999999).
    if let Some(logic) = d.map.logic.as_mut() {
        for r in &mut logic.removeables {
            r.cost = if c.removable_cost >= REMOVABLE_DISABLED { 999_999_999 } else { (r.cost as f32 * mult(c.removable_cost)) as i32 };
        }
    }
    // abilityCooldownReductionMultiplier, applied always: x every tower ability's cooldown
    // (cooldownFrames = (int)(cooldown x 60) where the clone reads cooldown x FPS).
    let m = mult(c.ability_cooldown);
    if m != 1.0 {
        for tt in d.tower_tiers.values_mut() {
            for tier in tt.tiers.values_mut() {
                for a in &mut std::sync::Arc::make_mut(tier).abilities {
                    a.cooldown *= m;
                }
            }
            if let Some(p) = tt.paragon.as_mut() {
                for a in &mut p.tier.abilities {
                    a.cooldown *= m;
                }
            }
            tt.packed = Default::default();
        }
    }
}

/// The mode's start values the rules replace: cash (the "set"), lives, max lives, start and end
/// round (1-based, as the mode's), selling.
pub(super) fn apply_mode(mode: &mut crate::data::Mode, c: &Challenge) -> Option<f64> {
    if c.cash >= 0 {
        mode.cash = c.cash as f64;
    }
    if c.lives > 0 {
        mode.lives = c.lives as f64;
    }
    let max = (c.max_lives > 0).then_some(c.max_lives as f64);
    // (Either set: the starting lives are at most the max.)
    if let Some(m) = max {
        mode.lives = mode.lives.min(m);
    }
    if c.start_round >= 0 {
        mode.start_round = c.start_round.max(1) as usize;
    }
    if c.end_round >= 0 {
        mode.end_round = (c.end_round as usize).max(mode.start_round);
    }
    if c.disable_selling {
        mode.no_sell = true;
    }
    // roundSets: PreApplyDC (@0x1810a1250, inside the startRules branch) adds one
    // RoundSetModModel per name to the challenge's mods; each sets the round set, so the last
    // one stands (HYPOTHESIS: GameModel.SetRoundSet itself isn't decompiled).
    if let Some(n) = c.round_sets.last() {
        mode.round_set = Some(n.clone());
    }
    max
}

/// The bloon modifiers, each only when not 1 (and above 0), on every bloon model, after the
/// mode's own (Double HP MOABs etc.): speed, regrow rate, MOAB speed, then health.
pub(super) fn apply_bloons(bloons: &mut HashMap<String, crate::data::BloonDef>, c: &Challenge) {
    let tagged = |b: &crate::data::BloonDef, t: &str| b.tags.iter().any(|x| x == t);
    let on = |p: u32| p != 100 && p > 0;
    for b in bloons.values_mut() {
        if on(c.bloon_speed) && !b.is_moab && !b.is_boss && !tagged(b, "Rock") && !tagged(b, "LychSoul") && !tagged(b, "Boss") {
            b.speed *= mult(c.bloon_speed);
            if b.speed <= 0.0 {
                b.speed = 1.0;
            }
        }
        // (GrowModel.rate is divided by the multiplier.)
        if on(c.regrow_rate) {
            if let Some(g) = b.grow.as_mut() {
                g.rate /= mult(c.regrow_rate);
                if g.rate <= 0.0 {
                    g.rate = 1.0;
                }
            }
        }
        if on(c.moab_speed) && b.is_moab && !b.is_boss && !tagged(b, "LychSoul") {
            b.speed *= mult(c.moab_speed);
            if b.speed <= 0.0 {
                b.speed = 1.0;
            }
        }
        // healthMultipliers.bloons: Math.Floor, at least 1; not MOABs, Leads or fixed health.
        if on(c.bloon_health) && !b.is_moab && !tagged(b, "Moabs") && !tagged(b, "Lead") && b.max_health > 1 && !b.is_fixed_max_health {
            b.max_health = ((b.max_health as f64 * mult(c.bloon_health) as f64).floor() as i32).max(1);
        }
        // healthMultipliers.moabs: truncated, at least 1.
        if on(c.moab_health) && b.is_moab && !b.is_boss && !b.is_fixed_max_health {
            b.max_health = ((b.max_health as f32 * mult(c.moab_health)) as i32).max(1);
        }
    }
}

/// allCamo / allRegen: the rounds' bloons renamed to their Regrow / Camo variant (base +
/// "Regrow" + "Fortified" + "Camo"); only the twelve bloon colours take them. A MOAB's children
/// become four of its converted first child. Freeplay groups aren't renamed.
pub(super) fn apply_variants(d: &mut GameData, c: &Challenge) {
    if !c.all_camo && !c.all_regen {
        return;
    }
    const COLOURS: [&str; 12] = ["Red", "Blue", "Green", "Yellow", "Pink", "Black", "White", "Purple", "Zebra", "Lead", "Rainbow", "Ceramic"];
    let convert = |id: &str, bloons: &HashMap<String, crate::data::BloonDef>| -> String {
        if !COLOURS.iter().any(|k| id.contains(k)) {
            return id.to_owned();
        }
        let base = id.replace("Regrow", "").replace("Fortified", "").replace("Camo", "");
        let mut out = base;
        if c.all_regen || id.contains("Regrow") {
            out.push_str("Regrow");
        }
        if id.contains("Fortified") {
            out.push_str("Fortified");
        }
        if c.all_camo || id.contains("Camo") {
            out.push_str("Camo");
        }
        if bloons.contains_key(&out) { out } else { id.to_owned() }
    };
    let names: Vec<String> = d.bloons.keys().cloned().collect();
    for n in &names {
        let b = &d.bloons[n];
        if b.tags.len() == 1 && b.tags[0] == "Moab" {
            if let Some(first) = b.children.first().cloned() {
                let child = convert(&first, &d.bloons);
                d.bloons.get_mut(n).unwrap().children = vec![child; 4];
            }
        }
    }
    for round in &mut d.rounds {
        for g in round {
            g.bloon = convert(&g.bloon, &d.bloons);
        }
    }
}

/// The challenge's entry for a tower: its own, or for a hero the ChosenPrimaryHero entry
/// (DailyChallengeExtensions.IsChosenHero: the player's own hero). Max 0: excluded.
pub(crate) fn challenge_entry<'a>(c: &'a Challenge, id: &str, hero: bool) -> Option<&'a rrbtd6_coop::ChallengeTower> {
    c.towers.iter().find(|t| t.tower == id && t.max != 0)
        .or_else(|| hero.then(|| c.towers.iter().find(|t| t.tower == crate::community_index::CHOSEN_HERO && t.max != 0)).flatten())
}

/// ShopMenu.RebuildTowerSet (@0x180e39d90) makes buttons only for the towers in
/// UnityToSimulation.GetTowerInventoryMaxes (SetTowerMaxes from the challenge's towers): a tower
/// the challenge doesn't make available has no shop button at all.
pub(crate) fn challenge_shop_allows(c: &Challenge, id: &str, hero: bool) -> bool {
    c.towers.is_empty() || challenge_entry(c, id, hero).is_some()
}

impl Game {
    /// TowerInventory.SetTowerMaxes with the challenge's towers: how many of `def` may still be
    /// placed (None: no limit). A tower not listed (or listed with max 0, as the Challenge
    /// Editor's AddRemoveTower leaves an excluded one) can't be placed; a hero: its own entry, or
    /// the editor's ChosenPrimaryHero entry for the player's hero.
    pub(crate) fn challenge_room(&self, def: usize) -> Option<usize> {
        let c = self.challenge.as_ref()?;
        let id = &self.tower_defs[def].0;
        let placed = self.towers.iter().filter(|t| t.def == def && t.sub.is_none()).count();
        let total = self.towers.iter().filter(|t| t.sub.is_none() && t.paragon.is_none()).count();
        let mut room = if c.towers.is_empty() {
            usize::MAX
        } else {
            match challenge_entry(c, id, self.hero_def(def).is_some()) {
                None => 0,
                Some(t) if t.max < 0 => usize::MAX,
                Some(t) => (t.max as usize).saturating_sub(placed),
            }
        };
        if c.max_towers > 0 {
            room = room.min((c.max_towers as usize).saturating_sub(total));
        }
        Some(room)
    }

    /// The highest tier a path allows (5 - blocked).
    pub(crate) fn challenge_max_tier(&self, def: usize, path: usize) -> u8 {
        let Some(c) = self.challenge.as_ref() else { return 5 };
        let id = &self.tower_defs[def].0;
        challenge_entry(c, id, self.hero_def(def).is_some()).map_or(5, |t| 5u8.saturating_sub(t.blocked[path].min(5)))
    }

    /// UpgradeButton.CheckDcLocked (@0x180b99790): the path's next tier is past the challenge's
    /// tier restriction (UpgradeStatus.DcLocked: "Upgrade Restricted" with the restricted icon).
    pub fn challenge_path_locked(&self, t: usize, path: usize) -> bool {
        let Some(tw) = self.towers.get(t) else { return false };
        if self.challenge.is_none() || path >= 3 || tw.sub.is_some() || tw.paragon.is_some() || self.hero_def(tw.def).is_some() {
            return false;
        }
        let cur = tw.tiers[path];
        cur < 5 && cur >= self.challenge_max_tier(tw.def, path)
    }

    /// maxParagons (UpgradeButton.GetUpgradeStatus): -1 any, 0 none, else at most that many.
    pub(crate) fn challenge_paragon_ok(&self) -> bool {
        match self.challenge.as_ref().map(|c| c.max_paragons) {
            None | Some(-1) => true,
            Some(n) => (self.towers.iter().filter(|t| t.paragon.is_some()).count() as i32) < n.max(0),
        }
    }

    /// Least Cash (Simulation.GetAvailableCash @0x181586d40): what may still be spent; least
    /// tiers (Simulation.TiersRemaining @0x180b50b70): upgrades left.
    pub(crate) fn challenge_cash(&self) -> f64 {
        match self.challenge.as_ref() {
            Some(c) if c.special == 1 && c.special_amount > 0 => self.cash.min(c.special_amount as f64 - self.stats.cash_spent),
            _ => self.cash,
        }
    }
    pub(crate) fn challenge_tiers_left(&self) -> bool {
        match self.challenge.as_ref() {
            Some(c) if c.special == 2 && c.special_amount > 0 => {
                let used: u32 = self.towers.iter().filter(|t| t.sub.is_none()).map(|t| t.tiers.iter().map(|&x| x as u32).sum::<u32>()).sum();
                (used as i64) < c.special_amount
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests_support::place_near;
    use rrbtd6_coop::ChallengeTower;

    fn data() -> GameData {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json");
        let mut d: GameData = serde_json::from_str(&std::fs::read_to_string(p).expect("game.json")).unwrap();
        d.mode = "Medium".into();
        d
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn bloon_modifiers_follow_apply_dc() {
        let base = Game::new(data());
        let mut d = data();
        d.challenge = Some(Challenge { bloon_speed: 150, moab_speed: 50, bloon_health: 250, moab_health: 333, regrow_rate: 200, ..Default::default() });
        let g = Game::new(d);
        let def = |g: &Game, n: &str| g.defs[g.by_name[n]].clone();
        assert_eq!(def(&g, "Red").speed, def(&base, "Red").speed * 1.5);
        assert_eq!(def(&g, "Moab").speed, def(&base, "Moab").speed * 0.5);
        // (Floor for bloons, truncation for MOABs, Leads untouched, at least 1.)
        assert_eq!(def(&g, "Ceramic").max_health, (def(&base, "Ceramic").max_health as f64 * 2.5).floor() as i32);
        assert_eq!(def(&g, "Moab").max_health, (def(&base, "Moab").max_health as f32 * 3.33) as i32);
        assert_eq!(def(&g, "Lead").max_health, def(&base, "Lead").max_health);
        assert_eq!(def(&g, "Red").max_health, def(&base, "Red").max_health, "1 health: not scaled");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn start_rules_and_variants() {
        let mut d = data();
        d.challenge = Some(Challenge { cash: 1234, lives: 500, max_lives: 300, start_round: 20, end_round: 50, all_camo: true, no_continues: true, disable_selling: true, ..Default::default() });
        let g = Game::new(d);
        assert_eq!((g.lives, g.lives_max), (300.0, Some(300.0)), "lives capped at the max");
        assert_eq!((g.round, g.end_round), (19, 50));
        assert!(!g.continue_enabled() && g.no_sell);
        // (Cash: the set, plus nothing from Knowledge here.)
        assert_eq!(g.cash, 1234.0);
        assert!(g.rounds.iter().flatten().all(|grp| !["Red", "Blue", "Green", "Yellow", "Pink", "Black", "White", "Purple", "Zebra", "Lead", "Rainbow", "Ceramic"]
            .iter().any(|k| grp.bloon.contains(k)) || grp.bloon.contains("Camo")), "every coloured bloon camo");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn challenge_round_sets_pick_the_round_set() {
        let mut d = data();
        let alt: Vec<Vec<crate::data::Group>> = d.rounds.iter().take(3).cloned().collect();
        assert!(!alt.is_empty());
        d.round_sets.insert("TestSet".into(), alt.clone());
        d.challenge = Some(Challenge { round_sets: vec!["Missing".into(), "TestSet".into()], ..Default::default() });
        let g = Game::new(d);
        assert_eq!(g.rounds.len(), alt.len(), "the challenge's last round set replaces the mode's rounds");
        let mut d = data();
        let n = d.rounds.len();
        d.round_sets.insert("TestSet".into(), alt);
        d.challenge = Some(Challenge::default());
        assert_eq!(Game::new(d).rounds.len(), n, "no round sets: the mode's own");
        assert!(!Challenge { round_sets: vec!["a b".into()], ..Default::default() }.valid());
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn towers_counts_tiers_paragons_and_least_cash() {
        let mut d = data();
        d.challenge = Some(Challenge {
            towers: vec![ChallengeTower { tower: "DartMonkey".into(), max: 2, blocked: [2, 0, 5] }],
            max_paragons: 0, special: 1, special_amount: 2000, ..Default::default()
        });
        let mut g = Game::new(d);
        g.cash = 1e9;
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let tack = g.tower_defs.iter().position(|(x, _)| x == "TackShooter").unwrap();
        assert_eq!(g.challenge_room(tack), Some(0), "not listed: none");
        let a = place_near(&mut g, dart, 200.0);
        place_near(&mut g, dart, 400.0);
        assert_eq!(g.challenge_room(dart), Some(0), "two at most");
        assert_eq!((g.challenge_max_tier(dart, 0), g.challenge_max_tier(dart, 2)), (3, 0));
        assert!(g.next_upgrade(a, 2).is_none(), "path 3 blocked");
        assert!(g.upgrade(a, 0));
        // Least cash 2000: what's spent counts; nothing past it.
        assert!(g.challenge_cash() < 2000.0);
        assert!(!g.challenge_paragon_ok());
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn removed_tower_isnt_in_the_shop_or_placeable() {
        let mut d = data();
        d.challenge = Some(Challenge { towers: vec![ChallengeTower { tower: "DartMonkey".into(), max: -1, blocked: [0; 3] }], ..Default::default() });
        let mut g = Game::new(d);
        g.cash = 1e9;
        assert!(g.shop.iter().all(|s| s.id == "DartMonkey"), "only the towers available have a shop button");
        let tack = g.tower_defs.iter().position(|(x, _)| x == "TackShooter").unwrap();
        let c = g.track.pos(300.0);
        assert!(!g.place(tack, [c[0] + 30.0, c[1]]) && g.towers.is_empty(), "an excluded tower can't be placed");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn max_count_and_blocked_path_hold_in_game() {
        let mut d = data();
        d.challenge = Some(Challenge { towers: vec![ChallengeTower { tower: "DartMonkey".into(), max: 1, blocked: [0, 3, 5] }], ..Default::default() });
        let mut g = Game::new(d);
        g.cash = 1e9;
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let a = place_near(&mut g, dart, 200.0);
        let c = g.track.pos(500.0);
        assert!(!g.place(dart, [c[0] + 30.0, c[1]]), "one at most");
        assert!(g.challenge_path_locked(a, 2) && g.next_upgrade(a, 2).is_none(), "path 3 blocked: shown restricted");
        assert!(g.upgrade(a, 1) && g.upgrade(a, 1));
        assert!(g.challenge_path_locked(a, 1) && g.next_upgrade(a, 1).is_none(), "path 2 stops at tier 2");
        assert!(!g.challenge_path_locked(a, 0));
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn chosen_hero_is_one_hero_once() {
        let mut d = data();
        d.challenge = Some(Challenge { towers: vec![
            ChallengeTower { tower: "DartMonkey".into(), max: -1, blocked: [0; 3] },
            ChallengeTower { tower: crate::community_index::CHOSEN_HERO.into(), max: 1, blocked: [0; 3] },
        ], ..Default::default() });
        let mut g = Game::new(d);
        g.cash = 1e9;
        let hero = g.shop.iter().find(|s| s.hero).map(|s| s.id.clone()).expect("the player's hero stays in the shop");
        let h = g.tower_defs.iter().position(|(x, _)| *x == hero).unwrap();
        assert_eq!(g.challenge_room(h), Some(1));
        place_near(&mut g, h, 250.0);
        assert_eq!(g.challenge_room(h), Some(0), "one hero at most");
        // A rule naming another hero: that hero takes the shop's hero slot.
        let mut d = data();
        let other = d.heroes.iter().map(|x| x.id.clone()).find(|x| *x != hero).unwrap();
        d.challenge = Some(Challenge { towers: vec![ChallengeTower { tower: other.clone(), max: 1, blocked: [0; 3] }], ..Default::default() });
        let g = Game::new(d);
        assert_eq!(g.shop.iter().filter(|s| s.hero).map(|s| s.id.clone()).collect::<Vec<_>>(), vec![other]);
    }
}

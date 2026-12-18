//! Double Cash (P-DOUBLECASH; docs/dev/research/double-cash-fast-track.md, 58.2 VERIFIED-DECOMP).
//! RRBTD6_NO_DOUBLECASH leaves every income single.
use super::*;

impl Game {
    /// ReadonlyInGameData.IsDoubleCashAllowed (@0x180e0a220): not CHIMPS ("Clicks"), not a Race
    /// (the clone has none), and a challenge's own disableDoubleCash (DailyChallengeModel +0x74)
    /// off. (IsCreationMode, the challenge types 2 / 6 / 11 / 15, isn't a match the clone starts.)
    pub fn double_cash_allowed(&self) -> bool {
        !self.chimps() && !self.challenge.as_ref().is_some_and(|c| c.disable_double_cash)
    }

    /// As the match starts (after the mode, challenge and fast-track cash): GameModel
    /// .doubleCashAllowed from `double_cash_allowed`, each player's CashManager.doubleCash from
    /// their own setting (single player `single`, co-op slot k `coop[k]`), and
    /// Simulation.DistributeCash (@0x180bf00e0): the starting cash (int) doubled for a player with
    /// it (in co-op `coop_init_cash` splits it, each doubled share by `starting_balances`).
    pub fn apply_double_cash(&mut self, single: bool, coop: [bool; 4]) {
        if std::env::var_os("RRBTD6_NO_DOUBLECASH").is_some() {
            return;
        }
        let allowed = self.double_cash_allowed();
        self.double_cash = allowed && single;
        self.coop_double = coop.map(|d| allowed && d);
        if self.double_cash && self.coop_wallets.is_none() {
            let start = self.cash.trunc();
            self.cash = start + start;
        }
    }

    /// Simulation.AddSharedCash(.., allowDoubleCash true) (@0x180beeb80): split among the players,
    /// each share doubled for a player with Double Cash; single player AddCash's `c += c`.
    pub(super) fn earn_x2(&mut self, v: f64) -> f64 {
        if self.coop_wallets.is_some() {
            self.coop_credit_x2(None, v);
            return v.dmax(0.0);
        }
        self.earn(if self.double_cash { v + v } else { v })
    }

}

impl Game {
    /// InGameData.IsFastTrackAllowed (@0x180dfee70 / ReadonlyInGameData @0x180e0a2c0): not Deflation,
    /// not CHIMPS, a challenge's disableFastTrack (+0x75) off (Quest / Rogue / ranked boss: none here).
    pub fn fast_track_allowed(&self) -> bool {
        !self.chimps() && self.mode_name != "Deflation" && !self.challenge.as_ref().is_some_and(|c| c.disable_fast_track)
    }

    /// P-FASTTRACK, UI.ApplyFastTrack (VERIFIED-DECOMP 58.2 @0x18084b0c0) as the match is built,
    /// before Double Cash's DistributeCash: skip = (int)((endRound - startRound) x 0.25) rounds
    /// (startRound 1-based); for each skipped round index r = min(startRound - 1 + i, rounds - 1),
    /// m = IncomeMultiplierForRound(r): total += m x sum of BonusCashPerRoundModel.GetCashForRound(r)
    /// ((r + 1) x roundMultiple + baseCash, @0x1813d5f40), and for each bloon group
    /// GetTotalLayers(bloon) (@0x1814b7430: 1 + the children's) x m x count x the bloon's
    /// DistributeCashModel.cash; xp += GetXpForRound(r). Then cash += (int)(total / 500) x 500
    /// (f32), the match starts at min(startRound + skip, endRound), and a HeroXpInjectionModel
    /// ("FastTrackXp", xp / players, levels 0, subtractHeroCost) goes on. `players`: 1, or the
    /// co-op player count. RRBTD6_NO_FASTTRACK.
    pub fn apply_fast_track(&mut self, on: bool, players: usize) {
        if !on || std::env::var_os("RRBTD6_NO_FASTTRACK").is_some() || !self.fast_track_allowed() {
            return;
        }
        let start = self.start_round as i32 + 1;
        let end = self.end_round.min(i32::MAX as usize) as i32;
        let skip = ((end - start) as f32 * 0.25) as i32;
        if skip < 1 {
            return;
        }
        let new_start = (start + skip).min(end);
        if new_start <= start || self.rounds.is_empty() {
            return;
        }
        let (mut total, mut xp) = (0.0f32, 0.0f32);
        for i in 0..skip {
            let r = (start - 1 + i).min(self.rounds.len() as i32 - 1);
            let m = self.income_mult_for(r as u32);
            let bonus = self.round_bonus.map_or(0.0, |[base, per]| (r + 1) as f32 * per as f32 + base as f32);
            total += bonus * m;
            for g in self.rounds[r as usize].iter() {
                let Some(&k) = self.by_name.get(&g.bloon) else { continue };
                let f = self.total_layers(k) * m * g.count as f32 * self.defs[k].cash;
                total += f;
            }
            xp += Self::xp_for_round(r);
        }
        self.cash = ((total / 500.0) as i32 * 500) as f32 as f64 + self.cash;
        self.start_round = new_start as usize - 1;
        self.round = new_start as usize - 1;
        self.fast_track_xp = Some(xp / players.max(1) as f32);
    }

    /// BloonModel.GetTotalLayers (@0x1814b7430): 1 + each child's, in f32.
    fn total_layers(&self, kind: usize) -> f32 {
        1.0 + self.child_kinds[kind].iter().map(|&c| self.total_layers(c)).sum::<f32>()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn double_cash_doubles_start_and_doubled_income_only() {
        let mut g = crate::game::tests_support::game();
        g.cash = 650.7;
        g.apply_double_cash(true, [false; 4]);
        assert_eq!(g.cash, 1300.0, "DistributeCash: (int) start, doubled");
        g.earn_x2(10.0);
        assert_eq!(g.cash, 1320.0);
        g.earn(10.0);
        assert_eq!(g.cash, 1330.0, "sell / bank / loan income stays single");
    }
    #[test]
    fn double_cash_is_refused_in_chimps_and_by_a_challenge() {
        let mut g = crate::game::tests_support::game();
        g.mode_name = "CHIMPS".into();
        g.cash = 100.0;
        g.apply_double_cash(true, [true; 4]);
        assert!(!g.double_cash && g.coop_double == [false; 4] && g.cash == 100.0);
        let mut g = crate::game::tests_support::game();
        g.challenge = Some(std::sync::Arc::new(rrbtd6_coop::Challenge { disable_double_cash: true, ..Default::default() }));
        g.apply_double_cash(true, [false; 4]);
        assert!(!g.double_cash);
    }
    #[test]
    fn fast_track_skips_a_quarter_of_the_rounds_and_pays_them_in_500s() {
        let mut g = crate::game::tests_support::game();
        g.mode_name = "Standard".into();
        g.start_round = 0;
        g.round = 0;
        g.end_round = 40;
        let cash = g.cash;
        g.apply_fast_track(true, 1);
        assert_eq!((g.start_round, g.round), (9, 9), "(int)(39 x 0.25) = 9 rounds: round 10 first");
        let gained = g.cash - cash;
        assert!(gained > 0.0 && gained % 500.0 == 0.0, "{gained}");
        assert!(g.fast_track_xp.is_some_and(|x| x > 0.0));
        let mut g = crate::game::tests_support::game();
        g.mode_name = "CHIMPS".into();
        g.start_round = 5;
        g.round = 5;
        g.apply_fast_track(true, 1);
        assert_eq!(g.round, 5);
    }
    #[test]
    fn coop_double_cash_doubles_each_players_own_share() {
        let mut g = crate::game::tests_support::game();
        g.cash = 650.0;
        g.apply_double_cash(false, [true, false, false, false]);
        g.coop_init_cash(vec![0, 1]).unwrap();
        let w = g.coop_wallets.as_ref().unwrap();
        assert_eq!((w.balances[0], w.balances[1]), (650.0, 325.0));
        g.earn_x2(20.0);
        let w = g.coop_wallets.as_ref().unwrap();
        assert_eq!((w.balances[0], w.balances[1]), (670.0, 335.0), "AddSharedCash: split, then each share doubled for its player");
    }
}

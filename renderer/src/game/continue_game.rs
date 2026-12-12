//! Continue after a defeat (the Defeat screen's Continue button, paid in Monkey Money).
use super::*;
impl Game{
    /// InGame.GetContinueCost (VERIFIED-DECOMP @0x180a7a700): the Monkey Money price by
    /// UnityToSimulation.GetCurrentRound (the 0-based round index): < 21 100, < 41 200, < 61 300,
    /// < 81 400, else 500.
    pub fn continue_cost(&self)->u32{
        match self.round{0..=20=>100,21..=40=>200,41..=60=>300,61..=80=>400,_=>500}
    }

    /// GameModel.continueEnabled: DisableContinueModModel is on CHIMPS (Clicks) and Deflation
    /// (data/modes.json); a sandbox can't be lost.
    pub fn continue_enabled(&self)->bool{
        // (A Custom match's noContinues: ApplyDCToGameModel's continueEnabled.)
        // (Nor after a mod's `end_match`.)
        self.match_result.is_none()&&!self.sandbox&&!matches!(self.mode_name.as_str(),"CHIMPS"|"Clicks"|"Deflation")&&!self.challenge.as_ref().is_some_and(|c|c.no_continues)
    }

    /// UnityToSimulation.ContinueAction_Impl (VERIFIED-DECOMP @0x181582d90):
    /// AddSharedCash(cost x 10, x 5 in Half Cash) split over the players, blockAutoPlay = true,
    /// Spawner.ResetRound (the lost round is played again from its start), gameStarted = false,
    /// DestroyAllBloons, ResetAbilityCooldowns, Simulation.ResetHealth (health = startingHealth,
    /// shield = startingShield, gameLost = false), DestroyAllProjectiles.
    pub fn continue_after_defeat(&mut self){
        let cost=self.continue_cost() as f64;
        let cash=cost*if self.mode_name=="HalfCash"{5.0}else{10.0};
        if self.coop_wallets.is_some(){
            self.coop_save_actor();
            if let Some(w)=&mut self.coop_wallets{w.shared(cash);}
            self.coop_restore_cash();
        }else{
            // (Simulation.AddCash: the IMF loan takes its share of any income first.)
            let pay=(cash*self.debt_rate).dmin(self.debt).dmax(0.0);
            self.debt-=pay;self.cash+=cash-pay;
        }
        self.block_auto=true;
        // Spawner.ResetRound: spawnedRound = currentRound - 1, b4FirstWave, ClearRoundData.
        self.round_active=false;
        self.pending.clear();
        self.round_frame=0;
        self.emit_round=self.round;
        self.clear_bloons();
        self.reset_cooldowns();
        self.lives=self.start_lives;
        self.shield=self.start_shield;
        self.game_over=false;
        self.projectiles.clear(End::Removed);
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn continue_prices_follow_the_round(){
        let mut g=tests_support::game();
        for (r,c) in [(1,100),(21,100),(22,200),(41,200),(42,300),(62,400),(81,400),(82,500),(140,500)]{g.round=r-1;assert_eq!(g.continue_cost(),c,"round {r}");}
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn continue_refills_lives_and_replays_the_round(){
        let mut g=tests_support::game();g.round=40;g.round_active=true;g.lives=0.0;g.game_over=true;g.cash=10.0;
        g.continue_after_defeat();
        assert!(!g.game_over&&!g.round_active&&g.block_auto);
        assert_eq!(g.round,40);assert_eq!(g.lives,g.start_lives);assert_eq!(g.cash,2010.0);
        assert!(g.bloons.is_empty()&&g.pending.is_empty()&&g.projectiles.is_empty());
    }
}

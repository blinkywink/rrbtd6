//! Geraldo's shop (GeraldoItemModel): items bought with cash while Geraldo is on the map, each
//! with its own stock that refills every few rounds and a hero level that unlocks it. Using an
//! item places a tower, drops a projectile on the track, gives a tower a timed boost, turns a
//! Dart Monkey into a Super Monkey (Worn Hero's Cape) or restores lives.

use super::*;
use crate::data::GeraldoItem;

/// One item's shop state.
#[derive(Clone, Default)]
pub struct ItemStock {
    pub qty: u32,
    /// Rounds since it last refilled.
    rounds: u32,
}

impl Game {
    /// Co-op: the acting player (GeraldoPurchaseManager's inputId), or between actions the local
    /// player the HUD shows; None in single player.
    fn item_player(&self) -> Option<u8> {
        self.coop_wallets.as_ref().and_then(|w| w.actor.or(self.coop_view))
    }

    /// Co-op: the player who owns tower id `id`.
    fn item_owner(&self, id: u64) -> Option<u8> {
        self.coop_wallets.as_ref().and_then(|w| w.owners.get(&id).copied())
    }

    /// Index of `player`'s placed Geraldo (GeraldoPurchaseManager.GetGeraldoTower(inputId)); in
    /// single player (None) the placed Geraldo.
    fn geraldo_of(&self, player: Option<u8>) -> Option<usize> {
        (0..self.towers.len()).find(|&t| {
            self.towers[t].sub.is_none()
                && self.tower_defs[self.towers[t].def].0 == "Geraldo"
                && (player.is_none() || self.item_owner(self.towers[t].id) == player)
        })
    }

    /// Index of the placed Geraldo, if any (co-op: the acting player's own).
    pub fn geraldo(&self) -> Option<usize> {
        self.geraldo_of(self.item_player())
    }

    /// The shop stock in use: the acting player's (Simulation.GetGeraldoShopInventory(inputId)).
    fn stock_slot(&self) -> usize {
        self.item_player().unwrap_or(0) as usize
    }

    /// Geraldo's hero level (0 without him).
    pub fn geraldo_level(&self) -> u32 {
        self.geraldo().map_or(0, |t| self.towers[t].tiers[0] as u32)
    }

    pub fn geraldo_items(&self) -> &[GeraldoItem] {
        &self.geraldo_items
    }

    /// Stock of item `i` (the items start stocked when Geraldo is first placed).
    pub fn item_stock(&self, i: usize) -> u32 {
        self.geraldo_stock.get(self.stock_slot()).and_then(|v| v.get(i)).map_or(self.geraldo_items[i].start, |s| s.qty)
    }

    /// The items start stocked when the player's Geraldo is first placed.
    fn ensure_stock_for(&mut self, slot: usize, placed: bool) {
        if self.geraldo_stock.len() <= slot {
            self.geraldo_stock.resize(slot + 1, Vec::new());
        }
        if self.geraldo_stock[slot].is_empty() && placed {
            self.geraldo_stock[slot] = self.geraldo_items.iter().map(|it| ItemStock { qty: it.start, rounds: 0 }).collect();
        }
    }

    fn ensure_stock(&mut self) {
        let placed = self.geraldo().is_some();
        self.ensure_stock_for(self.stock_slot(), placed);
    }

    /// levelUnlockedAt reached and not banned in this mode (bannedForModes, by mode name).
    pub fn item_unlocked(&self, i: usize) -> bool {
        let it = &self.geraldo_items[i];
        self.geraldo_level() >= it.unlock && !it.banned.iter().any(|m| self.mode_name.contains(m.as_str()) || (m == "Deflation" && self.cash_mult == 0.0))
    }

    pub fn item_cost(&self, i: usize) -> f64 {
        game_cost(self.geraldo_items[i].cost, self.cost_mult, 0.0)
    }

    /// Supported here (every kind the export knows).
    pub fn item_supported(&self, i: usize) -> bool {
        self.geraldo_items[i].kind != "self"
    }

    /// Can be bought now: Geraldo placed, unlocked, in stock, affordable, and nothing it's
    /// blocked by (blockPurchaseIfTowerPlaced) on the map.
    pub fn item_ready(&self, i: usize) -> bool {
        self.geraldo().is_some()
            && self.item_supported(i)
            && self.item_unlocked(i)
            && self.item_stock(i) > 0
            && self.cash >= self.item_cost(i)
            && !self.item_restricted(i)
    }

    /// A tower of the item's blockPurchaseIfTowerPlaced name is on the map (GeraldoItem.CheckLocation,
    /// @0x180fa4030: only the buyer's own towers of that name block it).
    pub fn item_restricted(&self, i: usize) -> bool {
        let it = &self.geraldo_items[i];
        !it.block_if_placed.is_empty()
            && self.towers.iter().any(|t| t.sub.as_ref().is_some_and(|s| s.spec.name == it.block_if_placed && (self.item_player().is_none() || self.item_owner(s.parent) == self.item_player())))
    }

    /// The item is used on the map (a point or a tower) rather than at once.
    pub fn item_needs_target(&self, i: usize) -> bool {
        self.geraldo_items[i].kind != "rejuv"
    }

    /// The entry of `list` for Geraldo's level: the highest level reached.
    fn for_level<T: Clone>(&self, list: &[(u32, T)]) -> Option<T> {
        let lv = self.geraldo_level();
        list.iter().filter(|(l, _)| *l <= lv).max_by_key(|(l, _)| *l).map(|(_, v)| v.clone())
    }

    fn param(&self, i: usize, k: &str) -> f32 {
        self.geraldo_items[i].params.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32
    }

    /// Whether item `i` could be used at `p` now, as `use_item`'s checks, without using it: the
    /// placement icon's colour (InGameObjects.IconUpdate @0x1815b7330: white where it can go, red
    /// (1, 0, 0) where it can't).
    pub fn item_spot_ok(&self, i: usize, p: [f32; 2]) -> bool {
        if !self.item_ready(i) {
            return false;
        }
        let it = &self.geraldo_items[i];
        let Some(g) = self.geraldo() else { return false };
        match it.kind.as_str() {
            "tower" => self.for_level(&it.towers).is_some_and(|spec| {
                self.land_clear(p, spec.radius)
                    && !self.towers.iter().any(|t| {
                        let r = spec.radius + self.tower_defs[t.def].1.radius;
                        t.sub.is_none() && (t.pos[0] - p[0]).powi(2) + (t.pos[1] - p[1]).powi(2) < r * r
                    })
            }),
            "track" => self.for_level(&it.projectiles).is_some() && self.track_within(p, 10.0),
            "sauce" => match (self.tower_at(p), self.for_level(&it.towers)) {
                (Some(t), Some(spec)) => self.towers[t].sub.is_none()
                    && !self.towers.iter().any(|o| o.sub.as_ref().is_some_and(|s| s.parent == self.towers[t].id && s.spec.name == spec.name)),
                _ => false,
            },
            "rabbit" => self.for_level(&it.towers).is_some() && (self.land_clear(p, 0.0) || self.track_within(p, 10.0)) && {
                let (gp, r) = (self.towers[g].pos, self.tier(g).map_or(0.0, |t| t.range));
                (gp[0] - p[0]).powi(2) + (gp[1] - p[1]).powi(2) <= r * r
            },
            "rejuv" => true,
            "cape" => self.tower_at(p).is_some_and(|t| {
                self.tower_defs[self.towers[t].def].0 == it.params.get("targetTowerBaseId").and_then(|v| v.as_str()).unwrap_or("DartMonkey")
                    && (0..3).all(|k| self.towers[t].tiers[k] as f32 <= self.param(i, &format!("path{}TierMax", k + 1)))
                    && self.tower_defs.iter().any(|(n, _)| n == it.params.get("resultingTowerName").and_then(|v| v.as_str()).unwrap_or("SuperMonkey"))
            }),
            "pickles" | "stone" | "potion" | "fertilizer" => self.tower_at(p).is_some_and(|t| self.towers[t].sub.is_none()),
            _ => false,
        }
    }

    /// Buys item `i` and uses it at `p` (a spot for towers and track items, the tower there
    /// for boosts). False (nothing spent) when it can't be used there.
    pub fn use_item(&mut self, i: usize, p: [f32; 2]) -> bool {
        if !self.item_ready(i) {
            return false;
        }
        self.ensure_stock();
        let it = self.geraldo_items[i].clone();
        let Some(g) = self.geraldo() else { return false };
        let gid = self.towers[g].id;
        // Tower items may go on any player's tower: JarOfPicklesBehavior.IsTowerValid
        // (@0x180fa4da0), GeraldoChangeTowerBehavior.IsPositionValid (@0x180fa30c0) and
        // BottleHotSauceBehavior.CheckLocation (@0x180f92d00) check no owner.
        let ok = match it.kind.as_str() {
            "tower" => match self.for_level(&it.towers) {
                // HYPOTHESIS P-ITEMTOWER: placed like a land tower of its footprint, owned by
                // Geraldo (pops credited to him when its model says so).
                Some(spec) if self.land_clear(p, spec.radius) && !self.towers.iter().any(|t| {
                    let r = spec.radius + self.tower_defs[t.def].1.radius;
                    t.sub.is_none() && (t.pos[0] - p[0]).powi(2) + (t.pos[1] - p[1]).powi(2) < r * r
                }) => {
                    self.spawn_sub(spec, p, gid, false);
                    true
                }
                _ => false,
            },
            "track" => match self.for_level(&it.projectiles) {
                // On the track: within 10 units of it.
                Some(proj) if self.track_within(p, 10.0) => {
                    let dir = if it.params.get("random_rotation").and_then(|v| v.as_bool()).unwrap_or(false) {
                        self.rand() * std::f32::consts::TAU
                    } else {
                        0.0
                    };
                    let single = Emission { track_exit: None, at_tower: false, kind: "Single".into(), adora_between: None, cone: 0.0, main_rot: false, line_grow: None, line_end: None, line_target_end: false, line_initial: None, line_fx: None, eject_random: 0.0, use_speed: false, speed_min: 1.0, speed_max: 1.0, count: 1, angle: 0.0, spread: 0.0, offset_start: 0.0, target_spread: 0.0, markers: Vec::new(), secondary: None, random_angle: 0.0, offset: 0.0, dir_off: None, arc_off: None, line_plain: false, line_tower_rot: false, line_ignore_blockers: false, line_from_target: None, pool_every: 0, with_tower: true, air_rot: false, proj_rot: false, towards: false, over_time: None, supply: Vec::new(), closest: Vec::new()};
                    let tiers = self.towers[g].tiers;
                    self.emit(p, dir, &single, &proj, None, tiers, gid);
                    true
                }
                _ => false,
            },
            // BottleHotSauceBehavior: a fire-breathing creature orbits the tower for 5 rounds
            // (pops credited to it). CheckLocation (VERIFIED-DECOMP @0x180f92d00): not a tower
            // already mutated by "BottleHotSauce" (one sauce at a time), not Paragon-based, and
            // BottleHotSauceBehaviorModel.IsTowerModelValid (VERIFIED-DISASM @0x181117b70):
            // TechBot / GenieBottle yes; a Paragon, a Beast Handler pet, DungeonStatue,
            // Spirit-Tower, TranceTotem no (pets and the Spirit are sub-towers here); else
            // without one behaviour type (unresolved; STAND-IN: any other tower).
            "sauce" => match (self.tower_at(p), self.for_level(&it.towers)) {
                (Some(t), Some(spec))
                    if self.towers[t].sub.is_none()
                        && !self.paragon_rooted(t)
                        && !matches!(self.tower_defs[self.towers[t].def].0.as_str(), "DungeonStatue" | "TranceTotem")
                        && !self.towers.iter().any(|o| o.sub.as_ref().is_some_and(|s| s.parent == self.towers[t].id && s.spec.name == spec.name)) =>
                {
                    let (pos, id) = (self.towers[t].pos, self.towers[t].id);
                    self.spawn_sub(spec, pos, id, false);
                    true
                }
                _ => false,
            },
            // PetRabbitBehavior: a pet rabbit on land or track (its footprint blocks nothing);
            // PetRabbitMergeModel: once there are enough they become a Wererabbit.
            // HYPOTHESIS P-RABBITMERGE: the Wererabbit appears where the last rabbit went.
            // PetRabbitBehavior.CheckLocation (@0x180fa5330): within Geraldo's range (his
            // towerModel.range, squared distance) as well as Map.CanPlace.
            "rabbit" => match self.for_level(&it.towers) {
                Some(spec) if (self.land_clear(p, 0.0) || self.track_within(p, 10.0)) && {
                    let (gp, r) = (self.towers[g].pos, self.tier(g).map_or(0.0, |t| t.range));
                    (gp[0] - p[0]).powi(2) + (gp[1] - p[1]).powi(2) <= r * r
                } => {
                    let name = spec.name.clone();
                    self.spawn_sub(spec, p, gid, false);
                    if let Some((n, were)) = it.merge.clone() {
                        let rabbits: Vec<usize> = (0..self.towers.len())
                            .filter(|&t| self.towers[t].sub.as_ref().is_some_and(|s| s.parent == gid && s.spec.name == name))
                            .collect();
                        if rabbits.len() as u32 >= n.dmax(1) {
                            for &t in rabbits.iter().rev() {
                                self.towers.remove(t);
                                self.removed.push((t, usize::MAX));
                            }
                            self.spawn_sub(were, p, gid, false);
                        }
                    }
                    true
                }
                _ => false,
            },
            "rejuv" => {
                self.add_lives(self.param(i, "lives") as f64);
                true
            }
            "cape" => match self.tower_at(p) {
                // GeraldoChangeTowerBehaviorModel: a Dart Monkey no higher than the path maxima
                // becomes a Super Monkey with the same upgrades, capped at resultingPathNTierMax.
                Some(t) if self.tower_defs[self.towers[t].def].0 == it.params.get("targetTowerBaseId").and_then(|v| v.as_str()).unwrap_or("DartMonkey")
                    && (0..3).all(|k| self.towers[t].tiers[k] as f32 <= self.param(i, &format!("path{}TierMax", k + 1))) =>
                {
                    let to = it.params.get("resultingTowerName").and_then(|v| v.as_str()).unwrap_or("SuperMonkey").to_string();
                    match self.tower_defs.iter().position(|(n, _)| *n == to) {
                        Some(def) => {
                            let cap = self.param(i, "resultingPath1TierMax").dmax(1.0) as u8;
                            let tw = &mut self.towers[t];
                            tw.def = def;
                            tw.tier_cap = cap;
                            let pos = tw.pos;
                            self.place_fx.push((pos, "UpgradeEffect".into(), 1.0));
                            true
                        }
                        None => false,
                    }
                }
                _ => false,
            },
            "pickles" | "stone" | "potion" | "fertilizer" => match self.tower_at(p) {
                Some(t) if self.towers[t].sub.is_none() => {
                    let mut rounds = self.param(i, "rounds").dmax(1.0);
                    // See Invisibility Potion: lasts roundsUpgradedTo from upgradeV2At.
                    if it.kind == "potion" && self.geraldo_level() as f32 >= self.param(i, "upgradeV2At") && self.param(i, "upgradeV2At") > 0.0 {
                        rounds = self.param(i, "roundsUpgradedTo").dmax(rounds);
                    }
                    let tw = &mut self.towers[t];
                    tw.items.retain(|(k, _)| *k != i);
                    tw.items.push((i, rounds as u32));
                    let id = tw.id;
                    if let Some(me) = self.item_player() {
                        self.item_buyers.insert((id, i), me);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if ok {
            self.cash -= self.item_cost(i);
            let slot = self.stock_slot();
            if let Some(s) = self.geraldo_stock.get_mut(slot).and_then(|v| v.get_mut(i)) {
                s.qty = s.qty.saturating_sub(1);
            }
        }
        ok
    }

    /// The boosts of Geraldo items on tower `t`, into its buffs.
    pub(super) fn item_buffs(&self, t: usize, b: &mut Buff) {
        // Co-op: the level of the buyer's Geraldo (GeraldoItemBehavior.GetGeraldo(inputId)).
        let coop = self.coop_wallets.is_some();
        let level = |i: usize| -> f32 {
            let buyer = if coop { self.item_buyers.get(&(self.towers[t].id, i)).copied() } else { None };
            if coop && buyer.is_none() { return 0.0; }
            self.geraldo_of(buyer).map_or(0, |g| self.towers[g].tiers[0] as u32) as f32
        };
        for &(i, _) in &self.towers[t].items {
            let Some(it) = self.geraldo_items.get(i) else { continue };
            match it.kind.as_str() {
                // JarOfPicklesBehaviorModel: attack interval x attackSpeedScale, +damageIncrease.
                "pickles" => {
                    b.rate_mult *= self.param(i, "attackSpeedScale").dmax(0.01);
                    b.damage_add += self.param(i, "damageIncrease");
                }
                // SharpeningStoneBehaviorModel: +pierceIncrease (+bonusPierce from bonusPierceAtLevel).
                "stone" => {
                    b.pierce_add += self.param(i, "pierceIncrease");
                    if level(i) >= self.param(i, "bonusPierceAtLevel") && self.param(i, "bonusPierceAtLevel") > 0.0 {
                        b.pierce_add += self.param(i, "bonusPierce");
                    }
                }
                // SeeInvisibilityPotionBehaviorModel: camo detection (range x upgradedRangeScale
                // from upgradeV2At).
                "potion" => {
                    b.camo = true;
                    if level(i) >= self.param(i, "upgradeV2At") && self.param(i, "upgradeV2At") > 0.0 {
                        b.range_mult += self.param(i, "upgradedRangeScale") - 1.0;
                    }
                }
                // FertilizerBehaviorModel: income x cashScale.
                "fertilizer" => b.income_mult *= self.param(i, "cashScale").dmax(0.0),
                _ => {}
            }
        }
    }

    /// A player left and `to` got their Geraldo (Simulation.RedistributePlayerInventory ->
    /// GeraldoShopInventory.CombineStock @0x180f7e500): each item's stock is added, capped at the
    /// item's maximum. HYPOTHESIS P-COMBINEROUNDS: the refill countdown keeps whichever is
    /// nearer (CombineStock's min of the two non -1 counters; ours count rounds up, so the max).
    pub(crate) fn combine_item_stock(&mut self, from: u8, to: u8) {
        let (f, t) = (from as usize, to as usize);
        let Some(theirs) = self.geraldo_stock.get(f).cloned().filter(|v| !v.is_empty()) else { return };
        self.ensure_stock_for(t, true);
        for (i, s) in theirs.iter().enumerate() {
            let max = self.geraldo_items[i].max;
            let mine = &mut self.geraldo_stock[t][i];
            mine.qty = (mine.qty + s.qty).dmin(max);
            mine.rounds = mine.rounds.dmax(s.rounds);
        }
        self.geraldo_stock[f].clear();
    }

    /// Round end: boosts count down; with Geraldo placed, stock refills `amount` every `every`
    /// rounds up to `max` (onlyReplenishIfNonePlaced: only while none of its towers is placed).
    pub(super) fn items_round_end(&mut self) {
        for tw in &mut self.towers {
            tw.items.retain_mut(|(_, r)| {
                *r = r.saturating_sub(1);
                *r > 0
            });
        }
        // Each player's own shop (co-op: every player with a Geraldo placed).
        let players: Vec<Option<u8>> = match &self.coop_wallets {
            Some(w) => w.players.iter().map(|&p| Some(p)).collect(),
            None => vec![None],
        };
        for player in players {
            let Some(g) = self.geraldo_of(player) else { continue };
            let slot = player.unwrap_or(0) as usize;
            self.ensure_stock_for(slot, true);
            let gid = self.towers[g].id;
            for i in 0..self.geraldo_stock[slot].len() {
                let it = &self.geraldo_items[i];
                // Co-op: only that player's own item towers count.
                let placed = it.only_if_none
                    && self.towers.iter().any(|t| t.sub.as_ref().is_some_and(|s| (player.is_none() || s.parent == gid) && it.towers.iter().any(|(_, sp)| sp.name == s.spec.name)));
                let (every, amount, max) = (it.every.dmax(1), it.amount, it.max);
                let s = &mut self.geraldo_stock[slot][i];
                s.rounds += 1;
                if s.rounds >= every {
                    s.rounds = 0;
                    if !placed {
                        s.qty = (s.qty + amount).dmin(max);
                    }
                }
            }
        }
    }
}

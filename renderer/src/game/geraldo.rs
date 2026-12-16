//! Geraldo's shop (GeraldoItemModel): items bought with cash while Geraldo is on the map, each
//! with its own stock that refills every few rounds and a hero level that unlocks it. Using an
//! item places a tower, drops a projectile on the track, gives a tower a timed boost, turns a
//! Dart Monkey into a Super Monkey (Worn Hero's Cape) or restores lives.

use super::*;
use crate::data::GeraldoItem;

/// One item's shop state (GeraldoStockItem).
#[derive(Clone)]
pub struct ItemStock {
    /// quantity (+0x24).
    pub qty: u32,
    /// The round its refill countdown last started (+0x28); -1 until the item is unlocked.
    last: i32,
    /// The round it was unlocked (+0x2c; the Rare Quincy action figure's price grows from it).
    start: i32,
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

    /// Stock of item `i` (each player's shop starts with every item's startingQuantity).
    pub fn item_stock(&self, i: usize) -> u32 {
        self.geraldo_stock.get(self.stock_slot()).and_then(|v| v.get(i)).map_or(self.geraldo_items[i].start, |s| s.qty)
    }

    /// GeraldoShopInventory.ResetStock (@0x180f7f870, from Init): each item at its
    /// startingQuantity, its countdown not started (-1).
    fn ensure_stock_for(&mut self, slot: usize) {
        if self.geraldo_stock.len() <= slot {
            self.geraldo_stock.resize(slot + 1, Vec::new());
        }
        if self.geraldo_stock[slot].is_empty() {
            self.geraldo_stock[slot] = self.geraldo_items.iter().map(|it| ItemStock { qty: it.start, last: -1, start: -1 }).collect();
        }
    }

    fn ensure_stock(&mut self) {
        self.ensure_stock_for(self.stock_slot());
    }

    /// GeraldoShopInventory.CheckInitialReplenishFromRound (@0x180f7e310, from OnTowerCreated /
    /// OnTowerUpgraded when tower `t` is its owner's Geraldo): each item whose countdown hasn't
    /// started and whose levelUnlockedAt the Geraldo's level reaches starts it at `round`
    /// (GetCurrentRound; HYPOTHESIS P-ITEMUNLOCKROUND: OnTowerUpgraded's +1 flag is off for a
    /// level-up: recording geraldo_item_RareQuincyActionFigure_r40, unlocked on Hard's round
    /// index 2 where the recorder levels Geraldo, then priced from it).
    /// `upgraded`: a level-up, whose tier's RestockGeraldoInventoryOnUpgrade (level 20) then
    /// stocks the shop to the maximum once (`restock_items`).
    pub(crate) fn geraldo_unlock_items(&mut self, t: usize, round: i32, upgraded: bool) {
        if self.towers[t].sub.is_some() || self.tower_defs[self.towers[t].def].0 != "Geraldo" {
            return;
        }
        let slot = self.item_owner(self.towers[t].id).or(self.item_player()).unwrap_or(0) as usize;
        self.ensure_stock_for(slot);
        let level = self.towers[t].tiers[0] as u32;
        for (s, it) in self.geraldo_stock[slot].iter_mut().zip(self.geraldo_items.iter()) {
            if s.last == -1 && it.unlock <= level {
                s.last = round;
                s.start = round;
            }
        }
        if upgraded && self.tier(t).is_some_and(|x| x.restock_items) {
            self.stock_to_max(slot, round);
        }
    }

    /// GeraldoShopInventory.SetStockToMax (VERIFIED-DECOMP @0x180f7fd90) with the level-20 flag:
    /// once per shop, every item at its maxQuantity and its countdown started at `round`, but for
    /// an onlyReplenishIfNonePlaced item whose tower its player has placed (recording
    /// dart_paragon_totem2_r40: the second Paragon Power Totem of a 1-stock item is bought).
    fn stock_to_max(&mut self, slot: usize, round: i32) {
        if self.geraldo_restocked.len() <= slot {
            self.geraldo_restocked.resize(slot + 1, false);
        }
        if self.geraldo_restocked[slot] {
            return;
        }
        self.geraldo_restocked[slot] = true;
        let coop = self.coop_wallets.is_some();
        for i in 0..self.geraldo_stock[slot].len() {
            let it = &self.geraldo_items[i];
            let placed = it.only_if_none
                && it.kind == "tower"
                && self.towers.iter().any(|t| {
                    t.sub.as_ref().is_some_and(|sb| {
                        (!coop || self.item_owner(sb.parent) == Some(slot as u8)) && it.towers.iter().any(|(_, sp)| sp.name == sb.spec.name)
                    })
                });
            if !placed {
                let max = it.max;
                let s = &mut self.geraldo_stock[slot][i];
                s.qty = max;
                s.last = round;
            }
        }
    }

    /// levelUnlockedAt reached and not banned in this mode (bannedForModes, by mode name).
    pub fn item_unlocked(&self, i: usize) -> bool {
        let it = &self.geraldo_items[i];
        self.geraldo_level() >= it.unlock && !it.banned.iter().any(|m| self.mode_name.contains(m.as_str()) || (m == "Deflation" && self.cash_mult == 0.0))
    }

    /// GeraldoShopInventory.GetModifiedCost (VERIFIED-DECOMP @0x180f7e770): the item's int cost
    /// as GlobalCostModModel.Mutate left it (+ (int)((multiplier - 1) x cost)), x the Rare Quincy
    /// action figure's worth multiplier, capped at 1e7, then CostHelper's rounding to 5 (@0x180521800:
    /// x / 5 half to even, x 5, truncated).
    pub fn item_cost(&self, i: usize) -> f64 {
        let it = &self.geraldo_items[i];
        let c = it.cost as i32;
        let mut f = (c + ((self.cost_mult - 1.0) * c as f32) as i32) as f32;
        if let Some(w) = it.worth.filter(|_| it.name.contains("RareQuincyActionFigure")) {
            let start = self.geraldo_stock.get(self.stock_slot()).and_then(|v| v.get(i)).map_or(-1, |s| s.start);
            f *= Self::worth_multiplier(w, self.round as i32, start);
        }
        if f < 0.0 {
            return 0.0;
        }
        round_cost(f.dmin(1.0e7f32), 0.0)
    }

    /// IncreaseTowerWorthOverRoundsModel.GetWorthMultiplier (VERIFIED-DISASM @0x1812191d0): from
    /// round `s` to `r`, (1 + bracket1)^rounds up to bracket2Round, x (1 + bracket2)^rounds from
    /// there up to bracket3Round, x (1 + bracket3)^rounds after; 1 when r - s < 1. Its pow (@0x18048c8e0) is the CRT powf.
    fn worth_multiplier(w: (f32, f32, f32, i32, i32), r: i32, s: i32) -> f32 {
        let (p1, p2, p3, b2, b3) = w;
        if r - s < 1 {
            return 1.0;
        }
        let mut m = 1.0f32;
        if s <= b2 {
            let from = s.dmax(0);
            m = (p1 + 1.0).dpowf((r - from).dmin(b2 - from) as f32);
        }
        if s <= b3 && b2 < r {
            let from = s.dmax(b2);
            m *= (p2 + 1.0).dpowf((r - from).dmin(b3 - from) as f32);
        }
        if b3 < r {
            m *= (p3 + 1.0).dpowf((r - s.dmax(b3)) as f32);
        }
        m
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
        // (The shop only sends a cape aimed where its CheckLocation allows: IsPositionValid.)
        if self.geraldo_items[i].kind == "cape" && !self.item_spot_ok(i, p) {
            return false;
        }
        self.ensure_stock();
        let ok = self.item_effect(i, p);
        if ok {
            self.pay_item(i);
        }
        ok
    }

    /// PurchaseGeraldoItemAction (UnityToSimulation.PurchaseGeraldoItem_Impl @0x18158e210):
    /// GeraldoPurchaseManager.CanPurchase (@0x180f34000: the modified cost within the player's
    /// cash, stock left), then Activate (@0x180f33c50): the cost paid, the stock taken, then the
    /// item's GeraldoItemBehaviors' own Activate, which find their target themselves and may do
    /// nothing. No behaviour places an item's towerId tower (GeraldoItem.Activate is empty;
    /// the shop places those like a bought tower: GeraldoShopMenuUi.StartPlacement): bought this
    /// way it is only paid for (recordings geraldo_item_ShootyTurret / GenieBottle /
    /// dart_paragon_totem*: no such tower). False when it couldn't be bought.
    /// (Activate also adds the cost to Geraldo's additionalCashSpent (+0x18c), a statistic.)
    pub fn purchase_item(&mut self, i: usize, p: [f32; 2]) -> bool {
        if self.geraldo().is_none() || self.item_stock(i) == 0 || self.cash < self.item_cost(i) {
            return false;
        }
        self.ensure_stock();
        self.pay_item(i);
        if self.geraldo_items[i].kind != "tower" {
            self.item_effect(i, p);
        }
        true
    }

    /// The purchase itself: cash, then GeraldoShopInventory.DeductStock (@0x180f7e6b0): bought
    /// from a full stock, its refill countdown starts over at the current round.
    fn pay_item(&mut self, i: usize) {
        let cost = self.item_cost(i);
        // GeraldoPurchaseManager.Activate: Simulation.RemoveCash(cost, CashSource.GeraldoPurchase),
        // which counts in Simulation.cashSpent (the Cash Spent Tracker, the end screen's Cash Spent).
        self.cash -= cost;
        if cost > 0.0 {
            self.stats.cash_spent += cost;
        }
        let (slot, max, round) = (self.stock_slot(), self.geraldo_items[i].max, self.round as i32);
        if let Some(s) = self.geraldo_stock.get_mut(slot).and_then(|v| v.get_mut(i)) {
            if s.qty >= 1 {
                if s.qty == max {
                    s.last = round;
                }
                s.qty -= 1;
            }
        }
    }

    /// Item `i`'s own Activate at `p`: false (nothing done) when its spot doesn't take it.
    fn item_effect(&mut self, i: usize, p: [f32; 2]) -> bool {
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
                    // GeraldoCreateProjectile.CreateProjectile (VERIFIED-DECOMP @0x180fa38b0): its
                    // Rotation 0, or with randomRotation syncedRandom.Next(0, 360) degrees.
                    let rot = if it.params.get("random_rotation").and_then(|v| v.as_bool()).unwrap_or(false) {
                        self.synced_range(0, 360) as f32
                    } else {
                        0.0
                    };
                    let dir = 0.0;
                    let single = Emission { track_exit: None, at_tower: false, kind: "Single".into(), adora_between: None, cone: 0.0, main_rot: false, line_grow: None, line_end: None, line_target_end: false, line_initial: None, line_fx: None, eject_random: 0.0, use_speed: false, speed_min: 1.0, speed_max: 1.0, count: 1, angle: 0.0, spread: 0.0, offset_start: 0.0, target_spread: 0.0, markers: Vec::new(), secondary: None, random_angle: 0.0, offset: 0.0, dir_off: None, arc_off: None, line_plain: false, line_tower_rot: false, line_ignore_blockers: false, line_from_target: None, pool_every: 0, with_tower: true, air_rot: false, proj_rot: false, towards: false, over_time: None, supply: Vec::new(), closest: Vec::new()};
                    let tiers = self.towers[g].tiers;
                    let saved = self.emit_rot;
                    self.emit_rot = Some(rot);
                    self.emit(&Origin::Tower, p, dir, &single, &proj, None, tiers, gid);
                    self.emit_rot = saved;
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
            // GeraldoChangeTowerBehavior.Activate (VERIFIED-DECOMP @0x180fa23b0) takes whatever
            // tower is there (the Dart Monkey / tier checks are only its CheckLocation's, the
            // shop's): recording geraldo_item_WornHerosCape_r40 aims it at Geraldo, who becomes a
            // Super Monkey.
            "cape" => match self.tower_at(p) {
                Some(t) => self.cape_change(i, t),
                None => false,
            },
            "pickles" | "stone" | "potion" | "fertilizer" => match self.tower_at(p) {
                Some(t) if self.towers[t].sub.is_none() => {
                    let mut rounds = self.param(i, "rounds").dmax(1.0);
                    // See Invisibility Potion: lasts roundsUpgradedTo from upgradeV2At.
                    if it.kind == "potion" && self.geraldo_level() as f32 >= self.param(i, "upgradeV2At") && self.param(i, "upgradeV2At") > 0.0 {
                        rounds = self.param(i, "roundsUpgradedTo").dmax(rounds);
                    }
                    let level = self.geraldo_level();
                    let tw = &mut self.towers[t];
                    tw.items.retain(|(k, _)| *k != i);
                    tw.items.push((i, rounds as u32));
                    let id = tw.id;
                    if let Some(me) = self.item_player() {
                        self.item_buyers.insert((id, i), me);
                    }
                    self.item_levels.insert((id, i), level);
                    true
                }
                _ => false,
            },
            _ => false,
        };
        ok
    }

    /// GeraldoChangeTowerBehavior.Activate on tower `t` (VERIFIED-DECOMP @0x180fa23b0): a new
    /// tower of resultingTowerName (GameModel.GetTowerWithName: the 0-0-0 Super Monkey; or
    /// upgradedTowerName from Geraldo's upgradedTowerUnlockedAt) made where `t` stands
    /// (TowerManager.CreateTower, at the end of the list), its timed mutators carried over
    /// (here: Geraldo items' boosts; HYPOTHESIS P-CAPEMUTATORS: none on the ban lists), its
    /// damageDealt and cashEarned copied, worth = the item's cost (GeraldoItemModel.cost as the
    /// difficulty left it) + `t`'s, the upgrade blocker capping its paths at
    /// resultingPathNTierMax when any pathNTierMax is set, `t`'s targeting; then `t` is
    /// destroyed (TowerManager.DestroyTower: not sold).
    fn cape_change(&mut self, i: usize, t: usize) -> bool {
        let it = self.geraldo_items[i].clone();
        let pstr = |k: &str| it.params.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut to = pstr("resultingTowerName");
        let upgraded = pstr("upgradedTowerName");
        if !upgraded.is_empty() && self.geraldo().is_some() && self.geraldo_level() as f32 >= self.param(i, "upgradedTowerUnlockedAt") {
            to = upgraded;
        }
        let Some(def) = self.tower_defs.iter().position(|(n, _)| *n == to) else { return false };
        let old = &self.towers[t];
        let (pos, old_id, worth, damage, cash_earned, target, items) =
            (old.pos, old.id, old.invested, old.damage, old.cash_earned, old.target, old.items.clone());
        // (CreateTower is free: the place's own cost and statistics undone.)
        let (cash, placed) = (self.cash, self.stats.towers_placed);
        self.cash = f64::MAX;
        let id0 = self.next_id;
        let made = self.place_at(def, pos, false);
        self.cash = cash;
        self.stats.towers_placed = placed;
        let Some(nt) = made.then(|| self.towers.iter().rposition(|x| x.sub.is_none() && x.id >= id0)).flatten() else { return false };
        let c = it.cost as i32;
        let cost = (c + ((self.cost_mult - 1.0) * c as f32) as i32) as f32;
        let tw = &mut self.towers[nt];
        tw.invested = (cost + worth as f32) as f64;
        tw.damage = damage;
        tw.cash_earned = cash_earned;
        tw.target = target;
        tw.items = items;
        let new_id = tw.id;
        for &(k, _) in &self.towers[nt].items.clone() {
            if let Some(b) = self.item_buyers.get(&(old_id, k)).copied() {
                self.item_buyers.insert((new_id, k), b);
            }
            if let Some(l) = self.item_levels.get(&(old_id, k)).copied() {
                self.item_levels.insert((new_id, k), l);
            }
        }
        // (Co-op: CreateTower with `t`'s owner.)
        if let Some(o) = self.item_owner(old_id) {
            if let Some(w) = self.coop_wallets.as_mut() {
                w.owners.insert(new_id, o);
            }
        }
        if (1..=3).any(|k| self.param(i, &format!("path{k}TierMax")) >= 0.0) {
            self.towers[nt].tier_cap = self.param(i, "resultingPath1TierMax").dmax(0.0) as u8;
        }
        // Then Simulation.SpawnEffect (VERIFIED-DECOMP Activate @0x180fa23b0) of the model's
        // effectAtTowerId (WornHerosCapeTransformation, game.json params.effect_fx) at the new
        // tower. Display only (place_fx); UpgradeEffect on data from before effect_fx.
        let fx = pstr("effect_fx");
        self.place_fx.push((pos, if fx.is_empty() { "UpgradeEffect".into() } else { fx }, 1.0));
        // TowerManager.DestroyTower: gone, with what goes with it.
        if let Some(t) = self.towers.iter().position(|x| x.id == old_id) {
            let tw = self.towers.remove(t);
            self.towers.retain(|o| !o.sub.as_ref().is_some_and(|s| (s.pet || s.spec.with_parent) && s.parent == tw.id));
        }
        true
    }

    /// The boosts of Geraldo items on tower `t`, into its buffs.
    pub(super) fn item_buffs(&self, t: usize, b: &mut Buff) {
        // Co-op: the level of the buyer's Geraldo (GeraldoItemBehavior.GetGeraldo(inputId)).
        let coop = self.coop_wallets.is_some();
        let level = |i: usize| -> f32 {
            if let Some(&l) = self.item_levels.get(&(self.towers[t].id, i)) {
                return l as f32;
            }
            let buyer = if coop { self.item_buyers.get(&(self.towers[t].id, i)).copied() } else { None };
            if coop && buyer.is_none() { return 0.0; }
            self.geraldo_of(buyer).map_or(0, |g| self.towers[g].tiers[0] as u32) as f32
        };
        for &(i, _) in &self.towers[t].items {
            let Some(it) = self.geraldo_items.get(i) else { continue };
            match it.kind.as_str() {
                // JarOfPicklesMutator.Mutate (VERIFIED-DECOMP @0x181123150): every WeaponModel's
                // rate x (1 / attackSpeedScale) (slower: 0.75 -> x1.333; recording
                // geraldo_item_JarOfPickles_r40, 27 Dart throws where x0.75 gave 48), every
                // DamageModel +damageIncrease.
                // JarOfPicklesBehavior.Activate (@0x180fa4700) picks the mutator by Geraldo's
                // level: from bonusFortDamageAt (version 1) / bonusFortDamageAtV2 (version 2) every
                // damaging ProjectileModel also gets fortModifier / fortModifierV2, a
                // DamageModifierForTagModel "Fortified" x1 + bonusFortDamage / bonusFortDamageV2
                // (JarOfPicklesBehaviorModel..ctor @0x181122d40).
                "pickles" => {
                    b.rate_mult *= 1.0 / self.param(i, "attackSpeedScale").dmax(0.01);
                    b.damage_add += self.param(i, "damageIncrease");
                    let lv = level(i);
                    let add = if lv >= self.param(i, "bonusFortDamageAtV2") {
                        Some(self.param(i, "bonusFortDamageV2"))
                    } else if lv >= self.param(i, "bonusFortDamageAt") {
                        Some(self.param(i, "bonusFortDamage"))
                    } else {
                        None
                    };
                    if let Some(add) = add {
                        b.tag_mods.push(crate::data::TagMod { tag: "Fortified".into(), mult: 1.0, add, all: false, moab_add: None, sauda: None });
                    }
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
                // SeeInvisibilityPotionMutator.Mutate (VERIFIED-DECOMP @0x18112f5b0), its version by
                // Geraldo's level at Activate (@0x180fa7cf0): from upgradeV2At the tower's range and
                // each attack's without fixedRange x upgradedRangeScale, each attack's first
                // TravelStrait lifespan + (scale - 1) x the unmutated one's (recording
                // geraldo_item_SeeInvisibilityPotion_r40: the buffed darts live a frame longer);
                // from upgradeV3At every damaging ProjectileModel gets camoModifier, "Camo" x1 +
                // bonusCamoDamage (SeeInvisibilityPotionBehaviorModel..ctor @0x18112ef70).
                "potion" => {
                    b.camo = true;
                    let lv = level(i);
                    if lv >= self.param(i, "upgradeV2At") && self.param(i, "upgradeV2At") > 0.0 {
                        let scale = self.param(i, "upgradedRangeScale");
                        b.range_m *= scale;
                        b.range_life_mult += scale - 1.0;
                    }
                    if lv >= self.param(i, "upgradeV3At") && self.param(i, "upgradeV3At") > 0.0 {
                        b.tag_mods.push(crate::data::TagMod { tag: "Camo".into(), mult: 1.0, add: self.param(i, "bonusCamoDamage"), all: false, moab_add: None, sauda: None });
                    }
                }
                // FertilizerBehaviorModel: income x cashScale.
                "fertilizer" => b.income_mult *= self.param(i, "cashScale").dmax(0.0),
                _ => {}
            }
        }
    }

    /// A player left and `to` got their Geraldo (Simulation.RedistributePlayerInventory ->
    /// GeraldoShopInventory.CombineStock, VERIFIED-DECOMP @0x180f7e500): each item's stock is
    /// added, capped at the item's maximum; the unlock round (except the Rare Quincy action
    /// figure's: kept, or theirs when unset) and the countdown keep the earlier of the two set ones.
    pub(crate) fn combine_item_stock(&mut self, from: u8, to: u8) {
        let (f, t) = (from as usize, to as usize);
        let Some(theirs) = self.geraldo_stock.get(f).cloned().filter(|v| !v.is_empty()) else { return };
        self.ensure_stock_for(t);
        let earlier = |a: i32, b: i32| {
            let x = if a >= 0 { a } else { b };
            let y = if b >= 0 { b } else { a };
            y.dmin(x)
        };
        for (i, s) in theirs.iter().enumerate() {
            let (max, quincy) = (self.geraldo_items[i].max, self.geraldo_items[i].name.contains("RareQuincyActionFigure"));
            let mine = &mut self.geraldo_stock[t][i];
            mine.qty = (mine.qty + s.qty).dmin(max);
            if !quincy {
                mine.start = earlier(mine.start, s.start);
            } else if mine.start == -1 && s.start != -1 {
                mine.start = s.start;
            }
            mine.last = earlier(mine.last, s.last);
        }
        self.geraldo_stock[f].clear();
    }

    /// Round end: boosts count down; then GeraldoShopInventory.OnRoundEnd (VERIFIED-DECOMP
    /// @0x180f7f3b0, an OnEarlyRoundEnd delegate, every player's shop, Geraldo placed or not), with
    /// r the next round: each unlocked item below its maxQuantity refills amountToReplenish (up
    /// to the maximum) once r reaches its countdown start + roundsToReplenish, and the countdown
    /// starts over at r; an onlyReplenishIfNonePlaced item with a towerId whose tower its player
    /// has placed only starts over. An item at its maximum keeps restarting the countdown.
    pub(super) fn items_round_end(&mut self) {
        for tw in &mut self.towers {
            tw.items.retain_mut(|(_, r)| {
                *r = r.saturating_sub(1);
                *r > 0
            });
        }
        let r = self.round as i32;
        let coop = self.coop_wallets.is_some();
        for slot in 0..self.geraldo_stock.len() {
            for i in 0..self.geraldo_stock[slot].len() {
                let it = &self.geraldo_items[i];
                let s = &self.geraldo_stock[slot][i];
                if s.last == -1 {
                    continue;
                }
                if s.qty >= it.max {
                    self.geraldo_stock[slot][i].last = r;
                    continue;
                }
                if r < s.last + it.every as i32 {
                    continue;
                }
                // (GeraldoItemModel.DoesTowerIdMatch over the player's towers: the item's
                // towers are its sub-towers here, owned by their Geraldo's player.)
                let placed = it.only_if_none
                    && it.kind == "tower"
                    && self.towers.iter().any(|t| {
                        t.sub.as_ref().is_some_and(|sb| {
                            (!coop || self.item_owner(sb.parent) == Some(slot as u8)) && it.towers.iter().any(|(_, sp)| sp.name == sb.spec.name)
                        })
                    });
                let (amount, max) = (it.amount, it.max);
                let s = &mut self.geraldo_stock[slot][i];
                if !placed {
                    s.qty = (s.qty + amount).dmin(max);
                }
                s.last = r;
            }
        }
    }
}

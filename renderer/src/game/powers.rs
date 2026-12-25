//! Using a Power (Simulation.Powers.PowerManager.Activate @0x180f37920): each of the Power's
//! behaviours is made into its Simulation.Powers implementation and Activated at the spot.
//! Built so far: Super Monkey Storm, Monkey Boost, Thrive, Cash Drop, Dart Time and the track items
//! (Road Spikes, Glue Trap, MOAB Mine, Camo Trap). Not yet: the tower Powers; `use_power` refuses
//! them.
//! HYPOTHESIS P-POWERFRAME: a Power acts between steps, before the next step's tower phase.

use super::*;

impl Game {
    /// The MakeshiftArea*Support models of kind `kind` on tower `t` (Portable Lake Pro, RRBTD6_NO_LAKEPRO):
    /// for each tower with them (tower order), MakeshiftAreaSupport.IsTowerValid (VERIFIED-DECOMP
    /// @0x18106a480: not that tower, not a sub-tower or pet; owner not checked), IsTowerInArea
    /// (@0x18106a270: areaPlacedOn one of its areas whose name ends with restrictToAreas) and the
    /// FilterTowerByPlaceableArea filters (@0x180e19320). One per mutatorId (isUnique).
    pub(super) fn area_supports_on(&self, t: usize, kind: &str) -> Vec<crate::data::AreaSupport> {
        let mut out: Vec<crate::data::AreaSupport> = Vec::new();
        if env_flag!("RRBTD6_NO_LAKEPRO") {
            return out;
        }
        let Some((lid, k)) = self.towers[t].area_on else { return out };
        if self.towers[t].sub.is_some() {
            return out;
        }
        let Some(l) = self.towers.iter().position(|x| x.id == lid) else { return out };
        if l == t {
            return out;
        }
        let Some(tr) = self.tier(l) else { return out };
        let Some(deck) = tr.decks.get(k) else { return out };
        let own = &self.tower_defs[self.towers[t].def].1.areas;
        for s in tr.area_supports.iter().filter(|s| s.kind == kind) {
            if !s.restrict.is_empty() && !deck.name.ends_with(s.restrict.as_str()) {
                continue;
            }
            let pass = s.filters.iter().all(|f| {
                if f.exclusive {
                    own.iter().all(|a| f.types.contains(a) || (*a == 6 && f.types.contains(&1)))
                } else {
                    own.iter().any(|a| f.types.contains(a) && (deck.area == *a || (*a == 1 && deck.area == 7)))
                        || (own.contains(&6) && (f.types.contains(&1) || f.types.contains(&6)))
                }
            });
            if pass && !out.iter().any(|o| o.id == s.id) {
                out.push(s.clone());
            }
        }
        out
    }

    /// The first support of kind `kind` on tower `t` (see `area_supports_on`).
    pub(super) fn area_support(&self, t: usize, kind: &str) -> Option<crate::data::AreaSupport> {
        if self.towers[t].area_on.is_none() {
            return None;
        }
        self.area_supports_on(t, kind).into_iter().next()
    }

    /// Redeploy's statics (.cctor VERIFIED-DISASM @0x181189390): towerBanList (baseId) and
    /// upgradeBanList (banned when every path tier is at least the triple's).
    const HOVER_BANNED: [&'static str; 13] = ["HeliPilot", "MonkeyAce", "BananaFarm", "MonkeyVillage", "MonkeyAcademy", "Pontoon", "PortableLake",
        "PetRabbitBase", "BeastHandler", "DungeonStatue", "Rosalia", "PortableLakePro", "Sheriff"];
    const HOVER_UPGRADE_BANNED: [(&'static str, [u8; 3]); 3] = [("MonkeyBuccaneer", [4, 0, 0]), ("SuperMonkey", [4, 0, 0]), ("Bloonscrapper", [0, 0, 3])];

    /// DoorGunner.IsBanned (VERIFIED-DECOMP @0x18115f310) of tower `target` for Hovercraft tower
    /// `h`: gone, already carried, another player's, a hero, a tier above 4, not selectable (a
    /// sub-tower), a Geraldo item (HYPOTHESIS: its def named as an item), a pet, BeastHandler /
    /// Sheriff and Redeploy's ban lists, a TowerExpire tower (not "Marine"), a Darkshift mid-shift.
    /// Not while the Hovercraft is carrying or fetching one (recording power_lakepro_hover_tw: a
    /// second DoorGunner at 1000, off cooldown, while carrying the Boomerang leaves the Dart).
    pub(super) fn door_gunner_banned(&self, h: usize, target: usize) -> bool {
        let Some(tw) = self.towers.get(target) else { return true };
        let name = self.tower_defs[tw.def].0.as_str();
        let hv = &self.towers[h];
        hv.hover_carry.is_some()
            || hv.hover_target.is_some()
            || target == h
            || tw.redeploying
            || tw.sub.is_some()
            || self.tower_slot(target) != self.tower_slot(h)
            || self.hero_def(tw.def).is_some()
            || tw.tiers.iter().any(|&x| x > 4)
            || self.geraldo_items.iter().any(|g| g.name == name)
            || Self::HOVER_BANNED.contains(&name)
            || Self::HOVER_UPGRADE_BANNED.iter().any(|(n, k)| *n == name && (0..3).all(|i| tw.tiers[i] >= k[i]))
            || (name != "Marine" && self.power_expiries.iter().any(|x| x.0 == tw.id))
            || tw.shift.is_some()
    }

    /// DoorGunner.CanUseAbility (VERIFIED-DECOMP @0x18115dba0: some tower not banned) and
    /// Deploy.CanUseAbility (@0x18115b850: carrying, not already deploying) for ability `a` of `t`.
    pub(super) fn hover_ability_ok(&self, t: usize, a: &crate::data::Ability) -> bool {
        // Redeploy.CanUseAbility (VERIFIED-DECOMP @0x181184220): some tower not IsBanned.
        if Self::is_redeploy(a) {
            return (0..self.towers.len()).any(|o| !self.redeploy_banned(t, o));
        }
        if a.door_gunner {
            return (0..self.towers.len()).any(|o| !self.door_gunner_banned(t, o));
        }
        if a.deploy {
            return self.towers[t].hover_carry.is_some() && self.towers[t].hover_deploy.is_none();
        }
        true
    }

    /// Support Chinook's Redeploy (Heli Pilot 0-4-0 / 0-5-0, AbilityModel_Redeploy), ported from the
    /// 58.2 decomp (docs/dev/research/sim/redeploy.md). RRBTD6_NO_REDEPLOY: the data's old Darkshift
    /// stand-in (the heli itself moved).
    pub(crate) fn is_redeploy(a: &crate::data::Ability) -> bool {
        a.model == "AbilityModel_Redeploy" && !env_flag!("RRBTD6_NO_REDEPLOY")
    }

    /// Redeploy.IsBanned (VERIFIED-DECOMP @0x181187020) of tower `target` for heli `h`: gone, a
    /// paragon, already carried, another player's, not selectable (a sub-tower, "Marine" excepted),
    /// the .cctor's towerBanList / upgradeBanList (VERIFIED-DISASM @0x181189390: the DoorGunner's
    /// lists without Sheriff), a TowerExpire tower (not "Marine"), a Darkshift mid-shift, Sauda mid
    /// Leaping Sword / Sword Charge (HYPOTHESIS: the vtable +0x8f8 slot is IsActive), a pet.
    pub(crate) fn redeploy_banned(&self, h: usize, target: usize) -> bool {
        let Some(tw) = self.towers.get(target) else { return true };
        let name = self.tower_defs[tw.def].0.as_str();
        tw.paragon.is_some()
            || tw.redeploying
            || self.tower_slot(target) != self.tower_slot(h)
            || (tw.sub.is_some() && name != "Marine")
            || (Self::HOVER_BANNED.contains(&name) && name != "Sheriff")
            || Self::HOVER_UPGRADE_BANNED.iter().any(|(n, k)| *n == name && (0..3).all(|i| tw.tiers[i] >= k[i]))
            || (name != "Marine" && self.power_expiries.iter().any(|x| x.0 == tw.id))
            || tw.shift.is_some()
            || (name == "Sauda" && (tw.leap.is_some() || tw.leap_paused))
    }

    /// The input (AbilityToSimulation.ApplyCustomInputData: the tower and the drop point in one
    /// CustomInputData, RedeployInput.TowerPlacementSuccess @0x180e0b730) and Ability.Activate ->
    /// Redeploy.Activate (@0x181184110): the cooldown is spent; TowerManager.GetTowerById, no
    /// IsBanned here (the UI's list did it; Process checks). StartRedeploy (@0x181188ea0): no area
    /// at the point (Map.GetAreaAtPoint null) stops it there; else the placeholder at the point and
    /// HeliMovement.SetCustomMovement(target, ignoreTargeting false, dontStrafe false,
    /// onlyMoveDuringRound false).
    pub(crate) fn ability_redeploy(&mut self, h: usize, name: &str, target: usize, p: [f32; 2]) -> bool {
        let Some(a) = self.tier(h).and_then(|tr| tr.abilities.iter().find(|a| a.name == name)).cloned() else { return false };
        if !Self::is_redeploy(&a) || self.towers[h].ability_cd.get(name).copied().unwrap_or(0.0) > 0.0 || !self.ability_ready(h, &a) {
            return false;
        }
        self.tower_ability_used(h, &a);
        let Some(tp) = self.towers.get(target).map(|x| x.pos) else { return true };
        if self.area_at_point(p).is_none() {
            return true;
        }
        let id = self.towers[target].id;
        let tw = &mut self.towers[h];
        tw.rd_target = Some(id);
        tw.rd_ph = Some(p);
        if let Some(a) = tw.air.as_mut() {
            a.hm_custom = Some(HmCustom { pos: tp, pause: false, dont_strafe: false, only_round: false });
        }
        true
    }

    /// Redeploy.EnableTower (VERIFIED-DECOMP @0x181185dc0) for carried tower `c`: its attacks and
    /// abilities run again (DisableTower's pauses undone).
    pub(crate) fn redeploy_enable(&mut self, c: usize) {
        let tw = &mut self.towers[c];
        tw.rd_paused = false;
        tw.redeploying = false;
    }

    /// The heli's own attacks DisableTower pauses (GetPauseableAttacks @0x181186a30): those whose
    /// AttackModel name isn't in the .cctor's pausableAttackList.
    fn redeploy_heli_attacks(&self, h: usize) -> Vec<String> {
        const KEEP: [&str; 6] = ["AttackCash", "AttackLives", "firstAttack", "secondAttack", "Downdraft", "Spawner"];
        self.tier(h).map_or(Vec::new(), |tr| {
            // (List.Contains on AttackModel._name (+0x20), the full "AttackModel_Downdraft_Downdraft":
            // no heli attack is one of the bare names, so its Downdraft pauses too; recordings
            // pending/chinook ch_sub_*: 8 fewer Downdraft shots over the carry.)
            // P-REDEPLOYPAUSEALL; RRBTD6_NO_REDEPLOYPAUSEALL: matched on the bare name (Downdraft kept).
            let bare = env_flag!("RRBTD6_NO_REDEPLOYPAUSEALL");
            tr.attacks.iter().map(|a| a.model_name.clone()).filter(|m| {
                let n = if bare { m.strip_prefix("AttackModel_").unwrap_or(m).split('_').next().unwrap_or(m) } else { m.as_str() };
                !KEEP.contains(&n)
            }).collect()
        })
    }

    /// Redeploy.Process (VERIFIED-DECOMP @0x181188320) in heli `h`'s turn, after the Hovercraft's.
    /// Fetching: the target gone or banned ends it (EndRedeploy); within 2D distance^2 < 16 (strict,
    /// constant 0x1843efd2c) PickupTower (@0x1811879d0): the heli flies on to the placeholder, the
    /// target disabled (attacks and abilities paused), isBeingRedeployed, off its area, at the
    /// heli's spot (Process doesn't move it again), the heli's own attacks paused; then Map.CanPlace
    /// at the placeholder for the target's model: refused, the placeholder goes back to where the
    /// tower stood and DeployTower at once (RRBTD6_NO_REDEPLOYBACK: dropped at the point anyway).
    /// Carrying: the tower gone ends it; within 16 of the placeholder DeployTower (@0x181184970):
    /// placed there (its area), enabled, the placeholder gone, EndCustomMovement.
    pub(super) fn redeploy_turn(&mut self, h: usize) {
        if env_flag!("RRBTD6_NO_REDEPLOY") || self.towers[h].air.is_none() || self.towers[h].rd_ph.is_none() {
            return;
        }
        self.towers[h].rd_step = self.sim_elapsed;
        let heli = self.towers[h].air.as_ref().map_or([0.0; 2], |a| a.pos);
        let near = |p: [f32; 2]| (p[0] - heli[0]) * (p[0] - heli[0]) + (p[1] - heli[1]) * (p[1] - heli[1]) < 16.0;
        let end = |g: &mut Game| {
            let tw = &mut g.towers[h];
            tw.rd_target = None;
            tw.rd_carry = None;
            tw.rd_ph = None;
            if let Some(a) = tw.air.as_mut() {
                a.hm_custom = None;
            }
        };
        if let Some(id) = self.towers[h].rd_target {
            let Some(o) = self.towers.iter().position(|x| x.id == id).filter(|&o| !self.redeploy_banned(h, o)) else {
                end(self);
                return;
            };
            let p = self.towers[o].pos;
            if !near(p) {
                if let Some(c) = self.towers[h].air.as_mut().and_then(|a| a.hm_custom.as_mut()) {
                    c.pos = p;
                }
                return;
            }
            let ph = self.towers[h].rd_ph.unwrap_or(p);
            {
                let tw = &mut self.towers[h];
                tw.rd_target = None;
                tw.rd_carry = Some(id);
                if let Some(a) = tw.air.as_mut() {
                    a.hm_custom = Some(HmCustom { pos: ph, pause: false, dont_strafe: false, only_round: false });
                }
            }
            if !env_flag!("RRBTD6_NO_REDEPLOYPAUSE") {
                let names = self.redeploy_heli_attacks(h);
                self.towers[h].paused_attacks.extend(names);
            }
            let tw = &mut self.towers[o];
            tw.redeploying = true;
            tw.rd_paused = true;
            tw.area_on = None;
            tw.deck = None;
            tw.pos = heli;
            // (Map.CanPlace at the placeholder, the placeholder itself and the carried tower out of it.)
            let def = self.towers[o].def;
            self.towers[h].rd_ph = None;
            let ok = self.can_place(def, ph);
            self.towers[h].rd_ph = Some(ph);
            if !ok && !env_flag!("RRBTD6_NO_REDEPLOYBACK") {
                self.towers[h].rd_ph = Some(p);
                self.redeploy_drop(h, o);
            }
            return;
        }
        let Some(cid) = self.towers[h].rd_carry else { return };
        let Some(c) = self.towers.iter().position(|x| x.id == cid) else {
            self.redeploy_unpause_heli(h);
            end(self);
            return;
        };
        if self.towers[h].rd_ph.is_some_and(near) {
            self.redeploy_drop(h, c);
        }
    }

    /// The end of heli `h`'s own turn while it redeploys (P-REDEPLOYAFTERMOVE): its HeliMovement
    /// now (move_helis skips it this frame), then Redeploy.Process.
    pub(super) fn redeploy_end_turn(&mut self, h: usize) {
        if env_flag!("RRBTD6_NO_REDEPLOYAFTERMOVE") || h >= self.towers.len() || self.towers[h].rd_ph.is_none() {
            return;
        }
        let now = self.sim_elapsed;
        if !self.tier(h).and_then(|tr| tr.air.as_ref()).is_some_and(|x| x.heli.is_some()) || self.towers[h].rd_step == now {
            return;
        }
        if self.towers[h].air.as_ref().is_some_and(|a| a.hm_step != now) {
            let helis: Vec<(usize, [f32; 2])> = (0..self.towers.len())
                .filter(|&o| self.tier(o).and_then(|tr| tr.air.as_ref()).is_some_and(|a| a.heli.is_some()))
                .filter_map(|o| self.towers[o].air.as_ref().map(|a| (o, a.pos)))
                .collect();
            self.move_one_heli(h, &helis);
        }
        self.redeploy_turn(h);
    }

    fn redeploy_unpause_heli(&mut self, h: usize) {
        for n in self.redeploy_heli_attacks(h) {
            if let Some(k) = self.towers[h].paused_attacks.iter().position(|x| *x == n) {
                self.towers[h].paused_attacks.remove(k);
            }
        }
    }

    /// Redeploy.DeployTower (VERIFIED-DECOMP @0x181184970) of carried tower `c` at heli `h`'s
    /// placeholder: AreaPlacedOn the placeholder's area, PositionTower there, EnableTower (the heli's
    /// paused attacks too), the placeholder destroyed, EndCustomMovement.
    fn redeploy_drop(&mut self, h: usize, c: usize) {
        let Some(p) = self.towers[h].rd_ph else { return };
        let def = self.towers[c].def;
        let hit = self.deck_hit(def, p).filter(|x| x.3);
        let deck = hit.map(|(sh, hh, _, _)| (self.towers[sh].id, hh));
        let area_on = hit.map(|(sh, _, k, _)| (self.towers[sh].id, k));
        let tw = &mut self.towers[c];
        tw.pos = p;
        tw.deck = deck;
        tw.area_on = area_on;
        self.redeploy_enable(c);
        self.redeploy_unpause_heli(h);
        let tw = &mut self.towers[h];
        tw.rd_carry = None;
        tw.rd_ph = None;
        if let Some(a) = tw.air.as_mut() {
            a.hm_custom = None;
        }
    }

    /// DoorGunner.Activate / StartMovingToTower (VERIFIED-DECOMP @0x18115db00 / @0x181160a10):
    /// HeliMovement.SetCustomMovement to the tower (HYPOTHESIS: no strafing, as the clone's other
    /// custom movements).
    pub(super) fn door_gunner_start(&mut self, h: usize, target: usize) {
        let (id, p) = (self.towers[target].id, self.towers[target].pos);
        let tw = &mut self.towers[h];
        tw.hover_target = Some(id);
        if let Some(a) = tw.air.as_mut() {
            a.hm_custom = Some(HmCustom { pos: p, pause: false, dont_strafe: true, only_round: false });
        }
    }

    /// DoorGunner.Process / Deploy.Process (VERIFIED-DECOMP @0x181160220 / @0x18115c9c0) in
    /// Hovercraft tower `h`'s turn (RRBTD6_NO_LAKEPRO): fetching, the target gone or banned ends it,
    /// within 2D distance^2 < 16 PickupTower (@0x18115f940: abilities paused, isBeingRedeployed,
    /// off its area, DoorGunnerMutator); carrying, the tower follows the Hovercraft (PositionTower);
    /// deploying, within 16 DeployTower (@0x18115bf90): Map.CanPlace at the point for the carried
    /// model, then placed there (its area), PutDownTower; refused, it stays carried. The
    /// placeholder goes either way.
    pub(super) fn hover_turn(&mut self, h: usize) {
        if env_flag!("RRBTD6_NO_LAKEPRO") || self.towers[h].air.is_none() {
            return;
        }
        let heli = self.towers[h].air.as_ref().map_or([0.0; 2], |a| a.pos);
        let near = |p: [f32; 2]| (p[0] - heli[0]) * (p[0] - heli[0]) + (p[1] - heli[1]) * (p[1] - heli[1]) < 16.0;
        if let Some(id) = self.towers[h].hover_target {
            let o = self.towers.iter().position(|x| x.id == id);
            // (Banned other than for being the fetch target itself.)
            let banned = o.is_none_or(|o| {
                let keep = self.towers[h].hover_target.take();
                let b = self.door_gunner_banned(h, o);
                self.towers[h].hover_target = keep;
                b
            });
            if banned {
                self.towers[h].hover_target = None;
                if let Some(a) = self.towers[h].air.as_mut() {
                    a.hm_custom = None;
                }
            } else if let Some(o) = o {
                let p = self.towers[o].pos;
                if near(p) {
                    self.towers[h].hover_target = None;
                    self.towers[h].hover_carry = Some(id);
                    if let Some(a) = self.towers[h].air.as_mut() {
                        a.hm_custom = None;
                    }
                    let tw = &mut self.towers[o];
                    tw.redeploying = true;
                    tw.area_on = None;
                    tw.deck = None;
                    tw.pos = heli;
                } else if let Some(a) = self.towers[h].air.as_mut() {
                    if let Some(c) = a.hm_custom.as_mut() {
                        c.pos = p;
                    }
                }
            }
        }
        let Some(cid) = self.towers[h].hover_carry else { return };
        let Some(c) = self.towers.iter().position(|x| x.id == cid) else {
            let tw = &mut self.towers[h];
            tw.hover_carry = None;
            tw.hover_deploy = None;
            if let Some(a) = tw.air.as_mut() {
                a.hm_custom = None;
            }
            return;
        };
        self.towers[c].pos = heli;
        let Some(p) = self.towers[h].hover_deploy else { return };
        if let Some(a) = self.towers[h].air.as_mut() {
            if a.hm_custom.is_none() {
                a.hm_custom = Some(HmCustom { pos: p, pause: false, dont_strafe: true, only_round: false });
            }
        }
        if !near(p) {
            return;
        }
        self.towers[h].hover_deploy = None;
        if let Some(a) = self.towers[h].air.as_mut() {
            a.hm_custom = None;
        }
        let def = self.towers[c].def;
        let from = self.towers[c].pos;
        self.towers[c].pos = [f32::MAX, f32::MAX];
        let ok = self.can_place(def, p);
        self.towers[c].pos = from;
        if !ok {
            return;
        }
        let hit = self.deck_hit(def, p).filter(|x| x.3);
        let deck = hit.map(|(sh, hh, _, _)| (self.towers[sh].id, hh));
        let area_on = hit.map(|(sh, _, k, _)| (self.towers[sh].id, k));
        let tw = &mut self.towers[c];
        tw.pos = p;
        tw.deck = deck;
        tw.area_on = area_on;
        tw.redeploying = false;
        self.towers[h].hover_carry = None;
    }

    /// MakeshiftAreaAcidicMixtureSupport.OnRoundStart (VERIFIED-DECOMP @0x181069000,
    /// MutateTowersInArea): each tower in its area (towers in order; HYPOTHESIS P-AREALIST: the
    /// game's towersPlacedInArea entry order is placement order) gets the acid mutator
    /// (AcidicMixtureCheck count = maxCount; Mutate @0x18107a910: Lead immunity off every
    /// DamageModel) or, already holding it, SetMutatorToMaxAmmo (count + maxCount, at most maxAmmo).
    /// AcidicMixture.ProjectilesCreated takes one per emission and the mutator goes at 0: the
    /// clone's acid brew (kind "acid", no tag mods, no lifespan). The tower's sub-towers'
    /// emissions (parentTowerId) are not counted: NOT MODELLED.
    pub(super) fn area_acid_round_start(&mut self) {
        let now = self.sim_elapsed;
        for t in 0..self.towers.len() {
            for s in self.area_supports_on(t, "acid") {
                let id = if s.check_id.is_empty() { s.id.clone() } else { s.check_id.clone() };
                let cap = s.max_ammo.max(1);
                let tw = &mut self.towers[t];
                if let Some(ab) = tw.brews.iter_mut().find(|a| a.brew.id == id) {
                    ab.shots_left = (ab.shots_left + s.count).min(cap);
                } else {
                    tw.brews.push(ActiveBrew {
                        brew: crate::data::Brew {
                            buff_icon: None,
                            buff_name: String::new(),
                            kind: "acid".to_string(),
                            id,
                            replaces: Vec::new(),
                            shots: cap,
                            max_count: s.count,
            stack: 0,
                            target_ignore: Vec::new(),
                            lifespan: 0.0,
                            damage: 0.0,
                            pierce: 0.0,
                            rate: 0.0,
                            range: 0.0,
                            tag_mods: Vec::new(),
                            ignore: Vec::new(),
                        },
                        shots_left: s.count.min(cap),
                        frames_left: f32::INFINITY,
                        added: now,
                    });
                }
            }
        }
    }

    /// CashPerTowerInMakeshiftArea.OnRoundComplete (VERIFIED-DECOMP @0x181031130): every tower (any
    /// owner, not sub-towers) placed on one of the tower's areas counts; AddCash(count x cashAmount)
    /// to the tower's owner, its cashEarned += it; a "+cashAmount" text at each counted tower.
    pub(super) fn area_cash_round_end(&mut self) {
        if env_flag!("RRBTD6_NO_LAKEPRO") {
            return;
        }
        for l in 0..self.towers.len() {
            let Some(amt) = self.tier(l).and_then(|tr| tr.area_cash) else { continue };
            let lid = self.towers[l].id;
            let spots: Vec<[f32; 2]> = self.towers.iter().filter(|x| x.sub.is_none() && x.area_on.is_some_and(|a| a.0 == lid)).map(|x| x.pos).collect();
            let v = spots.len() as f64 * amt;
            if self.coop_wallets.is_some() {
                self.earn_for(lid, v);
            } else {
                self.earn(v);
            }
            self.towers[l].cash_earned += v;
            for p in spots {
                self.cash_pops.push((p, amt));
            }
        }
    }

    /// The owner id of what a Power makes: 0 (the player) in single player; in co-op a stand-in id
    /// per player (u64::MAX - slot), registered to that player's wallet, so a Cash Drop's crate
    /// pays the player who used it.
    pub(crate) fn power_owner(&mut self) -> u64 {
        let Some(w) = self.coop_wallets.as_mut() else { return 0 };
        let Some(slot) = w.actor else { return 0 };
        let id = u64::MAX - slot as u64;
        w.owners.insert(id, slot);
        id
    }

    /// The Powers a co-op room's "utility only" rule keeps (DEVIATIONS.md): they make cash or
    /// collect it, nothing that pops.
    pub const UTILITY_POWERS: [&'static str; 4] = ["BananaFarmer", "BananaFarmerPro", "TechBot", "TechBotPrime"];

    /// Whether the room's Powers rule lets Power `id` be used (always, off co-op).
    pub fn power_allowed(&self, id: &str) -> bool {
        match self.powers_rule {
            rrbtd6_coop::POWERS_OFF => false,
            rrbtd6_coop::POWERS_UTILITY => Self::UTILITY_POWERS.contains(&id),
            _ => true,
        }
    }

    /// Whether `behaviors` (a Power's game/powers.json "behaviors") can be used by `use_power`.
    pub fn power_supported(behaviors: &serde_json::Value) -> bool {
        let kinds: Vec<&str> = behaviors.as_array().into_iter().flatten().filter_map(|b| b["type"].as_str()).collect();
        const BUILT: [&str; 9] = ["DamageAllModel", "MonkeyBoostModel", "ThriveModel", "CashDropModel", "RoadSpikesModel", "GlueTrapModel", "MoabMineModel", "CamoTrapModel", "DartTimeModel"];
        kinds.iter().any(|k| BUILT.contains(k))
            && kinds.iter().all(|k| BUILT.contains(k) || matches!(*k, "CreateEffectOnPowerModel" | "CreateSoundOnPowerModel"))
    }

    /// Whether Power `id` can be used in the clone: its behaviours are built, or it places a tower
    /// the clone simulates.
    pub fn power_usable(&self, id: &str, behaviors: &serde_json::Value) -> bool {
        Self::power_supported(behaviors) || self.power_tower_defs.contains_key(id)
    }

    /// Activates Power `id` (its game/powers.json behaviours) at `at` (game frame); false when it
    /// can't be used. Not modelled: CreateEffectOnPower (the full-screen effects) and
    /// CreateSoundOnPower.
    /// Whether `use_power` would take Power `id` at `at` (its checks, nothing done).
    pub fn power_ok(&self, id: &str, behaviors: &serde_json::Value, at: [f32; 2]) -> bool {
        if let Some(&def) = self.power_tower_defs.get(id) {
            return self.can_place(def, at);
        }
        if !Self::power_supported(behaviors) {
            return false;
        }
        let track = behaviors.as_array().into_iter().flatten()
            .any(|b| matches!(b["type"].as_str(), Some("RoadSpikesModel" | "GlueTrapModel" | "MoabMineModel" | "CamoTrapModel")));
        !track || self.track_power_spot(at)
    }

    /// UnityToSimulation.ActivatePower: the Power waits for the next step and acts at its start
    /// (recordings pending/powers, all nine exact that way); false when it can't be used.
    pub fn queue_power(&mut self, id: &str, behaviors: &serde_json::Value, at: [f32; 2]) -> bool {
        if !self.power_ok(id, behaviors, at) {
            return false;
        }
        let slot = self.coop_wallets.as_ref().and_then(|w| w.actor);
        self.queued_powers.push((id.to_string(), behaviors.clone(), at, slot));
        true
    }

    pub fn use_power(&mut self, id: &str, behaviors: &serde_json::Value, at: [f32; 2]) -> bool {
        // A tower Power (PowerManager.GetPowerTowerFromId @0x180f383a0): its TowerModel placed free
        // where a tower of it may go. HYPOTHESIS P-POWERTOWERPLACE: Power.CheckLocation is the tower's
        // own placement rule (Game::place).
        if let Some(&def) = self.power_tower_defs.get(id) {
            let placed = self.place(def, at);
            if placed {
                self.power_fx(behaviors, at);
                self.power_tower_placed(def);
            }
            return placed;
        }
        if !Self::power_supported(behaviors) {
            return false;
        }
        let track = behaviors.as_array().into_iter().flatten()
            .any(|b| matches!(b["type"].as_str(), Some("RoadSpikesModel" | "GlueTrapModel" | "MoabMineModel" | "CamoTrapModel")));
        if track && !self.track_power_spot(at) {
            return false;
        }
        self.power_fx(behaviors, at);
        for b in behaviors.as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("DamageAllModel") => self.damage_all(b["amount"].as_f64().unwrap_or(0.0) as f32),
                Some("MonkeyBoostModel") => {
                    // MonkeyBoostModel.ctor (@0x181105d30): durationFrames = (int)(duration x 60).
                    let frames = (b["duration"].as_f64().unwrap_or(0.0) as f32 * 60.0) as i64;
                    self.monkey_boost(b["rateScale"].as_f64().unwrap_or(1.0) as f32, frames);
                }
                // Thrive.Activate (@0x180f42a60): roundsLeft 2 and an IncreaseBloonWorthSimBehavior
                // on the simulation. Not modelled: its ThriveModel mutator on the towers (no
                // Mutate of its own).
                Some("ThriveModel") => {
                    let scale = b["increaseBloonWorthSimBehaviorModel"]["cashScale"].as_f64().or(b["cashScale"].as_f64()).unwrap_or(1.0);
                    self.thrives.push((2, scale as f32));
                }
                // CashDrop.Activate (@0x180f312d0): its projectileModel (a collectable crate, CashModel
                // 2500) made at the spot (terrain height), owned by the player, rotation 0. Picked up
                // like bananas (collect_cash). Not modelled: PickupModel.delay.
                // DartTime.Activate (@0x180f32170): for (int)(duration x 60) frames, endFrame = now + that.
                Some("DartTimeModel") => {
                    let frames = (b["duration"].as_f64().unwrap_or(0.0) as f32 * 60.0) as i64;
                    let (bloon, tower) = (b["bloonSpeed"].as_f64().unwrap_or(1.0) as f32, b["towerAttackSpeed"].as_f64().unwrap_or(1.0) as f32);
                    self.dart_time = Some((self.round_clock + frames, bloon, tower));
                    for i in 0..self.bloons.len() {
                        self.dart_time_slow(i, frames as f32, bloon);
                    }
                }
                // TrackPower.CreateProjectile (@0x180f43420, as RoadSpikes / GlueTrap / MoabMine /
                // CamoTrap.Activate): its projectileModel at the spot, owned by the player. Not
                // modelled: the segment's height and the projectile's power flag (+0x1a5).
                Some("CashDropModel" | "RoadSpikesModel" | "GlueTrapModel" | "MoabMineModel" | "CamoTrapModel") => {
                    let Some(proj) = self.power_projectiles.get(id).cloned() else { return false };
                    let single = Self::single_emission();
                    // Co-op: owned by the player who used it, so its cash goes to them.
                    let owner = self.power_owner();
                    self.emit(&Origin::Tower, at, 0.0, &single, &proj, None, [0; 3], owner);
                }
                _ => {}
            }
        }
        true
    }

    /// CreateEffectOnPowerModel (a Power's game/powers.json behaviour): its effectModel's assetId
    /// (a particle effect under effects/) plays once the Power is used, at the spot the Power
    /// went, or where `useCenterPosition` says the screen centre (the camera looks at the world
    /// origin on every map). Display only: it queues in `place_fx`, which the sim never reads.
    /// Not modelled: the effect's lifespan / fullscreen scaling (the effect plays its own length).
    fn power_fx(&mut self, behaviors: &serde_json::Value, at: [f32; 2]) {
        for b in behaviors.as_array().into_iter().flatten() {
            if b["type"].as_str() != Some("CreateEffectOnPowerModel") {
                continue;
            }
            let em = &b["effectModel"];
            let Some(name) = em["assetId"].as_str().filter(|n| !n.is_empty()) else { continue };
            let centre = em["useCenterPosition"].as_bool().unwrap_or(false);
            let scale = em["scale"].as_f64().unwrap_or(1.0) as f32;
            self.place_fx.push((if centre { [0.0, 0.0] } else { at }, name.to_string(), scale));
        }
    }

    /// One projectile where it is made (TrackPower.CreateProjectile's; also `mod_spawn`'s).
    pub(crate) fn single_emission() -> Emission {
        Emission { track_exit: None, at_tower: false, kind: "Single".into(), adora_between: None, cone: 0.0, main_rot: false, line_grow: None, line_end: None, line_target_end: false, line_initial: None, line_fx: None, eject_random: 0.0, use_speed: false, speed_min: 1.0, speed_max: 1.0, count: 1, angle: 0.0, spread: 0.0, offset_start: 0.0, target_spread: 0.0, markers: Vec::new(), secondary: None, random_angle: 0.0, offset: 0.0, dir_off: None, arc_off: None, line_plain: false, line_tower_rot: false, line_ignore_blockers: false, line_from_target: None, pool_every: 0, with_tower: true, air_rot: false, proj_rot: false, towards: false, over_time: None, supply: Vec::new(), closest: Vec::new()}
    }

    /// DamageAll.Activate (@0x180f31f00): Bloon.Damage(amount) on every bloon in the factory
    /// list, distributed to children (no override); children made on the way aren't in the list.
    fn damage_all(&mut self, amount: f32) {
        let ids: Vec<u64> = self.bloons.iter().map(|b| b.id).collect();
        for id in ids {
            self.mod_damage_bloon(id, None, amount as i32);
        }
    }

    /// TrackPower.CheckLocation (VERIFIED-DECOMP @0x180f43250): PathManager.GetPathSegmentsInRange
    /// (@0x180f6ba10, radius 5.0 from .rdata 0x183e4fd48, its 4th argument true) finds a segment:
    /// every path but a hidden inactive one, each segment that Path.IsSegmentInRange
    /// (@0x180f6fa50) passes: canTargetSegment, not bloonsInvulnerable (nor both invulnerable
    /// flags), and its `point` closer than the radius (DistanceSquared < r^2: the segment's
    /// point, not the line between points). Inactive paths' segments (`idle_segs`) carry no
    /// invulnerable flags here (none on the maps that have them).
    pub(super) fn track_power_spot(&self, c: [f32; 2]) -> bool {
        let r2 = 5.0f32 * 5.0;
        let near = |p: &[f32; 2]| { let (dx, dy) = (p[0] - c[0], p[1] - c[1]); dx * dx + dy * dy < r2 };
        for (pi, segs) in self.track_segs.iter().enumerate() {
            for (k, p) in segs.iter().enumerate() {
                let ok = self.track_seg_ok.get(pi).and_then(|v| v.get(k)).copied().unwrap_or(true);
                let inv = self.track_seg_inv.get(pi).and_then(|v| v.get(k)).copied().unwrap_or(0);
                if ok && inv & 1 == 0 && near(p) {
                    return true;
                }
            }
        }
        self.idle_segs.iter().any(|(_, segs, ok)| segs.iter().enumerate().any(|(k, p)| ok.get(k).copied().unwrap_or(true) && near(p)))
    }

    /// MonkeyBoost.Activate (@0x180f34c60): every tower gets the MonkeyBoost mutator, sub-towers
    /// included (Tower.AddMutatorIncludeSubTowers), for durationFrames: its weapons' rate x
    /// rateScale. Towers placed later don't get it. Timed like Vigilante's TimedMutator
    /// (`round_clock` - start < durationFrames). HYPOTHESIS P-BOOSTREPLACE: a second boost
    /// replaces the first (one mutator id). Not on Paragons nor their sub-towers:
    /// Tower.AddMutatorIncludeSubTowers / AddMutator (VERIFIED-DECOMP @0x180c0a1c0 / @0x180c0a530)
    /// return for a tower IsParentTowerAParagonRecursive unless the mutator isArtifactMutator.
    fn monkey_boost(&mut self, scale: f32, frames: i64) {
        let at = self.round_clock;
        self.power_boosts.retain(|b| at - b.1 < b.2);
        for t in 0..self.towers.len() {
            if self.paragon_rooted(t) {
                continue;
            }
            let id = self.towers[t].id;
            self.power_boosts.retain(|b| b.0 != id);
            self.power_boosts.push((id, at, frames, scale));
        }
    }

    /// The frames Dart Time has left (DartTime.Process @0x180f32900 ends it at endFrame).
    pub(super) fn dart_time_left(&self) -> Option<(i64, f32, f32)> {
        self.dart_time.map(|(end, b, t)| (end - self.round_clock, b, t)).filter(|d| d.0 > 0)
    }

    /// TowerTimeSlowMutatorClass.Mutate (@0x1811138a0) on every tower (and, DartTime.TowerCreated,
    /// any placed while it runs): each WeaponModel's rate x 1 / towerAttackSpeed. Not modelled:
    /// animationSpeed x towerAttackSpeed (display) and the Heli / Path / Fighter movement speeds x
    /// towerAttackSpeed. HYPOTHESIS P-DARTTIMESUB: the TowerCreated exceptions (Paragon children)
    /// don't apply.
    pub(super) fn dart_time_rate(&self) -> f32 {
        self.dart_time_left().map_or(1.0, |(_, _, t)| 1.0 / t)
    }

    /// BloonTimeSlowMutatorClass.Mutate (@0x1810fd010) on bloon `i`: BloonModel.speed x bloonSpeed, a
    /// mutator of its own (so it multiplies with other slows). Not modelled: GrowModel's +0x28 /
    /// bloonSpeed (regrow) and the DartTimeBloonBehaviorModel it adds.
    fn dart_time_slow(&mut self, i: usize, frames: f32, speed: f32) {
        let added = self.sim_elapsed;
        self.bloons[i].effects.push(Effect { glue: 0, src: 0, overlay: Default::default(), seq: 0, kind: EffectKind::Slow { mult: speed, glue: 0, bonus: 0.0, tm: None }, id: "DartTime".into(), frames_left: frames, total: frames,
            added, layers: u32::MAX, owner: 0, distribute: (true, false), keep: false });
    }

    /// DartTime.BloonSpawned (@0x180f326e0): a new bloon gets the slow for the frames left.
    pub(super) fn dart_time_spawned(&mut self) {
        if let Some((left, speed, _)) = self.dart_time_left() {
            let i = self.bloons.len() - 1;
            self.dart_time_slow(i, left as f32, speed);
        }
    }

    /// Thrive.OnRoundStart (@0x180f42ee0): roundsLeft - 1; at 0 its mutator and sim behaviour go.
    pub(super) fn thrive_round_start(&mut self) {
        for t in &mut self.thrives {
            t.0 -= 1;
        }
        self.thrives.retain(|t| t.0 > 0);
    }

    /// Simulation.GetCashModifierFromSimBehaviors (@0x180b46ae0): 1 + each sim behaviour's
    /// cashScale - 1, an isUnique one (Thrive's) counted once per name.
    pub(super) fn sim_cash_modifier(&self) -> f64 {
        self.thrives.first().map_or(1.0, |t| 1.0 + (t.1 - 1.0)) as f64
    }

    /// TechBotLinkModel's static lists (.cctor VERIFIED-DISASM @0x181605090): baseIds a Tech Bot
    /// never links, ability displayNames it never uses, and two more it skips unless forced.
    const TECH_BANNED_TOWERS: [&'static str; 3] = ["TechBot", "DungeonStatue", "AmbushBot"];
    const TECH_BANNED_ABILITIES: [&'static str; 18] = ["Redeploy", "Blood Sacrifice", "Vine Rupture", "Door Gunner", "Deploy", "Darkshift",
        "ChampionDarkshift", "Emergency Unlock", "Spirit Walk", "Transform Ability", "Teleport", "LeapingSmash", "Link", "Unlink",
        "Ambush Tech", "HovercraftDeploy", "HovercraftDoorGunner", "ComortaratedStrike"];

    /// AbilityModel.IsPassive (VERIFIED-DECOMP @0x1815ba810): activateOnLeak, activateOnPreLeak,
    /// activateOnLivesLost or activateOnRoundEnd.
    fn ability_passive(a: &crate::data::Ability) -> bool {
        a.on_leak || a.pre_leak || a.on_lives_lost || a.round_end
    }

    /// The co-op slot that owns tower `t` (Tower.owner; None in single player).
    fn tower_slot(&self, t: usize) -> Option<u8> {
        self.coop_wallets.as_ref().and_then(|w| w.owners.get(&self.towers[t].id).copied())
    }

    /// TechBotLink.DoesTowerHaveValidAbilities (VERIFIED-DECOMP @0x1811951f0): an ability not in
    /// the banned names and not passive (RootObject.IsPaused never holds in the clone).
    fn tech_valid_abilities(&self, t: usize) -> bool {
        self.tier(t).is_some_and(|tr| tr.abilities.iter().any(|a| !Self::TECH_BANNED_ABILITIES.contains(&a.name.as_str()) && !Self::ability_passive(a)))
    }

    /// TechBotLink.IsBanned (VERIFIED-DECOMP @0x181196440): tower `t` can't be linked by Tech Bot
    /// `tb`: another player's, a banned baseId, one with a TowerExpire, linked to another Tech Bot,
    /// or without an ability it could use.
    pub fn tech_link_banned(&self, tb: usize, t: usize) -> bool {
        let Some(tw) = self.towers.get(t) else { return true };
        if self.tower_slot(t) != self.tower_slot(tb) || Self::TECH_BANNED_TOWERS.contains(&self.tower_defs[tw.def].0.as_str()) {
            return true;
        }
        if tw.sub.as_ref().is_some_and(|s| s.spec.expires) {
            return true;
        }
        // IsTowerLinkedToOtherTechbot (VERIFIED-DECOMP @0x1811965c0).
        let (tb_id, id) = (self.towers[tb].id, tw.id);
        if self.tech_links.iter().any(|l| l.0 != tb_id && l.1.contains(&id) && self.towers.iter().any(|t| t.id == l.0)) {
            return true;
        }
        !self.tech_valid_abilities(t)
    }

    /// The Tech Bot's Link / Unlink on tower `target` (TechBotLink.Activate @0x181194b80 ->
    /// LinkTower @0x181196bd0; TechBotUnlink.Activate @0x18119b540 -> UnlinkTower @0x18119a5d0,
    /// VERIFIED-DECOMP). Link: not one already linked, not banned, not the Tech Bot itself; at
    /// linkedTowerMax the first linked goes first. False if nothing changed.
    pub(super) fn tech_link_ability(&mut self, tb: usize, a: &crate::data::Ability, target: usize) -> bool {
        let (tb_id, id) = (self.towers[tb].id, self.towers[target].id);
        if self.tech_links.iter().all(|l| l.0 != tb_id) {
            self.tech_links.push((tb_id, Vec::new(), None));
        }
        let banned = a.tech_link.is_some() && (tb == target || self.tech_link_banned(tb, target));
        let k = self.tech_links.iter().position(|l| l.0 == tb_id).unwrap();
        let links = &mut self.tech_links[k].1;
        if let Some(tl) = &a.tech_link {
            if links.contains(&id) || banned {
                return false;
            }
            if links.len() >= tl.max.max(1) {
                links.remove(0);
            }
            links.push(id);
            true
        } else if a.tech_unlink {
            let before = links.len();
            links.retain(|&x| x != id);
            before != links.len()
        } else {
            false
        }
    }

    /// Ambush Tech (AmbushTech.ApplyCustomInputData / Activate / CreateZone, VERIFIED-DECOMP
    /// @0x181146470 / @0x181146350): its zone at the picked point. Only a Tech Bot whose Link has
    /// ambushTechActive reads it (TechBotLink.Process); the base Tech Bot's hasn't.
    pub(super) fn tech_ambush(&mut self, tb: usize, p: [f32; 2]) {
        let tb_id = self.towers[tb].id;
        match self.tech_links.iter_mut().find(|l| l.0 == tb_id) {
            Some(l) => l.2 = Some(p),
            None => self.tech_links.push((tb_id, Vec::new(), Some(p))),
        }
    }

    /// Bloons in a tower zone round `p` (Zoned<T>.IsInZone, VERIFIED-DECOMP @0x1829aaf70: 2D
    /// distance^2 <= radius^2). HYPOTHESIS P-AMBUSHZONE: AmbushTech's bloon zone counts every bloon
    /// on the map that way (no filter in CreateZone @0x181146560).
    fn bloons_in_zone(&self, p: [f32; 2], r: f32) -> usize {
        self.bloons.iter().filter(|b| (b.pos[0] - p[0]) * (b.pos[0] - p[0]) + (b.pos[1] - p[1]) * (b.pos[1] - p[1]) <= r * r).count()
    }

    /// The Link ability of Tech Bot `tb` (its TechBotLinkModel and the Prime's link behaviours).
    fn tech_link_of(&self, tb: usize) -> Option<crate::data::Ability> {
        self.tier(tb)?.abilities.iter().find(|a| a.tech_link.is_some()).cloned()
    }

    /// The Tech Bot whose links hold tower `t` (one at most: IsTowerLinkedToOtherTechbot).
    fn tech_linker(&self, t: usize) -> Option<usize> {
        let id = self.towers[t].id;
        let l = self.tech_links.iter().find(|l| l.1.contains(&id))?;
        self.towers.iter().position(|x| x.id == l.0)
    }

    /// TechLinkCooldownScale's mutator on tower `t` (MutatorTower.Mutate @0x18118ac80: every
    /// AbilityModel.cooldownSpeedScale + abilityCooldownSpeedScale - 1): the added scale.
    pub(super) fn tech_cd_scale(&self, t: usize) -> f32 {
        if env_flag!("RRBTD6_NO_TECHPRIME") {
            return 0.0;
        }
        self.tech_linker(t).and_then(|tb| self.tech_link_of(tb)?.tech_cd_scale).map_or(0.0, |s| s - 1.0)
    }

    /// Tower `t`'s Tech Bot Prime damage mutators: (TechLinkAbilityProjectileDamage's multiplier on
    /// its abilities' projectiles, TechLinkActivateTowerDamage's on all its projectiles this frame).
    pub(super) fn tech_mods(&self, t: usize) -> (f32, f32) {
        if env_flag!("RRBTD6_NO_TECHPRIME") {
            return (1.0, 1.0);
        }
        let Some(la) = self.tech_linker(t).and_then(|tb| self.tech_link_of(tb)) else { return (1.0, 1.0) };
        let x2 = match (la.tech_tower_damage, self.towers[t].tech_x2_at) {
            (Some(m), Some(at)) if at == self.sim_elapsed => m,
            _ => 1.0,
        };
        (la.tech_ability_damage.unwrap_or(1.0), x2)
    }

    /// Ability `a` of tower `t` with the Link's damage mutators on its projectiles (None: none).
    pub(super) fn tech_mutate_ability(&self, t: usize, a: &crate::data::Ability) -> Option<crate::data::Ability> {
        if self.tech_links.is_empty() {
            return None;
        }
        let (ad, x2) = self.tech_mods(t);
        if ad == 1.0 && x2 == 1.0 {
            return None;
        }
        let mut a = a.clone();
        for aa in &mut a.activate {
            for at in &mut aa.attacks {
                for w in &mut at.weapons {
                    tech_proj_mod(&mut w.projectile, ad * x2);
                }
            }
        }
        Some(a)
    }

    /// The Link zone of Tech Bot `tb` (zoneActive; Zoned<T>.Process, VERIFIED-DECOMP @0x1829ab3a0):
    /// range TowerModel.range (<Initialise>b__18_0 @0x18119a270), Filter @0x1811953f0: not banned
    /// (IsBanned), not the Tech Bot; members leave, then new ones enter in tower order, appended.
    /// HYPOTHESIS P-TECHZONETIME: updated at the start of the Tech Bot's turn.
    fn tech_zone_update(&mut self, tb: usize, on: bool) {
        if !on {
            self.towers[tb].tech_zone.clear();
            return;
        }
        let (p, r) = (self.towers[tb].pos, self.range(tb));
        let inside = |g: &Self, o: usize| {
            let q = g.towers[o].pos;
            o != tb && g.towers[o].sub.is_none() && (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]) <= r * r && !g.tech_link_banned(tb, o)
        };
        let mut list = std::mem::take(&mut self.towers[tb].tech_zone);
        list.retain(|id| self.towers.iter().position(|x| x.id == *id).is_some_and(|o| inside(self, o)));
        for o in 0..self.towers.len() {
            if inside(self, o) && !list.contains(&self.towers[o].id) {
                list.push(self.towers[o].id);
            }
        }
        self.towers[tb].tech_zone = list;
    }

    /// TechBotLink.ProcessLinkedTower (VERIFIED-DECOMP @0x181198c10): tower `lt`'s abilities in
    /// order, not a banned name, passive or active, through TryActivateLinkedAbility.
    fn tech_process_linked(&mut self, tb: usize, lt: usize, force: bool) {
        let Some(abs) = self.tier(lt).map(|tr| tr.abilities.clone()) else { return };
        for a in abs.iter() {
            if Self::TECH_BANNED_ABILITIES.contains(&a.name.as_str()) || Self::ability_passive(a) || self.ability_active(lt, a) {
                continue;
            }
            // (Abilities taking a point or a tower aren't driven by the clone's links.)
            if a.overclock.is_some() || a.place_at.is_some() || a.darkshift.is_some() || a.tech_link.is_some() || a.tech_unlink || a.ambush_radius.is_some() {
                continue;
            }
            self.tech_try_activate(tb, lt, &a.name, force);
        }
    }

    /// TechBotLink.TryActivateLinkedAbility (VERIFIED-DECOMP @0x181199cf0): Ability.IsReady (or
    /// `force`: ClearCooldown), then the "tech bot activated" event (TechLinkTriggerUnlinkedAbility,
    /// then TechLinkActivateTowerDamage) before Ability.Activate.
    fn tech_try_activate(&mut self, tb: usize, lt: usize, name: &str, force: bool) -> bool {
        let Some(a) = self.tier(lt).and_then(|tr| tr.abilities.iter().find(|x| x.name == name)).cloned() else { return false };
        if self.ability_active(lt, &a) {
            return false;
        }
        let ready = self.towers[lt].ability_cd.get(name).copied().unwrap_or(0.0) <= 0.0 && self.ability_ready(lt, &a);
        if !force && !ready {
            return false;
        }
        if force {
            self.towers[lt].ability_cd.insert(name.to_string(), 0.0);
        }
        if !env_flag!("RRBTD6_NO_TECHPRIME") {
            self.tech_activated(tb, lt, name);
        }
        let lt = self.towers.iter().position(|x| x.id == self.towers[lt].id).unwrap_or(lt);
        self.ability_on_tower_ex(lt, name, force)
    }

    /// TechLinkTriggerUnlinkedAbility.LinkDuplicateTowers (VERIFIED-DECOMP @0x18119ed10 /
    /// TryAddLinkableAbility @0x18119f6d0): for each tower x each linked tower of `tb`: same baseId,
    /// same owner, not linked, not banned, with abilities named as the linked one's: (tower, names).
    /// HYPOTHESIS P-TECHDUP: worked out when used, equal to the game's cache kept on tower changes.
    fn tech_duplicates(&self, tb: usize) -> Vec<(u64, Vec<String>)> {
        let tb_id = self.towers[tb].id;
        let Some(links) = self.tech_links.iter().find(|l| l.0 == tb_id).map(|l| l.1.clone()) else { return Vec::new() };
        let mut out: Vec<(u64, Vec<String>)> = Vec::new();
        for c in 0..self.towers.len() {
            let cid = self.towers[c].id;
            if links.contains(&cid) || c == tb || out.iter().any(|x| x.0 == cid) {
                continue;
            }
            for lid in &links {
                let Some(l) = self.towers.iter().position(|x| x.id == *lid) else { continue };
                if self.towers[l].def != self.towers[c].def || self.tower_slot(l) != self.tower_slot(c) || self.tech_link_banned(tb, c) {
                    continue;
                }
                let names: Vec<String> = self.tier(l).map(|tr| tr.abilities.iter()
                    .filter(|a| !Self::TECH_BANNED_ABILITIES.contains(&a.name.as_str()) && !Self::ability_passive(a))
                    .map(|a| a.name.clone()).collect()).unwrap_or_default();
                let mine: Vec<String> = self.tier(c).map(|tr| tr.abilities.iter().filter(|a| names.contains(&a.name)).map(|a| a.name.clone()).collect()).unwrap_or_default();
                if !mine.is_empty() {
                    out.push((cid, mine));
                    break;
                }
            }
        }
        out
    }

    /// The "tech bot activated" event of Tech Bot `tb` for tower `lt`'s ability.
    /// TechLinkTriggerUnlinkedAbility.OnTechBotActivated (VERIFIED-DECOMP @0x18119f1d0): unless `lt`
    /// is one of the duplicates, each duplicate (alive) tries its matching abilities (not forced).
    /// TechLinkActivateTowerDamage.Activate (VERIFIED-DECOMP @0x18119d220): `lt` linked: the x2
    /// mutator unless already activated this frame (its lifespanFrames 0: one frame; HYPOTHESIS
    /// P-TECHX2: on what the tower makes in that frame); lastActive = now.
    fn tech_activated(&mut self, tb: usize, lt: usize, _name: &str) {
        let Some(la) = self.tech_link_of(tb) else { return };
        let lt_id = self.towers[lt].id;
        if la.tech_trigger_unlinked {
            let dups = self.tech_duplicates(tb);
            if !dups.iter().any(|d| d.0 == lt_id) {
                for (cid, names) in dups {
                    for n in names {
                        let Some(c) = self.towers.iter().position(|x| x.id == cid) else { break };
                        self.tech_try_activate(tb, c, &n, false);
                    }
                }
            }
        }
        if la.tech_tower_damage.is_some() {
            let tb_id = self.towers[tb].id;
            let linked = self.tech_links.iter().any(|l| l.0 == tb_id && l.1.contains(&lt_id));
            if linked {
                let now = self.sim_elapsed;
                let Some(tb) = self.towers.iter().position(|x| x.id == tb_id) else { return };
                if self.towers[tb].tech_x2_last != Some(now) {
                    if let Some(l) = self.towers.iter().position(|x| x.id == lt_id) {
                        self.towers[l].tech_x2_at = Some(now);
                    }
                }
                self.towers[tb].tech_x2_last = Some(now);
            }
        }
    }

    /// TechBotLink.Process (VERIFIED-DECOMP @0x181198f50) in Tech Bot `tb`'s turn (RRBTD6_NO_TECHBOT:
    /// links do nothing): manual mode (ActivateTechBot.CanAbilityFire false) stops it; with
    /// ambushTechActive, its own Ambush Tech zone with no bloon, or ambush bots none of whose zones
    /// holds one (TechAmbushBotSpawner.CanFireAbility @0x1810d1a70), stops it; then each linked
    /// tower (gone ones unlinked) and, with activateInRadius, each Link zone tower goes through
    /// ProcessLinkedTower. TechLinkActivateRadius.Process (cooldown cuts) and the spawner first.
    pub(super) fn tech_bot_turn(&mut self, tb: usize) {
        if env_flag!("RRBTD6_NO_TECHBOT") {
            return;
        }
        let Some(la) = self.tech_link_of(tb) else { return };
        let tl = la.tech_link.clone().unwrap();
        self.tech_spawner_turn(tb);
        self.go_go_process(tb);
        self.tech_zone_update(tb, tl.zone);
        let tb_id = self.towers[tb].id;
        let Some(k) = self.tech_links.iter().position(|l| l.0 == tb_id) else { return };
        let ids = self.tech_links[k].1.clone();
        let alive: Vec<u64> = ids.iter().copied().filter(|id| self.towers.iter().any(|t| t.id == *id)).collect();
        if alive.len() != ids.len() {
            self.tech_links[k].1 = alive.clone();
        }
        if self.towers[tb].tech_manual && self.tier(tb).is_some_and(|tr| tr.abilities.iter().any(|a| a.activate_tech)) {
            return;
        }
        if tl.ambush {
            let own = self.tier(tb).and_then(|tr| tr.abilities.iter().find_map(|a| a.ambush_radius));
            if let (Some(r), Some(p)) = (own, self.tech_links[k].2) {
                if self.bloons_in_zone(p, r) == 0 {
                    return;
                }
            }
            if let Some(sp) = self.tier(tb).and_then(|tr| tr.ambush_spawner.clone()) {
                let bots = self.towers[tb].tech_bots.clone();
                if !bots.is_empty() && !bots.iter().any(|id| self.towers.iter().find(|x| x.id == *id).is_some_and(|b| self.bloons_in_zone(b.pos, sp.radius) > 0)) {
                    return;
                }
            }
        }
        for id in alive {
            let Some(lt) = self.towers.iter().position(|t| t.id == id) else { continue };
            let Some(tb) = self.towers.iter().position(|t| t.id == tb_id) else { return };
            self.tech_process_linked(tb, lt, false);
        }
        if tl.zone && tl.in_radius {
            let Some(tb) = self.towers.iter().position(|t| t.id == tb_id) else { return };
            for id in self.towers[tb].tech_zone.clone() {
                let Some(zt) = self.towers.iter().position(|t| t.id == id) else { continue };
                let Some(tb) = self.towers.iter().position(|t| t.id == tb_id) else { return };
                self.tech_process_linked(tb, zt, false);
            }
        }
    }

    /// TechAmbushBotSpawner.Process / CreateSubtower (VERIFIED-DECOMP @0x1810d3030 / @0x1810d1c90):
    /// a pending spawn makes an AmbushBot sub-tower at the picked point (at the limit the oldest
    /// goes first: Simulation.DestroyTower), its Ambush Tech zone round it; bots gone are dropped
    /// (CheckBotDestroyed).
    fn tech_spawner_turn(&mut self, tb: usize) {
        let Some(sp) = self.tier(tb).and_then(|tr| tr.ambush_spawner.clone()) else { return };
        let ids: Vec<u64> = self.towers[tb].tech_bots.iter().copied().filter(|id| self.towers.iter().any(|x| x.id == *id) && !self.doomed_towers.contains(id)).collect();
        self.towers[tb].tech_bots = ids;
        let Some(p) = self.towers[tb].tech_spawn.take() else { return };
        if self.towers[tb].tech_bots.len() >= sp.limit.max(1) {
            let old = self.towers[tb].tech_bots.remove(0);
            self.doomed_towers.push(old);
        }
        let parent = self.towers[tb].id;
        let n = self.towers.len();
        self.spawn_sub(sp.bot.clone(), p, parent, false);
        if self.towers.len() > n {
            let id = self.towers[n].id;
            let tb = self.towers.iter().position(|x| x.id == parent).unwrap_or(tb);
            self.towers[tb].tech_bots.push(id);
        }
    }

    /// TechAmbushBotSpawner.ApplyCustomInputData (VERIFIED-DECOMP @0x1810d19b0): the TSM's action
    /// button point: selectTargetModeActive, shouldSpawnBot, targetPosition. False without a spawner.
    pub fn tech_spawn_at(&mut self, t: usize, p: [f32; 2]) -> bool {
        if self.tier(t).and_then(|tr| tr.ambush_spawner.as_ref()).is_none() {
            return false;
        }
        let tw = &mut self.towers[t];
        tw.tech_select = true;
        tw.tech_spawn = Some(p);
        true
    }

    /// TechBotTriggerToggle.OnTsmThemeAction (VERIFIED-DECOMP @0x1810dd900): "ManualFire" / "AutoFire".
    pub fn tech_set_manual(&mut self, t: usize, manual: bool) -> bool {
        if !self.tier(t).is_some_and(|tr| tr.tech_toggle) {
            return false;
        }
        self.towers[t].tech_manual = manual;
        true
    }

    /// ActivateTechBot.Activate (VERIFIED-DECOMP @0x181143f60): every linked tower, then every Link
    /// zone tower (not the Tech Bot, alive): its abilities through TryActivateLinkedAbility (not
    /// forced). No ambush gate.
    pub(super) fn activate_tech_bot(&mut self, tb: usize) {
        let tb_id = self.towers[tb].id;
        let links = self.tech_links.iter().find(|l| l.0 == tb_id).map(|l| l.1.clone()).unwrap_or_default();
        let zone = self.towers[tb].tech_zone.clone();
        for id in links.into_iter().chain(zone) {
            let (Some(lt), Some(tb)) = (self.towers.iter().position(|t| t.id == id), self.towers.iter().position(|t| t.id == tb_id)) else { continue };
            if lt != tb {
                self.tech_process_linked(tb, lt, false);
            }
        }
    }

    /// "Go Go Go Send It" (TechLinkActivateRadius.Activate, VERIFIED-DECOMP @0x18119c870): each Link
    /// zone tower's abilities (not banned, passive or active): r = syncedRandom.Next(100) first, then
    /// TryActivateLinkedAbility forced; r < towersSkipCooldownPercent and it fired: no cooldown.
    pub(super) fn go_go_activate(&mut self, tb: usize, a: &crate::data::Ability) {
        let Some(gg) = a.go_go else { return };
        let tb_id = self.towers[tb].id;
        for id in self.towers[tb].tech_zone.clone() {
            let Some(zt) = self.towers.iter().position(|t| t.id == id) else { continue };
            let Some(abs) = self.tier(zt).map(|tr| tr.abilities.clone()) else { continue };
            for x in abs.iter() {
                if Self::TECH_BANNED_ABILITIES.contains(&x.name.as_str()) || Self::ability_passive(x) || self.ability_active(zt, x) {
                    continue;
                }
                if x.overclock.is_some() || x.place_at.is_some() || x.darkshift.is_some() || x.tech_link.is_some() || x.tech_unlink || x.ambush_radius.is_some() {
                    continue;
                }
                let r = self.synced_range(0, 100);
                let (Some(zt), Some(tb)) = (self.towers.iter().position(|t| t.id == id), self.towers.iter().position(|t| t.id == tb_id)) else { break };
                let ok = self.tech_try_activate(tb, zt, &x.name, true);
                if ok && (r as f32) < gg.skip {
                    if let Some(zt) = self.towers.iter().position(|t| t.id == id) {
                        self.towers[zt].ability_cd.insert(x.name.clone(), 0.0);
                    }
                }
            }
        }
    }

    /// TechLinkActivateRadius.Process / TryReduceLinkedCooldowns (VERIFIED-DECOMP @0x18119cdc0 /
    /// @0x18119ce50), Tech Bot `tb` with "Go Go Go Send It": while it has links, once more than
    /// timer x 60 frames (cooldownReductionFrames, 600 on the cloned model) have passed since
    /// lastActive (Initialise: from the start): lastActive = now, r = Next(100); under the chance,
    /// every non-passive ability of every linked tower: cooldown - amount x 60 frames.
    fn go_go_process(&mut self, tb: usize) {
        let Some(gg) = self.tier(tb).and_then(|tr| tr.abilities.iter().find_map(|a| a.go_go)) else {
            self.towers[tb].tech_go_last = None;
            return;
        };
        let now = self.sim_elapsed as i64;
        let last = *self.towers[tb].tech_go_last.get_or_insert(now);
        let tb_id = self.towers[tb].id;
        let links = self.tech_links.iter().find(|l| l.0 == tb_id).map(|l| l.1.clone()).unwrap_or_default();
        if links.is_empty() || ((now - last) as f32) <= gg.timer * FPS {
            return;
        }
        self.towers[tb].tech_go_last = Some(now);
        let r = self.synced_range(0, 100);
        if (r as f32) >= gg.chance {
            return;
        }
        let cut = gg.amount * FPS;
        for id in links {
            let Some(lt) = self.towers.iter().position(|t| t.id == id) else { continue };
            let names: Vec<String> = self.tier(lt).map(|tr| tr.abilities.iter().filter(|a| !Self::ability_passive(a)).map(|a| a.name.clone()).collect()).unwrap_or_default();
            for n in names {
                if let Some(cd) = self.towers[lt].ability_cd.get_mut(&n) {
                    *cd = (*cd - cut).dmax(0.0);
                }
            }
        }
    }

    /// BananaFarmerCamoBananas' zone in Banana Farmer Pro `t`'s turn (RRBTD6_NO_CAMOBANANAS: none):
    /// TowerFilter (VERIFIED-DECOMP @0x18100fe00) takes a Banana Farm while the zone holds fewer
    /// than camoBananaFarmCount or it is already in; TowerEnter / TowerExit (@0x18100fd30 /
    /// @0x18100fdc0) add / remove the CamoBananaMutator. Range: the Pro's TowerModel.range
    /// (@0x180e2e110). Zoned<T>.Process (VERIFIED-DECOMP @0x1829ab3a0, IsInZone @0x1829aaf70): the
    /// gone and out-of-range farms leave first, then new ones enter in tower order (2D distance^2
    /// <= range^2, no footprint, no owner test), appended.
    pub(super) fn camo_bananas_turn(&mut self, t: usize) {
        let Some(n) = self.tier(t).and_then(|tr| tr.camo_bananas.as_ref()).map(|c| c.count as usize) else {
            let id = self.towers[t].id;
            self.camo_farms.retain(|c| c.0 != id);
            return;
        };
        if env_flag!("RRBTD6_NO_CAMOBANANAS") {
            return;
        }
        let (id, p, r) = (self.towers[t].id, self.towers[t].pos, self.range(t));
        let near = |g: &Self, o: usize| {
            let q = g.towers[o].pos;
            g.tower_defs[g.towers[o].def].0 == "BananaFarm" && (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]) <= r * r
        };
        let mut list = self.camo_farms.iter().find(|c| c.0 == id).map(|c| c.1.clone()).unwrap_or_default();
        list.retain(|f| self.towers.iter().position(|x| x.id == *f).is_some_and(|o| near(self, o)));
        for o in 0..self.towers.len() {
            if list.len() >= n {
                break;
            }
            if near(self, o) && !list.contains(&self.towers[o].id) {
                list.push(self.towers[o].id);
            }
        }
        match self.camo_farms.iter_mut().find(|c| c.0 == id) {
            Some(c) => c.1 = list,
            None => self.camo_farms.push((id, list)),
        }
    }

    /// The camo banana weapon farm `t` carries (CamoBananaMutator: isUnique, one however many
    /// Pros take it): the weapon of the first Pro whose zone holds it.
    pub(super) fn camo_banana_weapon(&self, t: usize) -> Option<crate::data::Weapon> {
        let id = self.towers[t].id;
        self.camo_farms.iter().filter(|c| c.1.contains(&id)).find_map(|c| {
            let pro = self.towers.iter().position(|x| x.id == c.0)?;
            self.tier(pro)?.camo_bananas.as_ref().map(|cb| cb.weapon.clone())
        })
    }

    /// The MonkeyBankers whose range holds tower `t` (Filter @0x18106c830: a Banana Farm with a
    /// middle path over 2, no owner test; range TowerModel.range, distance^2 <= range^2 as the
    /// clone's other tower zones), in tower order.
    fn bankers_holding(&self, t: usize) -> Vec<usize> {
        let tw = &self.towers[t];
        if env_flag!("RRBTD6_NO_BANKER") || self.tower_defs[tw.def].0 != "BananaFarm" || tw.tiers[1] <= 2 {
            return Vec::new();
        }
        let p = tw.pos;
        (0..self.towers.len())
            .filter(|&b| b != t && self.tier(b).is_some_and(|tr| tr.banker.is_some()) && {
                let (q, r) = (self.towers[b].pos, self.range(b));
                (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]) <= r * r
            })
            .collect()
    }

    /// The BankIncomeMutators on bank `t` (multipliers, in the order applied): OnTowerEnter
    /// (VERIFIED-DECOMP @0x18106cd60) adds MutatorBase (isUnique) and MutatorStacking (stackCount
    /// bankIncomeMaxStacks), multipliers bankIncomeMultiplierBase / PerStack (get_MutatorBase /
    /// get_MutatorStacking @0x181577ff0 / @0x181578110). Mutable.ApplyMutation (VERIFIED-DECOMP
    /// @0x1812758b0): the unique one once, the stacking one once per banker up to its stackCount.
    pub(super) fn bank_income_mutators(&self, t: usize) -> Vec<f32> {
        let bs = self.bankers_holding(t);
        let Some(bk) = bs.first().and_then(|&b| self.tier(b)?.banker.clone()) else { return Vec::new() };
        let n = bs.len().min(bk.max_stacks.max(1) as usize);
        std::iter::once(bk.mult).chain(bs.iter().take(n).filter_map(|&b| self.tier(b)?.banker.as_ref().map(|x| x.per_stack))).collect()
    }

    /// MonkeyBanker.Process (VERIFIED-DECOMP @0x18106cf70) in banker `t`'s turn: each bank in its
    /// range of the same owner that is full is collected (the banker's cashEarned takes the
    /// balance; Bank.Collect), and a Banana Financier deposits into it again (`banker_deposit`);
    /// then its loansToAdd become loans (Simulation.AddLoan @0x180bee950: rate 0.5, a debt repaid
    /// from half of income, nothing paid out).
    pub(super) fn banker_turn(&mut self, t: usize) {
        let Some(bk) = self.tier(t).and_then(|tr| tr.banker.clone()) else { return };
        if env_flag!("RRBTD6_NO_BANKER") {
            return;
        }
        let me = self.tower_slot(t);
        for o in 0..self.towers.len() {
            if o == t || self.tower_slot(o) != me || !self.bankers_holding(o).contains(&t) {
                continue;
            }
            let Some(cap) = self.tier(o).and_then(|tr| tr.bank.as_ref().map(|b| b.capacity)) else { continue };
            if self.towers[o].bank < cap {
                continue;
            }
            let b = self.towers[o].bank;
            self.towers[t].cash_earned += b as f64;
            self.collect_bank(o);
            if bk.financier {
                self.banker_deposit(t, o);
            }
        }
        let id = self.towers[t].id;
        let loans: Vec<(u64, u64, f32)> = self.banker_loans.iter().filter(|l| l.0 == id).cloned().collect();
        self.banker_loans.retain(|l| l.0 != id);
        for (_, farm, amount) in loans {
            if !self.towers.iter().any(|x| x.id == farm) || amount <= 0.0 {
                continue;
            }
            match self.coop_wallets.is_some() {
                true => {
                    self.coop_save_actor();
                    if let (Some(w), Some(s)) = (self.coop_wallets.as_mut(), me) {
                        w.add_debt(s, amount as f64, 0.5);
                    }
                    self.coop_restore_cash();
                }
                false => {
                    self.debt += amount as f64;
                    self.debt_rate = 0.5;
                }
            }
        }
    }

    /// MonkeyBanker.Deposit (VERIFIED-DECOMP @0x18106c250), Banana Financier `b` into bank `o` (same
    /// owner): min(bankInstaDepositAmount, the player's cash) + min(other bankers holding it x
    /// bankInstaDepositStackAmount, bankInstaDepositMaxStackAmount), into the bank (Bank.DepositCash:
    /// up to the capacity, depositedCash + what went in) and on loansToAdd in full; the player's
    /// cash isn't taken.
    pub(super) fn banker_deposit(&mut self, b: usize, o: usize) {
        let Some(bk) = self.tier(b).and_then(|tr| tr.banker.clone()) else { return };
        let Some(cap) = self.tier(o).and_then(|tr| tr.bank.as_ref().map(|x| x.capacity)) else { return };
        if self.tower_slot(o) != self.tower_slot(b) {
            return;
        }
        let cash = self.cash_for_tower(self.towers[b].id) as f32;
        let mut amount = if bk.deposit <= cash { bk.deposit } else { cash };
        let others = self.bankers_holding(o).into_iter().filter(|&x| x != b).count() as f32;
        let bonus = others * bk.deposit_stack;
        amount += if bonus <= bk.deposit_max { bonus } else { bk.deposit_max };
        if amount <= 0.0 {
            return;
        }
        let tw = &mut self.towers[o];
        let before = tw.bank;
        tw.bank = (before + amount).dmin(cap);
        tw.bank_deposited += tw.bank - before;
        // (loansToAdd is a Dictionary<Tower, float>: loansToAdd[bankTower] = amount.)
        let (bid, oid) = (self.towers[b].id, self.towers[o].id);
        match self.banker_loans.iter_mut().find(|l| l.0 == bid && l.1 == oid) {
            Some(l) => l.2 = amount,
            None => self.banker_loans.push((bid, oid, amount)),
        }
    }

    /// MonkeyBanker.OnTowerUpgraded (VERIFIED-DECOMP @0x18106cee0): a Banana Farm whose middle path
    /// reaches tier 3 gets each Banana Financier's deposit, in range or not.
    pub(super) fn banker_on_upgrade(&mut self, t: usize, path: usize) {
        if path != 1 || self.towers[t].tiers[1] != 3 || self.tower_defs[self.towers[t].def].0 != "BananaFarm" || env_flag!("RRBTD6_NO_BANKER") {
            return;
        }
        for b in 0..self.towers.len() {
            if self.tier(b).is_some_and(|tr| tr.banker.as_ref().is_some_and(|k| k.financier)) {
                self.banker_deposit(b, t);
            }
        }
    }

    /// The regrowPerBanana Banana Farm `t`'s first weapon carries (0: none; RRBTD6_NO_REGROW):
    /// RegrowBananasMutator on it from each Banana Farmer Pro linked to it (the Bureau's strong
    /// one, per 1, else the weak one) and each Bureau whose range holds it (the weak one: zone
    /// TowerFilter @0x181011d10, any Banana Farm; distance^2 <= range^2 as the clone's zones).
    /// The mutators share one isUnique id: Mutable.ApplyMutation (VERIFIED-DECOMP @0x1812758b0,
    /// entries sorted higher priority first) applies the strong one (priority 2) over the weak.
    pub(super) fn regrow_per(&self, t: usize) -> u32 {
        if env_flag!("RRBTD6_NO_REGROW") || self.tower_defs[self.towers[t].def].0 != "BananaFarm" {
            return 0;
        }
        let (id, p) = (self.towers[t].id, self.towers[t].pos);
        let mut per = 0u32;
        for b in 0..self.towers.len() {
            let Some(rg) = self.tier(b).and_then(|tr| tr.regrow.as_ref()) else { continue };
            let weak = rg.per_banana.max(1);
            if self.towers[b].regrow_link == Some(id) {
                let k = if rg.bureau { 1 } else { weak };
                per = if per == 0 { k } else { per.min(k) };
            }
            if rg.bureau && b != t {
                let (q, r) = (self.towers[b].pos, self.range(b));
                if (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]) <= r * r {
                    per = if per == 0 { weak } else { per.min(weak) };
                }
            }
        }
        per
    }

    /// BananaFarmerRegrowBananasWeaponBehavior.GetProjectile (VERIFIED-DECOMP @0x180f8f660) as Banana
    /// Farm `t`'s first weapon emits a pickup that isn't a camo one: countTowardsRegrow + 1; with
    /// regrowPerBanana over 1 and the count under it, the plain banana; else the count less
    /// regrowPerBanana and the regrow variant (true). HYPOTHESIS P-REGROWCOUNT: the behaviour is new
    /// (count 0, Initialise @0x180f8f9c0) whenever the mutator on the farm changes.
    pub(super) fn regrow_emit(&mut self, t: usize) -> bool {
        let per = self.regrow_per(t);
        let st = &mut self.towers[t].regrow_count;
        if st.0 != per {
            *st = (per, 0);
        }
        if per == 0 {
            return false;
        }
        st.1 += 1;
        if per > 1 && st.1 < per {
            return false;
        }
        st.1 -= per;
        true
    }

    /// A projectile made at run time from an existing one (as the lightning splits): a new uid,
    /// cseq, process-list place and pooled object; made now, in this step's phase.
    fn push_clone_projectile(&mut self, mut sp: Projectile) {
        self.next_uid += 1;
        sp.uid = self.next_uid;
        self.create_seq += 1;
        sp.cseq = self.create_seq;
        sp.born = self.sim_elapsed * 4 + self.phase as u64;
        sp.made_at = self.sim_elapsed;
        sp.fresh = true;
        sp.hit = HitSet::default();
        self.proj_list.push(sp.uid);
        self.proj_created += 1;
        let obj = self.proj_pool.pop().unwrap_or_else(|| {
            self.proj_objs += 1;
            self.proj_objs - 1
        });
        self.proj_obj.insert(sp.uid, obj);
        for (fx, k) in &sp.spec.emit_fx {
            self.place_fx.push((sp.pos, fx.clone(), *k));
        }
        self.projectiles.push(sp);
    }

    /// CreateProjectileOnPickup.Pickup (VERIFIED-DECOMP @0x180fcc060) on a regrow banana `pr`
    /// picked up by tower `by` (a CollectCashZone's) or the cursor (None): the RegrowBananaSkin
    /// at the collector's position (useTowerPosition), else the banana's, through
    /// EmissionPositionOffset.OnEmit (VERIFIED-DECOMP @0x180f2aea0): r = 12 + d1 x 8, Vector2.forward
    /// x r turned by d2 x 360 (two synced draws), y - 8 in game space. The skin is a projectile
    /// with no DamageModel (AgeModel 5 s of round time): it collides with nothing (no_checker).
    pub(super) fn regrow_skin(&mut self, pr: &Projectile, by: Option<usize>) {
        if !pr.regrow {
            return;
        }
        let Some(skin) = (0..self.towers.len()).filter_map(|b| self.tier(b)?.regrow.as_ref().map(|r| r.skin.clone())).next() else { return };
        let base = by.filter(|&b| b < self.towers.len()).map_or(pr.pos, |b| self.towers[b].pos);
        let d1 = self.synced_double();
        let r = (20.0f32 - 12.0) * d1 as f32 + 12.0;
        let d2 = self.synced_double();
        let (ox, oy) = offset_turned(0.0, r, d2 as f32 * 360.0);
        let g = [base[0] + ox, -base[1] + oy - 8.0];
        let mut sp = pr.clone();
        let mut spec = (*skin).clone();
        spec.no_checker = true;
        sp.spec = std::sync::Arc::new(spec);
        sp.pos = [g[0], -g[1]];
        sp.prev = sp.pos;
        sp.vel = [0.0, 0.0];
        sp.moving = 0.0;
        sp.arrive_at = None;
        sp.cursor_point = None;
        sp.collect_frames = 0;
        sp.farmer_pickup = false;
        sp.value = 0.0;
        sp.cash_base = 0.0;
        sp.regrow = false;
        sp.age = 0.0;
        sp.frames_left = ((sp.spec.age_lifespan.unwrap_or(sp.spec.lifespan) * FPS) as f64).round_ties_even() as f32;
        let mut orig = pr.clone();
        orig.regrow = false;
        sp.regrow_orig = Some(Box::new(orig));
        self.push_clone_projectile(sp);
    }

    /// CreateProjectileOnExpire.Expired (VERIFIED-DECOMP @0x180fca970) on RegrowBananaSkin `skin`:
    /// the original banana again where the skin lay, with the original's Target, so ArriveAtTarget
    /// (SetTarget @0x180fad7e0) takes it from there to the original landing point; a new
    /// projectile (its AgeModel from 0), PickupModel.delayFrames 60, no regrow of its own.
    pub(super) fn regrow_copy(&mut self, skin: &Projectile, orig: &Projectile) {
        let mut sp = orig.clone();
        let mut spec = (*orig.spec).clone();
        if let Some(c) = spec.cash.as_mut() {
            c.pickup_delay = 60.0;
        }
        sp.spec = std::sync::Arc::new(spec);
        sp.pos = skin.pos;
        sp.prev = skin.pos;
        sp.z = skin.z;
        sp.regrow = false;
        sp.regrow_orig = None;
        sp.cursor_point = None;
        sp.collect_frames = 0;
        sp.farmer_pickup = false;
        sp.age = 0.0;
        sp.vel = [0.0, 0.0];
        sp.moving = 0.0;
        sp.arrive_at = None;
        let l = sp.spec.lifespan;
        let a = sp.spec.age_lifespan.filter(|a| *a > 0.0);
        let ts = ((l * FPS + 0.5) as i32) as f32;
        let af = |a: f32| ((a * FPS) as f64).round_ties_even() as f32;
        sp.frames_left = match a { Some(a) if l > 0.0 => ts.dmin(af(a)), Some(a) => af(a), None => ts };
        if let (Some(target), Some(ar)) = (orig.point_target, sp.spec.arrive.clone()) {
            let now = self.sim_elapsed;
            // (As Weapon.Emit's ArriveAtTarget set-up for a point Target.)
            let t_take = if ar.time > 0.0 {
                ar.time
            } else if ar.alt_speed <= 0.0 {
                0.0
            } else {
                let (dx, dy, dz) = (target[0] - sp.pos[0], target[1] - sp.pos[1], sp.z - orig.arrive_tz);
                (dx * dx + dy * dy + dz * dz).sqrt() / ar.alt_speed
            };
            if t_take >= 0.0 && !ar.samples.is_empty() {
                sp.arrive_at = Some((now, sp.pos, target));
                sp.arrive_z0 = sp.z;
                sp.arrive_tz = orig.arrive_tz;
                sp.arrive_time = t_take;
                let mut k = (t_take * FPS).floor().dmax(1.0);
                while (k * (1.0f32 / 60.0)) / t_take < 1.0 {
                    k += 1.0;
                }
                sp.moving = k + 1.0;
                if ar.expire {
                    sp.frames_left = k;
                }
            } else {
                let n = if ar.time > 0.0 { ar.time * FPS } else { ((target[0] - sp.pos[0]).dhypot(target[1] - sp.pos[1]) / (ar.alt_speed / FPS)).dmax(1.0) };
                sp.vel = [(target[0] - sp.pos[0]) / n, (target[1] - sp.pos[1]) / n];
                sp.moving = n;
                if ar.expire {
                    sp.frames_left = n;
                }
            }
        }
        self.push_clone_projectile(sp);
    }

    /// BananaFarmerRegrowBananas.ApplyCustomInputData (VERIFIED-DECOMP @0x1810101a0): Banana Farmer
    /// Pro `t` links Banana Farm `farm` (any of TowerManager.GetTowersByBaseId(BananaFarm), no owner
    /// test), its old link let go. False when it can't.
    pub fn regrow_link(&mut self, t: usize, farm: usize) -> bool {
        if t >= self.towers.len() || farm >= self.towers.len() || self.tier(t).and_then(|tr| tr.regrow.as_ref()).is_none() || self.tower_defs[self.towers[farm].def].0 != "BananaFarm" {
            return false;
        }
        self.towers[t].regrow_link = Some(self.towers[farm].id);
        true
    }

    /// A Power tower's own behaviours as it's made: TowerExpire's start (the round time now, its
    /// rounds); GainShieldOnAttack.Initialise (VERIFIED-DECOMP @0x181054140): AddMaxShieldModifier
    /// (@0x180beea10: the shield clamped to the new modified max) and initialBonus while
    /// bonusInitialShield > 0.
    /// A Power's TowerModel just made (by the Power or, in a recording, by InputManager.CreateTowerAt
    /// with that model): its own behaviours' start state.
    pub fn power_tower_placed(&mut self, def: usize) {
        // EnergisingTotemBehavior.Initialise (VERIFIED-DECOMP @0x1810500e0): roundsRemaining = rounds.
        if let Some(&(_, td)) = self.totem_defs.iter().find(|x| x.0 == def) {
            if let Some(tw) = self.towers.iter().rev().find(|t| t.def == def) {
                let id = tw.id;
                self.totem_rounds.push((id, td.rounds));
            }
        }
        self.power_extras_placed(def);
    }

    fn power_extras_placed(&mut self, def: usize) {
        let Some((_, ex, sh, _)) = self.power_extras.iter().find(|x| x.0 == def).cloned() else { return };
        let Some(id) = self.towers.iter().rev().find(|t| t.def == def).map(|t| t.id) else { return };
        if let Some(e) = ex {
            self.power_expiries.push((id, self.round_clock, e.rounds));
        }
        if let Some(m) = sh {
            self.shield_mods.push((id, m[1]));
            self.shield = self.shield.dmin(self.modified_max_shield());
            self.shield_gain.push((id, m, m[2] > 0.0));
        }
    }

    /// Simulation.GetModifiedMaxShield (VERIFIED-DECOMP @0x180bf2910): maxShield + the largest
    /// modifier (0 with none or only negative ones).
    pub(super) fn modified_max_shield(&self) -> f32 {
        self.max_shield + self.shield_mods.iter().fold(0.0f32, |m, x| if m < x.1 { x.1 } else { m })
    }

    /// GainShieldOnAttack.OnTowerAttack (VERIFIED-DECOMP @0x1810542d0) for tower `id`'s attack:
    /// shieldAmount (plus bonusInitialShield the first time), at most maxShield - shield (not
    /// below 0), the total capped by the modified max shield (GainShield @0x1810540b0).
    pub(super) fn gain_shield_on_attack(&mut self, id: u64) {
        let Some(k) = self.shield_gain.iter().position(|g| g.0 == id) else { return };
        let (m, bonus) = (self.shield_gain[k].1, self.shield_gain[k].2);
        if m[0] == 0.0 {
            return;
        }
        let mut amount = m[0];
        if bonus {
            self.shield_gain[k].2 = false;
            amount = m[0] + m[2];
        }
        let room = (m[1] - self.shield).dmax(0.0);
        let add = if amount <= room { amount } else { room };
        let total = self.shield + add;
        let cap = self.modified_max_shield();
        self.shield = if cap <= total { cap } else { total };
    }

    /// TowerExpire on a Power tower (Process VERIFIED-DISASM @0xda7f50, as for sub-towers): gone
    /// once (int)(lifespan x 60) <= the round time - the round time it was made at; a round end
    /// takes a round off (gone at 0), expireOnRoundComplete goes at any. Its
    /// CreateEffectOnExpire effect plays (RRBTD6_NO_POWERMOTU keeps these towers out).
    pub(super) fn expire_power_towers(&mut self, round_end: bool) {
        if self.power_expiries.is_empty() && self.doomed_towers.is_empty() {
            return;
        }
        let mut done: Vec<u64> = Vec::new();
        for k in 0..self.power_expiries.len() {
            let (id, born, _) = self.power_expiries[k];
            let Some(t) = self.towers.iter().position(|o| o.id == id) else {
                done.push(id);
                continue;
            };
            let Some(e) = self.power_extras.iter().find(|x| x.0 == self.towers[t].def).and_then(|x| x.1.clone()) else { continue };
            let gone = if round_end {
                let r = &mut self.power_expiries[k].2;
                let up = if *r > 0 {
                    *r -= 1;
                    *r == 0
                } else {
                    false
                };
                up || e.round_end
            } else {
                e.lifespan > 0.0 && ((e.lifespan * 60.0) as i64) <= self.round_clock - born
            };
            if gone {
                done.push(id);
            }
        }
        self.power_expiries.retain(|x| !done.contains(&x.0));
        let mut done = done;
        done.append(&mut self.doomed_towers);
        for id in done {
            let Some(t) = self.towers.iter().position(|o| o.id == id) else { continue };
            if let Some((fx, k)) = self.power_extras.iter().find(|x| x.0 == self.towers[t].def).and_then(|x| x.1.as_ref()?.fx.clone()) {
                self.place_fx.push((self.towers[t].pos, fx, k));
            }
            self.fire_on_destroy(t, false);
            self.towers.remove(t);
            self.removed.push((t, usize::MAX));
        }
    }

    /// ActivateAbilityAfterInterval.Process (VERIFIED-DECOMP @0x1810076f0) in tower `t`'s turn:
    /// while its ability's CanUseAbility holds and more than intervalFrames have passed since
    /// lastActivatedAt (Initialise: -999999999) on Simulation.time, Ability.Activate(true) (IsReady
    /// without the cooldown) and lastActivatedAt = now whatever it did.
    pub(super) fn interval_ability_turn(&mut self, t: usize) {
        if self.power_extras.is_empty() {
            return;
        }
        let Some(ia) = self.power_extras.iter().find(|x| x.0 == self.towers[t].def).and_then(|x| x.3.clone()) else { return };
        let Some(a) = self.tier(t).and_then(|tr| tr.abilities.iter().find(|a| a.name == ia.ability)).cloned() else { return };
        if a.toggled_off || !self.leap_can_use(t, &a) {
            return;
        }
        let id = self.towers[t].id;
        let now = self.sim_elapsed as i64;
        let last = self.interval_last.iter().find(|x| x.0 == id).map_or(-999_999_999, |x| x.1);
        if now - last <= ia.frames {
            return;
        }
        self.ability_on_tower_ex(t, &ia.ability, true);
        match self.interval_last.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 = now,
            None => self.interval_last.push((id, now)),
        }
    }

    /// The MonkeyBoost rate multiplier on tower `t` now (compute_buffs).
    pub(super) fn power_boost(&self, t: usize) -> f32 {
        let id = self.towers[t].id;
        self.power_boosts.iter().filter(|b| b.0 == id && self.round_clock - b.1 < b.2).map(|b| b.3).product()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests_support::{game, place_near};

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn room_powers_rule() {
        let mut g = game();
        assert!(g.power_allowed("SuperMonkeyStorm") && g.power_allowed("BananaFarmer"));
        g.powers_rule = rrbtd6_coop::POWERS_UTILITY;
        assert!(!g.power_allowed("SuperMonkeyStorm") && !g.power_allowed("CashDrop"));
        assert!(g.power_allowed("BananaFarmer") && g.power_allowed("TechBot") && g.power_allowed("TechBotPrime"));
        g.powers_rule = rrbtd6_coop::POWERS_OFF;
        assert!(!g.power_allowed("BananaFarmer"));
    }

    /// Super Monkey Storm pops every bloon on the map (4000 damage, distributed to children);
    /// Monkey Boost halves every tower's rate for 900 frames, towers placed later not included.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn storm_and_boost() {
        let mut g = game();
        g.sandbox = true;
        assert!(g.sandbox_spawn("Ceramic", false, false, false, 3, 0.0));
        for _ in 0..30 {
            g.step();
        }
        assert!(!g.bloons.is_empty());
        let storm = serde_json::json!([{"type": "DamageAllModel", "amount": 4000.0}]);
        assert!(g.use_power("SuperMonkeyStorm", &storm, [0.0, 0.0]));
        assert!(g.bloons.iter().all(|b| b.hp <= 0) || g.bloons.is_empty(), "{} left", g.bloons.len());
        let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
        let t = place_near(&mut g, dart, 300.0);
        let boost = serde_json::json!([{"type": "MonkeyBoostModel", "rateScale": 0.5, "duration": 15.0}]);
        assert!(g.use_power("MonkeyBoost", &boost, [0.0, 0.0]));
        assert_eq!(g.power_boost(t), 0.5);
        let later = place_near(&mut g, dart, 500.0);
        assert_eq!(g.power_boost(later), 1.0);
        // A Paragon takes no Monkey Boost (Tower.AddMutatorIncludeSubTowers: artifact mutators only).
        let para = place_near(&mut g, dart, 700.0);
        let tier = g.tier(para).unwrap().clone();
        g.towers[para].paragon = Some((1, std::sync::Arc::new(tier)));
        assert!(g.use_power("MonkeyBoost", &boost, [0.0, 0.0]));
        assert_eq!(g.power_boost(para), 1.0, "Paragons aren't boosted");
        assert_eq!(g.power_boost(t), 0.5);
        g.round_clock += 899;
        assert_eq!(g.power_boost(t), 0.5);
        g.round_clock += 1;
        assert_eq!(g.power_boost(t), 1.0);
    }

    /// Cash Drop puts its 2500-cash crate where it's used.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn cash_drop_crate() {
        let mut g = game();
        let drop = serde_json::json!([{"type": "CashDropModel"}]);
        let n = g.projectiles.len();
        assert!(g.use_power("CashDrop", &drop, [10.0, -20.0]));
        assert_eq!(g.projectiles.len(), n + 1);
        let p = g.projectiles.last().unwrap();
        assert_eq!(p.pos, [10.0, -20.0]);
        assert_eq!(p.spec.cash.as_ref().map(|c| (c.min, c.pickup)), Some((2500.0, Some(100.0))));
        assert!(!g.use_power("NoSuchPower", &drop, [0.0, 0.0]));
    }

    /// Road Spikes go only on the track: a pile of 20 at the spot, refused off it.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn road_spikes_on_track() {
        let mut g = game();
        let spikes = serde_json::json!([{"type": "RoadSpikesModel"}]);
        let on = g.track.pos(200.0);
        assert!(!g.use_power("RoadSpikes", &spikes, [9999.0, 9999.0]));
        let n = g.projectiles.len();
        assert!(g.use_power("RoadSpikes", &spikes, on));
        assert_eq!(g.projectiles.len(), n + 1);
        assert_eq!(g.projectiles.last().unwrap().pierce, 20.0);
        // The segment's point, not the line (Path.IsSegmentInRange): 4.5 off the track beside a
        // segment's point is in; 4.5 off halfway between two points (~5.7 from each) is out.
        let off = |d: f32| {
            let (a, b) = (g.track.pos(d - 0.5), g.track.pos(d + 0.5));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt();
            let c = g.track.pos(d);
            [c[0] - dy / l * 4.5, c[1] + dx / l * 4.5]
        };
        let (beside, between) = (off(7.0 * 29.0 + 3.5), off(7.0 * 29.0 + 7.0));
        assert!(g.track_within(between, 5.0), "the line is within 5 there");
        assert!(g.power_ok("RoadSpikes", &spikes, beside));
        assert!(!g.power_ok("RoadSpikes", &spikes, between));
    }

    /// Dart Time: bloons at 0.3 speed and towers' rate x 1 / 0.7 for 600 frames, new bloons too.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn dart_time() {
        let mut g = game();
        g.sandbox = true;
        assert!(g.sandbox_spawn("Red", false, false, false, 1, 0.0));
        for _ in 0..5 {
            g.step();
        }
        let dt = serde_json::json!([{"type": "DartTimeModel", "bloonSpeed": 0.3, "towerAttackSpeed": 0.7, "duration": 10.0}]);
        assert!(g.use_power("DartTime", &dt, [0.0, 0.0]));
        let def = &g.defs[g.bloons[0].kind];
        assert!((g.bloons[0].speed_mult(def) - 0.3).abs() < 1e-6);
        assert!((g.dart_time_rate() - 1.0 / 0.7).abs() < 1e-6);
        assert!(g.sandbox_spawn("Red", false, false, false, 1, 0.0));
        for _ in 0..3 {
            g.step();
        }
        let last = g.bloons.last().unwrap();
        assert!(last.effects.iter().any(|e| *e.id == *"DartTime"));
        g.round_clock += 600;
        assert_eq!(g.dart_time_rate(), 1.0);
    }

    /// Cave Monkey places its tower free; Banana Farmer and the Pro Powers are usable.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn cave_monkey_tower() {
        let mut g = game();
        assert!(g.power_usable("CaveMonkey", &serde_json::json!([])));
        assert!(g.power_usable("BananaFarmer", &serde_json::json!([])));
        for p in ["PortableLakePro", "TechBotPrime", "BananaFarmerPro"] {
            assert!(g.power_usable(p, &serde_json::json!([])) || !g.power_tower_defs.contains_key(p), "{p}");
        }
        let def = g.power_tower_defs["CaveMonkey"];
        assert!(g.shop.iter().all(|s| s.id != g.tower_defs[def].0));
        g.cash = 0.0;
        let n = g.towers.len();
        let c = g.track.pos(300.0);
        let spot = (0..48).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + 40.0 * a.dcos(), c[1] + 40.0 * a.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("CaveMonkey", &serde_json::json!([]), spot));
        assert_eq!(g.towers.len(), n + 1);
        assert_eq!(g.cash, 0.0);
    }

    /// Spooky Creature (IgnoreAllMutatorsTower, areaTypes land + unplaceable): placed free, and no buff
    /// (a Monkey Boost, here) reaches it while it reaches a Dart Monkey.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn spooky_creature_ignores_mutators() {
        let mut g = game();
        assert!(g.power_usable("SpookyCreature", &serde_json::json!([])));
        let def = g.power_tower_defs["SpookyCreature"];
        assert!(g.power_ignore_mutators.contains(&def));
        let c = g.track.pos(300.0);
        let spot = (0..48).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + 40.0 * a.dcos(), c[1] + 40.0 * a.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("SpookyCreature", &serde_json::json!([]), spot));
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let q = (0..48).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + 70.0 * a.dcos(), c[1] + 70.0 * a.dsin()] })
            .find(|p| g.can_place(dart, *p)).unwrap();
        assert!(g.place(dart, q));
        g.monkey_boost(2.0, 600);
        let b = g.compute_buffs();
        let s = g.towers.iter().position(|t| t.def == def).unwrap();
        let d = g.towers.iter().position(|t| t.def == dart).unwrap();
        assert_eq!(b[s].rate_mult, 1.0);
        assert_eq!(b[d].rate_mult, 2.0);
    }

    /// Battle Cat: its Transform ability once a round (startOffCooldown), then
    /// ExpireTowerAfterAbility takes it 4 round ends later (rounds 4, timeFrames out of reach).
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn battle_cat_expires_after_its_ability() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("BattleCat") else {
            eprintln!("game.json without the ability behaviours (game_data 25): skipped");
            return;
        };
        let c = g.track.pos(300.0);
        let spot = (0..48).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + 40.0 * a.dcos(), c[1] + 40.0 * a.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("BattleCat", &serde_json::json!([]), spot));
        let id = g.towers.iter().find(|t| t.def == def).unwrap().id;
        g.expire_subs(true);
        assert!(g.towers.iter().any(|t| t.id == id), "no expiry before the ability");
        assert!(g.activate_ability("Battle Cat Transform"));
        for k in 0..4 {
            assert!(g.towers.iter().any(|t| t.id == id), "still there after {k} round ends");
            g.expire_subs(true);
        }
        assert!(!g.towers.iter().any(|t| t.id == id), "gone after 4 round ends");
    }

    /// Tech Bot: Link picks a tower with an ability; in the Tech Bot's turn that ability goes off
    /// once ready; Unlink stops it; the Tech Bot itself and a tower without abilities can't be
    /// linked.
    /// A Tech Bot Prime of path `path` to tier `n` and a Dart Monkey 0-4-0 (Super Monkey Fan Club)
    /// linked to it.
    fn tech_prime(path: usize, n: usize) -> Option<(Game, usize, usize)> {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("TechBotPrime") else {
            eprintln!("game.json without the Pro Powers' upgrades (game_data 25): skipped");
            return None;
        };
        g.sandbox = true;
        g.cash = 1e9;
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + (30.0 + k as f32) * a.dcos(), c[1] + (30.0 + k as f32) * a.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("TechBotPrime", &serde_json::json!([]), spot));
        let tb = g.towers.iter().position(|t| t.def == def).unwrap();
        for _ in 0..n {
            assert!(g.upgrade(tb, path));
        }
        let near = (0..300).map(|k| { let q = k as f32 * 0.7; let r = 12.0 + (k / 9) as f32; [spot[0] + r * q.dcos(), spot[1] + r * q.dsin()] })
            .find(|p| g.can_place(dart, *p)).expect("room for a Dart Monkey");
        assert!(g.place(dart, near));
        let d = g.towers.len() - 1;
        for _ in 0..4 {
            assert!(g.upgrade(d, 1));
        }
        assert!(g.activate_ability_on("Link", d));
        Some((g, tb, d))
    }

    /// A Portable Lake Pro upgraded `path` x `n` at a free spot on land; its index.
    fn lake_pro(g: &mut Game, path: usize, n: usize) -> Option<usize> {
        let Some(&def) = g.power_tower_defs.get("PortableLakePro") else {
            eprintln!("game.json without the Pro Powers' upgrades (game_data 25): skipped");
            return None;
        };
        g.sandbox = true;
        g.cash = 1e9;
        let spot = (0..400).map(|k| { let q = k as f32 * 0.37; let r = 20.0 + (k / 5) as f32; [r * q.dcos() - 40.0, r * q.dsin()] })
            .find(|p| g.can_place(def, *p)).expect("room for the Lake");
        assert!(g.use_power("PortableLakePro", &serde_json::json!([]), spot));
        let l = g.towers.iter().position(|t| t.def == def).unwrap();
        for _ in 0..n {
            assert!(g.upgrade(l, path));
        }
        Some(l)
    }

    /// A tower `name` placed on the Lake's pool (`deck` k) if it fits.
    fn on_pool(g: &mut Game, l: usize, name: &str, k: usize) -> Option<usize> {
        let def = g.tower_defs.iter().position(|(x, _)| x == name).unwrap();
        let c = g.towers[l].pos;
        let p = (0..600).map(|j| { let q = j as f32 * 0.61; let r = (j / 12) as f32 * 0.7; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .find(|p| g.can_place(def, *p) && g.deck_hit(def, *p).is_some_and(|x| x.0 == l && x.2 == k && x.3))?;
        assert!(g.place(def, p));
        Some(g.towers.len() - 1)
    }

    /// Recording power_lakepro_areas_tw (58.2): Lake Pros as towers at A..D (game coordinates), B at
    /// 2-0-0, Darts where the pools overlap and where the High Dive meets B's pool: the area each
    /// stands on (# placedarea / AC lines: z and areaPlacedOn). The newest area wins (P-AREAORDER:
    /// Map.CreateArea inserts at index 0; the AA lines shift down one per area made), and the deck
    /// outlines (AA lines) put a deck point (x, y) at the Lake's position + (x, y) in game coordinates.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn portable_lake_pro_area_order_recorded() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("PortableLakePro") else { return };
        g.sandbox = true;
        g.cash = 1e9;
        for (x, y) in [(115.0, -40.0), (115.0, 10.0), (25.0, -80.0), (75.0, -80.0)] {
            assert!(g.place_at(def, [x, -y], false));
            g.power_tower_placed(def);
        }
        let l: Vec<usize> = (0..g.towers.len()).filter(|&i| g.towers[i].def == def).collect();
        assert!(g.upgrade(l[1], 0) && g.upgrade(l[1], 0));
        let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        let on = |g: &Game, x: f32, y: f32| g.deck_hit(dart, [x, -y]).map(|h| (l.iter().position(|&i| i == h.0).unwrap(), h.2));
        for (x, y) in [(115.0, -15.0), (110.0, -15.0), (120.0, -15.0)] {
            assert_eq!(on(&g, x, y), None, "ground at {x},{y}");
        }
        for (x, y) in [(50.0, -80.0), (50.0, -75.0), (50.0, -85.0)] {
            assert_eq!(on(&g, x, y), Some((3, 0)), "the newer Lake's pool at {x},{y}");
        }
        let (dx, dy) = (-18.4f32, 20.75f32);
        let offs = [(dx, dy), (-dy, dx), (-dx, -dy), (dy, -dx), (dx, -dy), (-dx, dy), (dy, dx), (-dy, -dx)];
        // Recorded: ground, B's pool, High Dive, ground, B's pool, ground, High Dive, ground.
        let want = [None, Some((1, 0)), Some((1, 1)), None, Some((1, 0)), None, Some((1, 1)), None];
        for (o, w) in offs.iter().zip(want) {
            assert_eq!(on(&g, 115.0 + o.0, 10.0 + o.1), w, "offset {o:?}");
        }
    }

    /// Recording power_lakepro_refuse_tw (checked placements, CanPlaceTowerAt through
    /// InputManager.CreateTowerAt): each spot in order, the accepted ones then placed.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn portable_lake_pro_refusals_recorded() {
        let mut g = game();
        let Some(&lake) = g.power_tower_defs.get("PortableLakePro") else { return };
        g.sandbox = true;
        g.cash = 1e9;
        for (x, y) in [(115.0, -40.0), (115.0, 10.0)] {
            assert!(g.place_at(lake, [x, -y], false));
            g.power_tower_placed(lake);
        }
        let l: Vec<usize> = (0..g.towers.len()).filter(|&i| g.towers[i].def == lake).collect();
        assert!(g.upgrade(l[1], 0) && g.upgrade(l[1], 0));
        let def = |g: &Game, n: &str| g.power_tower_defs.get(n).copied().or_else(|| g.tower_defs.iter().position(|(m, _)| m == n)).unwrap();
        let steps: [(&str, f32, f32, bool); 9] = [
            ("SuperMonkey", 133.4, -10.75, false), // High Dive (small only) over B's pool
            ("DartMonkey", 133.4, -10.75, true),
            ("Pontoon", 100.0, -45.0, false), // A's pool: filterOut
            ("PortableLake", 100.0, -45.0, false),
            ("MonkeySub", 100.0, -45.0, true),
            ("SuperMonkey", 95.0, 15.0, true), // B's pool only
            ("SuperMonkey", -140.0, 60.0, false),
            ("PortableLakePro", 80.0, 70.0, true), // its pool over the track
            ("PortableLake", 80.0, 70.0, false),
        ];
        let mut bad = Vec::new();
        for (n, x, y, ok) in steps {
            let d = def(&g, n);
            let got = g.can_place(d, [x, -y]);
            if got != ok {
                bad.push(format!("{n} at ({x}, {y}): clone {got}, game {ok}"));
            }
            if ok {
                assert!(g.place_at(d, [x, -y], false), "{n} at ({x}, {y})");
                if g.power_tower_defs.values().any(|&p| p == d) {
                    g.power_tower_placed(d);
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn portable_lake_pro_supports() {
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 1, 1) else { return };
        let dart = on_pool(&mut g, l, "DartMonkey", 0).expect("a Dart Monkey on the pool");
        assert_eq!(g.towers[dart].area_on, Some((g.towers[l].id, 0)));
        let ids: Vec<String> = g.area_supports_on(dart, "range").iter().map(|s| s.id.clone()).collect();
        assert_eq!(ids, ["PoolProLandRangeDebuff"], "land debuff only: the water buff needs a water tower");
        assert!(g.area_support(dart, "footprint").is_some_and(|s| (s.mult - 0.9).abs() < 1e-6));
        if let Some(sub) = on_pool(&mut g, l, "MonkeySub", 0) {
            let ids: Vec<String> = g.area_supports_on(sub, "range").iter().map(|s| s.id.clone()).collect();
            assert!(!ids.iter().any(|x| x == "PoolProLandRangeDebuff") && ids.len() == 1, "{ids:?}");
        }
        // 1-0-0: 6 a tower at round end.
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 0, 1) else { return };
        on_pool(&mut g, l, "DartMonkey", 0).unwrap();
        on_pool(&mut g, l, "DartMonkey", 0).unwrap();
        let c0 = g.cash;
        g.area_cash_round_end();
        assert_eq!(g.cash - c0, 12.0);
        assert_eq!(g.towers[l].cash_earned, 12.0);
        // 0-0-1: acid at round start, ten shots, topped up to the cap.
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 2, 1) else { return };
        let d = on_pool(&mut g, l, "DartMonkey", 0).unwrap();
        g.area_acid_round_start();
        let b = &g.towers[d].brews;
        assert!(b.len() == 1 && b[0].brew.kind == "acid" && b[0].shots_left == 10, "{}", b.len());
        g.towers[d].brews[0].shots_left = 3;
        g.area_acid_round_start();
        assert_eq!(g.towers[d].brews[0].shots_left, 10);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn portable_lake_pro_highdive_and_knock() {
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 0, 2) else { return };
        // The Highdive (land, small towers only) takes a Dart Monkey (radius 6), not a Sub (7).
        let sub = g.tower_defs.iter().position(|(x, _)| x == "MonkeySub").unwrap();
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let c = g.towers[l].pos;
        let spots: Vec<[f32; 2]> = (0..900).map(|j| { let q = j as f32 * 0.61; let r = (j / 12) as f32 * 0.7; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .filter(|p| g.deck_hit(dart, *p).is_some_and(|x| x.0 == l && x.2 == 1)).collect();
        assert!(!spots.is_empty(), "the Highdive area");
        assert!(spots.iter().all(|p| !g.deck_hit(sub, *p).unwrap().3 && !g.can_place(sub, *p)));
        // 0-3-0's knock: a Red goes off the track, then off the map, popped by the Lake.
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 1, 3) else { return };
        let lid = g.towers[l].id;
        assert!(g.sandbox_spawn("Red", false, false, false, 1, 0.0));
        let spec = g.tier(l).unwrap().attacks.iter().flat_map(|a| a.weapons.iter()).find(|w| w.projectile.effects.iter().any(|e| e.kind == "out_of_bounds")).map(|w| w.projectile.clone());
        let spec = spec.expect("the knock projectile");
        g.step();
        g.apply_effects(0, &spec, lid, 0.0, false);
        assert!(g.bloons[0].knocked() && g.bloons[0].off_track());
        let d0 = g.bloons[0].dist;
        let pops0 = g.towers[l].pops;
        for _ in 0..400 {
            g.step();
            if g.bloons.is_empty() {
                break;
            }
            assert_eq!(g.bloons[0].dist, d0, "no path travel");
        }
        assert!(g.bloons.is_empty(), "destroyed off the map");
        assert!(g.towers[l].pops > pops0);
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn portable_lake_pro_hovercraft() {
        let mut g = game();
        let Some(l) = lake_pro(&mut g, 0, 3) else { return };
        g.step();
        assert!(g.towers[l].air.is_some(), "the Hovercraft");
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let c = g.towers[l].pos;
        let p = (0..400).map(|k| { let q = k as f32 * 0.37; let r = 30.0 + (k / 5) as f32; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] }).find(|p| g.can_place(dart, *p)).unwrap();
        assert!(g.place(dart, p));
        let d = g.towers.len() - 1;
        let did = g.towers[d].id;
        assert!(g.door_gunner_banned(l, l), "not itself");
        assert!(!g.door_gunner_banned(l, d));
        g.round_active = true;
        g.towers[l].ability_cd.insert("HovercraftDoorGunner".to_string(), 0.0);
        let a = g.tier(l).unwrap().abilities.iter().find(|a| a.name == "HovercraftDoorGunner").cloned().unwrap();
        assert!(g.ability_ready(l, &a), "ready (rounds {})", g.rounds_active());
        assert!(g.ability_tower_on(l, "HovercraftDoorGunner", d));
        for _ in 0..600 {
            g.step();
            if g.towers[l].hover_carry.is_some() {
                break;
            }
        }
        assert_eq!(g.towers[l].hover_carry, Some(did), "picked up");
        let d = g.towers.iter().position(|t| t.id == did).unwrap();
        assert!(g.towers[d].redeploying);
        // Put down back where it was.
        assert!(g.ability_at_tower(l, "HovercraftDeploy", p));
        for _ in 0..600 {
            g.step();
            if g.towers[l].hover_carry.is_none() {
                break;
            }
        }
        let d = g.towers.iter().position(|t| t.id == did).unwrap();
        assert!(!g.towers[d].redeploying && g.towers[d].pos == p, "deployed");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn tech_bot_prime_link_mutators() {
        let Some((mut g, tb, d)) = tech_prime(2, 2) else { return };
        assert_eq!(g.tech_cd_scale(d), 0.25, "TechLinkCooldownScale 1.25");
        let Some((mut g3, tb3, d3)) = tech_prime(0, 3) else { return };
        assert_eq!(g3.tech_mods(d3), (1.2, 1.0));
        g3.tech_activated(tb3, d3, "Super Monkey Fan Club");
        assert_eq!(g3.tech_mods(d3).1, 2.0, "x2 in the activation frame");
        let fan = g3.tier(d3).unwrap().abilities.iter().find(|a| a.name == "Super Monkey Fan Club").cloned().unwrap();
        assert!(g3.tech_mutate_ability(d3, &fan).is_some());
        g3.sim_elapsed += 1;
        assert_eq!(g3.tech_mods(d3).1, 1.0, "one frame");
        // The ambush bot spawner: limit 6 at 0-0-2, the oldest goes.
        let p = g.towers[tb].pos;
        for k in 0..7 {
            assert!(g.tech_spawn_at(tb, [p[0] + 20.0, p[1] + k as f32]));
            g.tech_bot_turn(tb);
        }
        assert_eq!(g.towers[tb].tech_bots.len(), 6);
        assert_eq!(g.doomed_towers.len(), 1);
        assert!(!g.tech_spawn_at(d, p), "no spawner");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn tech_bot_prime_manual_and_zone() {
        let Some((mut g, tb, d)) = tech_prime(1, 3) else { return };
        assert!(g.tech_set_manual(tb, true));
        let fan = "Super Monkey Fan Club";
        g.towers[d].ability_cd.insert(fan.to_string(), 0.0);
        g.tech_bot_turn(tb);
        assert_eq!(g.towers[d].ability_cd[fan], 0.0, "manual: no auto activation");
        assert!(g.towers[tb].tech_zone.contains(&g.towers[d].id) || g.range(tb) < 1.0, "the Link zone holds the linked dart");
        assert!(g.tech_set_manual(tb, false));
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn tech_bot_links_an_ability() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("TechBot") else {
            eprintln!("game.json without the ability behaviours (game_data 25): skipped");
            return;
        };
        g.sandbox = true;
        g.cash = 1e9;
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let d = place_near(&mut g, dart, 300.0);
        let plain = place_near(&mut g, dart, 500.0);
        for _ in 0..4 {
            assert!(g.upgrade(d, 1));
        }
        let fan = "Super Monkey Fan Club";
        assert!(g.tier(d).unwrap().abilities.iter().any(|a| a.name == fan));
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + (30.0 + k as f32) * a.dcos(), c[1] + (30.0 + k as f32) * a.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("TechBot", &serde_json::json!([]), spot));
        let tb = g.towers.iter().position(|t| t.def == def).unwrap();
        assert!(g.ability_targets_tower("Link") && g.ability_targets_tower("Unlink") && g.ability_targets_point("Ambush Tech"));
        assert!(!g.ability_target_valid("Link", tb) && !g.ability_target_valid("Link", plain) && g.ability_target_valid("Link", d));
        assert!(!g.ability_target_valid("Unlink", d));
        assert!(g.activate_ability_on("Link", d));
        assert!(!g.ability_target_valid("Link", d) && g.ability_target_valid("Unlink", d));
        g.towers[d].ability_cd.insert(fan.to_string(), 5.0);
        g.tech_bot_turn(tb);
        assert_eq!(g.towers[d].ability_cd[fan], 5.0, "not ready: left alone");
        g.towers[d].ability_cd.insert(fan.to_string(), 0.0);
        g.tech_bot_turn(tb);
        assert!(g.towers[d].ability_cd[fan] > 5.0, "used once ready");
        assert!(g.activate_ability_on("Unlink", d));
        g.towers[d].fan = None;
        g.towers[d].ability_cd.insert(fan.to_string(), 0.0);
        g.tech_bot_turn(tb);
        assert_eq!(g.towers[d].ability_cd[fan], 0.0, "unlinked");
        assert!(g.activate_ability_at("Ambush Tech", c));
    }

    /// Sword of Power: its global x0.75 rate reaches only a hero wearing the She-Ra / He-Man skin;
    /// each of its attacks gives shield (+40 the first time, then +10); it goes after 30 s of
    /// round time.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn sword_of_power_skin_shield_and_expiry() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("SwordOfPower") else {
            eprintln!("game.json without the power towers' expire (game_data 25): skipped");
            return;
        };
        g.sandbox = true;
        let adora = g.tower_defs.iter().position(|(x, _)| x == "Adora").unwrap();
        let a = place_near(&mut g, adora, 200.0);
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let r = 20.0 + k as f32; let q = k as f32 / 12.0 * std::f32::consts::TAU; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("SwordOfPower", &serde_json::json!([]), spot));
        g.steps += 2;
        assert_eq!(g.compute_buffs()[a].rate_mult, 1.0, "default skin: no buff");
        g.hero_skin = Some("AdoraSheRa".into());
        assert_eq!(g.compute_buffs()[a].rate_mult, 0.75);
        let id = g.towers.iter().find(|t| t.def == def).unwrap().id;
        let s0 = g.shield;
        g.gain_shield_on_attack(id);
        assert_eq!(g.shield, s0 + 40.0);
        g.gain_shield_on_attack(id);
        assert_eq!(g.shield, s0 + 50.0);
        assert!(g.sandbox_spawn("Red", false, false, false, 20, 0.0));
        let before = g.shield;
        for _ in 0..400 {
            g.step();
        }
        assert!(g.shield > before, "its attacks give shield: {before} -> {}", g.shield);
        let born = g.power_expiries[0].1;
        g.round_clock = born + 1799;
        g.expire_subs(false);
        assert!(g.towers.iter().any(|t| t.id == id));
        g.round_clock = born + 1800;
        g.expire_subs(false);
        assert!(!g.towers.iter().any(|t| t.id == id), "gone after 30 s");
    }

    /// Super Monkey Beacon (a Pro Power): its upgrades are bought with cash along one path; the
    /// ability's cooldown carries as a fraction into the renamed ability of the next tier; 0-3-0
    /// gives a free Super Monkey every 10 round ends.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn super_monkey_beacon_upgrades() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("SuperMonkeyBeacon") else {
            eprintln!("game.json without the Pro Powers' upgrades (game_data 25): skipped");
            return;
        };
        g.sandbox = true;
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let r = 20.0 + k as f32; let q = k as f32 / 12.0 * std::f32::consts::TAU; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("SuperMonkeyBeacon", &serde_json::json!([]), spot));
        let t = g.towers.iter().position(|t| t.def == def).unwrap();
        g.sync_abilities(t);
        // startOffCooldown: ready; half of the 120 s cooldown left after a use.
        g.towers[t].ability_cd.insert("Super Monkey Beacon 1".into(), 3600.0);
        let (_, cost) = g.next_upgrade(t, 1).unwrap();
        assert!(cost > 0.0);
        let cash = g.cash;
        assert!(g.upgrade(t, 1));
        assert_eq!(g.cash, cash - cost);
        assert!(!g.towers[t].ability_cd.contains_key("Super Monkey Beacon 1"));
        assert_eq!(g.towers[t].ability_cd["Super Monkey Beacon 2"], 1800.0, "60 s x 3600 / 7200");
        assert!(g.next_upgrade(t, 0).is_none(), "one path only");
        assert!(g.upgrade(t, 1) && g.upgrade(t, 1));
        assert!(g.next_upgrade(t, 1).is_none(), "tier 3 is the top");
        let sm = g.tower_defs.iter().position(|(x, _)| x == "SuperMonkey").unwrap();
        for _ in 0..9 {
            g.monkey_city_round_end();
        }
        assert_eq!(g.free_tower_count(sm), 0);
        g.monkey_city_round_end();
        assert_eq!(g.free_tower_count(sm), 1);
        for _ in 0..10 {
            g.monkey_city_round_end();
        }
        assert_eq!(g.free_tower_count(sm), 2, "every 10 round ends");
    }

    /// Monkey Boost Pro 3-0-0: its ability's zones give a tower in its range the rate, camo, Mizaru's
    /// immunity replacement, attacks through walls and no spread (SpreadMutator x 0).
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn monkey_boost_pro_zones() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("MonkeyBoostPro") else {
            eprintln!("game.json without the Pro Powers' upgrades (game_data 25): skipped");
            return;
        };
        g.sandbox = true;
        g.cash = 1e9;
        let c = g.track.pos(400.0);
        let ring = |r0: f32| (0..96).map(move |k| { let r = r0 + k as f32 * 0.5; let q = k as f32 / 12.0 * std::f32::consts::TAU; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] });
        let spot = ring(20.0).find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("MonkeyBoostPro", &serde_json::json!([]), spot));
        let t = g.towers.iter().position(|x| x.def == def).unwrap();
        for _ in 0..3 {
            assert!(g.upgrade(t, 0));
        }
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let near = (0..200).map(|k| { let q = k as f32 * 0.7; let r = 12.0 + (k / 9) as f32; [spot[0] + r * q.dcos(), spot[1] + r * q.dsin()] })
            .find(|p| g.can_place(dart, *p)).expect("room for a Dart Monkey");
        assert!(g.place(dart, near));
        let d = g.towers.len() - 1;
        g.towers[d].tiers = [0, 3, 0];
        g.sync_abilities(t);
        let name = g.tier(t).unwrap().abilities[0].name.clone();
        assert_eq!(name, "Monkey Boost Pro 3");
        assert!(g.ability_on_tower_plain(t, &name));
        g.steps += 2;
        let b = g.compute_buffs()[d].clone();
        assert!(b.walls && b.camo, "collision and visibility zones");
        assert_eq!(b.spread, 0.0);
        assert_eq!(b.immune, Some(0), "Mizaru: every immunity replaced by 0");
        assert!(b.rate_mult < 1.0);
        let mut tier = (*g.tier_arc(d).unwrap()).clone();
        let arc0 = tier.attacks[0].weapons[0].emission.angle;
        assert!(arc0 > 0.0 && arc0 < 360.0, "Triple Shot's arc");
        zone_model_mutate(&mut tier, b.walls, b.spread);
        assert!(tier.attacks[0].through_walls);
        assert_eq!(tier.attacks[0].weapons[0].emission.angle, 0.0);
        assert!(tier.attacks[0].weapons[0].projectile.ignore_blockers);
    }

    /// A Banana Farmer Pro of path `path` to tier `n` and a Banana Farm next to it.
    fn banana_pro(path: usize, n: usize) -> Option<(Game, usize, usize)> {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("BananaFarmerPro") else {
            eprintln!("game.json without the Pro Powers' upgrades (game_data 25): skipped");
            return None;
        };
        g.sandbox = true;
        g.cash = 1e9;
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let r = 20.0 + k as f32 * 0.5; let q = k as f32 / 12.0 * std::f32::consts::TAU; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("BananaFarmerPro", &serde_json::json!([]), spot));
        let t = g.towers.iter().position(|x| x.def == def).unwrap();
        for _ in 0..n {
            assert!(g.upgrade(t, path));
        }
        let farm = g.tower_defs.iter().position(|(x, _)| x == "BananaFarm").unwrap();
        let near = (0..200).map(|k| { let q = k as f32 * 0.7; let r = 14.0 + (k / 9) as f32; [spot[0] + r * q.dcos(), spot[1] + r * q.dsin()] })
            .find(|p| g.can_place(farm, *p)).expect("room for a Banana Farm");
        assert!(g.place(farm, near));
        let f = g.towers.len() - 1;
        Some((g, t, f))
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn banana_farmer_pro_banker() {
        let Some((mut g, t, f)) = banana_pro(2, 3) else { return };
        assert!(g.tier(t).unwrap().banker.as_ref().unwrap().financier);
        g.towers[f].tiers = [0, 3, 0];
        assert_eq!(g.bank_income_mutators(f), vec![0.05, 0.05], "base + one stack");
        let cap = g.tier(f).unwrap().bank.as_ref().unwrap().capacity;
        g.towers[f].bank = cap;
        let cash = g.cash;
        g.banker_turn(t);
        assert_eq!(g.cash - cash, cap as f64, "the full bank collected");
        assert_eq!(g.towers[f].bank, 1000.0, "the financier's deposit");
        assert_eq!((g.debt, g.debt_rate), (1000.0, 0.5), "its loan, in the same Process");
        g.banker_turn(t);
        assert_eq!(g.debt, 1000.0, "the bank isn't full: nothing more");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn banana_farmer_pro_regrow() {
        let Some((mut g, t, f)) = banana_pro(1, 2) else { return };
        assert_eq!(g.regrow_per(f), 0, "not linked");
        assert!(g.regrow_link(t, f));
        assert!(!g.regrow_link(t, t), "only a Banana Farm");
        assert_eq!(g.regrow_per(f), 4);
        let got: Vec<bool> = (0..8).map(|_| g.regrow_emit(f)).collect();
        assert_eq!(got, [false, false, false, true, false, false, false, true]);
        assert!(g.upgrade(t, 1));
        assert_eq!(g.regrow_per(f), 1, "the Bureau's strong mutator wins");
        assert!(g.regrow_emit(f) && g.regrow_emit(f));
        g.towers[t].regrow_link = None;
        assert_eq!(g.regrow_per(f), 4, "in the Bureau's range: the weak one");
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn banana_farmer_pro_camo_and_peel() {
        let Some((mut g, t, f)) = banana_pro(1, 1) else { return };
        assert_eq!(g.tier(t).unwrap().collect_zone_more.len(), 1);
        g.camo_bananas_turn(t);
        assert_eq!(g.camo_banana_weapon(f).map(|w| w.name), Some("CamoBananaWeapon".to_string()));
        let Some((g, t, _)) = banana_pro(0, 2) else { return };
        let peel = g.tier(t).unwrap().attacks.iter().flat_map(|a| a.weapons.iter()).find_map(|w| w.peel_limit);
        assert_eq!(peel, Some(4));
    }

    /// CollectCashZone.PlayAnimation (58.2 @0x1810343a0): a Banana Farmer Pro scoops (animation
    /// state 1) and turns to the banana it collects; the Banana Farm x-x-5's zone does neither.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn banana_farmer_pro_scoops_toward_the_banana() {
        let Some((mut g, t, f)) = banana_pro(0, 0) else { return };
        let z = g.tier(t).unwrap().collect_zone.clone().unwrap();
        if !z.animate {
            eprintln!("game.json without collect zones' animate / rotate (tools/rec/patch_collect_anim.py): skipped");
            return;
        }
        assert!(z.rotate);
        let fid = g.towers[f].id;
        let angle0 = g.towers[t].angle;
        g.start_round();
        for _ in 0..1800 {
            let before = g.towers[t].cash_earned;
            let at = g.projectiles.iter().find(|p| p.owner == fid && p.spec.cash.is_some()).map(|p| p.pos);
            g.step();
            if g.towers[t].cash_earned > before {
                assert_eq!(g.towers[t].anim_state, 1, "BFPro_Scoop");
                let b = at.unwrap();
                let tp = g.towers[t].pos;
                let want = (RAD2DEG * crt_atan2(b[0] - tp[0], -(b[1] - tp[1])) - 90.0) * DEG2RAD;
                assert!((g.towers[t].angle - want).abs() < 0.5 || g.towers[t].angle != angle0, "turned toward the banana");
                return;
            }
        }
        panic!("the Pro collected nothing");
    }

    /// Skeletor: Tsar Bomba has no button and goes off by itself (ActivateAbilityAfterInterval).
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn skeletor_uses_its_hidden_ability() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("Skeletor") else {
            eprintln!("game.json without the power towers' interval ability (game_data 25): skipped");
            return;
        };
        g.sandbox = true;
        let c = g.track.pos(400.0);
        let spot = (0..96).map(|k| { let r = 20.0 + k as f32; let q = k as f32 / 12.0 * std::f32::consts::TAU; [c[0] + r * q.dcos(), c[1] + r * q.dsin()] })
            .find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("Skeletor", &serde_json::json!([]), spot));
        assert!(!g.ability_groups().iter().any(|a| a.name == "Tsar Bomba"), "hidden");
        g.step();
        let t = g.towers.iter().position(|t| t.def == def).unwrap();
        assert_eq!(g.towers[t].ability_round.get("Tsar Bomba").copied().unwrap_or(0), 1, "first Process uses it");
        assert!(g.power_tower_defs.contains_key("SheRa"));
    }

    /// Energising Totem: its x0.75 rate support reaches towers in its range for 5 round ends, then
    /// none until recharged.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn energising_totem_rounds() {
        let mut g = game();
        let Some(&def) = g.power_tower_defs.get("EnergisingTotem") else {
            eprintln!("game.json without the totem's rounds (game_data 25): skipped");
            return;
        };
        let c = g.track.pos(300.0);
        let ring = |r: f32| (0..48).map(move |k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [c[0] + r * a.dcos(), c[1] + r * a.dsin()] });
        let spot = ring(40.0).find(|p| g.can_place(def, *p)).unwrap();
        assert!(g.use_power("EnergisingTotem", &serde_json::json!([]), spot));
        let dart = g.tower_defs.iter().position(|(x, _)| x == "DartMonkey").unwrap();
        let q = (0..48).map(|k| { let a = k as f32 / 48.0 * std::f32::consts::TAU; [spot[0] + 20.0 * a.dcos(), spot[1] + 20.0 * a.dsin()] })
            .find(|p| g.can_place(dart, *p)).unwrap();
        assert!(g.place(dart, q));
        g.steps += 2;
        let d = g.towers.iter().position(|t| t.def == dart).unwrap();
        let tt = g.towers.iter().position(|t| t.def == def).unwrap();
        assert_eq!(g.compute_buffs()[d].rate_mult, 0.75);
        assert!(!g.recharge_totem(tt), "full: no recharge");
        for _ in 0..5 {
            g.expire_subs(true);
        }
        assert_eq!(g.compute_buffs()[d].rate_mult, 1.0, "out of rounds");
        assert!(g.recharge_totem(tt));
        assert_eq!(g.compute_buffs()[d].rate_mult, 0.75);
    }

    /// Thrive: pop cash x 1.25 for the rest of this round and the next; two Thrives don't stack.
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn thrive_two_rounds() {
        let mut g = game();
        let thrive = serde_json::json!([{"type": "ThriveModel", "cashScale": 1.25,
            "increaseBloonWorthSimBehaviorModel": {"cashScale": 1.25, "isUnique": true}}]);
        assert!(g.use_power("Thrive", &thrive, [0.0, 0.0]));
        assert!(g.use_power("Thrive", &thrive, [0.0, 0.0]));
        assert_eq!(g.sim_cash_modifier(), 1.25);
        g.thrive_round_start();
        assert_eq!(g.sim_cash_modifier(), 1.25);
        g.thrive_round_start();
        assert_eq!(g.sim_cash_modifier(), 1.0);
    }

    #[test]
    fn supported_kinds() {
        let storm = serde_json::json!([{"type": "DamageAllModel", "amount": 4000.0}, {"type": "CreateSoundOnPowerModel"}]);
        let lake = serde_json::json!([{"type": "CreateEffectOnPowerModel"}]);
        assert!(Game::power_supported(&storm));
        assert!(!Game::power_supported(&lake));
        assert!(!Game::power_supported(&serde_json::json!([{"type": "DamageAllModel"}, {"type": "HealthPotionModel"}])));
    }
}

/// Monkey Boost Pro's model-changing support zones on a tower's model (RRBTD6_NO_POWERZONES:
/// neither). `walls`: AttackCollisionMutator.Mutate (VERIFIED-DECOMP @0x181149b10), every
/// AttackModel attackThroughWalls, every ProjectileModel ignoreBlockers and not
/// canCollisionBeBlockedByMapLos (and the TowerModels' ignoreBlockers, which the clone has no use
/// for). `spread` (1: none): SpreadMutator.Mutate (VERIFIED-DECOMP @0x1811540d0), in its order:
/// RandomEmission.angle, OffsetModel.range, EmissionWithOffsets.randomRotationCone x spread; each
/// RandomArcEmission's angle and randomAngle x spread; then each ArcEmission (RandomArcs too: the
/// model's GetDescendants<T> yields subclasses) with angle < 360 gets angle x spread. The slice
/// sizes it recomputes from angle and count the clone works out as it emits. Reached here: the
/// weapons' emissions and alternates and their projectiles' contact / exhaust sub-projectiles
/// (the clone's other nested emissions are left as they are).
/// MutatorTower damage modifiers of Tech Bot Prime's Link (DamageModifierForTagModel, no tag:
/// every bloon) on a projectile and what it makes.
pub(super) fn tech_proj_mod(p: &mut crate::data::Proj, m: f32) {
    if m == 1.0 {
        return;
    }
    p.tag_mods.push(crate::data::TagMod { tag: String::new(), mult: m, add: 0.0, all: false, moab_add: None, sauda: None });
    for c in &mut p.on_contact {
        tech_proj_mod(&mut c.projectile, m);
    }
    for e in &mut p.on_exhaust {
        tech_proj_mod(&mut e.projectile, m);
    }
}

/// Tech Bot Prime's Link mutators on a linked tower's model (MutatorTower.BuffTowerModel
/// @0x181189f50: every AbilityModel's projectiles x `ability`; @0x18118aa20: every projectile x `x2`).
pub(super) fn tech_model_mutate(tier: &mut crate::data::Tier, ability: f32, x2: f32) {
    for a in &mut tier.attacks {
        for w in &mut a.weapons {
            tech_proj_mod(&mut w.projectile, x2);
        }
    }
    for ab in &mut tier.abilities {
        for aa in &mut ab.activate {
            for at in &mut aa.attacks {
                for w in &mut at.weapons {
                    tech_proj_mod(&mut w.projectile, ability * x2);
                }
            }
        }
    }
}

pub(super) fn zone_model_mutate(tier: &mut crate::data::Tier, walls: bool, spread: f32) {
    use crate::data::{Emission, Proj};
    fn em(e: &mut Emission, m: f32) {
        match e.kind.as_str() {
            "Random" => e.angle *= m,
            "RandomArc" => {
                e.angle *= m;
                e.random_angle *= m;
                if e.angle < 360.0 {
                    e.angle *= m;
                }
            }
            "Arc" if e.angle < 360.0 => e.angle *= m,
            _ => {}
        }
        e.cone *= m;
    }
    fn proj(p: &mut Proj, walls: bool, m: f32) {
        if walls {
            p.ignore_blockers = true;
            p.los_blocked = false;
        }
        for c in &mut p.on_contact {
            if m != 1.0 {
                em(&mut c.emission, m);
            }
            proj(&mut c.projectile, walls, m);
        }
        for e in &mut p.on_exhaust {
            if m != 1.0 {
                em(&mut e.emission, m);
            }
            proj(&mut e.projectile, walls, m);
        }
    }
    for a in &mut tier.attacks {
        if walls {
            a.through_walls = true;
        }
        for w in &mut a.weapons {
            if spread != 1.0 {
                em(&mut w.emission, spread);
                if let Some(o) = &mut w.offset_model {
                    o[0] *= spread;
                }
            }
            proj(&mut w.projectile, walls, spread);
            for alt in w.alternate.iter_mut().chain(w.alternates.iter_mut()) {
                if spread != 1.0 {
                    em(&mut alt.emission, spread);
                }
                proj(&mut alt.projectile, walls, spread);
            }
        }
    }
}

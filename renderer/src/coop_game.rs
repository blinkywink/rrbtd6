//! Simulation adapter for private co-op. Uses stable tower IDs, never UI indices.
//! Income and costs use per-player wallets; the HUD receives a local projection.
use crate::game::{Game,TargetMode};
use rrbtd6_coop::{Action,Frame,TowerChange,MAX_PLAYERS,STEPS_PER_FRAME};
use std::collections::BTreeMap;

const TARGETS:[TargetMode;18]=[
    TargetMode::First,TargetMode::Last,TargetMode::Close,TargetMode::Strong,
    TargetMode::Pointer,TargetMode::Point,TargetMode::Pursuit,TargetMode::Circle,
    TargetMode::FigureEight,TargetMode::Infinite,TargetMode::Centered,TargetMode::Track,
    TargetMode::CloseTrack,TargetMode::SmartTrack,TargetMode::AutoTrack,TargetMode::Submerge,
    TargetMode::Elite,TargetMode::Patrol,
];
pub fn target_code(mode:TargetMode)->u8{TARGETS.iter().position(|&m|m==mode).unwrap_or(0) as u8}
pub fn target_from_code(code:u8)->Option<TargetMode>{TARGETS.get(code as usize).copied()}

pub struct Replica{
    slots:Vec<u8>,pub owners:BTreeMap<u64,u8>,pointers:[Option<[f32;2]>;MAX_PLAYERS],
    sequences:[u64;MAX_PLAYERS],pub frame:u64,
    pub speed:u8,pub auto_start:bool,
    remaining:u8,
    pub placed:Vec<(u8,u64)>,
    pub requests:[Option<u64>;MAX_PLAYERS],
    /// Cash donations executed (from, to, amount) and cash requests (slot) for UI sounds.
    pub donations:Vec<(u8,u8,f64)>,
    pub cash_requests:Vec<u8>,
    /// Each player's lobby hero (Simulation.StockStandardTowerInventory(inventory, playerHero):
    /// their own inventory holds only their hero, one of it; two players may pick the same one).
    pub heroes:[Option<String>;MAX_PLAYERS],
    /// The Powers' behaviours (game/powers.json), by id, for Action::Power.
    pub powers:BTreeMap<String,serde_json::Value>,
    /// Continues applied (player, Monkey Money price), for the presser's own profile to pay
    /// (UnityToSimulation.ContinueAction_Impl: the local player's SpendMonkeyMoney).
    pub continues:Vec<(u8,u32)>,
    /// Powers used (player, id), for each player's own profile to pay.
    pub powers_used:Vec<(u8,String)>,
    /// Powers each player has used this match (CalloutPoweredUp; powers_used is drained each frame).
    pub powers_count:[u32;MAX_PLAYERS],
    /// Each player's cash given to the others (CalloutMostGenerous), on top of the simulation's
    /// per-player stats (Game::coop_stats, which this adds their actions' placements, spending and
    /// abilities to).
    pub gifted:[f64;MAX_PLAYERS],pub received:[f64;MAX_PLAYERS],
    /// The co-op victory's Freeplay presses (CoopVictoryScreen.FreeplayClick; each player's
    /// CoopConfirmFreeplayPanel ticks): the match enters freeplay once every player still in it
    /// has pressed it (NetworkedUnityToSimulation.EnterFreeplay_Impl).
    pub freeplay_confirmed:[bool;MAX_PLAYERS],
    /// Emotes sent (player, emote id), for the HUD to show.
    pub emotes:Vec<(u8,String)>,
    /// Named Monkey names sent (player, key, name), for the tower panel.
    pub monkey_names:Vec<(u8,String,String)>,
    /// The game as the match began (before any frame), for Action::Restart; and whether a
    /// restart happened (for the main loop to drop what it holds of the old game).
    pub start:Option<Box<Game>>,pub restarted:bool,
}
impl Replica{
    pub fn new(slots:Vec<u8>)->Result<Self,String>{
        if slots.len()<2||slots.len()>MAX_PLAYERS||!slots.contains(&0)||slots.iter().enumerate().any(|(i,s)|*s as usize>=MAX_PLAYERS||slots[..i].contains(s)){return Err("Invalid co-op players".into());}
        Ok(Self{slots,owners:BTreeMap::new(),pointers:[None;MAX_PLAYERS],sequences:[0;MAX_PLAYERS],frame:0,speed:1,auto_start:true,remaining:0,placed:Vec::new(),requests:[None;MAX_PLAYERS],donations:Vec::new(),cash_requests:Vec::new(),
            heroes:Default::default(),powers:BTreeMap::new(),continues:Vec::new(),powers_used:Vec::new(),powers_count:[0;MAX_PLAYERS],emotes:Vec::new(),monkey_names:Vec::new(),gifted:[0.0;MAX_PLAYERS],received:[0.0;MAX_PLAYERS],freeplay_confirmed:[false;MAX_PLAYERS],start:None,restarted:false})
    }
    pub fn owns(&self,slot:u8,id:u64)->bool{self.owners.get(&id)==Some(&slot)}
    /// RestartAction: the game as the match began, for the players still in it (their wallets
    /// split the starting cash again when one has left), nothing owned, the speed back to 1.
    fn restart(&mut self,g:&mut Game,start:Game){
        let players=start.coop_wallets.as_ref().map(|w|w.players.clone()).unwrap_or_default();
        *g=start;
        if players!=self.slots{g.coop_wallets=None;}
        self.owners.clear();self.pointers=[None;MAX_PLAYERS];self.placed.clear();self.requests=[None;MAX_PLAYERS];self.donations.clear();self.cash_requests.clear();
        self.gifted=[0.0;MAX_PLAYERS];self.received=[0.0;MAX_PLAYERS];self.freeplay_confirmed=[false;MAX_PLAYERS];self.powers_count=[0;MAX_PLAYERS];
        self.speed=1;self.restarted=true;
        let _=self.prepare(g);
    }
    /// Rebuilds the game as the match began (`start`) with this replica as it was then, for the
    /// match's frames to be played again from the first: a resync after this player's game went
    /// out of sync with the host's. The lobby setup (players, heroes, Powers) stays.
    pub fn resync(&mut self,g:&mut Game)->Result<(),String>{
        let start=self.start.as_ref().ok_or("No match start to resync from")?;
        *g=(**start).clone();
        let mut fresh=Replica::new(self.slots.clone())?;
        fresh.heroes=self.heroes.clone();fresh.powers=std::mem::take(&mut self.powers);fresh.start=self.start.take();
        fresh.restarted=true;
        *self=fresh;
        self.prepare(g)
    }
    pub fn prepare(&mut self,g:&mut Game)->Result<(),String>{
        if g.coop_wallets.is_none(){g.coop_init_cash(self.slots.clone())?;}
        if let Some(w)=&mut g.coop_wallets{for t in &g.towers{if t.sub.is_none()&& let Some(slot)=self.owners.get(&t.id){w.owners.insert(t.id,*slot);}}}
        Ok(())
    }
    pub fn ability(&self,g:&Game,slot:u8,name:&str)->Option<Action>{
        g.towers.iter().enumerate().filter(|(_,t)|self.owns(slot,t.id)).find_map(|(i,t)|{
            let tier=g.tier(i)?;let (index,_)=tier.abilities.iter().enumerate().find(|(_,a)|a.name==name)?;
            if t.ability_cd.get(name).copied().unwrap_or(0.0)>0.0{return None;}
            Some(Action::Ability{tower:t.id,index:index as u16,at:None,target:None})
        })
    }
    fn tower(&self,g:&Game,slot:u8,id:u64)->Option<usize>{
        if !self.owns(slot,id){return None;}
        g.towers.iter().position(|t|t.id==id&&t.sub.is_none())
    }
    fn inherit(&mut self,g:&mut Game){
        // Newly spawned sentries and pets inherit their creator's owner.
        for tower in &g.towers{
            if let Some(parent)=tower.sub.as_ref().and_then(|s|self.owners.get(&s.parent).copied()){
                self.owners.entry(tower.id).or_insert(parent);
            }
        }
        let alive:std::collections::HashSet<_>=g.towers.iter().map(|t|t.id).collect();
        self.owners.retain(|id,_|alive.contains(id));
        if let Some(w)=&mut g.coop_wallets{for t in &g.towers{if t.sub.is_none()&& let Some(slot)=self.owners.get(&t.id){w.owners.insert(t.id,*slot);}}}
        g.coop_pointers.clear();
        for (&id,&slot) in &self.owners{g.coop_pointers.insert(id,self.pointers[slot as usize]);}
    }
    /// Player `slot` left: Simulation.RedistributeTowers (@0x180b4a5a0). Their towers (not sub
    /// towers) are ordered by worth, most first (OrderByDescending(t => t.worth): the
    /// OrderedEnumerable is built with descending = 1; stable, so ties keep placement order), and
    /// dealt to the remaining players in input order, snake fashion (0, 1, .., n-1, n-1, .., 0,
    /// 0, ..); each tower's sub towers and its projectiles go with it, and the rest of their
    /// projectiles (cash left lying, here their wallet's sold-tower entries) carry on the same
    /// deal. Towers with destroyTowerOnRedistribution are destroyed (only RareQuincyActionFigure,
    /// not in the clone). Their cash: Simulation.RemovePlayer (VERIFIED-DECOMP @0x180b4c1e0) drops
    /// their CashManager and, when it isActivePlayer (always, a playing slot), adds cash / n (f64)
    /// to each of the n remaining players' (Wallets::remove); RedistributePlayerInventory
    /// (@0x180b4a110) counts each dealt tower in its new owner's TowerInventory (the clone's
    /// per-player tier limits count towers by owner, so they follow).
    fn leave(&mut self,g:&mut Game,slot:u8)->bool{
        if !self.slots.contains(&slot)||self.slots.len()<2{return false;}
        // Mod API (versus, `docs/dev/research/mod-versus.md` sec. 8 item 2): `before_player_left`
        // returning `cancel` keeps the redistribution from running: the leaver's towers stay
        // theirs (nobody can sell or upgrade them), their cash and debt go with them, their
        // placement areas stay closed and their Geraldo stock stays theirs.
        let keep=g.mod_runtime.listens("before_player_left")&&{
            let players:Vec<u8>=g.mod_players().into_iter().filter(|&p|p!=slot).collect();
            g.mod_intercept("before_player_left",crate::mod_runtime::Payload::json(serde_json::json!({"player":slot,"players":players}))).cancel
        };
        self.slots.retain(|&s|s!=slot);
        // (One who left no longer holds up freeplay.)
        self.freeplay_if_all(g);
        if keep{
            if let Some(w)=&mut g.coop_wallets{w.drop_player(slot);}
            self.pointers[slot as usize]=None;self.requests[slot as usize]=None;
            return true;
        }
        let mut remaining=self.slots.clone();remaining.sort_unstable();
        let (mut at,mut up)=(0usize,true);
        let mut deal=||{let to=remaining[at];
            if up{at+=1;if at>=remaining.len(){up=false;at=remaining.len()-1;}}
            else if at==0{up=true;}else{at-=1;}
            to};
        let mut theirs:Vec<(u64,f64)>=g.towers.iter().filter(|t|t.sub.is_none()&&self.owners.get(&t.id)==Some(&slot)).map(|t|(t.id,t.invested)).collect();
        theirs.sort_by(|a,b|b.1.total_cmp(&a.1));
        let mut given:BTreeMap<u64,u8>=BTreeMap::new();
        for (id,_) in theirs{given.insert(id,deal());}
        // Sub towers follow their parent, whoever it went to.
        let subs:Vec<(u64,u64)>=g.towers.iter().filter_map(|t|t.sub.as_ref().map(|s|(t.id,s.parent))).collect();
        for (id,parent) in subs{
            if self.owners.get(&id)!=Some(&slot){continue;}
            let to=given.get(&parent).copied().or_else(||self.owners.get(&parent).copied().filter(|o|*o!=slot)).unwrap_or_else(&mut deal);
            given.insert(id,to);
        }
        for (&id,&to) in &given{self.owners.insert(id,to);}
        // Whoever got their Geraldo gets his shop stock too.
        if let Some(to)=g.towers.iter().find(|t|t.sub.is_none()&&g.tower_defs[t.def].0=="Geraldo"&&given.contains_key(&t.id)).map(|t|given[&t.id]){
            g.combine_item_stock(slot,to);
        }
        // Simulation.RedistributePlacementAreaInventory (@0x180b49d70): their areas open to everyone.
        if let Some(a)=&mut g.coop_areas{for area in &mut a.areas{if area.owner==Some(slot){area.owner=None;}}}
        if let Some(w)=&mut g.coop_wallets{
            let ids:Vec<u64>=w.owners.iter().filter(|(_,o)|**o==slot).map(|(id,_)|*id).collect();
            for id in ids{let to=given.get(&id).copied().unwrap_or_else(&mut deal);w.owners.insert(id,to);}
            w.remove(slot);
        }
        self.pointers[slot as usize]=None;self.requests[slot as usize]=None;
        true
    }
    /// The co-op victory screen's players: names and lobby profiles from the match start, each
    /// one's session (the simulation's per-player stats with their towers' pops and damage now,
    /// Powers used, cash given less received, their best Paragon's degree) and their towers.
    pub fn end_view(&self,g:&Game,setup:&rrbtd6_coop::MatchStart,me:u8,away:&[u8],reward:u64,hero_icon:impl Fn(u8,&str)->Option<String>)->crate::coop_end::CoopEndView{
        let players=setup.room.players.iter().filter(|p|self.slots.contains(&p.slot)).map(|p|{
            let i=p.slot as usize;
            let towers:Vec<u64>=self.owners.iter().filter(|(_,o)|**o==p.slot).map(|(id,_)|*id).collect();
            let mut stats=g.coop_stats.get(i).copied().unwrap_or_default();
            for t in g.towers.iter().filter(|t|towers.contains(&t.id)){stats.pops+=t.pops;stats.damage+=t.damage;}
            let paragon_degree=g.towers.iter().filter(|t|towers.contains(&t.id)).filter_map(|t|t.paragon.as_ref().map(|p|p.0)).max().unwrap_or(0);
            let session=crate::callouts::CoopSession{stats,powers:self.powers_count[i],instas:0,
                generous:self.gifted[i]-self.received[i],paragon_degree,boss_damage:stats.boss_damage as f64};
            crate::coop_end::CoopEndPlayer{slot:p.slot,name:p.name.clone(),level:p.profile.level,medal:p.profile.medal,medals:p.profile.medals,
                hero_icon:(!p.profile.hero.is_empty()).then(||hero_icon(p.slot,&p.profile.hero)).flatten(),
                banner:Some(crate::custom_picture::shown(&p.profile.banner,p.slot==me,crate::custom_picture::Kind::Banner).to_owned()).filter(|b|!b.is_empty()),session,towers,away:away.contains(&p.slot),confirmed:self.freeplay_confirmed[i]}
        }).collect();
        crate::coop_end::CoopEndView{me,players,reward}
    }
    /// Everyone still in the match pressed Freeplay: it starts (for all, at once).
    fn freeplay_if_all(&mut self,g:&mut Game){
        if g.won&&!g.freeplay&&self.slots.iter().all(|&s|self.freeplay_confirmed[s as usize]){g.start_freeplay();self.freeplay_confirmed=[false;MAX_PLAYERS];}
    }
    /// Towers made by the player's action (from index `before` on) are theirs, except one a mod
    /// placed for a player meanwhile (`place_tower` with `player`: already in the wallets' owners).
    fn claim(&mut self,g:&mut Game,before:usize,slot:u8){
        for tower in &g.towers[before.min(g.towers.len())..]{
            let to=g.coop_wallets.as_ref().and_then(|w|w.owners.get(&tower.id).copied()).unwrap_or(slot);
            self.owners.insert(tower.id,to);
            if tower.sub.is_none()&& let Some(w)=&mut g.coop_wallets{w.owners.insert(tower.id,to);}
        }
    }
    fn action(&mut self,g:&mut Game,slot:u8,action:&Action)->bool{
        let before=g.stats;
        g.coop_actor(slot);let accepted=self.apply_action(g,slot,action);g.coop_end_actor();
        // The acting player's share of what the action added to the session stats.
        if accepted&&(slot as usize)<4{
            let (after,st)=(g.stats,&mut g.coop_stats[slot as usize]);
            st.towers_placed+=after.towers_placed.saturating_sub(before.towers_placed);
            for k in 0..5{st.sets[k]+=after.sets[k].saturating_sub(before.sets[k]);}
            st.cash_spent+=(after.cash_spent-before.cash_spent).max(0.0);
            match action{
                Action::Ability{..}=>st.abilities+=1,
                Action::Donate{to,amount}=>{self.gifted[slot as usize]+=amount;if let Some(r)=self.received.get_mut(*to as usize){*r+=amount;}},
                _=>{},
            }
        }
        accepted
    }
    fn apply_action(&mut self,g:&mut Game,slot:u8,action:&Action)->bool{
        match action{
            Action::Donate{to,amount}=>{
                // The actor fields are only a compatibility view. Synchronize them
                // after the transfer before the wrapper saves that view back.
                let accepted=g.coop_wallets.as_mut().is_some_and(|w|w.transfer(slot,*to,*amount));
                if accepted{self.donations.push((slot,*to,*amount));}
                g.coop_restore_cash();accepted
            },
            Action::RequestCash=>{
                let previous=self.requests[slot as usize];
                if previous.is_some_and(|at|self.frame.saturating_sub(at)<50){return false;}
                self.requests[slot as usize]=Some(self.frame);self.cash_requests.push(slot);true
            },
            Action::Place{kind,at}=>{
                let Some(def)=g.tower_defs.iter().position(|(id,_)|id==kind)else{return false;};
                if g.hero_def(def).is_some(){
                    // Only the player's own hero, once.
                    if self.heroes[slot as usize].as_deref()!=Some(kind.as_str()){return false;}
                    if g.towers.iter().any(|t|t.sub.is_none()&&g.hero_def(t.def).is_some()&&self.owns(slot,t.id)){return false;}
                }else if !g.shop.iter().any(|s|s.id==*kind){return false;}
                let before=g.towers.len();
                if !g.place(def,*at){return false;}
                self.claim(g,before,slot);
                true
            },
            // Sun Temple and Paragon sacrifices take the matching towers whoever owns them
            // (MonkeyTemple.StartSacrifice @0x180d43510: GetTowersInRange, no owner check, each
            // destroyed for its own owner; ParagonTower.StartSacrifice @0x180d54a50: every tower
            // of the base id). The buyer pays from their own cash (CanUpgradeTowerParagon
            // @0x180c26fb0: the tower's owner only, Simulation.GetCash(inputId)).
            Action::Upgrade{tower,path}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                g.upgrade(t,*path as usize)
            },
            Action::Paragon{tower,extra}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                g.buy_paragon(t,*extra)
            },
            Action::Item{index,at}=>{
                let i=*index as usize;
                if i>=g.geraldo_items().len(){return false;}
                if g.item_needs_target(i)!=at.is_some(){return false;}
                let before=g.towers.len();
                if !g.use_item(i,at.unwrap_or([0.0,0.0])){return false;}
                self.claim(g,before,slot);true
            },
            // (Mod API: `on_player_left` with the player and who is left, after the
            // redistribution; the actor is gone, so `ctx.player` is -1.)
            Action::Leave=>{
                if !self.leave(g,slot){return false;}
                if g.mod_runtime.listens("on_player_left"){
                    g.coop_restore_cash();
                    let players=g.mod_players();
                    g.mod_event_player("on_player_left",None,slot as f64,||serde_json::json!({"player":slot,"players":players}));
                }
                true
            },
            Action::Emote{id}=>{if id.is_empty()||id.len()>64{return false;}self.emotes.push((slot,id.clone()));true},
            Action::MonkeyName{key,name}=>{self.monkey_names.push((slot,key.clone(),name.clone()));true},
            // (Its Leave follows in the frame.)
            Action::Remove{..}=>true,
            Action::Continue=>{
                if !g.game_over||!g.continue_enabled(){return false;}
                let cost=g.continue_cost();g.continue_after_defeat();self.continues.push((slot,cost));true
            },
            Action::Restart=>{
                if !g.game_over{return false;}
                let Some(start)=self.start.as_ref()else{return false;};
                self.restart(g,(**start).clone());true
            },
            // The script's operations act for the player who pressed it (their wallet).
            // Only an event one of that mod's widgets shown to them binds to a button (its widget
            // actions): a player can't call any other function of the mod's script.
            Action::ModEvent{owner,event}=>{
                if !g.mod_runtime.widgets.iter().any(|w|w.owner==*owner&&w.widget.shown_to(slot)&&w.widget.actions.values().any(|e|e==event)){return false;}
                g.mod_event(event,Some(owner));true
            },
            Action::ModTowerEvent{owner,event,tower}=>{
                if !g.mod_runtime.widgets.iter().any(|w|w.owner==*owner&&w.widget.shown_to(slot)&&!w.widget.tower_types.is_empty()&&w.widget.actions.values().any(|e|e==event)){return false;}
                if !self.owns(slot,*tower){return false;}
                g.mod_event_player(event,Some(owner),slot as f64,||serde_json::json!({"tower":*tower,"player":slot}));true
            },
            Action::ModPick{owner,tag,at}=>{
                // (A pick the mod asked of another player only is refused.)
                if !g.mod_runtime.active()||!g.mod_runtime.pick_allowed(owner,tag,slot){return false;}
                g.mod_map_pick(owner,tag,*at);true
            },
            // Mods' key and mouse events, for this player (`mod_input`).
            Action::ModInput{events,dropped,look,messages}=>{
                if !g.mod_runtime.active(){return false;}
                g.mod_input(slot,events,*dropped,*look,messages);true
            },
            Action::Power{id,at}=>{
                let Some(behaviors)=self.powers.get(id).cloned()else{return false;};
                // (The room's Powers rule: off, or only the utility ones.)
                if !g.power_allowed(id)||!g.power_usable(id,&behaviors){return false;}
                // (As single player: UnityToSimulation.ActivatePower acts at the next step's start;
                // a Power tower is registered to the player then, `step` claims it.)
                if !g.queue_power(id,&behaviors,*at){return false;}
                self.powers_used.push((slot,id.clone()));self.powers_count[slot as usize]+=1;true
            },
            Action::Sell{tower}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                // Selling a ship must not silently sell another player's deck towers.
                if g.towers.iter().any(|other|other.deck.is_some_and(|(id,_)|id==*tower)&&!self.owns(slot,other.id)){return false;}
                // (The sell button's InGame.SellTower: nothing for a blockSelling model.)
                if g.sell_blocked(t){return false;}
                g.sell(t);!g.towers.iter().any(|t|t.id==*tower)
            },
            Action::ThemeUpgrade{tower}=>{
                // (PerformTsmThemeAction_Impl @0x1807e0ec0 acts only for the tower's owner; a map
                // tower the clone gave no owner (the statue: CreateTowerAction's
                // ownerOfReleasedTower) takes anyone's, and Upgrade makes it theirs.)
                if self.owners.get(tower).is_some_and(|&s|s!=slot){return false;}
                let Some(t)=g.towers.iter().position(|x|x.id==*tower&&x.sub.is_none())else{return false;};
                if g.projectile_upgrades(t).is_none(){return false;}
                g.queued_themes.push((*tower,Some(slot)));true
            },
            Action::Target{tower,mode}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                let Some(&mode)=TARGETS.get(*mode as usize)else{return false;};
                if !g.target_modes(t).contains(&mode){return false;}
                g.set_target(t,mode);true
            },
            Action::Point{tower,at}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                if g.is_necro(t){g.necro_select(t,*at);return true;}
                if g.tech_spawn_at(t,*at){return true;}
                // P-PATROL: a patrol pick's two points come one by one.
                if g.towers[t].target==TargetMode::Patrol&&g.patrol_model(t).is_some(){return g.patrol_click(t,*at);}
                if !g.uses_point(t){return false;}
                g.set_point(t,*at)
            },
            Action::StartRound=>{g.start_round();true},
            Action::Pointer{at}=>{self.pointers[slot as usize]=Some(*at);true},
            Action::Collect{at}=>{g.collect_cash(*at);true},
            Action::Speed{value}=>{self.speed= *value;true},
            Action::AutoStart{value}=>{self.auto_start= *value;true},
            Action::Freeplay=>{
                if !g.won||g.freeplay||self.freeplay_confirmed[slot as usize]{return false;}
                self.freeplay_confirmed[slot as usize]=true;
                self.freeplay_if_all(g);true
            },
            Action::Special{tower}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};g.toggle_stance(t);g.collect_bank(t);true
            },
            // The selection menu's settings, as the single-player handlers apply them.
            Action::Tower{tower,change}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                match change{
                    TowerChange::CamoPriority(on)=>{g.towers[t].camo_prio= *on;true},
                    TowerChange::Submerged(on)=>{
                        if !g.can_submerge(t){return false;}
                        g.towers[t].submerged= *on;
                        if !*on&&g.towers[t].target==TargetMode::Submerge{g.towers[t].target=TargetMode::First;}
                        true
                    },
                    TowerChange::Reverse=>{g.reverse_air(t);true},
                    TowerChange::Hand{left}=>{g.towers[t].flip= *left;true},
                    TowerChange::LeftTarget(code)=>{let Some(&mode)=TARGETS.get(*code as usize)else{return false;};g.towers[t].left_target=mode;true},
                    TowerChange::DefaultPoint=>{g.default_point(t);true},
                    TowerChange::Stance=>g.toggle_stance(t),
                    TowerChange::CollectBank=>{g.collect_bank(t);true},
                    // (BankDeposits.OnTsmThemeAction: from the tower owner's cash, the actor's here.)
                    TowerChange::RegrowLink{farm}=>{let Some(f)=g.towers.iter().position(|x|x.id==*farm)else{return false;};g.regrow_link(t,f)},
                    TowerChange::TechManual(on)=>g.tech_set_manual(t,*on),
                    TowerChange::BankDeposit=>{let v=g.bank_deposit_amount(t);if v<=0.0{return false;}g.bank_deposit(t);true},
                    TowerChange::MovePet{slot,at}=>g.move_pet(t,*slot as usize,*at),
                    // (Only a tower BeastHandlerLeash's merge list holds for that slot.)
                    TowerChange::Merge{slot,into}=>{
                        let slot=*slot as usize;
                        let Some(dst)=g.merge_targets(t,slot).into_iter().find(|&d|g.towers[d].id==*into)else{return false;};
                        g.merge_beast(t,slot,dst)
                    },
                }
            },
            // Map.SellRemoveable takes the cash of the player who bought it; anyone may.
            Action::Removeable{index}=>g.sell_removeable(*index as usize),
            Action::MapClick{index}=>g.map_click_index(*index as usize),
            Action::Gizmo{index}=>{if (*index as usize)<g.gizmo_count(){g.queued_gizmos.push((*index as usize,Some(slot)));}true}
            Action::CollectBanks=>{
                let banks:Vec<usize>=(0..g.towers.len()).filter(|&o|g.towers[o].bank>0.0&&self.owns(slot,g.towers[o].id)).collect();
                for o in banks{g.collect_bank(o);}
                true
            },
            Action::Ability{tower,index,at,target}=>{
                let Some(t)=self.tower(g,slot,*tower)else{return false;};
                let other=if let Some(id)=target{let Some(index)=g.towers.iter().position(|t|t.id==*id)else{return false;};Some(index)}else{None};
                g.coop_ability(t,*index as usize,*at,other)
            },
        }
    }
    pub fn active(&self)->bool{self.remaining>0}
    pub fn begin(&mut self,g:&mut Game,frame:&Frame)->Result<Vec<bool>,String>{
        if self.active()||frame.number!=self.frame+1||frame.actions.len()>128{return Err("Simulation frame is out of order".into());}
        // Validate the entire batch before mutating anything.
        let mut sequences=self.sequences;
        for input in &frame.actions{
            if !self.slots.contains(&input.slot)||!input.action.valid(){return Err("Invalid co-op action".into());}
            let seq=&mut sequences[input.slot as usize];
            if input.sequence!=*seq+1{return Err("Co-op input sequence differs".into());}*seq=input.sequence;
        }
        self.sequences=sequences;
        self.prepare(g)?;
        let mut results=Vec::new();
        for input in &frame.actions{
            let accepted=self.action(g,input.slot,&input.action);
            if accepted&&matches!(input.action,Action::Place{..})
                && let Some(t)=g.towers.iter().rev().find(|t|t.sub.is_none()&&self.owns(input.slot,t.id)){self.placed.push((input.slot,t.id));}
            results.push(accepted);
        }
        self.inherit(g);self.remaining=STEPS_PER_FRAME;Ok(results)
    }
    pub fn step(&mut self,g:&mut Game)->bool{
        if !self.active(){return false;}
        g.coop_restore_cash();
        g.step();if self.auto_start&&g.round>g.start_round&&!g.block_auto{g.start_round();}
        // (A queued Power's tower: its player, from the wallet's owners.)
        if let Some(w)=&g.coop_wallets{for t in &g.towers{if t.sub.is_none()&&!self.owners.contains_key(&t.id)&& let Some(s)=w.owners.get(&t.id){self.owners.insert(t.id,*s);}}}
        self.remaining-=1;
        if self.remaining==0{self.frame+=1;self.inherit(g);return true;}false
    }
    #[cfg(test)]
    pub fn apply(&mut self,g:&mut Game,frame:&Frame)->Result<Vec<bool>,String>{
        let results=self.begin(g,frame)?;
        while self.active(){self.step(g);}Ok(results)
    }
    /// Diagnostic checksum, including private simulation clocks/RNG. This is not
    /// yet a full-state serializer and must not be treated as proof of determinism.
    pub fn digest(&self,g:&Game)->[u8;32]{
        let mut hash=blake3::Hasher::new();hash.update(&g.coop_digest());
        hash.update(&self.frame.to_le_bytes());
        hash.update(&[self.speed,self.auto_start as u8]);
        for request in self.requests{hash.update(&request.unwrap_or(u64::MAX).to_le_bytes());}
        hash.update(&serde_json::to_vec(&(&self.owners,&self.pointers,&self.sequences)).expect("finite validated replica state"));
        *hash.finalize().as_bytes()
    }
}

/// UI-only optimistic record of a locally queued `Action::Place` until its frame executes.
#[derive(Clone,Debug)]
pub struct PendingPlace{pub seq:u64,pub def:usize,pub kind:String,pub at:[f32;2],pub cost:f64,pub is_hero:bool,pub free_used:bool}

pub struct Runtime{pub replica:Replica,acc:f32,host_acc:f32,
    /// Replaying a backlog of frames (a rejoin's catch-up: the game's CoopSyncingPopup).
    pub catching_up:bool,
    /// Optimistic local placements awaiting their host frame (never enters simulation state).
    pub pending_places:Vec<PendingPlace>,
    /// Local `Action::Place` inputs rejected by the simulation, surfaced once for HUD feedback.
    pub rejected_places:Vec<(String,[f32;2])>,
    /// True when `restarted` came from a mid-match resync rather than a user `Action::Restart`.
    pub resynced:bool}
/// More frames queued than this: replay them as fast as a frame's time allows.
const CATCH_UP_BACKLOG:usize=2*rrbtd6_coop::IN_FLIGHT;
/// A render frame's time for replaying (the rest draws the frame).
const CATCH_UP_BUDGET:std::time::Duration=std::time::Duration::from_millis(40);
impl Runtime{
    pub fn new(slots:Vec<u8>,g:&mut Game)->Result<Self,String>{let mut replica=Replica::new(slots)?;replica.prepare(g)?;Ok(Self{replica,acc:0.0,host_acc:0.0,catching_up:false,pending_places:Vec::new(),rejected_places:Vec::new(),resynced:false})}
    /// Queues a local `Action::Place` ghost and cash/hero reservation until its frame arrives.
    pub fn queue_place(&mut self,g:&Game,seq:u64,def:usize,at:[f32;2]){
        let Some((kind,_))=g.tower_defs.get(def) else{return};
        let used=self.pending_free(kind);
        let free_used=g.free_tower_count(def)>used;
        let cost=g.place_cost_after(def,at,used);
        self.pending_places.push(PendingPlace{seq,def,kind:kind.clone(),at,cost,is_hero:g.hero_def(def).is_some(),free_used});
    }
    pub fn pending_cash(&self)->f64{self.pending_places.iter().map(|p|p.cost).sum()}
    pub fn pending_free(&self,kind:&str)->i32{self.pending_places.iter().filter(|p|p.free_used&&p.kind==kind).count() as i32}
    pub fn pending_hero(&self)->bool{self.pending_places.iter().any(|p|p.is_hero)}
    /// True if placing `def` at `p` overlaps an unconfirmed local placement ghost.
    pub fn pending_overlaps(&self,g:&Game,def:usize,p:[f32;2])->bool{
        let Some((_,d))=g.tower_defs.get(def) else{return false};
        let my_foot=d.foot.clone().unwrap_or_default();
        if my_foot.ignore_overlap{return false;}
        self.pending_places.iter().any(|q|{
            let Some((_,od))=g.tower_defs.get(q.def) else{return false};
            let ef=od.foot.clone().unwrap_or_default();
            !ef.no_block&&od.radius>0.0&&Game::footprints_overlap(p,d.radius,my_foot.rect,q.at,od.radius,ef.rect)
        })
    }
    /// Placement validity in co-op including local pending cash, free charges, hero slot, and ghosts.
    pub fn place_ok(&self,g:&Game,def:usize,p:[f32;2])->bool{
        let Some((kind,_))=g.tower_defs.get(def) else{return false};
        g.can_place_now(def,p,self.pending_cash(),self.pending_free(kind),self.pending_hero())&&!self.pending_overlaps(g,def,p)
    }
    fn begin_frame(&mut self,g:&mut Game,frame:&Frame,me:u8)->Result<(),String>{
        let results=self.replica.begin(g,frame)?;
        for (input,accepted) in frame.actions.iter().zip(results){
            if input.slot==me&&!accepted&& let Action::Place{kind,at}=&input.action{
                self.rejected_places.push((kind.clone(),*at));
            }
        }
        let done_seq=self.replica.sequences[me as usize];
        self.pending_places.retain(|p|p.seq>done_seq);
        if self.replica.restarted{self.pending_places.clear();self.rejected_places.clear();}
        Ok(())
    }
    pub fn update(&mut self,g:&mut Game,front:&mut crate::frontend::FrontEnd,dt:f32)->Result<(),String>{
        front.coop_poll();
        if front.coop_failed(){return Err(front.coop_status().to_owned());}
        let me=front.coop_slot();
        if !front.coop_running(){self.acc=0.0;self.host_acc=0.0;g.coop_project_cash(me);return Ok(());}
        // Out of sync with the host: rebuilt as the match began; the queued frames (every one so
        // far) replay below as a backlog, acknowledged again.
        if front.coop_take_resync().is_some(){self.replica.resync(g)?;self.acc=0.0;self.pending_places.clear();self.rejected_places.clear();self.resynced=true;}
        g.coop_restore_cash();
        if front.coop_host(){
            self.host_acc+=dt.min(0.25)*self.replica.speed as f32;
            while self.host_acc>=STEPS_PER_FRAME as f32/crate::game::FPS{
                front.coop_send(rrbtd6_coop::Command::Advance);
                self.host_acc-=STEPS_PER_FRAME as f32/crate::game::FPS;
            }
        }
        // A rejoin's backlog (the whole match after closing the game) replays as fast as the frame's
        // time allows, acknowledging as it goes; then the match goes on at its speed.
        self.catching_up=front.coop_backlog()>CATCH_UP_BACKLOG;
        if self.catching_up{
            let began=std::time::Instant::now();
            // Cap catch-up frames per render frame so synchronous Ack bursts don't flood the channel.
            let mut acks=0usize;
            while began.elapsed()<CATCH_UP_BUDGET&&acks<32{
                if !self.replica.active(){
                    let Some(frame)=front.coop_frame()else{break};
                    self.begin_frame(g,&frame,me)?;
                }
                if self.replica.step(g){
                    let digest=self.replica.digest(g);
                    front.coop_send(rrbtd6_coop::Command::Ack{frame:self.replica.frame,digest});
                    acks+=1;
                }
            }
            self.acc=0.0;g.coop_project_cash(me);return Ok(());
        }
        // Drain mild jitter backlogs smoothly so input delay doesn't accumulate across spikes.
        let backlog=front.coop_backlog();
        let drain_scale=if backlog>=4{1.35}else if backlog>=2{1.15}else{1.0};
        self.acc+=dt.min(0.25)*self.replica.speed as f32*drain_scale;
        while self.acc>=1.0/crate::game::FPS{
            if !self.replica.active(){
                let Some(frame)=front.coop_frame()else{self.acc=0.0;break;};
                self.begin_frame(g,&frame,me)?;
            }
            if self.replica.step(g){
                let digest=self.replica.digest(g);
                front.coop_send(rrbtd6_coop::Command::Ack{frame:self.replica.frame,digest});
                if self.replica.frame==180&&std::env::var_os("RRBTD6_COOP_PLAYTEST").is_some()
                    && let Some(path)=std::env::var_os("RRBTD6_COOP_RESULT_OUT"){
                        let result=serde_json::json!({"contentTowers":g.tower_defs.iter().filter(|(_,d)|d.model.is_some()).map(|(id,_)|id).collect::<Vec<_>>(),"frame":self.replica.frame,"digest":digest,"owners":self.replica.owners,"cash":g.cash,"wallets":g.coop_wallets.as_ref().map(|w|w.balances),"debts":g.coop_wallets.as_ref().map(|w|w.debts),"popped":g.popped,"round":g.round,"towers":g.towers.iter().map(|t|(&g.tower_defs[t.def].0,t.id,t.tiers)).collect::<Vec<_>>()});
                        std::fs::write(path,result.to_string()).map_err(|e|e.to_string())?;
                    }
            }
            self.acc-=1.0/crate::game::FPS;
        }
        g.coop_project_cash(me);Ok(())
    }
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::game::tests_support;
    use rrbtd6_coop::Input;
    fn input(slot:u8,sequence:u64,action:Action)->Input{Input{slot,sequence,action}}
    fn spots()->[[f32;2];2]{let mut g=tests_support::game();let dart=g.tower_defs.iter().position(|(n,_)|n=="DartMonkey").unwrap();let a=tests_support::place_near(&mut g,dart,180.0);let p=g.towers[a].pos;let b=tests_support::place_near(&mut g,dart,240.0);[p,g.towers[b].pos]}
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn freeplay_starts_once_every_player_has_pressed_it(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::Freeplay)]}).unwrap(),vec![false],"only after a win");
        g.won=true;
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(0,2,Action::Freeplay),input(0,3,Action::Freeplay)]}).unwrap(),vec![true,false]);
        assert!(!g.freeplay&&r.freeplay_confirmed[0]);
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(1,1,Action::Freeplay)]}).unwrap(),vec![true]);
        assert!(g.freeplay,"the last press starts it for everyone");
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_power_tower_acts_at_the_next_step_and_belongs_to_its_user(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();r.prepare(&mut g).unwrap();
        assert!(g.power_usable("BananaFarmer",&serde_json::Value::Null));
        r.powers.insert("BananaFarmer".into(),serde_json::Value::Null);
        let [a,_]=spots();
        assert!(r.begin(&mut g,&Frame{number:1,actions:vec![input(1,1,Action::Power{id:"BananaFarmer".into(),at:a})]}).unwrap()[0]);
        assert!(g.towers.is_empty(),"queued until the step");
        while r.active(){r.step(&mut g);}
        let t=g.towers.iter().find(|t|t.sub.is_none()).expect("the farmer");
        assert!(r.owns(1,t.id));assert_eq!(g.coop_wallets.as_ref().unwrap().owners.get(&t.id),Some(&1));
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn free_towers_belong_to_their_player(){
        let mut g=tests_support::game();g.cash=2000.0;let mut r=Replica::new(vec![0,1]).unwrap();r.prepare(&mut g).unwrap();
        g.coop_free[1].push(("DartMonkey".into(),1));
        let [a,b]=spots();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::Place{kind:"DartMonkey".into(),at:a}),input(1,1,Action::Place{kind:"DartMonkey".into(),at:b})]}).unwrap(),vec![true,true]);
        let w=g.coop_wallets.as_ref().unwrap();
        assert!(w.balances[0]<1000.0,"player 1 pays");assert_eq!(w.balances[1],1000.0,"player 2's free Dart");
        assert!(g.coop_free[1].iter().all(|(_,n)|*n==0));
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_restart_puts_everyone_back_at_the_start(){
        let mut g=tests_support::game();g.cash=650.0;let mut r=Replica::new(vec![0,1]).unwrap();r.prepare(&mut g).unwrap();
        r.start=Some(Box::new(g.clone()));let start=g.coop_digest();
        let [a,_]=spots();
        r.apply(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::Place{kind:"DartMonkey".into(),at:a})]}).unwrap();
        assert_eq!(g.towers.len(),1);
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(1,1,Action::Restart)]}).unwrap(),vec![false],"only after a defeat");
        g.game_over=true;
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(1,2,Action::Restart)]}).unwrap(),vec![true]);
        assert!(g.towers.is_empty()&&!g.game_over&&r.owners.is_empty()&&r.restarted);
        assert_ne!(g.coop_digest(),start,"the frame's steps ran on the new game");
        assert_eq!(r.frame,3,"the frames go on");
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_continue_replays_the_lost_round_for_everyone_and_splits_its_cash(){
        let mut g=tests_support::game();g.cash=0.0;g.coop_init_cash(vec![0,1]).unwrap();let mut r=Replica::new(vec![0,1]).unwrap();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(1,1,Action::Continue)]}).unwrap(),vec![false],"only after a defeat");
        g.round=30;g.round_active=true;g.lives=0.0;g.game_over=true;
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(1,2,Action::Continue),input(0,1,Action::Continue)]}).unwrap(),vec![true,false]);
        assert!(!g.game_over&&!g.round_active&&g.round==30);
        assert_eq!(g.coop_wallets.as_ref().unwrap().balances[..2],[1000.0,1000.0],"200 x 10, shared");
        assert_eq!(r.continues,vec![(1,200)],"only the applied Continue's presser pays");
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn ownership_survives_swap_remove_and_unowned_actions_are_rejected(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();let p=spots();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:(0..2).map(|s|input(s,1,Action::Place{kind:"DartMonkey".into(),at:p[s as usize]})).collect()}).unwrap(),vec![true,true]);
        let host=g.towers[0].id;let guest=g.towers[1].id;
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(1,2,Action::Sell{tower:host}),input(1,3,Action::Upgrade{tower:host,path:0}),input(0,2,Action::Sell{tower:host})]}).unwrap(),vec![false,false,true]);
        assert_eq!(g.towers[0].id,guest);assert!(r.owns(1,guest));
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(1,4,Action::Upgrade{tower:guest,path:0})]}).unwrap(),vec![true]);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn tower_settings_apply_only_to_the_owners_towers(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();let p=spots();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:(0..2).map(|s|input(s,1,Action::Place{kind:"DartMonkey".into(),at:p[s as usize]})).collect()}).unwrap(),vec![true,true]);
        let host=g.towers[0].id;
        let set=|tower,change|Action::Tower{tower,change};
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![
            input(1,2,set(host,TowerChange::CamoPriority(true))),
            input(0,2,set(host,TowerChange::CamoPriority(true))),
            input(0,3,set(host,TowerChange::Hand{left:true})),
            input(0,4,set(host,TowerChange::LeftTarget(20))),
        ]}).unwrap(),vec![false,true,true,false]);
        assert!(g.towers[0].camo_prio&&g.towers[0].flip);
    }
    fn free_spot(g:&Game,kind:&str,d:f32)->[f32;2]{
        let def=g.tower_defs.iter().position(|(n,_)|n==kind).unwrap();
        (0..40).map(|k|g.track.pos((d+25.0*k as f32)%g.track.length())).flat_map(|c|[24.0f32,34.0,44.0,60.0].into_iter().flat_map(move|r|(0..24).map(move|k|{let a=k as f32/24.0*std::f32::consts::TAU;[c[0]+r*a.cos(),c[1]+r*a.sin()]}))).find(|&p|g.can_place(def,p)).unwrap()
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn each_player_places_only_their_own_hero_once(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();
        r.heroes[0]=Some("Quincy".into());r.heroes[1]=Some("Quincy".into());
        let place=|k:&str,at|Action::Place{kind:k.into(),at};
        let a=free_spot(&g,"Quincy",120.0);
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(1,1,place("Gwendolin",a)),input(0,1,place("Quincy",a))]}).unwrap(),vec![false,true]);
        let b=free_spot(&g,"Quincy",260.0);
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(0,2,place("Quincy",b)),input(1,2,place("Quincy",b))]}).unwrap(),vec![false,true]);
        let c=free_spot(&g,"Quincy",380.0);
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(1,3,place("Quincy",c))]}).unwrap(),vec![false]);
        assert_eq!(g.towers.iter().filter(|t|g.hero_def(t.def).is_some()).count(),2);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_paragon_takes_every_players_towers_of_its_kind_and_its_buyer_pays(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();
        let mut frame=0;let mut seq=[0u64;2];
        let mut act=|g:&mut Game,r:&mut Replica,slot:u8,a:Action|{frame+=1;seq[slot as usize]+=1;r.apply(g,&Frame{number:frame,actions:vec![input(slot,seq[slot as usize],a)]}).unwrap()[0]};
        let mut ids=Vec::new();
        for (k,slot) in [(0,0u8),(1,0),(2,1)]{
            let at=free_spot(&g,"DartMonkey",150.0+110.0*k as f32);
            assert!(act(&mut g,&mut r,slot,Action::Place{kind:"DartMonkey".into(),at}));
            let t=g.towers.len()-1;let mut tiers=[0u8;3];tiers[k]=5;g.towers[t].tiers=tiers;ids.push(g.towers[t].id);
        }
        // Not the owner: refused. The owner: every Dart Monkey is sacrificed, whoever's it was.
        assert!(!act(&mut g,&mut r,0,Action::Paragon{tower:ids[2],extra:0.0}));
        let before=g.coop_wallets.as_ref().unwrap().balances;
        assert!(act(&mut g,&mut r,1,Action::Paragon{tower:ids[2],extra:0.0}));
        let after=g.coop_wallets.as_ref().unwrap().balances;
        assert_eq!(after[0],before[0]);assert!(after[1]<before[1]);
        assert_eq!(g.towers.iter().filter(|t|t.sub.is_none()).map(|t|t.id).collect::<Vec<_>>(),vec![ids[2]]);
        assert!(g.towers[0].paragon.is_some());assert!(r.owns(1,ids[2]));assert!(!r.owns(0,ids[0]));
    }
    /// MonkeyTemple.StartSacrifice (VERIFIED-DECOMP @0x180d43510): the towers in range go whoever
    /// owns them (each destroyed as its owner's, Simulation.DestroyTower(tower, tower.owner)), so a
    /// teammate's tower is sacrificed too; the ownership map drops it and two clients agree.
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_sun_temple_sacrifices_a_teammates_tower_in_range_and_clients_agree(){
        let mut ga=tests_support::game();let mut gb=tests_support::game();
        // (As a match does: the room's seed, and each client's prepare.)
        ga.freeplay_seed=1234567;gb.freeplay_seed=1234567;
        let (mut ra,mut rb)=(Replica::new(vec![0,1]).unwrap(),Replica::new(vec![0,1]).unwrap());
        ra.prepare(&mut ga).unwrap();rb.prepare(&mut gb).unwrap();
        let mut frame=0;let mut seq=[0u64;2];
        let mut act=|ga:&mut Game,gb:&mut Game,ra:&mut Replica,rb:&mut Replica,slot:u8,a:Action|{
            frame+=1;seq[slot as usize]+=1;let f=Frame{number:frame,actions:vec![input(slot,seq[slot as usize],a)]};
            let (x,y)=(ra.apply(ga,&f).unwrap()[0],rb.apply(gb,&f).unwrap()[0]);assert_eq!(x,y);
            assert_eq!(ra.digest(ga),rb.digest(gb),"clients disagree at frame {frame}");x};
        let sm=free_spot(&ga,"SuperMonkey",200.0);
        assert!(act(&mut ga,&mut gb,&mut ra,&mut rb,0,Action::Place{kind:"SuperMonkey".into(),at:sm}));
        let temple=ga.towers[0].id;
        for g in [&mut ga,&mut gb]{g.towers[0].tiers=[3,0,0];}
        // Player 1's Dart Monkey right beside it (well inside the temple's range).
        let dart_def=ga.tower_defs.iter().position(|(n,_)|n=="DartMonkey").unwrap();
        let at=(0..24).map(|k|{let a=k as f32/24.0*std::f32::consts::TAU;[sm[0]+22.0*a.cos(),sm[1]+22.0*a.sin()]}).find(|&p|ga.can_place(dart_def,p)).expect("a spot beside the Super Monkey");
        assert!(act(&mut ga,&mut gb,&mut ra,&mut rb,1,Action::Place{kind:"DartMonkey".into(),at}));
        let dart=ga.towers.iter().find(|t|t.def==dart_def).unwrap().id;
        assert!(ra.owns(1,dart));
        for g in [&mut ga,&mut gb]{if let Some(w)=g.coop_wallets.as_mut(){w.balances[0]=1e6;}}
        assert!(act(&mut ga,&mut gb,&mut ra,&mut rb,0,Action::Upgrade{tower:temple,path:0}),"the Sun Temple upgrade");
        assert_eq!(ga.towers.iter().find(|t|t.id==temple).map(|t|t.tiers),Some([4,0,0]));
        assert!(ga.towers.iter().all(|t|t.id!=dart),"the teammate's Dart Monkey was sacrificed");
        assert!(!ra.owns(1,dart)&&!rb.owns(1,dart),"and is gone from the ownership map");
        assert!(ra.owns(0,temple));
        // Play on: both clients stay together.
        assert!(act(&mut ga,&mut gb,&mut ra,&mut rb,1,Action::StartRound));
        for _ in 0..60{act(&mut ga,&mut gb,&mut ra,&mut rb,0,Action::Speed{value:1});}
    }
    /// A Custom room whose rules leave a player's hero out: that player can't place it (the
    /// challenge's SetTowerMaxes, Game::challenge_room), while the hero the rules list can be.
    /// Their hero isn't switched for them (the hero selection's decompile isn't dumped).
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_hero_the_room_rules_leave_out_cant_be_placed(){
        let mut g=tests_support::game();g.freeplay_seed=1234567;
        let tower=|t:&str|rrbtd6_coop::ChallengeTower{tower:t.into(),max:-1,blocked:[0;3]};
        let rules=rrbtd6_coop::Challenge{towers:vec![tower("DartMonkey"),tower("Adora")],..Default::default()};
        assert!(rules.excludes_hero("Quincy")&&!rules.excludes_hero("Adora"));
        g.challenge=Some(std::sync::Arc::new(rules));
        let mut r=Replica::new(vec![0,1]).unwrap();r.heroes[0]=Some("Quincy".into());r.heroes[1]=Some("Adora".into());r.prepare(&mut g).unwrap();
        let place=|g:&mut Game,r:&mut Replica,frame:u64,slot:u8,kind:&str,d:f32|{let at=free_spot(g,kind,d);
            r.apply(g,&Frame{number:frame,actions:vec![input(slot,1,Action::Place{kind:kind.into(),at})]}).unwrap()[0]};
        assert!(!place(&mut g,&mut r,1,0,"Quincy",150.0),"an excluded hero can't be placed");
        assert!(g.towers.is_empty());
        assert!(place(&mut g,&mut r,2,1,"Adora",300.0),"the hero the rules list can");
    }
    /// DistributeXpToHeroes (VERIFIED-DECOMP @0x180b45920): each Hero gets the round's XP divided
    /// by the number of Heroes in the game, every player's counted. Two players' Quincys each get
    /// half of what one Quincy (the other player heroless) does for the same round.
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn the_round_xp_is_split_between_every_players_hero(){
        fn quincy_xp(players:&[u8])->Vec<f32>{
            let mut g=tests_support::game();g.freeplay_seed=1234567;
            // (Always a two-player match; `players` are those who place a hero.)
            let mut r=Replica::new(vec![0,1]).unwrap();
            for &s in players{r.heroes[s as usize]=Some("Quincy".into());}
            r.prepare(&mut g).unwrap();
            let mut frame=0;let mut seq=[0u64;2];
            for (k,&slot) in players.iter().enumerate(){
                let at=free_spot(&g,"Quincy",120.0+150.0*k as f32);
                frame+=1;seq[slot as usize]+=1;
                assert_eq!(r.apply(&mut g,&Frame{number:frame,actions:vec![input(slot,seq[slot as usize],Action::Place{kind:"Quincy".into(),at})]}).unwrap(),vec![true]);
            }
            frame+=1;seq[0]+=1;r.apply(&mut g,&Frame{number:frame,actions:vec![input(0,seq[0],Action::StartRound)]}).unwrap();
            while g.round==0&&frame<20_000{frame+=1;r.apply(&mut g,&Frame{number:frame,actions:Vec::new()}).unwrap();}
            assert_eq!(g.round,1,"the first round ended");
            g.towers.iter().filter(|t|t.sub.is_none()).map(|t|t.xp).collect()
        }
        let solo=quincy_xp(&[0]);let pair=quincy_xp(&[0,1]);
        assert_eq!(solo.len(),1);assert_eq!(pair.len(),2);
        assert!(solo[0]>0.0,"the round gave XP");
        for x in pair{assert_eq!(x.to_bits(),(solo[0]/2.0).to_bits(),"each of two heroes gets half: {x} vs {}",solo[0]);}
    }
    /// TowerManager.GetZoneDiscount (VERIFIED-DECOMP @0x180c2bd90): a DiscountZone with
    /// dontAffectOthersInCoop counts only for its tower's owner. Rosalia at level 20: her aircraft
    /// discount (not own-only) takes 10% off both players' Heli Pilots alike; her Anti-Bloon
    /// discount (own-only) takes 30% off The Anti-Bloon for her owner's Super Monkey only.
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn an_own_only_discount_helps_only_its_towers_owner(){
        let mut g=tests_support::game();g.freeplay_seed=1234567;
        let mut r=Replica::new(vec![0,1]).unwrap();r.heroes[0]=Some("Rosalia".into());r.prepare(&mut g).unwrap();
        let mut frame=0;let mut seq=[0u64;2];
        let mut act=|g:&mut Game,r:&mut Replica,slot:u8,a:Action|{frame+=1;seq[slot as usize]+=1;r.apply(g,&Frame{number:frame,actions:vec![input(slot,seq[slot as usize],a)]}).unwrap()[0]};
        let at=free_spot(&g,"Rosalia",200.0);
        assert!(act(&mut g,&mut r,0,Action::Place{kind:"Rosalia".into(),at}));
        let ros=g.towers.len()-1;
        let Some(key)=g.tower_tiers[g.towers[ros].def].as_ref().unwrap().tiers.iter().find(|(_,t)|t.discount_zones.iter().any(|z|z.own_only)).map(|(k,_)|k.clone()) else{
            eprintln!("(no dontAffectOthersInCoop zone in this game data)");return;
        };
        let lv:u8=key[..key.len()-2].parse().unwrap();g.towers[ros].tiers=[lv,0,0];
        if let Some(w)=g.coop_wallets.as_mut(){w.balances=[1e7;4];}
        let near=|g:&Game,kind:&str|{let d=g.tower_defs.iter().position(|(n,_)|n==kind).unwrap();
            (1..40).flat_map(|k|(0..24).map(move|a|{let a=a as f32/24.0*std::f32::consts::TAU;[at[0]+(10.0+k as f32)*a.cos(),at[1]+(10.0+k as f32)*a.sin()]})).find(|&p|g.can_place(d,p)).unwrap()};
        let bal=|g:&Game,s:u8|g.coop_wallets.as_ref().unwrap().balances[s as usize];
        // The shared aircraft discount: the same price for both.
        let mut heli=[0.0;2];
        for slot in [0u8,1]{let p=near(&g,"HeliPilot");let b=bal(&g,slot);assert!(act(&mut g,&mut r,slot,Action::Place{kind:"HeliPilot".into(),at:p}));heli[slot as usize]=b-bal(&g,slot);}
        assert_eq!(heli[0],heli[1],"Rosalia's aircraft discount is everyone's: {heli:?}");
        // The own-only Anti-Bloon discount.
        let mut anti=[0.0;2];
        for slot in [0u8,1]{
            let p=near(&g,"SuperMonkey");
            assert!(act(&mut g,&mut r,slot,Action::Place{kind:"SuperMonkey".into(),at:p}));
            let t=g.towers.len()-1;g.towers[t].tiers=[0,4,0];let id=g.towers[t].id;
            let b=bal(&g,slot);assert!(act(&mut g,&mut r,slot,Action::Upgrade{tower:id,path:1}),"The Anti-Bloon for player {slot}");
            anti[slot as usize]=b-bal(&g,slot);
        }
        assert!(anti[0]<anti[1],"only Rosalia's owner gets the Anti-Bloon discount: {anti:?}");
    }
    /// TowerManager.IsTowerPathTierLocked (VERIFIED-DECOMP @0x180c2c9f0) asks the buyer's own
    /// TowerInventory: one of each tier 5 per player. Player 0 can't make a second Anti-Bloon;
    /// player 1 still can.
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn each_player_may_have_their_own_tier_five_of_a_kind(){
        let mut g=tests_support::game();g.freeplay_seed=1234567;
        let mut r=Replica::new(vec![0,1]).unwrap();r.prepare(&mut g).unwrap();
        if let Some(w)=g.coop_wallets.as_mut(){w.balances=[1e7;4];}
        let mut frame=0;let mut seq=[0u64;2];
        let mut act=|g:&mut Game,r:&mut Replica,slot:u8,a:Action|{frame+=1;seq[slot as usize]+=1;r.apply(g,&Frame{number:frame,actions:vec![input(slot,seq[slot as usize],a)]}).unwrap()[0]};
        let mut supers=Vec::new();
        for (k,slot) in [(0,0u8),(1,0),(2,1)]{
            let at=free_spot(&g,"SuperMonkey",120.0+120.0*k as f32);
            assert!(act(&mut g,&mut r,slot,Action::Place{kind:"SuperMonkey".into(),at}));
            let t=g.towers.len()-1;g.towers[t].tiers=[0,4,0];supers.push((slot,g.towers[t].id));
        }
        assert!(act(&mut g,&mut r,0,Action::Upgrade{tower:supers[0].1,path:1}),"player 0's first Anti-Bloon");
        assert!(!act(&mut g,&mut r,0,Action::Upgrade{tower:supers[1].1,path:1}),"not a second one for player 0");
        assert!(act(&mut g,&mut r,1,Action::Upgrade{tower:supers[2].1,path:1}),"player 1's own Anti-Bloon");
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn emotes_are_recorded_for_the_hud_and_change_nothing_else(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();
        let cash=g.cash;
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(1,1,Action::Emote{id:"EmoteBeggingMonkey".into()})]}).unwrap(),vec![true]);
        // An empty or odd id doesn't pass the frame check at all.
        assert!(r.apply(&mut g,&Frame{number:2,actions:vec![input(0,1,Action::Emote{id:String::new()})]}).is_err());
        assert_eq!(r.emotes,vec![(1,"EmoteBeggingMonkey".to_string())]);
        assert_eq!(g.cash,cash);assert!(g.towers.is_empty());
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn powers_are_used_by_id_and_recorded_for_the_users_profile(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();
        r.powers.insert("Thrive".into(),serde_json::json!([{"type":"ThriveModel","cashScale":1.25}]));
        let at=g.track.pos(100.0);
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(1,1,Action::Power{id:"Thrive".into(),at}),input(0,1,Action::Power{id:"Nope".into(),at})]}).unwrap(),vec![true,false]);
        assert_eq!(r.powers_used,vec![(1,"Thrive".to_string())]);assert_eq!(r.powers_count,[0,1,0,0],"kept for the end screens");
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn a_leaving_players_towers_and_cash_go_to_the_others(){
        let mut g=tests_support::game();g.cash=3000.0;let mut r=Replica::new(vec![0,1,2]).unwrap();
        let p=[free_spot(&g,"DartMonkey",150.0),free_spot(&g,"DartMonkey",300.0)];
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![
            input(2,1,Action::Place{kind:"DartMonkey".into(),at:p[0]}),
        ]}).unwrap(),vec![true]);
        let q=free_spot(&g,"DartMonkey",300.0);
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(2,2,Action::Place{kind:"DartMonkey".into(),at:q})]}).unwrap(),vec![true]);
        let ids:Vec<u64>=g.towers.iter().map(|t|t.id).collect();
        g.towers[1].invested+=500.0;
        let before=g.coop_wallets.as_ref().unwrap().balances;
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(2,3,Action::Leave)]}).unwrap(),vec![true]);
        // By worth, most first, to the players left in order; the cash split evenly.
        assert!(r.owns(0,ids[1])&&r.owns(1,ids[0]));
        let w=g.coop_wallets.as_ref().unwrap();
        assert_eq!(w.players,vec![0,1]);assert_eq!(w.balances[2],0.0);
        assert_eq!(w.balances[0],before[0]+before[2]/2.0);
        // Nothing more from them.
        assert!(r.begin(&mut g,&Frame{number:4,actions:vec![input(2,4,Action::StartRound)]}).is_err());
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn invalid_batch_does_not_partially_apply(){
        let mut g=tests_support::game();let mut r=Replica::new(vec![0,1]).unwrap();let before=r.digest(&g);
        assert!(r.begin(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::StartRound),input(1,2,Action::StartRound)]}).is_err());
        assert_eq!(r.digest(&g),before);assert!(!g.round_active);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn donations_and_requests_are_ordered_and_do_not_repay_debt(){
        let mut g=tests_support::game();g.cash=650.0;let mut r=Replica::new(vec![0,1]).unwrap();r.prepare(&mut g).unwrap();
        g.coop_wallets.as_mut().unwrap().borrow(1,100.0,0.5);
        let actions=vec![input(0,1,Action::Donate{to:1,amount:100.0}),input(0,2,Action::Donate{to:1,amount:300.0}),input(1,1,Action::Donate{to:1,amount:1.0}),input(1,2,Action::Donate{to:3,amount:1.0}),input(1,3,Action::RequestCash),input(1,4,Action::RequestCash)];
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions}).unwrap(),vec![true,false,false,false,true,false]);
        let w=g.coop_wallets.as_ref().unwrap();assert_eq!(w.balances,[225.0,525.0,0.0,0.0]);assert_eq!(w.debts,[0.0,100.0,0.0,0.0]);
        assert_eq!(r.requests,[None,Some(0),None,None]);
        let before=r.digest(&g);
        assert!(r.begin(&mut g,&Frame{number:2,actions:vec![input(0,3,Action::Donate{to:1,amount:f64::NAN})]}).is_err());assert_eq!(r.digest(&g),before);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn purchases_and_refunds_cannot_spend_another_players_wallet(){
        let mut g=tests_support::game();g.cash=650.0;let mut r=Replica::new(vec![0,1]).unwrap();let p=spots();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::Place{kind:"DartMonkey".into(),at:p[0]})]}).unwrap(),vec![true]);
        let id=g.towers[0].id;let own=g.coop_wallets.as_ref().unwrap().balances[0];assert!(own<325.0);
        assert_eq!(g.coop_wallets.as_ref().unwrap().balances[1],325.0);
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(0,2,Action::Place{kind:"DartMonkey".into(),at:p[1]}),input(1,1,Action::Sell{tower:id})]}).unwrap(),vec![false,false]);
        let refund=g.sale_value(0);
        assert_eq!(r.apply(&mut g,&Frame{number:3,actions:vec![input(0,3,Action::Sell{tower:id})]}).unwrap(),vec![true]);
        assert_eq!(g.coop_wallets.as_ref().unwrap().balances,[own+refund,325.0,0.0,0.0]);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn render_pacing_and_independently_drained_effects_do_not_change_simulation(){
        let mut a=tests_support::game();let mut b=tests_support::game();b.freeplay_seed=a.freeplay_seed;let mut ra=Replica::new(vec![0,1]).unwrap();let mut rb=Replica::new(vec![0,1]).unwrap();let p=spots();
        for number in 1..=300{
            let actions=match number{1=>vec![input(0,1,Action::Place{kind:"DartMonkey".into(),at:p[0]}),input(1,1,Action::Place{kind:"DartMonkey".into(),at:p[1]})],2=>vec![input(0,2,Action::StartRound)],_=>vec![]};
            let frame=Frame{number,actions};ra.apply(&mut a,&frame).unwrap();rb.begin(&mut b,&frame).unwrap();
            while rb.active(){rb.step(&mut b);b.sfx.clear();b.pops.clear();b.bursts.clear();}
            assert_eq!(ra.digest(&a),rb.digest(&b),"frame {number}");
        }
        assert!(a.popped>0);
    }
    #[test]
    #[ignore="local performance measurement"]
    fn coop_digest_benchmark(){
        let mut g=tests_support::game();g.debug_spawn("Red",2000,0.0);
        let replica=Replica::new(vec![0,1]).unwrap();let start=std::time::Instant::now();
        for _ in 0..100{std::hint::black_box(replica.digest(&g));}
        eprintln!("Co-op checksum: {} bloons, {:.3} ms average",g.bloons.len(),start.elapsed().as_secs_f64()*10.0);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn pointers_are_independent_and_ability_sources_are_owned(){
        let mut g=tests_support::game();let def=g.tower_defs.iter().position(|(id,_)|id=="DartMonkey").unwrap();
        let a=tests_support::place_near(&mut g,def,180.0);let id_a=g.towers[a].id;
        let b=tests_support::place_near(&mut g,def,240.0);let id_b=g.towers[b].id;
        for _ in 0..4{assert!(g.upgrade(a,1));}
        for cd in g.towers[a].ability_cd.values_mut(){*cd=0.0;}
        let mut r=Replica::new(vec![0,1]).unwrap();r.owners.insert(id_a,0);r.owners.insert(id_b,1);
        let name=g.tier(a).unwrap().abilities[0].name.clone();assert!(r.ability(&g,1,&name).is_none());
        let action=r.ability(&g,0,&name).unwrap();g.start_round();
        assert_eq!(r.apply(&mut g,&Frame{number:1,actions:vec![input(0,1,Action::Pointer{at:[10.0,20.0]}),input(1,1,Action::Pointer{at:[-10.0,-20.0]}),input(1,2,action.clone())]}).unwrap(),vec![true,true,false]);
        assert_eq!(g.coop_pointer(id_a),Some([10.0,20.0]));assert_eq!(g.coop_pointer(id_b),Some([-10.0,-20.0]));
        assert_eq!(r.apply(&mut g,&Frame{number:2,actions:vec![input(0,2,action)]}).unwrap(),vec![true]);
        assert!(g.towers[a].ability_cd[&name]>0.0);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn targeted_overclock_matches_single_player_and_accepts_an_ally_target(){
        fn setup()->(Game,usize,usize){
            let mut g=tests_support::game();let source=g.tower_defs.iter().position(|(n,_)|n=="EngineerMonkey").unwrap();
            let target=g.tower_defs.iter().position(|(n,_)|n=="DartMonkey").unwrap();
            let a=tests_support::place_near(&mut g,source,240.0);let b=tests_support::place_near(&mut g,target,350.0);
            for _ in 0..4{assert!(g.upgrade(a,1));}for cd in g.towers[a].ability_cd.values_mut(){*cd=0.0;}g.start_round();(g,a,b)
        }
        let (mut native,a,b)=setup();let (mut peer,_,_)=setup();peer.freeplay_seed=native.freeplay_seed;
        let name=native.tier(a).unwrap().abilities.iter().find(|a|a.overclock.is_some()).unwrap().name.clone();
        let mut replica=Replica::new(vec![0,1]).unwrap();replica.owners.insert(peer.towers[a].id,0);replica.owners.insert(peer.towers[b].id,1);
        replica.prepare(&mut native).unwrap();
        let mut action=replica.ability(&peer,0,&name).unwrap();if let Action::Ability{target,..}=&mut action{*target=Some(peer.towers[b].id);}
        assert!(native.activate_ability_on(&name,b));
        assert_eq!(replica.begin(&mut peer,&Frame{number:1,actions:vec![input(0,1,action)]}).unwrap(),vec![true]);
        assert_eq!(native.coop_digest(),peer.coop_digest());
        while replica.active(){native.step();replica.step(&mut peer);}
        assert_eq!(native.coop_digest(),peer.coop_digest());assert!(peer.towers[b].overclock.is_some());
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn targeted_darkshift_matches_single_player_and_bad_targets_do_not_spend_cooldown(){
        fn setup()->(Game,usize){let mut g=tests_support::game();let d=g.tower_defs.iter().position(|(n,_)|n=="SuperMonkey").unwrap();let t=tests_support::place_near(&mut g,d,260.0);for _ in 0..3{assert!(g.upgrade(t,2));}for cd in g.towers[t].ability_cd.values_mut(){*cd=0.0;}g.start_round();(g,t)}
        let (mut native,t)=setup();let (mut peer,_)=setup();peer.freeplay_seed=native.freeplay_seed;
        let name=native.tier(t).unwrap().abilities.iter().find(|a|a.darkshift.is_some()).unwrap().name.clone();
        let mut replica=Replica::new(vec![0,1]).unwrap();replica.owners.insert(peer.towers[t].id,0);
        replica.prepare(&mut native).unwrap();
        let from=native.towers[t].pos;let def=native.towers[t].def;
        let at=(0..32).map(|k|{let a=k as f32/32.0*std::f32::consts::TAU;[from[0]+36.0*a.cos(),from[1]+36.0*a.sin()]}).find(|&p|native.can_place(def,p)).unwrap();
        let mut action=replica.ability(&peer,0,&name).unwrap();if let Action::Ability{target,..}=&mut action{*target=Some(u64::MAX);}
        assert_eq!(replica.begin(&mut peer,&Frame{number:1,actions:vec![input(0,1,action)]}).unwrap(),vec![false]);assert_eq!(peer.towers[t].ability_cd[&name],0.0);
        while replica.active(){native.step();replica.step(&mut peer);}
        let mut action=replica.ability(&peer,0,&name).unwrap();if let Action::Ability{at:point,..}=&mut action{*point=Some(at);}
        assert!(native.activate_ability_at(&name,at));
        assert_eq!(replica.begin(&mut peer,&Frame{number:2,actions:vec![input(0,2,action)]}).unwrap(),vec![true]);
        assert_eq!(native.coop_digest(),peer.coop_digest());
        // (The move waits the Darkshift's delay.)
        for _ in 0..120{native.step();peer.step();}
        assert_eq!(native.coop_digest(),peer.coop_digest());assert_eq!(peer.towers[t].pos,at);
    }
    #[test] #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]fn targeted_mega_mine_matches_single_player(){
        fn setup()->Game{
            let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
            let mut data:crate::data::GameData=serde_json::from_slice(&std::fs::read(root.join("game/game.json")).unwrap()).unwrap();
            data.map=serde_json::from_slice(&std::fs::read(root.join("maps/logs/map.json")).unwrap()).unwrap();
            let pond=data.map.areas.iter().find(|a|a.kind==1).unwrap().points.clone();
            let at=[pond.iter().map(|p|p[0]).sum::<f32>()/pond.len() as f32,pond.iter().map(|p|p[1]).sum::<f32>()/pond.len() as f32];
            let mut g=Game::new(data);g.cash=1e9;let d=g.tower_defs.iter().position(|(n,_)|n=="AdmiralBrickell").unwrap();
            assert!(g.place(d,at));g.towers[0].tiers=[10,0,0];g.towers[0].ability_cd.clear();g.start_round();g
        }
        let mut native=setup();let mut peer=setup();peer.freeplay_seed=native.freeplay_seed;
        assert_eq!(native.coop_digest(),peer.coop_digest(),"initial mine state");
        let mut replica=Replica::new(vec![0,1]).unwrap();replica.owners.insert(peer.towers[0].id,0);
        replica.prepare(&mut native).unwrap();
        let at=native.track.pos(native.track.length()*0.3);
        let mut action=replica.ability(&peer,0,"Mega Mine").unwrap();if let Action::Ability{at:point,..}=&mut action{*point=Some(at);}
        assert!(native.activate_ability_at("Mega Mine",at));
        assert_eq!(replica.begin(&mut peer,&Frame{number:1,actions:vec![input(0,1,action)]}).unwrap(),vec![true]);
        assert_eq!(native.towers[0].ability_cd,peer.towers[0].ability_cd,"mine cooldowns");
        // (The mine is placed after the ability's 1 s delay.)
        for _ in 0..61{native.step();peer.step();}
        // (The Mega Mine at the chosen spot; the tower's own sea mines aren't this test's business.)
        let snapshot=|g:&Game|g.projectiles.iter().filter(|p|p.pos==at).map(|p|(p.uid,p.owner,p.pos,p.vel,p.frames_left,p.pierce,p.spec.damage,p.spec.radius)).collect::<Vec<_>>();
        assert_eq!(snapshot(&native),snapshot(&peer),"mine projectiles");
        assert!(!snapshot(&peer).is_empty());
    }

    // ---- Resync after a desync, with no game data ----

    /// Stand-in game data (nothing from the game): a Dart that shoots, Reds and Blues, a track.
    /// (Bloon radius 6: a radius under 5 files a bloon in no collision cell span, so nothing hits it.)
    fn stand_in()->Game{
        let p=|pierce:u32|serde_json::json!({"pierce":pierce,"radius":3,"damage":1,"immune":0,"speed":400,"lifespan":1.0});
        let tier=|pierce:u32|serde_json::json!({"range":34,"attacks":[{"range":34,"camo":false,"weapons":[{"rate":0.35,"emission":{"kind":"Single"},"projectile":p(pierce),"crit":null}]}]});
        let d=serde_json::json!({"start":{"cash":5000,"lives":200},"bloon_mutator_data":{},
            "bloons":{"Red":{"speed":40,"maxHealth":1,"radius":6,"leakDamage":1,"children":[],"sprite":null},
                      "Blue":{"speed":50,"maxHealth":1,"radius":6,"leakDamage":2,"children":["Red"],"sprite":null}},
            "towers":{"Dart":{"cost":200,"range":34,"radius":6,"icon":""}},
            "tower_tiers":{"Dart":{"tiers":{"000":tier(1),"100":tier(2)},"upgrades":[{"name":"Sharp","cost":100,"path":0,"tier":0}]}},
            "shop":[{"id":"Dart","cost":200,"set":1,"hero":false,"icon":null}],
            "rounds":[[{"bloon":"Red","count":30,"start":0,"duration":6}],[{"bloon":"Blue","count":30,"start":0,"duration":6}]],
            "map":{"areas":[],"path":[[-158,-20],[-60,-20],[-60,60],[40,60],[40,-50],[158,-50]]}});
        let mut d:crate::data::GameData=serde_json::from_value(d).unwrap();d.mode=String::new();
        let mut g=Game::new(d);g.freeplay_seed=7;g
    }
    /// Spots by the track where a Dart fits.
    fn stand_in_spots(g:&Game)->Vec<[f32;2]>{
        let mut out:Vec<[f32;2]>=Vec::new();let len=g.track.length();
        for k in 0..24{
            let c=g.track.pos(len*(k as f32+0.5)/24.0);
            // (Diagonal: off the straight track's centre line. The stand-in map has no track area.)
            for (dx,dy) in [(18.0f32,18.0f32),(-18.0,-18.0),(18.0,-18.0),(-18.0,18.0)]{
                let q=[c[0]+dx,c[1]+dy];
                if g.can_place(0,q)&&out.iter().all(|o|(o[0]-q[0]).hypot(o[1]-q[1])>=16.0){out.push(q);}
            }
        }
        out
    }
    /// Two clients of a match on the stand-in data: the guest's game is knocked out of sync at
    /// frame 40 (as a bug or a cosmic ray would). The digests show it at that frame; the guest
    /// resyncs (Replica::resync: the game as the match began, every frame so far played again, as
    /// the frames a resync hands over) and agrees with the host on every later frame.
    #[test]fn a_desynced_client_rebuilds_from_the_match_frames_and_agrees_again(){
        let (mut ga,mut gb)=(stand_in(),stand_in());
        let (mut ra,mut rb)=(Replica::new(vec![0,1]).unwrap(),Replica::new(vec![0,1]).unwrap());
        ra.prepare(&mut ga).unwrap();rb.prepare(&mut gb).unwrap();
        ra.start=Some(Box::new(ga.clone()));rb.start=Some(Box::new(gb.clone()));
        let spots=stand_in_spots(&ga);assert!(spots.len()>=4,"room for darts");
        let mut seq=[0u64;2];
        let mut history:Vec<Frame>=Vec::new();
        let mut found=None;
        for number in 1..=600u64{
            let mut actions=Vec::new();
            let mut push=|slot:u8,action:Action|{seq[slot as usize]+=1;actions.push(input(slot,seq[slot as usize],action));};
            match number{
                1=>{push(0,Action::Place{kind:"Dart".into(),at:spots[0]});push(1,Action::Place{kind:"Dart".into(),at:spots[spots.len()/2]});},
                2=>push(0,Action::StartRound),
                n if n%150==0=>push(1,Action::StartRound),
                _=>{},
            }
            let frame=Frame{number,actions};
            // (Through the wire format, as a guest gets it.)
            let wire:Frame=serde_json::from_slice(&serde_json::to_vec(&frame).unwrap()).unwrap();
            ra.apply(&mut ga,&frame).unwrap();rb.apply(&mut gb,&wire).unwrap();history.push(wire);
            if number==40{gb.lives-=1.0;}
            let (da,db)=(ra.digest(&ga),rb.digest(&gb));
            if da!=db{
                assert!(found.is_none(),"agrees again after the resync (frame {number})");
                found=Some(number);
                rb.resync(&mut gb).unwrap();
                assert_eq!(rb.frame,0);assert!(rb.restarted,"the main loop drops what it held of the old game");
                for f in &history{rb.apply(&mut gb,f).unwrap();}
                assert_eq!(rb.digest(&gb),ra.digest(&ga),"rebuilt to the host's state at frame {number}");
            }
        }
        assert_eq!(found,Some(40),"the desync is seen at the frame it happened");
        assert!(ga.popped>0,"a real match was played: darts popped bloons");
        assert!(rb.owns(1,gb.towers.iter().find(|t|t.sub.is_none()&&t.pos==spots[spots.len()/2]).unwrap().id),"ownership rebuilt too");
    }

    #[test]fn pending_places_reserve_cash_free_footprint_and_surface_rejections(){
        let mut g=stand_in();
        // Two players share 500 -> 250 each; give player 0 one free Dart.
        g.cash=500.0;
        g.free_towers.push(("Dart".into(),1));
        let mut rt=Runtime::new(vec![0,1],&mut g).unwrap();
        g.coop_project_cash(0);
        let spots=stand_in_spots(&g);assert!(spots.len()>=3);
        assert!(rt.place_ok(&g,0,spots[0]));
        // First queued Dart uses the free charge (cost 0) and blocks its footprint + free count.
        rt.queue_place(&g,1,0,spots[0]);
        assert_eq!(rt.pending_cash(),0.0);
        assert_eq!(rt.pending_free("Dart"),1);
        assert!(!rt.place_ok(&g,0,spots[0]),"same spot overlaps pending ghost");
        assert!(rt.place_ok(&g,0,spots[1]),"250 cash covers a second non-free 200 Dart");
        // Second queued Dart consumes 200 of the 250 cash, leaving 50 (< 200 for a third).
        rt.queue_place(&g,2,0,spots[1]);
        assert_eq!(rt.pending_cash(),200.0);
        assert!(!rt.place_ok(&g,0,spots[2]),"not enough cash left for a third 200 Dart");
        // Frame 1 executes slot 0's seq 1 & 2, plus a doomed seq 3 placed on top of spots[0].
        let frame=Frame{number:1,actions:vec![
            input(0,1,Action::Place{kind:"Dart".into(),at:spots[0]}),
            input(0,2,Action::Place{kind:"Dart".into(),at:spots[1]}),
            input(0,3,Action::Place{kind:"Dart".into(),at:spots[0]}),
        ]};
        rt.begin_frame(&mut g,&frame,0).unwrap();
        assert!(rt.pending_places.is_empty(),"settled sequences drained");
        assert_eq!(rt.rejected_places,vec![("Dart".into(),spots[0])],"rejected placement surfaced once");
    }

    #[test]fn donate_and_cash_request_record_events_once_and_clear_on_resync(){
        let mut g=stand_in();
        g.cash=1000.0;
        let mut rt=Runtime::new(vec![0,1],&mut g).unwrap();
        rt.replica.start=Some(Box::new(g.clone()));
        let frame=Frame{number:1,actions:vec![
            input(0,1,Action::RequestCash),
            input(1,1,Action::Donate{to:0,amount:100.0}),
        ]};
        rt.begin_frame(&mut g,&frame,0).unwrap();
        assert_eq!(rt.replica.cash_requests,vec![0]);
        assert_eq!(rt.replica.donations.len(),1);
        assert_eq!(rt.replica.donations[0].0,1);
        assert_eq!(rt.replica.donations[0].1,0);
        assert!(rt.replica.donations[0].2>0.0);
        rt.replica.resync(&mut g).unwrap();
        assert!(rt.replica.cash_requests.is_empty());
        assert!(rt.replica.donations.is_empty());
    }
}

//! Canonical diagnostic state for replay checks. Excludes visual/audio queues.
//! It covers primary combat state and clocks, not every nested mutator yet.
use super::*;
trait Feed{fn feed(&self,h:&mut blake3::Hasher);}
macro_rules! ints{($($t:ty),*)=>{$(impl Feed for $t{fn feed(&self,h:&mut blake3::Hasher){h.update(&self.to_le_bytes());}})*};}
ints!(u64,u32,u8,i32,i64);
impl Feed for usize{fn feed(&self,h:&mut blake3::Hasher){(*self as u64).feed(h);}}
impl Feed for f32{fn feed(&self,h:&mut blake3::Hasher){self.to_bits().feed(h);}}
impl Feed for f64{fn feed(&self,h:&mut blake3::Hasher){self.to_bits().feed(h);}}
impl Feed for bool{fn feed(&self,h:&mut blake3::Hasher){(*self as u8).feed(h);}}
impl Feed for str{fn feed(&self,h:&mut blake3::Hasher){self.len().feed(h);h.update(self.as_bytes());}}
impl Feed for String{fn feed(&self,h:&mut blake3::Hasher){self.as_str().feed(h);}}
impl<T:Feed+?Sized> Feed for &T{fn feed(&self,h:&mut blake3::Hasher){T::feed(*self,h);}}
impl<T:Feed> Feed for Option<T>{fn feed(&self,h:&mut blake3::Hasher){self.is_some().feed(h);if let Some(v)=self{v.feed(h);}}}
impl<T:Feed> Feed for Vec<T>{fn feed(&self,h:&mut blake3::Hasher){self.len().feed(h);for v in self{v.feed(h);}}}
impl<T:Feed,const N:usize> Feed for [T;N]{fn feed(&self,h:&mut blake3::Hasher){for v in self{v.feed(h);}}}
impl<A:Feed,B:Feed> Feed for (A,B){fn feed(&self,h:&mut blake3::Hasher){self.0.feed(h);self.1.feed(h);}}
impl<A:Feed,B:Feed,C:Feed> Feed for (A,B,C){fn feed(&self,h:&mut blake3::Hasher){self.0.feed(h);self.1.feed(h);self.2.feed(h);}}
impl<A:Feed,B:Feed,C:Feed,D:Feed> Feed for (A,B,C,D){fn feed(&self,h:&mut blake3::Hasher){self.0.feed(h);self.1.feed(h);self.2.feed(h);self.3.feed(h);}}
impl<K:Feed,V:Feed> Feed for std::collections::BTreeMap<K,V>{fn feed(&self,h:&mut blake3::Hasher){self.len().feed(h);for (key,value) in self{key.feed(h);value.feed(h);}}}
macro_rules! feed{($h:expr,$($value:expr),+)=>{$($value.feed($h);)+};}
impl Game{
    /// A player's ability on their tower `t` (index into its tier's abilities): the single-player
    /// activation for that tower (Game::ability_on_tower_plain / ability_at_tower / ability_tower_on:
    /// Ability.IsReady, the per-round count, Overclock's tier duration and so on), the input it
    /// takes checked first.
    pub(crate) fn coop_ability(&mut self,t:usize,index:usize,point:Option<[f32;2]>,target:Option<usize>)->bool{
        let Some(ability)=self.tier(t).and_then(|tier|tier.abilities.get(index)).cloned()else{return false;};
        let name=ability.name.clone();
        if self.mod_before_ability(Some(t),&name,point,target){return false;}
        if Self::is_redeploy(&ability){
            let (Some(other),Some(p))=(target.filter(|&i|i<self.towers.len()),point)else{return false;};
            if self.redeploy_banned(t,other)||!self.redeploy_drop_ok(other,p){return false;}
            self.ability_redeploy(t,&name,other,p)
        }else if ability.overclock.is_some()||ability.tech_link.is_some()||ability.tech_unlink{

            let Some(other)=target.filter(|&i|i<self.towers.len())else{return false;};
            if point.is_some()||!self.ability_target_valid(&name,other){return false;}
            self.ability_tower_on(t,&name,other)
        }else if ability.place_at.is_some()||ability.darkshift.is_some()||ability.ambush_radius.is_some(){
            let Some(p)=point else{return false;};if target.is_some(){return false;}
            self.ability_at_tower(t,&name,p)
        }else{
            if point.is_some()||target.is_some(){return false;}
            self.ability_on_tower_plain(t,&name)
        }
    }
    pub(crate) fn coop_pointer(&self,id:u64)->Option<[f32;2]>{
        if self.coop_pointers.is_empty(){return self.pointer;}
        if let Some(point)=self.coop_pointers.get(&id){return *point;}
        self.towers.iter().find(|t|t.id==id).and_then(|t|t.sub.as_ref()).and_then(|s|self.coop_pointers.get(&s.parent).copied().flatten())
    }
    pub(crate) fn coop_digest(&self)->[u8;32]{
        let mut hasher=blake3::Hasher::new();let h=&mut hasher;
        let (cash,debt,rate)=self.coop_wallets.as_ref().map_or((self.cash,self.debt,self.debt_rate),|w|(w.total(),w.debt(),0.0));
        self.coop_wallets.is_some().feed(h);if let Some(w)=&self.coop_wallets{feed!(h,w.players,w.balances,w.debts,w.repayment,w.actor,w.owners);}
        feed!(h,self.mode_name,cash,debt,rate,self.lives,self.round,self.round_active,self.round_frame,self.steps,
            self.rng,self.freeplay_seed,self.next_id,self.next_uid,self.pending,self.sandbox_queue.iter().map(|q|(q.0,q.1)).collect::<Vec<_>>(),self.popped,self.game_over,self.won,self.freeplay,
            self.routs,self.danger,self.leaked,self.syphon,self.typed_made,self.bounds);
        feed!(h,self.tech_links,self.totem_rounds,self.power_expiries,self.shield_mods,self.shield_gain,self.interval_last,self.camo_farms,self.banker_loans,self.doomed_towers,self.knock_kills);
        // (A mod's `before_fire` skips, `end_match` and `spawn` onto a track: only then, so other
        // games hash as before.)
        if !self.mod_skips.is_empty(){self.mod_skips.len().feed(h);for (t,l) in &self.mod_skips{feed!(h,t,l);}}
        if let Some(m)=self.match_result{m.feed(h);}
        if self.sandbox_queue.iter().any(|q|q.2!=ROTATE){self.sandbox_queue.iter().map(|q|q.2).collect::<Vec<u8>>().feed(h);}
        self.tracks.len().feed(h);for track in &self.tracks{feed!(h,track.pts,track.cum);}
        self.towers.len().feed(h);
        for t in &self.towers{
            feed!(h,t.id,t.def,t.pos,t.tiers,t.invested,t.target.label(),t.point,t.weapons.iter().map(|w|(w.last as u64,w.anim as u64,w.missed,w.round_shots)).collect::<Vec<_>>(),t.shots,t.bank,t.pops,t.xp,t.auto_t,t.focus,t.mute,t.ultra,t.overclock,t.range_up,t.rage,t.angle);
            feed!(h,t.peel_credit,t.regrow_link,t.regrow_count,t.tech_manual,t.tech_bots,t.tech_spawn,t.tech_select,t.tech_zone,t.tech_go_last,t.tech_x2_last,t.tech_x2_at,t.area_on,t.hover_target,t.hover_carry,t.hover_deploy,t.redeploying);
            let mut abilities:Vec<_>=t.ability_cd.iter().collect();abilities.sort_unstable_by_key(|(key,_)|*key);abilities.feed(h);
            t.air.is_some().feed(h);if let Some(a)=&t.air{feed!(h,a.pos,a.vel,a.angle,a.phase,a.height,a.dive,a.grab,a.wait,a.tick,a.on_path,a.bank,a.pitch,a.scale,a.tt,a.age);}
        }
        self.bloons.len().feed(h);
        for b in &self.bloons{
            feed!(h,b.id,b.kind,b.dist,b.pos,b.hp,b.path,b.base,b.decamo,b.grow_t,b.grow_ceiling,b.effects.len());
            for e in &b.effects{
                feed!(h,e.id,e.frames_left,e.layers,e.owner);
                match &e.kind{
                    EffectKind::Slow{mult,glue,bonus,..}=>{feed!(h,0u8,mult,glue,bonus);},EffectKind::Freeze{immune}=>{feed!(h,1u8,immune);},
                    EffectKind::Dot{damage,interval,tick,immune,..}=>{feed!(h,2u8,damage,interval,tick,immune);},
                    EffectKind::Brittle{damage}=>{feed!(h,3u8,damage);},
                    EffectKind::Emit{interval,tick,..}=>{feed!(h,4u8,interval,tick);},EffectKind::PopEmit{..}=>5u8.feed(h),EffectKind::DestroyEmit{..}=>13u8.feed(h),
                    EffectKind::Mark{damage_mult,cash_mult,ign}=>{feed!(h,6u8,damage_mult,cash_mult,ign);},EffectKind::Strip=>7u8.feed(h),
                    EffectKind::Worth{per_tier}=>{feed!(h,8u8,per_tier);},
                    EffectKind::Trance(t)=>{let (tw,rot,el,o,en,sq,ea)=(&t.tower,&t.rotation,&t.elapsed,&t.orig,&t.entered,&t.in_seq,&(t.ended_at as i32));feed!(h,9u8,tw,rot,el,o,en,sq,ea);},EffectKind::Cooldown=>10u8.feed(h),
                    EffectKind::Unarmor{bits}=>{feed!(h,11u8,bits);},
                    EffectKind::Knock{m}=>{feed!(h,12u8,m[0].to_bits());feed!(h,m[1].to_bits());feed!(h,m[2].to_bits());},
                    EffectKind::Carry{uids,..}=>{feed!(h,14u8,uids);},
                    EffectKind::PopFx{..}=>15u8.feed(h),EffectKind::OutOfBounds{dir,speed}=>{feed!(h,17u8,dir[0].to_bits(),dir[1].to_bits(),speed);},
                    EffectKind::Tag{tag}=>{40u8.feed(h);tag.as_ref().feed(h);},
                    EffectKind::MoveToBoss{mult,min,max}=>{feed!(h,41u8,mult,min,max);},
                    EffectKind::Gold{flat,mult,..}=>{feed!(h,16u8,flat,mult);},
                }
            }
        }
        self.projectiles.len().feed(h);
        for p in &self.projectiles{
            feed!(h,p.uid,p.owner,p.pos,p.vel,p.frames_left,p.pierce,p.target,p.origin,p.wait,p.bounces,p.camo,p.fwd,p.path_d,p.on_track,p.clear_t,p.seek,p.moving,p.rounds_left,p.value,p.refresh_t,p.interval_t,
                p.cash_base,p.spec.damage,p.spec.pierce,p.spec.radius,p.spec.immune,p.spec.speed,p.spec.lifespan,p.spec.pierce_cost);
            if p.hit.big.is_empty(){p.hit.small.feed(h);}else{let mut ids:Vec<_>=p.hit.big.iter().copied().collect();ids.sort_unstable();ids.feed(h);}
        }
        // Appended only with mods, so checksums without them are unchanged.
        if self.mod_runtime.loaded()||self.bloons.iter().any(|b|b.mod_hold.is_some()||b.mod_tags.is_some()||b.mod_data.is_some())
            ||self.towers.iter().any(|t|t.mod_data.is_some())||self.projectiles.iter().any(|p|p.mod_data.is_some()){
            "mods".feed(h);
            for b in &self.bloons{
                b.mod_hold.feed(h);
                let tags=b.mod_tags.as_deref().map_or(&[][..],|v|v);
                tags.len().feed(h);for (tag,expires,inherit) in tags{feed!(h,tag,expires,inherit);}
                crate::mod_refs::hash_slots(&b.mod_data,h);
            }
            for t in &self.towers{crate::mod_refs::hash_slots(&t.mod_data,h);}
            for p in &self.projectiles{crate::mod_refs::hash_slots(&p.mod_data,h);}
            self.mod_runtime.hash_state(h);
            if let Some(s)=&self.mod_swarm{s.hash(h);}
            // (Stage C's events and sources, and the leak state `before_leak` can change: only
            // with an api 2 script.)
            if self.mod_runtime.has_v2(){
                self.mod_events.hash(h);
                self.projectiles.ends.len().feed(h);for &(u,r) in &self.projectiles.ends{feed!(h,u,r);}
                feed!(h,self.shield.to_bits(),self.took_leak_damage);
                // (`mod_spawn`'s caps.)
                self.mod_runtime.spawn_live.len().feed(h);for &u in &self.mod_runtime.spawn_live{u.feed(h);}
                feed!(h,self.mod_runtime.spawn_step.0,self.mod_runtime.spawn_step.1);
                // (The players' mod-camera looks: input, once one has come.)
                if let Some(looks)=&self.mod_runtime.looks{"looks".feed(h);for l in looks{feed!(h,l[0].to_bits(),l[1].to_bits());}}
                for p in &self.projectiles{p.mod_src.feed(h);}
                for b in &self.bloons{b.effects.len().feed(h);for e in &b.effects{e.src.feed(h);}}
            }
        }
        // (Whatever set the rules: a mod without a script can still load fused towers from a save.)
        if self.fusion.rules.is_some(){self.fusion_hash(&mut |x: u64| x.feed(h));}
        *hasher.finalize().as_bytes()
    }
}

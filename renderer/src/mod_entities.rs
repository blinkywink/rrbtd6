//! Bounded snapshots and edits by stable ID. No live references escape into scripts.
#[allow(unused_imports)]
use crate::game::DetMinMax;
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use crate::game::{DetMath,Game,TargetMode};
#[derive(Clone,Copy,Debug,Deserialize,Serialize,PartialEq)]
#[serde(rename_all="snake_case")]
pub enum Kind {Towers,Bloons,Projectiles}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub kind:Kind, #[serde(default)] pub offset:usize,
    pub limit:usize, #[serde(default)] pub tag:String,
}
impl Query {
    pub fn validate(&self)->Result<(),String>{
        if self.offset>1_000_000||!(1..=128).contains(&self.limit)||self.tag.len()>80{return Err("Invalid entity query page/tag".into());}Ok(())
    }
    pub fn snapshot(&self,g:&Game)->Value{
        let total=match self.kind{Kind::Towers=>g.towers.len(),Kind::Bloons=>g.bloons.len(),Kind::Projectiles=>g.projectiles.len()};
        let items:Vec<_>=(self.offset.dmin(total)..self.offset.saturating_add(self.limit).dmin(total)).map(|i|match self.kind{
            Kind::Towers=>tower(g,i),Kind::Bloons=>bloon(g,i),Kind::Projectiles=>projectile(g,i),
        }).collect();
        json!({"kind":self.kind,"tag":self.tag,"offset":self.offset,"total":total,"items":items})
    }
}
pub fn tower(g:&Game,i:usize)->Value{
    let t=&g.towers[i];
    let range=g.tier(i).map_or(g.tower_defs[t.def].1.range,|tr|tr.range);
    json!({"id":t.id,"tower":g.tower_defs[t.def].0,"position":t.pos,"range":range,"tiers":t.tiers,
        "pops":t.pops,"damage":t.damage,"target":t.target.label(),"point":t.point,"player":g.mod_tower_player(t.id)})
}
pub fn bloon(g:&Game,i:usize)->Value{
    let b=&g.bloons[i];
    let d=&g.defs[b.kind];
    let tags:Vec<&str>=d.tags.iter().map(String::as_str).collect();
    let mod_tags:Vec<&str>=b.mod_tags.as_deref().into_iter().flatten()
        .filter(|(_,exp,_)|*exp>g.sim_elapsed).map(|(t,_,_)|t.as_str()).collect();
    json!({"id":b.id,"layer":b.layer,"bloon":g.mod_bloon_name(b.kind),"is_moab":d.is_moab,"tags":tags,
        "hp":b.hp,"position":b.pos,"distance":b.dist,"path":b.path,"off_track":b.off_track(),
        "radius":d.radius,"speed":d.speed,"mod_tags":mod_tags})
}
pub fn projectile(g:&Game,i:usize)->Value{
    let p=&g.projectiles[i];
    json!({"id":p.uid,"owner":p.owner,"position":p.pos,"velocity":p.vel,
        "damage":p.spec.damage,"pierce":p.pierce,"remaining":p.frames_left/60.0})
}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlowPatch {
    pub id:String,
    pub mult:f32,
    pub secs:f32,
}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagPatch {
    pub name:String,
    pub secs:f32,
    #[serde(default)]
    pub children:bool,
}
#[derive(Clone,Debug,Default,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fields {
    pub hp:Option<i32>, pub damage:Option<f32>,pub pierce:Option<f32>,
    pub velocity:Option<[f32;2]>,pub remaining:Option<f32>,
    pub target:Option<String>,pub point:Option<[f32;2]>,
    pub distance:Option<f32>, pub path:Option<u8>,
    pub hold:Option<bool>, pub position:Option<[f32;2]>,
    pub slow:Option<SlowPatch>,
    pub tag_add:Option<TagPatch>,
    pub tag_remove:Option<String>,
    pub xp_rate:Option<f32>,
    /// `tower.crosspath.*`: each sets one number of the tower's own rule.
    pub crosspath_paths:Option<u8>,pub crosspath_high:Option<u8>,pub crosspath_above:Option<u8>,
}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {pub kind:Kind,pub id:u64,#[serde(default)]pub layer:Option<u64>,pub fields:Fields}
fn target(s:&str)->Option<TargetMode>{Some(match s{
    "First"=>TargetMode::First,"Last"=>TargetMode::Last,"Close"=>TargetMode::Close,
    "Strong"=>TargetMode::Strong,"Point"=>TargetMode::Point,_=>return None,
})}
impl Patch {
    pub fn validate(&self)->Result<(),String>{
        let f=&self.fields;
        let has_tower=f.target.is_some()||f.point.is_some()||f.xp_rate.is_some()||f.crosspath_paths.is_some()||f.crosspath_high.is_some()||f.crosspath_above.is_some();
        let has_proj=f.damage.is_some()||f.pierce.is_some()||f.velocity.is_some()||f.remaining.is_some();
        let has_bloon=f.hp.is_some()||f.distance.is_some()||f.path.is_some()||f.hold.is_some()||f.position.is_some()
            ||f.slow.is_some()||f.tag_add.is_some()||f.tag_remove.is_some();
        if self.id==0||self.layer.is_some()&&self.kind!=Kind::Bloons
            ||f.hp.is_some_and(|v|!(1..=1_000_000_000).contains(&v))
            ||f.distance.is_some_and(|v|!v.is_finite()||!(0.0..=1e6).contains(&v))
            ||f.position.is_some_and(|v|v.iter().any(|x|!x.is_finite()||x.abs()>2000.0))
            ||f.slow.as_ref().is_some_and(|s|s.id.is_empty()||s.id.len()>64||!s.mult.is_finite()||!(0.0..=10.0).contains(&s.mult)||!s.secs.is_finite()||!(0.0..=600.0).contains(&s.secs))
            ||f.tag_add.as_ref().is_some_and(|t|t.name.is_empty()||t.name.len()>64||!t.secs.is_finite()||!(0.0..=3600.0).contains(&t.secs))
            ||f.tag_remove.as_ref().is_some_and(|s|s.is_empty()||s.len()>64)
            ||[f.damage,f.pierce].into_iter().flatten().any(|v|!v.is_finite()||!(0.0..=1e9).contains(&v))
            ||f.crosspath_paths.is_some_and(|v|!(1..=3).contains(&v))||f.crosspath_high.is_some_and(|v|v>3)||f.crosspath_above.is_some_and(|v|v>5)
            ||f.xp_rate.is_some_and(|v|!v.is_finite()||!(0.0..=100.0).contains(&v))
            ||f.remaining.is_some_and(|v|!v.is_finite()||!(0.0..=3600.0).contains(&v))
            ||f.velocity.is_some_and(|v|v.iter().any(|x|!x.is_finite()||x.abs()>1e5))
            ||f.point.is_some_and(|v|v.iter().any(|x|!x.is_finite()||x.abs()>1000.0))
            ||f.target.as_deref().is_some_and(|s|target(s).is_none())
            ||match self.kind{Kind::Towers=>has_bloon||has_proj,Kind::Bloons=>has_tower||has_proj,Kind::Projectiles=>has_tower||has_bloon}{
            return Err("Invalid entity patch fields for this entity kind".into());
        }Ok(())
    }
    pub fn apply(&self,g:&mut Game){
        let f=&self.fields;
        match self.kind{
            Kind::Towers=>{
                let Some(i)=g.towers.iter().position(|t|t.id==self.id)else{return};
                if let Some(mode)=f.target.as_deref().and_then(target){
                    if g.target_modes(i).contains(&mode){g.towers[i].target=mode;}
                }
                if let Some(point)=f.point{if g.uses_point(i)||g.has_point_attack(i){g.towers[i].point=Some(point);}}
                if let Some(rate)=f.xp_rate{g.towers[i].mod_xp_rate=rate;}
                // (Not a hero's: its levels are one path, and the rule would only cap them.)
                if (f.crosspath_paths.is_some()||f.crosspath_high.is_some()||f.crosspath_above.is_some())&&g.hero_def(g.towers[i].def).is_none(){
                    let mut c=g.crosspath(i);
                    if let Some(v)=f.crosspath_paths{c.paths=v;}
                    if let Some(v)=f.crosspath_high{c.high=v;}
                    if let Some(v)=f.crosspath_above{c.above=v;}
                    g.towers[i].mod_crosspath=Some(c);
                }
            },
            Kind::Bloons=>g.mod_patch_bloon(self.id,self.layer,f),
            Kind::Projectiles=>if let Some(p)=g.projectiles.iter_mut().find(|p|p.uid==self.id){
                if let Some(damage)=f.damage{std::sync::Arc::make_mut(&mut p.spec).damage=damage;}
                if let Some(pierce)=f.pierce{p.pierce=pierce;}
                if let Some(velocity)=f.velocity{
                    p.vel=velocity;let length=velocity[0].dhypot(velocity[1]);
                    p.dir=(length>0.0).then(||[velocity[0]/length,velocity[1]/length]);
                }
                if let Some(seconds)=f.remaining{p.frames_left=seconds*60.0;}
            },
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn patches_reject_mismatched_fields_and_unbounded_values(){
        for v in [json!({"kind":"towers","id":1,"fields":{"hp":5}}),json!({"kind":"bloons","id":1,"fields":{"hp":0}}),
            json!({"kind":"projectiles","id":1,"fields":{"remaining":4000}}),json!({"kind":"towers","id":1,"fields":{"target":"Unknown"}})]{
            assert!(serde_json::from_value::<Patch>(v).unwrap().validate().is_err());
        }
        assert!(Query{kind:Kind::Bloons,offset:0,limit:129,tag:String::new()}.validate().is_err());
        for bad in [
            json!({"kind":"bloons","id":1,"fields":{"distance":-1.0}}),
            json!({"kind":"bloons","id":1,"fields":{"hold":true,"target":"First"}}),
            json!({"kind":"bloons","id":1,"fields":{"slow":{"id":"s","mult":-0.1,"secs":1.0}}}),
            json!({"kind":"bloons","id":1,"fields":{"tag_add":{"name":"","secs":1.0}}}),
            json!({"kind":"towers","id":1,"fields":{"hold":true}}),
        ]{
            assert!(serde_json::from_value::<Patch>(bad).unwrap().validate().is_err());
        }
        let ok = json!({"kind":"bloons","id":1,"fields":{"distance":45.0,"path":1,"hold":true,"position":[10.0,20.0],"slow":{"id":"vortex","mult":0.5,"secs":2.0},"tag_add":{"name":"portal_immune","secs":3.0,"children":false}}});
        assert!(serde_json::from_value::<Patch>(ok).unwrap().validate().is_ok());
    }
}

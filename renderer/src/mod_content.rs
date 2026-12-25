//! Load-time content API. Authors write manifests; gameplay uses native compiled models.
use serde::{Deserialize,Serialize};
use serde_json::{Value,json};
use std::collections::HashSet;

#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(tag="op",rename_all="snake_case",deny_unknown_fields)]
pub enum Edit {
    Script {id:String,#[serde(default)] source:String,#[serde(default)] module:String,#[serde(default)] digest:String,#[serde(default="crate::mod_runtime::interval")] tick_interval:u32,
        #[serde(default,skip_serializing_if="crate::mod_runtime::Present::is_none")] present:crate::mod_runtime::Present},
    Shop {tower:String,#[serde(default)] before:Option<String>,#[serde(default)] after:Option<String>,#[serde(default)] index:Option<usize>,#[serde(default)] visible:Option<bool>,#[serde(default)] category:Option<u32>},
    /// Clone a complete tower including tiers; model/portrait references stay shared.
    Tower {id:String,base:String,#[serde(default)] patch:Value},
    TowerModel {tower:String,asset:String,muzzle:[f32;3],release:f32},
    /// An upgrade and every state that includes it. On a hero: path 0, `tier` is the level (1: every
    /// level), its state keys are `<level>00`, and `xp` (not `cost`) prices the level.
    UpgradePatch {tower:String,path:usize,tier:u8,#[serde(default,skip_serializing_if="std::ops::Not::not")] create:bool,#[serde(default)] name:Option<String>,#[serde(default)] icon:Option<String>,#[serde(default)] cost:Option<f64>,#[serde(default)] xp:Option<f64>,#[serde(default)] stats:Value,#[serde(default)] weapon:Value,#[serde(default)] projectile:Value,#[serde(default)] projectile_from:Option<String>,#[serde(default)] model:Option<String>,#[serde(default)] muzzle:Option<[f32;3]>,#[serde(default)] release:Option<f32>},
    /// Adds, changes or removes ability `name` in every state that includes upgrade (`path`, `tier`):
    /// tier 0 is every state; on a hero `tier` is the level. A new one copies `from` (a JSON pointer to
    /// an ability) or starts empty; `patch` sets its fields (`custom_tag` scripts it: `on_ability`).
    Ability {tower:String,#[serde(default)] path:usize,tier:u8,name:String,#[serde(default)] from:Option<String>,#[serde(default)] patch:Value,#[serde(default)] remove:bool},
    /// A tower's crosspath rule: at most `paths` paths used, `high` of them above tier `above` (each
    /// left out keeps the current, at first the game's 2 / 1 / 2). Every combination the rule allows
    /// that has no state gets one: `states` (new key -> the existing key it copies), else a copy of
    /// its nearest one (its highest path, the next capped at tier 2). Copies keep only their source's
    /// effects; `upgrade_patch` / `ability` edits after this one reach them by their digits.
    Crosspath {tower:String,#[serde(default)] paths:Option<u8>,#[serde(default)] high:Option<u8>,#[serde(default)] above:Option<u8>,
        #[serde(default)] states:std::collections::BTreeMap<String,String>},
    Text {entries:std::collections::BTreeMap<String,String>},
    Map {id:String,definition:crate::mod_maps::Definition},
    Bloon {id:String,base:String,#[serde(default)] patch:Value},
    Mode {id:String,base:String,#[serde(default)] patch:Value},
    /// Clone a round set under a new name (`DefaultRoundSet` is the plain `rounds` list); later `set` edits
    /// at `/round_sets/<id>/..` change the copy, and a mode or challenge selects it by name.
    RoundSet {id:String,base:String},
    /// Strict JSON-pointer replacement. Includes weapon/projectile/upgrade/round data.
    Set {path:String,value:Value},
    /// Raises a limit: `field` to at least `to` in every object of `tower`'s states that has `has`
    /// (left out: `field` itself), however deep. `when` 0 leaves everything as it is (a switch).
    Raise {tower:String,field:String,#[serde(default,skip_serializing_if="Option::is_none")] has:Option<String>,to:super::rules::Num,#[serde(default,skip_serializing_if="Option::is_none")] when:Option<super::rules::Num>},
    Copy {from:String,path:String},
    Insert {path:String,index:usize,value:Value},
    Remove {path:String,index:usize},
    AllModes {patch:Value},
    Menu {page:String,path:String,#[serde(default)] text:Option<String>,#[serde(default)] visible:Option<bool>},
    /// Tower fusion's rules and hand-made results (crate::fusion).
    Fusion(crate::fusion::rules::Rules),
    /// Which tier states towers may be upgraded to (mod_rules.rs), in place of BTD6's 5-2-0 rule.
    /// At most one enabled mod may set them.
    UpgradeRules(super::rules::Spec),
    /// Builds the tier states towers lack from the ones they have (mod_tiers.rs), so upgrade rules
    /// can reach them. Existing states are never replaced.
    GenerateTiers(super::tiers::Generate),
    /// A shop tower that is a group of the game's towers, one roster for every tier state (mod_squads.rs).
    Squad(super::squads::SquadSpec),
    /// The shop holds only these towers and the hero (mod_squads.rs).
    ShopOnly(super::squads::ShopOnly),
    /// Each bloon a round sends becomes many, paying the same together (mod_squads.rs).
    Crowd(super::squads::Crowd),
    /// A larger world: the map scaled up around towers and bloons of their real size (game/world.rs).
    World(super::world::World),
}
pub(crate) fn identifier(id:&str)->bool {
    !id.is_empty()&&id.len()<=96&&id.as_bytes()[0].is_ascii_alphanumeric()&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
/// The `raise` edit under `v`: `field` to at least `to` wherever `has` is (whole numbers stay whole).
fn raise(v:&mut Value,field:&str,has:&str,to:f64){
    match v {
        Value::Array(list)=>list.iter_mut().for_each(|x|raise(x,field,has,to)),
        Value::Object(map)=>{
            map.values_mut().for_each(|x|raise(x,field,has,to));
            if map.contains_key(has)&&map.get(field).is_none_or(|x|x.as_f64().is_some_and(|x|x<to)){
                let whole=to.fract()==0.0&&!map.get(field).is_some_and(Value::is_f64);
                map.insert(field.to_owned(),if whole{json!(to as i64)}else{json!(to)});
            }
        },
        _=>{},
    }
}
/// Whether tier state `key` includes upgrade (`path`, `tier`): a hero's `<level>00` at or above the
/// level; a tower's three-digit key with `path` at or above the tier.
fn includes(hero:bool,key:&str,path:usize,tier:u8)->bool{
    let reached=if hero {key.strip_suffix("00").and_then(|l|l.parse::<u8>().ok())}
        else if key.len()==3 && key.bytes().all(|b| b.is_ascii_digit()) {Some(key.as_bytes()[path]-b'0')}
        else {None};
    reached.is_some_and(|r|r>=tier)
}
fn merge(target:&mut Value,patch:&Value)->Result<(),String>{
    let Some(fields)=patch.as_object() else {if patch.is_null(){return Ok(());}return Err("patch must be an object".into());};
    for (key,value) in fields {
        let slot=target.get_mut(key).ok_or_else(||format!("Unknown field {key}"))?;
        if value.is_object()&&slot.is_object(){merge(slot,value)?;}else{*slot=value.clone();}
    }
    Ok(())
}
/// `v[key]` for writing, as an error where `v[key] = ...` would panic: `v` is an object (null
/// becomes one, as indexing does), else the edit fails. Mod `set`/`copy` edits can leave any
/// value where a later edit expects an object.
fn slot<'a>(v:&'a mut Value,key:&str)->Result<&'a mut Value,String>{
    if v.is_null(){*v=json!({});}
    let what=key.to_owned();
    v.as_object_mut().map(|o|o.entry(what).or_insert(Value::Null)).ok_or_else(||format!("Expected an object to hold \"{key}\""))
}
/// Clone each state on the previous tier, including its existing crosspaths and art.
fn extend_path(definitions: &mut Value, path: usize, tier: u8) -> Result<(), String> {
    if !definitions["hero"].is_null() {
        return Err("Heroes use levels and cannot gain upgrade path tiers".into());
    }
    let previous = tier - 1;
    let mut base = [b'0'; 3];
    base[path] += previous;
    let base = std::str::from_utf8(&base).unwrap();
    let states = definitions["tiers"].as_object().ok_or("Tower has no tier states")?;
    if !states.contains_key(base) {
        return Err(format!("Tier {tier} needs an existing tier {previous} on the same path"));
    }
    let upgrades = definitions["upgrades"].as_array().ok_or("Tower has no upgrades")?;
    if !upgrades.iter().any(|u| u["path"] == path && u["tier"] == usize::from(previous - 1)) {
        return Err(format!("Tier {tier} needs the previous tier's upgrade"));
    }
    if upgrades.iter().any(|u| u["path"] == path && u["tier"] == usize::from(previous)) {
        return Err(format!("Tier {tier} already exists on path {}", path + 1));
    }
    let mut added = Vec::new();
    for (key, state) in states {
        let Some(path_tiers) = super::tiers::triple(key) else { continue };
        if path_tiers[path] != previous { continue; }
        let mut next = path_tiers;
        next[path] = tier;
        let next = format!("{}{}{}", next[0], next[1], next[2]);
        if states.contains_key(&next) { return Err(format!("Tier state {next} already exists")); }
        added.push((next, key.clone(), state.clone()));
    }
    for (next, key, state) in added {
        let look = definitions["look_like"][&key].as_str().unwrap_or(&key).to_owned();
        let visual = definitions["visuals"].get(&key).cloned();
        let attack_looks = definitions["attack_looks"].get(&key).cloned();
        *slot(slot(definitions, "tiers")?, &next)? = state;
        *slot(slot(definitions, "look_like")?, &next)? = json!(look);
        if let Some(visual) = visual { *slot(slot(definitions, "visuals")?, &next)? = visual; }
        if let Some(attacks) = attack_looks { *slot(slot(definitions, "attack_looks")?, &next)? = attacks; }
    }
    definitions["upgrades"].as_array_mut().ok_or("Tower has no upgrades")?.push(json!({
        "name": "", "path": path, "tier": previous, "cost": 0
    }));
    Ok(())
}

impl Edit {
    pub fn validate(&self)->Result<(),String>{
        match self {
            Self::Script{id,source,module,digest,tick_interval,present}=>crate::mod_runtime::Definition{present:present.clone(),id:id.clone(),source:source.clone(),module:module.clone(),digest:digest.clone(),bytes:Default::default(),tick_interval:*tick_interval,api:1}.validate()?,
            Self::Shop{tower,before,after,index,category,..}=>{
                if !identifier(tower)||before.iter().chain(after).any(|v|!identifier(v))
                    ||usize::from(before.is_some())+usize::from(after.is_some())+usize::from(index.is_some())>1
                    ||index.is_some_and(|v|v>512)||category.is_some_and(|v|!matches!(v,1|2|4|8)) {
                    return Err("Invalid shop position/category; choose before, after, or index".into());
                }
            },
            Self::Map{id,definition}=>{if !identifier(id){return Err("Invalid custom map ID".into());}definition.validate()?;},
            Self::UpgradePatch{tower,path,tier,create,name,icon,cost,xp,stats,weapon,projectile,projectile_from,model,muzzle,release}=>{
                if let Some(from)=projectile_from{Self::Set{path:from.clone(),value:Value::Null}.validate()?;}
                if !identifier(tower) || *path >= 3 || !(1..=99).contains(tier) {
                    return Err("Upgrade edits support paths 0-2 and tiers 1-9 or hero levels 1-99".into());
                }
                if *create && (!(6..=9).contains(tier) || name.is_none() || cost.is_none()) {
                    return Err("Adding an upgrade needs tier 6-9, a name and a cost".into());
                }
                if name.as_ref().is_some_and(|n|n.trim().is_empty()||n.len()>96||n.chars().any(char::is_control))
                    ||icon.as_ref().is_some_and(|i|!crate::mod_assets::sprite_key_ok(i)&&!identifier(i)){
                    return Err("Invalid upgrade name or icon".into());
                }
                if cost.is_some_and(|c|!c.is_finite()||c<0.0)||xp.is_some_and(|x|!x.is_finite()||x<=0.0)||[stats,weapon,projectile].iter().any(|p|!p.is_null()&&!p.is_object())
                    ||model.as_ref().is_some_and(|s|crate::mod_assets::segments(s).is_none())
                    ||muzzle.is_some_and(|m|m.iter().any(|v|!v.is_finite()))||release.is_some_and(|v|!v.is_finite()||!(0.0..=5.0).contains(&v)){
                    return Err("Invalid upgrade fields, model or socket".into());
                }
            },
            Self::Ability{tower,path,tier,name,from,patch,..}=>{
                if !identifier(tower)||*path>=3||*tier>99||name.trim().is_empty()||name.len()>96||name.chars().any(char::is_control){
                    return Err("An ability edit needs a tower, path 0–2, tier 0–99 and a name".into());
                }
                if let Some(from)=from{Self::Set{path:from.clone(),value:Value::Null}.validate()?;}
                if !patch.is_null()&&!patch.is_object(){return Err("Ability patch must be an object".into());}
            },
            Self::Crosspath{tower,paths,high,above,states}=>{
                let key=|k:&str|k.len()==3&&k.bytes().all(|b|(b'0'..=b'5').contains(&b));
                if !identifier(tower)||paths.is_some_and(|v|!(1..=3).contains(&v))||high.is_some_and(|v|v>3)||above.is_some_and(|v|v>5)
                    ||states.len()>216||states.iter().any(|(n,f)|!key(n)||!key(f)){
                    return Err("A crosspath edit needs a tower, paths 1–3, high 0–3, above 0–5 and three-digit state keys".into());
                }
            },
            Self::Text{entries}=>{
                if entries.len()>512||entries.iter().any(|(k,v)|k.trim().is_empty()||k.len()>128||k.chars().any(char::is_control)||v.len()>1024||v.chars().any(char::is_control)){
                    return Err("Invalid mod text entry".into());
                }
            },
            Self::TowerModel{tower,asset,muzzle,release}=>{
                if !identifier(tower)||crate::mod_assets::segments(asset).is_none()||muzzle.iter().any(|v|!v.is_finite())||!release.is_finite()||!(0.0..=5.0).contains(release){return Err("Invalid custom model or release socket".into());}
            },
            Self::Tower{id,base,patch}|Self::Bloon{id,base,patch}|Self::Mode{id,base,patch}=>{
                if !identifier(id)||base.is_empty()||base.len()>96{return Err("Content needs a short unique ID and a base ID".into());}
                if !patch.is_null()&&!patch.is_object(){return Err("Content patch must be an object".into());}
            },
            Self::RoundSet{id,base}=>{
                if !identifier(id)||id=="DefaultRoundSet"||!identifier(base){return Err("A round set needs a new short ID and a base round set".into());}
            },
            Self::Insert{path,..}|Self::Remove{path,..}=>{Self::Set{path:path.clone(),value:Value::Null}.validate()?;},
            Self::Copy{from,path}=>{
                Self::Set{path:from.clone(),value:Value::Null}.validate()?;
                Self::Set{path:path.clone(),value:Value::Null}.validate()?;
            },
            Self::Raise{tower,field,has,to,when}=>{
                if !identifier(tower)||!identifier(field)||has.as_ref().is_some_and(|h|!identifier(h)){return Err("Invalid raise edit".into());}
                for n in [Some(to),when.as_ref()].into_iter().flatten(){
                    if let super::rules::Num::Value(v)=n&&!(v.is_finite()&&(0.0..=1e9).contains(v)){return Err(format!("raise: a number is 0 to 1000000000 (found {v})"));}
                }
            },
            Self::Set{path,..}=>{
                let root=path.split('/').nth(1).unwrap_or("");
                if path.len()>512||!path.starts_with('/')||!matches!(root,"towers"|"tower_tiers"|"bloons"|"modes"|"start"|"rounds"|"round_sets"|"freeplay"|"heroes"|"power_towers"|"power_projectiles"){
                    return Err("Set path must address game content (towers, tower_tiers, bloons, modes, start, rounds, heroes, power_towers or power_projectiles)".into());
                }
            },
            Self::Menu{page,path,text,..}=>{if !identifier(page)||path.is_empty()||path.len()>512||text.as_ref().is_some_and(|t|t.len()>1024){return Err("Invalid menu edit".into());}},
            Self::Fusion(rules)=>rules.check()?,
            Self::AllModes{patch}=>{if !patch.is_object(){return Err("all_modes needs an object patch".into());}},
            Self::UpgradeRules(spec)=>spec.validate()?,
            Self::GenerateTiers(spec)=>spec.validate()?,
            Self::Squad(spec)=>spec.validate()?,
            Self::ShopOnly(spec)=>spec.validate()?,
            Self::Crowd(spec)=>spec.validate()?,
            Self::World(size)=>size.validate()?,
        }
        Ok(())
    }
    fn apply(&self,game:&mut Value)->Result<(),String>{
        self.validate()?;
        match self {
            Self::Menu{..}=>{},
            Self::Fusion(rules)=>{let old=game["fusion"].take();game["fusion"]=rules.onto(old)?;},
            Self::UpgradeRules(spec)=>{
                if !game["upgrade_rules"].is_null(){return Err("upgrade rules are already set by another enabled mod; only one mod at a time can set them".into());}
                if let Some(id)=spec.towers.keys().find(|id|game["towers"].get(id.as_str()).is_none()){return Err(format!("upgrade_rules: unknown tower {id}"));}
                game["upgrade_rules"]=serde_json::to_value(spec.resolve()?).map_err(|e|e.to_string())?;
            },
            Self::GenerateTiers(spec)=>{spec.apply(game)?;},
            Self::Squad(spec)=>spec.apply(game)?,
            Self::ShopOnly(spec)=>spec.apply(game)?,
            Self::Crowd(spec)=>spec.apply(game)?,
            Self::World(size)=>size.apply(game)?,
            Self::Crosspath{tower,paths,high,above,states}=>{
                let tt=game["tower_tiers"].get_mut(tower).ok_or("Unknown crosspath tower")?;
                if tt["hero"].is_object(){return Err("A hero has one path".into());}
                let was=tt.get("crosspath").and_then(|c|serde_json::from_value::<crate::data::Crosspath>(c.clone()).ok()).unwrap_or(crate::data::Crosspath::GAME);
                let rule=crate::data::Crosspath{paths:paths.unwrap_or(was.paths),high:high.unwrap_or(was.high),above:above.unwrap_or(was.above)};
                *slot(tt,"crosspath")?=json!({"paths":rule.paths,"high":rule.high,"above":rule.above});
                let tiers=tt["tiers"].as_object_mut().ok_or("Tower has no tier states")?;
                let mut made:Vec<(String,String)>=Vec::new();
                for (new,from) in states{
                    if tiers.contains_key(new){return Err(format!("State {new} already exists"));}
                    let state=tiers.get(from).ok_or_else(||format!("Unknown source state {from}"))?.clone();
                    tiers.insert(new.clone(),state);made.push((new.clone(),from.clone()));
                }
                for t in (0..216u8).map(|n|[n/36,n/6%6,n%6]){
                    let new=format!("{}{}{}",t[0],t[1],t[2]);
                    if !rule.allows(t)||tiers.contains_key(&new){continue;}
                    let mut order=[0usize,1,2];order.sort_by_key(|&i|(std::cmp::Reverse(t[i]),i));
                    let mut src=[0u8;3];src[order[0]]=t[order[0]];src[order[1]]=t[order[1]].min(2);
                    let from=format!("{}{}{}",src[0],src[1],src[2]);
                    if let Some(state)=tiers.get(&from).cloned(){tiers.insert(new.clone(),state);made.push((new,from));}
                }
                for (new,from) in made{
                    let model=tt.get("model_from").and_then(|m|m.get(&from)).and_then(Value::as_str).unwrap_or(&from).to_owned();
                    *slot(slot(tt,"model_from")?,&new)?=json!(model);
                    if let Some(v)=tt.get("visuals").and_then(|v|v.get(&from)).cloned(){*slot(slot(tt,"visuals")?,&new)?=v;}
                }
            },
            Self::Ability{tower,path,tier,name,from,patch,remove}=>{
                // The fields an ability has: any extracted ability's, and the mod ones. (`Ability` keeps
                // fields it doesn't know, so a misspelt one is refused here.)
                let mut known:HashSet<String>=["custom_tag","icon"].map(String::from).into();
                for t in game["tower_tiers"].as_object().into_iter().flat_map(|o|o.values()){
                    for state in t["tiers"].as_object().into_iter().flat_map(|o|o.values()){
                        for a in state["abilities"].as_array().into_iter().flatten(){known.extend(a.as_object().into_iter().flat_map(|o|o.keys().cloned()));}
                    }
                }
                if let Some(bad)=patch.as_object().into_iter().flat_map(|o|o.keys()).find(|k|!known.contains(*k)){return Err(format!("Unknown ability field {bad}"));}
                let template=match from {
                    Some(from)=>{game.pointer(from).filter(|t|t.get("name").is_some()).ok_or("Unknown ability template")?.clone()},
                    None=>json!({"name":name,"cooldown":30.0}),
                };
                let definitions=game["tower_tiers"].get_mut(tower).ok_or("Unknown ability tower")?;
                let hero=definitions["hero"].is_object();
                if !hero&&*tier>9{return Err("Tiers above 9 are hero levels".into());}
                // An edit (no `from`) of an ability some of these states have changes only those; a new
                // one (or `from`) goes into every state that lacks it.
                let add=from.is_some()||!definitions["tiers"].as_object().into_iter().flatten()
                    .any(|(k,st)|includes(hero,k,*path,*tier)&&st["abilities"].as_array().is_some_and(|l|l.iter().any(|a|a["name"]==*name)));
                let mut touched=0;
                for (key,state) in definitions["tiers"].as_object_mut().ok_or("Tower has no tier states")?{
                    if !includes(hero,key,*path,*tier){continue;}
                    if state.get("abilities").is_none(){*slot(state,"abilities")?=json!([]);}
                    let list=state["abilities"].as_array_mut().ok_or("Tier state abilities must be a list")?;
                    let at=list.iter().position(|a|a["name"]==*name);
                    let ability=match (at,*remove) {
                        (Some(i),true)=>{list.remove(i);touched+=1;continue;},
                        (None,true)=>continue,
                        (None,false) if !add=>continue,
                        (Some(i),false)=>&mut list[i],
                        (None,false)=>{let mut a=template.clone();a["name"]=json!(name);list.push(a);list.last_mut().unwrap()},
                    };
                    for (k,v) in patch.as_object().into_iter().flatten(){
                        match ability.get_mut(k) {
                            Some(slot) if v.is_object()&&slot.is_object()=>merge(slot,v)?,
                            _=>{ability[k]=v.clone();},
                        }
                    }
                    serde_json::from_value::<crate::data::Ability>(ability.clone()).map_err(|e|format!("Ability {name}: {e}"))?;
                    touched+=1;
                }
                if touched==0{return Err(if *remove{format!("No state has ability {name}")}else{"No tier state includes that upgrade".into()});}
            },
            Self::Script{id,source,module,digest,tick_interval,present}=>{
                if game.get("mod_scripts").is_none(){game["mod_scripts"]=json!([]);}
                let mut script=json!({"id":id,"source":source,"module":module,"digest":digest,"tick_interval":tick_interval});
                if !present.is_none(){script["present"]=json!({"module":present.module,"digest":present.digest});}
                game["mod_scripts"].as_array_mut().ok_or("Invalid scripts list")?.push(script);
            },
            Self::Shop{tower,before,after,index,visible,category}=>{
                let list=game["shop"].as_array_mut().ok_or("Missing shop")?;
                let at=list.iter().position(|v|v["id"]==*tower).ok_or("Shop tower does not exist")?;
                let mut item=list.remove(at);
                if let Some(category)=category{*slot(&mut item,"set")?=json!(category);}
                let target=if let Some(before)=before{list.iter().position(|v|v["id"]==*before).ok_or("Unknown shop anchor")?}
                    else if let Some(after)=after{list.iter().position(|v|v["id"]==*after).ok_or("Unknown shop anchor")?+1}
                    else{index.unwrap_or(at).min(list.len())};
                if *visible!=Some(false){list.insert(target,item);}
                if let Some(category)=category
                    && let Some(states)=game["tower_tiers"][tower]["tiers"].as_object_mut(){for state in states.values_mut(){*slot(state,"set")?=json!(category);}}
            },
            Self::Map{id,definition}=>{
                if !game["mod_maps"][id].is_null(){return Err(format!("Duplicate map ID {id}"));}
                *slot(slot(game,"mod_maps")?,id)?=serde_json::to_value(definition).map_err(|e|e.to_string())?;
            },
            Self::UpgradePatch{tower,path,tier,create,name,icon,cost,xp,stats,weapon,projectile,projectile_from,model,muzzle,release}=>{
                let copied=projectile_from.as_ref().map(|from|game.pointer(from).cloned().ok_or("Unknown projectile template")).transpose()?;
                let definitions=game["tower_tiers"].get_mut(tower).ok_or("Unknown upgrade tower")?;
                if *create { extend_path(definitions, *path, *tier)?; }
                let hero=definitions["hero"].is_object();
                if hero {
                    if *path!=0{return Err("A hero's levels are path 0".into());}
                    if cost.is_some(){return Err("A hero level's price comes from its xp; set xp".into());}
                    if *tier==1&&(name.is_some()||icon.is_some()||xp.is_some()){return Err("Level 1 has no name, icon or xp; it changes stats only".into());}
                    let level=definitions["hero"]["levels"].as_array_mut().ok_or("Hero has no levels")?.iter_mut()
                        .find(|l|l["level"].as_u64()==Some(*tier as u64));
                    match level {
                        Some(level)=>{if let Some(name)=name{level["name"]=json!(name);}
                        if let Some(xp)=xp{level["xp"]=json!(xp);}},
                        None if *tier>1=>return Err("Hero level does not exist".into()),
                        None=>{},
                    }
                } else if *tier>9||xp.is_some() {
                    return Err("Tiers above 9 and xp are for hero levels".into());
                }
                // (A hero's level 1 is its placed state: no upgrade entry.)
                if !hero||*tier>1 {
                    let upgrade=definitions["upgrades"].as_array_mut().ok_or("Tower has no upgrades")?.iter_mut()
                        .find(|u|u["path"].as_u64()==Some(*path as u64)&&u["tier"].as_u64()==Some((*tier-1) as u64)).ok_or("Upgrade does not exist")?;
                    if let Some(name)=name{upgrade["name"]=json!(name);}
                    if let Some(icon)=icon{upgrade["icon"]=json!(icon);}
                    if let Some(cost)=cost{upgrade["cost"]=json!(cost);}
                }
                let mut visual_keys=Vec::new();
                for (key,state) in definitions["tiers"].as_object_mut().ok_or("Tower has no tier states")?{
                    if !includes(hero,key,*path,*tier){continue;}
                    if let Some(obj)=state.as_object_mut(){for k in ["mod_point","mod_targets"]{if !obj.contains_key(k)&&stats.get(k).is_some(){obj.insert(k.to_owned(),Value::Null);}}}
                    merge(state,stats)?;
                    if !weapon.is_null()||!projectile.is_null()||copied.is_some()||muzzle.is_some()||release.is_some(){
                        let primary=state.pointer_mut("/attacks/0/weapons/0").ok_or("Upgrade state has no primary weapon")?;
                        if !primary.is_object()&&!primary.is_null(){return Err("Upgrade state's primary weapon must be an object".into());}
                        merge(primary,weapon)?;
                        if let Some(template)=&copied{primary["projectile"]=template.clone();}
                        if !projectile.is_null(){
                            merge(&mut primary["projectile"],projectile)?;
                            // An explicit display replaces the inherited damage-stage graphics.
                            if projectile.get("display").is_some() && projectile.get("pierce_sprites").is_none()
                                && let Some(sprites)=primary["projectile"].get_mut("pierce_sprites"){*sprites=json!([]);}
                        }
                        if let Some(m)=muzzle{primary["eject"]=json!([-m[0],m[2],m[1]]);}
                        if let Some(release)=release{primary["animation_offset"]=json!(release);}
                    }
                    if model.is_some(){visual_keys.push(key.clone());}
                }
                for key in visual_keys{*slot(slot(definitions,"visuals")?,&key)?=json!(model);}
            },
            Self::TowerModel{tower,asset,muzzle,release}=>{
                let definition=game["towers"].get_mut(tower).ok_or("Unknown custom model tower")?;
                *slot(definition,"model")?=json!(asset);
                for tier in game["tower_tiers"][tower]["tiers"].as_object_mut().ok_or("Tower has no tiers")?.values_mut(){
                    // The starter replaces the primary weapon; secondary weapons retain their sockets.
                    if let Some(weapon)=tier.pointer_mut("/attacks/0/weapons/0"){
                        *slot(weapon,"eject")?=json!([-muzzle[0],muzzle[2],muzzle[1]]);*slot(weapon,"animation_offset")?=json!(release);
                    }
                }
            },
            Self::Insert{path,index,value}=>{
                let list=game.pointer_mut(path).and_then(Value::as_array_mut).ok_or("Insert needs an existing array")?;
                if *index>list.len()||list.len()>=4096{return Err("Insert index/array limit exceeded".into());}
                list.insert(*index,value.clone());
            },
            Self::Remove{path,index}=>{
                let list=game.pointer_mut(path).and_then(Value::as_array_mut).ok_or("Remove needs an existing array")?;
                if *index>=list.len(){return Err("Remove index out of range".into());}
                list.remove(*index);
            },
            Self::Copy{from,path}=>{
                let value=game.pointer(from).ok_or_else(||format!("Copy source does not exist: {from}"))?.clone();
                *game.pointer_mut(path).ok_or_else(||format!("Copy target does not exist: {path}"))?=value;
            },
            Self::Raise{tower,field,has,to,when}=>{
                if when.as_ref().map_or(Ok(1.0),|w|w.value())?==0.0{return Ok(());}
                let states=game.pointer_mut(&format!("/tower_tiers/{tower}/tiers")).ok_or_else(||format!("Unknown tower {tower}"))?;
                raise(states,field,has.as_deref().unwrap_or(field),to.value()?);
            },
            Self::Set{path,value}=>{
                if let Some(target)=game.pointer_mut(path) {
                    *target=value.clone();
                } else if let Some((parent,field))=path.rsplit_once('/')
                    && parent.starts_with("/tower_tiers/")
                    && matches!(field,"mod_point"|"mod_targets")
                    && let Some(obj)=game.pointer_mut(parent).and_then(Value::as_object_mut)
                {
                    obj.insert(field.to_owned(),value.clone());
                } else {
                    return Err(format!("Content path does not exist: {path}"));
                }
            },
            Self::RoundSet{id,base}=>{
                if game["round_sets"].get(id).is_some(){return Err(format!("Round set {id} already exists"));}
                let rounds=if base=="DefaultRoundSet"{game.get("rounds")}else{game["round_sets"].get(base)}
                    .filter(|r|r.is_array()).ok_or_else(||format!("Unknown base round set {base}"))?.clone();
                if !game["round_sets"].is_object(){game["round_sets"]=json!({});}
                game["round_sets"][id]=rounds;
            },
            Self::AllModes{patch}=>{for mode in game["modes"].as_object_mut().ok_or("No modes found")?.values_mut(){merge(mode,patch)?;}},
            Self::Text{entries}=>{
                if game.get("mod_text").is_none(){game["mod_text"]=json!({});}
                let table=game["mod_text"].as_object_mut().ok_or("Invalid mod_text map")?;
                for (k,v) in entries{table.insert(k.clone(),json!(v));}
            },
            Self::Tower{id,base,patch}=>{
                if !game["towers"][id].is_null(){return Err(format!("Tower {id} already exists"));}
                let mut tower=game["towers"].get(base).ok_or_else(||format!("Unknown base tower {base}"))?.clone();
                merge(&mut tower,patch)?;
                let model=tower["model"].as_str().unwrap_or(base).to_owned();*slot(&mut tower,"model")?=json!(model);
                let tiers=game["tower_tiers"].get(base).ok_or("Base tower has no tiers")?.clone();
                // The shop holds only the chosen hero; every hero's entry is in `heroes`. A hero copy joins
                // `heroes` (the F4 / profile hero choice puts it into the shop's hero slot), not the shop.
                let find=|list:&Value|list.as_array().and_then(|s|s.iter().find(|s|s["id"]==*base)).cloned();
                let mut shop=find(&game["shop"]).or_else(||find(&game["heroes"])).ok_or("Base tower is not in the shop")?;
                shop["id"]=json!(id);shop["cost"]=tower["cost"].clone();shop["icon"]=tower["icon"].clone();shop["modded"]=json!(true);
                let list=if shop["hero"]==true{"heroes"}else{"shop"};
                if !game[list].is_array(){game[list]=json!([]);}
                game["towers"][id]=tower;game["tower_tiers"][id]=tiers;
                game[list].as_array_mut().unwrap().push(shop);
            },
            Self::Bloon{id,base,patch}|Self::Mode{id,base,patch}=>{
                let group=if matches!(self,Self::Bloon{..}){"bloons"}else{"modes"};
                if !game[group][id].is_null(){return Err(format!("{group} ID {id} already exists"));}
                let mut item=game[group].get(base).ok_or_else(||format!("Unknown {group} base {base}"))?.clone();
                merge(&mut item,patch)?;if group=="bloons"{*slot(&mut item,"modded")?=json!(true);}
                game[group][id]=item;
            },
        }
        Ok(())
    }
}
/// Transactional: the caller keeps the original JSON on *any* validation failure.
pub fn compile(json:&str,mods:&[&super::Manifest])->Result<String,String>{
    let mut game:Value=serde_json::from_str(json).map_err(|e|e.to_string())?;
    let mut writes=HashSet::new();
    for manifest in super::dependency_order(mods)? {
        // (Settings the caller didn't fill in, `Manifest::with_settings`, take their defaults.)
        let filled;
        let manifest=if manifest.uses_settings(){filled=manifest.with_settings(&manifest.default_values())?;&filled}else{manifest};
        for (i,edit) in manifest.content.iter().enumerate() {
            let key=match edit{Edit::Set{path,..}|Edit::Copy{path,..}=>Some(path.clone()),_=>None};
            // (Which edit: its place in the manifest, `content[3]`, and its op.)
            let at=||format!("content[{i}] ({})",serde_json::to_value(edit).ok().and_then(|v|v["op"].as_str().map(str::to_owned)).unwrap_or_default());
            if let Some(key)=key&& !writes.insert(key.clone()){return Err(format!("{}: {}: conflicting content edits at {key}",manifest.name,at()));}
            edit.apply(&mut game).map_err(|e|format!("{}: {}: {e}",manifest.name,at()))?;
            if let Edit::Script{id,..}=edit{
                let key=format!("script:{}:{id}",manifest.id);
                if !writes.insert(key){return Err("Duplicate script ID".into());}
                let last=game["mod_scripts"].as_array_mut().unwrap().last_mut().unwrap();
                last["id"]=json!(format!("{}:{id}",manifest.id));
                if manifest.api_version>1{last["api"]=json!(manifest.api_version);}
            }
        }
    }
    // (Mod API 2: each mod's statuses, with its id; their order is the statuses' keys.)
    for manifest in mods.iter().filter(|m|!m.statuses.is_empty()) {
        if game.get("mod_statuses").is_none(){game["mod_statuses"]=json!([]);}
        let list=game["mod_statuses"].as_array_mut().ok_or("Invalid statuses list")?;
        for d in &manifest.statuses {
            let mut d=d.clone();d.owner=manifest.id.clone();
            list.push(serde_json::to_value(d).map_err(|e|e.to_string())?);
        }
    }
    // (Mod API 2: each mod's input claims, in load order: the first claim of a key wins.)
    for manifest in mods.iter() {
        let Some(input)=&manifest.input else{continue};
        if game.get("mod_input").is_none(){game["mod_input"]=json!([]);}
        game["mod_input"].as_array_mut().ok_or("Invalid input list")?.push(json!({"owner":manifest.id,"input":input}));
    }
    // (Mod API 2: each mod's projectile templates, `<mod id>:<name>`, resolved against the game
    // as the mods' edits left it.)
    let mut templates=serde_json::Map::new();
    for manifest in mods.iter().filter(|m|!m.projectiles.is_empty()) {
        for t in &manifest.projectiles {
            let proj=crate::mod_spawn::resolve(&game,t,merge).map_err(|e|format!("{}: {e}",manifest.name))?;
            templates.insert(format!("{}:{}",manifest.id,t.name),proj);
        }
    }
    if !templates.is_empty(){game["mod_projectiles"]=Value::Object(templates);}
    // (Mod API 2: the icons statuses and scripts may draw, by key.)
    for manifest in mods.iter().filter(|m|!m.icons.is_empty()) {
        if game.get("mod_icons").is_none(){game["mod_icons"]=json!([]);}
        let list=game["mod_icons"].as_array_mut().ok_or("Invalid icons list")?;
        list.extend(manifest.icons.iter().map(|i|json!(format!("mod:{}/{i}",manifest.id))));
    }
    // (Mod API 2: shader hooks, in load order; presentation only, the renderer reads them.)
    for manifest in mods {
        let Some(sh)=&manifest.shaders else{continue};
        if game.get("mod_shaders").is_none(){game["mod_shaders"]=json!([]);}
        let decl=crate::mod_shaders::Decl::of(&manifest.id,&manifest.name,sh);
        game["mod_shaders"].as_array_mut().ok_or("Invalid shaders list")?.push(serde_json::to_value(decl).map_err(|e|e.to_string())?);
    }
    for list in ["shop","heroes"]{
        // (`get_mut`: indexing a missing list would add it as null, which no longer reads as game data.)
        if let (Some(towers),Some(shop))=(game["towers"].as_object().cloned(),game.get_mut(list).and_then(Value::as_array_mut)){
            for item in shop{if let Some(tower)=item["id"].as_str().and_then(|id|towers.get(id)){
                item["cost"]=tower["cost"].clone();item["icon"]=tower["icon"].clone();
            }}
        }
    }
    // Deserialize before returning so field types and required values cannot poison a game.
    let data = crate::data::GameData::deserialize(&game).map_err(|e|format!("Invalid game content: {e}"))?;
    validate_data(&data)?;
    drop(data);
    serde_json::to_string(&game).map_err(|e|e.to_string())
}

pub(super) fn validate_data(data: &crate::data::GameData) -> Result<(), String> {
    if data.bloons.len()>4096||data.towers.len()>512||data.modes.len()>256||data.round_sets.len()>256{return Err("Content exceeds the current definition limits".into());}
    for (id,bloon) in &data.bloons {
        if bloon.max_health<1||!bloon.speed.is_finite()||bloon.speed<0.0||!bloon.radius.is_finite()||bloon.radius<0.0
            ||bloon.children.len()>256||bloon.children.iter().any(|c|!data.bloons.contains_key(c)){return Err(format!("Invalid bloon {id}"));}
    }
    // A cycle in the child tree would recurse forever during RBE construction.
    fn visit<'a>(id:&'a str,d:&'a crate::data::GameData,visiting:&mut HashSet<&'a str>,done:&mut HashSet<&'a str>)->Result<(),String>{
        if done.contains(id){return Ok(());}
        if !visiting.insert(id){return Err(format!("Bloon child cycle at {id}"));}
        for child in &d.bloons[id].children{visit(child,d,visiting,done)?;}
        visiting.remove(id);done.insert(id);Ok(())
    }
    let mut done=HashSet::new();for id in data.bloons.keys(){visit(id,data,&mut HashSet::new(),&mut done)?;}
    for (id,tower) in &data.towers {
        if !tower.cost.is_finite()||tower.cost<0.0||!tower.range.is_finite()||tower.range<0.0||!tower.radius.is_finite()||tower.radius<0.0
            ||tower.model.as_ref().is_some_and(|m|!identifier(m)&&crate::mod_assets::segments(m).is_none()){return Err(format!("Invalid tower {id}"));}
    }
    // Ids are plain ASCII (the HUD slices them by byte) and starting cash a sane number (co-op
    // splits it in i32: an out-of-range amount used to stop every player's match with a panic).
    if data.towers.keys().chain(data.bloons.keys()).any(|id|!identifier(id)){return Err("Tower and bloon IDs must be plain ASCII identifiers".into());}
    let cash_ok=|c:f64|c.is_finite()&&(0.0..=1e9).contains(&c);
    if !cash_ok(data.start.cash)||data.modes.values().any(|m|!cash_ok(m.cash)||!cash_ok(m.cash*m.cash_start_mult)){return Err("Starting cash must be between 0 and 1,000,000,000".into());}
    for tiers in data.tower_tiers.values(){
        let state=|k:&str|super::tiers::triple(k).is_some();
        if tiers.look_like.iter().any(|(key,from)|!state(key)||!state(from)||!tiers.tiers.contains_key(from)){return Err("Invalid look_like tier state".into());}
        if tiers.visuals.iter().any(|(key,model)|key.len()!=3||!key.bytes().all(|b|b.is_ascii_digit())||crate::mod_assets::segments(model).is_none()) {return Err("Invalid per-tier model reference".into());}
    }
    for tiers in data.tower_tiers.values(){for tier in tiers.tiers.values(){for attack in &tier.attacks{for weapon in &attack.weapons{
        if !weapon.rate.is_finite()||weapon.rate<0.0{return Err("Weapon rate cannot be negative".into());}
    }}}}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn added_tiers_require_the_previous_tier_and_clone_only_its_states() {
        let mut data = json!({"tower_tiers":{"DartMonkey":{
            "tiers":{"500":{"range":45},"520":{"range":46},"302":{"range":12}},
            "upgrades":[{"name":"Ultra Juggernaut","path":0,"tier":4,"cost":15000}]
        }}});
        let edit = |tier| serde_json::from_value::<Edit>(json!({
            "op":"upgrade_patch","tower":"DartMonkey","path":0,"tier":tier,"create":true,
            "name":"Upgrade","cost":12345,"stats":{"range":80}
        })).unwrap();
        assert!(edit(7).apply(&mut data).is_err());
        edit(6).validate().unwrap();
        edit(6).apply(&mut data).unwrap();
        assert!(edit(6).apply(&mut data).is_err());
        edit(7).apply(&mut data).unwrap();
        let tower = &data["tower_tiers"]["DartMonkey"];
        assert_eq!(tower["tiers"]["720"]["range"], 80);
        assert_eq!(tower["look_like"]["720"], "520");
        assert!(tower["tiers"]["702"].is_null());
        assert_eq!(tower["upgrades"][2]["cost"].as_f64(), Some(12345.0));
    }

    #[test]
    fn shop_moves_and_array_edits_are_strict(){
        let mut data=json!({"shop":[{"id":"A","set":1},{"id":"B","set":1},{"id":"C","set":1}],
            "tower_tiers":{"A":{"tiers":{"000":{"set":1}}}},"rounds":[1,2]});
        Edit::Shop{tower:"A".into(),before:None,after:Some("B".into()),index:None,visible:None,category:Some(2)}.apply(&mut data).unwrap();
        assert_eq!(data["shop"][1]["id"],"A");
        assert_eq!(data["shop"][1]["set"],2);
        assert_eq!(data["tower_tiers"]["A"]["tiers"]["000"]["set"],2);
        Edit::Insert{path:"/rounds".into(),index:1,value:json!(5)}.apply(&mut data).unwrap();
        assert_eq!(data["rounds"],json!([1,5,2]));
        Edit::Remove{path:"/rounds".into(),index:0}.apply(&mut data).unwrap();
        assert_eq!(data["rounds"],json!([5,2]));
        assert!(Edit::Remove{path:"/rounds".into(),index:20}.apply(&mut data).is_err());
        assert!(Edit::Shop{tower:"A".into(),before:Some("B".into()),after:Some("C".into()),index:None,visible:None,category:None}.validate().is_err());
    }
    #[test]
    fn model_socket_is_compiled_into_all_primary_upgrade_weapons(){
        let mut game=json!({"towers":{"robot":{}},"tower_tiers":{"robot":{"tiers":{
            "000":{"attacks":[{"weapons":[{"eject":[0,0,0],"animation_offset":0}]}]},
            "100":{"attacks":[{"weapons":[{"eject":[0,0,0],"animation_offset":0}]}]}
        }}}});
        Edit::TowerModel{tower:"robot".into(),asset:"mod:example/robot".into(),muzzle:[4.,8.,6.],release:0.15}.apply(&mut game).unwrap();
        for tier in ["000","100"]{
            assert_eq!(game["tower_tiers"]["robot"]["tiers"][tier]["attacks"][0]["weapons"][0]["eject"],json!([-4.,6.,8.]));
        }
        assert_eq!(game["towers"]["robot"]["model"],"mod:example/robot");
        assert!(Edit::TowerModel{tower:"robot".into(),asset:"mod:../escape".into(),muzzle:[0.;3],release:0.15}.validate().is_err());
        let mut tgame=json!({});
        Edit::Text{entries:[("MyKey".into(),"My Value".into())].into()}.apply(&mut tgame).unwrap();
        assert_eq!(tgame["mod_text"]["MyKey"],"My Value");
    }
    #[test]
    fn upgrade_edits_apply_to_later_and_crosspath_states_with_model_swaps(){
        let state=json!({"range":32,"attacks":[{"weapons":[{"rate":1,"eject":[0,0,0],"animation_offset":0,"projectile":{"damage":1,"display":"original","pierce_sprites":["old-stage"]}}]}]});
        let mut game=json!({"tower_tiers":{"robot":{"upgrades":[{"path":0,"tier":0,"cost":100}],"tiers":{}}}});
        for key in ["000","100","200","102","010"]{game["tower_tiers"]["robot"]["tiers"][key]=state.clone();}
        Edit::UpgradePatch{tower:"robot".into(),path:0,tier:1,create:false,name:None,icon:None,cost:Some(150.),xp:None,stats:json!({"range":40}),weapon:json!({"rate":0.5}),projectile:json!({"damage":5,"display":"mod:example/bolt"}),projectile_from:None,model:Some("mod:example/robot2".into()),muzzle:Some([4.,8.,6.]),release:Some(0.15)}.apply(&mut game).unwrap();
        assert_eq!(game["tower_tiers"]["robot"]["upgrades"][0]["cost"],150.);
        for key in ["100","200","102"]{
            let tier=&game["tower_tiers"]["robot"]["tiers"][key];
            assert_eq!(tier["range"],40);assert_eq!(tier["attacks"][0]["weapons"][0]["projectile"]["damage"],5);
            assert_eq!(tier["attacks"][0]["weapons"][0]["projectile"]["pierce_sprites"],json!([]));
            assert_eq!(game["tower_tiers"]["robot"]["visuals"][key],"mod:example/robot2");
        }
        for key in ["000","010"]{assert_eq!(game["tower_tiers"]["robot"]["tiers"][key],state);}
    }
    /// An earlier `set`/`copy` edit (or another mod) can leave a number, text or list where an edit
    /// writes into an object: the edit fails with a message instead of crashing the game.
    #[test]
    fn content_of_the_wrong_shape_is_an_error_not_a_crash(){
        let weapon=json!({"eject":[0,0,0],"animation_offset":0});
        let tower=|tiers:Value|json!({"towers":{"robot":{"model":"r"}},"shop":[{"id":"robot","set":1}],
            "tower_tiers":{"robot":{"upgrades":[{"path":0,"tier":0,"cost":1}],"tiers":tiers}}});
        let good=||tower(json!({"000":{"attacks":[{"weapons":[weapon.clone()]}]},"100":{"attacks":[{"weapons":[weapon.clone()]}]}}));
        let patch=|v:Value|serde_json::from_value::<Edit>(json!({"op":"upgrade_patch","tower":"robot","path":0,"tier":1}).as_object().unwrap().clone().into_iter().chain(v.as_object().unwrap().clone()).collect::<serde_json::Map<_,_>>().into()).unwrap();
        let fails=|edit:&Edit,mut game:Value,why:&str|{let r=edit.apply(&mut game);assert!(r.is_err(),"{why}: {r:?}");};
        // Upgrade patch: stats that swap the primary weapon for a number, then a muzzle / release /
        // projectile template for it.
        for extra in [json!({"muzzle":[1,2,3]}),json!({"release":0.1}),json!({"projectile_from":"/towers/robot"})]{
            let mut v=json!({"stats":{"attacks":[{"weapons":[0]}]}});v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            fails(&patch(v),good(),"primary weapon replaced by a number");
        }
        let mut g=good();g["tower_tiers"]["robot"]["visuals"]=json!(5);
        fails(&patch(json!({"model":"mod:example/r2"})),g,"visuals not a map");
        let mut g=good();g["tower_tiers"]["robot"]["look_like"]=json!("text");
        fails(&patch(json!({"create":true,"tier":6})),{g["tower_tiers"]["robot"]["tiers"]=json!({"500":{}});g["tower_tiers"]["robot"]["upgrades"]=json!([{"path":0,"tier":4}]);g},"look_like not a map");
        // Custom model: the tower or its primary weapon not an object.
        let model=Edit::TowerModel{tower:"robot".into(),asset:"mod:example/r".into(),muzzle:[1.,2.,3.],release:0.1};
        let mut g=good();g["towers"]["robot"]=json!(5);fails(&model,g,"tower a number");
        let mut g=good();g["tower_tiers"]["robot"]["tiers"]["100"]["attacks"][0]["weapons"][0]=json!([1]);fails(&model,g,"weapon a list");
        // Crosspath: its model and visual maps not objects.
        let cross=Edit::Crosspath{tower:"robot".into(),paths:Some(3),high:None,above:None,states:[("010".to_owned(),"000".to_owned())].into()};
        let mut g=good();g["tower_tiers"]["robot"]["model_from"]=json!(1);fails(&cross,g,"model_from a number");
        // Ability and shop category: a tier state that is a number.
        let ability=serde_json::from_value::<Edit>(json!({"op":"ability","tower":"robot","tier":0,"name":"Boost"})).unwrap();
        fails(&ability,tower(json!({"000":7})),"ability on a number state");
        let shop=Edit::Shop{tower:"robot".into(),before:None,after:None,index:None,visible:None,category:Some(2)};
        fails(&shop,tower(json!({"000":7})),"category on a number state");
        // Copies of a base that isn't an object.
        let copy=Edit::Tower{id:"robot2".into(),base:"robot".into(),patch:Value::Null};
        let mut g=good();g["towers"]["robot"]=json!("text");fails(&copy,g,"tower copy of text");
        let bloon=Edit::Bloon{id:"Red2".into(),base:"Red".into(),patch:Value::Null};
        fails(&bloon,json!({"bloons":{"Red":3}}),"bloon copy of a number");
        // The right shapes still apply.
        let mut g=good();patch(json!({"muzzle":[1,2,3],"model":"mod:example/r2"})).apply(&mut g).unwrap();
        assert_eq!(g["tower_tiers"]["robot"]["tiers"]["100"]["attacks"][0]["weapons"][0]["eject"],json!([-1.,3.,2.]));
        let mut g=good();cross.apply(&mut g).unwrap();assert!(g["tower_tiers"]["robot"]["model_from"].is_object());
    }
    #[test]
    fn patches_reject_typos_and_unsupported_roots(){
        let mut target=json!({"cash":650,"nested":{"speed":1}});
        assert!(merge(&mut target,&json!({"cahs":1})).is_err());
        merge(&mut target,&json!({"nested":{"speed":2}})).unwrap();assert_eq!(target["nested"]["speed"],2);
        assert!(Edit::Set{path:"/account/password".into(),value:json!(1)}.validate().is_err());
    }
    #[test]
    fn round_set_clones_are_independent_copies(){
        let mut game=json!({"rounds":[[{"bloon":"Red","count":3,"start":0.0,"duration":1.0}]],"round_sets":{"Alt":[[]]}});
        Edit::RoundSet{id:"mine".into(),base:"DefaultRoundSet".into()}.apply(&mut game).unwrap();
        Edit::Set{path:"/round_sets/mine/0/0/count".into(),value:json!(9)}.apply(&mut game).unwrap();
        assert_eq!(game["round_sets"]["mine"][0][0]["count"],9);assert_eq!(game["rounds"][0][0]["count"],3);
        Edit::RoundSet{id:"mine2".into(),base:"Alt".into()}.apply(&mut game).unwrap();
        assert_eq!(game["round_sets"]["mine2"],json!([[]]));
        assert!(Edit::RoundSet{id:"mine".into(),base:"Alt".into()}.apply(&mut game).is_err());
        assert!(Edit::RoundSet{id:"x".into(),base:"Nope".into()}.apply(&mut game).is_err());
        assert!(Edit::RoundSet{id:"DefaultRoundSet".into(),base:"Alt".into()}.validate().is_err());
        let mut bare=json!({"rounds":[[]]});
        Edit::RoundSet{id:"a".into(),base:"DefaultRoundSet".into()}.apply(&mut bare).unwrap();
        assert_eq!(bare["round_sets"]["a"],json!([[]]));
    }
    #[test]
    fn round_group_frames_are_optional(){
        // The importer writes start_frames/end_frames only for frames no f32 seconds give; vanilla groups have none.
        let g:crate::data::Group=serde_json::from_value(json!({"bloon":"Red","count":3,"start":0.0,"duration":1.0})).unwrap();
        assert!(g.start_frames.is_none()&&g.end_frames.is_none());
        let g:crate::data::Group=serde_json::from_value(json!({"bloon":"Red","count":3,"start":251.3,"duration":13.5,
            "start_frames":15078.0,"end_frames":15888.0})).unwrap();
        assert_eq!((g.start_frames,g.end_frames),(Some(15078.0),Some(15888.0)));
    }
    #[test]
    fn clones_share_models_and_add_shop_entries(){
        let mut game=json!({"towers":{"DartMonkey":{"cost":200,"range":32,"icon":"Dart"}},
            "tower_tiers":{"DartMonkey":{"tiers":{"000":{"range":32}}}},"shop":[{"id":"DartMonkey","cost":200,"hero":false,"icon":"Dart"}]});
        Edit::Tower{id:"example-dart".into(),base:"DartMonkey".into(),patch:json!({"cost":100})}.apply(&mut game).unwrap();
        assert_eq!(game["towers"]["example-dart"]["model"],"DartMonkey");
        assert_eq!(game["shop"][1]["id"],"example-dart");assert_eq!(game["shop"][1]["cost"],100);
        assert!(Edit::Tower{id:"example-dart".into(),base:"DartMonkey".into(),patch:Value::Null}.apply(&mut game).is_err());
    }
    #[test]
    fn hero_copies_join_the_hero_list_not_the_shop(){
        let mut game=json!({"towers":{"Quincy":{"cost":540,"range":50,"icon":"QuincyIcon"},"Gwendolin":{"cost":900,"range":40,"icon":"GwenIcon"}},
            "tower_tiers":{"Quincy":{"hero":{"levels":[]},"tiers":{"100":{"range":50}}},"Gwendolin":{"hero":{"levels":[]},"tiers":{"100":{}}}},
            "shop":[{"id":"Quincy","cost":540,"set":16,"hero":true,"icon":"QuincyIcon"}],
            "heroes":[{"id":"Quincy","cost":540,"set":16,"hero":true,"icon":"QuincyIcon"},{"id":"Gwendolin","cost":900,"set":16,"hero":true,"icon":"GwenIcon"}]});
        Edit::Tower{id:"hkf_Quincy".into(),base:"Quincy".into(),patch:json!({"cost":100})}.apply(&mut game).unwrap();
        Edit::Tower{id:"hkf_Gwen".into(),base:"Gwendolin".into(),patch:Value::Null}.apply(&mut game).unwrap();
        assert_eq!(game["shop"].as_array().unwrap().len(),1);
        assert_eq!(game["heroes"][2]["id"],"hkf_Quincy");assert_eq!(game["heroes"][2]["cost"],100);assert_eq!(game["heroes"][2]["hero"],true);
        assert_eq!(game["heroes"][3]["id"],"hkf_Gwen");assert_eq!(game["towers"]["hkf_Gwen"]["model"],"Gwendolin");
        assert!(game["tower_tiers"]["hkf_Quincy"]["hero"].is_object());
    }
    #[test]
    fn hero_level_edits_reach_every_later_level(){
        let state=json!({"range":50,"attacks":[{"weapons":[{"rate":1,"projectile":{"damage":1}}]}]});
        let mut game=json!({"tower_tiers":{"Hero":{"hero":{"xp_scale":1,"cost_per_xp":1,"levels":[]},"upgrades":[],"tiers":{}}}});
        for level in 1..=12u8{
            game["tower_tiers"]["Hero"]["tiers"][format!("{level}00")]=state.clone();
            if level>1{
                game["tower_tiers"]["Hero"]["hero"]["levels"].as_array_mut().unwrap().push(json!({"level":level,"name":format!("L{level}"),"xp":100*level as u32}));
                game["tower_tiers"]["Hero"]["upgrades"].as_array_mut().unwrap().push(json!({"name":format!("L{level}"),"cost":0,"path":0,"tier":level-1}));
            }
        }
        let edit=|tier,name:Option<&str>,cost,xp,stats|Edit::UpgradePatch{tower:"Hero".into(),path:0,tier,create:false,name:name.map(Into::into),icon:None,cost,xp,
            stats,weapon:Value::Null,projectile:json!({"damage":3}),projectile_from:None,model:None,muzzle:None,release:None};
        // Level 3 and on: three- and four-digit state keys alike (`1000`..`1200` were skipped before).
        edit(3,Some("Sharper"),None,Some(777.),json!({"range":60})).apply(&mut game).unwrap();
        let tiers=&game["tower_tiers"]["Hero"]["tiers"];
        for level in 1..=12u8{
            let (want_range,want_damage)=if level>=3{(60,3)}else{(50,1)};
            assert_eq!(tiers[format!("{level}00")]["range"],want_range,"level {level}");
            assert_eq!(tiers[format!("{level}00")]["attacks"][0]["weapons"][0]["projectile"]["damage"],want_damage,"level {level}");
        }
        let h=&game["tower_tiers"]["Hero"];
        assert_eq!((h["hero"]["levels"][1]["name"].as_str(),h["hero"]["levels"][1]["xp"].as_f64()),(Some("Sharper"),Some(777.)));
        assert_eq!(h["upgrades"][1]["name"],"Sharper");
        // Level 1 is every level; a level past the hero's last, a price, or another path is refused.
        edit(1,None,None,None,json!({"range":70})).apply(&mut game).unwrap();
        assert!((1..=12u8).all(|l|game["tower_tiers"]["Hero"]["tiers"][format!("{l}00")]["range"]==70));
        assert!(edit(13,None,None,Some(5.),Value::Null).apply(&mut game).is_err());
        assert!(edit(4,None,Some(10.),None,Value::Null).apply(&mut game).is_err());
        assert!(edit(1,Some("x"),None,None,Value::Null).apply(&mut game).is_err());
        let mut other=edit(4,None,None,None,Value::Null);if let Edit::UpgradePatch{path,..}=&mut other{*path=1;}
        assert!(other.apply(&mut game).is_err());
        // Ordinary tower edits require an existing tier and cannot set hero XP.
        let mut tower=json!({"tower_tiers":{"T":{"upgrades":[{"path":0,"tier":0,"cost":1}],"tiers":{"100":{"range":1}}}}});
        let t=|tier,xp|Edit::UpgradePatch{tower:"T".into(),path:0,tier,create:false,name:None,icon:None,cost:None,xp,stats:Value::Null,weapon:Value::Null,projectile:Value::Null,projectile_from:None,model:None,muzzle:None,release:None};
        assert!(t(6,None).apply(&mut tower).is_err()&&t(1,Some(5.)).apply(&mut tower).is_err()&&t(1,None).apply(&mut tower).is_ok());
    }
    #[test]
    fn ability_edits_add_change_and_remove_by_name(){
        let rapid=json!({"name":"Rapid","cooldown":45.0,"turbo":{"lifespan":12.0,"mult":0.25,"extra_damage":0}});
        let mut game=json!({"tower_tiers":{"Hero":{"hero":{"xp_scale":1,"cost_per_xp":1,"levels":[]},"tiers":{}},
            "T":{"tiers":{"000":{"abilities":[]},"010":{"abilities":[]},"020":{"abilities":[]},"100":{"abilities":[]}}}}});
        for level in 1..=12u8{
            game["tower_tiers"]["Hero"]["tiers"][format!("{level}00")]=json!({"abilities":if level>=3{vec![rapid.clone()]}else{vec![]}});
        }
        let ab=|tower:&str,path,tier,name:&str,from:Option<&str>,patch:Value,remove|Edit::Ability{tower:tower.into(),path,tier,name:name.into(),
            from:from.map(Into::into),patch,remove};
        let names=|g:&Value,tower:&str,key:&str|g["tower_tiers"][tower]["tiers"][key]["abilities"].as_array().unwrap().iter()
            .map(|a|a["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        // Edit: only the states that have it (levels 3+), nested fields merged, an unknown field refused.
        ab("Hero",0,1,"Rapid",None,json!({"cooldown":30.0,"turbo":{"mult":0.5}}),false).apply(&mut game).unwrap();
        assert!(names(&game,"Hero","200").is_empty());
        assert_eq!(game["tower_tiers"]["Hero"]["tiers"]["1200"]["abilities"][0]["turbo"],json!({"lifespan":12.0,"mult":0.5,"extra_damage":0}));
        assert_eq!(game["tower_tiers"]["Hero"]["tiers"]["300"]["abilities"][0]["cooldown"],30.0);
        assert!(ab("Hero",0,1,"Rapid",None,json!({"coolddown":1}),false).apply(&mut game).is_err());
        // Add: a scripted one from level 10, and a copy of Rapid on a tower's middle path from tier 2.
        ab("Hero",0,10,"Storm",None,json!({"cooldown":60.0,"custom_tag":"storm"}),false).apply(&mut game).unwrap();
        assert_eq!((names(&game,"Hero","900"),names(&game,"Hero","1000")),(vec!["Rapid".to_owned()],vec!["Rapid".to_owned(),"Storm".to_owned()]));
        assert_eq!(game["tower_tiers"]["Hero"]["tiers"]["1200"]["abilities"][1]["custom_tag"],"storm");
        ab("T",1,2,"Burst",Some("/tower_tiers/Hero/tiers/300/abilities/0"),json!({"cooldown":20.0}),false).apply(&mut game).unwrap();
        assert_eq!((names(&game,"T","010").len(),names(&game,"T","020"),names(&game,"T","100").len()),(0,vec!["Burst".to_owned()],0));
        assert_eq!(game["tower_tiers"]["T"]["tiers"]["020"]["abilities"][0]["turbo"]["mult"],0.5);
        // Remove: from level 5 on; nothing to remove is an error; a tower's tier 6 is refused.
        ab("Hero",0,5,"Rapid",None,Value::Null,true).apply(&mut game).unwrap();
        assert_eq!((names(&game,"Hero","400"),names(&game,"Hero","500")),(vec!["Rapid".to_owned()],vec![]));
        assert_eq!(names(&game,"Hero","1000"),vec!["Storm".to_owned()]);
        assert!(ab("Hero",0,5,"Rapid",None,Value::Null,true).apply(&mut game).is_err());
        assert!(ab("T",0,6,"X",None,Value::Null,false).apply(&mut game).is_err());
        assert!(ab("T",0,1,"Bad",None,json!({"cooldown":"soon"}),false).apply(&mut game).is_err(),"must deserialize as an ability");
    }
    #[test]
    fn crosspath_edits_set_the_rule_and_fill_the_new_states(){
        let mut game=json!({"tower_tiers":{"T":{"tiers":{},"visuals":{"520":"mod:x/five"}},"H":{"hero":{"levels":[]},"tiers":{}}}});
        // The game's states: two paths, one above tier 2.
        for t in (0..216u8).map(|n|[n/36,n/6%6,n%6]).filter(|&t|crate::data::Crosspath::GAME.allows(t)){
            game["tower_tiers"]["T"]["tiers"][format!("{}{}{}",t[0],t[1],t[2])]=json!({"from":format!("{}{}{}",t[0],t[1],t[2])});
        }
        assert_eq!(game["tower_tiers"]["T"]["tiers"].as_object().unwrap().len(),64);
        let cp=|paths,high,above,states:&[(&str,&str)]|Edit::Crosspath{tower:"T".into(),paths,high,above,
            states:states.iter().map(|(a,b)|(a.to_string(),b.to_string())).collect()};
        // Two paths both to 5: 5-5-0 and the like, from the nearest state; 5-5-0 by hand from 5-0-0.
        cp(None,Some(2),None,&[("550","500")]).apply(&mut game).unwrap();
        let tt=&game["tower_tiers"]["T"];
        assert_eq!(tt["crosspath"],json!({"paths":2,"high":2,"above":2}));
        assert_eq!(tt["tiers"].as_object().unwrap().len(),64+9*3,"three path pairs, 3-5 x 3-5 each");
        assert_eq!((tt["tiers"]["550"]["from"].as_str(),tt["model_from"]["550"].as_str()),(Some("500"),Some("500")));
        assert_eq!((tt["tiers"]["045"]["from"].as_str(),tt["model_from"]["045"].as_str(),tt["tiers"].get("345")),(Some("025"),Some("025"),None));
        assert_eq!((tt["tiers"]["530"]["from"].as_str(),tt["visuals"]["530"].as_str()),(Some("520"),Some("mod:x/five")));
        // All three paths, any tiers: 5-5-5 from 5-2-0; a state that's there is kept.
        cp(Some(3),Some(3),None,&[]).apply(&mut game).unwrap();
        let tt=&game["tower_tiers"]["T"];
        assert_eq!(tt["tiers"].as_object().unwrap().len(),216);
        assert_eq!((tt["tiers"]["555"]["from"].as_str(),tt["tiers"]["550"]["from"].as_str()),(Some("520"),Some("500")));
        assert_eq!(tt["crosspath"],json!({"paths":3,"high":3,"above":2}));
        // Refused: a hero, a state that exists, a bad key or number.
        assert!(Edit::Crosspath{tower:"H".into(),paths:Some(3),high:None,above:None,states:Default::default()}.apply(&mut game).is_err());
        assert!(cp(None,None,None,&[("550","500")]).apply(&mut game).is_err());
        assert!(cp(None,None,None,&[("56","500")]).validate().is_err()&&cp(Some(4),None,None,&[]).validate().is_err()&&cp(None,None,Some(6),&[]).validate().is_err());
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn hero_levels_compile_into_the_game(){
        let data=std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json")).unwrap();
        let manifest=crate::modding::Manifest::parse(br#"{"api_version":1,"id":"herolevels","name":"Hero levels","version":"1.0.0","content":[
            {"op":"set","path":"/tower_tiers/Quincy/hero/levels/7/xp","value":1234},
            {"op":"set","path":"/tower_tiers/Quincy/hero/xp_scale","value":2},
            {"op":"upgrade_patch","tower":"Quincy","path":0,"tier":10,"xp":4321,"stats":{"range":99}}]}"#).unwrap();
        let game=crate::game::Game::new(serde_json::from_str(&super::compile(&data,&[&manifest]).unwrap()).unwrap());
        let def=game.tower_defs.iter().position(|(n,_)|n=="Quincy").unwrap();
        let h=game.hero_def(def).unwrap();
        assert_eq!(h.xp_scale,2.0);
        // (A raw `set` reaches hero data; `upgrade_patch` also carries a level's stats to every later one.)
        let xp=|level|h.levels.iter().find(|l|l.level==level).map(|l|l.xp);
        assert_eq!((xp(9),xp(10)),(Some(1234.0),Some(4321.0)));
        let tiers=&game.tower_tiers[def].as_ref().unwrap().tiers;
        assert_eq!((tiers["1000"].range,tiers["2000"].range),(99.0,99.0));
        assert_ne!(tiers["900"].range,99.0);
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn scripts_carry_their_mods_api_version(){
        let original=std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json")).unwrap();
        for api in [1,2]{
            let manifest=super::super::Manifest::parse(&serde_json::to_vec(&json!({"api_version":api,"id":"example","name":"Example","version":"1",
                "content":[{"op":"script","id":"s","source":"fn on_pop(ctx) { [] }"}]})).unwrap()).unwrap();
            let game:Value=serde_json::from_str(&compile(&original,&[&manifest]).unwrap()).unwrap();
            let script:crate::mod_runtime::Definition=serde_json::from_value(game["mod_scripts"][0].clone()).unwrap();
            assert_eq!(script.api,api);
        }
    }
    /// Mod API 2 statuses go manifest -> game JSON (with their mod's id) -> GameData; api 1 can't
    /// declare them.
    #[test]
    #[ignore="requires locally extracted game data"]
    fn statuses_reach_the_game_with_their_mod(){
        let original=std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json")).unwrap();
        let manifest=|api:u32,id:&str|super::super::Manifest::parse(&serde_json::to_vec(&json!({"api_version":api,"id":id,"name":"Example","version":"1",
            "statuses":[{"id":"poison","on":"bloon","duration":5,"tick":1,"tick_damage_per_stack":1,"max_stacks":8,"reapply":"add_refresh"}]})).unwrap());
        assert!(manifest(1,"a").is_err(),"api 2 only");
        let (a,b)=(manifest(2,"a").unwrap(),manifest(2,"b").unwrap());
        let json=compile(&original,&[&a,&b]).unwrap();
        let data:crate::data::GameData=serde_json::from_str(&json).unwrap();
        assert_eq!(data.mod_statuses.iter().map(|d|(d.owner.as_str(),d.id.as_str(),d.max_stacks)).collect::<Vec<_>>(),[("a","poison",8),("b","poison",8)]);
        assert!(serde_json::from_str::<crate::data::GameData>(&compile(&original,&[]).unwrap()).unwrap().mod_statuses.is_empty());
        // Icons: compiled to keys, and a room must carry each one.
        let icons=json!({"api_version":2,"id":"c","name":"Example","version":"1","icons":["icons/a.png"],
            "statuses":[{"id":"p","on":"bloon","duration":1,"visual":{"icon":"icons/a.png","tint":"#00ff00","bar":"time"}}]}).to_string();
        let manifest=super::super::Manifest::parse(icons.as_bytes()).unwrap();
        let data:crate::data::GameData=serde_json::from_str(&compile(&original,&[&manifest]).unwrap()).unwrap();
        assert_eq!(data.mod_icons,["mod:c/icons/a.png"]);
        let room=|assets:Vec<rrbtd6_coop::AssetFile>|super::super::room_json(&original,&[rrbtd6_coop::ModPackage::with_assets(icons.clone(),assets).unwrap()]);
        assert!(room(Vec::new()).unwrap_err().contains("isn't in the room"));
        assert!(room(vec![rrbtd6_coop::AssetFile{path:"assets/icons/a.png".into(),size:1,digest:blake3::hash(b"x").to_hex().to_string()}]).is_ok());
        assert!(super::super::Manifest::parse(icons.replace("icons/a.png\"]","icons/b.png\"]").as_bytes()).is_err(),"an unlisted icon");
    }
    /// Mod shaders go manifest -> game JSON (`mod_shaders`, load order) -> GameData, also for a
    /// shader-only mod; a room must carry each hook file.
    #[test]
    #[ignore="requires locally extracted game data"]
    fn shaders_reach_the_game_and_the_room_carries_them(){
        let original=std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json")).unwrap();
        let text=json!({"api_version":2,"id":"tint","name":"Tint","version":"1","shaders":{"targets":{"sprites":{"fragment":"shaders/t.glsl"}}}}).to_string();
        let manifest=super::super::Manifest::parse(text.as_bytes()).unwrap();
        let data:crate::data::GameData=serde_json::from_str(&compile(&original,&[&manifest]).unwrap()).unwrap();
        assert_eq!(data.mod_shaders.len(),1);
        assert_eq!((data.mod_shaders[0].owner.as_str(),data.mod_shaders[0].targets["sprites"].fragment.as_str()),("tint","shaders/t.glsl"));
        assert!(serde_json::from_str::<crate::data::GameData>(&compile(&original,&[]).unwrap()).unwrap().mod_shaders.is_empty());
        let room=|assets:Vec<rrbtd6_coop::AssetFile>|super::super::room_json(&original,&[rrbtd6_coop::ModPackage::with_assets(text.clone(),assets).unwrap()]);
        assert!(room(Vec::new()).unwrap_err().contains("assets/shaders/t.glsl isn't in the room"));
        assert!(room(vec![rrbtd6_coop::AssetFile{path:"assets/shaders/t.glsl".into(),size:1,digest:blake3::hash(b"x").to_hex().to_string()}]).is_ok());
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn authored_content_compiles_and_runs_with_the_native_simulation(){
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        let original=std::fs::read_to_string(path).unwrap();
        let manifest=super::super::Manifest::parse(&serde_json::to_vec(&json!({"api_version":1,"id":"example","name":"Example","version":"1",
            "content":[{"op":"tower","id":"example-dart","base":"DartMonkey","patch":{"cost":100}},
            {"op":"set","path":"/tower_tiers/example-dart/tiers/000/attacks/0/weapons/0/projectile/damage","value":3},
            {"op":"bloon","id":"example-red","base":"Red","patch":{"maxHealth":5}},
            {"op":"mode","id":"example-mode","base":"Medium","patch":{"cash":1234}}]})).unwrap()).unwrap();
        let compiled=compile(&original,&[&manifest]).unwrap();
        let mut data:crate::data::GameData=serde_json::from_str(&compiled).unwrap();data.mode="example-mode".into();
        assert_eq!(data.tower_tiers["example-dart"].tiers["000"].attacks[0].weapons[0].projectile.damage,3.0);
        let mut game=crate::game::Game::new(data);assert_eq!(game.cash,1234.0);
        assert!(game.shop.iter().any(|s|s.id=="example-dart"));game.debug_spawn("example-red",1,0.0);
        assert_eq!(game.bloons[0].hp,5);
        let def=game.tower_defs.iter().position(|(id,_)|id=="example-dart").unwrap();assert_eq!(game.tower_model(def),"DartMonkey");
        for _ in 0..10{game.step();}
        let mut cycle=manifest.clone();cycle.content=vec![Edit::Set{path:"/bloons/Red/children".into(),value:json!(["Red"])}];
        assert!(compile(&original,&[&cycle]).unwrap_err().contains("cycle"));
        assert_eq!(serde_json::from_str::<Value>(&original).unwrap()["towers"]["example-dart"],Value::Null);
    }
    /// Real importer output (`official_mods.py import ... --mods <dir>`): every `mod.json` under RRBTD6_REAL_MODS
    /// must compile over the local game.json; each added tower is in the shop and its model plays 120 frames.
    #[test]
    #[ignore="requires locally extracted game data and RRBTD6_REAL_MODS=<dir of imported mods>"]
    fn imported_official_mods_compile_and_their_towers_play(){
        let Ok(dir)=std::env::var("RRBTD6_REAL_MODS") else{return};
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        let original=std::fs::read_to_string(path).unwrap();
        let (mut seen,mut failed)=(0,Vec::new());
        for entry in std::fs::read_dir(dir).unwrap().flatten(){
            let file=entry.path().join("mod.json");
            let Ok(bytes)=std::fs::read(&file) else{continue};
            let run=||->Result<(),String>{
                let manifest=super::super::Manifest::parse(&bytes)?;
                let compiled=compile(&original,&[&manifest]).map_err(|e|format!("{}: {e}",manifest.name))?;
                let data:crate::data::GameData=serde_json::from_str(&compiled).map_err(|e|e.to_string())?;
                let added:Vec<String>=manifest.content.iter().filter_map(|e|if let Edit::Tower{id,..}=e{Some(id.clone())}else{None}).collect();
                let mut game=crate::game::Game::new(data);
                for id in &added{if !game.shop.iter().chain(&game.heroes).any(|s|&s.id==id){return Err(format!("{id} missing from the shop"));}}
                for _ in 0..120{game.step();}
                Ok(())
            };
            seen+=1;
            if let Err(e)=run(){failed.push(format!("{}: {e}",entry.file_name().to_string_lossy()));}
        }
        assert!(seen>0,"no mod.json found");
        assert!(failed.is_empty(),"{} of {seen} imported mods fail:\n{}",failed.len(),failed.join("\n"));
    }
    /// Family copies and other added towers, placed on the track against a bloon wave: each must place; the report
    /// lists the ones that never produced a projectile, a pop or a bloon-health change (support towers don't).
    #[test]
    #[ignore="requires locally extracted game data and RRBTD6_REAL_MODS=<dir of imported mods>"]
    fn imported_official_mods_towers_fire_at_bloons(){
        let Ok(dir)=std::env::var("RRBTD6_REAL_MODS") else{return};
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        let original=std::fs::read_to_string(path).unwrap();
        let (mut towers,mut unplaced,mut silent)=(0,Vec::new(),Vec::new());
        for entry in std::fs::read_dir(dir).unwrap().flatten(){
            let Ok(bytes)=std::fs::read(entry.path().join("mod.json")) else{continue};
            let Ok(manifest)=super::super::Manifest::parse(&bytes) else{continue};
            let added:Vec<String>=manifest.content.iter().filter_map(|e|if let Edit::Tower{id,..}=e{Some(id.clone())}else{None}).collect();
            if added.is_empty(){continue}
            let Ok(compiled)=compile(&original,&[&manifest]) else{continue};
            for id in &added{
                towers+=1;
                if std::env::var("RRBTD6_TRACE").is_ok(){eprintln!("tower {}: {id}",manifest.name);}
                let mut game=crate::game::Game::new(serde_json::from_str(&compiled).unwrap());game.cash=1e9;
                let Some(def)=game.tower_defs.iter().position(|(t,_)|t==id) else{unplaced.push(format!("{}: {id} not in tower_defs",manifest.name));continue};
                let c=game.track.pos(150.0);
                let mut at=None;
                'find:for r in [24.0f32,34.0,44.0,60.0]{for k in 0..24{
                    let a=k as f32/24.0*std::f32::consts::TAU;let p=[c[0]+r*a.cos(),c[1]+r*a.sin()];
                    if game.place(def,p){at=Some(p);break 'find;}}}
                // (Water towers have no water on this map: put them down unchecked, as SimRecorder does.)
                if at.is_none()&&game.place_at(def,c,false){at=Some(c);}
                if at.is_none(){unplaced.push(format!("{}: {id} no valid spot",manifest.name));continue}
                game.debug_spawn("Red",30,300.0);game.debug_spawn("Lead",10,300.0);
                let before:i64=game.bloons.iter().map(|b|b.hp as i64).sum();
                let mut acted=false;
                for _ in 0..1200{
                    game.step();
                    if !game.projectiles.is_empty()||game.popped>0{acted=true;break;}
                }
                let after:i64=game.bloons.iter().map(|b|b.hp as i64).sum();
                if !acted&&after==before{silent.push(format!("{}: {id}",manifest.name));}
            }
        }
        eprintln!("{towers} added towers; {} silent:\n{}",silent.len(),silent.join("\n"));
        assert!(unplaced.is_empty(),"{} towers can't be placed:\n{}",unplaced.len(),unplaced.join("\n"));
    }

}

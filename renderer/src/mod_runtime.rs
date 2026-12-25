//! Opt-in event scripts. Compiled once per match, never loaded from disk during a tick.
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use rhai::{Array, AST, CallFnOptions, Dynamic, Engine, Scope};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use crate::game::Game;

pub(crate) type CallCell=std::cell::RefCell<crate::mod_refs::Call>;
thread_local! {
    static CURRENT_GAME: Cell<Option<*const Game>> = const { Cell::new(None) };
    /// The running Rhai hook's entity work (`mod_refs::Call`).
    static CURRENT_CALL: Cell<Option<*const CallCell>> = const { Cell::new(None) };
}
pub(crate) struct GameScopeGuard(Option<*const Game>,Option<*const CallCell>);
impl GameScopeGuard {
    pub(crate) fn enter(g: &Game, call: &CallCell) -> Self {
        let prev = CURRENT_GAME.with(|c| c.replace(Some(g as *const Game)));
        let call = CURRENT_CALL.with(|c| c.replace(Some(call as *const CallCell)));
        Self(prev,call)
    }
}
impl Drop for GameScopeGuard {
    fn drop(&mut self) {
        CURRENT_GAME.with(|c| c.set(self.0));
        CURRENT_CALL.with(|c| c.set(self.1));
    }
}
/// A Rhai function of api_version 2, with the running hook's game and entity work.
fn with_api<R>(f:impl FnOnce(&crate::mod_refs::Api)->R)->Result<R,Box<rhai::EvalAltResult>>{
    let call=CURRENT_CALL.with(|c|c.get());
    let found=with_game(None,|g|call.map(|call|{
        // Both set by `GameScopeGuard` from references that outlive the hook call.
        let api=crate::mod_refs::Api{g,call:unsafe{&*call}};
        (api.api()>=2).then(||f(&api))
    }));
    found.flatten().ok_or_else(||"This function needs api_version 2".into())
}
fn with_game<R>(default: R, f: impl FnOnce(&Game) -> R) -> R {
    CURRENT_GAME.with(|c| match c.get() {
        Some(ptr) => f(unsafe { &*ptr }),
        None => default,
    })
}

/// Pending work per step; more is dropped, the same way on every co-op player.
const MAX_QUERIES:usize=64;
const MAX_DAMAGE:usize=512;
pub const DAMAGE:u8=1;
pub const FIRE:u8=2;
pub const PLACE:u8=4;
pub const SELL:u8=8;
pub const UPGRADE:u8=16;
/// Versus (api 2): `before_ability`, `before_round_start`.
pub const ABILITY:u8=32;
pub const ROUND:u8=64;
#[derive(Clone,Debug,Default,PartialEq,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub struct Decision {
    pub cancel:bool,pub unsubscribe:bool,pub damage:Option<f64>,pub count:Option<u32>,
    pub speed:Option<f32>,pub pierce:Option<f32>,pub direction:Option<f32>,
    /// `before_leak` (api 2): the lives the leak costs.
    pub lives:Option<f64>,
    /// `before_fire` (api 2, versus): pass over the aimed bloon (the tower takes its next
    /// candidate, its cooldown given back), or aim at this bloon reference instead.
    pub skip:bool,pub target:Option<i64>,
}
impl Decision {
    fn validate(&self,event:&str)->Result<(),String>{
        if self.damage.is_some_and(|v|!v.is_finite()||!(0.0..=1e9).contains(&v))
            ||self.count.is_some_and(|n|!(1..=256).contains(&n))
            ||self.speed.is_some_and(|v|!v.is_finite()||!(0.0..=1e5).contains(&v))
            ||self.pierce.is_some_and(|v|!v.is_finite()||!(0.0..=1e9).contains(&v))
            ||self.direction.is_some_and(|v|!v.is_finite()||v.abs()>1e4)
            ||event!="before_fire"&&(self.count.is_some()||self.speed.is_some()||self.pierce.is_some()||self.direction.is_some())
            ||!matches!(event,"before_fire"|"before_damage")&&self.damage.is_some()
            ||self.lives.is_some_and(|v|!v.is_finite()||!(0.0..=1e9).contains(&v))||event!="before_leak"&&self.lives.is_some()
            ||event!="before_fire"&&(self.skip||self.target.is_some())
            ||event=="on_hit"&&self.cancel{return Err("Invalid interception decision fields".into());}
        Ok(())
    }
}
// JSON preserves integer/float coercion for optional numeric fields in Rhai maps.
fn decode<T:serde::de::DeserializeOwned>(value:&Dynamic)->Result<T,String>{
    let json:Value=rhai::serde::from_dynamic(value).map_err(|e|e.to_string())?;
    if serde_json::to_vec(&json).map_err(|e|e.to_string())?.len()>262144{return Err("Callback output exceeds 256 KiB".into());}
    serde_json::from_value(json).map_err(|e|e.to_string())
}
/// A Rhai callback's commands: its array (as JSON, whose size is checked) through `mod_commands`.
fn rhai_commands(value:&Dynamic)->Result<Vec<Command>,String>{
    let json:Value=rhai::serde::from_dynamic(value).map_err(|e|e.to_string())?;
    if serde_json::to_vec(&json).map_err(|e|e.to_string())?.len()>262144{return Err("Callback output exceeds 256 KiB".into());}
    json.as_array().ok_or("A callback returns an array of commands")?.iter().map(crate::mod_commands::from_json).collect()
}
fn state_size(state:&Dynamic)->Result<(),String>{
    let state:Value=rhai::serde::from_dynamic(state).map_err(|e|e.to_string())?;
    if serde_json::to_vec(&state).map_err(|e|e.to_string())?.len()>65536{return Err("Script state exceeds 64 KiB".into());}Ok(())
}

/// Tests: an event's data reads exactly as its Rhai JSON does through the JSON readers (every
/// `num` id, every text field, `is_name`), so the two forms each site builds can't drift apart.
#[cfg(test)]
fn check_event(g:&Game,event:&str,data:&EventData){
    use crate::mod_wasm::View;
    let Some(json)=&data.json else{return};
    let call:CallCell=std::cell::RefCell::new(crate::mod_refs::Call::new("check".into(),2));
    let d=Decision::default();
    let a=GameView{g,event:Payload::Event(std::borrow::Cow::Borrowed(data)),decision:&d,call:&call};
    let b=GameView{g,event:Payload::Json(std::borrow::Cow::Borrowed(json)),decision:&d,call:&call};
    for f in 0..256{assert_eq!(a.num(f).to_bits(),b.num(f).to_bits(),"{event}: field {f} ({:?}) data {} json {} ({json})",crate::mod_schema::info(f).map(|i|i.name),a.num(f),b.num(f));}
    for f in crate::mod_schema::TEXT{assert_eq!(a.text(f.id),b.text(f.id),"{event}: {} ({json})",f.name);}
    if let Some(n)=b.text(crate::mod_events::ev::BLOON){assert_eq!(a.is_name(&n),b.is_name(&n),"{event}: is_name");}
}
fn context(g:&Game,event:&Value)->Dynamic{
    #[derive(Serialize)]
    struct Context<'a>{cash:f64,lives:f64,round:usize,tick:u64,popped:u64,tower_count:usize,bloon_count:usize,sandbox:bool,player:i64,event:&'a Value}
    rhai::serde::to_dynamic(Context{cash:g.cash,lives:g.lives,round:g.round,tick:g.sim_elapsed,popped:g.popped,
        tower_count:g.towers.len(),bloon_count:g.bloons.len(),sandbox:g.sandbox,player:g.mod_player(),event}).unwrap()
}

pub fn interval()->u32 {60}
fn one()->u32{1}
fn is_one(v:&u32)->bool{*v==1}

/// Each Wasm script's own fuel per simulation step, so one can't starve another, and a reserve
/// only `on_tick` and timers may draw on once hits have used the rest.
const WASM_STEP_FUEL:u64=20_000_000;
const WASM_TICK_RESERVE:u64=2_000_000;
/// A Rhai call's operation limit, and what one Rhai script may use in a step across its calls
/// (each script its own: one heavy mod can't use up another's).
const RHAI_CALL_OPS:u64=30_000;
const RHAI_STEP_OPS:u64=100_000;
#[derive(Clone,Copy,Default)]
struct Fuel{used:u64,reserve_used:u64,
    /// The Rhai operations this script used this step (`RHAI_STEP_OPS`).
    rhai:u64}
impl Fuel{
    /// The pool a call to `event` draws on, if it can still give a call its full limit. A call
    /// never starts with less: running out halfway would leave the script's state half-updated.
    fn pool(&mut self,event:&str)->Option<&mut u64>{
        let call=crate::mod_wasm::CALL_FUEL;
        if self.used+call<=WASM_STEP_FUEL{return Some(&mut self.used);}
        (matches!(event,"on_tick"|"on_timer")&&self.reserve_used+call<=WASM_TICK_RESERVE).then_some(&mut self.reserve_used)
    }
}
/// None: this step's fuel is spent, so the call is skipped (the script stays enabled). An error
/// is the script's own, such as passing the per-call limit.
fn wasm_call(module:&mut crate::mod_wasm::Script,event:&str,view:&dyn crate::mod_wasm::View,fuel:&mut Fuel)->Option<Result<crate::mod_wasm::Output,String>>{
    let used=fuel.pool(event)?;
    let mut spent=0;
    let result=guarded(&mut 0,None,||{let (r,s)=module.call(event,view,crate::mod_wasm::CALL_FUEL);spent=s;r});
    // (A call that crashed the host is charged its whole limit.)
    *used+=if result.is_err()&&spent==0{crate::mod_wasm::CALL_FUEL}else{spent};
    Some(result)
}
/// One script call, run on its own Rhai budget (`ops`: the engine's counter, loaded with this
/// script's `used` before and read back after) and kept from taking the game down with it: a
/// panic in the game's own code while serving the mod (a bug the mod's input found) stops the
/// script with that message instead of the match. Every player's game panics at the same point,
/// so co-op stays in step.
fn guarded<T>(used:&mut u64,ops:Option<&std::sync::atomic::AtomicU64>,run:impl FnOnce()->Result<T,String>)->Result<T,String>{
    use std::sync::atomic::Ordering::Relaxed;
    if let Some(o)=ops{o.store(*used,Relaxed);}
    let outer=GUARDED.with(|g|g.replace(true));
    let out=std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    GUARDED.with(|g|g.set(outer));
    let out=out.unwrap_or_else(|panic|{
        let why=panic.downcast_ref::<&str>().map(|s|s.to_string()).or_else(||panic.downcast_ref::<String>().cloned()).unwrap_or_default();
        Err(format!("The game failed while running it ({}); please report this",why.lines().next().unwrap_or("no message")))
    });
    if let Some(o)=ops{*used=o.load(Relaxed);}
    out
}
thread_local!{static GUARDED:Cell<bool>=const{Cell::new(false)};}
/// A mod's call is running on this thread, inside `guarded`: a panic now stops that mod, not the
/// game (the panic hook logs it but shows no crash dialog).
pub fn in_guarded_call()->bool{GUARDED.with(Cell::get)}

// Tests: build Rhai's JSON for every event, for `check_event`. The benchmark turns it off on
// its own thread (thread-local: other tests running at the same time keep it).
#[cfg(test)]
thread_local! { pub static ALWAYS_JSON: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }
#[cfg(test)]
fn always_json() -> bool { ALWAYS_JSON.with(|c| c.get()) }
#[cfg(not(test))]
fn always_json() -> bool { false }
/// An event as the engine gives it: its numbers and text by field id (`mod_schema`; Wasm reads
/// them with `num` / `event_text`), and, only when a Rhai script listens (`rhai_listens`), the
/// JSON Rhai's `ctx.event` gets: a compatibility layer, built where the event happens.
#[derive(Clone, Debug, Default)]
pub struct EventData { pub nums: Vec<(u32, f64)>, pub texts: Vec<(u32, String)>, pub json: Option<Value>, pub bytes: Option<Vec<u8>> }
impl EventData {
    pub fn new() -> Self { Self::default() }
    pub fn n(mut self, id: u32, v: f64) -> Self { self.nums.push((id, v)); self }
    pub fn nums(mut self, v: &[(u32, f64)]) -> Self { self.nums.extend_from_slice(v); self }
    pub fn t(mut self, id: u32, v: &str) -> Self { self.texts.push((id, v.to_owned())); self }
    /// `on_message`'s bytes (`View::message`).
    pub fn bytes(mut self, v: Vec<u8>) -> Self { self.bytes = Some(v); self }
    /// Rhai's view, built only if a Rhai script listens (always in tests: `check_event` compares).
    pub fn rhai(mut self, listens: bool, json: impl FnOnce() -> Value) -> Self {
        if listens || always_json() { self.json = Some(json()); }
        self
    }
    pub fn num(&self, id: u32) -> Option<f64> { self.nums.iter().find(|n| n.0 == id).map(|n| n.1) }
    pub fn text(&self, id: u32) -> Option<&str> { self.texts.iter().find(|n| n.0 == id).map(|n| n.1.as_str()) }
}
/// What a hook is about. The per-hit ones stay unconverted until a script needs them.
pub enum Payload<'a> {
    Damage {bloon:usize,damage:i32},
    /// `on_hit` (api 2): the hit being dealt is `Game::mod_hit`.
    Hit {bloon:usize,damage:i32,status_only:bool},
    /// `before_leak` (api 2).
    Leak {bloon:usize,lives:f64},
    /// (`target`: the bloon id it is aimed at, 0 for none.)
    Fire {owner:u64,position:[f32;2],direction:f32,count:u32,damage:f32,speed:f32,pierce:f32,tiers:[u8;3],target:u64},
    Json(std::borrow::Cow<'a,Value>),
    Event(std::borrow::Cow<'a,EventData>),
}
impl Payload<'_> {
    pub fn json(v:Value)->Payload<'static>{Payload::Json(std::borrow::Cow::Owned(v))}
    fn borrow(&self)->Payload<'_>{
        match *self{
            Payload::Damage{bloon,damage}=>Payload::Damage{bloon,damage},
            Payload::Hit{bloon,damage,status_only}=>Payload::Hit{bloon,damage,status_only},
            Payload::Leak{bloon,lives}=>Payload::Leak{bloon,lives},
            Payload::Fire{owner,position,direction,count,damage,speed,pierce,tiers,target}=>Payload::Fire{owner,position,direction,count,damage,speed,pierce,tiers,target},
            Payload::Json(ref v)=>Payload::Json(std::borrow::Cow::Borrowed(v)),
            Payload::Event(ref v)=>Payload::Event(std::borrow::Cow::Borrowed(v)),
        }
    }
    /// The hook's bloon.
    fn bloon(&self)->Option<usize>{
        match *self{Payload::Damage{bloon,..}|Payload::Hit{bloon,..}|Payload::Leak{bloon,..}=>Some(bloon),_=>None}
    }
    /// `api` 2 also gets the hit's source.
    fn to_value(&self,g:&Game,api:u32)->Value{
        match self{
            Payload::Damage{bloon,damage}=>{
                let mut v=json!({"bloon":crate::mod_entities::bloon(g,*bloon),"damage":damage});
                // (Only api 2's `damage` sets a tag.)
                if let Some(tag)=&g.mod_damage_tag{v["tag"]=json!(tag);}
                if api>=2{v["source"]=crate::mod_events::source_json(g,&g.mod_hit);}
                v
            },
            Payload::Hit{bloon,damage,status_only}=>{
                let mut v=json!({"ref":crate::mod_refs::make(crate::mod_refs::BLOON,g.bloons[*bloon].id),"bloon":crate::mod_entities::bloon(g,*bloon),
                    "damage":damage,"status_only":status_only,"source":crate::mod_events::source_json(g,&g.mod_hit)});
                if let Some(tag)=&g.mod_damage_tag{v["tag"]=json!(tag);}
                v
            },
            Payload::Leak{bloon,lives}=>json!({"ref":crate::mod_refs::make(crate::mod_refs::BLOON,g.bloons[*bloon].id),
                "bloon":crate::mod_entities::bloon(g,*bloon),"lives":lives,"path":g.bloons[*bloon].path}),
            Payload::Fire{owner,position,direction,count,damage,speed,pierce,tiers,target}=>{
                let aimed=(*target!=0).then(||g.mod_bloon_index(*target)).flatten();
                json!({"owner":owner,"position":position,"direction":direction,"count":count,"damage":damage,"speed":speed,"pierce":pierce,"tiers":tiers,
                    "player":g.mod_tower_player(*owner),"target":aimed.map(|_|crate::mod_refs::make(crate::mod_refs::BLOON,*target)),
                    "path":aimed.map_or(-1,|i|g.bloons[i].path as i32)})
            },
            Payload::Json(v)=>v.as_ref().clone(),
            Payload::Event(v)=>v.json.clone().unwrap_or_default(),
        }
    }
    /// The JSON form, with what earlier scripts overrode.
    fn value_with(&self,g:&Game,d:&Decision,api:u32)->Value{
        let mut v=self.to_value(g,api);
        if let Some(x)=d.lives{v["lives"]=json!(x);}
        if let Some(x)=d.damage{v["damage"]=json!(x);}
        if let Some(x)=d.count{v["count"]=json!(x);}
        if let Some(x)=d.speed{v["speed"]=json!(x);}
        if let Some(x)=d.pierce{v["pierce"]=json!(x);}
        if let Some(x)=d.direction{v["direction"]=json!(x);}
        if let Some(x)=d.target{v["target"]=json!(x);}
        v
    }
}
/// api_version 2: the id of a `num` / entity field by name (`mod_schema`).
pub fn field_id(name:&str)->Option<u32>{crate::mod_schema::field_id(name)}
struct GameView<'a>{g:&'a Game,event:Payload<'a>,decision:&'a Decision,call:&'a CallCell}
impl crate::mod_wasm::View for GameView<'_>{
    fn api(&self)->Option<crate::mod_refs::Api<'_>>{
        let api=crate::mod_refs::Api{g:self.g,call:self.call};
        (api.api()>=2).then_some(api)
    }
    fn num(&self,field:u32)->f64{
        let (g,d)=(self.g,self.decision);
        // api 2's fields (api 1 reads 0, as before).
        if field>=crate::mod_refs::EVENT_REF{
            use crate::mod_events as e;
            if self.call.borrow().api<2{return 0.0;}
            match (field,&self.event){
                // (Versus, sec. 4.1: `ctx.player`, the hook's path and the source's player.)
                (190,_)=>return g.mod_player() as f64,
                // (An event's data: absent, the defaults the JSON forms read.)
                (_,Payload::Event(ev))=>return ev.num(field).unwrap_or(if matches!(field,172|188|189){-1.0}else{0.0}),
                // (A row reading the payload: `mod_schema` paths.)
                (_,Payload::Json(v)) if crate::mod_schema::info(field).is_some_and(|f|!f.paths.is_empty()&&f.scope!=crate::mod_schema::Scope::Text)=>{
                    let paths=crate::mod_schema::info(field).map_or(&[][..],|f|f.paths);
                    return paths.iter().find_map(|p|v.pointer(p)).and_then(|x|x.as_f64().or_else(||x.as_bool().map(|b|b as u8 as f64))).unwrap_or(0.0);
                },
                (160..=167|188,Payload::Damage{..}|Payload::Hit{..})=>return e::source_field(g,&g.mod_hit,field),
                (160..=167|188,Payload::Json(v))=>return e::source_field_json(v,field),
                (170,&Payload::Hit{status_only,..})=>return status_only as u8 as f64,
                (171,&Payload::Leak{lives,..})=>return d.lives.unwrap_or(lives),
                (172,Payload::Json(v))=>return e::reason_code(v),
                (173,&Payload::Fire{owner,..})=>return g.mod_tower_player(owner) as f64,
                (100|189,&Payload::Fire{target,..})=>{
                    let r=d.target.and_then(crate::mod_refs::split).filter(|k|k.0==crate::mod_refs::BLOON).map_or(target,|k|k.1);
                    let i=(r!=0).then(||g.mod_bloon_index(r)).flatten();
                    return match (field,i){(100,Some(_))=>crate::mod_refs::make(crate::mod_refs::BLOON,r) as f64,(189,Some(i))=>g.bloons[i].path as f64,(100,None)=>0.0,_=>-1.0};
                },
                (189,&Payload::Leak{bloon,..}|&Payload::Damage{bloon,..}|&Payload::Hit{bloon,..})=>return g.bloons[bloon].path as f64,
                (189,Payload::Json(v))=>return v["path"].as_f64().unwrap_or(-1.0),
                (173..=187,Payload::Json(v))=>return crate::mod_input::field(v,field),
                (160..=189,_)=>return if matches!(field,188|189){-1.0}else{0.0},
                _=>{},
            }
            return match (self.event.bloon(),&self.event){
                (Some(bloon),_)=>if field==crate::mod_refs::EVENT_REF{crate::mod_refs::make(crate::mod_refs::BLOON,g.bloons[bloon].id) as f64}
                    else{crate::mod_schema::bloon::get(g,bloon,field).unwrap_or(0.0)},
                (None,Payload::Json(v)) if field==crate::mod_refs::EVENT_REF=>v["ref"].as_f64().unwrap_or(0.0),
                _=>0.0,
            };
        }
        match field{
            0=>g.cash,1=>g.lives,2=>g.round as f64,3=>g.sim_elapsed as f64,4=>g.popped as f64,
            5=>g.towers.len() as f64,6=>g.bloons.len() as f64,7=>g.sandbox as u8 as f64,
            10..=17=>{
                let Some(bloon)=self.event.bloon() else{return 0.0};
                crate::mod_schema::bloon::get(g,bloon,field).unwrap_or(0.0)
            },
            // An earlier script's override wins; a Rhai script before this one has made it JSON.
            20..=27=>{
                let (key,over)=match field{20=>("damage",d.damage),21=>("owner",None),22|23=>("position",None),
                    24=>("direction",d.direction.map(f64::from)),25=>("count",d.count.map(f64::from)),
                    26=>("speed",d.speed.map(f64::from)),_=>("pierce",d.pierce.map(f64::from))};
                if let Some(v)=over{return v;}
                match &self.event{
                    Payload::Damage{damage,..}|Payload::Hit{damage,..}=>if field==20{*damage as f64}else{0.0},
                    Payload::Leak{..}=>0.0,
                    Payload::Event(ev)=>ev.num(field).unwrap_or(0.0),
                    &Payload::Fire{owner,position,direction,count,damage,speed,pierce,..}=>match field{
                        20=>damage as f64,21=>owner as f64,22=>position[0] as f64,23=>position[1] as f64,
                        24=>direction as f64,25=>count as f64,26=>speed as f64,_=>pierce as f64},
                    Payload::Json(j)=>{
                        let v=&j[key];
                        // (Bloon events carry `x` / `y`, not `position`.)
                        if matches!(field,22|23){v[(field-22) as usize].as_f64().or_else(||j[if field==22{"x"}else{"y"}].as_f64()).unwrap_or(0.0)}else{v.as_f64().unwrap_or(0.0)}
                    },
                }
            },
            _=>0.0,
        }
    }
    fn is_name(&self,name:&str)->bool{
        if let Some(bloon)=self.event.bloon(){return self.g.mod_bloon_name(self.g.bloons[bloon].kind)==name;}
        match &self.event{
            Payload::Json(v)=>v["bloon"]["bloon"]==name||v["bloon"]==name,
            Payload::Event(ev)=>ev.text(crate::mod_events::ev::BLOON)==Some(name),
            _=>false,
        }
    }
    fn has_tag(&self,tag:&str)->bool{
        match (self.event.bloon(),&self.event){
            (Some(bloon),_)=>{
                let b=&self.g.bloons[bloon];
                self.g.defs[b.kind].tags.iter().any(|t|t==tag)
                    ||b.mod_tags.as_deref().into_iter().flatten().any(|(t,exp,_)|t==tag&&*exp>self.g.sim_elapsed)
            },
            (None,Payload::Json(v))=>["tags","mod_tags"].iter().any(|k|v["bloon"][k].as_array().is_some_and(|a|a.iter().any(|t|t==tag))),
            _=>false,
        }
    }
    fn message(&self)->Option<Vec<u8>>{
        match &self.event{Payload::Event(ev)=>ev.bytes.clone(),_=>None}
    }
    fn text(&self,field:u32)->Option<String>{
        if self.call.borrow().api<2{return None;}
        let f=crate::mod_schema::info(field).filter(|f|f.scope==crate::mod_schema::Scope::Text)?;
        if let (Some(bloon),"event.bloon")=(self.event.bloon(),f.name){return Some(self.g.mod_bloon_name(self.g.bloons[bloon].kind).to_owned());}
        if let Payload::Event(ev)=&self.event{return ev.text(field).map(str::to_owned);}
        let Payload::Json(v)=&self.event else{return None};
        f.paths.iter().find_map(|p|v.pointer(p).and_then(Value::as_str)).map(str::to_owned)
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id:String,
    #[serde(default)] pub source:String,
    /// A compiled module instead of `source`: its file in the mod's folder
    /// (assets/<dir>/<name>.wasm, so co-op sends it like art) and that file's SHA-256.
    #[serde(default,skip_serializing_if="String::is_empty")] pub module:String,
    #[serde(default,skip_serializing_if="String::is_empty")] pub digest:String,
    /// The module's bytes, read when the game loads (`load_modules`).
    #[serde(skip)] pub bytes:std::sync::Arc<Vec<u8>>,
    /// The mod's `api_version`, left out for 1.
    #[serde(default="one",skip_serializing_if="is_one")] pub api:u32,
    #[serde(default="interval")] pub tick_interval:u32,
    /// SPIKE (`docs/dev/research/mod-presentation-layer.md`): the script's presentation module,
    /// a separate Wasm file run on each player's machine every rendered frame (`mod_present`).
    #[serde(default,skip_serializing_if="Present::is_none")] pub present:Present,
}
/// A presentation module: its file (assets/<dir>/<name>.wasm, or Rhai source <name>.rhai; sent in co-op like the module),
/// its SHA-256, and its bytes (`load_modules`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Present {
    pub module:String, pub digest:String,
    #[serde(skip)] pub bytes:std::sync::Arc<Vec<u8>>,
}
impl Present {
    pub fn is_none(&self)->bool{self.module.is_empty()}
}
/// A running hook's `print` / `debug` line, said for its mod.
fn said(text:&str){
    // SAFETY: as `with_api`: set by `GameScopeGuard::enter` from a reference that outlives the call.
    if let Some(call)=CURRENT_CALL.with(|c|c.get()){crate::mod_log::line(&unsafe{&*call}.borrow().owner,text);}
}
/// A Rhai error said plainly for the mod's author (the toast and `stopped`).
fn rhai_error(err:Box<rhai::EvalAltResult>)->String{
    use rhai::EvalAltResult as E;
    let at=err.position();
    let text=match *err{
        E::ErrorTerminated(why,_)=>why.into_immutable_string().map(|s|s.to_string()).unwrap_or_else(|_|"Stopped".into()),
        E::ErrorTooManyOperations(_)=>format!("Ran too long: over {RHAI_CALL_OPS} operations in one call (an endless loop?)"),
        E::ErrorStackOverflow(_)=>"Called itself too deeply (functions nest at most 16 calls)".into(),
        E::ErrorDataTooLarge(what,_)=>format!("{what} too large (strings are at most {MAX_DATA} bytes, arrays and maps {MAX_DATA} items with the ones inside them)"),
        err=>return err.to_string(),
    };
    if at.is_none(){text}else{format!("{text} ({at})")}
}
/// Rhai's largest string, array and map (an array's or map's count includes the ones inside it).
const MAX_DATA:usize=8192;
fn engine()->Engine {
    let mut e=Engine::new();
    e.set_module_resolver(rhai::module_resolvers::StaticModuleResolver::new());
    e.set_max_operations(RHAI_CALL_OPS).set_max_call_levels(16).set_max_expr_depths(32,32)
        .set_max_string_size(MAX_DATA).set_max_array_size(MAX_DATA).set_max_map_size(MAX_DATA);
    e.disable_symbol("eval");
    // `print` / `debug`: lines for the mod's author (`mod_log`); nothing reads them back.
    e.on_print(said);e.on_debug(|t,_,_|said(t));
    deterministic_math(&mut e);
    // (Tests: a bug in the game's own code that a mod's call runs into.)
    #[cfg(test)] e.register_fn("test_host_panic",||->i64{panic!("test host bug, guarded: {}",in_guarded_call())});
    scoped_helpers(&mut e);
    entity_functions(&mut e);
    e
}
type RhaiResult<T>=Result<T,Box<rhai::EvalAltResult>>;
/// api_version 2's entity calls (`mod_refs::Api`); an api 1 script calling one fails, as it did
/// when they didn't exist.
fn entity_functions(e:&mut Engine){
    use crate::mod_refs as r;
    let field=|name:&str|field_id(name).unwrap_or(u32::MAX);
    entity_reads(e);
    e.register_fn("set",move|x:i64,name:&str,v:f64|->RhaiResult<i64>{with_api(|a|a.set(x,field(name),v,0) as i64)});
    e.register_fn("set",move|x:i64,name:&str,v:i64|->RhaiResult<i64>{with_api(|a|a.set(x,field(name),v as f64,0) as i64)});
    e.register_fn("set",move|x:i64,name:&str,v:f64,layer:i64|->RhaiResult<i64>{with_api(|a|if layer<0{r::INVALID as i64}else{a.set(x,field(name),v,layer as u64) as i64})});
    e.register_fn("set",move|x:i64,name:&str,v:i64,layer:i64|->RhaiResult<i64>{with_api(|a|if layer<0{r::INVALID as i64}else{a.set(x,field(name),v as f64,layer as u64) as i64})});
    e.register_fn("set_data",|x:i64,b:rhai::Blob|->RhaiResult<i64>{with_api(|a|a.set_data(x,&b) as i64)});
    e.register_fn("timer",|x:i64,name:&str,ticks:i64|->RhaiResult<i64>{with_api(|a|a.timer(x,name,ticks) as i64)});
    e.register_fn("damage",|x:i64,amount:i64,tag:&str,credit:i64|->RhaiResult<i64>{with_api(|a|a.damage(x,amount,tag,credit,0) as i64)});
    e.register_fn("damage",|x:i64,amount:i64,tag:&str,credit:i64,layer:i64|->RhaiResult<i64>{
        with_api(|a|if layer<0{r::INVALID as i64}else{a.damage(x,amount,tag,credit,layer as u64) as i64})});
    // Statuses (stage D): `apply(ref, id, stacks)` takes the declared duration and no source.
    let num=|v:&Dynamic|v.as_float().ok().or_else(||v.as_int().ok().map(|i|i as f64)).unwrap_or(f64::NAN);
    // Projectiles (`mod_spawn`): a template at (x, y), facing `dir` radians, credited to a tower
    // reference or no one (0); the projectile's reference, 0 if refused.
    e.register_fn("spawn_projectile",move|name:&str,x:Dynamic,y:Dynamic,dir:Dynamic|->RhaiResult<i64>{
        let (x,y,dir)=(num(&x),num(&y),num(&dir));with_api(|a|a.spawn_projectile(name,x,y,dir,0))});
    e.register_fn("spawn_projectile",move|name:&str,x:Dynamic,y:Dynamic,dir:Dynamic,owner:i64|->RhaiResult<i64>{
        let (x,y,dir)=(num(&x),num(&y),num(&dir));with_api(|a|a.spawn_projectile(name,x,y,dir,owner))});
    e.register_fn("apply",|x:i64,id:&str,stacks:i64|->RhaiResult<i64>{with_api(|a|a.apply(x,id,stacks,0.0,0) as i64)});
    e.register_fn("apply",move|x:i64,id:&str,stacks:i64,secs:Dynamic,source:i64|->RhaiResult<i64>{let secs=num(&secs);with_api(|a|a.apply(x,id,stacks,secs,source) as i64)});
    e.register_fn("remove",|x:i64,id:&str|->RhaiResult<i64>{with_api(|a|a.remove(x,id) as i64)});
}
/// The Rhai calls that only read (and `show` / `hide` / `float_text`, which are looks): the sim engine has them
/// (`entity_functions`) and so does a Rhai presentation module (`mod_present`). api_version 2.
pub(crate) fn entity_reads(e:&mut Engine){
    use crate::mod_refs as r;
    let field=|name:&str|field_id(name).unwrap_or(u32::MAX);
    e.register_fn("bloon_ref",|id:i64|r::make(r::BLOON,id as u64));
    e.register_fn("tower_ref",|id:i64|r::make(r::TOWER,id as u64));
    e.register_fn("projectile_ref",|id:i64|r::make(r::PROJECTILE,id as u64));
    e.register_fn("ref_id",|x:i64|r::split(x).map_or(0,|(_,id)|id as i64));
    e.register_fn("ref_kind",|x:i64|match r::split(x){Some((r::BLOON,_))=>"bloon",Some((r::TOWER,_))=>"tower",Some(_)=>"projectile",None=>""}.to_owned());
    e.register_fn("get",move|x:i64,name:&str|->RhaiResult<Dynamic>{with_api(|a|a.get(x,field(name)).map_or(Dynamic::UNIT,Dynamic::from_float))});
    e.register_fn("data",|x:i64|->RhaiResult<Dynamic>{with_api(|a|a.data(x).map_or(Dynamic::UNIT,Dynamic::from_blob))});
    e.register_fn("status",|x:i64,id:&str|->RhaiResult<Dynamic>{with_api(|a|a.status(x,id).map_or(Dynamic::UNIT,|(stacks,time,source)|{
        let mut m=rhai::Map::new();
        m.insert("stacks".into(),(stacks as i64).into());m.insert("time".into(),time.into());m.insert("source".into(),source.into());
        m.into()
    }))});
    // Visuals (stage E): presentation only.
    e.register_fn("show",|x:i64,look:rhai::Map|->RhaiResult<i64>{
        let spec:Value=rhai::serde::from_dynamic(&look.into()).unwrap_or(Value::Null);
        with_api(|a|a.show_json(x,&spec) as i64)
    });
    e.register_fn("hide",|x:i64|->RhaiResult<i64>{with_api(|a|a.hide(x) as i64)});
    // The presentation layer, sim to presentation: a blob the presentation module reads (`published()`) and
    // messages it receives after the step (`recv()`); a script without a presentation module just drops them.
    e.register_fn("publish",|b:rhai::Blob|->RhaiResult<i64>{with_api(|a|a.publish(&b) as i64)});
    e.register_fn("to_present",|b:rhai::Blob|->RhaiResult<i64>{with_api(|a|a.to_present(&b) as i64)});
    e.register_fn("float_text",|x:i64,text:&str,color:&str|->RhaiResult<i64>{
        with_api(|a|crate::mod_visual::color(color).map_or(r::INVALID,|c|a.float_text(x,text,c)) as i64)
    });
    // (No shader data calls: a script's shader data is written by its presentation module, `mod_present`.)
    e.register_fn("query",|spec:rhai::Map|->RhaiResult<Dynamic>{
        let spec:Value=rhai::serde::from_dynamic(&spec.into()).unwrap_or(Value::Null);
        with_api(|a|a.query(&spec).map_or(Dynamic::UNIT,|refs|refs.into_iter().map(Dynamic::from_int).collect::<Array>().into()))
    });
}
/// Scripts run in co-op lockstep, so their float maths gives the same bits on every platform:
/// rhai's own sin, exp, `**`... call the platform's libm (Apple's, glibc's and Windows' differ in
/// the last bit now and then); these are the pure-Rust `libm` crate's, the same code everywhere.
/// (sqrt, floor, round, abs, min / max and `**` with an integer power are exact or the same code
/// on every platform already.) The fast operator path is off so `**` can be replaced.
fn deterministic_math(e:&mut Engine){
    e.set_fast_operators(false);
    for (name,f) in [("sin",libm::sin as fn(f64)->f64),("cos",libm::cos),("tan",libm::tan),("asin",libm::asin),("acos",libm::acos),
        ("atan",libm::atan),("sinh",libm::sinh),("cosh",libm::cosh),("tanh",libm::tanh),("asinh",libm::asinh),("acosh",libm::acosh),
        ("atanh",libm::atanh),("exp",libm::exp),("ln",libm::log),("log",libm::log10)]{
        e.register_fn(name,f);
    }
    e.register_fn("atan",|x:f64,y:f64|libm::atan2(x,y));
    e.register_fn("hypot",|x:f64,y:f64|libm::hypot(x,y));
    e.register_fn("log",|x:f64,base:f64|libm::log(x)/libm::log(base));
    e.register_fn("**",|x:f64,y:f64|libm::pow(x,y));
    e.register_fn("**=",|x:&mut f64,y:f64|{*x=libm::pow(*x,y);});
}
fn to_dyn<T:Serialize>(v:&T)->Dynamic{
    rhai::serde::to_dynamic(v).unwrap_or(Dynamic::UNIT)
}
/// The read helpers scripts call, by name.
fn helper(g:&Game,name:&str,args:&[Value])->Value{
    let int=|i:usize|args.get(i).and_then(Value::as_i64);
    let num=|i:usize|args.get(i).and_then(Value::as_f64).filter(|v|v.is_finite());
    let page=|len:usize|->Option<std::ops::Range<usize>>{
        let (offset,limit)=(int(0)?,int(1)?);
        if offset<0||limit<=0{return None;}
        let start=(offset as usize).min(len);
        Some(start..start.saturating_add((limit as usize).min(256)).min(len))
    };
    let found=||->Option<Value>{Some(match name{
        "track_count"=>json!(g.tracks.len()),
        // (Versus, sec. 4.2-4.3: the filled slots, and a player's cash; null for a slot not in the
        // match. The acting player's is `g.cash`, which their wallet catches up with afterwards.)
        "players"=>json!(g.mod_players()),
        "player_count"=>json!(g.mod_players().len()),
        "cash_of"=>json!(g.mod_cash_of(u8::try_from(int(0)?).ok()?)?),
        "ability"=>{
            let [cooldown_left,cooldown,ready,uses]=g.mod_ability(u64::try_from(int(0)?).ok()?,usize::try_from(int(1)?).ok()?)?;
            json!({"cooldown_left":cooldown_left,"cooldown":cooldown,"ready":ready!=0.0,"uses":uses})
        },
        "fusion_preview"=>g.mod_fusion_preview(u64::try_from(int(0)?).ok()?,u64::try_from(int(1)?).ok()?),
        "fusion_of"=>g.mod_fusion_of(u64::try_from(int(0)?).ok()?)?,
        "next_upgrade"=>json!(g.mod_next_upgrade(u64::try_from(int(0)?).ok()?,usize::try_from(int(1)?).ok()?)?),
        "hero_level_xp"=>json!(g.mod_hero_level_xp(u64::try_from(int(0)?).ok()?,u8::try_from(int(1)?).ok()?)?),
        "track_info"=>{
            let path=usize::try_from(int(0)?).ok()?;
            let (len,spawn,leak)=g.mod_track_info(path)?;
            json!({"path":path,"length":len,"spawn_dist":spawn,"leak_dist":leak})
        },
        "point_at"=>{
            let (pos,heading)=g.mod_track_point_at(usize::try_from(int(0)?).ok()?,num(1)? as f32)?;
            json!({"x":pos[0],"y":pos[1],"heading":heading})
        },
        "closest_point"=>{
            let (path,distance,pos,heading,dist_to_track)=g.mod_closest_track_point([num(0)? as f32,num(1)? as f32])?;
            json!({"path":path,"distance":distance,"x":pos[0],"y":pos[1],"heading":heading,"dist_to_track":dist_to_track})
        },
        "query_bloons_near"=>{
            let (x,y,radius,limit)=(num(0),num(1),num(2),int(3));
            let (Some(x),Some(y),Some(radius),Some(limit))=(x,y,radius,limit) else{return Some(json!([]))};
            if radius<0.0||limit<=0{return Some(json!([]));}
            let r2=(radius as f32)*(radius as f32);
            let (cx,cy)=(x as f32,y as f32);
            g.bloons.iter().enumerate().filter(|(_,b)|{let dx=b.pos[0]-cx;let dy=b.pos[1]-cy;dx*dx+dy*dy<=r2})
                .take((limit as usize).min(256)).map(|(i,_)|crate::mod_entities::bloon(g,i)).collect()
        },
        "query_bloons"=>page(g.bloons.len()).into_iter().flatten().map(|i|crate::mod_entities::bloon(g,i)).collect(),
        "query_towers"=>page(g.towers.len()).into_iter().flatten().map(|i|crate::mod_entities::tower(g,i)).collect(),
        "query_tower"=>{
            let id=u64::try_from(int(0)?).ok()?;
            crate::mod_entities::tower(g,g.towers.iter().position(|t|t.id==id)?)
        },
        "has_mod_tag"=>{
            let (id,tag)=(int(0)?,args.get(1)?.as_str()?);
            json!(id>0&&g.bloons.iter().find(|b|b.id==id as u64).is_some_and(|b|
                b.mod_tags.as_deref().into_iter().flatten().any(|(t,exp,_)|t==tag&&*exp>g.sim_elapsed)))
        },
        _=>return None,
    })};
    found().unwrap_or(Value::Null)
}
pub(crate) fn scoped_helpers(e:&mut Engine){
    fn run(name:&str,args:&[Value])->Dynamic{with_game(Dynamic::UNIT,|g|to_dyn(&helper(g,name,args)))}
    fn list(name:&str,args:&[Value])->Array{run(name,args).try_cast::<Array>().unwrap_or_default()}
    e.register_fn("track_count",||->i64{with_game(0,|g|g.tracks.len() as i64)});
    e.register_fn("players",||list("players",&[]));
    e.register_fn("player_count",||->i64{with_game(0,|g|g.mod_players().len() as i64)});
    e.register_fn("cash_of",|slot:i64|run("cash_of",&[json!(slot)]));
    e.register_fn("track_info",|path:i64|run("track_info",&[json!(path)]));
    e.register_fn("ability",|tower:i64,index:i64|run("ability",&[json!(tower),json!(index)]));
    e.register_fn("next_upgrade",|tower:i64,path:i64|run("next_upgrade",&[json!(tower),json!(path)]));
    e.register_fn("fusion_preview",|base:i64,absorb:i64|run("fusion_preview",&[json!(base),json!(absorb)]));
    e.register_fn("fusion_of",|tower:i64|run("fusion_of",&[json!(tower)]));
    e.register_fn("hero_level_xp",|tower:i64,level:i64|run("hero_level_xp",&[json!(tower),json!(level)]));
    e.register_fn("point_at",|path:i64,distance:f64|run("point_at",&[json!(path),json!(distance)]));
    e.register_fn("closest_point",|x:f64,y:f64|run("closest_point",&[json!(x),json!(y)]));
    e.register_fn("query_bloons_near",|x:f64,y:f64,radius:f64,limit:i64|list("query_bloons_near",&[json!(x),json!(y),json!(radius),json!(limit)]));
    e.register_fn("query_bloons",|offset:i64,limit:i64|list("query_bloons",&[json!(offset),json!(limit)]));
    e.register_fn("query_towers",|offset:i64,limit:i64|list("query_towers",&[json!(offset),json!(limit)]));
    e.register_fn("query_tower",|id:i64|run("query_tower",&[json!(id)]));
    e.register_fn("has_mod_tag",|bloon_id:i64,tag:&str|->bool{run("has_mod_tag",&[json!(bloon_id),json!(tag)]).as_bool().unwrap_or(false)});
}
impl Definition {
    pub fn validate(&self)->Result<(),String>{
        if self.id.is_empty()||self.id.len()>160||!self.id.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_:".contains(&b))
            ||self.source.len()>32768||!(1..=3600).contains(&self.tick_interval){return Err("Invalid script ID, size or tick interval".into());}
        if self.module.is_empty(){engine().compile(&self.source).map_err(|e|format!("Script {}: {e}",self.id))?;}
        else if !self.source.is_empty()||!self.module.ends_with(".wasm")||!rrbtd6_coop::mods::asset_path_ok(&self.module)
            ||self.digest.len()!=64||!self.digest.bytes().all(|b|b.is_ascii_hexdigit()){
            return Err(format!("Script {}: a module is assets/<folder>/<name>.wasm with its digest, and no source",self.id));
        }
        let p=&self.present;
        if !p.is_none()&&(!(p.module.ends_with(".wasm")||p.module.ends_with(".rhai"))||!rrbtd6_coop::mods::asset_path_ok(&p.module)||p.module==self.module
            ||p.digest.len()!=64||!p.digest.bytes().all(|b|b.is_ascii_hexdigit())){
            return Err(format!("Script {}: a presentation module is another assets/<folder>/<name>.wasm (or .rhai) with its digest",self.id));
        }
        Ok(())
    }
}
/// A script that fails is off for the rest of the match. Said as a toast (which also prints): a Windows
/// build has no console, and a mod that quietly does nothing looks like a game bug.
fn stopped(id:&str,event:Option<&str>,err:&str){
    let place=event.map(|e|format!(" in {e}")).unwrap_or_default();
    let short:String=err.lines().next().unwrap_or("").chars().take(120).collect();
    let text=format!("Mod script {id} stopped{place}: {short}");
    #[cfg(test)] STOPPED.with(|s|s.borrow_mut().push(text.clone()));
    crate::shader_guard::toast(text);
}
/// Tests: the scripts stopped on this thread, as their toasts read.
#[cfg(test)] thread_local!{static STOPPED:std::cell::RefCell<Vec<String>>=const{std::cell::RefCell::new(Vec::new())};}
fn sha256(b:&[u8])->String{
    use sha2::Digest as _;
    sha2::Sha256::digest(b).iter().map(|x|format!("{x:02x}")).collect()
}
/// Reads each module from its mod's folder (a script's ID is `<mod id>:<name>`), checking its hash.
/// One that is missing or differs stays empty and its script is disabled. The folder is usually
/// `mods/<mod id>/`; a local mod may sit in a folder named otherwise (a copy, a download's name),
/// so when the file isn't there the folder whose manifest has that id is used.
pub fn load_modules(mods:&std::path::Path,scripts:&mut [Definition]){
    let read_in=|folder:&str,file:&str,digest:&str,max:usize|{
        let path=mods.join(folder).join(file);
        std::fs::metadata(&path).ok().filter(|m|m.len()<=max as u64)
            .and_then(|_|std::fs::read(&path).ok()).filter(|b|sha256(b).eq_ignore_ascii_case(digest))
    };
    // (Scanned once, and only if some module isn't under its id.)
    let catalog=std::cell::OnceCell::new();
    let read=|owner:&str,file:&str,digest:&str,max:usize|read_in(owner,file,digest,max).or_else(||{
        let catalog=catalog.get_or_init(||crate::modding::Catalog::scan(mods));
        catalog.entries.iter().filter(|e|e.folder!=owner&&e.manifest.as_ref().is_ok_and(|m|m.id==owner))
            .find_map(|e|read_in(&e.folder,file,digest,max))
    });
    for d in scripts.iter_mut().filter(|d|!d.module.is_empty()||!d.present.is_none()){
        let owner=d.id.split(':').next().unwrap_or("").to_owned();
        if !d.module.is_empty(){match read(&owner,&d.module,&d.digest,crate::mod_wasm::MAX_BYTES){Some(b)=>d.bytes=std::sync::Arc::new(b),None=>eprintln!("Mod script {}: {} is missing or changed",d.id,d.module)}}
        // (A missing presentation module leaves the script without one; the sim is unaffected.)
        if !d.present.is_none(){
            match read(&owner,&d.present.module,&d.present.digest,crate::mod_present::MAX_BYTES){
                Some(b)=>d.present.bytes=std::sync::Arc::new(b),
                None=>eprintln!("Mod script {}: presentation module {} is missing or changed",d.id,d.present.module),
            }
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Widget {
    pub id:String, pub tree:Value,
    /// Co-op only. Draw inside the local shop tray opened by the bloon button.
    #[serde(default,skip_serializing_if="std::ops::Not::not")] pub bloon_tray:bool,
    /// Replace the native readouts while this widget is visible to the local player.
    #[serde(default,skip_serializing_if="std::ops::Not::not")] pub hide_lives:bool,
    #[serde(default,skip_serializing_if="std::ops::Not::not")] pub hide_round:bool,
    #[serde(default)] pub actions:BTreeMap<String,String>,
    #[serde(default)] pub modal:bool,
    #[serde(default)] pub tower_types:Vec<String>,
    /// api 2 (versus, `docs/dev/research/mod-versus.md` sec. 4.6): shown only to this co-op slot
    /// (None: everyone). Presentation of shared state: the list is the same on every player, and
    /// only that player's button presses are accepted.
    #[serde(default,skip_serializing_if="Option::is_none")] pub player:Option<u8>,
}
impl Widget {
    pub fn active_default(&self)->bool{self.tree.get("active").and_then(|v|v.as_bool()).unwrap_or(true)}
    /// Drawn for (and pressable by) co-op slot `slot`.
    pub fn shown_to(&self,slot:u8)->bool{self.player.is_none_or(|p|p==slot)}
    fn validate(&self)->Result<(),String>{
        fn walk(v:&Value,depth:usize,count:&mut usize)->bool{
            *count+=1;
            if depth>12||*count>128||!v.is_object(){return false;}
            if !v["name"].as_str().is_some_and(|s|!s.is_empty()&&s.len()<=96&&!s.contains('/')){return false;}
            v.get("children").is_none_or(|c|c.as_array().is_some_and(|a|a.iter().all(|n|walk(n,depth+1,count))))
        }
        if self.bloon_tray && (self.modal || !self.tower_types.is_empty()) {
            return Err("A shop tray widget cannot be modal or require a selected tower".into());
        }
        if self.id.is_empty()||self.id.len()>64||!walk(&self.tree,0,&mut 0)||self.actions.len()>32
            ||self.actions.iter().any(|(p,e)|p.len()>512||!event_name(e))||self.player.is_some_and(|p|p as usize>=rrbtd6_coop::MAX_PLAYERS){
            return Err("Invalid widget tree, ID or event binding".into());
        }
        Ok(())
    }
}
fn valid_player(p:Option<u8>)->bool{p.is_none_or(|p|(p as usize)<rrbtd6_coop::MAX_PLAYERS)}
/// A prop id (1-64 bytes; `strict`: also only letters, digits and `._-:`, as `prop` takes it).
pub fn valid_prop_id(id:&str,strict:bool)->bool{!id.is_empty()&&id.len()<=64&&(!strict||id.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-:".contains(&b)))}
/// What `prop` takes, for the sim command and the presentation layer's counterpart alike.
pub fn valid_prop(id:&str,asset:&str,pos:&[f32;3],rot:f32,scale:f32,anim:&str)->bool{
    valid_prop_id(id,true)&&crate::mod_assets::segments(asset).is_some()&&pos.iter().all(|v|v.is_finite()&&v.abs()<=2000.0)
        &&rot.is_finite()&&rot.abs()<=1e5&&scale.is_finite()&&(0.0..=50.0).contains(&scale)&&anim.len()<=64
}
/// What `spawn_effect` takes (sim and presentation).
pub fn valid_effect(pos:&[f32;2],fx:&str,scale:f32)->bool{pos.iter().all(|v|v.is_finite()&&v.abs()<=2000.0)&&!fx.is_empty()&&fx.len()<=96&&scale.is_finite()&&(0.01..=20.0).contains(&scale)}
/// Active props in all, sim and presentation.
pub const MAX_PROPS:usize=256;
/// A map point a command may name.
fn valid_spot(pos:&[f32;2])->bool{pos.iter().all(|v|v.is_finite()&&v.abs()<=2000.0)}
fn event_name(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')}
#[derive(Clone,Debug,PartialEq)]
pub struct ModProp {
    pub owner:String,
    pub id:String,
    pub asset:String,
    pub pos:[f32;3],
    pub rot:f32,
    pub scale:f32,
    pub anim:String,
    pub visible:bool,
}
#[derive(Clone,Debug,PartialEq)]
pub struct PickRequest {
    pub owner:String,
    pub tag:String,
    pub prompt:String,
    /// api 2: asked only of this co-op slot (None: everyone).
    pub player:Option<u8>,
    /// Put away on this computer (Escape, or picked and sent): no longer shown here, still known
    /// for checking the pick when it arrives (`Runtime::pick_allowed`).
    pub dismissed:bool,
}
use crate::mod_commands::Command;
/// Tests: a command's text as the runtime parses it, if it is a `camera`.
#[cfg(test)]
pub(crate) fn parse_camera(json:&str)->Option<crate::mod_camera::Request>{
    crate::mod_commands::from_json(&serde_json::from_str(json).ok()?).ok()?.camera_request()
}
impl Command {
    fn validate(&self,g:&Game)->Result<(),String>{
        let valid=match self {
            Self::Listen{event,..}=>event_name(event),
            Self::Inspect{query}=>return query.validate(),
            Self::EntityPatch{patch}=>return patch.validate(),
            Self::DamageBloon{id,amount,..}=>*id>0&&(0..=1_000_000_000).contains(amount),
            Self::TransformBloon{id,bloon,..}=>*id>0&&g.mod_has_bloon(bloon),
            Self::Prop{id,asset,pos,rot,scale,anim,..}=>valid_prop(id,asset,pos,*rot,*scale,anim),
            Self::RemoveProp{id}=>valid_prop_id(id,false),
            Self::PickMap{tag,prompt,player}=>!tag.is_empty()&&tag.len()<=128&&tag.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-:".contains(&b))&&prompt.len()<=160&&valid_player(*player),
            Self::CancelPick{player}=>valid_player(*player),
            Self::SpawnEffect{pos,fx,scale}=>valid_effect(pos,fx,*scale),
            Self::Cash{amount,player}=>amount.is_finite()&&amount.abs()<=1e9&&player.is_none_or(|p|(p as usize)<rrbtd6_coop::MAX_PLAYERS),
            Self::Lives{value}=>value.is_finite()&&(0.0..=1e9).contains(value),
            Self::Spawn{name,count,spacing,path,..}=>*count<=256&&spacing.is_finite()&&(0.0..=60.0).contains(spacing)&&g.mod_has_bloon(name)
                &&path.is_none_or(|p|(p as usize)<g.tracks.len()),
            Self::FuseTowers{player,..}=>g.fusion.rules.is_some()&&valid_player(*player),
            Self::PlaceTower{tower,pos,player}=>pos.iter().all(|v|v.is_finite()&&v.abs()<=2000.0)&&g.tower_defs.iter().any(|(id,_)|id==tower)&&valid_player(*player),
            Self::EndMatch{winner,winners,losers}=>[winner.is_some(),winners.is_some(),losers.is_some()].iter().filter(|b|**b).count()<=1
                &&valid_player(*winner)&&[winners,losers].iter().all(|l|l.as_ref().is_none_or(|l|l.len()<=rrbtd6_coop::MAX_PLAYERS&&l.iter().all(|&p|valid_player(Some(p))))),
            Self::Ui{widget}=>return widget.validate(),
            Self::RemoveUi{id}=>id.len()<=64,
            Self::Popup{title,body,player}=>title.len()<=160&&body.len()<=4096&&valid_player(*player),
            Self::Camera{..}=>self.camera_request().is_some_and(|r|r.valid()),
            Self::CameraReset{player}|Self::PointerLock{player,..}=>player.is_none_or(|p|(p as usize)<crate::mod_camera::SLOTS),
            // (Past this the scaled xp overflows to infinity, and infinity times a zero rate is a NaN.)
            Self::HeroXp{amount,..}=>hero_xp_ok(*amount),
            Self::Swarm{towers,touch,speed,spacing,push,wrap,slowest,fastest,..}=>towers.len()<=64&&[(touch,-50.0,50.0),(speed,0.0,20.0),(spacing,0.0,5.0),(push,0.0,200.0),(wrap,0.0,2000.0),(slowest,0.0,500.0),(fastest,0.0,500.0)].iter().all(|(v,lo,hi)|(*lo..=*hi).contains(*v)),
            Self::SpawnAt{name,pos,..}=>valid_spot(pos)&&g.mod_has_bloon(name),
            // (A tower this game doesn't have isn't put down; a script can't ask for the list.)
            Self::Summon{tower,pos,player}=>valid_spot(pos)&&(1..=64).contains(&tower.len())&&valid_player(*player),
            Self::MoveTower{pos,..}=>valid_spot(pos),
            _=>true,
        };
        if valid {Ok(())}else{Err("Invalid script command".into())}
    }
}
enum Body {Rhai {ast:AST,state:Dynamic}, Wasm(Box<crate::mod_wasm::Script>)}
/// What a hook's call leaves for later (`Runtime::finish`).
struct Queued<'a>{spawns:&'a mut Vec<crate::mod_spawn::Spawn>,spawn_slots:&'a mut Vec<(i64,crate::mod_refs::Slot)>,writes:&'a mut Vec<crate::mod_refs::Write>,timer_due:&'a mut u64,status_due:&'a mut Option<u64>,status_ended:&'a mut Vec<crate::mod_status::Ended>,visuals:&'a mut crate::mod_visual::Visuals}
struct Script {id:String,owner:std::sync::Arc<str>,api:u32,body:Body,fuel:Fuel,events:BTreeSet<String>,muted:BTreeSet<String>,interval:u32,disabled:bool}
#[derive(Clone)]
pub struct OwnedWidget {pub owner:String,pub widget:Widget}
#[derive(Default)]
pub struct Runtime {
    engine:Option<Engine>,scripts:Vec<Script>,
    pub widgets:Vec<OwnedWidget>,pub revision:u64,pub session:u64,
    /// OK popups (title, body) by who sees them: `None` everyone, `Some(slot)` one player
    /// (`popup_for`). Presentation only, never hashed; dismissing one is local.
    pub popups:BTreeMap<Option<u8>,(String,String)>,
    pub props:BTreeMap<(String,String),ModProp>,
    /// Map picks asked for, at most one per audience (everyone, or one player); `pick_for`.
    pub picks:Vec<PickRequest>,
    /// The mod cameras and pointer locks (`mod_camera`): presentation only, never hashed.
    pub camera:crate::mod_camera::Store,
    /// Each co-op slot's mod-camera look (yaw, pitch) from its input batches, once one has come:
    /// deterministic input, hashed.
    pub looks:Option<[[f32;2];crate::mod_camera::SLOTS]>,
    pub last_towers:usize,
    queries:Vec<(String,crate::mod_entities::Query)>,
    damage:Vec<(u64,Option<u64>,i32,Option<u64>)>,
    /// api 2's queued `set` and `damage`, in call order.
    pub writes:Vec<crate::mod_refs::Write>,
    /// No timer is due before this step (`Game::mod_fire_timers`).
    pub timer_due:u64,
    /// No status ticks or ends before this step (`Game::mod_status_step`), and the statuses
    /// scripts removed since it last ran.
    pub status_due:Option<u64>,
    pub status_ended:Vec<crate::mod_status::Ended>,
    /// What scripts show (`mod_visual`): presentation only, never hashed.
    pub visuals:crate::mod_visual::Visuals,
    events:BTreeSet<String>,
    /// The hooks a Rhai script listens to: their events build Rhai's JSON (`EventData::rhai`).
    rhai_events:BTreeSet<String>,
    pub intercepts:u8,
    /// api 2's events someone listens to (`mod_events` bits), and whether an api 2 script runs.
    pub notify:u32,
    pub v2:bool,
    /// api 2's `spawn_projectile`s queued by the dispatch running (made right after it:
    /// `Game::mod_apply_spawns`), the uids of mod-spawned projectiles still alive (sorted), and
    /// the step and number spawned in it (`mod_spawn`'s caps).
    pub spawns:Vec<crate::mod_spawn::Spawn>,
    /// Upgrades the dispatch's commands made (`upgrade_tower`, `hero_xp`'s levels): (tower id, path,
    /// cost, player), noted as `on_tower_upgraded` right after it (the runtime is out of the game
    /// while commands apply, so the upgrade can't note them itself).
    pub upgraded:Vec<(u64,u8,f64,i64)>,
    /// Towers `summon` put down (id), noted as `on_tower_placed` the same way.
    pub summoned:Vec<u64>,
    /// Slots (data, timers) the dispatch's hooks wrote on those, stored once they are made.
    pub spawn_slots:Vec<(i64,crate::mod_refs::Slot)>,
    pub spawn_live:Vec<u64>,
    pub spawn_step:(u64,u32),
    /// Tests: every api 2 event dispatched, with its payload, and each script call (script, event).
    #[cfg(test)] pub seen:Vec<(String,Value)>,
    #[cfg(test)] pub calls:Vec<(String,String)>,
    fuel:Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,fuel_tick:u64,
    /// SPIKE presentation layer (`docs/dev/research/mod-presentation-layer.md`), none of it hashed
    /// (the sim never reads it): each script's last `publish`, and the Wasm scripts with a
    /// presentation module (script id, its bytes; `mod_present::Layer` runs one of each).
    pub published:BTreeMap<String,Published>,
    pub frame_modules:Vec<(String,std::sync::Arc<Vec<u8>>)>,
    /// The messages the sim modules sent their presentation modules (`to_present`), oldest first:
    /// (script id, bytes). Made in steps, read by `mod_present::Layer` after them; never hashed;
    /// the newest `TO_PRESENT_KEPT` are kept.
    pub to_present:std::collections::VecDeque<(String,Vec<u8>)>,
}
pub const TO_PRESENT_KEPT:usize=256;
/// A `publish`: the bytes and the step.
#[derive(Clone)]
pub struct Published{pub bytes:std::sync::Arc<[u8]>,pub tick:u64}
/// A display copy (`sim_thread::view_of`): the widgets and popup the HUD draws, no script engine.
impl Clone for Runtime {
    fn clone(&self)->Self{Self{widgets:self.widgets.clone(),revision:self.revision,session:self.session,popups:self.popups.clone(),props:self.props.clone(),picks:self.picks.clone(),camera:self.camera.clone(),last_towers:self.last_towers,
        published:self.published.clone(),frame_modules:self.frame_modules.clone(),..Self::default()}}
}
impl Runtime {
    /// Tests: a Rhai script's `this`, as text.
    #[cfg(test)] pub fn calls_of(&self,id:&str,event:&str)->usize{self.calls.iter().filter(|c|c.0==id&&c.1==event).count()}
    #[cfg(test)] pub fn debug_state(&self,id:&str)->String{
        self.scripts.iter().find(|s|s.id==id).map(|s|match &s.body{Body::Rhai{state,..}=>state.to_string(),_=>String::new()}).unwrap_or_default()
    }
    pub fn new(defs:Vec<Definition>)->Self{
        if defs.is_empty(){return Self::default();}
        let mut e=engine();let mut scripts=Vec::new();let mut frame_modules=Vec::new();
        let fuel=std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));let used=fuel.clone();
        e.on_progress(move |_|{
            (used.fetch_add(1,std::sync::atomic::Ordering::Relaxed)>RHAI_STEP_OPS)
                .then(||Dynamic::from(format!("Used this step's {RHAI_STEP_OPS} operations (its hooks share them)")))
        });
        for d in defs {
            let body=if d.module.is_empty()&&d.bytes.is_empty(){
                e.compile(&d.source).map_err(|e|e.to_string()).map(|ast|{
                    let events:BTreeSet<String>=ast.iter_functions().filter(|f|f.params.len()==1).map(|f|f.name.to_owned()).collect();
                    if d.api>=2&&!d.present.bytes.is_empty(){frame_modules.push((d.id.clone(),d.present.bytes.clone()));}
                    (Body::Rhai{ast,state:rhai::Map::new().into()},events)
                })
            }else{
                crate::mod_wasm::Script::new(&d.bytes,d.api).map(|m|{
                    let m=m.owned_by(&d.id);
                    if d.api>=2&&!d.present.bytes.is_empty(){frame_modules.push((d.id.clone(),d.present.bytes.clone()));}
                    let events=m.hooks().map(str::to_owned).collect();(Body::Wasm(Box::new(m)),events)
                })
            };
            match body{
                Ok((body,events))=>scripts.push(Script{owner:d.id.as_str().into(),id:d.id,api:d.api,body,fuel:Fuel::default(),events,muted:BTreeSet::new(),interval:d.tick_interval,disabled:false}),
                Err(err)=>stopped(&d.id,None,&err),
            }
        }
        static SESSION:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let mut runtime=Self{engine:Some(e),scripts,fuel:Some(fuel),session:SESSION.fetch_add(1,std::sync::atomic::Ordering::Relaxed),frame_modules,..Self::default()};
        // (Mods share the visual limits equally: every loaded mod, the same on every player.)
        runtime.visuals.mods=runtime.scripts.iter().map(|s|crate::mod_status::mod_of(&s.id)).collect::<BTreeSet<_>>().len();
        runtime.reindex();runtime
    }
    pub fn pending_entities(&self)->bool{!self.queries.is_empty()||!self.damage.is_empty()||!self.writes.is_empty()||self.status_due.is_some()||!self.status_ended.is_empty()}
    pub fn active(&self)->bool{self.scripts.iter().any(|s|!s.disabled)}
    pub fn loaded(&self)->bool{!self.scripts.is_empty()}
    /// An api 2 script is loaded (`Game::mod_events` is part of the co-op checksum).
    pub fn has_v2(&self)->bool{self.scripts.iter().any(|s|s.api>=2)}
    /// A script's Rhai budget for the step can't give a high-frequency event's call its full limit,
    /// so it is skipped (as spent Wasm fuel skips one), not run into the limit (which disables it).
    fn rhai_spent(fuel:&Fuel,event:&str)->bool{
        let busy=matches!(event,"on_hit"|"before_leak")||event.starts_with("on_bloon_")||event.starts_with("on_projectile_")||event.starts_with("on_status_");
        busy&&fuel.rhai+RHAI_CALL_OPS>RHAI_STEP_OPS
    }
    /// What scripts keep between calls, for the co-op checksum.
    pub fn hash_state(&self,h:&mut blake3::Hasher){
        fn text(h:&mut blake3::Hasher,b:&[u8]){h.update(&(b.len() as u64).to_le_bytes());h.update(b);}
        for s in &self.scripts{
            text(h,s.id.as_bytes());h.update(&[s.disabled as u8]);
            h.update(&(s.muted.len() as u64).to_le_bytes());
            for m in &s.muted{text(h,m.as_bytes());}
            match &s.body{
                Body::Rhai{state,..}=>{
                    // `state_size` has checked it converts; map keys come out sorted (serde_json's
                    // map is ordered without `preserve_order`).
                    let state:Value=rhai::serde::from_dynamic(state).unwrap_or_default();
                    text(h,&serde_json::to_vec(&state).unwrap_or_default());
                },
                Body::Wasm(module)=>module.hash_state(h),
            }
        }
        // Work queued for a later step: a desync there shows before it lands.
        h.update(&(self.queries.len() as u64).to_le_bytes());
        for (owner,q) in &self.queries{
            text(h,owner.as_bytes());
            h.update(&[q.kind as u8]);h.update(&(q.offset as u64).to_le_bytes());h.update(&(q.limit as u64).to_le_bytes());text(h,q.tag.as_bytes());
        }
        h.update(&(self.damage.len() as u64).to_le_bytes());
        for &(id,layer,amount,tower) in &self.damage{
            for v in [id,layer.map_or(u64::MAX,|l|l),amount as u32 as u64,tower.map_or(u64::MAX,|t|t)]{h.update(&v.to_le_bytes());}
            h.update(&[layer.is_some() as u8,tower.is_some() as u8]);
        }
        h.update(&(self.writes.len() as u64).to_le_bytes());
        for w in &self.writes{w.hash(h);}
        h.update(&self.timer_due.to_le_bytes());
        // (Stage D: only once statuses are in use.)
        if self.status_due.is_some()||!self.status_ended.is_empty(){
            h.update(&self.status_due.unwrap_or(u64::MAX).to_le_bytes());
            h.update(&(self.status_ended.len() as u64).to_le_bytes());
            for e in &self.status_ended{e.hash(h);}
        }
    }
    fn call(&self,script:&Script)->CallCell{
        let mut call=crate::mod_refs::Call::new(script.owner.clone(),script.api);
        if let Body::Rhai{..}=script.body{call.ops=self.fuel.clone();}
        std::cell::RefCell::new(call)
    }
    /// After a hook: its data, timers and statuses go onto the entities, its writes into the queue.
    /// What a dispatched hook may spawn now (`mod_spawn`): the uid its first spawn gets, less
    /// one, and how many the caps leave.
    fn spawn_room(&self,g:&Game)->crate::mod_spawn::Room{
        use crate::mod_spawn as s;
        let queued=self.spawns.len();
        let step=if self.spawn_step.0==g.sim_elapsed{self.spawn_step.1}else{0};
        let live=s::MAX_LIVE.saturating_sub(self.spawn_live.len()+queued);
        let now=(s::MAX_PER_STEP.saturating_sub(step) as usize).saturating_sub(queued);
        s::Room{base:g.mod_next_uid()+queued as u64,left:live.min(now) as u32}
    }
    /// The step's spawn count, for the caps.
    pub fn count_spawn(&mut self,tick:u64,uid:u64){
        if self.spawn_step.0!=tick{self.spawn_step=(tick,0);}
        self.spawn_step.1+=1;
        if let Err(i)=self.spawn_live.binary_search(&uid){self.spawn_live.insert(i,uid);}
    }
    fn finish(q:Queued,g:&mut Game,call:CallCell){
        let call=call.into_inner();
        // (A slot on a projectile this call spawned waits until it is made: `mod_apply_spawns`.)
        for (r,slot) in call.pending{
            if crate::mod_refs::pending_spawn(&call.spawns,r){q.spawn_slots.push((r,slot));}else{g.mod_store_slot(r,slot);}
        }
        q.spawns.extend(call.spawns);
        *q.timer_due=(*q.timer_due).min(call.due);
        if call.status_due!=u64::MAX{*q.status_due=Some(q.status_due.map_or(call.status_due,|d|d.min(call.status_due)));}
        let room=crate::mod_status::MAX_ENDED.saturating_sub(q.status_ended.len());
        q.status_ended.extend(call.ended.into_iter().take(room));
        let room=crate::mod_refs::MAX_WRITES.saturating_sub(q.writes.len());
        q.writes.extend(call.writes.into_iter().take(room));
        q.visuals.apply(call.visuals);
    }
    pub fn listens(&self,event:&str)->bool{self.events.contains(event)}
    /// Whether a Rhai script listens to `event` (then its JSON is built: `EventData::rhai`).
    pub fn rhai_listens(&self,event:&str)->bool{self.rhai_events.contains(event)}
    /// The OK popup co-op slot `slot` sees: its own, else everyone's.
    pub fn popup_for(&self,slot:u8)->Option<&(String,String)>{self.popups.get(&Some(slot)).or_else(||self.popups.get(&None))}
    /// `slot` pressed OK (local: popups aren't part of the shared state).
    pub fn dismiss_popup(&mut self,slot:u8){
        if self.popups.remove(&Some(slot)).is_none(){self.popups.remove(&None);}
        self.revision+=1;
    }
    fn pick_index(&self,slot:u8)->Option<usize>{
        let shown=|who:Option<u8>|self.picks.iter().position(|p|!p.dismissed&&p.player==who);
        shown(Some(slot)).or_else(||shown(None))
    }
    /// The map pick co-op slot `slot` is asked for: its own, else everyone's.
    pub fn pick_for(&self,slot:u8)->Option<&PickRequest>{self.pick_index(slot).map(|i|&self.picks[i])}
    /// Lockstep check of a `ModPick` from `slot`: refused only when the mod asked that pick
    /// (`owner`, `tag`) of other players alone (a pick nobody asked for is let through, as before).
    pub fn pick_allowed(&self,owner:&str,tag:&str,slot:u8)->bool{
        let mut asked=self.picks.iter().filter(|p|p.owner==owner&&p.tag==tag).peekable();
        asked.peek().is_none()||asked.any(|p|p.player.is_none_or(|q|q==slot))
    }
    fn prepare_budget(&mut self,tick:u64){
        if self.fuel_tick!=tick{self.fuel_tick=tick;for s in &mut self.scripts{s.fuel=Fuel::default();}if let Some(f)=&self.fuel{f.store(0,std::sync::atomic::Ordering::Relaxed);}}
    }
    fn reindex(&mut self){
        self.events=self.scripts.iter().filter(|s|!s.disabled).flat_map(|s|s.events.difference(&s.muted).cloned()).collect();
        self.rhai_events=self.scripts.iter().filter(|s|!s.disabled&&matches!(s.body,Body::Rhai{..})).flat_map(|s|s.events.difference(&s.muted).cloned()).collect();
        let active:BTreeSet<_>=self.scripts.iter().filter(|s|!s.disabled).map(|s|s.id.as_str()).collect();
        let old=self.widgets.len();
        self.widgets.retain(|w|active.contains(w.owner.as_str()));
        self.props.retain(|(owner,_),_|active.contains(owner.as_str()));
        if self.picks.iter().any(|p|!active.contains(p.owner.as_str())){self.picks.retain(|p|active.contains(p.owner.as_str()));self.revision+=1;}
        self.queries.retain(|(owner,_)|active.contains(owner.as_str()));
        self.camera.retain(|owner|active.contains(owner));
        if old!=self.widgets.len(){self.revision+=1;}
        self.intercepts=0;
        for (name,mask) in [("before_damage",DAMAGE),("before_fire",FIRE),("before_place",PLACE),("before_sell",SELL),("before_upgrade",UPGRADE),
            ("before_ability",ABILITY),("before_round_start",ROUND)]{
            if self.events.contains(name){self.intercepts|=mask;}
        }
        let v2:Vec<&Script>=self.scripts.iter().filter(|s|!s.disabled&&s.api>=2).collect();
        self.v2= !v2.is_empty();
        self.notify=crate::mod_events::EVENTS.iter().filter(|(name,_)|v2.iter().any(|s|s.events.contains(*name)&&!s.muted.contains(*name)))
            .fold(0,|m,(_,bit)|m|bit);
    }
    pub fn dispatch(&mut self,g:&mut Game,event:&str,owner:Option<&str>,data:EventData){
        #[cfg(test)] check_event(g,event,&data);
        let null=Value::Null;
        let payload=data.json.as_ref().unwrap_or(&null);
        #[cfg(test)] if crate::mod_events::v2_only(event)&&event!="on_timer"{self.seen.push((event.into(),payload.clone()));}
        self.prepare_budget(g.sim_elapsed);
        let Some(e)=&self.engine else{return};
        let mut reindex=false;
        for k in 0..self.scripts.len() {
            let script=&self.scripts[k];
            // (A status's and a claimed input's events go to every script of its mod.)
            let owned=|o:&str|if event.starts_with("on_status_")||matches!(event,"on_key"|"on_mouse"){crate::mod_status::mod_of(&script.id)==o}else{o==script.id};
            if script.disabled||(!script.events.contains(event)||script.muted.contains(event))||owner.is_some_and(|o|!owned(o))
                ||event=="on_tick"&&!g.sim_elapsed.is_multiple_of(script.interval as u64)
                // (api 2's hook: an api 1 script with a function of that name keeps it uncalled.)
                ||crate::mod_events::v2_only(event)&&script.api<2 {continue;}
            if matches!(script.body,Body::Rhai{..})&&Self::rhai_spent(&script.fuel,event){continue;}
            #[cfg(test)] self.calls.push((script.id.clone(),event.into()));
            let call=self.call(script);
            if script.api>=2{call.borrow_mut().spawn=Some(self.spawn_room(g));}
            let script=&mut self.scripts[k];
            // Small snapshots only. No serialization of models/entities on each tick.
            let result=match &mut script.body{
                Body::Rhai{ast,state}=>{
                    let ctx=context(g,payload);
                    let options=CallFnOptions::new().eval_ast(false).bind_this_ptr(state);
                    let ops=self.fuel.as_deref();
                    let result=guarded(&mut script.fuel.rhai,ops,||{
                        let _guard=GameScopeGuard::enter(g,&call);
                        e.call_fn_with_options::<Array>(options,&mut Scope::new(),ast,event,(ctx,)).map_err(rhai_error)
                    }).and_then(|a|rhai_commands(&a.into()));
                    // (Sim to presentation, as a Wasm module's `publish` / `to_present` below.)
                    let (published,to_present)={let mut c=call.borrow_mut();(c.published.take(),std::mem::take(&mut c.to_present))};
                    if let Some(b)=published{
                        let tick=g.sim_elapsed+!matches!(event,"on_key"|"on_mouse") as u64;
                        self.published.insert(script.id.clone(),Published{bytes:b.into(),tick});
                    }
                    if !to_present.is_empty()&&self.frame_modules.iter().any(|f|f.0==script.id){
                        self.to_present.extend(to_present.into_iter().map(|m|(script.id.clone(),m)));
                        while self.to_present.len()>TO_PRESENT_KEPT{self.to_present.pop_front();}
                    }
                    result.and_then(|c|{state_size(state)?;Ok(c)})
                },
                Body::Wasm(module)=>{
                    let view=GameView{g,event:Payload::Event(std::borrow::Cow::Borrowed(&data)),decision:&Decision::default(),call:&call};
                    let Some(out)=wasm_call(module,event,&view,&mut script.fuel) else{continue};
                    out.and_then(|mut o|{
                        if let Some(b)=o.published.take(){
                            // (Steps done: a hook inside a step (on_tick...) sees that step done, as
                            // `sim_elapsed` counts it only at the step's end; input hooks run between steps.)
                            let tick=g.sim_elapsed+!matches!(event,"on_key"|"on_mouse") as u64;
                            self.published.insert(script.id.clone(),Published{bytes:b.into(),tick});
                        }
                        // (Only for a script that has a presentation module here; a message waits for the
                        // frame after the step, so it is seen after the step that made it.)
                        if !o.to_present.is_empty()&&self.frame_modules.iter().any(|f|f.0==script.id){
                            self.to_present.extend(o.to_present.drain(..).map(|m|(script.id.clone(),m)));
                            while self.to_present.len()>TO_PRESENT_KEPT{self.to_present.pop_front();}
                        }
                        if o.decision!=Decision::default(){return Err("Only before_ hooks can decide".into());}
                        crate::mod_wire::commands(&o.commands,512)
                    })
                },
            };
            // (Tests: every callback's commands to a file, to compare a mod's output across builds.)
            #[cfg(test)]
            if let (Ok(c),Some(path))=(&result,std::env::var_os("RRBTD6_MOD_COMMAND_LOG"))
                && !c.is_empty(){
                    use std::io::Write;
                    let line=format!("{} {} {} {:?}\n",script.id,event,g.sim_elapsed,c);
                    let _=std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f|f.write_all(line.as_bytes()));
                }
            let commands=result.and_then(|commands|{
                if commands.len()>512{return Err("At most 512 commands per callback".into());}
                for command in &commands{
                    command.validate(g)?;
                    if script.api<2&&matches!(command,Command::Camera{..}|Command::CameraReset{..}|Command::PointerLock{..}){return Err("camera and pointer_lock need api_version 2".into());}
                    if let Command::Listen{event,..}=command
                        && !script.events.contains(event){return Err(format!("No one-argument callback named {event}"));}
                }
                if commands.iter().any(|c|matches!(c,Command::Prop{..}|Command::RemoveProp{..})){
                    let mut pkeys:BTreeSet<_>=self.props.keys().cloned().collect();
                    for command in &commands{match command{
                        Command::Prop{id,..}=>{pkeys.insert((script.id.clone(),id.clone()));},
                        Command::RemoveProp{id}=>{pkeys.remove(&(script.id.clone(),id.clone()));},_=>{},
                    }}
                    if pkeys.len()>MAX_PROPS{return Err("At most 256 active mod props".into());}
                }
                if commands.iter().any(|c|matches!(c,Command::Ui{..}|Command::RemoveUi{..})){
                    let mut ids:BTreeSet<_>=self.widgets.iter().map(|w|(w.owner.clone(),w.widget.id.clone())).collect();
                    for command in &commands{match command{
                        Command::Ui{widget}=>{ids.insert((script.id.clone(),widget.id.clone()));},
                        Command::RemoveUi{id}=>{ids.remove(&(script.id.clone(),id.clone()));},_=>{},
                    }}
                    if ids.len()>64{return Err("At most 64 active mod widgets".into());}
                }
                Ok(commands)
            });
            let commands=match commands {Ok(c)=>c,Err(err)=>{script.disabled=true;reindex=true;stopped(&script.id,Some(event),&err);continue;}};
            Self::finish(Queued{spawns:&mut self.spawns,spawn_slots:&mut self.spawn_slots,writes:&mut self.writes,timer_due:&mut self.timer_due,status_due:&mut self.status_due,status_ended:&mut self.status_ended,visuals:&mut self.visuals},g,call);
            let script=&mut self.scripts[k];
            for command in commands {match command {
                Command::Listen{event,enabled}=>{
                    reindex|=if enabled{script.muted.remove(&event)}else{script.muted.insert(event)};
                },
                Command::Inspect{query}=>if self.queries.len()<MAX_QUERIES{self.queries.push((script.id.clone(),query))},
                Command::EntityPatch{patch}=>patch.apply(g),
                Command::DamageBloon{id,layer,amount,tower}=>if self.damage.len()<MAX_DAMAGE{self.damage.push((id,layer,amount,tower))},
                Command::TransformBloon{id,layer,bloon}=>g.mod_transform_bloon(id,layer,&bloon),
                Command::Prop{id,asset,pos,rot,scale,anim,visible}=>{
                    self.props.insert((script.id.clone(),id.clone()),ModProp{owner:script.id.clone(),id,asset,pos,rot,scale,anim,visible});
                },
                Command::RemoveProp{id}=>{self.props.remove(&(script.id.clone(),id));},
                Command::PickMap{tag,prompt,player}=>{
                    self.picks.retain(|p|p.player!=player);
                    self.picks.push(PickRequest{owner:script.id.clone(),tag,prompt,player,dismissed:false});self.revision+=1;
                },
                Command::CancelPick{player}=>{
                    let n=self.picks.len();
                    self.picks.retain(|p|p.owner!=script.id||player.is_some_and(|q|p.player!=Some(q)));
                    if n!=self.picks.len(){self.revision+=1;}
                },
                Command::SpawnEffect{pos,fx,scale}=>g.mod_spawn_fx(pos,&fx,scale),
                Command::Cash{amount,player}=>g.mod_cash(amount,player),
                Command::Lives{value}=>{g.lives=value;g.last_set_health=value;},
                Command::Spawn{name,count,spacing,path,camo,regrow,fortified}=>{g.sandbox_spawn_on(&name,camo,regrow,fortified,count,spacing,path);},
                Command::HeroXp{tower,amount}=>{if amount.is_finite()&&let Some(t)=g.towers.iter().position(|t|t.id==tower&&t.sub.is_none()){
                    let from=g.towers[t].tiers[0];
                    g.add_hero_xp(t,amount);
                    let player=g.mod_tower_player(tower);
                    for _ in from..g.towers[t].tiers[0]{self.upgraded.push((tower,0,0.0,player));}
                }},
                Command::UpgradeTower{tower,path,player}=>{
                    if let Some((cost,by))=g.mod_upgrade_tower(tower,path,player){self.upgraded.push((tower,path,cost,by));}
                },
                Command::FuseTowers{base,absorb,player}=>{g.fuse_towers(base,absorb,player);},
                Command::PlaceTower{tower,pos,player}=>{if let Some(def)=g.tower_defs.iter().position(|(id,_)|*id==tower){g.mod_place_tower(def,pos,player);}},
                Command::EndMatch{winner,winners,losers}=>{
                    let one=winner.map(|w|vec![w]);
                    g.mod_end_match(one.as_deref().or(winners.as_deref()),losers.as_deref());
                },
                Command::Swarm{towers,on,touch,speed,spacing,push,wrap,slowest,fastest}=>g.swarm_set(on,towers,crate::game::mod_swarm::Rules{touch,speed,spacing,push,wrap,slowest,fastest}),
                Command::SpawnAt{name,pos,camo,regrow,fortified}=>{g.swarm_spawn(&crate::game::mod_swarm::Sent{name:&name,at:pos,camo,regrow,fortified});},
                Command::Summon{tower,pos,player}=>{if let Some(def)=g.tower_defs.iter().position(|(id,_)|*id==tower){self.summoned.extend(g.mod_summon(def,pos,player));}},
                Command::MoveTower{tower,pos,face}=>g.swarm_move_tower(tower,pos,face),
                Command::Freeze{on}=>g.swarm_freeze(on),
                Command::StartRound{}=>g.start_round(),
                Command::UseAbilities{tower}=>g.mod_use_abilities(tower),
                Command::ClearBloons{}=>{
                    // (`clear_bloons` notes nothing while the runtime is out of the game.)
                    if self.notify&crate::mod_events::BLOON_EVENTS!=0{for i in 0..g.bloons.len(){g.mod_note_removed(i,crate::mod_events::REMOVED);}}
                    g.clear_bloons();
                },
                Command::ResetCooldowns{}=>g.reset_cooldowns(),
                Command::Ui{widget}=>{self.widgets.retain(|w|w.owner!=script.id||w.widget.id!=widget.id);self.widgets.push(OwnedWidget{owner:script.id.clone(),widget});self.revision+=1;},
                Command::RemoveUi{id}=>{self.widgets.retain(|w|w.owner!=script.id||w.widget.id!=id);self.revision+=1;},
                Command::Popup{title,body,player}=>{self.popups.insert(player,(title,body));self.revision+=1;},
                c@Command::Camera{..}=>if let Some(r)=c.camera_request(){self.camera.camera(&script.id,&r)},
                Command::CameraReset{player}=>self.camera.reset(player),
                Command::PointerLock{on,player}=>self.camera.lock(&script.id,on,player),
            }}
        }
        if reindex{self.reindex();}
    }
    pub fn intercept(&mut self,g:&mut Game,event:&str,payload:Payload)->Decision{
        #[cfg(test)] if let Payload::Event(d)=&payload{check_event(g,event,d);}
        // The Rhai copy: built once per api version, only if a Rhai script is subscribed.
        let mut copy:Option<(u32,Value)>=None;
        #[cfg(test)] if crate::mod_events::v2_only(event){self.seen.push((event.into(),payload.value_with(g,&Decision::default(),2)));}
        self.prepare_budget(g.sim_elapsed);
        let Some(e)=&self.engine else{return Decision::default()};
        let mut result=Decision::default();let mut reindex=false;
        for k in 0..self.scripts.len(){
            let script=&self.scripts[k];
            if script.disabled||(!script.events.contains(event)||script.muted.contains(event))
                ||crate::mod_events::v2_only(event)&&script.api<2
                ||matches!(script.body,Body::Rhai{..})&&Self::rhai_spent(&script.fuel,event){continue;}
            let call=self.call(script);
            let script=&mut self.scripts[k];
            let g_ref:&Game=g;
            let decision=match &mut script.body{
                Body::Rhai{ast,state}=>{
                    let g=g_ref;
                    let api=script.api.min(2);
                    if copy.as_ref().is_none_or(|c|c.0!=api){copy=Some((api,payload.value_with(g,&result,api)));}
                    let ctx=context(g,&copy.as_ref().unwrap().1);
                    let options=CallFnOptions::new().eval_ast(false).bind_this_ptr(state);
                    let ops=self.fuel.as_deref();
                    let out=guarded(&mut script.fuel.rhai,ops,||{
                        let _guard=GameScopeGuard::enter(g,&call);
                        e.call_fn_with_options::<Dynamic>(options,&mut Scope::new(),ast,event,(ctx,)).map_err(rhai_error)
                    });
                    // (`on_hit` and `before_leak` may return nothing.)
                    out.and_then(|v|if v.is_unit()&&matches!(event,"on_hit"|"before_leak"){Ok(Decision::default())}else{decode::<Decision>(&v)})
                        .and_then(|d|{d.validate(event)?;state_size(state)?;Ok(d)})
                },
                Body::Wasm(module)=>{
                    let view=GameView{g:g_ref,event:payload.borrow(),decision:&result,call:&call};
                    let Some(out)=wasm_call(module,event,&view,&mut script.fuel) else{continue};
                    out.and_then(|o|{
                        if !o.commands.is_empty(){return Err("before_ hooks cannot send commands".into());}
                        o.decision.validate(event)?;Ok(o.decision)
                    })
                },
            };
            let d=match decision{Ok(d)=>d,Err(err)=>{script.disabled=true;reindex=true;stopped(&script.id,Some(event),&err);continue;}};
            Self::finish(Queued{spawns:&mut self.spawns,spawn_slots:&mut self.spawn_slots,writes:&mut self.writes,timer_due:&mut self.timer_due,status_due:&mut self.status_due,status_ended:&mut self.status_ended,visuals:&mut self.visuals},g,call);
            let script=&mut self.scripts[k];
            // Only this owner and current hook are muted, after its final decision applies.
            if d.unsubscribe{reindex|=script.muted.insert(event.to_owned());}
            if d.damage.is_some(){result.damage=d.damage;if let Some(c)=&mut copy{c.1["damage"]=json!(d.damage);}}
            if d.count.is_some(){result.count=d.count;if let Some(c)=&mut copy{c.1["count"]=json!(d.count);}}
            if d.speed.is_some(){result.speed=d.speed;if let Some(c)=&mut copy{c.1["speed"]=json!(d.speed);}}
            if d.pierce.is_some(){result.pierce=d.pierce;if let Some(c)=&mut copy{c.1["pierce"]=json!(d.pierce);}}
            if d.lives.is_some(){result.lives=d.lives;if let Some(c)=&mut copy{c.1["lives"]=json!(d.lives);}}
            if d.direction.is_some(){result.direction=d.direction;if let Some(c)=&mut copy{c.1["direction"]=json!(d.direction);}}
            if d.target.is_some(){result.target=d.target;if let Some(c)=&mut copy{c.1["target"]=json!(d.target);}}
            if d.cancel{result.cancel=true;break;}
            if d.skip{result.skip=true;break;}
        }
        if reindex{self.reindex();}result
    }
}
impl Game {
    pub fn mod_intercept(&mut self,event:&str,payload:Payload)->Decision{
        let mut runtime=std::mem::take(&mut self.mod_runtime);
        // (`before_` hooks send no commands, so they leave no upgrades to note.)
        let result=runtime.intercept(self,event,payload);self.mod_runtime=runtime;result
    }
    /// `on_tower_placed` and `on_tower_upgraded` for the towers and upgrades the last dispatch's commands made, in order.
    fn mod_note_command_upgrades(&mut self){
        for id in std::mem::take(&mut self.mod_runtime.summoned){self.mod_note_placed(id);}
        if self.mod_runtime.upgraded.is_empty(){return;}
        for (id,path,cost,player) in std::mem::take(&mut self.mod_runtime.upgraded){
            if let Some(t)=self.towers.iter().position(|t|t.id==id){self.mod_note_upgraded(t,path as usize,cost,player);}
        }
    }
    /// A hook with no payload of its own: its event is `{player}` (`ctx.player`: the presser of a
    /// widget button, the starter of a round, -1 / 0 for the step's own work); `on_match_start`'s
    /// also has `players`.
    pub fn mod_event(&mut self,event:&str,owner:Option<&str>){
        if !self.mod_runtime.listens(event){return;}
        let payload=EventData::new().n(crate::mod_events::ev::PLAYER,self.mod_player() as f64).rhai(self.mod_runtime.rhai_listens(event),||{
            let mut payload=json!({"player":self.mod_player()});
            if event=="on_match_start"{payload["players"]=json!(self.mod_players());}
            payload
        });
        self.mod_event_payload(event,owner,payload);
    }
    /// `on_tick`, its event the players' looks once one has come (`mod_camera`), else empty.
    pub fn mod_tick(&mut self){
        if !self.mod_runtime.listens("on_tick"){return;}
        use crate::mod_events::ev;
        let looks=self.mod_runtime.looks;
        let mut payload=EventData::new();
        if let Some(l)=looks{
            payload=payload.n(ev::LOOK_YAW,l[0][0] as f64).n(ev::LOOK_PITCH,l[0][1] as f64);
            for (k,v) in l.iter().flatten().enumerate(){payload=payload.n(ev::LOOKS+k as u32,*v as f64);}
        }
        let payload=payload.rhai(self.mod_runtime.rhai_listens("on_tick"),||match looks{
            Some(l)=>json!({"looks":l,"look_yaw":l[0][0],"look_pitch":l[0][1]}),
            None=>Value::Null,
        });
        self.mod_event_payload("on_tick",None,payload);
    }
    /// An event whose only number is its player (`event.player`), and Rhai's JSON.
    pub fn mod_event_player(&mut self,event:&str,owner:Option<&str>,player:f64,json:impl FnOnce()->Value){
        let data=EventData::new().n(crate::mod_events::ev::PLAYER,player).rhai(self.mod_runtime.rhai_listens(event),json);
        self.mod_event_payload(event,owner,data);
    }
    pub fn mod_event_payload(&mut self,event:&str,owner:Option<&str>,payload:EventData){
        if !self.mod_runtime.listens(event){return;}
        let mut runtime=std::mem::take(&mut self.mod_runtime);
        runtime.dispatch(self,event,owner,payload);
        self.mod_runtime=runtime;
        // (Its `spawn_projectile`s, now: nothing native has run since, so their uids are the ones
        // the calls returned.)
        if !self.mod_runtime.spawns.is_empty(){let s=std::mem::take(&mut self.mod_runtime.spawns);self.mod_apply_spawns(s);}
        // Then the upgrades its commands made, each a dispatch of its own.
        self.mod_note_command_upgrades();
    }
    pub fn mod_entity_commands(&mut self){
        // Take the current batch. Commands requested by query callbacks wait for the next step.
        let n=self.mod_runtime.queries.len().min(8);
        let queries:Vec<_>=self.mod_runtime.queries.drain(..n).collect();
        let damage=std::mem::take(&mut self.mod_runtime.damage);
        for (owner,query) in queries {
            let payload=EventData::new().t(crate::mod_events::ev::TAG,&query.tag).rhai(self.mod_runtime.rhai_listens("on_query"),||query.snapshot(self));
            self.mod_event_payload("on_query",Some(&owner),payload);
        }
        for (id,layer,amount,tower) in damage {self.mod_damage_bloon_by(id,layer,amount,tower);}
        self.mod_apply_writes();
    }
    pub fn mod_flush_damage(&mut self){
        if self.mod_runtime.damage.is_empty()&&self.mod_runtime.writes.is_empty(){return;}
        let damage=std::mem::take(&mut self.mod_runtime.damage);
        for (id,layer,amount,tower) in damage {self.mod_damage_bloon_by(id,layer,amount,tower);}
        self.mod_apply_writes();
    }
    pub fn mod_map_pick(&mut self,owner:&str,tag:&str,at:[f32;2]){
        // (The request answered: everyone's, or the picker's own.)
        let slot=u8::try_from(self.mod_player()).ok();
        let n=self.mod_runtime.picks.len();
        self.mod_runtime.picks.retain(|p|p.owner!=owner||p.tag!=tag||p.player.is_some_and(|q|Some(q)!=slot));
        if n!=self.mod_runtime.picks.len(){self.mod_runtime.revision+=1;}
        use crate::mod_events::ev;
        let payload=EventData::new().t(ev::TAG,tag).n(ev::X,at[0] as f64).n(ev::Y,at[1] as f64).n(ev::PLAYER,self.mod_player() as f64)
            .rhai(self.mod_runtime.rhai_listens("on_map_pick"),||json!({"tag":tag,"x":at[0],"y":at[1],"player":self.mod_player()}));
        self.mod_event_payload("on_map_pick",Some(owner),payload);
    }
    /// Player `player`'s key and mouse batch (`mod_input`), at a step boundary: the look first
    /// (`mod_camera`), then each event to its hook in order, a claimed one to its mod's scripts
    /// only, moves only to mods that asked.
    ///
    /// SPIKE (`docs/dev/research/mod-presentation-layer.md`): then the batch's presentation
    /// messages, in order, each to its script's `on_message` (untrusted bytes: the script checks them).
    pub fn mod_input(&mut self,player:u8,events:&[rrbtd6_coop::InputEvent],dropped:u16,look:Option<[f32;2]>,messages:&[rrbtd6_coop::ModMessage]){
        let slot=(player as usize).min(crate::mod_camera::SLOTS-1);
        if let Some(l)=look{self.mod_runtime.looks.get_or_insert_default()[slot]=l;}
        self.mod_input_events(player,slot,events,dropped);
        if !messages.is_empty()&&self.mod_runtime.listens("on_message"){
            for m in messages.iter().take(rrbtd6_coop::ModMessage::MAX_BATCH){
                if m.bytes.len()>rrbtd6_coop::ModMessage::MAX_BYTES{continue;}
                // (`num` 173: the sender, as for the input events.)
                let rhai=self.mod_runtime.rhai_listens("on_message");
                let data=EventData::new().n(173,player as f64).bytes(m.bytes.clone())
                    .rhai(rhai,||serde_json::json!({"player":player,"data":m.bytes}));
                self.mod_event_payload("on_message",Some(&m.to),data);
            }
        }
    }
    fn mod_input_events(&mut self,player:u8,slot:usize,events:&[rrbtd6_coop::InputEvent],dropped:u16){
        let (keys,mouse)=(self.mod_runtime.listens("on_key"),self.mod_runtime.listens("on_mouse"));
        if !keys&&!mouse{return;}
        let look=self.mod_runtime.looks.map_or([0.0;2],|l|l[slot]);
        for e in events{
            let (hook,payload)=crate::mod_input::payload(player,e,dropped,look,&|h|self.mod_runtime.rhai_listens(h));
            if !self.mod_runtime.listens(hook){continue;}
            if matches!(e,rrbtd6_coop::InputEvent::Move{..}){
                for owner in self.mod_input_claims.moves.clone(){self.mod_event_payload(hook,Some(&owner),payload.clone());}
                continue;
            }
            let owner=self.mod_input_claims.owner(e).map(str::to_owned);
            self.mod_event_payload(hook,owner.as_deref(),payload);
        }
    }
    /// The pick shown to `slot` put away on this computer (presentation: `PickRequest::dismissed`).
    pub fn mod_cancel_pick(&mut self,slot:u8){
        let shown=self.mod_runtime.pick_index(slot);
        if let Some(i)=shown{self.mod_runtime.picks[i].dismissed=true;self.mod_runtime.revision+=1;}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn print_and_debug_reach_the_mod_log(){
        let e=engine();
        crate::mod_log::take_seen();
        assert!(e.eval::<Dynamic>(r#"print("outside a hook"); 1"#).is_ok(),"no hook running: said nowhere");
        assert!(crate::mod_log::take_seen().is_empty());
        let call:CallCell=std::cell::RefCell::new(crate::mod_refs::Call::new("my-mod:main".into(),1));
        CURRENT_CALL.with(|c|c.set(Some(&call as *const CallCell)));
        let r=e.eval::<Dynamic>(r#"print("cash " + 650); debug(42); 1"#);
        CURRENT_CALL.with(|c|c.set(None));
        assert!(r.is_ok());
        assert_eq!(crate::mod_log::take_seen(),["Mod log my-mod:main: cash 650","Mod log my-mod:main: 42"]);
    }
    #[test]fn spent_wasm_fuel_skips_calls_and_keeps_a_reserve_for_ticks(){
        let call=crate::mod_wasm::CALL_FUEL;
        let mut f=Fuel::default();
        f.used=WASM_STEP_FUEL-call;
        assert!(f.pool("before_damage").is_some());
        f.used+=1;
        assert!(f.pool("before_damage").is_none(),"never started with less than a full call");
        *f.pool("on_tick").unwrap()+=call;
        assert!(f.pool("on_tick").is_some());
        f.reserve_used+=1;
        assert!(f.pool("on_tick").is_none());
    }
    #[test]fn modules_load_from_the_mod_folder_only_with_the_right_hash(){
        let mods=std::env::temp_dir().join(format!("rtd6-modules-{}",std::process::id()));
        std::fs::create_dir_all(mods.join("m/assets/scripts")).unwrap();
        std::fs::write(mods.join("m/assets/scripts/a.wasm"),b"abc").unwrap();
        let def=|digest:&str|Definition{present:Default::default(),api:1,id:"m:a".into(),source:String::new(),module:"assets/scripts/a.wasm".into(),
            digest:digest.into(),bytes:Default::default(),tick_interval:60};
        let mut defs=[def(&sha256(b"abc")),def(&sha256(b"abd"))];
        defs[0].validate().unwrap();
        load_modules(&mods,&mut defs);
        assert_eq!(defs[0].bytes.as_slice(),b"abc");
        assert!(defs[1].bytes.is_empty());
        // The same mod in a folder not named after its id: found by its manifest.
        std::fs::rename(mods.join("m"),mods.join("m-copy")).unwrap();
        std::fs::write(mods.join("m-copy/mod.json"),r#"{"api_version":1,"id":"m","name":"M","version":"1.0"}"#).unwrap();
        let mut defs=[def(&sha256(b"abc")),def(&sha256(b"abd"))];
        load_modules(&mods,&mut defs);
        std::fs::remove_dir_all(&mods).unwrap();
        assert_eq!(defs[0].bytes.as_slice(),b"abc");
        assert!(defs[1].bytes.is_empty());
        let mut escape=def(&sha256(b"abc"));escape.module="assets/../a.wasm".into();
        assert!(escape.validate().is_err());
    }
    #[test]fn a_presentation_module_is_wasm_or_rhai_source_beside_a_module(){
        let digest=sha256(b"abc");
        let def=|present:&str|Definition{present:Present{module:present.into(),digest:digest.clone(),bytes:Default::default()},api:2,id:"m:a".into(),source:String::new(),
            module:"assets/scripts/a.wasm".into(),digest:digest.clone(),bytes:Default::default(),tick_interval:60};
        for ok in ["assets/scripts/a.present.wasm","assets/scripts/a.present.rhai"]{def(ok).validate().unwrap();}
        for bad in ["assets/scripts/a.present.txt","assets/scripts/a.wasm","assets/../a.rhai"]{assert!(def(bad).validate().is_err(),"{bad}");}
    }
    #[test] fn api_1_scripts_keep_their_own_functions_named_like_api_2_calls(){
        // A script's own function wins over the registered one, so an api 1 helper named `get`,
        // `data` or `query` behaves as before; called from outside a hook, the new calls fail.
        let e=engine();
        let n=e.eval::<i64>("fn get(a, b) { a + b } fn data(x) { x * 2 } fn query(m) { 7 } get(1, 2) + data(3) + query(#{})").unwrap();
        assert_eq!(n,16);
        // (Stage D's `apply`, `remove` and `status` too.)
        let n=e.eval::<i64>("fn apply(a, b, c) { a + b + c } fn remove(a, b) { a * b } fn status(a, b) { a - b } apply(1, 2, 3) + remove(2, 5) + status(9, 4)").unwrap();
        assert_eq!(n,21);
        // (Stage E's `show`, `hide` and `float_text`.)
        let n=e.eval::<i64>("fn show(a, b) { a + b } fn hide(a) { a * 3 } fn float_text(a, b, c) { a } show(1, 2) + hide(2) + float_text(4, 0, 0)").unwrap();
        assert_eq!(n,13);
        assert!(e.eval::<Dynamic>("query(#{kind: \"bloon\", limit: 1})").is_err());
        assert_eq!(e.eval::<i64>("ref_id(bloon_ref(42))").unwrap(),42);
    }
    #[test] fn runtime_cannot_import_files_and_limits_infinite_loops(){
        let e=engine();let mut scope=Scope::new();
        assert!(e.eval::<Dynamic>("loop {}").is_err());
        assert!(e.eval::<Dynamic>("import \"C:/Windows/win.ini\" as x;").is_err());
        let ast=e.compile("fn run(ctx) { this.n = 5; [#{op: \"cash\", amount: this.n * 2}] }").unwrap();
        let mut state:rhai::Dynamic=rhai::Map::new().into();
        let out=e.call_fn_with_options::<Array>(CallFnOptions::new().eval_ast(false).bind_this_ptr(&mut state),&mut scope,&ast,"run",(rhai::Map::new(),)).unwrap();
        let commands=rhai_commands(&out.into()).unwrap();
        assert!(matches!(commands[0],Command::Cash{amount,..} if amount==10.0));
        assert_eq!(state.cast::<rhai::Map>()["n"].as_int().unwrap(),5);
    }
    #[test]fn script_float_maths_is_the_same_code_everywhere(){
        let e=engine();
        let f=|src:&str|e.eval::<f64>(src).unwrap().to_bits();
        assert_eq!(f("sin(0.7) + cos(0.7) * tan(0.3)"),(libm::sin(0.7)+libm::cos(0.7)*libm::tan(0.3)).to_bits());
        assert_eq!(f("atan(1.0, 2.0)"),libm::atan2(1.0,2.0).to_bits());
        assert_eq!(f("2.0 ** 0.37"),libm::pow(2.0,0.37).to_bits());
        assert_eq!(f("let x = 3.0; x **= 1.7; x"),libm::pow(3.0,1.7).to_bits());
        assert_eq!(f("exp(1.3) + ln(7.0) + log(1000.0) + log(8.0, 2.0) + hypot(3.0, 4.0)"),
            (libm::exp(1.3)+libm::log(7.0)+libm::log10(1000.0)+libm::log(8.0)/libm::log(2.0)+libm::hypot(3.0,4.0)).to_bits());
        assert_eq!(e.eval::<f64>("2.0 ** 3").unwrap(),8.0);
        assert_eq!(e.eval::<i64>("2 ** 10").unwrap(),1024);
    }
    #[test]fn decisions_are_specific_to_the_interception_phase(){
        assert!(Decision{damage:Some(2.0),..Default::default()}.validate("before_damage").is_ok());
        assert!(Decision{damage:Some(2.0),..Default::default()}.validate("before_place").is_err());
        assert!(Decision{count:Some(0),..Default::default()}.validate("before_fire").is_err());
        assert!(Decision{speed:Some(f32::NAN),..Default::default()}.validate("before_fire").is_err());
        let mut r=Runtime::new(vec![Definition{present:Default::default(),api:1,id:"fuel".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn before_damage(ctx) { #{} }".into()}]);
        assert_eq!(r.intercepts,DAMAGE);
        r.fuel.as_ref().unwrap().store(100_001,std::sync::atomic::Ordering::Relaxed);
        assert!(r.engine.as_ref().unwrap().eval::<Dynamic>("let a=1; a+2").is_err());
        r.prepare_budget(1);
        assert!(r.engine.as_ref().unwrap().eval::<Dynamic>("let a=1; a+2").is_ok());
        r.widgets.push(OwnedWidget{owner:"fuel".into(),widget:Widget{bloon_tray:false,hide_lives:false,hide_round:false,id:"modal".into(),tree:json!({"name":"Modal","active":true}),actions:Default::default(),modal:true,tower_types:Vec::new(),player:None}});
        r.scripts[0].disabled=true;r.reindex();
        assert!(r.widgets.is_empty(),"a failed script must not leave an undismissable modal");
        assert_eq!(r.intercepts,0);assert!(r.revision>0);
    }
    #[test]fn muted_hooks_keep_owner_widgets_and_other_subscribers(){
        let defs=["a","b"].map(|id|Definition{present:Default::default(),api:1,id:id.into(),tick_interval:60,
            module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn before_fire(ctx) { #{} } fn on_open(ctx) { [] }".into()});
        let mut r=Runtime::new(defs.into());
        r.widgets.push(OwnedWidget{owner:"a".into(),widget:Widget{bloon_tray:false,hide_lives:false,hide_round:false,id:"launcher".into(),tree:json!({"name":"Open"}),actions:Default::default(),modal:false,tower_types:Vec::new(),player:None}});
        r.scripts[0].muted.insert("before_fire".into());r.reindex();
        assert_eq!(r.intercepts,FIRE);assert_eq!(r.widgets.len(),1);
        r.scripts[1].muted.insert("before_fire".into());r.reindex();
        assert_eq!(r.intercepts,0);assert!(r.listens("on_open"));assert_eq!(r.widgets.len(),1);
        r.scripts[0].muted.remove("before_fire");r.reindex();assert_eq!(r.intercepts,FIRE);
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn subscriptions_preserve_state_ui_and_other_owners(){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        let mut g=Game::new(serde_json::from_slice(&std::fs::read(root).unwrap()).unwrap());
        g.mod_runtime=Runtime::new(vec![Definition{present:Default::default(),api:1,id:"switch".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),source:r#"
            fn on_new_game(ctx) {
                this.hits=0;
                [#{op:"listen",event:"before_damage",enabled:false},
                 #{op:"ui",widget:#{id:"panel",tree:#{name:"Panel"},modal:true}}]
            }
            fn on_enable(ctx) { [#{op:"listen",event:"before_damage",enabled:true}] }
            fn before_damage(ctx) {this.hits+=1;#{cancel:true,unsubscribe:true}}
            fn on_report(ctx) { [#{op:"cash",amount:this.hits}] }
            fn on_invalid(ctx) { [#{op:"cash",amount:100},#{op:"listen",event:"not_defined",enabled:true}] }
        "#.into()}]);
        g.mod_event("on_new_game",None);
        assert_eq!(g.mod_runtime.intercepts,0);
        assert!(g.mod_runtime.active());assert_eq!(g.mod_runtime.widgets.len(),1);
        assert!(!g.mod_intercept("before_damage",Payload::json(json!({"damage":1}))).cancel);
        for expected in 1..=2 {
            g.mod_event("on_enable",Some("switch"));
            assert_eq!(g.mod_runtime.intercepts,DAMAGE);
            assert!(g.mod_intercept("before_damage",Payload::json(json!({"damage":1}))).cancel);
            assert_eq!(g.mod_runtime.intercepts,0);
            let before=g.cash;g.mod_event("on_report",None);assert_eq!(g.cash,before+expected as f64);
        }
        let before=g.cash;g.mod_event("on_invalid",None);
        assert_eq!(g.cash,before,"invalid subscriptions reject the whole command batch");
        assert!(g.mod_runtime.widgets.is_empty());assert!(!g.mod_runtime.active());

        g.mod_runtime=Runtime::new(vec![
            Definition{present:Default::default(),api:1,id:"first".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn before_damage(ctx) { #{damage:2,unsubscribe:true} }".into()},
            Definition{present:Default::default(),api:1,id:"second".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn before_damage(ctx) { #{damage:ctx.event.damage*3} }".into()},
        ]);
        assert_eq!(g.mod_intercept("before_damage",Payload::json(json!({"damage":1}))).damage,Some(6.0));
        assert_eq!(g.mod_runtime.intercepts,DAMAGE,"other owners remain subscribed");
        assert_eq!(g.mod_intercept("before_damage",Payload::json(json!({"damage":1}))).damage,Some(3.0));
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn widget_replacement_at_capacity_and_failure_cleanup(){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        let mut g=Game::new(serde_json::from_slice(&std::fs::read(root).unwrap()).unwrap());
        g.mod_runtime=Runtime::new(vec![Definition{present:Default::default(),api:1,id:"limits".into(),tick_interval:60,module:String::new(),digest:String::new(),bytes:Default::default(),source:r#"
            fn batch(start) {
                let out=[];
                for n in start..(start+32) {out.push(#{op:"ui",widget:#{id:"w"+n,tree:#{name:"Panel",active:true},modal:true}});}
                out
            }
            fn on_new_game(ctx) { batch(0) }
            fn on_fill(ctx) { batch(32) }
            fn on_update(ctx) { [#{op:"ui",widget:#{id:"w0",tree:#{name:"Updated",active:true},modal:true}}] }
            fn on_overflow(ctx) { [#{op:"ui",widget:#{id:"extra",tree:#{name:"Overflow",active:true},modal:true}}] }
        "#.into()}]);
        g.mod_event("on_new_game",None);g.mod_event("on_fill",None);
        assert_eq!(g.mod_runtime.widgets.len(),64);
        g.mod_event("on_update",None);
        assert_eq!(g.mod_runtime.widgets.len(),64);
        assert!(g.mod_runtime.active());
        g.mod_event("on_overflow",None);
        assert!(!g.mod_runtime.active());
        assert!(g.mod_runtime.widgets.is_empty(),"failed modal owner must release input");
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn invalid_and_runaway_callbacks_are_isolated(){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let data=std::fs::read_to_string(root.join("game/game.json")).unwrap();
        let mut game=Game::new(serde_json::from_str(&data).unwrap());
        game.mod_runtime=Runtime::new(vec![Definition{present:Default::default(),api:1,id:"broken".into(),tick_interval:1,
            module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn on_tick(ctx) { [#{op:\"cash\",amount:999}, #{op:\"lives\",value:-1}] }".into()}]);
        let before=game.cash;
        game.mod_event("on_tick",None);
        assert_eq!(game.cash,before,"invalid batches must not apply earlier valid commands");
        assert!(!game.mod_runtime.active());
        game.mod_runtime=Runtime::new(vec![Definition{present:Default::default(),api:1,id:"loop".into(),tick_interval:1,
            module:String::new(),digest:String::new(),bytes:Default::default(),source:"fn on_tick(ctx) { loop {} [] }".into()}]);
        game.mod_event("on_tick",None);
        assert!(!game.mod_runtime.active());
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn hero_xp_command_levels_a_hero_as_the_game_does(){
        use crate::game::tests_support::{game,place_near};
        let mut g=game();
        let quincy=g.tower_defs.iter().position(|(n,_)|n=="Quincy").unwrap();
        let dart=g.tower_defs.iter().position(|(n,_)|n=="DartMonkey").unwrap();
        let (h,d)=(place_near(&mut g,quincy,200.0),place_near(&mut g,dart,320.0));
        let (hid,did)=(g.towers[h].id,g.towers[d].id);
        let next=g.hero_progress(h).unwrap().1;
        g.mod_runtime=Runtime::new(vec![Definition{present: Default::default(), api:1,id:"xp".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),
            source:format!("fn on_tick(ctx) {{ [#{{op:\"hero_xp\",tower:{hid},amount:{}}}, #{{op:\"hero_xp\",tower:{did},amount:500.0}}] }}
                fn on_tower_upgraded(ctx) {{ [#{{op:\"cash\",amount:0.5 + ctx.event.path + ctx.event.cost}}] }}",next+1.0)}]);
        let cash=g.cash;
        g.mod_event("on_tick",None);
        assert!(g.mod_runtime.active());
        assert_eq!(g.cash,cash+0.5,"the command's level is noted after it (on_tower_upgraded: path 0, cost 0)");
        assert_eq!(g.towers[h].tiers[0],2,"one level's xp (+1) reaches level 2");
        assert_eq!(g.towers[h].xp,1.0);
        assert_eq!((g.towers[d].tiers,g.towers[d].xp),([0,0,0],0.0),"not a hero: nothing");
        let field=|g:&Game,t,id|crate::mod_schema::tower::get(g,t,id).unwrap();
        assert_eq!(field(&g,h,130),1.0,"tower.hero.xp");
        let level3=g.mod_hero_level_xp(hid,3).unwrap();
        assert_eq!((field(&g,h,131),field(&g,h,132),field(&g,h,133)),(level3,20.0,1.0),"next_xp, max_level, xp_scale");
        assert_eq!((field(&g,d,131),field(&g,d,132),field(&g,d,134)),(0.0,0.0,1.0),"a dart monkey: no hero numbers");
        // xp_rate 0: hero_xp gives nothing; 2: twice.
        g.mod_runtime.writes.push(crate::mod_refs::Write::Set{r:crate::mod_refs::make(crate::mod_refs::TOWER,hid),field:134,value:0.0,layer:0});
        g.mod_runtime.writes.push(crate::mod_refs::Write::Set{r:crate::mod_refs::make(crate::mod_refs::TOWER,hid),field:137,value:0.0,layer:0});
        g.mod_apply_writes();
        assert!(g.towers[h].mod_crosspath.is_none(),"a hero keeps its crosspath rule");
        g.mod_event("on_tick",None);
        assert_eq!((g.towers[h].tiers[0],g.towers[h].xp),(2,1.0));
        g.towers[h].mod_xp_rate=2.0;
        g.add_hero_xp(h,10.0);
        assert_eq!(g.towers[h].xp,21.0);
        // Abilities by index: Quincy's first (Rapid Shot) comes at level 3.
        assert_eq!(field(&g,h,135),0.0);
        assert!(g.mod_ability(hid,0).is_none());
        g.add_hero_xp(h,level3 as f32);
        assert_eq!((g.towers[h].tiers[0],field(&g,h,135)),(3,1.0));
        // (A newly gained ability starts part-way into its cooldown, as in the game.)
        let [left,cooldown,ready,uses]=g.mod_ability(hid,0).unwrap();
        assert_eq!(cooldown,g.tier(h).unwrap().abilities[0].cooldown as f64);
        assert!(left>0.0&&left<=cooldown&&ready==0.0&&uses==0.0,"{left} {ready} {uses}");
        let mut out=[0.0;crate::mod_helpers::MAX_OUT];
        assert_eq!(crate::mod_helpers::run(&g,7,&[hid as f64,0.0],&mut out),Some(4));
        assert_eq!(crate::mod_helpers::run(&g,8,&[hid as f64,3.0],&mut out),Some(1));
        assert_eq!(out[0],level3);
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn ability_edits_play_in_the_game(){
        use crate::game::tests_support::place_near;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let data=std::fs::read_to_string(root.join("game/game.json")).unwrap();
        let manifest=crate::modding::Manifest::parse(br#"{"api_version":1,"id":"abilities","name":"Abilities","version":"1.0.0","content":[
            {"op":"tower","id":"ab_dart","base":"DartMonkey"},
            {"op":"ability","tower":"ab_dart","path":0,"tier":1,"name":"Blade Maelstrom","from":"/tower_tiers/TackShooter/tiers/040/abilities/0","patch":{"cooldown":5.0}},
            {"op":"ability","tower":"Quincy","tier":15,"name":"Storm of Arrows","remove":true},
            {"op":"ability","tower":"Quincy","tier":12,"name":"Volley","patch":{"cooldown":5.0,"custom_tag":"volley"}}]}"#).unwrap();
        let mut g=Game::new(serde_json::from_str(&crate::modding::content::compile(&data,&[&manifest]).unwrap()).unwrap());
        g.cash=1e9;
        g.mod_runtime=Runtime::new(vec![Definition{present: Default::default(), api:1,id:"ab".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),
            source:"fn on_ability(ctx) { [#{op:\"cash\",amount:7.0}] } fn on_tower_upgraded(ctx) { [#{op:\"cash\",amount:0.5}] }".into()}]);
        let def=|g:&Game,n:&str|g.tower_defs.iter().position(|(id,_)|id==n).unwrap();
        let (qd,dd)=(def(&g,"Quincy"),def(&g,"ab_dart"));
        let h=place_near(&mut g,qd,200.0);
        let d=place_near(&mut g,dd,320.0);
        let names=|g:&Game,t:usize|g.tier(t).unwrap().abilities.iter().map(|a|a.name.clone()).collect::<Vec<_>>();
        assert!(names(&g,d).is_empty());
        assert!(g.upgrade(d,0));
        assert_eq!(names(&g,d),["Blade Maelstrom"]);
        g.start_round();
        assert!(g.debug_spawn("Red",40,8.0));
        let level_to=|g:&mut Game,level:u8|while g.towers[h].tiers[0]<level{let (have,need)=g.hero_progress(h).unwrap();g.add_hero_xp(h,need-have+0.5);};
        let cash=g.cash;
        level_to(&mut g,12);
        assert_eq!(g.cash,cash+11.0*0.5,"on_tower_upgraded for each of the 11 levels gained from xp");
        assert_eq!(names(&g,h),["Rapid Shot","Storm of Arrows","Volley"]);
        for cd in g.towers[h].ability_cd.values_mut(){*cd=0.0;}
        let cash=g.cash;
        assert!(g.activate_ability("Volley"));
        assert_eq!(g.cash,cash+7.0,"on_ability ran the script");
        for level in [15,20]{
            level_to(&mut g,level);
            assert_eq!(names(&g,h),["Rapid Shot","Volley"],"level {level}");
        }
        // The copied ability with its own attack, and the hero's native ones, in play.
        for t in [h,d]{for cd in g.towers[t].ability_cd.values_mut(){*cd=0.0;}}
        assert!(g.activate_ability("Blade Maelstrom"));
        assert!(g.activate_ability("Rapid Shot"));
        let pops=g.towers[d].pops;
        for _ in 0..600{g.step();}
        assert!(g.towers[d].pops>pops,"the copied Blade Maelstrom's dart tower keeps popping");
    }
    #[test]
    #[ignore="requires locally extracted game data"]
    fn upgrade_tower_and_crosspath_rules(){
        use crate::game::tests_support::place_near;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let data=std::fs::read_to_string(root.join("game/game.json")).unwrap();
        let manifest=crate::modding::Manifest::parse(br#"{"api_version":1,"id":"cp","name":"Crosspaths","version":"1.0.0","content":[
            {"op":"tower","id":"cp_dart","base":"DartMonkey"},
            {"op":"crosspath","tower":"cp_dart","paths":3,"high":3}]}"#).unwrap();
        let mut g=Game::new(serde_json::from_str(&crate::modding::content::compile(&data,&[&manifest]).unwrap()).unwrap());
        g.cash=1e9;
        let def=|g:&Game,n:&str|g.tower_defs.iter().position(|(id,_)|id==n).unwrap();
        let (plain,cp)=(def(&g,"DartMonkey"),def(&g,"cp_dart"));
        assert_eq!(g.tower_tiers[cp].as_ref().unwrap().model_from.get("555").map(String::as_str),Some("520"));
        let d0=place_near(&mut g,plain,200.0);
        let d1=place_near(&mut g,cp,320.0);
        let (id0,id1)=(g.towers[d0].id,g.towers[d1].id);
        // Each tick: buy every upgrade the rule allows; `on_tower_upgraded` (noted after the commands)
        // counts them and keeps the last cost.
        g.mod_runtime=Runtime::new(vec![Definition{present: Default::default(), api:1,id:"up".into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),
            source:format!("fn on_tick(ctx) {{ let out = []; for p in 0..3 {{ if type_of(next_upgrade({id1}, p)) != \"()\" {{ out.push(#{{op:\"upgrade_tower\",tower:{id1},path:p}}); }} }}
                out.push(#{{op:\"upgrade_tower\",tower:{id0},path:1,player:1}}); out }}
                fn on_tower_upgraded(ctx) {{ [#{{op:\"lives\",value:ctx.event.cost}}] }}")}]);
        let mut last=0.0;
        for _ in 0..5{
            let costs:Vec<f64>=(0..3).filter_map(|p|g.mod_next_upgrade(id1,p)).collect();
            let cash=g.cash;
            g.mod_event("on_tick",None);
            assert!(g.mod_runtime.active());
            assert!((cash-g.cash-costs.iter().sum::<f64>()).abs()<1e-6,"paid what next_upgrade said");
            last= *costs.last().unwrap();
            assert_eq!(g.lives,last,"on_tower_upgraded came for each, last cost last");
        }
        assert_eq!((g.towers[d1].tiers,g.lives),([5,5,5],last),"5-5-5 under its own rule");
        assert_eq!(g.towers[d0].tiers,[0,0,0],"single player: no player 1");
        assert!(g.tier(d1).is_some());
        for _ in 0..60{g.step();}
        // The plain Dart Monkey keeps the game's rule; a tower's own rule (here one path) is stricter.
        assert!(g.upgrade(d0,0)&&g.upgrade(d0,0)&&g.upgrade(d0,0)&&g.upgrade(d0,1)&&g.upgrade(d0,1));
        assert!(!g.upgrade(d0,1)&&!g.upgrade(d0,2),"3-2-0: the game's rule");
        let d2=place_near(&mut g,plain,420.0);
        let id2=g.towers[d2].id;
        g.mod_runtime.writes.push(crate::mod_refs::Write::Set{r:crate::mod_refs::make(crate::mod_refs::TOWER,id2),field:136,value:1.0,layer:0});
        g.mod_apply_writes();
        assert_eq!(crate::mod_schema::tower::get(&g,d2,136),Some(1.0));
        assert!(g.upgrade(d2,2)&&!g.upgrade(d2,0),"one path");
        assert_eq!(g.mod_next_upgrade(id2,0),None);
    }
    #[test]fn track_spline_closest_point_and_prop_pick_commands(){
        let tr=crate::game::Track::new(vec![[0.0,0.0],[100.0,0.0],[100.0,50.0]]);
        let (d,pos,head,dist_to)=tr.closest([40.0,10.0]);
        assert!((d-40.0).abs()<1e-4);
        assert!((pos[0]-40.0).abs()<1e-4&&pos[1].abs()<1e-4);
        assert!(head.abs()<1e-4);
        assert!((dist_to-10.0).abs()<1e-4);
        let p=Command::Prop{id:"p1".into(),asset:"mod:example/marker".into(),pos:[10.0,0.0,20.0],rot:0.0,scale:1.5,anim:"Idle".into(),visible:true};
        assert!(serde_json::to_value(serde_json::json!({})).is_ok());
        let _=(p,Command::PickMap{tag:"e1".into(),prompt:"Place marker".into(),player:None},Command::CancelPick{player:None},Command::TransformBloon{id:1,layer:None,bloon:"Red".into()});
    }
}

/// Reading 4 fields of 256 bloons: one `entity_get` call per field, or one `query_rows`.
#[cfg(test)]
mod bulk_read {
    use super::*;
    use crate::mod_wasm::{test_guest::{data, spec as encode_spec, V}, Script, CALL_FUEL};
    fn spec() -> Vec<u8> { encode_spec("query", vec![("kind", V::S("bloon")), ("limit", V::I(256))]) }
    const SUM: &str = "(local.set $acc (f64.add (local.get $acc) (f64.add (f64.add (f64.load (i32.add (local.get $b) (i32.const 8))) (f64.load (i32.add (local.get $b) (i32.const 16)))) (f64.add (f64.load (i32.add (local.get $b) (i32.const 24))) (f64.load (i32.add (local.get $b) (i32.const 32)))))))";
    fn per_field() -> String {
        let spec = spec();
        format!(r#"(module
          (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
          (import "rtd6" "entity_get" (func $get (param i64 i32) (result f64)))
          (import "rtd6" "decide" (func $decide (param i32 f64)))
          (memory (export "memory") 4) {d}
          (func (export "on_tick") (local $n i32) (local $i i32) (local $r i64) (local $acc f64)
            (local.set $n (call $query (i32.const 0) (i32.const {n}) (i32.const 1024) (i32.const 256)))
            (if (i32.gt_s (local.get $n) (i32.const 256)) (then (local.set $n (i32.const 256))))
            (block $done (loop $l
              (br_if $done (i32.ge_s (local.get $i) (local.get $n)))
              (local.set $r (i64.load (i32.add (i32.const 1024) (i32.shl (local.get $i) (i32.const 3)))))
              (local.set $acc (f64.add (local.get $acc) (f64.add
                (f64.add (call $get (local.get $r) (i32.const 12)) (call $get (local.get $r) (i32.const 13)))
                (f64.add (call $get (local.get $r) (i32.const 14)) (call $get (local.get $r) (i32.const 15))))))
              (local.set $i (i32.add (local.get $i) (i32.const 1))) (br $l)))
            (call $decide (i32.const 2) (local.get $acc))))"#, d = data(0, &spec), n = spec.len())
    }
    fn bulk() -> String {
        let spec = spec();
        format!(r#"(module
          (import "rtd6" "query_rows" (func $rows (param i32 i32 i32 i32 i32 i32) (result i32)))
          (import "rtd6" "decide" (func $decide (param i32 f64)))
          (memory (export "memory") 4) {d} (data (i32.const 512) "\0c\00\00\00\0d\00\00\00\0e\00\00\00\0f\00\00\00")
          (func (export "on_tick") (local $n i32) (local $i i32) (local $b i32) (local $acc f64)
            (local.set $n (call $rows (i32.const 0) (i32.const {n}) (i32.const 512) (i32.const 4) (i32.const 1024) (i32.const 200000)))
            (block $done (loop $l
              (br_if $done (i32.ge_s (local.get $i) (local.get $n)))
              (local.set $b (i32.add (i32.const 1024) (i32.mul (local.get $i) (i32.const 40))))
              {SUM}
              (local.set $i (i32.add (local.get $i) (i32.const 1))) (br $l)))
            (call $decide (i32.const 2) (local.get $acc))))"#, d = data(0, &spec), n = spec.len())
    }
    #[test]
    #[ignore = "requires locally extracted game data; timing"]
    fn bulk_read_costs() {
        let mut g = crate::game::tests_support::game();
        assert!(g.debug_spawn("Red", 256, 2.0));
        for _ in 0..5 { g.step(); }
        let live = g.bloons.iter().filter(|b| b.hp > 0).count();
        let mut sums = Vec::new();
        for (name, wat) in [("per-field entity_get", per_field()), ("one query_rows", bulk())] {
            let mut s = Script::new(&wat::parse_str(&wat).unwrap(), 2).unwrap();
            let (mut fuel, mut out) = (0, 0.0);
            let iters = 300;
            let t = std::time::Instant::now();
            for _ in 0..iters {
                let call: CallCell = std::cell::RefCell::new(crate::mod_refs::Call::new("bulk".into(), 2));
                let decision = Decision::default();
                let view = GameView { g: &g, event: Payload::json(json!({})), decision: &decision, call: &call };
                let (r, used) = s.call("on_tick", &view, CALL_FUEL);
                out = r.unwrap().decision.damage.unwrap();
                fuel = used;
            }
            let us = t.elapsed().as_secs_f64() * 1e6 / iters as f64;
            eprintln!("{live} bloons x 4 fields | {name}: {us:.1} us/call, fuel {fuel}, result {out}");
            sums.push(out);
        }
        assert!((sums[0] - sums[1]).abs() <= 1e-9 * sums[0].abs().max(1.0), "same values either way: {sums:?}");
    }
}

fn hero_xp_ok(amount:f32)->bool{(-1e9..=1e9).contains(&amount)}

#[cfg(test)]
mod limit_tests{
    #[test]
    fn hero_xp_is_bounded(){
        assert!(super::hero_xp_ok(500.0)&&super::hero_xp_ok(-500.0));
        for bad in [f32::MAX,f32::MIN,f32::INFINITY,f32::NAN,2e9]{assert!(!super::hero_xp_ok(bad),"{bad}");}
    }
}
/// A mod that throws, loops, recurses, allocates too much, returns what isn't commands or runs
/// into a bug in the game is stopped with a message saying which, and the game, the other mods
/// and the co-op checksum go on. Needs no game data: an empty map is enough for the mod hooks.
#[cfg(test)]
mod tests_safety {
    use super::*;
    fn game(defs:Vec<Definition>)->Game{
        let d:crate::data::GameData=serde_json::from_value(json!({"bloon_mutator_data":{},"bloons":{},"map":{"areas":[],"path":[[0.0,0.0],[200.0,0.0]]},
            "rounds":[],"start":{"cash":0,"lives":100},"towers":{}})).unwrap();
        let mut g=Game::new(d);g.mod_runtime=Runtime::new(defs);g
    }
    fn rhai(id:&str,src:&str)->Definition{
        Definition{present:Default::default(),api:2,id:id.into(),tick_interval:1,module:String::new(),digest:String::new(),bytes:Default::default(),source:src.into()}
    }
    fn wasm(id:&str,wat:&str)->Definition{
        Definition{bytes:wat::parse_str(wat).unwrap().into(),module:"assets/scripts/a.wasm".into(),..rhai(id,"")}
    }
    /// A mod that adds $1 every step: still running after its neighbour is stopped.
    fn good()->Definition{rhai("good:main","fn on_tick(ctx) { [#{op:\"cash\",amount:1.0}] }")}
    fn stopped()->Vec<String>{STOPPED.with(|s|std::mem::take(&mut *s.borrow_mut()))}
    /// `bad` next to `good()`, for 3 steps: `bad` is stopped saying `says`, the rest goes on.
    fn stops(bad:Definition,says:&str){
        stopped();
        let id=bad.id.clone();
        let mut g=game(vec![bad,good()]);
        for _ in 0..3{g.step();}
        let rt=&g.mod_runtime;
        assert!(rt.scripts[0].disabled,"{id} keeps running");
        assert!(!rt.scripts[1].disabled,"{id} stopped the other mod too");
        assert_eq!(g.cash,3.0,"{id}: the game and the other mod went on every step");
        assert_eq!(g.sim_elapsed,3);
        let said=stopped();
        assert!(said.len()==1&&said[0].starts_with(&format!("Mod script {id} stopped in on_tick: "))&&said[0].contains(says),"{id}: {said:?}");
    }
    #[test]fn a_rhai_mod_that_fails_is_stopped_with_a_clear_message(){
        for (id,src,says) in [
            ("throws","fn on_tick(ctx) { throw \"boom\"; }","boom"),
            ("loops","fn on_tick(ctx) { loop {} }","Ran too long: over 30000 operations in one call"),
            ("recurses","fn f(n) { f(n + 1) } fn on_tick(ctx) { f(0) }","Called itself too deeply"),
            ("long-string","fn on_tick(ctx) { let s = \"x\"; loop { s += s; } }","Length of string too large (strings are at most 8192 bytes"),
            ("big-array","fn on_tick(ctx) { let a = []; a.pad(100000000, 0); [] }","Size of array/BLOB too large"),
            ("nested-array","fn on_tick(ctx) { let a = []; a.pad(8000, 0); let b = []; b.pad(8000, a); [] }","Size of array/BLOB too large"),
            ("big-blob","fn on_tick(ctx) { let b = blob(100000000); [] }","Size of array/BLOB too large"),
            ("big-map","fn on_tick(ctx) { let m = #{a:1,b:2,c:3,d:4,e:5,f:6,g:7,h:8,i:9,j:10}; let a = []; a.pad(900, m); [] }","Size of object map too large"),
            ("big-state","fn on_tick(ctx) { for i in 0..2000 { this[\"abcdefghijklmnop\" + i] = 0.123456789012345; } [] }","Script state exceeds 64 KiB"),
            ("not-a-list","fn on_tick(ctx) { \"cash\" }","Output type incorrect"),
            ("no-op","fn on_tick(ctx) { [#{amount: 1.0}] }","A command needs an op"),
            ("unknown-op","fn on_tick(ctx) { [#{op: \"explode\"}] }","No command explode"),
            ("not-a-number","fn on_tick(ctx) { [#{op: \"cash\", amount: 0.0 / 0.0}] }","cash.amount"),
            ("wrong-type","fn on_tick(ctx) { [#{op: \"cash\", amount: [1, 2]}] }","cash.amount"),
            ("too-many","fn on_tick(ctx) { let a = []; a.pad(600, #{op: \"cash\", amount: 0.0}); a }","At most 512 commands per callback"),
            ("host-bug","fn on_tick(ctx) { test_host_panic(); [] }","The game failed while running it (test host bug, guarded: true)"),
        ]{stops(rhai(&format!("{id}:main"),src),says);}
        assert!(!in_guarded_call(),"the crash dialog is back on after the call");
    }
    #[test]fn a_wasm_mod_that_fails_is_stopped_with_a_clear_message(){
        use crate::mod_wasm::test_guest::BUFFER;
        let module=|body:&str|format!(r#"(module (memory (export "memory") 1) {BUFFER} (func (export "on_tick") {body}))"#);
        for (id,body,says) in [
            ("panics","unreachable","panicked"),
            ("loops","(loop $l (br $l))","ran out of fuel (1000000 for this call)"),
            ("recurses","(call 2)","call stack exhausted"),
            // Garbage in the command buffer, a buffer bigger than 256 KiB and one outside memory.
            ("garbage","(i32.store (i32.const 0) (i32.const 0x01020307)) (call $send (i32.const 0) (i32.const 4))","Unreadable command"),
            ("huge","(i32.store (i32.const 60004) (i32.const 300000))","at most 256 KiB"),
            ("outside","(i32.store (i32.const 60004) (i32.const 60000))","Command buffer outside memory"),
        ]{stops(wasm(&format!("{id}:main"),&module(body)),says);}
    }
    /// Asking for more memory than a mod may have (4 MiB) gets "no" (-1), as any Wasm program
    /// handles; the module runs on.
    #[test]fn a_wasm_mod_cannot_grow_past_its_memory_limit(){
        stopped();
        let mut g=game(vec![wasm("grows:main",r#"(module (memory (export "memory") 1) (global $got (export "got") (mut i32) (i32.const 0))
            (func (export "on_tick") (global.set $got (memory.grow (i32.const 16384)))))"#),good()]);
        for _ in 0..3{g.step();}
        assert!(!g.mod_runtime.scripts[0].disabled&&stopped().is_empty());
        let Body::Wasm(m)=&g.mod_runtime.scripts[0].body else{unreachable!()};
        assert_eq!(m.global_i32("got"),Some(-1));
        assert_eq!(g.cash,3.0);
    }
    /// One mod's heavy hooks use its own step budget, not the other mods': when it runs out, it
    /// alone is stopped.
    #[test]fn a_heavy_mod_uses_up_only_its_own_step_budget(){
        stopped();
        let heavy="fn on_tick(ctx) { let n = 0; for i in 0..7000 { n += 1; } [] }";
        let mut g=game(vec![rhai("heavy:1",heavy),rhai("heavy:2",heavy),rhai("heavy:3",heavy),rhai("heavy:4",heavy),good()]);
        for _ in 0..3{g.step();}
        assert!(g.mod_runtime.scripts.iter().all(|s|!s.disabled),"{:?}",stopped());
        assert_eq!(g.cash,3.0);
        // The same hook four times in one step: past its 100000 operations, it is stopped there.
        let mut g=game(vec![rhai("heavy:1",heavy),good()]);
        for _ in 0..4{g.mod_event("on_tick",None);}
        assert!(g.mod_runtime.scripts[0].disabled&&!g.mod_runtime.scripts[1].disabled);
        assert_eq!(g.cash,4.0);
        let said=stopped();
        assert!(said.len()==1&&said[0].contains("Used this step's 100000 operations"),"{said:?}");
        // The next step starts with a full budget.
        let mut g=game(vec![rhai("heavy:1",heavy)]);
        for _ in 0..3{g.mod_event("on_tick",None);g.step();}
        assert!(!g.mod_runtime.scripts[0].disabled,"{:?}",stopped());
    }
    /// Two players' games with the same failing mod stop it at the same step and stay in step.
    #[test]fn co_op_games_stay_in_step_when_a_mod_is_stopped(){
        let mods=||vec![rhai("bad:main","fn on_tick(ctx) { this.n = (this.n ?? 0) + 1; if this.n == 3 { loop {} } [] }"),
            wasm("trap:main",r#"(module (global $n (mut i32) (i32.const 0)) (func (export "on_tick")
                (global.set $n (i32.add (global.get $n) (i32.const 1))) (if (i32.eq (global.get $n) (i32.const 5)) (then unreachable))))"#),good()];
        let (mut a,mut b)=(game(mods()),game(mods()));
        // (As a match does: everyone takes the room's seed.)
        a.freeplay_seed=7;b.freeplay_seed=7;
        for step in 0..8{
            a.step();b.step();
            assert_eq!(a.coop_digest(),b.coop_digest(),"step {step}");
            assert_eq!(a.mod_runtime.scripts[0].disabled,step>=2);
            assert_eq!(a.mod_runtime.scripts[1].disabled,step>=4);
        }
        assert_eq!(a.cash,8.0);
        stopped();
    }
}
#[cfg(test)]
#[path = "mod_examples_tests.rs"]
mod tests_examples;

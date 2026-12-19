//! Versioned content mods, with optional bounded local event scripts.
use serde::{Deserialize, Serialize};
use std::{collections::{HashSet,BTreeMap}, path::{Path, PathBuf}};

#[path="mod_prebuilt.rs"]
pub mod prebuilt;
#[path="mod_content.rs"]
pub mod content;
#[path="mod_rules.rs"]
pub mod rules;
#[path="mod_tiers.rs"]
pub mod tiers;

/// The newest mod API; every one from 1 loads.
pub const API_VERSION:u32=2;
const MAX_CONTENT_EDITS:usize=100_000;
const MAX_SCRIPTS:usize=16;
pub(crate) const MAX_MANIFEST:u64=4*1024*1024; // a converted BTD6 mod can hold thousands of edits (one real one: 260 KB)
const MAX_MODS:usize=256;
/// A mod's own settings (besides starting cash and lives): at most this many.
pub const MAX_CUSTOM_SETTINGS:usize=16;
use rrbtd6_coop::mods::{MAX_MOD_BYTES,MOD_TOO_BIG};

#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub api_version:u32,
    pub id:String,
    pub name:String,
    pub version:String,
    #[serde(default)] pub description:String,
    /// Who made it (shown in the Mods screen and the online catalogue).
    #[serde(default,skip_serializing_if="String::is_empty")] pub author:String,
    /// The mod's icon: a PNG in its folder (icon.png when not given), at most 512 x 512, 1 MiB.
    #[serde(default,skip_serializing_if="Option::is_none")] pub icon:Option<String>,
    /// Screenshots shown at the top of the mod's page, clicked through: PNGs in its folder, at most
    /// MAX_GALLERY, each at most 2048 x 2048 and 4 MiB.
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub gallery:Vec<String>,
    /// The page's accent colour, one of ACCENTS.
    #[serde(default,skip_serializing_if="Option::is_none")] pub accent:Option<String>,
    #[serde(default)] pub on_new_sandbox:SandboxRules,
    #[serde(default)] pub settings:SandboxSettings,
    #[serde(default)] pub content:Vec<content::Edit>,
    /// Other enabled mod IDs whose content must be applied first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Apply after these mods only when they are enabled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub load_after: Vec<String>,
    /// IDs that cannot be enabled with this mod.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    /// Utility switches (UTILITY_SWITCHES) this mod offers, with their defaults; each can be turned on
    /// or off in the Mods screen (`mod_switches`). Local single-player only: never in co-op rooms or
    /// official events.
    #[serde(default)] pub utility:BTreeMap<String,bool>,
    /// Whether `content` refers to the mod's settings (`{"$setting": ...}`), worked out by `parse`.
    #[serde(skip)] uses_settings:bool,
    /// Mod API 2: engine-tracked statuses (`mod_status`), api_version 2 only.
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub statuses:Vec<crate::mod_status::Decl>,
    /// Mod API 2: PNGs under assets/ that statuses and scripts may draw (`mod_visual`).
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub icons:Vec<String>,
    /// Mod API 2: projectile templates scripts may spawn (`mod_spawn`), api_version 2 only.
    #[serde(default,skip_serializing_if="Vec::is_empty")] pub projectiles:Vec<crate::mod_spawn::Template>,
    /// Mod API 2: GLSL hooks for the game world's shaders (`mod_shaders`), api_version 2 only.
    /// Presentation only: never hashed, never seen by the simulation.
    #[serde(default,skip_serializing_if="Option::is_none")] pub shaders:Option<crate::mod_shaders::Shaders>,
    /// Mod API 2: key and mouse claims, and whether `on_mouse` gets moves (`mod_input`), api_version 2 only.
    #[serde(default,skip_serializing_if="Option::is_none")] pub input:Option<crate::mod_input::Decl>,
}
/// The utility switches a mod may offer: (key, label, what it does).
pub const UTILITY_SWITCHES:&[(&str,&str,&str)]=&[
    ("infinite_monkey_money","Infinite Monkey Money","Powers, Continues and Monkey Knowledge cost nothing."),
    ("infinite_powers","Infinite Powers","Every Power is available and none are used up."),
    ("all_knowledge","All Monkey Knowledge","Single-player games: every Monkey Knowledge, learned or not."),
    ("unlimited_knowledge","Unlimited Knowledge Points","Learn any Monkey Knowledge without points."),
    ("free_continues","Free Continues","Continuing after a defeat costs nothing."),
    ("infinite_cash","Infinite Cash","Single-player games: cash never runs out."),
    ("infinite_lives","Infinite Lives","Single-player games: lives never run out."),
];
/// Saved switch choices: mod ID -> switch -> on.
pub type SwitchOverrides=BTreeMap<String,BTreeMap<String,bool>>;
pub fn switch_overrides(root:&Path)->SwitchOverrides {
    serde_json::from_value(crate::read_settings(root)["mod_switches"].clone()).unwrap_or_default()
}
impl Manifest {
    /// This mod's switches with any saved choices applied (known keys the mod offers only).
    pub fn switches(&self,overrides:&SwitchOverrides)->BTreeMap<String,bool>{
        let saved=overrides.get(&self.id);
        self.utility.iter().map(|(k,v)|(k.clone(),saved.and_then(|m|m.get(k)).copied().unwrap_or(*v))).collect()
    }
}
static UTILITY:std::sync::RwLock<Option<HashSet<String>>>=std::sync::RwLock::new(None);
/// The switches that are on in the enabled mods (re-read by `refresh_utility`).
pub fn utility_on(key:&str)->bool{UTILITY.read().ok().and_then(|u|u.as_ref().map(|s|s.contains(key))).unwrap_or(false)}
/// Re-reads which utility switches are on: at startup and whenever the enabled mods or their
/// switches change.
pub fn refresh_utility(root:&Path){
    let enabled=enabled(root);
    let overrides=switch_overrides(root);
    let mut on=HashSet::new();
    let catalog = Catalog::scan(&directory(root));
    let active: Vec<_> = catalog.entries.iter().filter_map(|e| e.manifest.as_ref().ok())
        .filter(|m| enabled.contains(&m.id)).collect();
    let present: HashSet<_> = active.iter().map(|m| m.id.as_str()).collect();
    // One declaration disables both incompatible mods' switches. Independent switches
    // can still apply even if another part of the enabled set has an error.
    let incompatible: HashSet<_> = conflicts_in(&active, &present)
        .flat_map(|(mod_id, conflict_id)| [mod_id, conflict_id]).collect();
    let eligible: Vec<_> = active.iter().copied().filter(|m| !incompatible.contains(m.id.as_str())).collect();
    for m in ready_manifests(&eligible) {
        for (key, value) in m.switches(&overrides) {
            if value { on.insert(key); }
        }
    }
    if let Ok(mut u)=UTILITY.write(){*u=Some(on);}
}
/// The RustTD6 Utility mod ships with the client: written into the mods folder when it isn't there
/// (never overwriting an edited copy).
pub const BUNDLED_UTILITY:&[u8]=include_bytes!("../../mods/rusttd6-utility/mod.json");
/// Its art (original, made for RustTD6): the icon and gallery images, installed with it.
const BUNDLED_UTILITY_ART:&[(&str,&[u8])]=&[
    ("icon.png",include_bytes!("../../mods/rusttd6-utility/icon.png")),
    ("gallery/gallery1.png",include_bytes!("../../mods/rusttd6-utility/gallery/gallery1.png")),
    ("gallery/gallery2.png",include_bytes!("../../mods/rusttd6-utility/gallery/gallery2.png")),
    ("gallery/gallery3.png",include_bytes!("../../mods/rusttd6-utility/gallery/gallery3.png")),
];
pub fn install_bundled(root:&Path){
    let dir=directory(root).join("rusttd6-utility");
    // (An installed copy from an older client version is replaced, so new switches appear; one with
    // the same version is left as it is.)
    if let Ok(bytes)=std::fs::read(dir.join("mod.json")) {
        let bundled=Manifest::parse(BUNDLED_UTILITY).map(|m|m.version).ok();
        if Manifest::parse(&bytes).ok().map(|m|m.version)==bundled{return;}
    }
    if std::fs::create_dir_all(dir.join("gallery")).is_ok(){
        for (path,bytes) in BUNDLED_UTILITY_ART{let _=std::fs::write(dir.join(path),bytes);}
        let _=std::fs::write(dir.join("mod.json"),BUNDLED_UTILITY);
    }
}
/// A mod's setting values: starting cash and lives (new local Sandbox games), and the values of
/// the mod's own settings (`values`, by name), which its content refers to.
#[derive(Clone,Debug,Default,Deserialize,Serialize,PartialEq)]
pub struct SandboxRules {
    #[serde(default,skip_serializing_if="Option::is_none")] pub starting_cash:Option<f64>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub starting_lives:Option<f64>,
    #[serde(flatten)] pub values:BTreeMap<String,f64>,
}
/// The controls a mod offers in the Mods screen: starting cash and lives for new local Sandbox
/// games, and the mod's own settings (`custom`, by name; each needs a `label` and a `default`),
/// which its content uses as `{"$setting": "name"}`.
#[derive(Clone,Debug,Default,Deserialize,Serialize,PartialEq)]
pub struct SandboxSettings {
    #[serde(default,skip_serializing_if="Option::is_none")] pub starting_cash:Option<NumberSetting>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub starting_lives:Option<NumberSetting>,
    #[serde(flatten)] pub custom:BTreeMap<String,NumberSetting>,
}
#[derive(Clone,Debug,Deserialize,Serialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NumberSetting {pub min:f64,pub max:f64,pub step:f64,
    /// A mod's own setting's value until the player changes it (starting cash and lives take
    /// theirs from `on_new_sandbox`).
    #[serde(default,skip_serializing_if="Option::is_none")] pub default:Option<f64>,
    /// Author's presentation (all optional): the control's label, a line under it, and the
    /// section heading it sits under.
    #[serde(default,skip_serializing_if="Option::is_none")] pub label:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub description:Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none")] pub section:Option<String>,
}
/// The accent colours a mod page may use: (name, RGB).
/// Gallery limits: images, bytes each, longest side.
pub const MAX_GALLERY:usize=8;
pub const GALLERY_BYTES:u64=4*1024*1024;
pub const GALLERY_SIDE:u32=2048;
pub const ACCENTS:&[(&str,[u8;3])]=&[("blue",[118,172,230]),("green",[129,214,80]),("red",[235,96,86]),("orange",[245,160,60]),
    ("yellow",[250,214,70]),("purple",[170,120,230]),("pink",[240,130,190]),("teal",[70,200,190])];
/// A mod file path as a manifest may name it: relative, inside the mod's folder, plain segments
/// (letters, digits, . _ -; no dots-only segment), a .png, at most 128 characters.
pub fn art_path_ok(path:&str)->bool{
    path.len()<=128&&path.ends_with(".png")&&!path.starts_with('/')&&path.split('/').all(|seg|!seg.is_empty()&&seg.chars().any(|c|c!='.')
        &&seg.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)))
}
/// A PNG in a mod folder within limits (bytes, width and height), else None. Never outside the
/// folder: the path is resolved and must stay under it.
pub fn mod_png(dir:&Path,rel:&str,max_bytes:u64,max_side:u32)->Option<PathBuf>{
    if !art_path_ok(rel){return None;}
    let dir=dir.canonicalize().ok()?;
    let path=dir.join(rel).canonicalize().ok()?;if !path.starts_with(&dir){return None;}
    use std::io::Read;
    let mut file=std::fs::File::open(&path).ok()?;if file.metadata().ok()?.len()>max_bytes{return None;}
    let mut header=[0u8;24];file.read_exact(&mut header).ok()?;
    png_size(&header).filter(|&(w,h)|w<=max_side&&h<=max_side).map(|_|path)
}
/// A PNG header's width and height (both above 0), else None.
pub fn png_size(header:&[u8])->Option<(u32,u32)>{
    if header.len()<24||&header[..8]!=b"\x89PNG\r\n\x1a\n"||&header[12..16]!=b"IHDR"{return None;}
    let w=u32::from_be_bytes(header[16..20].try_into().ok()?);let h=u32::from_be_bytes(header[20..24].try_into().ok()?);
    (w>0&&h>0).then_some((w,h))
}
pub type Overrides=BTreeMap<String,serde_json::Value>;
pub fn overrides(root:&Path)->Overrides {
    serde_json::from_value(crate::read_settings(root)["mod_settings"].clone()).unwrap_or_default()
}
impl Manifest {
    /// Every setting's value: the defaults, then the player's saved choices (each checked
    /// against its control).
    pub fn resolved(&self,overrides:&Overrides)->Result<SandboxRules,String>{
        let mut rules=self.on_new_sandbox.clone();
        rules.values=self.default_values();
        let Some(value)=overrides.get(&self.id) else{return Ok(rules);};
        let saved:SandboxRules=serde_json::from_value(value.clone()).map_err(|_|format!("{}: invalid settings. Reset this mod's settings.",self.name))?;
        let keys=[("starting_cash",saved.starting_cash),("starting_lives",saved.starting_lives)].into_iter()
            .filter_map(|(k,v)|Some((k.to_owned(),v?))).chain(saved.values);
        for (key,value) in keys {
            let valid=self.settings.control(&key).is_some_and(|c|c.accepts(value));
            if !valid{return Err(format!("{}: {key} settings are no longer valid. Reset this mod's settings.",self.name));}
            rules.set(&key,value);
        }
        Ok(rules)
    }
    /// The mod's own settings' defaults.
    pub fn default_values(&self)->BTreeMap<String,f64>{
        self.settings.custom.iter().filter_map(|(k,c)|Some((k.clone(),c.default?))).collect()
    }
    /// Whether the content refers to settings that `with_settings` fills in.
    pub fn uses_settings(&self)->bool{self.uses_settings}
    /// This mod with each `{"$setting": name}` in its content replaced by the setting's value.
    pub fn with_settings(&self,values:&BTreeMap<String,f64>)->Result<Self,String>{
        let mut out=self.clone();
        if self.uses_settings {
            out.content=self.content.iter().map(|edit|{
                let mut value=serde_json::to_value(edit).map_err(|e|e.to_string())?;
                rules::fill_settings(&mut value,values)?;
                serde_json::from_value(value).map_err(|e|format!("{}: {e}",self.name))
            }).collect::<Result<_,String>>()?;
            out.uses_settings=false;
        }
        Ok(out)
    }
    /// The setting names the content refers to.
    fn setting_refs(&self)->Result<Vec<String>,String>{
        let value=serde_json::to_value(&self.content).map_err(|e|e.to_string())?;
        let mut refs=Vec::new();rules::setting_refs(&value,&mut refs);
        let mut refs:Vec<String>=refs.into_iter().map(str::to_owned).collect();refs.sort();refs.dedup();
        Ok(refs)
    }
}
impl SandboxSettings {
    /// One control by its key.
    pub fn control(&self,key:&str)->Option<&NumberSetting>{
        match key{"starting_cash"=>self.starting_cash.as_ref(),"starting_lives"=>self.starting_lives.as_ref(),_=>self.custom.get(key)}
    }
    /// Every control, in the Mods screen's order: (key, label, control). Starting cash and lives
    /// first, then the mod's own settings by name.
    pub fn controls(&self)->Vec<(String,String,&NumberSetting)>{
        let builtin=[("starting_cash","Starting cash",&self.starting_cash),("starting_lives","Starting lives",&self.starting_lives)].into_iter()
            .filter_map(|(k,l,c)|Some((k.to_owned(),c.as_ref()?.label.clone().unwrap_or_else(||l.to_owned()),c.as_ref()?)));
        builtin.chain(self.custom.iter().map(|(k,c)|(k.clone(),c.label.clone().unwrap_or_else(||k.clone()),c))).collect()
    }
    pub fn is_empty(&self)->bool{self.starting_cash.is_none()&&self.starting_lives.is_none()&&self.custom.is_empty()}
}
impl SandboxRules {
    /// One setting's value by its key.
    pub fn get(&self,key:&str)->Option<f64>{
        match key{"starting_cash"=>self.starting_cash,"starting_lives"=>self.starting_lives,_=>self.values.get(key).copied()}
    }
    pub fn set(&mut self,key:&str,value:f64){
        match key{"starting_cash"=>self.starting_cash=Some(value),"starting_lives"=>self.starting_lives=Some(value),_=>{self.values.insert(key.to_owned(),value);}}
    }
    /// The values to save for the controls a mod offers (settings.json `mod_settings`).
    pub fn saved(&self,settings:&SandboxSettings)->serde_json::Value{
        serde_json::Value::Object(settings.controls().into_iter().filter_map(|(k,_,_)|Some((k.clone(),serde_json::json!(self.get(&k)?)))).collect())
    }
}
impl NumberSetting {
    pub fn accepts(&self,value:f64)->bool {
        value.is_finite()&&value.fract()==0.0&&value>=self.min&&value<=self.max
            &&(value-self.min)%self.step==0.0
    }
    pub fn adjust(&self,value:f64,direction:f64)->f64 {(value+direction*self.step).clamp(self.min,self.max)}
}
impl SandboxRules {
    fn apply(&self,local:bool,sandbox:bool,cash:&mut f64,lives:&mut f64){
        if !local||!sandbox{return;}
        if let Some(value)=self.starting_cash{*cash=value;}
        if let Some(value)=self.starting_lives{*lives=value;}
    }
}
impl Manifest {
    pub fn parse(bytes:&[u8])->Result<Self,String>{
        if bytes.len() as u64>MAX_MANIFEST{return Err("Manifest exceeds 4 MiB".into());}
        if let Some(problem)=encoding_problem(bytes){return Err(problem.into());}
        // (The mistake's JSON path first, `content[2].op`, then serde's message with its line and column.)
        let m:Self=serde_path_to_error::deserialize(&mut serde_json::Deserializer::from_slice(bytes)).map_err(|e|{
            let path=e.path().to_string();
            if path=="."{format!("Invalid manifest: {}",e.inner())}else{format!("Invalid manifest: {path}: {}",e.inner())}
        })?;
        if !(1..=API_VERSION).contains(&m.api_version){return Err(format!("Requires mod API {}; this client supports 1-{API_VERSION}",m.api_version));}
        if !valid_mod_id(&m.id) {
            return Err("ID must be 1-64 lowercase letters, digits, dots, hyphens or underscores; start with a letter or digit".into());
        }
        for (field, ids) in [("requires", &m.requires), ("load_after", &m.load_after), ("conflicts", &m.conflicts)] {
            if ids.len() > 32 {
                return Err(format!("{field} accepts at most 32 mod IDs"));
            }
            let mut seen = HashSet::new();
            for id in ids {
                if !valid_mod_id(id) || id == &m.id || !seen.insert(id) {
                    return Err(format!("{field} contains an invalid, repeated or self-referencing ID: {id}"));
                }
            }
        }
        if let Some(id) = m.conflicts.iter().find(|id| m.requires.contains(id)) {
            return Err(format!("Mod '{id}' cannot be both required and incompatible"));
        }
        for (key,value,max) in [("Name",m.name.as_str(),80),("Version",m.version.as_str(),32),("Description",m.description.as_str(),1024)]{
            if value.len()>max||value.chars().any(char::is_control)||(key!="Description"&&value.trim().is_empty()){
                return Err(format!("{key} is empty, too long, or contains control characters"));
            }
        }
        for (key,value,min,max) in [("starting_cash",m.on_new_sandbox.starting_cash,0.0,1e12),
            ("starting_lives",m.on_new_sandbox.starting_lives,1.0,1e9)]{
            if value.is_some_and(|v|!v.is_finite()||v<min||v>max||v.fract()!=0.0){return Err(format!("{key} must be a whole number from {min} to {max}"));}
        }
        for (key,control,default,min,max) in [
            ("starting_cash",&m.settings.starting_cash,m.on_new_sandbox.starting_cash,0.0,1e12),
            ("starting_lives",&m.settings.starting_lives,m.on_new_sandbox.starting_lives,1.0,1e9)] {
            if let Some(c)=control
                && (![c.min,c.max,c.step].iter().all(|v|v.is_finite()&&v.fract()==0.0)
                    ||c.min<min||c.max>max||c.min>c.max||c.step<1.0||c.step>max
                    ||(c.max-c.min)%c.step!=0.0||!default.is_some_and(|v|c.accepts(v))) {
                    return Err(format!("{key} settings need whole-number bounds and a positive step; bounds and hook default must align with the step"));
                }
        }
        if m.author.len()>64||m.author.chars().any(char::is_control){return Err("Author is too long or contains control characters".into());}
        if m.icon.as_ref().is_some_and(|p|!art_path_ok(p))||m.gallery.iter().any(|p|!art_path_ok(p)){
            return Err("icon and gallery images must be .png paths inside the mod folder (letters, digits, . _ - and /)".into());
        }
        if m.gallery.len()>MAX_GALLERY{return Err(format!("A gallery holds at most {MAX_GALLERY} images"));}
        if m.accent.as_ref().is_some_and(|a|!ACCENTS.iter().any(|(n,_)|n==a)){
            return Err(format!("accent must be one of {}",ACCENTS.iter().map(|(n,_)|*n).collect::<Vec<_>>().join(", ")));
        }
        if let Some(key)=m.on_new_sandbox.values.keys().next(){
            return Err(format!("on_new_sandbox sets starting_cash and starting_lives only (found {key}); a mod's own settings go under settings, each with a default"));
        }
        for (key,c) in [("starting_cash",&m.settings.starting_cash),("starting_lives",&m.settings.starting_lives)]{
            if c.as_ref().is_some_and(|c|c.default.is_some()){return Err(format!("{key} takes its default from on_new_sandbox, not settings"));}
        }
        if m.settings.custom.len()>MAX_CUSTOM_SETTINGS{return Err(format!("A mod may have at most {MAX_CUSTOM_SETTINGS} settings of its own"));}
        for (key,c) in &m.settings.custom {
            if key.is_empty()||key.len()>32||!key.as_bytes()[0].is_ascii_lowercase()||!key.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'){
                return Err(format!("Setting name {key:?}: 1-32 lowercase letters, digits or underscores, starting with a letter"));
            }
            if c.label.is_none(){return Err(format!("Setting {key} needs a label"));}
            if ![c.min,c.max,c.step].iter().all(|v|v.is_finite()&&v.fract()==0.0&&v.abs()<=1e12)||c.min>c.max||c.step<1.0||(c.max-c.min)%c.step!=0.0{
                return Err(format!("Setting {key} needs whole-number min and max (min no more than max) and a positive step that divides the range"));
            }
            match c.default{
                None=>return Err(format!("Setting {key} needs a default")),
                Some(d) if !c.accepts(d)=>return Err(format!("Setting {key}'s default must be from {} to {} in steps of {}",c.min,c.max,c.step)),
                _=>{},
            }
        }
        for c in [&m.settings.starting_cash,&m.settings.starting_lives].into_iter().flatten().chain(m.settings.custom.values()){
            for (key,text,max) in [("label",&c.label,48),("description",&c.description,240),("section",&c.section,48)]{
                if text.as_ref().is_some_and(|t|t.len()>max||t.trim().is_empty()||t.chars().any(char::is_control)){
                    return Err(format!("Setting {key} is empty, too long (at most {max}), or contains control characters"));
                }
            }
        }
        // The 4 MiB manifest cap already bounds this; converted BTD6 mods hold thousands of edits (SVM: 11,462).
        if m.content.len()>MAX_CONTENT_EDITS{return Err(format!("A mod may contain at most {MAX_CONTENT_EDITS} content edits"));}
        // (Each script has its own step budget and its own module instance, so their number is the limit.)
        if m.content.iter().filter(|e|matches!(e,content::Edit::Script{..})).count()>MAX_SCRIPTS{return Err(format!("A mod may have at most {MAX_SCRIPTS} scripts"));}
        if let Some(k)=m.utility.keys().find(|k|!UTILITY_SWITCHES.iter().any(|(s,_,_)|s==k)){
            return Err(format!("Unknown utility switch {k}"));
        }
        for edit in &m.content{edit.validate()?;}
        let mut m=m;
        let refs=m.setting_refs()?;
        if let Some(name)=refs.iter().find(|r|!m.settings.custom.contains_key(*r)){
            return Err(format!("Content uses setting \"{name}\", which settings doesn't define"));
        }
        m.uses_settings= !refs.is_empty();
        if m.uses_settings {
            // The content must be valid at every setting's default, lowest and highest value.
            for (which,pick) in [("default",0),("lowest",1),("highest",2)]{
                let values=m.settings.custom.iter().map(|(k,c)|(k.clone(),[c.default.unwrap_or(c.min),c.min,c.max][pick])).collect();
                let filled=m.with_settings(&values).map_err(|e|format!("Content with each setting at its {which} value: {e}"))?;
                for edit in &filled.content{edit.validate().map_err(|e|format!("Content with each setting at its {which} value: {e}"))?;}
            }
        }
        crate::mod_status::validate(&m.statuses,m.api_version)?;
        crate::mod_visual::validate(&m.icons,&m.statuses,m.api_version)?;
        crate::mod_spawn::validate(&m.projectiles,m.api_version)?;
        crate::mod_shaders::validate(m.shaders.as_ref(),m.api_version)?;
        crate::mod_input::validate(m.input.as_ref(),m.api_version)?;
        Ok(m)
    }
}
pub struct Entry {pub folder:String,pub manifest:Result<Manifest,String>}
pub struct Catalog {pub entries:Vec<Entry>}
pub fn directory(root:&Path)->PathBuf {root.parent().unwrap_or(root).join("mods")}
pub fn enabled(root:&Path)->HashSet<String>{
    let settings=crate::read_settings(root);
    settings["mods"].as_array().into_iter().flatten().filter_map(|v|v.as_str().map(str::to_owned)).collect()
}
impl Catalog {
    pub fn scan(dir:&Path)->Self{
        let mut folders:Vec<_>=match std::fs::read_dir(dir){
            // (Dot folders are the catalogue's installs in progress, not mods. `examples` without a
            // mod.json is the repo's folder of example mods, each one to copy into the Mods folder.)
            Ok(read)=>read.filter_map(Result::ok).filter(|e|e.file_type().is_ok_and(|t|t.is_dir())&&!e.file_name().to_string_lossy().starts_with('.')
                &&!(e.file_name()=="examples"&&!e.path().join("mod.json").exists())).map(|e|e.path()).collect(),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Self{entries:Vec::new()},
            Err(e)=>return Self{entries:vec![Entry{folder:"Mods folder".into(),manifest:Err(format!("Cannot read mods folder: {}",e.kind()))}]},
        };
        folders.sort();
        let overflow=folders.len()>MAX_MODS;
        let mut entries:Vec<_>=folders.into_iter().take(MAX_MODS).map(|folder|{
            let path=folder.join("mod.json");
            let manifest=std::fs::metadata(&path).map_err(|e|format!("Cannot read mod.json: {}",e.kind())).and_then(|m|{
                let m_len=m.len();
                if m.len()>MAX_MANIFEST{return Err("Manifest exceeds 4 MiB".into());}
                std::fs::read(&path).map_err(|e|format!("Cannot read mod.json: {}",e.kind())).and_then(|b|Manifest::parse(&b))
                    .and_then(|m|crate::mod_visual::check_files(&folder,&m.id,&m.icons).map(|_|m))
                    .and_then(|m|crate::mod_shaders::check_files(&folder,&m.id,m.shaders.as_ref()).map(|_|m))
                    .and_then(|m|if mod_bytes(&folder,&m,m_len)>=MAX_MOD_BYTES{Err(MOD_TOO_BIG.into())}else{Ok(m)})
            });
            Entry{folder:folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),manifest}
        }).collect();
        let mut seen=HashSet::new();let mut duplicates=HashSet::new();
        for m in entries.iter().filter_map(|e|e.manifest.as_ref().ok()){if !seen.insert(m.id.clone()){duplicates.insert(m.id.clone());}}
        for e in &mut entries{if let Ok(m)=&e.manifest&& duplicates.contains(&m.id){e.manifest=Err(format!("Duplicate mod ID: {}",m.id));}}
        if overflow{entries.push(Entry{folder:"Limit reached".into(),manifest:Err("Only the first 256 mod folders are loaded".into())});}
        Self{entries}
    }
    /// Conflicts fail explicitly rather than depending on directory enumeration order.
    #[cfg(test)]
    pub fn compile(&self,enabled:&HashSet<String>)->Result<SandboxRules,String>{
        self.compile_with(enabled,&Overrides::new())
    }
    pub fn compile_with(&self,enabled:&HashSet<String>,overrides:&Overrides)->Result<SandboxRules,String>{
        let mut rules=SandboxRules::default();
        let mods: Vec<_> = self.entries.iter().filter_map(|e|e.manifest.as_ref().ok())
            .filter(|m| enabled.contains(&m.id)).collect();
        if mods.len() != enabled.len() {
            return Err("An enabled mod is missing or invalid. Disable it or fix its manifest to apply mods.".into());
        }
        for m in dependency_order(&mods)? {
            let effective=m.resolved(overrides)?;
            for (name,target,value) in [("starting cash",&mut rules.starting_cash,effective.starting_cash),
                ("starting lives",&mut rules.starting_lives,effective.starting_lives)]{
                if let Some(value)=value&& target.replace(value).is_some(){return Err(format!("More than one enabled mod sets {name}. Disable one to apply mods."));}
            }
        }
        Ok(rules)
    }
}

/// Why a mod.json can't be read as text at all, in words that say how to fix it. Windows tools
/// write these without being asked (Windows PowerShell's `>` and Out-File save UTF-16, its
/// `-Encoding utf8` and older Notepad add a byte order mark), and the JSON reader alone only says
/// "expected value at line 1 column 1".
fn encoding_problem(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some("mod.json starts with a byte order mark (BOM). Save it as UTF-8 without BOM.");
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) || (bytes.len() >= 2 && (bytes[0] == 0) != (bytes[1] == 0)) {
        return Some("mod.json is saved as UTF-16. Save it as UTF-8 without BOM.");
    }
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Some("mod.json is empty");
    }
    if std::str::from_utf8(bytes).is_err() {
        return Some("mod.json isn't UTF-8 text. Save it as UTF-8 without BOM.");
    }
    None
}
fn valid_mod_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

fn conflicts_in<'a>(
    mods: &'a [&'a Manifest], present: &'a HashSet<&'a str>,
) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
    mods.iter().flat_map(move |m| m.conflicts.iter()
        .filter(move |id| present.contains(id.as_str()))
        .map(move |id| (m.id.as_str(), id.as_str())))
}

/// The mods reachable from a valid set of dependencies and ordering rules. Among ready mods,
/// preserve the caller's order.
fn ready_manifests<'a>(mods: &[&'a Manifest]) -> Vec<&'a Manifest> {
    if mods.iter().all(|m| m.requires.is_empty() && m.load_after.is_empty()) {
        return mods.to_vec();
    }
    let present: HashSet<_> = mods.iter().map(|m| m.id.as_str()).collect();
    let mut ready = HashSet::new();
    let mut ordered = Vec::with_capacity(mods.len());
    while let Some(m) = mods.iter().copied().find(|m| {
        !ready.contains(m.id.as_str())
            && m.requires.iter().all(|id| ready.contains(id.as_str()))
            && m.load_after.iter().all(|id| !present.contains(id.as_str()) || ready.contains(id.as_str()))
    }) {
        ready.insert(m.id.as_str());
        ordered.push(m);
    }
    ordered
}

fn dependency_order<'a>(mods: &[&'a Manifest]) -> Result<Vec<&'a Manifest>, String> {
    if mods.iter().all(|m| m.requires.is_empty() && m.load_after.is_empty() && m.conflicts.is_empty()) {
        return Ok(mods.to_vec());
    }
    let present: HashSet<_> = mods.iter().map(|m| m.id.as_str()).collect();
    for m in mods {
        if let Some(id) = m.requires.iter().find(|id| !present.contains(id.as_str())) {
            return Err(format!("{} requires mod '{id}'. Install and enable it in this mod set.", m.name));
        }
    }
    if let Some((mod_id, conflict_id)) = conflicts_in(mods, &present).next() {
        return Err(format!("Mod '{mod_id}' conflicts with '{conflict_id}'. Disable one to use this mod set."));
    }
    let ordered = ready_manifests(mods);
    if ordered.len() != mods.len() {
        let ready: HashSet<_> = ordered.iter().map(|m| m.id.as_str()).collect();
        let blocked = mods.iter().filter(|m| !ready.contains(m.id.as_str()))
            .map(|m| m.id.as_str()).collect::<Vec<_>>().join(", ");
        return Err(format!("Circular mod ordering rules block: {blocked}. Check requires and load_after."));
    }
    Ok(ordered)
}

/// Compile at the game-loading boundary, never in a simulation/render frame.
/// Explicit manifest IDs define stable ordering, independent of folder enumeration.
pub fn local_models(root:&Path,json:&str,local:bool,needs_json:bool)->Result<Option<prebuilt::Models>,String>{
    if !local{return Ok(None);}
    let ids=enabled(root);if ids.is_empty(){return Ok(None);}
    let catalog=Catalog::scan(&directory(root));
    if ids.iter().any(|id|!catalog.entries.iter().any(|e|e.manifest.as_ref().is_ok_and(|m|m.id==*id))){return Err("An enabled mod is missing or invalid".into());}
    let mods = dependency_order(&load_order(root, &catalog, &ids))?;
    if mods.iter().all(|m|m.content.is_empty()){return Ok(None);}
    // Each mod's own settings, as the player set them in the Mods screen.
    let overrides=overrides(root);
    let filled:Vec<Option<Manifest>>=mods.iter().map(|m|m.uses_settings().then(||m.with_settings(&m.resolved(&overrides)?.values)).transpose()).collect::<Result<_,_>>()?;
    let mods:Vec<&Manifest>=mods.iter().zip(&filled).map(|(m,f)|f.as_ref().unwrap_or(m)).collect();
    prebuilt::load(root,json,&mods,needs_json).map(Some)
}
/// The enabled mods in the order they apply.
fn load_order<'a>(root:&Path,catalog:&'a Catalog,ids:&HashSet<String>)->Vec<&'a Manifest>{
    let mut mods:Vec<_>=catalog.entries.iter().filter_map(|e|e.manifest.as_ref().ok()).filter(|m|ids.contains(&m.id)).collect();
    // (The Mod Manager's list order: mods at the top are applied first, as 58.0's says; the rest by id.)
    let order:Vec<String>=std::fs::read(directory(root).join(".mod_order.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
    let rank=|id:&str|order.iter().position(|k|k==id).unwrap_or(usize::MAX);
    mods.sort_by(|a,b|rank(&a.id).cmp(&rank(&b.id)).then(a.id.cmp(&b.id)));
    mods
}
/// The enabled local mods' shader hooks, in load order (`mod_shaders`). Read beside the game data,
/// not through `game_json`, so a shader-only mod leaves the game data exactly as it was.
pub fn shader_decls(root:&Path)->Vec<crate::mod_shaders::Decl>{
    let ids=enabled(root);if ids.is_empty(){return Vec::new();}
    let catalog=Catalog::scan(&directory(root));
    load_order(root,&catalog,&ids).into_iter().filter_map(|m|m.shaders.as_ref().map(|s|crate::mod_shaders::Decl::of(&m.id,&m.name,s))).collect()
}

pub fn custom_mode_buttons(root:&Path,node:&mut crate::uitree::Node)->Vec<String>{
    use macroquad::prelude::*;
    let ids=enabled(root);if ids.is_empty(){return Vec::new();}
    let catalog=Catalog::scan(&directory(root));
    let mut modes:Vec<_>=catalog.entries.iter().filter_map(|e|e.manifest.as_ref().ok()).filter(|m|ids.contains(&m.id))
        .flat_map(|m|m.content.iter()).filter_map(|e|if let content::Edit::Mode{id,..}=e{Some(id.clone())}else{None}).collect();
    modes.sort();modes.dedup();if modes.is_empty(){return modes;}
    let Some(juke)=crate::uitree::Node::load(&root.join("ui/prefabs/JukeboxUI.json"))else{return Vec::new();};
    let Some(template)=juke.find("Canvas/JukeboxScreen/AvailableTracks/AddAllBtn/AddAllBtn")else{return Vec::new();};
    const BASE:&str="ModeSelectCanvas/ModeSelectScreen";
    for (name,label,x,width) in [("CustomPrev","<",-800.0,180.0),("CustomPlay","Custom Modes",0.0,1350.0),("CustomNext",">",800.0,180.0)]{
        let mut button=template.clone();button.name=name.into();button.active=true;
        button.rt.amin=vec2(0.5,0.0);button.rt.amax=button.rt.amin;button.rt.pivot=vec2(0.5,0.0);
        button.rt.pos=vec2(x,90.0);button.rt.size=vec2(width,170.0);button.rt.scale=Vec2::ONE;
        button.set_text("Text",label);
        if let Some(text)=button.find_mut("Text"){text.rt.size=vec2(width-30.0,150.0);if let Some(t)=&mut text.txt{t.auto=true;t.min=35.0;t.max=65.0;}}
        if let Some(parent)=node.find_mut(BASE){parent.children.push(button);}
    }
    modes
}

pub fn menu_edits(root:&Path,page:&str,node:&mut crate::uitree::Node){
    let ids=enabled(root);if ids.is_empty(){return;}
    let catalog=Catalog::scan(&directory(root));
    let mut manifests:Vec<_>=catalog.entries.iter().filter_map(|e|e.manifest.as_ref().ok()).filter(|m|ids.contains(&m.id)).collect();
    manifests.sort_by(|a,b|a.id.cmp(&b.id));
    let Ok(manifests) = dependency_order(&manifests) else { return };
    for manifest in manifests{for edit in &manifest.content{
        if let content::Edit::Menu{page:target,path,text,visible}=edit{
            if target!=page{continue;}
            if node.find(path).is_none(){eprintln!("{}: menu node not found: {page}/{path}",manifest.name);continue;}
            if let Some(text)=text{node.set_text(path,text);}
            if let Some(visible)=visible{node.set_active(path,*visible);}
        }
    }}
}

pub fn room_packages(root:&Path,ids:&[String])->Result<Vec<rrbtd6_coop::ModPackage>,String>{
    room_packages_with_assets(root,ids).map(|(packages,_)|packages)
}
/// A Custom match's mod settings: the player's own (settings.json `mod_settings`), each mod the
/// match has values for taking those instead (Challenge::mod_settings). Nothing is saved.
pub fn match_overrides(global:&Overrides,per_match:&BTreeMap<String,BTreeMap<String,f64>>)->Overrides{
    let mut out=global.clone();
    for (id,values) in per_match{
        let mut entry=out.get(id).and_then(|v|v.as_object().cloned()).unwrap_or_default();
        for (k,v) in values{entry.insert(k.clone(),serde_json::json!(v));}
        out.insert(id.clone(),serde_json::Value::Object(entry));
    }
    out
}
/// The room's packages for a Custom match: its mods with the match's own setting values.
pub fn match_packages(root:&Path,ids:&[String],per_match:&BTreeMap<String,BTreeMap<String,f64>>)->Result<Vec<rrbtd6_coop::ModPackage>,String>{
    room_packages_with(root,ids,&match_overrides(&overrides(root),per_match)).map(|(packages,_)|packages)
}
/// What a mod folder ships, in bytes: mod.json plus every file under assets/ (art, models, sounds, Wasm
/// modules) and the icon and gallery pictures the manifest names. Not counted: anything else in the folder
/// (sources, build output), which the loader never reads. A mod must stay under MAX_MOD_BYTES.
pub fn mod_bytes(folder:&Path,m:&Manifest,manifest_len:u64)->u64{
    fn tree(dir:&Path,depth:u32)->u64{
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e|{
            let Ok(t)=e.file_type() else{return 0};
            if t.is_file(){e.metadata().map_or(0,|m|m.len())}else if t.is_dir()&&depth<8{tree(&e.path(),depth+1)}else{0}
        }).sum()
    }
    let named:std::collections::BTreeSet<&str>=m.icon.as_deref().into_iter().chain(std::iter::once("icon.png")).chain(m.gallery.iter().map(String::as_str))
        .filter(|p|art_path_ok(p)&&!p.starts_with("assets/")).collect();
    let pictures:u64=named.iter().filter_map(|p|std::fs::symlink_metadata(folder.join(p)).ok()).filter(|m|m.is_file()).map(|m|m.len()).sum();
    manifest_len+tree(&folder.join("assets"),0)+pictures
}
/// A mod's art (assets/<asset>/<file>), listed by hash for the room and kept for sending.
fn mod_art(folder:&Path)->Result<(Vec<rrbtd6_coop::AssetFile>,rrbtd6_coop::AssetStore),String>{
    let (mut files,mut store)=(Vec::new(),rrbtd6_coop::AssetStore::new());
    let mut assets:Vec<_>=std::fs::read_dir(folder.join("assets")).into_iter().flatten().flatten().filter(|e|e.path().is_dir()).collect();
    assets.sort_by_key(|e|e.file_name());
    for asset in assets{
        let mut entries:Vec<_>=std::fs::read_dir(asset.path()).into_iter().flatten().flatten().filter(|e|e.path().is_file()).collect();
        entries.sort_by_key(|e|e.file_name());
        for file in entries{
            let path=format!("assets/{}/{}",asset.file_name().to_string_lossy(),file.file_name().to_string_lossy());
            if !rrbtd6_coop::mods::asset_path_ok(&path){return Err(format!("Mod file name can't be shared in co-op: {path}"));}
            let bytes=std::fs::read(file.path()).map_err(|e|format!("Cannot read {path}: {}",e.kind()))?;
            let digest=blake3::hash(&bytes).to_hex().to_string();
            files.push(rrbtd6_coop::AssetFile{path,size:bytes.len() as u64,digest:digest.clone()});
            store.insert(digest,std::sync::Arc::new(bytes));
        }
    }
    Ok((files,store))
}
/// A mod's pictures for a room: its icon (icon.png when not named) and gallery, each one that the
/// Mods page would show (mod_png with the same limits) at a path a room can carry; by hash, with
/// their bytes.
fn mod_images(folder:&Path,m:&Manifest)->Vec<(rrbtd6_coop::AssetFile,Vec<u8>)>{
    let icon=std::iter::once((m.icon.as_deref().unwrap_or("icon.png"),1024*1024,512));
    let gallery=m.gallery.iter().take(MAX_GALLERY).map(|p|(p.as_str(),GALLERY_BYTES,GALLERY_SIDE));
    let mut out:Vec<(rrbtd6_coop::AssetFile,Vec<u8>)>=Vec::new();
    for (rel,bytes,side) in icon.chain(gallery){
        if !rrbtd6_coop::mods::image_path_ok(rel)||out.iter().any(|(f,_)|f.path==rel){continue;}
        let Some(bytes)=mod_png(folder,rel,bytes,side).and_then(|p|std::fs::read(p).ok()) else{continue};
        if bytes.len() as u64>rrbtd6_coop::mods::IMAGE_BYTES{continue;}
        out.push((rrbtd6_coop::AssetFile{path:rel.into(),size:bytes.len() as u64,digest:blake3::hash(&bytes).to_hex().to_string()},bytes));
    }
    out
}
/// The room's packages and their art files (Command::Assets), from the host's mods folder.
pub fn room_packages_with_assets(root:&Path,ids:&[String])->Result<(Vec<rrbtd6_coop::ModPackage>,rrbtd6_coop::AssetStore),String>{
    room_packages_with(root,ids,&overrides(root))
}
/// The room's packages with these setting values (a Custom match's: `match_overrides`).
pub fn room_packages_with(root:&Path,ids:&[String],overrides:&Overrides)->Result<(Vec<rrbtd6_coop::ModPackage>,rrbtd6_coop::AssetStore),String>{
    let catalog=Catalog::scan(&directory(root));let mut packages=Vec::new();
    let mut store=rrbtd6_coop::AssetStore::new();let mut folders=Vec::new();
    let mut sorted=ids.to_vec();sorted.sort();sorted.dedup();
    for id in sorted{
        let (folder,manifest)=catalog.entries.iter().find_map(|e|e.manifest.as_ref().ok().filter(|m|m.id==id).map(|m|(e.folder.clone(),m)))
            .ok_or_else(||format!("Missing or invalid room mod: {id}"))?;
        // (The host's setting values: every player compiles the same content.)
        let mut rules=manifest.resolved(overrides)?;
        let mut manifest=manifest.with_settings(&rules.values)?;
        rules.values.clear();manifest.on_new_sandbox=rules;
        let (assets,files)=mod_art(&directory(root).join(&folder))?;
        // Art keys are mod:<folder>/<asset>; players get it in a folder named after the ID.
        if !assets.is_empty()&&folder!=id{return Err(format!("{}: rename its folder to \"{id}\" to share its art in co-op",manifest.name));}
        store.extend(files);
        packages.push(rrbtd6_coop::ModPackage::with_assets(serde_json::to_string(&manifest).map_err(|e|e.to_string())?,assets)?);
        folders.push((folder,manifest));
    }
    rrbtd6_coop::mods::validate(&packages)?;
    // The Mods page's pictures, after all the art: each while the room's file, byte and encoded
    // size limits allow (a picture never keeps a room from forming).
    let (mut count,mut bytes)=(packages.iter().map(|p|p.assets.len()).sum::<usize>(),packages.iter().flat_map(|p|&p.assets).map(|f|f.size).sum::<u64>());
    'rooms: for (i,(folder,manifest)) in folders.iter().enumerate(){
        for (file,data) in mod_images(&directory(root).join(folder),manifest){
            if packages[i].images.len()>=rrbtd6_coop::mods::MAX_IMAGES{break;}
            if count+1>rrbtd6_coop::mods::MAX_ASSET_FILES||bytes+file.size>rrbtd6_coop::mods::MAX_ASSET_BYTES{break 'rooms;}
            packages[i].images.push(file.clone());
            if serde_json::to_vec(&packages).map_or(true,|v|v.len()>rrbtd6_coop::mods::MAX_ENCODED){packages[i].images.pop();break 'rooms;}
            count+=1;bytes+=file.size;
            store.insert(file.digest,std::sync::Arc::new(data));
        }
    }
    rrbtd6_coop::mods::validate(&packages)?;
    if !packages.is_empty(){
        let original=std::fs::read_to_string(root.join("game/game.json")).map_err(|_|"Cannot validate room mods without base game data")?;
        room_json(&original,&packages)?;
    }
    Ok((packages,store))
}
pub fn room_json(json:&str,packages:&[rrbtd6_coop::ModPackage])->Result<Option<String>,String>{
    rrbtd6_coop::mods::validate(packages)?;if packages.is_empty(){return Ok(None);}
    let manifests:Vec<_>=packages.iter().map(|p|Manifest::parse(p.manifest.as_bytes())).collect::<Result<_,_>>()?;
    // Custom art travels with the room (each package's assets): a key must name a model the
    // room sends (mod:<mod id>/<asset> with its meta.json).
    fn custom_art<'a>(value:&'a serde_json::Value,out:&mut Vec<&'a str>){match value{
        serde_json::Value::String(s) if s.starts_with("mod:")=>out.push(s),
        serde_json::Value::Array(a)=>a.iter().for_each(|v|custom_art(v,out)),
        serde_json::Value::Object(o)=>o.values().for_each(|v|custom_art(v,out)),_=>{},
    }}
    let sent=|key:&str|crate::mod_assets::segments(key).is_some_and(|(owner,asset)|packages.iter().any(|p|p.id==owner&&p.assets.iter().any(|f|f.path==format!("assets/{asset}/meta.json"))));
    for (manifest,package) in manifests.iter().zip(packages){
        if let Some(icon)=manifest.icons.iter().find(|i|!package.assets.iter().any(|f|f.path==format!("assets/{i}"))){
            return Err(format!("{}: assets/{icon} isn't in the room's mod files",manifest.name));
        }
        if let Some((_,file))=manifest.shaders.iter().flat_map(|s|s.files()).find(|f|!package.assets.iter().any(|a|a.path==format!("assets/{}",f.1))){
            return Err(format!("{}: assets/{file} isn't in the room's mod files",manifest.name));
        }
    }
    for manifest in &manifests {for edit in &manifest.content {
        if let content::Edit::Script{module,present,..}=edit{
            if !present.is_none()&&manifest.api_version<2{return Err(format!("{}: a presentation module needs api_version 2",manifest.name));}
            for module in [module,&present.module]{
                if !module.is_empty()&&!packages.iter().any(|p|p.id==manifest.id&&p.assets.iter().any(|f|f.path==*module)){
                    return Err(format!("{}: {module} isn't in the room's mod files",manifest.name));
                }
            }
        }
        // Event scripts run inside the simulation on every player (no wall clock: rhai no_time;
        // widget buttons go through Action::ModEvent).
        if !matches!(edit,content::Edit::Menu{..}){
            let value=serde_json::to_value(edit).map_err(|e|e.to_string())?;let mut keys=Vec::new();custom_art(&value,&mut keys);
            if let Some(key)=keys.into_iter().find(|k|!sent(k)){return Err(format!("{} uses {key}, which isn't in the room's mod files",manifest.name));}
        }
    }}
    content::compile(json,&manifests.iter().collect::<Vec<_>>()).map(Some)
}

/// Called only while creating a fresh local Sandbox. Events and co-op never enter it.
pub fn apply_new_sandbox(root:&Path,game:&mut crate::game::Game,local:bool){
    // RustTD6 Utility: its in-game switches, fixed for this game as it starts (local only).
    game.utility_local=local;
    game.util_cash=local&&utility_on("infinite_cash");
    game.util_lives=local&&utility_on("infinite_lives");
    if !local||!game.sandbox{return;}
    let selected=enabled(root);if selected.is_empty(){return;}
    match Catalog::scan(&directory(root)).compile_with(&selected,&overrides(root)){
        Ok(rules)=>{
            rules.apply(local,game.sandbox,&mut game.cash,&mut game.lives);
            game.last_set_health=game.lives;
            eprintln!("mods: {} enabled; new local Sandbox cash={} lives={}",selected.len(),game.cash,game.lives);
        },
        Err(error)=>eprintln!("Mods not applied: {error}"),
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn a_mod_has_at_most_sixteen_scripts(){
        let with=|n:usize|{
            let scripts:Vec<_>=(0..n).map(|i|json!({"op":"script","id":format!("s{i}"),"source":"fn on_pop(ctx) { [] }"})).collect();
            Manifest::parse(&serde_json::to_vec(&json!({"api_version":1,"id":"many","name":"Many","version":"1.0","content":scripts})).unwrap())
        };
        with(16).unwrap();
        assert!(with(17).unwrap_err().contains("at most 16 scripts"));
    }
    fn manifest(id:&str)->serde_json::Value{json!({"api_version":1,"id":id,"name":"Practice","version":"1.0","on_new_sandbox":{"starting_cash":100000}})}
    #[test]
    fn infinite_cash_and_lives_top_up_each_step(){
        // (Needs the extracted game data, which CI doesn't have.)
        if !std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"),"/../local_extracted/game/game.json")).exists(){return;}
        let mut g=crate::game::tests_support::game();
        g.util_cash=true;g.util_lives=true;g.cash=5.0;g.lives=1.0;
        g.step();
        assert!(g.cash>=1e8&&g.lives>=999_000.0);
        let mut plain=crate::game::tests_support::game();plain.cash=5.0;plain.step();
        assert!(plain.cash<1e8);
    }
    #[test]
    fn utility_mod_ships_with_every_switch_off_and_saved_choices_win(){
        let m=Manifest::parse(BUNDLED_UTILITY).unwrap();
        assert_eq!(m.id,"rusttd6-utility");
        assert_eq!(m.utility.len(),UTILITY_SWITCHES.len());
        assert!(m.switches(&SwitchOverrides::new()).values().all(|on|!on));
        let mut saved=SwitchOverrides::new();
        saved.entry(m.id.clone()).or_default().insert("infinite_powers".into(),true);
        let on=m.switches(&saved);
        assert!(on["infinite_powers"]);assert!(!on["infinite_cash"]);
        let mut bad=manifest("odd");bad["utility"]=json!({"fly":true});
        assert!(Manifest::parse(bad.to_string().as_bytes()).unwrap_err().contains("Unknown utility switch"));
    }
    #[test]
    fn bundled_utility_replaces_an_older_install_and_keeps_a_current_one(){
        let base=std::env::temp_dir().join(format!("rusttd6-bundled-{}",std::process::id()));
        let root=base.join("local_extracted");let file=directory(&root).join("rusttd6-utility/mod.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut old:serde_json::Value=serde_json::from_slice(BUNDLED_UTILITY).unwrap();
        old["version"]=json!("1.0.0");old["utility"].as_object_mut().unwrap().remove("all_knowledge");
        std::fs::write(&file,old.to_string()).unwrap();
        install_bundled(&root);
        assert_eq!(std::fs::read(&file).unwrap(),BUNDLED_UTILITY);
        let mut same:serde_json::Value=serde_json::from_slice(BUNDLED_UTILITY).unwrap();same["name"]=json!("Mine");
        std::fs::write(&file,same.to_string()).unwrap();
        install_bundled(&root);
        assert!(String::from_utf8(std::fs::read(&file).unwrap()).unwrap().contains("Mine"));
        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn presentation_fields_are_optional_and_bounded(){
        let mut m=manifest("look");
        m["author"]=json!("Ada");m["icon"]=json!("art/icon.png");m["gallery"]=json!(["shots/one.png","two.png"]);m["accent"]=json!("teal");
        let parsed=Manifest::parse(m.to_string().as_bytes()).unwrap();
        assert_eq!((parsed.author.as_str(),parsed.gallery.len(),parsed.accent.as_deref()),("Ada",2,Some("teal")));
        for (key,value) in [("icon",json!("../escape.png")),("icon",json!("/abs.png")),("icon",json!("icon.jpg")),("gallery",json!(["ok.png","a/../b.png"])),
            ("accent",json!("chartreuse")),("author",json!("x".repeat(65))),("gallery",json!(vec!["a.png";MAX_GALLERY+1]))]{
            let mut bad=manifest("look");bad[key]=value;
            assert!(Manifest::parse(bad.to_string().as_bytes()).is_err(),"{key}");
        }
        assert!(art_path_ok("gallery/one.png")&&!art_path_ok("gallery/../one.png")&&!art_path_ok("./one.png"));
        // An author's setting label, line and section.
        let mut s=manifest("look");
        s["on_new_sandbox"]=json!({"starting_cash":650});
        s["settings"]=json!({"starting_cash":{"min":0,"max":1000,"step":50,"label":"Cash","description":"What you start with.","section":"Economy"}});
        let p=Manifest::parse(s.to_string().as_bytes()).unwrap();
        assert_eq!(p.settings.starting_cash.unwrap().section.as_deref(),Some("Economy"));
        s["settings"]["starting_cash"]["label"]=json!("");
        assert!(Manifest::parse(s.to_string().as_bytes()).is_err(),"empty label");
    }
    const CROSSPATHING:&[u8]=include_bytes!("../../mods/ultimate-crosspathing/mod.json");
    #[test]
    fn a_mods_own_settings_default_save_and_fill_its_content(){
        let m=Manifest::parse(CROSSPATHING).unwrap();
        assert!(m.uses_settings());
        assert_eq!(m.default_values()["max_tiers"],15.0);
        assert_eq!(m.settings.controls().iter().map(|(k,l,_)|(k.as_str(),l.as_str())).collect::<Vec<_>>(),[("max_tiers","Max Tiers"),("scrap_mode","Bloonscrapper Scrap Mode")]);
        let mut saved=Overrides::new();
        assert_eq!(m.resolved(&saved).unwrap().values["max_tiers"],15.0);
        saved.insert(m.id.clone(),json!({"max_tiers":9}));
        let rules=m.resolved(&saved).unwrap();assert_eq!(rules.get("max_tiers"),Some(9.0));
        assert_eq!(rules.saved(&m.settings),json!({"max_tiers":9.0,"scrap_mode":0.0}));
        let filled=m.with_settings(&rules.values).unwrap();assert!(!filled.uses_settings());
        let text=serde_json::to_string(&filled.content).unwrap();
        assert!(!text.contains("$setting"));assert!(text.contains(r#""max_total":9"#),"{text}");
        // Sent to a room, the filled copy reads back with nothing left to fill.
        let again=Manifest::parse(&serde_json::to_vec(&filled).unwrap()).unwrap();assert!(!again.uses_settings());
        // A saved value the setting no longer accepts, or an unknown one, asks for a reset.
        for bad in [json!({"max_tiers":20}),json!({"max_tiers":6}),json!({"tiers":9})]{
            saved.insert(m.id.clone(),bad.clone());
            assert!(m.resolved(&saved).unwrap_err().contains("Reset this mod's settings"),"{bad}");
        }
        assert!(m.with_settings(&BTreeMap::new()).unwrap_err().contains("Unknown setting"));
    }
    #[test]
    fn a_custom_matchs_mod_settings_apply_to_it_only(){
        // (Challenge::mod_settings: the match's copy over the player's own; nothing saved.)
        let m=Manifest::parse(CROSSPATHING).unwrap();
        let global=Overrides::from([(m.id.clone(),json!({"max_tiers":12}))]);
        let before=global.clone();
        let per_match=BTreeMap::from([(m.id.clone(),BTreeMap::from([("max_tiers".to_owned(),9.0)]))]);
        let o=match_overrides(&global,&per_match);
        assert_eq!(global,before,"the player's own settings stay as they were");
        let rules=m.resolved(&o).unwrap();assert_eq!(rules.get("max_tiers"),Some(9.0),"the match's value reaches it");
        let text=serde_json::to_string(&m.with_settings(&rules.values).unwrap().content).unwrap();
        assert!(text.contains(r#""max_total":9"#),"{text}");
        assert_eq!(m.resolved(&global).unwrap().get("max_tiers"),Some(12.0));
        // A key the match doesn't set keeps the player's; no match values: the player's as before.
        let o=match_overrides(&Overrides::from([(m.id.clone(),json!({"max_tiers":12,"scrap_mode":1}))]),&per_match);
        assert_eq!(o[&m.id],json!({"max_tiers":9.0,"scrap_mode":1}));
        assert_eq!(match_overrides(&global,&BTreeMap::new()),global);
    }
    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn a_custom_matchs_packages_carry_its_settings_and_leave_the_players(){
        let dir=std::env::temp_dir().join(format!("rrbtd6-match-settings-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&dir);
        let root=dir.join("data");std::fs::create_dir_all(root.join("game")).unwrap();
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json"),root.join("game/game.json")).unwrap();
        let folder=directory(&root).join("ultimate-crosspathing");std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.json"),CROSSPATHING).unwrap();
        let settings=json!({"mod_settings":{"ultimate-crosspathing":{"max_tiers":12}}}).to_string();
        std::fs::write(root.join("settings.json"),&settings).unwrap();
        let ids=["ultimate-crosspathing".to_owned()];
        let per_match=BTreeMap::from([(ids[0].clone(),BTreeMap::from([("max_tiers".to_owned(),9.0)]))]);
        let text=|p:&[rrbtd6_coop::ModPackage]|serde_json::to_string(&Manifest::parse(p[0].manifest.as_bytes()).unwrap().content).unwrap();
        assert!(text(&match_packages(&root,&ids,&per_match).unwrap()).contains(r#""max_total":9"#));
        assert!(text(&room_packages(&root,&ids).unwrap()).contains(r#""max_total":12"#),"a room without match values: the player's");
        assert_eq!(std::fs::read_to_string(root.join("settings.json")).unwrap(),settings,"settings.json untouched");
        let _=std::fs::remove_dir_all(&dir);
    }
    #[test]
    #[ignore = "requires locally extracted game data"]
    fn ultimate_crosspathing_lets_every_path_reach_five_on_the_real_data(){
        let json=std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),"/../local_extracted/game/game.json")).expect("game.json");
        let m=Manifest::parse(CROSSPATHING).unwrap();
        let game=|max:f64|{
            let m=m.with_settings(&BTreeMap::from([("max_tiers".to_owned(),max),("scrap_mode".to_owned(),0.)])).unwrap();
            let d:crate::data::GameData=serde_json::from_str(&content::compile(&json,&[&m]).unwrap()).unwrap();
            let mut g=crate::game::Game::new(d);g.cash=1e9;g
        };
        let dart=|g:&crate::game::Game|g.tower_defs.iter().position(|(d,_)|d=="DartMonkey").unwrap();
        let mut g=game(15.0);let def=dart(&g);let t=crate::game::tests_support::place_near(&mut g,def,400.0);
        for path in [0,0,0,0,1,1,1,2,2,2,0,1,1,2,2]{assert!(g.upgrade(t,path),"path {path}");}
        assert_eq!(g.towers[t].tiers, [5,5,5]);
        // The existing Paragon purchase remains available after the fifteenth upgrade.
        let paragon=&g.tower_tiers[def].as_ref().unwrap().paragon.as_ref().unwrap().name;
        assert_eq!(&g.next_upgrade(t,0).unwrap().0,paragon);
        for _ in 0..600{g.step();}
        // Max tiers 7 stops at seven upgrades in all.
        let mut g=game(7.0);let t=crate::game::tests_support::place_near(&mut g,def,400.0);
        for path in [0,0,0,0,1,1,1]{assert!(g.upgrade(t,path));}
        assert!((0..3).all(|p|g.next_upgrade(t,p).is_none()));
        // Without the mod, 5-2-0 is still the most.
        let mut g=crate::game::tests_support::game();let t=crate::game::tests_support::place_near(&mut g,def,400.0);
        for path in [0,0,0,0,0,1,1]{assert!(g.upgrade(t,path));}
        assert!((0..3).all(|p|g.next_upgrade(t,p).is_none()));
    }
    #[test]
    fn the_python_sdks_settings_and_rules_manifest_parses(){
        // What `mod.setting`, `mod.upgrade_rules` and `mod.generate_tiers` write (tools/tests/test_modsdk.py
        // builds this file from the docs' sample).
        let m=Manifest::parse(include_bytes!("../../tools/tests/data/open_paths_mod.json")).unwrap();
        assert!(m.uses_settings());
    }
    #[test]
    fn a_mods_own_settings_are_checked_with_clear_errors(){
        let base=||{let mut m=manifest("rules");m["on_new_sandbox"]=json!({});
            m["settings"]=json!({"paths":{"min":1,"max":3,"step":1,"default":3,"label":"Paths"}});
            m["content"]=json!([{"op":"upgrade_rules","max_paths":{"$setting":"paths"}}]);m};
        assert!(Manifest::parse(base().to_string().as_bytes()).is_ok());
        let cases:[(&str,fn(&mut serde_json::Value),&str);9]=[
            ("no default",|m|{m["settings"]["paths"].as_object_mut().unwrap().remove("default");},"default"),
            ("no label",|m|{m["settings"]["paths"].as_object_mut().unwrap().remove("label");},"label"),
            ("bad name",|m|{let v=m["settings"]["paths"].take();m["settings"]=json!({"Paths!":v});
                m["content"][0]["max_paths"]=json!({"$setting":"Paths!"});},"name"),
            ("undefined ref",|m|m["content"][0]["max_paths"]=json!({"$setting":"lanes"}),"doesn't define"),
            ("default out of range",|m|m["settings"]["paths"]["default"]=json!(4),"default"),
            ("range past the field",|m|m["settings"]["paths"]["max"]=json!(4),"max_paths must be a whole number from 1 to 3"),
            ("step",|m|m["settings"]["paths"]["step"]=json!(5),"step"),
            ("sandbox value",|m|m["on_new_sandbox"]=json!({"paths":2}),""),
            ("built-in default",|m|{m["on_new_sandbox"]=json!({"starting_cash":100});
                m["settings"]["starting_cash"]=json!({"min":0,"max":1000,"step":100,"default":100});},"default"),
        ];
        for (name,change,expect) in cases{
            let mut m=base();change(&mut m);
            let err=Manifest::parse(m.to_string().as_bytes()).expect_err(name);
            assert!(err.contains(expect),"{name}: {err}");
        }
    }
    #[test]
    fn rejects_unknown_api_fields_invalid_ids_and_rules(){
        let mut two=manifest("practice");two["api_version"]=json!(2);
        assert_eq!(Manifest::parse(&serde_json::to_vec(&two).unwrap()).unwrap().api_version,2);
        for key in ["api","id","negative","fractional","too_large","unknown"]{
            let mut m=manifest("practice");
            match key{"api"=>m["api_version"]=json!(3),"id"=>m["id"]=json!("../escape"),"negative"=>m["on_new_sandbox"]["starting_cash"]=json!(-1),
                "fractional"=>m["on_new_sandbox"]["starting_lives"]=json!(1.5),"too_large"=>m["on_new_sandbox"]["starting_cash"]=json!(1e13),_=>m["on_tick"]=json!({})}
            assert!(Manifest::parse(&serde_json::to_vec(&m).unwrap()).is_err(),"{key}");
        }
    }
    #[test]
    fn dependencies_reorder_enabled_mods_and_reject_missing_or_cyclic_sets() {
        let build = |id, requires: &[&str]| {
            let mut value = manifest(id);
            value["requires"] = json!(requires);
            Manifest::parse(value.to_string().as_bytes()).unwrap()
        };
        let addon = build("addon", &["framework"]);
        let framework = build("framework", &["common"]);
        let common = build("common", &[]);
        let unrelated = build("unrelated", &[]);
        let ordered = dependency_order(&[&addon, &unrelated, &framework, &common]).unwrap();
        assert_eq!(ordered.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["unrelated", "common", "framework", "addon"]);
        assert!(dependency_order(&[&addon]).unwrap_err().contains("requires mod 'framework'"));
        let cycle = build("common", &["addon"]);
        assert!(dependency_order(&[&addon, &framework, &cycle]).unwrap_err().contains("Circular"));

        let package = rrbtd6_coop::ModPackage::with_assets(serde_json::to_string(&addon).unwrap(), vec![]).unwrap();
        assert!(room_json("{}", &[package]).unwrap_err().contains("requires mod 'framework'"));
        for bad in [json!(["addon"]), json!(["Framework"]), json!(["framework", "framework"])] {
            let mut value = manifest("addon");
            value["requires"] = bad;
            assert!(Manifest::parse(value.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    fn optional_ordering_and_conflicts_use_only_enabled_mods() {
        let make = |id, fields: serde_json::Value| {
            let mut value = manifest(id);
            value.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
            Manifest::parse(value.to_string().as_bytes()).unwrap()
        };
        let patch = make("patch", json!({"load_after": ["base"], "conflicts": ["alternative"]}));
        let base_mod = make("base", json!({}));
        let alternative = make("alternative", json!({}));
        let unrelated = make("unrelated", json!({}));
        let order = |mods: &[&Manifest]| dependency_order(mods)
            .map(|mods| mods.iter().map(|m| m.id.clone()).collect::<Vec<_>>());

        assert_eq!(order(&[&patch]).unwrap(), ["patch"]);
        assert_eq!(order(&[&patch, &unrelated, &base_mod]).unwrap(), ["unrelated", "base", "patch"]);
        for set in [[&alternative, &patch], [&patch, &alternative]] {
            let error = order(&set).unwrap_err();
            assert!(error.contains("'patch' conflicts with 'alternative'"));
            let packages = set.map(|m| rrbtd6_coop::ModPackage::with_assets(
                serde_json::to_string(m).unwrap(), vec![]).unwrap());
            assert!(room_json("{}", &packages).unwrap_err().contains("conflicts with"));
        }
        let cycle = make("base", json!({"requires": ["patch"]}));
        assert!(order(&[&patch, &cycle]).unwrap_err().contains("Circular"));
        for fields in [json!({"load_after": ["bad", "bad"]}), json!({"conflicts": ["patch"]}),
            json!({"requires": ["base"], "conflicts": ["base"]})] {
            let mut value = manifest("patch");
            value.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
            assert!(Manifest::parse(value.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    #[ignore = "requires locally extracted game data"]
    fn room_ordering_runs_base_before_addon_content() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let original = std::fs::read_to_string(root.join("game/game.json")).unwrap();
        let mut framework = manifest("framework");
        framework["content"] = json!([{"op": "set", "path": "/start/cash", "value": 780.0}]);
        let package = |m: &serde_json::Value| rrbtd6_coop::ModPackage::with_assets(m.to_string(), vec![]).unwrap();
        for field in ["requires", "load_after"] {
            let mut addon = manifest("addon");
            addon[field] = json!(["framework"]);
            addon["content"] = json!([{"op": "copy", "from": "/start/cash", "path": "/start/lives"}]);
            let compiled = room_json(&original, &[package(&addon), package(&framework)]).unwrap().unwrap();
            let game: serde_json::Value = serde_json::from_str(&compiled).unwrap();
            assert_eq!(game["start"]["lives"].as_f64(), Some(780.0), "{field}");
            if field == "load_after" {
                let compiled = room_json(&original, &[package(&addon)]).unwrap().unwrap();
                let game: serde_json::Value = serde_json::from_str(&compiled).unwrap();
                assert_eq!(game["start"]["lives"], game["start"]["cash"]);
            }
        }
    }

    #[test]
    fn disabled_mods_do_nothing_conflicts_and_missing_ids_are_reported(){
        let make=|id:&str|Entry{folder:id.into(),manifest:Manifest::parse(&serde_json::to_vec(&manifest(id)).unwrap())};
        let c=Catalog{entries:vec![make("a"),make("b")]};
        assert_eq!(c.compile(&HashSet::new()).unwrap(),SandboxRules::default());
        assert_eq!(c.compile(&HashSet::from(["a".into()])).unwrap().starting_cash,Some(100000.0));
        assert!(c.compile(&HashSet::from(["a".into(),"b".into()])).is_err());
        assert!(c.compile(&HashSet::from(["missing".into()])).is_err());
    }
    #[test]
    fn hook_only_changes_new_local_sandbox_values(){
        let rules=SandboxRules{starting_cash:Some(100000.0),starting_lives:Some(200.0),..Default::default()};
        for (local,sandbox) in [(false,false),(false,true),(true,false),(true,true)]{
            let (mut cash,mut lives)=(650.0,100.0);rules.apply(local,sandbox,&mut cash,&mut lives);
            assert_eq!((cash,lives),if local&&sandbox{(100000.0,200.0)}else{(650.0,100.0)});
        }
        let (mut cash,mut lives)=(650.0,100.0);
        SandboxRules{starting_cash:Some(42.0),..Default::default()}.apply(true,true,&mut cash,&mut lives);
        assert_eq!((cash,lives),(42.0,100.0));
    }

    fn configurable()->Manifest {
        Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap()
    }
    #[test]
    fn mod_settings_use_one_resolver_for_preview_and_runtime_and_reset_to_defaults(){
        let m=configurable();let enabled=HashSet::from([m.id.clone()]);
        let mut saved=Overrides::from([(m.id.clone(),json!({"starting_cash":120000,"starting_lives":321}))]);
        let expected=m.resolved(&saved).unwrap();
        let catalog=Catalog{entries:vec![Entry{folder:"practice".into(),manifest:Ok(m.clone())}]};
        assert_eq!(catalog.compile_with(&enabled,&saved).unwrap(),expected);
        assert_eq!(expected,SandboxRules{starting_cash:Some(120000.0),starting_lives:Some(321.0),..Default::default()});
        let roundtrip:Overrides=serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(m.resolved(&roundtrip).unwrap(),expected);
        saved.remove(&m.id);assert_eq!(m.resolved(&saved).unwrap(),m.on_new_sandbox);
    }
    #[test]
    fn mod_settings_reject_invalid_definitions_and_stale_overrides(){
        for settings in [json!({"starting_cash":{"min":0,"max":1000000,"step":0}}),
            json!({"starting_cash":{"min":0,"max":999999,"step":10000}}),
            json!({"starting_lives":{"min":0,"max":1000,"step":1}}),
            json!({"starting_lives":{"min":1,"max":1000,"step":1}}),
            json!({"damage":{"min":0,"max":10,"step":1}})] {
            let mut v=manifest("practice");v["settings"]=settings;
            assert!(Manifest::parse(&serde_json::to_vec(&v).unwrap()).is_err());
        }
        let m=configurable();
        for saved in [json!({"starting_cash":100001}),json!({"starting_lives":0}),json!({"damage":2}),json!({"starting_cash":"oops"})] {
            let overrides=Overrides::from([(m.id.clone(),saved)]);
            assert!(m.resolved(&overrides).is_err());
            let c=Catalog{entries:vec![Entry{folder:"practice".into(),manifest:Ok(m.clone())}]};
            assert_eq!(c.compile_with(&HashSet::new(),&overrides).unwrap(),SandboxRules::default());
        }
        assert_eq!(m.settings.starting_cash.as_ref().unwrap().adjust(0.0,-1.0),0.0);
        assert_eq!(m.settings.starting_lives.as_ref().unwrap().adjust(1000.0,1.0),1000.0);
    }
    #[test]
    fn a_mod_folder_is_under_10_mib_in_all(){
        let dir=std::env::temp_dir().join(format!("rusttd6-size-test-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&dir);
        let folder=dir.join("big");std::fs::create_dir_all(folder.join("assets/scripts")).unwrap();std::fs::create_dir_all(folder.join("target")).unwrap();
        let manifest=serde_json::to_vec(&manifest("big")).unwrap();
        std::fs::write(folder.join("mod.json"),&manifest).unwrap();
        // Build output the loader never reads isn't counted.
        std::fs::write(folder.join("target/junk.bin"),vec![0u8;(MAX_MOD_BYTES as usize)*2]).unwrap();
        // Just under: the manifest and the resources together are MAX_MOD_BYTES - 1.
        let room=MAX_MOD_BYTES as usize-1-manifest.len();
        std::fs::write(folder.join("assets/scripts/a.wasm"),vec![0u8;room]).unwrap();
        assert!(Catalog::scan(&dir).entries[0].manifest.is_ok());
        // One more byte reaches the limit, which is refused.
        std::fs::write(folder.join("assets/scripts/a.wasm"),vec![0u8;room+1]).unwrap();
        assert_eq!(Catalog::scan(&dir).entries[0].manifest.as_ref().unwrap_err(),MOD_TOO_BIG);
        let _=std::fs::remove_dir_all(&dir);
    }
    /// SPIKE presentation layer: a room mod's presentation module travels with it (its file is in
    /// the package's assets beside the sim module), and a room that lacks it is refused.
    #[test]
    fn room_packages_carry_the_presentation_module(){
        let out=std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"),"/../tools/mod_examples/predict-walk/out"));
        if !out.join("assets/scripts/walk.present.wasm").is_file(){eprintln!("SKIPPED: predict-walk not packaged (modsdk.py build)");return;}
        let dir=std::env::temp_dir().join(format!("rusttd6-present-room-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&dir);
        let folder=dir.join("mods/predict-walk/assets/scripts");std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(out.join("mod.json"),dir.join("mods/predict-walk/mod.json")).unwrap();
        for f in ["walk.wasm","walk.present.wasm"]{std::fs::copy(out.join("assets/scripts").join(f),folder.join(f)).unwrap();}
        let root=dir.join("local_extracted");std::fs::create_dir_all(&root).unwrap();
        // (Room validation reads the base game data.)
        let game=std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"),"/../local_extracted/game"));
        if !game.join("game.json").is_file(){eprintln!("SKIPPED: no locally extracted game data");let _=std::fs::remove_dir_all(&dir);return;}
        #[cfg(not(unix))] {eprintln!("SKIPPED: needs a symlink");let _=std::fs::remove_dir_all(&dir);return;}
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(game,root.join("game")).unwrap();
            let (packages,_)=room_packages_with_assets(&root,&["predict-walk".into()]).unwrap();
            let paths:Vec<&str>=packages[0].assets.iter().map(|f|f.path.as_str()).collect();
            assert!(paths.contains(&"assets/scripts/walk.wasm")&&paths.contains(&"assets/scripts/walk.present.wasm"),"{paths:?}");
            let _=std::fs::remove_dir_all(&dir);
        }
    }
    #[test]
    fn duplicate_ids_are_all_rejected(){
        let dir=std::env::temp_dir().join(format!("rusttd6-mod-test-{}",std::process::id()));
        for name in ["one","two"]{let p=dir.join(name);std::fs::create_dir_all(&p).unwrap();std::fs::write(p.join("mod.json"),serde_json::to_vec(&manifest("duplicate")).unwrap()).unwrap();}
        let catalog=Catalog::scan(&dir);assert_eq!(catalog.entries.len(),2);assert!(catalog.entries.iter().all(|e|e.manifest.is_err()));
        for name in ["one","two"]{std::fs::remove_file(dir.join(name).join("mod.json")).unwrap();std::fs::remove_dir(dir.join(name)).unwrap();}std::fs::remove_dir(dir).unwrap();
    }
}
#[cfg(test)]
mod encoding_tests {
    use super::*;
    const GOOD: &str = r#"{"api_version":1,"id":"practice","name":"Präctice","version":"1.0"}"#;
    #[test]
    fn a_manifest_saved_in_the_wrong_encoding_says_how_to_fix_it() {
        assert_eq!(Manifest::parse(GOOD.as_bytes()).unwrap().id, "practice");
        let with_accent = GOOD.replace("\\u00e4", "\u{e4}");
        assert_eq!(Manifest::parse(with_accent.as_bytes()).unwrap().name, "Pr\u{e4}ctice");
        let bom = [&[0xEF, 0xBB, 0xBF][..], GOOD.as_bytes()].concat();
        let utf16 = |bom: &[u8], big: bool| -> Vec<u8> {
            bom.iter().copied().chain(GOOD.encode_utf16().flat_map(|u| if big { u.to_be_bytes() } else { u.to_le_bytes() })).collect()
        };
        let latin1: Vec<u8> = with_accent.chars().map(|c| c as u8).collect();
        for (bytes, want) in [
            (bom, "byte order mark"),
            (utf16(&[0xFF, 0xFE], false), "UTF-16"),
            (utf16(&[0xFE, 0xFF], true), "UTF-16"),
            (utf16(&[], false), "UTF-16"),
            (utf16(&[], true), "UTF-16"),
            (latin1, "isn't UTF-8"),
            (Vec::new(), "is empty"),
            (b" \r\n\t".to_vec(), "is empty"),
        ] {
            let error = Manifest::parse(&bytes).err().unwrap_or_else(|| panic!("{want}: parsed"));
            assert!(error.contains(want), "{want}: {error}");
        }
        // (Ordinary JSON mistakes keep the reader's line and column.)
        let error = Manifest::parse(b"{\"api_version\":1,").err().unwrap();
        assert!(error.starts_with("Invalid manifest:") && error.contains("line 1"), "{error}");
    }
    #[test]
    fn the_mods_screen_gets_the_encoding_message() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-mod-encoding-{}", std::process::id()));
        let folder = dir.join("practice");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.json"), [&[0xEF, 0xBB, 0xBF][..], GOOD.as_bytes()].concat()).unwrap();
        let catalog = Catalog::scan(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(catalog.entries.len(), 1);
        assert!(catalog.entries[0].manifest.as_ref().err().is_some_and(|e| e.contains("byte order mark")));
    }
}

//! Portable local identity and cosmetic progression. Nothing is uploaded.
use std::{path::Path, sync::{Mutex,OnceLock}};
use serde::{Serialize,Deserialize};
use serde_json::{Value,json};

#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    pub name:String, pub avatar:String, pub banner:String,
    /// The hashes of the player's custom avatar / banner pictures (custom_picture.rs), empty when none; `avatar` / `banner` name one when it is in use.
    pub custom_avatar:String, pub custom_banner:String,
    pub visible_stats:std::collections::BTreeMap<String,bool>,
    /// ProfileModel.xp: account XP up to the last rank's total (RankInfo, 180,000,000); the rest
    /// goes to veteran_xp (Btd6Player.GainPlayerXP).
    pub experience:f64, pub maps:Value,
    /// ProfileModel.rank (1..=155), veteranRank (from 1 at rank 155) and veteranXp.
    pub rank:u32, pub veteran_rank:u32, pub veteran_xp:f64,
    /// ProfileModel.knowledgePoints: unspent points (each "Knowledge" rank reward adds one,
    /// AcquireKnowledge spends one).
    pub knowledge_points:u64,
    /// Rank, veteran rank and knowledge points set from the XP once (profiles from before ranks
    /// followed the game's RankInfo).
    pub ranks_migrated:bool,
    pub wins:u64,pub losses:u64,pub highest_round:usize,pub revision:u64,
    /// Trophies from before Monkey Money replaced them (moved into monkey_money once).
    pub trophies:u64,
    /// Monkey Money (DEVIATIONS.md): the game's reward for each win, spent on Powers and on Monkey
    /// Knowledge's prices; money_earned is everything ever won.
    pub monkey_money:u64,
    pub money_earned:u64,
    pub money_migrated:bool,
    /// The starting gift (DEVIATIONS.md): STARTER_MONEY Monkey Money, given once (a new profile
    /// starts with it, an older one gets it on its next load). Not counted in money_earned.
    pub starter_money:bool,
    /// Trophy Store items' flags, by wallet id: (enabled, favourite). Every item is owned.
    pub trophy_items:std::collections::BTreeMap<String,(bool,bool)>,
    /// Powers bought with Monkey Money, and how many are held.
    pub powers:std::collections::BTreeMap<String,u64>,
    /// Monkey Knowledge learned (a knowledge point each, from rank levels).
    pub knowledge:std::collections::BTreeSet<String>,
    /// Knowledge switched off (the panel's tick, ProfileModel.disabledKnowledge): learned (or, with
    /// All Monkey Knowledge, given) but not played with.
    pub knowledge_off:std::collections::BTreeSet<String>,
    /// ProfileModel.knowledgeDisabled: Disable All Monkey Knowledge toggle (KnowledgeMainUI).
    pub knowledge_disabled:bool,
    /// Named Monkeys (docs/dev/NAMED_MONKEYS.md, ProfileModel.namedMonkeyNames): the names given,
    /// by key ("DartMonkey1"); a base tower's key without one is its own name.
    pub monkey_names:std::collections::BTreeMap<String,String>,
    /// Each named monkey's lifetime stats (NamedMonkeyStats' fields: timesPlaced, totalPopCount...),
    /// by key (base towers' "DartMonkey1", heroes' English skin name).
    pub named_stats:std::collections::BTreeMap<String,std::collections::BTreeMap<String,u64>>,
    /// ProfileModel.continuesUsed: the first Continue ever is free.
    pub continues_used:u64,
    /// ProfileModel.instaTowers: by base tower id, each tier combination ever collected
    /// (InstaTowerModel; entries are never removed, a used-up one stays at quantity 0).
    pub insta_towers:std::collections::BTreeMap<String,Vec<InstaTower>>,
}
/// InstaTowerModel: one tier combination of a tower and how many are held.
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct InstaTower{pub tiers:[u8;3],pub quantity:u64,pub is_new:bool,pub new_to_collection:bool,pub has_collection:bool}
impl Default for Profile {
    fn default()->Self{Self{experience:0.0,rank:1,veteran_rank:0,veteran_xp:0.0,knowledge_points:0,ranks_migrated:false,maps:json!({}),visible_stats:Default::default(),name:"Player".into(),avatar:"ProfileAvatar01".into(),banner:"BannerDefault".into(),custom_avatar:String::new(),custom_banner:String::new(),wins:0,losses:0,highest_round:0,revision:1,trophies:0,monkey_money:0,money_earned:0,money_migrated:false,starter_money:false,trophy_items:Default::default(),powers:Default::default(),knowledge:Default::default(),knowledge_off:Default::default(),knowledge_disabled:false,monkey_names:Default::default(),named_stats:Default::default(),continues_used:0,insta_towers:Default::default()}}
}
/// Monkey Money every player starts with (DEVIATIONS.md).
pub(crate) const STARTER_MONEY:u64=5000;
static LOCAL:OnceLock<Mutex<Profile>>=OnceLock::new();
fn state(root:&Path)->&'static Mutex<Profile>{LOCAL.get_or_init(||Mutex::new(load(root)))}
/// A profile file's contents; None when it is missing or damaged (cut short, not a profile).
fn read(path:&Path)->Option<Profile>{serde_json::from_slice(&std::fs::read(path).ok()?).ok()}
/// local-profile.json is there but can't be read: a copy is kept as local-profile.damaged.json
/// (the next save replaces the file itself), and the log says what the game went on with.
fn set_aside(root:&Path,using:&str){
    let kept=std::fs::copy(root.join("local-profile.json"),root.join("local-profile.damaged.json")).is_ok();
    eprintln!("local-profile.json is damaged; using {using}.{}",if kept{" The damaged file is kept as local-profile.damaged.json."}else{""});
}
fn load(root:&Path)->Profile {
    // The saved profile; else the one before its last change; else a change that was fully
    // written but never put in place (save: the temporary file is complete before the rename).
    let files=[("local-profile.json","it"),("local-profile.backup.json","the profile from before the last change"),("local-profile.tmp","the last change, which was written but not put in place")];
    for (i,(file,what)) in files.into_iter().enumerate() {
        {
            if let Some(mut profile)=read(&root.join(file)){
                if i>0&&root.join("local-profile.json").exists(){set_aside(root,what);}
                migrate(&mut profile,ranks(root));
                return profile;
            }
        }
    }
    if root.join("local-profile.json").exists(){set_aside(root,"a new profile, as no earlier one could be read");}
    let mut profile=Profile::default();
    starter_gift(&mut profile);
    migrate_ranks(&mut profile,ranks(root));
    if let Ok(bytes)=std::fs::read(root.join("player-name.json")) {
        if let Ok(seed)=serde_json::from_slice::<Value>(&bytes) {
            if let Some(name)=seed["name"].as_str().filter(|n|valid_name(n)){profile.name=name.trim().to_owned();}
        }
    }
    profile
}
/// The starting gift, once per profile (a new one, or one made before the gift existed). The flag
/// defaults to false, so an older file without it gets the gift.
/// A saved profile brought up to this version, each step once (its flag says it's done): trophies
/// into Monkey Money, the starting gift, ranks from the XP. (docs/dev/SAVE_FORMATS.md)
pub(crate) fn migrate(profile:&mut Profile,ranks:&Ranks){
    // A profile from when wins gave trophies: their Monkey Money worth, once.
    if !profile.money_migrated {
        let money=(profile.trophies as f64*7.5).round() as u64;
        profile.monkey_money=profile.monkey_money.saturating_add(money);
        profile.money_earned=profile.money_earned.saturating_add(money);
        profile.trophies=0;profile.money_migrated=true;
    }
    starter_gift(profile);
    migrate_ranks(profile,ranks);
}
fn starter_gift(profile:&mut Profile){
    if !profile.starter_money {
        profile.monkey_money=profile.monkey_money.saturating_add(STARTER_MONEY);
        profile.starter_money=true;
    }
}
/// Every Monkey Knowledge item (ui/runtime/knowledge_items.json).
pub(crate) fn all_knowledge(root:&Path)->std::collections::BTreeSet<String>{
    ALL_KNOWLEDGE.get_or_init(||std::fs::read_to_string(root.join("ui/runtime/knowledge_items.json")).ok()
        .and_then(|t|serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default()
        .iter().filter_map(|v|v["id"].as_str().map(str::to_owned)).collect()).clone()
}
static ALL_KNOWLEDGE:OnceLock<std::collections::BTreeSet<String>>=OnceLock::new();
/// The knowledge the Knowledge screen shows as learned: every item while RustTD6 Utility's All
/// Monkey Knowledge is on (turning it off goes back to what was earned), else the learned ones.
fn shown_knowledge(p:&Profile)->std::collections::BTreeSet<String>{
    match ALL_KNOWLEDGE.get().filter(|_|crate::modding::utility_on("all_knowledge")) {
        Some(all)=>all.clone(),
        None=>p.knowledge.clone(),
    }
}
/// The panel's tick: switches a learned (or given) item off or back on. False when it isn't one.
pub(crate) fn toggle_knowledge(root:&Path,id:&str)->bool{
    let _=all_knowledge(root);
    if !shown_knowledge(&get(root)).contains(id){return false;}
    update(root,|p|{if !p.knowledge_off.remove(id){p.knowledge_off.insert(id.to_owned());}}).is_ok()
}
/// Enable/Disable All Monkey Knowledge toggle (KnowledgeMainUI -> ProfileModel.knowledgeDisabled).
pub(crate) fn toggle_all_knowledge(root:&Path)->bool{
    update(root,|p|p.knowledge_disabled=!p.knowledge_disabled).is_ok()
}
/// The knowledge a single-player game plays with: the learned items, or every item with RustTD6
/// Utility's All Monkey Knowledge.
pub(crate) fn playing_knowledge(root:&Path)->std::collections::BTreeSet<String>{
    let p=get(root);
    if p.knowledge_disabled{return Default::default();}
    let all=if crate::modding::utility_on("all_knowledge"){all_knowledge(root)}else{p.knowledge.clone()};
    // (Items switched off at the Knowledge panel's tick aren't played with.)
    all.into_iter().filter(|k|!p.knowledge_off.contains(k)).collect()
}
pub(crate) fn get(root:&Path)->Profile{state(root).lock().unwrap_or_else(|e|e.into_inner()).clone()}
pub(crate) fn update(root:&Path,change:impl FnOnce(&mut Profile))->Result<(),String>{
    let mut current=state(root).lock().unwrap_or_else(|e|e.into_inner());
    let mut next=current.clone();change(&mut next);next.revision+=1;
    save(root,&next).map_err(|_|"Could not save the local profile. Your previous profile is unchanged.".to_owned())?;
    *current=next;Ok(())
}
fn save(root:&Path,profile:&Profile)->std::io::Result<()> {
    let file=root.join("local-profile.json");let temporary=root.join("local-profile.tmp");
    let bytes=serde_json::to_vec_pretty(profile)?;
    let saved=(||{
        {use std::io::Write;let mut output=std::fs::File::create(&temporary)?;output.write_all(&bytes)?;output.sync_all()?;}
        // (Only a readable profile: a damaged file must never replace the good backup, or a crash
        // before the rename below would leave no profile at all. The backup goes through its own
        // temporary file too, so a disk that fills up mid-copy leaves the old backup whole.)
        if let Ok(old)=std::fs::read(&file)&&serde_json::from_slice::<Profile>(&old).is_ok(){
            crate::save_file::write(&root.join("local-profile.backup.json"),&old)?;
        }
        std::fs::rename(&temporary,&file)
    })();
    // (A save that failed was reported as not made: no half-written or unused change is left
    // for a later start to pick up.)
    if saved.is_err(){let _=std::fs::remove_file(&temporary);}
    saved
}
/// Writes the profile in use to local-profile.json (a new one is only in memory until its first
/// change), so a backup has it.
pub(crate) fn save_current(root:&Path)->std::io::Result<()>{save(root,&get(root))}
/// A restored backup's profile, saved as any change is (the old file kept as
/// local-profile.backup.json).
pub(crate) fn write(root:&Path,profile:&Profile)->std::io::Result<()>{save(root,profile)}
/// Loads the profile again as a start would (after a restore).
pub(crate) fn reload(root:&Path){if let Some(current)=LOCAL.get(){*current.lock().unwrap_or_else(|e|e.into_inner())=load(root);}}
pub(crate) fn rename(root:&Path,name:&str)->Result<(),String>{
    let name=name.trim();
    if !valid_name(name){return Err("Use a name with 1–24 characters.".into());}
    update(root,|p|p.name=name.to_owned())
}
fn valid_name(name:&str)->bool { !name.trim().is_empty()&&name.chars().count()<=24&&!name.chars().any(char::is_control) }
pub(crate) fn reset(root:&Path)->Result<(),String>{
    update(root,reset_progress)
}
fn reset_progress(p:&mut Profile){let name=p.name.clone();let revision=p.revision;*p=Profile{name,revision,..Default::default()};}
pub(crate) fn map_id(root:&Path,key:&str)->String {
    std::fs::read(root.join("ui/mapset.json")).ok().and_then(|b|serde_json::from_slice::<Vec<Value>>(&b).ok())
        .and_then(|rows|rows.into_iter().filter_map(|r|r["id"].as_str().map(str::to_owned)).find(|id|crate::frontend::map_key(id)==key))
        .unwrap_or_else(||key.to_owned())
}
/// Native mode medals are local mementos, including runs with mods. Custom modes have separate IDs.
fn medal_mode(mode:&str)->Option<(&str,&str,&str)> {
    Some(match mode {
        "Easy"=>("Easy","Standard","Easy"),"Medium"=>("Medium","Standard","Medium"),"Hard"=>("Hard","Standard","Hard"),
        "Impoppable"=>("Hard","Impoppable","Impoppable"),"CHIMPS"=>("Hard","Clicks","CHIMPS"),
        other=>{let (difficulty,variant)=other.split_once(' ')?;
            if !matches!((difficulty,variant),("Easy","PrimaryOnly"|"Deflation")|("Medium","MilitaryOnly"|"Apopalypse"|"Reverse")|("Hard","MagicOnly"|"DoubleMoabHealth"|"HalfCash"|"AlternateBloonsRounds")){return None;}
            (difficulty,variant,variant)
        }
    })
}
/// The best co-op medal and how many (PlayerInfoExtensions.CreatePlayerInfo:
/// MapInfoManager.GetBestDifficultyReached(coop) and GetCoopIndexForDifficulty): Easy, Medium or
/// Hard by co-op games completed on that difficulty across maps (each mode's two completion
/// counts), the last with any; at Hard, black CHIMPS first, then Impoppable
/// (CheckBestMedalForImpoppableSubModes). Index: 0 Easy .. 3 Impoppable, 5 CHIMPS black.
pub(crate) fn coop_medal(p:&Profile)->(u8,u32){
    let maps:Vec<&Value>=p.maps.as_object().into_iter().flatten().map(|(_,m)|m).collect();
    let coop_modes=|map:&&Value,difficulty:&str|->Vec<u64>{map["difficult"][difficulty]["coopModes"].as_object().into_iter().flatten().filter_map(|(_,v)|v.as_u64()).collect()};
    let completed=|packed:u64|((packed>>20)&0xffff)+((packed>>36)&0xffff);
    let count=|difficulty:&str|->u32{maps.iter().map(|m|coop_modes(m,difficulty).into_iter().map(completed).sum::<u64>()).sum::<u64>().min(u32::MAX as u64) as u32};
    let mut best=(0u8,0u32);
    for (i,difficulty) in ["Easy","Medium","Hard"].iter().enumerate(){let n=count(difficulty);if n>0{best=(i as u8,n);}}
    if best.0==2{
        let modes=|variant:&str|->Vec<u64>{maps.iter().flat_map(|m|m["difficult"].as_object().into_iter().flatten().filter_map(|(_,d)|d["coopModes"][variant].as_u64())).collect()};
        let black=modes("Clicks").into_iter().filter(|&v|(v>>20)&0xffff>0&&v&8!=0).count() as u32;
        if black>0{return (5,black);}
        let impoppable=modes("Impoppable").into_iter().filter(|&v|(v>>20)&0xffff>0).count() as u32;
        if impoppable>0{return (3,impoppable);}
    }
    best
}
/// A Power's price: its Monkey Money cost, as the game sells it.
pub(crate) fn power_price(cost:i64)->u64{cost.max(0) as u64}
/// A Monkey Knowledge's Monkey Money price (most have none; each also takes a knowledge point).
pub(crate) fn knowledge_price(cost:i64)->u64{cost.max(0) as u64}
/// Knowledge points to spend (ProfileModel.knowledgePoints).
pub(crate) fn knowledge_points(p:&Profile)->u64{p.knowledge_points}
/// RustTD6 Utility's Infinite Monkey Money (mods/rusttd6-utility): purchases cost nothing.
fn free_money()->bool{crate::modding::utility_on("infinite_monkey_money")}
pub(crate) fn buy_power(root:&Path,id:&str,price:u64)->bool{
    let price=if free_money(){0}else{price};
    if get(root).monkey_money<price{return false;}
    update(root,|p|{p.monkey_money-=price;*p.powers.entry(id.to_owned()).or_insert(0)+=1;}).is_ok()
}
/// The Defeat screen's Continue (UnityToSimulation.ContinueAction_Impl, the presser's side): free
/// when continuesUsed is 0, else Btd6Player.SpendMonkeyMoney(price); continuesUsed += 1.
/// False (nothing paid) without the Monkey Money.
pub(crate) fn pay_continue(root:&Path,price:u64)->bool{
    let p=get(root);let price=if p.continues_used==0||free_money()||crate::modding::utility_on("free_continues"){0}else{price};
    if p.monkey_money<price{return false;}
    update(root,|p|{p.monkey_money-=price;p.continues_used+=1;}).is_ok()
}
/// Whether the next Continue is the free first one (its popup says so: FirstTimeContinue).
pub(crate) fn free_continue(root:&Path)->bool{get(root).continues_used==0||free_money()||crate::modding::utility_on("free_continues")}
pub(crate) fn buy_knowledge(root:&Path,id:&str,price:u64)->bool{
    let p=get(root);
    let price=if free_money(){0}else{price};
    // (Unlimited Knowledge Points: no point needed; RustTD6 Utility.)
    let points=crate::modding::utility_on("unlimited_knowledge")||knowledge_points(&p)>0;
    if p.knowledge.contains(id)||!points||p.monkey_money<price{return false;}
    let free=crate::modding::utility_on("unlimited_knowledge");
    update(root,|p|{p.monkey_money-=price;p.knowledge.insert(id.to_owned());if !free{p.knowledge_points=p.knowledge_points.saturating_sub(1);}}).is_ok()
}
/// The Monkey Money for a win: the game's for the difficulty and mode (MapInfoManager's 75 / 125 /
/// 200, 300 for Impoppable and CHIMPS) times the map tier + 1 (beginner 0 .. expert 3), a fifth on a
/// replay.
pub(crate) fn money_reward(p:&Profile,map:&str,mode:&str,coop:bool,tier:usize)->u64{
    let Some((difficulty,variant,_))=medal_mode(mode) else{return 0};
    let base=match (difficulty,variant){("Hard","Impoppable"|"Clicks")=>300.0,("Hard",_)=>200.0,("Medium",_)=>125.0,_=>75.0};
    let packed=p.maps[map]["difficult"][difficulty][if coop{"coopModes"}else{"modes"}][variant].as_u64().unwrap_or(0);
    let first=((packed>>20)&65535)+((packed>>36)&65535)==0;
    (base*(tier.min(3)+1) as f64/if first{1.0}else{5.0}).round() as u64
}
/// Btd6Player.AddInstaTower (VERIFIED-DISASM @0x181432fa0) through GetInstaTower (@0x18143d010:
/// the entry with these tiers, else a new one at 0): the first time a combination is collected
/// it's new to the collection; always quantity + n and isNew. Returns whether it was new to the
/// collection (InstaMonkeyLoot.Apply's newToCollection).
pub(crate) fn add_insta(p:&mut Profile,tower:&str,tiers:[u8;3],n:u64)->bool{
    let list=p.insta_towers.entry(tower.to_owned()).or_default();
    let i=match list.iter().position(|e|e.tiers==tiers){Some(i)=>i,None=>{list.push(InstaTower{tiers,..Default::default()});list.len()-1}};
    let e=&mut list[i];
    let first=!e.has_collection;
    if first{e.new_to_collection=true;e.has_collection=true;}
    e.quantity=e.quantity.saturating_add(n);e.is_new=true;
    first
}
/// InstaTowerTypeDisplay.GetCompletionBorder (VERIFIED-DISASM @0x1808d27c0): for each highest
/// tier 0..=5 the combinations ever collected against {1, 6, 12, 15, 15, 15}; the completion level
/// is one below the first tier short (5 when none is): <= 1 blue, 2 bronze, 3 silver, 4 gold,
/// 5 black.
pub(crate) fn insta_completion(list:&[InstaTower])->u8{
    const NEED:[usize;6]=[1,6,12,15,15,15];
    for h in 0..6u8{
        let have=list.iter().filter(|e|e.has_collection&&*e.tiers.iter().max().unwrap_or(&0)==h).count();
        if have<NEED[h as usize]{return h.saturating_sub(1);}
    }
    5
}
/// Adds Monkey Money won (and to the lifetime total).
pub(crate) fn add_money(p:&mut Profile,money:u64){
    p.monkey_money=p.monkey_money.saturating_add(money);
    p.money_earned=p.money_earned.saturating_add(money);
}
/// Named Monkeys' longest name (InputField m_CharacterLimit, Constants.namedMonkeyMaxLength;
/// MonkeyNameInstruction: 20 characters).
pub(crate) const MONKEY_NAME_MAX:usize=20;
/// ProfileModel.SetMonkeyName: a name for a base tower's key; an empty one changes nothing.
pub(crate) fn set_monkey_name(root:&Path,key:&str,name:&str){
    let name:String=name.chars().take(MONKEY_NAME_MAX).collect();
    if name.is_empty(){return;}
    let _=update(root,|p|{p.monkey_names.insert(key.to_owned(),name);});
}
/// The name shown for `key`: the one given, else `default` (the tower's own name).
pub(crate) fn monkey_name(p:&Profile,key:&str,default:&str)->String{
    p.monkey_names.get(key).cloned().unwrap_or_else(||default.to_owned())
}
/// monkey_name from the loaded profile, without copying it (the tower panel asks every frame).
pub(crate) fn monkey_name_at(root:&Path,key:&str,default:&str)->String{
    monkey_name(&state(root).lock().unwrap_or_else(|e|e.into_inner()),key,default)
}
/// Adds a game's stats to named monkey `key` (sums; "highestRound" keeps the most).
pub(crate) fn add_named_stats(p:&mut Profile,key:&str,stats:&[(&str,u64)]){
    let entry=p.named_stats.entry(key.to_owned()).or_default();
    for &(stat,value) in stats {
        let v=entry.entry(stat.to_owned()).or_insert(0);
        *v=if stat=="highestRound"{(*v).max(value)}else{v.saturating_add(value)};
    }
}
/// The game's player ranks (ui/runtime/rank_info.json, RankInfo): each rank's total XP (entry i
/// is rank i + 1's), the XP per veteran rank, and each entry's levelUnlockString (rank i + 1's
/// reward: "Knowledge", "MM:n", "Tower:Set", "Hero:Name").
#[derive(Default)]
pub(crate) struct Ranks{pub thresholds:Vec<f64>,pub veteran:f64,pub unlocks:Vec<String>}
static RANKS:OnceLock<Ranks>=OnceLock::new();
/// The ranks if loaded already (a preview without the install's root), else none.
pub(crate) fn ranks_or_empty()->&'static Ranks{
    static EMPTY:OnceLock<Ranks>=OnceLock::new();
    RANKS.get().unwrap_or_else(||EMPTY.get_or_init(Ranks::default))
}
pub(crate) fn ranks(root:&Path)->&'static Ranks{
    RANKS.get_or_init(||{
        let v:Value=std::fs::read(root.join("ui/runtime/rank_info.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
        Ranks{thresholds:v["thresholds"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect(),
            veteran:v["veteranInterval"].as_f64().unwrap_or(0.0),
            unlocks:v["unlockStrings"].as_array().into_iter().flatten().map(|s|s.as_str().unwrap_or("").to_owned()).collect()}
    })
}
impl Ranks{
    fn max(&self)->u32{self.thresholds.len() as u32}
    fn last(&self)->f64{self.thresholds.last().copied().unwrap_or(f64::MAX)}
}
/// Btd6Player.GainPlayerXP (VERIFIED-DISASM @0x18143a2b0): the XP as it is (no multiplier or
/// rounding) into xp up to the last rank's total, the rest into veteranXp.
pub(crate) fn gain_xp(p:&mut Profile,r:&Ranks,xp:f64){
    let last=r.last();
    if p.experience>=last{p.veteran_xp+=xp;return;}
    p.experience+=xp;
    if p.experience>last{p.veteran_xp+=p.experience-last;p.experience=last;}
}
/// Btd6Player.RankUpAvailable (@0x181444df0): below the last rank, xp reaches the next rank's
/// total; at it, floor(veteranXp / per veteran rank) + 1 > veteranRank.
pub(crate) fn rank_up_available(p:&Profile,r:&Ranks)->bool{
    if r.thresholds.is_empty(){return false;}
    if p.rank<r.max(){return p.experience>=r.thresholds[p.rank as usize];}
    r.veteran>0.0&&(p.veteran_xp/r.veteran).floor() as u64+1>p.veteran_rank as u64
}
/// A level up's rewards (LevelUpScreen.Open), each with its own screen after the Level Up one.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum Reward{Knowledge,MonkeyMoney(u64)}
/// LevelUpScreen.Open (@0x1806bf400): the rank shown (the next one, veteran or not), RankUp (one
/// rank: at the last rank veteranRank becomes 1, past it veteranRank + 1), and the new rank's
/// reward from the old rank's entry: "Knowledge" a knowledge point, "MM:n" n Monkey Money
/// (GainMonkeyMoney). "Tower:" / "Hero:" unlocks give nothing here: everything is owned
/// (DEVIATIONS.md). Veteran ranks give nothing. None when no rank up is available.
pub(crate) fn level_up(p:&mut Profile,r:&Ranks)->Option<(u32,bool,Option<Reward>)>{
    if !rank_up_available(p,r){return None;}
    let (old,veteran)=(p.rank,p.rank>=r.max());
    let shown=if veteran{p.veteran_rank+1}else{p.rank+1};
    if veteran{p.veteran_rank+=1;}else{p.rank+=1;if p.rank==r.max()&&p.veteran_rank<1{p.veteran_rank=1;}}
    let reward=if veteran{None}else{match r.unlocks.get(old as usize).map(String::as_str){
        Some("Knowledge")=>{p.knowledge_points+=1;Some(Reward::Knowledge)}
        Some(s) if s.starts_with("MM:")=>s[3..].parse::<u64>().ok().map(|n|{add_money(p,n);Reward::MonkeyMoney(n)}),
        _=>None,
    }};
    Some((shown,veteran,reward))
}
/// The rank shown for the profile (veterans: their veteran rank) and whether it's a veteran one.
pub(crate) fn rank_display(p:&Profile,r:&Ranks)->(u32,bool){
    if !r.thresholds.is_empty()&&p.rank>=r.max(){(p.veteran_rank.max(1),true)}else{(p.rank.max(1),false)}
}
/// Profiles from before ranks followed RankInfo: the ranks their XP reaches, with the knowledge
/// points those ranks give less the items already learned (rank Monkey Money isn't paid again).
fn migrate_ranks(p:&mut Profile,r:&Ranks){
    if p.ranks_migrated||r.thresholds.is_empty(){return;}
    p.ranks_migrated=true;
    let xp=p.experience;p.experience=0.0;gain_xp(p,r,xp);
    p.rank=(r.thresholds.iter().filter(|&&t|t<=p.experience).count() as u32).clamp(1,r.max());
    p.veteran_rank=if p.rank==r.max(){(p.veteran_xp/r.veteran.max(1.0)).floor() as u32+1}else{0};
    let earned=r.unlocks.iter().skip(1).take(p.rank.saturating_sub(1) as usize).filter(|s|*s=="Knowledge").count() as u64;
    p.knowledge_points=earned.saturating_sub(p.knowledge.len() as u64);
}
/// The enabled Trophy Store items' ids, in profile order. The same shared list until the profile
/// changes (Profile.revision), so per-frame callers compare it by pointer.
pub(crate) fn enabled_trophy_items(root:&Path)->std::sync::Arc<Vec<String>>{
    static CACHE:Mutex<Option<(u64,std::sync::Arc<Vec<String>>)>>=Mutex::new(None);
    let profile=state(root).lock().unwrap_or_else(|e|e.into_inner());
    let mut cache=CACHE.lock().unwrap_or_else(|e|e.into_inner());
    if let Some((revision,ids))=cache.as_ref().filter(|(r,_)|*r==profile.revision){let _=revision;return ids.clone();}
    let ids=std::sync::Arc::new(profile.trophy_items.iter().filter(|(_,f)|f.0).map(|(id,_)|id.clone()).collect::<Vec<_>>());
    *cache=Some((profile.revision,ids.clone()));
    ids
}
/// Sets an item's enabled / favourite flags (every item is owned).
pub(crate) fn set_trophy_item(root:&Path,id:&str,enabled:Option<bool>,favourite:Option<bool>){
    let _=update(root,|p|{{let o=p.trophy_items.entry(id.to_owned()).or_insert((false,false));
        if let Some(e)=enabled{o.0=e;}if let Some(f)=favourite{o.1=f;}
        if enabled==Some(true){disable_exclusive(root,p,id);}
    }});
}
/// TrophyStoreScreen.EnableTrophyItem (VERIFIED-DECOMP @0x18053f110): enabling an item turns off
/// every other owned item with the same non-empty TrophyStoreItem.exclusivity ("BADSkin",
/// "DartMonkeyPet"...). A purchase enables the item the same way (INFERRED: PurchaseComplete).
fn disable_exclusive(root:&Path,p:&mut Profile,id:&str){
    static GROUPS:OnceLock<std::collections::HashMap<String,String>>=OnceLock::new();
    let groups=GROUPS.get_or_init(||{
        let items:Vec<Value>=std::fs::read_to_string(root.join("ui/runtime/trophy_items.json")).ok()
            .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
        items.iter().filter_map(|i|Some((i["id"].as_str()?.to_owned(),i["raw"]["exclusivity"].as_str()?.to_owned())))
            .filter(|(_,g)|!g.is_empty()).collect()
    });
    let Some(group)=groups.get(id) else{return};
    for (other,flags) in p.trophy_items.iter_mut(){
        if other!=id&&groups.get(other)==Some(group){flags.0=false;}
    }
}
pub(crate) fn record_result(p:&mut Profile,map:&str,mode:&str,coop:bool,won:bool,round:usize){
    p.highest_round=p.highest_round.max(round);
    if won {p.wins=p.wins.saturating_add(1);}else{p.losses=p.losses.saturating_add(1);}
    let Some((difficulty,variant,_))=medal_mode(mode).filter(|_|won) else{return};
    // One bit represents completion. Replaying a map does not multiply medal counts.
    // Black CHIMPS is intentionally not awarded without a verified no-retry run.
    // Each level an object first (`v[k]=..` panics on an array, number or string from an older
    // or hand-edited profile).
    let mut v=&mut p.maps;
    for key in [map,"difficult",difficulty,if coop{"coopModes"}else{"modes"}]{
        if !v.is_object()&&!v.is_null(){*v=json!({});}
        v=&mut v[key];
    }
    if !v.is_object()&&!v.is_null(){*v=json!({});}
    v[variant]=json!(1u64<<20);
}
pub(crate) fn preview(root:&Path)->Value {
    let p=get(root);
    let mut v=preview_of(p.clone());
    // The Trophy Store's ownership rows, in its catalogue order (ui/runtime/trophy_items.json).
    static ORDER:OnceLock<Vec<String>>=OnceLock::new();
    let order=ORDER.get_or_init(||std::fs::read(root.join("ui/runtime/trophy_items.json")).ok()
        .and_then(|b|serde_json::from_slice::<Vec<Value>>(&b).ok()).unwrap_or_default().iter()
        .map(|t|t["raw"]["walletIdOverride"].as_str().filter(|s|!s.is_empty()).or(t["id"].as_str()).unwrap_or("").to_owned()).collect());
    v["trophyOwnership"]=order.iter().map(|id|{
        let own=p.trophy_items.get(id);
        // Every item is owned (DEVIATIONS.md).
        json!({"owned":true,"enabled":own.is_some_and(|o|o.0),"favorite":own.is_some_and(|o|o.1),"canEnable":true})
    }).collect();
    v["namedMonkeys"]=named_monkeys(root,&p).into();
    v["profile"]["trophyStorePurchasedItems"]=order.iter().filter(|id|!id.is_empty()).map(|id|(id.clone(),json!(true))).collect::<serde_json::Map<_,_>>().into();
    v
}

/// NamedMonkeyStats' fields (PublicNamedMonkeyStats.GetStatNames' order).
pub(crate) const NAMED_STAT_KEYS:[&str;22]=["gamesWon","highestRound","timesPlaced","totalPopCount","totalCoopPopCount",
    "camoBloonsPopped","leadBloonsPopped","goldenBloonsPopped","purpleBloonsPopped","regrowBloonsPopped","ceramicBloonsPopped",
    "moabsPopped","bfbsPopped","zomgsPopped","ddtsPopped","badsPopped","bossesPopped","cashGenerated","abilitiesUsed",
    "timesUpgraded","timesSacrificed","damageDoneToBosses"];

/// The profile screen's named monkeys (ProfileModel.ValidateNamedMonkeys): every base tower in the
/// shop's order as "<id>1" with its name (the given one, else the tower's own) and stats (NamedMonkeyStats
/// .Default: all 0), then each hero (keyed by its English name, with the default skin here) that has
/// stats. INFERRED: the game lists a hero once it has any.
fn named_monkeys(root:&Path,p:&Profile)->Vec<Value>{
    static SHOP:OnceLock<Vec<(String,bool,String)>>=OnceLock::new();
    static LOC:OnceLock<std::collections::HashMap<String,String>>=OnceLock::new();
    let shop=SHOP.get_or_init(||std::fs::read(root.join("game/game.json")).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok())
        .and_then(|g|g["shop"].as_array().map(|a|a.iter().filter_map(|i|{
            let id=i["id"].as_str()?.to_owned();
            let icon=i["icon"].as_str().filter(|s|!s.is_empty()).map(str::to_owned).unwrap_or_else(||format!("000-{id}"));
            Some((id,i["hero"]==true,icon))
        }).collect()))
        .unwrap_or_default());
    let loc=LOC.get_or_init(||crate::menus::load_loc(&root.join("text/English.xml")));
    let stats=|key:&str|{
        let saved=p.named_stats.get(key);
        NAMED_STAT_KEYS.iter().map(|k|(k.to_string(),json!(saved.and_then(|s|s.get(*k)).copied().unwrap_or(0)))).collect::<serde_json::Map<_,_>>()
    };
    let own=|id:&str|loc.get(id).cloned().unwrap_or_else(||id.to_owned());
    let mut out:Vec<Value>=shop.iter().filter(|(_,hero,_)|!hero).map(|(id,_,icon)|{
        let key=format!("{id}1");
        json!({"key":key,"base":id,"name":monkey_name(p,&key,&own(id)),"icon":icon,"stats":stats(&key),"visible":{},"renamable":true})
    }).collect();
    out.extend(shop.iter().filter(|(_,hero,_)|*hero).filter_map(|(id,_,icon)|{
        let key=own(id);
        p.named_stats.contains_key(&key).then(||json!({"key":key,"base":id,"name":key,"icon":icon,"stats":stats(&key),"visible":{},"renamable":false}))
    }));
    out
}

fn preview_of(p:Profile)->Value {
    let mut medals=json!({"SPMedals":{},"CoopMedals":{},"SpecialMedals":{}});
    for map in p.maps.as_object().into_iter().flatten().map(|(_,m)|m){
        for mode in ["Easy","Easy PrimaryOnly","Easy Deflation","Medium","Medium MilitaryOnly","Medium Apopalypse","Medium Reverse","Hard","Hard MagicOnly","Hard DoubleMoabHealth","Hard HalfCash","Hard AlternateBloonsRounds","Impoppable","CHIMPS"]{
            let (difficulty,variant,label)=medal_mode(mode).unwrap();
            for (key,group) in [("modes","SPMedals"),("coopModes","CoopMedals")]{
                let packed=map["difficult"][difficulty][key][variant].as_u64().unwrap_or(0);
                if ((packed>>20)&65535)+((packed>>36)&65535)>0 {
                    let label=if variant=="Clicks"&&packed&8!=0{"CHIMPS-BLACK"}else{label};
                    medals[group][label]=json!(medals[group][label].as_u64().unwrap_or(0)+1);
                }
            }
        }
    }
    let r=ranks_or_empty();
    let (level,veteran)=rank_display(&p,r);
    // (Progress toward the next rank: its share of GetXpDiffForRankFromPrev.)
    let (current,required)=if veteran{let per=r.veteran.max(1.0);(p.veteran_xp-(level as f64-1.0)*per,per)}
        else if let (Some(&a),Some(&b))=(r.thresholds.get(level as usize-1),r.thresholds.get(level as usize)){(p.experience-a,b-a)}else{(0.0,1.0)};
    json!({"schema":1,"localProfile":true,"readOnly":true,"uploadsEnabled":false,
        "displayName":p.name,"downloadedAt":p.revision,"profileArtwork":{"profileAvatar":p.avatar,"profileBanner":p.banner},
        "profile":{"rank":if veteran{p.rank}else{level},"veteranRank":if veteran{level}else{0},"monkeyMoney":p.monkey_money,"lifetimeMonkeyMoney":p.money_earned,"trophies":0,
            "knowledgePoints":if crate::modding::utility_on("unlimited_knowledge"){999}else{knowledge_points(&p)},
            "knowledgeDisabled":p.knowledge_disabled,
            // (Switched-off items are disabledKnowledge: learned, shown struck through.)
            "acquiredKnowledge":shown_knowledge(&p).into_iter().filter(|k|!p.knowledge_off.contains(k)).collect::<Vec<_>>(),
            "disabledKnowledge":shown_knowledge(&p).into_iter().filter(|k|p.knowledge_off.contains(k)).collect::<Vec<_>>(),
            "powersData":p.powers.iter().map(|(id,n)|(id.clone(),json!({"quantity":n,"isNew":false}))).collect::<serde_json::Map<_,_>>(),
            "completedGame":p.wins,"highestSeenRound":p.highest_round,"highestSeenRoundCurrentVersion":p.highest_round,
            "unlockedTowers":[],"unlockedHeroes":[],"acquiredUpgrades":[],"viewedUpgrades":[],"mapInfo":{"maps":p.maps}},
        "stats":{"gamesPlayed":p.wins.saturating_add(p.losses),"gamesLost":p.losses},
        "rankProgress":{"current":current.max(0.0).floor(),"required":required.floor(),"fraction":(current/required).clamp(0.0,1.0),"max":false},
        "medals":medals,"top":{"heroes":[],"towers":[]},"heroCollection":{"owned":0,"total":0},"visibleStats":p.visible_stats})
}

#[cfg(test)] mod tests {
    /// A profile whose map entries aren't objects (older, hand-edited) records a medal anyway
    /// (assigning through them panicked, on the end-of-game thread holding the profile lock).
    #[test] fn medals_record_over_malformed_map_entries(){
        for maps in [serde_json::json!([]),serde_json::json!({"logs":5}),serde_json::json!({"logs":{"difficult":"x"}}),serde_json::json!({"logs":{"difficult":{"Easy":[1]}}})]{
            let mut p=super::Profile::default();p.maps=maps;
            super::record_result(&mut p,"logs","Easy",false,true,40);
            assert_eq!(p.maps["logs"]["difficult"]["Easy"]["modes"]["Standard"],serde_json::json!(1u64<<20));
        }
    }
    use super::*;
    #[test] fn prices_are_the_games_monkey_money(){
        assert_eq!(power_price(375),375);
        assert_eq!(power_price(-5),0);
        assert_eq!(knowledge_price(0),0);
        assert_eq!(knowledge_price(750),750);
        let mut p=Profile::default();p.knowledge_points=2;p.knowledge.insert("A".into());
        assert_eq!(knowledge_points(&p),2);
    }
    #[test] fn trophies_from_before_become_their_monkey_money_once(){
        let root=std::env::temp_dir().join(format!("rrbtd6-money-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("local-profile.json"),r#"{"trophies":10}"#).unwrap();
        let p=load(&root);
        assert_eq!((p.trophies,p.monkey_money,p.money_earned,p.money_migrated,p.starter_money),(0,75+STARTER_MONEY,75,true,true));
        save(&root,&p).unwrap();
        assert_eq!(load(&root).monkey_money,75+STARTER_MONEY);
        let _=std::fs::remove_dir_all(&root);
    }
    #[test] fn old_profiles_load_with_nothing_bought(){
        let p:Profile=serde_json::from_str(r#"{"trophies":5}"#).unwrap();
        assert_eq!(p.trophies,5);
        assert!(p.powers.is_empty()&&p.knowledge.is_empty());
    }
    #[test] fn bought_things_reach_the_screens(){
        let mut p=Profile::default();
        p.powers.insert("MoabMine".into(),2);p.knowledge.insert("MoreCash".into());p.monkey_money=9;
        let v=preview_of(p);
        assert_eq!(v["profile"]["powersData"]["MoabMine"]["quantity"],2);
        assert_eq!(v["profile"]["acquiredKnowledge"][0],"MoreCash");
        assert_eq!(v["profile"]["monkeyMoney"],9);
        assert_eq!(v["profile"]["knowledgeDisabled"],false);
        let v2=preview_of(Profile{knowledge_disabled:true,..Default::default()});
        assert_eq!(v2["profile"]["knowledgeDisabled"],true);
    }
    #[test] fn invalid_names_do_not_touch_the_profile(){
        for name in ["", "   ", "bad\nname", "1234567890123456789012345"]{assert!(rename(Path::new("unused-profile-path"),name).is_err());}
    }
    #[test] fn offline_preview_has_complete_profile_sections_and_no_remote_identity(){
        let p=preview_of(Profile{name:"Offline".into(),wins:3,losses:2,highest_round:98,..Default::default()});
        assert_eq!(p["localProfile"],true);assert_eq!(p["displayName"],"Offline");
        assert_eq!(p["stats"]["gamesPlayed"],5);assert_eq!(p["profile"]["completedGame"],3);
        assert_eq!(p["profile"]["highestSeenRound"],98);
        assert!(p["medals"]["SPMedals"].is_object());assert!(p["top"]["towers"].is_array());
        assert_eq!(p["uploadsEnabled"],false);
    }
    #[test] fn local_profile_roundtrip_and_backup_recovery_preserve_identity_and_progress(){
        let root=std::env::temp_dir().join(format!("rrbtd6-profile-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let p=Profile{name:"Local Test".into(),wins:2,highest_round:140,..Default::default()};
        save(&root,&p).unwrap();assert_eq!(load(&root).name,"Local Test");assert_eq!(load(&root).highest_round,140);
        save(&root,&Profile{name:"Next".into(),..p}).unwrap();
        std::fs::write(root.join("local-profile.json"),b"interrupted").unwrap();
        assert_eq!(load(&root).name,"Local Test");assert_eq!(load(&root).wins,2);
        assert_eq!(std::fs::read(root.join("local-profile.damaged.json")).unwrap(),b"interrupted","the damaged file is kept");
        std::fs::remove_dir_all(root).unwrap();
    }
    fn folder(name:&str)->std::path::PathBuf{
        let root=std::env::temp_dir().join(format!("rrbtd6-profile-{name}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();root
    }
    #[test] fn saving_over_a_damaged_profile_keeps_the_good_backup(){
        let root=folder("backup");
        let p=Profile{name:"Before".into(),wins:3,..Default::default()};
        save(&root,&p).unwrap();save(&root,&Profile{name:"After".into(),..p.clone()}).unwrap();
        // The file is cut short, the game starts from the backup, and the next save is interrupted
        // after the backup step (the temporary file is written, the rename never happens).
        std::fs::write(root.join("local-profile.json"),b"{\"name\":\"Af").unwrap();
        let loaded=load(&root);assert_eq!(loaded.name,"Before");
        save(&root,&Profile{wins:4,..loaded}).unwrap();
        assert_eq!(read(&root.join("local-profile.backup.json")).unwrap().name,"Before","the damaged file didn't replace the backup");
        assert_eq!(load(&root).wins,4);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn a_full_disk_mid_save_keeps_the_profile_and_leaves_no_change_behind(){
        let root=folder("full");
        let p=Profile{name:"Kept".into(),wins:5,..Default::default()};
        save(&root,&p).unwrap();
        if !crate::save_file::tests::full_disk(&root.join("local-profile.tmp")){return;}
        assert!(save(&root,&Profile{name:"Lost".into(),..p.clone()}).is_err());
        assert!(std::fs::symlink_metadata(root.join("local-profile.tmp")).is_err(),"the failed change is gone");
        assert_eq!(load(&root).name,"Kept");assert_eq!(load(&root).wins,5);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn a_full_disk_while_backing_up_keeps_the_old_backup_whole(){
        let root=folder("full-backup");
        let p=Profile{name:"First".into(),..Default::default()};
        save(&root,&p).unwrap();save(&root,&Profile{name:"Second".into(),..p.clone()}).unwrap();
        assert_eq!(read(&root.join("local-profile.backup.json")).unwrap().name,"First");
        if !crate::save_file::tests::full_disk(&root.join("local-profile.backup.json.tmp")){return;}
        assert!(save(&root,&Profile{name:"Third".into(),..p.clone()}).is_err());
        assert_eq!(read(&root.join("local-profile.backup.json")).unwrap().name,"First","the backup is whole");
        assert_eq!(read(&root.join("local-profile.json")).unwrap().name,"Second","the profile is unchanged");
        assert!(!root.join("local-profile.tmp").exists(),"the change that wasn't made is gone");
        // Then the profile is damaged: the backup brings back the one before it.
        std::fs::write(root.join("local-profile.json"),b"{\"name\":\"Sec").unwrap();
        assert_eq!(load(&root).name,"First");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn a_change_written_but_never_put_in_place_is_the_last_resort(){
        let root=folder("tmp");
        let bytes=serde_json::to_vec(&Profile{name:"Pending".into(),wins:9,..Default::default()}).unwrap();
        std::fs::write(root.join("local-profile.tmp"),&bytes).unwrap();
        std::fs::write(root.join("local-profile.json"),b"").unwrap();
        std::fs::write(root.join("local-profile.backup.json"),b"[1,2").unwrap();
        assert_eq!(load(&root).name,"Pending");assert_eq!(load(&root).wins,9);
        // A cut-short temporary file is not a profile: a new one, and the damaged file is kept.
        std::fs::write(root.join("local-profile.tmp"),&bytes[..bytes.len()/2]).unwrap();
        std::fs::write(root.join("local-profile.json"),b"not json").unwrap();
        assert_eq!(load(&root).name,"Player");
        assert_eq!(std::fs::read(root.join("local-profile.damaged.json")).unwrap(),b"not json");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn files_that_are_json_but_not_a_profile_never_panic(){
        let root=folder("shapes");
        for text in ["null","[]","7","\"x\"","{\"wins\":\"many\"}","{\"maps\":7,\"rank\":-1}","{\"experience\":1e999}","{\"name\":null}","\u{feff}{}"]{
            std::fs::write(root.join("local-profile.json"),text).unwrap();
            let _=load(&root);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)] mod progression_tests {
    use super::*;
    #[test] fn the_lobby_medal_is_the_best_coop_difficulty_with_its_count(){
        let mut p=Profile::default();
        assert_eq!(coop_medal(&p),(0,0),"bronze with none, as the game");
        p.maps=json!({"A":{"difficult":{"Easy":{"coopModes":{"Standard":1u64<<20}},"Medium":{"coopModes":{"Standard":(1u64<<20)|(1u64<<36),"Reverse":1u64<<20}}}}});
        assert_eq!(coop_medal(&p),(1,3),"Medium: both completion counts of every mode");
        p.maps["B"]=json!({"difficult":{"Hard":{"coopModes":{"Impoppable":1u64<<20}}}});
        assert_eq!(coop_medal(&p),(3,1));
        p.maps["C"]=json!({"difficult":{"Hard":{"coopModes":{"Clicks":(1u64<<20)|8}}}});
        assert_eq!(coop_medal(&p),(5,1),"black CHIMPS first");
    }
    #[test] fn solo_and_coop_medals_are_independent_and_replays_do_not_duplicate_them(){
        let mut p=Profile::default();
        record_result(&mut p,"MonkeyMeadow","Easy",false,true,40);
        record_result(&mut p,"MonkeyMeadow","Easy",false,true,40);
        let data=preview_of(p.clone());
        assert_eq!(data["medals"]["SPMedals"]["Easy"],1);
        assert!(data["medals"]["CoopMedals"]["Easy"].is_null());
        record_result(&mut p,"MonkeyMeadow","Hard HalfCash",true,true,80);
        let data=preview_of(p);
        assert_eq!(data["medals"]["CoopMedals"]["HalfCash"],1);
        assert_eq!(data["profile"]["mapInfo"]["maps"]["MonkeyMeadow"]["difficult"]["Hard"]["coopModes"]["HalfCash"],1u64<<20);
    }
    #[test] fn losses_and_custom_modes_do_not_award_native_medals_or_black_chimps(){
        let mut p=Profile::default();
        record_result(&mut p,"Logs","Hard",true,false,79);
        record_result(&mut p,"Logs","modded-mode",false,true,200);
        assert_eq!(preview_of(p.clone())["medals"]["SPMedals"],json!({}));
        record_result(&mut p,"Logs","CHIMPS",true,true,100);
        let data=preview_of(p);assert_eq!(data["medals"]["CoopMedals"]["CHIMPS"],1);
        assert!(data["medals"]["CoopMedals"]["CHIMPS-BLACK"].is_null());
    }
    #[test] fn insta_monkeys_collect_and_complete_borders(){
        let mut p=Profile::default();
        assert!(add_insta(&mut p,"DartMonkey",[2,0,1],1),"first of a combination: new to the collection");
        assert!(!add_insta(&mut p,"DartMonkey",[2,0,1],2));
        let e=&p.insta_towers["DartMonkey"][0];
        assert_eq!((e.quantity,e.is_new,e.new_to_collection,e.has_collection),(3,true,true,true));
        // Borders: every combination up to a tier (1, 6, 12, 15, 15, 15 by top tier).
        let mut list:Vec<InstaTower>=Vec::new();
        let all=|max:u8|->Vec<[u8;3]>{let mut v=Vec::new();
            for a in 0..=5u8{for b in 0..=5u8{for c in 0..=5u8{let t=[a,b,c];
                let used=t.iter().filter(|&&x|x>0).count();let high=t.iter().filter(|&&x|x>2).count();
                if used<=2&&high<=1&&*t.iter().max().unwrap()<=max{v.push(t);}}}}v};
        assert_eq!(all(5).len(),64);
        assert_eq!(insta_completion(&list),0);
        for t in all(2){list.push(InstaTower{tiers:t,quantity:1,has_collection:true,..Default::default()});}
        assert_eq!(insta_completion(&list),2,"bronze: every combination to tier 2");
        for t in all(4).into_iter().filter(|t|*t.iter().max().unwrap()>2){list.push(InstaTower{tiers:t,has_collection:true,..Default::default()});}
        assert_eq!(insta_completion(&list),4,"gold (quantity 0 still counts)");
        for t in all(5).into_iter().filter(|t|*t.iter().max().unwrap()==5){list.push(InstaTower{tiers:t,has_collection:true,..Default::default()});}
        assert_eq!(insta_completion(&list),5,"black");
    }
    fn test_ranks()->Ranks{
        // The game's first ranks (RankInfo) and a short table's end.
        Ranks{thresholds:vec![0.0,480.0,1580.0,2200.0,3350.0],veteran:1000.0,
            unlocks:["MM:1","Tower:Primary","Knowledge","MM:50","Knowledge"].map(String::from).to_vec()}
    }
    #[test] fn switched_off_knowledge_is_shown_disabled_and_not_played(){
        let mut p=Profile::default();p.knowledge.insert("A".into());p.knowledge.insert("B".into());p.knowledge_off.insert("B".into());
        let data=preview_of(p);
        assert_eq!(data["profile"]["acquiredKnowledge"],json!(["A"]));
        assert_eq!(data["profile"]["disabledKnowledge"],json!(["B"]));
    }
    #[test] fn ranks_follow_rank_info_one_level_up_at_a_time(){
        let r=test_ranks();
        let mut p=Profile::default();
        gain_xp(&mut p,&r,2300.5);
        assert_eq!(p.experience,2300.5);
        // Three ranks owed; each level up is one (LevelUpScreen.Open), with the new rank's reward.
        assert_eq!(level_up(&mut p,&r),Some((2,false,None)));
        assert_eq!(level_up(&mut p,&r),Some((3,false,Some(Reward::Knowledge))));
        let money=p.monkey_money;
        assert_eq!(level_up(&mut p,&r),Some((4,false,Some(Reward::MonkeyMoney(50)))));
        assert_eq!((p.monkey_money-money,p.knowledge_points),(50,1));
        assert_eq!(level_up(&mut p,&r),None);
        // Past the last rank's total the XP is veteran XP; the last rank starts veteran rank 1,
        // and veteran ranks give nothing.
        gain_xp(&mut p,&r,3000.0);
        assert_eq!((p.experience,p.veteran_xp),(3350.0,1950.5));
        assert_eq!(level_up(&mut p,&r),Some((5,false,Some(Reward::Knowledge))));
        assert_eq!((p.rank,p.veteran_rank),(5,1));
        assert_eq!(level_up(&mut p,&r),Some((2,true,None)));
        assert_eq!(level_up(&mut p,&r),None);
        assert_eq!(rank_display(&p,&r),(2,true));
    }
    #[test] fn old_profiles_get_the_ranks_their_xp_reaches(){
        let r=test_ranks();
        let mut p:Profile=serde_json::from_str(r#"{"name":"Existing","wins":5,"experience":2500}"#).unwrap();
        p.knowledge.insert("A".into());
        migrate_ranks(&mut p,&r);
        // Ranks 2-4 reached: one Knowledge reward (rank 3), already spent on "A".
        assert_eq!((p.rank,p.knowledge_points,p.ranks_migrated),(4,0,true));
        assert!(!rank_up_available(&p,&r));
        let mut q=Profile::default();migrate_ranks(&mut q,&r);
        assert_eq!((q.rank,q.knowledge_points),(1,0));
    }
    #[test] fn reset_clears_progress_but_keeps_the_chosen_identity(){
        let mut p=Profile{name:"Keep me".into(),experience:10000.0,wins:5,losses:2,highest_round:200,revision:7,..Default::default()};
        record_result(&mut p,"Tutorial","Easy",true,true,40);
        reset_progress(&mut p);
        assert_eq!(p.name,"Keep me");assert_eq!(p.revision,7);
        assert_eq!((p.experience,p.wins,p.losses,p.highest_round),(0.0,0,0,0));assert_eq!(p.maps,json!({}));
    }
    #[test] fn installer_seed_never_overwrites_a_saved_profile(){
        let root=std::env::temp_dir().join(format!("rrbtd6-name-seed-{}",std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("player-name.json"),br#"{"name":"Imported"}"#).unwrap();
        assert_eq!(load(&root).name,"Imported");
        save(&root,&Profile{name:"Chosen".into(),..Default::default()}).unwrap();
        assert_eq!(load(&root).name,"Chosen");
        for file in ["player-name.json","local-profile.json"]{std::fs::remove_file(root.join(file)).unwrap();}
        std::fs::remove_dir(root).unwrap();
    }
}

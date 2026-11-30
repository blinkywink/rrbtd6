//! Portable local identity and cosmetic progression. Nothing is uploaded.
use std::{path::Path, sync::{Mutex,OnceLock}};
use serde::{Serialize,Deserialize};
use serde_json::{Value,json};

#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct Profile {
    pub name:String, pub avatar:String, pub banner:String,
    pub visible_stats:std::collections::BTreeMap<String,bool>,
    pub experience:u64, pub maps:Value,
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
    /// Named Monkeys (docs/dev/NAMED_MONKEYS.md, ProfileModel.namedMonkeyNames): the names given,
    /// by key ("DartMonkey1"); a base tower's key without one is its own name.
    pub monkey_names:std::collections::BTreeMap<String,String>,
    /// Each named monkey's lifetime stats (NamedMonkeyStats' fields: timesPlaced, totalPopCount...),
    /// by key (base towers' "DartMonkey1", heroes' English skin name).
    pub named_stats:std::collections::BTreeMap<String,std::collections::BTreeMap<String,u64>>,
    /// ProfileModel.continuesUsed: the first Continue ever is free.
    pub continues_used:u64,
}
impl Default for Profile {
    fn default()->Self{Self{experience:0,maps:json!({}),visible_stats:Default::default(),name:"Player".into(),avatar:"ProfileAvatar01".into(),banner:"BannerDefault".into(),wins:0,losses:0,highest_round:0,revision:1,trophies:0,monkey_money:0,money_earned:0,money_migrated:false,starter_money:false,trophy_items:Default::default(),powers:Default::default(),knowledge:Default::default(),monkey_names:Default::default(),named_stats:Default::default(),continues_used:0}}
}
/// Monkey Money every player starts with (DEVIATIONS.md).
pub(crate) const STARTER_MONEY:u64=5000;
static LOCAL:OnceLock<Mutex<Profile>>=OnceLock::new();
fn state(root:&Path)->&'static Mutex<Profile>{LOCAL.get_or_init(||Mutex::new(load(root)))}
fn load(root:&Path)->Profile {
    for file in ["local-profile.json","local-profile.backup.json"] {
        if let Ok(bytes)=std::fs::read(root.join(file)) {
            if let Ok(mut profile)=serde_json::from_slice::<Profile>(&bytes){
                // A profile from when wins gave trophies: their Monkey Money worth, once.
                if !profile.money_migrated {
                    let money=(profile.trophies as f64*7.5).round() as u64;
                    profile.monkey_money=profile.monkey_money.saturating_add(money);
                    profile.money_earned=profile.money_earned.saturating_add(money);
                    profile.trophies=0;profile.money_migrated=true;
                }
                starter_gift(&mut profile);
                return profile;
            }
        }
    }
    let mut profile=Profile::default();
    starter_gift(&mut profile);
    if let Ok(bytes)=std::fs::read(root.join("player-name.json")) {
        if let Ok(seed)=serde_json::from_slice::<Value>(&bytes) {
            if let Some(name)=seed["name"].as_str().filter(|n|valid_name(n)){profile.name=name.trim().to_owned();}
        }
    }
    profile
}
/// The starting gift, once per profile (a new one, or one made before the gift existed). The flag
/// defaults to false, so an older file without it gets the gift.
fn starter_gift(profile:&mut Profile){
    if !profile.starter_money {
        profile.monkey_money=profile.monkey_money.saturating_add(STARTER_MONEY);
        profile.starter_money=true;
    }
}
/// Every Monkey Knowledge item (ui/runtime/knowledge_items.json).
pub(crate) fn all_knowledge(root:&Path)->std::collections::BTreeSet<String>{
    std::fs::read_to_string(root.join("ui/runtime/knowledge_items.json")).ok()
        .and_then(|t|serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default()
        .iter().filter_map(|v|v["id"].as_str().map(str::to_owned)).collect()
}
/// The knowledge a single-player game plays with: the learned items, or every item with RustTD6
/// Utility's All Monkey Knowledge.
pub(crate) fn playing_knowledge(root:&Path)->std::collections::BTreeSet<String>{
    if crate::modding::utility_on("all_knowledge"){all_knowledge(root)}else{get(root).knowledge}
}
pub(crate) fn get(root:&Path)->Profile{state(root).lock().unwrap().clone()}
pub(crate) fn update(root:&Path,change:impl FnOnce(&mut Profile))->Result<(),String>{
    let mut current=state(root).lock().unwrap();
    let mut next=current.clone();change(&mut next);next.revision+=1;
    save(root,&next).map_err(|_|"Could not save the local profile. Your previous profile is unchanged.".to_owned())?;
    *current=next;Ok(())
}
fn save(root:&Path,profile:&Profile)->std::io::Result<()> {
    let file=root.join("local-profile.json");let temporary=root.join("local-profile.tmp");
    let bytes=serde_json::to_vec_pretty(profile)?;
    {use std::io::Write;let mut output=std::fs::File::create(&temporary)?;output.write_all(&bytes)?;output.sync_all()?;}
    if file.exists(){std::fs::copy(&file,root.join("local-profile.backup.json"))?;}
    std::fs::rename(temporary,file)
}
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
/// Knowledge points to spend: one per rank level gained (the game's), less those spent.
pub(crate) fn knowledge_points(p:&Profile)->u64{(p.experience/1000).saturating_sub(p.knowledge.len() as u64)}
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
    update(root,|p|{p.monkey_money-=price;p.knowledge.insert(id.to_owned());}).is_ok()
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
    monkey_name(&state(root).lock().unwrap(),key,default)
}
/// Adds a game's stats to named monkey `key` (sums; "highestRound" keeps the most).
pub(crate) fn add_named_stats(p:&mut Profile,key:&str,stats:&[(&str,u64)]){
    let entry=p.named_stats.entry(key.to_owned()).or_default();
    for &(stat,value) in stats {
        let v=entry.entry(stat.to_owned()).or_insert(0);
        *v=if stat=="highestRound"{(*v).max(value)}else{v.saturating_add(value)};
    }
}
/// Adds rank XP (a level is 1000 XP; each level gained is a knowledge point).
pub(crate) fn add_experience(p:&mut Profile,xp:u64){
    p.experience=p.experience.saturating_add(xp);
}
/// The enabled Trophy Store items' ids, in profile order. The same shared list until the profile
/// changes (Profile.revision), so per-frame callers compare it by pointer.
pub(crate) fn enabled_trophy_items(root:&Path)->std::sync::Arc<Vec<String>>{
    static CACHE:Mutex<Option<(u64,std::sync::Arc<Vec<String>>)>>=Mutex::new(None);
    let profile=state(root).lock().unwrap();
    let mut cache=CACHE.lock().unwrap();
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
    p.maps[map]["difficult"][difficulty][if coop{"coopModes"}else{"modes"}][variant]=json!(1u64<<20);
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
        .and_then(|g|g["shop"].as_array().map(|a|a.iter().filter_map(|i|Some((i["id"].as_str()?.to_owned(),i["hero"]==true,i["icon"].as_str().unwrap_or("").to_owned()))).collect()))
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
    let level=1+p.experience/1000;
    json!({"schema":1,"localProfile":true,"readOnly":true,"uploadsEnabled":false,
        "displayName":p.name,"downloadedAt":p.revision,"profileArtwork":{"profileAvatar":p.avatar,"profileBanner":p.banner},
        "profile":{"rank":level,"veteranRank":0,"monkeyMoney":p.monkey_money,"lifetimeMonkeyMoney":p.money_earned,"trophies":0,
            "knowledgePoints":if crate::modding::utility_on("unlimited_knowledge"){999}else{knowledge_points(&p)},
            "acquiredKnowledge":p.knowledge,
            "powersData":p.powers.iter().map(|(id,n)|(id.clone(),json!({"quantity":n,"isNew":false}))).collect::<serde_json::Map<_,_>>(),
            "completedGame":p.wins,"highestSeenRound":p.highest_round,"highestSeenRoundCurrentVersion":p.highest_round,
            "unlockedTowers":[],"unlockedHeroes":[],"acquiredUpgrades":[],"viewedUpgrades":[],"mapInfo":{"maps":p.maps}},
        "stats":{"gamesPlayed":p.wins.saturating_add(p.losses),"gamesLost":p.losses},
        "rankProgress":{"current":p.experience%1000,"required":1000,"fraction":(p.experience%1000) as f64/1000.0,"max":false},
        "medals":medals,"top":{"heroes":[],"towers":[]},"heroCollection":{"owned":0,"total":0},"visibleStats":p.visible_stats})
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn prices_are_the_games_monkey_money(){
        assert_eq!(power_price(375),375);
        assert_eq!(power_price(-5),0);
        assert_eq!(knowledge_price(0),0);
        assert_eq!(knowledge_price(750),750);
        let mut p=Profile::default();p.experience=3500;p.knowledge.insert("A".into());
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
        for file in ["local-profile.json","local-profile.backup.json"]{std::fs::remove_file(root.join(file)).unwrap();}
        std::fs::remove_dir(root).unwrap();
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
    #[test] fn level_is_cosmetic_and_old_profiles_migrate(){
        let p:Profile=serde_json::from_str(r#"{"name":"Existing","wins":5}"#).unwrap();
        assert_eq!(p.experience,0);assert_eq!(p.maps,json!({}));
        let data=preview_of(Profile{experience:1250,..p});
        assert_eq!(data["profile"]["rank"],2);assert_eq!(data["rankProgress"]["current"],250);
    }
    #[test] fn reset_clears_progress_but_keeps_the_chosen_identity(){
        let mut p=Profile{name:"Keep me".into(),experience:10000,wins:5,losses:2,highest_round:200,revision:7,..Default::default()};
        record_result(&mut p,"Tutorial","Easy",true,true,40);
        reset_progress(&mut p);
        assert_eq!(p.name,"Keep me");assert_eq!(p.revision,7);
        assert_eq!((p.experience,p.wins,p.losses,p.highest_round),(0,0,0,0));assert_eq!(p.maps,json!({}));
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

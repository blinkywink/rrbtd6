//! Bind the local profile to the original menu layouts. No account service is used.
use std::{path::Path, sync::{Mutex, OnceLock}};
use crate::uitree::Node;

struct Preview { data: Option<serde_json::Value>, bound:std::collections::HashSet<String> }
static PREVIEW: OnceLock<Mutex<Preview>> = OnceLock::new();

/// Initialize the local view once; profile writes explicitly invalidate it.
fn preview_state(root: &Path) -> &'static Mutex<Preview> {
    PREVIEW.get_or_init(|| {
        Mutex::new(Preview {data:Some(crate::local_profile::preview(root)),bound:Default::default()})
    })
}

pub(crate) fn ensure(root:&Path){let _=preview_state(root);}

/// Another player's public profile on the profile screen (opened from the co-op lobby,
/// CoopLobbyScreen.PlayerInfoClicked -> PlayerStatsUI): None shows this player's own.
static VIEWING:Mutex<Option<serde_json::Value>>=Mutex::new(None);
/// Shows `other` (a public profile) on the profile screen, or this player's own again.
pub(crate) fn view_other(other:Option<serde_json::Value>){
    if let Ok(mut v)=VIEWING.lock(){*v=other;}
    if let Some(state)=PREVIEW.get(){if let Ok(mut s)=state.lock(){s.bound.clear();}}
}
pub(crate) fn viewing_other()->bool{VIEWING.lock().is_ok_and(|v|v.is_some())}
/// What the others see of this player's profile: name, artwork, rank, medals, top towers and
/// heroes, Named Monkeys, and only the stats chosen to be shared (visibleStats), as the game's
/// public stats.
pub(crate) fn public_profile(data:&serde_json::Value)->serde_json::Value{
    let mut profile=serde_json::json!({"rank":data["profile"]["rank"],"veteranRank":data["profile"]["veteranRank"],
        "profileAvatar":data["profile"]["profileAvatar"],"profileBanner":data["profile"]["profileBanner"]});
    let mut stats=serde_json::Map::new();
    for (key,_,section,source) in OVERALL_STATS{
        if data["visibleStats"][key]!=true||source.is_empty(){continue;}
        match section{"profile"=>{profile[source]=data["profile"][source].clone();},_=>{stats.insert(source.to_owned(),data[section][source].clone());}}
    }
    serde_json::json!({"displayName":data["displayName"],"profileArtwork":data["profileArtwork"],"profile":profile,"stats":stats,
        "rankProgress":data["rankProgress"],"medals":data["medals"],"top":data["top"],"namedMonkeys":data["namedMonkeys"],"visibleStats":data["visibleStats"]})
}

static TOGGLE_MK_RUNTIME: OnceLock<serde_json::Value> = OnceLock::new();

fn toggle_mk_runtime(root: &Path) -> &'static serde_json::Value {
    TOGGLE_MK_RUNTIME.get_or_init(|| {
        let data = std::fs::read_to_string(root.join("ui/runtime/KnowledgeMainUI.json")).ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        let animators: Vec<_> = data["animators"].as_array().into_iter().flatten()
            .filter(|a| a["controller"].as_str() == Some("ToggleMK"))
            .cloned().collect();
        serde_json::json!({ "animators": animators })
    })
}

pub fn bind(root: &Path, node: &mut Node) {
    let Ok(mut state) = preview_state(root).try_lock() else { return };
    if state.data.is_none(){return;}
    let initializing=state.bound.insert(node.name.clone());
    let other=VIEWING.lock().ok().and_then(|v|v.clone());
    let own=state.data.as_ref().unwrap();
    let data=own;
    if initializing {
        // KnowledgeHelper.GetCategoryProgressString: "{active}/{total}", active = owned and not
        // disabled, 0 while all knowledge is off. KnowledgeMain.CheckDisabledKnowledge colours it
        // red when anything learnt in the category is disabled, or all knowledge is off.
        let all_off=data["profile"]["knowledgeDisabled"]==true;
        let disabled:std::collections::HashSet<&str>=data["profile"]["disabledKnowledge"].as_array().into_iter().flatten().filter_map(|v|v.as_str()).collect();
        let acquired:std::collections::HashSet<&str>=data["profile"]["acquiredKnowledge"].as_array().into_iter().flatten().filter_map(|v|v.as_str()).collect();
        let mut owned=[0;6];let mut totals=[0;6];let mut any_disabled=[false;6];
        if let Some(items)=data["knowledge"].as_array().filter(|a|!a.is_empty()){
            for item in items {
                if let Some(category)=item["category"].as_u64().filter(|&i|i<6) {
                    totals[category as usize]+=1;
                    if item["owned"]==true{owned[category as usize]+=1;}
                    let id=item["path"].as_str().and_then(|p|p.rsplit('/').nth(1)).unwrap_or("");
                    if disabled.contains(id){any_disabled[category as usize]=true;}
                }
            }
        } else {
            if let Some(items)=std::fs::read_to_string(root.join("ui/runtime/knowledge_items.json")).ok().and_then(|s|serde_json::from_str::<Vec<serde_json::Value>>(&s).ok()){
                for item in items {
                    if let Some(cat)=item["category"].as_u64().filter(|&i|i<6) {
                        totals[cat as usize]+=1;
                        let id=item["id"].as_str().unwrap_or("");
                        if acquired.contains(id){owned[cat as usize]+=1;}
                        if disabled.contains(id){any_disabled[cat as usize]=true;}
                    }
                }
            }
            if totals==[0;6] {
                if let Some(counts)=std::fs::read_to_string(root.join("ui/runtime/knowledge_counts.json")).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()){
                    for i in 0..6 {totals[i]=counts[format!("Page{}",i+1)].as_u64().unwrap_or(0) as usize;}
                }
            }
        }
        for (i,category) in ["Primary","Military","Magic","Support","Heroes","Powers"].iter().enumerate() {
            let path=format!("Canvas/KnowledgeMain/Buttons/{category}Btn/Button/CompletedTxt");
            node.set_text(&path,&format!("{}/{}",if all_off{0}else{owned[i]},totals[i]));
            if let Some(txt)=node.find_mut(&path).and_then(|n|n.txt.as_mut()) {
                txt.color=macroquad::prelude::Color::new(1.0,if all_off||any_disabled[i]{0.0}else{1.0},if all_off||any_disabled[i]{0.0}else{1.0},1.0);
            }
        }

    }
    const STATS: &str = "Canvas/PlayerStatsScreen/Stats";
    if node.find(STATS).is_some() {
        // (Another player's profile from the co-op lobby, else this player's.)
        let data=other.as_ref().unwrap_or(own);
        // (Another player's custom picture: the default art with Advanced > Show Other Players' Custom Pictures off.)
        let mine=other.is_none();
        if let Some(banner)=data["profileArtwork"]["profileBanner"].as_str().or_else(||data["profile"]["profileBanner"].as_str()) {
            node.set_sprite(&format!("{STATS}/TopInfo/CustomBanner/Image"),Some(crate::custom_picture::shown(banner,mine,crate::custom_picture::Kind::Banner)));
        }
        if let Some(avatar)=data["profileArtwork"]["profileAvatar"].as_str().or_else(||data["profile"]["profileAvatar"].as_str()) {
            node.set_sprite(&format!("{STATS}/TopInfo/PlayerAvatar/Icon"),Some(crate::custom_picture::shown(avatar,mine,crate::custom_picture::Kind::Avatar)));
        }
        node.set_active(&format!("{STATS}/TopInfo/EmptyBanner"),data["profileArtwork"]["profileBanner"].as_str().is_none_or(str::is_empty));
        node.set_active(&format!("{STATS}/TopInfo/CustomBanner"),data["profileArtwork"]["profileBanner"].as_str().is_some_and(|s|!s.is_empty()));
        let veteran=data["profile"]["veteranRank"].as_f64().unwrap_or(0.0)>0.0;
        node.set_active(&format!("{STATS}/TopInfo/PlayerRank"),!veteran);
        node.set_active(&format!("{STATS}/TopInfo/VeteranPlayerRank"),veteran);
        if let Some(position)=node.find(&format!("{STATS}/TopInfo/PlayerRank")).map(|n|n.rt.pos){
            if let Some(rank)=node.find_mut(&format!("{STATS}/TopInfo/VeteranPlayerRank")){rank.rt.pos=position;}
        }
        // Others: the Others group instead of Own; its follow, friend and team buttons need NK
        // accounts, which RustTD6 has none of (DEVIATIONS.md).
        node.set_active(&format!("{STATS}/Own"),other.is_none());
        node.set_active(&format!("{STATS}/Others"),other.is_some());
        for path in ["FollowBtn","FollowingImg","FriendAdded","AddedToTeam","InviteToTeamBtn","InviteFriendBtn"]{node.set_active(&format!("{STATS}/Others/{path}"),false);}
        node.set_active(&format!("{STATS}/Own/OnlineStatus"),false);
        node.set_active(&format!("{STATS}/Own/PublicSwapButton"),true);
        node.set_active(&format!("{STATS}/FollowerCount"),false);
        node.set_active("Canvas/PlayerStatsScreen/JewelBar/ContextSwitch",false);
        node.set_active("Canvas/PlayerStatsScreen/JewelBar/ContextSwitchButton",false);

        let loc=if initializing{Some(crate::menus::load_loc(&root.join("text/English.xml")))}else{None};
        if let Some(loc)=&loc{
            node.set_text(&format!("{STATS}/OverallStats/StatCategoryDropdown/Text"),loc.get("PlayerStatsOverallStats").map_or("Overall Stats",String::as_str));
        }
        let medals=format!("{STATS}/Medals/MedalScroll/Viewport/MedalContainer");
        node.set_active(&format!("{medals}/MedalPrefab"),false);
        if initializing {
            if let (Some(template),Some(group))=(Node::load(&root.join("ui/prefabs/ProfileMedal.json")),node.find_mut(&format!("{medals}/SpecialMedals"))) {
                group.children.retain(|c|!c.name.ends_with("Badge"));
                for (name,count) in data["medals"]["SpecialMedals"].as_object().into_iter().flatten().filter(|(name,_)|name.ends_with("Badge")) {
                    let mut medal=template.clone();medal.name=name.clone();medal.active=true;
                    medal.set_sprite("",Some(name));medal.set_text("Text",&number(count.as_f64().unwrap_or(0.0)));
                    group.children.push(medal);
                }
            }
        }
        for group in ["SPMedals","CoopMedals","SpecialMedals"] {
            if let Some(row)=node.find_mut(&format!("{medals}/{group}")) {
                row.active=true;
                for medal in &mut row.children {
                    let count=data["medals"][group][&medal.name].as_f64().unwrap_or(0.0) as u64;
                    medal.active=count>0;
                    medal.set_text("Text",&count.to_string());
                }
            }
        }
        node.set_active(&format!("{STATS}/Medals/FoundNothingTxt"),data["medals"].as_object().is_some_and(|groups|groups.values().all(|g|g.as_object().is_none_or(|m|m.is_empty()))));
        node.hide_named(&["FriendCode","OnlineStatus","FollowButton","Accolades"]);
        node.set_text(&format!("{STATS}/TopInfo/PlayerName"),data["displayName"].as_str().unwrap_or(""));
        for (name,key) in [("PlayerRank","rank"),("VeteranPlayerRank","veteranRank")] {
            let base=format!("{STATS}/TopInfo/{name}/XpBar");
            if let Some(rank)=data["profile"][key].as_f64() {
                node.set_text(&format!("{base}/LvlStar/LvlTxt"),&number(rank));
                if rank>=1000.0{if let Some(text)=node.find_mut(&format!("{base}/LvlStar/LvlTxt")).and_then(|n|n.txt.as_mut()){text.auto=true;text.min=12.0;text.wrap=false;}}
                if name=="VeteranPlayerRank" {node.set_active(&format!("{STATS}/TopInfo/{name}"),rank>0.0);}
            }
            let progress=if name=="VeteranPlayerRank"{&data["rankProgress"]["veteran"]}else{&data["rankProgress"]};
            bind_xp(node,&base,progress);
        }
        let content=format!("{STATS}/OverallStats/ConfigureStats/PlayerStats/Stats");
        if initializing {
            let template=Node::load(&root.join("ui/prefabs/ProfileStat.json"))
                .or_else(||node.find(&format!("{STATS}/OverallStats/PublicStats/PlayerStats/Stats/PublicStat")).cloned());
            if let (Some(template),Some(list),Some(loc))=(template,node.find_mut(&content),loc.as_ref()) {
                list.children.clear();
                // PlayerStatsScreen.PopulateStatList: one row per saved stat, labelled by its
                // key's localization (Btd6PlayerStatPair.GetLocalizedText); GetSpecificPlayerStatIndex
                // puts these six first. HYPOTHESIS P-STATORDER: the rest in the localization
                // file's order (Btd6PlayerStats.savedStats' own order isn't reversed). Stats the
                // local profile doesn't record show 0, as a fresh save has them.
                for (key,stat,section,source) in OVERALL_STATS {
                    let value=if source.is_empty(){0.0}else{data[section][source].as_f64().unwrap_or(0.0)};
                    let mut row=template.clone();row.name=format!("AccountStat_{key}");row.active=true;
                    let loc_key=format!("PlayerStats{stat}");
                    let name=if key=="lifetimeTrophies"{"Lifetime Monkey Money"}else{loc.get(&loc_key).map_or(loc_key.as_str(),String::as_str)};
                    row.set_text("Name",name);row.set_text("Value",&number(value));
                    row.set_active("Toggle/Tick",data["visibleStats"][key]==true);
                    list.children.push(row);
                }
            }
        }
        if initializing {
            let rows=node.find(&content).map(|n|n.children.clone()).unwrap_or_default();
            let visible:Vec<Node>=rows.iter().filter(|r|data["visibleStats"][r.name.trim_start_matches("AccountStat_")]==true).cloned().map(|mut r|{r.set_active("Toggle",false);r}).collect();
            node.set_active(&format!("{STATS}/OverallStats/SharedStats"),true);
            node.set_text(&format!("{STATS}/OverallStats/SharedStats"),&format!("Shared {}/7",visible.len()));
            if let Some(public)=node.find_mut(&format!("{STATS}/OverallStats/PublicStats/PlayerStats/Stats")){public.children=visible;}
        }
        for (group,path) in [("heroes","HeroContainer/HeroContent"),("towers","TowerContainer/TowerContent")] {
            let content=format!("{STATS}/TopTowers/{path}");
            if initializing {
                if let (Some(template),Some(list))=(Node::load(&root.join("ui/prefabs/ProfileTopTower.json")),node.find_mut(&content)) {
                    list.children.clear();
                    for (i,item) in data["top"][group].as_array().into_iter().flatten().enumerate() {
                        let mut card=template.clone();card.name=format!("AccountTop{i}");
                        card.set_sprite("Icon",item["icon"].as_str());
                        if let Some(icon)=card.find_mut("Icon").and_then(|n|n.img.as_mut()){icon.color.a=1.0;}
                        card.set_text("Count",&number(item["count"].as_f64().unwrap_or(0.0)));
                        list.children.push(card);
                    }
                }
            }
        }
        node.set_active(&format!("{STATS}/TopTowers/HeroContainer/FoundNothingTxt"),data["top"]["heroes"].as_array().is_some_and(|a|a.is_empty()));
        bind_named_monkeys(node,data,initializing);
        return;
    }
    const PLAYER: &str = "MainMenuCanvas/MainMenu/PlayerInfo";
    const TROPHY_BASE:&str="Canvas/TrophyStoreScreen/Container";
    // No trophies to show: every item is owned (DEVIATIONS.md).
    node.set_active(&format!("{TROPHY_BASE}/TrophiesEarned"),false);
    node.set_active("MainMenuCanvas/MainMenu/BottomButtonGroup/Knowledge/KnowledgeAnim/Button/MKindicator",data["profile"]["knowledgeDisabled"]==true);
    let mk_toggle = "Canvas/KnowledgeMain/EnableDisableAllMK/MKOnOffToggle";
    if node.find(mk_toggle).is_some() {
        let enabled = data["profile"]["knowledgeDisabled"] != true;
        node.set_active(&format!("{mk_toggle}/BtnOn"), enabled);
        crate::frontend::apply_animation(node, toggle_mk_runtime(root), "ToggleMK", if enabled { "ToggleMKOn" } else { "ToggleMKOff" }, None);
    }
    if let (Some(owned),Some(total))=(data["heroCollection"]["owned"].as_u64(),data["heroCollection"]["total"].as_u64()) {
        if total>0 {node.set_text("Canvas/HeroDetailsScreen/LeftSideGroup/HeroCount",&format!("{owned}/{total}"));}
    }
    // The balance: Monkey Money. CommonForegroundScreen.Update: knowledge as N0.
    for (path,key,prefix) in [("Canvas/ForegroundScreen/CashInfo/Layout/CashInfo/Text","monkeyMoney",""),
        ("Canvas/ForegroundScreen/Knowledge/Layout/Knowledge/PointsTxt","knowledgePoints","")] {
        if let Some(value)=data["profile"][key].as_f64(){node.set_text(path,&format!("{prefix}{}",number(value)));}
    }
    // RustTD6 Utility's Unlimited Knowledge Points: the count is infinite (as $∞ for Infinite Cash).
    if data["localProfile"]==true&&crate::modding::utility_on("unlimited_knowledge"){
        node.set_text("Canvas/ForegroundScreen/Knowledge/Layout/Knowledge/PointsTxt","∞");
    }
    if let Some(avatar)=data["profileArtwork"]["profileAvatar"].as_str().or_else(||data["profile"]["profileAvatar"].as_str()){node.set_sprite(&format!("{PLAYER}/PlayerAvatar/Image"),Some(avatar));}
    if let Some(name) = data["displayName"].as_str() {
        node.set_text(&format!("{PLAYER}/Name"), name);
    }
    let veteran=data["profile"]["veteranRank"].as_f64().unwrap_or(0.0)>0.0;
    let rank=&data["profile"][if veteran{"veteranRank"}else{"rank"}];
    if let Some(rank)=rank.as_f64(){
        node.set_text(&format!("{PLAYER}/LvlTxt"),&number(rank));
        if let Some(text)=node.find_mut(&format!("{PLAYER}/LvlTxt")).and_then(|n|n.txt.as_mut()){
            text.auto=true;text.min=12.0;text.wrap=false;
        }
    }
    for (path,normal,vet) in [("LvlStar","LvlHolder","VeteranLvlHolder"),
        ("XpBar","BarfillContainer","BarfillVeteranContainer"),("XpBar/Mask/InnerBar","BarfillBlue","BarfillPurple")]{
        node.set_sprite(&format!("{PLAYER}/{path}"),Some(if veteran{vet}else{normal}));
    }
    bind_xp(node,&format!("{PLAYER}/XpBar"),if veteran{&data["rankProgress"]["veteran"]}else{&data["rankProgress"]});
}

const NAMED:&str="Canvas/PlayerStatsScreen/Stats/NamedMonkeysMenu";
fn bind_named_monkeys(node:&mut Node,data:&serde_json::Value,initializing:bool){
    let items=data["namedMonkeys"].as_array();
    node.set_active(NAMED,items.is_some_and(|v|!v.is_empty()));
    if !initializing{return;}
    node.set_active(&format!("{NAMED}/OpenPurchaseNamedMonkeysBtn"),false);
    node.set_active(&format!("{NAMED}/RenameMonkeyBtn"),false);
    node.set_text(&format!("{NAMED}/Banner/Label"),"Named Monkeys");
    let path=format!("{NAMED}/OptionScroll/Content");
    if let Some(list)=node.find_mut(&path){
        let Some(template)=list.children.first().cloned() else{return;};
        list.children.clear();
        for (i,item) in std::iter::once(None).chain(items.into_iter().flatten().map(Some)).enumerate(){
            let mut row=template.clone();row.name=format!("Named{i}");row.active=true;
            row.set_text("NamedMonkeyPanel/Text",item.and_then(|v|v["name"].as_str()).unwrap_or("All"));
            row.set_sprite("NamedMonkeyPanel/Container/Icon",Some(item.and_then(|v|v["icon"].as_str()).unwrap_or("StatsIconAll")));
            row.set_active("NamedMonkeyPanel/Selected",i==0);
            list.children.push(row);
        }
    }
}
pub(super) fn named_monkey(index:usize)->Option<serde_json::Value>{
    let state=PREVIEW.get()?.try_lock().ok()?;
    state.data.as_ref()?["namedMonkeys"].as_array()?.get(index).cloned()
}
pub(super) fn stats_category(category:&str)->Option<serde_json::Value>{
    let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;
    if category=="Main Game"&&data["localProfile"]==true{return Some(data["stats"].clone());}
    data["statsCategories"].get(category).cloned()
}
pub(super) fn saved_game(map:&str)->Option<serde_json::Value>{
    let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;
    data["savedGames"].as_array()?.iter().find(|v|v["map"].as_str()==Some(map)).cloned()
}
pub(crate) fn number(value:f64)->String {
    let raw=format!("{value:.0}");
    let digits=raw.strip_prefix('-').unwrap_or(&raw);
    let mut result=if raw.starts_with('-'){"-".to_owned()}else{String::new()};
    for (i,c) in digits.chars().enumerate(){if i>0 && (digits.len()-i)%3==0 && c.is_ascii_digit(){result.push(',');}result.push(c);}
    result
}

fn bind_xp(node:&mut Node,base:&str,progress:&serde_json::Value) {
    let fraction=progress["fraction"].as_f64();
    node.set_active(&format!("{base}/Text"),fraction.is_some());
    node.set_active(&format!("{base}/Mask/InnerBar"),fraction.is_some());
    let Some(fraction)=fraction else{return};
    let text=if progress["max"]==true {progress["maxLabel"].as_str().unwrap_or("Max Level").to_owned()}
        else{format!("{}/{}",number(progress["current"].as_f64().unwrap_or(0.0)),number(progress["required"].as_f64().unwrap_or(0.0)))};
    node.set_text(&format!("{base}/Text"),&text);
    if let Some(bar)=node.find_mut(&format!("{base}/Mask/InnerBar")) {
        if let Some(image)=bar.img.as_mut().filter(|i|i.kind==3){image.fill_amount=fraction.clamp(0.0,1.0) as f32;}
        else{bar.rt.amax.x=fraction.clamp(0.0,1.0) as f32;}
    }
}


/// (acquiredKnowledge, disabledKnowledge, knowledgePoints, downloadedAt) for KnowledgeSkillTree states.
pub(super) fn knowledge_profile()->Option<(Vec<String>,Vec<String>,i64,f64)> {
    let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;let profile=&data["profile"];
    let ids=|key:&str|profile[key].as_array().into_iter().flatten().filter_map(|v|v.as_str().map(str::to_owned)).collect();
    Some((ids("acquiredKnowledge"),ids("disabledKnowledge"),profile["knowledgePoints"].as_f64().unwrap_or(0.0) as i64,data["downloadedAt"].as_f64().unwrap_or(0.0)))
}

/// Per Trophy Store catalogue entry (trophy_items.json order): [owned, enabled, favourite, canEnable],
/// with the snapshot's downloadedAt. The Trophy Store page binds these (TrophyItemPanel.Bind).
pub(super) fn trophy_account()->Option<(Vec<[bool;4]>,f64)> {
    let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;
    let rows=data["trophyOwnership"].as_array()?.iter().map(|r|[r["owned"]==true,r["enabled"]==true,r["favorite"]==true,r["canEnable"]==true]).collect();
    Some((rows,data["downloadedAt"].as_f64().unwrap_or(0.0)))
}

/// Only copy the music entitlement inputs when the cached account changes.
/// Reading these never contacts the service or changes the official inventory.
pub(crate) fn music_ownership(previous:Option<(bool,u64)>)->Option<(std::collections::HashSet<String>,(bool,u64))> {
    let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;
    let revision=(data["localProfile"]==true,data["downloadedAt"].as_f64().unwrap_or(0.0).to_bits());
    if previous==Some(revision){return None;}
    let owned=data["profile"]["trophyStorePurchasedItems"].as_object().into_iter().flatten().map(|(id,_)|id.clone()).collect();
    Some((owned,revision))
}

/// PowersSelectScreen inputs: powersData (PowerData quantity/isNew), seenPowers,
/// powersProSaveData.dataByPower and the Monkey Knowledge used by GetModdedPowers.
pub(crate) struct PowerAccount {
    pub data:std::collections::HashMap<String,(f64,bool)>,
    pub seen:std::collections::HashSet<String>,
    /// PowersProPowerSaveData: xp, unlockedTier, seenUnlockPro, seenUnlockTier.
    pub pro:std::collections::HashMap<String,(f64,f64,bool,f64)>,
    pub knowledge:std::collections::HashSet<String>,
    pub knowledge_disabled:bool,
}
pub(crate) fn power_account()->Option<PowerAccount> {
    let state=PREVIEW.get()?.try_lock().ok()?;let profile=&state.data.as_ref()?["profile"];
    let set=|key:&str|profile[key].as_array().into_iter().flatten().filter_map(|v|v.as_str().map(str::to_owned)).collect();
    let num=|v:&serde_json::Value|v.as_f64().or_else(||v.as_bool().map(f64::from)).unwrap_or(0.0);
    Some(PowerAccount {
        data:profile["powersData"].as_object().into_iter().flatten()
            .map(|(k,v)|(k.clone(),(num(&v["quantity"]),v["isNew"]==true))).collect(),
        seen:set("seenPowers"),
        pro:profile["powersProSaveData"]["dataByPower"].as_object().into_iter().flatten()
            .map(|(k,v)|(k.clone(),(num(&v["xp"]),num(&v["unlockedTier"]),v["seenUnlockPro"]==true,num(&v["seenUnlockTier"])))).collect(),
        knowledge:set("acquiredKnowledge"),
        knowledge_disabled:profile["knowledgeDisabled"]==true,
    })
}

pub fn trophy_favorite(index:usize)->bool {
    PREVIEW.get().and_then(|p|p.try_lock().ok()).and_then(|p|p.data.as_ref().map(|d|d["trophyOwnership"][index]["favorite"]==true)).unwrap_or(false)
}

/// Returns MapButton.Init's border level (borderAnimator integer): 0 basic, 1 bronze, 2 silver,
/// 3 gold, 4 black CHIMPS; None without account data.
pub fn bind_map_mode(node:&mut Node,path:&str,id:&str,coop:bool)->Option<u8> {
    if coop {
        if let Some(divisions)=node.find_mut(&format!("{path}/MapMask/CoopMapDivisions")){
            for division in &mut divisions.children{division.active=division.name=="FreeForAll";}
        }
    }
    let state=PREVIEW.get().and_then(|p|p.try_lock().ok())?;
    let data=state.data.as_ref()?;
    let map=&data["profile"]["mapInfo"]["maps"][id]["difficult"];
    let border=map_border(map,if coop{"coopModes"}else{"modes"});
    node.set_sprite(&format!("{path}/Bg"),Some(border));
    node.set_active(&format!("{path}/EmptyMedalContainer"),true);
    if let Some(tile)=node.find_mut(path){tile.hide_named(&["Stars"]);}
    let level=match border {"MapPanel"=>0,"MainBGPanelBronze"=>1,"MainBGPanelSilver"=>2,"MainBGPanelYellow"=>3,_=>4};
    // MapButton.Init: chimpsHematiteSparkles for a black-CHIMPS border, chimpsGoldSparkles for gold.
    node.set_active(&format!("{path}/ChimpsSparklesFxHematite"),level==4);
    node.set_active(&format!("{path}/ChimpsGlintsFxGold"),level==3);
    for (group,key) in [("Medals","modes"),("CoopMedals","coopModes")] {
        node.set_active(&format!("{path}/{group}"),group==if coop{"CoopMedals"}else{"Medals"});
        for difficulty in ["Easy","Medium","Hard"] {
            if let Some(row)=node.find_mut(&format!("{path}/{group}/{difficulty}")) {
                row.active=true;
                for medal in &mut row.children {
                    let mode=if medal.name=="SpecialClicks" {"Clicks"}else{&medal.name};
                    let packed=map[difficulty][key][mode].as_u64().unwrap_or(0);
                    let completed=((packed>>20)&65535)+((packed>>36)&65535)>0;
                    medal.active=completed && match medal.name.as_str(){"Clicks"=>packed&8==0,"SpecialClicks"=>packed&8!=0,_=>true};
                }
            }
        }
    }
    Some(level)
}

/// The co-op lobby's map pane (MapInfoPane.ShowMedals): this player's co-op medals on map `id`,
/// and its background regular, gold (every medal) or black (every medal with black CHIMPS).
pub fn bind_lobby_medals(node:&mut Node,pane:&str,id:&str){
    let Some(state)=PREVIEW.get().and_then(|p|p.try_lock().ok()) else{return};
    let Some(data)=state.data.as_ref() else{return};
    let map=&data["profile"]["mapInfo"]["maps"][id]["difficult"];
    node.set_active(&format!("{pane}/MedalContainer"),true);
    for difficulty in ["Easy","Medium","Hard"] {
        if let Some(row)=node.find_mut(&format!("{pane}/MedalContainer/CoopMedals/{difficulty}")) {
            row.active=true;
            for medal in &mut row.children {
                let mode=if medal.name=="SpecialClicks" {"Clicks"}else{&medal.name};
                let packed=map[difficulty]["coopModes"][mode].as_u64().unwrap_or(0);
                let completed=((packed>>20)&65535)+((packed>>36)&65535)>0;
                medal.active=completed && match medal.name.as_str(){"Clicks"=>packed&8==0,"SpecialClicks"=>packed&8!=0,_=>true};
            }
        }
    }
    let border=map_border(map,"coopModes");
    let (all,black)=(matches!(border,"MainBGPanelYellow"|"MainBgPanelHematite"),border=="MainBgPanelHematite");
    node.set_active(&format!("{pane}/RegularBackground"),!all);
    node.set_active(&format!("{pane}/ChimpsGlintsFxGold"),all&&!black);
    node.set_active(&format!("{pane}/ChimpsSparklesFxHematite"),all&&black);
}

// MapButton's five native background assets; completion is cumulative by difficulty.
fn map_border(map:&serde_json::Value,mode_key:&str)->&'static str {
    let won=|difficulty:&str,mode:&str| {
        let p=map[difficulty][mode_key][mode].as_u64().unwrap_or(0);
        ((p>>20)&65535)+((p>>36)&65535)>0
    };
    if !["Standard","PrimaryOnly","Deflation"].iter().all(|m|won("Easy",m)){return "MapPanel";}
    if !["Standard","MilitaryOnly","Apopalypse","Reverse"].iter().all(|m|won("Medium",m)){return "MainBGPanelBronze";}
    if !["Standard","MagicOnly","AlternateBloonsRounds","DoubleMoabHealth","HalfCash","Impoppable","Clicks"].iter().all(|m|won("Hard",m)){return "MainBGPanelSilver";}
    if map["Hard"][mode_key]["Clicks"].as_u64().unwrap_or(0)&8!=0{"MainBgPanelHematite"}else{"MainBGPanelYellow"}
}
#[cfg(test)]
mod map_border_tests {
    use super::*;
    #[test]
    fn cumulative_medals_select_native_borders_and_black_chimps_is_distinct(){
        let mut map=serde_json::json!({});
        assert_eq!(map_border(&map,"modes"),"MapPanel");
        for (difficulty,modes,border) in [
            ("Easy",vec!["Standard","PrimaryOnly","Deflation"],"MainBGPanelBronze"),
            ("Medium",vec!["Standard","MilitaryOnly","Apopalypse","Reverse"],"MainBGPanelSilver"),
            ("Hard",vec!["Standard","MagicOnly","AlternateBloonsRounds","DoubleMoabHealth","HalfCash","Impoppable","Clicks"],"MainBGPanelYellow")
        ] {
            for mode in modes {map[difficulty]["modes"][mode]=serde_json::json!(1u64<<20);}
            assert_eq!(map_border(&map,"modes"),border);
        }
        map["Hard"]["modes"]["Clicks"]=serde_json::json!((1u64<<20)|8);
        assert_eq!(map_border(&map,"modes"),"MainBgPanelHematite");
        assert_eq!(map_border(&map,"coopModes"),"MapPanel");
    }
}

pub(crate) fn player_name()->Option<String>{let state=PREVIEW.get()?.try_lock().ok()?;let data=state.data.as_ref()?;Some(data["displayName"].as_str()?.trim()).filter(|name|!name.is_empty()).map(str::to_owned)}
pub(crate) fn is_local()->bool{PREVIEW.get().and_then(|s|s.try_lock().ok()).and_then(|s|s.data.as_ref().map(|d|d["localProfile"]==true)).unwrap_or(true)}
pub(crate) fn refresh_local(root:&Path){if is_local(){if let Ok(mut state)=preview_state(root).lock(){state.data=Some(crate::local_profile::preview(root));state.bound.clear();}}}


/// ModeSelectUI: binds each mode button's earned medal (including Black CHIMPS Ruby vs Hematite)
/// and Monkey Money payout preview (LargeAmount on first clear, SmallAmount on replay).
pub(super) fn bind_mode_button(
    node:&mut Node,
    btn:&str,
    map:&str,
    tier:u32,
    difficulty:&str,
    button_name:&str,
    mode_name:&str,
    coop:bool,
    rewards_title:&str,
){
    let variant=mode_name.rsplit(' ').next().unwrap_or(mode_name);
    if variant=="Sandbox"{return;}
    let mode_key=match variant {"CHIMPS"=>"Clicks",_=>variant};
    let state=PREVIEW.get().and_then(|s|s.try_lock().ok());
    let data=state.as_ref().and_then(|s|s.data.as_ref());
    let packed=data.map(|d|d["profile"]["mapInfo"]["maps"][map]["difficult"][difficulty][if coop{"coopModes"}else{"modes"}][mode_key].as_u64().unwrap_or(0)).unwrap_or(0);
    let completed=((packed>>20)&65535)+((packed>>36)&65535)>0;
    let black=button_name=="Clicks" && packed&8!=0;
    node.set_active(&format!("{btn}/Medal"),completed);
    if button_name=="Clicks"{
        node.set_active(&format!("{btn}/Medal/Image"),completed && !black);
        node.set_active(&format!("{btn}/Medal/Image2"),completed && black);
    }
    let first=!completed;
    // The same rule as local_profile::money_reward (MapInfoManager: 75 / 125 / 200 by difficulty,
    // 300 for Impoppable and CHIMPS).
    let base:u32=match (difficulty,mode_key) {("Hard","Impoppable"|"Clicks")=>300,("Hard",_)=>200,("Medium",_)=>125,_=>75};
    let amount=(f64::from(base*(tier.min(3)+1))/if first{1.0}else{5.0}).round() as u32;
    let rewards=format!("{btn}/LockedState/Rewards");
    node.set_text(&format!("{rewards}/RewardsTitle"),rewards_title);
    for (group,on) in [("LargeAmount",first),("SmallAmount",!first)]{
        node.set_active(&format!("{rewards}/RewardLoots/MMRewardsModeSelectScreen/{group}"),on);
        node.set_text(&format!("{rewards}/RewardLoots/MMRewardsModeSelectScreen/{group}/CashReward"),&amount.to_string());
    }
}

/// DifficultySelectMmItems previews the largest available mode payout in each category.
/// These are visual reference amounts; local progression grants no currency.
pub(super) fn difficulty_reward(map:&str,tier:u32,difficulty:&str,coop:bool)->(u32,bool){
    let state=PREVIEW.get().and_then(|s|s.try_lock().ok());
    let data=state.as_ref().and_then(|s|s.data.as_ref());
    let modes:&[(&str,u32)]=match difficulty {
        "Easy"=>&[("Standard",75),("PrimaryOnly",75),("Deflation",75)],
        "Medium"=>&[("Standard",125),("MilitaryOnly",125),("Apopalypse",125),("Reverse",125)],
        _=>&[("Standard",200),("MagicOnly",200),("AlternateBloonsRounds",200),("DoubleMoabHealth",200),("HalfCash",200),("Impoppable",300),("Clicks",300)],
    };
    modes.iter().map(|(mode,amount)|{
        let packed=data.map(|d|d["profile"]["mapInfo"]["maps"][map]["difficult"][difficulty][if coop{"coopModes"}else{"modes"}][mode].as_u64().unwrap_or(0)).unwrap_or(0);
        let first=((packed>>20)&65535)+((packed>>36)&65535)==0;
        // As local_profile::money_reward.
        let money=f64::from(amount*(tier.min(3)+1))/if first{1.0}else{5.0};
        (money.round() as u32,first)
    }).max().unwrap_or((0,false))
}

/// The Overall Stats rows: (row id, PlayerStats<loc key>, section of the local profile's data,
/// its key there; "" when it isn't recorded). Row ids are the profile's keys where it had them
/// (its shared-stat selections use them).
const OVERALL_STATS:[(&str,&str,&str,&str);34]=[
    ("gamesPlayed","GamesPlayed","stats","gamesPlayed"),("completedGame","GamesWon","profile","completedGame"),
    ("highestSeenRound","HighestRound","profile","highestSeenRound"),
    ("highestSeenRoundCurrentVersion","HighestRoundCurrentVersion","profile","highestSeenRoundCurrentVersion"),
    ("highestRoundCHIMPS","HighestRoundCHIMPS","",""),("highestRoundDeflation","HighestRoundDeflation","",""),
    ("totalTowersPlaced","MonkeysPlaced","stats","totalTowersPlaced"),("bloonsPopped","PopCount","stats","bloonsPopped"),
    ("coopBloonsPopped","CoopPopCount","",""),("camosPopped","CamoPopped","stats","camosPopped"),
    ("leadPopped","LeadPopped","stats","leadPopped"),("purplesPopped","PurplePopped","stats","purplesPopped"),
    ("regrowPopped","RegrowPopped","stats","regrowPopped"),("ceramicsPopped","CeramicPopped","stats","ceramicsPopped"),
    ("moabsPopped","MoabsPopped","stats","moabsPopped"),("bfbsPopped","BfbsPopped","stats","bfbsPopped"),
    ("zomgsPopped","ZomgsPopped","stats","zomgsPopped"),("ddtsPopped","DdtsPopped","stats","ddtsPopped"),
    ("badsPopped","BadsPopped","stats","badsPopped"),("bloonsLeaked","BloonsLeaked","stats","bloonsLeaked"),
    ("cashEarned","CashGenerated","stats","cashEarned"),("cashGifted","CashGifted","",""),
    ("totalAbilitiesActivated","AbilitiesUsed","stats","totalAbilitiesActivated"),
    ("totalPowersActivated","PowersUsed","stats","totalPowersActivated"),("instaMonkeysUsed","InstaMonkeysUsed","stats","instaMonkeysUsed"),
    ("dailysOpened","DailysOpened","",""),("challengesCompleted","ChallengesCompleted","",""),
    ("totalCompletedOdysseys","OdysseysCompleted","profile","totalCompletedOdysseys"),
    // Wins pay Monkey Money, not trophies: this row is everything ever won (DEVIATIONS.md).
    ("lifetimeTrophies","LifetimeTrophies","profile","lifetimeMonkeyMoney"),("necroBloons","NecroBloons","",""),
    ("transformingTonics","TransformingTonics","",""),("bossesPopped","BossesPopped","stats","bossesPopped"),
    ("damageDoneToBosses","DamageDoneToBosses","stats","damageDoneToBosses"),("monkeysUpgraded","MonkeysUpgraded","",""),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_mk_clips_tint_txt_and_btn() {
        let root = std::path::Path::new("../local_extracted");
        if !root.join("ui/prefabs/KnowledgeMainUI.json").exists() { return; }
        let mut node = Node::load(&root.join("ui/prefabs/KnowledgeMainUI.json")).unwrap();
        let runtime = toggle_mk_runtime(root);
        let mk = "Canvas/KnowledgeMain/EnableDisableAllMK/MKOnOffToggle";
        assert!(crate::frontend::apply_animation(&mut node, runtime, "ToggleMK", "ToggleMKOff", None));
        let off_txt = node.find(&format!("{mk}/TxtOn")).unwrap().txt.as_ref().unwrap().color;
        assert!(off_txt.r < 0.3 && off_txt.g < 0.2, "off txt color={off_txt:?}");
        assert!(crate::frontend::apply_animation(&mut node, runtime, "ToggleMK", "ToggleMKOn", None));
        let on_txt = node.find(&format!("{mk}/TxtOn")).unwrap().txt.as_ref().unwrap().color;
        assert!((on_txt.r - 1.0).abs() < 0.01 && (on_txt.g - 1.0).abs() < 0.01, "on txt color={on_txt:?}");
    }
}

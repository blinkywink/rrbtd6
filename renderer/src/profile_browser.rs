//! Native profile cosmetics picker; cloud selections preview, local selections persist.
use crate::uitree::Node;
use macroquad::prelude::*;
use serde_json::Value;
use std::path::Path;
const BASE:&str="Canvas/PlayerStatsScreen";
const DROPDOWN:&str="Canvas/PlayerStatsScreen/Stats/OverallStats/StatCategoryDropdown";
const OPTIONS:&str="Canvas/StatsCategoryOptions";
/// The stat categories (StatCategoryDropdown). Main Game, Rogue and Frontier are gone
/// (DEVIATIONS.md): Overall Stats is the only one, so the dropdown is a plain title.
const CATEGORIES:[&str;1]=["Overall Stats"];
const CUSTOM_CARD:&str="CosmeticCustom";
pub(super) const MODAL:&str="Canvas/PlayerStatsScreen/SettingsMenu";
pub(super) struct Browser {category:usize,dropdown:bool,public_stats:bool,root:std::path::PathBuf,catalog:Value,runtime:Value,open:bool,banners:bool,selected:Option<usize>,began:Option<f64>,closing:bool,equipped:[Option<String>;2],overall:Option<(Vec<Node>,Vec<Node>,String)>,named:Option<usize>,pub stats_changed:bool,custom:Custom}
/// The Custom slot's state: the picture hashes in use (avatar, banner), the picture being chosen,
/// and what went wrong with the last one.
#[derive(Default)]
struct Custom{digests:[String;2],job:Option<crate::custom_picture::Job>,note:Option<String>}
impl Browser {
    pub fn load(root:&Path,node:&mut Node)->Option<Self>{
        let catalog:Value=serde_json::from_str(&std::fs::read_to_string(root.join("ui/runtime/profile_cosmetics.json")).ok()?).ok()?;
        let mut runtime:Value=serde_json::from_str(&std::fs::read_to_string(root.join("ui/runtime/PlayerStatsUI.json")).ok()?).ok()?;
        if let Some(animators)=runtime["animators"].as_array_mut(){animators.retain(|a|a["controller"]=="PlayerStatsSettings");}
        for (category,template,group) in [("avatars","ProfileAvatarItem","ScrollAvatar/AvatarGroup"),("banners","ProfileBannerItem","ScrollBanner/BannerGroup")] {
            let template=Node::load(&root.join(format!("ui/prefabs/{template}.json")))?;
            if let Some(list)=node.find_mut(&format!("{MODAL}/Panel/Container/{group}")){
                list.children=catalog[category].as_array().into_iter().flatten().enumerate().map(|(i,item)|{
                    let mut card=template.clone();card.name=format!("Cosmetic{i}");card.active=true;
                    card.set_sprite("Image",item["icon"].as_str());
                    card.hide_named(&["Selected","EquippedTick","TrophyStoreCost","IapStoreLock","QuestLock","LimitedTime"]);
                    card
                }).collect();
                // The Custom slot (DEVIATIONS.md), first: the player's own picture, chosen from a file.
                let mut card=template.clone();card.name=CUSTOM_CARD.into();card.active=true;
                card.hide_named(&["Selected","EquippedTick","TrophyStoreCost","IapStoreLock","QuestLock","LimitedTime"]);
                list.children.insert(0,card);
            }
        }
        node.set_active(&format!("{DROPDOWN}/Arrow"),CATEGORIES.len()>1);
        let own=crate::local_profile::get(root);
        let mut browser=Self{category:0,dropdown:false,public_stats:false,root:root.to_owned(),catalog,runtime,open:false,banners:false,selected:None,began:None,closing:false,equipped:[None,None],overall:None,named:None,stats_changed:false,custom:Custom{digests:[own.custom_avatar,own.custom_banner],..Default::default()}};
        // Another player's profile: their public stats only (PlayerStatsScreen for others).
        if super::account_preview::viewing_other(){browser.public_stats=true;browser.stats_view(node);}
        if let Ok(tab)=std::env::var("RRBTD6_PROFILE_PICKER"){
            browser.open=true;node.set_active(MODAL,true);browser.tab(node,tab=="banners");
        }
        Some(browser)
    }
    pub fn modal(&self)->Option<&'static str>{if self.dropdown{Some(OPTIONS)}else{self.open.then_some(MODAL)}}
    pub fn dismiss(&mut self,node:&mut Node)->bool{
        if self.dropdown{self.dropdown=false;node.set_active(OPTIONS,false);return true;}
        if !self.open{return false;}
        if !self.closing{self.closing=true;self.began=None;}
        node.set_active(MODAL,true);true
    }
    pub fn animate(&mut self,node:&mut Node){
        if self.dropdown{self.position_categories(node);}
        if self.overall.is_none()&&node.find(&format!("{BASE}/Stats/OverallStats/ConfigureStats/PlayerStats/Stats"))
            .is_some_and(|n|n.children.iter().any(|r|r.name.starts_with("AccountStat_"))){
            if let Some(category)=std::env::var("RRBTD6_PROFILE_CATEGORY").ok().and_then(|v|v.parse::<usize>().ok()).filter(|&i|i<4){
                self.select_category(node,category);
                if std::env::var_os("RRBTD6_PROFILE_DROPDOWN").is_some(){self.open_categories(node);}
            }
        }
        self.stats_view(node);
        if !self.open{return;}
        self.sync_equipped(node);self.poll_job(node);
        let clip=if self.closing{"ClosedSettings"}else{"OpenSettings"};
        let complete=super::apply_animation(node,&self.runtime,"PlayerStatsSettings",clip,
            Some(self.began.map(|t|(get_time()-t) as f32).unwrap_or(0.0)));
        if self.closing && complete && self.began.is_some(){
            self.open=false;self.closing=false;self.began=None;node.set_active(MODAL,false);return;
        }
        self.show_tab(node);
        // Cloud writes remain disabled. The native error strip is only needed when a
        // different cosmetic is selected, rather than covering the grid while browsing.
        for name in ["Confirm","Buy","IapBuy","Remove","Quest","GoBtn"]{node.set_active(&format!("{MODAL}/Panel/{name}"),false);}
        let local=super::account_preview::is_local();
        let changed=self.changed();
        node.set_active(&format!("{MODAL}/Panel/Confirm"),local && changed);
        // The Custom slot: a note while one is chosen or failed.
        let on_custom=self.selected.is_some_and(|j|j==self.catalog_len()&&!self.custom.digests[self.banners as usize].is_empty());
        let note=self.custom.note.clone().or_else(||self.custom.job.is_some().then(||"Choosing a picture...".to_owned()))
            .or_else(||on_custom.then(||"Click the Custom slot again to replace the picture.".to_owned()));
        node.set_active(&format!("{MODAL}/Panel/InfoMessage"),(!local && changed)||(local&&note.is_some()));
        node.set_text(&format!("{MODAL}/Panel/InfoMessage/Text"),note.as_deref().unwrap_or("Choose artwork for your local profile."));
    }
    pub fn presented(&mut self){if self.open && self.began.is_none(){self.began=Some(get_time());}}
    /// How many catalogue cosmetics the open tab has: the Custom slot is the card after them.
    fn catalog_len(&self)->usize{self.catalog[if self.banners{"banners"}else{"avatars"}].as_array().map_or(0,Vec::len)}
    /// A different cosmetic (the Custom slot included) than the one worn is selected, and may be bought or chosen:
    /// the native Confirm button shows.
    fn changed(&self)->bool{
        self.selected.is_some() && self.selected!=self.equipped_index()
            && !self.selected.is_some_and(|j|self.locked(self.banners as usize,j).is_some())
    }
    fn equipped_index(&self)->Option<usize>{
        let category=if self.banners{"banners"}else{"avatars"};
        let icon=self.equipped[self.banners as usize].as_deref()?;
        // (The custom picture in use: the Custom slot, after the catalogue's. A different custom picture
        // - one worn before the slot's was replaced, or in co-op - isn't the slot's, so the slot can be chosen.)
        if rrbtd6_coop::pictures::is_sprite_name(icon){
            let digest=self.custom.digests[self.banners as usize].as_str();
            return (!digest.is_empty()&&rrbtd6_coop::pictures::sprite_name(digest)==icon).then(||self.catalog_len());
        }
        self.catalog[category].as_array()?.iter().position(|item|item["icon"].as_str()==Some(icon))
    }
    fn sync_equipped(&mut self,node:&mut Node){
        let current=["PlayerAvatar/Icon","CustomBanner/Image"].map(|path|
            node.find(&format!("{BASE}/Stats/TopInfo/{path}")).and_then(|n|n.img.as_ref()).and_then(|i|i.sprite.clone()));
        if self.equipped!=current{
            self.equipped=current;self.selected=self.equipped_index();self.refresh_cards(node);
        }
    }
    /// A Trophy Store cosmetic the player hasn't bought (PopulateAvatarItem's TrophyStoreCost):
    /// never here, as every Trophy Store item is owned (DEVIATIONS.md).
    fn locked(&self,_banners:usize,_index:usize)->Option<i64>{None}
    fn refresh_cards(&self,node:&mut Node){
        let locks:Vec<Vec<Option<i64>>>=[("avatars",0),("banners",1)].iter().map(|(category,i)|
            (0..self.catalog[*category].as_array().map_or(0,|a|a.len())).map(|j|self.locked(*i,j)).collect()).collect();
        for (i,(category,group)) in [("avatars","ScrollAvatar/AvatarGroup"),("banners","ScrollBanner/BannerGroup")].iter().enumerate(){
            if let Some(list)=node.find_mut(&format!("{MODAL}/Panel/Container/{group}")){
                for card in list.children.iter_mut(){
                    // (Cards are named by their catalogue index; the Custom slot, first, has none.)
                    let j=card.name.strip_prefix("Cosmetic").and_then(|n|n.parse::<usize>().ok()).unwrap_or(usize::MAX);
                    let lock=locks[i].get(j).copied().flatten();
                    card.set_active("TrophyStoreCost",lock.is_some());
                    if let Some(price)=lock{card.set_text("TrophyStoreCost/TextCount",&price.to_string());}
                    let custom=card.name==CUSTOM_CARD;
                    let name=if custom{(!self.custom.digests[i].is_empty()).then(||rrbtd6_coop::pictures::sprite_name(&self.custom.digests[i]))}else{self.catalog[category][j]["icon"].as_str().map(str::to_owned)};
                    if custom{
                        // Empty: an outline of the slot with a plus, waiting for a picture.
                        card.set_sprite("Image",Some(name.as_deref().unwrap_or(if i==1{"CustomBannerSlot"}else{"CustomAvatarSlot"})));
                    }
                    card.set_active("EquippedTick",name.is_some()&&self.equipped[i].as_deref()==name.as_deref());
                    let index=if custom{self.catalog[category].as_array().map_or(0,Vec::len)}else{j};
                    card.set_active("Selected",self.banners as usize==i && self.selected==Some(index));
                }
            }
        }
    }
    fn stats_view(&self,node:&mut Node){
        node.set_active(&format!("{BASE}/Stats/OverallStats/PublicStats"),self.public_stats);
        node.set_active(&format!("{BASE}/Stats/OverallStats/ConfigureStats"),!self.public_stats);
        node.set_text(&format!("{BASE}/Stats/Own/PublicSwapButton/Text"),if self.public_stats{"All Stats"}else{"Public Stats"});
    }
    fn tab(&mut self,node:&mut Node,banners:bool){
        self.banners=banners;self.custom.note=None;self.sync_equipped(node);self.selected=self.equipped_index();self.refresh_cards(node);
        self.show_tab(node);
    }
    fn show_tab(&self,node:&mut Node){
        let banners=self.banners;
        for (name,on) in [("Avatars",!banners),("Banners",banners)] {
            node.set_active(&format!("{MODAL}/Panel/Tabs/{name}/BgSelected"),on);
            node.set_active(&format!("{MODAL}/Panel/Tabs/{name}/Bg"),true);
        }
        node.set_active(&format!("{MODAL}/Panel/Container/ScrollAvatar"),!banners);
        node.set_active(&format!("{MODAL}/Panel/Container/ScrollBanner"),banners);
    }
    fn select_named(&mut self,node:&mut Node,index:usize){
        self.category=0;
        node.set_active(&format!("{BASE}/Stats/OverallStats/SharedStats"),true);
        let base=format!("{BASE}/Stats/OverallStats");
        let private=format!("{base}/ConfigureStats/PlayerStats/Stats");
        let public=format!("{base}/PublicStats/PlayerStats/Stats");
        if self.overall.is_none(){
            let rows=|path:&str|node.find(path).map(|n|n.children.clone()).unwrap_or_default();
            let shared=node.find(&format!("{base}/SharedStats")).and_then(|n|n.txt.as_ref()).map(|t|t.text.clone()).unwrap_or_default();
            self.overall=Some((rows(&private),rows(&public),shared));
        }
        let mut rows=Vec::new();let mut shared_rows=Vec::new();
        let title;
        if index==0{
            let Some((all,visible,shared))=&self.overall else{return;};
            rows=all.clone();shared_rows=visible.clone();
            node.set_text(&format!("{base}/SharedStats"),shared);title="Overall Stats".to_owned();self.named=None;
        }else{
            let Some(item)=super::account_preview::named_monkey(index-1) else{return;};
            let Some(template)=Node::load(&self.root.join("ui/prefabs/ProfileStat.json")) else{return;};
            for (key,label,id) in NAMED_STATS{
                let Some(value)=item["stats"][key].as_f64() else{continue;};
                let mut row=template.clone();row.name=format!("NamedStat_{key}");row.active=true;
                row.set_text("Name",label);row.set_text("Value",&super::account_preview::number(value));
                let visible=item["visible"][format!("PlayerStats{id}")]==true;
                row.set_active("Toggle/Tick",visible);
                if visible{let mut shared=row.clone();shared.set_active("Toggle",false);shared_rows.push(shared);}
                rows.push(row);
            }
            node.set_text(&format!("{base}/SharedStats"),&format!("Shared {}/7",shared_rows.len()));
            title=item["name"].as_str().unwrap_or("Monkey Stats").to_owned();self.named=Some(index-1);
        }
        if let Some(list)=node.find_mut(&private){list.children=rows;}
        if let Some(list)=node.find_mut(&public){list.children=shared_rows;}
        node.set_text(&format!("{base}/StatCategoryDropdown/Text"),&title);
        if let Some(list)=node.find_mut(&format!("{BASE}/Stats/NamedMonkeysMenu/OptionScroll/Content")){
            for (i,row) in list.children.iter_mut().enumerate(){row.set_active("NamedMonkeyPanel/Selected",i==index);}
        }
        self.stats_changed=true;
    }
    fn open_categories(&mut self,node:&mut Node){
        let Some(rect)=node.rect(DROPDOWN)else{return;};
        let Some(mut options)=node.find(&format!("{DROPDOWN}/Template")).cloned()else{return;};
        let Some(template)=options.find("Viewport/Content/Item").cloned()else{return;};
        options.name="StatsCategoryOptions".into();options.active=true;
        options.rt.amin=vec2(0.0,1.0);options.rt.amax=options.rt.amin;options.rt.pivot=vec2(0.0,1.0);
        let scale=crate::hud::Hud::canvas_scale();
        options.rt.pos=vec2(rect.x/scale,-(rect.y+rect.h)/scale);options.rt.size=vec2(rect.w/scale,480.0);
        // TMP_Dropdown instantiates its template on the root canvas, above scroll masks.
        // The two unresolved Unity built-in sprites are solid UI surfaces.
        if let Some(img)=options.img.as_mut(){img.sprite=None;}
        if let Some(view)=options.find_mut("Viewport"){view.img=None;view.clip=true;}
        if let Some(content)=options.find_mut("Viewport/Content"){
            content.rt.size.y=480.0;
            content.children=CATEGORIES.iter().enumerate().map(|(i,label)|{
                let mut row=template.clone();row.name=format!("Option{i}");row.active=true;row.rt.pos.y=-(i as f32)*120.0;
                row.set_text("Item Label",label);row.set_active("Item Selected",i==self.category);row
            }).collect();
        }
        if let Some(canvas)=node.find_mut("Canvas"){
            canvas.children.retain(|n|n.name!="StatsCategoryOptions");canvas.children.push(options);self.dropdown=true;
        }
    }
    fn position_categories(&self,node:&mut Node){
        let Some(rect)=node.rect(DROPDOWN)else{return;};
        let scale=crate::hud::Hud::canvas_scale();
        if let Some(options)=node.find_mut(OPTIONS){
            options.rt.pos=vec2(rect.x/scale,-(rect.y+rect.h)/scale);
            options.rt.size.x=rect.w/scale;
        }
    }
    fn select_category(&mut self,node:&mut Node,index:usize){
        self.select_named(node,0);self.category=index;
        if index==0{return;}
        let values=super::account_preview::stats_category(CATEGORIES[index]).unwrap_or_default();
        let Some((all,visible,_))=&self.overall else{return;};
        for (path,source) in [("ConfigureStats",all),("PublicStats",visible)]{
            let rows=source.iter().filter_map(|row|{
                let key=row.name.strip_prefix("AccountStat_")?;let value=values[key].as_f64()?;
                let mut row=row.clone();row.set_text("Value",&super::account_preview::number(value));
                // Per-category public selections are not writable yet.
                row.set_active("Toggle",false);Some(row)
            }).collect();
            if let Some(list)=node.find_mut(&format!("{BASE}/Stats/OverallStats/{path}/PlayerStats/Stats")){list.children=rows;}
        }
        node.set_active(&format!("{BASE}/Stats/OverallStats/SharedStats"),false);
        node.set_text(&format!("{DROPDOWN}/Text"),CATEGORIES[index]);self.stats_changed=true;
    }
    pub fn click(&mut self,node:&mut Node,pointer:Vec2)->bool{
        if self.closing{return true;}
        if self.dropdown{
            let picked=(0..4).find(|i|node.rect(&format!("{OPTIONS}/Viewport/Content/Option{i}")).is_some_and(|r|r.contains(pointer)));
            self.dropdown=false;node.set_active(OPTIONS,false);
            if let Some(i)=picked{self.select_category(node,i);}
            return true;
        }
        if CATEGORIES.len()>1 && !self.open && node.rect(DROPDOWN).is_some_and(|r|r.contains(pointer)){self.open_categories(node);return true;}
        let hit=|node:&Node,path:&str|node.rect(path).is_some_and(|r|r.contains(pointer));
        if !self.open && node.in_view(&format!("{BASE}/Stats/NamedMonkeysMenu/OptionScroll"),pointer){
            let path=format!("{BASE}/Stats/NamedMonkeysMenu/OptionScroll/Content");
            let selected=node.find(&path).and_then(|list|list.children.iter().enumerate().find(|(_,row)|hit(node,&format!("{path}/{}",row.name))).map(|(i,_)|i));
            if let Some(index)=selected{self.select_named(node,index);return true;}
        }
        if super::account_preview::viewing_other(){return false;}
        if !self.open && hit(node,&format!("{BASE}/Stats/Own/PublicSwapButton")) {
            self.public_stats=!self.public_stats;self.stats_view(node);return true;
        }
        if !self.open && !self.public_stats && super::account_preview::is_local()
            && node.in_view(&format!("{BASE}/Stats/OverallStats/ConfigureStats"),pointer) {
            let list=format!("{BASE}/Stats/OverallStats/ConfigureStats/PlayerStats/Stats");
            let clicked=node.find(&list).and_then(|n|n.children.iter().find(|r|hit(node,&format!("{list}/{}/Toggle",r.name)))).map(|n|n.name.trim_start_matches("AccountStat_").to_owned());
            if let Some(key)=clicked {
                if crate::local_profile::update(&self.root,|p|{
                    // PlayerStatsScreen.Stat_OnSelect caps the shared list at seven.
                    let selected=p.visible_stats.get(&key)==Some(&true);
                    if selected || p.visible_stats.values().filter(|v|**v).count()<7{
                        p.visible_stats.insert(key,!selected);
                    }
                }).is_ok(){super::account_preview::refresh_local(&self.root);}
                return true;
            }
        }
        // The file dialog is open: the game takes no input meanwhile.
        if self.custom.job.is_some(){return self.open;}
        if !self.open {
            let avatar=hit(node,&format!("{BASE}/Stats/TopInfo/PlayerAvatar/SettingsBtn"));
            let banner=hit(node,&format!("{BASE}/Stats/TopInfo/BannerSettingsBtn"));
            if !avatar&&!banner{return false;}
            self.open=true;self.closing=false;self.began=None;node.set_active(MODAL,true);self.tab(node,banner);return true;
        }
        if super::account_preview::is_local() && hit(node,&format!("{MODAL}/Panel/Confirm")) {
            let category=if self.banners{"banners"}else{"avatars"};
            let custom=self.custom.digests[self.banners as usize].as_str();
            let icon=self.selected.and_then(|i|if i==self.catalog_len(){(!custom.is_empty()).then(||rrbtd6_coop::pictures::sprite_name(custom))}else{self.catalog[category][i]["icon"].as_str().map(str::to_owned)});
            if let Some(icon)=icon.as_deref() {
                if crate::local_profile::update(&self.root,|p|if self.banners{p.banner=icon.to_owned();}else{p.avatar=icon.to_owned();}).is_ok(){
                    super::account_preview::refresh_local(&self.root);self.dismiss(node);
                }
            }
            return true;
        }
        if hit(node,&format!("{MODAL}/Panel/Cancel")){self.dismiss(node);return true;}
        let local=super::account_preview::is_local();
        let custom_selected=self.selected.is_some_and(|j|j==self.catalog_len()&&!self.custom.digests[self.banners as usize].is_empty());
        for (name,banners) in [("Avatars",false),("Banners",true)]{
            if hit(node,&format!("{MODAL}/Panel/Tabs/{name}")){self.tab(node,banners);return true;}
        }
        let (category,scroll,group)=if self.banners{("banners","ScrollBanner","ScrollBanner/BannerGroup")}else{("avatars","ScrollAvatar","ScrollAvatar/AvatarGroup")};
        let path=format!("{MODAL}/Panel/Container/{group}");
        let selected=node.in_view(&format!("{MODAL}/Panel/Container/{scroll}"),pointer).then(||
            self.catalog[category].as_array().into_iter().flatten().enumerate().find_map(|(i,_)|hit(node,&format!("{path}/Cosmetic{i}")).then_some(i))).flatten();
        if let Some(i)=selected {
            self.custom.note=None;self.selected=Some(i);self.refresh_cards(node);
        }
        // The Custom slot: an empty one (or a selected one, to replace it) asks for a picture file;
        // one with a picture is selected like any other.
        else if local&&self.custom.job.is_none()&&node.in_view(&format!("{MODAL}/Panel/Container/{scroll}"),pointer)&&hit(node,&format!("{path}/{CUSTOM_CARD}")){
            self.custom.note=None;
            if self.custom.digests[self.banners as usize].is_empty()||custom_selected{
                self.custom.job=Some(crate::custom_picture::Job::start(if self.banners{crate::custom_picture::Kind::Banner}else{crate::custom_picture::Kind::Avatar}));
            }else{self.selected=Some(self.catalog_len());self.refresh_cards(node);}
        }
        true
    }
    /// A picture chosen in the file dialog: saved, put in the Custom slot and selected.
    fn poll_job(&mut self,node:&mut Node){
        let Some((kind,result))=self.custom.job.as_ref().and_then(|j|j.poll().map(|r|(j.kind,r))) else{return};
        self.custom.job=None;
        let banners=kind==crate::custom_picture::Kind::Banner;
        match result{
            Ok(Some(png))=>match crate::custom_picture::save_own(&self.root,kind,&png){
                Ok(digest)=>{
                    let saved=digest.clone();
                    let _=crate::local_profile::update(&self.root,|p|if banners{p.custom_banner=saved.clone();}else{p.custom_avatar=saved.clone();});
                    self.custom.digests[banners as usize]=digest;self.custom.note=None;
                    if self.banners==banners{self.selected=Some(self.catalog_len());}
                    self.refresh_cards(node);
                },
                Err(e)=>self.custom.note=Some(e),
            },
            Ok(None)=>{},
            Err(e)=>self.custom.note=Some(e),
        }
    }
}

// NamedMonkeyStats fields and their PublicNamedMonkeyStats visibility ids.
const NAMED_STATS:[(&str,&str,&str);22]=[
    ("gamesWon","Games Won","GamesWon"),("highestRound","Highest Round","HighestRound"),
    ("timesPlaced","Times Placed","TimesPlaced"),("totalPopCount","Bloons Popped","PopCount"),
    ("totalCoopPopCount","Co-op Bloons Popped","CoopPopCount"),("camoBloonsPopped","Camo Bloons Popped","CamoPopped"),
    ("leadBloonsPopped","Lead Bloons Popped","LeadPopped"),("goldenBloonsPopped","Golden Bloons Popped","GoldenBloonsPopped"),
    ("purpleBloonsPopped","Purple Bloons Popped","PurplePopped"),("regrowBloonsPopped","Regrow Bloons Popped","RegrowPopped"),
    ("ceramicBloonsPopped","Ceramic Bloons Popped","CeramicPopped"),("moabsPopped","MOABs Popped","MoabsPopped"),
    ("bfbsPopped","BFBs Popped","BfbsPopped"),("zomgsPopped","ZOMGs Popped","ZomgsPopped"),
    ("ddtsPopped","DDTs Popped","DdtsPopped"),("badsPopped","BADs Popped","BadsPopped"),
    ("bossesPopped","Bosses Popped","BossesPopped"),("cashGenerated","Cash Generated","CashGenerated"),
    ("abilitiesUsed","Abilities Used","AbilitiesUsed"),("timesUpgraded","Times Upgraded","TimesUpgraded"),
    ("timesSacrificed","Times Sacrificed","TimesSacrificed"),("damageDoneToBosses","Damage Done to Bosses","DamageDoneToBosses")];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_picker_keeps_modal_input_capture_during_native_close_animation(){
        let mut browser=Browser{category:0,dropdown:false,public_stats:false,root:Default::default(),catalog:Value::Null,runtime:Value::Null,open:true,banners:false,selected:Some(2),began:None,closing:false,equipped:[None,None],overall:None,named:None,stats_changed:false,custom:Default::default()};
        let mut node=Node::from_json(&serde_json::json!({"name":"Scene","children":[{"name":"Canvas","children":[
            {"name":"PlayerStatsScreen","children":[{"name":"SettingsMenu","active":true}]}]}]}));
        assert_eq!(browser.modal(),Some(MODAL));
        assert!(browser.dismiss(&mut node));
        assert_eq!(browser.modal(),Some(MODAL));
        assert!(browser.closing);
        assert!(node.find(MODAL).unwrap().active);
        assert!(browser.dismiss(&mut node));
        assert!(browser.began.is_none());
    }
    #[test]
    fn scroll_lists_and_cosmetic_grid_clip_clicks_to_viewports(){
        let mut browser=Browser{category:0,dropdown:false,public_stats:false,root:Default::default(),
            catalog:serde_json::json!({"avatars":[{},{}],"banners":[]}),runtime:Value::Null,
            open:true,banners:false,selected:None,began:None,closing:false,equipped:[None,None],
            overall:None,named:None,stats_changed:false,custom:Default::default()};
        let mut node=Node::from_json(&serde_json::json!({"name":"Scene","active":true,"children":[{"name":"Canvas","active":true,"children":[
            {"name":"PlayerStatsScreen","active":true,"children":[{"name":"SettingsMenu","active":true,"children":[
                {"name":"Panel","active":true,"children":[{"name":"Container","active":true,"children":[
                    {"name":"ScrollAvatar","active":true,"children":[{"name":"AvatarGroup","active":true,"children":[
                        {"name":"Cosmetic0","active":true},{"name":"Cosmetic1","active":true}
                    ]}]}
                ]}]}
            ]}]}
        ]}]}));
        node.find_mut(&format!("{MODAL}/Panel/Container/ScrollAvatar")).unwrap().screen=Rect::new(0.0,100.0,300.0,200.0);
        node.find_mut(&format!("{MODAL}/Panel/Container/ScrollAvatar/AvatarGroup/Cosmetic1")).unwrap().screen=Rect::new(10.0,10.0,50.0,50.0);
        assert!(browser.click(&mut node,vec2(20.0,20.0)));
        assert_eq!(browser.selected,None);
        node.find_mut(&format!("{MODAL}/Panel/Container/ScrollAvatar/AvatarGroup/Cosmetic1")).unwrap().screen=Rect::new(10.0,120.0,50.0,50.0);
        assert!(browser.click(&mut node,vec2(20.0,130.0)));
        assert_eq!(browser.selected,Some(1));
    }
    fn custom_browser(banners:bool,digest:&str,equipped:Option<&str>)->Browser{
        let mut custom=Custom::default();custom.digests[banners as usize]=digest.to_owned();
        Browser{category:0,dropdown:false,public_stats:false,root:Default::default(),
            catalog:serde_json::json!({"avatars":[{"icon":"ProfileAvatar01"},{"icon":"ProfileAvatar02"}],"banners":[{"icon":"ProfileBanner01"}]}),runtime:Value::Null,
            open:true,banners,selected:None,began:None,closing:false,equipped:[None,None],overall:None,named:None,stats_changed:false,custom}
            .with_equipped(banners,equipped)
    }
    impl Browser{fn with_equipped(mut self,banners:bool,icon:Option<&str>)->Self{self.equipped[banners as usize]=icon.map(str::to_owned);self}}
    fn picker_node()->Node{
        let card=|name:&str|serde_json::json!({"name":name,"active":true,"children":[{"name":"Image","active":true,"comps":[{"type":"Image","enabled":true,"sprite":"ProfileAvatar12"}]},{"name":"Selected","active":true},{"name":"EquippedTick","active":true}]});
        let group=|n:&str,cards:Vec<serde_json::Value>|serde_json::json!({"name":n,"active":true,"children":cards});
        Node::from_json(&serde_json::json!({"name":"Scene","active":true,"children":[{"name":"Canvas","active":true,"children":[
            {"name":"PlayerStatsScreen","active":true,"children":[{"name":"SettingsMenu","active":true,"children":[
                {"name":"Panel","active":true,"children":[{"name":"Confirm","active":false},{"name":"Container","active":true,"children":[
                    {"name":"ScrollAvatar","active":true,"children":[group("AvatarGroup",vec![card("CosmeticCustom"),card("Cosmetic0"),card("Cosmetic1")])]},
                    {"name":"ScrollBanner","active":true,"children":[group("BannerGroup",vec![card("CosmeticCustom"),card("Cosmetic0")])]}
                ]}]}
            ]}]}
        ]}]}))
    }
    fn sprite(node:&Node,group:&str)->Option<String>{
        node.find(&format!("{MODAL}/Panel/Container/{group}/CosmeticCustom/Image")).and_then(|n|n.img.as_ref()).and_then(|i|i.sprite.clone())
    }
    #[test]
    fn an_empty_custom_slot_shows_its_plus_art_and_a_filled_one_the_picture(){
        let mut node=picker_node();
        let empty=custom_browser(false,"",None);
        empty.refresh_cards(&mut node);
        assert_eq!(sprite(&node,"ScrollAvatar/AvatarGroup").as_deref(),Some("CustomAvatarSlot"));
        assert_eq!(sprite(&node,"ScrollBanner/BannerGroup").as_deref(),Some("CustomBannerSlot"));
        let digest=rrbtd6_coop::pictures::digest(b"a");
        let filled=custom_browser(false,&digest,None);
        filled.refresh_cards(&mut node);
        assert_eq!(sprite(&node,"ScrollAvatar/AvatarGroup"),Some(rrbtd6_coop::pictures::sprite_name(&digest)));
    }
    #[test]
    fn selecting_the_custom_slot_shows_the_confirm_button_even_beside_another_custom_picture(){
        let digest=rrbtd6_coop::pictures::digest(b"new");
        let other=rrbtd6_coop::pictures::sprite_name(&rrbtd6_coop::pictures::digest(b"old"));
        // A catalogue avatar worn, a custom picture just chosen and selected.
        let mut browser=custom_browser(false,&digest,Some("ProfileAvatar01"));
        browser.selected=Some(browser.catalog_len());
        assert!(browser.changed());
        // Another custom picture worn (an earlier one): the slot's new picture is still a change.
        let mut browser=custom_browser(false,&digest,Some(&other));
        browser.selected=Some(browser.catalog_len());
        assert!(browser.changed());
        // The slot's own picture worn: nothing to confirm; and the banner tab the same.
        let mine=rrbtd6_coop::pictures::sprite_name(&digest);
        let mut browser=custom_browser(false,&digest,Some(&mine));
        browser.selected=Some(browser.catalog_len());
        assert!(!browser.changed());
        let mut browser=custom_browser(true,&digest,Some("ProfileBanner01"));
        browser.selected=Some(browser.catalog_len());
        assert!(browser.changed());
    }
}

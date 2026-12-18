//! The boss event rules layout (ChallengeRulesUI) populated from live service responses.
use crate::uitree::Node;
use serde_json::Value;
use std::{path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH},sync::OnceLock};
static CATALOG:OnceLock<Value>=OnceLock::new();
pub(super) struct Detail {
    key:&'static str,
    root:PathBuf,
    revision:Option<f64>,
    second:u64,
    loc:std::collections::HashMap<String,String>,
    tower_template:Option<Node>,
    any_hero_template:Option<Node>,
}
impl Detail {
    pub fn new(root:&Path,key:&'static str)->Self{
        CATALOG.get_or_init(||{
            let data:Value=std::fs::read(root.join("game/game.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
            let mut shop=data["shop"].as_array().cloned().unwrap_or_default();
            for hero in data["heroes"].as_array().into_iter().flatten(){if !shop.iter().any(|r|r["id"]==hero["id"]){shop.push(hero.clone());}}
            serde_json::json!({"shop":shop})
        });
        Self{key,root:root.to_owned(),revision:None,second:u64::MAX,loc:crate::menus::load_loc(&root.join("text/English.xml")),tower_template:None,any_hero_template:None}
    }
    pub(crate) fn text<'a>(&'a self,key:&str,fallback:&'a str)->&'a str{
        self.loc.get(key).map(String::as_str).unwrap_or(fallback)
    }
    pub fn bind(&mut self,node:&mut Node){
        let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        if self.second==now{return;}self.second=now;
        let base="Canvas/ChallengeRulesScreen/Content";
        node.hide_named(&["ClickBlock","RelicPopupInfo","RelicPopupPoint","RelicsScroll"]);
        self.templates(node,base);
        let default_lbl=self.text("EditorDefaultValue","Default").to_owned();
        let unlimited_lbl=self.text("EditorInfiniteMaxTowers","Unlimited").to_owned();
        let Some(data)=super::home_events::detail(&self.root,self.key)else{
            if self.revision.is_none() {
                self.revision=Some(-1.0);
                node.set_text(&format!("{base}/TopInfo/Title"),&crate::lang::ours("Event details are currently unavailable"));
                node.set_text(&format!("{base}/Time Remaining"),"");
                for row in ["StartingCashDetail","StartingLivesDetails","StartRoundDetails","EndRoundDetails"] {
                    node.set_text(&format!("{base}/StartingRules/{row}/Value"),&default_lbl);
                }
                node.set_text(&format!("{base}/StartingRules/MaxMonkeysDetail/Value"),&unlimited_lbl);
                node.set_active(&format!("{base}/StartingRules/LeastCashOrTierDetails"),false);
                if let Some(c)=node.find_mut(&format!("{base}/Towers/TowerScrollRect/TowerContainer/TowerContent")){c.children.clear();}
            }
            return;
        };
        if let Some(end)=data["event"]["end"].as_u64(){node.set_text(&format!("{base}/Time Remaining"),&super::home_events::remaining(end.saturating_sub(now*1000)/1000));}
        let revision=data["revision"].as_f64();
        if self.revision.is_some()&&self.revision==revision{return;}self.revision=revision;
        let challenge=&data["challenge"];
        let title_path=format!("{base}/TopInfo/Title");
        node.set_text(&title_path,&data["title"].as_str().unwrap_or("Event details").replace('_'," "));
        if !challenge.is_object(){node.set_text(&title_path,&crate::lang::ours("Event details are currently unavailable"));return;}
        self.fill(node,base,challenge);
    }
    /// The rows' templates (kept: filling replaces the lists' children).
    fn templates(&mut self,node:&Node,base:&str){
        if self.tower_template.is_none() {
            self.tower_template=node.find(&format!("{base}/Towers/TowerPrefab")).or_else(||node.find(&format!("{base}/Towers/TowerScrollRect/TowerContainer/TowerContent/TowerPrefab"))).cloned();
        }
        if self.any_hero_template.is_none() {
            self.any_hero_template=node.find(&format!("{base}/Towers/TowerScrollRect/TowerContainer/TowerContent/AnyHeroPrefab")).cloned();
        }
    }
    /// A challenge's rules (DailyChallengeModel's public fields, as NK's Open Data serves them) on
    /// a ChallengeRulesScreen whose Content is at `base`: starting rules, rules, modifiers, towers.
    pub fn fill(&mut self,node:&mut Node,base:&str,challenge:&serde_json::Value){
        self.templates(node,base);
        let default_lbl=self.text("EditorDefaultValue","Default").to_owned();
        let unlimited_lbl=self.text("EditorInfiniteMaxTowers","Unlimited").to_owned();
        let start=&challenge["startRules"];
        // (A community challenge is the game's ChallengeRulesScreen.SetupUIs: every number N0
        // formatted, "Default" below 1, an infinity sign for lives past 999,999,998, and the
        // least cash / tiers row only when one is above 0, "No Score Set" for 99999999.)
        let community=self.key=="community";
        let n0=|v:i64|{let s=v.abs().to_string();let mut o=String::new();for (i,c) in s.chars().enumerate(){if i>0&&(s.len()-i).is_multiple_of(3){o.push(',');}o.push(c);}if v<0{format!("-{o}")}else{o}};
        for (row,key,native) in [("StartingCashDetail","startingCash","cash"),("StartingLivesDetails","lives","lives"),("StartRoundDetails","startRound","round"),("EndRoundDetails","endRound","endRound")] {
            let v=challenge[key].as_i64().or_else(||start[native].as_i64());
            let text=if community{match v{Some(v) if v>999_999_998&&key=="lives"=>"\u{221e}".to_owned(),Some(v) if v>0=>n0(v),_=>default_lbl.clone()}}
                else{v.map(|v|v.to_string()).unwrap_or_else(||default_lbl.clone())};
            node.set_text(&format!("{base}/StartingRules/{row}/Value"),&text);
        }
        let limit=challenge["maxTowers"].as_i64().unwrap_or(-1);
        node.set_text(&format!("{base}/StartingRules/MaxMonkeysDetail/Value"),&if community{if limit>0{n0(limit)}else{default_lbl.clone()}}else if limit<0{unlimited_lbl}else{limit.to_string()});
        if community{
            let cash=challenge["leastCashUsed"].as_i64().filter(|n|*n>0);
            let tiers=challenge["leastTiersUsed"].as_i64().filter(|n|*n>0);
            node.set_active(&format!("{base}/StartingRules/LeastCashOrTierDetails"),cash.or(tiers).is_some());
            node.set_text(&format!("{base}/StartingRules/LeastCashOrTierDetails/Lbl"),if cash.is_some(){self.text("Least Cash No Colon","Least Cash")}else{self.text("Least Tiers No Colon","Least Tiers")});
            let v=cash.or(tiers).unwrap_or(0);
            node.set_text(&format!("{base}/StartingRules/LeastCashOrTierDetails/Value"),&if v==99_999_999{"No Score Set".to_owned()}else{n0(v)});
        }else{
            let tiers=challenge["leastTiersUsed"].as_i64().filter(|n|*n>=0);
            let cash=challenge["leastCashUsed"].as_i64().filter(|n|*n>=0);
            node.set_active(&format!("{base}/StartingRules/LeastCashOrTierDetails"),tiers.or(cash).is_some());
            node.set_text(&format!("{base}/StartingRules/LeastCashOrTierDetails/Lbl"),if tiers.is_some(){self.text("Least Tiers No Colon","Least Tiers")}else{self.text("Least Cash No Colon","Least Cash")});
            node.set_text(&format!("{base}/StartingRules/LeastCashOrTierDetails/Value"),&tiers.or(cash).unwrap_or(0).to_string());
        }
        self.rule_rows(node,base,challenge);
        self.towers(node,&format!("{base}/Towers"),challenge);
    }
    fn towers(&self,node:&mut Node,base:&str,challenge:&Value){
        let Some(template)=self.tower_template.as_ref() else{return};
        let list=format!("{base}/TowerScrollRect/TowerContainer/TowerContent");
        if let Some(content)=node.find_mut(&list){
            content.children=challenge["towers"].as_array().or_else(||challenge["_towers"].as_array()).into_iter().flatten().filter(|t|t["max"].as_i64()!=Some(0)).enumerate().map(|(i,t)|{
                let id=t["tower"].as_str().unwrap_or("");
                if id=="ChosenPrimaryHero" {
                    if let Some(mut hero_card)=self.any_hero_template.clone() {
                        hero_card.name=format!("EventTower{i}");hero_card.active=true;
                        hero_card.set_sprite("Icon",Some("AllHeroesIcon"));
                        return hero_card;
                    }
                }
                let mut card=template.clone();card.name=format!("EventTower{i}");card.active=true;
                let id=if id=="ChosenPrimaryHero"{"Quincy"}else{id};
                let shop=CATALOG.get().and_then(|c|c["shop"].as_array()).and_then(|rows|rows.iter().find(|r|r["id"]==id));
                // (A shop row without an icon, TackShooter's: its portrait, 000-<id>.)
                let icon=shop.and_then(|r|r["icon"].as_str()).map(str::to_owned).unwrap_or_else(||if shop.is_some(){format!("000-{id}")}else{id.to_owned()});
                card.set_sprite("Icon",Some(&icon));
                let category=match shop.and_then(|r|r["set"].as_i64()){Some(1)=>"Primary",Some(2)=>"Military",Some(4)=>"Magic",Some(8)=>"Support",_=>"Hero"};
                if let Some(img)=card.img.as_mut(){img.sprite=Some(format!("TowerContainer{category}"));}
                card.set_active("ExcludedIcon",false);
                let count=t["max"].as_i64().unwrap_or(-1);card.set_active("TowerCountIcon",count>=0);
                card.set_text("TowerCountIcon/Text",&count.to_string());
                let blocked:[i64;3]=std::array::from_fn(|p|t[format!("path{}NumBlockedTiers",p+1)].as_i64().unwrap_or(0));
                card.set_active("PathNumber",blocked.iter().any(|n|*n>0));
                card.set_text("PathNumber",&format!("{}-{}-{}",5-blocked[0],5-blocked[1],5-blocked[2]));card
            }).collect();
        }
    }
    fn rule_rows(&self,node:&mut Node,base:&str,c:&Value){
        let Some(template)=node.find(&format!("{base}/RulesModDetailsTemplate")).cloned()else{return};
        let mut flags=Vec::new();
        for (key,label,invert) in [("disableMK","Monkey Knowledge",true),("disablePowers",self.text("Powers","Powers"),true),("disableSelling",self.text("NoSelling","Selling"),true),("noContinues",self.text("No Continues","Continues"),true),("disableDoubleCash",self.text("NoDoubleCash","Double Cash"),true)]{
            if c[key].as_bool()==Some(true){
                let icon=match key{"disableMK"=>"NoKnowledgeIcon","disablePowers"=>"PowersDisabledIcon","disableSelling"=>"SellingDisabledIcon","noContinues"=>"NoContinuesIcon",_=>"NoDoubleCashIcon"};
                flags.push((label.to_owned(),if invert{"Disabled"}else{"Enabled"}.into(),icon.to_owned()));
            }
        }
        let m=if c["bloonModifiers"].is_object(){&c["bloonModifiers"]}else{&c["_bloonModifiers"]};
        let mut modifiers=Vec::new();
        for (key,label) in [("speedMultiplier",self.text("EditorBloonSpeed","Bloon speed")),("moabSpeedMultiplier","MOAB speed"),("bossSpeedMultiplier",self.text("BossSpeed","Boss speed")),("regrowRateMultiplier",self.text("EditorRegrowSpeed","Regrow rate"))] {
            if let Some(v)=m[key].as_f64().filter(|v|(*v-1.0).abs()>0.00001){
                let icon=match key{"speedMultiplier"=>if v>1.0{"FasterBloonsIcon"}else{"SlowerBloonsIcon"},"moabSpeedMultiplier"=>if v>1.0{"FasterMoabIcon"}else{"SlowerMoabIcon"},"bossSpeedMultiplier"=>if v>1.0{"FasterBossIcon"}else{"SlowerBossIcon"},_=>if v>1.0{"RegrowRateIncreaseIcon"}else{"RegrowRateDecreaseIcon"}};
                modifiers.push((label.to_owned(),format!("{:.0}%",v*100.0),icon.to_owned()));
            }
        }
        for (key,label) in [("bloons","Bloon health"),("moabs","MOAB health"),("boss",self.text("BossHealth","Boss health"))] {
            if let Some(v)=m["healthMultipliers"][key].as_f64().filter(|v|(*v-1.0).abs()>0.00001){
                let icon=match (key,v>1.0){("bloons",true)=>"BloonBoostIcon",("bloons",false)=>"BloonDecreaseHPIcon",("moabs",true)=>"MoabBoostIcon",("moabs",false)=>"MoabDecreaseHPIcon",(_,true)=>"BossBoostIcon",_=>"BossDecreaseHPIcon"};
                modifiers.push((label.to_owned(),format!("{:.0}%",v*100.0),icon.to_owned()));
            }
        }
        for (key,label) in [("abilityCooldownReductionMultiplier",self.text("EditorAbilityCooldown","Ability cooldown")),("removeableCostMultiplier",self.text("EditorRemovableCost","Obstacle cost"))] {
            if let Some(v)=c[key].as_f64().filter(|v|(*v-1.0).abs()>0.00001){
                let icon=match (key,v>1.0){("abilityCooldownReductionMultiplier",true)=>"AbilityCooldownReductionIncreaseIcon",("abilityCooldownReductionMultiplier",false)=>"AbilityCooldownReductionDecreaseIcon",(_,true)=>"RemovableCostIncreaseIcon",_=>"RemovableCostDecreaseIcon"};
                modifiers.push((label.to_owned(),format!("{:.0}%",v*100.0),icon.to_owned()));
            }
        }
        for (key,label) in [("allCamo",self.text("EditorAllCamo","All camo")),("allRegen",self.text("EditorAllRegrow","All regrow"))] {
            if m[key].as_bool()==Some(true){flags.push((label.to_owned(),"On".into(),if key=="allCamo"{"AllCamoIcon"}else{"AllRegenIcon"}.to_owned()));}
        }
        for (path,rows) in [("RightPanel/RulesScroll/Viewport/Rules",flags),("ModifiersScroll/Viewport/Modifiers",modifiers)] {
            if let Some(content)=node.find_mut(&format!("{base}/{path}")){
                content.children=rows.iter().enumerate().map(|(i,(label,value,icon))|{
                    let mut row=template.clone();row.name=format!("Rule{i}");row.active=true;
                    row.set_text("Layout/Lbl",label);row.set_text("Layout/Value",value);row.set_sprite("Icon",Some(icon));row
                }).collect();
            }
        }
        node.set_active(&format!("{base}/RulesModDetailsTemplate"),false);
    }
}

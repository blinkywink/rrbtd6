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
                if id=="ChosenPrimaryHero"
                    && let Some(mut hero_card)=self.any_hero_template.clone() {
                        hero_card.name=format!("EventTower{i}");hero_card.active=true;
                        hero_card.set_sprite("Icon",Some("AllHeroesIcon"));
                        return hero_card;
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(name: &str) -> Value { json!({"name": name, "active": true, "comps": [{"type": "TextMeshProUGUI", "m_text": "?"}]}) }
    fn image(name: &str, children: Value) -> Value { json!({"name": name, "active": true, "comps": [{"type": "Image", "sprite": "Old"}], "children": children}) }
    fn group(name: &str, children: Value) -> Value { json!({"name": name, "active": true, "children": children}) }
    fn row(name: &str) -> Value { group(name, json!([text("Value"), text("Lbl")])) }

    /// The parts of ChallengeRulesScreen that `fill` writes to, under "Content".
    fn screen(any_hero: bool) -> Node {
        let tower = image("TowerPrefab", json!([image("Icon", json!([])), group("ExcludedIcon", json!([])),
            group("TowerCountIcon", json!([text("Text")])), text("PathNumber")]));
        let mut content = vec![image("Unrelated", json!([]))];
        if any_hero { content.push(image("AnyHeroPrefab", json!([image("Icon", json!([]))]))); }
        Node::from_json(&group("Root", json!([group("Content", json!([
            group("StartingRules", json!([row("StartingCashDetail"), row("StartingLivesDetails"), row("StartRoundDetails"),
                row("EndRoundDetails"), row("MaxMonkeysDetail"), row("LeastCashOrTierDetails")])),
            image("RulesModDetailsTemplate", json!([group("Layout", json!([text("Lbl"), text("Value")])), image("Icon", json!([]))])),
            group("RightPanel", json!([group("RulesScroll", json!([group("Viewport", json!([group("Rules", json!([text("OldRule")]))]))]))])),
            group("ModifiersScroll", json!([group("Viewport", json!([group("Modifiers", json!([]))]))])),
            group("Towers", json!([tower, group("TowerScrollRect", json!([group("TowerContainer", json!([group("TowerContent", Value::Array(content))]))]))]))]))])))
    }

    fn detail(key: &'static str) -> Detail {
        // The tower catalogue (shared by every Detail, like game.json's shop and heroes).
        CATALOG.get_or_init(|| json!({"shop": [{"id": "DartMonkey", "icon": "DartIcon", "set": 1}, {"id": "TackShooter", "set": 2},
            {"id": "WizardMonkey", "icon": "WizardIcon", "set": 4}, {"id": "Quincy", "icon": "QuincyIcon"}]}));
        Detail { key, root: PathBuf::new(), revision: None, second: 0, loc: Default::default(), tower_template: None, any_hero_template: None }
    }

    fn txt(n: &Node, path: &str) -> String { n.find(&format!("Content/{path}")).and_then(|n| n.txt.as_ref()).map(|t| t.text.clone()).unwrap_or_else(|| panic!("no text at {path}")) }
    fn on(n: &Node, path: &str) -> bool { n.find(&format!("Content/{path}")).unwrap_or_else(|| panic!("nothing at {path}")).active }
    fn sprite(n: &Node, path: &str) -> Option<String> { n.find(&format!("Content/{path}")).and_then(|n| n.img.as_ref()).and_then(|i| i.sprite.clone()) }
    fn start(n: &Node, row: &str) -> String { txt(n, &format!("StartingRules/{row}/Value")) }
    fn list<'a>(n: &'a Node, path: &str) -> &'a [Node] { &n.find(&format!("Content/{path}")).unwrap().children }
    fn rows(n: &Node, path: &str) -> Vec<(String, String, String)> {
        list(n, path).iter().map(|r| {
            let t = |p: &str| r.find(p).and_then(|n| n.txt.as_ref()).unwrap().text.clone();
            (t("Layout/Lbl"), t("Layout/Value"), r.find("Icon").and_then(|n| n.img.as_ref()).and_then(|i| i.sprite.clone()).unwrap())
        }).collect()
    }
    fn fill(key: &'static str, challenge: Value, any_hero: bool) -> Node {
        let mut n = screen(any_hero);
        detail(key).fill(&mut n, "Content", &challenge);
        n
    }

    #[test]
    fn a_boss_events_starting_rules_come_from_the_challenge_or_its_start_rules() {
        let n = fill("boss", json!({"startRules": {"cash": 21000, "lives": 150, "round": 3}, "startRound": 6, "maxTowers": 10, "leastTiersUsed": 12, "leastCashUsed": 500}), false);
        assert_eq!(start(&n, "StartingCashDetail"), "21000");
        assert_eq!(start(&n, "StartingLivesDetails"), "150");
        assert_eq!(start(&n, "StartRoundDetails"), "6", "the challenge's own field wins over startRules");
        assert_eq!(start(&n, "EndRoundDetails"), "Default");
        assert_eq!(start(&n, "MaxMonkeysDetail"), "10");
        assert!(on(&n, "StartingRules/LeastCashOrTierDetails"));
        assert_eq!(txt(&n, "StartingRules/LeastCashOrTierDetails/Lbl"), "Least Tiers", "tiers come first for events");
        assert_eq!(start(&n, "LeastCashOrTierDetails"), "12");
    }

    #[test]
    fn a_boss_event_with_no_limits_shows_unlimited_and_hides_the_least_row() {
        let n = fill("boss", json!({"leastTiersUsed": -1, "leastCashUsed": -1}), false);
        for row in ["StartingCashDetail", "StartingLivesDetails", "StartRoundDetails", "EndRoundDetails"] { assert_eq!(start(&n, row), "Default", "{row}"); }
        assert_eq!(start(&n, "MaxMonkeysDetail"), "Unlimited");
        assert!(!on(&n, "StartingRules/LeastCashOrTierDetails"));
        let n = fill("boss", json!({"maxTowers": 0, "leastCashUsed": 0}), false);
        assert_eq!(start(&n, "MaxMonkeysDetail"), "0");
        assert_eq!(txt(&n, "StartingRules/LeastCashOrTierDetails/Lbl"), "Least Cash");
        assert_eq!(start(&n, "LeastCashOrTierDetails"), "0");
    }

    #[test]
    fn a_community_challenge_formats_numbers_like_the_game() {
        let n = fill("community", json!({"startingCash": 1234567, "lives": 1_000_000_000, "startRound": 0, "endRound": 120,
            "maxTowers": 0, "leastCashUsed": 99_999_999, "leastTiersUsed": 4}), false);
        assert_eq!(start(&n, "StartingCashDetail"), "1,234,567");
        assert_eq!(start(&n, "StartingLivesDetails"), "\u{221e}");
        assert_eq!(start(&n, "StartRoundDetails"), "Default", "below 1 reads Default");
        assert_eq!(start(&n, "EndRoundDetails"), "120");
        assert_eq!(start(&n, "MaxMonkeysDetail"), "Default");
        assert_eq!(txt(&n, "StartingRules/LeastCashOrTierDetails/Lbl"), "Least Cash", "cash comes first for community challenges");
        assert_eq!(start(&n, "LeastCashOrTierDetails"), "No Score Set");
        let n = fill("community", json!({"lives": 999_999_998, "maxTowers": 1500, "leastCashUsed": 0, "leastTiersUsed": 0}), false);
        assert_eq!(start(&n, "StartingLivesDetails"), "999,999,998");
        assert_eq!(start(&n, "MaxMonkeysDetail"), "1,500");
        assert!(!on(&n, "StartingRules/LeastCashOrTierDetails"), "0 means no least cash or tiers");
    }

    #[test]
    fn rules_and_modifiers_become_rows_with_their_icons() {
        let n = fill("boss", json!({"disableMK": true, "disablePowers": false, "disableSelling": true, "noContinues": "yes",
            "abilityCooldownReductionMultiplier": 2.0, "removeableCostMultiplier": 1.0,
            "bloonModifiers": {"speedMultiplier": 1.5, "moabSpeedMultiplier": 1.0, "bossSpeedMultiplier": 0.75, "allCamo": true, "allRegen": false,
                "healthMultipliers": {"bloons": 1.0, "boss": 0.5}}}), false);
        let r = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        assert_eq!(rows(&n, "RightPanel/RulesScroll/Viewport/Rules"), [
            r("Monkey Knowledge", "Disabled", "NoKnowledgeIcon"), r("Selling", "Disabled", "SellingDisabledIcon"), r("All camo", "On", "AllCamoIcon")]);
        assert_eq!(rows(&n, "ModifiersScroll/Viewport/Modifiers"), [
            r("Bloon speed", "150%", "FasterBloonsIcon"), r("Boss speed", "75%", "SlowerBossIcon"),
            r("Boss health", "50%", "BossDecreaseHPIcon"), r("Ability cooldown", "200%", "AbilityCooldownReductionIncreaseIcon")]);
        assert!(list(&n, "ModifiersScroll/Viewport/Modifiers").iter().all(|r| r.active));
        assert_eq!(list(&n, "RightPanel/RulesScroll/Viewport/Rules").iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Rule0", "Rule1", "Rule2"]);
        assert!(!on(&n, "RulesModDetailsTemplate"), "the template itself is hidden");
    }

    #[test]
    fn open_data_modifiers_under_the_underscore_name_are_read_too() {
        let n = fill("community", json!({"_bloonModifiers": {"regrowRateMultiplier": 0.5, "allRegen": true, "healthMultipliers": {"moabs": 3.0}}}), false);
        assert_eq!(rows(&n, "ModifiersScroll/Viewport/Modifiers").iter().map(|r| r.2.as_str()).collect::<Vec<_>>(), ["RegrowRateDecreaseIcon", "MoabBoostIcon"]);
        assert_eq!(rows(&n, "RightPanel/RulesScroll/Viewport/Rules").iter().map(|r| r.2.as_str()).collect::<Vec<_>>(), ["AllRegenIcon"]);
    }

    #[test]
    fn no_rules_or_modifiers_empty_the_lists() {
        let n = fill("boss", json!({"bloonModifiers": "odd", "disableMK": 1}), false);
        assert!(list(&n, "RightPanel/RulesScroll/Viewport/Rules").is_empty(), "the old row is replaced");
        assert!(list(&n, "ModifiersScroll/Viewport/Modifiers").is_empty());
    }

    #[test]
    fn towers_get_their_icon_container_count_and_paths_and_banned_ones_are_left_out() {
        let n = fill("boss", json!({"towers": [
            {"tower": "DartMonkey", "max": -1, "path1NumBlockedTiers": 0, "path3NumBlockedTiers": 2},
            {"tower": "TackShooter", "max": 3},
            {"tower": "BannedMonkey", "max": 0},
            {"tower": "ChosenPrimaryHero", "max": 1},
            {"tower": "Mystery", "max": 1, "path2NumBlockedTiers": 5}]}), true);
        let cards = list(&n, "Towers/TowerScrollRect/TowerContainer/TowerContent");
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["EventTower0", "EventTower1", "EventTower2", "EventTower3"]);
        let icon = |i: usize| cards[i].find("Icon").and_then(|n| n.img.as_ref()).and_then(|i| i.sprite.clone()).unwrap();
        let back = |i: usize| cards[i].img.as_ref().and_then(|i| i.sprite.clone()).unwrap();
        let text = |i: usize, p: &str| cards[i].find(p).and_then(|n| n.txt.as_ref()).unwrap().text.clone();
        let shown = |i: usize, p: &str| cards[i].find(p).unwrap().active;
        assert_eq!((icon(0), back(0)), ("DartIcon".into(), "TowerContainerPrimary".into()));
        assert!(!shown(0, "TowerCountIcon") && shown(0, "PathNumber") && !shown(0, "ExcludedIcon"));
        assert_eq!(text(0, "PathNumber"), "5-5-3");
        assert_eq!((icon(1), back(1)), ("000-TackShooter".into(), "TowerContainerMilitary".into()), "a shop row with no icon uses its portrait");
        assert!(shown(1, "TowerCountIcon") && !shown(1, "PathNumber"));
        assert_eq!(text(1, "TowerCountIcon/Text"), "3");
        assert_eq!(icon(2), "AllHeroesIcon", "any hero uses its own card");
        assert!(cards[2].find("PathNumber").is_none());
        assert_eq!((icon(3), back(3)), ("Mystery".into(), "TowerContainerHero".into()), "an unknown tower keeps its id as the icon");
        assert_eq!(text(3, "PathNumber"), "5-0-5");
    }

    #[test]
    fn without_an_any_hero_card_the_chosen_hero_shows_as_quincy_and_underscore_towers_count() {
        let n = fill("boss", json!({"_towers": [{"tower": "ChosenPrimaryHero", "max": 1}, {"tower": "WizardMonkey"}]}), false);
        let cards = list(&n, "Towers/TowerScrollRect/TowerContainer/TowerContent");
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].find("Icon").and_then(|n| n.img.as_ref()).and_then(|i| i.sprite.clone()).as_deref(), Some("QuincyIcon"));
        assert_eq!(cards[1].img.as_ref().and_then(|i| i.sprite.clone()).as_deref(), Some("TowerContainerMagic"));
        assert!(!cards[1].find("TowerCountIcon").unwrap().active, "no max: no count");
    }

    #[test]
    fn filling_again_replaces_the_previous_challenge() {
        let mut n = screen(true);
        let mut d = detail("boss");
        d.fill(&mut n, "Content", &json!({"towers": [{"tower": "DartMonkey"}, {"tower": "TackShooter"}], "disableMK": true, "maxTowers": 4}));
        d.fill(&mut n, "Content", &json!({"towers": [{"tower": "WizardMonkey"}]}));
        assert_eq!(list(&n, "Towers/TowerScrollRect/TowerContainer/TowerContent").len(), 1);
        assert!(list(&n, "RightPanel/RulesScroll/Viewport/Rules").is_empty());
        assert_eq!(start(&n, "MaxMonkeysDetail"), "Unlimited");
        assert_eq!(sprite(&n, "Towers/TowerScrollRect/TowerContainer/TowerContent/EventTower0/Icon").as_deref(), Some("WizardIcon"));
    }

    #[test]
    fn odd_challenges_or_a_screen_without_its_parts_dont_crash() {
        for challenge in [json!(null), json!(5), json!("x"), json!([1]), json!({"towers": "x", "startRules": 7, "bloonModifiers": {"healthMultipliers": 2}}),
            json!({"towers": [null, 3, {"tower": 5, "max": "x"}]})] {
            fill("boss", challenge.clone(), true);
            fill("community", challenge.clone(), false);
            let mut empty = Node::from_json(&json!({"name": "Root"}));
            detail("boss").fill(&mut empty, "Content", &challenge);
        }
    }
}

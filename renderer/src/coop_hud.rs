//! Original CoopManager prefab; connection state stays outside the UI tree.
use super::*;
const GROUP:&str="SliderPanel/SliderGroup";
const PLAYERS:&str="SliderPanel/SliderGroup/PlayerSlider/Players";
const SORTER:&str="SliderPanel/SliderGroup/EmoteSliderPanel/Emotics/Mask/EmoticSorter";
/// An emote (game/emotes.json): its id, Trophy Store item and how long it shows; a full-screen
/// one's effect (in the world, not on the canvas).
struct EmoteDef{id:String,item:String,duration:f32,effect:Option<String>}
pub(super) struct CoopHud{tree:Option<Node>,open:bool,active:bool,runtime:serde_json::Value,changed:Option<f64>,
    /// Trophy Store emotes (EmotesManager): the canvas emotes, the panel's state and scroll, the
    /// one each player shows (id, since) and the loaded displays / buttons (with animations).
    emotes:Vec<EmoteDef>,emotes_open:bool,emote_scroll:f32,shown:[Option<(String,f64)>;4],
    emote_nodes:std::collections::HashMap<String,Option<(Node,serde_json::Value)>>,buttons:std::collections::HashMap<String,Option<Node>>,dir:std::path::PathBuf,
    /// Players whose emotes are muted here (CoopInGamePlayerPanel.MuteButtonClicked), and the
    /// disconnected player being asked about removing (RemoveClicked's popup).
    muted:[bool;4],removing:Option<u8>,built_emotes:Vec<String>,
    /// Floating banner (UiCoopManager.RecievedDisplayMessage -> CoopMessageboardText).
    board:Option<(u8,String,f64)>}
impl CoopHud{
    pub fn load(dir:&Path)->Self{
        let mut tree=Node::load(&dir.join("CoopManager.json"));
        if let Some(n)=&mut tree{
            for p in ["AreaIdicators","EmoteManager","CoopPopups","SliderPanel/CoopButton/ButtonGlow","SliderPanel/CoopButton/Notice"]{n.set_active(p,false);}
            n.set_active(&format!("{GROUP}/EmoteSliderPanel"),false);
            n.set_active(&format!("{GROUP}/PlayerSlider/CashRequestIndicator"),false);
            if let Some(sp)=n.find_mut("SliderPanel"){sp.clip=true;}
            if let Some(mask)=n.find_mut(&format!("{GROUP}/EmoteSliderPanel/Emotics/Mask")){mask.clip=true;}
        }
        let mut runtime:serde_json::Value=std::fs::read_to_string(dir.join("../runtime/CoopManager.json")).ok().and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
        for animator in runtime["animators"].as_array_mut().into_iter().flatten(){
            for clip in animator["clips"].as_array_mut().into_iter().flatten(){
                for binding in clip["bindings"].as_array_mut().into_iter().flatten(){
                    if let Some(path)=binding["path"].as_str().and_then(|p|p.strip_prefix("CoopManager/")){binding["path"]=path.to_owned().into();}
                }
            }
        }
        let emotes=std::fs::read_to_string(dir.join("../../game/emotes.json")).ok().and_then(|s|serde_json::from_str::<Vec<serde_json::Value>>(&s).ok()).unwrap_or_default()
            .iter().filter_map(|e|Some(EmoteDef{id:e["id"].as_str()?.to_owned(),item:e["item"].as_str()?.to_owned(),duration:e["duration"].as_f64().unwrap_or(4.0) as f32,effect:e["effect"].as_str().map(str::to_owned)})).collect();
        Self{tree,open:std::env::var_os("RRBTD6_COOP_PANEL").is_some(),active:false,runtime,changed:None,emotes,emotes_open:false,emote_scroll:0.0,
            shown:Default::default(),emote_nodes:Default::default(),buttons:Default::default(),dir:dir.to_owned(),muted:[false;4],removing:None,built_emotes:Vec::new(),board:None}
    }
    pub fn blocks(&self,p:Vec2)->bool{
        self.active&&(self.removing.is_some()||(crate::hud::Hud::layout().map.contains(p)&&
            self.tree.as_ref().is_some_and(|n|n.rect("SliderPanel/CoopButton/Button").is_some_and(|r|r.contains(p))||
                (self.open&&n.rect(GROUP).is_some_and(|r|r.contains(p))))))
    }
    /// An emote display (ui/prefabs/Emote_<id>.json) and its animations, binding paths made relative
    /// to it (as the CoopManager's), loaded once.
    fn emote_node(nodes:&mut std::collections::HashMap<String,Option<(Node,serde_json::Value)>>,dir:&std::path::Path,id:&str)->Option<(Node,serde_json::Value)>{
        nodes.entry(id.to_owned()).or_insert_with(||{
            let node=Node::load(&dir.join(format!("Emote_{id}.json")))?;
            let mut runtime:serde_json::Value=std::fs::read_to_string(dir.join(format!("../runtime/Emote_{id}.json"))).ok().and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            let prefix=format!("{}/",node.name);
            for animator in runtime["animators"].as_array_mut().into_iter().flatten(){
                for clip in animator["clips"].as_array_mut().into_iter().flatten(){
                    for binding in clip["bindings"].as_array_mut().into_iter().flatten(){
                        if let Some(path)=binding["path"].as_str().and_then(|p|p.strip_prefix(&prefix)){binding["path"]=path.to_owned().into();}
                    }
                }
            }
            Some((node,runtime))
        }).clone()
    }
}
impl Hud{
    /// EmotesManager.ReceiveMessage: player `slot` sent emote `id`; it replaces what they showed.
    /// A full-screen emote's effect and how long it shows, for the world to play.
    pub fn coop_emote(&mut self,slot:u8,id:&str)->Option<(String,f32)>{
        let e=self.coop.emotes.iter().find(|e|e.id==id).filter(|_|(slot as usize)<4)?;
        self.coop.shown[slot as usize]=Some((id.to_owned(),get_time()));
        e.effect.clone().map(|fx|(fx,e.duration))
    }
    /// UiCoopManager.RecievedDisplayMessage: floats `text` with `slot`'s icon via CoopMessageboardText.
    pub fn coop_message(&mut self,slot:u8,text:&str){
        if (slot as usize)<4&&!text.is_empty(){self.coop.board=Some((slot,text.to_owned(),get_time()));}
    }
    pub fn coop_blocks(&self,p:Vec2)->bool{!self.mode_popup.is_open()&&!self.powers.covers(p)&&self.coop.blocks(p)}
    pub fn draw_coop(&mut self,game:&Game,setup:Option<&rrbtd6_coop::MatchStart>,slot:u8,requests:Option<&[Option<u64>;4]>,frame:u64,away:&[u8],host:u8,out:&mut Vec<Action>){
        self.coop.active=setup.is_some();let Some(setup)=setup else{return;};
        let Some(n)=&mut self.coop.tree else{return;};
        let was_open=self.coop.open;
        if n.clicked("SliderPanel/CoopButton/Button"){
            crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopManager.CoopButton");
            self.coop.open= !self.coop.open;
        }
        if self.coop.open&&n.clicked(&format!("{GROUP}/CloseButton")){
            crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopManager.CloseButton");
            self.coop.open=false;
        }
        if was_open!=self.coop.open{self.coop.changed=Some(get_time());}
        if self.coop.open&&self.tsm.active{out.push(Action::Close);}
        let any_req=requests.is_some_and(|r|(0..4usize).any(|p|p!=slot as usize&&r[p].is_some_and(|at|frame.saturating_sub(at)<50)));
        n.set_active("SliderPanel/CoopButton/Notice",!self.coop.open&&any_req);
        n.set_active(GROUP,self.coop.open);
        let elapsed=self.coop.changed.map(|t|(get_time()-t) as f32);
        if crate::frontend::apply_animation(n,&self.coop.runtime,"CoopPlayersSlideOut",if self.coop.open{"4PSlideOutOpen"}else{"4PSlideOutClose"},elapsed){self.coop.changed=None;}
        let cash=game.coop_wallets.as_ref().map(|w|w.balances).unwrap_or([0.0;4]);
        let amount=rrbtd6_coop::economy::donation_amount(cash[slot as usize]);
        let interact_players=self.coop.open&&!self.coop.emotes_open&&self.coop.removing.is_none();
        for player in 0..4u8{
            let path=format!("{PLAYERS}/Player{}Info",player+1);
            let entry=setup.room.players.iter().find(|p|p.slot==player);
            n.set_active(&path,entry.is_some()&&player!=slot);let Some(entry)=entry else{continue;};
            n.set_text(&format!("{path}/PlayerName"),&entry.name);
            n.set_sprite(&format!("{path}/PlayerId"),Some(&format!("CoopPlayer{}Icon",player+1)));
            // ShowHost: whoever hosts now. The mute button hides this player's emotes here.
            n.set_active(&format!("{path}/IsHost"),player==host);
            n.set_active(&format!("{path}/MonkeysRemaining"),false);
            let mute=format!("{path}/MuteButton");
            if interact_players&&n.clicked(&mute){
                crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopPlayerSliderPanel.MuteButton");
                self.coop.muted[player as usize]^=true;
            }
            n.set_active(&format!("{mute}/On"),!self.coop.muted[player as usize]);n.set_active(&format!("{mute}/Off"),self.coop.muted[player as usize]);
            // PlayerDisconnected: "Disconnected" with Remove in place of the cash details.
            let gone=away.contains(&player);
            n.set_active(&format!("{path}/CoopDisconnectedPanel"),gone);
            n.set_active(&format!("{path}/CoopActiveDetail"),!gone);
            if gone&&interact_players&&n.clicked(&format!("{path}/CoopDisconnectedPanel/RemoveButton")){
                crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopPlayerSliderPanel.RemoveButton");
                self.coop.removing=Some(player);
                let title = self.menus.loc.get("RemovePlayer").map(String::as_str).unwrap_or("Remove Player");
                let body = self.menus.loc.get("ConfirmKickPlayer").map(String::as_str).unwrap_or("Are you sure you want to remove {0}?").replace("{0}", &entry.name);
                let yes = self.menus.loc.get("Remove").map(String::as_str).unwrap_or("Remove");
                let no = self.menus.loc.get("Cancel").map(String::as_str).unwrap_or("Cancel");
                self.remove.ask(title, &body, yes, no);
            }
            let detail=format!("{path}/CoopActiveDetail");
            n.set_text(&format!("{detail}/GoldAmountDetail/Amount"),&money(cash[player as usize]));
            let give=format!("{detail}/GoldGiveBtn");
            let give_lbl = self.menus.loc.get("CoopGiveCashText").map(String::as_str).unwrap_or("Give");
            n.set_active(&give,player!=slot);n.set_text(&format!("{give}/Txt"),&format!("{give_lbl} {}",money(amount)));
            n.set_active(&format!("{detail}/Notice"),requests.and_then(|r|r[player as usize]).is_some_and(|at|frame.saturating_sub(at)<50));
            if interact_players&&!gone&&player!=slot&&amount>0.0&&n.clicked(&give){out.push(Action::Coop(rrbtd6_coop::Action::Donate{to:player,amount}));}
        }
        let request=format!("{PLAYERS}/RequestActionButton/Button");
        let req_lbl = self.menus.loc.get("Request").map(String::as_str).unwrap_or("Request $");
        n.set_text(&format!("{request}/Txt"),req_lbl);
        if interact_players&&n.clicked(&request){
            crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopPlayerSliderPanel.RequestCash");
            out.push(Action::Coop(rrbtd6_coop::Action::RequestCash));
        }
        // Emotes (EmotesManager): the emote button opens the panel of the player's bought, enabled
        // emotes (GetAllPurchasedEmotes(enabledOnly)); one clicked is sent to everyone.
        let owned:Vec<String>={
            let enabled=crate::local_profile::enabled_trophy_items(&self.coop.dir.join("../.."));
            self.coop.emotes.iter().filter(|e|enabled.is_empty()||enabled.contains(&e.item)).map(|e|e.id.clone()).collect()
        };
        let emotic=format!("{GROUP}/EmoticButton");
        let players_btn=format!("{GROUP}/PlayersButton");
        let show_tabs=self.coop.open&&!owned.is_empty();
        if show_tabs&&self.coop.removing.is_none(){
            if n.clicked(&players_btn){
                crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopManager.PlayersButton");
                self.coop.emotes_open=false;
            }
            if n.clicked(&emotic){
                crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"CoopManager.EmoticButton");
                self.coop.emotes_open= !self.coop.emotes_open;
                self.coop.emote_scroll=0.0;
            }
        }
        if !self.coop.open||owned.is_empty(){self.coop.emotes_open=false;}
        sync_slider_tabs(n,show_tabs,self.coop.emotes_open);
        if self.coop.emotes_open{
            // Check clicks BEFORE updating sorter.children so last frame's laid-out screen rects
            // stay intact, and only rebuild sorter.children when the owned emote list changes.
            if self.coop.removing.is_none(){
                for id in &owned{
                    if n.clicked(&format!("{SORTER}/{id}")){
                        crate::ui_sound::play("MenuManager.buttonClickSound",1.0,"EmotesManager.SendEmote");
                        out.push(Action::Coop(rrbtd6_coop::Action::Emote{id:id.clone()}));
                        self.coop.emotes_open=false;
                        break;
                    }
                }
            }
            sync_emote_buttons(&mut self.coop.buttons,&mut self.coop.built_emotes,&self.coop.dir,n,&owned);
            let over_mask=n.in_view(&format!("{GROUP}/EmoteSliderPanel/Emotics/Mask"),mouse_position().into());
            let rows=owned.len().div_ceil(3) as f32;
            if let Some(sorter)=n.find_mut(SORTER){
                // Three to a row (the grid's constraint); the panel scrolls with the wheel.
                let max=(25.0+rows*260.0-1495.0).max(0.0);
                if over_mask{self.coop.emote_scroll=(self.coop.emote_scroll-crate::hud::wheel_notches()*60.0).clamp(0.0,max);}
                sorter.rt.pos.y=self.coop.emote_scroll;
            }
        }else{
            self.coop.built_emotes.clear();
        }
        // Each player's emote at their spot (EmotePlayerUi.ShowEmote), animated, for its
        // displayDuration.
        n.set_active("EmoteManager",true);
        n.set_active("EmoteManager/FreeForAllEmotePositions",false);
        for player in 0..4usize{
            let spot=format!("EmoteManager/EmotePlayerIconPositions/P{}",player+1);
            n.set_active(&format!("{spot}/PlayerIcon"),false);
            let showing=self.coop.shown[player].clone().filter(|_|!self.coop.muted[player]).filter(|(id,at)|self.coop.emotes.iter().find(|e|e.id==*id).is_some_and(|e|((get_time()-at) as f32)<e.duration));
            if showing.is_none(){self.coop.shown[player]=None;}
            let node=showing.as_ref().and_then(|(id,at)|{
                let (mut e,runtime)=CoopHud::emote_node(&mut self.coop.emote_nodes,&self.coop.dir,id)?;
                let elapsed=(get_time()-at) as f32;
                for animator in runtime["animators"].as_array().into_iter().flatten(){
                    let (Some(controller),Some(clip))=(animator["controller"].as_str(),animator["clips"][0]["name"].as_str()) else{continue};
                    let (start,stop)=(animator["clips"][0]["start"].as_f64().unwrap_or(0.0) as f32,animator["clips"][0]["stop"].as_f64().unwrap_or(0.0) as f32);
                    let t=if animator["clips"][0]["loop"]==true&&stop>start{elapsed%(stop-start)}else{elapsed};
                    crate::frontend::apply_animation(&mut e,&runtime,controller,clip,Some(t));
                }
                Some(e)
            });
            if let Some(pos)=n.find_mut(&format!("{spot}/EmotePosition")){pos.children=node.into_iter().collect();}
        }
        // Floating messageboard banner (UiCoopManager.RecievedDisplayMessage -> MessageboardTextFloat).
        let show_board=if let Some((bslot,msg,since))=self.coop.board.clone(){
            let elapsed=(get_time()-since) as f32;
            sync_messageboard(n,bslot,&msg,true);
            if crate::frontend::apply_animation(n,&self.coop.runtime,"MessageboardTextFloat","MessageboardTextFloat",Some(elapsed)){
                self.coop.board=None;
                sync_messageboard(n,0,"",false);
                false
            }else{true}
        }else{
            sync_messageboard(n,0,"",false);
            false
        };
        let _=show_board;
        let l=Self::layout();let s=l.scale;let canvas=vec2(screen_width()/s,screen_height()/s);
        let mut map=R{min:l.map.point()/s,size:l.map.size()/s};
        if l.bottom && let Some(tray)=self.powers.tray_area {
            // Keep the player slider and its hit targets beside the tray as it moves.
            map.size.x=map.size.x.min(tray.min.x-map.min.x-20.0);
        }
        let mut ctx=Ctx{sprites:&mut self.sprites,fonts:&self.fonts,scale:s,canvas_h:canvas.y,clip:Some(l.map)};
        draw_tree(n,map,&mut ctx);
        // RemoveClicked's popup: Remove sends RunRemovePlayer's action; a player back meanwhile stays.
        if let Some(player)=self.coop.removing{
            match self.remove.draw(map,&mut ctx){
                Some(crate::rejoin_popup::RejoinChoice::Rejoin)=>{
                    if away.contains(&player){out.push(Action::Coop(rrbtd6_coop::Action::Remove{slot:player}));}
                    self.coop.removing=None;
                },
                Some(crate::rejoin_popup::RejoinChoice::No)=>{self.coop.removing=None;},
                None=>{},
            }
        }
    }
}

/// PlayerSlider and EmoteSliderPanel share `[1180, 1800]`; keep them mutually exclusive so
/// clicks on emotes cannot fall through to Give/Request underneath.
fn sync_slider_tabs(n:&mut Node,show_tabs:bool,emotes_open:bool){
    let emotic=format!("{GROUP}/EmoticButton");
    let players=format!("{GROUP}/PlayersButton");
    n.set_active(&emotic,show_tabs);
    n.set_active(&players,show_tabs);
    n.set_active(&format!("{GROUP}/PlayerSlider"),!emotes_open);
    n.set_active(&format!("{GROUP}/EmoteSliderPanel"),emotes_open);
    n.set_active(&format!("{players}/Active"),!emotes_open);
    n.set_active(&format!("{players}/InActive"),emotes_open);
    n.set_active(&format!("{emotic}/Active"),emotes_open);
    n.set_active(&format!("{emotic}/InActive"),!emotes_open);
}

fn sync_messageboard(n:&mut Node,slot:u8,msg:&str,active:bool){
    n.set_active("CoopPopups",active);
    n.set_active("CoopPopups/CoopMessageboardText",active);
    if active{
        let anim="CoopPopups/CoopMessageboardText/Container/Animation";
        n.set_sprite(&format!("{anim}/PlayerIcon"),Some(&format!("CoopPlayer{}Icon",slot+1)));
        n.set_text(&format!("{anim}/Text"),msg);
    }
}

fn sync_emote_buttons(
    buttons:&mut std::collections::HashMap<String,Option<Node>>,
    built:&mut Vec<String>,
    dir:&Path,
    n:&mut Node,
    owned:&[String],
){
    if built.as_slice()==owned{return;}
    let nodes:Vec<Node>=owned.iter().filter_map(|id|{
        buttons.entry(id.clone()).or_insert_with(||Node::load(&dir.join(format!("EmoteButton_{id}.json")))).clone().map(|mut b|{b.name=id.clone();b.active=true;b})
    }).collect();
    if let Some(sorter)=n.find_mut(SORTER){sorter.children=nodes;}
    *built=owned.to_vec();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slider_tabs_hide_players_when_emotes_open_and_preserve_sorter_rects() {
        let mut root = Node::from_json(&json!({
            "name": "CoopManager", "active": true, "children": [{
                "name": "SliderPanel", "active": true, "children": [{
                    "name": "SliderGroup", "active": true, "children": [
                        {"name": "PlayerSlider", "active": true, "children": []},
                        {"name": "EmoteSliderPanel", "active": false, "children": [{
                            "name": "Emotics", "active": true, "children": [{
                                "name": "Mask", "active": true, "children": [{
                                    "name": "EmoticSorter", "active": true, "children": []
                                }]
                            }]
                        }]},
                        {"name": "EmoticButton", "active": true, "children": [{"name": "InActive", "active": true}, {"name": "Active", "active": false}]},
                        {"name": "PlayersButton", "active": false, "children": [{"name": "InActive", "active": false}, {"name": "Active", "active": true}]}
                    ]
                }]
            }]
        }));
        sync_slider_tabs(&mut root, true, true);
        assert!(root.rect(&format!("{GROUP}/PlayersButton")).is_some());
        assert!(root.rect(&format!("{GROUP}/PlayerSlider")).is_none());
        assert!(root.rect(&format!("{GROUP}/EmoteSliderPanel")).is_some());
        let mut buttons=[(String::from("E1"),Some(Node::from_json(&json!({"name":"E1","active":true}))))].into_iter().collect();
        let mut built=Vec::new();
        let owned=vec!["E1".to_string()];
        sync_emote_buttons(&mut buttons,&mut built,std::path::Path::new(""),&mut root,&owned);
        if let Some(btn)=root.find_mut(&format!("{SORTER}/E1")){btn.screen=Rect::new(10.0,20.0,80.0,80.0);}
        // Next frame with the same owned emotes preserves the laid-out screen rect for click hit testing.
        sync_emote_buttons(&mut buttons,&mut built,std::path::Path::new(""),&mut root,&owned);
        assert_eq!(root.rect(&format!("{SORTER}/E1")), Some(Rect::new(10.0, 20.0, 80.0, 80.0)));
        sync_slider_tabs(&mut root, true, false);
        assert!(root.rect(&format!("{GROUP}/PlayerSlider")).is_some());
        assert!(root.rect(&format!("{GROUP}/EmoteSliderPanel")).is_none());
    }

    #[test]
    fn messageboard_sets_player_icon_and_text_and_toggles_popups() {
        let mut root = Node::from_json(&json!({
            "name": "CoopManager", "active": true, "children": [{
                "name": "CoopPopups", "active": false, "children": [{
                    "name": "CoopMessageboardText", "active": false, "children": [{
                        "name": "Container", "active": true, "children": [{
                            "name": "Animation", "active": true, "children": [
                                {"name": "PlayerIcon", "active": true, "comps": [{"type": "Image", "enabled": true, "sprite": "CoopPlayer1Icon"}]},
                                {"name": "Text", "active": true, "comps": [{"type": "TextMeshProUGUI", "enabled": true, "m_text": ""}]}
                            ]
                        }]
                    }]
                }]
            }]
        }));
        sync_messageboard(&mut root, 2, "+$250", true);
        let anim = "CoopPopups/CoopMessageboardText/Container/Animation";
        assert!(root.rect("CoopPopups/CoopMessageboardText").is_some());
        assert_eq!(root.find(&format!("{anim}/PlayerIcon")).and_then(|n| n.img.as_ref()).and_then(|i| i.sprite.as_deref()), Some("CoopPlayer3Icon"));
        assert_eq!(root.find(&format!("{anim}/Text")).and_then(|n| n.txt.as_ref()).map(|t| t.text.as_str()), Some("+$250"));
        sync_messageboard(&mut root, 0, "", false);
        assert!(root.rect("CoopPopups").is_none());
    }
}

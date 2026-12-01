//! Private peer lobby controls using the original lobby scene.
use crate::uitree::Node;
use macroquad::prelude::*;
pub(super) const BASE:&str="Canvas/CoopLobbyScreen";
const SETTINGS:&str="Canvas/CoopLobbyScreen/BgPanel/StandardMatchUI";
const DROPS:[&str;4]=["DiffDropdown","GameModeDropdown","PowersDropdown","KnowledgeDropdown"];
/// The Monkey Knowledge dropdown (not in BTD6): rrbtd6_coop::KNOWLEDGE_* order.
const KNOWLEDGE:[&str;2]=["All Knowledge","No Knowledge"];
/// The Powers dropdown (not in BTD6; DEVIATIONS.md): rrbtd6_coop::POWERS_* order.
const POWERS:[&str;3]=["All Powers","No Powers","Farmer & Tech Bot only"];
/// CoopLobbyScreen's rows are this far apart (DiffDropdown -286.75, GameModeDropdown -452.75).
const ROW:f32=166.0;
/// English.xml WaitingForPlayer.
const WAITING_FOR_PLAYER:&str="Waiting for player...";
const DIVISIONS:[&str;7]=["Horizontal","Vertical","DiagonalLR","DiagonalRL","FreeForAll","RadioActive","Stairs"];
const DIFFICULTIES:[&str;3]=["Easy","Medium","Hard"];
/// The mode dropdown's labels (CoopLobbyScreen.SetDifficulty: English.xml "Mode <id>").
const MODES:[&[&str];3]=[
    &["Standard","Primary Only","Deflation"],
    &["Standard","Military Only","Apopalypse","Reverse"],
    &["Standard","Magic Monkeys Only","Double HP MOABs","Half Cash","Alternate Bloons Rounds","Impoppable","CHIMPS"],
];
/// game.json's mode name for the lobby's difficulty and mode (as frontend.rs MODE_BUTTONS).
pub(crate) fn mode_name(difficulty:u8,mode:u8)->Option<String>{
    const NAMES:[&[&str];3]=[
        &["Easy","Easy PrimaryOnly","Easy Deflation"],
        &["Medium","Medium MilitaryOnly","Medium Apopalypse","Medium Reverse"],
        &["Hard","Hard MagicOnly","Hard DoubleMoabHealth","Hard HalfCash","Hard AlternateBloonsRounds","Impoppable","CHIMPS"],
    ];
    NAMES.get(difficulty as usize)?.get(mode as usize).map(|s|s.to_string())
}
/// game/coop_areas.json's name for the lobby's division.
pub(crate) fn division_name(division:u8)->Option<&'static str>{DIVISIONS.get(division as usize).copied()}
pub(super) struct Lobby {custom_modes:Vec<String>,difficulty:usize,mode:usize,powers:usize,knowledge:usize,
    /// Game type Custom: the rules (None: Standard).
    pub(super) challenge:Option<rrbtd6_coop::Challenge>,
    /// The Custom rules to show: Some(view only) (frontend opens the editor).
    pub(super) edit_request:Option<bool>,
    /// The host pressed Mods (frontend opens the mod picker).
    pub(super) mods_request:bool,open:Option<usize>,closed:[bool;4],division:usize,editable:bool,pub(super) changed:bool,net_revision:u64,network_room:Option<rrbtd6_coop::Room>,
    /// The room refused this player for a different version: the status panel restarts RustTD6
    /// through its launcher, which installs the update.
    update_offer:bool,
    /// The dropdowns' template heights as the prefab has them (each list shrinks from it).
    template_h:[Option<f32>;4]}
/// A co-op refusal for a different RustTD6 / BTD6 version (coop transport's Hello check).
fn version_mismatch(status:&str)->bool{status.contains("extracted data differ")}
/// Start the launcher (it checks for and installs updates, then starts the game again) and quit.
fn update_through_launcher(){
    let Some(dir)=std::env::current_exe().ok().and_then(|p|p.parent().map(std::path::Path::to_path_buf)) else{return};
    for name in ["rrbtd6-launcher.exe","rrbtd6-launcher"]{
        let launcher=dir.join(name);
        if launcher.is_file()&&std::process::Command::new(&launcher).current_dir(&dir).spawn().is_ok(){std::process::exit(0);}
    }
}
impl Lobby{
    pub fn new(node:&mut Node)->Self{
        node.hide_named(&["LoadingObject","DebugStartGame","DebugReadyPanel","CoopLobbyReconnectingPanel","BossSelectPanel","BossChallengeMapSelect","Jewel","HeroIconChangeFx","CopyCodeTick","GoldenBloon","MonkeyTeams","CollectionEventIcon","ChimpsGlintsFxGold","ChimpsSparklesFxHematite"]);
        for path in ["BgPanel/BossMatchUI","BgPanel/Code","SelectionButton/PublicButton","Hotkeys","BgPanel/TopRightButtonGroup/ChallengeRules","BgPanel/MapGroup/MapInfoPane/BronzeBg","BgPanel/MapGroup/MapInfoPane/SilverBg"]{node.set_active(&format!("{BASE}/{path}"),false);}
        node.set_active(&format!("{BASE}/BgPanel/StandardMatchUI"),true);
        // The game type dropdown: Standard only (no boss or ranked games here), so not interactable
        // (UpdateButtonStates: two or more valid types); its caption GetCoopGameTypeLocKey's.
        node.set_text(&format!("{BASE}/BgPanel/CoopGameTypeBg/Text"),"Standard");
        node.set_interactable(&format!("{BASE}/BgPanel/CoopGameTypeBg/CoopGameTypeDropdown"),false);
        node.set_text(&format!("{BASE}/SelectionButton/ReadyButton/ConfirmText"),"Not connected");
        if let Some(banner)=node.find_mut(&format!("{SETTINGS}/Banner")){banner.rt.size.x=2950.0;}
        // The host's Powers rule: a third row like Game Mode's (label and dropdown), below it.
        if let Some(panel)=node.find_mut(SETTINGS){
            for (from,to,rows) in [("GameModeLbl","PowersLbl",1.0),("GameModeDropdown","PowersDropdown",1.0),("GameModeLbl","KnowledgeLbl",2.0),("GameModeDropdown","KnowledgeDropdown",2.0)]{
                let Some(mut row)=panel.children.iter().find(|n|n.name==from).cloned() else{continue};
                row.name=to.into();row.rt.pos.y-=ROW*rows;
                // (The list opens below the row, sized to its three choices.)
                panel.children.push(row);
            }
        }
        node.set_text(&format!("{SETTINGS}/PowersLbl"),"Powers:");
        node.set_text(&format!("{SETTINGS}/KnowledgeLbl"),"Knowledge:");
        let mut lobby=Self{custom_modes:Vec::new(),difficulty:1,mode:0,powers:0,knowledge:0,challenge:None,edit_request:None,mods_request:false,open:None,closed:[false;4],division:4,editable:true,changed:false,net_revision:u64::MAX,network_room:None,update_offer:false,template_h:[None;4]};
        lobby.open=std::env::var("RRBTD6_COOP_DROPDOWN").ok().and_then(|s|s.parse::<usize>().ok()).filter(|&i|i<DROPS.len());
        lobby.refresh(node);lobby
    }
    fn choices(&self,which:usize)->Vec<String>{
        if which==0{DIFFICULTIES.iter().map(|s|s.to_string()).collect()}
        else if which==2{POWERS.iter().map(|s|s.to_string()).collect()}
        else if which==3{KNOWLEDGE.iter().map(|s|s.to_string()).collect()}
        // (A Custom match takes no mod game mode: those are Standard's.)
        else{MODES[self.difficulty].iter().map(|s|s.to_string()).chain(self.custom_modes.iter().cloned().filter(|_|self.challenge.is_none())).collect()}
    }
    fn refresh(&mut self,node:&mut Node){
        // The game type: Standard, or Custom (the host's Challenge Editor rules, shown to all by
        // the Rules button).
        let custom=self.challenge.is_some();
        node.set_text(&format!("{BASE}/BgPanel/CoopGameTypeBg/Text"),if custom{"Custom"}else{"Standard"});
        node.set_interactable(&format!("{BASE}/BgPanel/CoopGameTypeBg/CoopGameTypeDropdown"),self.editable);
        node.set_active(&format!("{BASE}/BgPanel/TopRightButtonGroup/ChallengeRules"),custom);
        // The host's Mods button (the boss button's place; no bosses here): the room's mods,
        // off until picked, changeable until the match starts.
        let mods=format!("{BASE}/BgPanel/TopRightButtonGroup/BossSelectButton");
        node.set_active(&mods,self.editable);
        node.set_text(&format!("{mods}/Text"),"Mods");
        node.set_sprite(&format!("{mods}/Image"),Some("MenuChrome/GameEditorBtn"));
        // CHIMPS never has Powers: no Powers row there.
        let chimps=self.chimps();
        node.set_active(&format!("{SETTINGS}/PowersLbl"),!chimps);
        node.set_active(&format!("{SETTINGS}/PowersDropdown"),!chimps);
        if chimps&&self.open==Some(2){self.open=None;}
        for which in 0..DROPS.len(){
            let path=format!("{SETTINGS}/{}",DROPS[which]);let choices=self.choices(which);
            let selected=[self.difficulty,self.mode,self.powers,self.knowledge][which];
            node.set_text(&format!("{path}/Text"),&choices[selected]);
            let content=format!("{path}/Template/Viewport/Content");
            let template=node.find(&content).and_then(|n|n.children.first()).cloned();
            if let (Some(template),Some(group))=(template,node.find_mut(&content)){
                let h=template.rt.size.y.max(1.0);group.rt.size.y=h*choices.len() as f32;
                // TMP_Dropdown.Show: a list shorter than the template shrinks to its items.
                let shown=group.rt.size.y;
                if let Some(list)=node.find_mut(&format!("{path}/Template")){
                    let full=*self.template_h[which].get_or_insert(list.rt.size.y);
                    list.rt.size.y=full-(full-shown).max(0.0);
                }
                let Some(group)=node.find_mut(&content) else{continue};
                group.children=choices.iter().enumerate().map(|(i,label)|{
                    let mut row=template.clone();row.name=format!("Option{i}");row.active=true;
                    row.rt.pos.y=-(i as f32)*h;row.set_text("Item Label",label);
                    row.set_active("Item Selected",i==selected);row
                }).collect();
            }
            node.set_active(&format!("{path}/Template"),self.open==Some(which));
        }
        // Unity puts an open TMP dropdown on an override-sorting canvas. Within this
        // absolute-positioned panel, drawing that dropdown last preserves the same overlap.
        if let Some(which)=self.open {
            if let Some(panel)=node.find_mut(SETTINGS){
                if let Some(i)=panel.children.iter().position(|n|n.name==DROPS[which]){
                    let dropdown=panel.children.remove(i);panel.children.push(dropdown);
                }
            }
        }
        let divisions=format!("{BASE}/BgPanel/MapGroup/MapInfoPane/MapMask/CoopMapDivisions");
        for (i,name) in DIVISIONS.iter().enumerate(){
            let path=format!("{divisions}/{name}");node.set_active(&path,i==self.division);
            let two=self.closed.iter().filter(|&&closed|!closed).count()==2;
            node.set_active(&format!("{path}/2P"),two);node.set_active(&format!("{path}/4P"),!two);
        }
        for i in 0..4{
            let path=format!("{BASE}/CoopPlayerInfo/PlayerSlot{}",i+1);
            // No invented remote players or server-issued lobby code.
            node.set_active(&format!("{path}/OccupiedState"),false);
            node.set_active(&format!("{path}/EmptySlot"),!self.closed[i]);
            node.set_active(&format!("{path}/ClosedSlot"),self.closed[i]);
            // CoopPlayerPanel.SetSlotOpen: the spinner and WaitingForPlayer (a private lobby); no
            // platform friends to invite (ShowInviteButton).
            node.set_active(&format!("{path}/EmptySlot/LoadingIcon"),true);
            node.set_active(&format!("{path}/EmptySlot/InviteFriend"),false);
            node.set_text(&format!("{path}/EmptySlot/Text"),WAITING_FOR_PLAYER);
            node.set_active(&format!("{path}/EmptySlot/CloseSlotBtn"),i>0);
        }
    }
    pub fn settings(&self,map:String)->rrbtd6_coop::Settings{
        let custom_mode=self.mode.checked_sub(MODES[self.difficulty].len()).and_then(|i|self.custom_modes.get(i)).cloned();
        rrbtd6_coop::Settings{map,difficulty:self.difficulty as u8,mode:if custom_mode.is_some(){0}else{self.mode as u8},custom_mode,division:self.division as u8,closed:self.closed,
            powers:if self.chimps(){rrbtd6_coop::POWERS_OFF}else{self.powers as u8},knowledge:self.knowledge as u8,
            challenge:self.challenge.clone()}
    }
    /// CHIMPS picked (Hard's last built-in mode).
    fn chimps(&self)->bool{self.difficulty==2&&self.mode==MODES[2].len()-1}
    pub fn take_changed(&mut self)->bool{std::mem::take(&mut self.changed)}
    pub(super) fn difficulty_name(&self)->String{DIFFICULTIES[self.difficulty].to_owned()}
    pub(super) fn mode_label(&self)->String{self.choices(1).get(self.mode).cloned().unwrap_or_default()}
    pub fn bind_session(&mut self,node:&mut Node,session:&super::coop_session::Session){
        if self.net_revision!=session.revision{
            self.net_revision=session.revision;self.editable=!session.active()||session.host;
            self.network_room=session.room.clone();if !self.editable{self.open=None;}
            if let Some(room)=&self.network_room{self.custom_modes=rrbtd6_coop::mods::mode_ids(&room.mods);self.difficulty=room.settings.difficulty as usize;self.mode=room.settings.custom_mode.as_ref().and_then(|id|self.custom_modes.iter().position(|m|m==id)).map_or(room.settings.mode as usize,|i|MODES[self.difficulty].len()+i);self.division=room.settings.division as usize;self.closed=room.settings.closed;self.powers=(room.settings.powers as usize).min(POWERS.len()-1);self.knowledge=(room.settings.knowledge as usize).min(KNOWLEDGE.len()-1);self.challenge=room.settings.challenge.clone();}
            self.refresh(node);
        }
        let waiting=session.active()&&session.room.is_none();let failed=session.error;
        // Everyone ready (two or more): the game starts on its own (CountdownToGame: the loading
        // wheel with CoopPublicGameStart, no button).
        let starting=!failed&&session.room.as_ref().is_some_and(|r|r.players.len()>1&&r.players.iter().all(|p|p.ready));
        node.set_active(&format!("{BASE}/LoadingObject"),waiting||failed||starting);
        self.update_offer=failed&&version_mismatch(&session.status);
        let status=if self.update_offer{"You and the host are on different versions. Click here to update RustTD6 (it restarts)."}
            else if starting{"Game starting soon ..."}else{session.status.as_str()};
        node.set_text(&format!("{BASE}/LoadingObject/LoadingGame/Text"),status);
        node.set_active(&format!("{BASE}/BgPanel/Code"),session.invite.is_some()||session.room_code.is_some());
        // The short code when the room code service listed the room (its button copies the room's
        // link), else the long invite.
        let shown=match (&session.room_code,&session.invite){
            (Some(code),_)=>Some((rrbtd6_coop::codes::display(code),"Copy Link")),
            (None,Some(code))=>Some((if code.len()>25{format!("{}...{}",&code[..12],&code[code.len()-6..])}else{code.clone()},"Copy Invite")),
            _=>None,
        };
        if let Some((preview,_))=shown{
            let code=format!("{BASE}/BgPanel/Code");
            node.set_text(&format!("{code}/Insert/CodeInfo"),&preview);
            node.set_text(&format!("{code}/Code Text"),"Copy Code");
            for path in ["SocialShareBtn/IosShareImg","SocialShareBtn/AndroidShareImg"]{node.set_active(&format!("{code}/{path}"),false);}
            node.set_active(&format!("{code}/Insert/CodeInfo"),!session.code_hidden());
            node.set_active(&format!("{code}/LobbyCodeHidden"),session.code_hidden());
            node.set_active(&format!("{code}/HideCodeToggle"),true);
            node.set_active(&format!("{code}/HideCodeToggle/Off"),session.code_hidden());
            node.set_active(&format!("{code}/Tick"),session.copied_at.is_some_and(|t|macroquad::time::get_time()-t<1.0));
        }
        // Ready! once there's someone to play with (CoopLobbyScreen.PlayerCountChanged: two or more
        // players), and once only (OnReadyClicked: the button goes inactive).
        let ready=session.slot.and_then(|slot|session.room.as_ref()?.players.iter().find(|p|p.slot==slot)).is_some_and(|p|p.ready);
        let others=session.room.as_ref().is_some_and(|r|r.players.len()>1);
        node.set_text(&format!("{BASE}/SelectionButton/ReadyButton/ConfirmText"),"Ready!");
        node.set_interactable(&format!("{BASE}/SelectionButton/ReadyButton"),others&&!ready);
        if let Some(room)=&self.network_room{
            for i in 0..4{
                let path=format!("{BASE}/CoopPlayerInfo/PlayerSlot{}",i+1);
                let player=room.players.iter().find(|p|p.slot as usize==i);
                node.set_active(&format!("{path}/OccupiedState"),player.is_some());
                node.set_active(&format!("{path}/EmptySlot"),player.is_none()&&!self.closed[i]);
                node.set_active(&format!("{path}/ClosedSlot"),player.is_none()&&self.closed[i]);
                node.set_active(&format!("{path}/EmptySlot/CloseSlotBtn"),i>0&&self.editable);
                node.set_active(&format!("{path}/ClosedSlot/OpenSlotBtn"),self.editable);
                if let Some(player)=player{
                    node.set_text(&format!("{path}/OccupiedState/Name"),&player.name);
                    for child in ["CustomBanner","LvlStar","Difficulty","HeroIcon","NoHeroIcon","InfoButton","HeroIconChangeFx"]{node.set_active(&format!("{path}/OccupiedState/{child}"),false);}
                    node.set_active(&format!("{path}/OccupiedState/Ribbon/HostIndicator"),i==0);
                }
            }
        }
    }
    pub fn dismiss(&mut self,node:&mut Node)->bool{
        if self.open.take().is_none(){return false;}self.refresh(node);true
    }
    pub fn modal_path(&self)->Option<String>{self.open.map(|i|format!("{SETTINGS}/{}/Template",DROPS[i]))}
    /// Receives a release after the shared scroll controller ruled out a drag.
    pub fn click(&mut self,node:&mut Node,pointer:Vec2){
        let hit=|n:&Node,p:&str|n.rect(p).is_some_and(|r|r.contains(pointer));
        if self.update_offer&&hit(node,&format!("{BASE}/LoadingObject")){update_through_launcher();return;}
        if let Some(which)=self.open{
            let path=format!("{SETTINGS}/{}/Template/Viewport/Content",DROPS[which]);
            let choice=(0..self.choices(which).len()).find(|i|hit(node,&format!("{path}/Option{i}")));
            if let Some(i)=choice{match which{
                0=>{self.difficulty=i;self.mode=0;},
                // (Picking CHIMPS turns Monkey Knowledge off, as the mode has it; the host may
                // turn it back on.)
                1=>{self.mode=i;if self.chimps(){self.knowledge=rrbtd6_coop::KNOWLEDGE_OFF as usize;}},
                2=>self.powers=i,_=>self.knowledge=i}self.changed=true;}
            self.open=None;self.refresh(node);return;
        }
        if self.challenge.is_some()&&hit(node,&format!("{BASE}/BgPanel/TopRightButtonGroup/ChallengeRules")){self.edit_request=Some(!self.editable);return;}
        if !self.editable{return;}
        if hit(node,&format!("{BASE}/BgPanel/TopRightButtonGroup/BossSelectButton")){self.mods_request=true;return;}
        // Game type: Standard <-> Custom (Custom opens the editor; a mod's mode is Standard's).
        if hit(node,&format!("{BASE}/BgPanel/CoopGameTypeBg")){
            if self.challenge.take().is_none(){
                if self.mode>=MODES[self.difficulty].len(){self.mode=0;}
                self.challenge=Some(rrbtd6_coop::Challenge::default());self.edit_request=Some(false);
            }
            self.changed=true;self.refresh(node);return;
        }
        for (i,name) in DROPS.iter().enumerate(){if (i!=2||!self.chimps())&&hit(node,&format!("{SETTINGS}/{name}")){self.open=Some(i);self.refresh(node);return;}}
        for (name,delta) in [("LeftBtn",DIVISIONS.len()-1),("RightBtn",1)]{
            if hit(node,&format!("{BASE}/BgPanel/MapGroup/CoopDivision/{name}")){self.division=(self.division+delta)%DIVISIONS.len();self.changed=true;self.refresh(node);return;}
        }
        for i in 1..4{
            let path=format!("{BASE}/CoopPlayerInfo/PlayerSlot{}",i+1);
            if hit(node,&format!("{path}/EmptySlot/CloseSlotBtn"))||hit(node,&format!("{path}/ClosedSlot/OpenSlotBtn")){self.closed[i]=!self.closed[i];self.changed=true;self.refresh(node);return;}
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn only_a_version_refusal_offers_the_update(){
        assert!(version_mismatch("You and the host are on different versions (game builds or extracted data differ). Close RustTD6 and open it again to update it, and keep BTD6 updated in Steam or Epic."));
        assert!(version_mismatch("Game builds or extracted data differ"));
        assert!(!version_mismatch("Invite is invalid"));
    }
    #[test]
    fn powers_rule_is_the_hosts_choice_and_off_in_chimps(){
        let mut node=Node::from_json(&json!({"name":"Scene","active":true}));
        let mut lobby=Lobby::new(&mut node);
        assert_eq!(lobby.settings("Logs".into()).powers,rrbtd6_coop::POWERS_ON);
        lobby.powers=2;
        assert_eq!(lobby.settings("Logs".into()).powers,rrbtd6_coop::POWERS_UTILITY);
        lobby.difficulty=2;lobby.mode=MODES[2].len()-1;
        assert_eq!(lobby.settings("Logs".into()).powers,rrbtd6_coop::POWERS_OFF);
        assert!(lobby.settings("Logs".into()).valid());
        assert_eq!(lobby.settings("Logs".into()).knowledge,rrbtd6_coop::KNOWLEDGE_ALL);
        // A room from an older client has no rule: all Powers.
        let old:rrbtd6_coop::Settings=serde_json::from_value(json!({"map":"Logs","difficulty":1,"mode":0,"division":4,"closed":[false,false,false,false]})).unwrap();
        assert_eq!(old.powers,rrbtd6_coop::POWERS_ON);
    }
    #[test]
    fn lobby_has_no_room_mods_button(){
        let mut node=Node::from_json(&json!({"name":"Scene","active":true,"children":[{"name":"Canvas","active":true,"children":[
            {"name":"CoopLobbyScreen","active":true,"children":[{"name":"BgPanel","active":true},{"name":"SelectionButton","active":true,"children":[
                {"name":"ReadyButton","active":true,"children":[{"name":"ConfirmText","active":true}]}]}]}]}]}));
        let _lobby=Lobby::new(&mut node);
        // Mods are chosen before the room opens (Create Match (Mods)), not in the lobby.
        assert!(node.find(&format!("{BASE}/BgPanel/RoomMods")).is_none());
    }
    #[test]
    fn dropdown_release_changes_difficulty_and_discards_incompatible_mode(){
        let dropdown=|name:&str|json!({"name":name,"children":[{"name":"Text"},{"name":"Template","children":[
            {"name":"Viewport","children":[{"name":"Content","children":[{"name":"Item","rect":{"size":[0,120]},"children":[{"name":"Item Label"},{"name":"Item Selected"}]}]}]}]}]});
        let mut node=Node::from_json(&json!({"name":"Scene","children":[{"name":"Canvas","children":[{"name":"CoopLobbyScreen","children":[
            {"name":"BgPanel","children":[{"name":"StandardMatchUI","children":[dropdown("DiffDropdown"),dropdown("GameModeDropdown")]}]}]}]}]}));
        fn enable(n:&mut Node){n.active=true;for c in &mut n.children{enable(c);}}
        enable(&mut node);
        let mut lobby=Lobby::new(&mut node);lobby.difficulty=2;lobby.mode=6;lobby.open=Some(0);lobby.refresh(&mut node);
        let row=format!("{SETTINGS}/DiffDropdown/Template/Viewport/Content/Option0");
        node.find_mut(&row).unwrap().screen=Rect::new(10.0,10.0,100.0,40.0);
        lobby.click(&mut node,vec2(20.0,20.0));
        assert_eq!((lobby.difficulty,lobby.mode),(0,0));assert!(lobby.open.is_none());
        assert_eq!(node.find(&format!("{SETTINGS}/GameModeDropdown/Template/Viewport/Content")).unwrap().children.len(),3);
        assert!(!node.find(&format!("{SETTINGS}/DiffDropdown/Template")).unwrap().active);
    }
}

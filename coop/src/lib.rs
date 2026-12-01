//! Private client-to-client rooms over encrypted QUIC, with automatic NAT traversal/relay.
//! Network work starts explicitly, off the renderer thread. No official account credentials.
mod transport;
pub mod mods;
pub mod codes;
pub use mods::{ModPackage,AssetFile,AssetStore};
mod match_flow;
pub mod economy;
pub use match_flow::{Action,TowerChange,Input,Frame,MatchStart,STEPS_PER_FRAME,IN_FLIGHT};
pub use transport::{Client, Options};
use serde::{Deserialize,Serialize};

/// 24: lobby profiles carry Monkey Knowledge (a match runs with every player's).
pub const VERSION:u32=24;
pub const MAX_PLAYERS:usize=4;
pub const MAX_FRAME:usize=64*1024;
pub const ALPN:&[u8]=b"rrbtd6/private-coop/1";

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Settings {
    #[serde(default)]pub custom_mode:Option<String>,
    pub map:String,pub difficulty:u8,pub mode:u8,pub division:u8,pub closed:[bool;MAX_PLAYERS],
    /// The host's Powers rule (not in BTD6; DEVIATIONS.md): POWERS_ON, POWERS_OFF or
    /// POWERS_UTILITY (only Banana Farmer and Tech Bot). CHIMPS has none either way.
    #[serde(default)]pub powers:u8,
    /// The host's Monkey Knowledge rule (not in BTD6): KNOWLEDGE_ALL (every item, for everyone:
    /// a match is apart from the profiles) or KNOWLEDGE_OFF.
    #[serde(default)]pub knowledge:u8,
    /// A Custom match's rules (game type Custom; the Challenge Editor's DailyChallengeModel).
    /// None: Standard (the difficulty and mode as they are).
    #[serde(default)]pub challenge:Option<Challenge>,
}
/// The Challenge Editor's rules (DailyChallengeModel's fields it edits; applied as
/// DailyChallengeModel.ApplyDCToGameModel does: renderer game/challenge.rs). Multipliers are
/// whole percents (the editor's sliders store multiplier x 100); -1 is "not set" for counts.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(default)]
pub struct Challenge{
    /// Towers available (TowerData), in shop order; empty: every tower, any number.
    pub towers:Vec<ChallengeTower>,
    /// maxTowers (-1: no limit).
    pub max_towers:i32,
    /// maxParagons (-1: no limit, 0: none).
    pub max_paragons:i32,
    /// BloonModifiers and the tower sliders, percent.
    pub bloon_speed:u32,pub moab_speed:u32,pub bloon_health:u32,pub moab_health:u32,pub regrow_rate:u32,
    pub ability_cooldown:u32,pub removable_cost:u32,
    pub all_camo:bool,pub all_regen:bool,
    pub disable_mk:bool,pub disable_selling:bool,pub disable_powers:bool,pub no_continues:bool,
    /// startRules: -1 not set (the mode's own).
    pub cash:i64,pub lives:i64,pub max_lives:i64,pub start_round:i32,pub end_round:i32,
    /// Special condition: 0 none, 1 least cash, 2 least tiers, and its amount.
    pub special:u8,pub special_amount:i64,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct ChallengeTower{
    /// The tower's base id (DartMonkey) or a hero's.
    pub tower:String,
    /// How many can be placed (-1: any).
    pub max:i32,
    /// path1/2/3NumBlockedTiers: the top tiers of each path not allowed (0-5).
    pub blocked:[u8;3],
}
/// Removable cost slider's top ("Disabled": the removal costs 999999999).
pub const REMOVABLE_DISABLED:u32=1200;
impl Default for Challenge{fn default()->Self{Self{towers:Vec::new(),max_towers:-1,max_paragons:-1,
    bloon_speed:100,moab_speed:100,bloon_health:100,moab_health:100,regrow_rate:100,ability_cooldown:100,removable_cost:100,
    all_camo:false,all_regen:false,disable_mk:false,disable_selling:false,disable_powers:false,no_continues:false,
    cash:-1,lives:-1,max_lives:-1,start_round:-1,end_round:-1,special:0,special_amount:-1}}}
impl Challenge{
    /// The editor's ranges (ChallengeEditor sliders: server editor settings; text fields).
    pub fn valid(&self)->bool{
        let r=|v:u32,lo:u32,hi:u32|v>=lo&&v<=hi;
        r(self.bloon_speed,5,500)&&r(self.moab_speed,5,500)&&r(self.bloon_health,10,2000)&&r(self.moab_health,5,2000)
            &&r(self.regrow_rate,5,1500)&&r(self.ability_cooldown,5,500)&&self.removable_cost<=REMOVABLE_DISABLED
            &&self.cash>=-1&&self.cash<=9_999_999&&self.lives>=-1&&self.lives<=9_999_999&&self.max_lives>=-1&&self.max_lives<=9_999_999
            &&self.start_round>=-1&&self.start_round<=300&&self.end_round>=-1&&self.end_round<=300
            &&self.max_towers>=-1&&self.max_towers<=99&&self.max_paragons>=-1&&self.special<3
            &&self.towers.len()<=128&&self.towers.iter().all(|t|t.tower.len()<=64&&t.tower.chars().all(|c|c.is_ascii_alphanumeric())&&t.max>=-1&&t.blocked.iter().all(|&b|b<=5))
    }
}
pub const KNOWLEDGE_ALL:u8=0;
pub const KNOWLEDGE_OFF:u8=1;
pub const POWERS_ON:u8=0;
pub const POWERS_OFF:u8=1;
pub const POWERS_UTILITY:u8=2;
impl Default for Settings{fn default()->Self{Self{custom_mode:None,map:"Tutorial".into(),difficulty:1,mode:0,division:4,closed:[false;4],powers:POWERS_ON,knowledge:KNOWLEDGE_ALL,challenge:None}}}
impl Settings{
    pub fn valid(&self)->bool{
        self.custom_mode.as_ref().is_none_or(|id|!id.is_empty()&&id.len()<=96&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)))&&
        !self.map.is_empty()&&self.map.len()<=80&&self.map.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')&&
        self.difficulty<3&&self.mode<[3,4,7][self.difficulty.min(2) as usize]&&self.division<7&&!self.closed[0]&&self.powers<3&&self.knowledge<2&&self.challenge.as_ref().is_none_or(Challenge::valid)
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Player{pub slot:u8,pub name:String,pub ready:bool,pub connected:bool,#[serde(default)]pub profile:PlayerProfile,
    /// Host takeover: the player's network address (so another can become the host and the rest
    /// find it) and a hash of their rejoin key (so a new host can check it without knowing it).
    #[serde(default)]pub endpoint:String,#[serde(default)]pub key_hash:String}
/// What the lobby shows of a player (CoopPlayerPanel): the hero picked, the profile avatar and
/// banner, the rank. Sent by each player whenever it changes.
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq)]
pub struct PlayerProfile{pub hero:String,pub avatar:String,pub banner:String,pub level:u32,
    /// The best co-op medal (PlayerInfo.medalIndex: 0 Easy, 1 Medium, 2 Hard, 3 Impoppable, 4 CHIMPS
    /// red, 5 CHIMPS black) and how many (medalCount), as the lobby's player panel shows.
    #[serde(default)]pub medal:u8,#[serde(default)]pub medals:u32,
    /// The Trophy Store items they have on (CosmeticHelper.ApplyCoopPlayerCosmeticsToTowerModel:
    /// their towers wear their own props and pets for everyone).
    #[serde(default)]pub trophies:Vec<String>,
    /// Their Monkey Knowledge (ProfileModel.acquiredKnowledge, sent as PlayerInfo.requestedMods by
    /// PlayerInfoExtensions.CreatePlayerInfo @0x181473750; none when knowledgeDisabled): a co-op
    /// match runs with every player's together (UI.<LoadGameEnumerator>d__7 adds each player's
    /// requestedMods to the match's activeMods), for everyone's towers.
    #[serde(default)]pub knowledge:Vec<String>}
impl PlayerProfile{
    fn valid(&self)->bool{
        self.medal<6&&self.trophies.len()<=256&&self.knowledge.len()<=512&&[&self.hero,&self.avatar,&self.banner].into_iter().chain(&self.trophies).chain(&self.knowledge).all(|s|s.len()<=64&&s.chars().all(|c|c.is_ascii_alphanumeric()||c=='_'||c=='-'))
    }
}
/// The Monkey Knowledge a co-op match runs with: every player's, each item once, sorted (the same
/// on every client).
pub fn match_knowledge(room:&Room)->Vec<String>{
    let set:std::collections::BTreeSet<&String>=room.players.iter().flat_map(|p|p.profile.knowledge.iter()).collect();
    set.into_iter().cloned().collect()
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Room{pub revision:u64,pub settings:Settings,pub players:Vec<Player>,#[serde(default)]pub mods:Vec<ModPackage>}
impl Room{
    fn valid(&self)->bool{
        if mods::validate(&self.mods).is_err(){return false;}
        if self.settings.custom_mode.as_ref().is_some_and(|id|!mods::mode_ids(&self.mods).contains(id)){return false;}
        if !self.settings.valid()||self.players.is_empty()||self.players.len()>MAX_PLAYERS{return false;}
        let mut seen=[false;MAX_PLAYERS];
        for p in &self.players{
            if p.slot as usize>=MAX_PLAYERS||seen[p.slot as usize]||p.name.chars().count()>32||p.name.chars().any(char::is_control)||!p.profile.valid(){return false;}
            if p.endpoint.len()>80||!p.endpoint.bytes().all(|b|b.is_ascii_alphanumeric())||!(p.key_hash.is_empty()||(p.key_hash.len()==64&&p.key_hash.bytes().all(|b|b.is_ascii_hexdigit()))){return false;}
            seen[p.slot as usize]=true;
        }
        seen[0]
    }
}

#[derive(Clone,Debug)]
pub enum Command{Profile(PlayerProfile),Settings(Settings),Mods(Vec<ModPackage>),
    /// Host: the room mods' art files, served on request. Guest: fetch these files from the host.
    Assets(AssetStore),Fetch(Vec<AssetFile>),
    Ready(bool),Leave,Start,Loaded([u8;32]),Input{sequence:u64,action:Action},Advance,Ack{frame:u64,digest:[u8;32]},
    /// Tests (coop-probe --drop): end the guest's connection as if the network failed, so it rejoins.
    DropConnection,
    /// This player's public profile (JSON, at most MAX_PUBLIC_PROFILE bytes): what the others see
    /// when they open it from the lobby (CoopLobbyScreen.PlayerInfoClicked -> PlayerStatsUI).
    PublicProfile(String)}
/// The largest public profile a player may share.
pub const MAX_PUBLIC_PROFILE:usize=24*1024;
#[derive(Clone,Debug)]
pub enum Event{
    Hosting{invite:String},
    /// The room's short code (rusttd6.com/join/<code>), once the room code service lists it.
    RoomCode(String),
    Joined{slot:u8},Room(Room),Error(String),Disconnected(String),
    Latency(u32),
    Prepare(MatchStart),Running,Frame(Frame),
    /// A room mod art file arrived complete and matching its hash; then the bytes so far.
    Asset{digest:String,bytes:Vec<u8>},AssetProgress{done:u64,total:u64},
    /// The connection to the host dropped during the match: rejoin attempt `n` of RECONNECT_ATTEMPTS
    /// (the game's ConnectionSettings.reconnect: 20, a second apart); then Reconnected or Disconnected.
    Reconnecting(u32),Reconnected,
    /// The players away (their connection dropped; the match goes on, their towers still theirs)
    /// whenever that changes; a player who is no longer listed has rejoined.
    Away(Vec<u8>),
    /// Joined a room: what rejoining it later needs (saved while its match runs).
    Ticket(Ticket),
    /// Rejoined after closing the game: the last input the host has from this player (the game's
    /// next one is `sequence + 1`).
    Resumed{sequence:u64},
    /// This player hosts the running match now (true: the host left or crashed, a host takeover;
    /// it orders the frames from now on), or no longer (false: it lost everyone and joined the
    /// player who took the match over).
    Host(bool),
    /// The hosting player's slot (CoopInGamePlayerPanel.ShowHost), on joining and whenever it changes.
    HostSlot(u8),
    /// Player `slot`'s public profile (JSON; untrusted: read only the fields shown).
    PublicProfile{slot:u8,data:String},
}
/// ConnectionSettings.reconnect (the live server settings): attempts, a second apart.
pub const RECONNECT_ATTEMPTS:u32=20;
/// Frames per message while a rejoining player catches up.
pub(crate) const REJOIN_BATCH:usize=100;
/// The game's YouWereRemoved: the slot can't be rejoined (left, removed, or the match is over).
pub(crate) const YOU_WERE_REMOVED:&str="Your co-op position was closed in your last game, unable to rejoin.";

#[derive(Clone,Debug,Serialize,Deserialize)]
enum Wire{
    Hello{version:u32,token:String,identity:String,name:String},
    /// `key`: the secret a dropped player rejoins this slot with.
    Welcome{version:u32,slot:u8,room:Room,key:String},Room(Room),
    /// Back into a running match after a drop: the first frame not received, and the frames'
    /// acknowledgements sent (some may not have arrived). The host answers Welcome, Resume (the last
    /// input it has from this player: the rest are sent again) and the missed frames.
    Rejoin{version:u32,token:String,identity:String,slot:u8,key:String,next_frame:u64,acks:Vec<(u64,[u8;32])>,
        /// The last frames this player has: a new host may lack some the old one sent.
        #[serde(default)]ahead:Vec<Frame>,
        /// Sent by a host that lost every player, looking for one who took the match over.
        #[serde(default)]host:bool},
    Resume{sequence:u64},
    /// A guest leaving on purpose (not a dropped connection): the host doesn't hold their slot.
    Bye,
    /// Host: the players away (their connection dropped).
    Away(Vec<u8>),
    /// A batch of frames for a player catching up after a rejoin.
    Frames(Vec<Frame>),Settings(Settings),Ready(bool),Profile(PlayerProfile),
    /// A player's public profile: to the host (`slot` ignored), and from it to everyone.
    PublicProfile{slot:u8,data:String},
    Ping(u64),Pong(u64),Reject(String),
    Prepare(MatchStart),Loaded([u8;32]),Running,Input{sequence:u64,action:Action},Frame(Frame),Ack{frame:u64,digest:[u8;32]},
    AssetRequest{digest:String,offset:u64},AssetChunk{digest:String,offset:u64,data:String},
}
/// A saved way back into a running match: the room's invite, this player's slot and rejoin key.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Ticket{pub invite:String,pub slot:u8,pub key:String,
    /// This player's network identity (its endpoint's secret key, hex), so a restarted game comes
    /// back as the same endpoint: a host takes a rejoin only from the slot's own endpoint (TLS
    /// proves it), so a rejoin key another player saw is no use to them. Kept only on this device.
    #[serde(default)]pub secret:String,
    /// Every player's address in slot order: where the match is hosted after a host takeover.
    #[serde(default)]pub hosts:Vec<String>}
/// A rejoin key's hash, as players' `key_hash` (a new host checks keys against these).
pub(crate) fn key_hash(key:&str)->String{blake3::hash(key.as_bytes()).to_hex().to_string()}

#[derive(Clone,Debug)]
pub struct Invite{pub endpoint:iroh::EndpointId,token:String}
impl Invite{
    pub fn parse(text:&str)->Result<Self,String>{
        let text=text.trim().strip_prefix("rrbtd6://join/").unwrap_or(text.trim());
        if text.len()>160{return Err("Invalid invite code".into());}
        let mut parts=text.split('-');
        if parts.next()!=Some("RR1"){return Err("Paste an RR1 invite code from this client".into());}
        let endpoint=parts.next().ok_or("Invalid invite code")?.parse().map_err(|_|"Invalid invite address")?;
        let token=parts.next().ok_or("Invalid invite code")?;
        if token.len()!=32||!token.bytes().all(|b|b.is_ascii_hexdigit())||parts.next().is_some(){return Err("Invalid invite code".into());}
        Ok(Self{endpoint,token:token.to_ascii_lowercase()})
    }
    pub fn encode(&self)->String{format!("RR1-{}-{}",self.endpoint,self.token)}
}
fn name(text:&str)->String{
    let n:String=text.chars().filter(|c|!c.is_control()).take(32).collect();
    if n.trim().is_empty(){"Player".into()}else{n}
}

/// Pure room rules. Connections supply the sender slot; the payload cannot impersonate a host.
struct State{room:Room}
impl State{
    fn new(settings:Settings,host:&str)->Result<Self,String>{
        if !settings.valid(){return Err("Invalid room settings".into());}
        Ok(Self{room:Room{revision:1,settings,players:vec![Player{slot:0,name:name(host),ready:false,connected:true,profile:Default::default(),endpoint:String::new(),key_hash:String::new()}],mods:Vec::new()}})
    }
    #[cfg(test)]fn join(&mut self,player:&str)->Result<u8,String>{self.join_from(player,String::new(),String::new())}
    /// A player joins from `endpoint` with rejoin key hash `key_hash` (host takeover).
    fn join_from(&mut self,player:&str,endpoint:String,key_hash:String)->Result<u8,String>{
        let slot=(1..MAX_PLAYERS).find(|&s|!self.room.settings.closed[s]&&!self.room.players.iter().any(|p|p.slot as usize==s)).ok_or("Room is full")?;
        self.room.players.push(Player{slot:slot as u8,name:name(player),ready:false,connected:true,profile:Default::default(),endpoint,key_hash});
        self.room.revision+=1;Ok(slot as u8)
    }
    fn leave(&mut self,slot:u8){self.room.players.retain(|p|p.slot!=slot);self.room.revision+=1;}
    fn settings(&mut self,slot:u8,settings:Settings)->Result<(),String>{
        if slot!=0{return Err("Only the host can change the room".into());}
        if !settings.valid(){return Err("Invalid room settings".into());}
        if settings.custom_mode.as_ref().is_some_and(|id|!mods::mode_ids(&self.room.mods).contains(id)){return Err("Selected mode is not provided by the room mods".into());}
        if self.room.players.iter().any(|p|settings.closed[p.slot as usize]){return Err("A connected player's slot cannot be closed".into());}
        if self.room.settings!=settings{self.room.settings=settings;for p in &mut self.room.players{p.ready=false;}self.room.revision+=1;}
        Ok(())
    }
    fn mods(&mut self,slot:u8,mods:Vec<ModPackage>)->Result<(),String>{
        if slot!=0{return Err("Only the host can select room mods".into());}
        mods::validate(&mods)?;
        if self.room.mods!=mods{
            if self.room.settings.custom_mode.as_ref().is_some_and(|id|!mods::mode_ids(&mods).contains(id)){self.room.settings.custom_mode=None;self.room.settings.mode=0;}
            self.room.mods=mods;for p in &mut self.room.players{p.ready=false;}self.room.revision+=1;}
        Ok(())
    }
    fn profile(&mut self,slot:u8,profile:PlayerProfile)->Result<(),String>{
        if !profile.valid(){return Err("Invalid player profile".into());}
        let p=self.room.players.iter_mut().find(|p|p.slot==slot).ok_or("Player has left")?;
        if p.profile!=profile{p.profile=profile;self.room.revision+=1;}Ok(())
    }
    fn ready(&mut self,slot:u8,ready:bool)->Result<(),String>{
        let p=self.room.players.iter_mut().find(|p|p.slot==slot).ok_or("Player has left")?;
        if p.ready!=ready{p.ready=ready;self.room.revision+=1;}Ok(())
    }
}

#[cfg(test)] mod tests{
    use super::*;
    #[test]fn host_permissions_capacity_and_setting_changes_clear_ready(){
        let mut s=State::new(Settings::default(),"Host").unwrap();
        for i in 1..4{assert_eq!(s.join("Guest").unwrap(),i);}
        assert!(s.join("Extra").is_err());assert!(s.settings(1,Settings::default()).is_err());
        s.ready(1,true).unwrap();let mut settings=s.room.settings.clone();settings.difficulty=2;s.settings(0,settings).unwrap();
        assert!(s.room.players.iter().all(|p|!p.ready));
        s.leave(2);assert_eq!(s.join("Replacement").unwrap(),2);
    }
    #[test]fn a_match_runs_with_every_players_knowledge_once_and_bad_items_are_refused(){
        let mut s=State::new(Settings::default(),"Host").unwrap();s.join("Guest").unwrap();
        let mk=|k:&[&str]|PlayerProfile{knowledge:k.iter().map(|x|x.to_string()).collect(),..Default::default()};
        s.profile(0,mk(&["MoreCash","MasterDoubleCross"])).unwrap();s.profile(1,mk(&["MoreCash","QuickHands"])).unwrap();
        assert_eq!(match_knowledge(&s.room),vec!["MasterDoubleCross","MoreCash","QuickHands"]);
        assert!(s.profile(1,mk(&["bad id"])).is_err(),"spaces aren't item ids");
        assert!(s.profile(1,mk(&[&"x".repeat(65)])).is_err(),"too long");
        assert!(s.profile(1,PlayerProfile{knowledge:vec!["A".into();513],..Default::default()}).is_err(),"too many");
    }
    #[test]fn invalid_and_occupied_slot_settings_are_rejected(){
        let mut s=State::new(Settings::default(),"Host").unwrap();s.join("Guest").unwrap();
        let mut settings=s.room.settings.clone();settings.closed[1]=true;assert!(s.settings(0,settings).is_err());
        let mut settings=s.room.settings.clone();settings.map="../save".into();assert!(s.settings(0,settings).is_err());
        assert!(Invite::parse("123456").is_err());assert!(Invite::parse(&"x".repeat(1000)).is_err());
    }
    #[test]fn remote_rooms_require_unique_slots_and_a_host(){
        let mut s=State::new(Settings::default(),"Host").unwrap();
        s.join("Guest").unwrap();assert!(s.room.valid());
        let original=s.room.clone();
        s.room.players[1].slot=0;assert!(!s.room.valid());
        s.room=original.clone();s.room.players.remove(0);assert!(!s.room.valid());
        s.room=original.clone();s.room.players[1].slot=4;assert!(!s.room.valid());
        s.room=original;s.room.players[1].name="Hidden\nname".into();assert!(!s.room.valid());
    }
    #[test]fn closed_slots_are_skipped_and_invalid_ready_requests_do_not_mutate(){
        let mut settings=Settings::default();settings.closed[1]=true;
        let mut s=State::new(settings,"Host").unwrap();assert_eq!(s.join("Guest").unwrap(),2);
        let revision=s.room.revision;assert!(s.ready(3,true).is_err());assert_eq!(s.room.revision,revision);
        s.ready(2,true).unwrap();let revision=s.room.revision;
        s.settings(0,s.room.settings.clone()).unwrap();assert_eq!(s.room.revision,revision);
        assert!(s.room.players.iter().find(|p|p.slot==2).unwrap().ready);
    }
    #[test]
    fn room_mod_changes_are_host_only_and_reset_readiness(){
        let mut state=State::new(Settings::default(),"Host").unwrap();state.join("Guest").unwrap();
        state.ready(0,true).unwrap();state.ready(1,true).unwrap();
        let package=ModPackage::new(r#"{"api_version":1,"id":"example","version":"1"}"#.into()).unwrap();
        assert!(state.mods(1,vec![package.clone()]).is_err());
        state.mods(0,vec![package]).unwrap();assert!(state.room.players.iter().all(|p|!p.ready));assert!(state.room.valid());
    }

    #[test]
    fn custom_room_mode_requires_its_mod_and_removal_returns_to_standard(){
        let mut state=State::new(Settings::default(),"Host").unwrap();
        let mut settings=state.room.settings.clone();settings.custom_mode=Some("test-mode".into());
        assert!(state.settings(0,settings.clone()).is_err());
        let package=ModPackage::new(r#"{"api_version":1,"id":"test","version":"1","content":[{"op":"mode","id":"test-mode","base":"Medium"}]}"#.into()).unwrap();
        state.mods(0,vec![package]).unwrap();state.settings(0,settings).unwrap();assert!(state.room.valid());
        state.mods(0,vec![]).unwrap();assert!(state.room.settings.custom_mode.is_none());assert_eq!(state.room.settings.mode,0);
    }

}

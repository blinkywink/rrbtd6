//! Host-ordered input batches. The renderer must apply a batch before acknowledging it.
//! No render rate or wall clock enters the shared command order.
use super::*;
use std::collections::VecDeque;

pub const STEPS_PER_FRAME:u8=6;
pub const IN_FLIGHT:usize=16;
pub(crate) const INPUTS_PER_PLAYER:usize=32;

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub enum Action{
    Place{kind:String,at:[f32;2]},Upgrade{tower:u64,path:u8},Sell{tower:u64},
    Target{tower:u64,mode:u8},Point{tower:u64,at:[f32;2]},
    Ability{tower:u64,index:u16,at:Option<[f32;2]>,target:Option<u64>},StartRound,
    Pointer{at:[f32;2]},Collect{at:[f32;2]},
    Speed{value:u8},AutoStart{value:bool},Freeplay,
    Special{tower:u64},
    Donate{to:u8,amount:f64},RequestCash,
    /// A setting of one of the player's own towers (the selection menu's buttons).
    Tower{tower:u64,change:TowerChange},
    /// Collects every one of the player's own banks (Collect All).
    CollectBanks,
    /// Buys the map's removeable obstacle `index` (Map.SellRemoveable: the buyer pays).
    Removeable{index:u16},
    /// Buys the player's own tower's Paragon with `extra` cash invested (the confirmation popup).
    Paragon{tower:u64,extra:f64},
    /// Uses item `index` of the player's own Geraldo's shop, at `at` when it goes on the map.
    Item{index:u16,at:Option<[f32;2]>},
    /// Uses one of the player's own Powers at `at` (their profile pays it; the simulation only
    /// needs the Power's id).
    Power{id:String,at:[f32;2]},
    /// A room mod's widget button: event `event` of mod `owner`'s script, run for everyone.
    ModEvent{owner:String,event:String},
    /// A contextual tower-widget button click carrying the selected tower's ID.
    ModTowerEvent{owner:String,event:String,tower:u64},
    /// A player's map click fulfilling a mod's interactive `pick_map` request.
    ModPick{owner:String,tag:String,at:[f32;2]},
    /// A player's key and mouse events for mods' `on_key` / `on_mouse` since their last send
    /// (renderer `mod_input`): keys and buttons in order, then one move, then one wheel;
    /// `dropped` counts the events past the caps. `look`: the player's mod-camera look (yaw,
    /// pitch in degrees) when it changed since their last send (renderer `mod_camera`).
    /// `messages` (protocol 28): what the player's mod presentation modules `send` since their last
    /// send (renderer `mod_present`), for the sims' `on_message`; untrusted bytes.
    ModInput{events:Vec<InputEvent>,dropped:u16,#[serde(default)]look:Option<[f32;2]>,
        #[serde(default,skip_serializing_if="Vec::is_empty")]messages:Vec<ModMessage>},
    /// Sent by the host only, in the leaving player's own sequence: they left the match, their
    /// towers and cash go to the others (Simulation.RedistributeTowers).
    Leave,
    /// A Trophy Store emote (EmotesManager.EmoteClicked -> SendEmoteAction): shown at the sender's
    /// spot for everyone; the simulation ignores it.
    Emote{id:String},
    /// A Named Monkey's name (InGame.OnSetNamedMonkeyName -> UnityToSimulation.UpdateMonkeyName:
    /// the sender's PlayerInfo.namedMonkeyNames), sent when renamed and for each name at the start:
    /// their towers with that key show it for everyone. The simulation ignores it.
    MonkeyName{key:String,name:String},
    /// Removes player `slot`, disconnected (CoopInGamePlayerPanel.RunRemovePlayer, after "Are you
    /// sure you want to remove {0}?"): they leave the match, their towers and cash going to the
    /// others (the same frame carries their Leave). The simulation ignores this one.
    Remove{slot:u8},
    /// The Defeat screen's Continue (NetworkedUnityToSimulation.ContinueAction): the sender's
    /// profile has paid; the lost round is played again for everyone.
    Continue,
    /// The co-op Defeat screen's Retry, after "Restart?" (CoopDefeatScreen.OnRestartClicked ->
    /// RestartAction): the match starts again for everyone.
    Restart,
    /// A tap on map prop `index` of the map's clickable props that reached the simulation
    /// (Map.InteractableClicked with its name; the tapping and sequences are the sender's own UI).
    MapClick{index:u16},
    /// The popup's button of map machine `index` (MapGizmoToSimulation.OnButtonConfirm ->
    /// UnityToSimulation.OnInteractWithGizmo: queued, bought as the next step starts).
    Gizmo{index:u16},
    /// The SmallUpgradeable theme's button on `tower` (UnityToSimulation.PerformTsmThemeAction ->
    /// HasUpgradeableProjectiles.OnTsmThemeAction: the Dark Dungeons statue light's upgrade;
    /// queued, done as the next step starts).
    ThemeUpgrade{tower:u64},
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub enum TowerChange{
    CamoPriority(bool),Submerged(bool),Reverse,Hand{left:bool},
    /// The second target mode (TARGETS code, as in Target).
    LeftTarget(u8),
    DefaultPoint,Stance,CollectBank,
    /// Bank Deposits (Monkey Knowledge): the owner's cash into the bank.
    BankDeposit,
    /// Beast Handler: leashed pet `slot` moved to `at` (DeployInput, BeastHandlerLeash).
    MovePet{slot:u8,at:[f32;2]},
    /// Beast Handler: merge slot `slot`'s beast into tower `into` (BeastHandlerMergeInput).
    Merge{slot:u8,into:u64},
    /// Banana Farmer Pro: link Banana Farm `farm` (BananaFarmerRegrowBananas.ApplyCustomInputData).
    RegrowLink{farm:u64},
    /// Tech Bot Prime: TechBotTriggerToggle's ManualFire (true) / AutoFire.
    TechManual(bool),
}
/// A mod script's ID as the runtime names it (`<mod id>:<script name>`).
fn script_id(s:&str)->bool{!s.is_empty()&&s.len()<=160&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-:".contains(&b))}
fn event_name(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))}
impl Action{
    pub fn valid(&self)->bool{
        let point=|p:&[f32;2]|p.iter().all(|v|v.is_finite()&&v.abs()<=4096.0);
        match self{
            Self::Donate{to,amount}=>*to<MAX_PLAYERS as u8&&amount.is_finite()&&*amount>0.0,
            Self::Place{kind,at}=>!kind.is_empty()&&kind.len()<=96&&kind.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))&&point(at),
            Self::Upgrade{path,..}=>*path<3,Self::Target{mode,..}|Self::Tower{change:TowerChange::LeftTarget(mode),..}=>*mode<32,
            Self::Point{at,..}|Self::Pointer{at}|Self::Collect{at}=>point(at),
            Self::Tower{change:TowerChange::MovePet{slot,at},..}=>*slot<2&&point(at),
            Self::Tower{change:TowerChange::Merge{slot,..},..}=>*slot<8,
            Self::Ability{index,at,target,..}=>*index<256&&at.as_ref().is_none_or(point)&&!(at.is_some()&&target.is_some()),Self::Speed{value}=>matches!(value,1|3),Self::Removeable{index}|Self::MapClick{index}|Self::Gizmo{index}=>*index<1024,
            Self::Paragon{extra,..}=>extra.is_finite()&&*extra>=0.0&&*extra<1e9,
            Self::Item{index,at}=>*index<256&&at.as_ref().is_none_or(point),
            Self::Power{id,at}=>!id.is_empty()&&id.len()<=64&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))&&point(at),
            // (A widget's owner is its script's ID, `<mod id>:<script>`: the colon was refused
            // until VERSION 30, so no mod button or map pick reached a co-op match.)
            Self::ModEvent{owner,event}=>script_id(owner)&&event_name(event),
            Self::ModTowerEvent{owner,event,..}=>script_id(owner)&&event_name(event),
            Self::ModPick{owner,tag,at}=>script_id(owner)
                &&!tag.is_empty()&&tag.len()<=128&&tag.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-:".contains(&b))&&point(at),
            Self::ModInput{events,look,messages,..}=>InputEvent::batch_valid(events)&&look.is_none_or(|l|l[0].is_finite()&&l[0].abs()<=180.0&&l[1].is_finite()&&l[1].abs()<=90.0)
                &&ModMessage::batch_valid(messages),
            Self::Remove{slot}=>*slot<MAX_PLAYERS as u8,
            Self::Emote{id}=>!id.is_empty()&&id.len()<=64&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)),
            // (20 characters, MONKEY_NAME_MAX; a key is a tower id and a count.)
            Self::MonkeyName{key,name}=>!key.is_empty()&&key.len()<=64&&key.bytes().all(|b|b.is_ascii_alphanumeric()||b"._- ".contains(&b))
                &&!name.trim().is_empty()&&name.chars().count()<=20&&!name.chars().any(char::is_control),
            _=>true,
        }
    }
}
/// SPIKE (renderer `mod_present`, docs/dev/research/mod-presentation-layer.md): bytes a mod's
/// presentation module sent to its script `to` (`<mod id>:<name>`), base64 on the wire.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct ModMessage{pub to:String,#[serde(with="b64")]pub bytes:Vec<u8>}
impl ModMessage{
    /// Bytes per message and messages per batch (more are dropped where they are sent, and counted).
    pub const MAX_BYTES:usize=256;
    pub const MAX_BATCH:usize=16;
    pub fn batch_valid(messages:&[ModMessage])->bool{
        messages.len()<=Self::MAX_BATCH&&messages.iter().all(|m|m.bytes.len()<=Self::MAX_BYTES&&!m.to.is_empty()&&m.to.len()<=160
            &&m.to.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_:".contains(&b)))
    }
}
mod b64{
    use base64::Engine as _;
    pub fn serialize<S:serde::Serializer>(b:&[u8],s:S)->Result<S::Ok,S::Error>{s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(b))}
    pub fn deserialize<'de,D:serde::Deserializer<'de>>(d:D)->Result<Vec<u8>,D::Error>{
        let s=<String as serde::Deserialize>::deserialize(d)?;
        // (At most MAX_BYTES: a longer string is refused before decoding, a longer result after.)
        let too_long=||serde::de::Error::custom("mod message too long");
        if s.len()>super::ModMessage::MAX_BYTES.div_ceil(3)*4{return Err(too_long());}
        let b=base64::engine::general_purpose::STANDARD.decode(s.as_bytes()).map_err(serde::de::Error::custom)?;
        if b.len()>super::ModMessage::MAX_BYTES{return Err(too_long());}
        Ok(b)
    }
}
/// Where the pointer was: the map (world) position, the window (screen) position, and whether it
/// was over the map (else the world position is 0, 0).
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize,PartialEq)]
pub struct Spot{pub at:[f32;2],pub screen:[f32;2],pub over_map:bool}
/// One input event for mods (renderer `mod_input`: key codes, actions, buttons, modifier bits).
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub enum InputEvent{
    Key{code:u8,action:u8,mods:u8},
    Button{button:u8,action:u8,mods:u8,spot:Spot},
    /// `delta`: the pointer's movement since the batch's last move, logical pixels (raw while a
    /// mod holds the pointer lock).
    Move{spot:Spot,#[serde(default)]delta:[f32;2]},
    Wheel{x:f32,y:f32,mods:u8,spot:Spot},
}
impl InputEvent{
    /// Key and button events per batch; plus one move and one wheel.
    pub const MAX_KEYS:usize=16;
    pub const MAX_BUTTONS:usize=16;
    pub fn batch_valid(events:&[InputEvent])->bool{
        let count=|f:fn(&InputEvent)->bool|events.iter().filter(|e|f(e)).count();
        count(|e|matches!(e,Self::Key{..}))<=Self::MAX_KEYS&&count(|e|matches!(e,Self::Button{..}))<=Self::MAX_BUTTONS
            &&count(|e|matches!(e,Self::Move{..}))<=1&&count(|e|matches!(e,Self::Wheel{..}))<=1&&events.iter().all(Self::valid)
    }
    pub fn valid(&self)->bool{
        let spot=|s:&Spot|s.at.iter().all(|v|v.is_finite()&&v.abs()<=4096.0)&&s.screen.iter().all(|v|v.is_finite()&&(0.0..=16384.0).contains(v))
            &&(s.over_map||s.at==[0.0,0.0]);
        match self{
            Self::Key{code,action,mods}=>*code>0&&*action<3&&*mods<16,
            Self::Button{button,action,mods,spot:s}=>*button<3&&*action<2&&*mods<16&&spot(s),
            Self::Move{spot:s,delta}=>spot(s)&&delta.iter().all(|v|v.is_finite()&&v.abs()<=100000.0),
            Self::Wheel{x,y,mods,spot:s}=>[x,y].iter().all(|v|v.is_finite()&&v.abs()<=10000.0)&&*mods<16&&spot(s),
        }
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Input{pub slot:u8,pub sequence:u64,pub action:Action}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Frame{pub number:u64,pub actions:Vec<Input>}
impl Frame{
    pub(crate) fn valid(&self,room:&Room)->bool{
        self.actions.len()<=MAX_PLAYERS*INPUTS_PER_PLAYER&&self.actions.iter().all(|i|i.action.valid()&&room.players.iter().any(|p|p.slot==i.slot))
    }
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct MatchStart{pub room:Room,pub steps_per_frame:u8,pub seed:i32}

/// A player whose state digest for `frame` differed from the host's: the first such frame.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Desync{pub slot:u8,pub frame:u64}
/// Resyncs a player may have in one match before a desync takes them out of it: a desync that
/// comes back after rebuilding the game from the match's frames is not a passing one.
pub const MAX_RESYNCS:u8=2;

#[derive(Default)]
pub(crate) struct Flow{
    pub start:Option<MatchStart>,pub running:bool,
    loaded:[Option<[u8;32]>;MAX_PLAYERS],sequences:[u64;MAX_PLAYERS],
    pending:Vec<Input>,next:u64,receipts:VecDeque<(u64,[Option<[u8;32]>;MAX_PLAYERS])>,
    pub progress:u64,
    /// Players who left a running match.
    left:[bool;MAX_PLAYERS],
    /// Players whose connection dropped (the game's AWOL peers): still in the match, their towers
    /// still theirs, but frames don't wait for them until they rejoin and catch up.
    away:[bool;MAX_PLAYERS],
    /// The hosting player's slot (another after a host takeover).
    host:u8,
    /// Hosting from a takeover: the first frame ordered here (earlier ones aren't acknowledged
    /// again), and each player's last input in a frame.
    base:u64,framed:[u64;MAX_PLAYERS],
    /// Players whose digest for a frame differs from the host's (the host's simulation is the
    /// match's), with the first such frame: the host resyncs them (`resync`) or takes them out
    /// (`take_diverged`), rather than one player's bad acknowledgement ending everyone's match.
    diverged:Vec<Desync>,
    /// Resyncs each player has had this match (at most MAX_RESYNCS).
    resyncs:[u8;MAX_PLAYERS],
    /// A resynced player still rebuilding: the frame its game went out of sync at. Its
    /// acknowledgements of later frames are the old game's, sent before the Resync reached it, and
    /// are ignored until the rebuild's replay (which starts from the match's first frame) acknowledges
    /// one at or before it.
    rebuilding:[Option<u64>;MAX_PLAYERS],
    /// Each player's inputs that came ahead of their next sequence, or past the frame's per-player
    /// cap (by sequence): they go into frames in order as the gap fills or room frees up.
    held:[std::collections::BTreeMap<u64,Action>;MAX_PLAYERS],
}
/// The most inputs a player can have waiting beyond the next frame (held).
pub(crate) const HELD_INPUTS:usize=4*INPUTS_PER_PLAYER;
impl Flow{
    pub fn begin(&mut self,room:&Room)->Result<MatchStart,String>{
        if self.start.is_some(){return Err("Match has already started".into());}
        if !room.valid()||room.players.len()<2||room.players.iter().any(|p|!p.ready||!p.connected){return Err("At least two connected players must be ready".into());}
        let mut bytes=[0;4];getrandom::fill(&mut bytes).map_err(|_|"Could not generate a shared simulation seed")?;
        let seed=(u32::from_le_bytes(bytes)%2147483646) as i32+1;
        let start=MatchStart{room:room.clone(),steps_per_frame:STEPS_PER_FRAME,seed};
        self.start=Some(start.clone());self.next=1;Ok(start)
    }
    fn slots(&self)->Result<Vec<usize>,String>{
        Ok(self.start.as_ref().ok_or("Match has not started")?.room.players.iter().map(|p|p.slot as usize).filter(|&s|!self.left[s]).collect())
    }
    pub fn waiting(&self)->bool{self.start.is_some()&&(!self.running||!self.receipts.is_empty())}
    pub fn loaded(&mut self,slot:u8,digest:[u8;32])->Result<bool,String>{
        let slots=self.slots()?;
        if self.running||!slots.contains(&(slot as usize)){return Err("Invalid loading acknowledgement".into());}
        if self.loaded[slot as usize].is_some(){return Err("Duplicate loading acknowledgement".into());}
        if self.loaded.iter().flatten().any(|d|*d!=digest){return Err("Initial simulation states differ".into());}
        self.loaded[slot as usize]=Some(digest);
        self.progress+=1;
        self.running=slots.iter().all(|&s|self.loaded[s].is_some());Ok(self.running)
    }
    /// A player's input, by its sequence: they go into frames in sequence order whatever order
    /// they arrive in. One already had (sent twice) is ignored; one ahead of the next is held
    /// until the gap fills (Err past HELD_INPUTS).
    pub fn input(&mut self,slot:u8,sequence:u64,action:Action)->Result<(),String>{
        let slots=self.slots()?;
        if !self.running||!slots.contains(&(slot as usize))||!action.valid()||action==Action::Leave{return Err("Invalid match input".into());}
        let s=slot as usize;
        if sequence<=self.sequences[s]||self.held[s].contains_key(&sequence){return Ok(());}
        if sequence-self.sequences[s]>HELD_INPUTS as u64||self.held[s].len()>=HELD_INPUTS{return Err("Input sequence is out of order".into());}
        self.held[s].insert(sequence,action);
        self.release(slot)
    }
    /// Moves player `slot`'s held inputs that are next in sequence into the coming frame (up to
    /// its per-player cap).
    fn release(&mut self,slot:u8)->Result<(),String>{
        let s=slot as usize;
        while self.pending.iter().filter(|i|i.slot==slot).count()<INPUTS_PER_PLAYER{
            let sequence=self.sequences[s]+1;
            let Some(action)=self.held[s].remove(&sequence) else{break};
            // Only a disconnected player can be removed, by someone else. A Remove that can't
            // (they came back meanwhile) still goes in the frame, where the simulation ignores it:
            // dropping it would leave a gap in this player's sequence, stopping all their inputs.
            let removed=match action{Action::Remove{slot:t} if t!=slot&&self.is_away(t)&&!self.slots_left(t)=>Some(t),_=>None};
            self.sequences[s]=sequence;self.pending.push(Input{slot,sequence,action});
            if let Some(t)=removed{self.drop_player(t)?;}
        }
        Ok(())
    }
    pub fn advance(&mut self)->Result<Option<Frame>,String>{
        if !self.running{return Err("Players are still loading".into());}
        if self.receipts.len()>=IN_FLIGHT{return Ok(None);}
        let frame=Frame{number:self.next,actions:std::mem::take(&mut self.pending)};
        for i in &frame.actions{self.framed[i.slot as usize]=i.sequence;}
        self.next+=1;self.receipts.push_back((frame.number,[None;MAX_PLAYERS]));
        // Inputs past the last frame's cap go in the next one.
        for slot in 0..MAX_PLAYERS as u8{if !self.held[slot as usize].is_empty(){self.release(slot)?;}}
        Ok(Some(frame))
    }
    /// Player `slot` left a running match: the next frame tells everyone (Action::Leave, in
    /// their own sequence) and their acknowledgements are no longer awaited. The host can't leave
    /// this way, and a match still loading stops.
    pub fn drop_player(&mut self,slot:u8)->Result<(),String>{
        let slots=self.slots()?;
        if !self.running{return Err("A player disconnected while loading; match stopped".into());}
        if slot==self.host||!slots.contains(&(slot as usize)){return Err("Invalid player departure".into());}
        if slots.len()<=1{return Err("Every other player left".into());}
        self.pending.retain(|i|i.slot!=slot);
        // Their Leave follows the last input of theirs in a frame (the ones still waiting were
        // just dropped): every peer checks that a player's sequences have no gap.
        let i=slot as usize;self.held[i].clear();self.sequences[i]=self.framed[i]+1;
        self.pending.push(Input{slot,sequence:self.sequences[i],action:Action::Leave});
        self.left[i]=true;self.progress+=1;
        let slots=self.slots()?;
        while self.receipts.front().is_some_and(|(_,a)|slots.iter().all(|&s|a[s].is_some())){self.receipts.pop_front();}
        Ok(())
    }
    /// The last input sequence received from `slot` (a reconnecting player resends the rest).
    pub fn sequence(&self,slot:u8)->u64{self.sequences.get(slot as usize).copied().unwrap_or(0)}
    /// The players frames wait for: in the match and not away.
    fn awaited(&self)->Result<Vec<usize>,String>{Ok(self.slots()?.into_iter().filter(|&s|!self.away[s]).collect())}
    fn pop_acknowledged(&mut self)->Result<(),String>{
        let slots=self.awaited()?;
        while self.receipts.front().is_some_and(|(_,a)|slots.iter().all(|&s|a[s].is_some())){self.receipts.pop_front();}
        Ok(())
    }
    /// Player `slot`'s connection dropped (NetworkedUnityToSimulation.OnOtherPlayerLeft: an AWOL
    /// peer, not removed): the match goes on without waiting for them.
    pub fn set_away(&mut self,slot:u8)->Result<(),String>{
        let slots=self.slots()?;
        if !self.running||slot==self.host||!slots.contains(&(slot as usize)){return Err("Invalid player departure".into());}
        self.away[slot as usize]=true;self.progress+=1;self.pop_acknowledged()
    }
    /// Hosting a running match from its frames so far (host takeover: the host left or crashed):
    /// player `me` orders the frames from here, the others away until they rejoin and catch up.
    pub fn resume(start:MatchStart,history:&[Frame],me:u8)->Result<Self,String>{
        let mut f=Self{start:Some(start),running:true,host:me,..Default::default()};
        for (i,frame) in history.iter().enumerate(){
            if frame.number!=i as u64+1{return Err("Match frames are out of order".into());}
            for input in &frame.actions{
                let s=input.slot as usize;
                if s>=MAX_PLAYERS{return Err("Invalid match frame".into());}
                f.sequences[s]=input.sequence;f.framed[s]=input.sequence;
                if input.action==Action::Leave{f.left[s]=true;}
            }
        }
        f.next=history.len() as u64+1;f.base=f.next;
        let slots=f.slots()?;
        if !slots.contains(&(me as usize)){return Err("This player isn't in the match".into());}
        for s in slots{if s!=me as usize{f.away[s]=true;}}
        Ok(f)
    }
    /// A frame the last host sent that this one lacked (a rejoining player has it): it is this
    /// match's next frame, as if ordered here.
    pub fn adopt(&mut self,frame:&Frame)->Result<(),String>{
        if !self.running||frame.number!=self.next{return Err("Invalid match frame".into());}
        let mut framed=self.framed;
        for input in &frame.actions{
            let s=input.slot as usize;
            if s>=MAX_PLAYERS||input.sequence!=framed[s]+1{return Err("Invalid input sequence".into());}
            framed[s]=input.sequence;
        }
        for input in &frame.actions{
            let s=input.slot as usize;
            if input.sequence>self.sequences[s]{self.sequences[s]=input.sequence;}
            self.pending.retain(|i|!(i.slot==input.slot&&i.sequence==input.sequence));
            if input.action==Action::Leave{self.left[s]=true;}
        }
        self.framed=framed;self.next+=1;self.progress+=1;
        self.receipts.push_back((frame.number,[None;MAX_PLAYERS]));Ok(())
    }
    /// The next frame's number.
    pub fn next_frame(&self)->u64{self.next}
    /// Another player is still in the match (not left).
    pub fn others_in_match(&self)->bool{self.slots().is_ok_and(|s|s.iter().any(|&s|s!=self.host as usize))}
    /// Another player's acknowledgements are awaited (in the match and connected).
    pub fn others_awaited(&self)->bool{self.awaited().is_ok_and(|s|s.iter().any(|&s|s!=self.host as usize))}
    /// Player `slot`'s inputs not yet in a frame.
    pub fn pending_of(&self,slot:u8)->Vec<(u64,Action)>{self.pending.iter().filter(|i|i.slot==slot).map(|i|(i.sequence,i.action.clone())).collect()}
    pub fn is_away(&self,slot:u8)->bool{self.away.get(slot as usize).copied().unwrap_or(false)}
    /// Whether `slot` left the match (or was never in it): it can't be rejoined.
    pub fn slots_left(&self,slot:u8)->bool{self.slots().map_or(true,|s|!s.contains(&(slot as usize)))}
    pub fn ack(&mut self,slot:u8,frame:u64,digest:[u8;32])->Result<(),String>{
        let slots=self.slots()?;
        if !self.running||!slots.contains(&(slot as usize)){return Err("Invalid frame acknowledgement".into());}
        let i=slot as usize;
        // A rejoining player replays the frames it missed: those no longer awaited are skipped,
        // and its first one still awaited means it has caught up (FinishRejoining).
        if self.away[i]{
            // (Resynced: the old game's acknowledgements still on the way don't count.)
            if let Some(from)=self.rebuilding[i]{
                if frame>from{return Ok(());}
                self.rebuilding[i]=None;
            }
            match self.receipts.iter_mut().find(|(n,_)|*n==frame){
                Some((_,acks)) if acks[i].is_none()=>{
                    acks[i]=Some(digest);self.away[i]=false;self.progress+=1;
                    let acks=*acks;self.check_digests(frame,&acks);
                },
                // The latest frame issued, every one before it acknowledged by the rest: caught up too.
                None if frame.saturating_add(1)>=self.next=>{self.away[i]=false;self.progress+=1;},
                _=>{},
            }
            return self.pop_acknowledged();
        }
        // (Frames before a takeover were acknowledged to the last host.)
        if frame<self.base{return Ok(());}
        let (_,acks)=self.receipts.iter_mut().find(|(n,_)|*n==frame).ok_or("Unknown simulation frame")?;
        if acks[i].is_some(){return Err("Duplicate frame acknowledgement".into());}
        acks[i]=Some(digest);
        let acks=*acks;
        self.progress+=1;
        self.check_digests(frame,&acks);
        self.pop_acknowledged()
    }
    /// Once the host's own digest for frame `frame` is in, every other player's that differs marks
    /// them as diverged at that frame (in the order found, once each until taken).
    fn check_digests(&mut self,frame:u64,acks:&[Option<[u8;32]>;MAX_PLAYERS]){
        let Some(host)=acks[self.host as usize] else{return};
        for (s,d) in acks.iter().enumerate(){
            if d.is_some_and(|d|d!=host)&&!self.diverged.iter().any(|x|x.slot==s as u8){self.diverged.push(Desync{slot:s as u8,frame});}
        }
    }
    /// The players found diverged since the last call, each with the first frame whose digest
    /// differed from the host's.
    pub fn take_diverged(&mut self)->Vec<Desync>{std::mem::take(&mut self.diverged)}
    /// Resync a diverged player instead of taking them out (true), while they have resyncs left
    /// (MAX_RESYNCS a match). Their acknowledgements so far are forgotten and they count as away:
    /// frames don't wait for them while they rebuild their game from the match's frames, and the
    /// first frame still awaited that they acknowledge again brings them back, its digest checked.
    /// `frame`: the first frame that differed (Desync::frame).
    pub fn resync(&mut self,slot:u8,frame:u64)->Result<bool,String>{
        let slots=self.slots()?;
        let i=slot as usize;
        if !self.running||slot==self.host||!slots.contains(&i){return Err("Invalid resync".into());}
        if self.resyncs[i]>=MAX_RESYNCS{return Ok(false);}
        self.resyncs[i]+=1;self.rebuilding[i]=Some(frame);
        for (_,acks) in self.receipts.iter_mut(){acks[i]=None;}
        self.diverged.retain(|d|d.slot!=slot);
        self.away[i]=true;self.progress+=1;self.pop_acknowledged()?;
        Ok(true)
    }
    /// Player `slot` is rejoining with the acknowledgements it kept. One that was resynced may have
    /// dropped before the Resync reached it, so the rebuild may never have started: its acknowledgements
    /// count again (a stale digest is then found and resynced as before).
    pub fn rejoining(&mut self,slot:u8){if let Some(r)=self.rebuilding.get_mut(slot as usize){*r=None;}}
    /// Resyncs player `slot` has had this match.
    #[cfg(test)]
    pub fn resyncs(&self,slot:u8)->u8{self.resyncs.get(slot as usize).copied().unwrap_or(0)}
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn an_away_player_holds_nothing_up_and_counts_again_once_caught_up(){
        let mut f=running();
        for _ in 0..IN_FLIGHT{let fr=f.advance().unwrap().unwrap();f.ack(0,fr.number,[1;32]).unwrap();}
        assert!(f.advance().unwrap().is_none(),"waits for player 1");
        f.set_away(1).unwrap();
        // Player 1 away: frames go on with the host's acknowledgements alone.
        for _ in 0..3*IN_FLIGHT{let fr=f.advance().unwrap().expect("not held up");f.ack(0,fr.number,[1;32]).unwrap();}
        // Rejoining, it replays: old frames are skipped, the first awaited one brings it back.
        f.ack(1,1,[1;32]).unwrap();assert!(f.is_away(1));
        let fr=f.advance().unwrap().unwrap();
        f.ack(1,fr.number,[1;32]).unwrap();assert!(!f.is_away(1));
        assert!(f.ack(1,fr.number,[1;32]).is_err(),"back to strict acknowledgements");
        assert!(f.set_away(0).is_err(),"the host's leaving ends the room instead");
    }
    #[test]fn a_reconnecting_players_input_sequence_carries_on(){
        let mut f=running();
        f.input(1,1,Action::StartRound).unwrap();
        assert_eq!(f.sequence(1),1);
        // Sent twice (a resend after a reconnect): ignored, not an error, and not in a frame twice.
        f.input(1,1,Action::StartRound).unwrap();
        assert_eq!(f.advance().unwrap().unwrap().actions.len(),1);
    }
    #[test]fn monkey_names_are_short_and_printable(){
        let name=|key:&str,name:&str|Action::MonkeyName{key:key.into(),name:name.into()}.valid();
        assert!(name("DartMonkey1","Sir Pops A Lot"));
        assert!(!name("DartMonkey1",""));
        assert!(!name("DartMonkey1","   "));
        assert!(!name("DartMonkey1","This name is far too long"));
        assert!(!name("DartMonkey1","bad
name"));
        assert!(!name("","Pops"));
    }
    #[test]fn a_guest_leaving_a_running_match_is_announced_and_no_longer_awaited(){
        let mut f=running();let frame=f.advance().unwrap().unwrap();
        f.ack(0,frame.number,[1;32]).unwrap();
        assert!(f.input(1,1,Action::Leave).is_err(),"players can't send Leave");
        f.input(1,1,Action::StartRound).unwrap();
        f.drop_player(1).unwrap();
        assert!(!f.waiting(),"the frame only it hadn't acknowledged is settled");
        let next=f.advance().unwrap().unwrap();
        // Its input still waiting is dropped, so the Leave takes its sequence: no gap for the peers.
        assert_eq!(next.actions,vec![Input{slot:1,sequence:1,action:Action::Leave}]);
        assert!(f.ack(1,next.number,[2;32]).is_err());
        assert!(f.drop_player(0).is_err(),"the host's leaving ends the room instead");
    }
    #[test]fn invalid_donations_are_rejected_before_sequencing(){
        let mut f=running();
        for action in [Action::Donate{to:1,amount:f64::NAN},Action::Donate{to:1,amount:f64::INFINITY},Action::Donate{to:1,amount:-1.0},Action::Donate{to:4,amount:100.0}]{assert!(f.input(0,1,action).is_err());}
        f.input(0,1,Action::Donate{to:1,amount:100.0}).unwrap();assert_eq!(f.advance().unwrap().unwrap().actions.len(),1);
    }
    #[test]fn ability_target_shape_is_unambiguous(){
        assert!(Action::Ability{tower:1,index:0,at:Some([2.0,3.0]),target:None}.valid());
        assert!(Action::Ability{tower:1,index:0,at:None,target:Some(2)}.valid());
        assert!(!Action::Ability{tower:1,index:0,at:Some([2.0,3.0]),target:Some(2)}.valid());
    }
    /// Widget owners are script IDs, `<mod id>:<script>` (VERSION 30); event names stay plain.
    #[test]fn mod_actions_take_script_ids(){
        assert!(Action::ModEvent{owner:"versus-lanes:lanes".into(),event:"send_red".into()}.valid());
        assert!(Action::ModTowerEvent{owner:"m:s".into(),event:"go".into(),tower:1}.valid());
        assert!(Action::ModPick{owner:"m:s".into(),tag:"a:b".into(),at:[0.0,0.0]}.valid());
        assert!(!Action::ModEvent{owner:"m:s".into(),event:"a:b".into()}.valid());
        assert!(!Action::ModEvent{owner:"m s".into(),event:"go".into()}.valid());
    }
    #[test]fn another_player_takes_over_hosting_from_the_frames_it_has(){
        let mut f=running();
        f.input(1,1,Action::StartRound).unwrap();
        let mut history=Vec::new();
        for _ in 0..3{let fr=f.advance().unwrap().unwrap();f.ack(0,fr.number,[1;32]).unwrap();f.ack(1,fr.number,[1;32]).unwrap();history.push(fr);}
        f.input(0,1,Action::Sell{tower:2}).unwrap();f.input(1,2,Action::Speed{value:3}).unwrap();
        let lost=f.advance().unwrap().unwrap();
        // Slot 1 hosts from frame 3; the old host is away; its acks of old frames are fine.
        let mut g=Flow::resume(f.start.clone().unwrap(),&history,1).unwrap();
        assert!(g.is_away(0)&&!g.is_away(1));
        g.ack(1,3,[1;32]).unwrap();
        // Its input in flight is pending again; a rejoining player brings the frame it missed.
        g.input(1,2,Action::Speed{value:3}).unwrap();
        g.adopt(&lost).unwrap();
        assert_eq!(g.sequence(0),1);
        let next=g.advance().unwrap().unwrap();
        assert_eq!(next.number,5);assert!(next.actions.is_empty(),"its input went in the adopted frame");
        assert!(g.adopt(&lost).is_err());
        assert!(g.set_away(1).is_err(),"the new host can't be away");
        g.drop_player(0).unwrap();
        assert_eq!(g.advance().unwrap().unwrap().actions,vec![Input{slot:0,sequence:2,action:Action::Leave}]);
    }
    #[test]fn a_disconnected_player_can_be_removed_and_their_leave_goes_in_the_same_frame(){
        let mut f=running();
        // Only a disconnected player, not oneself: otherwise it removes no one (it still takes its
        // sequence, so the sender's later inputs aren't stuck behind it).
        f.input(0,1,Action::Remove{slot:1}).unwrap();
        f.set_away(1).unwrap();
        f.input(0,2,Action::Remove{slot:0}).unwrap();
        assert!(!f.slots_left(1)&&!f.slots_left(0));
        f.input(0,3,Action::Remove{slot:1}).unwrap();
        let frame=f.advance().unwrap().unwrap();
        assert_eq!(frame.actions,vec![Input{slot:0,sequence:1,action:Action::Remove{slot:1}},Input{slot:0,sequence:2,action:Action::Remove{slot:0}},
            Input{slot:0,sequence:3,action:Action::Remove{slot:1}},Input{slot:1,sequence:1,action:Action::Leave}]);
        assert!(f.slots_left(1),"they can't rejoin");
    }
    fn room()->Room{let mut s=State::new(Settings::default(),"Host").unwrap();s.join("Guest").unwrap();s.ready(0,true).unwrap();s.ready(1,true).unwrap();s.room}
    fn running()->Flow{let mut f=Flow::default();f.begin(&room()).unwrap();assert!(!f.loaded(0,[7;32]).unwrap());assert!(f.loaded(1,[7;32]).unwrap());f}
    #[test]fn loading_barrier_and_initial_digest(){let mut f=Flow::default();let mut r=room();r.players[1].ready=false;assert!(f.begin(&r).is_err());r.players[1].ready=true;f.begin(&r).unwrap();assert!(f.advance().is_err());f.loaded(0,[1;32]).unwrap();assert!(f.loaded(1,[2;32]).is_err());assert!(!f.running);assert!(f.loaded(1,[1;32]).unwrap());}
    #[test]fn host_assigns_slots_and_orders_inputs(){let mut f=running();f.input(1,1,Action::StartRound).unwrap();f.input(0,1,Action::Sell{tower:5}).unwrap();f.input(1,1,Action::StartRound).unwrap();assert!(f.input(3,1,Action::StartRound).is_err());let frame=f.advance().unwrap().unwrap();assert_eq!(frame.number,1);assert_eq!(frame.actions.iter().map(|i|i.slot).collect::<Vec<_>>(),vec![1,0]);assert!(frame.valid(&room()));}
    #[test]fn slow_peer_bounds_memory_and_duplicate_acks_are_refused(){let mut f=running();for _ in 0..IN_FLIGHT{assert!(f.advance().unwrap().is_some());}assert!(f.advance().unwrap().is_none());f.ack(0,1,[1;32]).unwrap();f.ack(1,1,[1;32]).unwrap();assert!(f.advance().unwrap().is_some());assert!(f.ack(1,1,[1;32]).is_err());assert!(f.take_diverged().is_empty());}
    #[test]fn a_guest_whose_digest_differs_from_the_hosts_is_marked_whoever_acks_first(){
        // Host first: the guest's different digest marks the guest.
        let mut f=running();f.advance().unwrap().unwrap();
        f.ack(0,1,[1;32]).unwrap();f.ack(1,1,[2;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:1}]);assert!(f.take_diverged().is_empty(),"once");
        // Guest first (a liar can't blame the host): marked once the host's digest is in.
        let mut f=running();f.advance().unwrap().unwrap();
        f.ack(1,1,[9;32]).unwrap();assert!(f.take_diverged().is_empty(),"undecided without the host's");
        f.ack(0,1,[1;32]).unwrap();assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:1}]);
        // Agreeing digests mark no one; acks for unknown frames are refused, not fatal.
        let mut f=running();f.advance().unwrap().unwrap();
        f.ack(1,1,[1;32]).unwrap();f.ack(0,1,[1;32]).unwrap();assert!(f.take_diverged().is_empty());
        assert!(f.ack(1,99,[1;32]).is_err());
    }
    /// A desync names the first frame that differed; the player resyncs (away while it rebuilds,
    /// its old acknowledgements forgotten) and is back once it acknowledges a frame still awaited
    /// with the host's digest. One that differs again is found again; after MAX_RESYNCS, no more.
    #[test]fn a_diverged_player_is_resynced_then_back_and_the_budget_is_kept(){
        let mut f=running();
        let mut frames=Vec::new();
        for _ in 0..3{let fr=f.advance().unwrap().unwrap();frames.push(fr.number);f.ack(0,fr.number,[1;32]).unwrap();}
        // The guest agrees on frame 1, parts from frame 2 on.
        f.ack(1,1,[1;32]).unwrap();f.ack(1,2,[2;32]).unwrap();f.ack(1,3,[3;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:2}],"the first differing frame, once");
        assert!(f.resync(1,2).unwrap());assert!(f.is_away(1));assert_eq!(f.resyncs(1),1);
        // Frames go on without it meanwhile.
        for _ in 0..2{let fr=f.advance().unwrap().expect("not held up");frames.push(fr.number);f.ack(0,fr.number,[1;32]).unwrap();}
        // Rebuilt, it replays from frame 1: frames no longer awaited are skipped, the first one
        // still awaited brings it back and is checked against the host's digest.
        for &n in &frames{f.ack(1,n,[1;32]).unwrap();}
        assert!(!f.is_away(1));assert!(f.take_diverged().is_empty());
        // A desync that comes back: found again at its frame; one resync left, then none.
        let fr=f.advance().unwrap().unwrap();f.ack(0,fr.number,[1;32]).unwrap();f.ack(1,fr.number,[5;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:fr.number}]);
        assert!(f.resync(1,fr.number).unwrap());
        assert!(!f.resync(1,fr.number).unwrap(),"after MAX_RESYNCS the player is taken out instead");
        assert!(f.resync(0,1).is_err(),"the host's game is the match's");
        assert!(f.resync(5,1).is_err());
    }
    /// Old bad acknowledgements don't count against a resynced player: acknowledgements still in
    /// flight when it resynced are forgotten, so the host's own late one marks no one.
    /// The guest's acknowledgements sent before its Resync arrived (later frames, from its game that
    /// was still out of sync) reach the host after it resynced the guest. They must not count as the
    /// rebuilt game's: that would bring the guest back with a stale digest, find it out of sync again
    /// and spend its next resync (or take it out) though the rebuild never ran.
    #[test]fn acknowledgements_sent_before_a_resync_dont_count_as_the_rebuilt_games(){
        let mut f=running();
        let mut frames=Vec::new();
        for _ in 0..4{let fr=f.advance().unwrap().unwrap();frames.push(fr.number);f.ack(0,fr.number,[1;32]).unwrap();}
        // The guest agrees on frame 1 and parts at frame 2; the host sees that and resyncs it.
        f.ack(1,frames[0],[1;32]).unwrap();f.ack(1,frames[1],[2;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:frames[1]}]);
        assert!(f.resync(1,frames[1]).unwrap());
        // Its acknowledgements for frames 3 and 4 were already on the way: stale, still out of sync.
        f.ack(1,frames[2],[3;32]).unwrap();f.ack(1,frames[3],[4;32]).unwrap();
        assert!(f.take_diverged().is_empty(),"a stale acknowledgement isn't the rebuilt game's");
        assert!(f.is_away(1),"still rebuilding: frames don't wait for it");
        // The rebuild replays from the first frame and agrees: back, with its resync budget intact.
        for &n in &frames{f.ack(1,n,[1;32]).unwrap();}
        assert!(!f.is_away(1)&&f.take_diverged().is_empty());
        assert_eq!(f.resyncs(1),1);
    }
    /// A resynced guest that drops and rejoins before its Resync arrived kept only its old game's
    /// acknowledgements: on rejoining they count again, so the old desync is found (and resynced)
    /// rather than the guest staying away for good.
    #[test]fn a_resynced_guest_rejoining_has_its_acknowledgements_counted_again(){
        let mut f=running();
        let mut frames=Vec::new();
        for _ in 0..3{frames.push(f.advance().unwrap().unwrap().number);}
        f.ack(0,frames[0],[1;32]).unwrap();f.ack(0,frames[1],[1;32]).unwrap();
        f.ack(1,frames[0],[2;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:frames[0]}]);
        assert!(f.resync(1,frames[0]).unwrap());
        f.rejoining(1);
        // Its kept acknowledgement of frame 3, still awaited: counted, and the host's own marks it.
        f.ack(1,frames[2],[2;32]).unwrap();assert!(!f.is_away(1));
        f.ack(0,frames[2],[1;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:frames[2]}]);
    }
    #[test]fn a_resync_forgets_the_acknowledgements_in_flight(){
        let mut f=running();
        let a=f.advance().unwrap().unwrap();let b=f.advance().unwrap().unwrap();
        f.ack(1,a.number,[2;32]).unwrap();f.ack(1,b.number,[2;32]).unwrap();f.ack(0,a.number,[1;32]).unwrap();
        assert_eq!(f.take_diverged(),vec![Desync{slot:1,frame:a.number}]);
        f.resync(1,a.number).unwrap();
        // The host's digest for b arrives after the resync: the old [2] for b was forgotten.
        f.ack(0,b.number,[1;32]).unwrap();
        assert!(f.take_diverged().is_empty());
        f.ack(1,a.number,[1;32]).unwrap();f.ack(1,b.number,[1;32]).unwrap();
        assert!(!f.is_away(1)&&f.take_diverged().is_empty());
    }
    /// A rejoining player's acknowledgement of frame u64::MAX (overflowed `frame+1`).
    #[test]fn huge_frame_numbers_from_a_peer_are_harmless(){
        let mut f=running();f.set_away(1).unwrap();
        let _=f.ack(1,u64::MAX,[1;32]);
        let _=f.ack(0,u64::MAX,[1;32]);
        assert!(f.input(1,u64::MAX,Action::StartRound).is_err());
    }
    #[test]fn invalid_coordinates_and_per_player_input_cap(){let mut f=running();assert!(f.input(1,1,Action::Pointer{at:[f32::NAN,0.0]}).is_err());for n in 1..=INPUTS_PER_PLAYER+1{f.input(1,n as u64,Action::StartRound).unwrap();}
        // Past the cap: in the next frame, not refused (a refusal would leave a gap in the sequence).
        assert_eq!(f.advance().unwrap().unwrap().actions.len(),INPUTS_PER_PLAYER);assert_eq!(f.advance().unwrap().unwrap().actions.len(),1);
        assert!(f.input(1,(INPUTS_PER_PLAYER+2+HELD_INPUTS) as u64,Action::StartRound).is_err(),"too far ahead");}
}

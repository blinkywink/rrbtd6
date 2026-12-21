//! UI-owned connection lifetime. No sockets, hashing or relay lookups on render frames.
use rrbtd6_coop::{Ticket,Client,Command,Event,Invite,Options,Room,Settings,Action,Frame,MatchStart,PlayerProfile};
use std::path::Path;

#[derive(Default)]
pub(super) struct Session{
    offer:RejoinOffer,
    client:Option<Client>,pub room:Option<Room>,pub slot:Option<u8>,pub invite:Option<String>,
    /// The room's short code (rusttd6.com/join/<code>), once listed.
    pub room_code:Option<String>,
    /// The lobby code box: when the code was last copied (its tick shows a second,
    /// CopyLobbyCodeAsync), and the eye toggle's hidden code (saved in settings.json, as the game's
    /// profile flag; read once).
    pub copied_at:Option<f64>,code_hidden:Option<bool>,
    pub status:String,pub error:bool,pub host:bool,pub revision:u64,pub latency:Option<u32>,
    /// This player is rejoining after a dropped connection.
    pub reconnecting:bool,
    /// Started this session via Rejoin Co-op (cold rejoin into an in-progress match).
    pub rejoining:bool,
    pub prepared:Option<MatchStart>,pub running:bool,pub frames:std::collections::VecDeque<Frame>,sequence:u64,
    start_requested:bool,test_readied:bool,
    mod_job:Option<std::sync::mpsc::Receiver<Result<(Vec<rrbtd6_coop::ModPackage>,rrbtd6_coop::AssetStore),String>>>,
    /// A guest's room mod art still downloading (bytes done, total).
    pub fetching:Option<(u64,u64)>,
    mod_next:Option<(std::path::PathBuf,Vec<String>)>,
    /// The data folder (where the hero and the local profile live) and what was last sent of
    /// this player's profile (PlayerProfile), checked once a second.
    root:Option<std::path::PathBuf>,profile_sent:Option<PlayerProfile>,profile_checked:f64,
    /// Custom profile pictures (rrbtd6_coop::pictures) already handed to the connection to serve,
    /// and when the missing ones were last asked for.
    pics_known:std::collections::HashSet<String>,pics_asked:f64,
    /// The room's public profiles by slot (opened from the lobby's player info), and this
    /// player's as last sent and when it was last made.
    pub public_profiles:std::collections::HashMap<u8,serde_json::Value>,
    /// The hosting player's slot (another after a host takeover).
    pub host_slot:u8,public_sent:Option<String>,public_checked:f64,
    /// Mods picked before creating the room (Create Match (Mods)), sent when it opens.
    pub queued_mods:Vec<String>,
    /// The Custom match's own mod setting values (Challenge::mod_settings): baked into the room's
    /// mods the host sends (room_packages_with), never saved as the player's own.
    pub match_mod_settings:std::collections::BTreeMap<String,std::collections::BTreeMap<String,f64>>,
    /// This room's rejoin ticket (saved to TICKET_FILE once its match runs), and the players away.
    ticket:Option<Ticket>,pub away:Vec<u8>,
    /// Out of sync with the host at this frame: the game is to be rebuilt as the match began
    /// before the next frame is played (taken by `take_resync`); and whether its replay is still
    /// catching up (for the status line).
    resync:Option<u64>,resyncing:bool,
}
/// The saved way back into the last co-op match (rrbtd6_coop::Ticket), in the data folder.
const TICKET_FILE:&str="coop-rejoin.json";
#[derive(Default)]
struct RejoinOffer{
    pending:Option<(Ticket,Client,std::sync::mpsc::Receiver<bool>)>,
    live:Option<(Ticket,std::time::Instant)>,
    next:Option<std::time::Instant>,
    social:bool,
}

impl Session{
    /// A ticket alone says nothing about the host. Check once on Home, on entering
    /// Social and periodically while an offer is visible. Leave offline tickets
    /// intact so a temporary relay outage doesn't cost someone their seat.
    pub fn can_rejoin(&mut self,root:&Path,social:bool)->bool{
        use std::time::{Duration,Instant};
        if self.active(){self.offer=Default::default();return false;}
        let now=Instant::now();
        let offer=&mut self.offer;
        if social&&!offer.social{offer.next=None;}
        offer.social=social;
        if offer.pending.as_ref().is_some_and(|(_,client,_)|client.is_closed()){
            let (ticket,_,result)=offer.pending.take().unwrap();
            offer.live=(result.try_recv()==Ok(true)&&Self::saved_ticket(root).as_ref()==Some(&ticket)).then_some((ticket,now));
            offer.next=Some(now+Duration::from_secs(if offer.live.is_some(){10}else{60}));
        }
        if offer.live.as_ref().is_some_and(|(_,at)|now.duration_since(*at)>=Duration::from_secs(16)){
            offer.live=None;
        }
        if offer.pending.is_none()&&offer.next.is_none_or(|at|now>=at){
            offer.next=Some(now+Duration::from_secs(60));
            let Some(ticket)=Self::saved_ticket(root) else{offer.live=None;return false};
            if offer.live.as_ref().is_some_and(|(old,_)|old!=&ticket){offer.live=None;}
            if let Ok((worker,result))=Client::check_rejoin(Self::options(root),ticket.clone()){
                offer.pending=Some((ticket,worker,result));
            }
        }
        offer.live.is_some()
    }
    pub fn clear_offer(&mut self){self.offer=Default::default();}

    fn options(root:&Path)->Options{
        let mut options=Options::new(crate::local_profile::get(root).name,"rrbtd6-private-coop-1");
        options.build=Self::build(root);
        // What the simulation loads (hashed canonically on the worker: rrbtd6_coop::identity).
        for name in ["game.json","powers.json","bosses.json","boss_minions.json","anim_curves.json","coop_areas.json"]{options.identity_files.push(root.join("game").join(name));}
        options.force_relay=std::env::var_os("RRBTD6_COOP_RELAY_ONLY").is_some();options
    }
    /// This copy's versions: RustTD6's, its release build (version.json beside the install, when
    /// it is this version's), the BTD6 version its data was read from, and the system.
    fn build(root:&Path)->rrbtd6_coop::Build{
        let json=|path:std::path::PathBuf|std::fs::read(path).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
        let app=env!("RRBTD6_VERSION").to_owned();
        let release=json(root.parent().unwrap_or(root).join("version.json"));
        let commit=if release["version"].as_str()==Some(app.as_str()){release["commit"].as_str().unwrap_or_default().to_owned()}else{String::new()};
        // The hosted data pack's BTD6 version when setup applied one (tools/data_pack.py): its data,
        // not the player's own BTD6 build, is what the simulation runs, so two players on different
        // BTD6 builds with the same pack can play together.
        let hosted=json(root.join("hosted_data_applied.json"));
        let btd6=hosted["btd6"].as_str().filter(|v|!v.is_empty()).map(str::to_owned)
            .unwrap_or_else(||json(root.join("game_version.json"))["version"].as_str().unwrap_or_default().to_owned());
        rrbtd6_coop::Build{app,commit,btd6,platform:format!("{}-{}",std::env::consts::OS,std::env::consts::ARCH)}
    }
    pub fn active(&self)->bool{self.client.is_some()}
    pub fn code_hidden(&self)->bool{self.code_hidden.unwrap_or(false)}
    /// The eye toggle (CoopLobbyScreen.OnToggleYourLobbyCodeVisibility): hide or show the code.
    pub fn toggle_code_hidden(&mut self,root:&Path){
        let hidden=!self.code_hidden_saved(root);self.code_hidden=Some(hidden);
        let path=root.join("settings.json");
        let mut v:serde_json::Value=std::fs::read(&path).ok().and_then(|b|serde_json::from_slice(&b).ok()).filter(serde_json::Value::is_object).unwrap_or_else(||serde_json::json!({}));
        v["coop_code_hidden"]=serde_json::Value::Bool(hidden);
        // (In one step, as every other settings save: a write cut short keeps the old file.)
        let _=crate::settings_recovery::write(&path,&v);
    }
    fn code_hidden_saved(&mut self,root:&Path)->bool{
        *self.code_hidden.get_or_insert_with(||std::fs::read(root.join("settings.json")).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v|v["coop_code_hidden"].as_bool()).unwrap_or(false))
    }
    /// Reads the saved eye toggle once.
    pub fn load_code_hidden(&mut self,root:&Path){let _=self.code_hidden_saved(root);}
    /// The saved rejoin ticket of the last co-op match this player was in, if any.
    pub fn saved_ticket(root:&Path)->Option<Ticket>{
        // (A damaged ticket is moved aside by load_json: no rejoin is offered, the game goes on.)
        crate::save_file::load_json(&root.join(TICKET_FILE))
    }
    /// That match is over for this player (left on purpose, ended, or can't be rejoined).
    pub fn forget_ticket(root:&Path){let _=std::fs::remove_file(root.join(TICKET_FILE));}
    /// Back into the saved match (Rejoin Co-op): it replays from its start, then goes on live.
    pub fn rejoin(&mut self,root:&Path)->bool{
        let Some(ticket)=Self::saved_ticket(root) else{return false};
        if !self.offer.live.as_ref().is_some_and(|(live,_)|live==&ticket){return false;}
        self.leave();self.root=Some(root.to_owned());self.invite=Some(ticket.invite.clone());
        self.rejoining=true;
        self.status="Rejoining...".into();self.error=false;
        match Client::rejoin(Self::options(root),ticket){
            Ok(client)=>{self.client=Some(client);self.revision+=1;true},
            Err(e)=>{self.status=e;self.error=true;Self::forget_ticket(root);false},
        }
    }
    pub fn host_or_update(&mut self,root:&Path,settings:Settings){
        if self.active()&&self.host{self.send(Command::Settings(settings));return;}
        let mut queued=std::mem::take(&mut self.queued_mods);
        // (Local playtesting: RRBTD6_COOP_MODS=a,b puts these installed mods in the new room.)
        if queued.is_empty()&& let Ok(ids)=std::env::var("RRBTD6_COOP_MODS"){queued=ids.split(',').filter(|s|!s.is_empty()).map(str::to_owned).collect();}
        self.leave();self.root=Some(root.to_owned());self.host=true;self.status="Opening private room...".into();self.error=false;
        self.client=Some(Client::host(Self::options(root),settings));self.revision+=1;
        if !queued.is_empty(){self.select_mods(root,queued);}
        // SPIKE debug: RRBTD6_COOP_TEST_MODS=a,b: the playtest host's room mods, from the mods
        // folder with their files (RRBTD6_COOP_TEST_MANIFEST sends none, so no Wasm module).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()&&std::env::var_os("RRBTD6_COOP_PLAYTEST").is_some()
            && let Ok(ids)=std::env::var("RRBTD6_COOP_TEST_MODS"){self.select_mods(root,ids.split(',').map(str::to_owned).collect());}
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()&&std::env::var_os("RRBTD6_COOP_PLAYTEST").is_some()
            && let Some(path)=std::env::var_os("RRBTD6_COOP_TEST_MANIFEST"){
                let (tx,rx)=std::sync::mpsc::sync_channel(1);self.mod_job=Some(rx);let root=root.to_owned();
                std::thread::spawn(move||{let result=(||{
                    let bytes=std::fs::read(path).map_err(|e|e.to_string())?;
                    let manifest=crate::modding::Manifest::parse(&bytes)?;
                    let package=rrbtd6_coop::ModPackage::new(serde_json::to_string(&manifest).map_err(|e|e.to_string())?)?;
                    let source=std::fs::read_to_string(root.join("game/game.json")).map_err(|e|e.to_string())?;
                    crate::modding::room_json(&source,std::slice::from_ref(&package))?;Ok((vec![package],rrbtd6_coop::AssetStore::new()))
                })();let _=tx.send(result);});
            }

    }
    /// Joins a room by its invite, short code or link.
    pub fn join(&mut self,root:&Path,code:&str)->bool{
        if let Some(short)=rrbtd6_coop::codes::normalize(code){
            self.leave();self.root=Some(root.to_owned());self.room_code=Some(short.clone());self.status="Connecting to private room...".into();self.error=false;
            self.client=Some(Client::join_code(Self::options(root),short));self.revision+=1;return true;
        }
        let invite=match Invite::parse(code){Ok(i)=>i,Err(_)=>{self.status="That isn't a room code. Enter the 8-character code, or paste the host's invite.".into();self.error=true;return false;}};
        self.leave();self.root=Some(root.to_owned());self.invite=Some(invite.encode());self.status="Connecting to private room...".into();self.error=false;
        self.client=Some(Client::join(Self::options(root),invite));self.revision+=1;true
    }
    /// Out of the match without leaving it (a room link joined mid-match): as closing the game, it
    /// can be rejoined from the Co-op screen.
    pub fn suspend(&mut self){
        if let Some(client)=self.client.take(){client.suspend();}
        self.running=false;self.leave();
    }
    pub fn leave(&mut self){
        self.clear_offer();
        // Leaving a running match on purpose ends it for this player (ConfirmQuitCoopMessage: no
        // rejoining it after); a host's match goes on with another player hosting.
        if self.running&& let Some(root)=&self.root{Self::forget_ticket(root);}
        self.ticket=None;self.away.clear();self.public_profiles.clear();self.public_sent=None;self.public_checked=0.0;
        self.client=None;self.room=None;self.slot=None;self.invite=None;self.room_code=None;self.host=false;
        self.error=false;self.status.clear();self.latency=None;self.revision+=1;
        self.prepared=None;self.running=false;self.frames.clear();self.sequence=0;self.rejoining=false;
        self.start_requested=false;self.test_readied=false;self.mod_job=None;self.mod_next=None;
        self.profile_sent=None;self.fetching=None;self.pics_known.clear();self.pics_asked=0.0;
    }
    /// Hands the connection these cached pictures to serve (once each).
    fn share_pictures(&mut self,root:&Path,digests:&[&String]){
        let mut files=rrbtd6_coop::AssetStore::new();
        for d in digests.iter().filter(|d|!d.is_empty()&&!self.pics_known.contains(**d)){
            if let Some(bytes)=rrbtd6_coop::pictures::cache_get(root,d){files.insert((*d).clone(),std::sync::Arc::new(bytes));}
        }
        if files.is_empty(){return;}
        self.pics_known.extend(files.keys().cloned());self.send(Command::Pictures(files));
    }
    /// The other players' custom pictures: the cached ones are loaded (and offered to the room, the host
    /// serving them on to the guests), the missing ones asked for every few seconds until they arrive.
    fn sync_pictures(&mut self,now:f64){
        let (Some(root),Some(room)) = (self.root.clone(),self.room.clone()) else{return};
        if now-self.pics_asked<2.0{return;}
        self.pics_asked=now;
        let listed:Vec<(u8,String)>=room.players.iter().flat_map(|p|[&p.profile.avatar_pic,&p.profile.banner_pic].into_iter().filter(|d|!d.is_empty()).map(|d|(p.slot,d.clone()))).collect();
        let mut wanted=Vec::new();
        for (slot,digest) in &listed{
            if rrbtd6_coop::pictures::cache_path(&root,digest).is_some(){crate::custom_picture::register(&root,digest);self.share_pictures(&root,&[digest]);}
            else if Some(*slot)!=self.slot{wanted.push((*slot,digest.clone()));}
        }
        if !wanted.is_empty(){self.send(Command::FetchPictures(wanted));}
        let keep:Vec<String>=listed.into_iter().map(|(_,d)|d).collect();
        rrbtd6_coop::pictures::cache_prune(&root,&keep);
    }
    pub fn send(&mut self,command:Command){
        if let Some(client)=&self.client&& let Err(e)=client.send(command){self.status=e;self.error=true;self.revision+=1;}
    }
    pub fn select_mods(&mut self,root:&Path,ids:Vec<String>){
        if !self.host||!self.active(){return;}
        self.mod_next=Some((root.to_owned(),ids));self.status="Validating room mods...".into();self.error=false;self.revision+=1;
        self.start_mod_job();
    }
    fn start_mod_job(&mut self){
        if self.mod_job.is_some(){return;}
        if let Some((root,ids))=self.mod_next.take(){
            let (tx,rx)=std::sync::mpsc::sync_channel(1);self.mod_job=Some(rx);
            let per_match=self.match_mod_settings.clone();
            std::thread::spawn(move||{let _=tx.send(crate::modding::room_packages_with(&root,&ids,&crate::modding::match_overrides(&crate::modding::overrides(&root),&per_match)));});
        }
    }
    /// Guest: download the room mods' art this player doesn't have yet.
    pub fn fetch_mods(&mut self){
        let (Some(root),Some(room))=(self.root.clone(),self.room.clone()) else{return};
        match crate::coop_mods_popup::ModsPopup::download(&root,&room.mods){
            Ok(files) if !files.is_empty()=>{self.fetching=Some((0,files.iter().map(|f|f.size).sum()));self.send(Command::Fetch(files));},
            Ok(_)=>{},
            Err(e)=>{self.status=e;self.error=true;self.revision+=1;},
        }
    }
    pub fn ready(&mut self){
        if self.mod_job.is_some(){return;}
        // A guest plays only with every room mod file in place.
        if !self.host
            && let (Some(root),Some(room))=(&self.root,&self.room)
                && !crate::coop_mods_popup::ModsPopup::missing(root,&room.mods).is_empty(){
                    self.status="Download the room's mods first".into();self.error=true;self.revision+=1;return;
                }
        // Ready once, with someone to play with (the game's Ready button: inactive alone, and after
        // it's pressed); the match starts once everyone is (poll).
        if let (Some(slot),Some(room))=(self.slot,&self.room){
            let ready=room.players.iter().find(|p|p.slot==slot).is_some_and(|p|p.ready);
            if !ready&&room.players.len()>1{self.send(Command::Ready(true));}
        }
    }
    pub fn sequence(&self)->u64{self.sequence}
    pub fn input(&mut self,action:Action){
        if !self.running||self.error{return;}
        if let Some(client)=&self.client{
            let sequence=self.sequence+1;
            match client.send(Command::Input{sequence,action}){Ok(())=>self.sequence=sequence,Err(e)=>{self.status=e;self.error=true;self.revision+=1;}}
        }
    }
    /// The frame this player went out of sync at, once: the game is rebuilt before frames go on.
    pub fn take_resync(&mut self)->Option<u64>{self.resync.take()}
    pub fn poll(&mut self){
        if let Some(result)=self.mod_job.as_ref().and_then(|rx|match rx.try_recv(){Ok(v)=>Some(v),Err(std::sync::mpsc::TryRecvError::Disconnected)=>Some(Err("Mod validation worker stopped".into())),Err(_)=>None}) {
            self.mod_job=None;
            if self.mod_next.is_some(){self.start_mod_job();}
            else{match result{Ok((packages,store))=>{self.send(Command::Assets(store));self.send(Command::Mods(packages));},Err(error)=>{self.status=error;self.error=true;self.revision+=1;}}}
        }
        let events:Vec<_>=self.client.as_ref().map(|c|c.poll().collect()).unwrap_or_default();
        for event in events{
            match event{
                Event::Hosting{invite}=>{
                    if let Some(path)=std::env::var_os("RRBTD6_COOP_INVITE_OUT"){let _=std::fs::write(path,&invite);}
                    self.invite=Some(invite);
                },
                Event::RoomCode(code)=>{self.room_code=Some(code);},
                Event::Joined{slot}=>{self.slot=Some(slot);self.status="Connected".into();self.error=false;},
                Event::Room(room)=>{self.room=Some(room);self.status="Connected".into();self.error=false;},
                Event::Error(e)=>{self.status=e;if !self.running{self.error=true;}},
                Event::Disconnected(e)=>{
                    // The host says this slot is gone: nothing left to rejoin.
                    if e.contains("unable to rejoin")&& let Some(root)=&self.root{Self::forget_ticket(root);}
                    self.client=None;self.slot=None;self.room=None;self.invite=None;self.status=e;self.error=true;self.reconnecting=false;self.away.clear();
                },
                Event::Latency(ms)=>{self.latency=Some(ms);continue;},
                // A dropped connection mid-match: rejoining (the match waits), then back.
                Event::Reconnecting(n)=>{self.status=crate::lang::ours_fmt("Reconnecting... ({0})",&[&n]);self.error=false;self.reconnecting=true;},
                Event::Reconnected=>{self.status="Private co-op: individual wallets".into();self.error=false;self.reconnecting=false;},
                Event::Prepare(setup)=>{self.prepared=Some(setup);self.status="Loading private co-op...".into();},
                Event::Running=>{
                    self.running=true;self.status="Private co-op: individual wallets".into();
                    // From now this match can be rejoined after closing the game.
                    if let (Some(root),Some(ticket))=(&self.root,&self.ticket){
                        let _=crate::save_file::write_json(&root.join(TICKET_FILE),ticket);
                    }
                },
                Event::HostSlot(slot)=>{self.host_slot=slot;continue;},
                Event::PublicProfile{slot,data}=>{
                    if let Ok(v)=serde_json::from_str::<serde_json::Value>(&data)&& v.is_object(){self.public_profiles.insert(slot,v);}
                    continue;
                },
                Event::Ticket(t)=>{
                    // (Saved again while the match runs: another player may host it now.)
                    if self.running&& let Some(root)=&self.root{let _=crate::save_file::write_json(&root.join(TICKET_FILE),&t);}
                    self.ticket=Some(t);continue;
                },
                // The host left or crashed: this player hosts the match now (host takeover); or this
                // host lost everyone and joined the player who took over.
                Event::Host(hosting)=>{self.host=hosting;self.reconnecting=false;self.status="Private co-op: individual wallets".into();self.error=false;},
                // Rejoined: this player's inputs go on from the last one the host has.
                Event::Resumed{sequence}=>{self.sequence=sequence;continue;},
                Event::Away(slots)=>{self.away=slots;},
                Event::Frame(frame)=>{self.frames.push_back(frame);},
                // Every frame of the match so far, to replay on a game rebuilt as it began (the
                // frames queued are among them).
                Event::Resync{frame,history}=>{
                    self.frames=history.into();self.resync=Some(frame);self.resyncing=true;
                    self.status=format!("Out of sync with the host at frame {frame}: catching up");self.error=false;
                },
                Event::Asset{digest,bytes}=>{
                    if let (Some(root),Some(room))=(&self.root,&self.room)
                        && let Err(e)=crate::coop_mods_popup::ModsPopup::save(root,&room.mods,&digest,&bytes){self.status=e;self.error=true;}
                },
                // Another player's custom picture (or this one's, came back): kept by hash, then a sprite.
                Event::Picture{digest,bytes}=>{
                    if let Some(root)=&self.root
                        && rrbtd6_coop::pictures::cache_put(root,&bytes).is_ok(){crate::custom_picture::register(root,&digest);self.pics_known.insert(digest);}
                },
                Event::AssetProgress{done,total}=>{
                    self.fetching=(done<total).then_some((done,total));
                    self.status=if done<total{crate::lang::ours_fmt("Downloading mod files... {0}%",&[&(done.saturating_mul(100)/total.max(1))])}else{"Connected".into()};
                },
            }
            self.revision+=1;
        }
        if self.resyncing&&self.resync.is_none()&&self.frames.len()<=2*rrbtd6_coop::IN_FLIGHT{
            self.resyncing=false;self.status="Private co-op: individual wallets".into();self.revision+=1;
        }
        // This player's lobby profile: the hero picked (settings.json "hero"), the local profile's
        // avatar, banner and rank.
        let now=macroquad::time::get_time();
        if self.slot.is_some()&&self.room.is_some(){self.sync_pictures(now);}
        if self.slot.is_some()&&self.room.is_some()&&self.prepared.is_none()&&now-self.profile_checked>=1.0{
            self.profile_checked=now;
            if let Some(root)=self.root.clone(){
                let local=crate::local_profile::get(&root);
                let settings=std::fs::read(root.join("settings.json")).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
                let hero=settings["hero"].as_str().map(str::to_owned).unwrap_or_default();
                let adv=crate::advanced::Advanced::load(&settings);
                let (medal,medals)=crate::local_profile::coop_medal(&local);
                let profile=PlayerProfile{hero,avatar:local.avatar.clone(),banner:local.banner.clone(),level:crate::local_profile::rank_display(&local,crate::local_profile::ranks_or_empty()).0,medal,medals,
                    trophies:crate::trophy_cosmetics::tower_item_ids(&root),
                    // (PlayerInfo.requestedMods: the acquired knowledge, for the whole match.)
                    knowledge:local.knowledge.iter().cloned().collect(),
                    // (A custom avatar / banner in use: its hash, for the others to fetch.)
                    avatar_pic:own_picture(&local.avatar,&local.custom_avatar),banner_pic:own_picture(&local.banner,&local.custom_banner),
                    double_cash:adv.double_cash_enabled,fast_track:adv.fast_track_enabled};
                if self.profile_sent.as_ref()!=Some(&profile){
                    self.share_pictures(&root,&[&profile.avatar_pic,&profile.banner_pic]);
                    self.send(Command::Profile(profile.clone()));self.profile_sent=Some(profile);
                }
                // The public profile: on joining, then every ten seconds if it changed.
                if self.public_sent.is_none()||now-self.public_checked>=10.0{
                    self.public_checked=now;
                    let public=super::account_preview::public_profile(&crate::local_profile::preview(&root)).to_string();
                    if public.len()<=rrbtd6_coop::MAX_PUBLIC_PROFILE&&self.public_sent.as_ref()!=Some(&public){
                        self.send(Command::PublicProfile(public.clone()));self.public_sent=Some(public);
                    }
                }
            }
        }
        if self.client.as_ref().is_some_and(Client::is_closed){
            // Why it stopped (a host's refusal, a lost connection) was sent just before: read it
            // rather than a bare "Connection closed".
            let last:Vec<_>=self.client.as_ref().map(|c|c.poll().collect()).unwrap_or_default();
            for event in last{if let Event::Error(e)|Event::Disconnected(e)=event{self.status=e;self.error=true;}}
            self.client=None;self.room=None;self.slot=None;self.invite=None;
            if !self.error{self.status="Connection closed".into();self.error=true;}
            self.revision+=1;
        }
        if std::env::var_os("RRBTD6_COOP_PLAYTEST").is_some()&&self.mod_job.is_none()&&!self.error&&self.prepared.is_none()&&!self.running{
            let players=std::env::var("RRBTD6_COOP_TEST_PLAYERS").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(2).clamp(2,4);
            if self.room.as_ref().is_some_and(|r|r.players.len()==players)
                && !self.test_readied{self.ready();self.test_readied=true;}
        }
        // Everyone ready (two or more): the host starts the match (CoopLobbyScreen.CountdownToGame).
        if self.host&&!self.start_requested&&self.prepared.is_none()&&!self.running&&!self.error
            &&self.room.as_ref().is_some_and(|r|r.players.len()>1&&r.players.iter().all(|p|p.ready)){
            self.send(Command::Start);self.start_requested=true;
        }
    }
}
/// The hash of a custom picture when `name` (the avatar or banner in use) is it, else none.
fn own_picture(name:&str,digest:&str)->String{
    if !digest.is_empty()&&rrbtd6_coop::pictures::sprite_name(digest)==name{digest.to_owned()}else{String::new()}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn the_rejoin_ticket_is_saved_in_one_step_and_a_damaged_one_offers_no_rejoin(){
        use crate::save_file::tests::{folder,DAMAGE};
        let root=folder("ticket");
        let ticket=Ticket{invite:"invite".into(),slot:2,key:"key".into(),secret:String::new(),hosts:vec!["a".into(),"b".into()]};
        crate::save_file::write_json(&root.join(TICKET_FILE),&ticket).unwrap();
        assert_eq!(Session::saved_ticket(&root),Some(ticket));
        for damage in DAMAGE{
            std::fs::write(root.join(TICKET_FILE),damage).unwrap();
            assert_eq!(Session::saved_ticket(&root),None);
            assert_eq!(Session::saved_ticket(&root),None,"asked again: still nothing, no panic");
        }
        Session::forget_ticket(&root);
        assert_eq!(Session::saved_ticket(&root),None);
        std::fs::remove_dir_all(root).unwrap();
    }
}

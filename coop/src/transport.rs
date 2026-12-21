use super::*;
use iroh::{Endpoint,endpoint::{Connection,RecvStream,SendStream,presets}};
use std::{collections::{HashMap,VecDeque},path::PathBuf,sync::{Arc,atomic::{AtomicBool,AtomicU8,Ordering},mpsc::{self,Receiver,SyncSender}},time::{Duration,Instant}};
use tokio::{io::{AsyncRead,AsyncReadExt,AsyncWrite,AsyncWriteExt},sync::{mpsc as channel,oneshot}};

#[derive(Clone)]
pub struct Options{
    pub name:String,pub identity:String,pub force_relay:bool,
    /// List a hosted room with the room code service for a short code (codes.rs).
    pub room_codes:bool,
    /// The simulation's data files (JSON), hashed canonically into the identity with `build`
    /// (identity.rs) on the worker, never on a render frame. A missing file counts as missing.
    pub identity_files:Vec<PathBuf>,
    /// This copy's versions: in the identity, and sent so a host can say what differs.
    pub build:crate::Build,
    /// Tests: the co-op protocol version this client speaks (another than VERSION plays an older
    /// or newer build).
    #[cfg(test)]pub(crate) protocol:u32,
}
impl Options{pub fn new(name:impl Into<String>,identity:impl Into<String>)->Self{Self{name:name.into(),identity:identity.into(),force_relay:false,room_codes:true,identity_files:Vec::new(),build:Default::default(),#[cfg(test)]protocol:VERSION}}
    /// The co-op protocol version this client speaks.
    fn protocol(&self)->u32{
        #[cfg(test)]{self.protocol}
        #[cfg(not(test))]{VERSION}
    }
}
/// The worker's stop signal (Client.stop): running, leaving (a Leave was sent: the worker gets
/// LEAVE_GRACE to say goodbye and finish on its own), or stop now.
const RUNNING:u8=0;const LEAVING:u8=1;const STOP:u8=2;
/// How long a leaving worker may take to tell the others before it is cut off: the host waits
/// 300 ms after its goodbyes so they go out before the connection closes.
const LEAVE_GRACE:Duration=Duration::from_millis(1500);
pub struct Client{tx:channel::Sender<Command>,rx:Receiver<Event>,stop:Arc<AtomicU8>,
    /// The worker is done, its last event (why it stopped) already sent.
    finished:Arc<AtomicBool>,
    /// Closed without leaving the match (suspend).
    quiet:bool,
    /// Suspended: the command channel is kept open here until the worker has stopped. A closed
    /// channel reads as leaving to the worker, which would tell the others this player left.
    parked:Arc<std::sync::Mutex<Option<channel::Sender<Command>>>>}
impl Client{
    pub fn host(options:Options,settings:Settings)->Self{Self::spawn(options,Role::Host(settings))}
    pub fn join(options:Options,invite:Invite)->Self{Self::spawn(options,Role::Join(invite))}
    /// Joins by a short room code (codes::normalize), looked up with the room code service.
    pub fn join_code(options:Options,code:String)->Self{Self::spawn(options,Role::Code(code))}
    /// Back into a running match after closing the game (a saved Ticket): the match replays
    /// from its start, then goes on live.
    pub fn rejoin(options:Options,ticket:Ticket)->Result<Self,String>{let invite=Invite::parse(&ticket.invite)?;Ok(Self::spawn(options,Role::Rejoin(invite,ticket)))}
    /// Read-only status check. Wait for is_closed before using the same endpoint to rejoin.
    pub fn check_rejoin(options:Options,ticket:Ticket)->Result<(Self,Receiver<bool>),String>{
        let invite=Invite::parse(&ticket.invite)?;
        let (tx,rx)=mpsc::sync_channel(1);
        Ok((Self::spawn(options,Role::Check(invite,ticket,tx)),rx))
    }
    fn spawn(options:Options,role:Role)->Self{
        let (tx,commands)=channel::channel(256);let (events,rx)=mpsc::sync_channel(65536);
        let stop=Arc::new(AtomicU8::new(RUNNING));let shutdown=stop.clone();let failed=events.clone();
        let finished=Arc::new(AtomicBool::new(false));let done=Finished(finished.clone());let spawn_failed=finished.clone();
        let parked=Arc::new(std::sync::Mutex::new(None));let held=parked.clone();
        if std::thread::Builder::new().name("private-coop".into()).spawn(move||{
            // (Set once the thread ends, even by a panic: after its last event.)
            let _done=done;let _held=held;
            let result=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
            match result{
                Ok(runtime)=>{if let Err(error)=runtime.block_on(run(options,role,commands,&events,shutdown)){emit(&events,Event::Error(error));}},
                Err(_)=>emit(&events,Event::Error("Could not start networking".into())),
            }
        }).is_err(){emit(&failed,Event::Error("Could not start the connection worker".into()));spawn_failed.store(true,Ordering::Release);}
        Self{tx,rx,stop,finished,quiet:false,parked}
    }
    pub fn send(&self,command:Command)->Result<(),String>{self.tx.try_send(command).map_err(|_|"Connection is busy or closed".into())}
    /// The connection worker has stopped. Its last events (why: a refusal, a lost connection)
    /// were sent before this turns true, so poll once more after it does to read them.
    pub fn is_closed(&self)->bool{self.finished.load(Ordering::Acquire)}
    /// Closes the connection without leaving the match: as closing the game, it can be rejoined.
    pub fn suspend(mut self){self.quiet=true;}
    pub fn poll(&self)->impl Iterator<Item=Event>+'_ {self.rx.try_iter()}
}
impl Drop for Client{fn drop(&mut self){
    if self.quiet&&let Ok(mut parked)=self.parked.lock(){*parked=Some(self.tx.clone());}
    // Leaving: the worker says goodbye first (the host tells its guests the room closed) and is
    // only cut off if that takes too long. Cutting it off at once could close the connection
    // before the goodbye went out, and the guests would read it as a lost connection.
    let leaving=!self.quiet&&self.tx.try_send(Command::Leave).is_ok();
    self.stop.store(if leaving{LEAVING}else{STOP},Ordering::Release);
}}
fn emit(events:&SyncSender<Event>,event:Event){let _=events.try_send(event);}
/// Marks the worker finished when dropped (after its last event).
struct Finished(Arc<AtomicBool>);
impl Drop for Finished{fn drop(&mut self){self.0.store(true,Ordering::Release);}}
fn error(e:impl std::fmt::Display)->String{format!("{e}")}
/// The longest wait for the rest of a message once its length has arrived: a peer that sends
/// part of one and stops can't hold a reader forever (waiting for the next message's length has
/// no limit here: each loop has its own silence timeout).
pub(crate) const BODY_TIMEOUT:Duration=Duration::from_secs(10);
/// A message on the wire: its JSON's length (4 bytes, little-endian, 1 to MAX_FRAME), then the JSON.
pub(crate) fn encode(message:&Wire)->Result<Vec<u8>,String>{
    let body=serde_json::to_vec(message).map_err(error)?;
    if body.len()>MAX_FRAME{return Err("Network message too large".into());}
    let mut frame=Vec::with_capacity(body.len()+4);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());frame.extend_from_slice(&body);
    Ok(frame)
}
/// A message's JSON (after its length): an error for anything that isn't one, never a panic.
pub(crate) fn decode(body:&[u8])->Result<Wire,String>{
    if body.is_empty()||body.len()>MAX_FRAME{return Err("Invalid network frame length".into());}
    serde_json::from_slice(body).map_err(|_|"Invalid network message".into())
}
async fn read<R:AsyncRead+Unpin>(recv:&mut R)->Result<Wire,String>{
    let mut length=[0;4];recv.read_exact(&mut length).await.map_err(error)?;
    let length=u32::from_le_bytes(length) as usize;
    if length==0||length>MAX_FRAME{return Err("Invalid network frame length".into());}
    let mut body=vec![0;length];
    tokio::time::timeout(BODY_TIMEOUT,recv.read_exact(&mut body)).await.map_err(|_|"A network message stopped arriving partway".to_owned())?.map_err(error)?;
    decode(&body)
}
async fn write<W:AsyncWrite+Unpin>(send:&mut W,message:&Wire)->Result<(),String>{
    let frame=encode(message)?;
    tokio::time::timeout(Duration::from_secs(8),send.write_all(&frame)).await.map_err(|_|"Connection timed out".to_owned())?.map_err(error)
}
/// What a client does: host a room, join one (by invite or short code), or rejoin a match.
enum Role{Host(Settings),Join(Invite),Code(String),Rejoin(Invite,Ticket),Check(Invite,Ticket,SyncSender<bool>)}
async fn run(mut options:Options,role:Role,commands:channel::Receiver<Command>,events:&SyncSender<Event>,stop:Arc<AtomicU8>)->Result<(),String>{
    {
        let files:Vec<&std::path::Path>=options.identity_files.iter().map(PathBuf::as_path).collect();
        options.identity=crate::identity::identity(&options.identity,&options.build,&files)?;
    }
    #[cfg(not(test))]
    let mut builder=Endpoint::builder(presets::N0).alpns(vec![ALPN.to_vec()]);
    // Tests: no relay or lookup service, only this computer (tests::LOCAL has every test client's address).
    #[cfg(test)]
    let mut builder=Endpoint::builder(presets::Minimal).alpns(vec![ALPN.to_vec()]).relay_mode(iroh::RelayMode::Disabled).address_lookup(tests::LOCAL.clone());
    // Rejoining: the same network identity as before (Ticket::secret).
    if let Role::Rejoin(_,ticket)|Role::Check(_,ticket,_)=&role&&let Some(bytes)=decode_secret(&ticket.secret){builder=builder.secret_key(iroh::SecretKey::from_bytes(&bytes));}
    if options.force_relay{builder=builder.clear_ip_transports();}
    let endpoint=builder.bind().await.map_err(|_|"Could not open the peer connection".to_owned())?;
    #[cfg(test)]
    tests::LOCAL.add_endpoint_info(endpoint.addr());
    // (A rejoin check has no one to say goodbye to: it stops at once.)
    let grace=!matches!(role,Role::Check(..));
    let work=async{
        #[cfg(not(test))]
        tokio::time::timeout(Duration::from_secs(25),endpoint.online()).await.map_err(|_|"Relay service could not be reached. Check your internet connection.".to_owned())?;
        let mut next=match role{
            Role::Check(invite,ticket,tx)=>{
                let request=Wire::CheckRejoin{version:options.protocol(),token:invite.token.clone(),identity:options.identity.clone(),slot:ticket.slot,key:ticket.key.clone()};
                let mut checks=tokio::task::JoinSet::new();
                for host in possible_hosts(&endpoint,&invite,Some(&ticket)){
                    let (ep,msg)=(endpoint.clone(),request.clone());
                    checks.spawn(async move{
                        // A successor may still be waiting for the previous host to time out.
                        for attempt in 0..2 {
                            match open(&ep,&host,&msg,5).await {
                                Ok((_,_,_,reply))=>return matches!(reply,Wire::RejoinAvailable(true)),
                                Err(_) if attempt==0=>tokio::time::sleep(TAKEOVER_AFTER).await,
                                Err(_)=>break,
                            }
                        }
                        false
                    });
                }
                while let Some(result)=checks.join_next().await{
                    if matches!(result,Ok(true)){let _=tx.try_send(true);break;}
                }
                return Ok(());
            }
            Role::Host(settings)=>host(&endpoint,&options,settings,commands,events).await?,
            Role::Join(invite)=>guest(&endpoint,&options,invite,None,commands,events).await?,
            Role::Code(code)=>{let invite=Invite::parse(&codes::lookup(&code).await?)?;guest(&endpoint,&options,invite,None,commands,events).await?},
            Role::Rejoin(invite,ticket)=>guest(&endpoint,&options,invite,Some(ticket),commands,events).await?,
        };
        // Hosting and joining hand over to each other: a host takeover, and a host that lost every
        // player joining the one who took over.
        loop{
            next=match next{
                Next::Done=>return Ok(()),
                Next::Host(hosting,commands)=>serve(&endpoint,&options,*hosting,commands,events).await?,
                Next::Guest(run)=>guest_loop(&endpoint,&options,*run,events).await?,
            };
        }
    };
    let cancelled=async{
        while stop.load(Ordering::Acquire)==RUNNING{tokio::time::sleep(Duration::from_millis(50)).await;}
        if grace&&stop.load(Ordering::Acquire)==LEAVING{
            let end=tokio::time::Instant::now()+LEAVE_GRACE;
            while stop.load(Ordering::Acquire)==LEAVING&&tokio::time::Instant::now()<end{tokio::time::sleep(Duration::from_millis(50)).await;}
        }
    };
    let result=tokio::select!{result=work=>result,_=cancelled=>Ok(())};
    let _=tokio::time::timeout(Duration::from_secs(2),endpoint.close()).await;
    result
}

/// What a client goes on to do.
enum Next{Done,Host(Box<Hosting>,channel::Receiver<Command>),Guest(Box<GuestRun>)}
/// A guest connected to a running room's host.
struct GuestRun{invite:Invite,st:GuestState,conn:Connection,send:SendStream,recv:RecvStream,commands:channel::Receiver<Command>}

enum Inbound{
    Check{version:u32,token:String,identity:String,slot:u8,key:String,peer:String,reply:oneshot::Sender<bool>},
    Join{hello:Wire,peer:String,tx:channel::Sender<Wire>,reply:oneshot::Sender<Result<(u8,u64,Room,String),String>>},
    Message(u8,u64,Wire),Left(u8,u64),
}
/// A connected guest. `cursor`: catching up after a rejoin, the next history frame to send (live
/// frames reach it once it has them all).
struct Peer{slot:u8,generation:u64,tx:channel::Sender<Wire>,cursor:Option<u64>,
    /// When it was last heard from (a dropped connection isn't seen to close for a while).
    heard:Instant}
fn match_event(events:&SyncSender<Event>,message:&Wire)->Result<(),String>{
    let event=match message{Wire::Prepare(start)=>Event::Prepare(start.clone()),Wire::Running=>Event::Running,Wire::Frame(frame)=>Event::Frame(frame.clone()),_=>return Ok(())};
    events.try_send(event).map_err(|_|"Simulation consumer stopped reading; match closed".into())
}
/// Sends to every live player; those whose outgoing queue is full (their connection stalled) go
/// in `stalled` (slot, generation), for the host loop to treat as gone rather than ending the room.
fn send_peers(peers:&[Peer],message:&Wire,stalled:&mut Vec<(u8,u64)>){
    for peer in peers.iter().filter(|p|p.cursor.is_none()){if peer.tx.try_send(message.clone()).is_err(){stalled.push((peer.slot,peer.generation));}}
}
fn publish_match(peers:&[Peer],events:&SyncSender<Event>,message:Wire,stalled:&mut Vec<(u8,u64)>)->Result<(),String>{
    send_peers(peers,&message,stalled);match_event(events,&message)
}
fn game_message(flow:&mut match_flow::Flow,slot:u8,message:Wire)->Result<Option<Wire>,String>{
    match message{
        Wire::Loaded(digest)=>Ok(flow.loaded(slot,digest)?.then_some(Wire::Running)),
        Wire::Input{sequence,action}=>{flow.input(slot,sequence,action)?;Ok(None)},
        Wire::Ack{frame,digest}=>{flow.ack(slot,frame,digest)?;Ok(None)},
        _=>Err("Invalid match request".into()),
    }
}
/// What a guest taken out after a desync is told (its resyncs used up).
pub(crate) fn desync_message(frame:u64)->String{
    format!("Your game went out of sync with the match at frame {frame} and couldn't be brought back in sync.")
}
/// A fresh random secret (hex), for invites and rejoin keys.
fn secret()->Result<String,String>{
    let mut bytes=[0;16];getrandom::fill(&mut bytes).map_err(|_|"Secure invite generation failed")?;
    Ok(bytes.iter().map(|b|format!("{b:02x}")).collect())
}
/// This endpoint's secret key as hex, for a ticket.
fn endpoint_secret(endpoint:&Endpoint)->String{endpoint.secret_key().to_bytes().iter().map(|b|format!("{b:02x}")).collect()}
pub(crate) fn decode_secret(hex:&str)->Option<[u8;32]>{
    if hex.len()!=64||!hex.bytes().all(|b|b.is_ascii_hexdigit()){return None;}
    let mut out=[0u8;32];
    for (i,b) in out.iter_mut().enumerate(){*b=u8::from_str_radix(hex.get(i*2..i*2+2)?,16).ok()?;}
    Some(out)
}
fn same_token(a:&str,b:&str)->bool{a.len()==b.len()&&a.as_bytes().iter().zip(b.as_bytes()).fold(0u8,|n,(a,b)|n|(a^b))==0}

/// A match being hosted: the room, its invite token, this player's slot and rejoin key, and the
/// match's order with every frame of it.
struct Hosting{state:State,token:String,key:String,me:u8,flow:match_flow::Flow,history:Vec<Frame>,
    /// The room's short code being listed (taken down when the match starts or the room closes).
    listing:Option<tokio::task::JoinHandle<Option<codes::Listing>>>,
    /// After a host takeover: frames wait until these players are back, or the time is up.
    hold:Option<(Instant,Vec<u8>)>,
    /// Hosting without any player connected since then (lost them all, or just took over): frames
    /// wait a while and it looks for a player who took the match over (`ALONE_HOLD`).
    lost:Option<Instant>}
/// The players' addresses by slot (a ticket's hosts).
fn addresses(room:&Room)->Vec<String>{
    (0..MAX_PLAYERS as u8).map(|s|room.players.iter().find(|p|p.slot==s).map_or(String::new(),|p|p.endpoint.clone())).collect()
}
/// A rejoining player's frames don't match this host's: the match went on without them.
const MOVED_ON:&str="The match went on without you. Rejoin it from the Co-op screen.";

async fn host(endpoint:&Endpoint,options:&Options,settings:Settings,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<Next,String>{
    let mut state=State::new(settings,&options.name)?;
    let key=secret()?;
    if let Some(p)=state.room.players.first_mut(){p.endpoint=endpoint.id().to_string();p.key_hash=key_hash(&key);}
    let token=secret()?;
    let invite=Invite{endpoint:endpoint.id(),token:token.clone()};
    emit(events,Event::Hosting{invite:invite.encode()});emit(events,Event::Joined{slot:0});emit(events,Event::Room(state.room.clone()));
    // A short code for it (no code without the service: the long one still works).
    let listing=options.room_codes.then(||{
        let (events,invite)=(events.clone(),invite.encode());
        tokio::spawn(async move{let listing=codes::list(&invite).await.ok()?;emit(&events,Event::RoomCode(listing.code.clone()));Some(listing)})
    });
    Ok(Next::Host(Box::new(Hosting{state,token,key,me:0,flow:Default::default(),history:Vec::new(),listing,hold:None,lost:None}),commands))
}

fn can_resume(flow:&match_flow::Flow,me:u8,slot:u8,key:&str,peer:&str)->bool{
    flow.running&&slot!=me&&!flow.slots_left(slot)
        &&flow.start.as_ref().and_then(|s|s.room.players.iter().find(|p|p.slot==slot))
            .is_some_and(|p|!p.key_hash.is_empty()&&same_token(&p.key_hash,&key_hash(key))&&!p.endpoint.is_empty()&&p.endpoint==peer)
}

/// The host's loop: the room until the match starts, then the match's frames.
async fn serve(endpoint:&Endpoint,options:&Options,hosting:Hosting,mut commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<Next,String>{
    let Hosting{mut state,token,key:own_key,me,mut flow,mut history,mut listing,mut hold,mut lost}=hosting;
    emit(events,Event::HostSlot(me));
    // This host's own game gets a frame once another player has it (an acknowledgement, a rejoin
    // past it), so it never plays a frame the others may never see: a host whose network goes
    // can join whoever took over without anything to undo. Alone, frames are its own at once.
    let mut published=history.len();
    macro_rules! flush{($upto:expr)=>{{
        let upto:u64=$upto;
        while published<history.len()&&history[published].number<=upto{match_event(events,&Wire::Frame(history[published].clone()))?;published+=1;}
    }}}
    // Lost every player: looking for one who took the match over (and the test hook's outage).
    let mut was_connected=false;let mut probe:Option<tokio::task::JoinHandle<Result<Option<Found>,String>>>=None;
    let mut probed_at:Option<Instant>=None;let mut deaf_until:Option<Instant>=None;
    let (incoming,mut inbox)=channel::channel(128);let mut tasks=tokio::task::JoinSet::new();
    let mut peers=Vec::<Peer>::new();let mut generation=0;
    let handshaking=Arc::new(std::sync::atomic::AtomicUsize::new(0));
    // Guests whose frame digest differs from this host's (Flow::take_diverged), at the first frame
    // that differed: resynced (Wire::Resync: they rebuild their game from the match's frames, away
    // meanwhile) while they have resyncs left; then out of the match as a Remove would take them
    // (their Leave in the next frame), told why; the match goes on for the rest. A two-player
    // match then ends (no one else is left), as before.
    macro_rules! settle_diverged{()=>{{
        for d in flow.take_diverged(){
            let s=d.slot;
            let peer=peers.iter().find(|p|p.slot==s);
            if peer.is_some()&&flow.resync(s,d.frame)?{
                if let Some(p)=peer{let _=p.tx.try_send(Wire::Resync{frame:d.frame});}
                continue;
            }
            if let Some(p)=peer{let _=p.tx.try_send(Wire::Reject(desync_message(d.frame)));}
            flow.drop_player(s)?;peers.retain(|p|p.slot!=s);
        }
    }}}
    let mut store=AssetStore::new();
    // Custom profile pictures (pictures.rs): the ones this host holds, and one fetch per guest.
    let mut pics=AssetStore::new();let mut pic_fetch:HashMap<u8,pictures::Fetch>=HashMap::new();
    let mut watchdog=tokio::time::interval(Duration::from_secs(1));let mut waiting_since=None;
    // Rejoining (every frame of the match is kept: a player back after closing the game replays
    // them all; rejoin keys are checked against the room's hashes): players leaving on purpose,
    // and who was last announced away.
    // Each player's public profile, for everyone in the room (and anyone joining later).
    let mut public:HashMap<u8,String>=HashMap::new();
    let mut leaving:Vec<u8>=Vec::new();let mut announced_away:Vec<u8>=Vec::new();
    let mut pump=tokio::time::interval(Duration::from_millis(20));
    // Players whose outgoing queue was full (send_peers), and advance ticks deferred while IN_FLIGHT is full.
    let mut stalled:Vec<(u8,u64)>=Vec::new();
    let mut pending_advances:u8=0;
    // A reason the room can't go on: every player is told it before the room closes (otherwise a
    // guest only sees the connection go).
    macro_rules! fail{($e:expr)=>{{
        let e:String=$e;
        if !peers.is_empty(){for p in &peers{let _=p.tx.try_send(Wire::Reject(e.clone()));}tokio::time::sleep(Duration::from_millis(300)).await;}
        return Err(e);
    }}}
    loop{
        let before=state.room.revision;
        let progress=flow.progress;
        tokio::select!{
            command=commands.recv()=>match command{
                Some(Command::Assets(assets))=>{store=assets;},
                Some(Command::Fetch(_))=>{},
                Some(Command::Pictures(more))=>{for (d,b) in more{if pictures::valid_digest(&d)&&pictures::valid_bytes(&b){pics.insert(d,b);}}},
                Some(Command::FetchPictures(list))=>{
                    for (slot,digest) in list{
                        let listed=state.room.players.iter().any(|p|p.slot==slot&&(p.profile.avatar_pic==digest||p.profile.banner_pic==digest));
                        let Some(peer)=peers.iter().find(|p|p.slot==slot) else{continue};
                        if pics.contains_key(&digest)||!listed||slot==me{continue;}
                        let f=pic_fetch.entry(slot).or_default();if f.stale(){f.cancel();}
                        if f.start(&digest){let _=peer.tx.try_send(Wire::AssetRequest{digest,offset:0});}
                    }
                },
                // Test hook: this host's network goes for a few seconds (every connection drops,
                // none are let in).
                Some(Command::DropConnection)=>{
                    if flow.running{
                        for p in std::mem::take(&mut peers){if !flow.is_away(p.slot){flow.set_away(p.slot)?;}}
                        tasks.abort_all();deaf_until=Some(Instant::now()+Duration::from_secs(6));
                    }
                },
                Some(Command::Mods(mods))=>{if flow.start.is_some(){emit(events,Event::Error("Match mods are locked".into()));}else if let Err(e)=state.mods(me,mods){emit(events,Event::Error(e));}},
                Some(Command::Settings(settings))=>{if flow.start.is_some(){emit(events,Event::Error("Match settings are locked".into()));}else if let Err(e)=state.settings(me,settings){emit(events,Event::Error(e));}},
                Some(Command::Ready(ready))=>{if flow.start.is_none(){state.ready(me,ready)?;}},
                Some(Command::Profile(profile))=>{if flow.start.is_none(){let _=state.profile(me,profile);}},
                Some(Command::PublicProfile(data))=>{
                    if data.len()<=MAX_PUBLIC_PROFILE&&public.get(&me)!=Some(&data){
                        for peer in &peers{let _=peer.tx.try_send(Wire::PublicProfile{slot:me,data:data.clone()});}
                        public.insert(me,data);
                    }
                },
                Some(Command::Start)=>{match flow.begin(&state.room){
                    Ok(start)=>{
                        // What rejoining this match needs, with everyone's address (a host takeover).
                        emit(events,Event::Ticket(Ticket{invite:Invite{endpoint:endpoint.id(),token:token.clone()}.encode(),slot:me,key:own_key.clone(),hosts:addresses(&start.room),secret:endpoint_secret(endpoint)}));
                        // No one joins a match under way: its short code goes.
                        unlist(&mut listing,false).await;
                        publish_match(&peers,events,Wire::Prepare(start),&mut stalled)?
                    },
                    Err(e)=>emit(events,Event::Error(e)),
                }},
                // (Held just after a takeover, for the others to come back first, and for a while after
                // losing every player.)
                Some(Command::Advance)=>{if hold.is_none()&&!holding(&lost){match flow.advance()?{Some(frame)=>{send_peers(&peers,&Wire::Frame(frame.clone()),&mut stalled);history.push(frame);},None if flow.running=>{pending_advances=pending_advances.saturating_add(1).min(2);},_=>{}}}},
                Some(Command::Loaded(digest))=>{if let Some(w)=game_message(&mut flow,me,Wire::Loaded(digest))?{publish_match(&peers,events,w,&mut stalled)?;}},
                Some(Command::Input{sequence,action})=>{if let Err(e)=flow.input(me,sequence,action){emit(events,Event::Error(e));}},
                Some(Command::Ack{frame,digest})=>{game_message(&mut flow,me,Wire::Ack{frame,digest})?;settle_diverged!();},
                Some(Command::Leave)|None=>{
                    // Leaving a running match on purpose: the others carry it on (one of them hosts).
                    // Leaving the room before then closes it: the guests are told (not just disconnected).
                    if !peers.is_empty(){for peer in &peers{let _=peer.tx.try_send(Wire::Bye);}tokio::time::sleep(Duration::from_millis(300)).await;}
                    break
                },
            },
            incoming_connection=endpoint.accept()=>{
                let Some(connection)=incoming_connection else{break};
                // Bound unauthenticated handshake work as well as the room's player count.
                // At most UNAUTHENTICATED connections still handshaking (so a few stalled ones can't
                // keep players from joining or rejoining), and a bound on all of them.
                if handshaking.load(Ordering::Relaxed)>=UNAUTHENTICATED||tasks.len()>=16||deaf_until.is_some_and(|t|Instant::now()<t){drop(connection);continue;}
                let (incoming,ours)=(incoming.clone(),options.protocol());
                let guard=Handshaking::new(handshaking.clone());
                tasks.spawn(async move{
                    if let Ok(Ok(conn))=tokio::time::timeout(Duration::from_secs(8),connection).await{
                        serve_peer(conn,incoming,guard,ours).await;
                    }
                });
            },
            message=inbox.recv()=>match message{
                Some(Inbound::Check{version,token:provided,identity,slot,key,peer,reply})=>{
                    // No Welcome, player registration, replay or change to the away timer.
                    let live=version==options.protocol()&&same_token(&token,&provided)&&identity==options.identity
                        &&can_resume(&flow,me,slot,&key,&peer);
                    let _=reply.send(live);
                },
                Some(Inbound::Join{hello,peer,tx,reply})=>{
                    let result=match hello{
                        Wire::Hello{version,token:provided,identity,name,build}=>{
                            if let Some(why)=join_refusal(options.protocol(),version,same_token(&token,&provided),identity==options.identity,&options.build,build.as_ref()){
                                // The host is told too (in the room only: an error blocks a running match's inputs).
                                if version!=options.protocol()&&flow.start.is_none(){emit(events,Event::Error(version_notice(options.protocol(),version)));}
                                Err(why)
                            }
                            else if flow.start.is_some(){Err(IN_PROGRESS.into())}
                            else{
                                let key=secret()?;
                                state.join_from(&name,peer,key_hash(&key)).map(|slot|{
                                    generation+=1;
                                    // (After the welcome: the others' public profiles.)
                                    for (&s,data) in &public{let _=tx.try_send(Wire::PublicProfile{slot:s,data:data.clone()});}
                                    peers.push(Peer{slot,generation,tx,cursor:None,heard:Instant::now()});(slot,generation,state.room.clone(),key)
                                })
                            }
                        },
                        // A player dropped mid-match, back with their key: the frames they missed
                        // follow, after what this player's inputs the host has.
                        Wire::Rejoin{version,token:provided,identity,slot,key,next_frame,acks,ahead,host:probing,build}=>'rejoin:{
                            // Keys are checked against the room's hashes (a new host never knew them).
                            // ...and only from that slot's own endpoint (the connection's id, proven by
                            // TLS): a key another player has seen can't take the slot.
                            if let Some(why)=join_refusal(options.protocol(),version,same_token(&token,&provided),identity==options.identity,&options.build,build.as_ref()){break 'rejoin Err(why);}
                            if !can_resume(&flow,me,slot,&key,&peer){break 'rejoin Err(YOU_WERE_REMOVED.into());}
                            // Two hosts that both lost everyone: the lower slot's match goes on.
                            if probing&&lost.is_some()&&slot<me{break 'rejoin Err(YIELD.into());}
                            // Just after a takeover: frames the last host sent that this one lacks come
                            // first (only then: a player can't add frames to a match under way).
                            for frame in ahead{
                                if frame.number<flow.next_frame(){
                                    if (frame.number as usize).checked_sub(1).and_then(|i|history.get(i))!=Some(&frame){break 'rejoin Err(MOVED_ON.into());}
                                }else if hold.is_none()||!frame.valid(&state.room)||flow.adopt(&frame).is_err(){break 'rejoin Err(MOVED_ON.into());}
                                else{send_peers(&peers,&Wire::Frame(frame.clone()),&mut stalled);let n=frame.number;history.push(frame);flush!(n);}
                            }
                            // Its old connection may not have been seen to drop yet (a closed game
                            // doesn't say goodbye): the key wins, and that one is let go.
                            if !flow.is_away(slot){peers.retain(|p|p.slot!=slot);flow.set_away(slot)?;}
                            generation+=1;
                            let _=tx.try_send(Wire::Resume{sequence:flow.sequence(slot)});
                            // Back after closing the game: the match's start first (the frames follow).
                            if next_frame<=1&&let Some(start)=&flow.start{let _=tx.try_send(Wire::Prepare(start.clone()));let _=tx.try_send(Wire::Running);}
                            // (The frames it has are out there: this host's game may have them.)
                            flush!(acks.iter().map(|a|a.0).max().unwrap_or(0).max(next_frame.saturating_sub(1)));
                            // (A bad one is ignored, not the end of the room; a differing digest marks it.)
                            flow.rejoining(slot);
                            for (frame,digest) in acks{let _=flow.ack(slot,frame,digest);}
                            peers.push(Peer{slot,generation,tx,cursor:Some(next_frame.max(1)),heard:Instant::now()});
                            Ok((slot,generation,state.room.clone(),key))
                        },_=>Err("Invalid join request".into()),
                    };
                    let _=reply.send(result);
                    settle_diverged!();
                },
                Some(Inbound::Message(slot,id,message))=>{
                    if let Some(peer)=peers.iter_mut().find(|p|p.slot==slot&&p.generation==id){peer.heard=Instant::now();}
                    if let Some(peer)=peers.iter().find(|p|p.slot==slot&&p.generation==id){
                        match message{
                            Wire::Ready(ready)=>{if flow.start.is_none(){let _=state.ready(slot,ready);}},
                            Wire::Profile(profile)=>{if flow.start.is_none(){let _=state.profile(slot,profile);}},
                            Wire::PublicProfile{data,..}=>{
                                if data.len()<=MAX_PUBLIC_PROFILE&&public.get(&slot)!=Some(&data){
                                    for p in &peers{let _=p.tx.try_send(Wire::PublicProfile{slot,data:data.clone()});}
                                    emit(events,Event::PublicProfile{slot,data:data.clone()});public.insert(slot,data);
                                }
                            },
                            Wire::Ping(n)=>{let _=peer.tx.try_send(Wire::Pong(n));},
                            Wire::Bye=>{leaving.push(slot);},
                            // Only files the room lists, a chunk at a time.
                            Wire::AssetRequest{digest,offset}=>{
                                let listed=state.room.mods.iter().flat_map(|m|m.files()).any(|f|f.digest==digest);
                                let pictured=state.room.players.iter().any(|p|p.profile.avatar_pic==digest||p.profile.banner_pic==digest);
                                if let Some(bytes)=store.get(&digest).filter(|_|listed).or_else(||pics.get(&digest).filter(|_|pictured)){
                                    let start=(offset as usize).min(bytes.len());let end=(start+mods::ASSET_CHUNK).min(bytes.len());
                                    use base64::Engine as _;
                                    let data=base64::engine::general_purpose::STANDARD.encode(&bytes[start..end]);
                                    let _=peer.tx.try_send(Wire::AssetChunk{digest,offset:start as u64,data});
                                }
                                // A listed picture this host doesn't have yet (its owner's still on the way): empty, ask again later.
                                else if pictured{let _=peer.tx.try_send(Wire::AssetChunk{digest,offset:0,data:String::new()});}
                                else{let _=peer.tx.try_send(Wire::Reject("That mod file isn't in this room".into()));}
                            },
                            // A guest's custom picture, answering this host's request.
                            Wire::AssetChunk{digest,offset,data}=>{
                                use base64::Engine as _;
                                if let (Some(f),Ok(bytes))=(pic_fetch.get_mut(&slot),base64::engine::general_purpose::STANDARD.decode(data.as_bytes())){
                                    match f.chunk(&digest,offset,&bytes){
                                        Ok(pictures::Step::Ask(next))=>{let _=peer.tx.try_send(Wire::AssetRequest{digest,offset:next});},
                                        Ok(pictures::Step::Done(bytes))=>{pics.insert(digest.clone(),Arc::new(bytes.clone()));emit(events,Event::Picture{digest,bytes});},
                                        _=>{},
                                    }
                                }
                            },
                            // A guest's input out of order (or from a match it isn't in) is refused, not
                            // the end of the room.
                            Wire::Input{sequence,action}=>{if let Err(e)=flow.input(slot,sequence,action){let _=peer.tx.try_send(Wire::Reject(e));}},
                            // A guest's acknowledgement that doesn't fit (before the match, a frame it
                            // can't have, twice) is refused, not the end of the room.
                            message @ (Wire::Loaded(_)|Wire::Ack{..})=>{
                                let acked=if let Wire::Ack{frame,..}=&message{Some(*frame)}else{None};
                                match game_message(&mut flow,slot,message){
                                    Ok(Some(w))=>publish_match(&peers,events,w,&mut stalled)?,
                                    Ok(None)=>{},
                                    // (Differing loading states: the match can't start; as before.)
                                    Err(e) if e.starts_with("Initial simulation states differ")=>fail!(e),
                                    Err(e)=>{let _=peer.tx.try_send(Wire::Reject(e));},
                                }
                                // Another player has this frame: this host's game may have it too.
                                if let Some(frame)=acked{flush!(frame);}
                            },
                            _=>{let _=peer.tx.try_send(Wire::Reject("Only the host can change room settings".into()));},
                        }
                    }
                    settle_diverged!();
                },
                Some(Inbound::Left(slot,id))=>{
                    if peers.iter().any(|p|p.slot==slot&&p.generation==id){
                        // A running match waits RECONNECT_ATTEMPTS seconds for them to rejoin, then goes
                        // on without them (their towers and cash go to the others).
                        let on_purpose=leaving.contains(&slot);leaving.retain(|s|*s!=slot);
                        if flow.running&&slot!=me&&!on_purpose{peers.retain(|p|!(p.slot==slot&&p.generation==id));flow.set_away(slot)?;continue;}
                        if flow.start.is_some(){flow.drop_player(slot)?;peers.retain(|p|p.slot!=slot);continue;}
                        peers.retain(|p|p.slot!=slot);pic_fetch.remove(&slot);state.leave(slot);
                    }
                },None=>break,
            },
            _=tasks.join_next(),if !tasks.is_empty()=>{},
            _=watchdog.tick()=>{},
            _=pump.tick(),if peers.iter().any(|p|p.cursor.is_some())=>{},
            found=async{match probe.as_mut(){Some(task)=>task.await,None=>std::future::pending().await}},if probe.is_some()=>{
                probe=None;
                match found{
                    // Another player hosts the match: this one joins it, its game carrying on.
                    Ok(Ok(Some(found)))=>{
                        tasks.abort_all();unlist(&mut listing,false).await;
                        return join_host(found,me,own_key,endpoint_secret(endpoint),&flow,history,published,commands,events).await;
                    },
                    // Another host's match went on differently: this one stops (the Co-op screen
                    // rejoins that one, replaying it).
                    Ok(Err(reason))=>{tasks.abort_all();unlist(&mut listing,true).await;emit(events,Event::Disconnected(reason));return Ok(Next::Done);},
                    _=>{},
                }
            },
        }
        // A player silent this long is away (a dropped connection isn't seen to close for a while;
        // players ping every second).
        if flow.running{
            let silent:Vec<(u8,u64)>=peers.iter().filter(|p|p.heard.elapsed()>HOST_SILENT).map(|p|(p.slot,p.generation)).collect();
            for (slot,id) in silent.into_iter().chain(std::mem::take(&mut stalled)){
                peers.retain(|p|!(p.slot==slot&&p.generation==id));
                if slot!=me&&!flow.is_away(slot)&&!flow.slots_left(slot){flow.set_away(slot)?;}
            }
        }else if !stalled.is_empty(){fail!("A player stopped receiving match data".into());}
        // A room guest silent this long is gone (it pings every second): its seat is freed.
        else if flow.start.is_none(){
            let silent:Vec<u8>=peers.iter().filter(|p|p.heard.elapsed()>LOBBY_SILENT).map(|p|p.slot).collect();
            for slot in silent{peers.retain(|p|p.slot!=slot);pic_fetch.remove(&slot);state.leave(slot);}
        }
        // Alone with players still in the match: frames wait a while (ALONE_HOLD) and it looks for
        // one of them hosting it (they took it over while this host's network was out).
        let alone=flow.running&&peers.is_empty()&&flow.others_in_match();
        if !alone{lost=None;if let Some(task)=probe.take(){task.abort();}}
        else if was_connected&&lost.is_none(){lost=Some(Instant::now());}
        was_connected = !peers.is_empty();
        if alone&&lost.is_some()&&probe.is_none()&&!deaf_until.is_some_and(|t|Instant::now()<t)&&probed_at.is_none_or(|t|t.elapsed()>PROBE_EVERY){
            probed_at=Some(Instant::now());
            let start=flow.start.as_ref().ok_or("Match has not started")?;
            let candidates:Vec<(u8,Invite)>=start.room.players.iter().filter(|p|p.slot!=me&&!flow.slots_left(p.slot))
                .filter_map(|p|Some((p.slot,Invite{endpoint:p.endpoint.parse().ok()?,token:token.clone()}))).collect();
            let hello=Wire::Rejoin{version:options.protocol(),token:token.clone(),identity:options.identity.clone(),slot:me,key:own_key.clone(),
                next_frame:published as u64+1,acks:Vec::new(),ahead:history[published.saturating_sub(IN_FLIGHT)..published].to_vec(),host:true,build:Some(options.build.clone())};
            probe=Some(tokio::spawn(find_host(endpoint.clone(),candidates,hello,me)));
        }
        // Flush deferred host advances as soon as in-flight acknowledgements free capacity.
        while pending_advances>0&&flow.running&&hold.is_none()&&!holding(&lost){
            let Some(frame)=flow.advance()? else{break};
            pending_advances-=1;send_peers(&peers,&Wire::Frame(frame.clone()),&mut stalled);history.push(frame);
        }
        // No one else to wait for: this host's game has every frame.
        if !flow.others_awaited()&&!holding(&lost){flush!(u64::MAX);}
        // Catching-up players: the history, a batch at a time, then live.
        for peer in peers.iter_mut(){
            while let Some(next)=peer.cursor{
                let from=(next as usize).saturating_sub(1);
                if from>=history.len(){peer.cursor=None;break;}
                // At most REJOIN_BATCH frames, and cut short so the message stays well under
                // MAX_FRAME (frames full of long actions would otherwise be refused, the rejoin
                // never finishing); at least one frame.
                let mut size=16;let mut batch:Vec<Frame>=Vec::new();
                for frame in &history[from..(from+REJOIN_BATCH).min(history.len())]{
                    let len=serde_json::to_vec(frame).map_or(MAX_FRAME,|b|b.len()+1);
                    if !batch.is_empty()&&size+len>MAX_FRAME*3/4{break;}
                    size+=len;batch.push(frame.clone());
                }
                let n=batch.len() as u64;
                if peer.tx.try_send(Wire::Frames(batch)).is_err(){break;}
                peer.cursor=Some(next+n);
            }
        }
        // Who is away, for everyone's screens (NetworkedUnityToSimulation.CoopShowPopUpForOtherPlayers).
        let now_away:Vec<u8>=(0..MAX_PLAYERS as u8).filter(|&s|s!=me&&flow.running&&flow.is_away(s)).collect();
        if now_away!=announced_away{
            for peer in &peers{let _=peer.tx.try_send(Wire::Away(now_away.clone()));}
            emit(events,Event::Away(now_away.clone()));announced_away=now_away;
        }
        // A takeover's hold ends once the players expected back are, or after a while.
        if let Some((until,slots))=&hold&&(Instant::now()>=*until||slots.iter().all(|&s|!flow.is_away(s)||flow.slots_left(s))){hold=None;}
        if flow.waiting(){
            if progress!=flow.progress||waiting_since.is_none(){waiting_since=Some(Instant::now());}
            let limit=if flow.running{30}else{45};
            if waiting_since.is_some_and(|t:Instant|t.elapsed()>Duration::from_secs(limit)){fail!("A player stopped loading or acknowledging simulation frames".into());}
        }else{waiting_since=None;}
        if before!=state.room.revision{
            // Pruning changes the room too. Publish that revision to survivors now,
            // rather than leaving them with ghost players until another action.
            loop{
                let mut slow=Vec::new();
                for peer in &peers{if peer.tx.try_send(Wire::Room(state.room.clone())).is_err(){slow.push(peer.slot);}}
                if slow.is_empty(){break;}
                for slot in slow{peers.retain(|p|p.slot!=slot);state.leave(slot);}
            }
            emit(events,Event::Room(state.room.clone()));
        }
    }
    tasks.abort_all();unlist(&mut listing,true).await;emit(events,Event::Disconnected("Room closed".into()));Ok(Next::Done)
}

/// Takes the room's short code down (waiting for that when the room closes).
async fn unlist(listing:&mut Option<tokio::task::JoinHandle<Option<codes::Listing>>>,wait:bool){
    let Some(task)=listing.take() else{return};
    if !task.is_finished(){task.abort();return;}
    if let Ok(Some(l))=task.await{if wait{codes::unlist(&l).await;}else{tokio::spawn(async move{codes::unlist(&l).await});}}
}

/// A host that lost every player: how long frames wait, and how often it looks for a player who
/// took the match over.
const ALONE_HOLD:Duration=Duration::from_secs(10);
const PROBE_EVERY:Duration=Duration::from_secs(2);
fn holding(lost:&Option<Instant>)->bool{lost.is_some_and(|t|t.elapsed()<ALONE_HOLD)}
/// A host-probe refused: both hosts lost everyone, and the other one's match goes on.
const YIELD:&str="Another player hosts this match";
/// A host found by a probe: the connection, its room's invite and its slot.
type Found=(Connection,SendStream,RecvStream,Invite,u8);

/// Tries each player's address for one hosting this match (a host that lost every player).
async fn find_host(endpoint:Endpoint,candidates:Vec<(u8,Invite)>,hello:Wire,me:u8)->Result<Option<Found>,String>{
    let ours=match &hello{Wire::Rejoin{version,..}=>*version,_=>VERSION};
    for (slot,invite) in candidates{
        match open(&endpoint,&invite,&hello,3).await{
            Ok((c,s,r,Wire::Welcome{version,slot:mine,..})) if version==ours&&mine==me=>return Ok(Some((c,s,r,invite,slot))),
            Ok((_,_,_,Wire::Reject(reason))) if reason!=YIELD=>return Err(reason),
            _=>{},
        }
    }
    Ok(None)
}

/// A host that lost every player joins the one who took the match over: its game keeps the frames
/// it has (all of them out there: see `published`), and its inputs not in them go again.
#[allow(clippy::too_many_arguments)]
async fn join_host(found:Found,me:u8,key:String,secret:String,flow:&match_flow::Flow,history:Vec<Frame>,published:usize,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<Next,String>{
    let (conn,mut send,mut recv,invite,host)=found;
    let start=flow.start.clone().ok_or("Match has not started")?;
    let mut unconfirmed:VecDeque<(u64,Action)>=history[published..].iter().flat_map(|f|f.actions.iter()).filter(|i|i.slot==me).map(|i|(i.sequence,i.action.clone())).collect();
    unconfirmed.extend(flow.pending_of(me));
    let frames=history[..published].to_vec();
    let (mut input_sequences,mut left)=([0;MAX_PLAYERS],[false;MAX_PLAYERS]);
    for i in frames.iter().flat_map(|f|&f.actions){input_sequences[i.slot as usize]=i.sequence;if i.action==Action::Leave{left[i.slot as usize]=true;}}
    let sequence=match tokio::time::timeout(Duration::from_secs(12),read(&mut recv)).await.map_err(|_|"Host did not answer the rejoin".to_owned())??{
        Wire::Resume{sequence}=>sequence,_=>return Err("Invalid rejoin response".into()),
    };
    unconfirmed.retain(|(n,_)|*n>sequence);
    for (n,action) in unconfirmed.clone(){write(&mut send,&Wire::Input{sequence:n,action}).await?;}
    let ticket=Ticket{invite:invite.encode(),slot:me,key:key.clone(),hosts:addresses(&start.room),secret};
    emit(events,Event::Host(false));emit(events,Event::HostSlot(host));emit(events,Event::Ticket(ticket.clone()));emit(events,Event::Reconnected);
    let st=GuestState{room:start.room.clone(),slot:me,key,prepared:true,running:true,next_frame:published as u64+1,input_sequences,rejoined:false,
        acks:VecDeque::new(),unconfirmed,start:Some(start),history:frames,away:Vec::new(),left,host,host_left:false,ticket,early:Default::default()};
    Ok(Next::Guest(Box::new(GuestRun{invite,st,conn,send,recv,commands})))
}

/// Seconds the host may be unreachable before the next player takes the match over, and the
/// takeover's wait for the others to come back before frames go on.
const TAKEOVER_AFTER:Duration=Duration::from_secs(3);
/// A running match's host heard nothing from this long is taken as gone.
const HOST_SILENT:Duration=Duration::from_secs(5);
/// Before the match: how long either side waits on a silent peer (both ping every second).
pub(crate) const LOBBY_SILENT:Duration=Duration::from_secs(15);
const TAKEOVER_HOLD:Duration=Duration::from_secs(10);

/// Host takeover (the host left the running match or crashed): this player, the lowest still in
/// it, hosts it from the frames it has; the others come here with their rejoin keys.
fn take_over(endpoint:&Endpoint,st:GuestState,token:String,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<Next,String>{
    let start=st.start.clone().ok_or("No match to host")?;
    let mut flow=match_flow::Flow::resume(start.clone(),&st.history,st.slot)?;
    // Its own inputs not yet in a frame are ordered here now.
    for (n,action) in &st.unconfirmed{flow.input(st.slot,*n,action.clone())?;}
    // A host who said goodbye left the match; a crashed one is away and may rejoin.
    if st.host_left&&!flow.slots_left(st.host){flow.drop_player(st.host)?;}
    let back:Vec<u8>=start.room.players.iter().map(|p|p.slot).filter(|&s|s!=st.slot&&s!=st.host&&!st.left[s as usize]&&!st.away.contains(&s)).collect();
    emit(events,Event::Host(true));
    emit(events,Event::Ticket(Ticket{invite:Invite{endpoint:endpoint.id(),token:token.clone()}.encode(),..st.ticket.clone()}));
    // Alone until someone comes: frames wait a while, and it looks for another host meanwhile (the
    // old host may only have lost its network, and others may have gone to it).
    let hosting=Hosting{state:State{room:start.room},token,key:st.key,me:st.slot,flow,history:st.history,listing:None,
        hold:Some((Instant::now()+TAKEOVER_HOLD,back)),lost:Some(Instant::now())};
    Ok(Next::Host(Box::new(hosting),commands))
}

/// Connections still handshaking (not yet a player, nor refused).
const UNAUTHENTICATED:usize=4;
/// One of them, counted until its join request is answered (or it fails).
struct Handshaking(Option<Arc<std::sync::atomic::AtomicUsize>>);
impl Handshaking{
    fn new(count:Arc<std::sync::atomic::AtomicUsize>)->Self{count.fetch_add(1,Ordering::Relaxed);Self(Some(count))}
    fn done(&mut self){if let Some(c)=self.0.take(){c.fetch_sub(1,Ordering::Relaxed);}}
}
impl Drop for Handshaking{fn drop(&mut self){self.done();}}
async fn serve_peer(conn:Connection,incoming:channel::Sender<Inbound>,mut handshaking:Handshaking,ours:u32){
    let result=async{
        let (mut send,mut recv)=tokio::time::timeout(Duration::from_secs(5),conn.accept_bi()).await.map_err(error)?.map_err(error)?;
        let hello=match tokio::time::timeout(Duration::from_secs(5),read(&mut recv)).await.map_err(error)?{
            Ok(hello)=>hello,
            // A join request this version can't read (another protocol): said so, not just closed.
            Err(e)=>{
                if e.starts_with("Invalid network message"){
                    let _=write(&mut send,&Wire::Reject(explain_refusal("Client protocol versions differ".into()))).await;let _=send.finish();
                    let _=tokio::time::timeout(Duration::from_secs(2),send.stopped()).await;
                }
                return Err(e);
            },
        };
        if let Wire::CheckRejoin{version,token,identity,slot,key}=hello{
            let (reply,answer)=oneshot::channel();
            incoming.send(Inbound::Check{version,token,identity,slot,key,peer:conn.remote_id().to_string(),reply}).await.map_err(error)?;
            write(&mut send,&Wire::RejoinAvailable(answer.await.map_err(error)?)).await?;
            send.finish().map_err(error)?;
            let _=tokio::time::timeout(Duration::from_secs(2),send.stopped()).await;
            return Ok(());
        }
        let (tx,mut messages)=channel::channel(256);let (reply,answer)=oneshot::channel();
        incoming.send(Inbound::Join{hello,peer:conn.remote_id().to_string(),tx,reply}).await.map_err(error)?;
        let accepted=answer.await.map_err(error)?;
        handshaking.done();
        let (slot,generation,room,key)=match accepted{
            Ok(v)=>v,Err(e)=>{
                write(&mut send,&Wire::Reject(e)).await?;send.finish().map_err(error)?;
                let _=tokio::time::timeout(Duration::from_secs(2),send.stopped()).await;
                return Ok::<(),String>(());
            },
        };
        if write(&mut send,&Wire::Welcome{version:ours,slot,room,key}).await.is_err(){let _=incoming.send(Inbound::Left(slot,generation)).await;return Ok(());}
        let reader=async{
            let mut window=Instant::now();let mut count=0;
            loop{
                let message=read(&mut recv).await?;
                if window.elapsed()>Duration::from_secs(1){window=Instant::now();count=0;}
                count+=1;if count>512{return Err("Too many room requests".into());}
                incoming.send(Inbound::Message(slot,generation,message)).await.map_err(error)?;
            }
            #[allow(unreachable_code)] Ok::<(),String>(())
        };
        // Once the host lets go of this player (taken out, or the room closing), what it last said
        // (a Reject with the reason) is delivered before the connection closes.
        let writer=async{
            while let Some(message)=messages.recv().await{write(&mut send,&message).await?;}
            let _=send.finish();let _=tokio::time::timeout(Duration::from_secs(2),send.stopped()).await;
            Ok::<(),String>(())
        };
        tokio::select!{_=reader=>{},_=writer=>{},_=conn.closed()=>{}}
        let _=incoming.send(Inbound::Left(slot,generation)).await;
        Ok(())
    }.await;
    let _=result;conn.close(0u32.into(),b"room connection closed");
}

/// A guest's downloads of room mod art: one file at a time, requests paced under the host's
/// 64-messages-a-second limit, chunks put back in order, each file checked against its size and
/// hash. A file that goes wrong fails on its own (the others still come); one the host stops
/// sending is asked for again, then given up.
#[derive(Default)]
struct Fetch{queue:Vec<AssetFile>,active:Option<Download>,total:u64,done:u64,window:Vec<tokio::time::Instant>,
    /// Custom profile pictures (pictures.rs): the ones this guest holds (served to the host) and the one being fetched.
    pics:AssetStore,pic:pictures::Fetch}
/// The file being downloaded: its bytes in order so far, chunks that came early (by offset), how
/// far it has asked, when a chunk last came and how often it was asked again.
struct Download{file:AssetFile,bytes:Vec<u8>,early:std::collections::BTreeMap<u64,Vec<u8>>,asked:u64,since:tokio::time::Instant,retries:u8}
/// A mod file chunk not coming for this long: asked again (at most ASSET_RETRIES times).
pub(crate) const ASSET_STALL:Duration=Duration::from_secs(10);
const ASSET_RETRIES:u8=3;
impl Fetch{
    fn received(&self)->u64{self.done+self.active.as_ref().map_or(0,|a|a.bytes.len() as u64)}
    /// Adds room files to download (each once).
    fn add(&mut self,files:Vec<AssetFile>,room:&Room){
        for f in files{if room.mods.iter().flat_map(|m|m.files()).any(|g|*g==f)&&!self.queue.iter().any(|q|q.digest==f.digest)&&!self.active.as_ref().is_some_and(|a|a.file.digest==f.digest){self.total=self.total.saturating_add(f.size);self.queue.push(f);}}
    }
    /// Builds the next chunk requests (up to four outstanding, at most 8 requests per 250 ms window).
    fn requests(&mut self)->Vec<Wire>{
        // Empty files are written by the player directly; nothing to ask for.
        self.queue.retain(|f|f.size>0);
        if self.active.is_none(){
            if self.queue.is_empty(){return Vec::new();}
            let file=self.queue.remove(0);
            self.active=Some(Download{file,bytes:Vec::new(),early:Default::default(),asked:0,since:tokio::time::Instant::now(),retries:0});
        }
        let Some(d)=&mut self.active else{return Vec::new()};
        let mut out=Vec::new();
        while d.asked<d.file.size&&d.asked.saturating_sub(d.bytes.len() as u64)<4*mods::ASSET_CHUNK as u64&&self.window.len()<8{
            out.push(Wire::AssetRequest{digest:d.file.digest.clone(),offset:d.asked});
            d.asked+=mods::ASSET_CHUNK as u64;self.window.push(tokio::time::Instant::now());
        }
        out
    }
    /// Asks for the next chunk requests over `send` (used directly by unit tests).
    #[cfg(test)]
    async fn pump<W:AsyncWrite+Unpin>(&mut self,send:&mut W)->Result<(),String>{
        for w in self.requests(){write(send,&w).await?;}
        Ok(())
    }
    /// A chunk; the whole file once it is complete and matches its hash. Err: the file can't be
    /// had (the caller drops it with `fail`).
    fn chunk(&mut self,digest:&str,offset:u64,data:&[u8])->Result<Option<Vec<u8>>,String>{
        let Some(d)=&mut self.active else{return Ok(None)};
        if d.file.digest!=digest{return Ok(None);}
        let chunk=mods::ASSET_CHUNK as u64;
        if !offset.is_multiple_of(chunk)||offset>=d.file.size{return Err("A mod file chunk doesn't fit the file".into());}
        let expected=chunk.min(d.file.size-offset) as usize;
        if data.len()<expected{return Err("A mod file is smaller than listed".into());}
        if data.len()>expected{return Err("A mod file is larger than listed".into());}
        // Had already (asked again after a stall): nothing new.
        if offset<d.bytes.len() as u64||d.early.contains_key(&offset){return Ok(None);}
        d.since=tokio::time::Instant::now();d.retries=0;
        d.early.insert(offset,data.to_vec());
        while let Some(next)=d.early.remove(&(d.bytes.len() as u64)){d.bytes.extend_from_slice(&next);}
        if d.bytes.len() as u64==d.file.size{
            let d=self.active.take().unwrap();
            if blake3::hash(&d.bytes).to_hex().as_str()!=d.file.digest{self.total=self.total.saturating_sub(d.file.size);return Err("A mod file didn't match its hash".into());}
            return Ok(Some(d.bytes));
        }
        Ok(None)
    }
    /// Gives up the file being downloaded (the rest of the queue goes on).
    fn fail(&mut self){if let Some(d)=self.active.take(){self.total=self.total.saturating_sub(d.file.size);}}
    /// The file being downloaded got no chunk for ASSET_STALL: asked again from its first missing
    /// chunk (Ok(true)), or given up after ASSET_RETRIES (Err).
    fn stalled(&mut self,now:tokio::time::Instant)->Result<bool,String>{
        let Some(d)=&mut self.active else{return Ok(false)};
        if now.duration_since(d.since)<ASSET_STALL{return Ok(false);}
        if d.retries>=ASSET_RETRIES{self.fail();return Err("The host stopped sending a mod file".into());}
        d.retries+=1;d.since=now;d.asked=d.bytes.len() as u64;
        Ok(true)
    }
}

/// A guest's room and match state, kept across a reconnect.
struct GuestState{
    room:Room,slot:u8,key:String,prepared:bool,running:bool,next_frame:u64,input_sequences:[u64;MAX_PLAYERS],
    /// Rejoined after closing the game: the match start comes from the host, and the host doesn't
    /// want a loading acknowledgement.
    rejoined:bool,
    /// Acknowledgements sent lately (frame, digest): a rejoin sends them again, as some may not
    /// have reached the host.
    acks:VecDeque<(u64,[u8;32])>,
    /// This player's inputs not yet seen in a frame (sequence, action): resent after a rejoin
    /// past what the host says it has.
    unconfirmed:VecDeque<(u64,Action)>,
    /// Host takeover: the match's start and every frame of it, who is away or left, the hosting
    /// player's slot (and whether it left on purpose), and this player's rejoin ticket.
    start:Option<MatchStart>,history:Vec<Frame>,away:Vec<u8>,left:[bool;MAX_PLAYERS],host:u8,host_left:bool,ticket:Ticket,
    /// Frames that came ahead of `next_frame` (guest_frame).
    early:std::collections::BTreeMap<u64,Frame>,
}
impl GuestState{
    fn ack(&mut self,frame:u64,digest:[u8;32]){self.acks.push_back((frame,digest));while self.acks.len()>4*IN_FLIGHT{self.acks.pop_front();}}
    /// Who hosts once the host is gone: the lowest player still in the match and connected.
    fn successor(&self)->Option<u8>{
        let start=self.start.as_ref()?;
        start.room.players.iter().map(|p|p.slot).filter(|&s|s!=self.host&&!self.left[s as usize]&&(s==self.slot||!self.away.contains(&s))).min()
    }
    /// Player `slot`'s room, as an invite (a new host's address).
    fn invite_of(&self,slot:u8,token:&str)->Option<Invite>{
        let endpoint=self.start.as_ref()?.room.players.iter().find(|p|p.slot==slot)?.endpoint.parse().ok()?;
        Some(Invite{endpoint,token:token.to_owned()})
    }
}
/// How a connection's session ended: the player left, or the connection dropped (why).
enum SessionEnd{Left,Dropped(String)}

/// Couldn't reach the host at all (before any answer).
pub(crate) const UNREACHABLE:&str="Couldn't reach the host. Check that their room is still open (the code changes each time they create one) and that you're both online, then try again.";
/// The host's game closed the connection without answering.
pub(crate) const CLOSED_UNANSWERED:&str="The host closed the connection without answering. Their room may have just closed or be busy: try again, and make sure you're both on the same RustTD6 version.";
/// The host's answer isn't one this version knows.
pub(crate) const UNREADABLE:&str="The host's answer couldn't be read. Make sure you're both on the same RustTD6 version.";
async fn open(endpoint:&Endpoint,invite:&Invite,hello:&Wire,timeout:u64)->Result<(Connection,SendStream,RecvStream,Wire),String>{
    let conn=tokio::time::timeout(Duration::from_secs(timeout),endpoint.connect(invite.endpoint,ALPN)).await.map_err(|_|UNREACHABLE.to_owned())?
        .map_err(|e|format!("Couldn't connect to the host ({e}). Check that their room is still open and that you're both online, then try again."))?;
    let (mut send,mut recv)=tokio::time::timeout(Duration::from_secs(timeout.max(4)),conn.open_bi()).await.map_err(|_|CLOSED_UNANSWERED.to_owned())?.map_err(|_|CLOSED_UNANSWERED.to_owned())?;
    write(&mut send,hello).await.map_err(|_|CLOSED_UNANSWERED.to_owned())?;
    let welcome=tokio::time::timeout(Duration::from_secs(12),read(&mut recv)).await.map_err(|_|"The host didn't answer the join request. Their game may be busy or their connection poor: try again.".to_owned())?
        .map_err(|e|if e.starts_with("Invalid network"){UNREADABLE.to_owned()}else{CLOSED_UNANSWERED.to_owned()})?;
    Ok((conn,send,recv,welcome))
}

fn possible_hosts(endpoint:&Endpoint,invite:&Invite,ticket:Option<&Ticket>)->Vec<Invite>{
    let hosts=ticket.map(|t|t.hosts.clone()).unwrap_or_default();
    let mut candidates=vec![invite.clone()];
    for (s,e) in hosts.iter().take(MAX_PLAYERS).enumerate(){
        if ticket.is_some_and(|t|t.slot as usize==s){continue;}
        if let Ok(endpoint)=e.parse()&&!candidates.iter().any(|c|c.endpoint==endpoint){candidates.push(Invite{endpoint,token:invite.token.clone()});}
    }
    // Never ourselves: a host back after a crash has its old identity (Ticket::secret), and its
    // ticket's invite is that identity; the room is now with whoever took over.
    candidates.retain(|c|c.endpoint!=endpoint.id());
    candidates
}

async fn guest(endpoint:&Endpoint,options:&Options,invite:Invite,ticket:Option<Ticket>,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<Next,String>{
    let hello=match &ticket{
        Some(t)=>Wire::Rejoin{version:options.protocol(),token:invite.token.clone(),identity:options.identity.clone(),slot:t.slot,key:t.key.clone(),next_frame:1,acks:Vec::new(),ahead:Vec::new(),host:false,build:Some(options.build.clone())},
        None=>Wire::Hello{version:options.protocol(),token:invite.token.clone(),identity:options.identity.clone(),name:name(&options.name),build:Some(options.build.clone())},
    };
    // Back after closing the game: the room's host, or (after a host takeover) another player's.
    let candidates=possible_hosts(endpoint,&invite,ticket.as_ref());
    let mut opened=Err(UNREACHABLE.to_owned());
    // Only a hosting player accepts connections, and after the host is gone the takeover takes a
    // while: a rejoin with several possible hosts goes round them until one answers (a minute).
    let deadline=tokio::time::Instant::now()+Duration::from_secs(if ticket.is_some()&&candidates.len()>1{60}else{0});
    'rounds: loop{
        for c in &candidates{
            // (Short tries while going round: a player not hosting never answers, and the new host
            // is up a few seconds after the old one went.)
            match open(endpoint,c,&hello,if candidates.len()>1{4}else{25}).await{Ok(v)=>{opened=Ok((c.clone(),v));break 'rounds;},Err(e)=>opened=Err(e)}
        }
        if tokio::time::Instant::now()>=deadline{break;}
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let (invite,(conn,send,mut recv,welcome))=opened?;
    let hosts=ticket.as_ref().map(|t|t.hosts.clone()).unwrap_or_default();
    let host=hosts.iter().position(|e|*e==invite.endpoint.to_string()).unwrap_or(0) as u8;
    let st={
        let (slot,room,key)=check_welcome(welcome,options.protocol(),host,ticket.as_ref())?;
        {
            emit(events,Event::Joined{slot});emit(events,Event::Room(room.clone()));emit(events,Event::HostSlot(host));
            // What a later rejoin needs (the game saves it while the match runs).
            let ticket=Ticket{invite:invite.encode(),slot,key:key.clone(),hosts,secret:endpoint_secret(endpoint)};
            emit(events,Event::Ticket(ticket.clone()));
            GuestState{room,slot,key,prepared:false,running:false,next_frame:1,input_sequences:[0;MAX_PLAYERS],rejoined:ticket_given(&hello),acks:VecDeque::new(),unconfirmed:VecDeque::new(),
                start:None,history:Vec::new(),away:Vec::new(),left:[false;MAX_PLAYERS],host,host_left:false,ticket,early:Default::default()}
        }
    };
    if st.rejoined{
        match tokio::time::timeout(Duration::from_secs(12),read(&mut recv)).await.map_err(|_|"Host did not answer the rejoin".to_owned())??{
            // The game's own inputs carry on from the last one the host has.
            Wire::Resume{sequence}=>emit(events,Event::Resumed{sequence}),
            _=>return Err("Invalid rejoin response".into()),
        }
    }
    Ok(Next::Guest(Box::new(GuestRun{invite,st,conn,send,recv,commands})))
}

/// A guest's connection to the host until it leaves, rejoining when it drops (and taking the
/// match over when the host is gone).
async fn guest_loop(endpoint:&Endpoint,options:&Options,run:GuestRun,events:&SyncSender<Event>)->Result<Next,String>{
    let GuestRun{mut invite,mut st,mut conn,mut send,mut recv,mut commands}=run;
    let mut fetch=Fetch::default();
    loop{
        match guest_session(&mut send,&mut recv,&mut st,&mut fetch,&mut commands,events).await?{
            SessionEnd::Left=>{conn.close(0u32.into(),b"left room");return Ok(Next::Done);},
            SessionEnd::Dropped(reason)=>{
                conn.close(0u32.into(),b"reconnecting");
                // Only a running match is rejoined (ConnectionSettings.reconnect: tries a second apart).
                if !st.running{emit(events,Event::Disconnected(reason));return Ok(Next::Done);}
                let dropped=Instant::now();let mut back=None;let mut attempt=0;
                while dropped.elapsed()<Duration::from_secs(RECONNECT_ATTEMPTS as u64+10){
                    attempt+=1;emit(events,Event::Reconnecting(attempt));
                    // Drain any already-queued game inputs/acks before building the rejoin message.
                    while let Ok(command)=commands.try_recv(){
                        if !reconnect_command(&mut st,Some(command)){return Ok(Next::Done);}
                    }
                    // Host takeover: the host is gone (it left the match, or stayed unreachable a
                    // while): the lowest player still in it hosts from here, the rest go there.
                    let host_gone=st.host_left||dropped.elapsed()>=TAKEOVER_AFTER;
                    let successor=st.successor();
                    if host_gone&&successor==Some(st.slot){return take_over(endpoint,st,invite.token.clone(),commands,events);}
                    let next=successor.filter(|_|host_gone&&(st.host_left||attempt%2==0)).and_then(|s|st.invite_of(s,&invite.token).map(|i|(i,s)));
                    let (target,target_slot)=next.unwrap_or_else(||(invite.clone(),st.host));
                    // A new host may lack the last frames the old one sent: this player's go along.
                    let ahead=if target_slot!=st.host{st.history[st.history.len().saturating_sub(IN_FLIGHT)..].to_vec()}else{Vec::new()};
                    let rejoin=Wire::Rejoin{version:options.protocol(),token:invite.token.clone(),identity:options.identity.clone(),slot:st.slot,key:st.key.clone(),
                        next_frame:st.next_frame,acks:st.acks.iter().copied().collect(),ahead,host:false,build:Some(options.build.clone())};
                    // Keep draining commands during reconnect network waits so Client::send never overflows.
                    let Some(opened)=drain_during(&mut commands,&mut st,open(endpoint,&target,&rejoin,4)).await else{return Ok(Next::Done);};
                    match opened{
                        Ok((c,s,r,Wire::Welcome{version,slot,..})) if version==options.protocol()&&slot==st.slot=>{back=Some((c,s,r,target,target_slot));break;},
                        Ok((_,_,_,Wire::Reject(reason)))=>{emit(events,Event::Disconnected(explain_refusal(reason)));return Ok(Next::Done);},
                        _=>{if drain_during(&mut commands,&mut st,tokio::time::sleep(Duration::from_secs(1))).await.is_none(){return Ok(Next::Done);}},
                    }
                }
                let Some((c,s,mut r,target,target_slot))=back else{emit(events,Event::Disconnected(reason));return Ok(Next::Done);};
                // Resume: the inputs past what the host has go again; the missed frames follow.
                let Some(resumed)=drain_during(&mut commands,&mut st,tokio::time::timeout(Duration::from_secs(12),read(&mut r))).await else{return Ok(Next::Done);};
                let sequence=match resumed.map_err(|_|"Host did not answer the rejoin".to_owned())??{
                    Wire::Resume{sequence}=>sequence,_=>return Err("Invalid rejoin response".into()),
                };
                (conn,send,recv)=(c,s,r);
                st.unconfirmed.retain(|(n,_)|*n>sequence);
                for (n,action) in st.unconfirmed.clone(){write(&mut send,&Wire::Input{sequence:n,action}).await?;}
                if target_slot!=st.host{
                    // Another player hosts the match now.
                    st.host=target_slot;st.host_left=false;invite=target;emit(events,Event::HostSlot(target_slot));
                    st.ticket.invite=invite.encode();emit(events,Event::Ticket(st.ticket.clone()));
                }
                emit(events,Event::Reconnected);
            },
        }
    }
}

fn ticket_given(hello:&Wire)->bool{matches!(hello,Wire::Rejoin{..})}

/// The host's answer to a join or rejoin (this client speaking protocol `ours`): the seat, room
/// and rejoin key it gives, or why it can't be used, said for the player.
fn check_welcome(welcome:Wire,ours:u32,host:u8,ticket:Option<&Ticket>)->Result<(u8,Room,String),String>{
    match welcome{
        Wire::Welcome{version,slot,room,key} if version==ours&&(slot>0||ticket.is_some())&&slot<MAX_PLAYERS as u8&&slot!=host&&room.valid()&&room.players.iter().any(|p|p.slot==slot)&&ticket.is_none_or(|t|t.slot==slot)=>Ok((slot,room,key)),
        Wire::Reject(reason)=>Err(explain_refusal(reason)),
        // (A host of another protocol version that let it in anyway.)
        Wire::Welcome{version,..} if version!=ours=>Err(format!("The host is on another RustTD6 version{}. Both players need the same version: {} (the host too).",if version>ours{" (newer)"}else{" (older)"},crate::identity::UPDATE_HINT)),
        _=>Err(UNREADABLE.into()),
    }
}

/// Frames a guest keeps that came ahead of the next one it needs (they are played once the gap fills).
const EARLY_FRAMES:usize=2*REJOIN_BATCH;

/// A frame from the host, in order: its inputs' sequences checked, this player's own confirmed.
fn guest_frame(st:&mut GuestState,events:&SyncSender<Event>,frame:Frame)->Result<(),String>{
    if !st.running||frame.number==0||!frame.valid(&st.room){return Err("Invalid simulation frame".into());}
    // One it has (sent again across a reconnect): fine when it is the same frame.
    if frame.number<st.next_frame{
        return if st.history.get(frame.number as usize-1)==Some(&frame){Ok(())}else{Err("Invalid simulation frame".into())};
    }
    // Ahead of the next one: kept until the gap fills (within bounds).
    if frame.number>st.next_frame{
        if frame.number-st.next_frame>EARLY_FRAMES as u64||(st.early.len()>=EARLY_FRAMES&&!st.early.contains_key(&frame.number)){return Err("Simulation frames arrived too far out of order".into());}
        st.early.insert(frame.number,frame);return Ok(());
    }
    play_frame(st,events,frame)?;
    while let Some(next)=st.early.remove(&st.next_frame){play_frame(st,events,next)?;}
    Ok(())
}
fn play_frame(st:&mut GuestState,events:&SyncSender<Event>,frame:Frame)->Result<(),String>{
    for input in &frame.actions{let seq=&mut st.input_sequences[input.slot as usize];if input.sequence!=*seq+1{return Err("Invalid input sequence".into());}*seq=input.sequence;}
    let mine=st.input_sequences[st.slot as usize];st.unconfirmed.retain(|(n,_)|*n>mine);
    for input in &frame.actions{if input.action==Action::Leave{st.left[input.slot as usize]=true;}}
    st.next_frame+=1;st.history.push(frame.clone());match_event(events,&Wire::Frame(frame))
}

/// Applies one game command while a guest is reconnecting; returns false when leaving the room.
fn reconnect_command(st:&mut GuestState,command:Option<Command>)->bool{
    match command{
        Some(Command::Input{sequence,action})=>{st.unconfirmed.push_back((sequence,action));true},
        Some(Command::Ack{frame,digest})=>{st.ack(frame,digest);true},
        Some(Command::Leave)|None=>false,
        _=>true,
    }
}

/// Awaits `fut` while draining `commands` into `st` so `Client::send` cannot fill during reconnect I/O.
async fn drain_during<F:std::future::Future>(commands:&mut channel::Receiver<Command>,st:&mut GuestState,fut:F)->Option<F::Output>{
    tokio::pin!(fut);
    loop{
        tokio::select!{
            out=&mut fut=>return Some(out),
            command=commands.recv()=>{if !reconnect_command(st,command){return None;}},
        }
    }
}

/// One connection's messages until the player leaves or it drops.
async fn guest_session<W:AsyncWrite+Unpin,R:AsyncRead+Unpin>(send:&mut W,recv:&mut R,st:&mut GuestState,fetch:&mut Fetch,commands:&mut channel::Receiver<Command>,events:&SyncSender<Event>)->Result<SessionEnd,String>{
    let (tx,mut inbox)=channel::channel(64);
    let receiver=async{loop{tx.send(read(recv).await?).await.map_err(error)?;}#[allow(unreachable_code)]Ok::<(),String>(())};
    tokio::pin!(receiver);
    let (out_tx,mut out_rx)=channel::channel::<Wire>(256);
    let writer=async{while let Some(w)=out_rx.recv().await{write(send,&w).await?;}Ok::<(),String>(())};
    tokio::pin!(writer);
    use tokio::time::Instant;
    let start=Instant::now();let mut ping=tokio::time::interval(Duration::from_secs(1));let mut heard=Instant::now();
    // Before the match: the host's last refusal, the reason given if it then closes the connection.
    let mut refused:Option<String>=None;
    let mut fetch_tick=tokio::time::interval(Duration::from_millis(250));
    macro_rules! send{($w:expr)=>{if let Err(e)=out_tx.try_send($w){
        let why=match e{channel::error::TrySendError::Full(_)=>"Connection write queue is full".into(),channel::error::TrySendError::Closed(_)=>"Host disconnected".into()};
        return Ok(SessionEnd::Dropped(why));
    }}}
    loop{tokio::select!{
        result=&mut writer=>return Ok(SessionEnd::Dropped(match result{Err(e)=>e,Ok(())=>"Host disconnected".into()})),
        result=&mut receiver=>{
            let _=result;
            // What came just before the connection closed still counts: a refusal, a goodbye.
            while let Ok(message)=inbox.try_recv(){match message{
                Wire::Reject(e)=>{if !st.running{refused=Some(e.clone());}emit(events,Event::Error(e));},
                Wire::Bye if st.running=>st.host_left=true,
                Wire::Bye=>refused=Some("The host closed the room.".into()),
                _=>{},
            }}
            return Ok(SessionEnd::Dropped(refused.unwrap_or_else(||"Host disconnected".into())));
        },
        command=commands.recv()=>match command{
            Some(Command::Ready(ready))=>send!(Wire::Ready(ready)),
            Some(Command::Profile(profile))=>{if !st.prepared{send!(Wire::Profile(profile));}},
            Some(Command::PublicProfile(data))=>{if data.len()<=MAX_PUBLIC_PROFILE{send!(Wire::PublicProfile{slot:st.slot,data});}},
            Some(Command::Pictures(more))=>{for (d,b) in more{if pictures::valid_digest(&d)&&pictures::valid_bytes(&b){fetch.pics.insert(d,b);}}},
            Some(Command::FetchPictures(list))=>{
                for (_,digest) in list{
                    if fetch.pics.contains_key(&digest)||!st.room.players.iter().any(|p|p.profile.avatar_pic==digest||p.profile.banner_pic==digest){continue;}
                    if fetch.pic.stale(){fetch.pic.cancel();}
                    if fetch.pic.start(&digest){send!(Wire::AssetRequest{digest,offset:0});}
                }
            },
            Some(Command::Settings(_)|Command::Mods(_)|Command::Assets(_))=>emit(events,Event::Error("Only the host can change the room".into())),
            Some(Command::Fetch(files))=>{
                fetch.add(files,&st.room);
                for w in fetch.requests(){send!(w);}
            },
            Some(Command::Start)=>emit(events,Event::Error("Only the host can start the match".into())),
            // (The game may still ask for a moment after it stopped hosting.)
            Some(Command::Advance)=>{},
            Some(Command::Loaded(digest))=>{if !st.rejoined{send!(Wire::Loaded(digest));}},
            Some(Command::Input{sequence,action})=>{st.unconfirmed.push_back((sequence,action.clone()));send!(Wire::Input{sequence,action});},
            Some(Command::Ack{frame,digest})=>{st.ack(frame,digest);send!(Wire::Ack{frame,digest});},
            Some(Command::DropConnection)=>return Ok(SessionEnd::Dropped("Connection dropped (test)".into())),
            Some(Command::Leave)|None=>{
                let _=out_tx.try_send(Wire::Bye);
                drop(out_tx);
                let _=tokio::time::timeout(Duration::from_millis(500),writer).await;
                return Ok(SessionEnd::Left);
            },
        },
        message=inbox.recv()=>{heard=Instant::now();match message{
            Some(Wire::Room(room))=>{
                if st.prepared||!room.valid()||room.revision<st.room.revision{return Err("Invalid room update".into());}
                st.room=room.clone();emit(events,Event::Room(room));
            },
            Some(message @ Wire::Prepare(_))=>{
                let Wire::Prepare(ref setup)=message else{unreachable!()};
                if st.rejoined&&!st.prepared{st.room=setup.room.clone();}
                // (A rejoining player takes the room from the start it's sent: checked as any room.)
                if st.prepared||!setup.room.valid()||setup.room!=st.room||setup.steps_per_frame!=STEPS_PER_FRAME||setup.seed<=0||setup.seed==i32::MAX||setup.room.players.iter().any(|p|!p.ready)||setup.room.players.len()<2{return Err("Invalid match start".into());}
                // (A rejoin's match start: players may have gone unready since; the room as it began.)
                st.prepared=true;st.start=Some(setup.clone());
                // Everyone's address, for a host takeover.
                st.ticket.hosts=addresses(&setup.room);emit(events,Event::Ticket(st.ticket.clone()));
                match_event(events,&message)?;
            },
            Some(Wire::Running)=>{if !st.prepared||st.running{return Err("Invalid simulation start".into());}st.running=true;match_event(events,&Wire::Running)?;},
            Some(Wire::Frame(frame))=>guest_frame(st,events,frame)?,
            Some(Wire::Frames(frames))=>{for frame in frames{guest_frame(st,events,frame)?;}},
            Some(Wire::Away(slots))=>{st.away=slots.clone();emit(events,Event::Away(slots));},
            // Out of sync with the host: the game rebuilds from every frame so far and acknowledges
            // them again (the acknowledgements kept for a rejoin are stale now).
            Some(Wire::Resync{frame})=>{
                if !st.running||frame==0||frame>=st.next_frame{return Err("Invalid resync".into());}
                st.acks.clear();
                events.try_send(Event::Resync{frame,history:st.history.clone()}).map_err(|_|"Simulation consumer stopped reading; match closed".to_owned())?;
            },
            Some(Wire::PublicProfile{slot,data})=>{if data.len()<=MAX_PUBLIC_PROFILE&&slot<MAX_PLAYERS as u8{emit(events,Event::PublicProfile{slot,data});}},
            // The host left the running match on purpose: another player takes it over.
            Some(Wire::Bye) if st.running=>{st.host_left=true;},
            // ...or closed the room before it started.
            Some(Wire::Bye)=>return Ok(SessionEnd::Dropped("The host closed the room.".into())),
            Some(Wire::Pong(n))=>emit(events,Event::Latency((start.elapsed().as_millis() as u64).saturating_sub(n).min(u32::MAX as u64) as u32)),
            Some(Wire::Reject(e))=>{if !st.running{refused=Some(e.clone());}emit(events,Event::Error(e));},
            // The host asking for this guest's own custom picture.
            Some(Wire::AssetRequest{digest,offset})=>{
                use base64::Engine as _;
                let (start,data)=match fetch.pics.get(&digest){
                    Some(b)=>(offset.min(b.len() as u64),base64::engine::general_purpose::STANDARD.encode(pictures::slice(b,offset))),
                    None=>(0,String::new()),
                };
                send!(Wire::AssetChunk{digest,offset:start,data});
            },
            Some(Wire::AssetChunk{digest,offset,data})=>{
                use base64::Engine as _;
                let bytes=base64::engine::general_purpose::STANDARD.decode(data.as_bytes());
                if fetch.pic.active()==Some(digest.as_str()){
                    let Ok(bytes)=bytes else{fetch.pic.cancel();continue};
                    match fetch.pic.chunk(&digest,offset,&bytes){
                        Ok(pictures::Step::Ask(next))=>send!(Wire::AssetRequest{digest,offset:next}),
                        Ok(pictures::Step::Done(bytes))=>{fetch.pics.insert(digest.clone(),Arc::new(bytes.clone()));emit(events,Event::Picture{digest,bytes});},
                        _=>{},
                    }
                }else if fetch.active.as_ref().is_some_and(|a|a.file.digest==digest){
                    // A bad chunk loses that file only (said why), not the connection.
                    match bytes.map_err(|_|"Invalid mod file data".to_owned()).and_then(|b|fetch.chunk(&digest,offset,&b)){
                        Ok(Some(done))=>{fetch.done+=done.len() as u64;emit(events,Event::Asset{digest,bytes:done});},
                        Ok(None)=>{},
                        Err(e)=>{fetch.fail();emit(events,Event::Error(format!("Couldn't download a room mod file: {e}")));},
                    }
                    emit(events,Event::AssetProgress{done:fetch.received(),total:fetch.total});
                    for w in fetch.requests(){send!(w);}
                }
            },
            _=>{},
        }},
        _=fetch_tick.tick()=>{
            fetch.window.clear();
            if let Err(e)=fetch.stalled(Instant::now()){emit(events,Event::Error(format!("Couldn't download a room mod file: {e}")));}
            for w in fetch.requests(){send!(w);}
        },
        _=ping.tick()=>{
            // A crashed host's connection isn't seen to close for a while: its silence tells first
            // (it answers pings even when its game is paused). Before the match it has longer.
            if heard.elapsed()>(if st.running{HOST_SILENT}else{LOBBY_SILENT}){return Ok(SessionEnd::Dropped(if st.running{"Host stopped answering".into()}else{"The host stopped answering. Their game may have closed or lost its connection.".into()}));}
            send!(Wire::Ping(start.elapsed().as_millis() as u64))
        },
    }}
}

#[cfg(test)]
mod hardening;

#[cfg(test)]
mod tests{
    use super::*;
    pub(super) static LOCAL:std::sync::LazyLock<iroh::address_lookup::memory::MemoryLookup>=std::sync::LazyLock::new(Default::default);
    fn options(name:&str)->Options{let mut o=Options::new(name,"");o.room_codes=false;o.build.app="0.002".into();o.build.btd6="58.0".into();o}
    const MOD:&str=r#"{"api_version":1,"id":"local-test","name":"Local test","version":"1","content":[{"op":"set","path":"/modes/Medium/cash","value":1234}]}"#;

    /// One player's game, as far as the connection knows it: it readies up, loads, sends an
    /// input, hashes every frame in order and acknowledges it (as coop-probe does).
    struct Seat{
        client:Option<Client>,first_host:bool,rejoined:bool,hosting:bool,slot:u8,loaded:[u8;32],mods:bool,
        frames:u64,digest:[u8;32],ticket:Option<Ticket>,room:Option<Room>,prepared:Option<MatchStart>,running:bool,
        set:bool,ready:bool,started:bool,advance:Instant,
        reconnecting:u32,reconnected:bool,away:Vec<Vec<u8>>,resumed:Option<u64>,took_over:bool,seen:Vec<(u8,u64)>,ended:Option<String>,
        /// A game gone out of sync: from frame `.0` its acknowledgements carry a wrong digest, until
        /// it has been resynced `.1` times (a desync that a rebuild fixes, or one that comes back).
        lie:Option<(u64,u32)>,lying:bool,resyncs:Vec<u64>,
    }
    impl Seat{
        fn new(client:Client,first_host:bool)->Self{
            Self{client:Some(client),first_host,rejoined:false,hosting:first_host,slot:0,loaded:[7;32],mods:false,frames:0,digest:[7;32],ticket:None,room:None,prepared:None,running:false,
                set:false,ready:false,started:false,advance:Instant::now(),reconnecting:0,reconnected:false,away:Vec::new(),resumed:None,took_over:false,seen:Vec::new(),ended:None,
                lie:None,lying:false,resyncs:Vec::new()}
        }
        fn host()->(Self,String){
            let seat=Self::new(Client::host(options("Host"),Settings::default()),true);
            let end=Instant::now()+Duration::from_secs(20);
            loop{
                for event in seat.client.as_ref().unwrap().poll().collect::<Vec<_>>(){
                    if let Event::Hosting{invite}=&event{return (seat,invite.clone());}
                    if let Event::Error(e)=&event{panic!("hosting: {e}");}
                }
                assert!(Instant::now()<end,"hosting timed out");std::thread::sleep(Duration::from_millis(5));
            }
        }
        fn join(invite:&str,name:&str)->Self{Self::new(Client::join(options(name),Invite::parse(invite).unwrap()),false)}
        fn rejoin(ticket:Ticket,name:&str)->Self{let mut seat=Self::new(Client::rejoin(options(name),ticket).unwrap(),false);seat.rejoined=true;seat}
        fn send(&self,command:Command){if let Some(c)=&self.client{let _=c.send(command);}}
        /// The digest acknowledged: the real one, or a wrong one while out of sync.
        fn acked(&self)->[u8;32]{let mut d=self.digest;if self.lying{d[0]^=0xff;}d}
        fn step(&mut self,players:usize){
            let Some(client)=&self.client else{return};
            for event in client.poll().collect::<Vec<_>>(){match event{
                Event::Joined{slot}=>self.slot=slot,
                Event::Room(room)=>{
                    if self.first_host&&!self.started{
                        if self.mods&&!self.set{self.send(Command::Mods(vec![ModPackage::new(MOD.into()).unwrap()]));}
                        if room.players.len()==players&&!self.set{
                            let mut settings=room.settings.clone();settings.map="MonkeyMeadow".into();settings.difficulty=2;
                            self.send(Command::Settings(settings));self.set=true;
                        }
                        if self.set&&room.players.len()==players&&room.players.iter().filter(|p|p.slot!=0).all(|p|p.ready){
                            if room.players.iter().any(|p|p.slot==0&&p.ready){self.send(Command::Start);self.started=true;}
                            else if !self.ready{self.send(Command::Ready(true));self.ready=true;}
                        }
                    }else if !self.first_host&&!self.ready&&room.settings.map=="MonkeyMeadow"{self.send(Command::Ready(true));self.ready=true;}
                    self.room=Some(room);
                },
                Event::Prepare(start)=>{self.send(Command::Loaded(self.loaded));self.prepared=Some(start);},
                Event::Running=>{
                    self.running=true;
                    if !self.rejoined{self.send(Command::Input{sequence:1,action:if self.first_host{Action::Place{kind:"DartMonkey".into(),at:[12.0,20.0]}}else{Action::StartRound}});}
                },
                Event::Frame(frame)=>{
                    assert_eq!(frame.number,self.frames+1,"player {} got its frames out of order",self.slot);
                    self.seen.extend(frame.actions.iter().map(|i|(i.slot,i.sequence)));
                    let mut hash=blake3::Hasher::new();hash.update(&self.digest);hash.update(&serde_json::to_vec(&frame).unwrap());
                    self.digest= *hash.finalize().as_bytes();self.frames=frame.number;
                    if let Some((from,times))=self.lie&&frame.number>=from&&self.resyncs.len()<times as usize{self.lying=true;}
                    self.send(Command::Ack{frame:self.frames,digest:self.acked()});
                },
                // Rebuilt from the match's frames (the hash chain from the start) and acknowledged again.
                Event::Resync{frame,history}=>{
                    self.resyncs.push(frame);self.lying=false;
                    self.digest=[7;32];self.frames=0;
                    for f in &history{
                        assert_eq!(f.number,self.frames+1,"a resync's frames in order");
                        let mut hash=blake3::Hasher::new();hash.update(&self.digest);hash.update(&serde_json::to_vec(f).unwrap());
                        self.digest= *hash.finalize().as_bytes();self.frames=f.number;
                        if let Some((from,times))=self.lie&&f.number>=from&&self.resyncs.len()<times as usize{self.lying=true;}
                        self.send(Command::Ack{frame:self.frames,digest:self.acked()});
                    }
                },
                Event::Reconnecting(n)=>self.reconnecting=n,
                Event::Reconnected=>self.reconnected=true,
                Event::Away(slots)=>self.away.push(slots),
                Event::Ticket(ticket)=>self.ticket=Some(ticket),
                Event::Resumed{sequence}=>self.resumed=Some(sequence),
                Event::Host(now)=>{self.hosting=now;self.took_over|=now;},
                Event::Error(e)|Event::Disconnected(e)=>{self.ended.get_or_insert(e);},
                _=>{},
            }}
            if self.hosting&&self.running&&self.advance.elapsed()>Duration::from_millis(25){self.send(Command::Advance);self.advance=Instant::now();}
        }
    }
    /// Steps every seat until `done`, or fails after `seconds` with what the seats last saw.
    fn play(seats:&mut [Seat],players:usize,seconds:u64,what:&str,mut done:impl FnMut(&[Seat])->bool){
        let end=Instant::now()+Duration::from_secs(seconds);
        loop{
            for seat in seats.iter_mut(){seat.step(players);}
            if done(seats){return;}
            if Instant::now()>=end{
                let state:Vec<String>=seats.iter().map(|s|format!("slot {} frames {} running {} hosting {} ended {:?}",s.slot,s.frames,s.running,s.hosting,s.ended)).collect();
                panic!("{what}: timed out ({})",state.join("; "));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn table(players:usize)->Vec<Seat>{
        let (host,invite)=Seat::host();
        let mut seats=vec![host];
        for i in 1..players{seats.push(Seat::join(&invite,&format!("Guest {i}")));}
        // Slots go in the order the host hears the joins: seats[n] is slot n from here on.
        while seats.iter().skip(1).any(|s|s.slot==0){
            for seat in seats.iter_mut().skip(1){for event in seat.client.as_ref().unwrap().poll().collect::<Vec<_>>(){match event{
                Event::Joined{slot}=>seat.slot=slot,Event::Error(e)=>panic!("joining: {e}"),_=>{}}}}
            std::thread::sleep(Duration::from_millis(5));
        }
        seats.sort_by_key(|s|s.slot);
        seats
    }
    fn rejected(mut seat:Seat)->String{
        play(std::slice::from_mut(&mut seat),2,20,"being turned away",|s|s[0].ended.is_some());
        seat.ended.unwrap()
    }

    #[test]
    fn a_guest_is_turned_away_with_the_reason(){
        let (host,invite)=Seat::host();
        let mut other=options("Old");other.build.app="0.001".into();
        let old=rejected(Seat::new(Client::join(other,Invite::parse(&invite).unwrap()),false));
        assert!(old.contains("You're on RustTD6 0.001, the host is on RustTD6 0.002"),"{old}");
        let mut code=invite.clone();let last=code.pop().unwrap();code.push(if last=='0'{'1'}else{'0'});
        let wrong=rejected(Seat::join(&code,"Wrong"));
        assert!(wrong.contains("room code or invite is wrong"),"{wrong}");
        // The room is still open to a matching player afterwards.
        let mut seats=[host,Seat::join(&invite,"Guest")];
        play(&mut seats,2,20,"joining after the rejections",|s|s[0].room.as_ref().is_some_and(|r|r.players.len()==2)&&s[1].slot==1);
    }

    #[test]
    fn players_on_other_protocol_versions_are_both_told_why(){
        for theirs in [VERSION-1,VERSION+1]{
            let (host,invite)=Seat::host();
            let mut other=options("Other");other.protocol=theirs;
            let said=rejected(Seat::new(Client::join(other,Invite::parse(&invite).unwrap()),false));
            assert!(said.contains(if theirs<VERSION{"older than the host's"}else{"the host should"}),"{said}");
            // The host is told too, and its room stays open.
            let mut seats=[host];
            play(&mut seats,2,10,"the host hearing of it",|s|s[0].ended.is_some());
            assert!(seats[0].ended.as_ref().unwrap().contains("tried to join"),"{:?}",seats[0].ended);
        }
    }

    /// A player one protocol version behind (VERSION 33 here means a 32 peer), on an older release:
    /// joining, rejoining or checking for a rejoin during a running match gets the "update your
    /// game" message, never "in progress" or an out-of-sync stop, and the match goes on untouched.
    #[test]
    fn an_older_protocol_peer_is_told_to_update_not_desynced(){
        let older=VERSION-1;
        let old=||{let mut o=options("Old");o.protocol=older;o.build.app="0.001".into();o};
        let update=|said:&str|{
            assert!(said.contains(crate::identity::UPDATE_HINT),"{said}");
            assert!(!said.contains("out of sync")&&said!=IN_PROGRESS&&said!=YOU_WERE_REMOVED,"{said}");
        };
        let mut seats=table(2);
        play(&mut seats,2,40,"the match running",|s|s.iter().all(|p|p.frames>=5&&p.ticket.is_some()));
        // Seat 1's ticket under a fresh network identity (its own stays with the running seat).
        let ticket=Ticket{secret:String::new(),..seats[1].ticket.clone().unwrap()};
        let invite=Invite::parse(&ticket.invite).unwrap();
        // A fresh join, and a rejoin with a real seat's ticket (the version is checked before the key).
        update(&rejected(Seat::new(Client::join(old(),invite),false)));
        let mut back=Seat::new(Client::rejoin(old(),ticket.clone()).unwrap(),false);back.rejoined=true;
        update(&rejected(back));
        // Checking for a rejoin: not offered (a "Rejoin" button would only fail).
        let (_check,answer)=Client::check_rejoin(old(),ticket).unwrap();
        assert_ne!(answer.recv_timeout(Duration::from_secs(20)),Ok(true));
        // The match goes on for both players.
        let at=seats.iter().map(|s|s.frames).max().unwrap();
        play(&mut seats,2,40,"the match going on",|s|s.iter().all(|p|p.frames>=at+10));
        // (A differing frame digest would have stopped them with "out of sync".)
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|&s.ended).collect::<Vec<_>>());
    }

    #[test]
    fn a_player_joining_a_running_match_is_turned_away_and_the_match_goes_on(){
        let (host,invite)=Seat::host();
        let mut seats=[host,Seat::join(&invite,"Guest")];
        play(&mut seats,2,40,"the match running",|s|s.iter().all(|p|p.frames>=5));
        let late=rejected(Seat::join(&invite,"Late"));
        assert_eq!(late,IN_PROGRESS);
        let at=seats[1].frames;
        play(&mut seats,2,40,"the match going on",|s|s.iter().all(|p|p.frames>=at+10));
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|&s.ended).collect::<Vec<_>>());
    }

    #[test]
    fn a_host_closing_the_room_before_the_match_tells_the_guests(){
        let (mut host,invite)=Seat::host();host.first_host=false;
        let mut seats=[host,Seat::join(&invite,"Guest")];
        play(&mut seats,2,20,"joining",|s|s[1].room.as_ref().is_some_and(|r|r.players.len()==2));
        seats[0].client=None;
        play(&mut seats,2,20,"the guest hearing of it",|s|s[1].ended.is_some());
        assert_eq!(seats[1].ended.as_deref(),Some("The host closed the room."));
    }

    #[test]
    fn a_match_gives_every_player_the_same_frames_and_the_hosts_mods(){
        let mut seats=table(3);seats[0].mods=true;
        play(&mut seats,3,40,"a three player match",|s|s.iter().all(|p|p.frames>=40));
        for seat in &seats{
            let start=seat.prepared.as_ref().expect("the match start");
            assert_eq!(start.room.mods.len(),1);assert_eq!(start.room.mods[0].id,"local-test");
            assert_eq!(start.room.settings.map,"MonkeyMeadow");
            // Every player's first input is in the frames, once.
            for slot in 0..3{assert_eq!(seat.seen.iter().filter(|i|**i==(slot,1)).count(),1,"player {} saw slot {slot}'s input",seat.slot);}
            assert!(seat.ended.is_none(),"{:?}",seat.ended);
        }
        same_frames(&mut seats);
    }

    #[test]
    fn different_starting_states_stop_the_match_before_it_runs(){
        let mut seats=table(2);seats[1].loaded=[8;32];
        play(&mut seats,2,30,"a desync at the start",|s|s.iter().all(|p|p.ended.is_some()));
        assert!(seats[0].ended.as_ref().unwrap().contains("Initial simulation states differ"),"{:?}",seats[0].ended);
        assert!(seats.iter().all(|s|!s.running&&s.frames==0));
    }

    /// A guest whose game goes out of sync at frame 20 is resynced, not taken out: it is told the
    /// first frame that differed, rebuilds from the match's frames, and plays on with everyone.
    #[test]
    fn a_desynced_guest_is_resynced_and_plays_on(){
        let mut seats=table(3);seats[2].lie=Some((20,1));
        play(&mut seats,3,60,"the desync and the resync",|s|s[2].resyncs.len()==1&&s.iter().all(|p|p.frames>=60));
        assert_eq!(seats[2].resyncs,vec![20],"named at the first frame that differed");
        assert!(seats.iter().all(|p|p.ended.is_none()),"{:?}",seats.iter().map(|p|&p.ended).collect::<Vec<_>>());
        assert!(seats[1].resyncs.is_empty()&&seats[0].resyncs.is_empty(),"only the one out of sync");
        // Away while it rebuilt, then back.
        assert!(seats[0].away.iter().any(|a|a==&[2]),"{:?}",seats[0].away);
        same_frames(&mut seats);
        assert_eq!(seats[0].away.last(),Some(&Vec::new()));
        assert!(seats.iter().all(|p|p.digest==seats[0].digest),"everyone's state agrees again");
    }

    /// A desync that comes back after every rebuild: resynced MAX_RESYNCS times, then taken out
    /// with the frame named; the others play on.
    #[test]
    fn a_guest_that_stays_out_of_sync_is_taken_out_after_its_resyncs(){
        let mut seats=table(3);seats[2].lie=Some((10,u32::MAX));
        play(&mut seats,3,60,"the resyncs running out",|s|s[2].ended.is_some());
        assert_eq!(seats[2].resyncs.len(),MAX_RESYNCS as usize,"{:?}",seats[2].resyncs);
        let why=seats[2].ended.clone().unwrap();
        assert!(why.contains("went out of sync with the match at frame "),"{why}");
        let at=seats[0].frames;
        play(&mut seats[..2],3,60,"the rest playing on",|s|s.iter().all(|p|p.frames>=at+20));
        assert!(seats[0].ended.is_none()&&seats[1].ended.is_none());
    }

    /// Both at once: one guest's connection drops and comes back (lost packets: the frames it
    /// missed are sent again) while the other goes out of sync and is resynced.
    #[test]
    fn a_desync_while_another_guest_reconnects_is_resynced(){
        let mut seats=table(3);
        play(&mut seats,3,40,"the first frames",|s|s.iter().all(|p|p.frames>=15));
        seats[2].lie=Some((seats[2].frames+3,1));
        seats[1].send(Command::DropConnection);
        play(&mut seats,3,60,"the drop and the desync",|s|s[1].reconnected&&s[2].resyncs.len()==1&&s.iter().all(|p|p.frames>=60));
        assert!(seats.iter().all(|p|p.ended.is_none()),"{:?}",seats.iter().map(|p|&p.ended).collect::<Vec<_>>());
        same_frames(&mut seats);
        assert!(seats.iter().all(|p|p.digest==seats[0].digest),"everyone's state agrees again");
    }

    #[test]
    fn a_guest_whose_connection_drops_reconnects_and_misses_nothing(){
        let mut seats=table(2);
        play(&mut seats,2,40,"the first frames",|s|s.iter().all(|p|p.frames>=15));
        seats[1].send(Command::DropConnection);
        // An input made while the connection is down still arrives, once.
        play(&mut seats,2,40,"noticing the drop",|s|s[1].reconnecting>0);
        seats[1].send(Command::Input{sequence:2,action:Action::StartRound});
        let at=seats[0].frames;
        play(&mut seats,2,60,"reconnecting",|s|s[1].reconnected&&s.iter().all(|p|p.frames>=at+30));
        assert_eq!(seats[1].seen.iter().filter(|i|**i==(1,2)).count(),1);
        assert_eq!(seats[0].seen.iter().filter(|i|**i==(1,2)).count(),1);
        // The host said the player was away, then back.
        assert!(seats[0].away.iter().any(|a|a==&[1]),"{:?}",seats[0].away);
        assert_eq!(seats[0].away.last(),Some(&Vec::new()));
        assert!(seats.iter().all(|s|s.ended.is_none()));
        same_frames(&mut seats);
    }

    #[test]
    fn a_guest_whose_game_closed_rejoins_with_its_ticket(){
        let mut seats=table(2);
        play(&mut seats,2,40,"the first frames",|s|s.iter().all(|p|p.frames>=15&&p.seen.contains(&(1,1))));
        let ticket=seats[1].ticket.clone().expect("a rejoin ticket");
        assert_eq!(ticket.slot,1);
        seats[1].client.take().unwrap().suspend();
        // The match goes on for the host; the seat is still theirs to take back.
        let at=seats[0].frames;
        play(&mut seats[..1],2,60,"the host going on alone",|s|s[0].frames>=at+10);
        let (check,free)=Client::check_rejoin(options("Guest 1"),ticket.clone()).unwrap();
        let end=Instant::now()+Duration::from_secs(30);
        while !check.is_closed(){assert!(Instant::now()<end,"the rejoin check timed out");seats[0].step(2);std::thread::sleep(Duration::from_millis(5));}
        assert_eq!(free.try_recv(),Ok(true));
        // Someone else with the ticket's key but another network identity doesn't get the seat.
        let mut stolen=ticket.clone();stolen.secret=String::new();
        let mut thief=[Seat::rejoin(stolen,"Thief")];
        let end=Instant::now()+Duration::from_secs(60);
        while thief[0].ended.is_none(){assert!(Instant::now()<end,"the stolen ticket was never refused");seats[0].step(2);thief[0].step(2);std::thread::sleep(Duration::from_millis(5));}
        assert!(!thief[0].running);
        seats[1]=Seat::rejoin(ticket,"Guest 1");
        let at=seats[0].frames;
        play(&mut seats,2,60,"rejoining",|s|s[1].running&&s[1].frames>=at+10&&s[0].frames>=at+10);
        // It has every frame from the first, and the host knows its last input.
        assert_eq!(seats[1].resumed,Some(1));
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|s.ended.clone()).collect::<Vec<_>>());
        same_frames(&mut seats);
    }

    #[test]
    fn when_the_hosts_game_closes_a_guest_takes_over_and_the_host_can_rejoin(){
        let mut seats=table(3);
        play(&mut seats,3,40,"the first frames",|s|s.iter().all(|p|p.frames>=15));
        let ticket=seats[0].ticket.clone().expect("the host's rejoin ticket");
        assert_eq!(ticket.hosts.iter().filter(|h|!h.is_empty()).count(),3);
        seats[0].client.take().unwrap().suspend();
        let at=seats[1].frames.max(seats[2].frames);
        play(&mut seats[1..],3,90,"the takeover",|s|s[0].took_over&&s[0].hosting&&s.iter().all(|p|p.frames>=at+10));
        assert!(!seats[2].took_over,"only the lowest slot takes over");
        seats[0]=Seat::rejoin(ticket,"Host");
        let at=seats[1].frames;
        play(&mut seats,3,90,"the old host rejoining",|s|s[0].running&&s.iter().all(|p|p.frames>=at+10));
        assert!(!seats[0].hosting);
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|s.ended.clone()).collect::<Vec<_>>());
        same_frames(&mut seats);
    }

    #[test]
    fn guest_commands_never_overflow_during_reconnect(){
        let mut seats=table(2);
        play(&mut seats,2,40,"the first frames",|s|s.iter().all(|p|p.frames>=2));
        seats[1].send(Command::DropConnection);
        play(&mut seats,2,40,"noticing the drop",|s|s[1].reconnecting>0);
        // >256 commands sent across the 1s reconnect sleep: worker keeps draining them without blocking.
        let c=seats[1].client.as_ref().unwrap();
        for _batch in 0..5{
            for _ in 0..100{c.send(Command::Advance).expect("command channel stayed drained during reconnect");}
            std::thread::sleep(Duration::from_millis(10));
        }
        seats[1].send(Command::Input{sequence:2,action:Action::StartRound});
        let at=seats[0].frames;
        play(&mut seats,2,60,"reconnecting after burst",|s|s[1].reconnected&&s.iter().all(|p|p.frames>=at+30));
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|s.ended.clone()).collect::<Vec<_>>());
        same_frames(&mut seats);
    }

    #[test]
    fn a_guest_sending_startup_and_ack_bursts_never_disconnects(){
        let mut seats=table(2);
        play(&mut seats,2,40,"initial frame",|s|s.iter().all(|p|p.frames>=1));
        // Burst 80 inputs immediately (simulating Named Monkeys + cursor + 3x speed Acks in <1s).
        for seq in 2..=81u64{
            seats[1].send(Command::Input{sequence:seq,action:Action::Pointer{at:[seq as f32,10.0]}});
        }
        let target=seats[0].frames+40;
        play(&mut seats,2,60,"burst frames",|s|s.iter().all(|p|p.frames>=target)&&s[1].seen.contains(&(1,81)));
        assert!(seats.iter().all(|s|s.ended.is_none()),"{:?}",seats.iter().map(|s|s.ended.clone()).collect::<Vec<_>>());
        same_frames(&mut seats);
    }

    /// Stops the frames and checks every seat hashed the same ones (the digests chain every frame
    /// from the first, so equal digests at the same frame mean the same match so far).
    fn same_frames(seats:&mut [Seat]){
        for seat in seats.iter_mut(){seat.hosting=false;}
        let players=seats.len();
        let mut last=(0,Instant::now());
        play(seats,players,30,"the frames settling",|s|{
            let top=s.iter().map(|p|p.frames).max().unwrap();
            if top!=last.0{last=(top,Instant::now());}
            s.iter().all(|p|p.frames==top)&&last.1.elapsed()>Duration::from_millis(400)
        });
        for seat in seats.iter(){assert_eq!(seat.digest,seats[0].digest,"player {} has other frames",seat.slot);}
    }
}

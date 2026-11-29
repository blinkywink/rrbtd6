use super::*;
use iroh::{Endpoint,endpoint::{Connection,RecvStream,SendStream,presets}};
use std::{collections::VecDeque,path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Receiver,SyncSender}},time::{Duration,Instant}};
use tokio::sync::{mpsc as channel,oneshot};

#[derive(Clone)]
pub struct Options{
    pub name:String,pub identity:String,pub force_relay:bool,
    /// Hashed on the worker, never read on a render frame. Missing files fail closed.
    pub identity_files:Vec<PathBuf>,
}
impl Options{pub fn new(name:impl Into<String>,identity:impl Into<String>)->Self{Self{name:name.into(),identity:identity.into(),force_relay:false,identity_files:Vec::new()}}}
pub struct Client{tx:channel::Sender<Command>,rx:Receiver<Event>,stop:Arc<AtomicBool>}
impl Client{
    pub fn host(options:Options,settings:Settings)->Self{Self::spawn(options,Some(settings),None,None)}
    pub fn join(options:Options,invite:Invite)->Self{Self::spawn(options,None,Some(invite),None)}
    /// Back into a running match after closing the game (a saved Ticket): the match replays
    /// from its start, then goes on live.
    pub fn rejoin(options:Options,ticket:Ticket)->Result<Self,String>{let invite=Invite::parse(&ticket.invite)?;Ok(Self::spawn(options,None,Some(invite),Some(ticket)))}
    fn spawn(options:Options,settings:Option<Settings>,invite:Option<Invite>,ticket:Option<Ticket>)->Self{
        let (tx,commands)=channel::channel(64);let (events,rx)=mpsc::sync_channel(256);
        let stop=Arc::new(AtomicBool::new(false));let shutdown=stop.clone();let failed=events.clone();
        if std::thread::Builder::new().name("private-coop".into()).spawn(move||{
            let result=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
            match result{
                Ok(runtime)=>{if let Err(error)=runtime.block_on(run(options,settings,invite,ticket,commands,&events,shutdown)){emit(&events,Event::Error(error));}},
                Err(_)=>emit(&events,Event::Error("Could not start networking".into())),
            }
        }).is_err(){emit(&failed,Event::Error("Could not start the connection worker".into()));}
        Self{tx,rx,stop}
    }
    pub fn send(&self,command:Command)->Result<(),String>{self.tx.try_send(command).map_err(|_|"Connection is busy or closed".into())}
    pub fn is_closed(&self)->bool{self.tx.is_closed()}
    pub fn poll(&self)->impl Iterator<Item=Event>+'_ {self.rx.try_iter()}
}
impl Drop for Client{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);let _=self.tx.try_send(Command::Leave);}}
fn emit(events:&SyncSender<Event>,event:Event){let _=events.try_send(event);}
fn error(e:impl std::fmt::Display)->String{format!("{e}")}
async fn read(recv:&mut RecvStream)->Result<Wire,String>{
    let mut length=[0;4];recv.read_exact(&mut length).await.map_err(error)?;
    let length=u32::from_le_bytes(length) as usize;
    if length==0||length>MAX_FRAME{return Err("Invalid network frame length".into());}
    let mut body=vec![0;length];recv.read_exact(&mut body).await.map_err(error)?;
    serde_json::from_slice(&body).map_err(|_|"Invalid network message".into())
}
async fn write(send:&mut SendStream,message:&Wire)->Result<(),String>{
    let body=serde_json::to_vec(message).map_err(error)?;
    if body.len()>MAX_FRAME{return Err("Network message too large".into());}
    tokio::time::timeout(Duration::from_secs(8),async{
        send.write_all(&(body.len() as u32).to_le_bytes()).await.map_err(error)?;
        send.write_all(&body).await.map_err(error)
    }).await.map_err(|_|"Connection timed out".to_owned())?
}
async fn run(mut options:Options,settings:Option<Settings>,invite:Option<Invite>,ticket:Option<Ticket>,commands:channel::Receiver<Command>,events:&SyncSender<Event>,stop:Arc<AtomicBool>)->Result<(),String>{
    if !options.identity_files.is_empty(){
        use std::io::Read;
        let mut hash=blake3::Hasher::new();hash.update(options.identity.as_bytes());
        let mut buffer=[0;64*1024];
        for path in &options.identity_files{
            let mut file=std::fs::File::open(path).map_err(|_|"Game data could not be checked".to_owned())?;
            hash.update(&file.metadata().map_err(error)?.len().to_le_bytes());
            loop{let n=file.read(&mut buffer).map_err(error)?;if n==0{break;}hash.update(&buffer[..n]);}
        }
        options.identity=hash.finalize().to_hex().to_string();
    }
    let mut builder=Endpoint::builder(presets::N0).alpns(vec![ALPN.to_vec()]);
    if options.force_relay{builder=builder.clear_ip_transports();}
    let endpoint=builder.bind().await.map_err(|_|"Could not open the peer connection".to_owned())?;
    let work=async{
        tokio::time::timeout(Duration::from_secs(25),endpoint.online()).await.map_err(|_|"Relay service could not be reached. Check your internet connection.".to_owned())?;
        if let Some(settings)=settings{host(&endpoint,&options,settings,commands,events).await}
        else{guest(&endpoint,&options,invite.ok_or("Invite is missing")?,ticket,commands,events).await}
    };
    let cancelled=async{while !stop.load(Ordering::Relaxed){tokio::time::sleep(Duration::from_millis(50)).await;}};
    let result=tokio::select!{result=work=>result,_=cancelled=>Ok(())};
    let _=tokio::time::timeout(Duration::from_secs(2),endpoint.close()).await;
    result
}

enum Inbound{
    Join{hello:Wire,peer:String,tx:channel::Sender<Wire>,reply:oneshot::Sender<Result<(u8,u64,Room,String),String>>},
    Message(u8,u64,Wire),Left(u8,u64),
}
/// A connected guest. `cursor`: catching up after a rejoin, the next history frame to send (live
/// frames reach it once it has them all).
struct Peer{slot:u8,generation:u64,tx:channel::Sender<Wire>,cursor:Option<u64>}
fn match_event(events:&SyncSender<Event>,message:&Wire)->Result<(),String>{
    let event=match message{Wire::Prepare(start)=>Event::Prepare(start.clone()),Wire::Running=>Event::Running,Wire::Frame(frame)=>Event::Frame(frame.clone()),_=>return Ok(())};
    events.try_send(event).map_err(|_|"Simulation consumer stopped reading; match closed".into())
}
fn publish_match(peers:&[Peer],events:&SyncSender<Event>,message:Wire)->Result<(),String>{
    for peer in peers.iter().filter(|p|p.cursor.is_none()){peer.tx.try_send(message.clone()).map_err(|_|"A player stopped receiving match data".to_owned())?;}
    match_event(events,&message)
}
fn game_message(flow:&mut match_flow::Flow,slot:u8,message:Wire)->Result<Option<Wire>,String>{
    match message{
        Wire::Loaded(digest)=>Ok(flow.loaded(slot,digest)?.then_some(Wire::Running)),
        Wire::Input{sequence,action}=>{flow.input(slot,sequence,action)?;Ok(None)},
        Wire::Ack{frame,digest}=>{flow.ack(slot,frame,digest)?;Ok(None)},
        _=>Err("Invalid match request".into()),
    }
}
/// A fresh random secret (hex), for invites and rejoin keys.
fn secret()->Result<String,String>{
    let mut bytes=[0;16];getrandom::fill(&mut bytes).map_err(|_|"Secure invite generation failed")?;
    Ok(bytes.iter().map(|b|format!("{b:02x}")).collect())
}
fn same_token(a:&str,b:&str)->bool{a.len()==b.len()&&a.as_bytes().iter().zip(b.as_bytes()).fold(0u8,|n,(a,b)|n|(a^b))==0}

/// A match being hosted: the room, its invite token, this player's slot and rejoin key, and the
/// match's order with every frame of it.
struct Hosting{state:State,token:String,key:String,me:u8,flow:match_flow::Flow,history:Vec<Frame>,
    /// After a host takeover: frames wait until these players are back, or the time is up.
    hold:Option<(Instant,Vec<u8>)>}
/// The players' addresses by slot (a ticket's hosts).
fn addresses(room:&Room)->Vec<String>{
    (0..MAX_PLAYERS as u8).map(|s|room.players.iter().find(|p|p.slot==s).map_or(String::new(),|p|p.endpoint.clone())).collect()
}
/// A rejoining player's frames don't match this host's: the match went on without them.
const MOVED_ON:&str="The match went on without you. Rejoin it from the Co-op screen.";

async fn host(endpoint:&Endpoint,options:&Options,settings:Settings,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let mut state=State::new(settings,&options.name)?;
    let key=secret()?;
    if let Some(p)=state.room.players.first_mut(){p.endpoint=endpoint.id().to_string();p.key_hash=key_hash(&key);}
    let token=secret()?;
    let invite=Invite{endpoint:endpoint.id(),token:token.clone()};
    emit(events,Event::Hosting{invite:invite.encode()});emit(events,Event::Joined{slot:0});emit(events,Event::Room(state.room.clone()));
    serve(endpoint,options,Hosting{state,token,key,me:0,flow:Default::default(),history:Vec::new(),hold:None},commands,events).await
}

/// The host's loop: the room until the match starts, then the match's frames.
async fn serve(endpoint:&Endpoint,options:&Options,hosting:Hosting,mut commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let Hosting{mut state,token,key:own_key,me,mut flow,mut history,mut hold}=hosting;
    let (incoming,mut inbox)=channel::channel(128);let mut tasks=tokio::task::JoinSet::new();
    let mut peers=Vec::<Peer>::new();let mut generation=0;
    let mut store=AssetStore::new();
    let mut watchdog=tokio::time::interval(Duration::from_secs(1));let mut waiting_since=None;
    // Rejoining (every frame of the match is kept: a player back after closing the game replays
    // them all; rejoin keys are checked against the room's hashes): players leaving on purpose,
    // and who was last announced away.
    let mut leaving:Vec<u8>=Vec::new();let mut announced_away:Vec<u8>=Vec::new();
    let mut pump=tokio::time::interval(Duration::from_millis(20));
    loop{
        let before=state.room.revision;
        let progress=flow.progress;
        tokio::select!{
            command=commands.recv()=>match command{
                Some(Command::Assets(assets))=>{store=assets;},
                Some(Command::Fetch(_)|Command::DropConnection)=>{},
                Some(Command::Mods(mods))=>{if flow.start.is_some(){emit(events,Event::Error("Match mods are locked".into()));}else if let Err(e)=state.mods(me,mods){emit(events,Event::Error(e));}},
                Some(Command::Settings(settings))=>{if flow.start.is_some(){emit(events,Event::Error("Match settings are locked".into()));}else if let Err(e)=state.settings(me,settings){emit(events,Event::Error(e));}},
                Some(Command::Ready(ready))=>{if flow.start.is_none(){state.ready(me,ready)?;}},
                Some(Command::Profile(profile))=>{if flow.start.is_none(){let _=state.profile(me,profile);}},
                Some(Command::Start)=>{match flow.begin(&state.room){
                    Ok(start)=>{
                        // What rejoining this match needs, with everyone's address (a host takeover).
                        emit(events,Event::Ticket(Ticket{invite:Invite{endpoint:endpoint.id(),token:token.clone()}.encode(),slot:me,key:own_key.clone(),hosts:addresses(&start.room)}));
                        publish_match(&peers,events,Wire::Prepare(start))?
                    },
                    Err(e)=>emit(events,Event::Error(e)),
                }},
                // (Held just after a takeover, for the others to come back first.)
                Some(Command::Advance)=>{if hold.is_none(){if let Some(frame)=flow.advance()?{
                    history.push(frame.clone());
                    publish_match(&peers,events,Wire::Frame(frame))?;
                }}},
                Some(Command::Loaded(digest))=>{if let Some(w)=game_message(&mut flow,me,Wire::Loaded(digest))?{publish_match(&peers,events,w)?;}},
                Some(Command::Input{sequence,action})=>{game_message(&mut flow,me,Wire::Input{sequence,action})?;},
                Some(Command::Ack{frame,digest})=>{game_message(&mut flow,me,Wire::Ack{frame,digest})?;},
                Some(Command::Leave)|None=>{
                    // Leaving a running match on purpose: the others carry it on (one of them hosts).
                    if flow.running{for peer in &peers{let _=peer.tx.try_send(Wire::Bye);}tokio::time::sleep(Duration::from_millis(300)).await;}
                    break
                },
            },
            incoming_connection=endpoint.accept()=>{
                let Some(connection)=incoming_connection else{break};
                // Bound unauthenticated handshake work as well as the room's player count.
                if tasks.len()>=8{drop(connection);continue;}
                let incoming=incoming.clone();
                tasks.spawn(async move{
                    if let Ok(Ok(conn))=tokio::time::timeout(Duration::from_secs(8),connection).await{
                        serve_peer(conn,incoming).await;
                    }
                });
            },
            message=inbox.recv()=>match message{
                Some(Inbound::Join{hello,peer,tx,reply})=>{
                    let result=match hello{
                        Wire::Hello{version,token:provided,identity,name}=>{
                            if version!=VERSION{Err("Client protocol versions differ".into())}
                            else if !same_token(&token,&provided){Err("Invite is invalid or has expired".into())}
                            else if identity!=options.identity{Err("You and the host are on different versions (game builds or extracted data differ). Close RustTD6 and open it again to update it, and keep BTD6 updated in Steam or Epic.".into())}
                            else if flow.start.is_some(){Err("Match is already in progress".into())}
                            else{
                                let key=secret()?;
                                state.join_from(&name,peer,key_hash(&key)).map(|slot|{generation+=1;peers.push(Peer{slot,generation,tx,cursor:None});(slot,generation,state.room.clone(),key)})
                            }
                        },
                        // A player dropped mid-match, back with their key: the frames they missed
                        // follow, after what this player's inputs the host has.
                        Wire::Rejoin{version,token:provided,identity,slot,key,next_frame,acks,ahead}=>'rejoin:{
                            // Keys are checked against the room's hashes (a new host never knew them).
                            let listed=flow.start.as_ref().and_then(|s|s.room.players.iter().find(|p|p.slot==slot)).is_some_and(|p|!p.key_hash.is_empty()&&same_token(&p.key_hash,&key_hash(&key)));
                            if version!=VERSION{break 'rejoin Err("Client protocol versions differ".into());}
                            if !same_token(&token,&provided){break 'rejoin Err("Invite is invalid or has expired".into());}
                            if identity!=options.identity{break 'rejoin Err("You and the host are on different versions".into());}
                            if !flow.running||slot==me||flow.slots_left(slot)||!listed{break 'rejoin Err(YOU_WERE_REMOVED.into());}
                            // Just after a takeover: frames the last host sent that this one lacks come
                            // first (only then: a player can't add frames to a match under way).
                            for frame in ahead{
                                if frame.number<flow.next_frame(){
                                    if (frame.number as usize).checked_sub(1).and_then(|i|history.get(i))!=Some(&frame){break 'rejoin Err(MOVED_ON.into());}
                                }else if hold.is_none()||!frame.valid(&state.room)||flow.adopt(&frame).is_err(){break 'rejoin Err(MOVED_ON.into());}
                                else{history.push(frame.clone());publish_match(&peers,events,Wire::Frame(frame))?;}
                            }
                            // Its old connection may not have been seen to drop yet (a closed game
                            // doesn't say goodbye): the key wins, and that one is let go.
                            if !flow.is_away(slot){peers.retain(|p|p.slot!=slot);flow.set_away(slot)?;}
                            generation+=1;
                            let _=tx.try_send(Wire::Resume{sequence:flow.sequence(slot)});
                            // Back after closing the game: the match's start first (the frames follow).
                            if next_frame<=1{if let Some(start)=&flow.start{let _=tx.try_send(Wire::Prepare(start.clone()));let _=tx.try_send(Wire::Running);}}
                            for (frame,digest) in acks{flow.ack(slot,frame,digest)?;}
                            peers.push(Peer{slot,generation,tx,cursor:Some(next_frame.max(1))});
                            Ok((slot,generation,state.room.clone(),key))
                        },_=>Err("Invalid join request".into()),
                    };
                    let _=reply.send(result);
                },
                Some(Inbound::Message(slot,id,message))=>{
                    if let Some(peer)=peers.iter().find(|p|p.slot==slot&&p.generation==id){
                        match message{
                            Wire::Ready(ready)=>{if flow.start.is_none(){let _=state.ready(slot,ready);}},
                            Wire::Profile(profile)=>{if flow.start.is_none(){let _=state.profile(slot,profile);}},
                            Wire::Ping(n)=>{let _=peer.tx.try_send(Wire::Pong(n));},
                            Wire::Bye=>{leaving.push(slot);},
                            // Only files the room lists, a chunk at a time.
                            Wire::AssetRequest{digest,offset}=>{
                                let listed=state.room.mods.iter().flat_map(|m|&m.assets).any(|f|f.digest==digest);
                                if let Some(bytes)=store.get(&digest).filter(|_|listed){
                                    let start=(offset as usize).min(bytes.len());let end=(start+mods::ASSET_CHUNK).min(bytes.len());
                                    use base64::Engine as _;
                                    let data=base64::engine::general_purpose::STANDARD.encode(&bytes[start..end]);
                                    let _=peer.tx.try_send(Wire::AssetChunk{digest,offset:start as u64,data});
                                }else{let _=peer.tx.try_send(Wire::Reject("That mod file isn't in this room".into()));}
                            },
                            // A guest's input out of order (or from a match it isn't in) is refused, not
                            // the end of the room.
                            Wire::Input{sequence,action}=>{if let Err(e)=flow.input(slot,sequence,action){let _=peer.tx.try_send(Wire::Reject(e));}},
                            message @ (Wire::Loaded(_)|Wire::Ack{..})=>{if let Some(w)=game_message(&mut flow,slot,message)?{publish_match(&peers,events,w)?;}},
                            _=>{let _=peer.tx.try_send(Wire::Reject("Only the host can change room settings".into()));},
                        }
                    }
                },
                Some(Inbound::Left(slot,id))=>{
                    if peers.iter().any(|p|p.slot==slot&&p.generation==id){
                        // A running match waits RECONNECT_ATTEMPTS seconds for them to rejoin, then goes
                        // on without them (their towers and cash go to the others).
                        let on_purpose=leaving.contains(&slot);leaving.retain(|s|*s!=slot);
                        if flow.running&&slot!=me&&!on_purpose{peers.retain(|p|!(p.slot==slot&&p.generation==id));flow.set_away(slot)?;continue;}
                        if flow.start.is_some(){flow.drop_player(slot)?;peers.retain(|p|p.slot!=slot);continue;}
                        peers.retain(|p|p.slot!=slot);state.leave(slot);
                    }
                },None=>break,
            },
            _=tasks.join_next(),if !tasks.is_empty()=>{},
            _=watchdog.tick()=>{},
            _=pump.tick(),if peers.iter().any(|p|p.cursor.is_some())=>{},
        }
        // Catching-up players: the history, a batch at a time, then live.
        for peer in peers.iter_mut(){
            while let Some(next)=peer.cursor{
                let from=(next as usize).saturating_sub(1);
                if from>=history.len(){peer.cursor=None;break;}
                let batch:Vec<Frame>=history[from..(from+REJOIN_BATCH).min(history.len())].to_vec();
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
        if let Some((until,slots))=&hold{if Instant::now()>=*until||slots.iter().all(|&s|!flow.is_away(s)||flow.slots_left(s)){hold=None;}}
        if flow.waiting(){
            if progress!=flow.progress||waiting_since.is_none(){waiting_since=Some(Instant::now());}
            if waiting_since.is_some_and(|t:Instant|t.elapsed()>Duration::from_secs(30)){return Err("A player stopped loading or acknowledging simulation frames".into());}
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
    tasks.abort_all();emit(events,Event::Disconnected("Room closed".into()));Ok(())
}

/// Seconds the host may be unreachable before the next player takes the match over, and the
/// takeover's wait for the others to come back before frames go on.
const TAKEOVER_AFTER:Duration=Duration::from_secs(3);
/// A running match's host heard nothing from this long is taken as gone.
const HOST_SILENT:Duration=Duration::from_secs(5);
const TAKEOVER_HOLD:Duration=Duration::from_secs(10);

/// Host takeover (the host left the running match or crashed): this player, the lowest still in
/// it, hosts it from the frames it has; the others come here with their rejoin keys.
async fn take_over(endpoint:&Endpoint,options:&Options,st:GuestState,token:String,commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let start=st.start.clone().ok_or("No match to host")?;
    let mut flow=match_flow::Flow::resume(start.clone(),&st.history,st.slot)?;
    // Its own inputs not yet in a frame are ordered here now.
    for (n,action) in &st.unconfirmed{flow.input(st.slot,*n,action.clone())?;}
    // A host who said goodbye left the match; a crashed one is away and may rejoin.
    if st.host_left&&!flow.slots_left(st.host){flow.drop_player(st.host)?;}
    let back:Vec<u8>=start.room.players.iter().map(|p|p.slot).filter(|&s|s!=st.slot&&s!=st.host&&!st.left[s as usize]&&!st.away.contains(&s)).collect();
    emit(events,Event::Host);
    emit(events,Event::Ticket(Ticket{invite:Invite{endpoint:endpoint.id(),token:token.clone()}.encode(),..st.ticket.clone()}));
    let hosting=Hosting{state:State{room:start.room},token,key:st.key,me:st.slot,flow,history:st.history,hold:Some((Instant::now()+TAKEOVER_HOLD,back))};
    serve(endpoint,options,hosting,commands,events).await
}

async fn serve_peer(conn:Connection,incoming:channel::Sender<Inbound>){
    let result=async{
        let (mut send,mut recv)=tokio::time::timeout(Duration::from_secs(8),conn.accept_bi()).await.map_err(error)?.map_err(error)?;
        let hello=tokio::time::timeout(Duration::from_secs(8),read(&mut recv)).await.map_err(error)??;
        let (tx,mut messages)=channel::channel(32);let (reply,answer)=oneshot::channel();
        incoming.send(Inbound::Join{hello,peer:conn.remote_id().to_string(),tx,reply}).await.map_err(error)?;
        let accepted=answer.await.map_err(error)?;
        let (slot,generation,room,key)=match accepted{
            Ok(v)=>v,Err(e)=>{
                write(&mut send,&Wire::Reject(e)).await?;send.finish().map_err(error)?;
                let _=tokio::time::timeout(Duration::from_secs(2),send.stopped()).await;
                return Ok::<(),String>(());
            },
        };
        if write(&mut send,&Wire::Welcome{version:VERSION,slot,room,key}).await.is_err(){let _=incoming.send(Inbound::Left(slot,generation)).await;return Ok(());}
        let reader=async{
            let mut window=Instant::now();let mut count=0;
            loop{
                let message=read(&mut recv).await?;
                if window.elapsed()>Duration::from_secs(1){window=Instant::now();count=0;}
                count+=1;if count>64{return Err("Too many room requests".into());}
                incoming.send(Inbound::Message(slot,generation,message)).await.map_err(error)?;
            }
            #[allow(unreachable_code)] Ok::<(),String>(())
        };
        let writer=async{while let Some(message)=messages.recv().await{write(&mut send,&message).await?;}Ok::<(),String>(())};
        tokio::select!{_=reader=>{},_=writer=>{},_=conn.closed()=>{}}
        let _=incoming.send(Inbound::Left(slot,generation)).await;
        Ok(())
    }.await;
    let _=result;conn.close(0u32.into(),b"room connection closed");
}

/// A guest's downloads of room mod art: one file at a time, requests paced under the host's
/// 64-messages-a-second limit, each file checked against its hash.
#[derive(Default)]
struct Fetch{queue:Vec<AssetFile>,active:Option<(AssetFile,Vec<u8>,u64)>,total:u64,done:u64,window:Vec<Instant>}
impl Fetch{
    fn received(&self)->u64{self.done+self.active.as_ref().map_or(0,|a|a.1.len() as u64)}
    /// Asks for the next chunks (up to four outstanding, at most 24 requests per 250 ms window).
    async fn pump(&mut self,send:&mut SendStream)->Result<(),String>{
        // Empty files are written by the player directly; nothing to ask for.
        self.queue.retain(|f|f.size>0);
        if self.active.is_none(){
            if self.queue.is_empty(){return Ok(());}
            let f=self.queue.remove(0);self.active=Some((f,Vec::new(),0));
        }
        let Some((f,bytes,asked))=&mut self.active else{return Ok(())};
        while *asked<f.size&&(*asked-bytes.len() as u64)<4*mods::ASSET_CHUNK as u64&&self.window.len()<8{
            write(send,&Wire::AssetRequest{digest:f.digest.clone(),offset:*asked}).await?;
            *asked+=mods::ASSET_CHUNK as u64;self.window.push(Instant::now());
        }
        Ok(())
    }
    /// A chunk; the whole file once it is complete and matches its hash.
    fn chunk(&mut self,digest:&str,offset:u64,data:&[u8])->Result<Option<Vec<u8>>,String>{
        let Some((f,bytes,_))=&mut self.active else{return Ok(None)};
        if f.digest!=digest||offset!=bytes.len() as u64{return Err("Mod file chunks arrived out of order".into());}
        bytes.extend_from_slice(data);
        if bytes.len() as u64>f.size{return Err("A mod file is larger than listed".into());}
        if bytes.len() as u64==f.size{
            let (f,bytes,_)=self.active.take().unwrap();
            if blake3::hash(&bytes).to_hex().as_str()!=f.digest{return Err("A mod file didn't match its hash".into());}
            return Ok(Some(bytes));
        }
        Ok(None)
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

async fn open(endpoint:&Endpoint,invite:&Invite,hello:&Wire,timeout:u64)->Result<(Connection,SendStream,RecvStream,Wire),String>{
    let conn=tokio::time::timeout(Duration::from_secs(timeout),endpoint.connect(invite.endpoint,ALPN)).await.map_err(|_|"Could not reach this room. The invite may have expired.".to_owned())?.map_err(|_|"Could not connect to the host".to_owned())?;
    let (mut send,mut recv)=conn.open_bi().await.map_err(error)?;
    write(&mut send,hello).await?;
    let welcome=tokio::time::timeout(Duration::from_secs(12),read(&mut recv)).await.map_err(|_|"Host did not answer the join request".to_owned())??;
    Ok((conn,send,recv,welcome))
}

async fn guest(endpoint:&Endpoint,options:&Options,invite:Invite,ticket:Option<Ticket>,mut commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let hello=match &ticket{
        Some(t)=>Wire::Rejoin{version:VERSION,token:invite.token.clone(),identity:options.identity.clone(),slot:t.slot,key:t.key.clone(),next_frame:1,acks:Vec::new(),ahead:Vec::new()},
        None=>Wire::Hello{version:VERSION,token:invite.token.clone(),identity:options.identity.clone(),name:name(&options.name)},
    };
    // Back after closing the game: the room's host, or (after a host takeover) another player's.
    let hosts=ticket.as_ref().map(|t|t.hosts.clone()).unwrap_or_default();
    let mut candidates=vec![invite.clone()];
    for (s,e) in hosts.iter().enumerate(){
        if ticket.as_ref().is_some_and(|t|t.slot as usize==s){continue;}
        if let Ok(endpoint)=e.parse(){if !candidates.iter().any(|c|c.endpoint==endpoint){candidates.push(Invite{endpoint,token:invite.token.clone()});}}
    }
    let mut opened=Err(String::new());
    for c in &candidates{
        match open(endpoint,c,&hello,if candidates.len()>1{8}else{25}).await{Ok(v)=>{opened=Ok((c.clone(),v));break;},Err(e)=>opened=Err(e)}
    }
    let (mut invite,(mut conn,mut send,mut recv,welcome))=opened?;
    let host=hosts.iter().position(|e|*e==invite.endpoint.to_string()).unwrap_or(0) as u8;
    let mut st=match welcome{
        Wire::Welcome{version,slot,room,key} if version==VERSION&&(slot>0||ticket.is_some())&&slot<MAX_PLAYERS as u8&&slot!=host&&room.valid()&&room.players.iter().any(|p|p.slot==slot)&&ticket.as_ref().is_none_or(|t|t.slot==slot)=>{
            emit(events,Event::Joined{slot});emit(events,Event::Room(room.clone()));
            // What a later rejoin needs (the game saves it while the match runs).
            let ticket=Ticket{invite:invite.encode(),slot,key:key.clone(),hosts};
            emit(events,Event::Ticket(ticket.clone()));
            GuestState{room,slot,key,prepared:false,running:false,next_frame:1,input_sequences:[0;MAX_PLAYERS],rejoined:ticket_given(&hello),acks:VecDeque::new(),unconfirmed:VecDeque::new(),
                start:None,history:Vec::new(),away:Vec::new(),left:[false;MAX_PLAYERS],host,host_left:false,ticket}
        },
        Wire::Reject(reason)=>return Err(reason),_=>return Err("Invalid room response".into()),
    };
    if st.rejoined{
        match tokio::time::timeout(Duration::from_secs(12),read(&mut recv)).await.map_err(|_|"Host did not answer the rejoin".to_owned())??{
            // The game's own inputs carry on from the last one the host has.
            Wire::Resume{sequence}=>emit(events,Event::Resumed{sequence}),
            _=>return Err("Invalid rejoin response".into()),
        }
    }
    let mut fetch=Fetch::default();
    loop{
        match guest_session(&mut send,&mut recv,&mut st,&mut fetch,&mut commands,events).await?{
            SessionEnd::Left=>{conn.close(0u32.into(),b"left room");return Ok(());},
            SessionEnd::Dropped(reason)=>{
                conn.close(0u32.into(),b"reconnecting");
                // Only a running match is rejoined (ConnectionSettings.reconnect: tries a second apart).
                if !st.running{emit(events,Event::Disconnected(reason));return Ok(());}
                let dropped=Instant::now();let mut back=None;let mut attempt=0;
                while dropped.elapsed()<Duration::from_secs(RECONNECT_ATTEMPTS as u64+10){
                    attempt+=1;emit(events,Event::Reconnecting(attempt));
                    // The game's inputs and acknowledgements keep coming meanwhile: kept for the rejoin.
                    while let Ok(command)=commands.try_recv(){
                        match command{
                            Command::Input{sequence,action}=>st.unconfirmed.push_back((sequence,action)),
                            Command::Ack{frame,digest}=>st.ack(frame,digest),
                            Command::Leave=>return Ok(()),
                            _=>{},
                        }
                    }
                    // Host takeover: the host is gone (it left the match, or stayed unreachable a
                    // while): the lowest player still in it hosts from here, the rest go there.
                    let host_gone=st.host_left||dropped.elapsed()>=TAKEOVER_AFTER;
                    let successor=st.successor();
                    if host_gone&&successor==Some(st.slot){return take_over(endpoint,options,st,invite.token.clone(),commands,events).await;}
                    let next=successor.filter(|_|host_gone&&(st.host_left||attempt%2==0)).and_then(|s|st.invite_of(s,&invite.token).map(|i|(i,s)));
                    let (target,target_slot)=next.unwrap_or_else(||(invite.clone(),st.host));
                    // A new host may lack the last frames the old one sent: this player's go along.
                    let ahead=if target_slot!=st.host{st.history[st.history.len().saturating_sub(IN_FLIGHT)..].to_vec()}else{Vec::new()};
                    let rejoin=Wire::Rejoin{version:VERSION,token:invite.token.clone(),identity:options.identity.clone(),slot:st.slot,key:st.key.clone(),
                        next_frame:st.next_frame,acks:st.acks.iter().copied().collect(),ahead};
                    match open(endpoint,&target,&rejoin,4).await{
                        Ok((c,s,r,Wire::Welcome{version,slot,..})) if version==VERSION&&slot==st.slot=>{back=Some((c,s,r,target,target_slot));break;},
                        Ok((_,_,_,Wire::Reject(reason)))=>{emit(events,Event::Disconnected(reason));return Ok(());},
                        _=>tokio::time::sleep(Duration::from_secs(1)).await,
                    }
                }
                let Some((c,s,mut r,target,target_slot))=back else{emit(events,Event::Disconnected(reason));return Ok(());};
                // Resume: the inputs past what the host has go again; the missed frames follow.
                let sequence=match tokio::time::timeout(Duration::from_secs(12),read(&mut r)).await.map_err(|_|"Host did not answer the rejoin".to_owned())??{
                    Wire::Resume{sequence}=>sequence,_=>return Err("Invalid rejoin response".into()),
                };
                (conn,send,recv)=(c,s,r);
                st.unconfirmed.retain(|(n,_)|*n>sequence);
                for (n,action) in st.unconfirmed.clone(){write(&mut send,&Wire::Input{sequence:n,action}).await?;}
                if target_slot!=st.host{
                    // Another player hosts the match now.
                    st.host=target_slot;st.host_left=false;invite=target;
                    st.ticket.invite=invite.encode();emit(events,Event::Ticket(st.ticket.clone()));
                }
                emit(events,Event::Reconnected);
            },
        }
    }
}

fn ticket_given(hello:&Wire)->bool{matches!(hello,Wire::Rejoin{..})}

/// A frame from the host, in order: its inputs' sequences checked, this player's own confirmed.
fn guest_frame(st:&mut GuestState,events:&SyncSender<Event>,frame:Frame)->Result<(),String>{
    if !st.running||frame.number!=st.next_frame||!frame.valid(&st.room){return Err("Invalid simulation frame".into());}
    for input in &frame.actions{let seq=&mut st.input_sequences[input.slot as usize];if input.sequence!=*seq+1{return Err("Invalid input sequence".into());}*seq=input.sequence;}
    let mine=st.input_sequences[st.slot as usize];st.unconfirmed.retain(|(n,_)|*n>mine);
    for input in &frame.actions{if input.action==Action::Leave{st.left[input.slot as usize]=true;}}
    st.next_frame+=1;st.history.push(frame.clone());match_event(events,&Wire::Frame(frame))
}

/// One connection's messages until the player leaves or it drops.
async fn guest_session(send:&mut SendStream,recv:&mut RecvStream,st:&mut GuestState,fetch:&mut Fetch,commands:&mut channel::Receiver<Command>,events:&SyncSender<Event>)->Result<SessionEnd,String>{
    let (tx,mut inbox)=channel::channel(64);
    let receiver=async{loop{tx.send(read(recv).await?).await.map_err(error)?;}#[allow(unreachable_code)]Ok::<(),String>(())};
    tokio::pin!(receiver);
    let start=Instant::now();let mut ping=tokio::time::interval(Duration::from_secs(1));let mut heard=Instant::now();
    let mut fetch_tick=tokio::time::interval(Duration::from_millis(250));
    macro_rules! send{($w:expr)=>{if let Err(e)=write(send,&$w).await{return Ok(SessionEnd::Dropped(e));}}}
    loop{tokio::select!{
        result=&mut receiver=>{let _=result;return Ok(SessionEnd::Dropped("Host disconnected".into()));},
        command=commands.recv()=>match command{
            Some(Command::Ready(ready))=>send!(Wire::Ready(ready)),
            Some(Command::Profile(profile))=>{if !st.prepared{send!(Wire::Profile(profile));}},
            Some(Command::Settings(_)|Command::Mods(_)|Command::Assets(_))=>emit(events,Event::Error("Only the host can change the room".into())),
            Some(Command::Fetch(files))=>{
                for f in files{if st.room.mods.iter().flat_map(|m|&m.assets).any(|g|*g==f)&&!fetch.queue.iter().any(|q:&AssetFile|q.digest==f.digest)&&!fetch.active.iter().any(|a|a.0.digest==f.digest){fetch.total+=f.size;fetch.queue.push(f);}}
                if let Err(e)=fetch.pump(send).await{return Ok(SessionEnd::Dropped(e));}
            },
            Some(Command::Start|Command::Advance)=>emit(events,Event::Error("Only the host can start or advance the match".into())),
            Some(Command::Loaded(digest))=>{if !st.rejoined{send!(Wire::Loaded(digest));}},
            Some(Command::Input{sequence,action})=>{st.unconfirmed.push_back((sequence,action.clone()));send!(Wire::Input{sequence,action});},
            Some(Command::Ack{frame,digest})=>{st.ack(frame,digest);send!(Wire::Ack{frame,digest});},
            Some(Command::DropConnection)=>return Ok(SessionEnd::Dropped("Connection dropped (test)".into())),
            Some(Command::Leave)|None=>{let _=write(send,&Wire::Bye).await;return Ok(SessionEnd::Left);},
        },
        message=inbox.recv()=>{heard=Instant::now();match message{
            Some(Wire::Room(room))=>{
                if st.prepared||!room.valid()||room.revision<st.room.revision{return Err("Invalid room update".into());}
                st.room=room.clone();emit(events,Event::Room(room));
            },
            Some(message @ Wire::Prepare(_))=>{
                let Wire::Prepare(ref setup)=message else{unreachable!()};
                if st.rejoined&&!st.prepared{st.room=setup.room.clone();}
                if st.prepared||setup.room!=st.room||setup.steps_per_frame!=STEPS_PER_FRAME||setup.seed<=0||setup.seed==i32::MAX||setup.room.players.iter().any(|p|!p.ready)||setup.room.players.len()<2{return Err("Invalid match start".into());}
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
            // The host left the running match on purpose: another player takes it over.
            Some(Wire::Bye)=>{st.host_left=true;},
            Some(Wire::Pong(n))=>emit(events,Event::Latency((start.elapsed().as_millis() as u64).saturating_sub(n).min(u32::MAX as u64) as u32)),
            Some(Wire::Reject(e))=>emit(events,Event::Error(e)),
            Some(Wire::AssetChunk{digest,offset,data})=>{
                use base64::Engine as _;
                let bytes=base64::engine::general_purpose::STANDARD.decode(data.as_bytes()).map_err(|_|"Invalid mod file data".to_owned())?;
                if let Some(done)=fetch.chunk(&digest,offset,&bytes)?{
                    fetch.done+=done.len() as u64;
                    emit(events,Event::Asset{digest,bytes:done});
                }
                emit(events,Event::AssetProgress{done:fetch.received(),total:fetch.total});
                if let Err(e)=fetch.pump(send).await{return Ok(SessionEnd::Dropped(e));}
            },
            _=>{},
        }},
        _=fetch_tick.tick()=>{fetch.window.clear();if let Err(e)=fetch.pump(send).await{return Ok(SessionEnd::Dropped(e));}},
        _=ping.tick()=>{
            // A crashed host's connection isn't seen to close for a while: its silence tells first
            // (it answers pings even when its game is paused).
            if st.running&&heard.elapsed()>HOST_SILENT{return Ok(SessionEnd::Dropped("Host stopped answering".into()));}
            send!(Wire::Ping(start.elapsed().as_millis() as u64))
        },
    }}
}

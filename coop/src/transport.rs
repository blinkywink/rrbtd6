use super::*;
use iroh::{Endpoint,endpoint::{Connection,RecvStream,SendStream,presets}};
use std::{collections::{HashMap,VecDeque},path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Receiver,SyncSender}},time::{Duration,Instant}};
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
    pub fn host(options:Options,settings:Settings)->Self{Self::spawn(options,Some(settings),None)}
    pub fn join(options:Options,invite:Invite)->Self{Self::spawn(options,None,Some(invite))}
    fn spawn(options:Options,settings:Option<Settings>,invite:Option<Invite>)->Self{
        let (tx,commands)=channel::channel(64);let (events,rx)=mpsc::sync_channel(256);
        let stop=Arc::new(AtomicBool::new(false));let shutdown=stop.clone();let failed=events.clone();
        if std::thread::Builder::new().name("private-coop".into()).spawn(move||{
            let result=tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
            match result{
                Ok(runtime)=>{if let Err(error)=runtime.block_on(run(options,settings,invite,commands,&events,shutdown)){emit(&events,Event::Error(error));}},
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
async fn run(mut options:Options,settings:Option<Settings>,invite:Option<Invite>,commands:channel::Receiver<Command>,events:&SyncSender<Event>,stop:Arc<AtomicBool>)->Result<(),String>{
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
        else{guest(&endpoint,&options,invite.ok_or("Invite is missing")?,commands,events).await}
    };
    let cancelled=async{while !stop.load(Ordering::Relaxed){tokio::time::sleep(Duration::from_millis(50)).await;}};
    let result=tokio::select!{result=work=>result,_=cancelled=>Ok(())};
    let _=tokio::time::timeout(Duration::from_secs(2),endpoint.close()).await;
    result
}

enum Inbound{
    Join{hello:Wire,tx:channel::Sender<Wire>,reply:oneshot::Sender<Result<(u8,u64,Room,String),String>>},
    Message(u8,u64,Wire),Left(u8,u64),
}
struct Peer{slot:u8,generation:u64,tx:channel::Sender<Wire>}
fn match_event(events:&SyncSender<Event>,message:&Wire)->Result<(),String>{
    let event=match message{Wire::Prepare(start)=>Event::Prepare(start.clone()),Wire::Running=>Event::Running,Wire::Frame(frame)=>Event::Frame(frame.clone()),_=>return Ok(())};
    events.try_send(event).map_err(|_|"Simulation consumer stopped reading; match closed".into())
}
fn publish_match(peers:&[Peer],events:&SyncSender<Event>,message:Wire)->Result<(),String>{
    for peer in peers{peer.tx.try_send(message.clone()).map_err(|_|"A player stopped receiving match data".to_owned())?;}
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

async fn host(endpoint:&Endpoint,options:&Options,settings:Settings,mut commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let mut state=State::new(settings,&options.name)?;
    let token=secret()?;
    let invite=Invite{endpoint:endpoint.id(),token:token.clone()};
    emit(events,Event::Hosting{invite:invite.encode()});emit(events,Event::Joined{slot:0});emit(events,Event::Room(state.room.clone()));
    let (incoming,mut inbox)=channel::channel(128);let mut tasks=tokio::task::JoinSet::new();
    let mut peers=Vec::<Peer>::new();let mut generation=0;
    let mut flow=match_flow::Flow::default();
    let mut store=AssetStore::new();
    let mut watchdog=tokio::time::interval(Duration::from_secs(1));let mut waiting_since=None;
    // Reconnecting: each player's rejoin key, the players dropped mid-match (held for
    // RECONNECT_ATTEMPTS seconds; the match waits for them) and the frames sent lately.
    let mut keys:HashMap<u8,String>=HashMap::new();let mut away:HashMap<u8,Instant>=HashMap::new();
    let mut history:VecDeque<Frame>=VecDeque::new();let mut leaving:Vec<u8>=Vec::new();let mut announced_away:Vec<u8>=Vec::new();
    loop{
        let before=state.room.revision;
        let progress=flow.progress;
        tokio::select!{
            command=commands.recv()=>match command{
                Some(Command::Assets(assets))=>{store=assets;},
                Some(Command::Fetch(_)|Command::DropConnection)=>{},
                Some(Command::Mods(mods))=>{if flow.start.is_some(){emit(events,Event::Error("Match mods are locked".into()));}else if let Err(e)=state.mods(0,mods){emit(events,Event::Error(e));}},
                Some(Command::Settings(settings))=>{if flow.start.is_some(){emit(events,Event::Error("Match settings are locked".into()));}else if let Err(e)=state.settings(0,settings){emit(events,Event::Error(e));}},
                Some(Command::Ready(ready))=>{if flow.start.is_none(){state.ready(0,ready)?;}},
                Some(Command::Profile(profile))=>{if flow.start.is_none(){let _=state.profile(0,profile);}},
                Some(Command::Start)=>{match flow.begin(&state.room){Ok(start)=>publish_match(&peers,events,Wire::Prepare(start))?,Err(e)=>emit(events,Event::Error(e))}},
                Some(Command::Advance)=>{if let Some(frame)=flow.advance()?{
                    history.push_back(frame.clone());while history.len()>64{history.pop_front();}
                    publish_match(&peers,events,Wire::Frame(frame))?;
                }},
                Some(Command::Loaded(digest))=>{if let Some(w)=game_message(&mut flow,0,Wire::Loaded(digest))?{publish_match(&peers,events,w)?;}},
                Some(Command::Input{sequence,action})=>{game_message(&mut flow,0,Wire::Input{sequence,action})?;},
                Some(Command::Ack{frame,digest})=>{game_message(&mut flow,0,Wire::Ack{frame,digest})?;},
                Some(Command::Leave)|None=>break,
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
                Some(Inbound::Join{hello,tx,reply})=>{
                    let result=match hello{
                        Wire::Hello{version,token:provided,identity,name}=>{
                            if version!=VERSION{Err("Client protocol versions differ".into())}
                            else if !same_token(&token,&provided){Err("Invite is invalid or has expired".into())}
                            else if identity!=options.identity{Err("You and the host are on different versions (game builds or extracted data differ). Close RustTD6 and open it again to update it, and keep BTD6 updated in Steam or Epic.".into())}
                            else if flow.start.is_some(){Err("Match is already in progress".into())}
                            else{
                                let key=secret()?;
                                state.join(&name).map(|slot|{generation+=1;peers.push(Peer{slot,generation,tx});keys.insert(slot,key.clone());(slot,generation,state.room.clone(),key)})
                            }
                        },
                        // A player dropped mid-match, back with their key: the frames they missed
                        // follow, after what this player's inputs the host has.
                        Wire::Rejoin{version,token:provided,identity,slot,key,next_frame,acks}=>{
                            if version!=VERSION{Err("Client protocol versions differ".into())}
                            else if !same_token(&token,&provided){Err("Invite is invalid or has expired".into())}
                            else if identity!=options.identity{Err("You and the host are on different versions".into())}
                            else if !away.contains_key(&slot)||!keys.get(&slot).is_some_and(|k|same_token(k,&key)){Err("That match can't be rejoined".into())}
                            else{
                                away.remove(&slot);generation+=1;
                                let _=tx.try_send(Wire::Resume{sequence:flow.sequence(slot)});
                                for (frame,digest) in acks{flow.ack_missing(slot,frame,digest)?;}
                                for frame in history.iter().filter(|f|f.number>=next_frame){let _=tx.try_send(Wire::Frame(frame.clone()));}
                                peers.push(Peer{slot,generation,tx});
                                Ok((slot,generation,state.room.clone(),key))
                            }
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
                            message @ (Wire::Loaded(_)|Wire::Input{..}|Wire::Ack{..})=>{if let Some(w)=game_message(&mut flow,slot,message)?{publish_match(&peers,events,w)?;}},
                            _=>{let _=peer.tx.try_send(Wire::Reject("Only the host can change room settings".into()));},
                        }
                    }
                },
                Some(Inbound::Left(slot,id))=>{
                    if peers.iter().any(|p|p.slot==slot&&p.generation==id){
                        // A running match waits RECONNECT_ATTEMPTS seconds for them to rejoin, then goes
                        // on without them (their towers and cash go to the others).
                        let on_purpose=leaving.contains(&slot);leaving.retain(|s|*s!=slot);
                        if flow.running&&slot!=0&&!on_purpose{peers.retain(|p|!(p.slot==slot&&p.generation==id));away.insert(slot,Instant::now());continue;}
                        if flow.start.is_some(){flow.drop_player(slot)?;peers.retain(|p|p.slot!=slot);continue;}
                        peers.retain(|p|p.slot!=slot);state.leave(slot);
                    }
                },None=>break,
            },
            _=tasks.join_next(),if !tasks.is_empty()=>{},
            _=watchdog.tick()=>{},
        }
        let expired:Vec<u8>=away.iter().filter(|(_,t)|t.elapsed()>Duration::from_secs(RECONNECT_ATTEMPTS as u64+5)).map(|(s,_)|*s).collect();
        for slot in expired{away.remove(&slot);flow.drop_player(slot)?;}
        let mut now_away:Vec<u8>=away.keys().copied().collect();now_away.sort();
        if now_away!=announced_away{
            for peer in &peers{let _=peer.tx.try_send(Wire::Away(now_away.clone()));}
            emit(events,Event::Waiting(!now_away.is_empty()));announced_away=now_away;
        }
        if flow.waiting()&&away.is_empty(){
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

async fn serve_peer(conn:Connection,incoming:channel::Sender<Inbound>){
    let result=async{
        let (mut send,mut recv)=tokio::time::timeout(Duration::from_secs(8),conn.accept_bi()).await.map_err(error)?.map_err(error)?;
        let hello=tokio::time::timeout(Duration::from_secs(8),read(&mut recv)).await.map_err(error)??;
        let (tx,mut messages)=channel::channel(32);let (reply,answer)=oneshot::channel();
        incoming.send(Inbound::Join{hello,tx,reply}).await.map_err(error)?;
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
    /// Acknowledgements sent lately (frame, digest): a rejoin sends them again, as some may not
    /// have reached the host.
    acks:VecDeque<(u64,[u8;32])>,
    /// This player's inputs not yet seen in a frame (sequence, action): resent after a rejoin
    /// past what the host says it has.
    unconfirmed:VecDeque<(u64,Action)>,
}
impl GuestState{
    fn ack(&mut self,frame:u64,digest:[u8;32]){self.acks.push_back((frame,digest));while self.acks.len()>4*IN_FLIGHT{self.acks.pop_front();}}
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

async fn guest(endpoint:&Endpoint,options:&Options,invite:Invite,mut commands:channel::Receiver<Command>,events:&SyncSender<Event>)->Result<(),String>{
    let hello=Wire::Hello{version:VERSION,token:invite.token.clone(),identity:options.identity.clone(),name:name(&options.name)};
    let (mut conn,mut send,mut recv,welcome)=open(endpoint,&invite,&hello,25).await?;
    let mut st=match welcome{
        Wire::Welcome{version,slot,room,key} if version==VERSION&&slot>0&&slot<MAX_PLAYERS as u8&&room.valid()&&room.players.iter().any(|p|p.slot==slot)=>{
            emit(events,Event::Joined{slot});emit(events,Event::Room(room.clone()));
            GuestState{room,slot,key,prepared:false,running:false,next_frame:1,input_sequences:[0;MAX_PLAYERS],acks:VecDeque::new(),unconfirmed:VecDeque::new()}
        },
        Wire::Reject(reason)=>return Err(reason),_=>return Err("Invalid room response".into()),
    };
    let mut fetch=Fetch::default();
    loop{
        match guest_session(&mut send,&mut recv,&mut st,&mut fetch,&mut commands,events).await?{
            SessionEnd::Left=>{conn.close(0u32.into(),b"left room");return Ok(());},
            SessionEnd::Dropped(reason)=>{
                conn.close(0u32.into(),b"reconnecting");
                // Only a running match is rejoined (ConnectionSettings.reconnect: 20 tries, a second
                // apart); the match waits for this player meanwhile.
                if !st.running{emit(events,Event::Disconnected(reason));return Ok(());}
                let mut back=None;
                for attempt in 1..=RECONNECT_ATTEMPTS{
                    emit(events,Event::Reconnecting(attempt));
                    // The game's inputs and acknowledgements keep coming meanwhile: kept for the rejoin.
                    while let Ok(command)=commands.try_recv(){
                        match command{
                            Command::Input{sequence,action}=>st.unconfirmed.push_back((sequence,action)),
                            Command::Ack{frame,digest}=>st.ack(frame,digest),
                            Command::Leave=>return Ok(()),
                            _=>{},
                        }
                    }
                    let rejoin=Wire::Rejoin{version:VERSION,token:invite.token.clone(),identity:options.identity.clone(),slot:st.slot,key:st.key.clone(),
                        next_frame:st.next_frame,acks:st.acks.iter().copied().collect()};
                    match open(endpoint,&invite,&rejoin,5).await{
                        Ok((c,s,r,Wire::Welcome{version,slot,..})) if version==VERSION&&slot==st.slot=>{back=Some((c,s,r));break;},
                        Ok((_,_,_,Wire::Reject(reason)))=>{emit(events,Event::Disconnected(reason));return Ok(());},
                        _=>tokio::time::sleep(Duration::from_secs(1)).await,
                    }
                }
                let Some((c,s,mut r))=back else{emit(events,Event::Disconnected(reason));return Ok(());};
                // Resume: the inputs past what the host has go again; the missed frames follow.
                let sequence=match tokio::time::timeout(Duration::from_secs(12),read(&mut r)).await.map_err(|_|"Host did not answer the rejoin".to_owned())??{
                    Wire::Resume{sequence}=>sequence,_=>return Err("Invalid rejoin response".into()),
                };
                (conn,send,recv)=(c,s,r);
                st.unconfirmed.retain(|(n,_)|*n>sequence);
                for (n,action) in st.unconfirmed.clone(){write(&mut send,&Wire::Input{sequence:n,action}).await?;}
                emit(events,Event::Reconnected);
            },
        }
    }
}

/// One connection's messages until the player leaves or it drops.
async fn guest_session(send:&mut SendStream,recv:&mut RecvStream,st:&mut GuestState,fetch:&mut Fetch,commands:&mut channel::Receiver<Command>,events:&SyncSender<Event>)->Result<SessionEnd,String>{
    let (tx,mut inbox)=channel::channel(64);
    let receiver=async{loop{tx.send(read(recv).await?).await.map_err(error)?;}#[allow(unreachable_code)]Ok::<(),String>(())};
    tokio::pin!(receiver);
    let start=Instant::now();let mut ping=tokio::time::interval(Duration::from_secs(2));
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
            Some(Command::Loaded(digest))=>send!(Wire::Loaded(digest)),
            Some(Command::Input{sequence,action})=>{st.unconfirmed.push_back((sequence,action.clone()));send!(Wire::Input{sequence,action});},
            Some(Command::Ack{frame,digest})=>{st.ack(frame,digest);send!(Wire::Ack{frame,digest});},
            Some(Command::DropConnection)=>return Ok(SessionEnd::Dropped("Connection dropped (test)".into())),
            Some(Command::Leave)|None=>{let _=write(send,&Wire::Bye).await;return Ok(SessionEnd::Left);},
        },
        message=inbox.recv()=>match message{
            Some(Wire::Room(room))=>{
                if st.prepared||!room.valid()||room.revision<st.room.revision{return Err("Invalid room update".into());}
                st.room=room.clone();emit(events,Event::Room(room));
            },
            Some(message @ Wire::Prepare(_))=>{
                let Wire::Prepare(ref setup)=message else{unreachable!()};
                if st.prepared||setup.room!=st.room||setup.steps_per_frame!=STEPS_PER_FRAME||setup.seed<=0||setup.seed==i32::MAX||setup.room.players.iter().any(|p|!p.ready)||setup.room.players.len()<2{return Err("Invalid match start".into());}
                st.prepared=true;match_event(events,&message)?;
            },
            Some(Wire::Running)=>{if !st.prepared||st.running{return Err("Invalid simulation start".into());}st.running=true;match_event(events,&Wire::Running)?;},
            Some(Wire::Frame(frame))=>{
                if !st.running||frame.number!=st.next_frame||!frame.valid(&st.room){return Err("Invalid simulation frame".into());}
                for input in &frame.actions{let seq=&mut st.input_sequences[input.slot as usize];if input.sequence!=*seq+1{return Err("Invalid input sequence".into());}*seq=input.sequence;}
                let mine=st.input_sequences[st.slot as usize];st.unconfirmed.retain(|(n,_)|*n>mine);
                st.next_frame+=1;match_event(events,&Wire::Frame(frame))?;
            },
            Some(Wire::Away(slots))=>emit(events,Event::Waiting(slots.iter().any(|s|*s!=st.slot))),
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
        },
        _=fetch_tick.tick()=>{fetch.window.clear();if let Err(e)=fetch.pump(send).await{return Ok(SessionEnd::Dropped(e));}},
        _=ping.tick()=>send!(Wire::Ping(start.elapsed().as_millis() as u64)),
    }}
}

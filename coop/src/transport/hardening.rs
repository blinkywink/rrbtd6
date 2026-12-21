//! Co-op tests that need no network: the wire format (every message, and cut-short, oversized and
//! garbage ones), protocol versions, input and frame ordering under shuffled, repeated and late
//! deliveries, joining, leaving, rejoining and host takeover, mod file and picture transfer, and
//! the timeouts. Connections are in-memory pipes (tokio::io::duplex) with paused clocks.
use super::*;
use crate::match_flow::{HELD_INPUTS,INPUTS_PER_PLAYER};
use proptest::prelude::*;

fn block_on<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(f)}
fn room(players:usize)->Room{
    let mut s=State::new(Settings::default(),"Host").unwrap();
    for i in 1..players{s.join(&format!("Guest {i}")).unwrap();}
    for p in 0..players as u8{s.ready(p,true).unwrap();}
    s.room
}
fn running(room:&Room)->(match_flow::Flow,MatchStart){
    let mut f=match_flow::Flow::default();let start=f.begin(room).unwrap();
    for p in &room.players{f.loaded(p.slot,[7;32]).unwrap();}
    assert!(f.running);(f,start)
}
fn guest_state(room:Room,slot:u8,running:bool)->GuestState{
    GuestState{room,slot,key:String::new(),prepared:running,running,next_frame:1,input_sequences:[0;MAX_PLAYERS],rejoined:false,acks:VecDeque::new(),unconfirmed:VecDeque::new(),
        start:None,history:Vec::new(),away:Vec::new(),left:[false;MAX_PLAYERS],host:0,host_left:false,
        ticket:Ticket{invite:String::new(),slot,key:String::new(),secret:String::new(),hosts:Vec::new()},early:Default::default()}
}
/// A small deterministic shuffle (tests only: nothing here feeds a simulation).
fn shuffle<T>(items:&mut [T],seed:&mut u64){
    for i in (1..items.len()).rev(){
        *seed^=*seed<<13;*seed^=*seed>>7;*seed^=*seed<<17;
        items.swap(i,(*seed%(i as u64+1)) as usize);
    }
}
fn next(seed:&mut u64)->u64{*seed^=*seed<<13;*seed^=*seed>>7;*seed^=*seed<<17;*seed}

// ---- Every message, encoded and decoded ----

/// One of every action (the match below fails to compile when a new kind is added, until it is
/// added here too).
fn every_action()->Vec<Action>{
    let spot=Spot{at:[1.0,2.0],screen:[3.0,4.0],over_map:true};
    let tower=|change|Action::Tower{tower:7,change};
    let all=vec![
        Action::Place{kind:"DartMonkey".into(),at:[1.5,2.0]},Action::Upgrade{tower:1,path:2},Action::Sell{tower:1},
        Action::Target{tower:1,mode:3},Action::Point{tower:1,at:[5.0,6.0]},
        Action::Ability{tower:1,index:0,at:Some([1.0,1.0]),target:None},Action::StartRound,
        Action::Pointer{at:[1.0,1.0]},Action::Collect{at:[2.0,1.0]},
        Action::Speed{value:3},Action::AutoStart{value:true},Action::Freeplay,Action::Special{tower:2},
        Action::Donate{to:1,amount:50.0},Action::RequestCash,
        tower(TowerChange::CamoPriority(true)),tower(TowerChange::Submerged(false)),tower(TowerChange::Reverse),tower(TowerChange::Hand{left:true}),
        tower(TowerChange::LeftTarget(2)),tower(TowerChange::DefaultPoint),tower(TowerChange::Stance),tower(TowerChange::CollectBank),
        tower(TowerChange::BankDeposit),tower(TowerChange::MovePet{slot:1,at:[3.0,3.0]}),tower(TowerChange::Merge{slot:2,into:9}),
        tower(TowerChange::RegrowLink{farm:4}),tower(TowerChange::TechManual(true)),
        Action::CollectBanks,Action::Removeable{index:3},Action::Paragon{tower:1,extra:100.0},
        Action::Item{index:1,at:None},Action::Power{id:"MonkeyBoost".into(),at:[1.0,1.0]},
        Action::ModEvent{owner:"mod:script".into(),event:"click".into()},Action::ModTowerEvent{owner:"mod:script".into(),event:"e".into(),tower:4},
        Action::ModPick{owner:"mod:script".into(),tag:"spot".into(),at:[1.0,1.0]},
        Action::ModInput{events:vec![InputEvent::Key{code:4,action:1,mods:0},InputEvent::Button{button:0,action:1,mods:0,spot},
            InputEvent::Move{spot,delta:[1.0,-1.0]},InputEvent::Wheel{x:0.0,y:1.0,mods:0,spot}],dropped:2,look:Some([10.0,5.0]),
            messages:vec![ModMessage{to:"mod:script".into(),bytes:vec![1,2,3]}]},
        Action::Leave,Action::Emote{id:"Wave".into()},Action::MonkeyName{key:"DartMonkey1".into(),name:"Pops".into()},
        Action::Remove{slot:2},Action::Continue,Action::Restart,Action::MapClick{index:1},Action::Gizmo{index:1},Action::ThemeUpgrade{tower:1},
    ];
    let kind=|a:&Action|match a{
        Action::Place{..}=>0,Action::Upgrade{..}=>1,Action::Sell{..}=>2,Action::Target{..}=>3,Action::Point{..}=>4,Action::Ability{..}=>5,
        Action::StartRound=>6,Action::Pointer{..}=>7,Action::Collect{..}=>8,Action::Speed{..}=>9,Action::AutoStart{..}=>10,Action::Freeplay=>11,
        Action::Special{..}=>12,Action::Donate{..}=>13,Action::RequestCash=>14,Action::Tower{..}=>15,Action::CollectBanks=>16,Action::Removeable{..}=>17,
        Action::Paragon{..}=>18,Action::Item{..}=>19,Action::Power{..}=>20,Action::ModEvent{..}=>21,Action::ModTowerEvent{..}=>22,Action::ModPick{..}=>23,
        Action::ModInput{..}=>24,Action::Leave=>25,Action::Emote{..}=>26,Action::MonkeyName{..}=>27,Action::Remove{..}=>28,Action::Continue=>29,
        Action::Restart=>30,Action::MapClick{..}=>31,Action::Gizmo{..}=>32,Action::ThemeUpgrade{..}=>33,
    };
    let kinds:std::collections::BTreeSet<usize>=all.iter().map(kind).collect();
    assert_eq!(kinds.len(),34,"every kind of action is sampled");
    all
}
/// One of every wire message (the match fails to compile when a new kind is added, until it is
/// added here too).
fn every_message()->Vec<Wire>{
    let room=room(2);
    let build=Some(Build{app:"0.870".into(),btd6:"58.0".into(),..Default::default()});
    let frame=Frame{number:3,actions:vec![Input{slot:1,sequence:4,action:Action::StartRound}]};
    let start=MatchStart{room:room.clone(),steps_per_frame:STEPS_PER_FRAME,seed:12345};
    let mut all=vec![
        Wire::CheckRejoin{version:VERSION,token:"t".into(),identity:"i".into(),slot:1,key:"k".into()},Wire::RejoinAvailable(true),
        Wire::Hello{version:VERSION,token:"t".into(),identity:"i".into(),name:"Guest".into(),build:build.clone()},
        Wire::Welcome{version:VERSION,slot:1,room:room.clone(),key:"k".into()},Wire::Room(room.clone()),
        Wire::Rejoin{version:VERSION,token:"t".into(),identity:"i".into(),slot:1,key:"k".into(),next_frame:4,acks:vec![(3,[9;32])],ahead:vec![frame.clone()],host:true,build},
        Wire::Resume{sequence:4},Wire::Resync{frame:3},Wire::Bye,Wire::Away(vec![1,2]),Wire::Frames(vec![frame.clone(),Frame{number:4,actions:Vec::new()}]),
        Wire::Settings(Settings::default()),Wire::Ready(true),Wire::Profile(PlayerProfile{hero:"Quincy".into(),level:12,..Default::default()}),
        Wire::PublicProfile{slot:1,data:"{}".into()},Wire::Ping(17),Wire::Pong(17),Wire::Reject("No".into()),
        Wire::Prepare(start),Wire::Loaded([3;32]),Wire::Running,Wire::Frame(frame),Wire::Ack{frame:3,digest:[4;32]},
        Wire::AssetRequest{digest:"ab".repeat(32),offset:40960},Wire::AssetChunk{digest:"ab".repeat(32),offset:0,data:"AAEC".into()},
    ];
    all.extend(every_action().into_iter().enumerate().map(|(n,action)|Wire::Input{sequence:n as u64+1,action}));
    let kind=|w:&Wire|match w{
        Wire::CheckRejoin{..}=>0,Wire::RejoinAvailable(_)=>1,Wire::Hello{..}=>2,Wire::Welcome{..}=>3,Wire::Room(_)=>4,Wire::Rejoin{..}=>5,
        Wire::Resume{..}=>6,Wire::Bye=>7,Wire::Away(_)=>8,Wire::Frames(_)=>9,Wire::Settings(_)=>10,Wire::Ready(_)=>11,Wire::Profile(_)=>12,
        Wire::PublicProfile{..}=>13,Wire::Ping(_)=>14,Wire::Pong(_)=>15,Wire::Reject(_)=>16,Wire::Prepare(_)=>17,Wire::Loaded(_)=>18,
        Wire::Running=>19,Wire::Input{..}=>20,Wire::Frame(_)=>21,Wire::Ack{..}=>22,Wire::AssetRequest{..}=>23,Wire::AssetChunk{..}=>24,Wire::Resync{..}=>25,
    };
    let kinds:std::collections::BTreeSet<usize>=all.iter().map(kind).collect();
    assert_eq!(kinds.len(),26,"every kind of message is sampled");
    all
}
fn json(w:&Wire)->serde_json::Value{serde_json::to_value(w).unwrap()}

#[test]fn every_message_survives_encoding_and_decoding(){
    for message in every_message(){
        let frame=encode(&message).unwrap();
        assert_eq!(u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize,frame.len()-4,"length prefix");
        let back=decode(&frame[4..]).unwrap();
        assert_eq!(json(&back),json(&message));
        // ...and the same through the stream reader and writer.
        let mut sent=Vec::new();block_on(write(&mut sent,&message)).unwrap();assert_eq!(sent,frame);
        assert_eq!(json(&block_on(read(&mut &sent[..])).unwrap()),json(&message));
    }
    // Actions keep every field.
    for action in every_action(){
        let frame=encode(&Wire::Input{sequence:1,action:action.clone()}).unwrap();
        let Wire::Input{action:back,..}=decode(&frame[4..]).unwrap() else{panic!("not an input")};
        assert_eq!(back,action);
    }
    // Several messages in a row come apart again.
    let all=every_message();let mut stream=Vec::new();
    for m in &all{stream.extend(encode(m).unwrap());}
    let mut reader=&stream[..];
    for m in &all{assert_eq!(json(&block_on(read(&mut reader)).unwrap()),json(m));}
    assert!(block_on(read(&mut reader)).is_err(),"nothing left");
}
#[test]fn oversized_and_empty_messages_are_refused_before_anything_is_sent(){
    let huge=Wire::Reject("x".repeat(MAX_FRAME));
    assert!(encode(&huge).unwrap_err().contains("too large"));
    let mut sent=Vec::new();assert!(block_on(write(&mut sent,&huge)).is_err());assert!(sent.is_empty(),"no partial frame on the wire");
    // A length of 0, or past the limit, is refused without reading a body.
    for len in [0u32,MAX_FRAME as u32+1,u32::MAX]{
        let mut bytes=len.to_le_bytes().to_vec();bytes.extend([b'{';64]);
        assert_eq!(block_on(read(&mut &bytes[..])).unwrap_err(),"Invalid network frame length");
    }
    assert!(decode(&[]).is_err()&&decode(&vec![b' ';MAX_FRAME+1]).is_err());
}
#[tokio::test(start_paused=true)]
async fn a_message_that_stops_partway_is_an_error_not_a_hang(){
    let (mut host,mut guest)=tokio::io::duplex(1024);
    host.write_all(&100u32.to_le_bytes()).await.unwrap();host.write_all(b"{\"Ping\":").await.unwrap();
    let started=tokio::time::Instant::now();
    let error=read(&mut guest).await.unwrap_err();
    assert!(error.contains("stopped arriving"),"{error}");
    assert!(started.elapsed()>=BODY_TIMEOUT);
    drop(host);
}
#[tokio::test(start_paused=true)]
async fn a_peer_that_stops_reading_times_the_write_out(){
    // A pipe that holds 16 bytes and is never read: the write gives up instead of waiting forever.
    let (_host,mut guest)=tokio::io::duplex(16);
    let error=write(&mut guest,&Wire::Reject("x".repeat(1000))).await.unwrap_err();
    assert!(error.contains("timed out"),"{error}");
}
proptest!{
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]fn random_bytes_are_an_error_or_a_message_never_a_panic(bytes in proptest::collection::vec(any::<u8>(),0..4096)){
        let _=decode(&bytes);
        let _=block_on(read(&mut &bytes[..]));
        // ...also behind a well-formed length.
        let mut framed=(bytes.len() as u32).to_le_bytes().to_vec();framed.extend(&bytes);
        let _=block_on(read(&mut &framed[..]));
    }
    #[test]fn every_message_cut_short_is_an_error(which in any::<prop::sample::Index>(),cut in any::<prop::sample::Index>()){
        let all=every_message();let frame=encode(which.get(&all)).unwrap();
        let n=cut.index(frame.len());
        prop_assert!(block_on(read(&mut &frame[..n])).is_err());
        prop_assert!(decode(&frame[4..4.max(n)]).is_err()||n==frame.len());
    }
    #[test]fn changed_bytes_in_a_message_never_panic(which in any::<prop::sample::Index>(),at in any::<prop::sample::Index>(),byte in any::<u8>(),grow in 0usize..3){
        let all=every_message();let mut frame=encode(which.get(&all)).unwrap();
        let i=4+at.index(frame.len()-4);frame[i]=byte;
        for _ in 0..grow{frame.insert(i,byte);}
        let _=block_on(read(&mut &frame[..]));let _=decode(&frame[4..]);
    }
    #[test]fn a_length_past_the_limit_is_refused(len in (MAX_FRAME as u32+1)..=u32::MAX){
        let bytes=len.to_le_bytes();
        prop_assert_eq!(block_on(read(&mut &bytes[..])).unwrap_err(),"Invalid network frame length".to_owned());
    }
}

// ---- Protocol versions ----

#[test]fn other_protocol_versions_get_a_clear_reason_on_both_sides(){
    let host=Build{app:"0.870".into(),..Default::default()};
    for theirs in [VERSION-1,VERSION+1]{
        // The host refuses the join, saying who should update...
        let why=join_refusal(VERSION,theirs,true,true,&host,None).unwrap();
        assert!(why.contains(if theirs<VERSION{"older than the host's"}else{"the host should"}),"{why}");
        // ...and is told itself (the room's status line).
        assert!(version_notice(VERSION,theirs).contains(if theirs<VERSION{"older"}else{"newer"}));
        // A host that let it in anyway: the guest stops with the reason, never a hang.
        let welcome=Wire::Welcome{version:theirs,slot:1,room:room(2),key:"k".into()};
        let why=check_welcome(welcome,VERSION,0,None).unwrap_err();
        assert!(why.contains(if theirs>VERSION{"(newer)"}else{"(older)"}),"{why}");
    }
    // The same version: let in.
    assert!(join_refusal(VERSION,VERSION,true,true,&host,Some(&host)).is_none());
    assert_eq!(check_welcome(Wire::Welcome{version:VERSION,slot:1,room:room(2),key:"k".into()},VERSION,0,None).unwrap().0,1);
    // A refusal is explained; anything else is said to be unreadable.
    assert_eq!(check_welcome(Wire::Reject("Room is full".into()),VERSION,0,None).unwrap_err(),ROOM_FULL);
    assert_eq!(check_welcome(Wire::Ping(1),VERSION,0,None).unwrap_err(),UNREADABLE);
    // A seat that isn't in the room, or is the host's: refused.
    assert!(check_welcome(Wire::Welcome{version:VERSION,slot:3,room:room(2),key:"k".into()},VERSION,0,None).is_err());
    assert!(check_welcome(Wire::Welcome{version:VERSION,slot:0,room:room(2),key:"k".into()},VERSION,0,None).is_err());
}

// ---- Input ordering ----

proptest!{
    #![proptest_config(ProptestConfig::with_cases(96))]
    /// The host gets each player's inputs shuffled, some twice, some after frames went by; every
    /// guest gets the frames shuffled and some twice. Every peer ends with the same frames, each
    /// player's inputs in sequence order, each once.
    #[test]fn every_peer_ends_with_the_same_ordered_inputs(counts in prop::array::uniform3(0u64..60),seed in any::<u64>(),guests in 1usize..4){
        let mut seed=seed|1;
        let room=room(3);let (mut flow,_)=running(&room);
        let mut deliveries:Vec<(u8,u64)>=Vec::new();
        for (slot,&n) in counts.iter().enumerate(){for s in 1..=n{deliveries.push((slot as u8,s));}}
        shuffle(&mut deliveries,&mut seed);
        // Some sent twice (a resend after a reconnect), anywhere later.
        for i in 0..deliveries.len(){if next(&mut seed).is_multiple_of(4){let d=deliveries[i];let at=i+(next(&mut seed) as usize%(deliveries.len()-i));deliveries.insert(at,d);}}
        let mut frames:Vec<Frame>=Vec::new();
        let advance=|flow:&mut match_flow::Flow,frames:&mut Vec<Frame>|{
            if let Some(frame)=flow.advance().unwrap(){
                for p in 0..3{flow.ack(p,frame.number,[1;32]).unwrap();}
                frames.push(frame);
            }
        };
        for (slot,sequence) in deliveries{
            flow.input(slot,sequence,Action::Pointer{at:[sequence as f32,slot as f32]}).unwrap();
            // Frames go out now and then, so inputs land late, across frames.
            if next(&mut seed).is_multiple_of(3){advance(&mut flow,&mut frames);}
        }
        for _ in 0..8{advance(&mut flow,&mut frames);}
        // Every input once, each player's in order, none held back.
        for (slot,&n) in counts.iter().enumerate(){
            let seen:Vec<u64>=frames.iter().flat_map(|f|&f.actions).filter(|i|i.slot==slot as u8).map(|i|i.sequence).collect();
            prop_assert_eq!(seen,(1..=n).collect::<Vec<_>>());
        }
        prop_assert!(frames.iter().all(|f|f.valid(&room)&&f.actions.iter().filter(|i|i.slot==1).count()<=INPUTS_PER_PLAYER));
        // Each guest, its frames shuffled and some repeated (within the guest's window).
        for g in 0..guests{
            let mut st=guest_state(room.clone(),1+(g%2) as u8,true);
            let (events,_rx)=mpsc::sync_channel(1<<16);
            let mut order:Vec<Frame>=frames.clone();
            for chunk in order.chunks_mut(32){shuffle(chunk,&mut seed);}
            let again:Vec<Frame>=order.iter().filter(|_|next(&mut seed).is_multiple_of(5)).cloned().collect();
            for frame in order{guest_frame(&mut st,&events,frame).unwrap();}
            for frame in again{guest_frame(&mut st,&events,frame).unwrap();}
            prop_assert_eq!(&st.history,&frames);
            prop_assert!(st.early.is_empty());
            for (slot,&n) in counts.iter().enumerate(){prop_assert_eq!(st.input_sequences[slot],n);}
        }
    }
}
#[test]fn a_frame_that_differs_from_one_already_played_or_runs_too_far_ahead_is_refused(){
    let room=room(2);let (events,_rx)=mpsc::sync_channel(1<<10);
    let mut st=guest_state(room.clone(),1,true);
    let one=Frame{number:1,actions:vec![Input{slot:0,sequence:1,action:Action::StartRound}]};
    guest_frame(&mut st,&events,one.clone()).unwrap();
    assert!(guest_frame(&mut st,&events,Frame{number:1,actions:Vec::new()}).is_err(),"another frame 1");
    assert!(guest_frame(&mut st,&events,Frame{number:0,actions:Vec::new()}).is_err());
    assert!(guest_frame(&mut st,&events,Frame{number:2+EARLY_FRAMES as u64+1,actions:Vec::new()}).is_err(),"too far ahead");
    // A gap in a player's inputs: refused (it would desync the simulation).
    assert!(guest_frame(&mut st,&events,Frame{number:2,actions:vec![Input{slot:0,sequence:3,action:Action::StartRound}]}).is_err());
    // Before the match runs, no frame is taken.
    let mut lobby=guest_state(room,1,false);
    assert!(guest_frame(&mut lobby,&events,one).is_err());
}
#[test]fn a_player_with_more_inputs_than_a_frame_takes_has_them_in_the_next_frames(){
    let room=room(2);let (mut flow,_)=running(&room);
    for s in (1..=INPUTS_PER_PLAYER as u64*3).rev(){flow.input(1,s,Action::StartRound).unwrap();}
    let sizes:Vec<usize>=(0..4).map(|_|{let f=flow.advance().unwrap().unwrap();for p in 0..2{flow.ack(p,f.number,[1;32]).unwrap();}f.actions.len()}).collect();
    assert_eq!(sizes,vec![INPUTS_PER_PLAYER;3].into_iter().chain([0]).collect::<Vec<_>>());
    // Too far ahead of the last one had: refused (the sender's sequence is broken).
    assert!(flow.input(1,INPUTS_PER_PLAYER as u64*3+HELD_INPUTS as u64+1,Action::StartRound).is_err());
}

// ---- Joining, leaving, rejoining, the host leaving ----

#[test]fn a_seat_freed_by_a_leaving_player_goes_to_the_next_one(){
    let mut s=State::new(Settings::default(),"Host").unwrap();
    assert_eq!((s.join("A").unwrap(),s.join("B").unwrap(),s.join("C").unwrap()),(1,2,3));
    assert_eq!(explain_refusal(s.join("D").unwrap_err()),ROOM_FULL);
    s.leave(2);
    assert!(s.room.players.iter().all(|p|p.slot!=2),"the seat is free");
    assert_eq!(s.join("E").unwrap(),2,"and the next player gets it");
    assert!(s.room.valid());
}
/// A match of three: player 1 drops and comes back, player 2 leaves for good, a latecomer is
/// turned away, then the host goes and player 1 takes the match over; the old host can rejoin.
#[test]fn joining_leaving_rejoining_and_the_host_leaving_end_in_defined_states(){
    let mut s=State::new(Settings::default(),"Host").unwrap();
    s.room.players[0].endpoint="e0".into();s.room.players[0].key_hash=key_hash("k0");
    for n in 1..3{s.join_from(&format!("P{n}"),format!("e{n}"),key_hash(&format!("k{n}"))).unwrap();}
    for p in 0..3{s.ready(p,true).unwrap();}
    let (mut flow,start)=running(&s.room);
    let mut history=Vec::new();
    let frame=|flow:&mut match_flow::Flow,history:&mut Vec<Frame>|{let f=flow.advance().unwrap().unwrap();for p in 0..3{if !flow.slots_left(p)&&!flow.is_away(p){flow.ack(p,f.number,[1;32]).unwrap();}}history.push(f);};
    flow.input(1,1,Action::StartRound).unwrap();flow.input(2,1,Action::StartRound).unwrap();
    frame(&mut flow,&mut history);
    // A latecomer can't join a match under way (the host's check before seating anyone).
    assert!(flow.start.is_some());assert_eq!(explain_refusal("Match is already in progress".into()),IN_PROGRESS);
    // Player 1 drops: away, its seat held for it; only its own key from its own endpoint gets it back.
    flow.set_away(1).unwrap();
    assert!(can_resume(&flow,0,1,"k1","e1"));
    assert!(!can_resume(&flow,0,1,"k2","e1")&&!can_resume(&flow,0,1,"k1","e2"),"not with another's key or from another endpoint");
    // Frames don't wait for it; it is back once it acknowledges the latest one.
    frame(&mut flow,&mut history);assert!(flow.is_away(1));
    flow.input(1,2,Action::StartRound).unwrap();
    flow.ack(1,history.len() as u64,[1;32]).unwrap();assert!(!flow.is_away(1));
    // Player 2 leaves on purpose: out for good, its Leave right after its last input.
    flow.input(2,2,Action::Sell{tower:1}).unwrap();
    flow.drop_player(2).unwrap();
    assert!(flow.slots_left(2)&&!can_resume(&flow,0,2,"k2","e2"));
    frame(&mut flow,&mut history);
    let last=history.last().unwrap();
    assert!(last.actions.contains(&Input{slot:2,sequence:2,action:Action::Leave}),"{:?}",last.actions);
    assert!(last.actions.contains(&Input{slot:1,sequence:2,action:Action::StartRound}));
    // The host goes: player 1 is the lowest left, so it hosts from the frames it has...
    let (events,_rx)=mpsc::sync_channel(1<<10);
    let mut st=guest_state(s.room.clone(),1,true);st.start=Some(start.clone());
    for f in &history{guest_frame(&mut st,&events,f.clone()).unwrap();}
    st.host_left=true;
    assert_eq!(st.successor(),Some(1));
    let mut next=match_flow::Flow::resume(start,&st.history,1).unwrap();
    // ...the old host away until it rejoins (with its own key), player 2 still gone.
    assert!(next.is_away(0)&&next.slots_left(2));
    assert!(can_resume(&next,1,0,"k0","e0")&&!can_resume(&next,1,2,"k2","e2"));
    // Inputs carry on from where each player's left off, and nothing is ordered twice.
    assert_eq!(next.sequence(1),2);
    next.input(1,2,Action::StartRound).unwrap();next.input(1,3,Action::StartRound).unwrap();
    let f=next.advance().unwrap().unwrap();
    assert_eq!((f.number,f.actions),(history.len() as u64+1,vec![Input{slot:1,sequence:3,action:Action::StartRound}]));
}

// ---- Mod files and pictures ----

fn file(bytes:&[u8])->AssetFile{AssetFile{path:"art/a.png".into(),size:bytes.len() as u64,digest:blake3::hash(bytes).to_hex().to_string()}}
fn data(n:usize)->Vec<u8>{(0..n).map(|i|(i*31%251) as u8).collect()}
/// The chunk requests `pump` sent.
fn asked(sent:&[u8])->Vec<u64>{
    let mut r=sent;let mut out=Vec::new();
    while !r.is_empty(){if let Wire::AssetRequest{offset,..}=block_on(read(&mut r)).unwrap(){out.push(offset);}}
    out
}
fn fetching(f:&AssetFile)->Fetch{let mut fetch=Fetch{total:f.size,..Default::default()};fetch.queue.push(f.clone());fetch}
const C:usize=mods::ASSET_CHUNK;

#[test]fn mod_file_chunks_out_of_order_or_twice_still_make_the_file(){
    let bytes=data(3*C+100);let f=file(&bytes);let mut fetch=fetching(&f);
    let mut sent=Vec::new();block_on(fetch.pump(&mut sent)).unwrap();
    assert_eq!(asked(&sent),vec![0,C as u64,2*C as u64,3*C as u64]);
    let part=|i:usize|&bytes[i*C..((i+1)*C).min(bytes.len())];
    assert_eq!(fetch.chunk(&f.digest,2*C as u64,part(2)).unwrap(),None);
    assert_eq!(fetch.chunk(&f.digest,3*C as u64,part(3)).unwrap(),None);
    assert_eq!(fetch.chunk(&f.digest,0,part(0)).unwrap(),None);
    assert_eq!(fetch.chunk(&f.digest,0,part(0)).unwrap(),None,"twice: ignored");
    assert_eq!(fetch.received(),C as u64,"only what's in order counts as received");
    assert_eq!(fetch.chunk(&f.digest,C as u64,part(1)).unwrap(),Some(bytes.clone()));
    // Another file's chunk is no business of this one.
    assert_eq!(fetch.chunk(&f.digest,0,part(0)).unwrap(),None);
}
#[test]fn a_missing_mod_file_chunk_is_asked_for_again_then_given_up(){
    let bytes=data(2*C+5);let f=file(&bytes);let mut fetch=fetching(&f);
    let mut sent=Vec::new();block_on(fetch.pump(&mut sent)).unwrap();
    let t0=tokio::time::Instant::now();
    // Chunk 0 is lost; 1 and 2 come.
    fetch.chunk(&f.digest,C as u64,&bytes[C..2*C]).unwrap();fetch.chunk(&f.digest,2*C as u64,&bytes[2*C..]).unwrap();
    assert!(!fetch.stalled(t0).unwrap(),"not yet");
    assert!(fetch.stalled(t0+ASSET_STALL+Duration::from_secs(1)).unwrap(),"asked again");
    let mut again=Vec::new();fetch.window.clear();block_on(fetch.pump(&mut again)).unwrap();
    assert_eq!(asked(&again)[0],0,"from the first missing chunk");
    assert_eq!(fetch.chunk(&f.digest,0,&bytes[..C]).unwrap(),Some(bytes.clone()));
    // A host that never answers: given up after a few tries, the next file goes on.
    let other=data(10);let g=file(&other);let mut fetch=fetching(&f);fetch.queue.push(g.clone());fetch.total+=g.size;
    block_on(fetch.pump(&mut Vec::new())).unwrap();
    let mut now=tokio::time::Instant::now();let mut tries=0;
    let error=loop{now+=ASSET_STALL+Duration::from_secs(1);match fetch.stalled(now){Ok(true)=>tries+=1,Ok(false)=>panic!("stalled"),Err(e)=>break e}};
    assert_eq!(tries,ASSET_RETRIES);assert!(error.contains("stopped sending"));
    assert_eq!(fetch.total,g.size,"the given-up file no longer counts");
    fetch.window.clear();block_on(fetch.pump(&mut Vec::new())).unwrap();
    assert_eq!(fetch.chunk(&g.digest,0,&other).unwrap(),Some(other));
}
#[test]fn mod_file_sizes_and_hashes_are_enforced(){
    let bytes=data(C+50);let f=file(&bytes);
    let start=||{let mut fetch=fetching(&f);block_on(fetch.pump(&mut Vec::new())).unwrap();fetch};
    // Longer or shorter than the listed size, a chunk at an odd offset or past the end: refused.
    assert!(start().chunk(&f.digest,0,&data(C+1)).unwrap_err().contains("larger"));
    assert!(start().chunk(&f.digest,C as u64,&data(51)).unwrap_err().contains("larger"));
    assert!(start().chunk(&f.digest,C as u64,&data(49)).unwrap_err().contains("smaller"));
    // (A host whose copy is shorter answers past its end with nothing: refused, not a hang.)
    assert!(start().chunk(&f.digest,C as u64,&[]).unwrap_err().contains("smaller"));
    assert!(start().chunk(&f.digest,7,&data(10)).is_err());
    assert!(start().chunk(&f.digest,2*C as u64,&data(10)).is_err());
    // The right size, other bytes: refused by the hash.
    let mut fetch=start();
    fetch.chunk(&f.digest,0,&bytes[..C]).unwrap();
    let mut wrong=bytes[C..].to_vec();wrong[3]^=1;
    assert!(fetch.chunk(&f.digest,C as u64,&wrong).unwrap_err().contains("hash"));
    assert!(fetch.active.is_none()&&fetch.total==0);
}
#[test]fn pictures_come_together_whatever_the_order_within_limits(){
    use crate::pictures::{Fetch as Pic,Step,CHUNK,MAX_PICTURE,STALE,digest};
    let png=|n:usize|{let mut b=b"\x89PNG\r\n\x1a\n".to_vec();b.extend(data(n));b};
    let two=png(CHUNK+100);let d=digest(&two);let mut f=Pic::default();assert!(f.start(&d));
    // The second chunk first (the first got lost): asked for the first again.
    assert_eq!(f.chunk(&d,CHUNK as u64,&two[CHUNK..]).unwrap(),Step::Ask(0));
    assert_eq!(f.chunk(&d,0,&two[..CHUNK]).unwrap(),Step::Ask(CHUNK as u64));
    assert_eq!(f.chunk(&d,0,&two[..CHUNK]).unwrap(),Step::Duplicate);
    assert_eq!(f.chunk(&d,CHUNK as u64,&two[CHUNK..]).unwrap(),Step::Done(two.clone()));
    // Over the limit, other bytes than the hash, no PNG: refused.
    let big=png(MAX_PICTURE);let d=digest(&big);f.start(&d);f.chunk(&d,0,&big[..CHUNK]).unwrap();
    assert!(f.chunk(&d,CHUNK as u64,&big[CHUNK..]).is_err());
    let d=digest(&two);f.start(&d);f.chunk(&d,0,&two[..CHUNK]).unwrap();
    let mut bad=two[CHUNK..].to_vec();bad[0]^=1;assert!(f.chunk(&d,CHUNK as u64,&bad).is_err());
    let junk=data(200);let d=digest(&junk);f.start(&d);assert!(f.chunk(&d,0,&junk).is_err());
    // One never answered goes stale (and can be asked for again).
    let d=digest(&two);assert!(f.start(&d));let now=std::time::Instant::now();
    assert!(!f.stale_at(now)&&f.stale_at(now+STALE+Duration::from_secs(1)));
}

// ---- A guest's session against a scripted host (in-memory pipe, paused clock) ----

/// Runs a guest's session against `host` (which gets the host's end of the pipe) until the
/// session ends: how, its events, and how long it took.
async fn session<F,Fut>(st:&mut GuestState,fetch:&mut Fetch,host:F)->(SessionEnd,Vec<Event>,Duration)
where F:FnOnce(tokio::io::DuplexStream)->Fut,Fut:std::future::Future<Output=()>+Send+'static{
    let (guest_end,host_end)=tokio::io::duplex(1<<20);
    let task=tokio::spawn(host(host_end));
    let (mut r,mut w)=tokio::io::split(guest_end);
    let (_commands_tx,mut commands)=channel::channel(8);let (events,rx)=mpsc::sync_channel(1<<12);
    let started=tokio::time::Instant::now();
    let end=guest_session(&mut w,&mut r,st,fetch,&mut commands,&events).await.unwrap();
    task.abort();
    (end,rx.try_iter().collect(),started.elapsed())
}
/// A host that reads everything and says `script`, then nothing more (the connection kept open).
fn says(script:Vec<Wire>)->impl FnOnce(tokio::io::DuplexStream)->std::pin::Pin<Box<dyn std::future::Future<Output=()>+Send>>{
    move|io|Box::pin(async move{
        let (mut r,mut w)=tokio::io::split(io);
        for m in script{write(&mut w,&m).await.unwrap();}
        while read(&mut r).await.is_ok(){}
        std::future::pending::<()>().await;
    })
}
fn dropped(end:SessionEnd)->String{match end{SessionEnd::Dropped(why)=>why,SessionEnd::Left=>panic!("left")}}

#[tokio::test(start_paused=true)]
async fn a_host_gone_silent_before_the_match_is_noticed(){
    let mut st=guest_state(room(2),1,false);
    let (end,_,took)=session(&mut st,&mut Fetch::default(),says(Vec::new())).await;
    assert!(dropped(end).contains("stopped answering"));
    assert!(took>=LOBBY_SILENT&&took<LOBBY_SILENT+Duration::from_secs(3),"{took:?}");
}
#[tokio::test(start_paused=true)]
async fn a_host_gone_silent_in_the_match_is_noticed_sooner(){
    let mut st=guest_state(room(2),1,true);
    // (Its Bye in a running match: it left on purpose, and another player takes over.)
    let (end,_,took)=session(&mut st,&mut Fetch::default(),says(vec![Wire::Bye])).await;
    assert!(dropped(end).contains("stopped answering"));assert!(st.host_left);
    assert!(took>=HOST_SILENT&&took<HOST_SILENT+Duration::from_secs(3),"{took:?}");
}
#[tokio::test(start_paused=true)]
async fn a_host_closing_the_room_says_so(){
    let mut st=guest_state(room(2),1,false);
    let (end,_,took)=session(&mut st,&mut Fetch::default(),says(vec![Wire::Pong(0),Wire::Bye])).await;
    assert_eq!(dropped(end),"The host closed the room.");assert!(took<Duration::from_secs(1));
}
#[tokio::test(start_paused=true)]
async fn a_host_that_refuses_and_closes_gives_its_reason(){
    let mut st=guest_state(room(2),1,false);
    let host=|io:tokio::io::DuplexStream|async move{let (_r,mut w)=tokio::io::split(io);write(&mut w,&Wire::Reject("Initial simulation states differ".into())).await.unwrap();};
    let (end,events,_)=session(&mut st,&mut Fetch::default(),host).await;
    assert_eq!(dropped(end),"Initial simulation states differ");
    assert!(events.iter().any(|e|matches!(e,Event::Error(e) if e=="Initial simulation states differ")));
}
#[tokio::test(start_paused=true)]
async fn a_bad_mod_file_chunk_loses_the_file_not_the_connection(){
    let bytes=data(100);let f=file(&bytes);let mut fetch=fetching(&f);
    let digest=f.digest.clone();
    let host=move|io:tokio::io::DuplexStream|->std::pin::Pin<Box<dyn std::future::Future<Output=()>+Send>>{Box::pin(async move{
        let (mut r,mut w)=tokio::io::split(io);
        loop{match read(&mut r).await{
            // Not base64 at all, then the host closes the room.
            Ok(Wire::AssetRequest{..})=>{write(&mut w,&Wire::AssetChunk{digest:digest.clone(),offset:0,data:"%%%".into()}).await.unwrap();write(&mut w,&Wire::Bye).await.unwrap();},
            Ok(_)=>{},Err(_)=>break,
        }}
    })};
    let mut st=guest_state(room(2),1,false);
    let (end,events,_)=session(&mut st,&mut fetch,host).await;
    assert_eq!(dropped(end),"The host closed the room.","the session went on until the host closed it");
    assert!(events.iter().any(|e|matches!(e,Event::Error(e) if e.starts_with("Couldn't download a room mod file"))),"{events:?}");
    assert!(fetch.active.is_none()&&fetch.total==0);
}
#[tokio::test(start_paused=true)]
async fn guest_session_drains_commands_when_writes_stall(){
    let (guest_end,host_end)=tokio::io::duplex(64);
    let _host=host_end; // Held open, never read from, so writes fill the pipe and stall.
    let (mut r,mut w)=tokio::io::split(guest_end);
    let (tx,mut commands)=channel::channel(256);let (events,_rx)=mpsc::sync_channel(256);
    let mut st=guest_state(room(2),1,true);let mut fetch=Fetch::default();
    let feeder=tokio::spawn(async move{
        // Send >256 Acks steadily while writer is stalled; commands must keep draining cleanly.
        for frame in 1..=300{
            if tx.try_send(Command::Ack{frame,digest:[0;32]}).is_err(){break;}
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    let end=guest_session(&mut w,&mut r,&mut st,&mut fetch,&mut commands,&events).await.unwrap();
    feeder.abort();
    assert!(matches!(end,SessionEnd::Dropped(_)),"expected clean session drop when writes stall, got left");
}
#[tokio::test(start_paused=true)]
async fn lagged_and_jittered_guest_session_handles_bursts_and_40_frames(){
    async fn lag_pipe<R:AsyncRead+Unpin,W:AsyncWrite+Unpin>(mut rx:R,mut tx:W,mut step:u64){
        let mut buf=[0u8;4096];
        loop{
            let Ok(n)=rx.read(&mut buf).await else{break};
            if n==0{break;}
            step=step.wrapping_mul(6364136223846793005).wrapping_add(1);
            // 120..189 ms one-way (~240..378 ms RTT with jitter).
            tokio::time::sleep(Duration::from_millis(120+(step%70))).await;
            if tx.write_all(&buf[..n]).await.is_err(){break;}
        }
    }
    let (guest_io,guest_pipe)=tokio::io::duplex(1<<16);
    let (host_pipe,host_io)=tokio::io::duplex(1<<16);
    let (gr,gw)=tokio::io::split(guest_pipe);
    let (hr,hw)=tokio::io::split(host_pipe);
    let t1=tokio::spawn(lag_pipe(gr,hw,1));
    let t2=tokio::spawn(lag_pipe(hr,gw,99));
    let (mut r,mut w)=tokio::io::split(guest_io);
    let (tx,mut commands)=channel::channel(256);let (events,rx)=mpsc::sync_channel(4096);
    let mut st=guest_state(room(2),1,true);let mut fetch=Fetch::default();
    let got_inputs=Arc::new(std::sync::atomic::AtomicUsize::new(0));let got_acks=Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (gi,ga)=(got_inputs.clone(),got_acks.clone());
    let host=tokio::spawn(async move{
        let (mut hr,mut hw)=tokio::io::split(host_io);
        let reader=tokio::spawn(async move{
            while let Ok(msg)=read(&mut hr).await{
                match msg{Wire::Input{..}=>{gi.fetch_add(1,Ordering::Relaxed);},Wire::Ack{..}=>{ga.fetch_add(1,Ordering::Relaxed);},_=>{}}
            }
        });
        for n in 1..=40u64{
            write(&mut hw,&Wire::Frame(Frame{number:n,actions:Vec::new()})).await.unwrap();
            if n%8==0{tokio::time::sleep(Duration::from_millis(80)).await;}
        }
        // Let buffered Acks & Inputs finish traveling across the 300 ms RTT pipe, then close cleanly.
        tokio::time::sleep(Duration::from_secs(2)).await;
        write(&mut hw,&Wire::Bye).await.unwrap();
        let _=reader.await;
    });
    let feeder=tokio::spawn(async move{
        for seq in 1..=30u64{tx.send(Command::Input{sequence:seq,action:Action::Pointer{at:[seq as f32,0.0]}}).await.unwrap();}
        for frame in 1..=40u64{
            tx.send(Command::Ack{frame,digest:[1;32]}).await.unwrap();
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        std::future::pending::<()>().await;
    });
    let end=guest_session(&mut w,&mut r,&mut st,&mut fetch,&mut commands,&events).await.unwrap();
    feeder.abort();host.abort();drop((r,w));t1.abort();t2.abort();
    // Host closing with Bye while st.running sets host_left, then after HOST_SILENT drops cleanly.
    assert!(matches!(end,SessionEnd::Dropped(_)));
    let frames=rx.try_iter().filter(|e|matches!(e,Event::Frame(_))).count();
    assert_eq!(frames,40,"all 40 frames received over 300 ms jittered pipe");
    assert_eq!(got_inputs.load(Ordering::Relaxed),30,"all 30 inputs arrived across jitter");
    assert_eq!(got_acks.load(Ordering::Relaxed),40,"all 40 acks arrived across jitter");
    assert_eq!(st.next_frame,41);
}

// Text a player types or pastes, and files on disk, are untrusted too: an invite, a room code or
// link, and a saved ticket's secret must give an answer or a refusal, never a panic.
proptest!{
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn any_pasted_invite_is_an_answer_or_a_refusal(text in "\\PC{0,300}"){
        let _=Invite::parse(&text);
        let _=Invite::parse(&format!("RR1-{text}"));
        let _=Invite::parse(&format!("rrbtd6://join/RR1-{text}"));
    }
    #[test]
    fn any_typed_room_code_is_a_code_or_nothing(text in "\\PC{0,200}"){
        for t in [text.clone(),format!("https://example.com/join?{text}"),format!("rrbtd6://join/{text}")]{
            if let Some(code)=crate::codes::normalize(&t){
                prop_assert_eq!(code.len(),8);
                prop_assert_eq!(crate::codes::normalize(&crate::codes::display(&code)),Some(code));
            }
        }
        let _=crate::codes::display(&text);
    }
    #[test]
    fn any_saved_secret_is_a_key_or_nothing(text in "\\PC{0,80}"){
        if let Some(bytes)=decode_secret(&text){
            let hex:String=bytes.iter().map(|b|format!("{b:02x}")).collect();
            prop_assert_eq!(hex,text.to_ascii_lowercase());
        }
    }
    #[test]
    fn a_secret_round_trips(bytes in proptest::array::uniform32(any::<u8>())){
        let hex:String=bytes.iter().map(|b|format!("{b:02x}")).collect();
        prop_assert_eq!(decode_secret(&hex),Some(bytes));
        prop_assert_eq!(decode_secret(&hex.to_ascii_uppercase()),Some(bytes));
    }
}
#[test]
fn a_secret_with_signs_or_odd_characters_is_refused(){
    // u8::from_str_radix takes a leading '+', so "+f" would have passed as a byte.
    assert_eq!(decode_secret(&"+f".repeat(32)),None);
    assert_eq!(decode_secret(&"0g".repeat(32)),None);
    assert_eq!(decode_secret(&"é".repeat(32)),None);
    assert_eq!(decode_secret(&"0".repeat(63)),None);
}
#[test]
fn an_invite_survives_being_pasted_with_spaces_and_as_a_link(){
    let id=iroh::SecretKey::from_bytes(&[3;32]).public();
    let token="0123456789abcdef0123456789ABCDEF";
    let text=format!("RR1-{id}-{token}");
    for t in [text.clone(),format!("  {text}\n"),format!("rrbtd6://join/{text}")]{
        let invite=Invite::parse(&t).unwrap();
        assert_eq!(invite.endpoint,id);
        assert_eq!(invite.encode(),format!("RR1-{id}-{}",token.to_ascii_lowercase()));
    }
    assert!(Invite::parse(&format!("{text}-extra")).is_err());
    assert!(Invite::parse(&format!("RR2-{id}-{token}")).is_err());
}

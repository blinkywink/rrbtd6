//! Headless two-process transport verification. Writes temporary invites only to the requested folder.
use rrbtd6_coop::{Client,Command,Event,Invite,Options,Settings,Action};
use std::{path::PathBuf,time::{Duration,Instant}};
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}}
fn run()->Result<(),String>{
    let args:Vec<String>=std::env::args().collect();
    let role=args.get(1).ok_or("Expected host/join and output directory")?;
    let players=args.iter().find_map(|a|a.strip_prefix("--players=")).unwrap_or("2").parse::<usize>().map_err(|_|"Invalid player count")?;
    if !(2..=4).contains(&players){return Err("Player count must be 2 to 4".into());}
    let mut own_slot=0u8;
    let dir=PathBuf::from(args.get(2).ok_or("Expected output directory")?);std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let mut options=Options::new(if role=="host"{"Probe Host"}else{"Probe Guest"},"probe-1");
    // --mismatch: another RustTD6 version (the host's refusal says which).
    options.build=rrbtd6_coop::Build{app:if args.iter().any(|a|a=="--mismatch"){"0.001"}else{"0.002"}.into(),commit:String::new(),btd6:"58.0".into(),platform:String::new()};
    options.force_relay=args.iter().any(|a|a=="--relay-only");
    // --codes: the host lists its room with the room code service (RRBTD6_ROOM_SERVICE), and
    // guests join by the short code it gets.
    let by_code=args.iter().any(|a|a=="--codes");
    options.room_codes=by_code;
    let client=if role=="host"{Client::host(options,Settings::default())}else if role=="rejoin"{
        let saved=std::fs::read_to_string(dir.join("ticket.json")).map_err(|e|e.to_string())?;
        let ticket:rrbtd6_coop::Ticket=serde_json::from_str(&saved).map_err(|e|e.to_string())?;
        if args.iter().any(|a|a=="--check-rejoin"){
            let (check,result)=Client::check_rejoin(options.clone(),ticket.clone())?;
            let deadline=Instant::now()+Duration::from_secs(35);
            while !check.is_closed(){
                if Instant::now()>deadline{return Err("Rejoin check timed out".into());}
                std::thread::sleep(Duration::from_millis(50));
            }
            if result.try_recv()!=Ok(true){return Err("Saved seat unavailable".into());}
        }
        Client::rejoin(options,ticket)?
    }else if by_code&&role=="join"&&!args.iter().any(|a|a=="--expect-reject"){
        let deadline=Instant::now()+Duration::from_secs(30);
        while !dir.join("code.txt").exists(){if Instant::now()>deadline{return Err("The host never got a room code".into());}std::thread::sleep(Duration::from_millis(100));}
        let code=std::fs::read_to_string(dir.join("code.txt")).map_err(|e|e.to_string())?;
        Client::join_code(options,rrbtd6_coop::codes::normalize(&code).ok_or("Invalid room code")?)
    }else{
        let mut code=std::fs::read_to_string(dir.join("invite.txt")).map_err(|e|e.to_string())?;
        if args.iter().any(|a|a=="--wrong-token"){
            let last=code.pop().ok_or("Empty code")?;code.push(if last=='0'{'1'}else{'0'});
        }
        Client::join(options,Invite::parse(&code)?)
    };
    let mut profiles=std::collections::HashSet::new();
    let start=Instant::now();let mut changed=false;let mut ready=false;let mut ready_at=None;let mut rtt=None;
    let mods_test=args.iter().any(|a|a=="--mods");let mut mods_sent=false;
    let match_test=args.iter().any(|a|a=="--match");let mut started=false;let mut running=false;
    let desync=args.iter().any(|a|a=="--desync");
    // --drop: the guest's connection drops at frame 30 and it rejoins; an input sent meanwhile must still arrive.
    let drop_test=args.iter().any(|a|a=="--drop");let mut dropped=false;let mut reconnected=false;let mut held_input=false;let mut done_at:Option<Instant>=None;let mut held_seen=false;let mut waiting_seen=false;
    // --crash: the guest saves its rejoin ticket and its process ends at frame 30 (no goodbye); a new
    // process (role "rejoin") comes back with the ticket, replays the match and finishes it.
    let crash_test=args.iter().any(|a|a=="--crash");
    // --host-crash: the host saves its ticket and its process ends at frame 30; slot 1 takes the
    // match over, the others follow, and the old host comes back with its ticket as a guest.
    let host_crash=args.iter().any(|a|a=="--host-crash");let mut hosting=role=="host";
    // --host-outage: the host's network goes for 6 seconds at frame 30 (its game stays open); the
    // others take the match over and the old host finds them and joins, its game carrying on.
    let host_outage=args.iter().any(|a|a=="--host-outage");let mut ticket:Option<rrbtd6_coop::Ticket>=None;let mut resumed:Option<u64>=None;let mut back_seen=false;
    let mut frames=0u64;let mut checksum=[7u8;32];let mut advance_at=Instant::now();
    loop{
        for event in client.poll(){match event{
            Event::Hosting{invite}=>std::fs::write(dir.join("invite.txt"),invite).map_err(|e|e.to_string())?,
            Event::HostSlot(_)=>{},
            Event::Joined{slot}=>{own_slot=slot;client.send(Command::PublicProfile(format!("{{\"displayName\":\"Probe {slot}\"}}")))?;},
            // Everyone's public profile reaches everyone (the lobby's player info).
            Event::PublicProfile{slot,data}=>{if slot!=own_slot&&data.contains(&format!("Probe {slot}")){profiles.insert(slot);}},
            Event::RoomCode(code)=>{if !by_code{return Err("Unexpected room code".into());}std::fs::write(dir.join("code.txt"),rrbtd6_coop::codes::display(&code)).map_err(|e|e.to_string())?;},
            Event::Room(room)=>{
                if role=="host"{
                    if mods_test&&!mods_sent{
                        let package=rrbtd6_coop::ModPackage::new(r#"{"api_version":1,"id":"relay-test","name":"Relay test","version":"1","content":[{"op":"set","path":"/modes/Medium/cash","value":1234}]}"#.into())?;
                        client.send(Command::Mods(vec![package]))?;mods_sent=true;
                    }
                    if room.players.len()==players&&!changed{
                        let mut settings=room.settings.clone();settings.map="MonkeyMeadow".into();settings.difficulty=2;
                        client.send(Command::Settings(settings))?;changed=true;
                    }
                    ready|=room.players.len()==players&&room.players.iter().filter(|p|p.slot!=0).all(|p|p.ready);
                    if match_test&&ready&&!started{
                        if !room.players.iter().any(|p|p.slot==0&&p.ready){client.send(Command::Ready(true))?;}
                        else{client.send(Command::Start)?;started=true;}
                    }
                    if !match_test&&ready&&room.players.len()==1{
                        std::fs::write(dir.join("host-result.json"),r#"{"connected":true,"settings":true,"ready":true,"disconnect":true}"#).map_err(|e|e.to_string())?;
                        let _=client.send(Command::Leave);return Ok(());
                    }
                }else{
                    if mods_test&&room.settings.map=="MonkeyMeadow"{
                        if room.mods.len()!=1||room.mods[0].id!="relay-test"{return Err("Host mod did not transfer to guest".into());}
                        rrbtd6_coop::mods::validate(&room.mods)?;
                    }
                    if room.settings.map=="MonkeyMeadow"&&room.settings.difficulty==2&&!changed{client.send(Command::Ready(true))?;changed=true;}
                    if room.players.iter().any(|p|p.slot==own_slot&&p.ready){ready=true;ready_at.get_or_insert(Instant::now());}
                }
            },
            Event::Latency(ms)=>rtt=Some(ms),
            Event::Host(now)=>{if !(host_crash||host_outage){return Err("Unexpected host takeover".into());}hosting=now;if !now{reconnected=true;}},
            Event::Reconnecting(_)=>{
                if host_crash||host_outage{continue;}
                if !drop_test||!dropped{return Err("Unexpected reconnect".into());}
                if !held_input{held_input=true;client.send(Command::Input{sequence:2,action:Action::StartRound})?;}
            },
            Event::Away(slots)=>{if !slots.is_empty(){waiting_seen=true;}else if waiting_seen{back_seen=true;}},
            Event::Ticket(t)=>{ticket=Some(t);},
            Event::Resumed{sequence}=>{resumed=Some(sequence);},
            Event::Reconnected=>{if !host_crash&&!host_outage&&(!drop_test||!dropped){return Err("Unexpected reconnect".into());}reconnected=true;},
            Event::Prepare(setup)=>{
                if !match_test||setup.room.settings.map!="MonkeyMeadow"{return Err("Unexpected match configuration".into());}
                if mods_test&&(setup.room.mods.len()!=1||setup.room.mods[0].id!="relay-test"){return Err("Match lost selected mods".into());}
                client.send(Command::Loaded(if desync&&role!="host"{[8;32]}else{checksum}))?;
            },
            Event::Asset{..}|Event::AssetProgress{..}|Event::Picture{..}=>{},
            // (The probe's checksum is the frames' chain: a resync is never asked of it.)
            Event::Resync{frame,..}=>return Err(format!("Unexpected resync at frame {frame}")),
            Event::Running=>{
                running=true;
                if role=="rejoin"{if resumed!=Some(1){return Err(format!("Expected to resume after input 1, got {resumed:?}"));}continue;}
                client.send(Command::Input{sequence:1,action:if role=="host"{Action::Place{kind:"DartMonkey".into(),at:[12.0,20.0]}}else{Action::StartRound}})?;
            },
            Event::Frame(frame)=>{
                if frame.number!=frames+1{return Err("Frame order differs".into());}
                if frame.actions.iter().any(|i|i.slot==own_slot&&i.sequence==2){held_seen=true;}
                let mut hash=blake3::Hasher::new();hash.update(&checksum);hash.update(&serde_json::to_vec(&frame).map_err(|e|e.to_string())?);checksum = *hash.finalize().as_bytes();
                frames=frame.number;client.send(Command::Ack{frame:frames,digest:checksum})?;
                if drop_test&&role!="host"&&frames==30&&!dropped{dropped=true;client.send(Command::DropConnection)?;}
                if host_outage&&role=="host"&&frames==30&&!dropped{dropped=true;client.send(Command::DropConnection)?;}
                if host_crash&&role=="host"&&frames==30{
                    let t=ticket.clone().ok_or("No rejoin ticket")?;
                    if t.slot!=0||t.hosts.iter().filter(|h|!h.is_empty()).count()!=players{return Err("The host's ticket lacks the players' addresses".into());}
                    std::fs::write(dir.join("ticket.json"),serde_json::to_string(&t).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                    std::process::exit(0);
                }
                if crash_test&&role=="join"&&frames==30{
                    let t=ticket.clone().ok_or("No rejoin ticket")?;
                    std::fs::write(dir.join("ticket.json"),serde_json::to_string(&t).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                    std::process::exit(0);
                }
                if drop_test&&role!="host"&&frames==120&&!reconnected{return Err("Never reconnected".into());}
                if drop_test&&role!="host"&&frames==120&&!held_seen{return Err("The input sent while reconnecting never arrived".into());}
                if frames==120{
                    let body=serde_json::json!({"frames":frames,"digest":checksum,"settings":true,"reconnected":reconnected||role=="rejoin"||hosting&&role!="host","hosting":hosting});
                    std::fs::write(dir.join(if role=="host"{"host-match.json"}else{"join-match.json"}),body.to_string()).map_err(|e|e.to_string())?;
                    if !hosting{std::thread::sleep(Duration::from_millis(300));client.send(Command::Leave)?;std::thread::sleep(Duration::from_millis(250));return Ok(());}
                }
            },
            Event::Error(e)=>{
                if desync&&role=="host"&&e.contains("Initial simulation states differ"){
                    std::fs::write(dir.join("host-desync.json"),r#"{"stopped":true}"#).map_err(|e|e.to_string())?;return Ok(());
                }
                if match_test&&role=="host"&&frames==120&&e.contains("disconnected"){return Ok(());}
                if args.iter().any(|a|a=="--expect-reject"){
                    let expected=if args.iter().any(|a|a=="--wrong-token"){"room code or invite is wrong"}else{"You're on RustTD6 0.001, the host is on RustTD6 0.002"};
                    if !e.contains(expected){return Err(format!("Expected specific rejection, got: {e}"));}
                    let body=serde_json::json!({"rejected":true,"reason":e});
                    std::fs::write(dir.join("reject-result.json"),body.to_string()).map_err(|e|e.to_string())?;return Ok(());
                }
                return Err(e);
            },
            Event::Disconnected(e)=>{
                if desync&&role!="host"&&!running{
                    std::fs::write(dir.join("join-desync.json"),r#"{"stopped":true}"#).map_err(|e|e.to_string())?;return Ok(());
                }
                return Err(e);
            },
        }}
        if match_test&&hosting&&running&&frames<120&&advance_at.elapsed()>Duration::from_millis(100){client.send(Command::Advance)?;advance_at=Instant::now();}
        // (A guest leaving no longer ends the match: the host stops once it has served every frame.)
        if match_test&&hosting&&frames==120{
            if drop_test&&!waiting_seen{return Err("The host never announced the player away".into());}
            // --crash / --host-crash: the host waits for the rejoined player to catch up before it stops.
            if !(crash_test||host_crash||host_outage)||back_seen{done_at.get_or_insert(Instant::now());}
        }
        if done_at.is_some_and(|t|t.elapsed()>Duration::from_secs(2)){return Ok(());}
        if !match_test&&role!="host"&&ready&&ready_at.is_some_and(|t|t.elapsed()>Duration::from_secs(3)){
            let body=serde_json::json!({"connected":true,"settings":changed,"ready":ready,"rttMs":rtt,"profiles":profiles.len()});
            std::fs::write(dir.join("join-result.json"),body.to_string()).map_err(|e|e.to_string())?;
            client.send(Command::Leave)?;std::thread::sleep(Duration::from_millis(250));return Ok(());
        }
        if start.elapsed()>Duration::from_secs(if crash_test||host_crash||host_outage{150}else{65}){return Err("Transport verification timed out".into());}
        std::thread::sleep(Duration::from_millis(10));
    }
}

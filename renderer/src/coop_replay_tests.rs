//! Simulation-level replay checks, separate from transport-only command-history tests.
//! These compare observable combat state; they are not a complete state serializer.
use crate::game::{Game,tests_support};
use rrbtd6_coop::{Action,Frame,Input,STEPS_PER_FRAME};
use serde_json::{Value,json};

fn observations(g:&Game)->Value{
    let towers:Vec<_>=g.towers.iter().map(|t|{
        let mut abilities:Vec<_>=t.ability_cd.iter().map(|(k,v)|(k,v.to_bits())).collect();abilities.sort_unstable_by_key(|(k,_)|*k);
        json!([t.id,t.def,t.pos,t.tiers,t.invested,t.pops,t.shots,t.weapons.iter().map(|w|w.last).collect::<Vec<_>>(),t.bank,t.xp,t.point,abilities])
    }).collect();
    let bloons:Vec<_>=g.bloons.iter().map(|b|json!([b.id,b.kind,b.dist,b.pos,b.hp,b.decamo,b.path,b.base,b.grow_t,b.grow_ceiling])).collect();
    let projectiles:Vec<_>=g.projectiles.iter().map(|p|json!([p.uid,p.owner,p.pos,p.vel,p.frames_left,p.pierce,p.target,p.value])).collect();
    json!([g.cash,g.debt,g.lives,g.round,g.round_active,g.game_over,g.won,g.popped,towers,bloons,projectiles])
}
fn apply(g:&mut Game,frame:&Frame){
    for input in &frame.actions{
        match &input.action{
            Action::Place{kind,at}=>{let def=g.tower_defs.iter().position(|(id,_)|id==kind).unwrap();assert!(g.place(def,*at));},
            Action::Upgrade{tower,path}=>{let t=g.towers.iter().position(|t|t.id==*tower).unwrap();assert!(g.upgrade(t,*path as usize));},
            Action::Sell{tower}=>{let t=g.towers.iter().position(|t|t.id==*tower).unwrap();g.sell(t);},
            Action::StartRound=>g.start_round(),
            _=>panic!("Unsupported replay-test action"),
        }
    }
    for _ in 0..STEPS_PER_FRAME{g.step();}
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
fn two_replicas_replay_combat_upgrades_and_stable_tower_ids(){
    let mut a=tests_support::game();let mut b=tests_support::game();
    let dart=a.tower_defs.iter().position(|(id,_)|id=="DartMonkey").unwrap();
    // Use a real valid placement, then reproduce it through a network-shaped action.
    let mut placement=tests_support::game();let t=tests_support::place_near(&mut placement,dart,180.0);let at=placement.towers[t].pos;
    let mut sequence=[0u64;2];
    let mut saw_bloons=false;let mut saw_projectiles=false;
    for number in 1..=1000{
        let action=match number{
            1=>Some((0,Action::Place{kind:"DartMonkey".into(),at})),
            2=>Some((1,Action::StartRound)),
            90=>Some((0,Action::Upgrade{tower:a.towers[0].id,path:0})),
            // Start requests while a round is active should have the same no-op result.
            n if n%80==0=>Some((1,Action::StartRound)),
            900=>Some((0,Action::Sell{tower:a.towers[0].id})),
            _=>None,
        };
        let actions=action.map(|(slot,action)|{sequence[slot]+=1;Input{slot:slot as u8,sequence:sequence[slot],action}}).into_iter().collect();
        let host_dbg=format!("{:?}",actions);
        let host=Frame{number,actions};
        // Actual wire serialization, not a shared object passed to both replicas.
        let guest:Frame=serde_json::from_slice(&serde_json::to_vec(&host).unwrap()).unwrap();
        apply(&mut a,&host);apply(&mut b,&guest);
        saw_bloons|=!a.bloons.is_empty();saw_projectiles|=!a.projectiles.is_empty();
        assert_eq!(observations(&a),observations(&b),"Replica divergence at frame {number}");
        // Renderers consume effects at different times. Those must not alter combat.
        a.pops.clear();a.sfx.clear();a.tracers.clear();a.bursts.clear();a.cash_pops.clear();
    }
    assert!(saw_bloons&&saw_projectiles&&a.popped>0,"Replay must exercise real combat");
}

/// A long three-player match through two whole Replicas (as two clients run it): random but
/// seeded actions of every common kind, each frame sent through the wire format, and both
/// clients' state digests compared every frame. Any order- or float-dependent nondeterminism in
/// the simulation or the replica shows up as a divergence here. Along the way: halfway, a player
/// rejoins as a new process does (a fresh game and Replica replaying every frame from the start,
/// then playing on beside the others); with 3+ players the last one leaves at three quarters (its
/// towers and cash pass on, it sends nothing more); a defeat is answered with a Continue.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
fn a_long_three_player_match_never_diverges(){
    use crate::coop_game::Replica;
    use rrbtd6_coop::TowerChange;
    let frames:u64=std::env::var("RRBTD6_COOP_SOAK_FRAMES").ok().and_then(|s|s.parse().ok()).unwrap_or(1500);
    // RRBTD6_COOP_SOAK_PLAYERS: 2 to 4 (default 3).
    let players=std::env::var("RRBTD6_COOP_SOAK_PLAYERS").ok().and_then(|s|s.parse::<u8>().ok()).unwrap_or(3).clamp(2,4);
    let mut slots:Vec<u8>=(0..players).collect();
    let all_slots=slots.clone();
    // Every frame as sent, for the rejoining player's catch-up.
    let mut history:Vec<Vec<u8>>=Vec::new();
    let mut rejoined:Option<(Game,Replica)>=None;
    // RRBTD6_COOP_SOAK_MK=1: every Monkey Knowledge item on (game_mk_all.json, as a co-op match
    // with everyone's knowledge), so the knowledge paths get the same check.
    let soak_game=||if std::env::var("RRBTD6_COOP_SOAK_MK").is_ok_and(|v|v=="1"){
        let p=concat!(env!("CARGO_MANIFEST_DIR"),"/../local_extracted/game/game_mk_all.json");
        let d:crate::data::GameData=serde_json::from_str(&std::fs::read_to_string(p).expect("game_mk_all.json")).unwrap();
        let mut g=Game::new(d);g.cash=1e9;g
    }else{tests_support::game()};
    let (mut ga,mut gb)=(soak_game(),soak_game());
    // (As a match does: everyone takes the room's seed, main.rs `game.freeplay_seed=config.seed`.)
    ga.freeplay_seed=1234567;gb.freeplay_seed=1234567;
    let (mut ra,mut rb)=(Replica::new(all_slots.clone()).unwrap(),Replica::new(all_slots.clone()).unwrap());
    ra.prepare(&mut ga).unwrap();rb.prepare(&mut gb).unwrap();
    // Places that take a tower: probed on a scratch game around the track.
    let kinds:Vec<String>=ga.shop.iter().filter(|s|!s.hero).map(|s|s.id.clone()).collect();
    let probe=tests_support::game();
    let dart=probe.tower_defs.iter().position(|(id,_)|id=="DartMonkey").unwrap();
    let mut spots:Vec<[f32;2]>=Vec::new();
    let len=probe.track.length();
    for k in 0..60{
        let c=probe.track.pos(len*(k as f32+0.5)/60.0);
        for (dx,dy) in [(26.0f32,0.0f32),(-26.0,0.0),(0.0,26.0),(0.0,-26.0),(38.0,38.0),(-38.0,-38.0)]{
            let p=[c[0]+dx,c[1]+dy];
            if probe.can_place(dart,p)&&spots.iter().all(|q|(q[0]-p[0]).hypot(q[1]-p[1])>=20.0){spots.push(p);}
        }
    }
    assert!(spots.len()>=20,"enough tower spots");
    // RRBTD6_COOP_SOAK_SEED / _FRAMES: other matches, longer ones.
    let mut seed:u64=std::env::var("RRBTD6_COOP_SOAK_SEED").ok().and_then(|s|s.parse().ok()).unwrap_or(0x9e3779b97f4a7c15).max(1);
    let mut next=move|n:u64|->u64{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed%n.max(1)};
    let mut sequence=[0u64;4];
    let (mut accepted,mut placed)=(0usize,0usize);
    for number in 1..=frames{
        let mut actions=Vec::new();
        for _ in 0..next(3){
            let slot=slots[next(slots.len() as u64) as usize];
            let mine:Vec<u64>=ga.towers.iter().filter(|t|t.sub.is_none()&&ra.owns(slot,t.id)).map(|t|t.id).collect();
            let pick=|r:u64|mine.get(r as usize%mine.len().max(1)).copied();
            let action=match next(12){
                0|1=>Some(Action::Place{kind:kinds[next(kinds.len() as u64) as usize].clone(),at:spots[next(spots.len() as u64) as usize]}),
                2|3=>pick(next(1000)).map(|tower|Action::Upgrade{tower,path:next(3) as u8}),
                4=>pick(next(1000)).map(|tower|Action::Target{tower,mode:next(4) as u8}),
                5=>pick(next(1000)).map(|tower|Action::Ability{tower,index:0,at:None,target:None}),
                6=>(next(8)==0).then(||pick(next(1000)).map(|tower|Action::Sell{tower})).flatten(),
                7=>Some(Action::Donate{to:slots[next(slots.len() as u64) as usize],amount:(1+next(500)) as f64}),
                8=>Some(Action::RequestCash),
                9=>pick(next(1000)).map(|tower|Action::Tower{tower,change:TowerChange::CamoPriority(next(2)==0)}),
                10=>Some(Action::Speed{value:if next(2)==0{1}else{3}}),
                _=>Some(Action::StartRound),
            };
            if let Some(action)=action{sequence[slot as usize]+=1;actions.push(Input{slot,sequence:sequence[slot as usize],action});}
        }
        // Keep rounds coming.
        if number%40==0{sequence[0]+=1;actions.push(Input{slot:0,sequence:sequence[0],action:Action::StartRound});}
        // A defeat: someone presses Continue (the lost round replays for everyone).
        if ga.game_over&&!ga.won{let slot=slots[next(slots.len() as u64) as usize];sequence[slot as usize]+=1;actions.push(Input{slot,sequence:sequence[slot as usize],action:Action::Continue});}
        // The last player leaves (the host sequences their Leave; nothing from them after it).
        if players>=3&&number==frames*3/4{let slot=players-1;let n0=actions.len();actions.retain(|i|i.slot!=slot);sequence[slot as usize]-=(n0-actions.len()) as u64;sequence[slot as usize]+=1;actions.push(Input{slot,sequence:sequence[slot as usize],action:Action::Leave});slots.retain(|s|*s!=slot);}
        let host_dbg=format!("{:?}",actions);
        let host=Frame{number,actions};
        let guest:Frame=serde_json::from_slice(&serde_json::to_vec(&host).unwrap()).unwrap();
        let before=ga.towers.len();
        let res_a=ra.apply(&mut ga,&host).unwrap();
        let res_b=rb.apply(&mut gb,&guest).unwrap();
        assert_eq!(res_a,res_b,"accepted actions differ at frame {number}");
        history.push(serde_json::to_vec(&host).unwrap());
        if number==frames/2{
            // A rejoin: a new game and Replica replay the whole match so far from the wire frames.
            let mut gc=soak_game();gc.freeplay_seed=1234567;
            let mut rc=Replica::new(all_slots.clone()).unwrap();rc.prepare(&mut gc).unwrap();
            for bytes in &history{let f:Frame=serde_json::from_slice(bytes).unwrap();rc.apply(&mut gc,&f).unwrap();gc.pops.clear();gc.sfx.clear();gc.tracers.clear();gc.bursts.clear();gc.cash_pops.clear();}
            assert_eq!(rc.digest(&gc),ra.digest(&ga),"the rejoining replay differs at frame {number}");
            assert_eq!(observations(&gc),observations(&ga),"the rejoining replay's combat differs at frame {number}");
            rejoined=Some((gc,rc));
        }else if let Some((gc,rc))=rejoined.as_mut(){
            let f:Frame=serde_json::from_slice(history.last().unwrap()).unwrap();
            assert_eq!(rc.apply(gc,&f).unwrap(),res_a,"the rejoined player accepted other actions at frame {number}");
            assert_eq!(rc.digest(gc),ra.digest(&ga),"the rejoined player diverged at frame {number}");
            gc.pops.clear();gc.sfx.clear();gc.tracers.clear();gc.bursts.clear();gc.cash_pops.clear();
        }
        accepted+=res_a.iter().filter(|x|**x).count();placed+=ga.towers.len().saturating_sub(before);
        if ra.digest(&ga)!=rb.digest(&gb){
            eprintln!("DIVERGE frame {number}: game digest equal {}, owners equal {}, speed {} {}, auto {} {}, frame {} {}",
                ga.coop_digest()==gb.coop_digest(),ra.owners==rb.owners,ra.speed,rb.speed,ra.auto_start,rb.auto_start,ra.frame,rb.frame);
            eprintln!("DIVERGE actions {:?}",host_dbg);
            eprintln!("DIVERGE projectile counts {} {}",ga.projectiles.len(),gb.projectiles.len());
            let ua:std::collections::BTreeSet<u64>=ga.projectiles.iter().map(|p|p.uid).collect();let ub:std::collections::BTreeSet<u64>=gb.projectiles.iter().map(|p|p.uid).collect();
            eprintln!("DIVERGE only a {:?} only b {:?}",ua.difference(&ub).collect::<Vec<_>>(),ub.difference(&ua).collect::<Vec<_>>());
            for (x,y) in ga.projectiles.iter().zip(&gb.projectiles){if x.uid!=y.uid||x.pos!=y.pos||x.pierce!=y.pierce{eprintln!("DIVERGE first diff a uid {} owner {} pid {} pos {:?} | b uid {} owner {} pid {} pos {:?}",x.uid,x.owner,x.spec.pid,x.pos,y.uid,y.owner,y.spec.pid,y.pos);break;}}
            let (oa,ob)=(observations(&ga),observations(&gb));
            if oa!=ob{for (k,(x,y)) in oa.as_array().unwrap().iter().zip(ob.as_array().unwrap()).enumerate(){if x!=y{eprintln!("DIVERGE obs field {k}: {}
  vs {}",&x.to_string().chars().take(600).collect::<String>(),&y.to_string().chars().take(600).collect::<String>());}}}
        }
        assert_eq!(ra.digest(&ga),rb.digest(&gb),"replica divergence at frame {number} (round {})",ga.round);
        assert_eq!(observations(&ga),observations(&gb),"combat divergence at frame {number}");
        for g in [&mut ga,&mut gb]{g.pops.clear();g.sfx.clear();g.tracers.clear();g.bursts.clear();g.cash_pops.clear();}
        if ga.game_over&&(ga.won||!ga.continue_enabled()){break;}
    }
    assert!(placed>=10&&accepted>=100&&ga.popped>0,"the match must exercise real play: placed {placed}, accepted {accepted}");
    assert!(frames<4||rejoined.is_some(),"the match must reach the rejoin");
}

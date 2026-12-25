//! The Tower Fusion example (`tools/mod_examples/fusion`) played on made-up towers: its button, its
//! two picks, its cooldown and its harder rounds, with the script and the fusions it ships.
use super::*;
use crate::fusion::test_data;
use crate::mod_runtime::{Definition, Runtime};
use rrbtd6_coop::{InputEvent, Spot};
use serde_json::{json, Value};

const SCRIPT: &str = include_str!("../../../tools/mod_examples/fusion/fusion.rhai");
const FUSIONS: &str = include_str!("../../../tools/mod_examples/fusion/fusions.json");
const ID: &str = "fusion:fusion";
const GRAVE: u8 = 90;
const ESCAPE: u8 = 64;
const A: [f32; 2] = [-34.0, -10.0];
const B: [f32; 2] = [15.0, 25.0];

pub(super) fn fusions() -> Value {
    serde_json::from_str(FUSIONS).unwrap()
}
/// The made-up data with the mod's fusions, plus the bloons its late rounds send.
fn data() -> crate::data::GameData {
    let mut d = test_data::json();
    let rules: crate::fusion::rules::Rules = serde_json::from_value(fusions()).expect("fusions.json");
    rules.check().expect("fusions.json");
    d["fusion"] = fusions();
    for name in ["Moab", "Bfb", "Zomg", "Bad"] {
        d["bloons"][name] = json!({"speed":25,"maxHealth":200,"radius":16.0,"leakDamage":1,"children":["Ceramic"],"sprite":null,"moab":true});
    }
    let mut d: crate::data::GameData = serde_json::from_value(d).unwrap();
    d.mode = String::new();
    d.mod_input = vec![serde_json::from_value(json!({"owner":"fusion","input":{"claim_keys":["Grave"],"mouse_move":true}})).unwrap()];
    d
}
/// A match with the mod on, before its first step.
fn fresh() -> Game {
    static DATA: std::sync::LazyLock<crate::data::GameData> = std::sync::LazyLock::new(data);
    let mut g = Game::new(DATA.clone());
    g.freeplay_seed = 5;
    g.mod_runtime = Runtime::new(vec![Definition {
        present: Default::default(), api: 2, id: ID.into(), source: SCRIPT.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 30,
    }]);
    g
}
fn game() -> Game {
    let mut g = fresh();
    g.step(); // (on_match_start comes with the first step)
    g
}
fn put(g: &mut Game, name: &str, pos: [f32; 2]) -> u64 {
    let d = g.tower_defs.iter().position(|(n, _)| n == name).unwrap();
    assert!(g.place_at(d, pos, false), "place {name}");
    g.towers.iter().rfind(|t| t.sub.is_none()).unwrap().id
}
fn run(g: &mut Game, steps: usize) {
    for _ in 0..steps {
        g.step();
        healthy(g);
    }
}
/// A script that errs is switched off, and then every press does nothing.
fn healthy(g: &Game) {
    assert!(g.mod_runtime.active(), "the script stopped: {}", g.mod_runtime.debug_state(ID));
}
fn key(g: &mut Game, code: u8) {
    g.mod_input(0, &[InputEvent::Key { code, action: 0, mods: 0 }], 0, None, &[]);
    healthy(g);
}
fn hover(g: &mut Game, at: [f32; 2]) {
    g.mod_input(0, &[InputEvent::Move { spot: Spot { at, screen: [400.0, 300.0], over_map: true }, delta: [0.0; 2] }], 0, None, &[]);
    healthy(g);
}
fn click(g: &mut Game, at: [f32; 2]) {
    let tag = g.mod_runtime.picks.first().expect("a pick is up").tag.clone();
    g.mod_map_pick(ID, &tag, at);
    healthy(g);
}
/// Every text a widget shows ("" when it is not up).
fn texts(g: &Game, id: &str) -> String {
    fn walk(v: &Value, out: &mut String) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| if k == "m_text" { out.push_str(v.as_str().unwrap()); out.push('|') } else { walk(v, out) }),
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = String::new();
    if let Some(w) = g.mod_runtime.widgets.iter().find(|w| w.widget.id == id) { walk(&w.widget.tree, &mut out); }
    out
}

#[test]
fn the_fusion_mod_fuses_what_is_picked() {
    let mut g = game();
    let (tack, ice) = (put(&mut g, "TackShooter", A), put(&mut g, "IceMonkey", B));
    assert_eq!(texts(&g, "fuse0"), "Fuse|");
    g.mod_event("fuse", Some(ID));
    healthy(&g);
    assert_eq!(texts(&g, "fuse0"), "Cancel|");
    click(&mut g, [120.0, 90.0]);
    assert!(texts(&g, "info0").contains("None of your towers there"));
    hover(&mut g, A);
    click(&mut g, A);
    hover(&mut g, B);
    let shown = texts(&g, "info0");
    assert!(shown.contains("absorbs") && shown.contains("It becomes: Frost Tacks"), "{shown}");
    click(&mut g, B);
    assert!(g.mod_runtime.picks.is_empty());
    assert_eq!(texts(&g, "info0"), "");
    run(&mut g, 60);
    assert_eq!(texts(&g, "fuse0"), "30|", "counting down");
    key(&mut g, GRAVE);
    assert!(g.mod_runtime.picks.is_empty(), "not while it counts down");
    run(&mut g, 90);
    assert!(g.towers.iter().all(|t| t.id != ice) && g.fusion_find(tack).is_some());
    assert!(texts(&g, "info0").contains("Frost Tacks"), "{}", texts(&g, "info0"));
    run(&mut g, 1800);
    assert_eq!((texts(&g, "fuse0").as_str(), texts(&g, "info0").as_str()), ("Fuse|", ""));
}

#[test]
fn the_fusion_mod_can_be_put_away_and_says_no() {
    let mut g = game();
    let farm = put(&mut g, "TackShooter", A);
    key(&mut g, GRAVE);
    click(&mut g, A);
    assert_eq!(g.mod_runtime.picks.len(), 1);
    click(&mut g, A);
    assert_eq!(g.mod_runtime.picks.len(), 1, "it can't absorb itself");
    assert_ne!(texts(&g, "info0"), "");
    key(&mut g, ESCAPE);
    assert!(g.mod_runtime.picks.is_empty());
    assert_eq!((texts(&g, "fuse0").as_str(), texts(&g, "info0").as_str()), ("Fuse|", ""));
    // Again, and the button puts it away; then the kept tower goes while picking.
    key(&mut g, GRAVE);
    key(&mut g, GRAVE);
    assert!(g.mod_runtime.picks.is_empty());
    put(&mut g, "IceMonkey", B);
    key(&mut g, GRAVE);
    click(&mut g, A);
    let i = g.fusion_find(farm).unwrap();
    g.sell(i);
    run(&mut g, 1);
    hover(&mut g, B);
    click(&mut g, B);
    run(&mut g, 60);
    assert_eq!(g.towers.len(), 1);
    assert_eq!(texts(&g, "fuse0"), if g.mod_runtime.picks.is_empty() { "Fuse|" } else { "Cancel|" });
}

#[test]
fn late_rounds_answer_the_fusions() {
    let count = |round: usize, fused: bool| {
        let mut g = game();
        put(&mut g, "TackShooter", A);
        put(&mut g, "IceMonkey", B);
        if fused {
            key(&mut g, GRAVE);
            click(&mut g, A);
            click(&mut g, B);
            run(&mut g, 120);
        }
        g.round = round;
        g.mod_event("on_round_start", None);
        healthy(&g);
        run(&mut g, 200);
        g.bloons.len() + g.popped as usize
    };
    for round in [35, 45, 55, 65, 75, 85, 95, 105, 140] {
        assert_eq!(count(round, false), 0, "round {round}: nothing without a fusion");
        assert!(count(round, true) > 0, "round {round}: something with one");
    }
    assert_eq!(count(20, true), 0, "not early");
}

/// Each hand-made fusion on every made-up tower it can be on: it applies, and nothing breaks.
#[test]
fn every_hand_made_fusion_works() {
    let known = test_data::names();
    let mut missing = std::collections::BTreeSet::new();
    let mut done = 0;
    for r in fusions()["recipes"].as_array().unwrap() {
        let absorb = r["absorb"].as_str().unwrap().to_string();
        let (path, tier) = (r["path"].as_u64().unwrap() as usize, r["tier"].as_u64().unwrap() as u8);
        let bases: Vec<String> = match r.get("base") { Some(b) => vec![b.as_str().unwrap().into()], None => ["DartMonkey", "TackShooter", "SniperMonkey", "BananaFarm"].map(String::from).into() };
        for base in bases {
            if !known.contains(&base) || !known.contains(&absorb) {
                missing.insert(if known.contains(&base) { absorb.clone() } else { base });
                continue;
            }
            let mut g = game();
            let a = put(&mut g, &base, A);
            let b = put(&mut g, &absorb, B);
            for _ in 0..tier {
                let i = g.fusion_find(b).unwrap();
                assert!(g.upgrade(i, path - 1), "{absorb} {path} {tier}");
            }
            if !g.fuse_towers(a, b, None) {
                continue; // (two heroes)
            }
            run(&mut g, 100);
            g.sandbox_spawn_on("Ceramic", false, false, false, 5, 0.1, None);
            run(&mut g, 120);
            let t = &g.towers[g.fusion_find(a).unwrap()];
            let name = t.fusion.as_ref().unwrap().name.clone();
            assert!(name.is_some(), "{base} + {absorb} {path}/{tier} has a name");
            done += 1;
        }
    }
    assert!(done > 100, "{done}");
    println!("fusions run: {done}; no made-up tower for {missing:?}");
}

/// Co-op: two peers given the same frames, the second player fusing two towers of their own, agree
/// all the way; each player has a button and a wait of their own, and may not fuse the other's.
#[test]
fn two_peers_agree_on_a_fusion() {
    use crate::coop_game::Replica;
    use rrbtd6_coop::{Action, Frame, Input};
    let mut peers: Vec<(Game, Replica)> = (0..2)
        .map(|_| {
            let (mut g, mut r) = (fresh(), Replica::new(vec![0, 1]).unwrap());
            r.prepare(&mut g).unwrap();
            (g, r)
        })
        .collect();
    let (mut number, mut sequence) = (0, [0u64; 2]);
    let mut play = |peers: &mut Vec<(Game, Replica)>, slot: usize, action: Option<Action>| {
        number += 1;
        let actions = action.into_iter().map(|action| { sequence[slot] += 1; Input { slot: slot as u8, sequence: sequence[slot], action } }).collect();
        let f = Frame { number, actions };
        let done: Vec<_> = peers.iter_mut().map(|(g, r)| { let out = r.apply(g, &f).unwrap(); healthy(g); (format!("{out:?}"), r.digest(g)) }).collect();
        assert!(done[0] == done[1], "peers disagree at frame {number}");
    };
    let at = |a: [f32; 2]| vec![InputEvent::Move { spot: Spot { at: a, screen: [400.0, 300.0], over_map: true }, delta: [0.0; 2] }];
    let input = |events| Action::ModInput { events, dropped: 0, look: None, messages: vec![] };
    play(&mut peers, 0, None);
    for (kind, pos) in [("TackShooter", A), ("IceMonkey", B)] {
        play(&mut peers, 1, Some(Action::Place { kind: kind.into(), at: pos }));
    }
    play(&mut peers, 0, Some(Action::Place { kind: "DartMonkey".into(), at: [-55.0, 20.0] }));
    let g = &peers[0].0;
    assert_eq!(g.towers.len(), 3);
    assert_eq!((texts(g, "fuse0"), texts(g, "fuse1")), ("Fuse|".into(), "Fuse|".into()));
    // Player 0 may not absorb player 1's tower.
    let press = || Action::ModEvent { owner: ID.into(), event: "fuse".into() };
    let pick = |tag: &str, at| Action::ModPick { owner: ID.into(), tag: tag.into(), at };
    play(&mut peers, 0, Some(press()));
    play(&mut peers, 0, Some(pick("keep", [-55.0, 20.0])));
    play(&mut peers, 0, Some(pick("absorb", B)));
    for _ in 0..40 { play(&mut peers, 0, None); }
    assert!(peers[0].0.towers.iter().all(|t| t.fusion.is_none()) && peers[0].0.fusion.merging.is_empty());
    // Player 1 fuses their own.
    play(&mut peers, 1, Some(press()));
    play(&mut peers, 1, Some(input(at(A))));
    play(&mut peers, 1, Some(pick("keep", A)));
    play(&mut peers, 1, Some(input(at(B))));
    play(&mut peers, 1, Some(pick("absorb", B)));
    for _ in 0..140 { play(&mut peers, 0, None); }
    let g = &peers[1].0;
    assert_eq!(g.towers.len(), 2);
    assert_eq!(g.towers.iter().filter(|t| t.fusion.is_some()).count(), 1);
    // (A frame is several steps, so some of the 30 seconds are gone.)
    assert!(texts(g, "fuse1").trim_end_matches('|').parse::<u32>().is_ok_and(|s| s > 0 && s < 30), "their wait: {}", texts(g, "fuse1"));
    assert_eq!(texts(g, "fuse0"), "Cancel|", "player 0 is still picking");
}

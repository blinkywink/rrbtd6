//! The army-war example mod (tools/mod_examples/army-war) on made-up data: it loads, every squad stands,
//! upgrades and sells, and the balance run measures how far simple strategies get with it.
use super::army_tests::{add_hero, data, def, game_of, tower};
use super::*;
use serde_json::{Value, json};

/// The example's squads and how many stand in each by its Bigger path.
const SQUADS: [(&str, [usize; 6]); 6] = [
    ("army-war-infantry", [20, 25, 35, 54, 77, 100]), ("army-war-artillery", [12, 15, 21, 33, 48, 63]), ("army-war-air-force", [7, 9, 12, 19, 27, 35]),
    ("army-war-navy", [12, 15, 21, 34, 48, 62]), ("army-war-mages", [16, 20, 28, 44, 62, 81]), ("army-war-base-camp", [10, 13, 17, 25, 34, 45]),
];
/// Made-up data with every tower the example mod's squads are made of.
fn made_up() -> Value {
    let mut d = data();
    for (id, cost, kind, set) in [("MonkeyAce", 800, "wide", 2), ("HeliPilot", 1500, "straight", 2), ("MonkeySub", 325, "straight", 2), ("MonkeyBuccaneer", 500, "wide", 2),
        ("WizardMonkey", 375, "wide", 4), ("Druid", 400, "straight", 4), ("IceMonkey", 500, "splash", 1), ("MonkeyVillage", 1200, "", 8), ("Alchemist", 550, "splash", 4), ("BananaFarm", 1250, "", 8)] {
        tower(&mut d, id, cost, kind, set);
    }
    for id in ["MonkeySub", "MonkeyBuccaneer"] { d["towers"][id]["areas"] = json!([1]); }
    for (_, t) in d["tower_tiers"]["MonkeyVillage"]["tiers"].as_object_mut().unwrap() {
        t["range"] = json!(40);
        t["supports"] = json!([{"id": "Drums", "kind": "rate", "mult": 0.85, "add": 0.0, "global": false, "self": false, "stacks": 1}]);
    }
    d["map"]["areas"] = json!([{"type": 1, "id": 1, "points": [[-150, 78], [-20, 78], [-20, 114], [-150, 114]]}]);
    d["shop"] = d["towers"].as_object().unwrap().iter().map(|(k, v)| json!({"id": k, "cost": v["cost"], "set": 1, "hero": false, "icon": null})).collect();
    add_hero(&mut d);
    d
}
/// That with the example mod (tools/mod_examples/army-war) on.
fn army_war() -> Value {
    serde_json::from_str(&with_army_war(&made_up().to_string(), "")).unwrap()
}
/// Game data with the example mod on, some of its settings changed ("squad_price=150,map_size=3").
fn with_army_war(game: &str, settings: &str) -> String {
    let m = crate::modding::Manifest::parse(include_bytes!("../../../tools/mod_examples/army-war/mod.json")).unwrap();
    let mut values = m.default_values();
    for (name, v) in settings.split(',').filter_map(|s| s.split_once('=')) { values.insert(name.trim().into(), v.trim().parse().unwrap()); }
    crate::modding::content::compile(game, &[&m.with_settings(&values).unwrap()]).unwrap()
}

/// The example mod, as its folder has it, on made-up data that has every tower it names: it loads,
/// each squad stands and upgrades to the top of each path, and it plays rounds.
#[test]
fn the_army_war_example_plays() {
    let mut g = game_of(army_war());
    assert_eq!(world::scale(), 4.0);
    assert_eq!(g.shop.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [&["Quincy"], &SQUADS.map(|s| s.0)[..]].concat());
    g.cash = 1e9;
    // (The hero, at a tenth of its price: two hundred per cent, shared by twenty.)
    let hero = def(&g, "Quincy");
    assert_eq!(g.tower_defs[hero].1.cost as f64, 55.0);
    assert!(g.place(hero, [560.0, 420.0]));
    let hero = g.towers[0].id;
    g.step();
    assert!(g.upgrade(0, 0));
    g.sell(g.towers.iter().position(|t| t.id == hero).unwrap());
    g.step();
    let mut names = Vec::new();
    for (k, (id, crowd)) in SQUADS.iter().enumerate() {
        let i = def(&g, id);
        for path in 0..3 {
            // (Boats and subs only stand on the made-up map's lake.)
            let at = if *id == "army-war-navy" { [-480.0 + 120.0 * path as f32, 380.0] } else { [-450.0 + 150.0 * k as f32, 220.0 - 120.0 * path as f32] };
            let at = (0..200).map(|n| [at[0] + (n % 20) as f32 * 6.0, at[1] - (n / 20) as f32 * 6.0]).find(|&p| g.can_place(i, p)).unwrap_or_else(|| panic!("no room for {id}"));
            assert!(g.place(i, at), "{id}");
            if *id == "army-war-navy" { assert!(!g.can_place(i, [-590.0, 380.0]), "half of it would stand ashore"); }
            let id = g.towers.iter().rev().find(|t| t.sub.is_none()).unwrap().id;
            g.step();
            let count = |g: &Game| g.squad_members(id).count();
            assert_eq!(count(&g), crowd[0], "{}", names.len());
            for tier in 1..=5 {
                let t = g.towers.iter().position(|t| t.id == id).unwrap();
                let (name, cost) = g.next_upgrade(t, path).expect("an upgrade");
                assert!(cost > 0.0, "{name} costs {cost}");
                assert!(g.upgrade(t, path), "{name}");
                names.push(name);
                g.step();
                if path == 0 { assert_eq!(count(&g), crowd[tier]); } else { assert!(count(&g) >= crowd[0]); }
            }
            let t = g.towers.iter().position(|t| t.id == id).unwrap();
            g.sell(t);
            g.step();
            assert!(g.towers.is_empty());
        }
    }
    assert_eq!(names.len(), 90);
}

/// How far a simple player gets: buys `towers` in turn at good spots by the track, then two upgrades a
/// tower in `paths` order, whenever the next thing is affordable. Rounds are sent back to back.
/// Returns the round it fell in (or `last`), and the slowest step in milliseconds.
fn play(d: Value, towers: &[&str], paths: [usize; 3], last: usize) -> (usize, f64, usize, f64) {
    let mut g = game_of(d);
    let defs: Vec<usize> = towers.iter().map(|t| def(&g, t)).collect();
    // Where the most track is in reach: the squares of a grid, best first.
    let spots = |g: &Game, def: usize| {
        let reach = g.tower_defs[def].1.range.min(120.0 * world::scale());
        let track: Vec<[f32; 2]> = { let t = &g.tracks[g.tracks.len() / 2]; (0..(t.length() / 8.0) as usize).map(|k| t.pos(k as f32 * 8.0)).collect() };
        let mut v: Vec<(usize, [f32; 2])> = Vec::new();
        for i in 0..64 {
            for j in 0..48 {
                let p = [(i as f32 / 63.0 - 0.5) * 1.9 * world::x(), (j as f32 / 47.0 - 0.5) * 1.9 * world::z()];
                let near = track.iter().filter(|q| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) < reach * reach).count();
                if near > 0 { v.push((near, p)); }
            }
        }
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1[0].total_cmp(&b.1[0])).then(a.1[1].total_cmp(&b.1[1])));
        v
    };
    let spots: Vec<Vec<(usize, [f32; 2])>> = defs.iter().map(|&d| spots(&g, d)).collect();
    let (mut bought, mut upgrades, mut slowest) = (0usize, 0usize, 0.0f64);
    let mut steps = 0u64;
    while (g.round as usize) < last && !g.game_over {
        if !g.round_active { g.start_round(); }
        if steps % 30 == 0 {
            // (Up to three purchases at a time.)
            for _ in 0..3 {
                let mine: Vec<usize> = (0..g.towers.len()).filter(|&t| g.towers[t].sub.is_none()).collect();
                let next = (upgrades < bought * 2).then(|| {
                    let mut c: Vec<(u32, usize, usize)> = mine.iter().filter_map(|&t| paths.iter().find(|&&p| g.next_upgrade(t, p).is_some())
                        .map(|&p| (g.towers[t].tiers.iter().map(|&x| x as u32).sum(), t, p))).collect();
                    c.sort();
                    c.first().copied()
                }).flatten();
                if let Some((_, t, p)) = next {
                    if !g.upgrade(t, p) { break; }
                    upgrades += 1;
                } else {
                    let k = bought % defs.len();
                    if g.cash < g.tower_defs[defs[k]].1.cost as f64 { break; }
                    let Some(&(_, at)) = spots[k].iter().find(|s| g.can_place(defs[k], s.1)) else { upgrades = 0; break };
                    if !g.place(defs[k], at) { break; }
                    bought += 1;
                }
            }
        }
        let t = std::time::Instant::now();
        g.step();
        slowest = slowest.max(t.elapsed().as_secs_f64() * 1000.0);
        g.sfx.clear();
        g.place_fx.clear();
        g.removed.clear();
        steps += 1;
        if steps > 1_500_000 { break; }
    }
    (g.round as usize, g.lives / if world::scale() > 1.0 { 20.0 } else { 1.0 }, g.towers.len(), slowest)
}

/// The balance run: what simple strategies reach in the normal game and in the army war, on the same
/// data. With the game's data on this computer it plays the real towers and rounds, else made-up
/// ones, which only show whether the mode as a whole is easier or harder than the game it is made from.
#[test]
#[ignore = "minutes long; cargo test --profile game army_balance -- --ignored --nocapture"]
fn army_balance() {
    let real = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).ok();
    let rounds = std::env::var("ARMY_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    // (The mod's settings for the run: ARMY_SET="squad_price=150,map_size=3".)
    let settings = std::env::var("ARMY_SET").unwrap_or_default();
    let only = std::env::var("ARMY_ONLY").unwrap_or_default();
    let plain = real.clone().unwrap_or_else(|| made_up().to_string());
    let army = with_army_war(&plain, &settings);
    eprintln!("BALANCE on {} data, {rounds} rounds {settings}", if real.is_some() { "the game's" } else { "made-up" });
    let plans: [(&str, &[&str], &[&str], [usize; 3]); 6] = [
        ("infantry, stronger first", &["DartMonkey", "BoomerangMonkey"], &["army-war-infantry"], [1, 0, 2]),
        ("infantry, bigger first", &["DartMonkey", "BoomerangMonkey"], &["army-war-infantry"], [0, 1, 2]),
        ("artillery, stronger first", &["BombShooter", "MortarMonkey"], &["army-war-artillery"], [1, 0, 2]),
        ("mages, stronger first", &["WizardMonkey", "Druid", "IceMonkey"], &["army-war-mages"], [1, 0, 2]),
        ("infantry and artillery", &["DartMonkey", "BombShooter", "BoomerangMonkey"], &["army-war-infantry", "army-war-artillery"], [1, 0, 2]),
        ("a bit of everything", &["DartMonkey", "BombShooter", "WizardMonkey", "MonkeyVillage", "MonkeyAce"],
            &["army-war-infantry", "army-war-artillery", "army-war-mages", "army-war-base-camp", "army-war-air-force"], [1, 2, 0]),
    ];
    std::thread::scope(|s| {
        for (name, one, many, paths) in plans.iter().filter(|p| p.0.contains(&only)) {
            let (plain, army) = (&plain, &army);
            s.spawn(move || {
                let normal = [2, 0, 1];
                let a = if std::env::var("ARMY_NORMAL").is_ok_and(|v| v == "0") { (0, 0.0, 0, 0.0) } else { play(serde_json::from_str(plain).unwrap(), one, normal, rounds) };
                let b = play(serde_json::from_str(army).unwrap(), many, *paths, rounds);
                eprintln!("BALANCE {name}: normal game round {} ({:.0} lives, {} towers); army war round {} ({:.0} lives' worth, {} monkeys, slowest step {:.1} ms)", a.0, a.1, a.2, b.0, b.1, b.2, b.3);
            });
        }
    });
}

//! The Monkey Squad example (`tools/mod_examples/monkey-squad`, built first), played by a simple bot
//! on made-up data: every tower the mod knows shoots darts, stronger with its tiers, and the bloons
//! have made-up health. So this says that the mode runs from start to finish, not how it's balanced.
use super::*;
use crate::modding::{Manifest, content};
use rrbtd6_coop::InputEvent;
use serde_json::{Value, json};

fn folder() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/mod_examples/monkey-squad/out") }

/// `power`: times how hard every tower hits (under 1: how often).
fn stand_in(power: f32) -> Value {
    let mut tiers = serde_json::Map::new();
    let mut upgrades = Vec::new();
    for a in 0..=5u32 { for b in 0..=5u32 { for c in 0..=5u32 {
        let t = [a, b, c];
        if t.iter().filter(|x| **x > 0).count() > 2 || t.iter().filter(|x| **x > 2).count() > 1 { continue; }
        // (About how much a real tower grows, whichever path: a tier 3 some 12 of its base, a tier 5 some 400.)
        let (m, other) = (a.max(b).max(c) as usize, a + b + c - a.max(b).max(c));
        let damage = ([1, 1, 1, 2, 4, 10][m] as f32 * power).round().max(1.0) as u32;
        let pierce = [2, 3, 5, 8, 14, 30][m] + other;
        let rate = 0.95 / [1.0, 1.15, 1.3, 1.6, 2.2, 3.0][m] / power.min(1.0);
        let p = json!({"pierce": pierce, "radius": 3, "damage": damage, "immune": 0, "speed": 400, "lifespan": 0.6});
        let range = 34 + 4 * m;
        tiers.insert(format!("{a}{b}{c}"), json!({"range": range, "attacks": [{"range": range, "camo": true,
            "weapons": [{"rate": rate, "emission": {"kind": "Single"}, "projectile": p, "crit": null}]}]}));
    } } }
    for path in 0..3 { for tier in 0..5 { upgrades.push(json!({"name": format!("Up {path} {tier}"), "cost": 150 * (tier + 1) * (tier + 1), "path": path, "tier": tier})); } }
    let family = json!({"tiers": tiers, "upgrades": upgrades});
    // (A Mortar shoots where it's told to.)
    let mut told = family.clone();
    for t in told["tiers"].as_object_mut().unwrap().values_mut() { t["attacks"][0]["targets"] = json!(["Point"]); }
    let names = ["DartMonkey", "BoomerangMonkey", "BombShooter", "TackShooter", "IceMonkey", "GlueGunner", "Desperado", "SniperMonkey", "MonkeySub", "MonkeyBuccaneer",
        "MonkeyAce", "HeliPilot", "MortarMonkey", "DartlingGunner", "Skywarden", "WizardMonkey", "SuperMonkey", "NinjaMonkey", "Alchemist", "Druid", "Mermonkey", "BananaFarm",
        "SpikeFactory", "MonkeyVillage", "EngineerMonkey", "BeastHandler"];
    let each = |v: Value| names.iter().map(|n| (n.to_string(), v.clone())).collect::<serde_json::Map<_, _>>();
    let mut families = each(family);
    families["MortarMonkey"] = told;
    let mut bloons = serde_json::Map::new();
    let list: [(&str, f32, i32, f32, &[&str]); 17] = [("Red", 25.0, 1, 1.0, &[]), ("Blue", 35.0, 1, 2.0, &["Red"]), ("Green", 45.0, 1, 3.0, &["Blue"]), ("Yellow", 80.0, 1, 4.0, &["Green"]),
        ("Pink", 87.0, 1, 5.0, &["Yellow"]), ("Black", 45.0, 1, 11.0, &["Pink", "Pink"]), ("White", 50.0, 1, 11.0, &["Pink", "Pink"]), ("Purple", 75.0, 1, 11.0, &["Pink", "Pink"]),
        ("Lead", 25.0, 1, 23.0, &["Black", "Black"]), ("Zebra", 45.0, 1, 23.0, &["Black", "White"]), ("Rainbow", 55.0, 1, 47.0, &["Zebra", "Zebra"]), ("Ceramic", 62.0, 10, 104.0, &["Rainbow", "Rainbow"]),
        ("Moab", 25.0, 200, 616.0, &["Ceramic", "Ceramic", "Ceramic", "Ceramic"]), ("Bfb", 6.0, 700, 3164.0, &["Moab", "Moab", "Moab", "Moab"]), ("Zomg", 4.5, 4000, 16656.0, &["Bfb", "Bfb"]),
        ("Ddt", 66.0, 400, 816.0, &["Ceramic", "Ceramic"]), ("Bad", 4.5, 20000, 55760.0, &["Zomg", "Zomg"])];
    for (name, speed, hp, leak, children) in list {
        let moab = matches!(name, "Moab" | "Bfb" | "Zomg" | "Ddt" | "Bad");
        let def = json!({"speed": speed, "maxHealth": hp, "radius": if moab { 18.0 } else { 6.0 }, "leakDamage": leak, "children": children, "isMoab": moab, "tags": if moab { json!(["Moabs", name]) } else { json!([name]) }});
        for v in ["", "Camo", "Regrow", "Fortified"] { bloons.insert(format!("{name}{v}"), def.clone()); }
    }
    let mode = json!({"round_set": null, "cash": 650, "lives": 150, "sell": 0.7, "cost_mult": 1.0, "speed_mult": 1.0, "speed_add": 0.0, "start_round": 1, "end_round": 60, "bonus": null});
    let round = json!([{"bloon": "Red", "count": 1, "start": 0, "duration": 0}]);
    json!({"start": {"cash": 650, "lives": 150}, "bloon_mutator_data": {}, "bloons": bloons,
        "towers": each(json!({"cost": 200, "range": 40, "radius": 6, "icon": ""})), "tower_tiers": families,
        "shop": names.map(|n| json!({"id": n, "cost": 200, "set": 1, "hero": false, "icon": null})), "heroes": [],
        "rounds": vec![round; 60], "modes": {"Medium": mode}, "mode": "", "map": {"areas": [], "path": [[-158, 0], [158, 0]]}})
}

/// A match of the mode as the game would start it.
fn squad(power: f32) -> Game {
    let bytes = std::fs::read(folder().join("mod.json")).expect("build tools/mod_examples/monkey-squad first (tools/mod_examples/build_all monkey-squad)");
    let m = Manifest::parse(&bytes).unwrap();
    let mut game: Value = serde_json::from_str(&content::compile(&stand_in(power).to_string(), &[&m]).unwrap()).unwrap();
    game["mode"] = "monkey-squad-Squad".into();
    let map = m.content.iter().find_map(|e| match e { content::Edit::Map { id, definition } => { definition.validate().unwrap(); assert_eq!(id, "monkey-squad-island"); Some(definition.data.clone()) } _ => None });
    game["map"] = map.unwrap();
    let mut data: crate::data::GameData = serde_json::from_value(game).unwrap();
    for s in &mut data.mod_scripts { s.bytes = std::sync::Arc::new(std::fs::read(folder().join("assets/scripts/squad.wasm")).unwrap()); }
    let mut g = Game::new(data);
    g.freeplay_seed = 3;
    g
}
fn key(g: &mut Game, name: &str, down: bool) {
    let action = if down { crate::mod_input::DOWN } else { crate::mod_input::UP };
    g.mod_input(0, &[InputEvent::Key { code: crate::mod_input::key_code(name).unwrap(), action, mods: 0 }], 0, None, &[]);
}
fn widget(g: &Game, id: &str) -> Option<Value> { g.mod_runtime.widgets.iter().find(|w| w.widget.id == id).map(|w| w.widget.tree.clone()) }
fn texts(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => { if let Some(t) = m.get("m_text").and_then(Value::as_str) { out.push(t.into()); } m.values().for_each(|c| texts(c, out)); }
        Value::Array(a) => a.iter().for_each(|c| texts(c, out)),
        _ => {}
    }
}
fn stopped(g: &Game) -> bool { !g.mod_runtime.active() }

/// The bot: runs from the thick of it, along the island, and takes the card it's told to.
struct Bot { held: [bool; 4], cards: usize, walks: bool, takes: fn(usize, &[String]) -> usize }
impl Bot {
    fn new(takes: fn(usize, &[String]) -> usize) -> Self { Bot { held: [false; 4], cards: 0, walks: true, takes } }
    fn turn(&mut self, g: &mut Game) {
        if let Some(w) = widget(g, "cards") {
            let mut words = Vec::new();
            texts(&w, &mut words);
            let i = (self.takes)(self.cards, &words);
            self.cards += 1;
            key(g, ["1", "2", "3"][i], true);
            key(g, ["1", "2", "3"][i], false);
            assert!(widget(g, "cards").is_none(), "taken");
            return;
        }
        if !self.walks || g.sim_elapsed % 12 != 0 || g.towers.is_empty() { return; }
        let c = g.towers[0].pos;
        let mut v = [-c[0] * 0.001, -c[1] * 0.002];
        let mut near = ([0.0; 2], f32::MAX);
        for b in &g.bloons {
            let d = [c[0] - b.pos[0], c[1] - b.pos[1]];
            let l = d[0].hypot(d[1]).max(1.0);
            let room = if g.defs[b.kind].is_moab { 84.0 } else { 50.0 };
            if l < room { for k in 0..2 { v[k] += d[k] / l * (room - l) / room * 2.0; } }
            if l < near.1 { near = (d, l); }
        }
        // (Nothing in reach: it goes and gets them.)
        if near.1 > 58.0 && near.1 < 1e6 { for k in 0..2 { v[k] -= near.0[k] / near.1; } }
        let want = [v[1] > 0.25, v[0] < -0.25, v[1] < -0.25, v[0] > 0.25];
        for (i, k) in ["W", "A", "S", "D"].into_iter().enumerate() {
            if want[i] != self.held[i] { self.held[i] = want[i]; key(g, k, want[i]); }
        }
    }
}
/// Steps until it's over, `most` have gone or `each` says so.
fn play(g: &mut Game, bot: &mut Bot, most: u32, mut each: impl FnMut(&Game) -> bool) {
    for _ in 0..most {
        bot.turn(g);
        g.step();
        assert!(!stopped(g), "the script was stopped");
        if each(g) || g.won || g.game_over { return; }
    }
}
fn start(g: &mut Game, pick: &str) {
    g.step();
    assert!(widget(g, "choose").is_some() && g.swarm_frozen(), "the match waits for the first tower");
    for _ in 0..30 { g.step(); }
    assert_eq!(g.towers.len(), 0);
    g.mod_event(pick, Some("monkey-squad:squad"));
    assert!(widget(g, "choose").is_none() && !g.swarm_frozen());
    assert_eq!(g.towers.len(), 1);
}

#[test]
fn the_first_minutes() {
    let mut g = squad(1.0);
    start(&mut g, "pick_0");
    assert_eq!(g.tower_defs[g.towers[0].def].0, "DartMonkey");
    let mut bot = Bot::new(|n, _| n % 3);
    let (mut hops, mut farthest) = (0, 0.0f32);
    play(&mut g, &mut bot, 90 * 60, |g| {
        if mod_visual_hop(g) > 3.0 { hops += 1; }
        let p = g.towers[0].pos;
        farthest = farthest.max(p[0].hypot(p[1]));
        false
    });
    assert!(hops > 100, "it hops: {hops}");
    assert!(bot.cards >= 3, "{} level ups in a minute and a half", bot.cards);
    assert!(farthest > 30.0 && !g.game_over, "farthest {farthest}, lives {}", g.lives);
    let mut words = Vec::new();
    texts(&widget(&g, "top").unwrap(), &mut words);
    assert!(words.iter().any(|w| w.starts_with("Level ")) && words.iter().any(|w| w.contains("Wave ")), "{words:?}");
}
/// What the three cards are, by the line at their top.
fn kickers(words: &[String]) -> Vec<&String> { words.iter().filter(|w| ["NEW TEAMMATE", "TIER", "PARAGON", "TAKE", "BANANA"].iter().any(|k| w.starts_with(k))).collect() }
/// A tier 3 or better if there is one, else a new face, else the best tier.
fn sensible(_: usize, words: &[String]) -> usize {
    let worth = |w: &str| match w.strip_prefix("TIER ").and_then(|t| t[..1].parse::<i32>().ok()) { Some(t) if t >= 3 => 10 + t, Some(t) => t, None if w.starts_with("PARAGON") => 99, None if w.starts_with("NEW") => 5, None => 0 };
    let k = kickers(words);
    (0..k.len()).max_by_key(|i| (worth(k[*i]), -(*i as i32))).unwrap_or(0)
}
fn mod_visual_hop(g: &Game) -> f32 { crate::mod_visual::hop(g, g.towers[0].id).0 }

/// New faces whenever there are any: the squad fills up and keeps together.
#[test]
fn a_whole_squad_follows() {
    let mut g = squad(2.0);
    start(&mut g, "pick_6");
    let mut bot = Bot::new(|_, words| kickers(words).iter().position(|w| w.starts_with("NEW")).unwrap_or(0));
    let mut full = 0;
    // (Ten seconds more once all six are there.)
    play(&mut g, &mut bot, 240 * 60, |g| { full += (g.towers.len() == 6) as u32; full > 600 });
    assert_eq!(g.towers.len(), 6, "after {} level ups", bot.cards);
    let lead = g.towers[0].pos;
    for t in &g.towers[1..] { let d = (t.pos[0] - lead[0]).hypot(t.pos[1] - lead[1]); assert!(d < 60.0, "{d} behind"); }
    let kinds: std::collections::HashSet<usize> = g.towers.iter().map(|t| t.def).collect();
    assert!(kinds.len() >= 5, "different ones");
    assert_eq!(g.coop_wallets.is_none(), true);
}

/// A Mortar has no aim of its own: it gets the bloons' whereabouts.
#[test]
fn a_mortar_is_aimed() {
    let mut g = squad(1.0);
    start(&mut g, "pick_12");
    assert_eq!(g.tower_defs[g.towers[0].def].0, "MortarMonkey");
    let (mut on, mut looks) = (0, 0);
    play(&mut g, &mut Bot::new(|_, _| 0), 30 * 60, |g| {
        if g.sim_elapsed > 600 && g.sim_elapsed % 30 == 0 {
            let at = g.towers[0].point.expect("a point");
            looks += 1;
            on += g.bloons.iter().any(|b| (b.pos[0] - at[0]).hypot(b.pos[1] - at[1]) < 20.0) as u32;
        }
        false
    });
    // (Between two looks the one it was on may have popped.)
    assert!(on * 2 > looks, "on a bloon {on} of {looks} times");
}

/// The last round: the boss comes with its bar, falls apart, and it's the game's own Victory.
#[test]
fn the_boss_and_victory() {
    let mut g = squad(20.0);
    start(&mut g, "pick_16");
    // (The lives of a whole crowd: this is about the end, not about getting there.)
    (g.round, g.lives) = (17, 9999.0);
    let mut bot = Bot::new(sensible);
    let (mut boss, mut bars) = (0, Vec::new());
    play(&mut g, &mut bot, 10 * 3600, |g| {
        if let Some(w) = widget(g, "boss") {
            boss += 1;
            bars.push(w["children"][0]["children"][0]["rect"]["size"][0].as_f64().unwrap());
        }
        false
    });
    assert!(bars[0] > 1800.0 && bars[bars.len() - 1] < bars[0] - 100.0, "the bar goes from full to {:?}", bars.last());
    assert!(g.won && boss > 60, "won {}, over {}, round {}, boss there for {boss} steps", g.won, g.game_over, g.round + 1);
}

/// All eighteen waves (minutes long: by hand, to see how it's balanced. SQUAD_POWER=1, 3 and so on;
/// SQUAD_FIRST=0 starts with another tower; SQUAD_PLAYER=careless takes any card, SQUAD_PLAYER=still doesn't walk either).
#[test]
#[ignore = "plays a whole match: run it by name"]
fn a_strong_squad_beats_the_boss() {
    let mut g = squad(std::env::var("SQUAD_POWER").ok().and_then(|p| p.parse().ok()).unwrap_or(3.0));
    start(&mut g, &format!("pick_{}", std::env::var("SQUAD_FIRST").unwrap_or("16".into())));
    let player = std::env::var("SQUAD_PLAYER").unwrap_or_default();
    let mut bot = Bot::new(if player.is_empty() { sensible } else { |n, _| n % 3 });
    bot.walks = player != "still";
    let (mut boss, mut most, mut log) = (false, 0, String::new());
    play(&mut g, &mut bot, 20 * 3600, |g| {
        boss |= widget(g, "boss").is_some();
        most = most.max(g.bloons.len());
        if g.sim_elapsed % 3600 == 0 { log += &format!("\n{} min: round {}, {} lives, {} towers, {} bloons, {} popped, ${}", g.sim_elapsed / 3600, g.round + 1, g.lives, g.towers.len(), g.bloons.len(), g.popped, g.cash); }
        false
    });
    eprintln!("{} level ups, at most {most} bloons, {} s{log}", bot.cards, g.sim_elapsed / 60);
    assert!(g.won && boss, "won {}, boss seen {boss}, over {}{log}", g.won, g.game_over);
}

/// Weak towers: the bloons get through, and it's the game's own Defeat.
#[test]
fn a_weak_squad_loses() {
    let mut g = squad(0.1);
    start(&mut g, "pick_0");
    g.lives = 25.0;
    play(&mut g, &mut Bot::new(|_, _| 0), 20 * 3600, |_| false);
    assert!(g.game_over && !g.won, "round {}, {} lives", g.round, g.lives);
}

/// Two players' copies stay the same step for step, whoever presses what.
#[test]
fn two_copies_agree() {
    let (mut a, mut b) = (squad(2.0), squad(2.0));
    for g in [&mut a, &mut b] { start(g, "pick_3"); }
    let (mut x, mut y) = (Bot::new(|n, _| (n + 1) % 3), Bot::new(|n, _| (n + 1) % 3));
    for i in 0..60 * 60 {
        x.turn(&mut a);
        a.step();
        y.turn(&mut b);
        b.step();
        if i % 100 == 0 { assert_eq!(a.coop_digest(), b.coop_digest(), "step {i}"); }
    }
}

/// With the mod on, a match on another map is the game's own: placing, upgrading and rounds as ever.
#[test]
fn other_maps_are_left_alone() {
    let mut g = squad(1.0);
    let mut plain: crate::data::GameData = serde_json::from_value(stand_in(1.0)).unwrap();
    plain.mode = String::new();
    let mut other = Game::new(plain);
    std::mem::swap(&mut g.mod_runtime, &mut other.mod_runtime);
    for _ in 0..5 { other.step(); }
    assert!(widget(&other, "choose").is_none() && other.mod_swarm.is_none());
    other.cash = 1000.0;
    assert!(other.place(0, [0.0, 40.0]) && other.upgrade(0, 0));
}

//! Squads (game/squads.rs), crowds (mod_squads.rs) and larger worlds (game/world.rs) on made-up data,
//! nothing of it from BTD6, with step timings.
use super::*;
use serde_json::{Value, json};

fn proj(pierce: f32, damage: i32, speed: f32, life: f32) -> Value {
    json!({"pierce": pierce, "radius": 3, "damage": damage, "immune": 0, "speed": speed, "lifespan": life})
}
/// A tier's one attack: `kind` picks the made-up tower's way of attacking.
fn tier(kind: &str, set: u32, t: [i32; 3]) -> Value {
    let [a, b, c] = t;
    let (power, fast, far) = (1 + a, 0.85f32.powi(b), 1.0 + 0.08 * c as f32);
    let targets = if kind == "mortar" { json!(["Point"]) } else { json!(["First", "Last", "Close", "Strong"]) };
    let one = |range: f32, rate: f32, p: Value| {
        json!({"range": range * far, "set": set, "attacks": [{"range": range * far, "camo": c >= 2, "targets": targets,
            "weapons": [{"rate": rate * fast, "emission": {"kind": "Single"}, "projectile": p, "crit": null}]}]})
    };
    match kind {
        "straight" => one(34.0, 0.95, proj(2.0 + 2.0 * a as f32, power, 400.0, 0.4)),
        "wide" => one(42.0, 1.2, proj(4.0 + 3.0 * a as f32, power, 250.0, 0.8)),
        "splash" | "mortar" => {
            let mut p = proj(1.0, 1, 300.0, 1.0);
            p["on_contact"] = json!([{"projectile": {"pierce": 14 + 6 * a, "radius": 12 + a, "damage": power, "immune": 0, "speed": 0, "lifespan": 0.05}, "emission": {"kind": "Single"}}]);
            one(if kind == "mortar" { 999.0 } else { 40.0 }, 1.5, p)
        }
        "strong" => one(50.0, 0.06, proj(1.0 + 2.0 * a as f32, 1 + 2 * a, 500.0, 0.4)),
        _ => json!({"range": 30, "set": set, "attacks": []}),
    }
}
/// A made-up tower with every state BTD6's 5-2-0 rule allows.
pub(super) fn tower(d: &mut Value, id: &str, cost: i64, kind: &str, set: u32) {
    let mut tiers = serde_json::Map::new();
    for n in 0..216 {
        let t = [n / 36, n / 6 % 6, n % 6];
        if t.iter().filter(|&&x| x > 0).count() > 2 || t.iter().filter(|&&x| x > 2).count() > 1 { continue; }
        tiers.insert(format!("{}{}{}", t[0], t[1], t[2]), tier(kind, set, t));
    }
    let ups: Vec<Value> = (0..15).map(|k| json!({"name": format!("{id} {k}"), "path": k / 5, "tier": k % 5, "cost": cost as f64 * [0.6, 1.0, 2.5, 9.0, 50.0][k % 5]})).collect();
    d["towers"][id] = json!({"cost": cost, "range": 34, "radius": 6, "icon": ""});
    d["tower_tiers"][id] = json!({"tiers": tiers, "upgrades": ups});
}
/// Made-up game data: towers named as the squads name them, eight bloon kinds, 40 rounds.
pub(super) fn data() -> Value {
    let mut d = json!({"start": {"cash": 650, "lives": 150}, "bloon_mutator_data": {}, "towers": {}, "tower_tiers": {}, "mode": "Medium",
        "modes": {"Medium": {"cash": 650, "lives": 150, "sell": 0.7, "cost_mult": 1.0, "speed_mult": 1.0, "speed_add": 0.0, "start_round": 1, "end_round": 40, "bonus": [100, 1]}},
        "map": {"areas": [], "path": [[-158, -20], [-90, -20], [-90, -80], [-20, -80], [-20, 70], [50, 70], [50, -40], [110, -40], [110, 60], [158, 60]]}});
    for (id, cost, kind, set) in [("DartMonkey", 200, "straight", 1), ("BoomerangMonkey", 300, "wide", 1), ("BombShooter", 400, "splash", 1), ("MortarMonkey", 700, "mortar", 2),
        ("SuperMonkey", 2500, "strong", 4)] {
        tower(&mut d, id, cost, kind, set);
    }
    let chain = [("Red", 25.0, 1), ("Blue", 35.0, 1), ("Green", 45.0, 1), ("Yellow", 80.0, 1), ("Pink", 87.0, 1), ("Black", 45.0, 1), ("Ceramic", 62.0, 10), ("Moab", 25.0, 200)];
    let leak = [1, 2, 3, 4, 5, 11, 104, 616];
    let mut bloons = serde_json::Map::new();
    for (i, (id, speed, hp)) in chain.iter().enumerate() {
        let kids: Vec<&str> = match i { 0 => vec![], 5 => vec!["Pink"; 2], 6 => vec!["Black"; 2], 7 => vec!["Ceramic"; 4], _ => vec![chain[i - 1].0] };
        bloons.insert((*id).into(), json!({"speed": speed, "maxHealth": hp, "radius": if i == 7 { 18 } else { 6 }, "leakDamage": leak[i], "layer_number": i + 1, "isMoab": i == 7, "children": kids, "sprite": null}));
    }
    d["bloons"] = Value::Object(bloons);
    let rounds: Vec<Value> = (0..40).map(|r: usize| {
        let top = (r / 5).min(6);
        let mut groups = vec![json!({"bloon": chain[top].0, "count": 10 + r % 5 * 6, "start": 0, "duration": 9})];
        if top > 0 { groups.push(json!({"bloon": chain[top - 1].0, "count": 12 + r % 5 * 5, "start": 3, "duration": 10})); }
        if r >= 30 { groups.push(json!({"bloon": "Moab", "count": (r - 28) / 2, "start": 5, "duration": 8})); }
        Value::Array(groups)
    }).collect();
    d["rounds"] = json!(rounds);
    d["shop"] = d["towers"].as_object().unwrap().iter().map(|(k, v)| json!({"id": k, "cost": v["cost"], "set": 1, "hero": false, "icon": null})).collect();
    d
}
pub(super) fn game_of(d: Value) -> Game {
    let mut g = Game::new(serde_json::from_value(d).unwrap());
    g.freeplay_seed = 7;
    g
}
/// `data` with one squad, "Army": `n` of `tower`.
fn with_army(n: usize, tower: &str) -> Value {
    let mut d = data();
    edit(&mut d, json!({"op": "squad", "id": "Army", "base": "DartMonkey", "radius": 20, "share": 20, "upgrades": [[], [], []],
        "roster": [{"tower": tower, "count": [n, n, n, n, n, n], "tiers": ["000", "000", "000", "000", "000", "000"]}]}));
    d
}
/// Applies one content edit as a mod's would be.
fn edit(d: &mut Value, op: Value) {
    let m = json!({"api_version": 2, "id": "t", "name": "T", "version": "1", "content": [op]});
    let m = crate::modding::Manifest::parse(&serde_json::to_vec(&m).unwrap()).unwrap();
    *d = serde_json::from_str(&crate::modding::content::compile(&d.to_string(), &[&m]).unwrap()).unwrap();
}

/// Milliseconds a step takes at several army and crowd sizes, on this machine.
#[test]
#[ignore = "timings; cargo test --profile game army_step_times -- --ignored --nocapture"]
fn army_step_times() {
    // (ARMY_SIZE="400,20": one size only.)
    let only = std::env::var("ARMY_SIZE").ok().and_then(|v| v.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())));
    for (monkeys, bloons) in [(20, 100), (100, 400), (200, 1000), (400, 2000), (800, 2000), (400, 4000), (1000, 4000), (400, 20)].into_iter().filter(|s| only.is_none_or(|o| o == *s)) {
        let mut g = game_of(with_army(20, "DartMonkey"));
        g.cash = 1e9;
        g.lives = 1e12;
        let army = g.tower_defs.iter().position(|d| d.0 == "Army").unwrap();
        for k in 0..monkeys / 20 {
            // (Only the count matters here: down without the overlap test.)
            assert!(g.place_at(army, [-120.0 + (k % 10) as f32 * 26.0, -60.0 + (k / 10) as f32 * 30.0], false));
            g.step();
            g.step();
        }
        let blue = g.by_name["Blue"];
        for _ in 0..60 { g.step(); }
        // Kept at `bloons` on the track, spread along it.
        let len = g.track.length();
        let (mut all, mut proj) = (Vec::new(), 0);
        for s in 0..if only.is_some() { 1200 } else { 240 } {
            while g.bloons.len() < bloons {
                let k = g.next_id;
                g.spawn_emitted(blue, 0);
                let b = g.bloons.last_mut().unwrap();
                b.dist = (k as f32 * 0.618_034 % 1.0) * len;
            }
            let t = std::time::Instant::now();
            g.step();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            if s >= 60 { all.push(ms); proj += g.projectiles.len(); }
        }
        // (Too slow: a step of a 60 a second game has 16.7 ms.)
        let (n, slow) = (all.len(), all.iter().filter(|&&ms| ms > 16.7).count());
        let average = all.iter().sum::<f64>() / n as f64;
        if only.is_some() { eprintln!("the slowest, by step: {:?}", { let mut v: Vec<(usize, u32)> = all.iter().map(|&ms| ms as u32).enumerate().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); v.truncate(24); v }); }
        all.sort_by(f64::total_cmp);
        eprintln!("STEP {monkeys} monkeys, {bloons} bloons, {} projectiles: {average:.2} ms average, 99% under {:.2}, {:.2} worst, {slow} of {n} too slow", proj / n, all[n * 99 / 100], all[n - 1]);
    }
}

pub(super) fn def(g: &Game, id: &str) -> usize {
    g.tower_defs.iter().position(|d| d.0 == id).unwrap()
}
fn members(g: &Game, t: usize) -> usize {
    g.squad_members(g.towers[t].id).count()
}
/// `data` with a squad like the example's: darts that grow by the first path, a leader on the third.
fn with_infantry() -> Value {
    let mut d = data();
    edit(&mut d, json!({"op": "squad", "id": "Infantry", "base": "DartMonkey", "radius": 24, "share": 20, "crosspath": [3, 1, 2],
        "upgrades": [["More", "Many"], ["Sharper", "Sharpest"], ["A leader"]],
        "roster": [
            {"tower": "SuperMonkey", "count": [0, 1, 1, 1, 1, 1], "count_by": 2, "tiers": ["000", "100", "200", "300", "300", "300"]},
            {"tower": "DartMonkey", "count": [16, 24, 40, 40, 40, 40], "tiers": ["000", "002", "022", "022", "022", "022"]},
        ]}));
    d
}

/// One purchase is the whole group: bought, upgraded, credited and sold as one tower.
#[test]
fn a_squad_is_one_purchase() {
    let mut g = game_of(with_infantry());
    g.cash = 1e6;
    let i = def(&g, "Infantry");
    // (16 darts of 200 shared by 20.)
    assert_eq!(g.tower_defs[i].1.cost, 160.0);
    assert!(g.place(i, [-120.0, -50.0]));
    let paid = 1e6 - g.cash;
    g.step();
    assert_eq!(members(&g, 0), 16);
    assert_eq!(g.towers[0].id, g.towers[1].sub.as_ref().unwrap().parent);
    assert_eq!(g.target_modes(0).len(), 4);
    // (Each costs what the change to the line-up costs, shared by 20: 8 more darts; 16 darts' two
    // upgrades, 60% and 100% of 200, on the last path; a super monkey at 0-0-0.)
    let price = |g: &Game, p| g.next_upgrade(0, p).unwrap().1;
    assert_eq!((price(&g, 0), price(&g, 1), price(&g, 2)), (80.0, 255.0, 125.0));
    for path in [1, 0, 2] { assert!(g.upgrade(0, path)); }
    g.step();
    assert_eq!(members(&g, 0), 25);
    let kinds = |g: &Game, id: &str, tiers: [u8; 3]| g.squad_members(g.towers[0].id).filter(|&m| g.tower_defs[g.towers[m].def].0 == id && g.towers[m].tiers == tiers).count();
    assert_eq!((kinds(&g, "DartMonkey", [0, 0, 2]), kinds(&g, "SuperMonkey", [1, 0, 0])), (24, 1));
    // No two stand on each other, and all inside the squad's ground.
    let spots: Vec<[f32; 2]> = g.squad_members(g.towers[0].id).map(|m| g.towers[m].pos).collect();
    for (k, a) in spots.iter().enumerate() {
        assert!((a[0] + 120.0).hypot(a[1] + 50.0) <= 24.0);
        assert!(spots[..k].iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > 4.0));
    }
    // Their pops are the squad's.
    g.start_round();
    for _ in 0..1200 { g.step(); }
    assert_eq!(g.towers[0].pops, 10);
    assert!(g.squad_members(g.towers[0].id).map(|m| g.towers[m].pops).sum::<u64>() <= 10);
    let before = g.cash;
    g.sell(0);
    g.step();
    assert!(g.towers.is_empty(), "{} left", g.towers.len());
    let spent = paid + 80.0 + 255.0 + 125.0;
    assert!((g.cash - before) > spent * 0.6 && (g.cash - before) < spent, "{} back of {spent}", g.cash - before);
}

/// A squad is told where to aim as one, and its members share the crowd out.
#[test]
fn a_squad_takes_one_order() {
    let mut g = game_of(with_infantry());
    g.cash = 1e6;
    let i = def(&g, "Infantry");
    assert!(g.place(i, [-120.0, -50.0]));
    g.step();
    g.set_target(0, TargetMode::Strong);
    g.step();
    let id = g.towers[0].id;
    let strong = g.squad_members(id).filter(|&m| g.towers[m].target == TargetMode::Strong).count();
    let first = g.squad_members(id).filter(|&m| g.towers[m].target == TargetMode::First).count();
    assert!(strong >= 8 && first >= 2, "{strong} strong, {first} first");
}

/// Mortars in a squad aim at the crowd by themselves, each at its own part of it, until the player
/// points the squad somewhere.
#[test]
fn a_squads_mortars_find_the_crowd() {
    let mut g = game_of(with_army(6, "MortarMonkey"));
    g.cash = 1e6;
    let i = def(&g, "Army");
    assert!(g.place(i, [-120.0, 40.0]));
    g.step();
    assert!(g.target_modes(0).contains(&TargetMode::Point));
    g.start_round();
    for _ in 0..500 { g.step(); }
    let points = |g: &Game| g.squad_members(g.towers[0].id).map(|m| g.towers[m].point.unwrap()).collect::<Vec<_>>();
    let near = points(&g).iter().filter(|p| g.bloons.iter().any(|b| (b.pos[0] - p[0]).hypot(b.pos[1] - p[1]) < 40.0)).count();
    assert!(near >= 4, "{near} of 6 aim near a bloon");
    g.set_target(0, TargetMode::Point);
    assert!(g.set_point(0, [50.0, 0.0]));
    for _ in 0..90 { g.step(); }
    assert!(points(&g).iter().all(|p| *p == [50.0, 0.0]), "{:?}", points(&g));
}

/// Twenty bloons for each one, worth together what the one was; lives and round bonuses in step.
#[test]
fn a_crowd_pays_what_one_bloon_did() {
    let run = |crowd: bool| {
        let mut d = data();
        if crowd { edit(&mut d, json!({"op": "crowd", "count": 20, "gap": 0.02})); }
        let mut g = game_of(d);
        g.cash = 0.0;
        let lives = g.lives;
        // Every bloon popped as it comes.
        let (mut seen, mut last) = (std::collections::HashSet::new(), 0);
        g.start_round();
        for _ in 0..3000 {
            g.step();
            seen.extend(g.bloons.iter().map(|b| b.id));
            let mut kids = Vec::new();
            while let Some(b) = (0..g.bloons.len()).find(|&b| g.bloons[b].hp > 0) { g.damage(b, 1000, &mut kids); }
            if !g.round_active { last += 1; if last > 5 { break; } }
        }
        assert!(!g.round_active);
        (g.cash, lives, seen.len())
    };
    let (one, many) = (run(false), run(true));
    assert_eq!(many.2, one.2 * 20);
    assert!((one.0 - many.0).abs() < 0.01 * one.0.max(1.0), "{} and {}", one.0, many.0);
    assert_eq!(many.1, one.1 * 20.0);
}

/// Two games given the same orders stay the same, in every tower, bloon and coin.
#[test]
fn an_army_war_plays_the_same_twice() {
    let run = || {
        let mut d = with_infantry();
        edit(&mut d, json!({"op": "crowd", "count": 6}));
        edit(&mut d, json!({"op": "world", "scale": 3.0, "lanes": 5, "gap": 14.0}));
        let mut g = game_of(d);
        g.cash = 1e5;
        let i = def(&g, "Infantry");
        for p in [[-330.0, -90.0], [-150.0, -190.0], [-60.0, 60.0]] {
            let at = (0..40).map(|k| [p[0] + (k % 8) as f32 * 12.0, p[1] + (k / 8) as f32 * 12.0]).find(|&q| g.can_place(i, q)).expect("room");
            assert!(g.place(i, at));
        }
        let mut sum = 0u64;
        for s in 0..1100 {
            if s % 500 == 10 { g.start_round(); }
            if s == 300 { let t = 0; assert!(g.upgrade(t, 0)); }
            if s == 500 { g.upgrade(0, 2); }
            g.step();
            for b in &g.bloons { sum = sum.wrapping_mul(31).wrapping_add(b.id ^ b.pos[0].to_bits() as u64 ^ ((b.pos[1].to_bits() as u64) << 32)); }
            sum = sum.wrapping_mul(31).wrapping_add(g.cash.to_bits() ^ g.lives.to_bits() ^ g.towers.len() as u64);
        }
        (sum, g.coop_digest(), g.towers.iter().map(|t| t.pops).sum::<u64>())
    };
    let a = run();
    assert_eq!(a, run());
    assert!(a.2 > 50, "{} pops", a.2);
}

/// A saved match keeps its squads; their members fall in again.
#[test]
fn a_saved_army_falls_in_again() {
    let mut g = game_of(with_infantry());
    g.cash = 1e6;
    let i = def(&g, "Infantry");
    assert!(g.place(i, [-120.0, -50.0]));
    assert!(g.upgrade(0, 0) && g.upgrade(0, 1));
    g.step();
    let was: Vec<_> = g.squad_members(g.towers[0].id).map(|m| (g.tower_defs[g.towers[m].def].0.clone(), g.towers[m].tiers, g.towers[m].pos)).collect();
    let save = crate::saved_games::snapshot(&g, "made-up", "", None, "fp");
    let mut back = game_of(with_infantry());
    crate::saved_games::restore(&mut back, &save).unwrap();
    back.step();
    assert_eq!(back.squad_members(back.towers[0].id).map(|m| (back.tower_defs[back.towers[m].def].0.clone(), back.towers[m].tiers, back.towers[m].pos)).collect::<Vec<_>>(), was);
    assert_eq!(was.len(), 24);
}

/// A made-up hero, "Quincy", with twenty levels.
pub(super) fn add_hero(d: &mut Value) {
    tower(d, "Quincy", 540, "straight", 1);
    let level = d["tower_tiers"]["Quincy"]["tiers"]["000"].clone();
    d["tower_tiers"]["Quincy"] = json!({"tiers": (1..=20).map(|l| (format!("{l}00"), level.clone())).chain([("000".to_string(), level.clone())]).collect::<serde_json::Map<_, _>>(), "upgrades": [],
        "hero": {"xp_scale": 1.0, "cost_per_xp": 1.0, "levels": (2..=20).map(|l| json!({"level": l, "name": format!("Quincy {l}"), "xp": 1000 * (l - 1)})).collect::<Vec<_>>()}});
    d["shop"].as_array_mut().unwrap().push(json!({"id": "Quincy", "cost": 540, "set": 1, "hero": true, "icon": null}));
}

/// With `shop_only`'s hero_share the hero and its levels cost a share of the game's, and it still
/// levels up beside the squads.
#[test]
fn a_hero_can_cost_a_share() {
    let mut d = data();
    add_hero(&mut d);
    let mut plain = d.clone();
    edit(&mut plain, json!({"op": "shop_only", "towers": ["DartMonkey"]}));
    edit(&mut d, json!({"op": "shop_only", "towers": ["DartMonkey"], "hero_share": 20, "hero_price": 200}));
    let price = |d: Value| {
        let mut g = game_of(d);
        g.cash = 1e6;
        let hero = g.tower_defs.iter().position(|d| d.0 == "Quincy").unwrap();
        assert!(g.shop.iter().any(|s| s.id == "Quincy"));
        assert!(g.place(hero, [0.0, 0.0]));
        g.step();
        let (_, level) = g.next_upgrade(0, 0).unwrap();
        assert!(g.upgrade(0, 0));
        (g.tower_defs[hero].1.cost as f64, level, 1e6 - g.cash)
    };
    assert_eq!(price(plain), (540.0, 1000.0, 1540.0));
    assert_eq!(price(d), (55.0, 100.0, 155.0));
}

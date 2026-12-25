//! Mod API: `swarm`, `spawn_at`, `summon`, `move_tower` and `freeze` (`mod_swarm.rs`), on made-up
//! data: a track winding over the whole screen, as `mods/README.md` asks for.
use super::*;
use crate::mod_runtime::{Definition, Runtime};

/// The winding track: rows 12 apart, in from far outside.
fn winding() -> Vec<[f32; 2]> {
    let mut path = vec![[-460.0f32, -114.0]];
    for (row, z) in (0..20).map(|r| (r, -114.0 + 12.0 * r as f32)) {
        path.extend(if row % 2 == 0 { [[-150.0, z], [150.0, z]] } else { [[150.0, z], [-150.0, z]] });
    }
    path
}
fn data() -> crate::data::GameData {
    let p = serde_json::json!({"pierce": 1, "radius": 3, "damage": 1, "immune": 0, "speed": 400, "lifespan": 1.0});
    let tier = serde_json::json!({"range": 40, "attacks": [{"range": 40, "camo": false, "weapons": [{"rate": 0.35, "emission": {"kind": "Single"}, "projectile": p, "crit": null}]}]});
    let d = serde_json::json!({"start": {"cash": 100, "lives": 100}, "bloon_mutator_data": {},
        "bloons": {"Red": {"speed": 40, "maxHealth": 1, "radius": 6, "leakDamage": 1, "children": []},
            "Blue": {"speed": 50, "maxHealth": 1, "radius": 6, "leakDamage": 2, "children": ["Red", "Red"]},
            "BlueCamo": {"speed": 50, "maxHealth": 1, "radius": 6, "leakDamage": 2, "children": ["Red", "Red"], "camo": true},
            "Moab": {"speed": 30, "maxHealth": 500, "radius": 20, "leakDamage": 200, "isMoab": true, "tags": ["Moabs", "Moab"], "children": ["Red"]}},
        "towers": {"Dart": {"cost": 200, "range": 40, "radius": 6, "icon": ""}},
        "tower_tiers": {"Dart": {"tiers": {"000": tier}, "upgrades": []}},
        "shop": [{"id": "Dart", "cost": 200, "set": 1, "hero": false, "icon": null}],
        "rounds": [[{"bloon": "Red", "count": 3, "start": 0, "duration": 3}]],
        "map": {"areas": [], "path": winding()}});
    let mut d: crate::data::GameData = serde_json::from_value(d).unwrap();
    d.mode = String::new();
    d
}
/// A match with `source` as its script. A step is a call of `step`.
fn game(source: &str) -> Game {
    let mut g = Game::new(data());
    g.freeplay_seed = 7;
    let script = Definition { present: Default::default(), api: 2, id: "m:s".into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 };
    g.mod_runtime = Runtime::new(if source.is_empty() { vec![] } else { vec![script] });
    g
}
fn from_lead(g: &Game, at: [f32; 2]) -> f32 { let c = g.towers[0].pos; (at[0] - c[0]).hypot(at[1] - c[1]) }

/// A tower put down by the script, reds from eight sides, and it walks to the right all the while.
const WALK: &str = r##"
fn on_tower_placed(ctx) { this.id = ctx.event.id; [] }
fn on_tick(ctx) {
    if this.n == () { this.n = 0; }
    this.n += 1;
    let out = [];
    if this.n == 1 { return [#{op: "summon", tower: "Dart", pos: [0.0, 0.0]}]; }
    let t = tower_ref(this.id);
    let id = this.id;
    if this.n == 2 {
        out += #{op: "swarm", towers: [id], touch: 1.0, wrap: 220.0};
        for p in [[140.0, 0.0], [-140.0, 0.0], [0.0, 105.0], [0.0, -105.0], [100.0, 80.0], [-100.0, 80.0], [100.0, -80.0], [-100.0, -80.0]] {
            out += #{op: "spawn_at", name: "Red", pos: p};
        }
    }
    if this.n > 2 { out += #{op: "move_tower", tower: id, pos: [get(t, "tower.x") + SPEED, get(t, "tower.y")], face: true}; }
    out
}
"##;
fn walk(speed: f32) -> Game { game(&WALK.replace("SPEED", &format!("{speed:?}"))) }

#[test]
fn bloons_walk_in_from_every_side_and_get_shot() {
    let mut g = walk(0.0);
    for _ in 0..3 { g.step(); }
    assert_eq!((g.towers.len(), g.cash), (1, 100.0), "put down for nothing");
    assert_eq!(g.bloons.len(), 8);
    let far: Vec<_> = g.bloons.iter().map(|b| (b.id, from_lead(&g, b.pos))).collect();
    for _ in 0..60 { g.step(); }
    for (id, was) in far {
        if let Some(b) = g.bloons.iter().find(|b| b.id == id) { assert!(from_lead(&g, b.pos) < was - 10.0, "bloon {id} came nearer"); }
    }
    for _ in 0..600 { g.step(); }
    assert!(g.bloons.is_empty());
    assert!(g.towers[0].pops >= 5 && g.towers[0].pops as f64 + 100.0 - g.lives == 8.0, "the tower shot them as they came: {} pops, {} lives", g.towers[0].pops, g.lives);
}

#[test]
fn the_screen_goes_along_with_the_first_tower() {
    let mut g = walk(2.0);
    for _ in 0..500 { g.step(); }
    let x = g.towers[0].pos[0];
    assert!(x > 900.0, "{x}");
    assert!((mod_swarm::middle()[0] - x).abs() <= 7.0 && mod_swarm::middle()[0] % 10.0 == 0.0, "within half a cell and a step");
    assert_eq!(g.swarm_view(), Some([x, 0.0]));
    assert!(on_map([x + 100.0, 0.0], 0.0) && !on_map([0.0, 0.0], 0.0));
    assert!(g.towers[0].angle.abs() < 0.01, "it faces the way it goes");
    // A bloon out here is found, shot and popped as any other.
    let before = g.towers[0].pops;
    let left: Vec<u64> = g.bloons.iter().map(|b| b.id).collect();
    assert!(g.swarm_spawn(&mod_swarm::Sent { name: "Red", at: [x + 90.0, 10.0], camo: false, regrow: false, fortified: false }));
    for _ in 0..120 { g.step(); }
    assert!(g.towers[0].pops > before, "popped {} (left {left:?})", g.towers[0].pops);
}

#[test]
fn ones_left_behind_come_round() {
    let mut g = walk(3.0);
    for _ in 0..200 { g.step(); }
    for b in &g.bloons { assert!(from_lead(&g, b.pos) < 225.0, "{:?}", b.pos); }
    assert!(!g.bloons.is_empty());
}

const STAND: &str = r##"
fn on_tower_placed(ctx) { this.id = ctx.event.id; [] }
fn on_tick(ctx) {
    if this.n == () { this.n = 0; }
    this.n += 1;
    if this.n == 1 { return [#{op: "summon", tower: "Dart", pos: [0.0, 0.0]}]; }
    if this.n == 2 { return [#{op: "swarm", towers: [this.id], push: 40.0}, #{op: "spawn_at", name: "KIND", pos: [60.0, 0.0]}]; }
    []
}
fn before_leak(ctx) { if this.hits == () { this.hits = 0; } this.hits += 1; #{lives: 3.0} }
"##;

#[test]
fn a_moab_rams_and_bounces_off() {
    let mut g = game(&STAND.replace("KIND", "Moab"));
    let mut near = Vec::new();
    for _ in 0..400 {
        g.step();
        near.push(g.bloons.first().map_or(0.0, |b| from_lead(&g, b.pos)));
    }
    assert_eq!(g.bloons.len(), 1, "it stays: {} lives, {} pops, over {}", g.lives, g.towers[0].pops, g.game_over);
    let hits = (100.0 - g.lives) / 3.0;
    assert!((2.0..=8.0).contains(&hits) && hits.fract() == 0.0, "{hits} rams at 3 lives");
    let first = near.iter().position(|d| *d > 1.0 && *d < 27.0).expect("it got there");
    assert!(near[first..].iter().any(|d| *d > 45.0), "and was pushed off");
}

#[test]
fn a_bloon_that_touches_leaks() {
    let mut g = game(&STAND.replace("KIND", "Red"));
    g.towers.clear();
    for _ in 0..2 { g.step(); }
    // (Too many shots: this one can't be popped before it's there.)
    g.bloons[0].hp = 1_000_000;
    for _ in 0..200 { g.step(); }
    assert!(g.bloons.is_empty());
    assert_eq!(g.lives, 97.0, "`before_leak` said 3");
}

#[test]
fn children_come_out_where_it_popped() {
    let mut g = game(&STAND.replace("KIND", "Blue"));
    let mut seen = 0;
    for _ in 0..200 {
        let was = g.bloons.first().map(|b| b.pos);
        g.step();
        if g.bloons.len() == 2 && seen == 0 {
            seen = 1;
            for b in &g.bloons { let p = was.unwrap(); assert!((b.pos[0] - p[0]).hypot(b.pos[1] - p[1]) < 12.0, "{:?} from {p:?}", b.pos); }
        }
    }
    assert_eq!(seen, 1);
}

#[test]
fn a_crowd_keeps_apart() {
    let mut g = walk(0.0);
    for _ in 0..3 { g.step(); }
    g.bloons.clear();
    for i in 0..30 { g.swarm_spawn(&mod_swarm::Sent { name: "Red", at: [130.0, i as f32 * 0.01], camo: false, regrow: false, fortified: false }); }
    for _ in 0..90 { g.step(); }
    let at: Vec<[f32; 2]> = g.bloons.iter().map(|b| b.pos).collect();
    let mean = at.iter().enumerate().map(|(i, a)| at.iter().enumerate().filter(|o| o.0 != i).map(|(_, b)| (a[0] - b[0]).hypot(a[1] - b[1])).fold(f32::MAX, f32::min)).sum::<f32>() / at.len() as f32;
    assert!(at.len() > 10 && mean > 5.0, "{} left, nearest neighbour {mean} away", at.len());
}

/// Frozen: nothing steps. A button's event ends it.
#[test]
fn freeze_waits_for_a_script() {
    let mut g = game(r##"
fn on_tick(ctx) {
    if this.n == () { this.n = 0; }
    this.n += 1;
    if this.n == 5 { return [#{op: "spawn_at", name: "Red", pos: [0.0, 0.0]}, #{op: "freeze", on: true}]; }
    []
}
fn carry_on(ctx) { [#{op: "freeze", on: false}] }
"##);
    for _ in 0..5 { g.step(); }
    let (at, pos) = (g.sim_elapsed, g.bloons[0].pos);
    for _ in 0..50 { g.step(); }
    assert_eq!((g.sim_elapsed, g.bloons[0].pos), (at, pos));
    g.mod_event("carry_on", Some("m:s"));
    for _ in 0..50 { g.step(); }
    assert_eq!(g.sim_elapsed, at + 50);
    assert_ne!(g.bloons[0].pos, pos, "and it goes on");
}

/// Two copies of the same match agree all along; another match's swarm doesn't leak into one without.
#[test]
fn copies_agree_and_other_matches_are_left_alone() {
    let (mut a, mut b) = (walk(1.0), walk(1.0));
    let mut plain = game("");
    plain.start_round();
    let mut alone = game("");
    alone.start_round();
    for i in 0..400 {
        a.step();
        plain.step();
        b.step();
        if i % 20 == 0 { assert_eq!(a.coop_digest(), b.coop_digest(), "step {i}"); }
    }
    assert!(plain.mod_swarm.is_none());
    for _ in 0..400 { alone.step(); }
    assert_eq!(plain.coop_digest(), alone.coop_digest(), "stepped between two swarms, and alone");
}

/// Off again: the bloons go on along the track, and the screen is the map's.
#[test]
fn off_goes_back_to_the_track() {
    let mut g = walk(1.0);
    for _ in 0..60 { g.step(); }
    let start = game("").track.pts[0];
    assert_ne!(g.track.pts[0], start);
    g.mod_runtime = Runtime::new(vec![]);
    g.swarm_set(false, vec![], mod_swarm::Rules { touch: 0.0, speed: 1.0, spacing: 1.0, push: 0.0, wrap: 0.0, slowest: 0.0, fastest: 0.0 });
    let d: Vec<f32> = g.bloons.iter().map(|b| b.dist).collect();
    for _ in 0..5 { g.step(); }
    assert_eq!((mod_swarm::middle(), g.track.pts[0]), ([0.0; 2], start));
    for (b, d) in g.bloons.iter().zip(d) { assert!(b.dist > d); }
}

/// A Spike Factory throws at spots on the track near it: near where it is now, not where it was put down.
#[test]
fn a_tower_that_throws_at_the_track_keeps_doing_it_as_it_walks() {
    let mut d = data();
    let p = serde_json::json!({"pierce": 5, "radius": 3, "damage": 1, "immune": 0, "speed": 200, "lifespan": 3.0});
    let spikes = serde_json::json!({"range": 40, "attacks": [{"range": 40, "camo": false, "track_target": 0.0, "model_name": "Spikes",
        "weapons": [{"rate": 0.5, "emission": {"kind": "Single"}, "projectile": p, "crit": null}]}]});
    let t = d.tower_tiers.get_mut("Dart").unwrap();
    t.tiers.insert("000".into(), serde_json::from_value(spikes).unwrap());
    let mut g = Game::new(d);
    g.freeplay_seed = 7;
    let script = Definition { present: Default::default(), api: 2, id: "m:s".into(), source: WALK.replace("SPEED", "0.6"), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 };
    g.mod_runtime = Runtime::new(vec![script]);
    let (mut seen, mut thrown) = (0, 0);
    for _ in 0..1200 {
        g.step();
        for p in g.projectiles.iter().filter(|p| p.uid > seen) {
            thrown += 1;
            assert!(from_lead(&g, p.pos) < 60.0, "made {} away after {thrown}", from_lead(&g, p.pos));
        }
        seen = g.projectiles.iter().map(|p| p.uid).max().unwrap_or(seen).max(seen);
    }
    assert!(g.towers[0].pos[0] > 600.0 && thrown > 20, "{thrown} thrown by {:?}", g.towers[0].pos);
}

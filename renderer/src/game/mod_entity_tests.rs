//! Mod API 2 stage B in a real game (`mod_refs`): entity calls from Rhai and Wasm, timers,
//! queries mid-damage, inheritance and the co-op checksum.
use super::tests_support::{game, place_near};
use super::*;
use crate::mod_refs::{self as m, Api, Call};
use crate::mod_runtime::{Definition, Runtime};

fn rhai2(source: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: "rhai".into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm2(text: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: "wasm".into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
use crate::mod_wasm::test_guest::{json as spec_json, spec, V};
/// Bytes escaped for a WAT data string, and their length.
fn wat_bytes(b: Vec<u8>) -> (String, usize) {
    (b.iter().map(|x| format!("\\{x:02x}")).collect(), b.len())
}
fn slot_data(g: &Game, i: usize, owner: &str) -> Option<Vec<u8>> {
    g.bloons[i].mod_data.as_deref()?.iter().find(|s| s.owner == owner).map(|s| s.data.clone())
}
fn index(g: &Game, id: u64) -> usize { g.bloons.iter().position(|b| b.id == id).unwrap() }
/// A track distance this far past the spawn point (closer ones start at it).
fn past_spawn(g: &Game, d: f32) -> f32 { g.mod_track_info(0).unwrap().1 + 40.0 + d }

const RHAI_CALLS: &str = r#"
fn on_tick(ctx) {
    if "done" in this { return []; }
    this.done = true;
    let q = query(#{kind: "bloon", limit: 8});
    set_data(q[0], blob(3, 7));
    timer(q[0], "t", 2);
    damage(q[2], 1, "zap", 0);
    set(q[1], "bloon.distance", get(q[1], "bloon.distance") + 5.0);
    []
}
fn on_timer(ctx) {
    let r = ctx.event.ref;
    let d = data(r);
    d.push(ctx.event.name.len());
    set_data(r, d);
    set(r, "bloon.distance", 50.0);
    []
}"#;
fn wasm_calls() -> String {
    let (spec, n) = wat_bytes(spec("query", vec![("kind", V::S("bloon")), ("limit", V::I(8))]));
    format!(r#"(module
        (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
        (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
        (import "rtd6" "data" (func $data (param i64 i32 i32) (result i32)))
        (import "rtd6" "timer" (func $timer (param i64 i32 i32 i64) (result i32)))
        (import "rtd6" "damage" (func $damage (param i64 i64 i32 i32 i64 i64) (result i32)))
        (import "rtd6" "entity_get" (func $get (param i64 i32) (result f64)))
        (import "rtd6" "entity_set" (func $set (param i64 i32 f64 i64) (result i32)))
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{spec}")
        (data (i32.const 200) "\07\07\07") (data (i32.const 210) "t") (data (i32.const 220) "zap")
        (global $done (mut i32) (i32.const 0))
        (func (export "on_tick")
            (if (global.get $done) (then (return)))
            (global.set $done (i32.const 1))
            (drop (call $query (i32.const 0) (i32.const {n}) (i32.const 400) (i32.const 8)))
            (drop (call $set_data (i64.load (i32.const 400)) (i32.const 200) (i32.const 3)))
            (drop (call $timer (i64.load (i32.const 400)) (i32.const 210) (i32.const 1) (i64.const 2)))
            (drop (call $damage (i64.load (i32.const 416)) (i64.const 1) (i32.const 220) (i32.const 3) (i64.const 0) (i64.const 0)))
            (drop (call $set (i64.load (i32.const 408)) (i32.const 15)
                (f64.add (call $get (i64.load (i32.const 408)) (i32.const 15)) (f64.const 5)) (i64.const 0))))
        (func (export "on_timer") (local $r i64) (local $n i32)
            (local.set $r (i64.trunc_f64_s (call $num (i32.const 100))))
            (local.set $n (call $data (local.get $r) (i32.const 500) (i32.const 64)))
            (i32.store8 (i32.add (i32.const 500) (local.get $n)) (i32.const 1))
            (drop (call $set_data (local.get $r) (i32.const 500) (i32.add (local.get $n) (i32.const 1))))
            (drop (call $set (local.get $r) (i32.const 15) (f64.const 50) (i64.const 0)))))"#)
}

/// The same calls from Rhai and Wasm leave the same game; data and timers land at once, `set`
/// and `damage` at the boundary, the timer two steps on.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_entity_calls_agree_in_rhai_and_wasm() {
    let mut results = Vec::new();
    for def in [rhai2(RHAI_CALLS), wasm2(&wasm_calls())] {
        let owner = def.id.clone();
        let mut g = game();
        g.mod_runtime = Runtime::new(vec![def]);
        let red = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
        let blue = g.spawn(g.by_name["Blue"], past_spawn(&g, 20.0));
        let green = g.spawn(g.by_name["Green"], past_spawn(&g, 40.0));
        let blue_at = g.bloons[index(&g, blue)].dist;
        let plain = g.coop_digest();
        g.step();
        assert!(g.mod_runtime.listens("on_tick"), "{owner}: still enabled");
        assert_eq!(g.popped, 1, "{owner}: the queued damage landed");
        assert!(g.bloons.iter().all(|b| b.id != red), "{owner}");
        assert!(g.bloons[index(&g, blue)].dist >= blue_at + 5.0, "{owner}: the queued set landed");
        assert_eq!(slot_data(&g, index(&g, green), &owner).as_deref(), Some(&[7u8, 7, 7][..]), "{owner}");
        assert_ne!(g.coop_digest(), plain);
        g.step();
        assert_eq!(slot_data(&g, index(&g, green), &owner).unwrap().len(), 3, "{owner}: not yet");
        g.step();
        let gi = index(&g, green);
        assert_eq!(slot_data(&g, gi, &owner).as_deref(), Some(&[7u8, 7, 7, 1][..]), "{owner}: on_timer ran");
        assert!(g.bloons[gi].dist < past_spawn(&g, 0.0), "{owner}: on_timer's set landed, {}", g.bloons[gi].dist);
        assert!(g.bloons[gi].mod_data.as_ref().unwrap()[0].timers.is_empty(), "{owner}: a fired timer is gone");
        results.push(g.bloons.iter().map(|b| (b.id, b.kind, b.hp, b.dist.to_bits())).collect::<Vec<_>>());
    }
    assert_eq!(results[0], results[1]);
}

/// A query from `before_damage` sees live bloons only (health above 0), the hit bloon among them
/// with its health before the hit; a bloon popped earlier in the same pass is gone to `get` too.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_query_in_before_damage_never_sees_a_dead_bloon() {
    let rhai = r#"fn before_damage(ctx) {
        let me = bloon_ref(ctx.event.bloon.id);
        let p = ctx.event.bloon.position;
        let q = query(#{kind: "bloon", circle: [p[0], p[1], 1000.0], limit: 8});
        let b = blob(2, 0); b[0] = q.len(); b[1] = if q[0] == me { 1 } else { 0 };
        set_data(me, b);
        #{} }"#;
    let (spec, n) = wat_bytes(spec("query", vec![("kind", V::S("bloon")), ("circle", V::L(vec![V::F(0.0), V::F(0.0), V::F(5000.0)])), ("limit", V::I(8))]));
    let wasm = format!(r#"(module
        (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
        (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{spec}")
        (func (export "before_damage") (local $me i64)
            (local.set $me (i64.trunc_f64_s (call $num (i32.const 100))))
            (i32.store8 (i32.const 300) (call $query (i32.const 0) (i32.const {n}) (i32.const 400) (i32.const 8)))
            (i32.store8 (i32.const 301) (i64.eq (i64.load (i32.const 400)) (local.get $me)))
            (drop (call $set_data (local.get $me) (i32.const 300) (i32.const 2)))))"#);
    for def in [rhai2(rhai), wasm2(&wasm)] {
        let owner = def.id.clone();
        let mut g = game();
        g.mod_runtime = Runtime::new(vec![def]);
        let a = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
        let b = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
        // A popped earlier in the pass: listed at 0 health until the pass ends.
        let ai = index(&g, a);
        g.bloons[ai].hp = 0;
        let call = std::cell::RefCell::new(Call::new(owner.as_str().into(), 2));
        let api = Api { g: &g, call: &call };
        assert_eq!(api.get(m::make(m::BLOON, a), 12), None, "a dead bloon is gone");
        assert_eq!(api.set(m::make(m::BLOON, a), 12, 5.0, 0), m::GONE);
        assert_eq!(api.data(m::make(m::BLOON, a)), None);
        let bi = index(&g, b);
        g.mod_intercept("before_damage", crate::mod_runtime::Payload::Damage { bloon: bi, damage: 1 });
        assert!(g.mod_runtime.listens("before_damage"), "{owner}: still enabled");
        assert_eq!(slot_data(&g, bi, &owner).as_deref(), Some(&[1u8, 1][..]), "{owner}: only the hit bloon, which is alive");
    }
}

#[test]
#[ignore = "requires locally extracted game data"]
fn mod_queries_order_nearest_first_and_charge_per_candidate() {
    let mut g = game();
    let ids: Vec<u64> = [40.0, 40.0, 0.0, 80.0].into_iter().map(|d| g.spawn(g.by_name["Red"], past_spawn(&g, d))).collect();
    let camo = g.spawn(g.by_name["RedCamo"], past_spawn(&g, 240.0));
    let mid = past_spawn(&g, 40.0);
    let call = std::cell::RefCell::new(Call::new("x".into(), 2));
    let api = Api { g: &g, call: &call };
    let at = g.bloons[index(&g, ids[0])].pos;
    let q = |v: serde_json::Value| api.query(&v).unwrap().into_iter().map(|r| m::split(r).unwrap().1).collect::<Vec<_>>();
    let near = q(serde_json::json!({"kind": "bloon", "circle": [at[0], at[1], 1000.0], "lacks": m::CAMO, "limit": 3}));
    assert_eq!(near[..2], [ids[0], ids[1]], "the two at the same spot, by id");
    assert_eq!(q(serde_json::json!({"kind": "bloon", "limit": 8})), [camo, ids[3], ids[0], ids[1], ids[2]], "furthest along first");
    assert_eq!(q(serde_json::json!({"kind": "bloon", "has": m::CAMO, "limit": 8})), [camo]);
    assert_eq!(q(serde_json::json!({"kind": "bloon", "path": [0, mid - 10.0, mid + 10.0], "exclude": m::make(m::BLOON, ids[0]), "limit": 8})), [ids[1]]);
    assert_eq!(q(serde_json::json!({"kind": "bloon", "name": "RedCamo", "limit": 1})), [camo]);
    assert!(api.query(&serde_json::json!({"kind": "bloon", "limit": 1, "status": "poison"})).is_none(), "an undeclared status");
    assert!(api.take_fuel() >= 5 * 5 * m::UNIT_FUEL, "every candidate examined is charged");
}

/// On-timer order: due step, entity (bloons, then towers, by id), mod, timer name. Rhai keeps
/// the order in the lives count; an api 1 script never gets the new calls.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_timers_fire_in_a_fixed_order_and_only_for_api_2() {
    let mut g = game();
    let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
    let t = place_near(&mut g, dart, 180.0);
    let tower = g.towers[t].id;
    let bloon = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
    g.mod_runtime = Runtime::new(vec![rhai2(&format!(r#"
        fn on_tick(ctx) {{
            if "done" in this {{ return []; }}
            this.done = true;
            let t = tower_ref({tower}); let b = bloon_ref({bloon});
            timer(t, "b", 1); timer(t, "a", 1); timer(b, "z", 2); timer(b, "c", 1); timer(b, "gone", 1); timer(b, "gone", 0);
            []
        }}
        fn on_timer(ctx) {{
            let digit = switch ctx.event.name {{ "a" => 1, "b" => 2, "c" => 3, "z" => 4, _ => 9 }};
            [#{{op: "lives", value: ctx.lives * 10.0 + digit}}]
        }}"#))]);
    g.lives = 1.0;
    for _ in 0..4 { g.step(); }
    assert_eq!(g.lives, 13124.0);
    assert!(g.mod_runtime.listens("on_timer"));
    // api 1: the new calls are errors (the script is disabled, as when they didn't exist).
    let mut def = rhai2("fn on_tick(ctx) { query(#{kind: \"bloon\", limit: 1}); [] }");
    def.api = 1;
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![def]);
    g.step();
    assert!(!g.mod_runtime.listens("on_tick"));
}

/// Projectiles a projectile emits get its slots, towers keep theirs through upgrades, and all
/// of them are in the co-op checksum; with nothing set the checksum is as without mods.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_slots_are_inherited_and_hashed() {
    let slot = |owner: &str| Some(std::sync::Arc::new(vec![m::Slot { owner: owner.into(), data: vec![1], timers: vec![("t".into(), 99)], ..Default::default() }]));
    let mut g = game();
    let bomb = g.tower_defs.iter().position(|(id, _)| id == "BombShooter").unwrap();
    let t = place_near(&mut g, bomb, 200.0);
    for k in 0..40 { g.spawn(g.by_name["Red"], 160.0 + k as f32 * 4.0); }
    let plain = g.coop_digest();
    g.towers[t].mod_data = slot("a");
    assert_ne!(g.coop_digest(), plain, "tower slots");
    assert!(g.upgrade(t, 0));
    assert_eq!(g.towers[t].mod_data, slot("a"), "kept through an upgrade");
    g.towers[t].mod_data = None;
    let plain = g.coop_digest();
    let (mut marked, mut child, mut next_shot) = (None, false, false);
    for _ in 0..900 {
        g.step();
        let Some((uid, spec)) = &marked else {
            if let Some(p) = g.projectiles.first_mut() {
                p.mod_data = slot("b");
                marked = Some((p.uid, p.spec.clone()));
            }
            continue;
        };
        for p in g.projectiles.iter().filter(|p| p.uid != *uid) {
            if p.spec.pid == spec.pid {
                assert_eq!(p.mod_data, None, "the tower's next bomb starts clean");
                next_shot = true;
            } else if p.mod_data == slot("b") {
                child = true;
            }
        }
        if child {
            assert_ne!(g.coop_digest(), plain);
        }
        if child && next_shot {
            return;
        }
    }
    panic!("child carried the slots: {child}; a later bomb seen: {next_shot}");
}

/// `tools/mod_examples/ricochet` (build it first): a dart that hits turns toward another bloon;
/// without the mod no dart turns; the same run twice gives the same checksum.
#[test]
#[ignore = "needs the built ricochet example and locally extracted game data"]
fn mod_ricochet_example_turns_darts_toward_the_next_bloon() {
    let path = std::env::var("RTD6_RICOCHET_WASM").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"),
        "/../tools/mod_examples/ricochet/target/wasm32-unknown-unknown/release/ricochet.wasm").into());
    let bytes = std::sync::Arc::new(std::fs::read(&path).expect("build tools/mod_examples/ricochet first"));
    let run = |with: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        if with {
            g.mod_runtime = Runtime::new(vec![Definition { present:Default::default(),api: 2, id: "ricochet:ricochet".into(), source: String::new(), tick_interval: 1,
                module: String::new(), digest: String::new(), bytes: bytes.clone() }]);
        }
        let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
        let at = past_spawn(&g, 100.0);
        let t = place_near(&mut g, dart, at);
        // Sharp Shots and Razor Sharp Shots: pierce 5, so a dart lives through hits.
        assert!(g.upgrade(t, 0) && g.upgrade(t, 0));
        for k in 0..20 { g.spawn(g.by_name[if k % 3 == 0 { "Green" } else { "Blue" }], past_spawn(&g, k as f32 * 10.0)); }
        let mut seen: std::collections::HashMap<u64, [f32; 2]> = Default::default();
        let (mut turns, mut aimed) = (0, 0);
        for _ in 0..900 {
            let before: Vec<([f32; 2], u64)> = g.projectiles.iter().map(|p| (p.pos, p.uid)).collect();
            g.step();
            for p in &g.projectiles {
                let Some(old) = seen.insert(p.uid, p.vel) else { continue };
                let (a, b) = (old[1].atan2(old[0]), p.vel[1].atan2(p.vel[0]));
                if (a - b).abs() < 1e-3 || p.vel == [0.0, 0.0] { continue; }
                turns += 1;
                // It now heads for a live bloon (seen from where it was).
                let from = before.iter().find(|x| x.1 == p.uid).map_or(p.pos, |x| x.0);
                if g.bloons.iter().any(|bl| {
                    let (dx, dy) = (bl.pos[0] - from[0], bl.pos[1] - from[1]);
                    let d = (dx * dx + dy * dy).sqrt();
                    d > 0.0 && (dx * p.vel[0] + dy * p.vel[1]) / (d * p.vel[0].hypot(p.vel[1])) > 0.95
                }) { aimed += 1; }
            }
        }
        (turns, aimed, g.coop_digest(), g.popped)
    };
    let (none, _, _, plain_pops) = run(false);
    assert_eq!(none, 0, "darts fly straight without the mod");
    let (turns, aimed, digest, pops) = run(true);
    assert!(turns >= 5, "{turns} darts turned");
    assert!(pops > plain_pops, "turned darts pop more: {pops} vs {plain_pops}");
    assert!(aimed * 10 >= turns * 8, "{aimed} of {turns} turns head for a bloon");
    assert_eq!(run(true).2, digest, "deterministic");
    eprintln!("ricochet: {turns} turns, {pops} pops (without: {plain_pops})");
}

/// Each step, every live projectile gets a slot; afterwards, by projectile model, how many new
/// projectiles were made with it (from a projectile) and without (from a tower, or a missed
/// inheritance path).
fn inheritance_by_model(tower: &str, upgrades: &[usize], bloons: &[&str], steps: usize) -> std::collections::BTreeMap<String, (u32, u32)> {
    let slot = Some(std::sync::Arc::new(vec![m::Slot { owner: "b".into(), data: vec![1], timers: vec![], ..Default::default() }]));
    let mut g = game();
    // (Seeded: `game()` is not, and the models seen vary with the seed.)
    g.freeplay_seed = 1;
    let def = g.tower_defs.iter().position(|(id, _)| id == tower).unwrap_or_else(|| panic!("{tower}"));
    g.cash = 1e9;
    let at = past_spawn(&g, 120.0);
    let t = place_near(&mut g, def, at);
    for &u in upgrades { assert!(g.upgrade(t, u), "{tower} upgrade {u}"); }
    let mut out: std::collections::BTreeMap<String, (u32, u32)> = Default::default();
    let mut seen: std::collections::HashSet<u64> = Default::default();
    for s in 0..steps {
        if s % 30 == 0 { let (n, d) = (g.by_name[bloons[(s / 30) % bloons.len()]], past_spawn(&g, 0.0)); g.spawn(n, d); }
        g.step();
        for p in &mut g.projectiles {
            if seen.insert(p.uid) {
                let e = out.entry(p.spec.pid.clone()).or_default();
                if p.mod_data == slot { e.0 += 1 } else { e.1 += 1 }
            }
            p.mod_data = slot.clone();
        }
    }
    out
}

/// Every projectile model a projectile emits copies its slots, through each emission path that
/// can be reached with a tower alone: Windlash arrows and vacuum (`windlash_hit`), lightning rods
/// (`rod_emit_hit`), Druid lightning splits (a clone), bomb frags and explosions (contact,
/// exhaust); tower shots start clean. (Not reached here, fixed the same way: FrozenRemains
/// `state_emit`, chill shrapnel, Great White, Silas's Rime, an exhaust's EmissionOverTime.)
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_slots_are_inherited_on_every_emission_path() {
    for (tower, ups, bloons, children, shots) in [
        ("Skywarden", &[0usize, 0, 0, 0][..], &["Ceramic", "Moab", "Zebra"][..], &["WindlashArrow", "WindVacuum"][..], "Projectile"),
        ("Skywarden", &[1, 1, 1, 1, 1][..], &["Ceramic", "Moab"][..], &["LightningRod", "Explosion"][..], "Projectile"),
        ("BombShooter", &[2, 2][..], &["Ceramic"][..], &["Frag", "Explosion"][..], "Projectile"),
    ] {
        let by = inheritance_by_model(tower, ups, bloons, 1800);
        for c in children {
            let (with, without) = by.get(*c).copied().unwrap_or_default();
            assert!(with > 0 && without == 0, "{tower} {ups:?} {c}: {with} inherited, {without} not ({by:?})");
        }
        assert!(by[shots].0 == 0 && by[shots].1 > 0, "{tower} {ups:?}: tower shots start clean ({by:?})");
    }
    // Druid lightning: the tower's bolt is clean, its splits (clones) carry the slots.
    let by = inheritance_by_model("Druid", &[0, 0], &["Ceramic", "Zebra"], 1800);
    let (with, without) = by["LightningProj"];
    assert!(with > without && without > 0, "{by:?}");
}

/// Every bloon a pop makes copies its parent's slots, also through layers one hit pops at once
/// (`spawn_children` recursing) and MOAB-class pops; a bloon from the spawner starts clean.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_bloon_slots_reach_every_descendant() {
    let slot = Some(std::sync::Arc::new(vec![m::Slot { owner: "a".into(), data: vec![7], timers: vec![("t".into(), 1_000)], ..Default::default() }]));
    for (name, extra) in [("Zomg", 30), ("Rainbow", 3), ("Lead", 2)] {
        let mut g = game();
        let d = past_spawn(&g, 50.0);
        let (k, red) = (g.by_name[name], g.by_name["Red"]);
        let id = g.spawn(k, d);
        let other = g.spawn(red, d + 20.0);
        let i = index(&g, id);
        g.bloons[i].mod_data = slot.clone();
        let hp = g.bloons[i].hp;
        g.damage(i, hp + extra, &mut Vec::new());
        let kids: Vec<&Bloon> = g.bloons.iter().filter(|b| b.hp > 0 && b.id != other).collect();
        assert!(kids.len() > 1, "{name}: {} children", kids.len());
        assert!(kids.iter().all(|b| b.mod_data == slot), "{name}: every descendant");
        assert_eq!(g.bloons[index(&g, other)].mod_data, None, "{name}: the other bloon");
    }
}

/// A paragon is the upgraded tower: it keeps its slots; the towers it consumes take theirs away.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_tower_slots_survive_the_paragon() {
    let slot = |o: &str| Some(std::sync::Arc::new(vec![m::Slot { owner: o.into(), data: vec![1], timers: vec![], ..Default::default() }]));
    let mut g = game();
    let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
    g.cash = 1e12;
    let mut placed = Vec::new();
    'outer: for y in (-200..200).step_by(4) {
        for x in (-300..300).step_by(4) {
            if g.place(dart, [x as f32, y as f32]) {
                placed.push(g.towers[g.towers.len() - 1].id);
                if placed.len() == 3 { break 'outer; }
            }
        }
    }
    let at = |g: &Game, id: u64| g.towers.iter().position(|t| t.id == id).unwrap();
    for (k, path) in [(0usize, 0usize), (1, 1), (2, 2)] {
        for _ in 0..5 { let t = at(&g, placed[k]); assert!(g.upgrade(t, path)); }
        let t = at(&g, placed[k]);
        g.towers[t].mod_data = slot(["a", "b", "c"][k]);
    }
    let t0 = at(&g, placed[0]);
    assert!(g.buy_paragon(t0, 0.0), "paragon");
    g.remove_sacrificed();
    assert_eq!(g.towers.len(), 1);
    assert_eq!(g.towers[at(&g, placed[0])].mod_data, slot("a"));
}

/// Lightning pops after bloons were made or removed with the collision grid off (it is rebuilt
/// only for the broad phase there): these seeds ran `GameGrid`'s upkeep out of step.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn druid_lightning_pops_with_a_stale_collision_grid() {
    for seed in [2, 4, 7, 9] {
        let mut g = game();
        g.freeplay_seed = seed;
        let def = g.tower_defs.iter().position(|(id, _)| id == "Druid").unwrap();
        g.cash = 1e9;
        let at = past_spawn(&g, 120.0);
        let t = place_near(&mut g, def, at);
        for u in [0, 0] { assert!(g.upgrade(t, u)); }
        for s in 0..1800 {
            if s % 30 == 0 { let (n, d) = (g.by_name[["Ceramic", "Zebra"][(s / 30) % 2]], past_spawn(&g, 0.0)); g.spawn(n, d); }
            g.step();
        }
    }
}

/// Timing (named for the usual `--skip mod_hook_cost`): a circle `query` among 2,500 bloons, from
/// Rust and from a Wasm `on_tick` that queries 20 times. Prints the fuel charged and wall time;
/// run with `--profile game ... mod_hook_cost_query -- --ignored --nocapture`.
#[test]
#[ignore = "timing; requires locally extracted game data"]
fn mod_hook_cost_query() {
    let mut g = game();
    let len = g.track.length();
    let kinds = ["Red", "Zebra", "Ceramic", "LeadCamo", "Rainbow"];
    for k in 0..2500 { g.spawn(g.by_name[kinds[k % kinds.len()]], len * (0.02 + 0.9 * k as f32 / 2500.0)); }
    let c = g.track.pos(len * 0.5);
    let fields = vec![("kind", V::S("bloon")), ("circle", V::L(vec![V::F(c[0] as f64), V::F(c[1] as f64), V::F(60.0)])), ("limit", V::I(16))];
    let spec_bytes = spec("query", fields.clone());
    let spec = spec_json(&V::M(fields));
    let call = std::cell::RefCell::new(Call::new("x".into(), 2));
    let api = Api { g: &g, call: &call };
    let found = api.query(&spec).unwrap().len();
    let units = call.borrow().cost;
    let n = 2000;
    let t = std::time::Instant::now();
    for _ in 0..n { std::hint::black_box(api.query(&spec)); }
    let rust_ns = t.elapsed().as_nanos() / n;
    let all = serde_json::json!({"kind": "bloon", "limit": 256});
    let t = std::time::Instant::now();
    for _ in 0..200 { std::hint::black_box(api.query(&all)); }
    let all_ns = t.elapsed().as_nanos() / 200;
    // The same from Wasm: 20 queries per on_tick against an empty on_tick.
    let (bytes, size) = wat_bytes(spec_bytes);
    let module = |k: u32| format!(r#"(module
        (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{bytes}")
        (func (export "on_tick") (local $k i32)
            (block $done (loop $next
                (br_if $done (i32.ge_u (local.get $k) (i32.const {k})))
                (drop (call $query (i32.const 0) (i32.const {size}) (i32.const 1024) (i32.const 16)))
                (local.set $k (i32.add (local.get $k) (i32.const 1)))
                (br $next)))))"#);
    let mut tick = |k: u32| {
        g.mod_runtime = Runtime::new(vec![wasm2(&module(k))]);
        let t = std::time::Instant::now();
        for s in 0..50 { g.sim_elapsed = 1000 + s; g.mod_event("on_tick", None); }
        assert!(g.mod_runtime.active());
        t.elapsed().as_nanos() / 50
    };
    let (empty, twenty) = (tick(0), tick(20));
    eprintln!("query among {} bloons: {found} found, {units} units = {} Wasm fuel; Rust {rust_ns} ns per circle query, {all_ns} ns per 'all' query; Wasm on_tick with 20 queries {twenty} ns vs empty {empty} ns ({} ns per query)",
        g.bloons.len(), units * 10, (twenty.saturating_sub(empty)) / 20);
}

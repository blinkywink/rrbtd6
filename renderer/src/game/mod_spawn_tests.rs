//! Mod API 2 `spawn_projectile` (`crate::mod_spawn`): templates from the manifest, spawned by Rhai
//! and Wasm, in a real game.
use super::tests_support::place_near;
use super::*;
use crate::mod_wasm::test_guest::{cmd, data, V, BUFFER};
use crate::mod_runtime::{Definition, Runtime};
use serde_json::{json, Value};

const BOMB: &str = "/tower_tiers/BombShooter/tiers/000/attacks/0/weapons/0/projectile/on_contact/0/projectile";

fn original() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).expect("game.json")
}
fn manifest(id: &str, api: u32, projectiles: Value) -> Result<crate::modding::Manifest, String> {
    crate::modding::Manifest::parse(&serde_json::to_vec(&json!({"api_version": api, "id": id, "name": id, "version": "1", "projectiles": projectiles})).unwrap())
}
/// A game from the game data with mod `m`'s templates compiled in, and these scripts.
fn game_with(projectiles: Value, scripts: Vec<Definition>) -> Game {
    let m = manifest("m", 2, projectiles).unwrap();
    let json = crate::modding::content::compile(&original(), &[&m]).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
    d.mode = String::new();
    let mut g = Game::new(d);
    g.cash = 1e9;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    g
}
fn rhai(source: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: "m:s".into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm(text: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: "m:w".into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
fn spikes() -> Value { json!([{"name": "spikes", "from": "RoadSpikes"}, {"name": "bomb", "from": BOMB}]) }
fn seen<'a>(g: &'a Game, event: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    g.mod_runtime.seen.iter().filter(move |(e, _)| e == event).map(|(_, v)| v)
}

#[test]
fn templates_are_checked_at_load() {
    let bad = |p: Value| manifest("m", 2, p).err().unwrap_or_default();
    assert!(manifest("m", 2, spikes()).is_ok());
    assert!(manifest("m", 1, spikes()).unwrap_err().contains("api_version 2"));
    assert!(bad(json!([{"name": "a b", "from": "RoadSpikes"}])).contains("name"));
    assert!(bad(json!([{"name": "a", "from": "RoadSpikes"}, {"name": "a", "from": "GlueTrap"}])).contains("Duplicate"));
    assert!(bad(json!([{"name": "a", "from": "/rounds/0"}])).contains("from"));
    assert!(bad(json!([{"name": "a", "from": "Road Spikes"}])).contains("from"));
    assert!(bad(json!([{"name": "a", "from": "RoadSpikes", "projectile": 3}])).contains("object"));
    assert!(!bad(json!([{"name": "a", "from": "RoadSpikes", "pierce": 3}])).is_empty(), "unknown template key");
    let many: Vec<Value> = (0..65).map(|k| json!({"name": format!("t{k}"), "from": "RoadSpikes"})).collect();
    assert!(bad(Value::Array(many)).contains("at most"));
}

#[test]
#[ignore = "requires locally extracted game data"]
fn templates_compile_with_overrides_and_fail_clearly() {
    let compile = |p: Value| { let m = manifest("m", 2, p).unwrap(); crate::modding::content::compile(&original(), &[&m]) };
    let game: Value = serde_json::from_str(&compile(json!([{"name": "spikes", "from": "RoadSpikes", "projectile": {"pierce": 5}}, {"name": "bomb", "from": BOMB}])).unwrap()).unwrap();
    assert_eq!(game["mod_projectiles"]["m:spikes"]["pierce"], 5.0);
    assert_eq!(game["mod_projectiles"]["m:bomb"]["pid"], "Explosion");
    let unknown = compile(json!([{"name": "x", "from": "NoSuchPower"}])).unwrap_err();
    assert!(unknown.contains("no projectile at NoSuchPower"), "{unknown}");
    let key = compile(json!([{"name": "x", "from": "RoadSpikes", "projectile": {"piercee": 5}}])).unwrap_err();
    assert!(key.contains("Unknown field piercee"), "{key}");
    let ty = compile(json!([{"name": "x", "from": "RoadSpikes", "projectile": {"pierce": "lots"}}])).unwrap_err();
    assert!(ty.contains("Invalid game content"), "{ty}");
    // Without templates the game JSON has none (and no key).
    assert!(serde_json::from_str::<Value>(&compile(json!([])).unwrap()).unwrap().get("mod_projectiles").is_none());
}

/// Every Power projectile and the bomb's explosion, spawned as a template: exactly one projectile
/// with the uid the call returned (what `mod_apply_spawns` relies on).
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_templates_make_one_projectile_each() {
    let names: Vec<String> = serde_json::from_str::<Value>(&original()).unwrap()["power_projectiles"].as_object().unwrap().keys().cloned().collect();
    let mut list: Vec<Value> = names.iter().map(|n| json!({"name": n, "from": n})).collect();
    list.push(json!({"name": "bomb", "from": BOMB}));
    let calls: String = list.iter().map(|t| format!("this.refs.push(spawn_projectile(\"{}\", 100.0, 100.0, 0.5));", t["name"].as_str().unwrap())).collect();
    let src = format!("fn on_tick(ctx) {{ if ctx.tick == 3 {{ this.refs = []; {calls} let n = 0; for r in this.refs {{ if r != 0 {{ n += 1; }} }} return [#{{op: \"cash\", amount: n}}]; }} [] }}");
    let mut g = game_with(Value::Array(list.clone()), vec![rhai(&src)]);
    let (before, cash) = (g.next_uid, g.cash);
    while g.sim_elapsed < 6 { g.step(); }
    assert_eq!((g.cash - cash) as usize, list.len(), "every spawn accepted");
    assert_eq!(g.next_uid - before, list.len() as u64, "one uid each");
    assert_eq!(g.mod_runtime.spawn_live, (before + 1..=g.next_uid).collect::<Vec<_>>());
    for p in g.projectiles.iter().filter(|p| p.uid > before) {
        assert_eq!(g.mod_events.sources[p.mod_src as usize].cause, crate::mod_events::MOD);
    }
}

/// Road spikes from a script on the track pop Reds running over them; the pop is the mod's (cause
/// `mod`) and credited to the tower passed; the reference returned is the projectile's.
const SPIKES_RHAI: &str = r#"
fn on_tick(ctx) {
    if ctx.tick == 2 { this.r = spawn_projectile("spikes", X, Y, 0.0, tower_ref(TOWER)); this.miss = spawn_projectile("nope", X, Y, 0.0); }
    []
}
fn on_projectile_spawn(ctx) { if ctx.event.ref == this.r && this.miss == 0 { [#{op: "cash", amount: 1000000}] } else { [] } }
fn on_bloon_gone(ctx) { [] }
"#;
fn spikes_wat(x: f32, y: f32, tower: i64) -> String {
    let cash = cmd("cash", vec![("amount", V::F(1000000.0))]);
    let (cash_data, n) = (data(16, &cash), cash.len());
    format!(r#"(module
        (import "rtd6" "spawn_projectile" (func $spawn (param i32 i32 f64 f64 f64 i64) (result i64)))
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        {BUFFER}
        (data (i32.const 0) "spikes")
        {cash_data}
        (global $r (mut i64) (i64.const 0))
        (global $done (mut i32) (i32.const 0))
        (func (export "on_tick")
            (if (i32.eqz (global.get $done)) (then
                (global.set $done (i32.const 1))
                (global.set $r (call $spawn (i32.const 0) (i32.const 6) (f64.const {x}) (f64.const {y}) (f64.const 0) (i64.const {tower}))))))
        (func (export "on_projectile_spawn")
            (if (f64.eq (call $num (i32.const 100)) (f64.convert_i64_s (global.get $r)))
                (then (call $send (i32.const 16) (i32.const {n})))))
        (func (export "on_bloon_gone")))"#)
}
fn spikes_pop(wasm_script: bool) {
    let mut g = game_with(spikes(), Vec::new());
    let len = g.track.length();
    let d = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    // A tower far from the track's start, to credit (its own darts can't reach the Red first).
    let t = place_near(&mut g, d, len * 0.6);
    let tid = g.towers[t].id;
    let at = g.track.pos(len * 0.3);
    let script = if wasm_script {
        wasm(&spikes_wat(at[0], at[1], crate::mod_refs::make(crate::mod_refs::TOWER, tid)))
    } else {
        rhai(&SPIKES_RHAI.replace("X", &format!("{:.4}", at[0])).replace("Y", &format!("{:.4}", at[1])).replace("TOWER", &tid.to_string()))
    };
    g.mod_runtime = Runtime::new(vec![script]);
    let cash = g.cash;
    for _ in 0..3 { g.step(); }
    let spawned: Vec<&Projectile> = g.projectiles.iter().filter(|p| p.spec.pid == "RoadSpikes").collect();
    assert_eq!(spawned.len(), 1, "one road spike pile");
    let uid = spawned[0].uid;
    assert!((1e6..1e6 + 1000.0).contains(&(g.cash - cash)), "the returned reference is the spawned projectile's, an unknown template 0");
    let ev = seen(&g, "on_projectile_spawn").find(|v| v["id"] == uid).expect("on_projectile_spawn");
    assert_eq!(ev["source"]["cause"], "mod");
    // Round 1's Reds run over them (the round starts after they are down: a round's end clears
    // road spikes).
    g.start_round();
    for _ in 0..600 { g.step(); if g.projectiles.iter().all(|p| p.uid != uid) { break; } }
    let gone = seen(&g, "on_bloon_gone").find(|v| v["source"]["cause"] == "mod").expect("a Red popped by the spikes");
    assert_eq!(gone["reason"], "popped", "{gone}");
    assert_eq!(gone["source"]["cause"], "mod", "{gone}");
    assert_eq!(gone["source"]["projectile"], crate::mod_refs::make(crate::mod_refs::PROJECTILE, uid), "{gone}");
    assert_eq!(gone["source"]["tower"], crate::mod_refs::make(crate::mod_refs::TOWER, tid), "{gone}");
}
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_rhai_road_spikes_pop_with_mod_credit() { spikes_pop(false); }
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_wasm_road_spikes_pop_with_mod_credit() { spikes_pop(true); }

/// The caps: 64 a step, 512 alive; refused calls return 0. A call outside any hook has no room.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_caps_and_hit_hooks() {
    let src = r#"
fn on_tick(ctx) {
    let n = 0;
    if ctx.tick <= 12 { for k in 0..100 { if spawn_projectile("spikes", 50.0 + k, 60.0, 0.0) != 0 { n += 1; } } }
    [#{op: "cash", amount: n}]
}
"#;
    let mut g = game_with(spikes(), vec![rhai(src)]);
    let mut per_step = Vec::new();
    for _ in 0..12 { let c = g.cash; g.step(); per_step.push(g.cash - c); }
    let total: f64 = per_step.iter().sum();
    assert_eq!(per_step[..8], [64.0; 8], "64 a step: {per_step:?}");
    assert_eq!(total, 512.0, "512 alive: {per_step:?}");
    assert_eq!(g.mod_runtime.spawn_live.len(), 512);
    // Clearing them frees the cap at the next drain.
    g.projectiles.retain(End::Removed, |p| p.spec.pid != "RoadSpikes");
    g.mod_drain_events();
    assert!(g.mod_runtime.spawn_live.is_empty());
    let call = std::cell::RefCell::new(crate::mod_refs::Call::new("m:s".into(), 2));
    assert_eq!(crate::mod_refs::Api { g: &g, call: &call }.spawn_projectile("spikes", 0.0, 0.0, 0.0, 0), 0, "no room outside a dispatch");
    call.borrow_mut().spawn = Some(crate::mod_spawn::Room { base: g.next_uid, left: 1 });
    let api = crate::mod_refs::Api { g: &g, call: &call };
    assert_eq!(api.spawn_projectile("spikes", f64::NAN, 0.0, 0.0, 0), 0, "bad position");
    assert_eq!(api.spawn_projectile("spikes", 0.0, 0.0, 0.0, 12345), 0, "not a tower reference");
    assert_eq!(api.spawn_projectile("other:spikes", 0.0, 0.0, 0.0, 0), 0, "another mod's unknown template");
    assert_ne!(api.spawn_projectile("m:spikes", 0.0, 0.0, 0.0, 0), 0);
    assert_eq!(api.spawn_projectile("spikes", 0.0, 0.0, 0.0, 0), 0, "room for one");
}

/// A hit hook can't spawn (0, nothing made); a `before_fire` that cancels everything doesn't
/// touch a mod's spawns (they skip it), so references stay exact.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_hit_hooks_refused_and_before_fire_skipped() {
    let src = r#"
fn on_hit(ctx) { if this.got == () { this.got = spawn_projectile("bomb", get(ctx.event.ref, "bloon.x"), get(ctx.event.ref, "bloon.y"), 0.0); } }
fn on_tick(ctx) {
    if ctx.tick == 2 { this.r = spawn_projectile("spikes", 10.0, 10.0, 0.0); }
    if this.got != () && this.paid != true { this.paid = true; let n = if this.got == 0 { 1000000 } else { 0 }; return [#{op: "cash", amount: n}]; }
    []
}
fn on_projectile_spawn(ctx) { if ctx.event.ref == this.r { [#{op: "cash", amount: 7}] } else { [] } }
"#;
    let cancel = Definition { present:Default::default(),api: 1, id: "c:cancel".into(), source: "fn before_fire(ctx) { #{cancel: true} }".into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 };
    let mut g = game_with(spikes(), vec![rhai(src), cancel]);
    let len = g.track.length();
    let d = g.tower_defs.iter().position(|(n, _)| n == "TackShooter").unwrap();
    place_near(&mut g, d, len * 0.2);
    let cash = g.cash;
    for _ in 0..4 { g.step(); }
    assert_eq!(g.projectiles.iter().filter(|p| p.spec.pid == "RoadSpikes").count(), 1, "before_fire didn't cancel the mod's spawn");
    assert_eq!(g.cash - cash, 7.0, "the reference matched");
    // (The canceller would stop the tower's shots too: without it, the tower's hits run on_hit.)
    g.mod_runtime = Runtime::new(vec![rhai(src)]);
    g.start_round();
    let cash = g.cash;
    for _ in 0..1500 { g.step(); if g.cash - cash >= 1e6 { break; } }
    assert!(g.cash - cash >= 1e6, "on_hit's call returned 0");
    assert!(!g.projectiles.iter().any(|p| p.spec.pid == "Explosion" && g.mod_events.sources[p.mod_src as usize].cause == crate::mod_events::MOD), "nothing made");
}

/// The reference works in the hook that spawned it: data, a timer and a `set` are kept for it,
/// `get` answers its position; Rhai and Wasm alike.
const SAME_HOOK_RHAI: &str = r#"
fn on_tick(ctx) {
    if ctx.tick == 2 {
        let r = spawn_projectile("spikes", 12.5, -7.0, 0.0);
        let b = blob(); b.push(42);
        let n = set_data(r, b) + timer(r, "t", 5) + set(r, "projectile.pierce", 3.0);
        if n == 0 && get(r, "projectile.x") == 12.5 && get(r, "projectile.y") == -7.0 { return [#{op: "cash", amount: 1000}]; }
    }
    []
}
fn on_timer(ctx) { [#{op: "cash", amount: 1}] }
"#;
fn same_hook_wat() -> String {
    let (big, small) = (cmd("cash", vec![("amount", V::F(1000.0))]), cmd("cash", vec![("amount", V::F(1.0))]));
    let (big_data, small_data, nb, ns) = (data(16, &big), data(64, &small), big.len(), small.len());
    format!(r#"(module
    (import "rtd6" "spawn_projectile" (func $spawn (param i32 i32 f64 f64 f64 i64) (result i64)))
    (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
    (import "rtd6" "timer" (func $timer (param i64 i32 i32 i64) (result i32)))
    (import "rtd6" "entity_set" (func $set (param i64 i32 f64 i64) (result i32)))
    (import "rtd6" "entity_get" (func $get (param i64 i32) (result f64)))
    (memory (export "memory") 1)
    {BUFFER}
    (data (i32.const 0) "spikes")
    (data (i32.const 8) "\2a")
    (data (i32.const 12) "t")
    {big_data}
    {small_data}
    (global $done (mut i32) (i32.const 0))
    (func (export "on_tick") (local $r i64)
        (if (i32.eqz (global.get $done)) (then
            (global.set $done (i32.const 1))
            (local.set $r (call $spawn (i32.const 0) (i32.const 6) (f64.const 12.5) (f64.const -7) (f64.const 0) (i64.const 0)))
            (if (i32.and
                    (i32.eqz (i32.add (call $set_data (local.get $r) (i32.const 8) (i32.const 1))
                        (i32.add (call $timer (local.get $r) (i32.const 12) (i32.const 1) (i64.const 5))
                            (call $set (local.get $r) (i32.const 147) (f64.const 3) (i64.const 0)))))
                    (i32.and (f64.eq (call $get (local.get $r) (i32.const 142)) (f64.const 12.5))
                             (f64.eq (call $get (local.get $r) (i32.const 143)) (f64.const -7))))
                (then (call $send (i32.const 16) (i32.const {nb})))))))
    (func (export "on_timer") (call $send (i32.const 64) (i32.const {ns}))))"#)
}
fn same_hook(script: Definition, owner: &str) {
    let mut g = game_with(spikes(), vec![script]);
    let cash = g.cash;
    for _ in 0..4 { g.step(); }
    assert_eq!(g.cash - cash, 1000.0, "the calls on the new reference all worked");
    let p = g.projectiles.iter().find(|p| p.spec.pid == "RoadSpikes").expect("made");
    assert_eq!((p.pos, p.pierce), ([12.5, -7.0], 3.0), "the set landed after it was made");
    let slot = p.mod_data.as_deref().and_then(|v| v.iter().find(|s| s.owner == owner)).expect("its slot").clone();
    assert_eq!(slot.data, [42]);
    for _ in 0..8 { g.step(); }
    assert_eq!(g.cash - cash, 1001.0, "its timer fired");
}
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_reference_works_in_the_same_hook_rhai() { same_hook(rhai(SAME_HOOK_RHAI), "m:s"); }
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_reference_works_in_the_same_hook_wasm() { same_hook(wasm(&same_hook_wat()), "m:w"); }

/// Spawned from `on_bloon_gone` (inside the end-of-step drain): one spawn event and one end for
/// the projectile, nothing unrecorded; the same run twice gives the same checksums; a mod-free
/// game's checksums don't move (the `mod_free_*` digest tests pin them).
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_spawn_from_bloon_gone_is_one_spawn_and_one_end() {
    let src = r#"
fn on_bloon_gone(ctx) { if ctx.event.reason == "popped" { spawn_projectile("bomb", ctx.event.x, ctx.event.y, 0.0); } [] }
fn on_projectile_spawn(ctx) { [] }
fn on_projectile_end(ctx) { [] }
"#;
    let run = || {
        let mut g = game_with(spikes(), vec![rhai(src)]);
        let len = g.track.length();
        let d = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        place_near(&mut g, d, len * 0.2);
        let mut h = blake3::Hasher::new();
        for s in 0..2500 {
            if !g.round_active && !g.game_over && g.round < 3 { g.start_round(); }
            g.step();
            if s % 50 == 0 { h.update(&g.coop_digest()); }
        }
        (g, h.finalize())
    };
    let (g, digest) = run();
    let bombs: Vec<u64> = seen(&g, "on_projectile_spawn").filter(|v| v["source"]["cause"] == "mod").map(|v| v["id"].as_u64().unwrap()).collect();
    assert!(bombs.len() > 5, "pops made bombs: {}", bombs.len());
    for uid in &bombs {
        assert_eq!(seen(&g, "on_projectile_spawn").filter(|v| v["id"] == *uid).count(), 1, "{uid}");
        assert_eq!(seen(&g, "on_projectile_end").filter(|v| v["id"] == *uid).count(), 1, "{uid}");
    }
    assert!(g.mod_events.unrecorded.is_empty(), "{:?}", g.mod_events.unrecorded);
    assert_eq!(run().1, digest, "deterministic");
}

/// `tools/mod_examples/trap-bloons` (build it first: its README line in mod.py): a popped Spike
/// Bloon leaves road spikes that pop the Reds behind it, a popped Bomb Bloon's explosion pops
/// the Reds around it, both with cause `mod`; its bloons are in rounds 3-8.
#[test]
#[ignore = "needs the built trap-bloons example and locally extracted game data"]
fn mod_trap_bloons_example_spikes_and_bomb() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/trap-bloons");
    let m = crate::modding::Manifest::parse(&std::fs::read(format!("{dir}/out/mod.json")).expect("build tools/mod_examples/trap-bloons first")).unwrap();
    let wasm = std::sync::Arc::new(std::fs::read(format!("{dir}/target/wasm32-unknown-unknown/release/trap_bloons.wasm")).unwrap());
    let mut d: crate::data::GameData = serde_json::from_str(&crate::modding::content::compile(&original(), &[&m]).unwrap()).unwrap();
    assert!(d.rounds[2].iter().any(|gr| gr.bloon == "trap-bloons-SpikeBloon") && d.rounds[7].iter().any(|gr| gr.bloon == "trap-bloons-BombBloon"));
    d.mode = String::new();
    let mut g = Game::new(d);
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(vec![Definition { present:Default::default(),api: 2, id: "trap-bloons:traps".into(), source: String::new(), tick_interval: 60,
        module: String::new(), digest: String::new(), bytes: wasm }]);
    let len = g.track.length();
    g.start_round();
    let pop = |g: &mut Game, name: &str| {
        let i = g.bloons.iter().position(|b| g.names[b.kind] == name).unwrap();
        let hp = g.bloons[i].hp;
        g.damage(i, hp, &mut Vec::new());
    };
    // A Spike Bloon ahead of round 1's Reds, popped where it stands.
    g.spawn(g.by_name["trap-bloons-SpikeBloon"], len * 0.4);
    g.step();
    pop(&mut g, "trap-bloons-SpikeBloon");
    for _ in 0..2 { g.step(); }
    assert_eq!(g.projectiles.iter().filter(|p| p.spec.pid == "RoadSpikes" && p.pierce == 5.0).count(), 1, "the spike pile, five pierce");
    // A Bomb Bloon among three Reds, popped: the explosion takes the Reds.
    let bomb_at = len * 0.6;
    g.spawn(g.by_name["trap-bloons-BombBloon"], bomb_at);
    for k in [-3.0, 2.0, 4.0] { g.spawn(g.by_name["Red"], bomb_at + k); }
    g.step();
    pop(&mut g, "trap-bloons-BombBloon");
    for _ in 0..900 { g.step(); }
    let by_mod: Vec<&Value> = seen(&g, "on_bloon_gone").filter(|v| v["source"]["cause"] == "mod").collect();
    let near = |v: &&&Value, at: f32| { let p = g.track.pos(at); (v["x"].as_f64().unwrap() as f32 - p[0]).hypot(v["y"].as_f64().unwrap() as f32 - p[1]) < 20.0 };
    assert!(by_mod.iter().filter(|v| near(v, bomb_at)).count() >= 3, "the bomb popped the Reds around it: {by_mod:?}");
    assert!(by_mod.iter().filter(|v| near(v, len * 0.4)).count() >= 3, "the spikes popped Reds running over them: {by_mod:?}");
    // Tinted when they appear.
    assert!(seen(&g, "on_bloon_spawn").any(|v| v["bloon"] == "trap-bloons-BombBloon"));
}

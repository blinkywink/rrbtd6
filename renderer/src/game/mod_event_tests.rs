//! Mod API 2 stage C (`docs/dev/research/mod-api-v2.md` section 2): events, source snapshots
//! and `before_leak`, in a real game.
use super::tests_support::{game, place_near};
use super::*;

/// A scratch game without mods: towers of several kinds (DoT, area, a sub-tower), an upgrade and a
/// sale midway, leaks, `steps` steps. Every `every`th step's `coop_digest`, hashed together.
pub(crate) fn scratch_digests(g: &mut Game, towers: usize, steps: u64, every: u64) -> (blake3::Hash, usize) {
    let def = |g: &Game, n: &str| g.tower_defs.iter().position(|(name, _)| name == n).unwrap();
    let len = g.track.length();
    let mut placed = Vec::new();
    for (k, name) in ["DartMonkey", "BombShooter", "GlueGunner", "TackShooter", "EngineerMonkey", "NinjaMonkey"].iter().enumerate().take(towers) {
        let d = def(g, name);
        let t = place_near(g, d, len * (0.15 + 0.12 * k as f32));
        placed.push(g.towers[t].id);
    }
    let mut h = blake3::Hasher::new();
    let mut n = 0;
    for s in 0..steps {
        if !g.round_active && !g.game_over && g.round < 25 {
            g.start_round();
        }
        if s == 3000 && towers == 6 {
            for (t, path) in [(0, 0), (2, 1), (2, 1), (4, 0), (4, 0)] {
                if let Some(i) = g.towers.iter().position(|x| x.id == placed[t]) {
                    g.upgrade(i, path);
                }
            }
        }
        if s == 6000 && towers == 6 {
            if let Some(i) = g.towers.iter().position(|x| x.id == placed[1]) {
                g.sell(i);
            }
        }
        g.step();
        if s % every == 0 {
            h.update(&g.coop_digest());
            n += 1;
        }
    }
    (h.finalize(), n)
}

/// Prints the no-mod digest of the scratch game, to compare across commits (stage C keeps it).
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_free_scratch_game_digest() {
    eprintln!("sizes: Game {} Bloon {} Projectile {} Tower {} Effect {} Runtime {}", std::mem::size_of::<Game>(), std::mem::size_of::<Bloon>(),
        std::mem::size_of::<Projectile>(), std::mem::size_of::<Tower>(), std::mem::size_of::<Effect>(), std::mem::size_of::<crate::mod_runtime::Runtime>());
    for towers in [6, 1] {
        let mut g = game();
        g.freeplay_seed = 1;
        let (h, n) = scratch_digests(&mut g, towers, 15_000, 120);
        eprintln!("scratch digest {towers}: {h} over {n} checksums, round {} lives {} popped {}", g.round, g.lives, g.popped);
    }
}

use crate::mod_runtime::{Definition, Runtime};
use serde_json::Value;

fn rhai2(id: &str, source: &str) -> Definition {
    Definition { api: 2, id: id.into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm2(id: &str, text: &str) -> Definition {
    Definition { api: 2, id: id.into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
fn def(g: &Game, name: &str) -> usize { g.tower_defs.iter().position(|(n, _)| n == name).unwrap() }
fn seen<'a>(g: &'a Game, event: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    g.mod_runtime.seen.iter().filter(move |(e, _)| e == event).map(|(_, v)| v)
}
fn tower_data(g: &Game, owner: &str) -> Option<Vec<u8>> {
    g.towers.first()?.mod_data.as_deref()?.iter().find(|s| s.owner == owner).map(|s| s.data.clone())
}

/// Every new event folded into one number, kept on the first tower each step: the Rhai and the
/// Wasm script must see the same events with the same fields.
const FOLD_RHAI: &str = r#"
fn cause(c) { if c == () { return 0; } ["attack", "ability", "damage_over_time", "status", "mod"].index_of(c) }
fn reason(r) { let i = ["popped", "leaked", "removed"].index_of(r); if i < 0 { ["pierce", "expired", "removed"].index_of(r) } else { i } }
fn mix(acc, code, a, b, r) { ((acc ?? 0) * 31 + code + 10 * a + 100 * b + 1000 * (r % 1000)) % 1000003 }
fn on_hit(ctx) { this.acc = mix(this.acc, 1, cause(ctx.event.source.cause), ctx.event.damage, ctx.event.ref); }
fn on_bloon_spawn(ctx) { this.acc = mix(this.acc, 2, 0, 0, ctx.event.ref); [] }
fn on_bloon_layer(ctx) { this.acc = mix(this.acc, 3, 0, 0, ctx.event.ref); [] }
fn on_bloon_gone(ctx) {
    let c = if ctx.event.source == () { 0 } else { cause(ctx.event.source.cause) };
    this.acc = mix(this.acc, 4, reason(ctx.event.reason), c, ctx.event.ref); []
}
fn on_projectile_spawn(ctx) { this.acc = mix(this.acc, 5, 0, 0, ctx.event.ref); [] }
fn on_projectile_end(ctx) { this.acc = mix(this.acc, 6, reason(ctx.event.reason), 0, ctx.event.ref); [] }
fn before_leak(ctx) { this.acc = mix(this.acc, 7, 0, ctx.event.lives.to_int(), ctx.event.ref); }
fn on_tick(ctx) {
    let t = query(#{kind: "tower", limit: 1});
    if t.len() > 0 { let b = blob(8, 0); b.write_le(0, 8, this.acc ?? 0); set_data(t[0], b); }
    []
}"#;
fn fold_wasm() -> String {
    use crate::mod_wasm::test_guest::V;
    let spec = crate::mod_wasm::test_guest::spec("query", vec![("kind", V::S("tower")), ("limit", V::I(1))]);
    let bytes: String = spec.iter().map(|x| format!("\\{x:02x}")).collect();
    format!(r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
        (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{bytes}")
        (global $acc (mut i64) (i64.const 0))
        (func $i (param i32) (result i64) (i64.trunc_f64_s (call $num (local.get 0))))
        (func $mix (param $code i64) (param $a i64) (param $b i64)
            (global.set $acc (i64.rem_s
                (i64.add (i64.add (i64.add (i64.add (i64.mul (global.get $acc) (i64.const 31)) (local.get $code))
                    (i64.mul (local.get $a) (i64.const 10))) (i64.mul (local.get $b) (i64.const 100)))
                    (i64.mul (i64.rem_s (call $i (i32.const 100)) (i64.const 1000)) (i64.const 1000)))
                (i64.const 1000003))))
        (func (export "on_hit") (call $mix (i64.const 1) (call $i (i32.const 160)) (call $i (i32.const 20))))
        (func (export "on_bloon_spawn") (call $mix (i64.const 2) (i64.const 0) (i64.const 0)))
        (func (export "on_bloon_layer") (call $mix (i64.const 3) (i64.const 0) (i64.const 0)))
        (func (export "on_bloon_gone") (call $mix (i64.const 4) (call $i (i32.const 172)) (call $i (i32.const 160))))
        (func (export "on_projectile_spawn") (call $mix (i64.const 5) (i64.const 0) (i64.const 0)))
        (func (export "on_projectile_end") (call $mix (i64.const 6) (call $i (i32.const 172)) (i64.const 0)))
        (func (export "before_leak") (call $mix (i64.const 7) (i64.const 0) (call $i (i32.const 171))))
        (func (export "on_tick")
            (if (i32.gt_s (call $query (i32.const 0) (i32.const {n}) (i32.const 512) (i32.const 1)) (i32.const 0))
                (then (i64.store (i32.const 600) (global.get $acc))
                    (drop (call $set_data (i64.load (i32.const 512)) (i32.const 600) (i32.const 8)))))))"#, n = spec.len())
}

/// Darts, a Corrosive Glue Gunner (damage over time) sold midway, a Bomb Shooter, rounds with
/// leaks: the Rhai and Wasm scripts agree every step, and the lifecycle events are exact.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_events_agree_in_rhai_and_wasm_and_are_exact() {
    let mut g = game();
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(vec![rhai2("rhai", FOLD_RHAI), wasm2("wasm", &fold_wasm())]);
    let len = g.track.length();
    let dart = { let d = def(&g, "DartMonkey"); place_near(&mut g, d, len * 0.2) };
    let glue = { let d = def(&g, "GlueGunner"); place_near(&mut g, d, len * 0.3) };
    let glue_id = g.towers[glue].id;
    { let d = def(&g, "BombShooter"); place_near(&mut g, d, len * 0.45) };
    assert!(g.upgrade(glue, 0) && g.upgrade(glue, 0), "Corrosive Glue");
    let _ = dart;
    let (mut sold_at, mut differ, mut compared) = (None, 0, 0);
    for s in 0..9000 {
        if !g.round_active && !g.game_over && g.round < 12 {
            g.start_round();
        }
        // Sold while its Corrosive Glue is still on a bloon.
        let glued = g.bloons.iter().any(|b| b.effects.iter().any(|e| e.owner == glue_id && matches!(e.kind, EffectKind::Dot { .. }) && e.frames_left > 120.0));
        if sold_at.is_none() && glued {
            let i = g.towers.iter().position(|t| t.id == glue_id).unwrap();
            g.sell(i);
            sold_at = Some(g.mod_runtime.seen.len());
        }
        // Leaks: bloons near the exit, past every tower.
        if s == 5000 {
            for k in 0..8 { g.spawn(g.by_name[if k % 2 == 0 { "Pink" } else { "Black" }], len * 0.97 + k as f32); }
        }
        g.step();
        let (a, b) = (tower_data(&g, "rhai"), tower_data(&g, "wasm"));
        if a.is_some() { compared += 1; }
        differ += (a != b) as u32;
    }
    assert!(g.mod_runtime.v2 && g.mod_runtime.notify == 127, "both scripts still running");
    assert_eq!(differ, 0, "Rhai and Wasm saw different events ({compared} steps compared)");
    let count = |e| seen(&g, e).count();
    eprintln!("events: hit {} spawn {} layer {} gone {} pspawn {} pend {} leak {} lives {}", count("on_hit"), count("on_bloon_spawn"), count("on_bloon_layer"),
        count("on_bloon_gone"), count("on_projectile_spawn"), count("on_projectile_end"), count("before_leak"), g.lives);
    for e in ["on_hit", "on_bloon_spawn", "on_bloon_layer", "on_bloon_gone", "on_projectile_spawn", "on_projectile_end", "before_leak"] {
        assert!(count(e) > 0, "{e}");
    }
    // Bloons: one spawn each, before any layer change, at most one gone, nothing after it.
    let (mut spawned, mut gone) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let mut reasons = std::collections::BTreeSet::new();
    for (e, v) in &g.mod_runtime.seen {
        let id = v["id"].as_u64().unwrap_or(0);
        match e.as_str() {
            "on_bloon_spawn" => assert!(spawned.insert(id), "spawned twice: {v}"),
            // (A degrade gets a new layer, a regrowth a new bloon type.)
            "on_bloon_layer" => assert!(spawned.contains(&id) && !gone.contains(&id) && (v["layer"] != v["from_layer"] || v["bloon"] != v["from_bloon"]), "{v}"),
            "on_bloon_gone" => { assert!(spawned.contains(&id) && gone.insert(id), "{v}"); reasons.insert(v["reason"].as_str().unwrap().to_owned()); }
            _ => {}
        }
    }
    for b in &g.bloons {
        assert!(spawned.contains(&b.id) && !gone.contains(&b.id), "listed bloon {}", b.id);
    }
    assert!(reasons.contains("popped") && reasons.contains("leaked"), "{reasons:?}");
    // Projectiles: each spawned once and ended once, after its spawn; the listed ones not ended.
    let (mut made, mut ended) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let mut why = std::collections::BTreeMap::new();
    for (e, v) in &g.mod_runtime.seen {
        let id = v["id"].as_u64().unwrap_or(0);
        match e.as_str() {
            "on_projectile_spawn" => assert!(made.insert(id), "{v}"),
            "on_projectile_end" => { assert!(made.contains(&id) && ended.insert(id), "{v}"); *why.entry(v["reason"].as_str().unwrap().to_owned()).or_insert(0) += 1; }
            _ => {}
        }
    }
    for p in &g.projectiles {
        assert!(made.contains(&p.uid) && !ended.contains(&p.uid), "listed projectile {}", p.uid);
    }
    assert_eq!(made.len(), g.next_uid as usize, "every projectile made");
    assert!(why.contains_key("pierce") && why.contains_key("expired"), "{why:?}");
    assert!(g.mod_events.unrecorded.is_empty(), "removed without an End: {:?}", g.mod_events.unrecorded);
    // Damage over time from the sold Glue Gunner still names it.
    let after = &g.mod_runtime.seen[sold_at.unwrap()..];
    let dot = after.iter().find(|(e, v)| e == "on_hit" && v["source"]["cause"] == "damage_over_time" && v["source"]["definition"] == "GlueGunner");
    let dot = dot.expect("a Corrosive Glue tick after the sale");
    assert_eq!(dot.1["source"]["attacker"].as_i64(), Some(crate::mod_refs::make(crate::mod_refs::TOWER, glue_id)));
    assert!(seen(&g, "on_hit").any(|v| v["status_only"] == true), "glue's zero-damage hits");
    assert!(seen(&g, "on_hit").all(|v| v["source"]["cause"] != "attack" || v["source"]["definition"] != ""), "attacks know their tower");
}

/// A mod's `damage` (cause "mod", its tag) and an ability's own attack (cause "ability").
const ZAP_RHAI: &str = r#"
fn on_tick(ctx) {
    if ctx.tick % 30 == 0 { let b = query(#{kind: "bloon", limit: 1}); if b.len() > 0 { damage(b[0], 1, "zap", 0); } }
    []
}
fn on_hit(ctx) { }"#;

#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_ability_and_mod_damage_report_their_cause() {
    let mut g = game();
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(vec![rhai2("zap", ZAP_RHAI)]);
    let len = g.track.length();
    let t = { let d = def(&g, "SuperMonkey"); place_near(&mut g, d, len * 0.3) };
    g.towers[t].tiers = [0, 4, 0];
    g.sync_abilities(t);
    g.towers[t].ability_cd.clear();
    let names: Vec<String> = g.tier(t).map(|tr| tr.abilities.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
    g.start_round();
    for k in 0..20 { g.spawn(g.by_name["Ceramic"], len * 0.25 + k as f32 * 4.0); }
    g.step();
    g.sync_abilities(t);
    g.towers[t].ability_cd.clear();
    assert!(names.iter().any(|n| g.activate_ability(n)), "{names:?} round_active {}", g.round_active);
    for _ in 0..600 { g.step(); }
    let hits: Vec<&Value> = seen(&g, "on_hit").collect();
    let ability = hits.iter().filter(|v| v["source"]["cause"] == "ability" && v["source"]["definition"] == "SuperMonkey").count();
    assert!(ability > 0, "an ability hit among {}", hits.len());
    let zap = hits.iter().find(|v| v["tag"] == "zap").expect("the mod's damage");
    assert_eq!(zap["source"]["cause"], "mod");
    assert!(hits.iter().all(|v| (v["tag"] == "zap") == (v["source"]["cause"] == "mod")), "only the mod's hits are its");
}

/// `tools/mod_examples/leak-insurance` (build it first): pops bank points (at most 10) that a leak
/// spends before lives, a leak costs at most 10 lives and pays $25; the same run twice gives the
/// same checksums.
#[test]
#[ignore = "needs the built leak-insurance example and locally extracted game data"]
fn mod_leak_insurance_example_banks_caps_and_pays() {
    let path = std::env::var("RTD6_LEAK_INSURANCE_WASM").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"),
        "/../tools/mod_examples/leak-insurance/target/wasm32-unknown-unknown/release/leak_insurance.wasm").into());
    let bytes = std::sync::Arc::new(std::fs::read(&path).expect("build tools/mod_examples/leak-insurance first"));
    let run = |with: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        if with {
            g.mod_runtime = Runtime::new(vec![Definition { api: 2, id: "leak-insurance:insurance".into(), source: String::new(), tick_interval: 1,
                module: String::new(), digest: String::new(), bytes: bytes.clone() }]);
        }
        let len = g.track.length();
        for (name, at) in [("TackShooter", 0.3), ("DartMonkey", 0.2), ("DartMonkey", 0.4)] { let d = def(&g, name); place_near(&mut g, d, len * at); }
        let mut leaks = Vec::<(u64, f64, f64)>::new();
        let mut h = blake3::Hasher::new();
        for s in 0..4000 {
            if !g.round_active && !g.game_over && g.round < 8 { g.start_round(); }
            // A Ceramic (104 lives) leaks at 1500 and 3000, four Pinks at 1700.
            if s == 1500 || s == 3000 { g.spawn(g.by_name["Ceramic"], len * 0.99); }
            if s == 1700 { for k in 0..4 { g.spawn(g.by_name["Pink"], len * 0.99 - k as f32 * 3.0); } }
            let (lives, cash) = (g.lives, g.cash);
            g.step();
            if g.lives != lives || g.cash != cash { leaks.push((s, lives - g.lives, g.cash - cash)); }
            if s % 100 == 0 { h.update(&g.coop_digest()); }
        }
        (g.lives, leaks, h.finalize())
    };
    let (plain_lives, plain, _) = run(false);
    let (lives, with, digest) = run(true);
    eprintln!("insurance: lives {lives} (without {plain_lives}), steps {with:?} (without {plain:?})");
    assert!(lives > plain_lives, "insured lives {lives} vs {plain_lives}");
    // The lives and cash that changed in the 200 steps after a Ceramic is placed at the exit.
    let window = |l: &[(u64, f64, f64)], from: u64| l.iter().filter(|x| (from..from + 200).contains(&x.0)).fold((0.0, 0.0), |a, x| (a.0 + x.1, a.1 + x.2));
    assert!(window(&plain, 1500).0 > 100.0, "without the mod the Ceramic costs its 104");
    assert!(window(&with, 1500).0 <= 10.0 && window(&with, 3000).0 <= 10.0, "at most 10, less the banked points: {with:?}");
    assert!(window(&with, 1500).0 < 10.0 || window(&with, 3000).0 < 10.0, "banked points paid for some: {with:?}");
    assert_eq!(window(&with, 1500).1 - window(&plain, 1500).1, 25.0, "the claim");
    assert_eq!(run(true).2, digest, "deterministic");
}

/// A regrowth (kind changes in place, same layerId) is an `on_bloon_layer`.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_regrowth_is_a_layer_event() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("watch", "fn on_bloon_layer(ctx) { [] }")]);
    let pink = g.by_name["PinkRegrow"];
    g.spawn_on(pink, 50.0, 0);
    let id = g.bloons[0].id;
    g.mod_drain_events();
    let hp = g.bloons[0].hp;
    g.damage(0, hp, &mut Vec::new());
    g.mod_drain_events();
    g.bloons[0].dist = 50.0;
    // (A step begins: the child isn't new any more.)
    g.step_first_id = g.next_id;
    for _ in 0..(3 * 60 + 2) {
        g.regrow();
    }
    g.mod_drain_events();
    let layers: Vec<(String, String)> = seen(&g, "on_bloon_layer").filter(|v| v["id"] == id)
        .map(|v| (v["from_bloon"].as_str().unwrap().to_owned(), v["bloon"].as_str().unwrap().to_owned())).collect();
    assert_eq!(layers, [("PinkRegrow".to_owned(), "YellowRegrow".to_owned()), ("YellowRegrow".to_owned(), "PinkRegrow".to_owned())]);
}

/// Rhai's `before_leak` decisions: `#{lives: 1}`, then `#{cancel: true}`, then nothing. After
/// them the game's own Mana Shield (none here), then lives.
const LEAK_RHAI: &str = r#"
fn before_leak(ctx) { this.n = (this.n ?? 0) + 1; if this.n == 1 { #{lives: 1} } else if this.n == 2 { #{cancel: true} } else { () } }
"#;

#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_rhai_leak_decisions_then_native_shield() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("leak", LEAK_RHAI)]);
    let len = g.track.length();
    g.start_round();
    g.bloons.clear();
    g.pending.clear();
    g.shield = 0.0;
    let mut lost = Vec::new();
    for k in 0..2 {
        g.spawn(g.by_name["Ceramic"], len * 0.995);
        g.took_leak_damage = false;
        let (lives, took) = (g.lives, g.took_leak_damage);
        for _ in 0..120 { g.step(); }
        lost.push((lives - g.lives, took, g.took_leak_damage, k));
    }
    assert_eq!(lost[0].0, 1.0, "#{{lives: 1}}: {lost:?}");
    assert_eq!(lost[1].0, 0.0, "cancel: {lost:?}");
    assert!(!lost[1].2, "a cancelled leak takes no leak damage: {lost:?}");
    assert_eq!(seen(&g, "before_leak").count(), 2);
    // A native Mana Shield (as Monkey Knowledge gives) holds the next leak after `before_leak`.
    g.shield = 500.0;
    let (lives, rbe) = (g.lives, g.rbe[g.by_name["Ceramic"]] as f32);
    g.took_leak_damage = false;
    g.spawn(g.by_name["Ceramic"], len * 0.995);
    for _ in 0..120 { g.step(); }
    assert_eq!((g.lives, g.shield, g.took_leak_damage), (lives, 500.0 - rbe, true), "the shield holds the leak: no lives, leak damage taken");
}

/// What an ability's projectile emits outside a hit (First Strike's missile arriving) keeps its
/// source's cause.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_ability_projectile_children_report_ability() {
    let mut g = game();
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(vec![rhai2("hits", "fn on_hit(ctx) { }")]);
    let len = g.track.length();
    let d = def(&g, "MonkeySub");
    let c = g.track.pos(len * 0.3);
    assert!(g.place_at(d, [c[0], c[1] + 24.0], false));
    let t = g.towers.len() - 1;
    g.towers[t].tiers = [0, 4, 0];
    g.sync_abilities(t);
    g.start_round();
    g.spawn(g.by_name["Bfb"], len * 0.1);
    g.step();
    g.sync_abilities(t);
    g.towers[t].ability_cd.clear();
    let names: Vec<String> = g.tier(t).map(|tr| tr.abilities.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
    assert!(names.iter().any(|n| g.activate_ability(n)), "{names:?}");
    let mut by = std::collections::BTreeMap::<(String, &str), u32>::new();
    let mut mark = 0;
    for _ in 0..900 {
        g.step();
        for p in g.projectiles.iter().filter(|p| p.uid >= mark) {
            let cause = g.mod_events.sources.get(p.mod_src as usize).map_or(0, |s| s.cause);
            *by.entry((p.spec.pid.clone(), crate::mod_events::CAUSES[cause as usize])).or_default() += 1;
        }
        mark = g.next_uid;
    }
    // The missile's arrival hit and blast; the Sub's own Ballistic Missile stays an attack.
    for child in ["SingleTarget", "Explosion"] {
        assert!(by.contains_key(&(child.into(), "ability")) && !by.contains_key(&(child.into(), "attack")), "{child}: {by:?}");
    }
    assert!(by.contains_key(&("MissileExplosion".into(), "attack")), "{by:?}");
}

/// `bloon.properties` and the named bits, read the same by Rhai and Wasm, are what native
/// immunity checks (`Bloon::properties`) plus `query`'s bits: a Zebra is black and white, a DDT
/// lead and black, a Golden Bloon its variant's, a Dreadbloon lead (game data, `bloonProperties`).
const PROPS_RHAI: &str = r#"
fn on_bloon_spawn(ctx) {
    let r = ctx.event.ref;
    let p = get(r, "bloon.properties").to_int();
    let b = blob(3, 0);
    b[0] = p % 256; b[1] = p / 256;
    b[2] = get(r, "bloon.zebra").to_int() + 2 * get(r, "bloon.lead").to_int() + 4 * get(r, "bloon.frozen").to_int();
    set_data(r, b);
    []
}"#;
const PROPS_WAT: &str = r#"(module
    (import "rtd6" "num" (func $num (param i32) (result f64)))
    (import "rtd6" "field" (func $field (param i32 i32) (result i32)))
    (import "rtd6" "entity_get" (func $get (param i64 i32) (result f64)))
    (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
    (memory (export "memory") 1)
    (data (i32.const 0) "event.ref")
    (data (i32.const 16) "bloon.properties")
    (data (i32.const 32) "bloon.zebra")
    (data (i32.const 48) "bloon.lead")
    (data (i32.const 64) "bloon.frozen")
    (func $f (param $r i64) (param $p i32) (param $n i32) (result i32) (i32.trunc_f64_s (call $get (local.get $r) (call $field (local.get $p) (local.get $n)))))
    (func (export "on_bloon_spawn") (local $r i64) (local $p i32)
        (local.set $r (i64.trunc_f64_s (call $num (call $field (i32.const 0) (i32.const 9)))))
        (local.set $p (call $f (local.get $r) (i32.const 16) (i32.const 16)))
        (i32.store8 (i32.const 100) (local.get $p))
        (i32.store8 (i32.const 101) (i32.shr_u (local.get $p) (i32.const 8)))
        (i32.store8 (i32.const 102) (i32.add (call $f (local.get $r) (i32.const 32) (i32.const 11))
            (i32.add (i32.mul (i32.const 2) (call $f (local.get $r) (i32.const 48) (i32.const 10)))
                (i32.mul (i32.const 4) (call $f (local.get $r) (i32.const 64) (i32.const 12))))))
        (drop (call $set_data (local.get $r) (i32.const 100) (i32.const 3)))))"#;

#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_bloon_properties_are_the_native_bits() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("rhai", PROPS_RHAI), wasm2("wasm", PROPS_WAT)]);
    let len = g.track.length();
    let want = [("Red", 0), ("Lead", 1), ("Black", 2), ("White", 4), ("Zebra", 6), ("Purple", 8), ("LeadCamo", 1 | 32),
        ("LeadRegrowFortified", 1 | 64 | 128), ("Ceramic", 0), ("Moab", 256), ("Ddt", 3 | 256), ("DdtCamo", 3 | 32 | 256),
        ("Golden", 0), ("GoldenLead", 1), ("GoldenLeadPurple", 9), ("GoldenLeadPurpleZebra", 15), ("Dreadbloon1", 1 | 256)];
    for (k, (name, _)) in want.iter().enumerate() {
        g.spawn(g.by_name[*name], len * 0.05 + k as f32);
    }
    g.step();
    assert_eq!(g.bloons.len(), want.len());
    for b in &g.bloons {
        let name = g.mod_bloon_name(b.kind);
        let expect = want.iter().find(|w| w.0 == name).unwrap().1;
        let bits = crate::mod_refs::bloon_bits(&g, g.bloons.iter().position(|x| x.id == b.id).unwrap());
        assert_eq!(bits, expect, "{name}");
        assert_eq!(bits & 31, b.properties(&g.defs[b.kind]), "{name}: the native bits");
        let named = (bits & 6 == 6) as u8 + 2 * (bits & 1) as u8 + 4 * (bits & 16 != 0) as u8;
        for owner in ["rhai", "wasm"] {
            let data = b.mod_data.as_deref().and_then(|s| s.iter().find(|s| s.owner == owner)).map(|s| s.data.clone());
            assert_eq!(data, Some(vec![(bits % 256) as u8, (bits / 256) as u8, named]), "{owner} {name}");
        }
    }
}

/// Every projectile removal goes through `Projectiles` with an `End`, every bloon is made by
/// `spawn_at` (`Birth`), every leak by `bloon_leaks`: across many towers (pickups collected and
/// left to expire, lightning, spikes cleared at round end, sub-towers, a sale) each projectile has
/// one spawn and one recorded end, each bloon one spawn and at most one gone, and each leak one
/// `before_leak` and one "leaked". Prints the removal sites reached (source lines).
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_every_removal_birth_and_leak_is_one_event() {
    let mut g = game();
    g.freeplay_seed = 1;
    let watch = r#"(module
        (func (export "on_bloon_spawn")) (func (export "on_bloon_layer")) (func (export "on_bloon_gone"))
        (func (export "on_projectile_spawn")) (func (export "on_projectile_end")) (func (export "before_leak")))"#;
    g.mod_runtime = Runtime::new(vec![wasm2("watch", watch)]);
    let len = g.track.length();
    let setups: [(&str, &[usize]); 18] = [("SniperMonkey", &[]), ("Druid", &[0, 0]), ("SpikeFactory", &[]), ("BananaFarm", &[0, 0]),
        ("NinjaMonkey", &[]), ("Alchemist", &[0, 0]), ("BeastHandler", &[0, 0, 0]), ("WizardMonkey", &[2, 2]), ("TackShooter", &[]),
        ("BoomerangMonkey", &[]), ("IceMonkey", &[]), ("MortarMonkey", &[]), ("EngineerMonkey", &[0]), ("HeliPilot", &[]),
        ("Mermonkey", &[]), ("GlueGunner", &[0, 0]), ("Corvus", &[]), ("BombShooter", &[0, 0])];
    g.lives = 1e6;
    let mut placed = Vec::new();
    'tower: for (k, (name, path)) in setups.iter().enumerate() {
        let d = def(&g, name);
        let c = g.track.pos(len * (0.08 + 0.05 * k as f32));
        for r in [24.0f32, 34.0, 44.0, 60.0, 80.0, 100.0, 130.0] {
            for a in 0..24 {
                let a = a as f32 / 24.0 * std::f32::consts::TAU;
                if g.place(d, [c[0] + r * a.cos(), c[1] + r * a.sin()]) {
                    let t = g.towers.iter().rposition(|t| t.sub.is_none()).unwrap();
                    for &p in path.iter() { g.upgrade(t, p); }
                    placed.push((name.to_string(), g.towers[t].id));
                    continue 'tower;
                }
            }
        }
        eprintln!("no spot for {name}");
    }
    for s in 0..9000 {
        if !g.round_active && !g.game_over && g.round < 15 { g.start_round(); }
        if s % 400 == 200 {
            let at: Vec<[f32; 2]> = g.projectiles.iter().filter(|p| p.spec.cash.is_some()).map(|p| p.pos).take(3).collect();
            for p in at { g.collect_cash(p); }
        }
        if s == 6000 {
            if let Some(i) = g.towers.iter().position(|t| t.id == placed[0].1) { g.sell(i); }
        }
        if s % 1500 == 700 {
            for k in 0..6 { g.spawn(g.by_name[if k % 2 == 0 { "Pink" } else { "Zebra" }], len * 0.985 + k as f32); }
        }
        g.step();
    }
    assert!(g.mod_runtime.active(), "the watcher still runs");
    let sites: Vec<(u32, usize)> = g.projectiles.sites.iter().map(|(&l, &n)| (l, n)).collect();
    eprintln!("towers {placed:?}\nremoval sites reached (game.rs line, ends): {sites:?}");
    assert!(g.mod_events.unrecorded.is_empty(), "removed without an End: {:?}", g.mod_events.unrecorded);
    let (mut made, mut ended) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let (mut born, mut gone) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let (mut leaks, mut leaked) = (0, 0);
    let mut why = std::collections::BTreeMap::<String, u32>::new();
    for (e, v) in &g.mod_runtime.seen {
        let id = v["id"].as_u64().unwrap_or(0);
        match e.as_str() {
            "on_projectile_spawn" => assert!(made.insert(id), "spawned twice: {v}"),
            "on_projectile_end" => {
                assert!(made.contains(&id) && ended.insert(id), "ended twice or before its spawn: {v}");
                *why.entry(v["reason"].as_str().unwrap().into()).or_default() += 1;
            }
            "on_bloon_spawn" => assert!(born.insert(id), "spawned twice: {v}"),
            "on_bloon_layer" => assert!(born.contains(&id) && !gone.contains(&id), "{v}"),
            "on_bloon_gone" => {
                assert!(born.contains(&id) && gone.insert(id), "gone twice or unborn: {v}");
                leaked += (v["reason"] == "leaked") as u32;
            }
            "before_leak" => leaks += 1,
            _ => {}
        }
    }
    assert_eq!(made.len() as u64, g.next_uid, "every projectile made has a spawn");
    for p in g.projectiles.iter() { assert!(made.contains(&p.uid) && !ended.contains(&p.uid), "listed projectile {}", p.uid); }
    assert_eq!(made.len(), ended.len() + g.projectiles.len(), "every other projectile ended once");
    for b in &g.bloons { assert!(born.contains(&b.id) && !gone.contains(&b.id), "listed bloon {}", b.id); }
    assert!(leaks > 0 && leaks == leaked, "one before_leak per leak: {leaks} vs {leaked}");
    eprintln!("projectiles {} ({why:?}), bloons {} ({} gone), leaks {leaks}", made.len(), born.len(), gone.len());
    assert!(sites.len() >= 7, "removal sites reached: {sites:?}");
}

/// No mods: 17 towers (lightning, pickups collected and left, spikes, sub-towers, a hero) and a
/// sale, leaks; the `coop_digest`s of 9000 steps hashed together, to compare across commits.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_free_many_towers_digest() {
    let mut g = game();
    g.freeplay_seed = 1;
    g.lives = 1e6;
    let len = g.track.length();
    let setups: [(&str, &[usize]); 18] = [("SniperMonkey", &[]), ("Druid", &[0, 0]), ("SpikeFactory", &[]), ("BananaFarm", &[0, 0]),
        ("NinjaMonkey", &[]), ("Alchemist", &[0, 0]), ("BeastHandler", &[0, 0, 0]), ("WizardMonkey", &[2, 2]), ("TackShooter", &[]),
        ("BoomerangMonkey", &[]), ("IceMonkey", &[]), ("MortarMonkey", &[]), ("EngineerMonkey", &[0]), ("HeliPilot", &[]),
        ("Mermonkey", &[]), ("GlueGunner", &[0, 0]), ("Corvus", &[]), ("BombShooter", &[0, 0])];
    let mut placed = Vec::new();
    'tower: for (k, (name, path)) in setups.iter().enumerate() {
        let d = g.tower_defs.iter().position(|(n, _)| n == name).unwrap();
        let c = g.track.pos(len * (0.08 + 0.05 * k as f32));
        for r in [24.0f32, 34.0, 44.0, 60.0, 80.0, 100.0, 130.0] {
            for a in 0..24 {
                let a = a as f32 / 24.0 * std::f32::consts::TAU;
                if g.place(d, [c[0] + r * a.cos(), c[1] + r * a.sin()]) {
                    let t = g.towers.iter().rposition(|t| t.sub.is_none()).unwrap();
                    for &p in path.iter() { g.upgrade(t, p); }
                    placed.push(g.towers[t].id);
                    continue 'tower;
                }
            }
        }
    }
    let mut h = blake3::Hasher::new();
    for s in 0..9000 {
        if !g.round_active && !g.game_over && g.round < 15 { g.start_round(); }
        if s % 400 == 200 {
            let at: Vec<[f32; 2]> = g.projectiles.iter().filter(|p| p.spec.cash.is_some()).map(|p| p.pos).take(3).collect();
            for p in at { g.collect_cash(p); }
        }
        if s == 6000 {
            if let Some(i) = g.towers.iter().position(|t| t.id == placed[0]) { g.sell(i); }
        }
        if s % 1500 == 700 {
            for k in 0..6 { g.spawn(g.by_name[if k % 2 == 0 { "Pink" } else { "Zebra" }], len * 0.985 + k as f32); }
        }
        g.step();
        if s % 60 == 0 { h.update(&g.coop_digest()); }
    }
    eprintln!("many towers digest: {} towers {} round {} popped {} next_uid {}", h.finalize(), placed.len(), g.round, g.popped, g.next_uid);
}

/// Mod shaders' data calls (`shader_write` / `shader_texel` / `shader_dirty` / `shader_uniform`):
/// statuses from the manifest and the call only, the bytes in the staging copy, and nothing in
/// the co-op checksum: a game whose staging the renderer has drained (or that has none to write
/// to) checksums the same.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_shader_data_is_presentation_only() {
    const SRC: &str = r#"
fn on_tick(ctx) {
    let r = [shader_texel("glow", 1, 10, 20, 30, 255), shader_texel("glow", 99, 0, 0, 0, 0), shader_texel("nope", 0, 1, 1, 1, 1),
             shader_dirty("glow", 1, 1), shader_dirty("glow"), shader_dirty("glow", 7, 2),
             shader_uniform("Glow", [0.5, 1, 0, 1]), shader_uniform("Glow", [1.0, 2.0]), shader_write("glow", 28, blob(4, 7))];
    this.got = r; []
}"#;
    let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "glow", "name": "Glow", "targets": {},
        "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
    let run = |with_data: bool, drain: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        let decls = if with_data { vec![decl.clone()] } else { Vec::new() };
        g.mod_shader_data = crate::mod_shaders::staging(&decls);
        g.mod_shaders = std::sync::Arc::new(decls);
        g.mod_runtime = Runtime::new(vec![rhai2("glow:s", SRC)]);
        let mut h = blake3::Hasher::new();
        for _ in 0..120 {
            g.step();
            if drain { if let Ok(mut s) = g.mod_shader_data.lock() { for m in s.mods.values_mut() { for t in &mut m.tex { t.dirty = None; t.bytes.fill(0); } } } }
            h.update(&g.coop_digest());
        }
        (h.finalize(), g)
    };
    let (a, g) = run(true, false);
    let (b, _) = run(true, true);
    assert_eq!(a, b, "the staging copy is not in the checksum");
    let s = g.mod_shader_data.lock().unwrap();
    let m = &s.mods["glow"];
    assert_eq!(&m.tex[0].bytes[4..8], &[10, 20, 30, 255]);
    assert_eq!(&m.tex[0].bytes[28..32], &[7, 7, 7, 7]);
    assert_eq!(m.tex[0].dirty, Some((0, 7)), "marks merge into one covering range");
    assert_eq!(m.uniforms[0], [0.5, 1.0, 0.0, 1.0]);
    drop(s);
    // Statuses: done, out of range, unknown name, marks (the last past the end), a bad uniform.
    let got = g.mod_runtime.debug_state("glow:s");
    assert!(got.contains("[0, 2, 2, 0, 0, 2, 0, 2, 0]"), "{got}");
}

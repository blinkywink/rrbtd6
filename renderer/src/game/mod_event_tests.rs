//! Mod API 2 stage C (`docs/dev/research/mod-api-v2.md` section 2): events, source snapshots
//! and the mod shield, in a real game.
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
    let mut spec = Vec::new();
    crate::mod_wasm::encode(&serde_json::json!({"kind": "tower", "limit": 1}), &mut spec);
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

/// `tools/mod_examples/leak-insurance` (build it first): pops build the mod shield (at most 10),
/// a leak costs at most 10 lives and pays $25; the same run twice gives the same checksums.
#[test]
#[ignore = "needs the built leak-insurance example and locally extracted game data"]
fn mod_leak_insurance_example_shields_caps_and_pays() {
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
        let (mut top, mut leaks) = (0.0f64, Vec::<(u64, f64, f64)>::new());
        let mut h = blake3::Hasher::new();
        for s in 0..4000 {
            if !g.round_active && !g.game_over && g.round < 8 { g.start_round(); }
            // A Ceramic (104 lives) leaks at 1500 and 3000, four Pinks at 1700.
            if s == 1500 || s == 3000 { g.spawn(g.by_name["Ceramic"], len * 0.99); }
            if s == 1700 { for k in 0..4 { g.spawn(g.by_name["Pink"], len * 0.99 - k as f32 * 3.0); } }
            let (lives, cash) = (g.lives, g.cash);
            g.step();
            top = top.max(g.mod_events.shield);
            if g.lives != lives { leaks.push((s, lives - g.lives, g.cash - cash)); }
            if s % 100 == 0 { h.update(&g.coop_digest()); }
        }
        (g.lives, top, leaks, g.mod_events.shield, h.finalize())
    };
    let (plain_lives, plain_top, plain_leaks, _, _) = run(false);
    let (lives, top, leaks, shield, digest) = run(true);
    eprintln!("insurance: lives {lives} (without {plain_lives}), top shield {top}, shield {shield}, leaks {leaks:?} (without {plain_leaks:?})");
    assert_eq!(plain_top, 0.0);
    assert!(top > 0.0 && top <= 10.0, "pops build the shield, up to 10: {top}");
    assert!(lives > plain_lives, "insured lives {lives} vs {plain_lives}");
    let at = |l: &[(u64, f64, f64)], s: u64| l.iter().find(|x| x.0 == s).copied().unwrap_or_else(|| panic!("a leak at {s}: {l:?}"));
    assert!(at(&plain_leaks, 1500).1 > 100.0, "without the mod the Ceramic costs its 104");
    assert!(at(&leaks, 1500).1 <= 10.0 && at(&leaks, 3000).1 <= 10.0, "at most 10, less what the shield holds");
    assert_eq!(at(&leaks, 1500).2 - at(&plain_leaks, 1500).2, 25.0, "the claim");
    assert_eq!(run(true).4, digest, "deterministic");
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

/// Rhai's `before_leak` decisions and `shield`: `#{lives: 1}`, then `#{cancel: true}`; the shield
/// stops at its cap and a negative amount takes it to 0.
const LEAK_RHAI: &str = r#"
fn before_leak(ctx) { this.n = (this.n ?? 0) + 1; if this.n == 1 { #{lives: 1} } else { #{cancel: true} } }
fn on_tick(ctx) {
    if ctx.tick == 10 || ctx.tick == 11 { shield(3, 5); }
    if ctx.tick == 30 { shield(-10, 5); }
    if ctx.tick == 20 { [#{op: "cash", amount: shield() * 1000.0}] } else { [] }
}"#;

#[test]
#[ignore = "requires locally extracted game data"]
fn mod_v2_rhai_leak_decisions_and_shield() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("leak", LEAK_RHAI)]);
    let len = g.track.length();
    g.start_round();
    g.bloons.clear();
    g.pending.clear();
    let cash = g.cash;
    for _ in 0..25 { g.step(); }
    assert_eq!(g.mod_events.shield, 5.0, "two shield(3, 5): capped at 5");
    assert!((5000.0..5500.0).contains(&(g.cash - cash)), "shield() read 5 (plus the round bonus): {}", g.cash - cash);
    for _ in 0..10 { g.step(); }
    assert_eq!(g.mod_events.shield, 0.0, "shield(-10, 5)");
    let mut lost = Vec::new();
    for k in 0..2 {
        g.spawn(g.by_name["Ceramic"], len * 0.995);
        let (lives, took) = (g.lives, g.took_leak_damage);
        for _ in 0..120 { g.step(); }
        lost.push((lives - g.lives, took, g.took_leak_damage, k));
    }
    assert_eq!(lost[0].0, 1.0, "#{{lives: 1}}: {lost:?}");
    assert_eq!(lost[1].0, 0.0, "cancel: {lost:?}");
    assert_eq!(seen(&g, "before_leak").count(), 2);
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

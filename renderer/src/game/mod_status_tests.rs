//! Mod API 2 stage D (`docs/dev/research/mod-api-v2.md` section 3): engine-tracked statuses.
use super::tests_support::{game, place_near};
use super::*;

/// A scratch game without mods around support towers (a Jungle Drums Village, a Berserker Brew
/// Alchemist) buffing their neighbours: every `every`th step's `coop_digest`, hashed together.
pub(crate) fn support_digests(g: &mut Game, steps: u64, every: u64) -> (blake3::Hash, usize) {
    let def = |g: &Game, n: &str| g.tower_defs.iter().position(|(name, _)| name == n).unwrap();
    let len = g.track.length();
    let mut placed = Vec::new();
    for (name, at) in [("MonkeyVillage", 0.3), ("DartMonkey", 0.29), ("Alchemist", 0.31), ("SniperMonkey", 0.33), ("BoomerangMonkey", 0.27), ("NinjaMonkey", 0.32)] {
        let d = def(g, name);
        let t = place_near(g, d, len * at);
        placed.push(g.towers[t].id);
    }
    let mut h = blake3::Hasher::new();
    let (mut n, mut drums, mut brewed) = (0, false, false);
    for s in 0..steps {
        if !g.round_active && !g.game_over && g.round < 30 {
            g.start_round();
        }
        if s == 1500 {
            for (t, path) in [(0, 0), (0, 0), (0, 1), (2, 0), (2, 0), (2, 0), (1, 0), (3, 1), (4, 0)] {
                if let Some(i) = g.towers.iter().position(|x| x.id == placed[t]) {
                    g.upgrade(i, path);
                }
            }
        }
        g.step();
        if let Some(i) = g.towers.iter().position(|x| x.id == placed[1]) {
            drums |= g.buffs.get(i).is_some_and(|b| b.rate_mult < 1.0);
        }
        brewed |= g.buffs.iter().any(|b| !b.brew_up.is_empty() || b.damage_add != 0.0);
        if s % every == 0 {
            h.update(&g.coop_digest());
            n += 1;
        }
    }
    assert!(drums && brewed, "the supports buff their neighbours: drums {drums}, brew {brewed}");
    (h.finalize(), n)
}

/// Prints the no-mod digests of the scratch games, to compare across commits (stage D keeps them).
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_free_support_game_digest() {
    eprintln!("sizes: Game {} Bloon {} Projectile {} Tower {} Effect {} Buff {} Runtime {}", std::mem::size_of::<Game>(), std::mem::size_of::<Bloon>(),
        std::mem::size_of::<Projectile>(), std::mem::size_of::<Tower>(), std::mem::size_of::<Effect>(), std::mem::size_of::<Buff>(),
        std::mem::size_of::<crate::mod_runtime::Runtime>());
    let mut g = game();
    g.freeplay_seed = 1;
    let (h, n) = support_digests(&mut g, 12_000, 120);
    eprintln!("support digest: {h} over {n} checksums, round {} lives {} popped {} towers {:?}", g.round, g.lives, g.popped,
        g.towers.iter().map(|t| (t.tiers, t.pops)).collect::<Vec<_>>());
    for towers in [6, 1] {
        let mut g = game();
        g.freeplay_seed = 1;
        let (h, n) = super::mod_event_tests::scratch_digests(&mut g, towers, 15_000, 120);
        eprintln!("scratch digest {towers}: {h} over {n} checksums, round {} lives {} popped {}", g.round, g.lives, g.popped);
    }
}

use crate::mod_refs::{self as m, Api, Call};
use crate::mod_runtime::{Definition, Runtime};
use crate::mod_status as st;
use serde_json::{json, Value};

fn rhai2(id: &str, source: &str) -> Definition {
    Definition { api: 2, id: id.into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm2(id: &str, text: &str) -> Definition {
    Definition { api: 2, id: id.into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
use crate::mod_wasm::test_guest::{spec, V};
/// Bytes escaped for a WAT data string, and their length.
fn wat_bytes(b: Vec<u8>) -> (String, usize) {
    (b.iter().map(|x| format!("\\{x:02x}")).collect(), b.len())
}
/// `owner`'s declarations, as `content::compile` passes them on.
fn declare(g: &mut Game, owner: &str, v: Value) {
    let list: Vec<st::Decl> = serde_json::from_value(v).unwrap();
    st::validate(&list, 2).unwrap();
    g.mod_statuses.extend(list.into_iter().map(|mut d| { d.owner = owner.into(); d }));
}
/// Runs `f` as a hook of script `script`, then stores what it left (`Runtime::finish`).
fn hook<R>(g: &mut Game, script: &str, f: impl FnOnce(&Api) -> R) -> R {
    let call = std::cell::RefCell::new(Call::new(script.into(), 2));
    let out = f(&Api { g, call: &call });
    let call = call.into_inner();
    for (r, slot) in call.pending { g.mod_store_slot(r, slot); }
    if call.status_due != u64::MAX { g.mod_runtime.status_due = Some(g.mod_runtime.status_due.map_or(call.status_due, |d| d.min(call.status_due))); }
    g.mod_runtime.status_ended.extend(call.ended);
    out
}
fn index(g: &Game, id: u64) -> usize { g.bloons.iter().position(|b| b.id == id).unwrap() }
fn past_spawn(g: &Game, d: f32) -> f32 { g.mod_track_info(0).unwrap().1 + 40.0 + d }
fn seen<'a>(g: &'a Game, event: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    g.mod_runtime.seen.iter().filter(move |(e, _)| e == event).map(|(_, v)| v)
}
const POISON: &str = r#"[{"id":"poison","on":"bloon","duration":1.0,"tick":0.25,"tick_damage_per_stack":1,"max_stacks":4,"reapply":"add_refresh",
    "inherit":true,"immune":["lead"]},
    {"id":"slow","on":"bloon","duration":2.0,"reapply":"longest","modify":{"speed":0.5,"damage_taken_add":1,"damage_taken_mult":2}},
    {"id":"aura","on":"tower","duration":1.0,"modify":{"range":1.5}}]"#;
const LISTEN: &str = "fn on_status_tick(ctx) { [] } fn on_status_end(ctx) { [] }";

/// Apply / remove / status, the reapply rules, immunity, limits, another mod's statuses, the query
/// filter; ticks deal the declared damage (cause "status", credited) and end on time, in order.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_status_calls_ticks_and_ends() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("m:s", LISTEN), rhai2("n:s", r#"fn on_status_end(ctx) { if ctx.event.status != "mark" { return [#{op: "lives", value: 7}]; } [] }"#)]);
    declare(&mut g, "m", serde_json::from_str(POISON).unwrap());
    declare(&mut g, "n", json!([{"id":"mark","on":"bloon","duration":1.0,"reapply":"ignore"}]));
    let many: Vec<Value> = (0..17).map(|k| json!({"id": format!("s{k}"), "on": "bloon", "duration": 1.0})).collect();
    declare(&mut g, "lim", json!(many));
    let len = g.track.length();
    let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    let t = place_near(&mut g, dart, len * 0.85);
    let tower = m::make(m::TOWER, g.towers[t].id);
    let cer = g.spawn(g.by_name["Moab"], past_spawn(&g, 0.0));
    let lead = g.spawn(g.by_name["Lead"], past_spawn(&g, 10.0));
    let red = g.spawn(g.by_name["Red"], past_spawn(&g, 20.0));
    let (rc, rl, rr) = (m::make(m::BLOON, cer), m::make(m::BLOON, lead), m::make(m::BLOON, red));
    let plain = g.coop_digest();
    let hp0 = g.bloons[index(&g, cer)].hp;
    hook(&mut g, "m:s", |a| {
        assert_eq!(a.apply(rc, "poison", 3, 0.0, tower), m::OK);
        assert_eq!(a.status(rc, "poison"), Some((3, 1.0, tower)), "immediate");
        assert_eq!(a.apply(rc, "poison", 3, 0.0, tower), m::OK);
        assert_eq!(a.status(rc, "poison").unwrap().0, 4, "add_refresh stops at max_stacks");
        assert_eq!(a.apply(rl, "poison", 1, 0.0, 0), st::IMMUNE);
        assert_eq!(a.apply(rr, "n:mark", 1, 0.0, 0), m::INVALID, "another mod's: read only");
        assert_eq!(a.apply(rr, "aura", 1, 0.0, 0), m::INVALID, "a tower status");
        assert_eq!(a.apply(rr, "nope", 1, 0.0, 0), m::INVALID);
        assert_eq!(a.apply(rr, "poison", 0, 0.0, 0), m::INVALID);
        assert_eq!(a.apply(rr, "poison", 1, 0.0, rr), m::INVALID, "a source is a tower");
        assert_eq!(a.apply(rr, "slow", 1, 0.5, 0), m::OK);
        assert_eq!(a.apply(rr, "slow", 1, 0.25, 0), m::OK);
        assert_eq!(a.status(rr, "slow").unwrap().1, 0.5, "longest keeps the longer");
        assert_eq!(a.apply(m::make(m::BLOON, 999_999), "slow", 1, 0.0, 0), m::GONE);
    });
    hook(&mut g, "n:s", |a| {
        assert_eq!(a.apply(rr, "mark", 1, 0.0, 0), m::OK);
        assert_eq!(a.apply(rr, "mark", 1, 3.0, 0), m::OK);
        assert_eq!(a.status(rr, "mark").unwrap().1, 1.0, "ignore");
        assert_eq!(a.status(rc, "m:poison").unwrap().0, 4, "another mod's: readable");
        let q = a.query(&json!({"kind": "bloon", "status": "m:poison", "limit": 8})).unwrap();
        assert_eq!(q, [rc]);
        assert!(a.query(&json!({"kind": "tower", "status": "m:poison", "limit": 8})).is_none(), "a bloon status");
    });
    hook(&mut g, "lim:s", |a| {
        for k in 0..16 { assert_eq!(a.apply(rr, &format!("s{k}"), 1, 0.0, 0), m::OK); }
        assert_eq!(a.apply(rr, "s16", 1, 0.0, 0), st::FULL, "16 per entity per mod");
    });
    assert_ne!(g.coop_digest(), plain, "statuses are hashed");
    // Every 15 steps a tick of 4 (as cause "status", credited); a tick and the end at 60 (the
    // boundary before the 61st step).
    let ci = index(&g, cer);
    let (before, pops0) = (g.bloons[ci].hp, g.towers[t].damage);
    for _ in 0..60 { g.step(); }
    assert_eq!(seen(&g, "on_status_tick").count(), 3);
    g.step();
    let ticks: Vec<&Value> = seen(&g, "on_status_tick").collect();
    assert_eq!(ticks.len(), 4, "{ticks:?}");
    assert!(ticks.iter().all(|v| v["status"] == "poison" && v["stacks"] == 4 && v["damage"] == 4 && v["ref"] == rc && v["source"] == tower));
    assert_eq!(g.bloons[index(&g, cer)].hp, before - 16, "from {hp0}");
    assert_eq!(g.towers[t].damage - pops0, 16, "credited");
    let ends: Vec<&Value> = seen(&g, "on_status_end").collect();
    let mut order = vec!["slow", "poison"];
    let mut lim: Vec<String> = (0..16).map(|k| format!("s{k}")).collect();
    lim.sort();
    order.extend(lim.iter().map(String::as_str));
    order.push("mark");
    assert_eq!(ends.iter().map(|v| v["status"].as_str().unwrap()).collect::<Vec<_>>(), order,
        "by due step (the slow's 0.5 s first), entity, mod, status id");
    assert!(ends.iter().all(|v| v["reason"] == "expired"));
    assert_ne!(g.lives, 7.0, "each mod gets only its own statuses' events");
    let call = std::cell::RefCell::new(Call::new("m:s".into(), 2));
    assert_eq!(Api { g: &g, call: &call }.status(rc, "poison"), None, "gone");
    // A remove ends it at the next boundary.
    hook(&mut g, "m:s", |a| { a.apply(rc, "slow", 1, 0.0, 0); });
    hook(&mut g, "m:s", |a| assert_eq!(a.remove(rc, "slow"), m::OK));
    assert!(seen(&g, "on_status_end").all(|v| v["reason"] != "removed"));
    g.step();
    assert_eq!(seen(&g, "on_status_end").filter(|v| v["reason"] == "removed").count(), 1);
    g.step();
    assert!(g.mod_runtime.status_due.is_none_or(|d| d > g.sim_elapsed), "nothing left due");
}

/// Speed and damage taken modifiers; children keep inherited statuses (not immune ones), drop the
/// others; a status tick's pop says cause "status".
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_status_modifiers_and_inheritance() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("m:s", "fn on_bloon_gone(ctx) { [] } fn on_hit(ctx) { }")]);
    declare(&mut g, "m", serde_json::from_str(POISON).unwrap());
    let a = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
    let b = g.spawn(g.by_name["Red"], past_spawn(&g, 0.0));
    hook(&mut g, "m:s", |api| assert_eq!(api.apply(m::make(m::BLOON, a), "slow", 1, 0.0, 0), m::OK));
    let (da, db) = (g.bloons[index(&g, a)].dist, g.bloons[index(&g, b)].dist);
    for _ in 0..30 { g.step(); }
    let (ma, mb) = (g.bloons[index(&g, a)].dist - da, g.bloons[index(&g, b)].dist - db);
    assert!((ma / mb - 0.5).abs() < 0.02, "half speed: {ma} vs {mb}");
    // (1 + 1) x 2: a Ceramic loses 4 to a 1-damage hit.
    let cer = g.spawn(g.by_name["Ceramic"], past_spawn(&g, 0.0));
    hook(&mut g, "m:s", |api| {
        assert_eq!(api.apply(m::make(m::BLOON, cer), "slow", 1, 0.0, 0), m::OK);
        assert_eq!(api.apply(m::make(m::BLOON, cer), "poison", 1, 0.0, 0), m::OK);
    });
    let hp = g.bloons[index(&g, cer)].hp;
    g.mod_damage_bloon_by(cer, None, 1, None);
    assert_eq!(hp - g.bloons[index(&g, cer)].hp, 4);
    let hits: Vec<&Value> = seen(&g, "on_hit").collect();
    assert_eq!(hits.last().unwrap()["damage"], 4, "scripts see the modified damage");
    // Popped: its Rainbows get the poison, not the slow.
    let ci = index(&g, cer);
    g.bloons[ci].hp = 1;
    g.mod_damage_bloon_by(cer, None, 1, None);
    let kids: Vec<&Bloon> = g.bloons.iter().filter(|x| x.hp > 0 && x.id != a && x.id != b).collect();
    assert!(kids.len() >= 2, "{}", kids.len());
    for k in &kids {
        let s: Vec<u16> = k.mod_data.as_deref().unwrap().iter().flat_map(|s| s.statuses.iter().map(|x| x.key)).collect();
        assert_eq!(s, [0], "the poison only");
    }
    let mut c = g.bloons[index(&g, a)].mod_data.clone();
    st::inherit(&mut c, 0);
    assert_eq!(c, None, "a Red's slow isn't inherited");
    let mut l = kids[0].mod_data.clone();
    st::inherit(&mut l, 1);
    assert_eq!(l, None, "nor a poison by a Lead");
    // Poison ticks pop the Rainbows' layers: cause "status".
    for _ in 0..60 { g.step(); }
    assert!(seen(&g, "on_hit").any(|v| v["source"]["cause"] == "status" && v["tag"] == "m:poison"));
}

const PARITY_RHAI: &str = r#"
fn on_tick(ctx) {
    if ctx.tick == 30 {
        let q = query(#{kind: "bloon", status: "poison", limit: 8});
        let b = blob(2, 0); b[0] = q.len(); b[1] = status(q[0], "poison").stacks;
        set_data(q[0], b);
        return [];
    }
    let s = if ctx.tick == 5 { 2 } else if ctx.tick == 20 { 1 } else if ctx.tick == 40 { 0 } else { return []; };
    let q = query(#{kind: "bloon", limit: 8});
    if s == 0 { remove(q[0], "poison"); return []; }
    for r in q { apply(r, "poison", s, 0.0, 0); }
    []
}
fn on_status_tick(ctx) { [] }
fn on_status_end(ctx) { [] }"#;
fn parity_wasm() -> String {
    let (spec2, n2) = wat_bytes(spec("query", vec![("kind", V::S("bloon")), ("status", V::S("poison")), ("limit", V::I(8))]));
    let (spec, n) = wat_bytes(spec("query", vec![("kind", V::S("bloon")), ("limit", V::I(8))]));
    format!(r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (import "rtd6" "query" (func $query (param i32 i32 i32 i32) (result i32)))
        (import "rtd6" "status_apply" (func $apply (param i64 i32 i32 i64 f64 i64) (result i32)))
        (import "rtd6" "status_remove" (func $remove (param i64 i32 i32) (result i32)))
        (import "rtd6" "status_get" (func $status (param i64 i32 i32 i32) (result f64)))
        (import "rtd6" "set_data" (func $set_data (param i64 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{spec}")
        (data (i32.const 300) "poison")
        (data (i32.const 600) "{spec2}")
        (func (export "on_tick") (local $t f64) (local $s i64) (local $n i32) (local $i i32)
            (local.set $t (call $num (i32.const 3)))
            (if (f64.eq (local.get $t) (f64.const 30)) (then
                (i32.store8 (i32.const 800) (call $query (i32.const 600) (i32.const {n2}) (i32.const 400) (i32.const 8)))
                (i32.store8 (i32.const 801) (i32.trunc_f64_s (call $status (i64.load (i32.const 400)) (i32.const 300) (i32.const 6) (i32.const 0))))
                (drop (call $set_data (i64.load (i32.const 400)) (i32.const 800) (i32.const 2)))
                (return)))
            (if (f64.eq (local.get $t) (f64.const 5)) (then (local.set $s (i64.const 2))))
            (if (f64.eq (local.get $t) (f64.const 20)) (then (local.set $s (i64.const 1))))
            (if (i32.and (f64.ne (local.get $t) (f64.const 40)) (i64.eqz (local.get $s))) (then (return)))
            (local.set $n (call $query (i32.const 0) (i32.const {n}) (i32.const 400) (i32.const 8)))
            (if (i64.eqz (local.get $s)) (then
                (drop (call $remove (i64.load (i32.const 400)) (i32.const 300) (i32.const 6)))
                (return)))
            (block $done (loop $next
                (br_if $done (i32.ge_s (local.get $i) (local.get $n)))
                (drop (call $apply (i64.load (i32.add (i32.const 400) (i32.shl (local.get $i) (i32.const 3))))
                    (i32.const 300) (i32.const 6) (local.get $s) (f64.const 0) (i64.const 0)))
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br $next))))
        (func (export "on_status_tick"))
        (func (export "on_status_end")))"#)
}

/// The same status calls from Rhai and Wasm give the same game and the same events.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_status_calls_agree_in_rhai_and_wasm() {
    let mut results = Vec::new();
    for def in [rhai2("m:s", PARITY_RHAI), wasm2("m:s", &parity_wasm())] {
        let mut g = game();
        g.mod_runtime = Runtime::new(vec![def]);
        declare(&mut g, "m", serde_json::from_str(POISON).unwrap());
        for (k, name) in ["Ceramic", "Ceramic", "Lead", "Ceramic"].iter().enumerate() {
            g.spawn(g.by_name[*name], past_spawn(&g, 10.0 * k as f32));
        }
        for _ in 0..120 { g.step(); }
        assert!(g.mod_runtime.listens("on_tick"), "still enabled");
        let events: Vec<(String, Value)> = g.mod_runtime.seen.iter().filter(|(e, _)| e.starts_with("on_status_")).cloned().collect();
        assert!(events.iter().filter(|e| e.0 == "on_status_tick").count() >= 9, "{events:?}");
        assert!(events.iter().any(|e| e.1["reason"] == "removed") && events.iter().any(|e| e.1["reason"] == "expired"));
        let data: Vec<Vec<u8>> = g.bloons.iter().flat_map(|b| b.mod_data.as_deref().into_iter().flatten().map(|s| s.data.clone())).filter(|d| !d.is_empty()).collect();
        assert!(data.iter().any(|d| d[0] == 3 && d[1] == 3), "query by status and status(): {data:?}");
        let mut h = blake3::Hasher::new();
        for b in &g.bloons { m::hash_slots(&b.mod_data, &mut h); }
        results.push((events, g.bloons.iter().map(|b| (b.id, b.kind, b.hp, b.dist.to_bits())).collect::<Vec<_>>(), h.finalize()));
    }
    assert_eq!(results[0], results[1]);
}

/// `tools/mod_examples/stacking-poison` (build it first): tower hits stack poison (at most 5, not
/// on Leads) that ticks for the hitting tower and slows; the same run twice gives the same checksums.
#[test]
#[ignore = "needs the built stacking-poison example and locally extracted game data"]
fn mod_stacking_poison_example_stacks_ticks_and_credits() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/stacking-poison");
    let path = std::env::var("RTD6_STACKING_POISON_WASM").unwrap_or_else(|_| format!("{dir}/target/wasm32-unknown-unknown/release/stacking_poison.wasm"));
    let bytes = std::sync::Arc::new(std::fs::read(&path).expect("build tools/mod_examples/stacking-poison first"));
    let statuses: Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/statuses.json")).unwrap()).unwrap();
    let run = |with: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        if with {
            g.mod_runtime = Runtime::new(vec![Definition { api: 2, id: "stacking-poison:poison".into(), source: String::new(), tick_interval: 60,
                module: String::new(), digest: String::new(), bytes: bytes.clone() }]);
            declare(&mut g, "stacking-poison", statuses.clone());
        }
        let len = g.track.length();
        let def = |g: &Game, n: &str| g.tower_defs.iter().position(|(name, _)| name == n).unwrap();
        for (name, at) in [("DartMonkey", 0.2), ("DartMonkey", 0.45)] { let d = def(&g, name); place_near(&mut g, d, len * at); }
        let (mut top, mut on_lead) = (0u32, false);
        let mut h = blake3::Hasher::new();
        for s in 0..4000 {
            if !g.round_active && !g.game_over && g.round < 8 { g.start_round(); }
            // (Early rounds' bloons pop at the first hit: Ceramics and a Lead too.)
            if s % 250 == 0 && (500..3500).contains(&s) { g.spawn(g.by_name["Ceramic"], past_spawn(&g, 0.0)); }
            if s == 1000 { g.spawn(g.by_name["Lead"], past_spawn(&g, 0.0)); }
            g.step();
            for b in &g.bloons {
                let stacks = b.mod_data.as_deref().into_iter().flatten().flat_map(|s| s.statuses.iter()).map(|x| x.stacks).max().unwrap_or(0);
                top = top.max(stacks);
                on_lead |= stacks > 0 && g.defs[b.kind].bloon_properties & 1 != 0;
            }
            if s % 100 == 0 { h.update(&g.coop_digest()); }
        }
        let ticks = g.mod_runtime.seen.iter().filter(|(e, v)| e == "on_hit" && v["source"]["cause"] == "status" && v["tag"] == "stacking-poison:poison"
            && v["source"]["tower"].as_i64().is_some_and(|t| t != 0)).count();
        (top, on_lead, ticks, g.towers.iter().map(|t| t.pops).sum::<u64>(), g.popped, h.finalize())
    };
    let (_, _, _, plain_pops, plain_popped, _) = run(false);
    let (top, on_lead, ticks, pops, popped, digest) = run(true);
    eprintln!("poison: top stacks {top}, credited status hits {ticks}, tower pops {pops} (without {plain_pops}), popped {popped} (without {plain_popped})");
    assert!(top > 1 && top <= 5, "stacks, at most 5: {top}");
    assert!(!on_lead, "Leads are immune");
    assert!(ticks > 0, "ticks hit as cause status, credited to a tower");
    assert_eq!(pops, popped, "every pop is a tower's, ticks included");
    assert_eq!(run(true).5, digest, "deterministic");
}

/// Tower statuses: range, rate, damage and pierce multiply what the native buffs give (a Monkey
/// Village's here); without a status the buffs are untouched.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_tower_status_multiplies_after_native_buffs() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("m:s", LISTEN)]);
    declare(&mut g, "m", json!([{"id":"aura","on":"tower","duration":2.0,"modify":{"range":1.5,"rate":0.5,"damage":3.0,"pierce":2.0}}]));
    let len = g.track.length();
    let def = |g: &Game, n: &str| g.tower_defs.iter().position(|(name, _)| name == n).unwrap();
    let v = { let k = def(&g, "MonkeyVillage"); place_near(&mut g, k, len * 0.3) };
    let d = { let k = def(&g, "DartMonkey"); place_near(&mut g, k, len * 0.3) };
    g.step();
    let native = g.buffs[d].clone();
    assert!(native.range(40.0) > 40.0, "the Village buffs the dart's range");
    let dart = m::make(m::TOWER, g.towers[d].id);
    let village = m::make(m::TOWER, g.towers[v].id);
    hook(&mut g, "m:s", |a| assert_eq!(a.apply(dart, "aura", 1, 0.0, village), m::OK));
    for _ in 0..3 { g.step(); }
    let b = g.buffs[d].clone();
    assert_eq!(b.mod_status, Some([1.5, 0.5, 3.0, 2.0]));
    assert_eq!(b.range(40.0), native.range(40.0) * 1.5, "after the native range");
    assert_eq!(b.status_rate(native.rate_mult), native.rate_mult * 0.5);
    let w = &g.tier(d).unwrap().attacks[0].weapons[0];
    let proj = w.projectile.clone();
    let (nq, sq) = (native.projectile(&proj).unwrap_or_else(|| proj.clone()), b.projectile(&proj).unwrap());
    assert_eq!((sq.damage, sq.pierce), (nq.damage * 3.0, nq.pierce * 2.0));
    let st = &g.towers[d].weapons[0];
    assert!((st.buff_rate - native.rate_mult * 0.5).abs() < 1e-6, "the weapon's rate: {} vs {}", st.buff_rate, native.rate_mult);
    // Ended: the native buffs again, exactly.
    for _ in 0..130 { g.step(); }
    assert_eq!(g.buffs[d].mod_status, None);
    assert_eq!(g.buffs[d].range(40.0), native.range(40.0));
    assert_eq!(g.towers[d].weapons[0].buff_rate, native.rate_mult * 1.0);
    assert!(g.mod_runtime.seen.iter().any(|(e, v)| e == "on_status_end" && v["kind"] == "tower" && v["source"] == village));
}

/// `tools/mod_examples/war-drums` (build it first): towers near a Monkey Village get "drums" and
/// pop more; the same run twice gives the same checksums.
#[test]
#[ignore = "needs the built war-drums example and locally extracted game data"]
fn mod_war_drums_example_buffs_towers_near_villages() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/war-drums");
    let path = std::env::var("RTD6_WAR_DRUMS_WASM").unwrap_or_else(|_| format!("{dir}/target/wasm32-unknown-unknown/release/war_drums.wasm"));
    let bytes = std::sync::Arc::new(std::fs::read(&path).expect("build tools/mod_examples/war-drums first"));
    let statuses: Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/statuses.json")).unwrap()).unwrap();
    let run = |with: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        if with {
            g.mod_runtime = Runtime::new(vec![Definition { api: 2, id: "war-drums:drums".into(), source: String::new(), tick_interval: 30,
                module: String::new(), digest: String::new(), bytes: bytes.clone() }]);
            declare(&mut g, "war-drums", statuses.clone());
        }
        // (Leaking Ceramics must not end either run early.)
        g.lives = 1e6;
        let len = g.track.length();
        let def = |g: &Game, n: &str| g.tower_defs.iter().position(|(name, _)| name == n).unwrap();
        let k = def(&g, "MonkeyVillage"); place_near(&mut g, k, len * 0.3);
        let near = { let k = def(&g, "DartMonkey"); place_near(&mut g, k, len * 0.3) };
        let far = { let k = def(&g, "DartMonkey"); place_near(&mut g, k, len * 0.7) };
        let (near, far) = (g.towers[near].id, g.towers[far].id);
        let (mut drummed, mut far_drummed) = (0, false);
        let mut h = blake3::Hasher::new();
        for s in 0..4000 {
            if !g.round_active && !g.game_over && g.round < 8 { g.start_round(); }
            if s % 250 == 0 && (500..3500).contains(&s) { g.spawn(g.by_name["Ceramic"], past_spawn(&g, 0.0)); }
            g.step();
            let on = |id: u64| g.towers.iter().position(|t| t.id == id).and_then(|t| g.buffs.get(t)).and_then(|b| b.mod_status);
            if on(near) == Some([1.25, 0.75, 2.0, 2.0]) { drummed += 1; }
            far_drummed |= on(far).is_some();
            if s % 100 == 0 { h.update(&g.coop_digest()); }
        }
        assert!(!g.game_over);
        let t = g.towers.iter().find(|t| t.id == near).unwrap();
        ((drummed, far_drummed, t.damage, t.weapons[0].rate_frames), h.finalize())
    };
    let ((_, _, plain_damage, plain_frames), _) = run(false);
    let ((drummed, far_drummed, damage, frames), digest) = run(true);
    eprintln!("drums: on {drummed} of 4000 steps, near dart damage {damage} (without {plain_damage}), rate frames {frames} (without {plain_frames})");
    assert!(drummed > 3900, "stays on while in reach: {drummed}");
    assert!(!far_drummed, "only towers within 60");
    assert!(damage as f64 > plain_damage as f64 * 1.5, "x 2 damage, faster: {damage} vs {plain_damage}");
    assert!(frames < plain_frames, "{frames} vs {plain_frames}");
    assert_eq!(run(true).1, digest, "deterministic");
}

/// `per_stack`: the modifiers follow the stacks at every apply, for bloons (speed) and towers
/// (range); without it they apply once.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_status_per_stack_follows_the_stacks() {
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("m:s", "fn on_tick(ctx) { [] }")]);
    declare(&mut g, "m", json!([
        {"id":"chill","on":"bloon","duration":9,"max_stacks":8,"reapply":"add_refresh","per_stack":true,"modify":{"speed":0.5}},
        {"id":"once","on":"bloon","duration":9,"max_stacks":8,"reapply":"add_refresh","modify":{"speed":0.5}},
        {"id":"far","on":"tower","duration":9,"max_stacks":8,"reapply":"add_refresh","per_stack":true,"modify":{"range":1.5}}]));
    let len = g.track.length();
    let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    let t = place_near(&mut g, dart, len * 0.85);
    let tower = m::make(m::TOWER, g.towers[t].id);
    let a = g.spawn(g.by_name["Moab"], past_spawn(&g, 0.0));
    let b = g.spawn(g.by_name["Moab"], past_spawn(&g, 100.0));
    let speed = |g: &Game, id: u64| st::speed(&g.bloons[index(g, id)].mod_data);
    for want in [0.25, 0.0625] {
        hook(&mut g, "m:s", |api| {
            api.apply(m::make(m::BLOON, a), "chill", 2, 0.0, 0);
            api.apply(m::make(m::BLOON, b), "once", 2, 0.0, 0);
            api.apply(tower, "far", 1, 0.0, 0);
        });
        assert_eq!(speed(&g, a), Some(want));
        assert_eq!(speed(&g, b), Some(0.5));
    }
    assert_eq!(st::tower(&g.towers[t].mod_data), Some([2.25, 1.0, 1.0, 1.0]));
}

/// Visuals are presentation only: the same game with status visuals and `show` / `hide` /
/// `float_text` calls (Rhai and Wasm alike) has the same checksums as without them; what is drawn
/// follows the statuses and looks, and looks go with their entity or time.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_visuals_never_reach_the_simulation() {
    use crate::mod_visual as vis;
    let (map, len) = wat_bytes(spec("look", vec![("tint", V::S("#ff0000")), ("icon", V::S("icons/a.png")), ("bar", V::F(0.5)), ("seconds", V::F(1.0))]));
    let wasm = format!(r##"(module
      (import "rtd6" "field" (func $field (param i32 i32) (result i32)))
      (import "rtd6" "num" (func $num (param i32) (result f64)))
      (import "rtd6" "visual_show" (func $show (param i64 i32 i32) (result i32)))
      (import "rtd6" "float_text" (func $text (param i64 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "{map}") (data (i32.const 512) "event.ref") (data (i32.const 600) "hi")
      (func (export "on_hit") (local $r i64)
        (local.set $r (i64.trunc_f64_s (call $num (call $field (i32.const 512) (i32.const 9)))))
        (drop (call $show (local.get $r) (i32.const 0) (i32.const {len})))
        (drop (call $text (local.get $r) (i32.const 600) (i32.const 2) (i32.const 65280)))))"##);
    let rhai = r##"fn on_hit(ctx) {
        let r = ctx.event.ref;
        if show(r, #{tint: "#ff0000", icon: "icons/a.png", bar: 0.5, seconds: 1.0}) != 0 { return [#{op: "lives", value: 1}]; }
        float_text(r, "hi", "#00ff00");
        []
    }"##;
    let quiet = "fn on_hit(ctx) { [] }";
    let run = |script: Definition, visual: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        g.mod_icons = vec!["mod:m/icons/a.png".into()];
        let mut status = json!([{"id":"glow","on":"tower","duration":600,"modify":{"range":1.1}}]);
        if visual { status[0]["visual"] = json!({"tint":"#0000ff","bar":"time","effect":"ring"}); }
        declare(&mut g, "m", status);
        g.mod_runtime = Runtime::new(vec![script]);
        g.lives = 1e6;
        let len = g.track.length();
        let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        let t = place_near(&mut g, dart, len * 0.5);
        let tower = m::make(m::TOWER, g.towers[t].id);
        hook(&mut g, "m:s", |a| { a.apply(tower, "glow", 1, 0.0, 0); });
        let red = g.spawn(g.by_name["Moab"], len * 0.45);
        let mut digests = Vec::new();
        let mut seen_look = None;
        for s in 0..600 {
            g.step();
            if s % 20 == 0 { digests.push(g.coop_digest()); }
            if seen_look.is_none() {
                seen_look = vis::drawn(&g, m::make(m::BLOON, red), &None);
                if seen_look.is_some() { assert!(!g.mod_runtime.visuals.texts.is_empty()); }
            }
        }
        let tower_look = vis::drawn(&g, tower, &g.towers[t].mod_data);
        // The bloon gone, its look goes; the texts run out.
        g.bloons.clear();
        for _ in 0..61 { g.step(); }
        assert!(g.mod_runtime.visuals.is_empty(), "pruned");
        (digests, seen_look, tower_look, vis::active(&g))
    };
    let (plain, none, no_tower, off) = run(rhai2("m:s", quiet), false);
    let (declared, _, tower_look, on) = run(rhai2("m:s", quiet), true);
    assert_eq!(plain, declared, "a status's visual changes nothing");
    assert!(none.is_none() && no_tower.is_none() && !off && on);
    let t = tower_look.unwrap();
    assert_eq!(t.tint, Some([0, 0, 255]));
    assert!(t.bars.len() == 1 && t.bars[0].0 > 0.9 && t.bars[0].0 < 1.0, "{t:?}");
    for script in [rhai2("m:s", rhai), wasm2("m:s", &wasm)] {
        let (a, seen, _, _) = run(script.clone(), false);
        let (b, seen_again, _, _) = run(script.clone(), true);
        assert_eq!(a, b);
        if !script.source.is_empty() { assert_eq!(a, plain, "the calls change nothing either"); }
        let seen = seen.expect("the hit bloon shows the look");
        assert_eq!(Some(&seen), seen_again.as_ref());
        assert_eq!((seen.tint, seen.icons.clone(), seen.bars.clone()), (Some([255, 0, 0]), vec!["mod:m/icons/a.png".to_string()], vec![(0.5, [255, 0, 0])]));
    }
    // Refusals, and api 1 has none of it.
    let mut g = game();
    g.mod_runtime = Runtime::new(vec![rhai2("m:s", quiet)]);
    let red = m::make(m::BLOON, g.spawn(g.by_name["Red"], 50.0));
    let before = g.coop_digest();
    hook(&mut g, "m:s", |a| {
        assert_eq!(a.show_json(red, &json!({"icon": "icons/a.png"})), m::INVALID, "not listed");
        assert_eq!(a.show_json(m::make(m::BLOON, 999_999), &json!({})), m::GONE);
        assert_eq!(a.show_json(m::make(m::PROJECTILE, 999_999), &json!({})), m::GONE);
        assert_eq!(a.float_text(red, "", [0; 3]), m::INVALID);
        assert_eq!(a.show_json(red, &json!({"tint": "#102030"})), m::OK);
        assert_eq!(a.hide(red), m::OK);
    });
    assert_eq!(g.coop_digest(), before);
}

/// A projectile takes a tint (Rhai and Wasm), changes nothing in the simulation, loses it with
/// itself, and is refused the rest of a look.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_projectile_tints_follow_projectiles_only() {
    use crate::mod_visual as vis;
    let (map, len) = wat_bytes(spec("look", vec![("tint", V::S("#ff8000"))]));
    let wasm = format!(r##"(module
      (import "rtd6" "field" (func $field (param i32 i32) (result i32)))
      (import "rtd6" "num" (func $num (param i32) (result f64)))
      (import "rtd6" "visual_show" (func $show (param i64 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 0) "{map}") (data (i32.const 512) "event.ref")
      (func (export "on_projectile_spawn")
        (drop (call $show (i64.trunc_f64_s (call $num (call $field (i32.const 512) (i32.const 9)))) (i32.const 0) (i32.const {len})))))"##);
    let rhai = r##"fn on_projectile_spawn(ctx) { show(ctx.event.ref, #{tint: "#ff8000"}); [] }"##;
    let run = |script: Definition| {
        let mut g = game();
        g.freeplay_seed = 1;
        g.mod_runtime = Runtime::new(vec![script]);
        g.lives = 1e6;
        let len = g.track.length();
        let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        place_near(&mut g, dart, len * 0.5);
        g.spawn(g.by_name["Moab"], len * 0.45);
        let (mut digests, mut tinted) = (Vec::new(), None);
        for s in 0..300 {
            g.step();
            if s % 20 == 0 { digests.push(g.coop_digest()); }
            let tints = vis::projectile_tints(&g);
            assert!(tints.keys().all(|uid| g.projectiles.iter().any(|p| p.uid == *uid)), "a gone projectile keeps no look");
            if tinted.is_none() {
                if let Some((&uid, &c)) = tints.iter().next() {
                    assert_eq!(c, [255, 128, 0]);
                    let r = m::make(m::PROJECTILE, uid);
                    let before = g.coop_digest();
                    hook(&mut g, "m:s", |a| {
                        for bad in [json!({"icon": "icons/a.png"}), json!({"bar": 0.5}), json!({"color": "#000000"}), json!({"effect": "ring"})] {
                            assert_eq!(a.show_json(r, &bad), m::INVALID, "{bad}");
                        }
                        assert_eq!(a.hide(r), m::OK);
                        assert_eq!(a.show_json(r, &json!({"tint": "#ff8000", "seconds": 5})), m::OK);
                    });
                    assert_eq!(g.coop_digest(), before);
                    tinted = Some(uid);
                }
            }
        }
        g.towers.clear();
        g.bloons.clear();
        for _ in 0..300 { g.step(); }
        assert!(g.mod_runtime.visuals.is_empty(), "pruned");
        (digests, tinted.is_some())
    };
    let (plain, none) = run(rhai2("m:s", "fn on_projectile_spawn(ctx) { [] }"));
    assert!(!none);
    assert_eq!(run(rhai2("m:s", rhai)), (plain.clone(), true), "the calls change nothing");
    // (A Wasm module is in the checksum, so its run can't be compared with the Rhai ones.)
    assert!(run(wasm2("m:s", &wasm)).1, "Wasm tints too");
    assert_eq!(vis::multiply([200, 100, 50, 90], Some([255, 128, 0])), [200, 50, 0, 90]);
}

/// `tools/mod_examples/status-glow` (the mod-shaders spec's worked example, Rhai): tower hits
/// poison bloons; every update the poisoned bloons get a texel in the `glow` data texture and the
/// same index as their look's `slot`. The shader data never reaches the checksum: the same run
/// with its staging copy drained every step checksums the same.
#[test]
#[ignore = "requires locally extracted game data"]
fn mod_status_glow_example_fills_its_texels_and_slots() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/status-glow");
    let src = std::fs::read_to_string(format!("{dir}/glow.rhai")).unwrap();
    let decl: crate::mod_shaders::Decl = serde_json::from_value(json!({"owner": "status-glow", "name": "Status Glow",
        "targets": {"sprites": {"fragment": "shaders/glow.glsl"}}, "data": [{"name": "glow", "size": [256, 1]}], "uniforms": ["Glow"]})).unwrap();
    let run = |drain: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        g.mod_runtime = Runtime::new(vec![Definition { api: 2, id: "status-glow:glow".into(), source: src.clone(), tick_interval: 6,
            module: String::new(), digest: String::new(), bytes: Default::default() }]);
        declare(&mut g, "status-glow", json!([{"id": "poison", "on": "bloon", "duration": 5.0, "max_stacks": 8, "reapply": "add_refresh", "tick": 1.0, "tick_damage_per_stack": 1}]));
        g.mod_shader_data = crate::mod_shaders::staging(std::slice::from_ref(&decl));
        g.mod_shaders = std::sync::Arc::new(vec![decl.clone()]);
        g.mod_event("on_new_game", None);
        let len = g.track.length();
        let d = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        place_near(&mut g, d, len * 0.3);
        let (mut slots, mut lit) = (0usize, 0usize);
        let mut h = blake3::Hasher::new();
        for s in 0..1500 {
            if s % 250 == 0 && (100..1200).contains(&s) { g.spawn(g.by_name["Ceramic"], past_spawn(&g, 0.0)); }
            g.step();
            slots = slots.max(g.bloons.iter().filter(|b| crate::mod_visual::slot(&g, m::BLOON, b.id, "status-glow").is_some()).count());
            if let Ok(mut st) = g.mod_shader_data.lock() {
                let t = &mut st.mods.get_mut("status-glow").unwrap().tex[0];
                lit = lit.max(t.bytes.chunks(4).filter(|p| p[3] == 255 && p[0] > 0).count());
                if drain { t.dirty = None; t.bytes.fill(0); }
            }
            if s % 50 == 0 { h.update(&g.coop_digest()); }
        }
        let glow = g.mod_shader_data.lock().unwrap().mods["status-glow"].uniforms[0];
        (slots, lit, glow, h.finalize())
    };
    let (slots, lit, glow, a) = run(false);
    assert!(slots > 0 && lit > 0, "poisoned bloons got slots ({slots}) and lit texels ({lit})");
    assert_eq!(glow, [0.3, 1.0, 0.35, 1.0]);
    let (_, _, _, b) = run(true);
    assert_eq!(a, b, "shader data is not in the checksum");
}

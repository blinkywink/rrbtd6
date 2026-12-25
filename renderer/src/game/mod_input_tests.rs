//! Mod API 2 input events (`crate::mod_input`): batches reach `on_key` / `on_mouse` at the step
//! boundary they are applied at, claims route by load order, and co-op peers given the same
//! frames agree.
use super::*;
use crate::mod_wasm::test_guest::{cmd, data, V, BUFFER};
use crate::coop_game::Replica;
use crate::mod_runtime::{Definition, Runtime};
use rrbtd6_coop::{Action, Frame, Input, InputEvent, Spot};
use serde_json::{json, Value};

fn original() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).expect("game.json")
}
/// A game with mods (id, `input`) compiled in, in this load order, and these scripts.
fn game_with(mods: &[(&str, Value)], scripts: Vec<Definition>) -> Game {
    let manifests: Vec<crate::modding::Manifest> = mods.iter().map(|(id, input)| {
        crate::modding::Manifest::parse(&serde_json::to_vec(&json!({"api_version": 2, "id": id, "name": id, "version": "1", "input": input,
            "projectiles": [{"name": "spikes", "from": "RoadSpikes"}]})).unwrap()).unwrap()
    }).collect();
    let json = crate::modding::content::compile(&original(), &manifests.iter().collect::<Vec<_>>()).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
    d.mode = String::new();
    let mut g = Game::new(d);
    g.cash = 1e6;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    g
}
fn rhai(id: &str, source: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: id.into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm(id: &str, text: &str) -> Definition {
    Definition { present:Default::default(),api: 2, id: id.into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
fn spot(x: f32, y: f32) -> Spot { Spot { at: [x, y], screen: [400.0 + x, 300.0 + y], over_map: true } }
fn seen<'a>(g: &'a Game, event: &'a str) -> Vec<&'a Value> { g.mod_runtime.seen.iter().filter(|(e, _)| e == event).map(|(_, v)| v).collect() }
const B: u8 = 2;
const Q: u8 = 17;

/// Rhai: B down drops road spikes at the last mouse position (and pays 1 per key event seen).
const RHAI: &str = r#"
fn on_mouse(ctx) { if ctx.event.action == "move" { this.x = ctx.event.x; this.y = ctx.event.y; } [] }
fn on_key(ctx) {
    if ctx.event.key == "B" && ctx.event.action == "down" && this.x != () { spawn_projectile("spikes", this.x, this.y, 0.0); }
    [#{op: "cash", amount: 1}]
}"#;
/// Wasm: the same with `num` (173 player, 174 action, 175 code; moves: event.x / event.y = 22 / 23).
fn wat() -> String {
    let cash = cmd("cash", vec![("amount", V::F(1.0))]);
    let (cash_data, n) = (data(16, &cash), cash.len());
    format!(r#"(module
        (import "rtd6" "spawn_projectile" (func $spawn (param i32 i32 f64 f64 f64 i64) (result i64)))
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        {BUFFER}
        (data (i32.const 0) "spikes")
        {cash_data}
        (global $x (mut f64) (f64.const 0)) (global $y (mut f64) (f64.const 0)) (global $has (mut i32) (i32.const 0))
        (func (export "on_mouse")
            (if (f64.eq (call $num (i32.const 174)) (f64.const 3)) (then
                (global.set $x (call $num (i32.const 22))) (global.set $y (call $num (i32.const 23))) (global.set $has (i32.const 1)))))
        (func (export "on_key")
            (if (i32.and (i32.and (f64.eq (call $num (i32.const 175)) (f64.const 2)) (f64.eq (call $num (i32.const 174)) (f64.const 0))) (global.get $has))
                (then (drop (call $spawn (i32.const 0) (i32.const 6) (global.get $x) (global.get $y) (f64.const 0) (i64.const 0)))))
            (call $send (i32.const 16) (i32.const {n}))))"#)
}
fn spikes_at(g: &Game, at: [f32; 2]) -> usize {
    g.projectiles.iter().filter(|p| (p.pos[0] - at[0]).abs() < 1.0 && (p.pos[1] - at[1]).abs() < 1.0).count()
}

fn reaches_hooks(script: Definition) {
    let mut g = game_with(&[("m", json!({"claim_keys": ["B"], "mouse_move": true}))], vec![script]);
    let at = [10.0, -20.0];
    let cash = g.cash;
    let events = vec![InputEvent::Key { code: B, action: 0, mods: 0 }, InputEvent::Key { code: B, action: 1, mods: 0 }, InputEvent::Move { spot: spot(at[0], at[1]), delta: [0.0; 2] }];
    // (Applied at a step boundary: the hooks run now; the move comes last in a batch, so the key
    // presses before it find no position yet.)
    g.mod_input(0, &events, 0, None, &[]);
    assert_eq!(spikes_at(&g, at), 0);
    assert_eq!(g.cash, cash + 2.0, "one call per key event");
    g.mod_input(0, &[InputEvent::Key { code: B, action: 0, mods: 0 }], 0, None, &[]);
    assert_eq!(spikes_at(&g, at), 1, "B drops spikes at the mouse");
    g.step();
    assert_eq!(spikes_at(&g, at), 1);
    let keys = seen(&g, "on_key");
    assert_eq!(keys.len(), 3);
    assert_eq!((keys[0]["key"].as_str(), keys[0]["action"].as_str(), keys[1]["action"].as_str(), keys[0]["player"].as_u64()), (Some("B"), Some("down"), Some("up"), Some(0)));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_rhai_reaches_hooks_at_the_step_boundary() { reaches_hooks(rhai("m:s", RHAI)); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_wasm_reaches_hooks_at_the_step_boundary() { reaches_hooks(wasm("m:w", &wat())); }

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_claims_route_by_load_order_and_moves_need_mouse_move() {
    let script = |id: &str| rhai(id, "fn on_key(ctx) { [] } fn on_mouse(ctx) { [] }");
    let mut g = game_with(&[("a", json!({"claim_keys": ["B"], "claim_mouse": ["right"]})), ("b", json!({"claim_keys": ["B"], "mouse_move": true}))],
        vec![script("a:s"), script("b:s"), rhai("c:s", "fn on_key(ctx) { [] } fn on_mouse(ctx) { [] }")]);
    let off = Spot { over_map: false, at: [0.0, 0.0], screen: [5.0, 5.0] };
    g.mod_input(1, &[InputEvent::Key { code: B, action: 0, mods: 0 }, InputEvent::Key { code: Q, action: 0, mods: 1 },
        InputEvent::Button { button: 1, action: 0, mods: 0, spot: spot(0.0, 0.0) }, InputEvent::Button { button: 1, action: 0, mods: 0, spot: off },
        InputEvent::Move { spot: spot(1.0, 2.0), delta: [0.0; 2] }, InputEvent::Wheel { x: 0.0, y: 2.0, mods: 0, spot: spot(1.0, 2.0) }], 0, None, &[]);
    let calls: Vec<(String, String)> = g.mod_runtime.seen.iter().map(|(e, v)| (e.clone(), v["action"].as_str().unwrap_or("").to_owned() + v["key"].as_str().unwrap_or(""))).collect();
    // (`seen` lists each dispatch once; who got it shows in the per-script counts below.)
    assert_eq!(calls.len(), 6);
    let got = |id: &str, event: &str| g.mod_runtime.calls_of(id, event);
    assert_eq!((got("a:s", "on_key"), got("b:s", "on_key"), got("c:s", "on_key")), (2, 1, 1), "B to a only (first claim), Q to all");
    assert_eq!((got("a:s", "on_mouse"), got("b:s", "on_mouse"), got("c:s", "on_mouse")), (3, 3, 2), "right over the map to a only; off the map to all; the move to b only; the wheel to all");
    assert_eq!(seen(&g, "on_key")[1]["shift"].as_bool(), Some(true));
}

/// Every field is on every event: a Rhai script reading a key field on a move keeps running.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_every_field_on_every_event_rhai() {
    let mut g = game_with(&[("m", json!({"mouse_move": true}))], vec![rhai("m:s", "fn on_mouse(ctx) { if ctx.event.shift || ctx.event.key == \"B\" || ctx.event.wheel_y != 0.0 { return []; } [#{op: \"cash\", amount: 1}] }")]);
    let cash = g.cash;
    for _ in 0..2 { g.mod_input(0, &[InputEvent::Move { spot: spot(1.0, 1.0), delta: [0.0; 2] }], 0, None, &[]); }
    assert_eq!(g.cash, cash + 2.0);
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_no_listener_costs_nothing_and_changes_nothing() {
    let mut g = game_with(&[("m", json!({"claim_keys": ["B"]}))], vec![rhai("m:s", "fn on_tick(ctx) { [] }")]);
    g.mod_input(0, &[InputEvent::Key { code: B, action: 0, mods: 0 }], 0, None, &[]);
    assert!(g.mod_runtime.seen.is_empty());
}

/// Two co-op peers given the same frames (one carrying a ModInput) reach the same digest, and
/// the batch acted for its player at the frame's start.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_coop_peers_agree() {
    let make = || {
        let mut g = game_with(&[("m", json!({"claim_keys": ["B"], "mouse_move": true}))], vec![rhai("m:s", RHAI)]);
        g.freeplay_seed = 1234567;
        let mut r = Replica::new(vec![0, 1]).unwrap();
        r.prepare(&mut g).unwrap();
        (g, r)
    };
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let at = [-30.0, 15.0];
    let frames = [
        Frame { number: 1, actions: vec![Input { slot: 1, sequence: 1, action: Action::ModInput { events: vec![InputEvent::Move { spot: spot(at[0], at[1]), delta: [0.0; 2] }], dropped: 0, look: None, messages: vec![] } }] },
        Frame { number: 2, actions: vec![Input { slot: 1, sequence: 2, action: Action::ModInput { events: vec![InputEvent::Key { code: B, action: 0, mods: 0 }], dropped: 2, look: None, messages: vec![] } }] },
        Frame { number: 3, actions: vec![Input { slot: 0, sequence: 1, action: Action::StartRound }] },
    ];
    for f in &frames {
        assert_eq!(ra.apply(&mut ga, f).unwrap(), rb.apply(&mut gb, f).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb), "peers disagree at frame {}", f.number);
        if f.number == 2 { assert_eq!((spikes_at(&ga, at), spikes_at(&gb, at)), (1, 1), "the spikes were made on both"); }
    }
    assert_eq!(seen(&ga, "on_key")[0]["player"].as_u64(), Some(1));
    assert_eq!(seen(&ga, "on_key")[0]["dropped"].as_u64(), Some(2));
    // A bad batch is refused before anything applies.
    let bad = Frame { number: 4, actions: vec![Input { slot: 1, sequence: 3, action: Action::ModInput { events: vec![InputEvent::Key { code: B, action: 9, mods: 0 }], dropped: 0, look: None, messages: vec![] } }] };
    assert!(ra.apply(&mut ga, &bad).is_err());
}

/// Presentation messages on the co-op path: `ModInput.messages` from two players in one frame,
/// through JSON (base64) and `Replica::apply`, reach `on_message` in action order with the right
/// player on both peers, and the peers' digests agree (the script folds the bytes into its state).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_messages_coop_peers_agree_in_order() {
    let wat = r#"(module
        (import "rtd6" "message" (func $message (param i32 i32) (result i32)))
        (memory (export "memory") 1)
        (global $acc (mut i32) (i32.const 0))
        (func (export "on_message") (local $n i32) (local $i i32)
            (local.set $n (call $message (i32.const 0) (i32.const 256)))
            (block $done (loop $l
                (br_if $done (i32.ge_s (local.get $i) (local.get $n)))
                (global.set $acc (i32.add (i32.mul (global.get $acc) (i32.const 31)) (i32.load8_u (local.get $i))))
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br $l)))))"#;
    let make = || {
        let mut g = game_with(&[("m", json!({}))], vec![wasm("m:s", wat)]);
        let mut r = Replica::new(vec![0, 1]).unwrap();
        r.prepare(&mut g).unwrap();
        (g, r)
    };
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let msg = |b: &[u8]| rrbtd6_coop::ModMessage { to: "m:s".into(), bytes: b.to_vec() };
    let input = |slot, messages| Input { slot, sequence: 1, action: Action::ModInput { events: vec![], dropped: 0, look: None, messages } };
    let frame = Frame { number: 1, actions: vec![input(1, vec![msg(&[1, 2]), msg(&[3])]), input(0, vec![msg(&[4]), msg(&[]), msg(&[255; 256])])] };
    let frame: Frame = serde_json::from_str(&serde_json::to_string(&frame).unwrap()).unwrap();
    assert!(serde_json::to_string(&frame).unwrap().contains("\"bytes\":\"AQI=\""), "base64 on the wire");
    let before = ra.digest(&ga);
    assert_eq!(ra.apply(&mut ga, &frame).unwrap(), rb.apply(&mut gb, &frame).unwrap());
    assert_eq!(ra.digest(&ga), rb.digest(&gb));
    assert_ne!(ra.digest(&ga), before, "the messages reached the script's state");
    for g in [&ga, &gb] {
        let got: Vec<(u64, usize)> = seen(g, "on_message").iter().map(|v| (v["player"].as_u64().unwrap(), v["data"].as_array().unwrap().len())).collect();
        assert_eq!(got, [(1, 2), (1, 1), (0, 1), (0, 0), (0, 256)]);
    }
    // Over the caps: refused before anything applies.
    let bad = Frame { number: 2, actions: vec![Input { slot: 0, sequence: 2, action: Action::ModInput { events: vec![], dropped: 0, look: None, messages: vec![msg(&[0]); 17] } }] };
    assert!(ra.apply(&mut ga, &bad).is_err());
}

/// The example mod (`tools/mod_examples/spike-drop`): B over the map drops spikes at the mouse,
/// once a second per player; B off the map, a repeat or another key does nothing. The Rhai twin
/// (`drop.rhai`, on the docs page) always; the Wasm one when built (`cargo build --release
/// --target wasm32-unknown-unknown` there, then `modsdk.py build`).
fn spike_drop(script: Option<Definition>) {
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/spike-drop"));
    let script = match script {
        Some(s) => s,
        None => {
            let (Ok(manifest), Ok(module)) = (std::fs::read(dir.join("out/mod.json")), std::fs::read(dir.join("out/assets/scripts/drop.wasm"))) else {
                panic!("spike-drop is not built: sh tools/mod_examples/build_all.sh spike-drop");
            };
            let m = crate::modding::Manifest::parse(&manifest).unwrap();
            assert_eq!(m.input, Some(crate::mod_input::Decl { claim_keys: vec!["B".into()], claim_mouse: vec![], mouse_move: true, stick_keys: None }));
            let json = crate::modding::content::compile(&original(), &[&m]).unwrap();
            let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
            let mut s = d.mod_scripts.remove(0);
            s.bytes = std::sync::Arc::new(module);
            s
        }
    };
    let mut g = game_with(&[("spike-drop", json!({"claim_keys": ["B"], "mouse_move": true}))], vec![]);
    g.mod_runtime = Runtime::new(vec![Definition { id: "spike-drop:drop".into(), ..script }]);
    assert_eq!(g.mod_input_claims.key(B), Some("spike-drop"));
    let (a, b) = ([12.0, 8.0], [-40.0, 20.0]);
    let key = |action| InputEvent::Key { code: B, action, mods: 0 };
    g.mod_input(0, &[InputEvent::Move { spot: spot(a[0], a[1]), delta: [0.0; 2] }], 0, None, &[]);
    g.mod_input(1, &[InputEvent::Move { spot: spot(b[0], b[1]), delta: [0.0; 2] }], 0, None, &[]);
    g.mod_input(0, &[key(0), key(2), InputEvent::Key { code: Q, action: 0, mods: 0 }], 0, None, &[]);
    g.mod_input(1, &[key(0)], 0, None, &[]);
    assert_eq!((spikes_at(&g, a), spikes_at(&g, b)), (1, 1), "one pile each, for each player's own mouse");
    g.step();
    g.mod_input(0, &[key(0)], 0, None, &[]);
    assert_eq!(spikes_at(&g, a), 1, "once a second");
    for _ in 0..60 { g.step(); }
    g.mod_input(0, &[InputEvent::Move { spot: Spot { at: [0.0, 0.0], screen: [1.0, 1.0], over_map: false }, delta: [0.0; 2] }], 0, None, &[]);
    g.mod_input(0, &[key(0)], 0, None, &[]);
    assert_eq!(spikes_at(&g, [0.0, 0.0]), 0, "not over the map");
    g.mod_input(0, &[InputEvent::Move { spot: spot(a[0], a[1]), delta: [0.0; 2] }], 0, None, &[]);
    g.mod_input(0, &[key(0)], 0, None, &[]);
    assert_eq!(spikes_at(&g, a), 2);
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_spike_drop_example_rhai() {
    let source = include_str!("../../../tools/mod_examples/spike-drop/drop.rhai");
    spike_drop(Some(rhai("spike-drop:drop", source)));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_input_spike_drop_example_wasm() { spike_drop(None); }

/// The mod-camera look (`mod_camera`): a batch's look reaches `on_key` (the event's player's,
/// applied before the batch's events) and `on_tick` (`looks` by slot; `look_yaw` slot 0's); two
/// co-op peers given the same frames agree, and the look is in the digest; a `camera` command
/// lands in the (unhashed) store; without a look `on_tick`'s event stays empty.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_camera_look_reaches_hooks_and_peers_agree() {
    const LOOK: &str = r#"
fn on_tick(ctx) { if type_of(ctx.event) == "map" { this.yaw = ctx.event.look_yaw; this.p1 = ctx.event.looks[1][1]; } else { this.empty = true; } [] }
fn on_key(ctx) { this.key_yaw = ctx.event.look_yaw; this.who = ctx.event.player;
    [#{op: "camera", eye: [0, 20, -50], mode: "look", player: ctx.event.player, sensitivity: 0.2}, #{op: "pointer_lock", on: true}] }"#;
    let make = || {
        let mut g = game_with(&[("m", json!({"claim_keys": ["B"]}))], vec![rhai("m:s", LOOK)]);
        g.freeplay_seed = 1234567;
        let mut r = Replica::new(vec![0, 1]).unwrap();
        r.prepare(&mut g).unwrap();
        (g, r)
    };
    let ((mut ga, mut ra), (mut gb, mut rb), (mut gc, mut rc)) = (make(), make(), make());
    let input = |slot, sequence, events, look| Input { slot, sequence, action: Action::ModInput { events, dropped: 0, look, messages: vec![] } };
    let frames = [
        Frame { number: 1, actions: vec![] },
        Frame { number: 2, actions: vec![input(1, 1, vec![], Some([30.0, -10.0]))] },
        Frame { number: 3, actions: vec![input(0, 1, vec![InputEvent::Key { code: B, action: 0, mods: 0 }], Some([5.0, 2.0]))] },
    ];
    for f in &frames {
        ra.apply(&mut ga, f).unwrap();
        rb.apply(&mut gb, f).unwrap();
        assert_eq!(ra.digest(&ga), rb.digest(&gb), "peers disagree at frame {}", f.number);
        if f.number == 1 { assert!(ga.mod_runtime.debug_state("m:s").contains("empty"), "no look yet: on_tick's event is empty"); }
    }
    let state = ga.mod_runtime.debug_state("m:s");
    assert!(state.contains(r#""yaw": 5.0"#) && state.contains(r#""p1": -10.0"#) && state.contains(r#""key_yaw": 5.0"#) && state.contains(r#""who": 0"#), "{state}");
    assert_eq!(ga.mod_runtime.looks.unwrap()[..2], [[5.0, 2.0], [30.0, -10.0]]);
    // The camera command, for the key's player only (slot 0), clamped and stored; the lock for all.
    let cams = &ga.mod_runtime.camera;
    let c = cams.cameras[0].as_ref().expect("player 0's camera");
    assert_eq!((c.request.eye, c.request.mode, c.request.sensitivity), ([0.0, 20.0, -50.0], crate::mod_camera::Mode::Look, 0.2));
    assert!(cams.cameras[1].is_none() && cams.locks.iter().all(Option::is_some));
    // Another look for slot 1: a different digest (the looks are hashed).
    let other = [frames[0].clone(), frames[1].clone(), Frame { number: 3, actions: vec![input(0, 1, vec![InputEvent::Key { code: B, action: 0, mods: 0 }], Some([6.0, 2.0]))] }];
    for f in &other { rc.apply(&mut gc, f).unwrap(); }
    assert_ne!(ra.digest(&ga), rc.digest(&gc));
    // The camera itself isn't: a game whose store differs hashes the same.
    gb.mod_runtime.camera = Default::default();
    assert_eq!(ra.digest(&ga), rb.digest(&gb));
    // A Wasm `on_tick` reads slot 0's look with `num` 184 / 185.
    let cash = cmd("cash", vec![("amount", V::F(1.0))]);
    let mut g = game_with(&[], vec![wasm("w:s", &format!(r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        {BUFFER}
        {d}
        (func (export "on_tick")
            (if (f64.eq (f64.add (call $num (i32.const 184)) (call $num (i32.const 185))) (f64.const 7))
                (then (call $send (i32.const 0) (i32.const {n}))))))"#, d = data(0, &cash), n = cash.len()))]);
    let cash = g.cash;
    g.mod_input(0, &[], 0, Some([5.0, 2.0]), &[]);
    g.step();
    assert_eq!(g.cash, cash + 1.0, "on_tick read look_yaw + look_pitch = 7");
}

/// Old frames without `look` / `delta` (co-op VERSION 26's shape) still decode, as no look.
#[test]
fn mod_camera_input_wire_defaults() {
    let a: Action = serde_json::from_str(r#"{"ModInput":{"events":[{"Move":{"spot":{"at":[1.0,2.0],"screen":[3.0,4.0],"over_map":true}}}],"dropped":0}}"#).unwrap();
    assert_eq!(a, Action::ModInput { events: vec![InputEvent::Move { spot: Spot { at: [1.0, 2.0], screen: [3.0, 4.0], over_map: true }, delta: [0.0; 2] }], dropped: 0, look: None, messages: vec![] });
    assert!(a.valid());
    assert!(!Action::ModInput { events: vec![], dropped: 0, look: Some([f32::NAN, 0.0]), messages: vec![] }.valid());
    assert!(!Action::ModInput { events: vec![], dropped: 0, look: Some([0.0, 95.0]), messages: vec![] }.valid());
}

/// The camera example (`tools/mod_examples/orbit-camera`): C cycles player 0's view through an
/// orbit (a camera each tick on the circle, looking at the map's centre), a look-mode camera
/// with the pointer locked, and back to the stock camera; player 1's view is left alone. The
/// Rhai twin (`orbit.rhai`) always; the Wasm one when built (as spike-drop's).
fn orbit_camera(script: Option<Definition>) {
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/orbit-camera"));
    let script = match script {
        Some(s) => s,
        None => {
            let (Ok(manifest), Ok(module)) = (std::fs::read(dir.join("out/mod.json")), std::fs::read(dir.join("out/assets/scripts/orbit.wasm"))) else {
                panic!("orbit-camera is not built: sh tools/mod_examples/build_all.sh orbit-camera");
            };
            let m = crate::modding::Manifest::parse(&manifest).unwrap();
            let json = crate::modding::content::compile(&original(), &[&m]).unwrap();
            let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
            let mut s = d.mod_scripts.remove(0);
            s.bytes = std::sync::Arc::new(module);
            s
        }
    };
    const C: u8 = 3;
    let mut g = game_with(&[("orbit-camera", json!({"claim_keys": ["C"]}))], vec![]);
    g.mod_runtime = Runtime::new(vec![Definition { id: "orbit-camera:orbit".into(), tick_interval: 1, ..script }]);
    let press = |g: &mut Game| g.mod_input(0, &[InputEvent::Key { code: C, action: 0, mods: 0 }], 0, None, &[]);
    press(&mut g);
    for _ in 0..3 { g.step(); }
    let cam = |g: &Game, p: usize| g.mod_runtime.camera.cameras[p].as_ref().map(|c| c.request.clone());
    let r = cam(&g, 0).expect("orbiting");
    let (x, z) = (r.eye[0], r.eye[2]);
    assert!(((x * x + z * z).sqrt() - 220.0).abs() < 0.5 && (r.eye[1] - 140.0).abs() < 1e-3, "{r:?}");
    let f = crate::mod_camera::forward(r.yaw.unwrap(), 0.0);
    assert!((f.x * -x + f.z * -z) / 220.0 > 0.999, "looks at the centre: {r:?}");
    assert!(r.pitch.unwrap() < -30.0 && cam(&g, 1).is_none());
    press(&mut g);
    g.step();
    let r = cam(&g, 0).expect("looking");
    assert_eq!((r.mode, r.eye, r.blend_ticks), (crate::mod_camera::Mode::Look, [0.0, 12.0, -140.0], 30));
    assert!(g.mod_runtime.camera.locks[0].is_some() && g.mod_runtime.camera.locks[1].is_none());
    press(&mut g);
    g.step();
    assert!(cam(&g, 0).is_none() && g.mod_runtime.camera.locks[0].is_none(), "back to the stock camera");
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_camera_orbit_example_rhai() {
    let source = include_str!("../../../tools/mod_examples/orbit-camera/orbit.rhai");
    orbit_camera(Some(rhai("orbit-camera:orbit", source)));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_camera_orbit_example_wasm() { orbit_camera(None); }

/// SPIKE presentation layer (`crate::mod_present`, `tools/mod_examples/predict-walk`: build it
/// with `cargo build --release --target wasm32-unknown-unknown` there). The live co-op check saw
/// key downs applied 10-11 steps after the press and ups 6, so the eye snapped 3.2 units on
/// release. Now the presentation module sends its walk as messages, batched every 0.1 s and
/// applied after a delay that varies per batch (6-11 frames), with a 22-frame sim stall: the eye moves on the press frame,
/// never jumps (no frame moves it more than one frame's walk), stands still bit for bit while no
/// key is held, and ends exactly where the sim does. Running it every frame leaves the game's
/// digest exactly as a twin game's that never runs it (the twin gets the same batches).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn presentation_module_predicts_and_never_snaps() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/predict-walk/target/wasm32-unknown-unknown/release/");
    let (Ok(sim), Ok(present)) = (std::fs::read(format!("{dir}predict_walk_sim.wasm")), std::fs::read(format!("{dir}predict_walk_present.wasm"))) else {
        panic!("predict-walk is not built: sh tools/mod_examples/build_all.sh predict-walk");
    };
    let present = crate::mod_runtime::Present { module: "assets/scripts/walk.present.wasm".into(), digest: String::new(), bytes: std::sync::Arc::new(present) };
    predict_walk_never_snaps(|| Definition { present: present.clone(), api: 2, id: "pw:walk".into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(), bytes: std::sync::Arc::new(sim.clone()) });
}
/// The Rhai twin (`tools/mod_examples/predict-walk-rhai`, no build needed): the same walk, a Rhai sim script and a Rhai presentation module.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn predict_walk_rhai_presentation_module_predicts_and_never_snaps() { predict_walk_never_snaps(predict_walk_rhai_def); }
fn predict_walk_rhai_def() -> Definition {
    super::mod_example_tests::rhai_script("pw:walk", include_str!("../../../tools/mod_examples/predict-walk-rhai/sim.rhai"),
        include_str!("../../../tools/mod_examples/predict-walk-rhai/present.rhai"), 1)
}
fn predict_walk_never_snaps(def: impl Fn() -> Definition) {
    let mods = [("pw", json!({"claim_keys": ["W", "A", "S", "D"]}))];
    let (mut a, mut b) = (game_with(&mods, vec![def()]), game_with(&mods, vec![def()]));
    assert_eq!(a.mod_runtime.frame_modules.len(), 1);
    let mut layer = crate::mod_present::Layer::default();
    layer.sync(&a.mod_runtime);
    assert!(layer.active());
    let pos = |g: &Game| { let b = &g.mod_runtime.published["pw:walk"].bytes; [0, 8].map(|k| f64::from_le_bytes(b[k..k + 8].try_into().unwrap())) };
    let step = |a: &mut Game, b: &mut Game| { a.step(); b.step(); assert_eq!(a.coop_digest(), b.coop_digest(), "the presentation module changed the game"); };
    for _ in 0..10 { step(&mut a, &mut b); }
    let dt = 1.0 / 60.0;
    let delays = [10, 6, 8, 11, 6, 7, 9];
    // (Batches in flight: (frame to apply at, messages).)
    let mut flight: std::collections::VecDeque<(u32, Vec<rrbtd6_coop::ModMessage>)> = Default::default();
    let (mut last, mut moved_at) = (None::<[f32; 3]>, None);
    let (mut batches, mut messages) = (0, 0);
    for f in 0..200u32 {
        while flight.front().is_some_and(|(at, _)| *at <= f) {
            let (_, m) = flight.pop_front().unwrap();
            for g in [&mut a, &mut b] { g.mod_input(0, &[], 0, None, &m); }
        }
        // W over 0-40, D and S over 70-95 (a turning look throughout).
        let keys = if f < 40 { 1u128 << 23 } else if (70..95).contains(&f) { 1 << 4 | 1 << 19 } else { 0 };
        let input = crate::mod_present::Input { slot: 0, dt, now: 1.0 + f as f64 * dt, look: Some([f as f32 * 0.7, 0.0]), keys, sps: 60.0, screen: [800.0, 600.0] };
        layer.pull(&mut a.mod_runtime);
        let eye = layer.frame(&a, &input).eye.expect("an eye");
        if let Some(l) = last {
            let d = ((eye[0] - l[0]).powi(2) + (eye[2] - l[2]).powi(2)).sqrt();
            assert!(d <= (predict_walk_speed() * dt) as f32 * 1.001, "frame {f}: the eye jumped {d}");
            if keys == 0 { assert_eq!(eye, l, "frame {f}: the eye moved with no key held"); }
        }
        if f == 0 { moved_at = Some(eye); }
        if f == 1 { assert!(eye[2] > moved_at.unwrap()[2], "walking starts at once"); }
        last = Some(eye);
        if f % 6 == 5 {
            let m = layer.take_messages();
            if !m.is_empty() { messages += m.len(); batches += 1; flight.push_back((f + delays[batches % delays.len()], m)); }
        }
        // (A co-op stall: the sim waits 22 frames while this machine's clock goes on, as live.)
        if !(20..42).contains(&f) { step(&mut a, &mut b); }
    }
    // (The rest lands.)
    flight.push_back((0, layer.take_messages()));
    for (_, m) in flight.drain(..) { for g in [&mut a, &mut b] { g.mod_input(0, &[], 0, None, &m); } }
    step(&mut a, &mut b);
    assert!(batches > 10 && messages > 60, "{batches} batches, {messages} messages");
    assert_eq!(layer.dropped, 0);
    // The sim is exactly where the eye is.
    let p = pos(&a);
    let eye = last.unwrap();
    assert_eq!([p[0] as f32, p[1] as f32], [eye[0], eye[2]], "sim and eye differ");
    assert!(p[0].hypot(p[1] + 140.0) > 10.0, "it walked: {p:?}");
}
fn predict_walk_speed() -> f64 { 60.0 }

/// The sim treats messages as untrusted: malformed, old and repeated ones change nothing, and the
/// time budget caps a flood (`on_message`, predict-walk).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn predict_walk_refuses_bad_messages() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/predict-walk/target/wasm32-unknown-unknown/release/");
    let Ok(sim) = std::fs::read(format!("{dir}predict_walk_sim.wasm")) else { panic!("predict-walk is not built: sh tools/mod_examples/build_all.sh predict-walk") };
    let def = Definition { present: Default::default(), api: 2, id: "pw:walk".into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(), bytes: std::sync::Arc::new(sim) };
    let mut g = game_with(&[("pw", json!({}))], vec![def]);
    g.step();
    let z = |g: &Game| f64::from_le_bytes(g.mod_runtime.published["pw:walk"].bytes[8..16].try_into().unwrap());
    let msg = |seq: u32, dt: f32, held: u8| { let mut b = seq.to_le_bytes().to_vec(); b.extend(dt.to_le_bytes()); b.extend(0f32.to_le_bytes()); b.push(held); rrbtd6_coop::ModMessage { to: "pw:walk".into(), bytes: b } };
    let send = |g: &mut Game, m: Vec<rrbtd6_coop::ModMessage>| { g.mod_input(0, &[], 0, None, &m); g.step(); z(g) };
    let z0 = z(&g);
    let mut short = msg(1, 0.05, 1); short.bytes.pop();
    let mut other = msg(1, 0.05, 1); other.to = "pw:other".into();
    assert_eq!(send(&mut g, vec![short, msg(1, f32::NAN, 1), msg(1, 0.2, 1), msg(1, 0.05, 99), other]), z0, "malformed: nothing");
    let z1 = send(&mut g, vec![msg(5, 0.05, 1)]);
    assert!((z1 - (z0 + 3.0)).abs() < 1e-5, "{z1}");
    assert_eq!(send(&mut g, vec![msg(5, 0.05, 1), msg(4, 0.05, 1)]), z1, "old and repeated: nothing");
    // A flood: 40 x 0.1 s in one step walks at most the budget (1 s banked).
    let z2 = send(&mut g, (6..46).map(|s| msg(s, 0.1, 1)).collect::<Vec<_>>().chunks(16).next().unwrap().to_vec());
    assert!(z2 - z1 <= 60.0 * 1.0 + 1e-9, "{}", z2 - z1);
}

/// The Rhai twin's sim script treats messages as untrusted too (its messages are 4 bytes of seq, then
/// 17-byte segments: dt f64, yaw f64, held).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn predict_walk_rhai_refuses_bad_messages() {
    let mut def = predict_walk_rhai_def();
    def.present = Default::default();
    let mut g = game_with(&[("pw", json!({}))], vec![def]);
    g.step();
    let z = |g: &Game| f64::from_le_bytes(g.mod_runtime.published["pw:walk"].bytes[8..16].try_into().unwrap());
    let msg = |seq: u32, dt: f64, held: u8| { let mut b = seq.to_le_bytes().to_vec(); b.extend(dt.to_le_bytes()); b.extend(0f64.to_le_bytes()); b.push(held); rrbtd6_coop::ModMessage { to: "pw:walk".into(), bytes: b } };
    let send = |g: &mut Game, m: Vec<rrbtd6_coop::ModMessage>| { g.mod_input(0, &[], 0, None, &m); g.step(); z(g) };
    let z0 = z(&g);
    let mut short = msg(1, 0.05, 1); short.bytes.pop();
    let mut other = msg(1, 0.05, 1); other.to = "pw:other".into();
    assert_eq!(send(&mut g, vec![short, msg(1, f64::NAN, 1), msg(1, 0.2, 1), msg(1, 0.05, 99), other]), z0, "malformed: nothing");
    let z1 = send(&mut g, vec![msg(5, 0.05, 1)]);
    assert!((z1 - (z0 + 3.0)).abs() < 1e-5, "{z1}");
    assert_eq!(send(&mut g, vec![msg(5, 0.05, 1), msg(4, 0.05, 1)]), z1, "old and repeated: nothing");
    // A flood: 16 x 0.1 s in one step walks at most the budget (1 s banked).
    let z2 = send(&mut g, (6..22).map(|s| msg(s, 0.1, 1)).collect());
    assert!(z2 - z1 <= 60.0 * 1.0 + 1e-9 && z2 - z1 > 10.0, "{}", z2 - z1);
}

/// Prints the digest of a game with sim-only mods (Wasm and Rhai, input-driven), to compare
/// across commits (the presentation-layer spike keeps it).
#[test]
#[ignore = "prints a digest"]
fn sim_only_mod_digest() {
    for (name, script) in [("wasm", wasm("m:s", &wat())), ("rhai", rhai("m:s", RHAI))] {
        let mut g = game_with(&[("m", json!({"claim_keys": ["B"], "mouse_move": true}))], vec![script]);
        g.freeplay_seed = 99;
        let mut h = Vec::new();
        for i in 0..600u32 {
            if i % 50 == 0 { g.mod_input(0, &[InputEvent::Move { spot: spot(i as f32 / 10.0, -20.0), delta: [0.0; 2] }, InputEvent::Key { code: B, action: 0, mods: 0 }], 0, Some([i as f32 % 90.0, 0.0]), &[]); }
            if i == 10 { g.start_round(); }
            g.step();
            if i % 60 == 0 { h.extend(g.coop_digest()); }
        }
        eprintln!("sim-only mod digest {name}: {} popped {}", blake3::hash(&h), g.popped);
    }
}

/// The presentation module reads the game (`entity_get`) and shows on it (`float_text`, `visual_show`
/// ops, handed to the game's look store), and none of it reaches the simulation: the same run without
/// the module checksums the same.
/// The same with a Rhai presentation module: it reads an entity and floats text over it, and the
/// sim checksum is the same with and without it.
#[test]
#[ignore = "requires locally extracted game data"]
fn rhai_presentation_module_reads_and_shows_without_touching_the_game() {
    let src = r##"fn on_frame(dt) { let r = bloon_ref(1); let hp = get(r, "bloon.hp"); if hp != () { float_text(r, "hp " + hp, "#ff0000"); } }"##;
    let run = |present: bool| {
        let mut g = game_with(&[("m", json!({}))], vec![]);
        let by = g.by_name["Red"];
        g.spawn(by, 0.0);
        let mut m = crate::mod_present::RhaiModule::new(src, "m").unwrap();
        let mut visuals = 0;
        let mut h = blake3::Hasher::new();
        for _ in 0..30 {
            g.step();
            h.update(&g.coop_digest());
            if present {
                let frame = crate::mod_present::Frame { game: Some(crate::mod_present::GamePtr(&g)), ..Default::default() };
                let out = m.frame(frame, 16, crate::mod_present::FRAME_FUEL).0.unwrap();
                visuals += out.visuals.len();
                g.mod_runtime.visuals.apply(out.visuals);
            }
        }
        (h.finalize(), visuals)
    };
    let (a, shown) = run(true);
    let (b, none) = run(false);
    assert_eq!(a, b, "the presentation module changed nothing the sim checksums");
    assert!(shown > 0 && none == 0, "its floating text was queued ({shown})");
}
#[test]
#[ignore = "requires locally extracted game data"]
fn presentation_module_reads_and_shows_without_touching_the_game() {
    // FLOAT command: the reference, the colour, the text (the block's command array at 4096).
    let mut rec = vec![crate::mod_present::blk::CMD_FLOAT, 0, 17, 0];
    rec.extend(281474976710657i64.to_le_bytes());
    rec.extend(0xff0000u32.to_le_bytes());
    rec.extend(b"hello");
    let bytes: String = rec.iter().map(|b| format!("\\{b:02x}")).collect();
    let wasm = wat::parse_str(format!(r#"(module
        (import "rtd6_present" "entity_get" (func $get (param i64 i32) (result f64)))
        (import "rtd6_present" "field" (func $field (param i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "bloon.hp")
        (data (i32.const 4096) "{bytes}")
        (func (export "rtd6_present") (result i32)
            (i32.store (i32.const 1152) (i32.const 4096)) (i32.store (i32.const 1156) (i32.const 1024)) (i32.const 1024))
        (func (export "on_frame") (param f64) (local $r i64)
            (local.set $r (i64.const 281474976710657))
            (f64.store (i32.const 64) (call $get (local.get $r) (call $field (i32.const 0) (i32.const 8))))
            (i32.store (i32.const 1168) (i32.const {}))))"#, rec.len())).unwrap();
    let run = |present: bool| {
        let mut g = game_with(&[("m", json!({}))], vec![]);
        let by = g.by_name["Red"];
        g.spawn(by, 0.0);
        let id = g.bloons[0].id;
        let hp = g.bloons[0].hp as f64;
        let mut m = crate::mod_present::Module::new(&wasm, "m").unwrap();
        let mut visuals = 0;
        let mut h = blake3::Hasher::new();
        for _ in 0..30 {
            g.step();
            h.update(&g.coop_digest());
            if present {
                let r = crate::mod_refs::make(crate::mod_refs::BLOON, id);
                assert_eq!(r, 281474976710657, "the test's hard-coded reference is bloon 1");
                let frame = crate::mod_present::Frame { game: Some(crate::mod_present::GamePtr(&g)), ..Default::default() };
                let out = m.frame(frame, 16, crate::mod_present::FRAME_FUEL).0.unwrap();
                visuals += out.visuals.len();
                g.mod_runtime.visuals.apply(out.visuals);
            }
        }
        (h.finalize(), visuals, hp)
    };
    let (a, shown, hp) = run(true);
    let (b, none, _) = run(false);
    assert_eq!(a, b, "the presentation module changed nothing the sim checksums");
    assert!(shown > 0 && none == 0, "its floating text was queued ({shown})");
    assert!(hp > 0.0);
}
